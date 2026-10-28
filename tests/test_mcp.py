import os
import sys
import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from bikecraft.solidcraft import decode_result


@pytest.mark.asyncio
async def test_real_stdio_domain_tools(tmp_path):
    env={**os.environ,'BIKECRAFT_OUTPUT_DIR':str(tmp_path),'PYTHONPATH':str(__import__('pathlib').Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (r,w):
        async with ClientSession(r,w) as s:
            await s.initialize()
            names={t.name for t in (await s.list_tools()).tools}
            assert {'catalog_search','tube_cut','frame_solve','frame_plan','frame_build','catalog_export_database'}<=names
            result=decode_result(await s.call_tool('catalog_search',{'kind':'yoke'}))
            assert result['records'][0]['id']=='bfs-jbypm3019'
            result=decode_result(await s.call_tool('frame_solve',{'spec':{'reach':402}}))
            assert result['points']['head_top'][0]==402
            frames=decode_result(await s.call_tool('frame_interfaces',{'spec':{}}))
            target=frames['datums']['head_bottom']
            placement=decode_result(await s.call_tool('component_place',{'request':{
                'source':{'name':'test_asset','origin_mm':[0,0,0],'basis':'proxy'},
                'target':target}}))
            assert placement['transform']['translation_mm']==target['origin_mm']
            assert placement['compatibility']=='not_evaluated'
            normalized=decode_result(await s.call_tool('spec_normalize',{'payload':{'reach':402}}))
            assert normalized['document']['evidence']['head_od']['basis']=='assumed'
            compared=decode_result(await s.call_tool('spec_compare',{'before':{'reach':382},'after':normalized['document']}))
            assert compared['requires_geometry_rebuild']
            assert (await s.call_tool('spec_normalize',{'payload':{'schema_version':2}})).isError
            error=await s.call_tool('tube_cut',{'code':'ZONL12670','length':1000})
            assert error.isError
            result=decode_result(await s.call_tool('catalog_export_database',{}))
            assert result['components']==26
