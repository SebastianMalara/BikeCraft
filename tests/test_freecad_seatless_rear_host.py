"""Seat stays of a seat-tube-less frame attached to a declared member.

Without ``start_host`` the stay start stays an offset from the abstract
``seat_top`` datum and no graph link exists. With it, the start is the axis
point of a supported modeled member, the graph records a nominal link, and no
seat tube is invented.
"""
import copy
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
HOSTED = ROOT / 'examples/seat-tube-less-rear-hosted-study.json'
FREE = ROOT / 'examples/seat-tube-less-rear-study.json'
MIXTE = ROOT / 'examples/mixte-rear-stay-study.json'
FRAME_NAMES = {'head_tube', 'bb_shell', 'down_tube', 'extra_beam_base', 'extra_brace'}
REAR_NAMES = {'rear_chain_drive', 'rear_chain_left', 'rear_seat_drive', 'rear_seat_left',
              'rear_dropout_left', 'rear_dropout_drive'}


def hosted():
    return json.loads(HOSTED.read_text())


def free():
    return json.loads(FREE.read_text())


def lerp(a, b, t):
    return [x + (y - x) * t for x, y in zip(a, b)]


def host_edit(tube, fraction=0.4, roles=('seat_left', 'seat_drive')):
    document = hosted()
    stays = document['geometry']['rear_triangle']['stays']
    for role in roles:
        stays[role]['start_host'] = {'tube': tube, 'fraction': fraction}
        stays[role]['start_offset_mm'] = [0, 0, 0]
    return document


def test_hosted_stay_starts_are_exactly_the_declared_axis_point():
    document = hosted()
    before = HOSTED.read_text()
    resolved = native_runtime.run('frame.connectivity_geometry', {'document': document})
    beam = next(tube for tube in resolved['extra_tubes'] if tube['id'] == 'beam-base')
    expected = lerp(beam['start'], beam['end'], 0.4)
    stays = resolved['rear_triangle']['stays']
    for role in ('seat_left', 'seat_drive'):
        assert stays[role]['segments'][0]['start_mm'] == pytest.approx(expected, abs=1e-9)
    plan = make_freecad_plan(document)
    bodies = {body['name']: body for body in plan['bodies']}
    assert plan['profile'] == 'seat-tube-less-frame-explicit-rear-v1' and len(bodies) == 11
    assert set(bodies) == FRAME_NAMES | REAR_NAMES and 'seat_tube' not in bodies
    host = bodies['extra_beam_base']
    for role in ('rear_seat_left', 'rear_seat_drive'):
        assert bodies[role]['start'] == pytest.approx(lerp(host['start'], host['end'], 0.4), abs=1e-9)
    # The chain stays and plates are unchanged by the seat stay hosts.
    plain = {body['name']: body for body in make_freecad_plan(free())['bodies']}
    for name in ('rear_chain_left', 'rear_chain_drive', 'rear_dropout_left', 'rear_dropout_drive'):
        assert bodies[name] == plain[name]
    assert HOSTED.read_text() == before


def test_datum_only_behavior_is_unchanged_when_no_host_is_declared():
    document = free()
    resolved = native_runtime.run('frame.connectivity_geometry', {'document': document})
    for role in ('seat_left', 'seat_drive'):
        stay = document['geometry']['rear_triangle']['stays'][role]
        assert 'start_host' not in stay
        origin = resolved['points']['seat_top']
        assert resolved['rear_triangle']['stays'][role]['segments'][0]['start_mm'] == pytest.approx(
            [a + b for a, b in zip(origin, stay['start_offset_mm'])], abs=1e-9)
    report = native_runtime.run('frame.connectivity', {'document': document})
    assert not any('rear_seat' in link['a'] + link['b'] for link in report['connections'])
    anchors = [a for a in report['anchors'] if a['member'].startswith('rear_seat') and a['endpoint'] == 'start']
    assert {a['host'] for a in anchors} == {'seat_top'} and {a['host_kind'] for a in anchors} == {'abstract_datum'}


@pytest.mark.parametrize('tube,fraction', [('head_tube', .5), ('down_tube', .3), ('bb_shell', .25),
                                           ('beam-base', .6), ('brace', .5)])
def test_every_supported_host_places_the_start_on_its_axis(tube, fraction):
    document = host_edit(tube, fraction)
    resolved = native_runtime.run('frame.connectivity_geometry', {'document': document})
    points, tubes = resolved['points'], resolved['tubes']
    extras = {t['id']: t for t in resolved['extra_tubes']}
    if tube == 'head_tube':
        expected = lerp(points['head_bottom'], points['head_top'], fraction)
    elif tube == 'down_tube':
        expected = lerp(tubes['down_tube']['start'], tubes['down_tube']['end'], fraction)
    elif tube == 'bb_shell':
        expected = [points['bb'][0], 68 * (fraction - .5), points['bb'][2]]
    else:
        expected = lerp(extras[tube]['start'], extras[tube]['end'], fraction)
    for role in ('seat_left', 'seat_drive'):
        start = resolved['rear_triangle']['stays'][role]['segments'][0]['start_mm']
        assert start == pytest.approx(expected, abs=1e-6)
    link = 'extra_tube_' + tube if tube in extras else tube
    report = native_runtime.run('frame.connectivity', {'document': document})
    links = {(c['a'], c['b']) for c in report['connections'] if c['basis'] == 'declared_stay_start_host'}
    assert links == {tuple(sorted((link, 'rear_seat_left'))), tuple(sorted((link, 'rear_seat_drive')))}


def test_graph_links_only_the_declared_hosts_and_adds_no_seat_tube():
    report = native_runtime.run('frame.connectivity', {'document': hosted()})
    free_report = native_runtime.run('frame.connectivity', {'document': free()})
    assert 'seat_tube' not in {m['id'] for m in report['members']}
    declared = [c for c in report['connections'] if c['basis'] == 'declared_stay_start_host']
    assert sorted(c['b'] for c in declared) == ['rear_seat_drive', 'rear_seat_left']
    assert {c['a'] for c in declared} == {'extra_tube_beam-base'}
    other = [c for c in report['connections'] if c['basis'] != 'declared_stay_start_host']
    assert other == free_report['connections']  # nothing else is linked, including the chain stays
    anchors = {(a['member'], a['endpoint']): a for a in report['anchors']}
    for role in ('rear_seat_left', 'rear_seat_drive'):
        start = anchors[(role, 'start')]
        assert start['host'] == 'extra_tube_beam-base' and start['host_kind'] == 'modeled_member'
        assert start['fraction'] == 0.4
        assert anchors[(role, 'end')]['host_kind'] == 'abstract_datum'  # the other end stays unlinked
    for role in ('rear_chain_left', 'rear_chain_drive'):
        assert anchors[(role, 'start')]['host_kind'] == 'abstract_datum'
    frame = next(c for c in report['components'] if 'bb_shell' in c)
    assert {'rear_seat_left', 'rear_seat_drive'} <= set(frame)
    for member in ('rear_chain_left', 'rear_chain_drive', 'rear_dropout_left', 'rear_dropout_drive'):
        assert [member] in report['components']
    assert report['status'] == 'nominal_disconnected'  # chain stays and plates are still unlinked


@pytest.mark.parametrize('edit,reason', [
    (lambda g: g['rear_triangle']['stays']['seat_left'].update(start_host={'tube': 'missing', 'fraction': .5}), 'start host must be'),
    (lambda g: g['rear_triangle']['stays']['seat_left'].update(start_host={'tube': 'top_tube', 'fraction': .5}), 'start host must be'),
    (lambda g: g['rear_triangle']['stays']['seat_left'].update(start_host={'tube': 'seat_tube', 'fraction': .5}), 'start host must be'),
    (lambda g: g['rear_triangle']['stays']['seat_left'].update(start_host={'tube': 'rear_axle', 'fraction': .5}), 'start host must be'),
    (lambda g: g['rear_triangle']['stays']['seat_left'].update(start_host={'tube': 'rear_chain_left', 'fraction': .5}), 'cannot depend on a declared rear stay'),
    (lambda g: g['rear_triangle']['stays']['seat_left'].update(start_host={'tube': 'rear_seat_left', 'fraction': .5}), 'cannot depend on a declared rear stay'),
    (lambda g: g['rear_triangle']['stays']['seat_left'].update(start_host={'tube': 'beam-base', 'fraction': 1.5}), ('Invalid stay start host', 'less than or equal to 1')),
    (lambda g: g['rear_triangle']['stays']['seat_left'].update(start_host={'tube': 'beam-base', 'fraction': .5, 'extra': 1}), None),
    (lambda g: g['rear_triangle']['stays']['seat_left'].update(start_offset_mm=[1, 0, 0]), 'zero start offset'),
    (lambda g: g['rear_triangle']['stays']['chain_left'].update(start_host={'tube': 'beam-base', 'fraction': .5},
                                                              start_offset_mm=[0, 0, 0]), 'only on bb_shell'),
])
def test_missing_unsupported_or_circular_hosts_are_rejected(edit, reason):
    document = hosted()
    edit(document['geometry'])
    with pytest.raises(native_runtime.NativeCoreError) as native:
        native_runtime.run('frame.connectivity_geometry', {'document': document})
    with pytest.raises(ValueError) as python:
        FrameSpec(**document['geometry'])
    if reason:
        native_reason, python_reason = reason if isinstance(reason, tuple) else (reason, reason)
        assert native_reason in str(native.value)
        assert python_reason in str(python.value)


def test_a_host_that_depends_on_a_rear_stay_is_circular():
    document = hosted()
    geometry = document['geometry']
    geometry['topology']['extra_tubes'].append({
        'id': 'chain-link', 'start': {'tube': 'rear_chain_left', 'fraction': .5},
        'end': {'tube': 'head_tube', 'fraction': .5}, 'diameter_mm': 20, 'wall_mm': 1})
    geometry['rear_triangle']['stays']['seat_left']['start_host'] = {'tube': 'chain-link', 'fraction': .5}
    with pytest.raises(native_runtime.NativeCoreError, match='cannot depend on a declared rear stay'):
        native_runtime.run('frame.connectivity_geometry', {'document': document})
    with pytest.raises(ValueError, match='cannot depend on a declared rear stay'):
        FrameSpec(**geometry)
    # The same extra tube is legal as long as no stay start is hosted on it.
    del geometry['rear_triangle']['stays']['seat_left']['start_host']
    geometry['rear_triangle']['stays']['seat_left']['start_offset_mm'] = [5, 14.3, -20]
    assert native_runtime.run('frame.connectivity_geometry', {'document': document})['rear_triangle']


def test_a_start_host_needs_a_seat_tube_less_topology():
    document = json.loads(MIXTE.read_text())
    document['rear_triangle']['stays']['seat_left']['start_host'] = {'tube': 'head_tube', 'fraction': .5}
    document['rear_triangle']['stays']['seat_left']['start_offset_mm'] = [0, 0, 0]
    with pytest.raises(native_runtime.NativeCoreError, match='requires a seat-tube-less topology'):
        native_runtime.run('document.normalize', {'document': document})


def test_other_operations_stay_guarded_with_hosted_stays():
    document = hosted()
    for operation in ('frame.solve', 'frame.interfaces', 'project.fit'):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.run(operation, {'document': document})
    with pytest.raises(ValueError, match='Seat-tube-less'):
        native_runtime.preview(document)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_hosted_seat_stays_fcstd_and_step_reopen(tmp_path):
    document = hosted()
    rear = native_runtime.run('frame.connectivity_geometry', {'document': document})['rear_triangle']
    native = build_freecad(document, tmp_path / 'hosted.FCStd')
    assert set(native['bodies']) == FRAME_NAMES | REAR_NAMES and 'seat_tube' not in native['bodies']
    for name, expected in expected_bodies(rear).items():
        actual = native['bodies'][name]
        assert actual['volume_mm3'] == pytest.approx(expected['volume_mm3'], rel=1e-6)
        for measured, key in zip(actual['bbox_mm'], ('min', 'max')):
            assert measured == pytest.approx(expected['bbox'][key], abs=1e-6)
    # The reopened seat stay body reaches the host axis point: its bbox contains it.
    beam = native_runtime.run('frame.connectivity_geometry', {'document': document})
    host = next(tube for tube in beam['extra_tubes'] if tube['id'] == 'beam-base')
    point = lerp(host['start'], host['end'], .4)
    for role in ('rear_seat_left', 'rear_seat_drive'):
        low, high = native['bodies'][role]['bbox_mm']
        assert all(l - 1e-6 <= p <= h + 1e-6 for l, p, h in zip(low, point, high))
    step = build_freecad_step(document, tmp_path / 'hosted.step')
    assert step['solid_count'] == step['validated_bodies'] == 11
    assert step['matching'] == 'geometry_multiset'
    assert step['sha256'] == hashlib.sha256((tmp_path / 'hosted.step').read_bytes()).hexdigest()


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_hosted_seat_stays_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(HOSTED),
         str(tmp_path / 'cli.FCStd')], env=env, text=True, timeout=120))
    assert set(report['bodies']) == FRAME_NAMES | REAR_NAMES
    step = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(HOSTED),
         str(tmp_path / 'cli.step')], env=env, text=True, timeout=120))
    assert step['solid_count'] == 11
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': hosted()})
        assert not reply.isError and set(decode_result(reply)['bodies']) == set(report['bodies'])
        step_reply = await session.call_tool('freecad_step', {'document': hosted()})
        assert not step_reply.isError and decode_result(step_reply)['solid_count'] == 11
