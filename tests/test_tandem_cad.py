"""Nominal tandem CAD geometry follows the independently resolved station datums."""
import json
import math
from pathlib import Path

import pytest

from bikecraft.solidcraft import compile_tandem

ROAD = Path(__file__).parent / 'fixtures/core_contract/v1/road.json'


def test_nominal_tandem_body_endpoints_and_sections():
    document = json.loads(ROAD.read_text())
    plan = compile_tandem(document, {'boom_x_mm': 805, 'stoker_bb_z_mm': 27})
    roles = {item['id']: item['points'] for item in plan['tandem']['members']}
    tubes = plan['geometry']['tubes']
    for role in ('boom', 'stoker-seat', 'stoker-top', 'seat-stay', 'chain-stay'):
        tube = tubes['tandem_' + role.replace('-', '_')]
        assert [tube['start'], tube['end']] == roles[role]
        assert tube['volume_mm3'] > 0
    bb = tubes['tandem_stoker_bb']
    assert [(a+b)/2 for a,b in zip(bb['start'], bb['end'])] == pytest.approx([-805, 0, 27])
    assert math.dist(bb['start'], bb['end']) == document['geometry']['bb_width']
    names = [c['params']['body_name'] for c in plan['commands'] if c['command'].startswith('solid.') and 'body_name' in c['params']]
    assert 'BB_shell_PROXY' in names and 'tandem_stoker_bb' in names
    assert not any('chainstay_PROXY' in name or 'seatstay_PROXY' in name for name in names)
    assert all('tandem_' + role.replace('-', '_') in names for role in ('boom', 'stoker-seat', 'stoker-top', 'seat-stay', 'chain-stay'))


def test_unsupported_bent_seat_is_rejected():
    document = json.loads(ROAD.read_text())
    document['geometry']['seat_bend_offset'] = 10
    with pytest.raises(ValueError, match='straight standard diamond'):
        compile_tandem(document)


@pytest.mark.asyncio
@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_real_tandem_cad_roundtrip(tmp_path):
    from bikecraft.solidcraft import build_tandem
    examples = Path(__file__).resolve().parents[1] / 'examples'
    document = json.loads((examples/'tandem-reference-frame.json').read_text())
    configuration = json.loads((examples/'tandem-two-station-study.json').read_text())
    result = await build_tandem(document, configuration, root=tmp_path)
    folder = Path(result['directory'])
    checks = json.loads((folder/'validation.json').read_text())
    assert result['body_count'] == 11
    assert {'tandem_boom','tandem_stoker_seat','tandem_stoker_top','tandem_seat_stay','tandem_chain_stay','tandem_stoker_bb'} <= {row['body'] for row in checks['tube_checks']}
    assert all(row['passed'] for row in checks['tube_checks'])
    for path in (result['native'], result['step']):
        assert Path(path).stat().st_size > 0
    assert all(row['passed'] for row in checks['native_roundtrip']['body_checks'])
    assert all(row['passed'] for row in checks['step_roundtrip']['body_checks'])


@pytest.mark.asyncio
@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_mcp_tandem_build(tmp_path):
    import os
    import sys
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    examples = Path(__file__).resolve().parents[1] / 'examples'
    document = json.loads((examples/'tandem-reference-frame.json').read_text())
    configuration = json.loads((examples/'tandem-two-station-study.json').read_text())
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            assert 'tandem_build' in {tool.name for tool in (await session.list_tools()).tools}
            result = await session.call_tool('tandem_build', {'document':document, 'configuration':configuration})
            assert not result.isError
            assert decode_result(result)['body_count'] == 11
