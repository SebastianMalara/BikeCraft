"""Non-round and tapered stay sections (#166): model, catalogue mapping,
engine parity, clearance and CAD plan bodies."""
import copy
import math

import pytest

from bikecraft.catalog import load_catalog
from bikecraft.models import FrameSpec
from bikecraft.native_runtime import execute as native
from bikecraft.reference_engine import execute as reference
from bikecraft.section_loft import plan_body, profiled_stay_bounds, sampled_volume
from bikecraft.specifications import from_geometry
from bikecraft.stay_section import StaySection, published


def call(engine, operation, payload):
    result = engine({'contract_version': 1, 'operation': operation, 'payload': payload})
    assert result['ok'], result
    return result['result']


def records():
    return {row['code']: row for row in load_catalog()['bent_stays']['records']}


def tubular():
    return call(native, 'project.rear_triangle',
                {'document': from_geometry(FrameSpec(chainstay_layout='tubular')).model_dump(mode='json')})['document']


def with_section(section, *, roles=('chain_left', 'chain_drive'), wall=None, diameter=None):
    document = tubular()
    config = copy.deepcopy(document['geometry']['rear_triangle'])
    for role in roles:
        stay = config['stays'][role]
        stay['section'] = copy.deepcopy(section)
        # Linked sides are mirror images: the drive side carries the opposite clocking.
        if role.endswith('_drive') and section.get('clock_deg'):
            stay['section']['clock_deg'] = -section['clock_deg']
        if wall is not None:
            stay['wall_mm'] = wall
        if diameter is not None:
            stay['diameter_mm'] = diameter
    return call(native, 'project.geometry', {'document': document, 'changes': {'rear_triangle': config}})['document']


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


DEDACCIAI = {'stations': [{'from_tip_mm': 0, 'side_mm': 12.5, 'plan_mm': 12.5},
                          {'from_tip_mm': 270, 'side_mm': 30, 'plan_mm': 16}],
             'source': 'dedacciai-steel-2025 p. 11'}


def test_dedacciai_ovals_publish_their_drawn_orientation_and_taper():
    rows = records()
    for code in ('MPO240C2024', 'MPO240C2022'):
        diameter, section = published(rows[code])
        assert diameter == 30
        assert section.model_dump(mode='json', exclude_none=True)['stations'] == DEDACCIAI['stations']
        assert section.assumed == []
        assert section.source.startswith('dedacciai')


def test_every_catalogue_section_maps_or_stays_round_with_declared_assumptions():
    for row in records().values():
        diameter, section = published(row)
        assert diameter > 0
        if row.get('oval_mm') is None and not (row.get('tip_diameter_mm') and row.get('taper_length_mm')):
            assert section is None, row['code']
            continue
        assert section is not None, row['code']
        section.check_wall(row['wall_mm'])
        if row.get('oval_mm') and row.get('oval_axes') != 'side_plan':
            assert 'orientation' in section.assumed, row['code']
        if row.get('oval_mm') and row.get('od_mm'):
            assert 'extent' in section.assumed, row['code']


@pytest.mark.parametrize('section', [
    DEDACCIAI,
    {'stations': [{'from_tip_mm': 0, 'side_mm': 24, 'plan_mm': 18}], 'clock_deg': 20},
    {'stations': [{'from_tip_mm': 40, 'side_mm': 14, 'plan_mm': 14},
                  {'from_tip_mm': 200, 'side_mm': 18, 'plan_mm': 26},
                  {'from_tip_mm': 330, 'side_mm': 26, 'plan_mm': 20}], 'assumed': ['transition']},
])
def test_native_and_reference_engines_agree(section):
    document = with_section(section)
    a, b = (call(engine, 'frame.solve', {'document': document}) for engine in (native, reference))
    close(a['rear_triangle'], b['rear_triangle'], 'rear_triangle')
    stays = a['rear_triangle']['stays']
    left, drive = stays['chain_left'], stays['chain_drive']
    assert left['section_profile']['volume_mm3'] == pytest.approx(drive['section_profile']['volume_mm3'], rel=1e-12)
    assert drive['section_profile']['clock_deg'] == -section.get('clock_deg', 0)
    assert left['diameter_mm'] == StaySection.model_validate(section).envelope()


def test_simpson_volume_matches_an_independent_integral():
    stay = call(native, 'frame.solve', {'document': with_section(DEDACCIAI)})['rear_triangle']['stays']['chain_left']
    profile = stay['section_profile']
    section, wall, length = StaySection.model_validate(DEDACCIAI), profile['wall_mm'], stay['length_mm']
    steps = 20000
    total = 0.
    for i in range(steps):
        s = (i + .5) * length / steps
        side, plan = section.dims(length - s + profile['tip_cut_mm'])
        a, b = side / 2, plan / 2
        total += math.pi * (a * b - (a - wall) * (b - wall)) * length / steps
    assert profile['volume_mm3'] == pytest.approx(total, rel=1e-7)


def test_drawing_planes_carry_the_section_and_its_frame():
    stay = call(native, 'frame.solve', {'document': with_section(DEDACCIAI)})['rear_triangle']['stays']['chain_left']
    for plane in stay['sections']:
        u, v, t = plane['axis_u'], plane['axis_v'], plane['tangent']
        cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        assert cross == pytest.approx(t, abs=1e-9)
        assert plane['section']['kind'] == 'oval'
    # The joint end is the full oval; the side axis is near vertical for a chain stay.
    first = stay['sections'][0]
    assert (first['section']['width_mm'], first['section']['height_mm']) == (30, 16)
    assert abs(first['axis_u'][2]) > .9


@pytest.mark.parametrize('section, wall, message', [
    ({'stations': [{'from_tip_mm': 0, 'side_mm': 3, 'plan_mm': 12}]}, 1.6, 'wall'),
    ({'stations': [{'from_tip_mm': 100, 'side_mm': 20, 'plan_mm': 12},
                   {'from_tip_mm': 50, 'side_mm': 20, 'plan_mm': 12}]}, .8, 'increase'),
    ({'stations': [{'from_tip_mm': 0, 'side_mm': 20, 'plan_mm': 12}], 'clock_deg': 95}, .8, '90'),
    ({'stations': [{'from_tip_mm': 0, 'side_mm': 20, 'plan_mm': 12}], 'assumed': ['butting']}, .8, 'assumption'),
    ({'stations': [{'from_tip_mm': 0, 'side_mm': 90, 'plan_mm': 12}]}, .8, None),
    ({'stations': []}, .8, None),
])
def test_invalid_sections_are_refused_by_both_engines(section, wall, message):
    document = tubular()
    config = copy.deepcopy(document['geometry']['rear_triangle'])
    config['stays']['chain_left'].update(section=section, wall_mm=wall)
    for engine in (native, reference):
        result = engine({'contract_version': 1, 'operation': 'project.geometry',
                         'payload': {'document': document, 'changes': {'rear_triangle': config}}})
        assert not result['ok']
        assert message is None or message.lower() in str(result).lower(), (engine, result)


def test_round_stays_are_unchanged_by_the_section_model():
    solved = call(native, 'frame.solve', {'document': tubular()})['rear_triangle']['stays']
    for stay in solved.values():
        assert 'section_profile' not in stay
        assert all('section' not in plane for plane in stay['sections'])


def test_tyre_clearance_uses_the_oval_axes():
    # A wider plan axis narrows the chain stay's gap to the tyre; native and
    # reference agree on the oval rows.
    import json
    from pathlib import Path
    base = json.loads(Path('tests/fixtures/rear_clearance_assumed_29.json').read_text(encoding='utf-8'))

    def tyre(plan, engine=native):
        document = copy.deepcopy(base)
        frame = document.get('frame', document)
        stays = frame['geometry']['rear_triangle']['stays']
        wall = stays['chain_left']['wall_mm']
        for role in ('chain_left', 'chain_drive'):
            stays[role]['section'] = {'stations': [{'from_tip_mm': 0, 'side_mm': 16, 'plan_mm': plan}]}
            stays[role]['wall_mm'] = min(wall, 1.)
        rows = call(engine, 'assembly.solve', {'document': document})['geometry']['rear_triangle']['clearance']['rows']
        return min(r['lower_mm'] for r in rows if r['stay_id'] == 'chain_left'
                   and r['target_kind'] == 'tire' and r['lower_mm'] is not None)

    narrow, wide = tyre(16), tyre(24)
    assert narrow - wide == pytest.approx(4, abs=.5)
    assert tyre(24, reference) == pytest.approx(wide, rel=1e-9, abs=1e-7)


def test_cad_plan_body_volume_and_bounds_agree():
    stay = call(native, 'frame.solve', {'document': with_section(DEDACCIAI)})['rear_triangle']['stays']['chain_left']
    loft = stay['section_profile']['loft']
    body = plan_body('rear_chain_left', loft, profiled_stay_bounds(stay))
    assert sampled_volume(body) == pytest.approx(body['volume_mm3'], rel=1e-3)
    assert body['volume_mm3'] == stay['section_profile']['volume_mm3']
    assert {piece['mode'] for piece in body['pieces']} >= {'ruled'}
