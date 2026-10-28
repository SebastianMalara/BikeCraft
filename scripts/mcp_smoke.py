"""Exercise the public BikeCraft MCP boundary, including a real SolidCraft build."""
import asyncio
import json
import os
from pathlib import Path
import sys
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from bikecraft.solidcraft import decode_result


async def main():
    project=Path(__file__).resolve().parents[1]
    spec=json.loads((project/'examples/albarda-m.json').read_text())
    spec['name']='Albarda M - MCP end-to-end verification'
    env={**os.environ,'BIKECRAFT_OUTPUT_DIR':str(project/'build'/'mcp-smoke')}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (r,w):
        async with ClientSession(r,w) as session:
            await session.initialize()
            normalized=decode_result(await session.call_tool('spec_normalize',{'payload':spec}))
            document=normalized['document']
            result=decode_result(await session.call_tool('document_build',{'document':document}))
            saved=json.loads((Path(result['directory'])/'document.json').read_text())
            assert saved==document
            assert result['status']=='complete' and result['body_count']==10
            print(json.dumps(result,indent=2))

if __name__=='__main__': asyncio.run(main())
