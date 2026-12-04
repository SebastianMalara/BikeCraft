"""Wizard longtails are connected saved projects, not detached deck studies."""
import copy
import json
import math
import os
from pathlib import Path

import pytest

from bikecraft.assembly import load_project
from bikecraft.native_runtime import NativeCoreError, preview, run
from bikecraft.project_wizard import wizard_action


def make(topology='diamond', **inputs):
    return wizard_action('confirm', {'wizard_version': 2, 'step': 'review', 'answers': {
        'use': 'longtail', 'topology': topology, 'longtail': inputs}})


def test_longtail_project_members_and_roundtrip():
    result = make()
    document = result['document']
    historical = json.loads(Path('examples/longtail-wizard-project.json').read_text())
    for role, old, current in (
        ('top_tube', 'ZONL12670', 'ZONL12750001'),
        ('down_tube', 'ZONA12750', 'MTQ380B806'),
    ):
        assert historical['geometry'][role]['code'] == old
        historical['geometry'][role]['code'] = current
    assert document == historical
    spec = document['geometry']
    assert spec['front_bsd'] == 559 and spec['rear_bsd'] == 406
    assert spec['longtail']['deck_length_mm'] == 800
    assert result['summary']['special_study'] is None
    assert result['summary']['longtail']['clearance_mm'] == pytest.approx(19)
    normalized = run('document.normalize', {'document': json.loads(json.dumps(document))})['document']
    assert normalized == document
    assert load_project(document).model_dump(mode='json') == document
    solved = run('frame.solve', {'document': document})
    # A missing drop preserves the hosted 90% attachment of the material stays.
    seat_top = solved['points']['seat_top']
    lowered = run('project.geometry', {'document': document, 'changes': {'seat_stay_drop': 20}})['document']
    moved = run('frame.solve', {'document': lowered})
    for side in ('left', 'drive'):
        assert solved['rear_triangle']['stays'][f'seat_{side}']['start_mm'] == pytest.approx(
            [0.9 * coordinate for coordinate in seat_top])
        assert moved['rear_triangle']['stays'][f'seat_{side}']['start_mm'] == pytest.approx(
            [(0.9 - 20 / spec['seat_length']) * coordinate for coordinate in seat_top])
    assert solved['points']['seat_stay_joint'] == pytest.approx(solved['tubes']['top_tube']['start'])
    rear = solved['points']['rear_axle']
    tubes = {t['id']: t for t in solved['extra_tubes']}
    assert len(tubes) == 6 and len(spec['topology']['joints']) == 4
    # Independent expected coordinates for all four deck corners.
    for side, sign in [('left', 1), ('drive', -1)]:
        rail = tubes['longtail-rail-' + side]
        for endpoint, x in [('start', rear[0] + 515), ('end', rear[0] + 515 - 800)]:
            assert rail[endpoint] == pytest.approx([x, sign * 75, rear[2] + 297 - 12.5])
        brace = tubes['longtail-brace-' + side]
        stay = solved['rear_triangle']['stays']['chain_' + side]
        assert brace['start'] == pytest.approx([a + .8 * (b-a) for a,b in zip(stay['start_mm'], stay['end_mm'])])
        assert brace['end'] == pytest.approx([a + .65 * (b-a) for a,b in zip(rail['start'], rail['end'])])
    axes = [tuple(tuple(t[end]) for end in ['start','end']) for t in tubes.values()]
    assert len(set(tuple(sorted(axis)) for axis in axes)) == 6
    assert all(t['length_mm'] > 1 and math.isfinite(t['length_mm']) for t in tubes.values())
    graph = run('frame.connectivity', {'document': document})
    assert graph['status'] == 'nominal_connected' and len(graph['components']) == 1
    assert all(s['start_host'] and s['end_on_dropout'] for s in spec['rear_triangle']['stays'].values())
    svg = preview(document)['svg']
    assert all(member in svg for member in tubes), 'Active project drawing contains every tail member'


@pytest.mark.parametrize('topology', ['diamond', 'step-through', 'mixte', 'branched'])
def test_longtail_wizard_variants(topology):
    result = make(topology)
    document = result['document']
    assert run('frame.connectivity', {'document': document})['status'] == 'nominal_connected'
    assert len(document['geometry']['topology']['extra_tubes']) == (6 if topology in ['diamond','step-through'] else 8)
    assert run('document.normalize', {'document': document})['document'] == document


def test_longtail_parameters_regenerate_and_survive_rider_promotion():
    result = make(deck_length_mm=900., deck_width_mm=200., deck_top_from_axle_mm=330., load_height_mm=400.)
    assert result['document']['geometry']['longtail']['deck_length_mm'] == 900
    draft = {'wizard_version': 2, 'step': 'review', 'answers': {
        'use': 'longtail', 'longtail': {'deck_length_mm': 900.}, 'posture': 'upright'}}
    assembled = wizard_action('confirm', draft)['document']
    assert assembled['frame']['geometry']['longtail']['deck_length_mm'] == 900
    assert load_project(assembled).model_dump(mode='json') == assembled
    assert run('assembly.solve', {'document': assembled})


@pytest.mark.parametrize('patch', [{'deck_length_mm':100.}, {'deck_top_from_axle_mm':150.},
                                {'deck_front_from_axle_mm':900., 'deck_length_mm':1500.},
                                {'deck_thickness_mm':5.}, {'unknown_field':1.}])
def test_longtail_refuses_invalid_projects_without_mutating_source(patch):
    document = make()['document']
    before = copy.deepcopy(document)
    with pytest.raises((NativeCoreError, ValueError)):
        run('project.longtail.apply', {'document': document, 'configuration': patch})
    assert document == before


def test_longtail_declaration_cannot_be_saved_without_its_members():
    document = make()['document']
    for changed in ['member', 'configuration', 'dropout']:
        bad = copy.deepcopy(document)
        if changed == 'member': bad['geometry']['topology']['extra_tubes'].pop()
        elif changed == 'configuration': bad['geometry']['longtail']['deck_length_mm'] += 50
        else: bad['geometry']['rear_triangle']['stays']['chain_left']['end_on_dropout'] = False
        with pytest.raises(NativeCoreError): run('document.normalize', {'document': bad})
    assert run('document.normalize', {'document': document})['document'] == document


def test_longtail_wizard_draft_resume_and_switching_use():
    initial = wizard_action('start', version=2)
    chosen = wizard_action('update', initial['draft'], {'use':'longtail','longtail':{'deck_length_mm':900.}}, 'next')
    assert wizard_action('resume', json.loads(json.dumps(chosen['draft']))) == chosen
    switched = wizard_action('update', chosen['draft'], {'use':'road'})
    assert 'longtail' not in switched['draft']['answers']
    assert 'longtail' not in switched['summary'] and 'longtail' not in switched['summary'].get('inputs', {})


def test_saved_longtail_requires_numeric_configuration_in_both_loaders():
    document = make()['document']
    document['geometry']['longtail']['deck_length_mm'] = True
    with pytest.raises(ValueError): load_project(document)
    with pytest.raises(NativeCoreError): run('document.normalize', {'document': document})


@pytest.mark.parametrize('changes, message', [
    ({'rear_bsd': 622}, 'rear tyre clearance'),
    ({'rear_tire_height': 70}, 'rear tyre clearance'),
    ({'rear_tire_height': 60}, 'rear tyre clearance'),
    ({'chainstay': 480}, 'ahead of the bottom bracket'),
])
def test_general_geometry_edits_recheck_longtail_atomically(changes, message):
    document = make()['document']
    before = copy.deepcopy(document)
    with pytest.raises(NativeCoreError, match=message):
        run('project.geometry', {'document': document, 'changes': changes})
    assert document == before
    updated = run('project.geometry', {'document': document, 'changes': {'reach': 420, 'rear_tire_height': 42}})['document']
    assert updated['geometry']['rear_tire_height'] == 42
    assert run('frame.connectivity', {'document': updated})['status'] == 'nominal_connected'
    study = run('project.longtail', {'document': updated, 'configuration': updated['geometry']['longtail']})
    assert study['checks']['state'] == 'clear'


def test_mounted_wheels_override_base_geometry_for_longtail_clearance():
    draft = {'wizard_version': 2, 'step': 'review', 'answers': {
        'use': 'longtail', 'posture': 'upright'}}
    document = wizard_action('confirm', draft)['document']
    before = copy.deepcopy(document)
    for changes in [{'tire_bsd_mm': 622, 'rim_bsd_mm': 622}, {'tire_height_mm': 70}, {'tire_height_mm': 60}]:
        with pytest.raises(NativeCoreError, match='rear tyre clearance'):
            run('project.geometry', {'document': document, 'wheel_changes': {'rear': changes}})
    assert document == before
    updated = run('project.geometry', {'document': document, 'wheel_changes': {'rear': {'tire_height_mm': 42}}})['document']
    assert updated['frame']['geometry'] == document['frame']['geometry']
    result = run('project.longtail', {'document': updated, 'configuration': document['frame']['geometry']['longtail']})
    assert result['wheels']['rear']['tire_height_mm'] == 42
    assert result['checks']['state'] == 'clear'
    # Loading a hand-edited assembly cannot bypass the effective wheel check.
    bad = copy.deepcopy(document)
    bad['wheels']['rear']['tire_bsd_mm'] = 622
    bad['wheels']['rear']['rim_bsd_mm'] = 622
    with pytest.raises(NativeCoreError, match='rear tyre clearance'):
        run('assembly.solve', {'document': bad})


@pytest.mark.parametrize('operation', ['frame.solve', 'frame.workshop', 'studio.preview', 'studio.dxf', 'studio.sheet'])
def test_invalid_saved_longtail_is_refused_by_resolvers_and_exports(operation):
    document = make()['document']
    document['geometry']['rear_bsd'] = 622
    with pytest.raises(NativeCoreError, match='rear tyre clearance'):
        run(operation, {'document': document})


def test_longtail_workshop_drawings_and_cad_share_tail_coordinates():
    from bikecraft import native_runtime
    from bikecraft.solidcraft import compile_frame
    from bikecraft.freecad_export import make_freecad_plan
    document = make()['document']
    spec = load_project(document).geometry
    solved = run('frame.solve', {'document': document})
    workshop = run('frame.workshop', {'document': document, 'setup': {'origin': 'rear_axle', 'tilt_deg': 12}})
    datums = {d['id']: d['point_mm'] for d in workshop['fixture']['points']}
    rows = {r['id']: r for r in workshop['cutlist']['members']}
    angle = math.radians(12)
    rear = solved['points']['rear_axle']
    for tube in solved['extra_tubes']:
        key = 'extra_tube_' + tube['id']
        assert rows[key]['developed_length_mm'] == pytest.approx(math.dist(tube['start'], tube['end']))
        assert key in workshop['cutlist_csv']
        for end in ['start', 'end']:
            x, y, z = [a-b for a,b in zip(tube[end], rear)]
            assert datums[key+'_'+end] == pytest.approx([x*math.cos(angle)-z*math.sin(angle), y, x*math.sin(angle)+z*math.cos(angle)])
            assert key+'_'+end in workshop['fixture_csv']
    study = run('project.longtail', {'document': document, 'configuration': document['geometry']['longtail']})
    paths = {p['name']: p for p in study['drawing']['polylines']}
    assert {t['id'] for t in solved['extra_tubes']} <= paths.keys()
    assert {'rear_chain_left','rear_chain_drive','rear_seat_left','rear_seat_drive'} <= paths.keys()
    assert 'chainstay_left' not in paths, 'Study uses declared stays, without duplicate proxies'
    for view in ['side', 'top']:
        svg = native_runtime.drawing_sheet(document, view=view)['svg']
        assert all(t['id'] in svg for t in solved['extra_tubes'])
        dxf = native_runtime.drawing_dxf(document, view=view)
        assert dxf['units'] == 'mm' and len(dxf['dxf']) > 1000
    plan = compile_frame(spec)
    # Cross tubes have real 3D solids but no zero-length side reference lines.
    for c in plan['commands']:
        if c['command'] == 'sketch.line':
            pts = c['params']['points']
            assert all(a != b for a,b in zip(pts, pts[1:]))
    bodies = {c['params'].get('body_name') for c in plan['commands']}
    assert {'extra_tube_'+t['id'].replace('-', '_') for t in solved['extra_tubes']} <= bodies
    assert len(make_freecad_plan(document)['bodies']) == 17


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1', reason='Requires local FreeCAD')
@pytest.mark.parametrize('topology,count', [('diamond',17), ('step-through',17), ('mixte',18), ('branched',17)])
def test_real_longtail_freecad_native_and_step_roundtrip(tmp_path, topology, count):
    from bikecraft.freecad_export import build_freecad, build_freecad_step
    document = make(topology, deck_length_mm=900., deck_top_from_axle_mm=330.)['document']
    native = build_freecad(document, tmp_path/'longtail.FCStd')
    step = build_freecad_step(document, tmp_path/'longtail.step')
    assert len(native['bodies']) == step['solid_count'] == count
    assert (tmp_path/'longtail.FCStd').stat().st_size > 1000
    assert (tmp_path/'longtail.step').stat().st_size > 1000


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_SOLIDCRAFT_INTEGRATION') != '1', reason='Requires local SolidCraft')
@pytest.mark.parametrize('topology,count', [('diamond',17), ('step-through',17), ('mixte',18), ('branched',17)])
async def test_real_longtail_solidcraft_native_and_step_roundtrip(tmp_path, topology, count):
    from bikecraft.solidcraft import build_frame
    document = load_project(make(topology, deck_length_mm=900., deck_top_from_axle_mm=330.)['document'])
    report = await build_frame(document.geometry, document=document, root=tmp_path)
    assert report['status'] == 'complete' and report['body_count'] == count
    validation = json.loads((Path(report['directory'])/'validation.json').read_text())
    for key in ['native_roundtrip', 'step_roundtrip']:
        assert all(c['closed'] and c['passed'] for c in validation[key]['body_checks'])
    assert all(c['passed'] and c['closed'] for c in validation['tube_checks'])
    assert json.loads((Path(report['directory'])/'document.json').read_text()) == document.model_dump(mode='json')


def test_longtail_study_can_explore_overlap_without_changing_saved_project():
    document = make()['document']
    before = copy.deepcopy(document)
    study = run('project.longtail', {'document': document, 'configuration': {
        **document['geometry']['longtail'], 'deck_top_from_axle_mm': 150}})
    assert study['checks']['state'] == 'overlap'
    assert document == before
    assert run('frame.solve', {'document': document})


def test_unsafe_saved_longtail_cannot_enter_either_cad_backend():
    from bikecraft.freecad_plan import make_freecad_plan
    from bikecraft.solidcraft import compile_frame
    document = make()['document']
    document['geometry']['rear_tire_height'] = 60
    with pytest.raises(NativeCoreError, match='rear tyre clearance'):
        make_freecad_plan(document)
    with pytest.raises(NativeCoreError, match='rear tyre clearance'):
        compile_frame(load_project(document).geometry)


def test_resize_material_deck_preserves_hosts_and_rejects_an_invalid_height():
    document = make('branched')['document']
    geometry = document['geometry']
    topology = copy.deepcopy(geometry['topology'])
    brace = next(t for t in topology['extra_tubes'] if t['id'] == 'longtail-brace-left')
    brace['start']['fraction'] = .7
    brace['end']['fraction'] = .4
    brace['wall_mm'] = 1.3
    document = run('project.geometry', {'document': document, 'changes': {'topology': topology}})['document']
    config = {**geometry['longtail'], 'deck_length_mm': 875, 'deck_width_mm': 180}
    changed = run('project.geometry', {'document': document, 'changes': {'longtail': config}})['document']
    assert changed['geometry']['rear_triangle'] == geometry['rear_triangle']
    assert changed['geometry']['topology']['extra_tubes'] == topology['extra_tubes']
    joints = {j['id']: j['position_mm'] for j in changed['geometry']['topology']['joints']}
    assert joints['longtail-back-left'][0] == joints['longtail-front-left'][0] - 875
    assert joints['longtail-front-left'][1] - joints['longtail-front-drive'][1] == 180
    assert run('frame.connectivity', {'document': changed})['status'] == 'nominal_connected'
    nodes = preview(changed)['drawing_nodes']
    cuts = run('frame.workshop', {'document': changed})['cutlist']['members']
    for tube in changed['geometry']['topology']['extra_tubes']:
        ends = []
        for end in ('start', 'end'):
            host = tube[end]['tube']
            node = host if host.startswith('joint:') else f'extra:{tube["id"]}:{end}'
            ends.append(nodes[node]['point'])
        row = next(row for row in cuts if row['id'] == 'extra_tube_' + tube['id'])
        assert row['developed_length_mm'] == pytest.approx(math.dist(*ends))
    with pytest.raises(NativeCoreError, match='rear tyre clearance'):
        run('project.geometry', {'document': changed, 'changes': {'longtail': {**config, 'deck_top_from_axle_mm': 240}}})
    assert run('document.normalize', {'document': changed})['document'] == changed
