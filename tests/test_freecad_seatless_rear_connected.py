"""Seat-tube-less frame whose rear triangle is nominally connected by declarations only.

Every link comes from a declared flag: ``start_host`` on ``bb_shell`` for the
chain stays, ``start_host`` on ``beam-base`` for the seat stays and
``end_on_dropout`` for the four fixed plates. Nothing is inferred from contact
or from datums, no seat tube is created, and no weld, joint shaping or
strength is claimed.
"""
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
from bikecraft.freecad_export import build_freecad, build_freecad_step
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.models import FrameSpec
from bikecraft.rear_triangle_cad import expected_bodies
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
CONNECTED = ROOT / 'examples/seat-tube-less-rear-connected-study.json'
HOSTED = ROOT / 'examples/seat-tube-less-rear-hosted-study.json'
FREE = ROOT / 'examples/seat-tube-less-rear-study.json'
FRAME_NAMES = {'head_tube', 'bb_shell', 'down_tube', 'extra_beam_base', 'extra_brace'}
REAR_NAMES = {'rear_chain_drive', 'rear_chain_left', 'rear_seat_drive', 'rear_seat_left',
              'rear_dropout_left', 'rear_dropout_drive'}
SIDES = {'left': 'rear_dropout_left', 'drive': 'rear_dropout_drive'}


def connected():
    return json.loads(CONNECTED.read_text())


def lerp(a, b, t):
    return [x + (y - x) * t for x, y in zip(a, b)]


def test_effective_geometry_matches_every_declared_attachment():
    document = connected()
    before = CONNECTED.read_text()
    resolved = native_runtime.run('frame.connectivity_geometry', {'document': document})
    stays = resolved['rear_triangle']['stays']
    declared = document['geometry']['rear_triangle']['stays']
    bb, beam = resolved['points']['bb'], next(t for t in resolved['extra_tubes'] if t['id'] == 'beam-base')
    plan = make_freecad_plan(document)
    bodies = {body['name']: body for body in plan['bodies']}
    assert plan['profile'] == 'seat-tube-less-frame-explicit-rear-v1'
    assert set(bodies) == FRAME_NAMES | REAR_NAMES and 'seat_tube' not in bodies
    shell_width = document['geometry']['bb_width']
    for role, stay in declared.items():
        segment = stays[role]['segments'][0]
        fraction = stay['start_host']['fraction']
        if role.startswith('chain_'):
            # On the bb_shell axis: along Y through the bottom bracket, within the shell width.
            assert stay['start_host']['tube'] == 'bb_shell'
            expected = [bb[0], shell_width * (fraction - .5), bb[2]]
            assert abs(expected[1]) < shell_width / 2
        else:
            expected = lerp(beam['start'], beam['end'], fraction)
        assert segment['start_mm'] == pytest.approx(expected, abs=1e-9)
        body = bodies['rear_' + role]
        assert body['start'] == segment['start_mm'] and body['end'] == segment['end_mm']
        side = 'left' if role.endswith('left') else 'drive'
        plate = bodies[SIDES[side]]
        assert segment['end_mm'] == pytest.approx(
            [a + b for a, b in zip(plate['origin'], stay['end_offset_mm'])], abs=1e-9)
    assert CONNECTED.read_text() == before


def test_graph_is_connected_only_through_declared_links():
    report = native_runtime.run('frame.connectivity', {'document': connected()})
    free = native_runtime.run('frame.connectivity', {'document': json.loads(FREE.read_text())})
    assert report['status'] == 'nominal_connected' and len(report['components']) == 1
    declared = sorted((c['basis'], *sorted((c['a'], c['b']))) for c in report['connections']
                      if c['basis'] in ('declared_stay_start_host', 'declared_dropout_endpoint'))
    assert declared == sorted([
        ('declared_stay_start_host', 'bb_shell', 'rear_chain_drive'),
        ('declared_stay_start_host', 'bb_shell', 'rear_chain_left'),
        ('declared_stay_start_host', 'extra_tube_beam-base', 'rear_seat_drive'),
        ('declared_stay_start_host', 'extra_tube_beam-base', 'rear_seat_left'),
        ('declared_dropout_endpoint', 'rear_chain_drive', 'rear_dropout_drive'),
        ('declared_dropout_endpoint', 'rear_chain_left', 'rear_dropout_left'),
        ('declared_dropout_endpoint', 'rear_dropout_drive', 'rear_seat_drive'),
        ('declared_dropout_endpoint', 'rear_dropout_left', 'rear_seat_left'),
    ])
    # Everything else is the unchanged frame graph: no link comes from contact or a datum.
    others = [c for c in report['connections']
              if c['basis'] not in ('declared_stay_start_host', 'declared_dropout_endpoint')]
    assert others == free['connections'] == [c for c in free['connections']]
    anchors = {(a['member'], a['endpoint']): a for a in report['anchors']}
    for role in ('rear_chain_left', 'rear_chain_drive', 'rear_seat_left', 'rear_seat_drive'):
        assert anchors[(role, 'start')]['host_kind'] == 'modeled_member'
    assert anchors[('rear_chain_left', 'start')]['host'] == 'bb_shell'
    assert anchors[('rear_seat_left', 'start')]['host'] == 'extra_tube_beam-base'


def test_each_declaration_is_what_connects_its_member():
    base = connected()

    def components(edit):
        document = json.loads(json.dumps(base))
        edit(document['geometry']['rear_triangle']['stays'])
        report = native_runtime.run('frame.connectivity', {'document': document})
        frame = next(c for c in report['components'] if 'bb_shell' in c)
        return report, set(frame)

    # Removing both flags and the host of one side isolates that side's stays and plate.
    def cut_left(stays):
        for role in ('chain_left', 'seat_left'):
            stays[role].pop('end_on_dropout')
        for role in ('chain_left', 'seat_left'):
            stays[role].pop('start_host')
            stays[role]['start_offset_mm'] = [5, 14.3, -20] if role.startswith('seat') else [-15, 26, 0]

    report, frame = components(cut_left)
    assert report['status'] == 'nominal_disconnected'
    assert not frame & {'rear_chain_left', 'rear_seat_left', 'rear_dropout_left'}
    assert {'rear_chain_drive', 'rear_seat_drive', 'rear_dropout_drive'} <= frame
    # The chain host alone keeps the chain stay in the frame when its plate flag is removed.
    report, frame = components(lambda stays: stays['chain_left'].pop('end_on_dropout'))
    assert 'rear_chain_left' in frame
    # And the plate flag alone does not attach it to bb_shell.
    def plate_only(stays):
        stays['chain_left'].pop('start_host')
        stays['chain_left']['start_offset_mm'] = [-15, 26, 0]
    report, frame = components(plate_only)
    assert not any(c['basis'] == 'declared_stay_start_host' and 'rear_chain_left' in (c['a'], c['b'])
                   for c in report['connections'])


def test_datum_only_cases_are_preserved():
    hosted = native_runtime.run('frame.connectivity', {'document': json.loads(HOSTED.read_text())})
    free = native_runtime.run('frame.connectivity', {'document': json.loads(FREE.read_text())})
    assert hosted['status'] == free['status'] == 'nominal_disconnected'
    for report in (hosted, free):
        for chain in ('rear_chain_left', 'rear_chain_drive'):
            start = next(a for a in report['anchors'] if a['member'] == chain and a['endpoint'] == 'start')
            assert start['host'] == 'bb' and start['host_kind'] == 'abstract_datum'


@pytest.mark.parametrize('edit,native_reason,python_reason', [
    (lambda stay: stay.update(start_host={'tube': 'bb_shell', 'fraction': 1.2}), 'Invalid stay start host', 'less than or equal to 1'),
    (lambda stay: stay.update(start_offset_mm=[0, 1, 0]), 'zero start offset', 'zero start offset'),
    (lambda stay: stay.update(start_host={'tube': 'rear_seat_left', 'fraction': .5}), 'only on bb_shell', 'only on bb_shell'),
    (lambda stay: stay.update(start_host={'tube': 'bb_shell', 'fraction': .5, 'extra': 1}), None, None),
])
def test_chain_hosts_keep_their_constraints(edit, native_reason, python_reason):
    document = connected()
    edit(document['geometry']['rear_triangle']['stays']['chain_left'])
    with pytest.raises(native_runtime.NativeCoreError) as native:
        native_runtime.run('frame.connectivity_geometry', {'document': document})
    with pytest.raises(ValueError) as python:
        FrameSpec(**document['geometry'])
    if native_reason:
        assert native_reason in str(native.value) and python_reason in str(python.value)


def test_a_chain_host_needs_a_seat_tube_less_topology():
    document = json.loads((ROOT / 'examples/mixte-rear-stay-study.json').read_text())
    stay = document['rear_triangle']['stays']['chain_left']
    stay.update(start_host={'tube': 'bb_shell', 'fraction': .85}, start_offset_mm=[0, 0, 0])
    with pytest.raises(native_runtime.NativeCoreError, match='requires a seat-tube-less topology'):
        native_runtime.run('document.normalize', {'document': document})


def test_other_operations_stay_guarded():
    document = connected()
    for operation in ('frame.solve', 'frame.interfaces', 'project.fit'):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.run(operation, {'document': document})
    with pytest.raises(ValueError, match='Seat-tube-less'):
        native_runtime.preview(document)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_connected_rear_fcstd_and_step_reopen(tmp_path):
    document = connected()
    resolved = native_runtime.run('frame.connectivity_geometry', {'document': document})
    native = build_freecad(document, tmp_path / 'connected.FCStd')
    assert set(native['bodies']) == FRAME_NAMES | REAR_NAMES and 'seat_tube' not in native['bodies']
    for name, expected in expected_bodies(resolved['rear_triangle']).items():
        actual = native['bodies'][name]
        assert actual['volume_mm3'] == pytest.approx(expected['volume_mm3'], rel=1e-6)
        for measured, key in zip(actual['bbox_mm'], ('min', 'max')):
            assert measured == pytest.approx(expected['bbox'][key], abs=1e-6)
    # Each reopened stay body contains its declared start point in its bounding box.
    for role in ('chain_left', 'chain_drive', 'seat_left', 'seat_drive'):
        point = resolved['rear_triangle']['stays'][role]['segments'][0]['start_mm']
        low, high = native['bodies']['rear_' + role]['bbox_mm']
        assert all(l - 1e-6 <= p <= h + 1e-6 for l, p, h in zip(low, point, high))
    step = build_freecad_step(document, tmp_path / 'connected.step')
    assert step['solid_count'] == step['validated_bodies'] == 11
    assert step['matching'] == 'geometry_multiset'
    assert step['sha256'] == hashlib.sha256((tmp_path / 'connected.step').read_bytes()).hexdigest()


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_connected_rear_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(CONNECTED),
         str(tmp_path / 'cli.FCStd')], env=env, text=True, timeout=120))
    assert set(report['bodies']) == FRAME_NAMES | REAR_NAMES
    step = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(CONNECTED),
         str(tmp_path / 'cli.step')], env=env, text=True, timeout=120))
    assert step['solid_count'] == 11
    connectivity = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'connectivity', str(CONNECTED)],
        env=env, text=True, timeout=60))
    assert connectivity['status'] == 'nominal_connected'
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': connected()})
        assert not reply.isError and set(decode_result(reply)['bodies']) == set(report['bodies'])
        step_reply = await session.call_tool('freecad_step', {'document': connected()})
        assert not step_reply.isError and decode_result(step_reply)['solid_count'] == 11
        graph = await session.call_tool('frame_connectivity', {'document': connected()})
        assert not graph.isError and decode_result(graph)['status'] == 'nominal_connected'
