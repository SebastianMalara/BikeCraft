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

from bikecraft import native_runtime, templates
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


@pytest.mark.parametrize('python', [False, True])
def test_locked_frame_takes_a_template_that_differs_only_in_materials(python):
    use = (lambda document, template: templates.apply(document, template)['document']) if python else apply
    target = fixture('road')
    template = extract(target, 'geometry')
    template['data']['geometry']['member_materials'] = {'head_tube': 'carbon'}
    target['constraints']['frame_locked'] = True
    assert use(target, template)['geometry']['member_materials'] == {'head_tube': 'carbon'}
    template['data']['geometry']['reach'] += 5
    with pytest.raises(Exception, match='bloccate|locked'):
        use(target, template)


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


def test_rider_template_changes_only_configuration():
    source = run('assembly.rider', document=fixture('assembly_drop'), configuration={
        'thigh_mm': 475, 'torso_deg': 46,
        'foot_motion': {'phase_a_deg': 60, 'pitch_a_deg': -8, 'phase_b_deg': 250, 'pitch_b_deg': 12},
    })['document']
    target = fixture('assembly_flat')
    target['frame']['constraints']['frame_locked'] = True
    target = run('assembly.seating', document=target)['document']
    target = run('assembly.drivetrain', document=target)['document']
    target = run('assembly.rider', document=target, configuration={'thigh_mm': 420})['document']
    template = extract(source, 'rider')
    assert template == {'template_version': 1, 'kind': 'rider', 'data': source['rider']}
    updated = apply(target, template)
    assert updated == {**target, 'rider': source['rider']}
    study = run('project.rider', document=updated)
    solved = run('assembly.solve', document=target, space='ground')
    assert study['status'] == 'ready'
    assert study['configuration'] == source['rider']
    for key, part, datum in (
        ('saddle_xz_mm', 'seating', 'saddle_reference'),
        ('hand_xz_mm', 'front_end', 'hand_left'),
    ):
        x, _, z = solved[part]['datums'][datum]
        assert study['contacts'][key] == [x, z]
    assert run('document.normalize', document=json.loads(json.dumps(updated)))['document'] == updated
    empty = extract(fixture('assembly_flat'), 'rider')
    assert empty['data'] is None
    assert apply(updated, empty) == {key: value for key, value in target.items() if key != 'rider'}
    assert extract(apply(target, extract(source, 'components')), 'rider') == template
    with pytest.raises(native_runtime.NativeCoreError, match='richiede un assieme'):
        extract(fixture('road'), 'rider')
    with pytest.raises(native_runtime.NativeCoreError, match='richiede un assieme'):
        apply(fixture('road'), template)
    with pytest.raises(native_runtime.NativeCoreError, match='misure|rider|manichino|anatomia'):
        apply(target, dict(template, data={**template['data'], 'thigh_mm': 50}))


@pytest.mark.asyncio
@pytest.mark.parametrize('kind,name', [('geometry', 'road'), ('rider', 'assembly_flat')])
async def test_template_cli_and_mcp(tmp_path, kind, name):
    target = fixture(name)
    source = target
    if kind == 'rider':
        source = run('assembly.rider', document=source, configuration={'torso_deg': 49})['document']
    source_file = tmp_path/'source.json'
    source_file.write_text(json.dumps(source))
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = [sys.executable, '-m', 'bikecraft.cli', 'template']
    exported = subprocess.check_output([*cli, 'export', str(source_file), kind], env=env)
    template = json.loads(exported)
    file = tmp_path/f'{kind}.template.json'
    file.write_bytes(exported)
    applied = json.loads(subprocess.check_output([*cli, 'apply', str(FIXTURES/f'{name}.json'), str(file)], env=env))
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            captured = await session.call_tool('project_template_extract', {'document':source, 'kind':kind})
            assert not captured.isError
            assert decode_result(captured)['template'] == template
            replayed = await session.call_tool('project_template_apply', {'document':target, 'template':template})
            assert not replayed.isError
            assert decode_result(replayed)['document'] == applied
