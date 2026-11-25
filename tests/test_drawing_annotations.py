"""Independent numeric, document and channel witnesses for drawing annotations."""
import json
from pathlib import Path
import subprocess
import sys
from xml.etree import ElementTree

import pytest

from bikecraft import native_runtime

FIXTURES = Path('tests/fixtures/core_contract/v1')


def fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def datum(name):
    return {'kind':'datum','datum':name}


def point(x, z):
    return {'kind':'point','x_mm':x,'z_mm':z}


def annotation(name, kind, anchors, label='', offset=55):
    return {'id':name,'kind':kind,'anchors':anchors,'label':label,'offset_mm':offset}


def edit(document, annotations):
    return native_runtime.run('project.annotations', {
        'document':document,'annotations':annotations,
    })['document']


def test_annotations_use_projected_references_and_fixed_coordinates():
    original = fixture('road')
    note = '<img src=x onerror=alert(1)> & <test>'
    rows = [
        annotation('linked','horizontal',[datum('bb'), datum('head_top')], 'Reach', 600),
        annotation('fixed','aligned',[point(10,15),point(40,55)]),
        annotation('angle','angle',[point(10,0),point(0,0),point(0,30)]),
        annotation('slope','inclination',[point(0,0),point(10,-10)]),
        annotation('note','note',[datum('seat_top')],note),
    ]
    document = edit(original, rows)
    comparison = native_runtime.run('document.compare', {'before':original,'after':document})
    assert comparison['drawing_annotations_changed'] is True
    assert comparison['requires_geometry_rebuild'] is False
    before = native_runtime.preview(document,'side')
    changed = native_runtime.run('project.geometry', {'document':document,'changes':{'reach':400}})['document']
    after = native_runtime.preview(changed,'side')
    values = lambda result: {row['id']:row['value'] for row in result['drawing']['annotations']}
    assert values(before) == pytest.approx({'linked':before['ground_controls']['reach'],'fixed':50,'angle':90,'slope':-45,'note':None})
    assert values(after)['linked'] == after['ground_controls']['reach'] and values(after)['fixed'] == 50
    svg = ElementTree.fromstring(after['svg'])
    assert note in list(svg.itertext())
    assert svg.find('.//{*}img') is None
    assert float(svg.attrib['viewBox'].split()[1]) < -650
    assert native_runtime.preview(changed,'top')['drawing'] is None
    assert 'data-annotation=' not in native_runtime.preview(changed,'top')['svg']


def test_annotation_missing_references_and_invalid_data():
    rows = [
        annotation('missing','vertical',[datum('bb'),datum('saddle_reference')]),
        annotation('coincident','aligned',[datum('bb'),point(0,0)]),
    ]
    original = fixture('road')
    result = native_runtime.preview(edit(original,rows),'side')
    assert [item['status'] for item in result['drawing']['annotations']] == ['missing_datum','degenerate']
    assert result['document']['drawing_annotations'] == rows
    for invalid in (rows * 2, [dict(rows[0], anchors=[point(3200,0),datum('bb')])],
                    [dict(rows[0], label='line\nbreak')], [dict(rows[0], kind='angle')]):
        with pytest.raises(native_runtime.NativeCoreError):
            edit(original, invalid)


def test_cli_edits_saved_document_and_draws_annotated_svg(tmp_path):
    data = tmp_path/'annotations.json'
    data.write_text(json.dumps([annotation('cli','vertical',[datum('bb'),datum('head_top')])]))
    project = tmp_path/'project.json'
    cli = [sys.executable,'-m','bikecraft.cli']
    project.write_bytes(subprocess.check_output([*cli,'annotations',str(FIXTURES/'road.json'),str(data)]))
    svg = subprocess.check_output([*cli,'draw',str(project)])
    assert b'data-annotation="cli"' in svg and b'554.38 mm' in svg
