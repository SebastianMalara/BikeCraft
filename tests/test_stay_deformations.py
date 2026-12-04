"""Local crimps and dimples on stays (#167): model, outlines, volume, engine
parity, clearance and CAD plan bodies."""
import copy
import json
import math
from pathlib import Path

import pytest

from bikecraft.models import FrameSpec
from bikecraft.native_runtime import execute as native
from bikecraft.reference_engine import execute as reference
from bikecraft.section_loft import plan_body, profiled_stay_bounds, sampled_volume
from bikecraft.specifications import from_geometry
from bikecraft.stay_deformation import Deformation, press_section

DIMPLE = {'from_tip_mm': 200, 'length_mm': 80, 'depth_mm': 3, 'shape': 'dimple', 'radius_mm': 20}


def call(engine, operation, payload):
    result = engine({'contract_version': 1, 'operation': operation, 'payload': payload})
    assert result['ok'], result
    return result['result']


def refused(engine, document, config):
    return engine({'contract_version': 1, 'operation': 'project.geometry',
                   'payload': {'document': document, 'changes': {'rear_triangle': config}}})


def tubular():
    return call(native, 'project.rear_triangle',
                {'document': from_geometry(FrameSpec(chainstay_layout='tubular')).model_dump(mode='json')})['document']


def deformed(deformations, role='chain_left', *, per_side=True, document=None, change=None):
    document = document or tubular()
    config = copy.deepcopy(document['geometry']['rear_triangle'])
    family = role.split('_')[0]
    if per_side:
        config[f'{family}_stays_per_side'] = True
    config['stays'][role]['deformations'] = copy.deepcopy(deformations)
    if not per_side:
        other = role.replace('left', 'drive') if role.endswith('left') else role.replace('drive', 'left')
        config['stays'][other]['deformations'] = copy.deepcopy(deformations)
    if change:
        change(config)
    return call(native, 'project.geometry', {'document': document, 'changes': {'rear_triangle': config}})['document']


def stays(document, engine=native):
    return call(engine, 'frame.solve', {'document': document})['rear_triangle']['stays']


def close(a, b, path=''):
    if isinstance(a, dict):
        assert a.keys() == b.keys(), (path, set(a) ^ set(b))
        for key in a:
            close(a[key], b[key], f'{path}/{key}')
    elif isinstance(a, list):
        assert len(a) == len(b), path
        for index, (x, y) in enumerate(zip(a, b)):
            close(x, y, f'{path}/{index}')
    elif isinstance(a, float) or isinstance(b, float):
        assert a == pytest.approx(b, rel=1e-9, abs=1e-7), (path, a, b)
    else:
        assert a == b, (path, a, b)


def local_face(plane):
    """The outline point on the pressing axis, outer and inner, as distances along it."""
    section = plane['section']
    d = section['direction']
    e = (-d[1], d[0])

    def on_axis(points):
        point = min((p for p in points if p[0] * d[0] + p[1] * d[1] > 0),
                    key=lambda p: abs(p[0] * e[0] + p[1] * e[1]))
        return point[0] * d[0] + point[1] * d[1]
    return on_axis(section['outer']), on_axis(section['inner'])


def test_a_single_side_chain_stay_dimple_resolves_its_station_depth_and_wall():
    solved = stays(deformed([DIMPLE]))
    left, drive = solved['chain_left'], solved['chain_drive']
    profile = left['section_profile']
    [resolved] = profile['deformations']
    assert resolved['shape'] == 'dimple' and resolved['transition_mm'] == 20
    length = left['length_mm']
    assert resolved['centre_s_mm'] == pytest.approx(length - 200)
    assert resolved['s_start_mm'] == pytest.approx(length - 240)
    assert resolved['s_end_mm'] == pytest.approx(length - 160)
    # The pressing direction points inboard, towards the frame's centre plane.
    assert resolved['direction'][1] * resolved['centre_mm'][1] < 0
    radius, wall = left['diameter_mm'] / 2, left['wall_mm']
    held = [p for p in profile['loft']['sections']
            if resolved['s_start_mm'] + 20 - 1e-9 <= p['s_mm'] <= resolved['s_end_mm'] - 20 + 1e-9]
    assert held
    for plane in held:
        assert plane['section']['kind'] == 'outline' and plane['section']['depth_mm'] == 3
        outer, inner = local_face(plane)
        assert outer == pytest.approx(radius - 3, abs=.01)
        assert outer - inner == pytest.approx(wall, abs=.01)
    # The other side and the planes outside the zone keep the round section.
    assert 'section_profile' not in drive
    for plane in left['sections']:
        if not resolved['s_start_mm'] < plane['s_mm'] < resolved['s_end_mm']:
            assert plane['section']['kind'] == 'round'
    assert left['diameter_mm'] == drive['diameter_mm']


def test_sections_outside_the_deformation_are_unchanged():
    plain = stays(tubular())['chain_left']
    pressed = stays(deformed([DIMPLE]))['chain_left']
    [zone] = pressed['section_profile']['deformations']
    assert len(plain['sections']) == len(pressed['sections'])
    for a, b in zip(plain['sections'], pressed['sections']):
        assert a['origin_mm'] == b['origin_mm']
        if not zone['s_start_mm'] < b['s_mm'] < zone['s_end_mm']:
            assert b['section'] == {'kind': 'round', 'width_mm': plain['diameter_mm'],
                                    'height_mm': plain['diameter_mm'], 'wall_mm': plain['wall_mm']}


def test_volume_drops_by_the_pressed_material_and_matches_a_fine_integral():
    plain = stays(tubular())['chain_left']
    pressed = stays(deformed([DIMPLE]))['chain_left']
    profile = pressed['section_profile']
    radius, wall = plain['diameter_mm'] / 2, plain['wall_mm']
    annulus = math.pi * (radius ** 2 - (radius - wall) ** 2)
    assert profile['volume_mm3'] < annulus * pressed['length_mm']
    # Independent: midpoint rule on the twin's pressed sections every 0.05 mm.
    deformation = Deformation.model_validate(DIMPLE)
    # A straight stay keeps one pressing direction in its plane frame.
    plane = next(p for p in profile['loft']['sections'] if p['section']['kind'] == 'outline')
    d = plane['section']['direction']
    steps, total = 1600, 0.
    for i in range(steps):
        from_tip = 160 + (i + .5) * 80 / steps
        depth = deformation.depth_at(from_tip)
        area = press_section(radius, radius, wall, d, depth, 20)['area'] if depth > 0 else annulus
        total += area * 80 / steps
    expected = annulus * (pressed['length_mm'] - 80) + total
    assert profile['volume_mm3'] == pytest.approx(expected, rel=1e-6)


def test_native_and_reference_engines_agree_on_pressed_stays():
    document = deformed([DIMPLE, {'from_tip_mm': 330, 'length_mm': 40, 'depth_mm': 2,
                                  'shape': 'flat', 'face_deg': 90, 'transition_mm': 8}])
    a, b = (call(engine, 'frame.solve', {'document': document}) for engine in (native, reference))
    close(a['rear_triangle'], b['rear_triangle'], 'rear_triangle')


def test_linked_stays_mirror_their_deformations():
    solved = stays(deformed([DIMPLE], per_side=False))
    left, drive = solved['chain_left']['section_profile'], solved['chain_drive']['section_profile']
    assert left['volume_mm3'] == pytest.approx(drive['volume_mm3'], rel=1e-9)
    assert left['deformations'][0]['direction'][1] == pytest.approx(-drive['deformations'][0]['direction'][1])


def bent_seat_stay(config):
    stay = config['stays']['seat_left']
    stay['bends'] = [{'fraction': .5, 'offset_y_mm': 8, 'offset_z_mm': 0, 'radius_mm': 220}]


def test_a_dimple_on_a_bent_seat_stay_counts_the_centroid_shift():
    document = deformed([], change=bent_seat_stay, role='seat_left')
    plain = stays(document)['seat_left']
    arcs = [seg for seg in plain['segments'] if seg['kind'] == 'arc']
    assert arcs, 'the fixture needs a bend'
    arc = arcs[0]
    centre = plain['length_mm'] - (arc['s0_mm'] + arc['s1_mm']) / 2
    dimple = {**DIMPLE, 'from_tip_mm': round(centre, 3), 'length_mm': 30, 'transition_mm': 6, 'radius_mm': 15,
              'depth_mm': 2}
    document = deformed([dimple], role='seat_left', change=bent_seat_stay)
    a, b = (call(engine, 'frame.solve', {'document': document}) for engine in (native, reference))
    close(a['rear_triangle']['stays']['seat_left'], b['rear_triangle']['stays']['seat_left'], 'seat_left')
    stay = a['rear_triangle']['stays']['seat_left']
    loft = stay['section_profile']['loft']
    body = plan_body('rear_seat_left', loft, profiled_stay_bounds(stay))
    assert {'smooth', 'revolve'} & {piece['mode'] for piece in body['pieces']}
    assert sampled_volume(body) == pytest.approx(body['volume_mm3'], rel=2e-4)


def tire_rows(document, engine=native):
    rows = call(engine, 'assembly.solve', {'document': document})['geometry']['rear_triangle']['clearance']['rows']
    return {r['stay_id']: r for r in rows if r['target_kind'] == 'tire' and r['lower_mm'] is not None}


def test_a_tyre_dimple_opens_the_actual_clearance_on_its_side_only():
    base = json.loads(Path('tests/fixtures/rear_clearance_assumed_29.json').read_text(encoding='utf-8'))
    before = tire_rows(base)
    frame = base.get('frame', base)
    stay = call(native, 'frame.solve', {'document': frame})['rear_triangle']['stays']['chain_left']
    witness = before['chain_left']['witness_center_mm']
    plane = min(stay['sections'], key=lambda p: math.dist(p['origin_mm'], witness))
    centre = stay['length_mm'] - plane['s_mm'] + stay.get('section_profile', {}).get('tip_cut_mm', 0)
    document = copy.deepcopy(base)
    config = document.get('frame', document)['geometry']['rear_triangle']
    config['chain_stays_per_side'] = True
    config['stays']['chain_left']['deformations'] = [
        {'from_tip_mm': round(centre, 2), 'length_mm': 90, 'depth_mm': 3, 'shape': 'dimple', 'radius_mm': 40}]
    after = tire_rows(document)
    gain = after['chain_left']['lower_mm'] - before['chain_left']['lower_mm']
    assert 2 < gain < 3.5, gain
    assert after['chain_drive']['lower_mm'] == pytest.approx(before['chain_drive']['lower_mm'], abs=1e-9)
    reference_rows = tire_rows(document, reference)
    assert reference_rows['chain_left']['lower_mm'] == pytest.approx(after['chain_left']['lower_mm'], rel=1e-9)


@pytest.mark.parametrize('deformations, message', [
    ([{**DIMPLE, 'from_tip_mm': 10}], 'inside the tube'),
    ([DIMPLE, {**DIMPLE, 'from_tip_mm': 250}], 'overlap'),
    ([{**DIMPLE, 'depth_mm': 21}], 'bore'),
    # Pressed diagonally, an oval's inner outline meets its outer wall.
    ([{'from_tip_mm': 200, 'length_mm': 80, 'depth_mm': 9, 'shape': 'flat', 'face_deg': 45}], 'folds'),
    ([{**DIMPLE, 'shape': 'flat'}], 'radius'),
    ([{key: value for key, value in DIMPLE.items() if key != 'radius_mm'}], 'radius'),
    ([{**DIMPLE, 'transition_mm': 50}], 'transition'),
    ([{**DIMPLE, 'depth_mm': 0}], None),
    ([dict(DIMPLE, from_tip_mm=100 + 60 * i, length_mm=50) for i in range(5)], 'four'),
])
def test_invalid_deformations_are_refused_by_both_engines(deformations, message):
    document = tubular()
    config = copy.deepcopy(document['geometry']['rear_triangle'])
    config['chain_stays_per_side'] = True
    config['stays']['chain_left']['deformations'] = deformations
    if message == 'folds':
        config['stays']['chain_left'].update(
            wall_mm=.7, section={'stations': [{'from_tip_mm': 0, 'side_mm': 30, 'plan_mm': 16}]})
    for engine in (native, reference):
        result = refused(engine, document, config)
        assert not result['ok'], engine
        assert message is None or message in str(result).lower(), (engine, result)


def test_cad_plan_body_lofts_the_pressed_planes():
    stay = stays(deformed([DIMPLE]))['chain_left']
    body = plan_body('rear_chain_left', stay['section_profile']['loft'], profiled_stay_bounds(stay))
    kinds = {plane['kind'] for plane in body['sections']}
    assert kinds == {'round', 'outline'}
    assert 'smooth' in {piece['mode'] for piece in body['pieces']}
    assert sampled_volume(body) == pytest.approx(body['volume_mm3'], rel=1e-3)
    # The bounds follow the pressed surface, not the round envelope.
    lower, upper = body['bbox_mm']
    assert all(lo < hi for lo, hi in zip(lower, upper))
