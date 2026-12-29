import json
import math
from pathlib import Path

import pytest

from bikecraft.assembly import (AssemblyDocument, add_front_end, effective_frame,
                               resolve_assembly)
from bikecraft.frontend import FrontEndSpec
from bikecraft.projects import create_project


def test_old_assembly_roundtrip_and_frame_promotion_preserve_geometry():
    old = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    legacy = AssemblyDocument.model_validate(old)
    assert legacy.front_end is None
    assert resolve_assembly(legacy)['front_end'] is None
    upgraded = add_front_end(legacy)
    assert upgraded.frame == legacy.frame and upgraded.wheels == legacy.wheels
    assert add_front_end(upgraded) == upgraded
    assert AssemblyDocument.model_validate(upgraded.model_dump()) == upgraded
    frame = create_project('gravel')
    assembly = add_front_end(frame)
    assert assembly.frame == frame
    effective = effective_frame(assembly)
    for name in ('front_bsd', 'rear_bsd', 'front_tire_height', 'rear_tire_height', 'rear_tire_width'):
        assert getattr(effective, name) == getattr(frame.geometry, name)
    assert assembly.wheels.front.tire_basis == 'assumed'
    assert assembly.front_end.fork_hub_old_mm == assembly.wheels.front.hub_old_mm


def test_datum_placement_and_stem_updates():
    assembly = add_front_end(create_project())
    resolved = resolve_assembly(assembly)
    front = resolved['front_end']; datums = front['datums']; points = resolved['geometry']['points']
    assert datums['fork_crown'] == points['fork_crown']
    assert datums['front_axle'] == points['front_axle']
    ids = [p['id'] for p in front['primitives']]
    assert len(ids) == len(set(ids))
    for primitive in front['primitives']:
        assert primitive['kind'] == 'cylinder'
        assert primitive['diameter_mm'] > 0
        assert math.dist(primitive['start_mm'], primitive['end_mm']) > 0
    assert datums['handlebar_left'][1] - datums['handlebar_right'][1] == pytest.approx(assembly.front_end.handlebar_width_mm)
    assert math.dist(datums['stem_center'],datums['handlebar_center']) == pytest.approx(assembly.front_end.stem_length_mm)
    data=assembly.model_dump(); data['front_end'].update(stem_length_mm=110, stem_angle_deg=15)
    changed=resolve_assembly(AssemblyDocument.model_validate(data))['front_end']['datums']
    assert changed['handlebar_center'] != datums['handlebar_center']
    assert math.dist(changed['stem_center'],changed['handlebar_center']) == pytest.approx(110)
    assert changed['handlebar_center'][2] > datums['handlebar_center'][2]


@pytest.mark.parametrize('changes', [
    {'stem_steerer_clamp_diameter_mm': 31.8},
    {'handlebar_clamp_diameter_mm': 25.4},
    {'handlebar_width_mm': 100},
    {'stem_length_mm': float('nan')},
])
def test_invalid_frontend_rejected(changes):
    with pytest.raises(ValueError):
        FrontEndSpec.model_validate({**FrontEndSpec().model_dump(), **changes})


def test_front_hub_old_checked_and_zero_stack_omits_zero_length_primitives():
    assembly=add_front_end(create_project())
    data=assembly.model_dump(); data['front_end']['fork_hub_old_mm']=110
    with pytest.raises(ValueError, match='Front hub OLD'):
        AssemblyDocument.model_validate(data)
    data['wheels']['front']['hub_old_mm']=110
    data['front_end'].update(spacer_stack_mm=0, upper_headset_stack_mm=0)
    front=resolve_assembly(AssemblyDocument.model_validate(data))['front_end']
    ids={p['id'] for p in front['primitives']}
    assert 'spacers' not in ids and 'headset_upper' not in ids
    assert 'fork_steerer' in ids


def test_attach_preserves_locked_frame_and_assumed_wheels_are_identified():
    from bikecraft.projects import apply_geometry_transaction
    doc = apply_geometry_transaction(create_project(), constraints={'frame_locked': True, 'locked_fields': ['fork_length']})
    upgraded = add_front_end(doc)
    assert upgraded.frame == doc
    assert upgraded.frame.constraints.frame_locked
    assert upgraded.frame.constraints.locked_fields == ['fork_length']
    assert any('assumed tire, rim, hub and axle' in w for w in resolve_assembly(upgraded)['front_end']['warnings'])


def test_steerer_must_fit_nominal_frame_head_bore():
    assembly = add_front_end(create_project())
    data = assembly.model_dump()
    data['frame']['geometry']['head_id'] = data['front_end']['steerer_diameter_mm']
    with pytest.raises(ValueError, match='Steerer diameter'):
        AssemblyDocument.model_validate(data)


def test_drop_bar_geometry_dimensions_symmetry_and_continuity():
    assembly = add_front_end(create_project())
    data = assembly.model_dump()
    data['front_end'].update(handlebar_kind='drop', drop_width_mm=440,
        drop_reach_mm=80, drop_depth_mm=130, drop_flare_deg=15, drop_tail_mm=65)
    front = resolve_assembly(AssemblyDocument.model_validate(data))['front_end']
    d = front['datums']; center = d['handlebar_center']
    left, right = d['handlebar_left_shoulder'], d['handlebar_right_shoulder']
    assert left[1]-right[1] == pytest.approx(440)
    assert left[2] == pytest.approx(center[2])
    assert d['handlebar_left_nose'][0]-center[0] == pytest.approx(80)
    assert center[2]-d['handlebar_left_drop'][2] == pytest.approx(130)
    assert d['handlebar_left_drop'][1]-left[1] == pytest.approx(130*math.tan(math.radians(15)))
    assert d['handlebar_left_drop'][0]-d['handlebar_left'][0] == pytest.approx(65)
    for name in ('shoulder','hood','nose','drop'):
        a,b=d['handlebar_left_'+name],d['handlebar_right_'+name]
        assert a[0] == pytest.approx(b[0])
        assert a[2] == pytest.approx(b[2])
        assert a[1]-center[1] == pytest.approx(-(b[1]-center[1]))
    for side in ('left','right'):
        segments=[p for p in front['primitives'] if p['id'].startswith('handlebar_'+side+'_')]
        assert segments[0]['start_mm'] == center
        assert segments[-1]['end_mm'] == d['handlebar_'+side]
        assert all(a['end_mm'] == b['start_mm'] for a,b in zip(segments,segments[1:]))
        assert all(math.dist(p['start_mm'],p['end_mm']) > 0 for p in segments)
        sign = 1 if side == 'left' else -1
        for segment in segments[2:-1]:
            for point in (segment['start_mm'], segment['end_mm']):
                lateral = sign*(point[1]-center[1])-220
                assert lateral == pytest.approx((center[2]-point[2])*math.tan(math.radians(15)))
    assert any('segmented' in warning for warning in front['warnings'])


def test_bar_kind_switch_preserves_both_sets_and_old_defaults():
    old=FrontEndSpec.model_validate({'handlebar_width_mm':680, 'handlebar_sweep_deg':13})
    assert old.handlebar_kind == 'flat'
    data=old.model_dump()
    data.update(handlebar_kind='drop', drop_width_mm=460, drop_depth_mm=145)
    drop=FrontEndSpec.model_validate(data)
    data=drop.model_dump(); data['handlebar_kind']='flat'
    back=FrontEndSpec.model_validate(data)
    assert back.handlebar_width_mm == 680 and back.handlebar_sweep_deg == 13
    assert back.drop_width_mm == 460 and back.drop_depth_mm == 145


@pytest.mark.parametrize('changes', [
    {'handlebar_kind':'aero'}, {'drop_width_mm':0}, {'drop_reach_mm':float('inf')},
    {'drop_depth_mm':0}, {'drop_flare_deg':45}, {'drop_tail_mm':0},
])
def test_invalid_drop_parameters_rejected(changes):
    with pytest.raises(ValueError):
        FrontEndSpec.model_validate({**FrontEndSpec().model_dump(), **changes})


def test_front_end_cli_roundtrip(tmp_path):
    import os
    import subprocess
    import sys
    from bikecraft.assembly import load_project
    source = tmp_path / 'frame.json'
    source.write_text(create_project("gravel").model_dump_json())
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'front-end', str(source),
                             '--changes', '{"stem_length_mm":105,"handlebar_kind":"drop"}'], env=env, check=True, capture_output=True, text=True)
    assembly = load_project(json.loads(result.stdout))
    assert assembly.front_end.stem_length_mm == 105
    assert resolve_assembly(assembly)['front_end']['datums']['handlebar_center']
    assert assembly.front_end.handlebar_kind == 'drop'
    assembled = tmp_path / 'assembly.json'
    assembled.write_text(result.stdout)
    drawing = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'draw', str(assembled),
                              '--view', 'cockpit'], env=env, check=True, capture_output=True, text=True)
    assert drawing.stdout.startswith('<svg')
    assert 'data-component="handlebar"' in drawing.stdout
