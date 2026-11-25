"""An open front triangle resolves consistently and can be edited and built."""
import copy
import json
import math
import os
import shutil
import subprocess
from pathlib import Path
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft import native_runtime
from bikecraft._reference_geometry import ground_scene
from bikecraft.drawing import draw_frame
from bikecraft.geometry import solve
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import build_frame, compile_frame, decode_result


FIXTURE = Path(__file__).resolve().parents[1] / 'examples' / 'step-through-study.json'


def test_open_frame_and_analytic_extra_member():
    spec = FrameSpec.model_validate_json(FIXTURE.read_text())
    frame = solve(spec)
    assert 'top_tube' not in frame['tubes']
    assert frame['ground_metrics']['standover_mm'] is None
    member, = frame['extra_tubes']
    assert member['start'] == pytest.approx([coord * .48 for coord in frame['points']['seat_top']])
    assert member['end'] == pytest.approx([coord * .72 for coord in frame['points']['down_head_joint']])
    length = math.dist(member['start'], member['end'])
    assert member['length_mm'] == pytest.approx(length)
    assert member['volume_mm3'] == pytest.approx(math.pi * (14.3**2 - 13.3**2) * length)
    for view in ('side', 'top'):
        svg = draw_frame(spec, view)
        assert 'data-extra-tube="traverso-basso"' in svg
        assert 'data-tube="top_tube"' not in svg
    stretched = solve(spec.model_copy(update={'reach': spec.reach + 20}))
    assert stretched['extra_tubes'][0]['end'][0] == pytest.approx(member['end'][0] + 14.4)
    draft = json.loads(FIXTURE.read_text())
    draft['topology']['extra_tubes'][0]['start']['tube'] = 'top_tube'
    with pytest.raises(ValueError, match='available host'):
        FrameSpec.model_validate(draft)


def test_extra_member_attaches_by_developed_length_on_bent_seat_tube():
    payload = json.loads(FIXTURE.read_text())
    payload['seat_bend_offset'] = 20
    payload['topology']['extra_tubes'][0]['start']['fraction'] = .9
    frame = solve(FrameSpec.model_validate(payload))
    curve = frame['seat_curve']
    start, _, cap = curve['points']
    entry, exit = curve['samples'][1], curve['samples'][-2]
    first, last = math.dist(start, entry), math.dist(exit, cap)
    incoming = [(a - b) / first for a, b in zip(entry, start)]
    outgoing = [(a - b) / last for a, b in zip(cap, exit)]
    angle = math.acos(sum(a * b for a, b in zip(incoming, outgoing)))
    tail = (first + curve['radius'] * angle + last) * .1
    assert tail < last
    assert frame['extra_tubes'][0]['start'] == pytest.approx(
        [a - tail * b for a, b in zip(cap, outgoing)])


CHAINED = FIXTURE.with_name('chained-reinforcement-study.json')


@pytest.mark.parametrize('engine', ['python', 'native'])
def test_chained_members_keep_document_order_and_follow_host(engine):
    def resolve(document):
        if engine == 'python':
            return solve(FrameSpec.model_validate(document))
        return native_runtime.run('frame.solve', {'document': document})

    fixture = json.loads(CHAINED.read_text())
    first, second = resolve(fixture)['extra_tubes']
    assert (first['id'], second['id']) == ('rinforzo', 'traverso-basso')
    assert first['start'] == pytest.approx([a + .4 * (b - a) for a, b in zip(second['start'], second['end'])])
    fixture['topology']['extra_tubes'].reverse()
    assert resolve(fixture)['extra_tubes'] == [second, first]
    fixture['reach'] += 20
    moved_host, moved_member = resolve(fixture)['extra_tubes']
    assert moved_member['start'] != first['start']
    assert moved_member['start'] == pytest.approx(
        [a + .4 * (b - a) for a, b in zip(moved_host['start'], moved_host['end'])])


def test_chained_fixture_reaches_drawing_cutlist_and_cad_plan():
    spec = FrameSpec.model_validate_json(CHAINED.read_text())
    drawing = draw_frame(spec, 'side')
    assert 'data-extra-tube="rinforzo"' in drawing and 'data-extra-tube="traverso-basso"' in drawing
    plan = compile_frame(spec)
    assert [member['id'] for member in plan['geometry']['extra_tubes']] == ['rinforzo', 'traverso-basso']
    assert {'extra_tube_rinforzo', 'extra_tube_traverso_basso'} <= {
        cmd['params'].get('body_name') for cmd in plan['commands']}
    workshop = native_runtime.run('frame.workshop', {'document': json.loads(CHAINED.read_text())})
    rows = [row for row in workshop['cutlist']['members'] if row['id'].startswith('extra_tube_')]
    assert [row['id'] for row in rows] == ['extra_tube_rinforzo', 'extra_tube_traverso-basso']
    assert [row['developed_length_mm'] for row in rows] == pytest.approx(
        [member['length_mm'] for member in plan['geometry']['extra_tubes']])


@pytest.mark.parametrize('target, expected', [
    ('absent', 'missing host'),
    ('rinforzo', 'cycle'),
])
def test_invalid_attachment_graph_rejected_by_both_engines(target, expected):
    fixture = json.loads(CHAINED.read_text())
    bad = copy.deepcopy(fixture['topology'])
    bad['extra_tubes'][1]['start']['tube'] = target
    with pytest.raises(ValueError, match=expected):
        FrameSpec.model_validate({**fixture, 'topology': bad})
    with pytest.raises(native_runtime.NativeCoreError, match=expected):
        native_runtime.run('project.geometry', {'document': fixture, 'changes': {'topology': bad}})


@pytest.mark.asyncio
async def test_topology_edit_and_rollback_over_mcp(tmp_path):
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path),
           'PYTHONPATH': str(FIXTURE.parents[1] / 'src')}
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()

            async def call(name, args):
                result = await session.call_tool(name, args)
                assert not result.isError, result
                return decode_result(result)

            normal = (await call('project_new', {'preset': 'road'}))['document']
            topology = json.loads(FIXTURE.read_text())['topology']
            edited = (await call('project_geometry', {'document': normal, 'changes': {'topology': topology}}))['document']
            request = {'contract_version': 1, 'operation': 'frame.solve', 'payload': {'document': edited}}
            solved = (await call('core_execute', {'request': request}))['result']
            assert solved['extra_tubes'][0]['id'] == 'traverso-basso'
            bad = copy.deepcopy(topology)
            bad['extra_tubes'][0]['start']['fraction'] = 0
            bad['extra_tubes'][0]['end']['fraction'] = 0
            rejected = await call('core_execute', {'request': {'contract_version': 1,
                'operation': 'project.geometry', 'payload': {'document': edited, 'changes': {'topology': bad}}}})
            assert not rejected['ok'] and 'coincident' in rejected['errors'][0]['message']
            assert 'result' not in rejected
            chained = json.loads(CHAINED.read_text())['topology']
            chained_doc = (await call('project_geometry', {
                'document': edited, 'changes': {'topology': chained}}))['document']
            assert chained_doc['geometry']['topology'] == chained
            restored = (await call('project_geometry', {'document': edited, 'changes': {'topology': None}}))['document']
            assert 'topology' not in restored['geometry']
            assert restored['geometry'] == normal['geometry']


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_extra_member_cad_body_and_revision(tmp_path):
    spec = FrameSpec.model_validate_json(FIXTURE.read_text())
    study = await build_frame(spec, root=tmp_path)
    folder = Path(study['directory'])
    bodies = json.loads((folder / 'semantic-map.json').read_text())['bodies']
    assert 'top_tube' not in bodies
    assert 'extra_tube_traverso_basso' in bodies
    measurement = json.loads((folder / 'extra_tube_traverso_basso-measure.json').read_text())
    expected = solve(spec)['extra_tubes'][0]['volume_mm3']
    assert measurement['total']['volume_mm3'] == pytest.approx(expected, rel=.001)
    revised = await build_frame(spec.model_copy(update={'topology': None}), root=tmp_path, source_bundle=folder)
    assert 'top_tube' in revised['update_summary']['added']
    assert 'extra_tube_traverso_basso' in revised['update_summary']['removed']


BRACED_DIAMOND = FIXTURE.with_name('braced-diamond-study.json')


@pytest.mark.parametrize('engine', ['python', 'native'])
def test_braced_diamond_retains_main_tubes_and_resolves_brace(engine):
    document = json.loads(BRACED_DIAMOND.read_text())
    frame = (solve(FrameSpec.model_validate(document)) if engine == 'python'
             else native_runtime.run('frame.solve', {'document': document}))
    assert {'top_tube', 'down_tube'} <= frame['tubes'].keys()
    member, = frame['extra_tubes']
    assert member['id'] == 'traverso-diamante'
    for endpoint, host, fraction in [('start', 'top_tube', .45), ('end', 'down_tube', .55)]:
        tube = frame['tubes'][host]
        assert member[endpoint] == pytest.approx([
            a + fraction * (b - a) for a, b in zip(tube['start'], tube['end'])])
    assert member['length_mm'] == pytest.approx(math.dist(member['start'], member['end']))
    assert member['volume_mm3'] == pytest.approx(math.pi * (11**2 - 10.1**2) * member['length_mm'])


def test_braced_diamond_drawing_workshop_and_cad_plan():
    document = json.loads(BRACED_DIAMOND.read_text())
    spec = FrameSpec.model_validate(document)
    for view in ('side', 'top'):
        svg = draw_frame(spec, view)
        assert 'data-extra-tube="traverso-diamante"' in svg
        if view == 'side':
            assert 'data-tube="top_tube"' in svg
    plan = compile_frame(spec)
    names = {cmd['params'].get('body_name') for cmd in plan['commands']}
    assert {'top_tube', 'down_tube', 'extra_tube_traverso_diamante'} <= names
    report = native_runtime.run('frame.workshop', {'document': document})
    row, = [r for r in report['cutlist']['members'] if r['id'] == 'extra_tube_traverso-diamante']
    assert row['developed_length_mm'] == pytest.approx(plan['geometry']['extra_tubes'][0]['length_mm'])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_braced_diamond_real_cad_roundtrip(tmp_path):
    spec = FrameSpec.model_validate_json(BRACED_DIAMOND.read_text())
    study = await build_frame(spec, root=tmp_path)
    folder = Path(study['directory'])
    bodies = json.loads((folder / 'semantic-map.json').read_text())['bodies']
    assert {'top_tube', 'down_tube', 'extra_tube_traverso_diamante'} <= bodies.keys()
    measurement = json.loads((folder / 'extra_tube_traverso_diamante-measure.json').read_text())
    assert measurement['total']['volume_mm3'] == pytest.approx(solve(spec)['extra_tubes'][0]['volume_mm3'], rel=.001)
    checks = json.loads((folder / 'validation.json').read_text())['step_roundtrip']['body_checks']
    assert checks and all(check['closed'] and check['passed'] for check in checks)
    cli = shutil.which('solidcraft-cli')
    if cli:
        mesh = tmp_path / 'reopened.obj'
        subprocess.run([cli, 'run', '--in', str(folder / 'frame.solidcraft'),
                        '--out', str(mesh), '--quiet'], check=True, timeout=60)
        objects = {line[2:].strip() for line in mesh.read_text().splitlines() if line.startswith('o ')}
        assert {'top_tube', 'down_tube', 'extra_tube_traverso_diamante'} <= objects


MIXTE = FIXTURE.with_name('mixte-study.json')


@pytest.mark.parametrize('old', [120, 142, 170])
def test_mixte_rails_follow_independent_rear_axle_datums_in_both_engines(old):
    document = json.loads(MIXTE.read_text())
    document['rear_old'] = old
    spec = FrameSpec.model_validate(document)
    python = solve(spec)
    native = native_runtime.run('frame.solve', {'document': document})
    assert FrameSpec.model_validate_json(spec.model_dump_json()).topology == spec.topology
    rear = python['points']['rear_axle']
    bottom, top = (python['points'][key] for key in ('head_bottom', 'head_top'))
    front = [a + .45 * (b - a) for a, b in zip(bottom, top)]
    for sign, py, rs in zip((-1, 1), python['extra_tubes'], native['extra_tubes']):
        assert py['start'] == pytest.approx(front)
        assert py['end'] == pytest.approx([rear[0], sign * old / 2, rear[2]])
        assert rs['start'] == pytest.approx(py['start'])
        assert rs['end'] == pytest.approx(py['end'])
        length = math.dist(front, [rear[0], sign * old / 2, rear[2]])
        assert py['length_mm'] == pytest.approx(length)
        assert py['volume_mm3'] == pytest.approx(math.pi * (8**2 - 7.2**2) * length)
    assert 'top_tube' not in python['tubes']
    plan = compile_frame(spec)
    assert {cmd['params'].get('body_name') for cmd in plan['commands']} >= {
        'extra_tube_longherone_destro', 'extra_tube_longherone_sinistro'}


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_mixte_rails_real_cad_and_step_roundtrip(tmp_path):
    spec = FrameSpec.model_validate_json(MIXTE.read_text())
    result = await build_frame(spec, root=tmp_path)
    folder = Path(result['directory'])
    frame = ground_scene(solve(spec))[0]
    rear = frame['points']['rear_axle']
    h0, h1 = (frame['points'][key] for key in ('head_bottom', 'head_top'))
    front = [a + .45 * (b - a) for a, b in zip(h0, h1)]
    validation = json.loads((folder / 'validation.json').read_text())
    for side, sign in [('destro', -1), ('sinistro', 1)]:
        name = 'extra_tube_longherone_' + side
        measure = json.loads((folder / (name + '-measure.json')).read_text())
        end = [rear[0], sign * spec.rear_old / 2, rear[2]]
        length = math.dist(front, end)
        expected = math.pi * (8**2 - 7.2**2) * length
        assert measure['total']['volume_mm3'] == pytest.approx(expected, rel=.001)
        body, = measure['bodies']
        assert body['center_of_mass'] == pytest.approx([(a + b) / 2 for a, b in zip(front, end)], abs=.001)
        for axis in range(3):
            unit = (end[axis] - front[axis]) / length
            radius_extent = 8 * math.sqrt(1 - unit * unit)
            assert body['bbox']['min'][axis] == pytest.approx(min(front[axis], end[axis]) - radius_extent, abs=.01)
            assert body['bbox']['max'][axis] == pytest.approx(max(front[axis], end[axis]) + radius_extent, abs=.01)
        for stage in ('native_roundtrip', 'step_roundtrip'):
            row, = [row for row in validation[stage]['body_checks'] if row['body'] == name]
            assert row['closed'] and row['passed']


@pytest.mark.asyncio
async def test_mixte_mcp_roundtrip_preserves_both_rails():
    env = {**os.environ, 'PYTHONPATH': str(FIXTURE.parents[1] / 'src')}
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    fixture = json.loads(MIXTE.read_text())
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            request = {'contract_version': 1, 'operation': 'frame.solve', 'payload': {'document': fixture}}
            response = await session.call_tool('core_execute', {'request': request})
            assert not response.isError
            solved = decode_result(response)
            assert solved['ok']
            rails = solved['result']['extra_tubes']
            assert len(rails) == 2
            assert [r['end'][1] for r in rails] == pytest.approx([-fixture.get('rear_old', 142)/2, fixture.get('rear_old', 142)/2])


BB_BRACED = FIXTURE.with_name('bb-shell-braced-study.json')


@pytest.mark.parametrize('width', [68, 83, 100])
def test_bb_shell_host_resolves_distinct_ends_and_width_in_both_engines(width):
    document = json.loads(BB_BRACED.read_text())
    document['bb_width'] = width
    spec = FrameSpec.model_validate(document)
    reference = solve(spec)
    native = native_runtime.run('frame.solve', {'document':document})
    assert FrameSpec.model_validate_json(spec.model_dump_json()).topology == spec.topology
    bottom, top = (reference['points'][key] for key in ('head_bottom', 'head_top'))
    head = [a + .8*(b-a) for a, b in zip(bottom, top)]
    for sign, py, rs in zip((-1, 1), reference['extra_tubes'], native['extra_tubes'], strict=True):
        start = [0, sign*width/2, 0]
        assert py['start'] == pytest.approx(start)
        assert py['end'] == pytest.approx(head)
        assert rs['start'] == pytest.approx(start)
        assert rs['end'] == pytest.approx(head)
        assert py['length_mm'] == pytest.approx(math.dist(start, head))
        assert py['volume_mm3'] == pytest.approx(math.pi*(8**2-7.2**2)*math.dist(start, head))
    assert {'top_tube', 'down_tube'} <= reference['tubes'].keys()
    assert [member['start'][1] for member in reference['extra_tubes']] == [-width/2, width/2]
    for view in ('side','top'):
        drawing = draw_frame(spec, view)
        assert all(f'data-extra-tube="rinforzo-{side}"' in drawing for side in ('destro','sinistro'))
    report = native_runtime.run('frame.workshop', {'document':document})
    rows = [row['id'] for row in report['cutlist']['members']]
    assert 'extra_tube_rinforzo-destro' in rows and 'extra_tube_rinforzo-sinistro' in rows


def test_bb_shell_host_interior_and_reserved_identifier():
    document = json.loads(BB_BRACED.read_text())
    document['topology']['extra_tubes'][0]['start']['fraction'] = .25
    frame = solve(FrameSpec.model_validate(document))
    assert frame['extra_tubes'][0]['start'] == pytest.approx([0, -document.get('bb_width',68)/4, 0])
    native = native_runtime.run('frame.solve', {'document':document})
    assert native['extra_tubes'][0]['start'] == pytest.approx(frame['extra_tubes'][0]['start'])
    document['topology']['extra_tubes'][0]['id'] = 'bb_shell'
    with pytest.raises(ValueError):
        FrameSpec.model_validate(document)
    with pytest.raises(native_runtime.NativeCoreError, match='unique'):
        native_runtime.run('frame.solve', {'document':document})


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_bb_shell_braces_cad_and_step_roundtrip(tmp_path):
    spec = FrameSpec.model_validate_json(BB_BRACED.read_text())
    result = await build_frame(spec, root=tmp_path)
    folder = Path(result['directory'])
    frame = ground_scene(solve(spec))[0]
    h0, h1 = (frame['points'][key] for key in ('head_bottom','head_top'))
    head = [a+.8*(b-a) for a,b in zip(h0,h1)]
    validation = json.loads((folder/'validation.json').read_text())
    for sign, side in ((-1,'destro'),(1,'sinistro')):
        name = 'extra_tube_rinforzo_' + side
        measure = json.loads((folder/(name+'-measure.json')).read_text())
        start = [0, sign*spec.bb_width/2, 0]
        length = math.dist(start,head)
        assert measure['total']['volume_mm3'] == pytest.approx(math.pi*(8**2-7.2**2)*length, rel=.001)
        body, = measure['bodies']
        assert body['center_of_mass'] == pytest.approx([(a+b)/2 for a,b in zip(start,head)], abs=.001)
        for axis in range(3):
            unit = (head[axis]-start[axis])/length
            radius_extent = 8*math.sqrt(1-unit*unit)
            assert body['bbox']['min'][axis] == pytest.approx(min(start[axis], head[axis])-radius_extent, abs=.01)
            assert body['bbox']['max'][axis] == pytest.approx(max(start[axis], head[axis])+radius_extent, abs=.01)
        for stage in ('native_roundtrip','step_roundtrip'):
            row, = [row for row in validation[stage]['body_checks'] if row['body'] == name]
            assert row['closed'] and row['passed']


@pytest.mark.asyncio
async def test_bb_shell_host_mcp_and_cli():
    env = {**os.environ, 'PYTHONPATH':str(FIXTURE.parents[1]/'src')}
    fixture = json.loads(BB_BRACED.read_text())
    proc = subprocess.run([sys.executable,'-m','bikecraft.cli','solve',str(BB_BRACED)],
                          env=env, text=True, capture_output=True, check=True)
    cli = json.loads(proc.stdout)
    assert [p['start'][1] for p in cli['extra_tubes']] == pytest.approx([-34,34])
    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        request = {'contract_version':1,'operation':'frame.solve','payload':{'document':fixture}}
        response = await session.call_tool('core_execute', {'request':request})
        assert not response.isError
        solved = decode_result(response)
        assert solved['ok']
        assert [p['start'][1] for p in solved['result']['extra_tubes']] == pytest.approx([-34,34])


NO_DOWN = FIXTURE.with_name('no-downtube-study.json')


def test_removed_down_tube_preserves_theoretical_datums_and_resolves_graph():
    document = json.loads(NO_DOWN.read_text())
    spec = FrameSpec.model_validate(document)
    py = solve(spec)
    native = native_runtime.run('frame.solve', {'document':document})
    assert 'down_tube' not in py['tubes'] and 'down_tube' not in native['tubes']
    assert 'top_tube' in py['tubes'] and len(py['extra_tubes']) == 2
    assert py['points']['down_head_joint'] == pytest.approx(native['points']['down_head_joint'])
    assert py['theoretical_datums'] == native['theoretical_datums'] == ['down_head_joint']
    assert py['points']['down_head_joint'] != py['points']['head_bottom']
    assert FrameSpec.model_validate_json(spec.model_dump_json()).topology == spec.topology
    for view in ('side','top'):
        svg = draw_frame(spec, view)
        assert 'data-tube="down_tube"' not in svg
        assert 'data-extra-tube="contrafforte-destro"' in svg
    plan = compile_frame(spec)
    assert not any(cmd['params'].get('body_name') == 'down_tube' for cmd in plan['commands'])
    assert not any('down0' in cmd['params'].get('ids',[]) for cmd in plan['commands'])
    report = native_runtime.run('frame.workshop', {'document':document})
    assert 'down_tube' not in [row['id'] for row in report['cutlist']['members']]
    with pytest.raises(native_runtime.NativeCoreError, match='down tube is absent'):
        native_runtime.run('frame.miter', {'document':document,'joint':'down_head'})
    assert native_runtime.run('frame.miter', {'document':document,'joint':'top_head'})
    old = json.loads(FIXTURE.read_text())
    normalized = native_runtime.run('document.normalize', {'document':old})['document']
    assert 'omit_down_tube' not in normalized['geometry']['topology']


def test_down_tube_removal_rejects_referenced_extra_tube_and_locked_frame():
    document = json.loads(BRACED_DIAMOND.read_text())
    original = copy.deepcopy(document)
    topology = copy.deepcopy(document['topology'])
    topology['omit_down_tube'] = True
    with pytest.raises(ValueError, match='available host'):
        FrameSpec.model_validate({**document, 'topology':topology})
    with pytest.raises(native_runtime.NativeCoreError, match='available host'):
        native_runtime.run('project.geometry', {'document':document,'changes':{'topology':topology}})
    assert document == original
    locked = native_runtime.run('project.geometry', {'document':document,'constraints':{'frame_locked':True}})['document']
    with pytest.raises(native_runtime.NativeCoreError, match='[Ll]ocked'):
        native_runtime.run('project.geometry', {'document':locked,'changes':{'topology':{'omit_down_tube':True}}})


def test_down_tube_removal_rejects_mounted_accessory_atomically():
    document = json.loads(Path('tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    mounted = native_runtime.run('assembly.accessories', {'document':document,'mounts':[
        {'id':'water','tube':'down_tube','equipment':'bosses'}]})['document']
    original = copy.deepcopy(mounted)
    with pytest.raises(native_runtime.NativeCoreError, match='down tube is absent'):
        native_runtime.run('project.geometry', {'document':mounted,
            'changes':{'topology':{'omit_down_tube':True,'extra_tubes':[]}}})
    assert mounted == original
    cleared = native_runtime.run('assembly.accessories', {'document':mounted,'mounts':[]})['document']
    revised = native_runtime.run('project.geometry', {'document':cleared,
        'changes':{'topology':{'omit_down_tube':True,'extra_tubes':[]}}})['document']
    assert 'down_tube' not in native_runtime.run('assembly.solve', {'document':revised})['geometry']['tubes']


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_removed_down_tube_cad_native_and_step_roundtrip(tmp_path):
    spec = FrameSpec.model_validate_json(NO_DOWN.read_text())
    result = await build_frame(spec, root=tmp_path)
    folder = Path(result['directory'])
    bodies = json.loads((folder/'semantic-map.json').read_text())['bodies']
    assert 'down_tube' not in bodies
    assert {'top_tube','extra_tube_contrafforte_destro','extra_tube_contrafforte_sinistro'} <= bodies.keys()
    validation = json.loads((folder/'validation.json').read_text())
    for stage in ('native_roundtrip','step_roundtrip'):
        names = {row['body'] for row in validation[stage]['body_checks'] if row['closed'] and row['passed']}
        assert 'down_tube' not in names
        assert {'top_tube','extra_tube_contrafforte_destro','extra_tube_contrafforte_sinistro'} <= names


@pytest.mark.parametrize('engine', ['reference','native'])
def test_no_down_tube_absent_hosts_and_optional_bag_by_engine(engine):
    from bikecraft import reference_engine
    execute = reference_engine.execute if engine == 'reference' else native_runtime.execute
    def call(op, payload):
        return execute({'contract_version':1,'operation':op,'payload':payload})
    frame = json.loads(NO_DOWN.read_text())
    for op, payload in [
        ('assembly.accessories', {'document':frame,'mounts':[{'id':'water','tube':'down_tube'}]}),
        ('assembly.cables', {'document':frame,'changes':{'guides':[{'id':'cable','tube':'down_tube'}]}}),
    ]:
        response = call(op,payload)
        assert not response['ok'] and 'down tube is absent' in response['errors'][0]['message'], response
    for changes in ({}, {'area_percent':75}):
        auto = call('assembly.cargo', {'document':frame,'changes':{'frame_bag':changes}})
        assert not auto['ok'] and 'custom frame bag outline' in auto['errors'][0]['message']
    bag = call('assembly.cargo', {'document':frame,'changes':{'frame_bag':{'outline_mm':[[75,145],[145,275],[-10,280]]}}})
    assert bag['ok'], bag
    solved = call('assembly.solve', {'document':bag['result']['document']})
    assert solved['ok'], solved
    resolved = solved['result']['cargo']['frame_bag']
    assert 'down_tube' not in resolved['clearance']
    assert resolved['available_side_area_mm2'] is None
    assert resolved['generated_side_area_percent'] is None


def test_missing_down_tube_front_studies_fail_without_geometry():
    document = json.loads(NO_DOWN.read_text())
    mounted = native_runtime.run('assembly.front_end', {'document':document, 'changes':{
        'suspension':{'travel_mm':100, 'compression_mm':20}}})['document']
    for operation, extra in [('project.steering', {'analysis':'front'}), ('project.fork_travel', {})]:
        result = native_runtime.execute({'contract_version':1,'operation':operation,'payload':{'document':mounted,**extra}})
        assert not result['ok'] and 'result' not in result
        assert 'requires a present down tube' in result['errors'][0]['message']
    no_battery = native_runtime.run('project.power_unit', {'document':document, 'configuration':{'battery_mount':'none'}})
    assert 'down_tube' not in no_battery['clearance']['housing']
    with pytest.raises(native_runtime.NativeCoreError, match='down tube is absent'):
        native_runtime.run('project.power_unit', {'document':document, 'configuration':{'battery_mount':'downtube_outer'}})


@pytest.mark.asyncio
async def test_down_tube_edit_cli_mcp_and_reference_transaction(tmp_path):
    from bikecraft import reference_engine
    source = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    topology = json.loads(NO_DOWN.read_text())['topology']
    changes = {'topology':topology}
    request = {'contract_version':1,'operation':'project.geometry','payload':{'document':source,'changes':changes}}
    reference = reference_engine.execute(request)
    assert reference['ok'], reference
    env = {**os.environ, 'PYTHONPATH':str(FIXTURE.parents[1]/'src')}
    file = tmp_path/'road.json'
    file.write_text(json.dumps(source))
    cli = subprocess.run([sys.executable,'-m','bikecraft.cli','geometry',str(file),'--changes',json.dumps(changes)],
                         env=env,text=True,capture_output=True,check=True)
    document = json.loads(cli.stdout)
    assert document == reference['result']['document']
    assert document['geometry']['topology']['omit_down_tube'] is True
    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response = await session.call_tool('project_geometry', {'document':source,'changes':changes})
        assert not response.isError
        assert decode_result(response)['document'] == document
        removed = await session.call_tool('project_geometry', {'document':document,'changes':{'topology':None}})
        assert not removed.isError
        restored = decode_result(removed)['document']
        assert 'topology' not in restored['geometry']


@pytest.mark.parametrize('engine', ['reference','native'])
def test_down_tube_decal_and_cable_attachments_prevent_removal(engine):
    from bikecraft import reference_engine
    execute = reference_engine.execute if engine == 'reference' else native_runtime.execute
    def call(operation,payload):
        return execute({'contract_version':1,'operation':operation,'payload':payload})
    road = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    look = json.loads(Path('examples/appearance-study.json').read_text())
    for attach, payload in [('project.appearance',{'document':road,'appearance':look}),
                            ('assembly.cables',{'document':road,'changes':{'guides':[{'id':'cable','tube':'down_tube'}]}})]:
        made = call(attach,payload)
        assert made['ok'], made
        document = made['result']['document']
        original = copy.deepcopy(document)
        denied = call('project.geometry', {'document':document,'changes':{'topology':{'omit_down_tube':True}}})
        assert not denied['ok'] and 'down tube is absent' in denied['errors'][0]['message'], denied
        assert document == original
    absent = json.loads(NO_DOWN.read_text())
    rejected = call('project.appearance', {'document':absent,'appearance':look})
    assert not rejected['ok'] and 'down tube is absent' in rejected['errors'][0]['message'], rejected


def test_both_main_tubes_can_be_absent_without_inventing_material():
    document = json.loads(NO_DOWN.read_text())
    document['topology']['omit_top_tube'] = True
    for op in ('frame.solve','studio.preview','frame.workshop'):
        payload = {'document':document}
        if op == 'studio.preview': payload['view'] = 'side'
        result = native_runtime.run(op,payload)
        if op == 'frame.solve':
            assert 'top_tube' not in result['tubes'] and 'down_tube' not in result['tubes']
            assert {'top_head_joint','top_seat_joint','down_head_joint'} <= result['points'].keys()
        if op == 'frame.workshop':
            assert not {'top_tube','down_tube'} & {row['id'] for row in result['cutlist']['members']}


@pytest.mark.parametrize('engine', ['reference','native'])
def test_mounted_steering_does_not_include_absent_down_tube(engine):
    from bikecraft import reference_engine
    execute = reference_engine.execute if engine == 'reference' else native_runtime.execute
    def call(operation,payload):
        response = execute({'contract_version':1,'operation':operation,'payload':payload})
        assert response['ok'], response
        return response['result']
    frame = json.loads(NO_DOWN.read_text())
    mounted = call('assembly.front_end', {'document':frame})['document']
    report = call('project.steering', {'document':mounted,'analysis':'mounted',
        'mounted_clearance':{'include_frame_tubes':True,'left':{'hand_radius_mm':30}}})
    assert set(report['mounted_clearances']) == {'hand_left:top_tube','hand_left:head_tube'}


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_down_tube_cad_revision_removes_and_restores_body(tmp_path):
    raw = json.loads(NO_DOWN.read_text())
    removed = FrameSpec.model_validate(raw)
    original = FrameSpec.model_validate({**raw, 'topology':None})
    first = await build_frame(original, root=tmp_path)
    second = await build_frame(removed, root=tmp_path, source_bundle=Path(first['directory']))
    assert 'down_tube' in second['update_summary']['removed']
    assert 'top_tube' in second['update_summary']['preserved']
    result = await build_frame(original, root=tmp_path, source_bundle=Path(second['directory']))
    assert 'down_tube' in result['update_summary']['added']
    bodies = json.loads((Path(result['directory'])/'semantic-map.json').read_text())['bodies']
    assert 'down_tube' in bodies

REAR_HOST = FIXTURE.with_name('rear-chain-braced-study.json')


@pytest.mark.parametrize('fraction', [0, .35, 1])
def test_declared_straight_rear_chain_host_and_atomic_rejection(fraction):
    document = json.loads(REAR_HOST.read_text())
    document['topology']['extra_tubes'][0]['end']['fraction'] = fraction
    spec = FrameSpec.model_validate(document)
    py = solve(spec)
    native = native_runtime.run('frame.solve', {'document': document})
    stay = py['rear_triangle']['stays']['chain_left']['segments'][0]
    expected = [a + fraction * (b-a) for a,b in zip(stay['start_mm'],stay['end_mm'])]
    assert py['extra_tubes'][0]['end'] == pytest.approx(expected)
    assert native['extra_tubes'][0]['end'] == pytest.approx(expected)
    graph = native_runtime.run('frame.connectivity', {'document': document})
    assert any({link['a'], link['b']} == {'extra_tube_rinforzo-carro', 'rear_chain_left'}
               for link in graph['connections'])
    assert FrameSpec.model_validate_json(spec.model_dump_json()).topology == spec.topology
    missing = copy.deepcopy(document); missing.pop('rear_triangle')
    with pytest.raises(ValueError, match='requires a declared stay'):
        solve(FrameSpec.model_validate(missing))
    with pytest.raises(native_runtime.NativeCoreError, match='requires a declared stay'):
        native_runtime.run('frame.solve', {'document': missing})


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_declared_rear_host_actual_cad_roundtrip(tmp_path):
    spec = FrameSpec.model_validate_json(REAR_HOST.read_text())
    solved = ground_scene(solve(spec))[0]
    result = await build_frame(spec, root=tmp_path)
    folder = Path(result['directory'])
    bodies = json.loads((folder / 'semantic-map.json').read_text())['bodies']
    assert {'rear_chain_left','extra_tube_rinforzo_carro'} <= bodies.keys()
    measure = json.loads((folder / 'extra_tube_rinforzo_carro-measure.json').read_text())
    member = solved['extra_tubes'][0]
    start = [coordinate * .5 for coordinate in solved['points']['seat_top']]
    stay = solved['rear_triangle']['stays']['chain_left']['segments'][0]
    end = [a + .65*(b-a) for a,b in zip(stay['start_mm'], stay['end_mm'])]
    length = math.dist(start, end)
    assert measure['total']['volume_mm3'] == pytest.approx(math.pi*(8**2-7.2**2)*length, rel=.001)
    body, = measure['bodies']
    assert body['center_of_mass'] == pytest.approx([(a+b)/2 for a,b in zip(start,end)], abs=.001)
    for axis in range(3):
        radius_extent = 8*math.sqrt(1-((end[axis]-start[axis])/length)**2)
        assert body['bbox']['min'][axis] == pytest.approx(min(start[axis],end[axis])-radius_extent, abs=.01)
        assert body['bbox']['max'][axis] == pytest.approx(max(start[axis],end[axis])+radius_extent, abs=.01)
    assert member['end'] == pytest.approx(end)
    validation = json.loads((folder / 'validation.json').read_text())
    for key in ('native_roundtrip','step_roundtrip'):
        checks = validation[key]['body_checks']
        assert checks and all(check['closed'] and check['passed'] for check in checks)

@pytest.mark.asyncio
async def test_rear_host_edit_through_cli_and_mcp(tmp_path):
    from bikecraft.specifications import from_geometry
    raw = json.loads(REAR_HOST.read_text())
    topology = raw.pop('topology')
    fixture = from_geometry(FrameSpec.model_validate(raw), origin_format='legacy_v0.1').model_dump(mode='json', exclude_none=True)
    source = tmp_path / 'rear.json'
    source.write_text(json.dumps(fixture))
    changes = {'topology':topology}
    env = {**os.environ, 'PYTHONPATH':str(FIXTURE.parents[1]/'src')}
    cli = subprocess.run([sys.executable, '-m','bikecraft.cli','geometry',str(source),
                          '--changes',json.dumps(changes)],env=env,text=True,capture_output=True,check=True)
    expected = json.loads(cli.stdout)
    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response = await session.call_tool('project_geometry', {'document':fixture,'changes':changes})
        assert not response.isError
        assert decode_result(response)['document'] == expected
        rejected = await session.call_tool('core_execute', {'request':{
            'contract_version':1, 'operation':'project.geometry',
            'payload':{'document':expected, 'changes':{'rear_triangle':None}}}})
        assert not rejected.isError
        value = decode_result(rejected)
        assert not value['ok'] and 'result' not in value
        assert 'rear_chain_left requires a declared stay' in value['errors'][0]['message']

OPEN_BRANCHED = FIXTURE.with_name('open-branched-frame-study.json')


def test_open_branched_fixture_geometry_graph_drawing_and_cutlist():
    raw = json.loads(OPEN_BRANCHED.read_text())
    spec = FrameSpec.model_validate(raw)
    py = solve(spec)
    native = native_runtime.run('frame.solve', {'document':raw})
    for frame in (py, native):
        assert not {'top_tube','down_tube'} & frame['tubes'].keys()
        brace, beam = frame['extra_tubes']
        assert beam['start'] == pytest.approx([.7*x for x in frame['points']['seat_top']])
        h0, h1 = (frame['points'][key] for key in ('head_bottom','head_top'))
        assert beam['end'] == pytest.approx([a+.8*(b-a) for a,b in zip(h0,h1)])
        assert brace['start'] == pytest.approx([0,0,0])
        assert brace['end'] == pytest.approx([a+.45*(b-a) for a,b in zip(beam['start'],beam['end'])])
        for member in (brace, beam):
            length = math.dist(member['start'],member['end'])
            assert member['volume_mm3'] == pytest.approx(math.pi * member['wall_mm'] * (member['diameter_mm']-member['wall_mm']) * length)
    report = native_runtime.run('frame.connectivity', {'document':raw})
    assert any({'head_tube','bb_shell','seat_tube','extra_tube_montante-ramo','extra_tube_trave-principale'} <= set(group) for group in report['components'])
    assert any({row['a'],row['b']} == {'extra_tube_montante-ramo','extra_tube_trave-principale'} for row in report['connections'])
    for view in ('side','top'):
        svg = draw_frame(spec,view)
        assert 'data-extra-tube="montante-ramo"' in svg and 'data-extra-tube="trave-principale"' in svg
        assert 'data-tube="top_tube"' not in svg and 'data-tube="down_tube"' not in svg
    workshop = native_runtime.run('frame.workshop', {'document':raw})
    rows = {row['id'] for row in workshop['cutlist']['members']}
    assert {'extra_tube_montante-ramo','extra_tube_trave-principale'} <= rows
    assert not {'top_tube','down_tube'} & rows
    assert FrameSpec.model_validate_json(spec.model_dump_json()).topology == spec.topology
    plan = compile_frame(spec)
    assert all(command['params']['bodies'] for command in plan['commands'] if command['command'] == 'appearance.assign')


@pytest.mark.asyncio
async def test_open_branched_fixture_cli_mcp(tmp_path):
    env = {**os.environ,'PYTHONPATH':str(FIXTURE.parents[1]/'src')}
    cli = subprocess.run([sys.executable,'-m','bikecraft.cli','connectivity',str(OPEN_BRANCHED)],
                         env=env,text=True,capture_output=True,check=True)
    expected = json.loads(cli.stdout)
    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        raw = json.loads(OPEN_BRANCHED.read_text())
        from bikecraft.specifications import from_geometry
        doc = from_geometry(FrameSpec.model_validate(raw),origin_format='legacy_v0.1').model_dump(mode='json',exclude_none=True)
        result = await session.call_tool('frame_connectivity', {'document':doc})
        assert not result.isError
        assert decode_result(result) == expected
        edited = await session.call_tool('project_geometry', {'document':doc,'changes':{'reach':400}})
        assert not edited.isError
        document = decode_result(edited)['document']
        assert document['geometry']['topology'] == raw['topology']
        solved = await session.call_tool('core_execute', {'request':{'contract_version':1,'operation':'frame.solve','payload':{'document':document}}})
        assert not solved.isError and decode_result(solved)['ok']


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1',reason='Requires SolidCraft')
async def test_open_branched_fixture_cad_native_and_step(tmp_path):
    spec = FrameSpec.model_validate_json(OPEN_BRANCHED.read_text())
    frame = ground_scene(solve(spec))[0]
    study = await build_frame(spec,root=tmp_path)
    folder = Path(study['directory'])
    bodies = json.loads((folder/'semantic-map.json').read_text())['bodies']
    assert not {'top_tube','down_tube'} & bodies.keys()
    assert {'extra_tube_montante_ramo','extra_tube_trave_principale'} <= bodies.keys()
    for tube in frame['extra_tubes']:
        name = 'extra_tube_'+tube['id'].replace('-','_')
        measurement = json.loads((folder/(name+'-measure.json')).read_text())
        start,end=tube['start'],tube['end']
        length=math.dist(start,end)
        radius=tube['diameter_mm']/2
        assert measurement['total']['volume_mm3'] == pytest.approx(math.pi*tube['wall_mm']*(tube['diameter_mm']-tube['wall_mm'])*length,rel=.001)
        body, = measurement['bodies']
        assert body['center_of_mass'] == pytest.approx([(a+b)/2 for a,b in zip(start,end)],abs=.001)
        for axis in range(3):
            extent=radius*math.sqrt(1-((end[axis]-start[axis])/length)**2)
            assert body['bbox']['min'][axis] == pytest.approx(min(start[axis],end[axis])-extent,abs=.01)
            assert body['bbox']['max'][axis] == pytest.approx(max(start[axis],end[axis])+extent,abs=.01)
    validation = json.loads((folder/'validation.json').read_text())
    for kind in ('native_roundtrip','step_roundtrip'):
        checks=validation[kind]['body_checks']
        assert checks and all(check['closed'] and check['passed'] for check in checks)

MIXTE_REAR = FIXTURE.with_name('mixte-rear-stay-study.json')
CURVED_MIXTE = FIXTURE.with_name('mixte-curved-host-study.json')


def _declare_left_dropout(document):
    rear = document['rear_triangle']
    for role in ('chain_left','seat_left'):
        rear['stays'][role]['end_on_dropout'] = True
    return document


@pytest.mark.asyncio
async def test_declared_dropout_joins_only_same_side_plate_without_changing_geometry(tmp_path):
    legacy = json.loads(CURVED_MIXTE.read_text())
    raw = _declare_left_dropout(copy.deepcopy(legacy))
    before = native_runtime.run('frame.solve', {'document':legacy})
    after = native_runtime.run('frame.solve', {'document':raw})
    normalized = native_runtime.run('document.normalize', {'document':raw})['document']
    stays = normalized['geometry']['rear_triangle']['stays']
    assert stays['chain_left']['end_on_dropout'] is stays['seat_left']['end_on_dropout'] is True
    assert 'end_on_dropout' not in stays['chain_drive']
    edited = native_runtime.run('project.geometry', {'document':normalized,
        'changes':{'reach':normalized['geometry']['reach'] + 5}})['document']
    assert edited['geometry']['rear_triangle']['stays'] == stays
    assert after['rear_triangle'] == before['rear_triangle']
    assert after['extra_tubes'] == before['extra_tubes']
    reference = solve(FrameSpec.model_validate(raw))
    assert reference['rear_triangle']['stays']['chain_left']['end_mm'] == pytest.approx(
        before['rear_triangle']['stays']['chain_left']['end_mm'])
    graph = native_runtime.run('frame.connectivity', {'document':raw})
    baseline = native_runtime.run('frame.connectivity', {'document':legacy})
    assert graph['anchors'] == baseline['anchors']
    added = [link for link in graph['connections'] if link not in baseline['connections']]
    assert len(added) == 2 and all(link['basis'] == 'declared_dropout_endpoint' for link in added)
    assert [{link['a'],link['b']} for link in added] == [
        {'rear_chain_left','rear_dropout_left'}, {'rear_seat_left','rear_dropout_left'},
    ]
    assert any({'rear_chain_left','rear_seat_left','rear_dropout_left'} <= set(group)
               and 'rear_dropout_drive' not in group for group in graph['components'])
    assert any(group == ['rear_dropout_drive'] for group in graph['components'])

    source = tmp_path/'mixte.json'
    source.write_text(json.dumps(raw))
    env = {**os.environ,'PYTHONPATH':str(FIXTURE.parents[1]/'src')}
    cli = json.loads(subprocess.check_output([
        sys.executable,'-m','bikecraft.cli','connectivity',str(source),
    ], env=env, text=True))
    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        mcp = await session.call_tool('frame_connectivity', {'document':raw})
        assert not mcp.isError
        assert decode_result(mcp) == cli == graph


@pytest.mark.parametrize('scenario', ['outside','bore','hood_only','slider','recess'])
def test_declared_dropout_endpoint_rejects_unsupported_edits_atomically(scenario):
    from bikecraft.specifications import from_geometry
    raw = _declare_left_dropout(json.loads(CURVED_MIXTE.read_text()))
    document = from_geometry(FrameSpec.model_validate(raw)).model_dump(mode='json')
    original = copy.deepcopy(document)
    rear = copy.deepcopy(document['geometry']['rear_triangle'])
    stay = rear['stays']['chain_left']
    if scenario in ('outside','hood_only'):
        stay['end_offset_mm'][0] = 30
        if scenario == 'hood_only':
            rear['dropouts']['hoods'] = {'left':dict(diameter_mm=16, center_x_mm=30,
                center_z_mm=0, inward_limit_mm=0, outward_limit_mm=8)}
            legacy = copy.deepcopy(rear)
            legacy['stays']['chain_left'].pop('end_on_dropout')
            FrameSpec.model_validate({**raw,'rear_triangle':legacy})
    elif scenario == 'bore':
        stay['end_offset_mm'][0] = 0
    elif scenario == 'slider':
        rear['dropouts']['mode'] = 'slider'
    else:
        rear['dropouts']['hub_seat_diameter_mm'] = 15
    message = 'axle slot' if scenario == 'bore' else 'Declared dropout endpoint requires a fixed plate'
    with pytest.raises(ValueError,match=message):
        FrameSpec.model_validate({**raw,'rear_triangle':rear})
    with pytest.raises(native_runtime.NativeCoreError,match=message):
        native_runtime.run('project.geometry', {'document':document,'changes':{'rear_triangle':rear}})
    assert document == original


@pytest.mark.parametrize('stay', ['chain_left', 'chain_drive', 'seat_left', 'seat_drive'])
@pytest.mark.parametrize('fraction', [0, .37, 1])
def test_declared_straight_stay_hosts_follow_member_and_reject_changes(stay, fraction):
    raw = json.loads(MIXTE_REAR.read_text())
    raw['topology']['extra_tubes'] = raw['topology']['extra_tubes'][:1]
    raw['topology']['extra_tubes'][0]['end'] = {'tube':'rear_'+stay, 'fraction':fraction}
    frame = solve(FrameSpec.model_validate(raw))
    native = native_runtime.run('frame.solve', {'document':raw})
    segment = frame['rear_triangle']['stays'][stay]['segments'][0]
    expected = [a + fraction*(b-a) for a,b in zip(segment['start_mm'],segment['end_mm'])]
    assert frame['extra_tubes'][0]['end'] == pytest.approx(expected)
    assert native['extra_tubes'][0]['end'] == pytest.approx(expected)
    graph = native_runtime.run('frame.connectivity', {'document':raw})
    assert any({edge['a'],edge['b']} == {'extra_tube_longherone-left','rear_'+stay} for edge in graph['connections'])
    invalid = copy.deepcopy(raw)
    invalid.pop('rear_triangle')
    with pytest.raises(ValueError,match='requires a declared stay'):
        solve(FrameSpec.model_validate(invalid))
    with pytest.raises(native_runtime.NativeCoreError,match='requires a declared stay'):
        native_runtime.run('frame.solve', {'document':invalid})


def _arc_station(stay, fraction):
    station = stay['length_mm'] * fraction
    arc = next(piece for piece in stay['segments'] if piece['kind'] == 'arc' and piece['s0_mm'] < station < piece['s1_mm'])
    center = arc['center_mm']
    x,y,z = [p-c for p,c in zip(arc['start_mm'],center)]
    nx,ny,nz = arc['normal']
    angle = (station-arc['s0_mm'])/arc['radius_mm']
    cross = [ny*z-nz*y,nz*x-nx*z,nx*y-ny*x]
    return [c + r*math.cos(angle) + q*math.sin(angle) for c,r,q in zip(center,(x,y,z),cross)]


@pytest.mark.parametrize('stay', ['chain_left', 'chain_drive', 'seat_left', 'seat_drive'])
def test_rear_stay_host_edit_follows_bend_and_rejects_removal_atomically(stay):
    from bikecraft.specifications import from_geometry
    # Bend the stay from the opened document, including its migrated clamp clearance.
    raw = FrameSpec.model_validate_json(MIXTE_REAR.read_text()).model_dump(mode='json', exclude_none=True)
    raw['topology']['extra_tubes'] = raw['topology']['extra_tubes'][:1]
    rear = copy.deepcopy(raw['rear_triangle'])
    rear['stays'][stay]['bends'] = [{'fraction':.5,'offset_y_mm':10,'offset_z_mm':14,'radius_mm':60}]
    raw['topology']['extra_tubes'][0]['end'] = {'tube':'rear_'+stay,'fraction':.5}
    curved = solve(FrameSpec.model_validate({**raw, 'rear_triangle':rear}))
    resolved_stay = curved['rear_triangle']['stays'][stay]
    arc = next(piece for piece in resolved_stay['segments'] if piece['kind'] == 'arc')
    fraction = (arc['s0_mm'] + arc['s1_mm']) / (2*resolved_stay['length_mm'])
    raw['topology']['extra_tubes'][0]['end']['fraction'] = fraction
    document = from_geometry(FrameSpec.model_validate(raw), origin_format='legacy_v0.1').model_dump(mode='json',exclude_none=True)
    before = copy.deepcopy(document)
    changed = native_runtime.run('project.geometry', {'document':document,'changes':{'rear_triangle':rear}})['document']
    native = native_runtime.run('frame.solve', {'document':changed})
    expected = _arc_station(resolved_stay, fraction)
    assert native['extra_tubes'][0]['end'] == pytest.approx(expected, abs=1e-8)
    raw['rear_triangle'] = rear
    assert solve(FrameSpec.model_validate(raw))['extra_tubes'][0]['end'] == pytest.approx(expected, abs=1e-8)
    with pytest.raises(native_runtime.NativeCoreError,match='requires a declared stay'):
        native_runtime.run('project.geometry', {'document':changed,'changes':{'rear_triangle':None}})
    assert document == before


@pytest.mark.asyncio
async def test_curved_mixte_hosted_joint_cli_mcp(tmp_path):
    fixture = CURVED_MIXTE
    raw = json.loads(fixture.read_text())
    frame = solve(FrameSpec.model_validate(raw))
    expected = _arc_station(frame['rear_triangle']['stays']['chain_left'], .5)
    env = {**os.environ, 'PYTHONPATH':str(FIXTURE.parents[1]/'src')}
    cli = json.loads(subprocess.check_output([
        sys.executable,'-m','bikecraft.cli','solve',str(fixture),
    ], env=env, text=True))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (rx,tx):
        async with ClientSession(rx,tx) as session:
            await session.initialize()
            report = decode_result(await session.call_tool('frame_solve',{'spec':raw}))
    for solved in (frame,cli,report):
        members = {member['id']:member for member in solved['extra_tubes']}
        for member in ('longherone-left','cross-left'):
            assert members[member]['end'] == pytest.approx(expected, abs=1e-8)
    graph = native_runtime.run('frame.connectivity', {'document':raw})
    assert any({link['a'],link['b']} == {'extra_tube_cross-left','rear_chain_left'}
               and link['basis'] == 'declared_hosted_joint:joint:mixte-left' for link in graph['connections'])


@pytest.mark.asyncio
async def test_mixte_two_sided_stay_hosts_cli_mcp_atomic(tmp_path):
    from bikecraft.specifications import from_geometry
    raw = json.loads(MIXTE_REAR.read_text()); topology = raw.pop('topology')
    document = from_geometry(FrameSpec.model_validate(raw), origin_format='legacy_v0.1').model_dump(mode='json',exclude_none=True)
    source=tmp_path/'frame.json'; source.write_text(json.dumps(document))
    env={**os.environ,'PYTHONPATH':str(FIXTURE.parents[1]/'src')}
    cli=subprocess.run([sys.executable,'-m','bikecraft.cli','geometry',str(source),'--changes',json.dumps({'topology':topology})],env=env,text=True,capture_output=True,check=True)
    expected=json.loads(cli.stdout)
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response=await session.call_tool('project_geometry',{'document':document,'changes':{'topology':topology}})
        assert not response.isError and decode_result(response)['document'] == expected
        bad=await session.call_tool('core_execute',{'request':{'contract_version':1,'operation':'project.geometry','payload':{'document':expected,'changes':{'rear_triangle':None}}}})
        assert not bad.isError and not decode_result(bad)['ok'] and 'result' not in decode_result(bad)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1',reason='Requires SolidCraft')
@pytest.mark.parametrize('fixture', [MIXTE_REAR, CURVED_MIXTE], ids=['straight','curved'])
async def test_mixte_two_sided_stay_hosts_cad_step(tmp_path, fixture):
    raw = json.loads(fixture.read_text())
    if fixture == CURVED_MIXTE:
        _declare_left_dropout(raw)
    spec=FrameSpec.model_validate(raw); frame=ground_scene(solve(spec))[0]
    study=await build_frame(spec,root=tmp_path); folder=Path(study['directory'])
    bodies=json.loads((folder/'semantic-map.json').read_text())['bodies']
    assert {'rear_chain_left','rear_chain_drive','extra_tube_longherone_left','extra_tube_longherone_drive',
            'rear_dropout_left','rear_dropout_drive'} <= bodies.keys()
    for tube in frame['extra_tubes']:
        name='extra_tube_'+tube['id'].replace('-','_')
        measure=json.loads((folder/(name+'-measure.json')).read_text())
        start,end=tube['start'],tube['end']; length=math.dist(start,end); radius=tube['diameter_mm']/2
        assert measure['total']['volume_mm3'] == pytest.approx(math.pi*tube['wall_mm']*(tube['diameter_mm']-tube['wall_mm'])*length,rel=.001)
        body,=measure['bodies']; assert body['center_of_mass'] == pytest.approx([(a+b)/2 for a,b in zip(start,end)],abs=.001)
        for axis in range(3):
            extent=radius*math.sqrt(1-((end[axis]-start[axis])/length)**2)
            assert body['bbox']['min'][axis] == pytest.approx(min(start[axis],end[axis])-extent,abs=.01)
            assert body['bbox']['max'][axis] == pytest.approx(max(start[axis],end[axis])+extent,abs=.01)
    validation=json.loads((folder/'validation.json').read_text())
    for kind in ('native_roundtrip','step_roundtrip'):
        assert validation[kind]['body_checks'] and all(c['closed'] and c['passed'] for c in validation[kind]['body_checks'])

NOMINAL_LOOP = FIXTURE.with_name('nominal-joint-loop-study.json')


def test_nominal_joint_loop_geometry_connectivity_and_legacy():
    raw=json.loads(NOMINAL_LOOP.read_text()); spec=FrameSpec.model_validate(raw)
    py=solve(spec); native=native_runtime.run('frame.solve',{'document':raw})
    expected=[([180,0,320],[300,80,250]),([300,80,250],[200,-80,180]),([200,-80,180],[180,0,320])]
    for member,(start,end) in zip(py['extra_tubes'],expected):
        assert member['start'] == pytest.approx(start) and member['end'] == pytest.approx(end)
    for left,right in zip(native['extra_tubes'],py['extra_tubes']):
        assert left['id'] == right['id']
        for key in ('start','end','length_mm','volume_mm3'):
            assert left[key] == pytest.approx(right[key])
    graph=native_runtime.run('frame.connectivity',{'document':raw})
    for a,b in [('ab','bc'),('bc','ca'),('ca','ab')]:
        assert any({edge['a'],edge['b']} == {'extra_tube_'+a,'extra_tube_'+b} and edge['basis'].startswith('declared_nominal_joint:') for edge in graph['connections'])
    assert FrameSpec.model_validate_json(spec.model_dump_json()).topology == spec.topology
    old=FrameSpec.model_validate_json(FIXTURE.read_text()).model_dump(mode='json',exclude_none=True)
    assert 'joints' not in old['topology']


def test_distinct_coincident_nominal_joints_do_not_infer_connection():
    raw=json.loads(NOMINAL_LOOP.read_text())
    raw['topology']['joints']=[{'id':'a','position_mm':[180,0,320]},
                               {'id':'b','position_mm':[180,0,320]},
                               {'id':'unused','position_mm':[250,0,250]}]
    raw['topology']['extra_tubes']=[
        {'id':'one','start':{'tube':'seat_tube','fraction':.5},'end':{'tube':'joint:a','fraction':0},'diameter_mm':20,'wall_mm':1},
        {'id':'two','start':{'tube':'head_tube','fraction':.5},'end':{'tube':'joint:b','fraction':0},'diameter_mm':20,'wall_mm':1}]
    graph=native_runtime.run('frame.connectivity',{'document':raw})
    assert graph['status'] == 'nominal_disconnected'
    assert not any({edge['a'],edge['b']} == {'extra_tube_one','extra_tube_two'} for edge in graph['connections'])


@pytest.mark.parametrize('kind',['missing','fraction','duplicate','out-of-bounds','coincident','boolean','string'])
def test_nominal_joints_reject_invalid_without_mutation(kind):
    raw=json.loads(NOMINAL_LOOP.read_text()); invalid=copy.deepcopy(raw)
    topology=invalid['topology']
    if kind == 'missing': topology['joints'].pop(0)
    elif kind == 'fraction': topology['extra_tubes'][0]['start']['fraction']=.1
    elif kind == 'duplicate': topology['joints'].append(copy.deepcopy(topology['joints'][0]))
    elif kind == 'out-of-bounds': topology['joints'][0]['position_mm'][0]=10001
    elif kind == 'boolean': topology['joints'][0]['position_mm'][0]=True
    elif kind == 'string': topology['joints'][0]['position_mm'][0]='180'
    else: topology['joints'][0]['position_mm']=topology['joints'][1]['position_mm'][:]
    before=copy.deepcopy(invalid)
    with pytest.raises(ValueError): solve(FrameSpec.model_validate(invalid))
    with pytest.raises(native_runtime.NativeCoreError): native_runtime.run('frame.solve',{'document':invalid})
    assert invalid == before


@pytest.mark.asyncio
async def test_nominal_joint_loop_cli_mcp_atomic(tmp_path):
    from bikecraft.specifications import from_geometry
    raw=json.loads(NOMINAL_LOOP.read_text()); topology=raw.pop('topology')
    document=from_geometry(FrameSpec.model_validate(raw),origin_format='legacy_v0.1').model_dump(mode='json',exclude_none=True)
    source=tmp_path/'frame.json';source.write_text(json.dumps(document))
    env={**os.environ,'PYTHONPATH':str(FIXTURE.parents[1]/'src')}
    cli=subprocess.run([sys.executable,'-m','bikecraft.cli','geometry',str(source),'--changes',json.dumps({'topology':topology})],env=env,text=True,capture_output=True,check=True)
    expected=json.loads(cli.stdout)
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response=await session.call_tool('project_geometry',{'document':document,'changes':{'topology':topology}})
        assert not response.isError and decode_result(response)['document'] == expected
        bad=copy.deepcopy(topology); bad['joints'].pop()
        rejected=await session.call_tool('core_execute',{'request':{'contract_version':1,'operation':'project.geometry','payload':{'document':expected,'changes':{'topology':bad}}}})
        assert not rejected.isError and not decode_result(rejected)['ok'] and 'result' not in decode_result(rejected)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1',reason='Requires SolidCraft')
async def test_nominal_joint_loop_cad_native_step(tmp_path):
    spec=FrameSpec.model_validate_json(NOMINAL_LOOP.read_text()); frame=ground_scene(solve(spec))[0]
    result=await build_frame(spec,root=tmp_path); folder=Path(result['directory'])
    bodies=json.loads((folder/'semantic-map.json').read_text())['bodies']
    for tube in frame['extra_tubes']:
        name='extra_tube_'+tube['id']; assert name in bodies
        measure=json.loads((folder/(name+'-measure.json')).read_text())
        start,end=tube['start'],tube['end'];length=math.dist(start,end);r=tube['diameter_mm']/2
        assert measure['total']['volume_mm3'] == pytest.approx(math.pi*tube['wall_mm']*(tube['diameter_mm']-tube['wall_mm'])*length,rel=.001)
        body,=measure['bodies']; assert body['center_of_mass'] == pytest.approx([(a+b)/2 for a,b in zip(start,end)],abs=.001)
        for axis in range(3):
            extent=r*math.sqrt(1-((end[axis]-start[axis])/length)**2)
            assert body['bbox']['min'][axis] == pytest.approx(min(start[axis],end[axis])-extent,abs=.01)
            assert body['bbox']['max'][axis] == pytest.approx(max(start[axis],end[axis])+extent,abs=.01)
    validation=json.loads((folder/'validation.json').read_text())
    for key in ('native_roundtrip','step_roundtrip'):
        assert validation[key]['body_checks'] and all(x['closed'] and x['passed'] for x in validation[key]['body_checks'])
