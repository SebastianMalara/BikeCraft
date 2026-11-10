"""CAD parity for the hosted beam and mixte fixtures already in the matrix."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.beam_study import load_beam_document
from bikecraft.freecad_export import build_freecad, build_freecad_step
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
BEAM = ROOT / 'examples/beam-hosted-joint-study.json'
MIXTE = ROOT / 'examples/mixte-hosted-joint-study.json'
CURVED = ROOT / 'examples/mixte-curved-host-study.json'


def document(path):
    return json.loads(path.read_text())


def test_beam_hosted_inventory_and_resolved_endpoints():
    doc = document(BEAM)
    _, beam = load_beam_document(doc)
    plan = make_freecad_plan(doc)
    assert plan['profile'] == 'explicit-beam-graph-rear-v1'
    assert len(plan['bodies']) == 9
    names = {body['name'] for body in plan['bodies']}
    assert names == set(beam['modeled_bodies']) - {'beam_rear_axle'}
    assert 'beam_rear_axle' not in names
    by_name = {body['name']: body for body in plan['bodies']}
    for member in beam['members']:
        body = by_name['extra_tube_' + member['id'].replace('-', '_')]
        assert body['start'] == member['start']
        assert body['end'] == member['end']


def test_mixte_hosted_inventory_and_resolved_endpoints():
    doc = document(MIXTE)
    plan = make_freecad_plan(doc)
    assert plan['profile'] == 'frame'
    assert len(plan['bodies']) == 13
    names = {body['name'] for body in plan['bodies']}
    assert {'extra_longherone-left', 'extra_longherone-drive', 'extra_cross-left',
            'rear_chain_left', 'rear_chain_drive', 'rear_seat_left', 'rear_seat_drive',
            'rear_dropout_left', 'rear_dropout_drive'} == names & {
                'extra_longherone-left', 'extra_longherone-drive', 'extra_cross-left',
                'rear_chain_left', 'rear_chain_drive', 'rear_seat_left', 'rear_seat_drive',
                'rear_dropout_left', 'rear_dropout_drive'}
    solved = native_runtime.run('frame.solve', {'document': doc})
    by_name = {body['name']: body for body in plan['bodies']}
    for member in solved['extra_tubes']:
        body = by_name['extra_' + member['id']]
        assert body['start'] == member['start']
        assert body['end'] == member['end']
    for side in ('left', 'drive'):
        stay = solved['rear_triangle']['stays']['chain_' + side]
        body = by_name['rear_chain_' + side]
        assert body['start'] == stay['start_mm']
        assert body['end'] == stay['end_mm']


def test_curved_rear_host_is_rejected_with_a_reproducible_reason():
    doc = document(CURVED)
    solved = native_runtime.run('frame.solve', {'document': doc})
    assert any(segment['kind'] == 'arc'
               for segment in solved['rear_triangle']['stays']['chain_left']['segments'])
    with pytest.raises(ValueError, match='four straight round stays'):
        make_freecad_plan(doc)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_hosted_beam_and_mixte_fcstd_step(tmp_path):
    for label, path, count, profile in (
            ('beam', BEAM, 9, 'explicit-beam-graph-rear-v1'),
            ('mixte', MIXTE, 13, 'frame')):
        doc = document(path)
        native = build_freecad(doc, tmp_path / f'{label}.FCStd')
        assert native['profile'] == profile and len(native['bodies']) == count
        step = build_freecad_step(doc, tmp_path / f'{label}.step')
        assert step['solid_count'] == step['validated_bodies'] == count
        assert step['matching'] == 'geometry_multiset'
        assert step['sha256'] == hashlib.sha256((tmp_path / f'{label}.step').read_bytes()).hexdigest()
    with pytest.raises(ValueError, match='four straight round stays'):
        build_freecad(document(CURVED), tmp_path / 'curved.FCStd')
    assert not (tmp_path / 'curved.FCStd').exists()


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_hosted_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    for label, path, count in (('beam', BEAM, 9), ('mixte', MIXTE, 13)):
        report = json.loads(subprocess.check_output(
            [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(path),
             str(tmp_path / f'{label}.FCStd')], env=env, text=True, timeout=120))
        assert len(report['bodies']) == count
        step = json.loads(subprocess.check_output(
            [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(path),
             str(tmp_path / f'{label}.step')], env=env, text=True, timeout=120))
        assert step['solid_count'] == count
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for path, count in ((BEAM, 9), (MIXTE, 13)):
            reply = await session.call_tool('freecad_build', {'document': document(path)})
            assert not reply.isError and len(decode_result(reply)['bodies']) == count
            step_reply = await session.call_tool('freecad_step', {'document': document(path)})
            assert not step_reply.isError and decode_result(step_reply)['solid_count'] == count
