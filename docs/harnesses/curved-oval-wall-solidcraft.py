"""Compare selected lateral STEP faces in SolidCraft with the FreeCAD witness."""
import asyncio
import hashlib
import json
from pathlib import Path
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft.solidcraft import decode_result
from bikecraft.tube_interior import _verified_body_mapping


async def main(folder, freecad_report, output):
    folder = folder.resolve()
    reference = json.loads(freecad_report.read_text())
    _, body_names = _verified_body_mapping(folder / 'validation.json', 'seat_tube')
    files = {'native_roundtrip': folder / 'frame.solidcraft', 'step_roundtrip': folder / 'frame.step'}
    hashes = {stage: hashlib.sha256(file.read_bytes()).hexdigest() for stage, file in files.items()}
    assert hashes['step_roundtrip'] == reference['step_sha256']
    parameters = StdioServerParameters(command='solidcraft-cli',
                                      args=['mcp', '--headless', '--allow-path', str(folder)])
    result = {}
    async with asyncio.timeout(120):
        async with stdio_client(parameters) as (reader, writer):
            async with ClientSession(reader, writer) as session:
                await session.initialize()
                for stage, file in files.items():
                    decode_result(await session.call_tool('open', {'path': str(file)}))
                    measurements = []
                    for pair in reference['lateral_wall']['pairs_mm']:
                        items = [{'type': 'face', 'body': body_names[stage], 'point': point} for point in pair]
                        measurement = decode_result(await session.call_tool('measure', {'items': items}))
                        measurements.append(measurement)
                    result[stage] = measurements
    assert all(hashlib.sha256(file.read_bytes()).hexdigest() == hashes[stage] for stage, file in files.items())
    report = {'step_sha256': hashes['step_roundtrip'], 'native_sha256': hashes['native_roundtrip'],
              'measurements': result}
    output.write_text(json.dumps(report, indent=2) + '\n')


if __name__ == '__main__':
    asyncio.run(main(*(Path(value) for value in sys.argv[1:])))
