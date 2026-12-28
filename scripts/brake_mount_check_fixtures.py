"""Golden fixtures for the Rust `brake_mount_check` (decision U4, lane L8).

Runs the 16 Python brake-evidence MCP tools on representative arguments and stores
each argument/response pair as tests/fixtures/mcp_parity/brake_mount_check/<tool>__<case>.json.

    PYTHONPATH=src python scripts/brake_mount_check_fixtures.py          # rewrite the fixtures
    PYTHONPATH=src python scripts/brake_mount_check_fixtures.py --check  # fail if a fixture is stale

Also writes brake_mount_check_numeric.json beside that folder: Python's own results for the float
helpers the Rust port reimplements (hypot, dist, fsum of products, unit, round(x, 9)).

Fixture shape: {"python_tool", "arguments", "expected"} for a result, or
{"python_tool", "arguments", "expected": null, "expected_error": "<message>"} for a refusal.
`arguments` are what the MCP client sent. When FastMCP rewrites a top-level string argument before the tool
sees it (a JSON object, array or null in a string), the fixture also says `"fastmcp_decodes": true`: the Rust
core takes structured arguments only, so that step is done by the MCP side (bikecraft-core-cli `fastmcp`).
A fixture that depends on the Python version says `"requires_python": "3.12"`; its result is the 3.12 one,
and the freshness check skips it on older interpreters (see PYTHON_312_ONLY).
"""
import asyncio
from decimal import Decimal
import json
import math
import random
import sys
from pathlib import Path

from bikecraft.geometry import unit
from bikecraft.server import mcp

OUT = Path(__file__).resolve().parents[1] / 'tests' / 'fixtures' / 'mcp_parity' / 'brake_mount_check'
EV = 'caliper and surface plate'
GENERIC = 'BikeCraft tool failed. Check the inputs or local server log and retry.'


def axis(point, direction):
    return {'point_mm': list(point), 'direction': list(direction)}


def plane(point, normal):
    return {'point_mm': list(point), 'outward_normal': list(normal)}


def meas(value, uncertainty=0.1, evidence=EV):
    return {'value_mm': value, 'uncertainty_mm': uncertainty, 'evidence': evidence}


def depth(value, uncertainty=0.1, evidence=EV):
    return {'depth_mm': value, 'uncertainty_mm': uncertainty, 'evidence': evidence}


def proj(value, uncertainty=0.1, evidence=EV):
    return {'projection_mm': value, 'uncertainty_mm': uncertainty, 'evidence': evidence}


Y_AXLE = axis((0, 0, 0), (0, 1, 0))
UP = (0, 0, 1)
DOWN = (0, 0, -1)
CASES = {}


def case(tool, name, **arguments):
    CASES[f'{tool}__{name}'] = (tool, arguments)


# -- single measurements: boss spacing, Paul reach, post mount X, Zipp D --------------------------
for tool, field, lo, hi in (('brake_boss_spacing_check', 'spacing_mm', 79, 82),
                            ('brake_paul_racer_reach_check', 'reach_mm', 57, 72)):
    mid = (lo + hi) / 2
    case(tool, 'empty')
    case(tool, 'within', **{field: mid, 'uncertainty_mm': 0.5, 'evidence': EV})
    case(tool, 'within_exact_bounds', **{field: lo + 0.3, 'uncertainty_mm': 0.3, 'evidence': EV})
    case(tool, 'within_integer_inputs', **{field: hi - 1, 'uncertainty_mm': 0, 'evidence': EV})
    case(tool, 'outside_low', **{field: lo - 2, 'uncertainty_mm': 0.5, 'evidence': EV})
    case(tool, 'outside_high', **{field: hi + 2, 'uncertainty_mm': 0.5, 'evidence': EV})
    case(tool, 'unknown_overlaps_bound', **{field: lo + 0.05, 'uncertainty_mm': 0.1, 'evidence': EV})
    case(tool, 'unknown_overlaps_upper', **{field: hi - 0.05, 'uncertainty_mm': 0.1, 'evidence': EV})
    case(tool, 'unknown_no_evidence', **{field: mid, 'uncertainty_mm': 0.5})
    case(tool, 'unknown_no_uncertainty', **{field: mid, 'evidence': EV})
    case(tool, 'unknown_value_only', **{field: mid})
    case(tool, 'error_uncertainty_not_below_value', **{field: 5, 'uncertainty_mm': 5, 'evidence': EV})
    case(tool, 'error_value_zero', **{field: 0, 'uncertainty_mm': 0, 'evidence': EV})
    case(tool, 'error_value_negative', **{field: -1, 'uncertainty_mm': 0, 'evidence': EV})
    case(tool, 'error_value_too_large', **{field: 1000.5, 'evidence': EV})
    case(tool, 'error_uncertainty_negative', **{field: mid, 'uncertainty_mm': -0.1, 'evidence': EV})
    case(tool, 'error_uncertainty_without_value', uncertainty_mm=0.1, evidence=EV)
    case(tool, 'error_evidence_blank', **{field: mid, 'uncertainty_mm': 0.1, 'evidence': '   '})
    case(tool, 'error_evidence_too_long', **{field: mid, 'uncertainty_mm': 0.1, 'evidence': 'x' * 501})
    case(tool, 'rejected_text_value', **{field: 'wide'})
    case(tool, 'rejected_unknown_argument', **{field: mid, 'colour': 'red'})

POST = 'sram_rear_post_mount'
ZIPP = 'zipp_rear_iso_6_bolt'
for tool, config, hubs, nominal, width in (
        ('brake_post_mount_lateral_check', POST, ('10x135_qr', '12x142', '12x148_boost', '12x157_super_boost'), 9.2, None),
        ('brake_zipp_rotor_seat_check', ZIPP, ('10x135_qr', '12x135_thru_axle', '12x142', '10x135_thru_bolt'), 19.0, 0.2)):
    case(tool, 'empty')
    for hub in hubs:
        case(tool, f'in_interval_{hub}', configuration=config, hub_standard=hub,
             offset_mm={'10x135_qr': 5.7}.get(hub, 9.2) if tool.startswith('brake_post') else
             {'12x142': 19.0}.get(hub, 15.5), uncertainty_mm=0.05, evidence=EV)
    first = hubs[0]
    case(tool, 'outside_interval', configuration=config, hub_standard=hubs[1], offset_mm=12.5, uncertainty_mm=0.1, evidence=EV)
    case(tool, 'overlapping_bound', configuration=config, hub_standard='12x142', offset_mm=nominal + (width or 0.1), uncertainty_mm=0.1, evidence=EV)
    case(tool, 'negative_offset_allowed', configuration=config, hub_standard=first, offset_mm=-4.2, uncertainty_mm=0.1, evidence=EV)
    case(tool, 'unknown_no_evidence', configuration=config, hub_standard=hubs[1], offset_mm=nominal, uncertainty_mm=0.1)
    case(tool, 'unknown_no_uncertainty', configuration=config, hub_standard=hubs[1], offset_mm=nominal, evidence=EV)
    case(tool, 'unknown_no_measurement', configuration=config, hub_standard=hubs[1])
    case(tool, 'unsupported_hub', configuration=config, hub_standard='12x150_dh', offset_mm=nominal, uncertainty_mm=0.1, evidence=EV)
    case(tool, 'hub_missing', configuration=config, offset_mm=nominal, uncertainty_mm=0.1, evidence=EV)
    case(tool, 'unsupported_configuration', configuration='sram_front_post_mount', hub_standard=hubs[1], offset_mm=nominal, uncertainty_mm=0.1, evidence=EV)
    case(tool, 'configuration_missing', hub_standard=hubs[1], offset_mm=nominal, uncertainty_mm=0.1, evidence=EV)
    case(tool, 'error_offset_out_of_range', configuration=config, hub_standard=hubs[1], offset_mm=-1000.5, evidence=EV)
    case(tool, 'error_uncertainty_without_offset', configuration=config, hub_standard=hubs[1], uncertainty_mm=0.1, evidence=EV)
    case(tool, 'error_evidence_blank', configuration=config, hub_standard=hubs[1], offset_mm=nominal, uncertainty_mm=0.1, evidence='')
    case(tool, 'rejected_text_offset', configuration=config, hub_standard=hubs[1], offset_mm='nine')
# the Zipp tolerance decides within/outside, so cover both sides explicitly
case('brake_zipp_rotor_seat_check', 'within_tolerance_band', configuration=ZIPP, hub_standard='12x142', offset_mm=19.15, uncertainty_mm=0.04, evidence=EV)
case('brake_zipp_rotor_seat_check', 'outside_tolerance_band', configuration=ZIPP, hub_standard='12x142', offset_mm=19.5, uncertainty_mm=0.04, evidence=EV)
case('brake_post_mount_lateral_check', 'nominal_outside_interval_close', configuration=POST, hub_standard='12x142', offset_mm=9.5, uncertainty_mm=0.2, evidence=EV)
case('brake_post_mount_lateral_check', 'nominal_at_interval_edge', configuration=POST, hub_standard='12x142', offset_mm=9.3, uncertainty_mm=0.1, evidence=EV)

# -- bolt projection -------------------------------------------------------------------------------
FD0 = 'sram_rear_flat_mount_fd0'
tool = 'brake_bolt_projection_check'
case(tool, 'empty')
case(tool, 'both_within', configuration=FD0, bolt_1=proj(6.0), bolt_2=proj(5.5))
case(tool, 'within_exact_bounds', configuration=FD0, bolt_1=proj(5.3, 0.3), bolt_2=proj(6.7, 0.3))
case(tool, 'one_outside', configuration=FD0, bolt_1=proj(6.0), bolt_2=proj(8.0))
case(tool, 'outside_beats_unknown', configuration=FD0, bolt_1=proj(8.0))
case(tool, 'negative_projection_outside', configuration=FD0, bolt_1=proj(-1.5), bolt_2=proj(6.0))
case(tool, 'one_bolt_missing', configuration=FD0, bolt_1=proj(6.0))
case(tool, 'overlapping_bound', configuration=FD0, bolt_1=proj(5.05), bolt_2=proj(6.0))
case(tool, 'no_evidence', configuration=FD0, bolt_1={'projection_mm': 6.0, 'uncertainty_mm': 0.1}, bolt_2=proj(6.0))
case(tool, 'no_uncertainty', configuration=FD0, bolt_1={'projection_mm': 6.0, 'evidence': EV}, bolt_2=proj(6.0))
case(tool, 'unsupported_configuration', configuration='sram_rear_post_mount', bolt_1=proj(6.0), bolt_2=proj(6.0))
case(tool, 'configuration_missing', bolt_1=proj(6.0), bolt_2=proj(6.0))
case(tool, 'error_projection_out_of_range', configuration=FD0, bolt_1=proj(1001.0), bolt_2=proj(6.0))
case(tool, 'error_uncertainty_without_projection', configuration=FD0, bolt_1={'uncertainty_mm': 0.1})
case(tool, 'error_evidence_blank', configuration=FD0, bolt_1=proj(6.0, 0.1, ' '), bolt_2=proj(6.0))
case(tool, 'error_second_bolt_negative_uncertainty', configuration=FD0, bolt_1=proj(6.0), bolt_2=proj(6.0, -0.1))
case(tool, 'rejected_unknown_field', configuration=FD0, bolt_1={'projection_mm': 6.0, 'torque': 9.0})

# -- complete thread depth (front and rear post mount) --------------------------------------------
tool = 'brake_post_mount_thread_check'
case(tool, 'empty')
for config in ('sram_rear_post_mount', 'sram_front_post_mount'):
    short = config.split('_')[1]
    case(tool, f'{short}_both_within', configuration=config, boss_1=depth(13.0), boss_2=depth(12.5))
    case(tool, f'{short}_within_at_minimum', configuration=config, boss_1=depth(12.5, 0.5), boss_2=depth(12.0, 0.0))
    case(tool, f'{short}_one_outside', configuration=config, boss_1=depth(13.0), boss_2=depth(9.0))
    case(tool, f'{short}_zero_depth_outside', configuration=config, boss_1=depth(0.0, 0.0), boss_2=depth(13.0))
    case(tool, f'{short}_one_boss_missing', configuration=config, boss_1=depth(13.0))
    case(tool, f'{short}_overlapping_minimum', configuration=config, boss_1=depth(12.05), boss_2=depth(13.0))
    case(tool, f'{short}_no_evidence', configuration=config, boss_1={'depth_mm': 13.0, 'uncertainty_mm': 0.1}, boss_2=depth(13.0))
case(tool, 'unsupported_configuration', configuration='sram_rear_flat_mount_fd0', boss_1=depth(13.0), boss_2=depth(13.0))
case(tool, 'error_uncertainty_exceeds_depth', configuration='sram_rear_post_mount', boss_1=depth(0.05, 0.1))
case(tool, 'error_depth_negative', configuration='sram_rear_post_mount', boss_1=depth(-1.0))
case(tool, 'error_second_boss_blank_evidence', configuration='sram_front_post_mount', boss_1=depth(13.0), boss_2=depth(13.0, 0.1, ''))
case(tool, 'rejected_boolean_depth', configuration='sram_rear_post_mount', boss_1={'depth_mm': True})

# -- rear flat mount A, section thickness, C ---------------------------------------------------------
tool = 'brake_rear_flat_mount_height'
HEIGHT = {'axle': Y_AXLE, 'forward_face': plane((12, 0, 16), UP), 'rear_face': plane((-22, 0, 16.2), UP),
          'uncertainty_mm': 0.05, 'evidence': EV}
case(tool, 'rotor_140_measured', rotor_diameter_mm=140, datums=HEIGHT)
for rotor in (160, 180, 200, 220):
    case(tool, f'rotor_{rotor}_measured', rotor_diameter_mm=rotor, datums={**HEIGHT, 'forward_face': plane((12, 0, rotor / 10 - 0.0), UP)})
case(tool, 'tilted_axle_not_parallel', rotor_diameter_mm=160, datums={**HEIGHT, 'axle': axis((0, 0, 0), (0, 1, 0.01))})
case(tool, 'faces_not_same_orientation', rotor_diameter_mm=160, datums={**HEIGHT, 'rear_face': plane((-22, 0, -21), DOWN)})
case(tool, 'one_face_not_parallel', rotor_diameter_mm=160, datums={**HEIGHT, 'rear_face': plane((-22, 0, 16), (0, 0.001, 1))})
case(tool, 'unnormalised_vectors_and_offsets', rotor_diameter_mm=180, datums={
    'axle': axis((3.25, -7.5, 1.125), (0, 2, 0)), 'forward_face': plane((15, 2, 27.375), (0, 0, 3)),
    'rear_face': plane((-9, 4, 27.5), (0, 0, 0.5)), 'uncertainty_mm': 0.0, 'evidence': ' padded evidence '})
case(tool, 'oblique_normals', rotor_diameter_mm=200, datums={
    'axle': axis((1.1, 2.2, 3.3), (0, 1, 0)), 'forward_face': plane((10.3, 4.4, 30.7), (0.6, 0, 0.8)),
    'rear_face': plane((-5.9, 0.1, 40.2), (0.6, 0, 0.8)), 'uncertainty_mm': 0.123, 'evidence': EV})
case(tool, 'rejected_rotor_not_in_table', rotor_diameter_mm=150, datums=HEIGHT)
case(tool, 'rotor_as_float', rotor_diameter_mm=160.0, datums=HEIGHT)
case(tool, 'rejected_zero_direction', rotor_diameter_mm=160, datums={**HEIGHT, 'axle': axis((0, 0, 0), (0, 0, 0))})
case(tool, 'rejected_blank_evidence', rotor_diameter_mm=160, datums={**HEIGHT, 'evidence': '  '})
case(tool, 'rejected_missing_datums', rotor_diameter_mm=160)
case(tool, 'rejected_coordinate_range', rotor_diameter_mm=160, datums={**HEIGHT, 'forward_face': plane((10001, 0, 16), UP)})

tool = 'brake_rear_flat_mount_thickness'
BOSS = {'caliper_face': plane((0, 0, 10.2), UP), 'washer_seat': plane((0, 0, 0), DOWN), 'uncertainty_mm': 0.1, 'evidence': EV}
for nominal in (10, 15, 20, 25, 30, 35):
    case(tool, f'nominal_{nominal}', nominal_thickness_mm=nominal, datums={
        'forward_boss': {**BOSS, 'caliper_face': plane((0, 0, nominal + 0.2), UP)},
        'rear_boss': {**BOSS, 'caliper_face': plane((0, 0, nominal - 0.3), UP)}})
case(tool, 'both_within', nominal_thickness_mm=10, datums={'forward_boss': BOSS, 'rear_boss': BOSS})
case(tool, 'within_exact_bounds', nominal_thickness_mm=10, datums={
    'forward_boss': {**BOSS, 'caliper_face': plane((0, 0, 10.4), UP), 'uncertainty_mm': 0.1},
    'rear_boss': {**BOSS, 'caliper_face': plane((0, 0, 9.6), UP), 'uncertainty_mm': 0.1}})
case(tool, 'one_outside', nominal_thickness_mm=10, datums={'forward_boss': BOSS, 'rear_boss': {**BOSS, 'caliper_face': plane((0, 0, 12), UP)}})
case(tool, 'overlapping_bound', nominal_thickness_mm=10, datums={'forward_boss': {**BOSS, 'caliper_face': plane((0, 0, 10.55), UP)}, 'rear_boss': BOSS})
case(tool, 'no_bosses', nominal_thickness_mm=10, datums={})
case(tool, 'one_boss_only', nominal_thickness_mm=15, datums={'rear_boss': {**BOSS, 'caliper_face': plane((0, 0, 15), UP)}})
case(tool, 'faces_not_opposed', nominal_thickness_mm=10, datums={'forward_boss': {**BOSS, 'washer_seat': plane((0, 0, 0), UP)}, 'rear_boss': BOSS})
case(tool, 'reversed_faces_negative_thickness', nominal_thickness_mm=10, datums={'forward_boss': {**BOSS, 'caliper_face': plane((0, 0, -10), UP)}, 'rear_boss': BOSS})
case(tool, 'zero_thickness', nominal_thickness_mm=10, datums={'forward_boss': {**BOSS, 'caliper_face': plane((0, 0, 0), UP)}, 'rear_boss': BOSS})
case(tool, 'uncertainty_larger_than_thickness', nominal_thickness_mm=10, datums={'forward_boss': {**BOSS, 'caliper_face': plane((0, 0, 0.2), UP), 'uncertainty_mm': 0.5}, 'rear_boss': BOSS})
case(tool, 'oblique_normals', nominal_thickness_mm=20, datums={'forward_boss': {**BOSS, 'caliper_face': plane((3.1, 1.2, 14.7), (0.6, 0, 0.8)), 'washer_seat': plane((-2.9, 0.4, -4.9), (-0.6, 0, -0.8))}, 'rear_boss': BOSS})
case(tool, 'rejected_nominal', nominal_thickness_mm=12, datums={'forward_boss': BOSS})
case(tool, 'rejected_boss_missing_field', nominal_thickness_mm=10, datums={'forward_boss': {'caliper_face': plane((0, 0, 10), UP), 'uncertainty_mm': 0.1, 'evidence': EV}})

tool = 'brake_rear_flat_mount_lateral'
LATERAL = {'dropout_face': plane((0, 0, 0), (0, 1, 0)), 'forward_slot': axis((17, 7.05, 0), UP),
           'rear_slot': axis((-17, 7.0, 0), DOWN), 'uncertainty_mm': 0.05, 'evidence': EV}
for hub, offset in ((135, 3.55), (142, 7.05), (148, 7.05), (157, 7.05)):
    case(tool, f'hub_{hub}', hub_spacing_mm=hub, datums={**LATERAL, 'forward_slot': axis((17, offset, 0), UP),
                                                         'rear_slot': axis((-17, offset + 0.12, 0), UP)})
case(tool, 'one_slot_not_parallel', hub_spacing_mm=142, datums={**LATERAL, 'rear_slot': axis((-17, 7, 0), (0, 1, 0))})
case(tool, 'both_slots_not_parallel', hub_spacing_mm=142, datums={**LATERAL, 'forward_slot': axis((17, 7, 0), (0, 1, 0)), 'rear_slot': axis((-17, 7, 0), (0, 1, 1))})
case(tool, 'slots_missing', hub_spacing_mm=142, datums={'dropout_face': LATERAL['dropout_face'], 'uncertainty_mm': 0.05, 'evidence': EV})
case(tool, 'forward_slot_only', hub_spacing_mm=135, datums={**LATERAL, 'rear_slot': None})
case(tool, 'negative_offset', hub_spacing_mm=142, datums={**LATERAL, 'forward_slot': axis((17, -2.5, 0), UP)})
case(tool, 'oblique_dropout_face', hub_spacing_mm=148, datums={'dropout_face': plane((1.5, 2.5, -0.5), (0, 0.8, 0.6)),
                                                              'forward_slot': axis((5.5, 9.1, 3.3), (0, 0.6, -0.8)),
                                                              'rear_slot': axis((-5.5, 9.2, 3.1), (0, -0.6, 0.8)), 'uncertainty_mm': 0.2, 'evidence': EV})
case(tool, 'rejected_hub_spacing', hub_spacing_mm=150, datums=LATERAL)
case(tool, 'rejected_missing_uncertainty', hub_spacing_mm=142, datums={'dropout_face': LATERAL['dropout_face'], 'evidence': EV})

# -- rear flat mount report -------------------------------------------------------------------------
tool = 'brake_rear_flat_mount_report'
REPORT = {
    'rotor_diameter_mm': 160, 'hub_spacing_mm': 142, 'nominal_thickness_mm': 10, 'evidence': EV,
    'axle': Y_AXLE, 'dropout_face': plane((0, 0, 0), (0, 1, 0)),
    'forward_face': plane((0, 0, 21), UP), 'rear_face': plane((0, 0, 21.1), UP),
    'forward_slot': axis((17, 7.05, 0), UP), 'rear_slot': axis((-17, 7.1, 0), UP),
    'forward_washer_seat': plane((0, 0, 10.9), DOWN), 'rear_washer_seat': plane((0, 0, 11.4), DOWN),
    'height_uncertainty_mm': 0.05, 'lateral_uncertainty_mm': 0.05, 'spacing_uncertainty_mm': 0.1,
    'forward_thickness_uncertainty_mm': 0.1, 'rear_thickness_uncertainty_mm': 0.1,
}


def without(source, *keys):
    return {k: v for k, v in source.items() if k not in keys}


case(tool, 'complete', request=REPORT)
case(tool, 'complete_hub_135_rotor_220', request={**REPORT, 'hub_spacing_mm': 135, 'rotor_diameter_mm': 220, 'nominal_thickness_mm': 35})
case(tool, 'required_only', request={'rotor_diameter_mm': 140, 'hub_spacing_mm': 148, 'nominal_thickness_mm': 15, 'evidence': EV})
case(tool, 'height_only', request=without(REPORT, 'dropout_face', 'forward_slot', 'rear_slot', 'forward_washer_seat', 'rear_washer_seat',
                                          'lateral_uncertainty_mm', 'spacing_uncertainty_mm', 'forward_thickness_uncertainty_mm', 'rear_thickness_uncertainty_mm'))
case(tool, 'lateral_only', request={**without(REPORT, 'axle', 'forward_face', 'rear_face', 'forward_washer_seat', 'rear_washer_seat',
                                              'height_uncertainty_mm', 'spacing_uncertainty_mm', 'forward_thickness_uncertainty_mm', 'rear_thickness_uncertainty_mm')})
case(tool, 'lateral_slot_missing', request=without(REPORT, 'rear_slot'))
case(tool, 'forward_boss_only', request=without(REPORT, 'rear_thickness_uncertainty_mm'))
case(tool, 'rear_boss_only', request=without(REPORT, 'forward_washer_seat'))
case(tool, 'bosses_without_other_data', request={**REPORT, 'axle': None, 'forward_slot': None, 'rear_slot': None, 'dropout_face': None})
case(tool, 'dropout_not_parallel_to_axle', request={**REPORT, 'dropout_face': plane((0, 0, 0), (1, 0, 0))})
case(tool, 'lateral_uncertainty_missing', request=without(REPORT, 'lateral_uncertainty_mm'))
case(tool, 'dropout_without_axle_lateral_still_measured', request=without(REPORT, 'axle'))
case(tool, 'spacing_inconsistent_faces', request={**REPORT, 'rear_face': plane((0, 0, 21.1), DOWN)})
case(tool, 'spacing_axle_not_perpendicular', request={**REPORT, 'axle': axis((0, 0, 0), (0, 1, 0.02))})
case(tool, 'spacing_slots_not_parallel_to_faces', request={**REPORT, 'forward_slot': axis((17, 7.05, 0), (1, 0, 0))})
case(tool, 'spacing_rear_slot_not_parallel', request={**REPORT, 'rear_slot': axis((-17, 7.1, 0), (1, 0, 0))})
case(tool, 'spacing_with_lateral_offsets_between_slots', request={**REPORT, 'forward_slot': axis((17.25, 7.05, 9), UP), 'rear_slot': axis((-16.5, 7.1, -3), UP)})
case(tool, 'bosses_not_opposed', request={**REPORT, 'forward_washer_seat': plane((0, 0, 10.9), UP)})
case(tool, 'padded_evidence_is_stripped', request={**REPORT, 'evidence': '  spaced out  '})
case(tool, 'rejected_blank_evidence', request={**REPORT, 'evidence': ''})
case(tool, 'rejected_unknown_field', request={**REPORT, 'colour': 'red'})
case(tool, 'rejected_missing_rotor', request=without(REPORT, 'rotor_diameter_mm'))
case(tool, 'rejected_uncertainty_range', request={**REPORT, 'height_uncertainty_mm': 1000.5})

# -- front flat mount: slots and bracket --------------------------------------------------------------
tool = 'brake_front_flat_thru_slots'
SLOTS = {'upper_slot': {'overall_width': meas(8.0), 'minor_dimension': meas(5.2, 0.02)},
         'lower_slot': {'overall_width': meas(7.5), 'minor_dimension': meas(5.15, 0.02)}}
case(tool, 'empty', datums={})
case(tool, 'all_within', datums=SLOTS)
EDGE_SLOT = {'overall_width': meas(7.95, 0.75), 'minor_dimension': meas(5.2, 0.1)}
case(tool, 'within_exact_bounds', datums={'upper_slot': EDGE_SLOT, 'lower_slot': EDGE_SLOT})
case(tool, 'one_outside', datums={**SLOTS, 'lower_slot': {'overall_width': meas(9.5), 'minor_dimension': meas(5.15, 0.02)}})
case(tool, 'minor_dimension_outside', datums={'upper_slot': {'minor_dimension': meas(6.0)}, 'lower_slot': SLOTS['lower_slot']})
case(tool, 'upper_only', datums={'upper_slot': SLOTS['upper_slot']})
case(tool, 'partial_slot', datums={**SLOTS, 'lower_slot': {'overall_width': meas(7.5)}})
case(tool, 'overlapping_bound', datums={'upper_slot': {'overall_width': meas(7.25), 'minor_dimension': meas(5.2, 0.02)}, 'lower_slot': SLOTS['lower_slot']})
case(tool, 'no_evidence', datums={'upper_slot': {'overall_width': {'value_mm': 8.0, 'uncertainty_mm': 0.1}}})
case(tool, 'empty_slot_objects', datums={'upper_slot': {}, 'lower_slot': {}})
case(tool, 'error_uncertainty_not_below_value', datums={'upper_slot': {'minor_dimension': meas(0.1, 0.1)}})
case(tool, 'error_blank_evidence', datums={'lower_slot': {'overall_width': meas(8.0, 0.1, ' ')}})
case(tool, 'rejected_unknown_slot', datums={'middle_slot': {}})

tool = 'brake_front_flat_mount_bracket'
BRACKET = {
    'axle': Y_AXLE, 'upper_face': plane((0, 0, 11), UP), 'lower_face': plane((0, 0, 11.2), UP),
    'lower_bore': axis((23.5, 0, 5), UP), 'uncertainty_mm': 0.05, 'evidence': EV,
}
LAT = {'dropout_face': plane((0, 0, 0), (0, 1, 0)), 'upper_bore': axis((30, -1.7, 15), UP), 'uncertainty_mm': 0.05}
LOWER_LAT = axis((23.5, -1.7, 5), UP)
DEPTHS = {'upper_bore': depth(10.5), 'lower_bore': depth(9.0)}
for pair, a, b in (('140/160', 11, 23.5), ('160/180', 16.7, 32), ('180/200', 22.4, 40.5), ('200/220', 28.1, 49)):
    case(tool, f'row_{pair.replace("/", "_")}', rotor_pair=pair, datums={
        **BRACKET, 'upper_face': plane((0, 0, a), UP), 'lower_face': plane((0, 0, a + 0.15), UP), 'lower_bore': axis((b, 0, 3), UP)})
case(tool, 'measured_basic', rotor_pair='140/160', datums=BRACKET)
case(tool, 'lower_bore_missing', rotor_pair='140/160', datums=without(BRACKET, 'lower_bore'))
case(tool, 'inconsistent_face_normals', rotor_pair='140/160', datums={**BRACKET, 'lower_face': plane((0, 0, 11.2), DOWN)})
case(tool, 'axle_not_parallel_to_faces', rotor_pair='140/160', datums={**BRACKET, 'axle': axis((0, 0, 0), (0, 1, 0.05))})
case(tool, 'lower_bore_not_normal_to_face', rotor_pair='140/160', datums={**BRACKET, 'lower_bore': axis((23.5, 0, 5), (1, 0, 1))})
case(tool, 'lower_bore_through_axle_plane', rotor_pair='140/160', datums={**BRACKET, 'lower_bore': axis((0, 0, 5), UP), 'uncertainty_mm': 0.5})
case(tool, 'lower_bore_on_negative_side', rotor_pair='160/180', datums={**BRACKET, 'lower_bore': axis((-32, 0, 5), UP)})
case(tool, 'oblique_geometry', rotor_pair='180/200', datums={
    'axle': axis((1.5, -2.5, 0.25), (0, 1, 0)), 'upper_face': plane((0.7, 3, 22.9), (0.6, 0, 0.8)),
    'lower_face': plane((-0.5, 1, 23.8), (0.6, 0, 0.8)), 'lower_bore': axis((41.3, 5, 3.3), (0.6, 0, 0.8)),
    'uncertainty_mm': 0.123, 'evidence': EV})
case(tool, 'lateral_measured', rotor_pair='140/160', datums={**BRACKET, 'lateral': {**LAT, 'upper_bore': axis((30, -1.65, 15), UP)}})
case(tool, 'lateral_lower_bore_from_main_datums', rotor_pair='140/160', datums={**BRACKET, 'lower_bore': LOWER_LAT, 'lateral': LAT})
case(tool, 'lateral_upper_bore_missing', rotor_pair='140/160', datums={**BRACKET, 'lower_bore': LOWER_LAT, 'lateral': without(LAT, 'upper_bore')})
case(tool, 'lateral_lower_bore_missing', rotor_pair='140/160', datums={**without(BRACKET, 'lower_bore'), 'lateral': LAT})
case(tool, 'lateral_bores_share_axis', rotor_pair='140/160', datums={**BRACKET, 'lower_bore': LOWER_LAT, 'lateral': {**LAT, 'upper_bore': axis((23.5, -1.7, 15), UP)}})
case(tool, 'lateral_axle_not_normal_to_dropout', rotor_pair='140/160', datums={**BRACKET, 'lower_bore': LOWER_LAT, 'lateral': {**LAT, 'dropout_face': plane((0, 0, 0), (1, 0, 0))}})
case(tool, 'lateral_bore_not_parallel_to_dropout', rotor_pair='140/160', datums={**BRACKET, 'lower_bore': LOWER_LAT, 'lateral': {**LAT, 'upper_bore': axis((30, -1.7, 15), (0, 1, 0))}})
case(tool, 'lateral_with_own_uncertainty', rotor_pair='140/160', datums={**BRACKET, 'lower_bore': LOWER_LAT, 'lateral': {**LAT, 'uncertainty_mm': 0.3}})
case(tool, 'thread_depths_both', rotor_pair='140/160', datums={**BRACKET, 'complete_thread_depth': DEPTHS})
case(tool, 'thread_depths_within', rotor_pair='140/160', datums={**BRACKET, 'complete_thread_depth': {'upper_bore': depth(11.0), 'lower_bore': depth(10.5, 0.5)}})
case(tool, 'thread_depths_outside', rotor_pair='140/160', datums={**BRACKET, 'complete_thread_depth': {'upper_bore': depth(11.0), 'lower_bore': depth(6.0)}})
case(tool, 'thread_depths_upper_only', rotor_pair='140/160', datums={**BRACKET, 'complete_thread_depth': {'upper_bore': depth(11.0)}})
case(tool, 'thread_depths_empty', rotor_pair='140/160', datums={**BRACKET, 'complete_thread_depth': {}})
case(tool, 'lateral_and_thread_depths', rotor_pair='200/220', datums={**BRACKET, 'lower_bore': LOWER_LAT, 'lateral': LAT, 'complete_thread_depth': DEPTHS})
case(tool, 'error_thread_depth_uncertainty_exceeds_depth', rotor_pair='140/160', datums={**BRACKET, 'complete_thread_depth': {'upper_bore': depth(0.05, 0.1)}})
case(tool, 'rejected_rotor_pair', rotor_pair='150/170', datums=BRACKET)
case(tool, 'rejected_missing_axle', rotor_pair='140/160', datums=without(BRACKET, 'axle'))
case(tool, 'rejected_zero_normal', rotor_pair='140/160', datums={**BRACKET, 'upper_face': plane((0, 0, 11), (0, 0, 0))})

# -- Shimano rear IS mount ------------------------------------------------------------------------------
tool = 'brake_is_rear_mount_report'
LUG_M = {'bore': meas(6.2, 0.02), 'axle_radius': meas(78.1, 0.02), 'thickness': meas(7.5, 0.02), 'hub_face_offset': meas(0.5, 0.02)}
LUG_N = {'bore': meas(6.2, 0.02), 'axle_radius': meas(39.9, 0.02), 'thickness': meas(7.5, 0.02), 'hub_face_offset': meas(0.5, 0.02)}
FULL = {'mount': 'seat_stay', 'hub': '135_qr', 'spacing': meas(51.0, 0.02), 'lug_m': LUG_M, 'lug_n': LUG_N}
case(tool, 'minimal_seat_stay', request={'mount': 'seat_stay', 'hub': '135_qr'})
case(tool, 'minimal_chainstay', request={'mount': 'chainstay', 'hub': '148_e_thru'})
for mount in ('seat_stay', 'chainstay'):
    for hub, offset in (('135_qr', 0.5), ('142_e_thru', 3.0), ('148_e_thru', 3.0)):
        case(tool, f'{mount}_{hub}_all_within', request={
            **FULL, 'mount': mount, 'hub': hub,
            'lug_m': {**LUG_M, 'hub_face_offset': meas(offset, 0.02)}, 'lug_n': {**LUG_N, 'hub_face_offset': meas(offset, 0.02)}})
case(tool, 'hub_offset_outside_for_other_hub', request={**FULL, 'hub': '142_e_thru'})
case(tool, 'negative_hub_offset_within_135', request={**FULL, 'lug_m': {**LUG_M, 'hub_face_offset': meas(-0.1, 0.02)}})
case(tool, 'spacing_outside', request={**FULL, 'spacing': meas(52.0)})
case(tool, 'lug_m_bore_outside', request={**FULL, 'lug_m': {**LUG_M, 'bore': meas(6.6, 0.02)}})
case(tool, 'lug_n_thickness_outside', request={**FULL, 'lug_n': {**LUG_N, 'thickness': meas(9.0, 0.02)}})
case(tool, 'lug_m_missing', request={**FULL, 'lug_m': None})
case(tool, 'lug_n_partial', request={**FULL, 'lug_n': {'bore': meas(6.2, 0.02)}})
case(tool, 'overlapping_bound', request={**FULL, 'spacing': meas(51.1, 0.05)})
case(tool, 'dimension_without_evidence', request={**FULL, 'spacing': {'value_mm': 51.0, 'uncertainty_mm': 0.02}})
case(tool, 'error_spacing_uncertainty_too_large', request={**FULL, 'spacing': meas(0.05, 0.05)})
case(tool, 'error_lug_n_bore_blank_evidence', request={**FULL, 'lug_n': {**LUG_N, 'bore': meas(6.2, 0.02, ' ')}})
case(tool, 'error_hub_offset_out_of_range', request={**FULL, 'lug_m': {**LUG_M, 'hub_face_offset': meas(-1000.5, 0.02)}})
for mount, rotor, angle, unc, ev, label in (
        ('chainstay', 160.0, 70.0, 1.0, 'protractor', 'chainstay_within'),
        ('chainstay', 160.0, 56.0, 0.0, 'protractor', 'chainstay_at_minimum'),
        ('chainstay', 160.0, 40.0, 1.0, 'protractor', 'chainstay_outside'),
        ('chainstay', 160.0, 56.5, 1.0, 'protractor', 'chainstay_overlapping'),
        ('seat_stay', 180.0, 120.0, 2.0, 'protractor', 'seat_stay_within'),
        ('seat_stay', 180.0, 201.0, 0.0, 'protractor', 'seat_stay_at_maximum'),
        ('seat_stay', 180.0, 215.0, 2.0, 'protractor', 'seat_stay_outside'),
        ('seat_stay', 180.0, 0.5, 1.0, 'protractor', 'seat_stay_interval_below_zero'),
        ('seat_stay', 180.0, 359.5, 1.0, 'protractor', 'seat_stay_interval_above_360'),
        ('seat_stay', 139.0, 120.0, 2.0, 'protractor', 'rotor_below_supported_range'),
        ('seat_stay', 203.5, 120.0, 2.0, 'protractor', 'rotor_above_supported_range'),
        ('seat_stay', 203.0, 120.0, 2.0, None, 'no_evidence_still_classified'),
        ('seat_stay', 180.0, 120.0, None, 'protractor', 'no_uncertainty')):
    clocking = {'rotor_diameter_mm': rotor, 'angle_i_deg': angle}
    if unc is not None:
        clocking['uncertainty_deg'] = unc
    if ev is not None:
        clocking['evidence'] = ev
    case(tool, f'clocking_{label}', request={'mount': mount, 'hub': '142_e_thru', 'clocking': clocking})
case(tool, 'clocking_with_blank_evidence', request={'mount': 'seat_stay', 'hub': '142_e_thru', 'clocking': {'rotor_diameter_mm': 160.0, 'angle_i_deg': 100.0, 'uncertainty_deg': 1.0, 'evidence': '   '}})
case(tool, 'clocking_with_full_report', request={**FULL, 'clocking': {'rotor_diameter_mm': 160.0, 'angle_i_deg': 100.0, 'uncertainty_deg': 1.0, 'evidence': 'protractor'}})
case(tool, 'rejected_mount', request={'mount': 'fork', 'hub': '135_qr'})
case(tool, 'rejected_hub', request={'mount': 'seat_stay', 'hub': '110_qr'})
case(tool, 'rejected_clocking_rotor_zero', request={'mount': 'seat_stay', 'hub': '135_qr', 'clocking': {'rotor_diameter_mm': 0.0, 'angle_i_deg': 10.0}})
case(tool, 'rejected_clocking_angle_range', request={'mount': 'seat_stay', 'hub': '135_qr', 'clocking': {'rotor_diameter_mm': 160.0, 'angle_i_deg': 361.0}})
case(tool, 'rejected_clocking_evidence_too_long', request={'mount': 'seat_stay', 'hub': '135_qr', 'clocking': {'rotor_diameter_mm': 160.0, 'angle_i_deg': 90.0, 'evidence': 'x' * 501}})
case(tool, 'rejected_missing_hub', request={'mount': 'seat_stay'})

# -- SRAM IS fork -------------------------------------------------------------------------------------------
IS = 'sram_is_fork_mount'
tool = 'brake_is_fork_hole_check'
case(tool, 'empty')
case(tool, 'all_within', configuration=IS, spacing=meas(51.0, 0.02), upper_bore=meas(6.2, 0.02), lower_bore=meas(6.3, 0.02))
case(tool, 'within_exact_bounds', configuration=IS, spacing=meas(50.9, 0.0), upper_bore=meas(6.05, 0.0), lower_bore=meas(6.35, 0.0))
case(tool, 'spacing_outside', configuration=IS, spacing=meas(52.0), upper_bore=meas(6.2, 0.02), lower_bore=meas(6.3, 0.02))
case(tool, 'bore_outside', configuration=IS, spacing=meas(51.0, 0.02), upper_bore=meas(6.2, 0.02), lower_bore=meas(7.0, 0.02))
case(tool, 'overlapping_bound', configuration=IS, spacing=meas(51.1, 0.05), upper_bore=meas(6.2, 0.02), lower_bore=meas(6.3, 0.02))
case(tool, 'one_dimension_only', configuration=IS, upper_bore=meas(6.2, 0.02))
case(tool, 'no_evidence', configuration=IS, spacing={'value_mm': 51.0, 'uncertainty_mm': 0.02})
case(tool, 'unsupported_configuration', configuration='sram_front_post_mount', spacing=meas(51.0, 0.02), upper_bore=meas(6.2, 0.02), lower_bore=meas(6.3, 0.02))
case(tool, 'configuration_missing', spacing=meas(51.0, 0.02))
case(tool, 'error_spacing_value_zero', configuration=IS, spacing=meas(0.0, 0.0))
case(tool, 'error_lower_bore_blank_evidence', configuration=IS, spacing=meas(51.0, 0.02), lower_bore=meas(6.3, 0.02, ''))
case(tool, 'error_upper_bore_uncertainty_without_value', configuration=IS, upper_bore={'uncertainty_mm': 0.1})
case(tool, 'rejected_text_value', configuration=IS, spacing={'value_mm': 'wide'})

tool = 'brake_is_fork_thickness_check'
case(tool, 'empty')
case(tool, 'both_within', configuration=IS, upper_lug=meas(4.0, 0.05), lower_lug=meas(4.5, 0.05))
case(tool, 'within_exact_bounds', configuration=IS, upper_lug=meas(3.7, 0.0), lower_lug=meas(5.3, 0.0))
case(tool, 'one_outside', configuration=IS, upper_lug=meas(4.0, 0.05), lower_lug=meas(6.0, 0.05))
case(tool, 'both_outside', configuration=IS, upper_lug=meas(3.0, 0.05), lower_lug=meas(6.0, 0.05))
case(tool, 'overlapping_bound', configuration=IS, upper_lug=meas(3.75, 0.1), lower_lug=meas(4.0, 0.05))
case(tool, 'one_lug_missing', configuration=IS, upper_lug=meas(4.0, 0.05))
case(tool, 'no_evidence', configuration=IS, upper_lug={'value_mm': 4.0, 'uncertainty_mm': 0.05}, lower_lug=meas(4.0, 0.05))
case(tool, 'unsupported_configuration', configuration='other', upper_lug=meas(4.0, 0.05), lower_lug=meas(4.0, 0.05))
case(tool, 'error_uncertainty_not_below_value', configuration=IS, upper_lug=meas(0.1, 0.1))
case(tool, 'error_evidence_too_long', configuration=IS, lower_lug=meas(4.0, 0.05, 'x' * 501))
case(tool, 'rejected_unknown_field', configuration=IS, upper_lug={'value_mm': 4.0, 'side': 'left'})

tool = 'brake_is_fork_axle_check'
AXLE = {'axle': Y_AXLE, 'upper_hole': axis((87.3, 4.0, 0), (0, 1, 0)), 'lower_hole': axis((49.7, 4.0, 0), (0, 1, 0)),
        'upper_uncertainty_mm': 0.02, 'lower_uncertainty_mm': 0.02, 'evidence': EV}
case(tool, 'empty')
case(tool, 'both_within', configuration=IS, datums=AXLE)
case(tool, 'within_exact_bounds', configuration=IS, datums={**AXLE, 'upper_hole': axis((87.2, 4.0, 0), (0, 1, 0)), 'upper_uncertainty_mm': 0.0, 'lower_hole': axis((49.8, 4.0, 0), (0, 1, 0)), 'lower_uncertainty_mm': 0.0})
case(tool, 'upper_outside', configuration=IS, datums={**AXLE, 'upper_hole': axis((88.5, 4.0, 0), (0, 1, 0))})
case(tool, 'lower_outside', configuration=IS, datums={**AXLE, 'lower_hole': axis((48.0, 4.0, 0), (0, 1, 0))})
case(tool, 'overlapping_bound', configuration=IS, datums={**AXLE, 'upper_hole': axis((87.21, 4.0, 0), (0, 1, 0)), 'upper_uncertainty_mm': 0.05})
case(tool, 'antiparallel_hole_direction', configuration=IS, datums={**AXLE, 'upper_hole': axis((87.3, 4.0, 0), (0, -1, 0)), 'lower_hole': axis((49.7, 4.0, 0), (0, -2, 0))})
case(tool, 'upper_hole_not_parallel', configuration=IS, datums={**AXLE, 'upper_hole': axis((87.3, 4.0, 0), (1, 1, 0))})
case(tool, 'both_holes_not_parallel', configuration=IS, datums={**AXLE, 'upper_hole': axis((87.3, 4.0, 0), (1, 1, 0)), 'lower_hole': axis((49.7, 4.0, 0), (0, 1, 0.1))})
case(tool, 'offset_diagonal_in_plane', configuration=IS, datums={
    'axle': axis((3.1, -2.2, 5.5), (0, 1, 0)), 'upper_hole': axis((3.1 + 61.7, 9.0, 5.5 + 61.7), (0, 1, 0)),
    'lower_hole': axis((3.1 - 35.0, 1.0, 5.5 + 35.2), (0, 1, 0)),
    'upper_uncertainty_mm': 0.011, 'lower_uncertainty_mm': 0.013, 'evidence': EV})
case(tool, 'tilted_but_parallel_axes', configuration=IS, datums={
    'axle': axis((0.5, 0.25, -0.75), (0.6, 0.8, 0)), 'upper_hole': axis((0.5 + 87.3 * 0.8, 0.25 - 87.3 * 0.6, -0.75), (0.6, 0.8, 0)),
    'lower_hole': axis((0.5 + 49.7 * 0.8, 0.25 - 49.7 * 0.6, -0.75), (-0.6, -0.8, 0)),
    'upper_uncertainty_mm': 0.02, 'lower_uncertainty_mm': 0.02, 'evidence': EV})
case(tool, 'unsupported_configuration', configuration='sram_front_post_mount', datums=AXLE)
case(tool, 'datums_missing', configuration=IS)
case(tool, 'padded_evidence_is_stripped', configuration=IS, datums={**AXLE, 'evidence': '  padded  '})
case(tool, 'rejected_blank_evidence', configuration=IS, datums={**AXLE, 'evidence': ''})
case(tool, 'rejected_zero_direction', configuration=IS, datums={**AXLE, 'axle': axis((0, 0, 0), (0, 0, 0))})
case(tool, 'rejected_missing_lower_hole', configuration=IS, datums=without(AXLE, 'lower_hole'))
case(tool, 'rejected_uncertainty_range', configuration=IS, datums={**AXLE, 'upper_uncertainty_mm': -0.1})


# -- tolerant top-level arguments and integer literals given as floats ---------------------------------------
case('brake_bolt_projection_check', 'unknown_top_level_argument_ignored', configuration=FD0, bolt_1=proj(6.0), bolt_2=proj(6.0), colour='red')
case('brake_rear_flat_mount_height', 'unknown_top_level_argument_ignored', rotor_diameter_mm=160, datums=HEIGHT, colour='red')
case('brake_rear_flat_mount_height', 'rejected_rotor_with_fraction', rotor_diameter_mm=160.5, datums=HEIGHT)
case('brake_rear_flat_mount_thickness', 'nominal_as_float', nominal_thickness_mm=10.0, datums={'forward_boss': BOSS, 'rear_boss': BOSS})
case('brake_rear_flat_mount_lateral', 'hub_as_float', hub_spacing_mm=142.0, datums=LATERAL)
case('brake_rear_flat_mount_report', 'literals_as_floats', request={**REPORT, 'rotor_diameter_mm': 160.0, 'hub_spacing_mm': 142.0, 'nominal_thickness_mm': 10.0})
case('brake_rear_flat_mount_report', 'unknown_top_level_argument_ignored', request=REPORT, colour='red')
case('brake_is_rear_mount_report', 'unknown_top_level_argument_ignored', request={'mount': 'seat_stay', 'hub': '135_qr'}, colour='red')
case('brake_front_flat_thru_slots', 'unknown_top_level_argument_ignored', datums=SLOTS, colour='red')
case('brake_front_flat_mount_bracket', 'unknown_top_level_argument_ignored', rotor_pair='140/160', datums=BRACKET, colour='red')
case('brake_is_fork_axle_check', 'unknown_top_level_argument_ignored', configuration=IS, datums=AXLE, colour='red')
case('brake_post_mount_lateral_check', 'unknown_top_level_argument_ignored', configuration=POST, hub_standard='12x142', offset_mm=9.2, uncertainty_mm=0.1, evidence=EV, colour='red')


# -- decimal arithmetic at the published bounds (Python's Decimal: 28 digits, half-even, shortest repr) ---
case('brake_boss_spacing_check', 'decimal_repr_tie_upper_bound', spacing_mm=81.999908447265625, uncertainty_mm=0.00009155273438, evidence=EV)
case('brake_boss_spacing_check', 'decimal_repr_tie_lower_bound', spacing_mm=79.000091552734375, uncertainty_mm=0.00009155273438, evidence=EV)
case('brake_boss_spacing_check', 'decimal_context_rounds_lower_bound', spacing_mm=79, uncertainty_mm=1e-27, evidence=EV)
case('brake_boss_spacing_check', 'decimal_context_rounds_upper_bound', spacing_mm=82, uncertainty_mm=1e-27, evidence=EV)
case('brake_boss_spacing_check', 'decimal_context_keeps_visible_difference', spacing_mm=79, uncertainty_mm=1e-12, evidence=EV)
case('brake_paul_racer_reach_check', 'decimal_context_rounds_lower_bound', reach_mm=57, uncertainty_mm=1e-28, evidence=EV)
case('brake_post_mount_lateral_check', 'decimal_context_rounds_nominal_edge', configuration=POST, hub_standard='12x142', offset_mm=9.2, uncertainty_mm=1e-30, evidence=EV)
case('brake_bolt_projection_check', 'decimal_context_rounds_bound', configuration=FD0, bolt_1=proj(5, 1e-28), bolt_2=proj(7, 1e-28))

# -- argument shapes: objects only (arrays refused), FastMCP's JSON-string decoding of top-level arguments --
case('brake_bolt_projection_check', 'bolt_positional_array_refused', configuration=FD0, bolt_1=[6, 0, 'caliper'], bolt_2=proj(6.0))
case('brake_bolt_projection_check', 'bolt_json_string_object_decoded', configuration=FD0, bolt_1=json.dumps(proj(6.0)), bolt_2=proj(6.0))
case('brake_bolt_projection_check', 'bolt_json_string_array_refused', configuration=FD0, bolt_1='[6, 0, "caliper"]', bolt_2=proj(6.0))
case('brake_bolt_projection_check', 'bolt_json_string_malformed_refused', configuration=FD0, bolt_1='{"projection_mm": ', bolt_2=proj(6.0))
case('brake_bolt_projection_check', 'bolt_json_string_null_is_missing', configuration=FD0, bolt_1='null', bolt_2=proj(6.0))
case('brake_bolt_projection_check', 'configuration_json_string_null_is_missing', configuration='null', bolt_1=proj(6.0), bolt_2=proj(6.0))
case('brake_boss_spacing_check', 'evidence_json_string_null_is_missing', spacing_mm=80.0, uncertainty_mm=0.5, evidence='null')
case('brake_boss_spacing_check', 'unknown_array_argument_ignored', spacing_mm=80.0, uncertainty_mm=0.5, evidence=EV, colour=[1, 2])
case('brake_boss_spacing_check', 'unknown_json_string_array_argument_ignored', spacing_mm=80.0, uncertainty_mm=0.5, evidence=EV, colour='[1, 2]')
case('brake_boss_spacing_check', 'known_scalar_given_array_refused', spacing_mm=[80.0], uncertainty_mm=0.5, evidence=EV)
case('brake_boss_spacing_check', 'number_as_json_string_refused', spacing_mm='80.5', uncertainty_mm=0.5, evidence=EV)
case('brake_boss_spacing_check', 'evidence_json_string_number_kept_as_text', spacing_mm=80.0, uncertainty_mm=0.5, evidence='42')
case('brake_boss_spacing_check', 'evidence_json_string_object_refused', spacing_mm=80.0, uncertainty_mm=0.5, evidence='{"a": 1}')
case('brake_rear_flat_mount_height', 'datums_json_string_object_decoded', rotor_diameter_mm=160, datums=json.dumps(HEIGHT))
case('brake_rear_flat_mount_height', 'nested_json_string_refused', rotor_diameter_mm=160, datums={**HEIGHT, 'axle': json.dumps(Y_AXLE)})
case('brake_rear_flat_mount_height', 'point_with_four_coordinates_refused', rotor_diameter_mm=160, datums={**HEIGHT, 'axle': axis((0, 0, 0, 0), (0, 1, 0))})
case('brake_rear_flat_mount_height', 'point_with_two_coordinates_refused', rotor_diameter_mm=160, datums={**HEIGHT, 'axle': axis((0, 0), (0, 1, 0))})
case('brake_rear_flat_mount_height', 'datums_array_refused', rotor_diameter_mm=160, datums=[Y_AXLE, plane((12, 0, 16), UP), plane((-22, 0, 16.2), UP), 0.05, EV])
case('brake_rear_flat_mount_thickness', 'boss_array_refused', nominal_thickness_mm=10, datums={'forward_boss': [plane((0, 0, 10.2), UP), plane((0, 0, 0), DOWN), 0.1, EV]})
case('brake_front_flat_thru_slots', 'slot_array_refused', datums={'upper_slot': [meas(8.0), meas(5.2, 0.02)]})
case('brake_is_rear_mount_report', 'request_json_string_object_decoded', request=json.dumps({'mount': 'seat_stay', 'hub': '135_qr', 'spacing': meas(51.0, 0.02)}))
case('brake_is_rear_mount_report', 'lug_array_refused', request={'mount': 'seat_stay', 'hub': '135_qr', 'lug_m': [meas(6.2, 0.02)]})
case('brake_is_rear_mount_report', 'clocking_array_refused', request={'mount': 'seat_stay', 'hub': '135_qr', 'clocking': [160.0, 100.0]})
case('brake_is_fork_hole_check', 'dimension_array_refused', configuration=IS, spacing=[51.0, 0.02, EV])
case('brake_post_mount_thread_check', 'depth_array_refused', configuration='sram_rear_post_mount', boss_1=[13.0, 0.1, EV], boss_2=depth(13.0))
case('brake_is_fork_axle_check', 'datums_json_string_object_decoded', configuration=IS, datums=json.dumps(AXLE))

# -- ignored metadata: an unknown top-level argument is ignored whatever it holds, objects and arrays included
case('brake_boss_spacing_check', 'unknown_object_argument_with_arrays_ignored', spacing_mm=80, uncertainty_mm=0, evidence='caliper', extra={'nested': [1, 2]})
case('brake_boss_spacing_check', 'unknown_json_string_object_argument_with_arrays_ignored', spacing_mm=80, uncertainty_mm=0, evidence='caliper', extra='{"nested": [1, 2]}')
case('brake_front_flat_thru_slots', 'unknown_object_argument_with_arrays_ignored', datums=SLOTS, extra={'nested': [[1], {'deeper': [2]}]})
case('brake_rear_flat_mount_report', 'unknown_object_argument_with_arrays_ignored', request=REPORT, extra={'nested': [1, 2]})
case('brake_is_rear_mount_report', 'unknown_object_argument_with_arrays_ignored', request={'mount': 'seat_stay', 'hub': '135_qr'}, extra={'nested': [1, 2]})
case('brake_is_rear_mount_report', 'known_field_named_like_an_unknown_argument_ignored', request={'mount': 'seat_stay', 'hub': '135_qr'}, datums={'axle': [1, 2]})
case('brake_rear_flat_mount_height', 'nested_unknown_field_with_arrays_refused', rotor_diameter_mm=160, datums={**HEIGHT, 'extra': {'nested': [1, 2]}})

# -- Mount and Hub are strings: an object such as {"seat_stay": null} is not a choice of value
case('brake_is_rear_mount_report', 'enum_values_as_objects_refused', request={'mount': {'seat_stay': None}, 'hub': {'135_qr': None}})
case('brake_is_rear_mount_report', 'mount_as_object_refused', request={'mount': {'seat_stay': None}, 'hub': '135_qr'})
case('brake_is_rear_mount_report', 'hub_as_object_refused', request={'mount': 'seat_stay', 'hub': {'135_qr': None}})

# -- Python 3.12 sums floats with compensation, 3.11 does not: this boundary differs between them -----------
_CALIPER = plane((-13.020865941688328, 0, 0), (-3.1975527561760897, -2.9964322456166337, -0.0665040940202477))
_WASHER = plane((0, 0, 0), (3.1975527561760897, 2.9964322456166337, 0.0665040940202477))
_SLANTED_BOSS = {'caliper_face': _CALIPER, 'washer_seat': _WASHER, 'uncertainty_mm': 0, 'evidence': 'gauge'}
case('brake_rear_flat_mount_thickness', 'lower_bound_one_ulp_inside_py312', nominal_thickness_mm=10, datums={'forward_boss': _SLANTED_BOSS, 'rear_boss': _SLANTED_BOSS})

# -- datum evidence uses pydantic's whitespace rule; free-text evidence uses Python's str.strip --------------
case('brake_rear_flat_mount_height', 'evidence_only_ascii_separator', rotor_diameter_mm=160, datums={**HEIGHT, 'evidence': '\x1c'})
case('brake_rear_flat_mount_height', 'evidence_padded_with_separators_keeps_them', rotor_diameter_mm=160, datums={**HEIGHT, 'evidence': '\x1f gauge \x1c'})
case('brake_rear_flat_mount_height', 'evidence_padded_with_unicode_space_is_stripped', rotor_diameter_mm=160, datums={**HEIGHT, 'evidence': '\u00a0\u2003 gauge \u3000'})
case('brake_rear_flat_mount_height', 'rejected_evidence_only_unicode_space', rotor_diameter_mm=160, datums={**HEIGHT, 'evidence': '\u00a0\u3000'})
case('brake_rear_flat_mount_report', 'evidence_only_ascii_separator', request={**REPORT, 'evidence': '\x1d'})
case('brake_boss_spacing_check', 'error_evidence_only_ascii_separator', spacing_mm=80.0, uncertainty_mm=0.5, evidence='\x1c')
case('brake_boss_spacing_check', 'error_evidence_only_unicode_space', spacing_mm=80.0, uncertainty_mm=0.5, evidence='\u00a0')
case('brake_is_rear_mount_report', 'clocking_evidence_separator_kept_as_written', request={'mount': 'seat_stay', 'hub': '142_e_thru', 'clocking': {'rotor_diameter_mm': 160.0, 'angle_i_deg': 100.0, 'uncertainty_deg': 1.0, 'evidence': '\x1c'}})

# -- boundary outcomes are stated, so a mislabelled case fails at generation ---------------------------------
EXPECTED_STATUS = {
    'brake_boss_spacing_check__within_exact_bounds': 'within',
    'brake_boss_spacing_check__unknown_overlaps_bound': 'unknown',
    'brake_boss_spacing_check__unknown_overlaps_upper': 'unknown',
    'brake_boss_spacing_check__decimal_repr_tie_upper_bound': 'within',
    'brake_boss_spacing_check__decimal_repr_tie_lower_bound': 'within',
    'brake_boss_spacing_check__decimal_context_rounds_lower_bound': 'within',
    'brake_boss_spacing_check__decimal_context_rounds_upper_bound': 'within',
    'brake_boss_spacing_check__decimal_context_keeps_visible_difference': 'unknown',
    'brake_paul_racer_reach_check__within_exact_bounds': 'within',
    'brake_paul_racer_reach_check__unknown_overlaps_bound': 'unknown',
    'brake_paul_racer_reach_check__decimal_context_rounds_lower_bound': 'within',
    'brake_bolt_projection_check__within_exact_bounds': 'within',
    'brake_bolt_projection_check__overlapping_bound': 'unknown',
    'brake_bolt_projection_check__decimal_context_rounds_bound': 'within',
    'brake_post_mount_thread_check__rear_within_at_minimum': 'within',
    'brake_post_mount_thread_check__rear_overlapping_minimum': 'unknown',
    'brake_rear_flat_mount_thickness__within_exact_bounds': 'within',
    'brake_rear_flat_mount_thickness__overlapping_bound': 'unknown',
    'brake_front_flat_thru_slots__within_exact_bounds': 'within',
    'brake_front_flat_thru_slots__overlapping_bound': 'unknown',
    'brake_is_rear_mount_report__overlapping_bound': 'unknown',
    'brake_is_rear_mount_report__clocking_chainstay_at_minimum': None,
    'brake_is_fork_hole_check__within_exact_bounds': 'within',
    'brake_is_fork_hole_check__overlapping_bound': 'unknown',
    'brake_is_fork_thickness_check__within_exact_bounds': 'within',
    'brake_is_fork_thickness_check__overlapping_bound': 'unknown',
    'brake_is_fork_axle_check__within_exact_bounds': 'within',
    'brake_is_fork_axle_check__overlapping_bound': 'unknown',
    'brake_zipp_rotor_seat_check__overlapping_bound': 'unknown',
    'brake_zipp_rotor_seat_check__within_tolerance_band': 'within',
    'brake_zipp_rotor_seat_check__outside_tolerance_band': 'outside',
    'brake_post_mount_lateral_check__nominal_at_interval_edge': 'nominal_in_interval',
    'brake_post_mount_lateral_check__nominal_outside_interval_close': 'nominal_outside_interval',
    'brake_post_mount_lateral_check__decimal_context_rounds_nominal_edge': 'nominal_in_interval',
}
EXPECTED_STATUS = {name: status for name, status in EXPECTED_STATUS.items() if status is not None}


# Cases whose Python result changed between 3.11 and 3.12 (`sum` of floats: 3.12 sums with
# Neumaier compensation, 3.11 plainly). The Rust port follows 3.12, the CI default.
PYTHON_312_ONLY = {
    'brake_rear_flat_mount_thickness__lower_bound_one_ulp_inside_py312': 'outside',
}


async def run(tool, arguments):
    try:
        result = await mcp.call_tool(tool, arguments)
    except Exception as exc:  # noqa: BLE001 - the public message is what a client sees
        return None, str(exc)
    return json.loads(result[0].text), None


def fastmcp_decodes(tool, arguments):
    """Whether FastMCP's own `pre_parse_json` changes any argument of this call."""
    metadata = mcp._tool_manager.get_tool(tool).fn_metadata
    return metadata.pre_parse_json(arguments) != arguments


def fixture(name, tool, arguments):
    if name in PYTHON_312_ONLY and sys.version_info < (3, 12):
        raise SystemExit(f'{name}: its result is the Python 3.12 one; regenerate with Python 3.12 or newer')
    expected, error = asyncio.run(run(tool, arguments))
    wanted = EXPECTED_STATUS.get(name)
    if wanted is not None and (expected or {}).get('status') != wanted:
        raise SystemExit(f"{name}: Python says {(expected or {}).get('status', error)!r}, the case is meant to show {wanted!r}")
    document = {'python_tool': tool, 'arguments': arguments, 'expected': expected}
    if error is not None:
        document['expected_error'] = error
    if fastmcp_decodes(tool, arguments):
        document['fastmcp_decodes'] = True
    if name in PYTHON_312_ONLY:
        document['requires_python'] = '3.12'
        if (expected or {}).get('status') != PYTHON_312_ONLY[name]:
            raise SystemExit(f"{name}: expected the 3.12 status {PYTHON_312_ONLY[name]!r}")
    return json.dumps(document, indent=2, ensure_ascii=False) + '\n'


def neumaier_sum(values):
    """CPython 3.12's float sum(), written out so the fixture is the same on every interpreter."""
    total, compensation = values[0], 0.0
    for x in values[1:]:
        t = total + x
        compensation += ((total - t) + x) if abs(total) >= abs(x) else ((x - t) + total)
        total = t
    return total + compensation if compensation and math.isfinite(compensation) else total


def unit_py312(vector):
    """`geometry.unit` as CPython 3.12 evaluates it; Python 3.11 sums plainly and can differ in the last digit."""
    scale = 1 / math.sqrt(neumaier_sum([x * x for x in vector]))
    return [x * scale for x in vector]


def numeric_document():
    """Python's results for the float and Decimal helpers the Rust port reimplements."""
    rng = random.Random(7)
    floats = []
    while len(floats) < 400:
        scale = rng.choice([1e-3, 1, 10, 100, 1000, 5000])
        v = [rng.uniform(-1, 1) * scale for _ in range(3)]
        w = [rng.uniform(-1, 1) * scale for _ in range(3)]
        if rng.random() < 0.2:
            v, w = [round(x, 1) for x in v], [round(x, 1) for x in w]
        if rng.random() < 0.1:
            v[1] = 0.0
        if max(map(abs, v)) == 0:
            continue
        if sys.version_info >= (3, 12):
            assert unit(v) == unit_py312(v), v  # the written-out sum really is what 3.12 does
        floats.append({'v': v, 'w': w, 'hypot': math.hypot(*v), 'dist': math.dist(v, w),
                       'dot': math.fsum(a * b for a, b in zip(v, w)), 'unit': unit_py312(v), 'round9': round(v[0], 9)})
    # str(float) picks the closest shortest digits; ties between two candidates go to the even digit.
    bounds = [57, 72, 79, 82, 5, 7, 12, 3.7, 5.3, 6.05, 6.35, 50.9, 51.1, 87.2, 87.4, 49.6, 49.8, 0.5, 19.0, 9.2]
    decimals = []
    while len(decimals) < 400:
        pick = rng.random()
        if pick < 0.4:
            a = rng.randrange(1, 2 ** 20) / 2 ** rng.randrange(8, 24)  # exact binary fractions: long ties
        elif pick < 0.7:
            a = rng.choice(bounds) + rng.randrange(-4, 5) / 2 ** rng.randrange(10, 18)
        else:
            a = rng.choice(bounds) + rng.uniform(-1, 1) * 10 ** -rng.randrange(0, 9)
        b = rng.choice([rng.randrange(1, 2 ** 20) / 2 ** rng.randrange(8, 24), rng.uniform(0, 1) * 10 ** -rng.randrange(0, 30)])
        da, db = Decimal(repr(a)), Decimal(repr(b))
        decimals.append({'a': a, 'b': b, 'repr_a': repr(a), 'repr_b': repr(b), 'sum': str(da + db), 'diff': str(da - db)})
    return json.dumps({'floats': floats, 'decimals': decimals}, separators=(',', ':')) + '\n'


def main(argv):
    check = '--check' in argv
    stale = []
    skipped = [name for name in PYTHON_312_ONLY if sys.version_info < (3, 12) and check]
    if skipped:
        print('skipped on Python', sys.version.split()[0], '(their result is the 3.12 one, which Rust follows):', *skipped, sep='\n  ')
    wanted = {f'{name}.json': fixture(name, *spec) for name, spec in CASES.items() if name not in skipped}
    wanted_files = {f'{name}.json' for name in CASES}
    OUT.mkdir(parents=True, exist_ok=True)
    for name, text in wanted.items():
        path = OUT / name
        if check:
            if not path.is_file() or path.read_text(encoding='utf-8') != text:
                stale.append(name)
        else:
            path.write_text(text, encoding='utf-8')
    numeric = OUT.parent / 'brake_mount_check_numeric.json'
    if check:
        if not numeric.is_file() or numeric.read_text(encoding='utf-8') != numeric_document():
            stale.append(numeric.name)
    else:
        numeric.write_text(numeric_document(), encoding='utf-8')
    extra = sorted(path.name for path in OUT.glob('*.json') if path.name not in wanted_files)
    if check:
        stale += [f'{name} (no case)' for name in extra]
        if stale:
            print('stale brake_mount_check fixtures:', *stale, sep='\n  ')
            return 1
    else:
        for name in extra:
            (OUT / name).unlink()
    print(f'{len(wanted)} fixtures', 'checked' if check else 'written', 'in', OUT)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
