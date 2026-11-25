"""Wheel-specific minivelo defaults and continuous crank/pedal ground support."""
import copy
import json
import math
from pathlib import Path

import pytest

from bikecraft import native_runtime as core
from bikecraft.project_wizard import wizard_action
from bikecraft.projects import create_project, list_project_presets


def wizard(wheel, topology='diamond', **extra):
    return wizard_action('confirm', {'wizard_version': 2, 'step': 'review', 'answers': {
        'use':'minivelo', 'wheel_format':wheel, 'topology':topology, **extra}})


def sweep(document, **options):
    return core.run('project.crank_sweep', {'document':document, **options})


@pytest.mark.parametrize('wheel', ['406','451'])
@pytest.mark.parametrize('topology', ['diamond','step-through','mixte','branched'])
def test_every_minivelo_default_passes_full_crank_and_pedal_sweep(wheel, topology):
    result = wizard(wheel, topology)
    doc = result['document']
    original = copy.deepcopy(doc)
    report = result['summary']['minivelo']
    assert result['summary']['preset'] == 'minivelo_'+wheel
    assert report['method'] == 'analytic_full_revolution'
    assert report['passes_minimum'] and report['required_clearance_mm'] == 50
    assert 270 < report['bb_height_mm'] < 280
    assert report['crank_length_mm'] == 170
    assert report['pedal_dimensions_mm'] == [90,90,18]
    assert report['pedal_min_clearance_mm'] == pytest.approx(57.093 if wheel == '406' else 59.627, abs=0.001)
    assert report['levelled_pedal_min_clearance_mm'] > 90
    assert report['drivetrain_basis'] == 'assumed_default'
    assert 'assembly_version' not in doc, 'Temporary check does not add a drivetrain to the delivered frame'
    assert core.run('document.normalize', {'document':doc})['document'] == doc
    assert core.run('frame.connectivity', {'document':doc})['status'] == 'nominal_connected'
    mounted = core.run('assembly.drivetrain', {'document':doc})['document']
    active = sweep(mounted)
    assert doc == original
    assert active['drivetrain_basis'] == 'mounted'
    for k in ['bb_height_mm','crank_min_clearance_mm','pedal_min_clearance_mm']:
        assert active[k] == pytest.approx(report[k])


@pytest.mark.parametrize('wheel,old_height,old_pedal', [(406,165.016905008,-14.299461009), (451,187.516905008,8.200538991)])
def test_old_wheel_only_defaults_fail_the_offering_floor(wheel, old_height, old_pedal):
    old = core.run('project.new', {'preset':'blank'})['document']
    # Recreate the historical blank (140 mm head tube and 400 mm fork) before fitting the small wheels.
    old = core.run('project.geometry', {'document':old,'changes':{'head_length':140,'fork_length':400,'front_bsd':wheel,'rear_bsd':wheel}})['document']
    result = sweep(old)
    assert result['bb_height_mm'] == pytest.approx(old_height)
    assert result['spindle_min_clearance_mm'] == pytest.approx(old_height-170)
    assert result['levelled_pedal_min_clearance_mm'] == pytest.approx(old_pedal)
    assert result['pedal_min_clearance_mm'] == pytest.approx(old_height-170-math.hypot(45,9))
    assert not result['passes_minimum']
    assert result['state'] == 'overlap'


def vertices(part):
    for bits in range(8):
        yield [part['center_mm'][i] + sum(
            (1 if bits & (1<<j) else -1)*part[axis][i]*part['dimensions_mm'][j]/2
            for j,axis in enumerate(['x_axis','y_axis','z_axis'])) for i in range(3)]


@pytest.mark.parametrize('wheel', ['406','451'])
def test_sweep_matches_independent_primitive_support_and_dense_rotation(wheel):
    doc = wizard(wheel)['document']
    # Deliberately nonzero pitch and crank phase prevent spindle-only and
    # axis-aligned shortcuts from passing this witness.
    doc = core.run('project.geometry', {'document':doc,'changes':{'fork_length':350}})['document']
    mounted = core.run('assembly.drivetrain', {'document':doc, 'changes': {
        'crank_phase_deg':37, 'crank_length_mm':175, 'crank_arm_width_mm':50,
        'pedal_length_mm':110, 'pedal_thickness_mm':28}})['document']
    solved = core.run('assembly.solve', {'document':mounted})
    report = sweep(mounted)
    pitch = math.radians(solved['ground']['pitch_deg'])
    height = solved['ground']['bb_height_mm']
    n = [math.sin(pitch),0,math.cos(pitch)]
    primitives = {p['id']:p for p in solved['drivetrain']['primitives'] if p['id'] in {r['id'] for r in report['parts']}}
    for row in report['parts']:
        p = primitives[row['id']]
        if row['id'].startswith('crank'):
            expected = height-max(math.hypot(v[0],v[2]) for v in vertices(p))
        else:
            offsets = [[v[i]-p['center_mm'][i] for i in range(3)] for v in vertices(p)]
            depth = max(math.hypot(v[0],v[2]) for v in offsets)
            expected = height-175-depth
        assert row['min_clearance_mm'] == pytest.approx(expected)
        # Sample every quarter degree, independently rotating the resolved
        # vertices for cranks and only the centre for levelled pedals.
        sampled = math.inf
        pedal_sample = math.inf
        for step in range(1440):
            a = math.radians(step/4)
            c,s = math.cos(a),math.sin(a)
            if row['id'].startswith('crank'):
                points = [[c*v[0]-s*v[2],v[1],s*v[0]+c*v[2]] for v in vertices(p)]
                value = min(height+sum(n[i]*v[i] for i in range(3)) for v in points)
            else:
                x,_,z = p['center_mm']
                value = height + n[0]*(c*x-s*z)+n[2]*(s*x+c*z)
                pedal_sample = min(pedal_sample, min(n[0]*(c*v[0]-s*v[2])+n[2]*(s*v[0]+c*v[2]) for v in offsets))
            sampled = min(sampled,value)
        if row['id'].startswith('pedal'): sampled += pedal_sample
        assert expected <= sampled+1e-8 and sampled-expected < .001
        pose = core.run('assembly.drivetrain', {'document':mounted, 'changes':{'crank_phase_deg':row['witness_crank_phase_deg']}})['document']
        pose = core.run('assembly.solve', {'document':pose})
        part = next(p for p in pose['drivetrain']['primitives'] if p['id'] == row['id'])
        points = list(vertices(part))
        if row['id'].startswith('pedal'):
            a = math.radians(row['witness_pedal_rotation_deg']); c,s = math.cos(a),math.sin(a)
            center = part['center_mm']
            offsets = [[v[i]-center[i] for i in range(3)] for v in points]
            points = [[center[0]+c*v[0]-s*v[2], center[1]+v[1], center[2]+s*v[0]+c*v[2]] for v in offsets]
        measured = min(height+sum(n[i]*v[i] for i in range(3)) for v in points)
        assert measured == pytest.approx(expected, abs=1e-7)


def test_pedal_body_can_fail_with_a_positive_spindle_and_crank_gap():
    doc = wizard('406')['document']
    mounted = core.run('assembly.drivetrain', {'document':doc, 'changes': {
        'crank_length_mm':250, 'pedal_thickness_mm':60}})['document']
    result = sweep(mounted, min_clearance_mm=0)
    assert result['spindle_min_clearance_mm'] > 0 and result['crank_min_clearance_mm'] > 0
    assert result['pedal_min_clearance_mm'] < 0 and not result['passes_minimum']


def test_all_definitions_and_entry_points_use_the_wheel_specific_presets():
    expected = json.loads(Path('src/bikecraft/data/minivelo_presets.json').read_text())
    assert {'minivelo_406','minivelo_451'} <= {p['id'] for p in list_project_presets()}
    assert core.run('project.presets', {})['presets'] == list_project_presets()
    for wheel in ['406','451']:
        preset = 'minivelo_'+wheel
        native = core.run('project.new', {'preset':preset})['document']
        assert create_project(preset).model_dump(mode='json') == native
        for k,v in expected['presets'][preset].items(): assert native['geometry'][k] == v
        assert wizard(wheel)['document']['geometry'] == native['geometry']
        v1 = wizard_action('confirm', {'wizard_version':1,'step':'review','answers':{'preset':preset}})['document']
        assert v1 == native
        assert sweep(native)['passes_minimum']


def test_python_preset_gate_refuses_a_regressed_default(monkeypatch):
    from bikecraft import projects
    label,description,_ = projects._PRESETS['minivelo_406']
    unsafe = dict(projects._PRESETS['blank'][2], front_bsd=406, rear_bsd=406)
    monkeypatch.setitem(projects._PRESETS,'minivelo_406',(label,description,unsafe))
    with pytest.raises(ValueError, match='fails crank and pedal'):
        create_project('minivelo_406')
    with pytest.raises(ValueError, match='fails crank and pedal'):
        list_project_presets()


@pytest.mark.parametrize('minimum', [-1,201,True,None,'50'])
def test_sweep_rejects_invalid_clearance_floors(minimum):
    with pytest.raises(core.NativeCoreError): sweep(wizard('406')['document'], min_clearance_mm=minimum)


def test_rider_promotion_preserves_checked_minivelo_geometry():
    result = wizard('451', posture='upright')
    assert result['document']['assembly_version'] == 1
    assert result['summary']['minivelo']['passes_minimum']
    assert result['document'].get('drivetrain') is None


@pytest.mark.parametrize('wheel', ['406','451'])
def test_legacy_wizard_rechecks_customized_minivelo_before_offering_it(wheel):
    draft = {'wizard_version':1,'step':'geometry','answers':{'preset':'minivelo_'+wheel}}
    with pytest.raises(ValueError, match='fails crank and pedal'):
        wizard_action('update',draft,{'stack_mm':800.},'next')
    safe = wizard_action('update',draft,{'stack_mm':560.},'next')
    assert safe['draft']['step'] == 'review'
    assert sweep(wizard_action('confirm',safe['draft'])['document'])['passes_minimum']
