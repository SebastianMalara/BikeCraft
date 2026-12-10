"""Check persistence, geometry independence and the native rendering surfaces."""
from copy import deepcopy
import json
from pathlib import Path
from xml.etree import ElementTree

import pytest

from bikecraft import native_runtime
from bikecraft.assembly import load_project
from bikecraft.solidcraft import compile_assembly

FIXTURES = Path('tests/fixtures/core_contract/v1')


def fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def example():
    return json.loads(Path('examples/appearance-study.json').read_text())


def paint(document, appearance):
    return native_runtime.run('project.appearance', {
        'document': document, 'appearance': appearance,
    })['document']


def artwork(svg, name):
    return ElementTree.fromstring(svg).find(f'.//{{*}}g[@data-artwork="{name}"]')


def test_appearance_roundtrip_and_layer():
    road = fixture('road')
    look = example()
    look['base'] = look['base'].upper()
    look['marks'][0]['art']['text'] = '<script> & studio'
    document = paint(road, look)
    assert document['appearance']['base'] == '#9c432f'
    assert native_runtime.run('document.normalize', {'document': document})['document'] == document
    comparison = native_runtime.run('document.compare', {'before': road, 'after': document})
    assert comparison['appearance_changed'] is True
    assert comparison['requires_geometry_rebuild'] is False
    before = native_runtime.preview(road)
    preview = native_runtime.preview(document)
    assert preview['effective_geometry'] == before['effective_geometry']
    assert preview['metrics'] == before['metrics']
    assert '#9c432f' in preview['svg']
    assert artwork(preview['svg'], 'name').find('{*}text').text == '<script> & studio'
    assert artwork(preview['svg'], 'ridge').find('{*}polygon') is not None
    assert '<script>' not in preview['svg']
    assert artwork(native_runtime.preview(document, 'top')['svg'], 'name') is None
    # The technical sheet shows tube outlines and centrelines only: no frame paint, no decals.
    sheet = native_runtime.drawing_sheet(document)
    assert artwork(sheet['svg'], 'name') is None
    assert '#9c432f' not in sheet['svg']
    changed = native_runtime.run('project.geometry', {
        'document': document, 'changes': {'reach': 412},
    })['document']
    assert changed['appearance'] == document['appearance']
    after = native_runtime.preview(changed)
    assert artwork(after['svg'], 'name').get('transform') != artwork(preview['svg'], 'name').get('transform')
    cleared = paint(document, {})
    assert 'appearance' not in cleared
    assert native_runtime.preview(cleared)['svg'] == before['svg']


def test_assembly_paint_and_validation():
    source = fixture('assembly_flat')
    look = example()
    document = paint(source, look)
    assert document['frame']['appearance'] == look
    neutral = native_runtime.run('document.normalize', {'document': source})['document']
    assert {key: value for key, value in document.items() if key != 'frame'} == {
        key: value for key, value in neutral.items() if key != 'frame'
    }
    preview = native_runtime.preview(document)
    assert '#2a3946' in preview['svg']
    plan = compile_assembly(load_project(document))
    assignments = [entry['params'] for entry in plan['commands'] if entry['command'] == 'appearance.assign']
    assert any(command['color'] == '#2a3946' and 'front_end_fork_crown' in command['bodies']
               for command in assignments)
    for invalid in (dict(look, base='url(bad)'), dict(look, marks=look['marks'] * 2)):
        with pytest.raises(native_runtime.NativeCoreError):
            paint(document, invalid)
    invalid = deepcopy(look)
    invalid['marks'][1]['art']['polygons'][0][0][0] = 0.51
    with pytest.raises(native_runtime.NativeCoreError):
        paint(document, invalid)


@pytest.mark.asyncio
async def test_appearance_cli_and_mcp():
    import os
    import subprocess
    import sys

    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client

    from bikecraft.solidcraft import decode_result

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'appearance',
                          str(FIXTURES/'road.json'), 'examples/appearance-study.json'],
                         check=True, capture_output=True, text=True, env=env)
    parameters = StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            painted = await session.call_tool('project_appearance', {
                'document': fixture('road'), 'appearance': example(),
            })
            assert not painted.isError
            assert decode_result(painted)['document'] == json.loads(cli.stdout)
