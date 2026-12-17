"""Coverage describes declared evidence, not physical fit or verified sources."""
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.catalog import load_catalog
from bikecraft.catalog_coverage import coverage
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]


def test_coverage_exposes_missing_quality_and_empty_family():
    catalog = load_catalog()
    library = json.loads((ROOT/'src/bikecraft/data/component_library.json').read_text())
    library['presets'] = [row for row in library['presets'] if row['family'] != 'wheel']
    result = coverage(catalog, library)
    wheel = next(row for row in result['reusable_presets']['families'] if row['family'] == 'wheel')
    assert wheel['slots'] == ['wheel_front','wheel_rear'] and wheel['preset_count'] == 0
    assert wheel['geometry_levels'] == {} and wheel['parameter_evidence'] == {}
    frame = next(row for row in result['catalog']['component_kinds'] if row['kind'] == 'frame')
    assert frame['geometry_quality'] == {'unspecified':1}
    dropout = next(row for row in result['catalog']['component_kinds'] if row['kind'] == 'dropout')
    assert dropout['geometry_quality'] == {'dimensioned':17, 'metadata':15, 'exact_asset':1}
    sources = result['catalog']['sources']
    assert sum(row['record_count'] for row in result['catalog']['tube_families']) == result['catalog']['tube_records']
    assert sources['hash_declared'] + sources['hash_missing'] == sources['total']
    assert 'not verified' in result['scope']['source_hashes']
    assert 'separate namespaces' in result['scope']['classification']


@pytest.mark.asyncio
async def test_cli_mcp_same_current_coverage():
    env = {**os.environ, 'PYTHONPATH':str(ROOT/'src')}
    output = subprocess.check_output([sys.executable,'-m','bikecraft.cli','catalog-coverage'], env=env, text=True)
    expected = json.loads(output)
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            result = await session.call_tool('catalog_coverage', {})
            assert not result.isError
            assert decode_result(result) == expected
            sources = await session.call_tool('catalog_sources', {})
            assert not sources.isError
            assert decode_result(sources)['tube_counts_by_source'] == load_catalog()['tube_counts_by_source']
    families = expected['reusable_presets']['families']
    assert len(families) == 44 and sum(row['preset_count'] for row in families) == 122
    assert next(row for row in families if row['family'] == 'feature_trunnion')['preset_count'] == 1
    assert next(row for row in families if row['family'] == 'cable_guide')['slot_pattern'] == 'cable_guide:<id>'
    assert next(row for row in families if row['family'] == 'cable_port')['slot_pattern'] == 'cable_port:<id>'
    assert next(row for row in families if row['family'] == 'cable_clip')['slot_pattern'] == 'cable_clip:<id>'
    assert next(row for row in families if row['family'] == 'cable_stop')['slot_pattern'] == 'cable_stop:<id>'
    assert next(row for row in families if row['family'] == 'accessory_boss')['slot_pattern'] == 'accessory_boss:<id>'
    assert next(row for row in families if row['family'] == 'bottle_cage')['slot_pattern'] == 'accessory_cage:<id>'
    assert next(row for row in families if row['family'] == 'bottle')['slot_pattern'] == 'accessory_mount:<id>'
    assert next(row for row in families if row['family'] == 'battery')['study_slot'] == 'power_unit:battery'
    assert next(row for row in families if row['family'] == 'power_housing')['study_slot'] == 'power_unit:housing'
    assert all(row['geometry_levels'] == {'envelope':row['preset_count']} for row in families)
    assert expected['catalog']['tube_records'] == sum(load_catalog()['tube_counts_by_source'].values())
