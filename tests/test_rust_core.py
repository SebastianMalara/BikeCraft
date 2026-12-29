"""Run the independent CORE-01 witnesses against the native engine too.

Opt in with BIKECRAFT_RUST_INTEGRATION=1 after `cargo build --release`.
The native host stays alive across requests; an invalid request must not kill it.
CSV parsing runs in the native host, with the Python host as its parity reference.
"""
import copy
import json
import os
from pathlib import Path
import subprocess

import pytest
import test_core_contract as witnesses
from test_core_contract import *  # noqa: F403 — same independent witnesses, new engine
from bikecraft.native_runtime import binary_path
from bikecraft.reference_engine import execute as python_execute
from bikecraft.specifications import load_document

ROOT = Path(__file__).resolve().parents[1]


@pytest.fixture(scope='module')
def native():
    if os.environ.get('BIKECRAFT_RUST_INTEGRATION') != '1':
        pytest.skip('Set BIKECRAFT_RUST_INTEGRATION=1 after building the Rust host')
    binary = binary_path()
    assert binary.is_file(), 'cargo build --release --locked is required'
    process = subprocess.Popen([str(binary), '--catalog', str(ROOT/'src/bikecraft/data/catalog.json')],
                               text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    def call(request):
        process.stdin.write(json.dumps(request)+'\n')
        process.stdin.flush()
        line = process.stdout.readline()
        assert line, f'Rust host exited: {process.poll()}'
        return json.loads(line)
    yield call
    process.stdin.close()
    process.wait(timeout=10)
    stderr = process.stderr.read()
    process.stdout.close(); process.stderr.close()
    assert process.returncode == 0, stderr


@pytest.fixture(autouse=True)
def native_witness_engine(monkeypatch, native):
    monkeypatch.setattr(witnesses, 'execute', native)


def test_real_vertical_csv_import_reference_values(native):
    # The host import retains the reference conversion and evidence, and
    # returns a native document that the solver can use directly.
    csv_text = (witnesses.FIXTURES/'vertical_geometry.csv').read_text()
    payload = {'csv_text':csv_text, 'preset':witnesses.fixture('vertical_geometry_preset'), 'rows':[0]}
    request = witnesses.request('import.csv', payload)
    host_result = python_execute(request)
    assert host_result['ok']
    native_result = native(request)
    assert native_result['ok'], native_result
    assert_parity(native_result['result'], host_result['result'])
    document = native_result['result']['results'][0]['document']
    assert document['evidence']['seat_angle']['basis'] == 'imported'
    solved = native(witnesses.request('frame.solve', {'document':document}))
    assert solved['ok'], solved
    assert solved['result']['wheelbase_frame_coordinates'] == pytest.approx(990, abs=1, rel=0)


def test_explicit_error_codes_paths_and_metadata(native):
    import hashlib
    response = native(witnesses.request('project.new', {'preset':'road','unexpected':1}))
    assert response['errors'][0]['code'] == 'validation_error'
    assert response['errors'][0]['path'] == '/payload/unexpected'
    malformed = native({'operation':'frame.solve','payload':{}})
    assert malformed['errors'][0]['code'] == 'invalid_request'
    assert malformed['errors'][0]['path'] == '/contract_version'
    response = native(witnesses.request('frame.solve',{'document':witnesses.fixture('road')}))
    assert response['engine']['id'] == 'rust-native'
    assert set(response['generator_versions']) == {'geometry','front_end','wheels','tubes','seating','drivetrain','brakes','accessories','fenders','pump','rack','cables','cargo','mass_properties','component_library'}
    catalog = ROOT/'src/bikecraft/data/catalog.json'
    assert response['host_adapter']['catalog_sha256'] == hashlib.sha256(catalog.read_bytes()).hexdigest()
    assert response['host_adapter']['catalog_source']


ANGLE_FIELDS = {'head_angle','seat_angle','top_tube_angle','ground_pitch_deg',
                'declared_seat_chord_angle_deg','upper_seat_tangent_angle_deg'}


def assert_parity(actual, expected, path=()):
    """Absolute tolerances by physical quantity, never a broad relative epsilon."""
    if isinstance(expected, dict):
        assert isinstance(actual, dict) and actual.keys() == expected.keys(), path
        for key, value in expected.items(): assert_parity(actual[key], value, (*path,key))
    elif isinstance(expected, list):
        assert isinstance(actual,list) and len(actual) == len(expected), path
        for index, value in enumerate(expected): assert_parity(actual[index],value,(*path,index))
    elif type(expected) in (float,int):
        assert type(actual) in (float,int), path
        key = next((str(k) for k in reversed(path) if isinstance(k,str)), '')
        tolerance = 1e-3 if 'volume' in key else 1e-8 if key in ANGLE_FIELDS or key.endswith('_deg') else 1e-9 if any(k in path for k in ('rotation','x_axis','z_axis','steering_axis')) else 1e-6
        assert actual == pytest.approx(expected,abs=tolerance,rel=0), path
    else:
        assert actual == expected, path


def equivalent(native, operation, payload):
    request = witnesses.request(operation,payload,request_id='parity')
    before = copy.deepcopy(request)
    python = python_execute(request)
    rust = native(request)
    assert request == before
    assert rust['ok'] == python['ok'], (operation, rust,python)
    assert rust['request_id'] == python['request_id']
    assert rust['contract_version'] == 1 and rust['engine']['id'] == 'rust-native'
    if python['ok']:
        assert rust['errors'] == []
        assert_parity(rust['result'],python['result'])
    else:
        assert 'result' not in rust
        assert rust['errors'][0]['code'] == python['errors'][0]['code'], (rust,python)
        assert rust['errors'][0]['path'] == python['errors'][0]['path'], (rust,python)
    return rust


@pytest.mark.parametrize('name',['road','gravel','rigid_mtb','bent_seat','legacy_road','assembly_flat','assembly_drop'])
def test_complete_resolved_model_matches_python(native,name):
    document = witnesses.fixture(name)
    if name.startswith('assembly'):
        equivalent(native,'assembly.solve',{'document':document})
        equivalent(native,'assembly.front_end',{'document':document})
    else:
        equivalent(native,'document.normalize',{'document':document})
        equivalent(native,'frame.solve',{'document':document})
        equivalent(native,'frame.interfaces',{'document':document})


@pytest.mark.parametrize('preset',['blank','road','gravel','rigid_mtb','minivelo_406','minivelo_451'])
def test_new_project_parity(native,preset):
    equivalent(native,'project.new',{'preset':preset})
    equivalent(native,'project.new',{'preset':preset,'name':'  Custom project  '})


def test_member_material_comparison_parity(native):
    bare = load_document({}).model_dump(mode='json')
    chosen = copy.deepcopy(bare)
    chosen['geometry']['member_materials'] = {'head_tube': 'carbon', 'chain_left': 'steel'}
    for before, after in ((bare, chosen), (chosen, bare), (chosen, chosen), (bare, bare)):
        equivalent(native, 'document.compare', {'before': before, 'after': after})
    changes = native(witnesses.request('document.compare', {'before': bare, 'after': chosen},
                                       request_id='materials'))['result']['material_changes']
    assert changes == [{'field': 'member_materials', 'before': {},
                        'after': chosen['geometry']['member_materials']}]


def test_document_comparison_and_partial_legacy_parity(native):
    equivalent(native,'project.presets',{})
    equivalent(native,'document.normalize',{'document':{'reach':390}})
    a = witnesses.fixture('gravel'); b = copy.deepcopy(a)
    b['geometry']['reach'] += 3
    b['geometry']['stack'] += 2
    b['constraints']['locked_fields'] = ['reach']
    b['evidence']['reach'] = {'basis':'measured','reference':'fixture measurement','note':''}
    equivalent(native,'document.compare',{'before':a,'after':b})


@pytest.mark.parametrize('facing',['same','opposed'])
@pytest.mark.parametrize('roll',[-180,0,47,180])
def test_complete_rigid_transform_parity(native,facing,roll):
    source = {'name':'source','origin_mm':[3,7,11],'x_axis':[0,1,0],'z_axis':[1,0,0],'basis':'proxy'}
    target = {'name':'target','origin_mm':[70,-5,32],'x_axis':[1,0,0],'z_axis':[0,1,0],'basis':'derived'}
    equivalent(native,'component.place',{'request':{'source':source,'target':target,'facing':facing,'roll_deg':roll,'offset_mm':23}})


@pytest.mark.parametrize('reverse',[False,True])
@pytest.mark.parametrize('code', ['ZONL12670', 'BX2110L', 'MTO349T103',
                                  'nominal/28.6x0.9x650', 'nominal/28.6x0.9/0.6/0.9x650'])
def test_full_tube_cut_parity(native,reverse,code):
    equivalent(native,'tube.cut',{'code':code,'length':500,'trim_start':23,'reverse':reverse})
    too_short = equivalent(native,'tube.cut',{'code':code,'length':600,'trim_start':100,'reverse':reverse})
    assert not too_short['ok']


@pytest.mark.parametrize(('operation','payload'),[
    ('frame.solve',{}),
    ('frame.solve',{'document':None}),
    ('project.new',{'preset':'unknown'}),
    ('project.new',{'name':''}),
    ('tube.cut',{'code':'unknown','length':100}),
    ('tube.cut',{'code':'ZONL12670','length':-1}),
    ('tube.cut',{'code':'ZONL12670','length':1000}),
    ('tube.cut',{'code':'ZONL12670','length':True}),
    ('project.geometry',{'document':{},'changes':[]}),
    ('project.geometry',{'document':{},'wheel_changes':None}),
    ('frame.solve',{'document':{'reach':100}}),
    ('frame.solve',{'document':{'head_id':55,'head_od':52}}),
    ('frame.solve',{'document':{'chainstay':210,'bb_drop':150,'top_joint_inset':90,'down_joint_inset':90}}),
])
def test_error_class_and_location_parity(native,operation,payload):
    equivalent(native,operation,payload)
    # A valid request after every failure must still succeed in the same host.
    assert native(witnesses.request('project.presets',{}))['ok']


def test_native_capabilities_cover_domain_matrix_and_benchmark(tmp_path, native):
    import sys
    binary = binary_path()
    capabilities = json.loads(subprocess.check_output([str(binary),'--capabilities'],text=True))
    matrix = json.loads((ROOT/'docs/specs/core-operations-v1.json').read_text())
    domain = {row['id'] for row in matrix['operations'] if row['boundary'] != 'host-compatibility'}
    # The MCP migration added these domain operations after the original witness matrix.
    domain.update({
        'frame.to_graph', 'study.document.create', 'study.document.load',
        'study.document.solve', 'study.document.apply_preset',
    })
    # The optional native STEP exporter can validate a request without a document.
    # Check its dispatch independently of the advertised list.
    step = native(witnesses.request('project.cad_step', {}))['errors'][0]
    if step['code'] == 'validation_error':
        assert step['path'] == '/payload/document'
        domain.add('project.cad_step')
    else:
        assert step['code'] == 'unknown_operation'
    assert set(capabilities['operations']) == domain
    assert set(capabilities['host_operations']) == {'import.csv', 'import.bcad'}
    output = tmp_path/'baseline.json'
    subprocess.run([sys.executable,str(ROOT/'scripts/benchmark_rust.py'),'--iterations','2','--output',str(output)],
                   cwd=ROOT,env={**os.environ,'PYTHONPATH':str(ROOT/'src')},capture_output=True,check=True)
    report = json.loads(output.read_text())
    assert len(report['fixtures']) == 6
    assert report['catalog_sha256'] == python_execute(witnesses.request('project.presets',{}))['host_adapter']['catalog_sha256']
    for fixture in report['fixtures']:
        for kind in ('python','rust'):
            assert len(fixture[kind]['samples_ms']) == 2
            assert fixture[kind]['p95_ms'] == max(fixture[kind]['samples_ms'])


def test_native_stream_recovers_after_invalid_utf8_and_json():
    valid = json.dumps(witnesses.request('project.presets',{},request_id='still-alive')).encode()
    completed = subprocess.run([str(binary_path()),'--catalog',str(ROOT/'src/bikecraft/data/catalog.json')],
                               input=b'\xff\n{not-json}\n'+valid+b'\n',capture_output=True,check=True)
    responses = [json.loads(line) for line in completed.stdout.splitlines()]
    assert len(responses) == 3
    for failure in responses[:2]:
        assert failure['ok'] is False and 'result' not in failure
        assert failure['errors'][0]['code'] == 'invalid_request'
    assert responses[2]['ok'] is True and responses[2]['request_id'] == 'still-alive'


def test_seating_native_reference_parity(native):
    original = witnesses.fixture('bent_seat')
    created = equivalent(native, 'assembly.seating', {'document':original})['result']['document']
    equivalent(native, 'assembly.solve', {'document':created})
    updated = equivalent(native, 'project.geometry', {'document':created, 'seating_changes':{
        'post_kind':'dropper','dropper_travel_mm':100,'dropper_compression_mm':35,
        'free_insertion_depth_mm':115,'saddle_tilt_deg':5,'saddle_fore_aft_mm':8}})['result']['document']
    equivalent(native, 'assembly.solve', {'document':updated})
    equivalent(native, 'project.geometry', {'document':updated, 'seating_changes':{'dropper_compression_mm':101}})


def test_seating_locked_transactions_invalid_values_and_frame_only_operations(native):
    document = equivalent(native, 'assembly.seating', {'document':witnesses.fixture('bent_seat')})['result']['document']
    document['frame']['constraints']['frame_locked'] = True
    equivalent(native, 'project.geometry', {'document':document, 'seating_changes':{'saddle_fore_aft_mm':15}})
    equivalent(native, 'project.geometry', {'document':document, 'changes':{'reach':document['frame']['geometry']['reach']+5},
                                            'seating_changes':{'saddle_fore_aft_mm':15}})
    for value in [True, False, 'nan', 'inf', '-inf', 'not-a-number']:
        equivalent(native, 'project.geometry', {'document':document, 'seating_changes':{'post_setback_mm':value}})
    equivalent(native, 'project.geometry', {'document':document, 'seating_changes':{'post_setback_mm':'20'}})
    for tilt in [-12, 12]:
        edit = equivalent(native, 'project.geometry', {'document':document, 'seating_changes':{
            'post_kind':'dropper', 'dropper_travel_mm':100, 'dropper_compression_mm':100,
            'saddle_tilt_deg':tilt, 'saddle_fore_aft_mm':30, 'insertion_mm':80}})['result']['document']
        equivalent(native, 'assembly.solve', {'document':edit})
    equivalent(native, 'document.normalize', {'document':document})
    equivalent(native, 'document.compare', {'before':document, 'after':document})


def test_ground_metrics_mixed_wheels_match_reference(native):
    from test_ground_metrics import mixed_assembly
    document=mixed_assembly().model_dump(mode='json')
    result=equivalent(native,'assembly.solve',{'document':document})['result']
    assert result['ground']['trail_mm'] > 0
    assert result['ground']['contacts_xz_mm']['front'][1] == pytest.approx(0,abs=1e-9)
    assert result['ground']['front_center_ground_mm']+result['ground']['rear_center_ground_mm'] == pytest.approx(result['ground']['wheelbase_mm'])


def test_fork_axle_fit_native_reference_parity(native):
    from test_ground_metrics import mixed_assembly
    document=mixed_assembly().model_dump(mode='json')
    assert equivalent(native,'assembly.solve',{'document':document})['result']['front_hub_fit']=='not_evaluated'
    promoted=equivalent(native,'assembly.front_end',{'document':document})['result']['document']
    del promoted['front_end']['fork_axle_diameter_mm']
    assert equivalent(native,'assembly.solve',{'document':promoted})['result']['front_hub_fit']=='matched_old_only'
    matched=equivalent(native,'project.geometry',{'document':promoted,'wheel_changes':{'front':{'axle_diameter_mm':12}},'front_end_changes':{'fork_axle_diameter_mm':12}})['result']['document']
    assert equivalent(native,'assembly.solve',{'document':matched})['result']['front_hub_fit']=='matched_old_and_axle'
    equivalent(native,'project.geometry',{'document':matched,'front_end_changes':{'fork_axle_diameter_mm':15}})


def test_drivetrain_native_reference_parity(native):
    frame=witnesses.fixture('road')
    doc=equivalent(native,'assembly.drivetrain',{'document':frame})['result']['document']
    equivalent(native,'assembly.solve',{'document':doc})
    edited=equivalent(native,'project.geometry',{'document':doc,'drivetrain_changes':{
        'chainrings':[{'teeth':40,'chainline_mm':45,'thickness_mm':3}],
        'cassette':[{'teeth':20,'chainline_mm':45,'thickness_mm':2}],
        'selected_chainring':0,'selected_cog':0,'crank_phase_deg':37}})['result']['document']
    equivalent(native,'assembly.solve',{'document':edited})
    for changes in ({'selected_cog':1},{'cadence_rpm':True},{'crank_phase_deg':'nan'},
                    {'chainrings':[{'teeth':40,'chainline_mm':45,'thickness_mm':3},
                                   {'teeth':24,'chainline_mm':46,'thickness_mm':3}]}):
        equivalent(native,'project.geometry',{'document':edited,'drivetrain_changes':changes})


def test_mass_properties_native_reference_parity(native):
    from test_mass_properties import direct
    frame=witnesses.fixture('road')
    doc=equivalent(native,'assembly.mass_properties',{'document':frame})['result']['document']
    equivalent(native,'assembly.solve',{'document':doc})
    values={'frame':direct(2000,[0,0,0]), 'front_wheel':direct(1000,[100,0,0]), 'rear_wheel':direct(1000,[100,0,0])}
    doc=equivalent(native,'project.geometry',{'document':doc,'mass_properties_changes':{'components':values}})['result']['document']
    equivalent(native,'assembly.solve',{'document':doc})
    # Browser JSON.stringify turns integral floats in persisted snapshots into
    # integers. This must not mark an unchanged modeled component as stale.
    def javascript_numbers(value):
        if isinstance(value,dict): return {k:javascript_numbers(v) for k,v in value.items()}
        if isinstance(value,list): return [javascript_numbers(v) for v in value]
        if isinstance(value,float) and value.is_integer(): return int(value)
        return value
    reopened=javascript_numbers(doc)
    roundtrip=equivalent(native,'assembly.solve',{'document':reopened})['result']['mass_properties']
    assert all(row['status']=='current' for row in roundtrip['inventory'])
    assert roundtrip['groups']['bike']['known_mass_g']==4000
    loads=[{'id':'rider','label':'Rider','category':'rider','record':{**direct(1000,[2000,0,0],basis='declared',uncertainty=None,center_uncertainty=None),'quantity':2}}]
    loaded=equivalent(native,'project.geometry',{'document':doc,'mass_properties_changes':{'loads':loads}})['result']['document']
    equivalent(native,'assembly.solve',{'document':loaded})
    changed=equivalent(native,'project.geometry',{'document':doc,'changes':{'reach':doc['frame']['geometry']['reach']+3}})['result']['document']
    equivalent(native,'assembly.solve',{'document':changed})
    rebind=equivalent(native,'project.geometry',{'document':changed,'mass_properties_changes':{'reconfirm_components':['frame']}})['result']['document']
    equivalent(native,'assembly.solve',{'document':rebind})
    bad={'basis':'calculated','source':'source','volume_mm3':1000,'volume_source':'drawing','volume_basis':'proxy','material':{'name':'steel','density_g_cm3':8,'source':'source'}}
    equivalent(native,'project.geometry',{'document':doc,'mass_properties_changes':{'components':{'frame':bad}}})
    qualified={**bad,'volume_basis':'qualified_physical','volume_uncertainty_mm3':100,
               'material':{'name':'steel','density_g_cm3':8,'density_uncertainty_g_cm3':.1,'source':'source'},
               'center_mm':[0,0,0],'center_basis':'assumed','center_source':'drawing','center_uncertainty_mm':[5,5,5]}
    calculated=equivalent(native,'project.geometry',{'document':doc,'mass_properties_changes':{'components':{'frame':qualified}}})['result']['document']
    equivalent(native,'assembly.solve',{'document':calculated})
    zero={key:direct(mass,[0,0,0],uncertainty=mass) for key,mass in [('frame',2000),('front_wheel',1000),('rear_wheel',1000)]}
    zeroed=equivalent(native,'project.geometry',{'document':doc,'mass_properties_changes':{'components':zero}})['result']['document']
    result=equivalent(native,'assembly.solve',{'document':zeroed})['result']['mass_properties']
    assert result['groups']['combined']['mass_interval_g'][0] == 0
    assert result['groups']['combined']['center_of_mass_interval_mm'] is None
    for changes in ({'components':{'unknown':direct(1000,[0,0,0])}},
                    {'components':{'frame':{'basis':'measured','source':'x','mass_g':True}}},
                    {'components':{'frame':{'basis':'measured','source':'x','mass_g':1e-320}}},
                    {'reconfirm_components':['fork']},
                    {'loads':[{'id':'rider','label':'x','category':'rider','record':{'basis':'declared','source':'x','quantity':True}}]}):
        equivalent(native,'project.geometry',{'document':doc,'mass_properties_changes':changes})


def test_zero_spacers_inventory_and_restore_native_reference_parity(native):
    from test_mass_properties import direct
    doc=equivalent(native,'assembly.front_end',{'document':witnesses.fixture('road')})['result']['document']
    original_stack=doc['front_end']['spacer_stack_mm']
    doc=equivalent(native,'project.geometry',{'document':doc,'mass_properties_changes':
        {'components':{'spacers':direct(15,[0,0,500])}}})['result']['document']
    removed=equivalent(native,'project.geometry',{'document':doc,'front_end_changes':{'spacer_stack_mm':0}})['result']['document']
    report=equivalent(native,'assembly.solve',{'document':removed})['result']['mass_properties']
    assert not any(row['id']=='spacers' for row in report['inventory'])
    assert next(row for row in report['orphan_components'] if row['id']=='spacers')['known_mass_g']==0
    equivalent(native,'project.geometry',{'document':removed,'mass_properties_changes':{'components':{'spacers':direct(20,[0,0,500])}}})
    for stack,expected in [(original_stack,'current'),(original_stack+1,'stale')]:
        restored=equivalent(native,'project.geometry',{'document':removed,'front_end_changes':{'spacer_stack_mm':stack}})['result']['document']
        result=equivalent(native,'assembly.solve',{'document':restored})['result']['mass_properties']
        assert next(row for row in result['inventory'] if row['id']=='spacers')['status']==expected
