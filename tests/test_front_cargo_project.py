"""A joint edit drives the drawing, fixture, cut list and export from the saved project."""
import math
import pytest
from bikecraft import native_runtime as core
from bikecraft.assembly import load_project
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.solidcraft import compile_frame


@pytest.mark.parametrize('family', ['long_john', 'wheel_deck'])
def test_edited_material_frame(family):
    doc = core.run('project.special_frame.apply', {'family':family})['document']
    topology = doc['geometry']['topology']
    corner = next(j for j in topology['joints'] if j['id'] == 'deck-nose-left')
    corner['position_mm'][0] += 35
    doc = core.run('project.geometry', {'document':doc,'changes':{'topology':topology}})['document']
    assert core.run('document.normalize', {'document':doc})['document'] == doc
    spec = load_project(doc)
    solved = core.run('frame.solve', {'document':doc})
    report = core.run('frame.workshop', {'document':doc})
    rows = {r['id']:r for r in report['cutlist']['members']}
    preview = core.preview(doc)
    svg = preview['svg']
    for m in solved['extra_tubes']:
        key = 'extra_tube_' + m['id']
        assert rows[key]['developed_length_mm'] == pytest.approx(math.dist(m['start'],m['end']))
        assert key in report['cutlist_csv']
        assert preview['tube_details'][key]['diameters'] == [m['diameter_mm']]
        assert preview['tube_details'][key]['wall'] == m['wall_mm']
        side = preview['editable_parts'][key]['side']
        assert side['length'] == pytest.approx(rows[key]['developed_length_mm'])
        assert all(node in preview['drawing_nodes'] for node in preview['editable_parts'][key]['nodes'])
        assert 'data-extra-tube="'+m['id']+'"' in svg
    rail = next(m for m in solved['extra_tubes'] if m['id']=='deck-rail-left')
    assert rail['end'] == pytest.approx(corner['position_mm'])
    assert 'joint:deck-nose-left' in preview['drawing_nodes']
    for view in ('side', 'top'):
        sheet = core.drawing_sheet(doc, view)['svg']
        assert all('data-extra-tube="'+m['id']+'"' in sheet for m in solved['extra_tubes'])
        dxf = core.drawing_dxf(doc, view)
        assert dxf['units'] == 'mm' and 'ENTITIES' in dxf['dxf']
    with pytest.raises(ValueError,match='steering linkage pivots'):
        make_freecad_plan(doc)
    with pytest.raises(ValueError,match='steering linkage pivots'):
        compile_frame(spec.geometry,document=spec)


def test_oversize_front_tyre_refused_before_creation():
    with pytest.raises(core.NativeCoreError,match='tyre clearance'):
        core.run('project.special_frame.apply', {'family':'wheel_deck','configuration':{
            'deck_height_mm':555,'front_bsd':451}})
