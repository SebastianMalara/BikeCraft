"""Independent checks of the archived rear IS drawing and both public entrypoints."""
import asyncio
import json
import os
from pathlib import Path
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.brake_evidence import RearISMountReportInput, rear_is_mount_interface_report
from test_project_tasks import call


def measured(value, uncertainty=0.02):
    return {'value_mm': value, 'uncertainty_mm': uncertainty, 'evidence': 'Synthetic gauge fixture'}


def mount_input(mount='chainstay', hub='142_e_thru'):
    offset = 0 if hub == '135_qr' else 3.5
    return {
        'mount': mount, 'hub': hub, 'spacing': measured(51),
        'lug_m': {'bore': measured(6.2), 'axle_radius': measured(78.1),
                  'thickness': measured(7.5), 'hub_face_offset': measured(offset)},
        'lug_n': {'bore': measured(6.2), 'axle_radius': measured(39.9),
                  'thickness': measured(7.5), 'hub_face_offset': measured(offset)},
    }


def report(payload):
    return rear_is_mount_interface_report(RearISMountReportInput.model_validate(payload))


@pytest.mark.parametrize(('mount', 'page'), [('seat_stay', 7), ('chainstay', 8)])
@pytest.mark.parametrize(('hub', 'bounds'), [
    ('135_qr', [-.3, 1.3]), ('142_e_thru', [2.2, 3.8]), ('148_e_thru', [2.2, 3.8]),
])
def test_report_uses_explicit_archived_drawing_and_hub(mount, page, hub, bounds):
    result = report(mount_input(mount, hub))
    assert result['source']['page'] == page
    assert result['source']['revision'] == '3.4, 2020-08-19'
    assert result['source']['url'].endswith(f'#page={page}')
    assert result['status'] == 'within'
    dimensions = result['dimensions']
    assert dimensions['lug_m']['dimensions']['axle_radius']['published_range_mm'] == [78.0, 78.2]
    assert dimensions['lug_n']['dimensions']['axle_radius']['published_range_mm'] == [39.8, 40.0]
    for part in ('lug_m', 'lug_n'):
        assert dimensions[part]['dimensions']['hub_face_offset']['published_range_mm'] == bounds


def test_boundaries_incomplete_evidence_and_wrong_hub_remain_distinct():
    payload = mount_input(hub='135_qr')
    payload['spacing'] = measured(51, .1)
    payload['lug_m']['hub_face_offset'] = measured(-.3, 0)
    assert report(payload)['status'] == 'within'
    payload['lug_n']['bore'] = measured(6.29, .02)
    assert report(payload)['dimensions']['lug_n']['status'] == 'unknown'
    payload['lug_m']['thickness'].pop('evidence')
    assert report(payload)['dimensions']['lug_m']['status'] == 'unknown'
    payload['hub'] = '142_e_thru'
    assert report(payload)['status'] == 'outside'
    payload['hub'] = '157'
    with pytest.raises(ValueError, match='hub'):
        report(payload)


@pytest.mark.parametrize(('mount', 'angle', 'uncertainty', 'rotor', 'status', 'bounds'), [
    ('seat_stay', 200, 1, 140, 'within', (None, 201)),
    ('seat_stay', 201, .1, 180, 'unknown', (None, 201)),
    ('seat_stay', 203, 1, 203, 'outside', (None, 201)),
    ('chainstay', 57, 1, 180, 'within', (56, None)),
    ('chainstay', 55, 0, 160, 'outside', (56, None)),
    ('chainstay', 80, 0, 220, 'unknown', (56, None)),
])
def test_clocking_applies_only_the_published_one_sided_limit(mount, angle, uncertainty, rotor, status, bounds):
    payload = mount_input(mount)
    payload['clocking'] = {'rotor_diameter_mm': rotor, 'angle_i_deg': angle,
                           'uncertainty_deg': uncertainty, 'evidence': 'Angle I on a synthetic frame'}
    result = report(payload)
    assert result['status'] == 'within'
    clocking = result['clocking']
    assert clocking['source']['figure'] == 'C-077'
    assert clocking['source']['url'].endswith('#page=10')
    assert clocking['status'] == status
    assert (clocking['published_minimum_deg'], clocking['published_maximum_deg']) == bounds


@pytest.mark.asyncio
async def test_cli_and_mcp_report_the_same_independent_lug_failure(tmp_path):
    payload = mount_input()
    payload['lug_n']['axle_radius'] = measured(40.5)
    payload['clocking'] = {'rotor_diameter_mm': 160, 'angle_i_deg': 80,
                           'uncertainty_deg': 1, 'evidence': 'Angle I on a synthetic frame'}
    source = tmp_path / 'rear-is-datums.json'
    source.write_text(json.dumps(payload))
    environment = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    process = await asyncio.create_subprocess_exec(
        sys.executable, '-m', 'bikecraft.cli', 'brake-is-rear-mount-report', str(source),
        env=environment, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
    )
    stdout, stderr = await process.communicate()
    assert process.returncode == 0, stderr.decode()
    result = json.loads(stdout)
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=environment)
    async with stdio_client(server) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        assert result == await call(session, 'brake_is_rear_mount_report', request=payload)
    assert result['status'] == 'outside'
    assert result['dimensions']['spacing']['status'] == 'within'
    assert result['dimensions']['lug_m']['status'] == 'within'
    assert result['dimensions']['lug_n']['dimensions']['axle_radius']['status'] == 'outside'
    assert result['clocking']['status'] == 'within'
