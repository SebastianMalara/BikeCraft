import copy
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft import native_runtime
from bikecraft.project_wizard import wizard_action


@pytest.fixture
def road():
    return wizard_action('confirm', {'wizard_version': 2, 'step': 'review', 'answers': {
        'use': 'road', 'road_setup': 'equipped', 'name': 'My road bike',
    }})['document']


def variant(document, **options):
    return native_runtime.run('project.use_variant', {'document': document, 'options': options})


def test_gravel_variant_uses_preset_tires_and_keeps_structural_decisions(road):
    road = native_runtime.run('project.geometry', {'document': road, 'changes': {'reach': 393},
                                                   'constraints': {'locked_fields': ['stack']}})['document']
    for slot in ('tire_front', 'rim_front', 'wheel_rear'):
        preset = native_runtime.run('component.extract', {'document': road, 'slot': slot,
                                    'id': slot.replace('_', '-'), 'name': slot})['preset']
        road = native_runtime.run('component.apply', {'document': road, 'slot': slot,
                                                       'preset': preset})['document']
    snapshot = copy.deepcopy(road)
    plan = variant(road, target='gravel', gravel_tires=True)
    converted = plan['document']
    assert road == snapshot
    assert plan['changed']
    assert plan['replaced_presets'] == ['tire_front', 'wheel_rear']
    assert converted['component_presets'] == {'rim_front': road['component_presets']['rim_front']}
    for key in ('frame', 'front_end', 'seating', 'drivetrain', 'brakes', 'rider'):
        assert converted.get(key) == road.get(key)
    preset = native_runtime.run('project.new', {'preset': 'gravel'})['document']['geometry']
    for side in ('front', 'rear'):
        wheel = converted['wheels'][side]
        previous = road['wheels'][side]
        for field in ('rim_bsd_mm', 'rim_internal_width_mm', 'hub_old_mm', 'axle_diameter_mm'):
            assert wheel[field] == previous[field]
        assert wheel['tire_width_mm'] == preset['rear_tire_width']
        assert wheel['tire_height_mm'] == preset[side + '_tire_height']
        assert wheel['tire_basis'] == 'assumed'
        assert wheel['measurement_reference'] is None
        assert plan['before'][side + '_tire']['width_mm'] == previous['tire_width_mm']
    assert plan['after']['rear_wheel_gap_mm'] < plan['before']['rear_wheel_gap_mm']
    assert plan['after']['bb_height_mm'] > plan['before']['bb_height_mm']
    assert native_runtime.run('document.normalize', {'document': converted})['document'] == converted
    assert variant(road, target='gravel')['document'] == road


def test_touring_variant_uses_editor_defaults_and_retains_existing_accessories(road):
    front = {'gap_mm': 13, 'inner_width_mm': 55}
    road = native_runtime.run('assembly.fenders', {'document': road, 'changes': {'front': front}})['document']
    plan = variant(road, target='touring', front_fender=True, rear_fender=True, rear_rack=True)
    expected = native_runtime.run('assembly.fenders', {'document': road, 'changes': {'rear': {}}})['document']
    expected = native_runtime.run('assembly.rack', {'document': expected, 'changes': {}})['document']
    candidate = plan['document']
    assert candidate == expected
    assert candidate['fenders']['front'] == road['fenders']['front']
    assert candidate['wheels'] == road['wheels']
    assert plan['before']['front_fender'] is True
    assert plan['before']['rear_fender'] is False
    assert plan['after']['rear_fender'] is True
    assert plan['after']['rear_rack'] is True
    assert plan['after']['rack_tire_gap_mm'] is not None
    assert variant(candidate, target='touring', front_fender=True, rear_fender=True, rear_rack=True)['changed'] is False


def test_variant_refuses_rim_mismatch_and_keeps_frame_only_on_noop():
    frame = native_runtime.run('project.new', {'preset': 'minivelo_451'})['document']
    with pytest.raises(native_runtime.NativeCoreError, match='matching rim diameters'):
        variant(frame, target='gravel', gravel_tires=True)
    keep = variant(frame, target='gravel')
    assert keep['changed'] is False
    assert keep['document'] == frame
    with pytest.raises(native_runtime.NativeCoreError, match='Choose Touring'):
        variant(frame, target='gravel', rear_rack=True)


@pytest.mark.asyncio
async def test_variant_available_through_mcp_and_cli(road, tmp_path):
    options = {'target': 'touring', 'front_fender': True, 'rear_fender': True, 'rear_rack': True}
    expected = variant(road, **options)
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            reply = await session.call_tool('project_use_variant', {'document': road, **options})
            assert not reply.isError
            assert json.loads(reply.content[0].text) == expected

    path = tmp_path / 'variant.json'
    request = {'contract_version': 1, 'operation': 'project.use_variant',
               'payload': {'document': road, 'options': options}}
    path.write_text(json.dumps(request))
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'core-run', str(path)],
                            env=env, capture_output=True, text=True, check=True)
    assert json.loads(result.stdout)['result'] == expected
    assert json.loads(path.read_text()) == request
