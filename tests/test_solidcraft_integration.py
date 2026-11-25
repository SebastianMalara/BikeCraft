"""Opt in: builds two independent native files through the actual SolidCraft MCP."""
import json
import hashlib
import os
from pathlib import Path
import pytest
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry, FieldEvidence
from bikecraft.assembly import AssemblyDocument
from bikecraft.solidcraft import build_assembly, build_frame

pytestmark=pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Set BIKECRAFT_INTEGRATION=1 to run installed SolidCraft')

@pytest.mark.asyncio
@pytest.mark.parametrize('spec',[
    FrameSpec(),
    FrameSpec(reach=402,seat_bend_offset=0,top_tube={'code':'ZONL12670','trim_start':15,'reverse':True}),
    FrameSpec(seat_length=450, seat_bend_offset=0),  # tilted seatstays that expose STEP volume integration drift
    FrameSpec(chainstay_layout='tubular',chainstay=426,bb_drop=88,bb_od=52,bb_bore=47,
              rear_tire_width=55.88,top_tube={'code':'SLFG11600','trim_start':20},
              down_tube={'code':'SLFG12670','trim_start':10}),
])
async def test_actual_solidcraft_build(tmp_path,spec):
    document=from_geometry(spec,evidence={'reach':FieldEvidence(basis='measured',reference='test-fixture')})
    result=await build_frame(spec,root=tmp_path,document=document)
    assert result['body_count']==(9 if spec.chainstay_layout=='tubular' else 10)
    folder=Path(result['directory'])
    assert json.loads((folder/'document.json').read_text())==document.model_dump(mode='json')
    validation=json.loads((folder/'validation.json').read_text())
    checks=validation['tube_checks']
    assert len(validation['frame_datum_checks']) == 4
    assert all(item['passed'] for item in validation['frame_datum_checks'])
    assert validation['step_roundtrip']['units'] == 'mm'
    assert all(item['closed'] and item['passed'] for item in validation['step_roundtrip']['body_checks'])
    manifest=json.loads((folder/'manifest.json').read_text())
    assert manifest['contract_version'] == 1
    assert manifest['engine']['id'] == 'rust-native'
    assert len(manifest['binary_sha256']) == 64
    assert len(manifest['host_adapter']['catalog_sha256']) == 64
    assert len(manifest['document_sha256']) == 64
    assert set(manifest['artifacts']) >= {'frame.step', 'frame.solidcraft'}
    assert manifest['document_sha256'] == hashlib.sha256((folder/'document.json').read_bytes()).hexdigest()
    assert manifest['artifacts']['frame.step']['sha256'] == hashlib.sha256((folder/'frame.step').read_bytes()).hexdigest()
    assert all(c['passed'] and c['closed'] for c in checks)
    interfaces=json.loads((folder/'interfaces.json').read_text())
    from bikecraft.native_runtime import run
    solved = run('frame.solve', {'document':document.model_dump(mode='json')})
    assert interfaces['datums']['head_top']['origin_mm'] == solved['ground_points']['head_top']
    native=Path(result['native'])
    assert native.stat().st_size>1000
    assert Path(result['step']).stat().st_size>1000
    inspection=json.loads((folder/'inspection.json').read_text())
    assert not any(f['error'] for f in inspection['timeline'])
    measurements=json.loads((folder/'measurements.json').read_text())
    assert all(b['material']=='Steel' and b['closed'] for b in measurements['bodies'])
    if spec.chainstay_layout=='tubular':
        bodies={b['name']:b for b in measurements['bodies']}
        assert not any('yoke' in name.lower() for name in bodies)
        assert bodies['Left_chainstay_PROXY']['volume_mm3']==pytest.approx(
            bodies['Drive_chainstay_PROXY']['volume_mm3'], rel=1e-5)


@pytest.mark.asyncio
async def test_wheel_assembly_exports_six_separate_bodies(tmp_path):
    document = AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    result = await build_assembly(document, root=tmp_path)
    folder = Path(result['directory'])
    assert result['body_count'] == 15
    validation = json.loads((folder/'validation.json').read_text())
    assert len(validation['wheel_checks']) == 6
    assert all(check['passed'] for check in validation['wheel_checks'])
    assert json.loads((folder/'document.json').read_text()) == document.model_dump(mode='json')
    assert (folder/'frame.step').read_text().startswith('ISO-10303-21')


@pytest.mark.asyncio
async def test_seating_shell_and_post_export_and_reopen(tmp_path):
    from bikecraft.seating import SeatingSpec
    document = AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    document = document.model_copy(update={'seating':SeatingSpec(post_kind='dropper', dropper_travel_mm=80,
        dropper_compression_mm=30, saddle_tilt_deg=12, saddle_fore_aft_mm=25)})
    result=await build_assembly(document, root=tmp_path)
    folder=Path(result['directory'])
    validation=json.loads((folder/'validation.json').read_text())
    checks=validation['seating_checks']
    from bikecraft import native_runtime
    primitives=native_runtime.run('assembly.solve',{'document':document.model_dump(mode='json')})['seating']['primitives']
    assert {check['body'] for check in checks} == {'seating_'+p['id'] for p in primitives}
    assert {'seating_seatpost_body','seating_seatpost_sliding','seating_saddle'} <= {check['body'] for check in checks}
    assert all(check['passed'] and check['max_error_mm'] <= check['tolerance_mm'] for check in checks)
    assert all(check['closed'] and check['passed'] for check in validation['step_roundtrip']['body_checks'])


@pytest.mark.asyncio
async def test_fully_compressed_dropper_omits_zero_length_sliding_solid(tmp_path):
    from bikecraft.seating import SeatingSpec
    document = AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    document = document.model_copy(update={'seating':SeatingSpec(post_kind='dropper', dropper_travel_mm=80,
        dropper_compression_mm=80, saddle_tilt_deg=-12)})
    result = await build_assembly(document, root=tmp_path)
    validation = json.loads((Path(result['directory'])/'validation.json').read_text())
    from bikecraft import native_runtime
    primitives=native_runtime.run('assembly.solve',{'document':document.model_dump(mode='json')})['seating']['primitives']
    assert result['body_count'] == 15+len(primitives)
    assert {item['body'] for item in validation['seating_checks']} == {'seating_'+p['id'] for p in primitives}
    assert 'seating_seatpost_sliding' not in {item['body'] for item in validation['seating_checks']}
    assert all(item['passed'] and item['max_error_mm'] <= item['tolerance_mm'] for item in validation['seating_checks'])
    assert all(item['closed'] and item['passed'] for item in validation['step_roundtrip']['body_checks'])


@pytest.mark.asyncio
async def test_extreme_saddle_envelope_bounds_and_step(tmp_path):
    from bikecraft.seating import SeatingSpec
    document = AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    document = document.model_copy(update={'seating':SeatingSpec(saddle_length_mm=499,
        saddle_width_mm=31, saddle_thickness_mm=149, saddle_tilt_deg=44)})
    result = await build_assembly(document, root=tmp_path)
    validation = json.loads((Path(result['directory'])/'validation.json').read_text())
    saddle = next(item for item in validation['seating_checks'] if item['body'] == 'seating_saddle')
    assert saddle['passed'] and saddle['max_error_mm'] <= saddle['tolerance_mm']
    assert all(item['closed'] and item['passed'] for item in validation['step_roundtrip']['body_checks'])


@pytest.mark.asyncio
async def test_drivetrain_study_solids_are_measured_and_reopened(tmp_path):
    from bikecraft import native_runtime
    frame=AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    initial=native_runtime.run('assembly.drivetrain',{'document':frame.model_dump(mode='json')})['document']
    rings=initial['drivetrain']['chainrings']
    rings[1]['bolt_heads']={'count':4,'bolt_circle_mm':64,'head_diameter_mm':10,'inward_projection_mm':3}
    raw=native_runtime.run('assembly.drivetrain',{'document':initial,
        'changes':{'crank_phase_deg':37,'chainrings':rings}})['document']
    result=await build_assembly(AssemblyDocument.model_validate(raw),root=tmp_path)
    folder=Path(result['directory']); validation=json.loads((folder/'validation.json').read_text())
    checks=validation['drivetrain_checks']; names={item['body'] for item in checks}
    expected={'drivetrain_spindle','drivetrain_crank_left','drivetrain_crank_right','drivetrain_pedal_left','drivetrain_pedal_right'}
    expected |= {f'drivetrain_chainring_{i}' for i in range(2)}
    expected |= {f'drivetrain_cog_{i}' for i in range(10)}
    expected |= {f'drivetrain_chainring_bolt_1_{i}' for i in range(4)}
    assert names==expected
    assert all(c['passed'] and c['closed'] and c['max_error_mm']<=.1 and c['relative_volume_error']<=.001 for c in checks)
    assert all(c['closed'] and c['passed'] for k in ('native_roundtrip','step_roundtrip') for c in validation[k]['body_checks'])
