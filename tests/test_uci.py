"""Independent ground projection, limits and public channels for the pinned UCI screen."""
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
from bikecraft.solidcraft import decode_result

FIXTURES = Path('tests/fixtures/core_contract/v1')
ROAD = FIXTURES / 'road.json'
PROFILE = 'uci-road-mass-2026-02'
OCTOBER_PROFILE = 'uci-road-mass-2026-10-19'


def fixture(path=ROAD):
    return json.loads(path.read_text())


def report(document, **options):
    return native_runtime.run('project.uci', {'document': document, **options})


def checks(result):
    return {row['id']: row for row in result['checks']}


def test_published_uci_thresholds_and_source_by_edition():
    # Primary Part I editions E0226 and E0726, pp. 73–75 and 81–82.
    limits = {
        'overall_length': ('1.3.012', 'mm', None, 1850),
        'overall_width': ('1.3.012', 'mm', None, 500),
        'saddle_tip_x': ('1.3.013', 'mm', None, 0),
        'saddle_angle': ('1.3.014', 'deg', -9, 9),
        'bb_height': ('1.3.015', 'mm', 240, 300),
        'front_center': ('1.3.016', 'mm', 540, 650),
        'rear_center': ('1.3.016', 'mm', 350, 500),
        'fork_inside': ('1.3.017', 'mm', None, 115),
        'rear_triangle_inside': ('1.3.017', 'mm', None, 145),
        'front_diameter': ('1.3.018', 'mm', 550, 700),
        'rear_diameter': ('1.3.018', 'mm', 550, 700),
        'front_rim_height': ('1.3.018', 'mm', None, 65),
        'rear_rim_height': ('1.3.018', 'mm', None, 65),
        'bar_width': ('1.3.022', 'mm', 400, None),
        'hood_inner_gap': ('1.3.022', 'mm', 280, None),
        'lever_angle': ('1.3.022', 'deg', None, 10),
    }
    spokes = {
        'front_spoke_count': ('1.3.018', 'count', 12, None),
        'rear_spoke_count': ('1.3.018', 'count', 12, None),
        'front_spoke_section_max': ('1.3.018', 'mm', None, 10),
        'rear_spoke_section_max': ('1.3.018', 'mm', None, 10),
    }
    for profile, date, filename, expected in (
        (PROFILE, '2026-02-01', '1-GEN-20260201-E.pdf', limits),
        (OCTOBER_PROFILE, '2026-10-19', '1-GEN-20261019-E.pdf', {**limits, **spokes}),
    ):
        result = report(fixture(), profile=profile)
        assert (result['profile'], result['edition'], result['event']) == (profile, date, 'road_mass_start')
        assert result['source'].endswith('/' + filename)
        assert {key: (row['article'], row['unit'], row['min'], row['max'])
                for key, row in checks(result).items()} == expected


def test_grounded_axes_and_mounted_tires():
    document = fixture(FIXTURES / 'assembly_flat.json')
    wheels = document['wheels']
    wheels['front']['tire_height_mm'] = 42
    wheels['rear']['tire_height_mm'] = 29
    radius = {side: wheel['rim_bsd_mm'] / 2 + wheel['tire_height_mm']
              for side, wheel in wheels.items()}
    assembly = native_runtime.run('assembly.solve', {'document': document})
    x_f, _, z_f = assembly['geometry']['points']['front_axle']
    x_r, _, z_r = assembly['geometry']['points']['rear_axle']
    dx, dz = x_f - x_r, z_f - z_r
    pitch = math.asin((radius['front'] - radius['rear']) / math.hypot(dx, dz)) - math.atan2(dz, dx)
    result = report(document)
    assert result['profile'] == PROFILE and result['model_scope'] == 'assembly'
    rows = checks(result)
    expected_front = x_f * math.cos(pitch) - z_f * math.sin(pitch)
    expected_rear = -(x_r * math.cos(pitch) - z_r * math.sin(pitch))
    assert rows['front_center']['value'] == pytest.approx(expected_front)
    assert rows['rear_center']['value'] == pytest.approx(expected_rear)
    assert rows['bb_height']['value'] == pytest.approx(radius['rear'] - x_r * math.sin(pitch) - z_r * math.cos(pitch))
    assert rows['front_diameter']['value'] == 2 * radius['front']
    assert rows['rear_diameter']['value'] == 2 * radius['rear']
    assert rows['overall_length']['model_lower_bound'] == pytest.approx(
        expected_front + expected_rear + radius['front'] + radius['rear'])
    assert rows['overall_length']['status'] == 'needs_measurement'
    assert rows['front_rim_height']['basis'] == 'missing'


def test_declared_boundaries_and_unknown_values():
    document = fixture()
    result = report(document, measurements={
        'bb_height':240, 'front_center':650, 'rear_center':500, 'overall_length':1850,
        'overall_width':501, 'front_rim_height':65.01, 'saddle_tip_x':0, 'saddle_angle':-9,
        'bar_width':399.99, 'lever_angle':10,
    })
    rows = checks(result)
    for key in ('bb_height', 'front_center', 'rear_center', 'overall_length', 'saddle_tip_x', 'saddle_angle', 'lever_angle'):
        assert rows[key]['status'] == 'within_limits'
        assert rows[key]['basis'] == 'declared'
    for key in ('overall_width', 'front_rim_height', 'bar_width'):
        assert rows[key]['status'] == 'outside_limits'
    assert rows['front_center']['model_value'] != rows['front_center']['value']
    assert rows['hood_inner_gap']['status'] == 'needs_measurement'
    assert sum(result['counts'].values()) == len(rows) == 16
    for options in ({'profile':'future'}, {'measurements':{'fork_inside':True}},
                    {'measurements':{'foo':20}}, {'measurements':{'lever_angle':-2}},
                    {'measurements':None}):
        with pytest.raises(native_runtime.NativeCoreError):
            report(document, **options)


def test_wheel_envelope_can_fail_the_overall_length_limit():
    document = fixture()
    document['geometry'].update(reach=425, chainstay=500, front_tire_height=65, rear_tire_height=65)
    rows = checks(report(document))
    assert rows['overall_length']['value'] > 1850
    assert rows['overall_length']['basis'] == 'model_lower_bound'
    assert rows['overall_length']['status'] == 'outside_limits'


def test_october_spoke_measurements_follow_independent_inclusive_limits():
    document = fixture(FIXTURES / 'assembly_flat.json')
    historical = report(document, profile=PROFILE)
    current = report(document, profile=OCTOBER_PROFILE)
    assert current['profile'] == OCTOBER_PROFILE
    assert current['edition'] == '2026-10-19'
    assert current['source'].endswith('/1-GEN-20261019-E.pdf')
    assert current['event'] == 'road_mass_start'
    assert current['checks'][:len(historical['checks'])] == historical['checks']
    assert historical == report(document)

    values = {'front_spoke_count':12, 'rear_spoke_count':11,
              'front_spoke_section_max':10, 'rear_spoke_section_max':10.01}
    rows = checks(report(document, profile=OCTOBER_PROFILE, measurements=values))
    for key, value in values.items():
        assert rows[key]['article'] == '1.3.018'
        assert rows[key]['basis'] == 'declared'
        assert rows[key]['value'] == value
        assert rows[key]['status'] == ('within_limits' if key.startswith('front') else 'outside_limits')
        assert checks(current)[key]['status'] == 'needs_measurement'
    assert rows['front_spoke_count']['unit'] == 'count'
    assert rows['front_spoke_count']['min'] == 12
    assert rows['front_spoke_section_max']['unit'] == 'mm'
    assert rows['front_spoke_section_max']['max'] == 10

    no_spokes = checks(report(document, profile=OCTOBER_PROFILE, measurements={'front_spoke_count':0}))
    assert no_spokes['front_spoke_count']['status'] == 'outside_limits'
    for value in (False, '12', 11.5, -1):
        with pytest.raises(native_runtime.NativeCoreError):
            report(document, profile=OCTOBER_PROFILE, measurements={'front_spoke_count':value})
    with pytest.raises(native_runtime.NativeCoreError):
        report(document, profile=PROFILE, measurements=values)


@pytest.mark.asyncio
@pytest.mark.parametrize('profile', [None, OCTOBER_PROFILE])
async def test_uci_cli_and_mcp(tmp_path, profile):
    measurements = {'bar_width':410, 'saddle_tip_x':-12}
    if profile:
        measurements.update(front_spoke_count=12, rear_spoke_section_max=10.01)
    file = tmp_path/'measurements.json'
    file.write_text(json.dumps(measurements))
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = [sys.executable,'-m','bikecraft.cli','uci-check',str(ROAD),'--measurements',str(file)]
    options = {}
    if profile:
        cli += ['--profile', profile]
        options['profile'] = profile
    expected = json.loads(subprocess.check_output(cli,env=env))
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('project_uci',{'document':fixture(),'measurements':measurements, **options})
            assert not result.isError
            assert decode_result(result) == expected
            for invalid in (True, "400"):
                rejected = await session.call_tool('project_uci', {
                    'document':fixture(), 'measurements':{'bar_width':invalid},
                })
                assert rejected.isError
