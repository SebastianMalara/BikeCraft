"""Declared rear triangle on the seat-tube-less FreeCAD/STEP profile.

The rear exists only when the document declares ``rear_triangle``. The seat
stays start at offsets from the abstract ``seat_top`` datum, which is not a
material host, and the graph keeps every rear member disconnected.
"""
import copy
import hashlib
import json
import math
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
from bikecraft.rear_triangle_cad import expected_bodies
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
REAR = ROOT / 'examples/seat-tube-less-rear-study.json'
PLAIN = ROOT / 'examples/seat-tube-less-connectivity-study.json'
FRAME_NAMES = {'head_tube', 'bb_shell', 'down_tube', 'extra_beam_base', 'extra_brace'}
REAR_NAMES = {'rear_chain_drive', 'rear_chain_left', 'rear_seat_drive', 'rear_seat_left',
              'rear_dropout_left', 'rear_dropout_drive'}
PROFILE = 'seat-tube-less-frame-explicit-rear-v1'
PLAIN_PROFILE = 'seat-tube-less-frame-members-v1'


def rear_document():
    return json.loads(REAR.read_text())


def plain_document():
    return json.loads(PLAIN.read_text())


def test_declared_rear_adds_only_declared_bodies_and_reuses_the_frame_bodies():
    document = rear_document()
    before = REAR.read_text()
    plan = make_freecad_plan(document)
    plain = make_freecad_plan(plain_document())
    assert plan['profile'] == PROFILE and plain['profile'] == PLAIN_PROFILE
    names = [body['name'] for body in plan['bodies']]
    assert len(names) == 11 and set(names) == FRAME_NAMES | REAR_NAMES
    assert not any(name == 'seat_tube' or 'proxy' in name.lower() or name.startswith(('chainstay_', 'seatstay_'))
                   for name in names)
    # The five frame bodies are exactly those of the plain profile: nothing is rebuilt or moved.
    assert plan['bodies'][:5] == plain['bodies'] and len(plain['bodies']) == 5
    resolved = native_runtime.run('frame.connectivity_geometry', {'document': document})
    rear = resolved['rear_triangle']
    assert {name for name in names if name.startswith('rear_')} == set(expected_bodies(rear))
    bodies = {body['name']: body for body in plan['bodies']}
    for role, stay in rear['stays'].items():
        segment = stay['segments'][0]
        assert bodies['rear_' + role]['start'] == segment['start_mm']
        assert bodies['rear_' + role]['end'] == segment['end_mm']
    assert plan['datums']['seat_top']['origin_mm'] == resolved['points']['seat_top']
    assert any('no material host' in line for line in plan['limitations'])
    assert REAR.read_text() == before


def test_profile_without_a_declared_rear_is_unchanged_and_has_no_implicit_rear():
    plan = make_freecad_plan(plain_document())
    assert plan['profile'] == PLAIN_PROFILE and len(plan['bodies']) == 5
    assert not any(body['name'].startswith('rear_') for body in plan['bodies'])
    assert any('declares none' in line for line in plan['limitations'])


def _axis_gap(point, body):
    """Distance from a point to a body's axis minus its largest outer radius (<= 0: inside the envelope)."""
    if body['kind'] == 'bb_shell':
        half = body['width'] / 2
        along_y = max(abs(point[1]) - half, 0)
        return math.hypot(math.hypot(point[0], point[2]) - body['diameter'] / 2, along_y) if along_y else \
            math.hypot(point[0], point[2]) - body['diameter'] / 2
    start, end = body['start'], body['end']
    axis = [e - s for s, e in zip(start, end)]
    length2 = sum(a * a for a in axis)
    t = max(0., min(1., sum((p - s) * a for p, s, a in zip(point, start, axis)) / length2))
    nearest = [s + t * a for s, a in zip(start, axis)]
    radius = max(abs(v) for row in body['profile'] for v in row[1:]) if body['kind'] == 'revolution' else 0
    return math.dist(point, nearest) - radius


def test_seat_stays_are_free_of_declared_members_and_chain_stays_only_start_inside_the_shell_envelope():
    """The distinction the graph keeps: a coordinate inside an envelope is not a declared joint."""
    document = rear_document()
    plan = make_freecad_plan(document)
    bodies = {body['name']: body for body in plan['bodies']}
    frame = [bodies[name] for name in sorted(FRAME_NAMES)]
    for side in ('left', 'drive'):
        # Both ends of each seat stay: the start at the seat_top datum offset, the end at the dropout.
        for end in ('start', 'end'):
            point = bodies['rear_seat_' + side][end]
            gaps = [_axis_gap(point, body) for body in frame]
            assert min(gaps) > 100, (side, end, min(gaps))
        assert bodies['rear_seat_' + side]['start'][2] > 400  # near the abstract seat_top, far from the frame
    for side in ('left', 'drive'):
        start = bodies['rear_chain_' + side]['start']
        assert _axis_gap(start, bodies['bb_shell']) < 0  # inside the shell envelope as a coordinate only
        assert min(_axis_gap(bodies['rear_chain_' + side]['end'], body) for body in frame) > 100


def test_graph_keeps_every_rear_member_disconnected_and_the_frame_links_unchanged():
    rear = native_runtime.run('frame.connectivity', {'document': rear_document()})
    plain = native_runtime.run('frame.connectivity', {'document': plain_document()})
    assert rear['status'] == 'nominal_disconnected'
    rear_ids = {member['id'] for member in rear['members'] if member['id'].startswith('rear_')}
    assert rear_ids == REAR_NAMES
    assert not any(link['a'] in rear_ids or link['b'] in rear_ids for link in rear['connections'])
    anchors = {(a['member'], a['endpoint']): a for a in rear['anchors'] if a['member'] in rear_ids}
    for side in ('left', 'drive'):
        seat = anchors[('rear_seat_' + side, 'start')]
        assert seat['host'] == 'seat_top' and seat['host_kind'] == 'abstract_datum'
        assert anchors[('rear_chain_' + side, 'start')]['host'] == 'bb'
    assert all(a['host_kind'] == 'abstract_datum' for a in anchors.values())
    assert 'seat_top' in rear['abstract_datums']
    # The frame part of the graph is the plain one minus the simplified proxy stays, which the
    # declared members replace; nothing else changes and no link is added for the new members.
    proxies = {m['id'] for m in plain['members'] if m['basis'] == 'simplified_rear_stay_proxy'}
    assert proxies == {'chain_left', 'chain_drive', 'seat_left', 'seat_drive'}
    assert [m for m in rear['members'] if m['id'] not in rear_ids] == [
        m for m in plain['members'] if m['id'] not in proxies]
    assert rear['connections'] == [c for c in plain['connections']
                                   if c['a'] not in proxies and c['b'] not in proxies]
    assert all(len(component) == 1 for component in rear['components'] if component[0] in rear_ids)


def test_other_operations_stay_guarded_even_with_a_declared_rear():
    document = rear_document()
    for operation in ('frame.solve', 'frame.interfaces', 'project.fit'):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.run(operation, {'document': document})
    with pytest.raises(ValueError, match='Seat-tube-less'):
        native_runtime.preview(document)
    road = json.loads((ROOT / 'tests/fixtures/core_contract/v1/road.json').read_text())
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.run('frame.connectivity_geometry', {'document': road})


@pytest.mark.parametrize('edit,message', [
    (lambda rear: rear['dropouts'].update(mode='slider', slider_min_mm=-5, slider_max_mm=5,
                                          slider_position_mm=0), 'fixed dropout plates'),
    (lambda rear: rear['dropouts'].update(hub_seat_diameter_mm=20), 'fixed dropout plates'),
    (lambda rear: rear['stays']['seat_left'].update(
        dropout_flange={'cylinder': {'diameter_mm': 20, 'center_x_mm': 0, 'center_z_mm': 0,
                                     'inward_limit_mm': 0, 'outward_limit_mm': 8},
                        'center_angle_deg': 0, 'sweep_deg': 90}), 'straight round stays'),
])
def test_unsupported_declared_rear_features_are_rejected_not_reduced(edit, message):
    document = copy.deepcopy(rear_document())
    edit(document['geometry']['rear_triangle'])
    with pytest.raises(ValueError, match=message):
        make_freecad_plan(document)


def test_sleeves_and_seat_tube_overrides_are_still_rejected_with_a_declared_rear():
    document = copy.deepcopy(rear_document())
    document['geometry']['tube_overrides'] = {'seat_tube': {
        'stock_length_mm': 600, 'trim_start_mm': 0, 'source': 'regression',
        'stations': [{'s_mm': 0, 'kind': 'round', 'width_mm': 28, 'height_mm': 28, 'wall_mm': 1},
                     {'s_mm': 600, 'kind': 'round', 'width_mm': 28, 'height_mm': 28, 'wall_mm': 1}]}}
    with pytest.raises(Exception):
        make_freecad_plan(document)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_seatless_rear_fcstd_and_step_reopen(tmp_path):
    document = rear_document()
    rear = native_runtime.run('frame.connectivity_geometry', {'document': document})['rear_triangle']
    native = build_freecad(document, tmp_path / 'seatless-rear.FCStd')
    assert native['profile'] == PROFILE and set(native['bodies']) == FRAME_NAMES | REAR_NAMES
    assert 'seat_tube' not in native['bodies']
    for name, expected in expected_bodies(rear).items():
        actual = native['bodies'][name]
        assert actual['volume_mm3'] == pytest.approx(expected['volume_mm3'], rel=1e-6)
        for measured, key in zip(actual['bbox_mm'], ('min', 'max')):
            assert measured == pytest.approx(expected['bbox'][key], abs=1e-6)
    for body in native['bodies'].values():
        assert body['volume_mm3'] > 0
    step = build_freecad_step(document, tmp_path / 'seatless-rear.step')
    assert step['profile'] == PROFILE and step['units'] == 'mm'
    assert step['solid_count'] == step['validated_bodies'] == 11
    assert step['matching'] == 'geometry_multiset'
    assert step['sha256'] == hashlib.sha256((tmp_path / 'seatless-rear.step').read_bytes()).hexdigest()


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_plain_seatless_profile_is_unchanged(tmp_path):
    native = build_freecad(plain_document(), tmp_path / 'plain.FCStd')
    assert native['profile'] == PLAIN_PROFILE and set(native['bodies']) == FRAME_NAMES
    step = build_freecad_step(plain_document(), tmp_path / 'plain.step')
    assert step['solid_count'] == step['validated_bodies'] == 5


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_seatless_rear_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(REAR),
         str(tmp_path / 'cli.FCStd')], env=env, text=True, timeout=120))
    assert report['profile'] == PROFILE and set(report['bodies']) == FRAME_NAMES | REAR_NAMES
    step = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(REAR),
         str(tmp_path / 'cli.step')], env=env, text=True, timeout=120))
    assert step['solid_count'] == 11
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': rear_document()})
        assert not reply.isError
        mcp = decode_result(reply)
        assert mcp['profile'] == report['profile'] and set(mcp['bodies']) == set(report['bodies'])
        step_reply = await session.call_tool('freecad_step', {'document': rear_document()})
        assert not step_reply.isError
        assert decode_result(step_reply)['solid_count'] == 11
