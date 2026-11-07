"""Witness independent transfer, conflict rejection and public tool availability."""
from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

FIXTURES = Path('tests/fixtures/core_contract/v1')


def fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def run(operation, **payload):
    return native_runtime.run(operation, payload)


def extract(document, kind):
    return run('project.template.extract', document=document, kind=kind)['template']


def apply(document, template):
    return run('project.template.apply', document=document, template=template)['document']


def test_annotation_templates_preserve_other_groups():
    point = lambda x, z: {'kind': 'point', 'x_mm': x, 'z_mm': z}
    dimension = {'id':'length', 'kind':'horizontal', 'label':'Orizzontale',
                 'anchors':[point(0, 0), point(120, 0)], 'offset_mm':25}
    note = {'id':'existing', 'kind':'note', 'label':'Testare la luce', 'anchors':[point(0, 0)], 'offset_mm':0}
    source = run('project.annotations', document=fixture('road'), annotations=[dimension])['document']
    target = run('project.appearance', document=fixture('assembly_flat'),
                 appearance={'base':'#9c432f'})['document']
    target = run('project.annotations', document=target, annotations=[note])['document']
    template = extract(source, 'dimensions')
    assert template['kind'] == 'dimensions'
    assert set(template['data'][0]) == {'id','kind','label','anchors','offset_mm'}
    updated = apply(target, template)
    annotations = updated['frame'].pop('drawing_annotations')
    before = deepcopy(target)
    before['frame'].pop('drawing_annotations')
    assert updated == before
    assert [row['id'] for row in annotations] == ['existing','length']
    restored = apply(target, extract(source, 'notes'))
    assert 'drawing_annotations' not in restored['frame']
    same_id = dict(template, data=[dict(template['data'][0], id=note['id'])])
    with pytest.raises(native_runtime.NativeCoreError, match='unique'):
        apply(target, same_id)
    with pytest.raises(native_runtime.NativeCoreError):
        apply(target, dict(template, template_version=2))


def test_geometry_template_respects_identity_and_locks():
    source, target = fixture('road'), fixture('assembly_flat')
    template = extract(source, 'geometry')
    assert 'name' not in template['data']['geometry']
    assert 'source_id' not in template['data']['geometry']
    result = apply(target, template)
    assert result['frame']['geometry']['reach'] == source['geometry']['reach']
    assert result['frame']['geometry']['name'] == target['frame']['geometry']['name']
    assert result['wheels'] == target['wheels']
    assert result['frame']['constraints'] == target['frame']['constraints']
    incomplete = deepcopy(template)
    del incomplete['data']['geometry']['reach']
    with pytest.raises(native_runtime.NativeCoreError, match='tutte le quote'):
        apply(target, incomplete)
    target['frame']['constraints']['locked_fields'] = ['reach']
    with pytest.raises(native_runtime.NativeCoreError, match='bloccate'):
        apply(target, template)
    target['frame']['constraints']['locked_fields'] = []
    target['frame']['constraints']['frame_locked'] = True
    with pytest.raises(native_runtime.NativeCoreError, match='bloccate'):
        apply(target, template)


def test_component_and_project_templates_validate_mounting():
    source, target = fixture('assembly_flat'), fixture('road')
    template = extract(source, 'components')
    updated = apply(target, template)
    normalized_target = run('document.normalize', document=target)['document']
    assert updated['frame'] == normalized_target
    assert updated['front_end'] is not None
    assert updated['wheels'] == source['wheels']
    incompatible = deepcopy(template)
    incompatible['data']['wheels']['rear']['hub_old_mm'] = 148
    with pytest.raises(native_runtime.NativeCoreError, match='OLD'):
        apply(target, incompatible)
    project_template = extract(target, 'project')
    assert apply(source, project_template) == normalized_target
    with pytest.raises(native_runtime.NativeCoreError, match='versionato'):
        apply(source, dict(project_template, data={}))
    painted = run('project.appearance', document=source, appearance={'base':'#9c432f'})['document']
    assert apply(painted, extract(target, 'appearance')) == run('document.normalize', document=source)['document']


@pytest.mark.asyncio
async def test_template_cli_and_mcp(tmp_path):
    source = fixture('road')
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = [sys.executable, '-m', 'bikecraft.cli', 'template']
    exported = subprocess.check_output([*cli, 'export', str(FIXTURES/'road.json'), 'geometry'], env=env)
    template = json.loads(exported)
    file = tmp_path/'geometry.template.json'
    file.write_bytes(exported)
    applied = json.loads(subprocess.check_output([*cli, 'apply', str(FIXTURES/'road.json'), str(file)], env=env))
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            captured = await session.call_tool('project_template_extract', {'document':source, 'kind':'geometry'})
            assert not captured.isError
            assert decode_result(captured)['template'] == template
            replayed = await session.call_tool('project_template_apply', {'document':source, 'template':template})
            assert not replayed.isError
            assert decode_result(replayed)['document'] == applied
