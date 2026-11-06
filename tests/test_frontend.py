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
