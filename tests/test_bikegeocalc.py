"""Acceptance checks against exports generated in the bikegeocalc interface."""
import json
from math import hypot
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.bikegeocalc import import_bikegeocalc
from bikecraft.solidcraft import decode_result

FIXTURES = Path(__file__).parent / 'fixtures' / 'bikegeocalc'
CASES = ('road', 'gravel', 'touring')


@pytest.mark.parametrize('bike', CASES)
def test_file_and_link_import_the_same_measured_project(bike):
    raw = (FIXTURES / f'{bike}.json').read_text(encoding='utf-8')
    source = json.loads(raw)
    exported = import_bikegeocalc(raw, 'file')
    shared = import_bikegeocalc((FIXTURES / f'{bike}.url').read_text(), 'link')
    assert shared.pop('shadow') == (bike == 'touring')
    assert not exported.pop('shadow')
    assert shared == exported

    document = exported['document']
    frame = document['frame']
    geometry = frame['geometry']
    assert geometry['name'] == source['name']
    assert geometry['source_id'] == 'user-bikegeocalc'
    for field, key in {
        'reach': 'reach', 'stack': 'stack', 'head_angle': 'headTubeAngle',
        'seat_angle': 'seatTubeAngle', 'chainstay': 'chainStayLength',
        'bb_drop': 'bottomBracketDrop', 'head_length': 'headTubeLength',
        'seat_length': 'seatTubeCenterToTop', 'fork_offset': 'forkRake',
    }.items():
        assert geometry[field] == pytest.approx(source[key], abs=0.1 if field.endswith('angle') else 0.5)
    assert frame['evidence']['reach']['basis'] == 'imported'
    assert {'head_od', 'front_bsd', 'rear_bsd'} <= set(exported['assumed_fields'])
    assert geometry['fork_length'] == pytest.approx(hypot(source['forkLength'], source['forkRake']), abs=0.001)
    assert 'fork_axial_length' in {row['field'] for row in exported['read']}
    assert 'reach' in {row['field'] for row in exported['derived']}
    assert geometry['front_bsd'] / 2 + geometry['front_tire_height'] == pytest.approx(source['wheelRadius'])
    assert document['front_end']['stem_angle_deg'] == -source['stemAngle']
    assert document['front_end']['stem_length_mm'] == pytest.approx(source['stemLength'], abs=0.001)
    assert document['front_end']['spacer_stack_mm'] == pytest.approx(source['headsetSpacersStack'], abs=0.001)
    assert document['front_end']['upper_headset_stack_mm'] == source['headsetTopStack']
    assert document['seating']['saddle_tilt_deg'] == -source['saddleAngle']
    assert document['seating']['post_setback_mm'] == source['seatpostSetback']
    assert document['drivetrain']['crank_length_mm'] == source['crankLength']

    solved = native_runtime.run('assembly.solve', {'document': document})
    bb_x, bb_y = source['bottomBracketX'], source['bottomBracketY']
    bar = solved['front_end']['datums']['handlebar_center']
    hand = solved['front_end']['datums']['hand_left']
    assert [bar[0], bar[2]] == pytest.approx([
        source['handlebarBackX'] + source['handlebarDiameter'] / 2 - bb_x,
        source['handlebarTopY'] - source['handlebarDiameter'] / 2 - bb_y,
    ], abs=0.001)
    assert [hand[0], hand[2]] == pytest.approx([
        source['hoodsRestTopX'] - bb_x, source['hoodsRestTopY'] - bb_y,
    ], abs=0.001)
    assert solved['seating']['metrics']['saddle_height_mm'] == pytest.approx(source['saddleTopToBottomBracket'], abs=0.001)
    assert solved['geometry']['wheelbase_frame_coordinates'] == pytest.approx(source['wheelBase'], abs=0.001)
    assert solved['geometry']['ground_pitch_deg'] == pytest.approx(0, abs=0.001)
    assert native_runtime.run('document.normalize', {'document': document})['document'] == document


def test_frame_only_export_keeps_missing_components_unmounted():
    full = json.loads((FIXTURES / 'road.json').read_text(encoding='utf-8'))
    frame_keys = (
        'bottomBracketX', 'bottomBracketY', 'seatTubeTopCenterX', 'seatTubeTopCenterY',
        'headTubeTopCenterX', 'headTubeTopCenterY', 'headTubeBottomCenterX',
        'headTubeBottomCenterY', 'hubY', 'backHubX', 'offsetX',
    )
    result = import_bikegeocalc('\ufeff' + json.dumps({key: full[key] for key in frame_keys}), 'file')
    assert 'assembly_version' not in result['document']
    assert {'fork_length', 'fork_offset', 'name'} <= set(result['assumed_fields'])


@pytest.mark.parametrize(('kind', 'source', 'code'), [
    ('file', '[]', 'bikegeocalc_file'),
    ('file', '{"name":"example","reach":390}', 'bikegeocalc_file'),
    ('file', '{"offsetX":true}', 'bikegeocalc_file'),
    ('file', '0' * 64_001, 'bikegeocalc_size'),
    ('link', ' ' * 64_001, 'bikegeocalc_size'),
    ('link', 'https://www.bikegeocalc.com/', 'bikegeocalc_no_state'),
    ('link', 'https://bikegeocalc.com/#share-key', 'bikegeocalc_no_state'),
    ('link', 'https://www.bikegeocalc.com/#4Testa2Z', 'bikegeocalc_link'),
    ('link', 'https://bikegeocalc.com.example/#4Testa2Z', 'bikegeocalc_link'),
    ('link', 'https://bikegeocalc.com@example.org/#4Testa2Z', 'bikegeocalc_link'),
])
def test_bad_sources_are_rejected(kind, source, code):
    with pytest.raises(native_runtime.NativeCoreError) as error:
        import_bikegeocalc(source, kind)
    assert error.value.errors[0]['code'] == code


@pytest.mark.asyncio
async def test_cli_and_mcp_import_both_sources():
    base = [sys.executable, '-m', 'bikecraft.cli', 'import-bikegeocalc']
    path = FIXTURES / 'road.json'
    link = (FIXTURES / 'road.url').read_text().strip()
    cli_file = json.loads(subprocess.check_output([*base, '--file', str(path)]))
    cli_link = json.loads(subprocess.check_output([*base, '--link', link, '--document']))
    assert cli_file['document'] == cli_link

    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=dict(os.environ))
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            for source, kind in [(path.read_text(encoding='utf-8'), 'file'), (link, 'link')]:
                response = await session.call_tool('geometry_import_bikegeocalc', {'source': source, 'kind': kind})
                assert not response.isError, response
                assert decode_result(response) == cli_file
