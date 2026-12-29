"""Exercise the Rust MCP CLI or the Python server with a real SolidCraft build."""
import argparse
import asyncio
import json
import os
from pathlib import Path
import sys
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from bikecraft.solidcraft import decode_result


async def smoke_rust(binary: Path) -> None:
    parameters = StdioServerParameters(command=str(binary.resolve(strict=True)), args=['mcp'])
    async with stdio_client(parameters) as (read, write):
        async with ClientSession(read, write) as session:
            initialized = await session.initialize()
            assert 'bikecraft-cli skill bikecraft-mcp' in (initialized.instructions or '')
            listing = await session.list_tools()
            assert {'spec_normalize', 'frame_solve', 'parts_list'} <= {tool.name for tool in listing.tools}
            spec = {'name': 'Rust MCP smoke', 'reach': 402}
            result = decode_result(await session.call_tool('frame_solve', {'spec': spec}))
            assert result['points']['head_top'][0] == 402
            print(f'{initialized.serverInfo.name} {initialized.serverInfo.version}: '
                  f'{len(listing.tools)} tools, frame_solve passed')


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

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--rust-cli', type=Path, help='Run the stdio smoke against a built bikecraft-cli')
    args = parser.parse_args()
    asyncio.run(smoke_rust(args.rust_cli) if args.rust_cli else main())
