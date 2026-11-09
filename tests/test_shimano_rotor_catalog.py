"""Published nominal rotor dimensions remain separate from fit and CAD claims."""
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.catalog import load_catalog, search
from bikecraft.catalog_coverage import coverage
from bikecraft.catalog_schema import DimensionFilter
from bikecraft.solidcraft import decode_result


@pytest.mark.parametrize(('model','mount'), [('6b750','6-bolt'),('cl750','CENTER LOCK')])
@pytest.mark.parametrize('diameter',[200,220])
def test_published_rotor_nominal_dimensions_and_provenance(model, mount, diameter):
    data=load_catalog()
    item=next(row for row in data['components'] if row['id']==f'shimano-rt-{model}-{diameter}')
    source=f'shimano-rt-{model}'
    assert item['kind']=='brake_rotor' and item['geometry_quality']=='dimensioned'
    assert item['dimensions_mm']=={'rotor_diameter':diameter,'rotor_thickness':2.2}
    assert item['interfaces']=={'rotor_mount':mount}
    assert item['source_ids']==[source]
    for field in ('dimensions_mm.rotor_diameter','dimensions_mm.rotor_thickness','interfaces.rotor_mount'):
        assert item['field_sources'][field]==[source]
    assert next(s for s in data['sources'] if s['id']==source)['url'].endswith(f'P-RT-{model.upper()}.html')
    assert 'asset' not in item and 'envelope_mm' not in item
    assert any('nominal' in note.lower() for note in item['notes'])
    assert any('not established' in note.lower() for note in item['notes'])


@pytest.mark.asyncio
async def test_rotor_search_and_coverage_through_cli_and_mcp():
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    filters=[{'name':'rotor_diameter','unit':'mm','minimum':200,'maximum':200},
             {'name':'rotor_thickness','unit':'mm','minimum':2.2,'maximum':2.2}]
    cmd=[sys.executable,'-m','bikecraft.cli','catalog','--kind','brake_rotor',
         '--interface','6-bolt','--geometry-quality','dimensioned']
    for rule in filters: cmd.extend(['--dimension',json.dumps(rule)])
    cli=json.loads(subprocess.check_output(cmd,env=env,text=True))
    assert [row['id'] for row in cli]==['shimano-rt-6b750-200']
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            result=await session.call_tool('catalog_search',{'kind':'brake_rotor','interface':'6-bolt',
                'geometry_quality':'dimensioned','dimensions':filters})
            assert not result.isError
            answer=decode_result(result)
            assert answer['records']==cli and answer['compatibility']=='not_evaluated'
            response=await session.call_tool('catalog_coverage',{})
            assert not response.isError
            report=decode_result(response)
    rotor=next(row for row in report['catalog']['component_kinds'] if row['kind']=='brake_rotor')
    assert rotor['record_count']==5 and rotor['geometry_quality']=={'dimensioned':5}
    assert 'not verified' in report['scope']['source_hashes']
    unknown=DimensionFilter(name='track_width',unit='mm',minimum=1)
    assert search(kind='brake_rotor',dimensions=[unknown]) == []
