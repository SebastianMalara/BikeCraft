"""A direct-edit topology transaction reaches every nominal frame output."""
from copy import deepcopy
from math import dist
import pytest
from bikecraft import native_runtime as core


def move_joint_x(doc, node, delta):
    """Apply the same longitudinal driver advertised to the drawing handle."""
    driver = core.preview(doc)['drawing_nodes']['joint:' + node]['drivers'][0]
    root, *path = driver.split('/')
    changes = {root: deepcopy(doc['geometry'][root])}
    target = changes[root]
    for key in path[:-1]:
        target = target[int(key) if isinstance(target, list) else key]
    key = int(path[-1]) if isinstance(target, list) else path[-1]
    target[key] += delta
    return core.run('project.geometry', {'document': doc, 'changes': changes})['document']


@pytest.mark.parametrize('family,node', [('tandem','captain-seat-top'), ('longtail','longtail-front-left')])
def test_node_moves_in_project_exports(family,node):
    applied=core.run('project.special_frame.apply',{'family':family})
    doc=applied['document']
    launch=applied.get('launch_drawing') or applied['tandem']
    ground=core.run('frame.solve',{'document':doc,'space':'ground'})
    assert launch['points']==ground['points']
    assert launch['members']==ground['extra_tubes']
    doc=move_joint_x(doc,node,24)
    assert core.run('document.normalize',{'document':doc})['document']==doc
    solved=core.run('frame.solve',{'document':doc})
    shape=doc['geometry']
    for side in ('front','rear'):
        elevation=solved['ground_points'][side+'_axle'][2]+solved['ground_metrics']['bb_height_mm']
        assert elevation==pytest.approx(shape[side+'_bsd']/2+shape[side+'_tire_height'])
    if family=='longtail':
        assert shape['longtail']['deck_length_mm']==800
        assert shape['longtail']['deck_front_from_axle_mm']==539
        assert next(j for j in shape['topology']['joints'] if j['id']=='longtail-front-drive')['position_mm'][0]==539
    assert core.run('frame.connectivity',{'document':doc})['status']=='nominal_connected'
    workshop=core.run('frame.workshop',{'document':doc})
    rows={r['id']:r for r in workshop['cutlist']['members']}
    preview=core.preview(doc)
    for m in solved['extra_tubes']:
        name='extra_tube_'+m['id']
        assert rows[name]['developed_length_mm']==pytest.approx(dist(m['start'],m['end']))
        assert preview['tube_details'][name]['diameters']==[m['diameter_mm']]
        assert name in workshop['cutlist_csv']
    for view in ('side','top'):
        sheet=core.drawing_sheet(doc,view)['svg']
        assert all('data-extra-tube="'+m['id']+'"' in sheet for m in solved['extra_tubes'])
        assert core.drawing_dxf(doc,view)['units']=='mm'


def test_deck_drivers_resize_all_corners_and_keep_platform_rectangular():
    doc = core.run('project.special_frame.apply', {'family': 'longtail'})['document']
    node = 'joint:longtail-back-drive'
    for view, driver in [('side', 'deck_top_from_axle_mm'), ('top', 'deck_width_mm')]:
        assert core.preview(doc, view)['drawing_nodes'][node]['drivers'] == [
            'longtail/deck_length_mm', 'longtail/' + driver]
    config = {**doc['geometry']['longtail'], 'deck_width_mm': 190., 'deck_top_from_axle_mm': 312.}
    updated = core.run('project.geometry', {'document': doc, 'changes': {'longtail': config}})['document']
    corners = updated['geometry']['topology']['joints']
    rail_z = 312. - min(config['deck_thickness_mm'], 25.) / 2.
    assert {tuple(j['position_mm']) for j in corners} == {
        (x, y, rail_z) for x in [config['deck_front_from_axle_mm'],
                                config['deck_front_from_axle_mm'] - config['deck_length_mm']]
                       for y in [-95., 95.]}


def test_generated_corner_has_one_edit_path():
    doc = core.run('project.special_frame.apply', {'family': 'longtail'})['document']
    topology = deepcopy(doc['geometry']['topology'])
    topology['joints'][0]['position_mm'][2] += 12
    with pytest.raises(core.NativeCoreError, match='Longtail member'):
        core.run('project.geometry', {'document': doc, 'changes': {'topology': topology}})
    config = {**doc['geometry']['longtail'], 'deck_top_from_axle_mm': 200.}
    with pytest.raises(core.NativeCoreError, match='rear tyre clearance'):
        core.run('project.geometry', {'document': doc, 'changes': {'longtail': config}})


def test_longtail_brace_can_slide_on_its_material_hosts():
    doc=core.run('project.special_frame.apply',{'family':'longtail'})['document']
    topology=deepcopy(doc['geometry']['topology'])
    brace=next(m for m in topology['extra_tubes'] if m['id']=='longtail-brace-left')
    brace['end']['fraction']=0.52
    doc=core.run('project.geometry',{'document':doc,'changes':{'topology':topology}})['document']
    assert core.run('frame.connectivity',{'document':doc})['status']=='nominal_connected'
    brace['end']['tube']='head_tube'
    with pytest.raises(core.NativeCoreError):
        core.run('project.geometry',{'document':doc,'changes':{'topology':topology}})


@pytest.mark.asyncio
@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_SOLIDCRAFT_INTEGRATION')!='1',reason='Requires local SolidCraft')
@pytest.mark.parametrize('family,node',[('tandem','captain-seat-top'),('longtail','longtail-front-left')])
async def test_material_frame_step_matches_edited_drawing(tmp_path,family,node):
    import json
    from math import sqrt
    from pathlib import Path
    from bikecraft.assembly import load_project
    from bikecraft.solidcraft import build_frame, extra_tube_name

    doc=core.run('project.special_frame.apply',{'family':family})['document']
    doc=move_joint_x(doc,node,12.)
    drawing=core.run('frame.solve',{'document':doc,'space':'ground'})
    model=load_project(doc)
    build=await build_frame(model.geometry,document=model,root=tmp_path)
    assert build['status']=='complete'
    folder=Path(build['directory'])
    measured={b['name']:b for b in json.loads((folder/'step-measurements.json').read_text())['bodies']}
    for tube in drawing['extra_tubes']:
        body=measured[extra_tube_name(tube)]
        assert body['closed']
        start,end=tube['start'],tube['end']
        for i,(a,b) in enumerate(zip(start,end)):
            radius=tube['diameter_mm']/2*sqrt(max(0.,1.-((b-a)/dist(start,end))**2))
            assert body['bbox']['min'][i]==pytest.approx(min(a,b)-radius,abs=.1)
            assert body['bbox']['max'][i]==pytest.approx(max(a,b)+radius,abs=.1)
