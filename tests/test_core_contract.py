"""Version 1 reference vectors: witnesses derive from independent closed-form geometry.

The JSON files are frozen input fixtures, not snapshots of engine results. Length and
coordinate tolerance is 1e-6 mm; angle tolerance is 1e-8 degrees. Actual future
native/WASM bindings should run these same inputs and compare semantic fields.
"""
import copy
import json
import math
from pathlib import Path

import pytest

from bikecraft.reference_engine import execute

FIXTURES = Path(__file__).parent / 'fixtures' / 'core_contract' / 'v1'
MM = 1e-6
DEG = 1e-8


def fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def request(operation, payload, **extra):
    return {'contract_version': 1, 'operation': operation, 'payload': payload, **extra}


def run(operation, payload):
    response = execute(request(operation, payload, request_id='case-1'))
    assert response['ok'], response
    assert response['contract_version'] == 1 and type(response['contract_version']) is int
    assert response['request_id'] == 'case-1'
    assert response['errors'] == []
    assert response['engine']
    assert isinstance(response['generator_versions'], dict)
    json.dumps(response, allow_nan=False)
    return response['result']


def analytic(spec):
    """Compute frame datums and controls directly from BB/chord/axle definitions."""
    h, s = map(math.radians, (spec['head_angle'], spec['seat_angle']))
    ux, uz = -math.cos(h), math.sin(h)
    fx, fz = math.sin(h), math.cos(h)
    ht = (spec['reach'], 0, spec['stack'])
    hb = (ht[0] - ux*spec['head_length'], 0, ht[2] - uz*spec['head_length'])
    seat = (-spec['seat_length']*math.cos(s), 0, spec['seat_length']*math.sin(s))
    rear = (-math.sqrt(spec['chainstay']**2-spec['bb_drop']**2), 0, spec['bb_drop'])
    fork_axial = spec['lower_headset_stack'] + math.sqrt(spec['fork_length']**2-spec['fork_offset']**2)
    axle = (hb[0]-ux*fork_axial+fx*spec['fork_offset'], 0,
            hb[2]-uz*fork_axial+fz*spec['fork_offset'])
    joint = (ht[0]-ux*spec['top_joint_inset'], 0, ht[2]-uz*spec['top_joint_inset'])
    ett = spec['reach']+spec['stack']/math.tan(s)
    bend = (-spec['seat_bend_height']/math.tan(s)+spec['seat_bend_offset'], 0, spec['seat_bend_height'])
    inset = spec.get('seat_joint_inset', 40)
    start = [a - inset*(a-b)/math.dist(seat,bend) for a,b in zip(seat,bend)]
    top_angle = math.degrees(math.atan2(joint[2]-start[2], joint[0]-start[0]))
    rf = spec['front_bsd']/2+spec['front_tire_height']
    rr = spec['rear_bsd']/2+spec['rear_tire_height']
    dx,dz = axle[0]-rear[0],axle[2]-rear[2]
    pitch = math.asin((rf-rr)/math.hypot(dx,dz))-math.atan2(dz,dx)
    height = rr-(rear[0]*math.sin(pitch)+rear[2]*math.cos(pitch))
    return {'head_top':ht, 'head_bottom':hb, 'seat_top':seat, 'rear_axle':rear,
            'front_axle':axle, 'ett':ett, 'top_angle':top_angle,
            'rear_horizontal':-rear[0], 'bb_height':height}


@pytest.mark.parametrize('case', ['road', 'gravel', 'rigid_mtb', 'bent_seat'])
def test_frame_witnesses(case):
    document = fixture(case); spec = document['geometry']; expected = analytic(spec)
    result = run('frame.solve', {'document':document})
    for point in ('head_top', 'head_bottom', 'seat_top', 'rear_axle', 'front_axle'):
        assert result['points'][point] == pytest.approx(expected[point], abs=MM, rel=0)
    assert result['wheelbase_frame_coordinates'] == pytest.approx(expected['front_axle'][0]-expected['rear_axle'][0], abs=MM, rel=0)
    assert math.dist(result['points']['head_top'],result['points']['head_bottom']) == pytest.approx(spec['head_length'], abs=MM, rel=0)
    # The chord convention is retained even for a curved seat tube.
    top = result['points']['seat_top']; bend = result['points']['seat_bend']
    tangent = math.degrees(math.atan2(top[2]-bend[2], -(top[0]-bend[0])))
    assert math.isfinite(tangent)
    if case == 'bent_seat': assert abs(tangent-spec['seat_angle']) > .1


def test_annotation_transaction_preserves_document_and_removes_empty_list():
    rows = [{'id':'a','kind':'horizontal','label':'','offset_mm':55,
             'anchors':[{'kind':'datum','datum':'bb'},{'kind':'datum','datum':'head_top'}]}]
    for name in ('road','assembly_flat'):
        original = run('document.normalize', {'document':fixture(name)})['document']
        document = run('project.annotations', {'document':original,'annotations':rows})['document']
        target = document.get('frame', document)
        baseline = original.get('frame', original)
        assert target['drawing_annotations'] == rows
        assert target['geometry'] == baseline['geometry']
        assert target['constraints'] == baseline['constraints']
        assert run('document.normalize', {'document':document})['document'] == document
        assert run('project.annotations', {'document':document,'annotations':[]})['document'] == original


def test_new_and_legacy_normalize_roundtrip():
    for preset in ('road', 'gravel', 'rigid_mtb'):
        result = run('project.new', {'preset':preset, 'name':'Contract fixture'})
        assert result['document']['geometry']['name'] == 'Contract fixture'
        assert result['document']['evidence']['reach']['basis'] == 'assumed'
    legacy = fixture('legacy_road')
    normalized = run('document.normalize', {'document':legacy})
    assert normalized['migrated'] is True
    assert normalized['document']['geometry'] == {**legacy, 'seat_joint_inset':40}
    assert normalized['document']['origin_format'] == 'legacy_v0.1'
    reopened = run('document.normalize', {'document':normalized['document']})
    assert reopened['migrated'] is False
    assert reopened['document'] == normalized['document']


@pytest.mark.parametrize('mode', ['reach_stack', 'effective_top_tube_stack', 'effective_top_tube_angle', 'front_center_head_length'])
def test_geometry_modes_resolve_to_independent_target(mode):
    doc = fixture('bent_seat'); target = copy.deepcopy(doc['geometry'])
    target['reach'] += 4
    if mode != 'front_center_head_length': target['stack'] += 4
    expected = analytic(target)
    values = {'reach_stack': {'reach':target['reach'], 'stack':target['stack']},
              'effective_top_tube_stack': {'effective_top_tube':expected['ett'], 'stack':target['stack']},
              'effective_top_tube_angle': {'effective_top_tube':expected['ett'], 'top_tube_angle':expected['top_angle']},
              'front_center_head_length': {'front_center':expected['front_axle'][0], 'head_length':target['head_length']}}[mode]
    original = copy.deepcopy(doc)
    result = run('project.geometry', {'document':doc, 'mode':mode, 'values':values})['document']
    assert doc == original
    assert result['geometry']['reach'] == pytest.approx(target['reach'], abs=MM, rel=0)
    assert result['geometry']['stack'] == pytest.approx(target['stack'], abs=MM, rel=0)
    assert result['constraints']['mode'] == mode
    assert result['evidence']['reach']['basis'] == 'declared'
    assert result['evidence']['seat_angle'] == doc['evidence']['seat_angle']
    assert result['evidence']['seat_angle']['basis'] == 'assumed'


def test_seat_joint_inset_preserves_fit_and_drives_top_tube_angle():
    doc = fixture('bent_seat')
    target = dict(doc['geometry'], reach=doc['geometry']['reach'] + 3,
                  stack=doc['geometry']['stack'] + 5)
    cap = analytic(target)['seat_top']
    bend_z = target['seat_bend_height']
    bend_x = target['seat_bend_offset'] - bend_z / math.tan(math.radians(target['seat_angle']))
    dx, dz = cap[0] - bend_x, cap[2] - bend_z
    length = math.hypot(dx, dz)
    joint = [cap[0] - 25 * dx / length, 0, cap[2] - 25 * dz / length]
    ha = math.radians(target['head_angle'])
    x = target['reach'] + target['top_joint_inset'] * math.cos(ha)
    z = target['stack'] - target['top_joint_inset'] * math.sin(ha)
    controls = {'effective_top_tube':analytic(target)['ett'],
                'top_tube_angle':math.degrees(math.atan2(z - joint[2], x - joint[0]))}
    edited = run('project.geometry', {'document':doc, 'changes':{'seat_joint_inset':25},
                 'mode':'effective_top_tube_angle', 'values':controls})['document']
    assert edited['geometry']['reach'] == pytest.approx(target['reach'], abs=MM)
    assert edited['geometry']['stack'] == pytest.approx(target['stack'], abs=MM)
    result = run('frame.solve', {'document':edited})
    assert result['points']['seat_top'] == pytest.approx(cap, abs=MM)
    assert result['tubes']['top_tube']['start'] == pytest.approx(joint, abs=MM)
    assert result['tubes']['top_tube']['end'] == pytest.approx([x,0,z], abs=MM)


def test_seat_joint_inset_stays_on_the_custom_terminal_segment():
    doc = fixture('road')
    doc['geometry'].update(seat_joint_inset=15, tube_overrides={'seat_tube':{
        'source':'Upper tangent witness', 'stock_length_mm':560,
        'bends':[{'fraction':.90,'offset_mm':10,'radius_mm':100}],
        'stations':[{'s_mm':s,'kind':'round','width_mm':32,'height_mm':32,'wall_mm':.8}
                    for s in (0,560)],
    }})
    solved = run('frame.solve', {'document':doc})
    path = solved['tubing']['seat_tube']['path']['segments']
    terminal = path[-1]
    assert terminal['kind'] == 'line'
    cap = terminal['end_mm']
    start = terminal['start_mm']
    fraction = 15 / math.dist(start, cap)
    assert solved['tubes']['top_tube']['start'] == pytest.approx(
        [end + (begin - end)*fraction for begin,end in zip(start,cap,strict=True)], abs=MM)
    rejected = execute(request('project.geometry', {'document':doc,'changes':{'seat_joint_inset':80}}))
    assert rejected['ok'] is False
    assert 'upper straight section' in rejected['errors'][0]['message']


@pytest.mark.parametrize(('rear','bb'), [('chainstay','bb_drop'), ('chainstay','bb_height'),
                                       ('rear_horizontal','bb_drop'), ('rear_horizontal','bb_height')])
def test_rear_and_bb_modes(rear, bb):
    doc = fixture('bent_seat'); target = copy.deepcopy(doc['geometry'])
    target['bb_drop'] += 4
    if rear == 'rear_horizontal':
        old_x = analytic(doc['geometry'])['rear_horizontal']
        target['chainstay'] = math.hypot(old_x, target['bb_drop'])
    else:
        target['chainstay'] += 3
    witness = analytic(target)
    values = {'reach':target['reach'], 'stack':target['stack'],
              rear: target['chainstay'] if rear == 'chainstay' else witness['rear_horizontal'],
              bb: target['bb_drop'] if bb == 'bb_drop' else witness['bb_height']}
    result = run('project.geometry', {'document':doc,'mode':'reach_stack','values':values})['document']
    assert result['geometry']['chainstay'] == pytest.approx(target['chainstay'],abs=MM, rel=0)
    assert result['geometry']['bb_drop'] == pytest.approx(target['bb_drop'],abs=MM, rel=0)
    assert result['constraints']['rear_mode'] == rear
    assert result['constraints']['bb_mode'] == bb


def test_direct_indirect_lock_failure_is_atomic():
    doc = fixture('gravel'); doc['constraints']['locked_fields'] = ['reach']
    before = copy.deepcopy(doc); expected = analytic(doc['geometry'])
    for payload in ({'changes':{'reach':doc['geometry']['reach']+4}, 'constraints':{'locked_fields':[]}},
                    {'mode':'effective_top_tube_stack','values':{'effective_top_tube':expected['ett'], 'stack':doc['geometry']['stack']+4}}):
        response = execute(request('project.geometry', {'document':doc, **payload}))
        assert not response['ok'] and response['errors']
        assert 'result' not in response
        assert doc == before


def test_tube_volume_from_piecewise_linear_wall_profile():
    result = run('frame.solve', {'document':fixture('road')})
    for tube in result['tubes'].values():
        radius = tube['stock']['od']/2
        profile = tube['profile']
        inner = sum(math.pi * (b[0]-a[0]) * ((radius-a[1])**2 +
                    (radius-a[1])*(radius-b[1]) + (radius-b[1])**2) / 3
                    for a,b in zip(profile, profile[1:]))
        volume = math.pi * radius**2 * tube['length'] - inner
        assert tube['volume_mm3'] == pytest.approx(volume, abs=1e-3, rel=0)


def test_bent_seat_interface_tangent_independent_of_chord():
    doc = fixture('bent_seat'); spec = doc['geometry']; g = analytic(spec)
    bend_x = -spec['seat_bend_height']/math.tan(math.radians(spec['seat_angle'])) + spec['seat_bend_offset']
    tangent = math.degrees(math.atan2(g['seat_top'][2]-spec['seat_bend_height'], -(g['seat_top'][0]-bend_x)))
    result = run('frame.interfaces', {'document':doc})
    assert result['upper_seat_tangent_angle_deg'] == pytest.approx(tangent, abs=DEG, rel=0)
    assert abs(tangent-spec['seat_angle']) > .1


@pytest.mark.parametrize('kind', ['flat', 'drop'])
def test_assembly_wheels_and_handlebar_witnesses(kind):
    doc = fixture('assembly_'+kind); front = doc['front_end']
    result = run('assembly.solve', {'document':doc})
    for side in ('front','rear'):
        wheel = doc['wheels'][side]
        assert max(r for _,r in result['wheels'][side]['profiles']['tire']) == pytest.approx(wheel['tire_bsd_mm']/2+wheel['tire_height_mm'], abs=MM, rel=0)
        assert result['wheels'][side]['center_mm'] == pytest.approx(result['geometry']['points'][side+'_axle'], abs=MM, rel=0)
    datums = result['front_end']['datums']; center = datums['handlebar_center']
    assert doc['front_end']['handlebar_kind'] == kind
    if kind == 'flat':
        left, right = datums['handlebar_left'], datums['handlebar_right']
        assert left[1]-right[1] == pytest.approx(front['handlebar_width_mm'], abs=MM, rel=0)
        assert left[0]-center[0] == pytest.approx(-front['handlebar_width_mm']/2*math.tan(math.radians(front['handlebar_sweep_deg'])), abs=MM, rel=0)
    else:
        l,r = datums['handlebar_left_shoulder'],datums['handlebar_right_shoulder']
        nose = datums['handlebar_left_nose']; bottom = datums['handlebar_left_drop']
        assert l[1]-r[1] == pytest.approx(front['drop_width_mm'],abs=MM, rel=0)
        assert nose[0]-center[0] == pytest.approx(front['drop_reach_mm'],abs=MM, rel=0)
        assert center[2]-bottom[2] == pytest.approx(front['drop_depth_mm'],abs=MM, rel=0)
        assert bottom[1]-l[1] == pytest.approx(front['drop_depth_mm']*math.tan(math.radians(front['drop_flare_deg'])),abs=MM, rel=0)
    rebuilt = run('assembly.front_end', {'document':doc})['document']
    assert rebuilt['frame']['geometry'] == {**doc['frame']['geometry'], 'seat_joint_inset':40}
    assert rebuilt['wheels'] == doc['wheels']
    assert rebuilt['front_end'] == {**doc['front_end'], 'fork_axle_diameter_mm':None}
    assert run('assembly.front_end', {'document':rebuilt})['document'] == rebuilt


def test_real_vertical_csv_import_reference_values():
    csv_text = (FIXTURES / 'vertical_geometry.csv').read_text()
    preset = fixture('vertical_geometry_preset')
    result = run('import.csv', {'csv_text':csv_text, 'preset':preset, 'rows':[0]})
    doc = result['results'][0]['document']; g = doc['geometry']
    assert [g[k] for k in ('reach','stack','head_angle','seat_angle','chainstay','bb_drop')] == [392,566,73,74,405,70]
    assert doc['evidence']['seat_angle']['basis'] == 'imported'
    assert 'Angolo da M.C. a sopra il tubo piantone' in doc['evidence']['seat_angle']['reference']
    assert any('duplicate' in w for w in result['warnings'])
    solved = run('frame.solve', {'document':doc})
    assert solved['wheelbase_frame_coordinates'] == pytest.approx(990, abs=1, rel=0)


@pytest.mark.parametrize(('patch', 'code'), [
    ({'contract_version':2}, 'unsupported_version'),
    ({'operation':'not.an.operation'}, 'unknown_operation'),
    ({'contract_version':True}, 'unsupported_version'),
    ({'contract_version':1.0}, 'unsupported_version'),
])
def test_contract_errors_are_structured_and_nonmutating(patch, code):
    req = request('frame.solve', {'document':fixture('road')}, request_id='error-case')
    req.update(patch); before = copy.deepcopy(req)
    result = execute(req)
    assert not result['ok'] and 'result' not in result
    assert result['errors'][0]['code'] == code
    assert isinstance(result['errors'][0]['path'], str)
    assert result['request_id'] == 'error-case'
    assert req == before


def test_nonfinite_and_clamp_mismatch_are_errors():
    doc = fixture('road')
    req = request('project.geometry', {'document':doc, 'mode':'reach_stack', 'values':{'reach':float('nan'), 'stack':555}})
    result = execute(req)
    assert not result['ok'] and result['errors'] and 'result' not in result
    json.dumps(result, allow_nan=False)
    assembly = fixture('assembly_flat')
    assembly['front_end']['stem_bar_clamp_diameter_mm'] = 25.4
    original = copy.deepcopy(assembly)
    result = execute(request('assembly.solve', {'document':assembly}))
    assert not result['ok'] and result['errors'] and 'result' not in result
    assert assembly == original


def test_assembly_edits_roundtrip_preserve_geometry_wheels_and_constraints():
    doc = fixture('assembly_flat')
    original = copy.deepcopy(doc)
    result = run('project.geometry', {'document':doc,
        'wheel_changes':{'rear':{'tire_height_mm':47}},
        'front_end_changes':{'handlebar_kind':'drop','drop_width_mm':440},
        'constraints':{'locked_fields':['reach']}})['document']
    assert doc == original
    assert result['frame']['geometry'] == {**original['frame']['geometry'], 'seat_joint_inset':40}
    assert result['frame']['constraints']['locked_fields'] == ['reach']
    assert result['wheels']['rear']['tire_height_mm'] == 47
    assert result['wheels']['rear']['tire_basis'] == 'assumed'
    assert result['front_end']['handlebar_kind'] == 'drop'
    assert result['front_end']['drop_width_mm'] == 440
    reopened = json.loads(json.dumps(result, allow_nan=False))
    assert run('assembly.front_end', {'document':reopened})['document'] == result
    resolved = run('assembly.solve', {'document':reopened})
    assert max(r for _,r in resolved['wheels']['rear']['profiles']['tire']) == pytest.approx(
        result['wheels']['rear']['tire_bsd_mm']/2+47, abs=MM, rel=0)
    assert resolved['front_end']['datums']['handlebar_left_shoulder'][1] - resolved['front_end']['datums']['handlebar_right_shoulder'][1] == pytest.approx(440, abs=MM, rel=0)


def test_explicit_error_codes_paths_and_metadata():
    response = execute(request('project.new', {'preset':'road', 'unexpected': 1}))
    assert response['errors'][0]['code'] == 'validation_error'
    assert response['errors'][0]['path'] == '/payload/unexpected'
    malformed = execute({'operation':'frame.solve', 'payload':{}})
    assert malformed['errors'][0]['code'] == 'invalid_request'
    assert malformed['errors'][0]['path'] == '/contract_version'
    response = execute(request('frame.solve', {'document':fixture('road')}))
    assert response['engine']['id'] == 'python-reference'
    assert set(response['generator_versions']) == {'geometry', 'front_end', 'wheels', 'tubes', 'seating', 'drivetrain', 'brakes', 'mass_properties', 'component_library'}
    assert len(response['host_adapter']['catalog_sha256']) == 64
    assert response['host_adapter']['catalog_source']


def test_assembly_front_end_promotes_frame_without_losing_geometry():
    frame = fixture('road'); before = copy.deepcopy(frame)
    result = run('assembly.front_end', {'document':frame, 'changes':{'handlebar_kind':'drop','drop_width_mm':420}})['document']
    assert frame == before
    assert result['frame'] == run('document.normalize', {'document':frame})['document']
    assert result['front_end']['handlebar_kind'] == 'drop'
    assert result['front_end']['drop_width_mm'] == 420
    assert result['wheels']['rear']['tire_basis'] == 'assumed'
    resolved = run('assembly.solve', {'document':result})
    assert resolved['geometry']['points']['head_top'] == pytest.approx(analytic(frame['geometry'])['head_top'], abs=MM, rel=0)


def test_project_presets_are_explicit_and_discoverable():
    presets = run('project.presets', {})['presets']
    assert {p['id'] for p in presets if 'archetype' not in p} == {'blank','road','gravel','rigid_mtb','minivelo_406','minivelo_451'}
    assert all(p['label'] and p['description'] for p in presets)
    for entry in presets:
        source_id = entry['id'] if 'archetype' in entry else 'user-project'
        assert run('project.new', {'preset':entry['id']})['document']['geometry']['source_id'] == source_id


def test_document_compare_tracks_geometry_evidence_and_constraints_separately():
    before = fixture('road'); after = copy.deepcopy(before)
    after['geometry']['reach'] += 3
    after['evidence']['reach'] = {'basis':'measured','reference':'test caliper','note':'Contract witness'}
    after['constraints']['locked_fields'] = ['reach']
    result = run('document.compare', {'before':before,'after':after})
    assert result['geometry_changes'] == [{'field':'reach','before':before['geometry']['reach'],'after':after['geometry']['reach']}]
    assert [item['field'] for item in result['evidence_changes']] == ['reach']
    assert [item['field'] for item in result['constraints_changes']] == ['locked_fields']
    assert result['requires_geometry_rebuild'] is True
    evidence_only = copy.deepcopy(before); evidence_only['evidence']['reach'] = after['evidence']['reach']
    assert run('document.compare', {'before':before,'after':evidence_only})['requires_geometry_rebuild'] is False


@pytest.mark.parametrize(('facing','normal'), [('same', 1), ('opposed', -1)])
def test_component_placement_maps_origins_axes_and_distances(facing, normal):
    source = {'name':'source','origin_mm':[10,20,30],'basis':'proxy','x_axis':[0,1,0],'z_axis':[1,0,0]}
    target = {'name':'target','origin_mm':[-4,8,11],'basis':'proxy','x_axis':[1,0,0],'z_axis':[0,1,0]}
    result = run('component.place', {'request':{'source':source, 'target':target, 'facing':facing,'roll_deg':90,'offset_mm':7}})
    rotation = result['transform']['rotation']; translation = result['transform']['translation_mm']
    def rotate(v): return [sum(a*b for a,b in zip(row,v)) for row in rotation]
    origin = [x+y for x,y in zip(rotate(source['origin_mm']),translation)]
    assert origin == pytest.approx([-4,15,11], abs=MM, rel=0)
    assert rotate(source['z_axis']) == pytest.approx([0,normal,0], abs=1e-9, rel=0)
    assert rotate(source['x_axis']) == pytest.approx([0,0,-1], abs=1e-9, rel=0)
    for i in range(3):
        for j in range(3):
            assert sum(rotation[i][k]*rotation[j][k] for k in range(3)) == pytest.approx(float(i==j), abs=1e-9, rel=0)
    det = (rotation[0][0]*(rotation[1][1]*rotation[2][2]-rotation[1][2]*rotation[2][1])
           -rotation[0][1]*(rotation[1][0]*rotation[2][2]-rotation[1][2]*rotation[2][0])
           +rotation[0][2]*(rotation[1][0]*rotation[2][1]-rotation[1][1]*rotation[2][0]))
    assert det == pytest.approx(1, abs=1e-9, rel=0)
    assert result['compatibility'] == 'not_evaluated'
    bad = copy.deepcopy(source); bad['x_axis'] = [0,0,0]
    failure = execute(request('component.place', {'request':{'source':bad,'target':target}}))
    assert not failure['ok'] and failure['errors'] and 'result' not in failure


def test_tube_cut_conserves_stock_and_reverse_station():
    # Full volume is a constant outer cylinder less independently integrated
    # truncated-cone inner segments; split cuts must sum to the full stock.
    code = 'ZONL12670'
    stock = run('tube.cut', {'code':code,'length':200})['tube']
    length = stock['length']; split = 200
    full = run('tube.cut', {'code':code,'length':length})
    left = run('tube.cut', {'code':code,'length':split})
    right = run('tube.cut', {'code':code,'length':length-split,'trim_start':split})
    reverse = run('tube.cut', {'code':code,'length':split,'trim_start':length-split,'reverse':True})
    assert left['volume_mm3']+right['volume_mm3'] == pytest.approx(full['volume_mm3'],abs=1e-3,rel=0)
    assert reverse['volume_mm3'] == pytest.approx(left['volume_mm3'],abs=1e-3,rel=0)
    assert reverse['profile_mm'][0][1] == pytest.approx(left['profile_mm'][-1][1],abs=1e-9,rel=0)
    assert reverse['profile_mm'][-1][1] == pytest.approx(left['profile_mm'][0][1],abs=1e-9,rel=0)
    profile = full['profile_mm']; radius=stock['od']/2
    inner = sum(math.pi*(b[0]-a[0])*((radius-a[1])**2+(radius-a[1])*(radius-b[1])+(radius-b[1])**2)/3
                for a,b in zip(profile,profile[1:]))
    assert full['volume_mm3'] == pytest.approx(math.pi*radius**2*length-inner,abs=1e-3,rel=0)
    failure = execute(request('tube.cut', {'code':code,'length':length+1}))
    assert not failure['ok'] and failure['errors'] and 'result' not in failure


@pytest.mark.parametrize('inset', [None, 0, 32])
def test_seat_extension_migrates_and_follows_the_material_tangent(inset):
    from bikecraft import native_runtime
    doc = fixture('bent_seat')
    if inset is not None:
        doc['geometry']['seat_joint_inset'] = inset
    expected = 40 if inset is None else inset
    for engine in (run, native_runtime.run):
        saved = engine('document.normalize', {'document':doc})['document']
        assert saved['geometry']['seat_joint_inset'] == expected
        edited = engine('project.geometry', {'document':saved, 'changes':{'seat_joint_inset': expected}})['document']
        geo = engine('frame.solve', {'document':edited})
        cap = geo['seat_curve']['samples'][-1]
        joint = geo['tubes']['top_tube']['start']
        assert math.dist(cap, joint) == pytest.approx(expected)
        for stay in geo['study_proxies']['seatstays'].values():
            assert stay['start'][::2] == pytest.approx(joint[::2])
        assert geo['seat_clamp']['insufficient'] == (geo['seat_clamp']['clearance_mm'] < 15)
        if expected in (0,40):
            assert geo['seat_clamp']['insufficient'] == (expected == 0)


def test_declared_stays_respect_a_new_collar_allowance_and_archived_zero():
    from bikecraft import native_runtime
    frame = fixture('bridge_miters')
    for engine in (run, native_runtime.run):
        baseline = copy.deepcopy(frame)
        baseline['geometry'].pop('seat_joint_inset', None)
        baseline['evidence'].pop('seat_joint_inset', None)
        for key in ('seat_left', 'seat_drive'):
            baseline['geometry']['rear_triangle']['stays'][key]['start_offset_mm'] = [0, 0, -3]
        normalized = engine('document.normalize', {'document':baseline})['document']
        for inset in (40, 52):
            normalized = engine('project.geometry', {'document':normalized, 'changes':{'seat_joint_inset':inset}})['document']
            geo = engine('frame.solve', {'document':normalized})
            cap, axis = geo['points']['seat_top'], geo['seat_fit_datum']['axis']
            for key in ('seat_left', 'seat_drive'):
                start = geo['rear_triangle']['stays'][key]['start_mm']
                assert sum((a-b)*d for a,b,d in zip(cap,start,axis)) == pytest.approx(inset)
        baseline['evidence']['seat_joint_inset'] = {'basis':'declared','note':'Updated by geometry transaction.'}
        assert engine('document.normalize', {'document':baseline})['document']['geometry']['seat_joint_inset'] == 0
