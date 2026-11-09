"""CLI and MCP use the native contract rather than the reference solver."""
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import assembly, geometry, projects, server
from bikecraft.models import FrameSpec
from bikecraft.specifications import SpecDocument


def test_mcp_native_geometry_modes_locks_and_draw_without_python_solver(monkeypatch):
    def forbidden(*args, **kwargs):
        raise AssertionError('Python solver was called')

    monkeypatch.setattr(geometry, 'solve', forbidden)
    monkeypatch.setattr(projects, 'solve', forbidden)
    monkeypatch.setattr(assembly, 'resolve_assembly', forbidden)
    created = server.project_new('gravel', 'Native')
    document, controls = created['document'], created['controls']
    edited = server.project_geometry(SpecDocument.model_validate(document), mode='reach_stack',
                                     values={'reach': controls['reach'] + 5, 'stack': controls['stack']})
    assert edited['document']['geometry']['reach'] == controls['reach'] + 5
    locked = server.project_geometry(SpecDocument.model_validate(edited['document']),
                                      constraints={'locked_fields': ['reach']})
    with pytest.raises(ValueError):
        server.project_geometry(SpecDocument.model_validate(locked['document']), changes={'reach': 420})
    assert server.frame_solve(FrameSpec(reach=402))['points']['head_top'][0] == 402
    assert '<svg' in server.frame_draw(FrameSpec(), 'side')['svg']
    mounted = server.assembly_front_end(document, {'handlebar_kind': 'drop'})
    assert mounted['front_end'] == server.assembly_solve(assembly.AssemblyDocument.model_validate(mounted['document']))['front_end']
    assert '<svg' in server.assembly_draw(assembly.AssemblyDocument.model_validate(mounted['document']), 'cockpit')['svg']


def test_cli_native_roundtrip_and_rejected_lock(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    def invoke(*args):
        return subprocess.run([sys.executable, '-m', 'bikecraft.cli', *args], env=env,
                              text=True, capture_output=True)
    created = invoke('new', '--preset', 'road')
    assert created.returncode == 0, created.stderr
    path = tmp_path / 'project.json'
    path.write_text(created.stdout)
    locked = invoke('geometry', str(path), '--constraints', '{"locked_fields":["reach"]}')
    assert locked.returncode == 0, locked.stderr
    path.write_text(locked.stdout)
    failed = invoke('geometry', str(path), '--changes', '{"reach":450}')
    assert failed.returncode == 2
    assert json.loads(failed.stderr)['errors']
    assert json.loads(path.read_text())['constraints']['locked_fields'] == ['reach']
    solved = invoke('solve', str(path))
    assert solved.returncode == 0, solved.stderr
    assert json.loads(solved.stdout)['points']['head_top'][0] == json.loads(created.stdout)['geometry']['reach']


@pytest.mark.asyncio
@pytest.mark.parametrize('scope', ['geometry', 'assembly'])
async def test_native_cli_and_mcp_work_without_reference_module(tmp_path, scope):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    (tmp_path / 'sitecustomize.py').write_text(
        f"import sys\nsys.modules['bikecraft._reference_{scope}'] = None\n")
    source = str(Path('src').resolve())
    regular = {**os.environ, 'PYTHONPATH': source}
    masked = {**regular, 'PYTHONPATH': os.pathsep.join((str(tmp_path), source))}

    def cli(*args, env=masked, check=True):
        return subprocess.run([sys.executable, '-m', 'bikecraft.cli', *map(str, args)],
                              env=env, text=True, capture_output=True, check=check)

    document = json.loads(cli('new', '--preset', 'road').stdout)
    project = tmp_path / 'project.json'
    project.write_text(json.dumps(document))
    plan = json.loads(cli('plan', project).stdout)
    assert plan['commands']
    native = json.loads(cli('solve', project).stdout)
    assert native['points']['head_top'][0] == document['geometry']['reach']

    if scope == 'assembly':
        assembly_document = json.loads(cli('front-end', project, '--changes', '{"handlebar_kind":"drop"}').stdout)
        project.write_text(json.dumps(assembly_document))
        mounted = json.loads(cli('assembly-solve', project).stdout)
        assert 'handlebar_left_hood' in mounted['front_end']['datums']

    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=masked)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('frame_plan', {'spec': document['geometry']})
            assert not result.isError
            assert decode_result(result)['commands'] == plan['commands']
            result = await session.call_tool('frame_solve', {'spec': document['geometry']})
            assert not result.isError
            assert decode_result(result)['points'] == native['points']
            if scope == 'assembly':
                result = await session.call_tool('assembly_solve', {'document': assembly_document})
                assert not result.isError
                assert decode_result(result) == mounted
                result = await session.call_tool('assembly_draw', {'document': assembly_document, 'view': 'cockpit'})
                assert not result.isError
                assert '<svg' in decode_result(result)['svg']

    request = tmp_path / 'solve.json'
    operation = 'assembly.solve' if scope == 'assembly' else 'frame.solve'
    request.write_text(json.dumps({'contract_version':1, 'operation':operation,
                                   'payload':{'document':assembly_document if scope == 'assembly' else document}}))
    disabled = cli('core-run', request, '--reference', check=False)
    assert disabled.returncode == 2
    assert json.loads(disabled.stdout)['errors'][0]['code'] == 'internal_error'
    reference = json.loads(cli('core-run', request, '--reference', env=regular).stdout)
    assert reference['ok'] and reference['engine']['id'] == 'python-reference'
    points = reference['result']['geometry']['points'] if scope == 'assembly' else reference['result']['points']
    assert points['head_top'] == native['points']['head_top']


def test_cli_missing_native_host_is_actionable(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve()),
           'BIKECRAFT_CORE_BINARY': str(tmp_path / 'missing-core')}
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'new'], env=env,
                            text=True, capture_output=True)
    assert result.returncode == 2
    assert 'BIKECRAFT_CORE_BINARY' in result.stderr
    assert 'Traceback' not in result.stderr


def test_seating_cli_mcp_native_roundtrip(tmp_path, monkeypatch):
    def forbidden(*args, **kwargs):
        raise AssertionError('Python solver was called')
    monkeypatch.setattr(assembly, 'resolve_assembly', forbidden)
    frame = server.project_new('gravel')['document']
    mounted = server.assembly_seating(frame, {'post_kind': 'dropper', 'dropper_travel_mm': 150})
    assert mounted['seating']['metrics']['available_insertion'] == 'unknown'
    model = assembly.AssemblyDocument.model_validate(mounted['document'])
    assert server.assembly_solve(model)['seating'] == mounted['seating']
    path = tmp_path / 'seated.json'
    path.write_text(json.dumps(mounted['document']))
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'seating', str(path),
        '--changes', '{"dropper_compression_mm":150}'], env=env, text=True, capture_output=True)
    assert result.returncode == 0, result.stderr
    lowered = json.loads(result.stdout)
    solved = server.assembly_solve(assembly.AssemblyDocument.model_validate(lowered))['seating']
    assert solved['metrics']['saddle_height_mm'] < mounted['seating']['metrics']['saddle_height_mm']
    assert lowered['frame'] == mounted['document']['frame']
    assert lowered['seating']['dropper_compression_mm'] == 150


def test_cli_nonfinite_json_is_rejected_without_traceback(tmp_path):
    request = tmp_path / 'request.json'
    request.write_text('{"contract_version":1,"operation":"project.new","payload":{"name":1e999}}')
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'core-run', str(request)],
                            env=env, text=True, capture_output=True)
    assert result.returncode == 2
    assert 'Non-finite' in result.stderr and 'Traceback' not in result.stderr


def test_drivetrain_cli_mcp_roundtrip_locked_frame(tmp_path, monkeypatch):
    from bikecraft.reference_engine import execute as reference_execute
    def forbidden(*args, **kwargs):
        raise AssertionError('Python solver was called')
    monkeypatch.setattr(geometry, 'solve', forbidden)
    monkeypatch.setattr(projects, 'solve', forbidden)
    monkeypatch.setattr(assembly, 'resolve_assembly', forbidden)
    frame = server.project_new('road')['document']
    mounted = server.assembly_drivetrain(frame, {'crank_phase_deg':37})
    assert mounted['drivetrain']['metrics']['selected']['ratio'] == pytest.approx(40/19)
    assert server.assembly_solve(assembly.AssemblyDocument.model_validate(mounted['document']))['drivetrain'] == mounted['drivetrain']
    path=tmp_path/'drivetrain.json'
    path.write_text(json.dumps(mounted['document']))
    env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    result=subprocess.run([sys.executable,'-m','bikecraft.cli','drivetrain',str(path),
                           '--changes','{"selected_chainring":1,"selected_cog":8}'],
                          env=env,text=True,capture_output=True)
    assert result.returncode == 0, result.stderr
    edited=json.loads(result.stdout)
    assert edited['frame'] == mounted['document']['frame']
    assert edited['drivetrain']['selected_chainring'] == 1 and edited['drivetrain']['selected_cog'] == 8
    assert server.assembly_solve(assembly.AssemblyDocument.model_validate(edited))['drivetrain']['metrics']['selected']['ratio'] == pytest.approx(24/32)
    # Restore the reference solver for the independently executed witness only.
    monkeypatch.undo()
    def request(payload):
        return {'contract_version':1,'operation':'project.geometry','payload':payload,'request_id':'lock-test'}
    locked=server.core_execute(request({'document':edited,'constraints':{'frame_locked':True}}))
    assert locked['ok'] and locked['engine']['id']=='rust-native'
    document=locked['result']['document']; original=json.loads(json.dumps(document))
    allowed=request({'document':document,'drivetrain_changes':{'crank_phase_deg':52}})
    accepted=server.core_execute(allowed); reference=reference_execute(allowed)
    assert accepted['ok'] and reference['ok']
    assert accepted['result']['document'] == reference['result']['document']
    assert accepted['result']['document']['frame'] == document['frame']
    blocked=request({'document':document,'changes':{'reach':document['frame']['geometry']['reach']+5},
                     'drivetrain_changes':{'crank_phase_deg':52}})
    failure=server.core_execute(blocked); expected=reference_execute(blocked)
    assert not failure['ok'] and not expected['ok'] and 'result' not in failure
    assert failure['errors'][0]['code'] == expected['errors'][0]['code']
    assert document == original


def test_mass_properties_cli_mcp_roundtrip_without_python_solver(tmp_path, monkeypatch):
    def forbidden(*args, **kwargs):
        raise AssertionError('Python solver was called')
    monkeypatch.setattr(geometry, 'solve', forbidden)
    monkeypatch.setattr(projects, 'solve', forbidden)
    monkeypatch.setattr(assembly, 'resolve_assembly', forbidden)
    frame=server.project_new('road')['document']
    record={'basis':'measured','source':'fixture scale','mass_g':2000,'mass_uncertainty_g':10,
            'center_mm':[0,0,0],'center_basis':'measured','center_source':'fixture datum'}
    mounted=server.assembly_mass_properties(frame,{'components':{'frame':record}})
    assert mounted['mass_properties']['groups']['bike']['known_mass_g']==2000
    assert mounted['mass_properties']['groups']['bike']['mass_g'] is None
    model=assembly.AssemblyDocument.model_validate(mounted['document'])
    assert server.assembly_solve(model)['mass_properties'] == mounted['mass_properties']
    path=tmp_path/'mass.json'; path.write_text(json.dumps(mounted['document']))
    env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    changed={**record,'mass_g':2100}
    result=subprocess.run([sys.executable,'-m','bikecraft.cli','mass-properties',str(path),
                           '--changes',json.dumps({'components':{'frame':changed}})],
                          env=env,text=True,capture_output=True)
    assert result.returncode==0, result.stderr
    document=json.loads(result.stdout)
    assert document['frame']==mounted['document']['frame']
    analysis=server.assembly_solve(assembly.AssemblyDocument.model_validate(document))['mass_properties']
    assert analysis['groups']['bike']['known_mass_g']==2100
    assert analysis['inventory'][0]['status']=='current'
