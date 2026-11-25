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


@pytest.mark.parametrize('family', ['long_john', 'wheel_deck', 'longtail'])
@pytest.mark.parametrize('variant', ['diamond', 'step-through', 'mixte', 'branched'])
def test_clamp_clearance_in_material_drawing(family, variant):
    project = core.run('project.special_frame.apply', {'family':family, 'variant':variant})
    doc = project['document']
    for inset in (40, 55, 32):
        if inset != 40:
            doc = core.run('project.geometry', {'document':doc, 'changes':{'seat_joint_inset':inset}})['document']
        solved = core.run('frame.solve', {'document':doc})
        cap = solved['points']['seat_top']
        ends = [solved['rear_triangle']['stays'][role]['start_mm'] for role in ('seat_drive','seat_left')]
        if 'top_tube' in solved['tubes']:
            ends.append(solved['tubes']['top_tube']['start'])
        for member, tube in zip(doc['geometry']['topology']['extra_tubes'],solved['extra_tubes']):
            ends.extend(tube[end] for end in ('start','end') if member[end]['tube']=='seat_tube')
        assert min(math.dist(cap,end) for end in ends) >= inset - 1e-6
        if variant == 'diamond' or family != 'longtail' and variant == 'branched':
            assert min(math.dist(cap,end) for end in ends) == pytest.approx(inset)
        assert core.preview(doc)['tube_details']['seat_tube']['clamp_clearance_mm'] == solved['seat_clamp']['clearance_mm']
        if inset==40:
            assert not solved['seat_clamp']['insufficient']


@pytest.mark.parametrize('family', ['long_john', 'wheel_deck'])
def test_frame_type_change_keeps_configured_front_geometry_and_replaces_legacy_study(family):
    legacy = core.run('project.special_frame.apply', {
        'family':'long_john', 'configuration':{'front_offset_x_mm':800}
    })['document']
    config = {'deck_length_mm':790, 'head_angle':68}
    request = {'family':family, 'variant':'diamond', 'configuration':config}
    direct = core.run('project.special_frame.apply', request)
    plan = core.run('project.special_frame.apply', {**request, 'document':legacy, 'change_type':True})
    material = plan['document']
    assert 'special_frame' in plan['reset']
    assert material['geometry']['front_cargo']['family'] == family
    for key in ('reach','stack','head_angle','front_bsd','fork_length','bb_drop'):
        assert material['geometry'][key] == direct['document']['geometry'][key]
    assert material['geometry']['topology']['joints'] == direct['document']['geometry']['topology']['joints']
    ordinary = core.run('project.special_frame.apply', {
        'document':material, 'change_type':True, 'family':'ordinary', 'variant':'diamond'
    })
    assert 'front_cargo' in ordinary['reset']
    assert 'front_cargo' not in ordinary['document']['geometry']



@pytest.mark.parametrize('family', ['long_john', 'wheel_deck', 'longtail'])
def test_cargo_type_replaces_mounted_wheels_that_override_its_layout(family):
    import json
    from pathlib import Path
    source = json.loads((Path(__file__).parent/'fixtures/core_contract/v1/assembly_flat.json').read_text())
    source = core.run('project.geometry', {'document':source, 'changes':{'seat_joint_inset':80}})['document']
    plan = core.run('project.special_frame.apply', {'document':source, 'family':family,
                                                   'variant':'diamond', 'change_type':True})
    candidate = plan['document']
    assert 'wheels' in plan['reset']
    assert candidate['front_end'] == source['front_end']
    g = core.run('frame.solve', {'document':candidate['frame']})
    assert math.dist(g['points']['seat_top'],g['rear_triangle']['stays']['seat_drive']['start_mm']) >= 80 - 1e-6
    effective = core.preview(candidate)['effective_geometry']
    for key in ('front_bsd','rear_bsd','front_tire_height','rear_tire_height','fork_length'):
        assert effective[key] == candidate['frame']['geometry'][key]
