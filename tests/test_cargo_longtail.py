"""Longtail cargo geometry, mixed-wheel fixture and public channels."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.cargo_longtail import render_svg, study_longtail
from bikecraft.native_runtime import execute, run


ROOT = Path(__file__).resolve().parents[1]
FRAME = ROOT / 'examples/longtail-559-406-frame.json'
STUDY = ROOT / 'examples/longtail-559-406-study.json'
LONG_JOHN_DOCUMENT = ROOT / 'examples/step-through-study.json'
LONG_JOHN = ROOT / 'examples/bakfiets-long-john-study.json'


def fixture_document():
    return json.loads(FRAME.read_text())


def fixture_study():
    return json.loads(STUDY.read_text())


def payload(configuration=None):
    return {'document': fixture_document(),
            'configuration': fixture_study() if configuration is None else configuration}


def test_longtail_geometry_and_mixed_wheels():
    document = fixture_document()
    result = run('project.longtail', payload())
    assert result['layout'] == 'longtail'
    front, rear = result['wheels']['front'], result['wheels']['rear']
    assert front['bsd_mm'] == 559 and rear['bsd_mm'] == 406
    assert front['radius_mm'] == 559 / 2 + 50
    assert rear['radius_mm'] == 406 / 2 + 50
    assert front['radius_mm'] > rear['radius_mm']
    assert front['ground']['height_mm'] == pytest.approx(front['radius_mm'], abs=1e-9)
    assert rear['ground']['height_mm'] == pytest.approx(rear['radius_mm'], abs=1e-9)

    ground = result['ground']
    assert ground['pitch_deg'] != 0
    assert ground['wheelbase_mm'] == pytest.approx(1401.0147953978753, abs=1e-6)
    assert ground['wheelbase_mm'] == pytest.approx(
        ground['front_center_mm'] + ground['rear_center_mm'], abs=1e-9)
    assert ground['overall_length_wheels_mm'] == pytest.approx(
        ground['wheelbase_mm'] + front['radius_mm'] + rear['radius_mm'], abs=1e-9)
    assert ground['bb_height_mm'] == pytest.approx(221.52239823187577, abs=1e-6)

    deck = result['deck']
    assert deck['ground']['top_at_axle_mm'] == pytest.approx(549.9355069406352, abs=1e-6)
    assert deck['ground']['floor_at_axle_mm'] == pytest.approx(524.9409356493359, abs=1e-6)
    assert deck['ground']['rear_overhang_mm'] == pytest.approx(291.12719325898706, abs=1e-6)
    assert deck['ground']['length_mm'] == pytest.approx(799.8262813215761, abs=1e-6)
    assert deck['ground']['rear_x_mm'] < rear['ground']['x_mm']
    assert deck['frame']['front_mm'][0] < 0
    assert deck['frame']['width_mm'] == 150 and deck['frame']['thickness_mm'] == 25

    checks = result['checks']
    assert checks['state'] == 'clear'
    assert checks['tire_deck_clearance_mm'] == pytest.approx(19.004126715, abs=1e-6)
    assert checks['tire_deck_clearance_mm'] > checks['required_clearance_mm']
    assert checks['deck_extends_behind_axle'] and checks['deck_behind_bottom_bracket']

    assert result['load'] is None
    assert any('not a frame member' in warning for warning in result['warnings'])
    assert any('not this operation' in warning for warning in result['warnings'])
    assert document['evidence']['front_bsd']['basis'] == 'catalog'
    assert '559' in document['evidence']['front_bsd']['note']
    assert document['evidence']['rear_bsd']['basis'] == 'catalog'

    names = [line['name'] for line in result['drawing']['polylines']]
    assert {'top_tube', 'down_tube', 'head_tube', 'fork', 'seat_tube', 'deck',
            'front_wheel', 'rear_wheel'} <= set(names)
    for wheel in ('front_wheel', 'rear_wheel'):
        line = next(item for item in result['drawing']['polylines'] if item['name'] == wheel)
        expected = front['radius_mm'] if wheel == 'front_wheel' else rear['radius_mm']
        xs = [point[0] for point in line['points']]
        zs = [point[1] for point in line['points']]
        assert (max(xs) - min(xs)) == pytest.approx(2 * expected, abs=0.01)
        assert (max(zs) - min(zs)) == pytest.approx(2 * expected, abs=0.01)
        assert min(zs) == pytest.approx(0, abs=0.01)
    bounds = result['drawing']['bounds_mm']
    assert bounds['min_z_mm'] == pytest.approx(0, abs=0.01)
    assert bounds['min_x_mm'] <= deck['ground']['rear_x_mm'] + 1e-6


def test_assembly_wheels_govern_mixed_bsd():
    assembly = json.loads((ROOT / 'tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    assembly['frame'] = fixture_document()
    for side, bsd in (('front', 559.0), ('rear', 406.0)):
        wheel = assembly['wheels'][side]
        wheel['tire_bsd_mm'] = bsd
        wheel['rim_bsd_mm'] = bsd
        wheel['tire_height_mm'] = 50.0
        wheel['tire_width_mm'] = 50.0
    assembly['wheels']['rear']['hub_old_mm'] = 135.0
    result = run('project.longtail', {'document': assembly, 'configuration': fixture_study()})
    assert result['wheels']['front']['bsd_mm'] == 559
    assert result['wheels']['rear']['bsd_mm'] == 406
    assert result['ground']['wheelbase_mm'] == pytest.approx(1401.0147953978753, abs=1e-6)
    assert result['deck']['ground']['top_at_axle_mm'] == pytest.approx(549.9355069406352, abs=1e-6)


def test_tire_conflict_is_reported_without_faking_a_build():
    configuration = fixture_study()
    configuration['deck_top_from_axle_mm'] = 200
    result = run('project.longtail', payload(configuration))
    assert result['checks']['state'] == 'overlap'
    assert result['checks']['tire_deck_clearance_mm'] < 0
    assert any('intersects the rear tire' in warning for warning in result['warnings'])


def test_front_deck_and_invalid_configuration_are_rejected():
    front_deck = fixture_study()
    front_deck['deck_front_from_axle_mm'] = 700
    response = execute({'contract_version': 1, 'operation': 'project.longtail',
                        'payload': payload(front_deck)})
    assert not response['ok']
    assert response['errors'][0]['path'] == '/payload/configuration/deck_front_from_axle_mm'
    assert 'long-john' in response['errors'][0]['message']

    short_deck = fixture_study()
    short_deck['deck_length_mm'] = 300
    response = execute({'contract_version': 1, 'operation': 'project.longtail',
                        'payload': payload(short_deck)})
    assert not response['ok']
    assert response['errors'][0]['path'] == '/payload/configuration/deck_length_mm'

    unknown = fixture_study()
    unknown['deck_material'] = 'steel'
    response = execute({'contract_version': 1, 'operation': 'project.longtail',
                        'payload': payload(unknown)})
    assert not response['ok']
    assert response['errors'][0]['path'] == '/payload/configuration'

    missing = payload()
    missing['configuration'] = None
    response = execute({'contract_version': 1, 'operation': 'project.longtail', 'payload': missing})
    assert not response['ok']


def test_long_john_remains_a_separate_two_axis_study():
    john = run('project.bakfiets', {'document': json.loads(LONG_JOHN_DOCUMENT.read_text()),
                                    'configuration': json.loads(LONG_JOHN.read_text()),
                                    'handlebar_deg': 32})
    assert john['state'] == 'solved'
    assert john['configuration']['front_tire_radius_mm'] == 250
    assert john['neutral']['rear_tire_radius_mm'] == 359
    assert 'bucket_min_mm' in john['neutral'] and 'bucket_max_mm' in john['neutral']
    assert 'deck' not in john
    assert 'layout' not in john

    # The long-john fixture keeps its small front wheel ahead of a larger rear
    # wheel, the opposite of the 559/406 longtail study.
    assert john['configuration']['front_tire_radius_mm'] < john['neutral']['rear_tire_radius_mm']


@pytest.mark.asyncio
async def test_cli_mcp_and_svg_export(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src'),
           'BIKECRAFT_OUTPUT_DIR': str(tmp_path)}
    binary = os.environ.get('BIKECRAFT_CORE_BINARY')
    if binary:
        env['BIKECRAFT_CORE_BINARY'] = binary
    svg_path = tmp_path / 'longtail.svg'
    cli = subprocess.run(
        [sys.executable, '-m', 'bikecraft.cli', 'longtail', str(FRAME),
         '--configuration', str(STUDY), '--svg', str(svg_path)],
        check=True, text=True, capture_output=True, env=env)
    cli_result = json.loads(cli.stdout)
    assert cli_result['layout'] == 'longtail'
    assert cli_result['ground']['wheelbase_mm'] == pytest.approx(1401.0147953978753, abs=1e-6)
    svg = svg_path.read_text()
    assert svg.startswith('<?xml') and '<svg' in svg and 'interasse 1401.0 mm' in svg
    root = ET.fromstring(svg)
    assert root.attrib['width'].endswith('mm')
    assert root.attrib['height'].endswith('mm')
    assert len(root.findall('.//{http://www.w3.org/2000/svg}polygon')) >= 3
    assert len(root.findall('.//{http://www.w3.org/2000/svg}polyline')) >= 6

    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            assert any(tool.name == 'project_longtail' for tool in (await session.list_tools()).tools)
            result = await session.call_tool(
                'project_longtail', {'document': fixture_document(),
                                     'configuration': fixture_study()})
            text = result.content[0].text
            mcp_result = json.loads(text)
            assert mcp_result['layout'] == 'longtail'
            assert mcp_result['wheels']['front']['bsd_mm'] == 559
            assert mcp_result['wheels']['rear']['bsd_mm'] == 406
            assert mcp_result['checks']['state'] == 'clear'

    response = execute({'contract_version': 1, 'operation': 'project.longtail',
                        'payload': payload()})
    assert response['ok'] and response['engine']['id'] == 'rust-native'
    assert response['result'] == cli_result


def test_svg_renderer_is_deterministic_and_scales_with_millimetres():
    first = render_svg(run('project.longtail', payload()))
    second = render_svg(run('project.longtail', payload()))
    assert first == second
    assert 'studio geometrico: nessuna verifica strutturale' in first
    assert 'width="' in first and 'mm"' in first
    assert math.isfinite(float(first.split('viewBox="0 0 ')[1].split(' ')[0]))
