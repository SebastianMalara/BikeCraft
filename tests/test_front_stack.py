"""Axial measurements stay distinct from the nominal fork and stem model."""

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
from bikecraft.assembly import AssemblyDocument
from bikecraft.front_stack import FrontStackMeasurements, check_front_stack
from bikecraft.solidcraft import build_assembly, decode_result


@pytest.fixture
def project():
    document = json.loads(Path('tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    return native_runtime.run('project.geometry', {
        'document': document,
        'changes': {'fork_length': 410, 'fork_offset': 53, 'lower_headset_stack': 12},
        'wheel_changes': {'front': {'axle_diameter_mm': 12}},
        'front_end_changes': {'fork_axle_diameter_mm': 12, 'stem_length_mm': 40, 'stem_angle_deg': 6,
                              'spacer_stack_mm': 30, 'upper_headset_stack_mm': 10, 'stem_clamp_height_mm': 40},
    })['document']


def test_source_dimensions_and_nominal_stem_orientation(project):
    solved = native_runtime.run('assembly.solve', {'document': project})
    datums = solved['front_end']['datums']
    axis = solved['geometry']['steering_axis']
    normal = [axis[2], 0, -axis[0]]
    axle_crown = [crown-axle for crown, axle in zip(datums['fork_crown'], datums['front_axle'])]
    stem = [bar-clamp for bar, clamp in zip(datums['handlebar_center'], datums['stem_center'])]
    assert math.dist(datums['fork_crown'], datums['front_axle']) == pytest.approx(410)
    assert math.fsum(a*b for a,b in zip(axle_crown, normal)) == pytest.approx(-53)
    assert math.dist(datums['stem_center'], datums['handlebar_center']) == pytest.approx(40)
    assert math.fsum(a*b for a,b in zip(stem, axis)) == pytest.approx(40 * math.sin(math.radians(6)))
    assert math.fsum(a*b for a,b in zip(stem, normal)) == pytest.approx(40 * math.cos(math.radians(6)))
    result = check_front_stack(project)
    assert result['model'] == pytest.approx({
        'head_tube_mm': 150, 'lower_headset_stack_mm': 12, 'upper_headset_stack_mm': 10,
        'spacer_below_stem_mm': 30, 'stem_clamp_height_mm': 40, 'required_to_stem_top_mm': 242,
    })
    assert result['status'] == 'unknown'
    assert set(result['measurements_requested']) == {
        'lower_headset_stack_mm', 'upper_headset_stack_mm', 'available_steerer_mm'}
    assert result['required_with_measured_headset_mm'] is None
    assert result['available_minus_required_mm'] is None


@pytest.mark.parametrize('available,status,margin', [
    (None, 'unknown', None),
    (238, 'short_of_nominal_top', -1),
    (239, 'reaches_nominal_top', 0),
    (245, 'reaches_nominal_top', 6),
])
def test_measured_axial_budget_replaces_only_headset_values(project, available, status, margin):
    measurements = FrontStackMeasurements(lower_headset_stack_mm=11, upper_headset_stack_mm=8,
                                          available_steerer_mm=available)
    original = json.dumps(project)
    result = check_front_stack(project, measurements)
    assert result['model']['required_to_stem_top_mm'] == pytest.approx(242)
    assert result['required_with_measured_headset_mm'] == pytest.approx(239)
    assert result['measurements_requested'] == (['available_steerer_mm'] if available is None else [])
    assert result['status'] == status
    assert result['available_minus_required_mm'] == (None if margin is None else pytest.approx(margin))
    assert json.dumps(project) == original


@pytest.mark.parametrize('input_data', [
    {'lower_headset_stack_mm': -1}, {'upper_headset_stack_mm': float('inf')},
    {'available_steerer_mm': True}, {'available_steerer_mm': 0}, {'cut_length_mm': 240},
])
def test_rejects_invalid_measurements(input_data):
    with pytest.raises(ValueError):
        FrontStackMeasurements.model_validate(input_data)


@pytest.mark.asyncio
async def test_cli_matches_real_mcp_stdio(tmp_path, project):
    path = tmp_path / 'assembly.json'
    path.write_text(json.dumps(project))
    measurements = {'available_steerer_mm': 250, 'lower_headset_stack_mm': 11}
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    command = [sys.executable, '-m', 'bikecraft.cli', 'front-stack-check', str(path),
               '--measurements', json.dumps(measurements)]
    cli = json.loads(subprocess.check_output(command, env=env, text=True))
    assert cli['measurements_requested'] == ['upper_headset_stack_mm']
    assert cli['status'] == 'unknown'
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            response = await session.call_tool('front_stack_check', {'document': project, 'measurements': measurements})
            assert not response.isError
            assert decode_result(response) == cli


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_nominal_spacer_below_stem_reopens_at_measured_axial_positions(tmp_path, project):
    result = await build_assembly(AssemblyDocument.model_validate(project), root=tmp_path)
    output = Path(result['directory'])
    evidence = json.loads((output / 'validation.json').read_text())
    geometry = native_runtime.run('assembly.solve', {'document': project, 'space': 'ground'})['geometry']
    axis = geometry['steering_axis']
    head_top = geometry['points']['head_top']

    def along(vector):
        return math.fsum(value * direction for value, direction in zip(vector, axis))

    for file in ('native-measurements.json', 'step-measurements.json'):
        measured = {row['name']: row for row in json.loads((output / file).read_text())['bodies']}
        for role, center_mm, length_mm, radius_mm in (
            ('headset_upper', 5, 10, 18.3), ('spacers', 25, 30, 17.3), ('stem_steerer_clamp', 60, 40, 19.3),
        ):
            body = measured[f'front_end_{role}']
            assert body['closed']
            center = body['center_of_mass']
            position = along([coordinate - datum for coordinate, datum in zip(center, head_top)])
            assert position == pytest.approx(center_mm, abs=.001)
            # The fixture uses a constant section for each cylindrical proxy.
            # Infer its axial extent from CAD volume, not the compiled endpoints.
            assert body['volume_mm3'] / (math.pi * radius_mm**2) == pytest.approx(length_mm, rel=.001)

        extension = measured['front_end_stem_extension']
        assert extension['closed']
        assert extension['volume_mm3'] == pytest.approx(math.pi * 12**2 * 40, rel=.001)
        clamp = measured['front_end_stem_steerer_clamp']['center_of_mass']
        half_stem = [tip - start for tip, start in zip(extension['center_of_mass'], clamp)]
        assert math.hypot(*half_stem) == pytest.approx(20, abs=.001)
        assert along(half_stem) == pytest.approx(20 * math.sin(math.radians(6)), abs=.001)
    assert all(row['passed'] for row in evidence['front_end_checks'])
