import json
import math
import os
import subprocess
from pathlib import Path
from xml.etree import ElementTree

import pytest

from bikecraft.assembly import AssemblyDocument, add_front_end, resolve_assembly
from bikecraft.drawing import draw_assembly
from bikecraft.geometry import norm, sub
from bikecraft.native_runtime import run
from bikecraft.solidcraft import build_assembly, compile_assembly, validate_front_end_bounds


@pytest.fixture
def assembly():
    original = AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    return add_front_end(original)


def test_svg_and_cad_share_resolved_primitive_geometry(assembly):
    from bikecraft._reference_geometry import ground_scene
    local = resolve_assembly(assembly)
    _, resolved = ground_scene(local['geometry'], local)
    primitives = resolved['front_end']['primitives']
    plan = compile_assembly(assembly)
    cylinders = {c['params']['body_name']: c['params'] for c in plan['commands']
                 if c['command'] == 'solid.cylinder' and c['params']['body_name'].startswith('front_end_')}
    root = ElementTree.fromstring(draw_assembly(assembly, resolved=resolved))
    groups = {node.attrib['data-front-end']: node for node in root.findall('.//*[@data-front-end]')}
    assert set(groups) == {p['id'] for p in primitives}
    assert set(cylinders) == {'front_end_' + p['id'] for p in primitives}
    for p in primitives:
        node = groups[p['id']]
        line = node[0]
        projected = ' '.join(f'{point[0]:.3f},{-point[2]:.3f}' for point in (p['start_mm'], p['end_mm']))
        assert line.attrib['points'] == projected
        assert float(line.attrib['stroke-width']) == p['diameter_mm']
        params = cylinders['front_end_' + p['id']]
        assert params['base'] == p['start_mm']
        assert params['height'] == pytest.approx(math.dist(p['start_mm'], p['end_mm']))
        assert params['diameter'] == p['diameter_mm']
        assert params['axis'] == pytest.approx([x / params['height'] for x in sub(p['end_mm'], p['start_mm'])])
    assert {g.attrib['data-component'] for g in groups.values()} == {'fork', 'headset', 'stem', 'handlebar'}


def test_legacy_assembly_keeps_schematic_fork():
    assembly = AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    root = ElementTree.fromstring(draw_assembly(assembly))
    assert not root.findall('.//*[@data-front-end]')
    assert not any(c['params'].get('body_name', '').startswith('front_end_') for c in compile_assembly(assembly)['commands'])


def test_bounds_validation_rejects_wrong_solid_size(assembly):
    resolved = resolve_assembly(assembly)
    bodies = []
    for p in resolved['front_end']['primitives']:
        start, end = p['start_mm'], p['end_mm']
        delta = sub(end, start)
        axis = [x / norm(delta) for x in delta]
        extents = [p['diameter_mm'] / 2 * math.sqrt(max(0, 1 - u*u)) for u in axis]
        bodies.append({'name':'front_end_' + p['id'], 'bbox':{
            'min':[min(a,b)-r for a,b,r in zip(start,end,extents)],
            'max':[max(a,b)+r for a,b,r in zip(start,end,extents)]}})
    assert len(validate_front_end_bounds(resolved, {'bodies':bodies})) == len(bodies)
    bodies[0]['bbox']['max'][0] += 1
    with pytest.raises(RuntimeError, match='front-end dimensions'):
        validate_front_end_bounds(resolved, {'bodies':bodies})


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
@pytest.mark.parametrize('kind', ['flat', 'drop'])
async def test_front_end_solidcraft_build_and_step(assembly, tmp_path, kind):
    data = assembly.model_dump(mode='json')
    data['front_end']['handlebar_kind'] = kind
    assembly = AssemblyDocument.model_validate(data)
    expected = len(resolve_assembly(assembly)['front_end']['primitives'])
    result = await build_assembly(assembly, root=tmp_path)
    folder = Path(result['directory'])
    assert result['body_count'] == 15 + expected
    validation = json.loads((folder / 'validation.json').read_text())
    assert len(validation['front_end_checks']) == expected
    assert all(check['passed'] for check in validation['front_end_checks'])
    step = Path(result['step'])
    assert step.read_text().startswith('ISO-10303-21')
    step_measure = tmp_path / 'step-measure.json'
    subprocess.run([os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI', 'solidcraft-cli'), 'eval',
                    str(step), '--json-out', str(step_measure)], check=True, capture_output=True)
    imported = json.loads(step_measure.read_text())
    assert len(imported['bodies']) == 15 + expected
    assert all(body['closed'] for body in imported['bodies'])
    posed = run('assembly.solve', {'document': data, 'space': 'ground'})
    assert len(validate_front_end_bounds(posed, imported)) == expected


@pytest.mark.parametrize('kind', ['flat', 'drop'])
def test_cockpit_plan_projects_shared_primitive_centerlines(assembly, kind):
    data = assembly.model_dump(mode='json')
    data['front_end']['handlebar_kind'] = kind
    project = AssemblyDocument.model_validate(data)
    resolved = run('assembly.solve', {'document': data, 'space': 'ground'})
    primitives = [p for p in resolved['front_end']['primitives'] if p['id'].startswith(('stem_', 'handlebar_', 'headset_')) or p['id'] == 'spacers']
    svg = ElementTree.fromstring(draw_assembly(project, 'cockpit'))
    groups = {node.attrib['data-front-end']: node for node in svg.findall('.//*[@data-front-end]')}
    assert set(groups) == {p['id'] for p in primitives}
    bounds = list(map(float, svg.attrib['viewBox'].split()))
    for primitive in primitives:
        group = groups[primitive['id']]
        assert group.attrib['data-component'] in {'stem', 'headset', 'handlebar'}
        projected = [tuple(map(float, pair.split(','))) for pair in group[0].attrib['points'].split()]
        endpoints = primitive['start_mm'], primitive['end_mm']
        for (x, y, _), actual in zip(endpoints, projected, strict=True):
            assert actual == pytest.approx((x, -y), rel=0, abs=0.0005)
        assert float(group[0].attrib['stroke-width']) == primitive['diameter_mm']
        for point in (primitive['start_mm'], primitive['end_mm']):
            radius = primitive['diameter_mm']/2
            assert bounds[0] <= point[0]-radius and point[0]+radius <= bounds[0]+bounds[2]
            assert bounds[1] <= -point[1]-radius and -point[1]+radius <= bounds[1]+bounds[3]
    assert len(svg.findall('.//*[@data-component="handlebar"]')) >= 2
    assert any('Larghezza' in (node.text or '') for node in svg.findall('.//{*}text'))


def test_cockpit_view_requires_components():
    old = AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    with pytest.raises(ValueError, match='requires a mounted front end'):
        draw_assembly(old, 'cockpit')
