"""End-to-end custom frame tubes, CAD material accounting and native revisions."""
import copy
import json
import os
from pathlib import Path

import pytest

from bikecraft.models import FrameSpec
from bikecraft.solidcraft import build_frame
from bikecraft.tubing_cad import loft_commands


def fixture_overrides():
    def stock(kind, width, height, wall, *, corner=0, bends=()):
        return {'stock_length_mm': 900, 'trim_start_mm': 20, 'reverse': False,
                'roll_deg': 0, 'source': 'BikeCraft independent geometry fixture; no vendor assignment',
                'stations': [dict(s_mm=s, kind=kind, width_mm=width, height_mm=height,
                                  wall_mm=wall*t, corner_radius_mm=corner)
                             for s,t in ((0,1.2),(200,1),(650,1),(900,1.2))],
                'bends': list(bends)}
    return {
        'top_tube': stock('oval', 36, 26, .8),
        'down_tube': stock('rectangular', 36, 44, 1, corner=4),
        'seat_tube': stock('round', 32, 32, 1.1, bends=[
            dict(fraction=.3, offset_mm=15, radius_mm=80),
            dict(fraction=.65, offset_mm=-10, radius_mm=80)]),
    }


def test_lofts_select_annulus_and_keep_material_breaks():
    from bikecraft.tubing import TubeOverride, resolve_tube
    tube = resolve_tube(TubeOverride.model_validate(fixture_overrides()['top_tube']),
                        [0, 0, 0], [500, 0, 0])
    commands = loft_commands('top_tube', tube)
    lofts = [step['params'] for step in commands if step['command'] == 'solid.loft']
    assert len(lofts) == 2  # Cut includes the 200 mm material transition.
    assert lofts[0]['operation'] == 'new'
    assert lofts[1]['operation'] == 'join' and lofts[1]['targets'] == ['top_tube']
    assert all(section['profiles'] == [0] for loft in lofts for section in loft['sections'])
    assert lofts[0]['sections'][-1] == lofts[1]['sections'][0]


integration = pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')


@pytest.mark.asyncio
@integration
async def test_custom_frame_three_sections_two_bends_and_native_revision(tmp_path):
    overrides = fixture_overrides()
    first = await build_frame(FrameSpec(tube_overrides=overrides), root=tmp_path)
    folder = Path(first['directory'])
    plan = json.loads((folder/'plan.json').read_text())
    checks = json.loads((folder/'validation.json').read_text())
    assert {c['body'] for c in checks['tube_checks']} == {'top_tube','down_tube','seat_tube_CUSTOM'}
    assert all(c['passed'] and c['relative_error'] < .001 for c in checks['tube_checks'])
    assert len([s for s in plan['geometry']['tubing']['seat_tube']['path']['segments'] if s['kind']=='arc']) == 2
    assert all(c['closed'] and c['passed'] for c in checks['step_roundtrip']['body_checks'])
    for artifact in ('measurements.json','native-measurements.json','step-measurements.json'):
        measured = json.loads((folder/artifact).read_text())
        for body in measured['bodies']:
            if body['name'] in {'top_tube','down_tube','seat_tube_CUSTOM'}:
                assert body['kernel']['shells'] == 1
    before = json.loads((folder/'semantic-map.json').read_text())
    changed = copy.deepcopy(overrides)
    changed['top_tube']['roll_deg'] = 15
    changed['down_tube']['roll_deg'] = 10
    revised = await build_frame(FrameSpec(tube_overrides=changed), root=tmp_path, source_bundle=folder)
    assert 'top_tube' in revised['update_summary']['preserved']
    after = json.loads((Path(revised['directory'])/'semantic-map.json').read_text())
    assert before['bodies']['top_tube']['producer_id'] == after['bodies']['top_tube']['producer_id']
    for role in ('top_tube','down_tube'):
        assert before['bodies'][role].get('joins') == after['bodies'][role].get('joins')
    restored = await build_frame(FrameSpec(), root=tmp_path, source_bundle=Path(revised['directory']))
    assert 'seat_tube_CUSTOM' in restored['update_summary']['removed']
    assert 'Bent_seat_tube_PROXY' in restored['update_summary']['added']
    assert 'top_tube' in restored['update_summary']['replaced']


@pytest.mark.asyncio
@integration
@pytest.mark.parametrize('kind', ['rectangular', 'aero'])
async def test_rolled_curved_tube_uses_analytic_hollow_sections(tmp_path, kind):
    overrides = fixture_overrides()
    custom = overrides['down_tube']
    custom['roll_deg'] = 37
    custom['bends'] = [dict(fraction=.3, offset_mm=15, radius_mm=120),
                       dict(fraction=.65, offset_mm=-10, radius_mm=100)]
    for station in custom['stations']:
        station.update(kind=kind, width_mm=36, height_mm=52,
                       corner_radius_mm=4 if kind == 'rectangular' else 0)
    result = await build_frame(FrameSpec(tube_overrides={'down_tube': custom}), root=tmp_path)
    validation = json.loads((Path(result['directory'])/'validation.json').read_text())
    check = next(c for c in validation['tube_checks'] if c['body']=='down_tube')
    assert check['relative_error'] < .001
    assert all(c['passed'] for c in validation['native_roundtrip']['body_checks'])
    for key in ('native_roundtrip', 'step_roundtrip'):
        assert next(c for c in validation[key]['body_checks'] if c['body']=='down_tube')['shells'] == 1
