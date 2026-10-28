import copy
import pytest
from bikecraft.specifications import load_document, normalize_document, compare_documents
from bikecraft.models import FrameSpec
from bikecraft.geometry import solve
from bikecraft.importers import import_geometry_csv


def test_legacy_migration_preserves_geometry_and_marks_defaults():
    raw={'reach':402,'seat_angle':74}
    result=normalize_document(raw);doc=result['document']
    assert doc['schema_version']==1
    assert doc['conventions']['seat_angle_reference']=='bb_to_seat_top_chord'
    assert doc['evidence']['reach']['basis']=='declared'
    assert doc['evidence']['head_od']['basis']=='assumed'
    assert solve(load_document(doc).geometry)==solve(FrameSpec(**raw))
    assert load_document(doc).model_dump()==doc
    assert normalize_document(doc)['migrated'] is False
    assert raw=={'reach':402,'seat_angle':74}


@pytest.mark.parametrize('version',[0,2,'1',True,1.0,None])
def test_unknown_or_ambiguous_version_refused(version):
    with pytest.raises(ValueError):load_document({'schema_version':version})


@pytest.mark.parametrize('edit',[{'units':{'length':'inch','angle':'deg'}},{'conventions':{'coordinates':'bb_origin_x_forward_y_left_z_up','seat_angle_reference':'upper_tangent'}},{'evidence':{'invented':{'basis':'assumed'}}},{'unexpected':1}])
def test_ambiguous_units_conventions_and_unknown_fields_refused(edit):
    doc=normalize_document({})['document'];doc.update(edit)
    with pytest.raises(ValueError):load_document(doc)


def test_evidence_only_change_does_not_require_cad_rebuild():
    a=normalize_document({'reach':382})['document'];b=copy.deepcopy(a)
    b['evidence']['reach']={'basis':'measured','reference':'measurement-sheet-1','note':'User measurement'}
    diff=compare_documents(a,b)
    assert not diff['requires_geometry_rebuild']
    assert diff['evidence_changes'][0]['field']=='reach'
    b['geometry']['reach']=402
    assert compare_documents(a,b)['geometry_changes']==[{'field':'reach','before':382,'after':402}]


def test_measured_evidence_requires_reference():
    d=normalize_document({})['document'];d['evidence']['reach']={'basis':'measured'}
    with pytest.raises(ValueError):load_document(d)


def test_csv_document_records_column_hash_and_assumptions():
    header='reach,stack,head_angle,head_length,seat_angle,seat_length,chainstay,bb_drop'
    result=import_geometry_csv(header+'\n382,600,69.5,155,74,500,420,85\n',{x:x for x in header.split(',')})
    doc=load_document(result['document'])
    assert doc.origin_format=='tabular_csv'
    assert doc.evidence['reach'].basis=='imported'
    assert 'row=0;column=reach' in doc.evidence['reach'].reference
    assert doc.evidence['head_id'].basis=='assumed'
    assert doc.geometry.model_dump()==result['spec']


def test_cli_normalize_output_can_be_loaded_and_compared(tmp_path):
    import json, subprocess, sys
    original=tmp_path/'old.json'; original.write_text('{"reach":402}')
    output=subprocess.run([sys.executable,'-m','bikecraft.cli','normalize',str(original)],capture_output=True,text=True,check=True)
    current=tmp_path/'v1.json'; current.write_text(output.stdout)
    assert load_document(json.loads(output.stdout)).geometry.reach==402
    compare=subprocess.run([sys.executable,'-m','bikecraft.cli','compare',str(original),str(current)],capture_output=True,text=True,check=True)
    assert not json.loads(compare.stdout)['requires_geometry_rebuild']
