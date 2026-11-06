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
    assert interfaces['datums']['head_top']['origin_mm']==[spec.reach,0,spec.stack]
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
