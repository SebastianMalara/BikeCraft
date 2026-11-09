"""Witness the cumulative rear Flat Mount report without a fit verdict."""
import asyncio
from copy import deepcopy
import json
import os
from pathlib import Path
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.rear_flat_mount_report import RearFlatMountReportInput, rear_flat_mount_interface_report
from test_project_tasks import call


@pytest.fixture
def nominal():
    return {
        'rotor_diameter_mm': 160, 'hub_spacing_mm': 142, 'nominal_thickness_mm': 10,
        'evidence': 'Analytical shared Flat Mount datum fixture',
        'axle': {'point_mm': [0, 15, 0], 'direction': [0, 1, 0]},
        'dropout_face': {'point_mm': [-20, 20, 0], 'outward_normal': [0, 1, 0]},
        'forward_face': {'point_mm': [79, 27.05, 21], 'outward_normal': [0, 0, 1]},
        'rear_face': {'point_mm': [45, 27.05, 21], 'outward_normal': [0, 0, 1]},
        'forward_slot': {'point_mm': [79, 27.05, 8], 'direction': [0, 0, -1]},
        'rear_slot': {'point_mm': [45, 27.05, 11], 'direction': [0, 0, 1]},
        'forward_washer_seat': {'point_mm': [79, 27.05, 11], 'outward_normal': [0, 0, -1]},
        'rear_washer_seat': {'point_mm': [45, 27.05, 11], 'outward_normal': [0, 0, -1]},
        'height_uncertainty_mm': .02, 'lateral_uncertainty_mm': .02,
        'spacing_uncertainty_mm': .03, 'forward_thickness_uncertainty_mm': .02,
        'rear_thickness_uncertainty_mm': .02,
    }


def report_for(payload):
    return rear_flat_mount_interface_report(RearFlatMountReportInput.model_validate(payload))


@pytest.mark.asyncio
async def test_nominal_report_and_only_one_boss_outside_agree_in_cli_and_mcp(tmp_path, nominal):
    changed = deepcopy(nominal)
    changed['rear_washer_seat']['point_mm'][2] = 10.3
    environment = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=environment)
    reports = []
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for name, payload in (('nominal', nominal), ('one-boss-outside', changed)):
                file = tmp_path / f'{name}.json'
                file.write_text(json.dumps(payload))
                process = await asyncio.create_subprocess_exec(
                    sys.executable, '-m', 'bikecraft.cli', 'brake-rear-flat-mount-report', str(file), env=environment,
                    stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                )
                stdout, stderr = await process.communicate()
                assert process.returncode == 0, stderr.decode()
                result = json.loads(stdout)
                assert result == await call(session, 'brake_rear_flat_mount_report', request=payload)
                assert 'status' not in result
                assert {'rotor_plane', 'washer_support', 'bolt_engagement', 'real_compatibility'} <= result['not_evaluated'].keys()
                reports.append(result)

    baseline, one_boss = reports
    assert baseline['nominal_only'] == one_boss['nominal_only']
    only_nominal = baseline['nominal_only']
    assert all(row['status'] == 'measured' and row['published_tolerance_mm'] is None and not row['missing_inputs']
               for row in only_nominal.values())
    assert only_nominal['height_a']['faces']['forward_face']['height_mm'] == 21
    assert only_nominal['lateral_c']['slots']['rear_slot']['offset_mm'] == 7.05
    assert only_nominal['slot_spacing']['spacing_mm'] == 34
    assert only_nominal['slot_spacing']['interval_mm'] == [33.97, 34.03]
    original_thickness = baseline['toleranced']['boss_thickness']
    new_thickness = one_boss['toleranced']['boss_thickness']
    assert original_thickness['published_range_mm'] == [9.5, 10.5]
    assert original_thickness['status'] == 'within'
    assert new_thickness['status'] == 'outside'
    assert original_thickness['bosses']['forward_boss'] == new_thickness['bosses']['forward_boss']
    assert new_thickness['bosses']['rear_boss']['thickness_mm'] == 10.7
    assert new_thickness['bosses']['rear_boss']['status'] == 'outside'


def test_missing_and_inconsistent_datums_stay_visible(nominal):
    nominal.pop('rear_slot')
    nominal.pop('forward_washer_seat')
    nominal['dropout_face']['outward_normal'] = [1, 1, 0]
    result = report_for(nominal)
    assert result['nominal_only']['height_a']['status'] == 'measured'
    assert result['nominal_only']['lateral_c']['status'] == 'unknown'
    assert result['nominal_only']['lateral_c']['reason'] == 'dropout_normal_not_parallel_to_axle'
    assert result['nominal_only']['lateral_c']['missing_inputs'] == ['rear_slot']
    assert result['nominal_only']['slot_spacing']['missing_inputs'] == ['rear_slot']
    assert result['toleranced']['boss_thickness']['missing_inputs']['forward_boss'] == ['forward_washer_seat']
    assert result['toleranced']['boss_thickness']['bosses']['rear_boss']['status'] == 'within'
    assert result['toleranced']['boss_thickness']['status'] == 'unknown'


def test_lateral_displacement_does_not_change_longitudinal_pitch(nominal):
    nominal['rear_slot']['point_mm'][1] += 1
    result = report_for(nominal)['nominal_only']
    assert result['slot_spacing']['spacing_mm'] == 34
    assert result['lateral_c']['slots']['rear_slot']['deviation_mm'] == 1
    assert result['lateral_c']['published_tolerance_mm'] is None
