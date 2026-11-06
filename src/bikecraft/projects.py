"""New-project starting points and geometry control conversions.

The effective top tube is measured horizontally at head-top height to the
extension of the BB-to-seat-top chord, consistent with the document convention.
"""
import math

from .geometry import solve
from .models import FrameSpec
from .specifications import FieldEvidence, SpecDocument, from_geometry


_PRESETS = {
    'blank': ('Vuoto / personalizzato', 'Un punto di partenza neutro per un telaio personalizzato.',
              dict(reach=390, stack=580, head_angle=71, head_length=140,
                   seat_angle=73, seat_length=480, chainstay=430, bb_drop=70,
                   fork_length=400, fork_offset=50, front_tire_height=35,
                   rear_tire_height=35, rear_tire_width=35)),
    'road': ('Strada', 'Geometria indicativa da strada con forcella rigida.',
             dict(reach=385, stack=555, head_angle=73, head_length=140,
                  seat_angle=73.5, seat_length=500, chainstay=410, bb_drop=70,
                  fork_length=370, fork_offset=45, front_tire_height=28,
                  rear_tire_height=28, rear_tire_width=28)),
    'gravel': ('Gravel', 'Geometria indicativa per percorsi misti e pneumatici più larghi.',
               dict(reach=395, stack=590, head_angle=71, head_length=150,
                    seat_angle=73, seat_length=490, chainstay=435, bb_drop=75,
                    fork_length=400, fork_offset=50, front_tire_height=42,
                    rear_tire_height=42, rear_tire_width=42)),
    'rigid_mtb': ('MTB rigida', 'Geometria indicativa da mountain bike con forcella rigida.',
                  dict(reach=440, stack=620, head_angle=68, head_length=120,
                       seat_angle=74, seat_length=450, chainstay=445, bb_drop=60,
                       fork_length=470, fork_offset=50, front_tire_height=60,
                       rear_tire_height=60, rear_tire_width=60, rear_old=148,
                       bb_width=73)),
}


def list_project_presets():
    return [{'id': key, 'label': label, 'description': description}
            for key, (label, description, _) in _PRESETS.items()]


def create_project(preset='blank', name=None) -> SpecDocument:
    if not isinstance(preset, str) or preset not in _PRESETS:
        raise ValueError(f'Unknown project preset: {preset}')
    label, _, dimensions = _PRESETS[preset]
    if name is not None and (not isinstance(name, str) or not name.strip()):
        raise ValueError('Project name must be nonblank text')
    geometry = FrameSpec.model_validate({**dimensions, 'name': name.strip() if name is not None else label,
                                         'source_id': 'user-project', 'chainstay_layout': 'tubular',
                                         'seat_bend_offset': 0})
    # These are starting assumptions, including fields filled by model defaults.
    evidence = {field: FieldEvidence(basis='assumed', note='Illustrative starting value; not a measured dimension.')
                for field in FrameSpec.model_fields}
    evidence['name'] = FieldEvidence(basis='declared' if name is not None else 'assumed')
    evidence['source_id'] = FieldEvidence(basis='declared', note='Created as a new project.')
    solve(geometry)
    return from_geometry(geometry, evidence=evidence)


def geometry_controls(document: SpecDocument):
    spec = document.geometry
    return {'reach': spec.reach, 'stack': spec.stack,
            'effective_top_tube': spec.reach + spec.stack / math.tan(math.radians(spec.seat_angle))}


def apply_geometry_controls(document: SpecDocument, mode: str, values: dict) -> SpecDocument:
    expected = {'reach_stack': {'reach', 'stack'},
                'effective_top_tube_stack': {'effective_top_tube', 'stack'}}
    if mode not in expected:
        raise ValueError(f'Unknown geometry control mode: {mode}')
    if not isinstance(values, dict) or set(values) != expected[mode]:
        raise ValueError(f'{mode} requires exactly {sorted(expected[mode])}')
    if any(isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value)
           for value in values.values()):
        raise ValueError('Geometry controls must be finite numbers')
    stack = values['stack']
    reach = (values['reach'] if mode == 'reach_stack' else
             values['effective_top_tube'] - stack / math.tan(math.radians(document.geometry.seat_angle)))
    # Avoid changing a value or its evidence solely due to floating-point roundoff.
    if math.isclose(reach, document.geometry.reach, rel_tol=0, abs_tol=1e-10):
        reach = document.geometry.reach
    data = document.model_dump()
    data['geometry'].update(reach=reach, stack=stack)
    for field in ('reach', 'stack'):
        if data['geometry'][field] != getattr(document.geometry, field):
            data['evidence'][field] = FieldEvidence(basis='declared', note=f'Updated using {mode} controls.').model_dump()
    result = SpecDocument.model_validate(data)
    solve(result.geometry)
    return result
