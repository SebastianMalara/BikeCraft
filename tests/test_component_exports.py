"""Component export contracts shared by the Python CLI and MCP tools."""
import csv
import json
from pathlib import Path
import subprocess
import sys
from xml.etree import ElementTree

import pytest

from bikecraft import native_runtime, server


@pytest.fixture
def assembly():
    return json.loads(Path('tests/fixtures/core_contract/v1/assembly_drop.json').read_text())


def test_component_bom_preserves_quantities_without_rewriting_the_document(assembly, tmp_path):
    assembly = native_runtime.run('assembly.mass_properties', {
        'document': assembly, 'changes': {'components': {
            'rear_wheel': {'basis': 'declared', 'source': 'Test', 'quantity': 1, 'mass_g': 900},
        }},
    })['document']
    path = tmp_path / 'assembly.json'
    original = json.dumps(assembly)
    path.write_text(original)
    result = subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'component-bom', str(path),
                                      '--component', 'rear_wheel'], text=True)
    row, = csv.DictReader(result.splitlines())
    assert (row['id'], row['quantity'], float(row['known_mass_g'])) == ('rear_wheel', '1', 900)
    scoped = server.component_bom(assembly, ['rear_wheel', 'group:wheels', 'group:front'])['csv']
    rows = list(csv.DictReader(scoped.splitlines()))
    assert [row['id'] for row in rows].count('rear_wheel') == 1
    assert {row['id'] for row in rows} >= {'front_wheel', 'rear_wheel', 'fork', 'stem', 'handlebar'}
    assert {row['id'] for row in rows}.isdisjoint({'frame', 'crankset'})
    assert path.read_text() == original
    with pytest.raises(ValueError, match='at least one'):
        native_runtime.component_bom(assembly, [])


def test_component_drawing_formats_keep_view_coordinates_and_sheet_scale(assembly):
    whole = native_runtime.preview(assembly)['svg']
    selected = native_runtime.preview(assembly, components=['stem'])['svg']
    assert ElementTree.fromstring(whole).get('viewBox') == ElementTree.fromstring(selected).get('viewBox')
    assert 'data-component="stem"' in selected
    assert 'data-component="fork"' in whole and 'data-component="fork"' not in selected
    assert 'data-view-part="dimensions"' not in selected
    scope = ['group:wheels', 'group:front']
    result = server.drawing_sheet(assembly, scale=12, units='in', components=scope)
    assert result['sheet']['scale'] == 12 and result['sheet']['units'] == 'in'
    assert all(f'data-wheel="wheel.{end}"' in result['svg'] for end in ('front', 'rear'))
    assert 'data-tube=' not in result['svg']
    assert 'data-view-part="dimensions"' not in result['svg']
    pdf = server.drawing_pdf([{'document':assembly, 'components':scope, 'settings':{'scale':12}}])
    assert pdf['pages'][0]['scale'] == 12 and pdf['content_base64'].startswith('JVBER')
    image = server.drawing_image(assembly, 'side', width_px=600, components=scope)
    assert image['content_base64'].startswith('iVBOR')
    dxf = server.drawing_dxf(assembly, components=['stem'])
    assert dxf['units'] == 'mm' and dxf['scale'] == 1
    assert len(dxf['dxf']) < len(server.drawing_dxf(assembly)['dxf'])
    with pytest.raises(ValueError, match='no geometry'):
        native_runtime.preview(assembly, 'cockpit', components=['rear_wheel'])
