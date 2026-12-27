import json
import math
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import pytest
from bikecraft.presets import (CSVImportPreset, ColumnBinding, ANGLE_FIELDS, LENGTH_FIELDS,
    preset_id, save_preset, load_preset, list_presets, import_with_preset)
from bikecraft.models import FrameSpec
from bikecraft.specifications import load_document


def recipe():
    return CSVImportPreset.model_validate_json(Path('examples/import-presets/geometry-table-v1.json').read_text())


def table():
    return Path('examples/geometry-table-multi.csv').read_text()


def test_registry_covers_current_numeric_dimensions():
    assert ANGLE_FIELDS|LENGTH_FIELDS==set(FrameSpec.model_fields)-{
        'name','source_id','top_tube','down_tube','tube_overrides','chainstay_layout',
        'rear_triangle','topology','seat_sleeve','seat_sleeve_lower','longtail',
        # Family and variant declarations (front-cargo.md and special-frames.md).
        'front_cargo','tandem_variant',
        # Joining methods per joint, not a dimension (joining.md).
        'joining',
        # The shell standard's id; its width and bore are the dimensions.
        'bb_standard',
        # The seat slot and the gussets are features, not dimensions (#243, #244).
        'seat_slot','gussets',
        # Pinned parts are records, not dimensions.
        'parts_used',
        # Member material choices are a sparse map outside FIELDS, not dimensions.
        'member_materials',
    }


def test_batch_order_hash_and_default_provenance():
    p=recipe(); result=import_with_preset('\ufeff'+table(),p,[1,0])
    assert [r['document']['geometry']['reach'] for r in result['results']]==[402,382]
    assert result['preset_id']==preset_id(p)
    doc=load_document(result['results'][0]['document'])
    assert doc.evidence['head_od'].basis=='assumed'
    assert 'row=1;column=Reach;preset-sha256:' in doc.evidence['reach'].reference
    assert 'Input' in doc.evidence['reach'].note


def test_mixed_units_decimal_comma_and_named_rows():
    data=recipe().model_dump(); data.update(delimiter=';',decimal_mark=',',name_column='Bike')
    data['columns']['Reach']['unit']='in'; data['columns']['Stack']['unit']='cm'
    data['columns']['HA']['unit']='rad'
    p=CSVImportPreset.model_validate(data)
    ha=str(math.radians(69.5)).replace('.',',')
    text=f'Bike;Reach;Stack;HA;HT;SA;ST;CS;Drop\nMy bike;15;60;{ha};155;74;500;420;85\n'
    doc=load_document(import_with_preset(text,p)['results'][0]['document'])
    assert doc.geometry.reach==pytest.approx(381)
    assert doc.geometry.stack==600
    assert doc.geometry.head_angle==pytest.approx(69.5)
    assert doc.geometry.name=='My bike' and doc.evidence['name'].basis=='imported'
    assert 'in; normalized to mm' in doc.evidence['reach'].note


@pytest.mark.parametrize('field,unit',[('reach','deg'),('head_angle','mm'),('source_id','mm'),('tube_overrides','mm'),('longtail','mm'),('invented','mm')])
def test_dimension_unit_mismatches_rejected(field,unit):
    with pytest.raises(ValueError):ColumnBinding(field=field,unit=unit)


@pytest.mark.parametrize('change',[{'schema_version':True},{'schema_version':2},{'seat_angle_reference':'upper_tangent'},{'name':' '},{'decimal_mark':';'}])
def test_invalid_preset_rejected(change):
    data=recipe().model_dump(); data.update(change)
    with pytest.raises(ValueError):CSVImportPreset.model_validate(data)


def test_missing_or_duplicate_bindings_rejected():
    data=recipe().model_dump(); del data['columns']['HA']
    with pytest.raises(ValueError):CSVImportPreset.model_validate(data)
    data=recipe().model_dump();data['columns']['Another']=data['columns']['HA']
    with pytest.raises(ValueError):CSVImportPreset.model_validate(data)


@pytest.mark.parametrize('rows',[[],[-1],[0,0],[2],[True],[0.0],list(range(101))])
def test_invalid_row_selection_rejected(rows):
    with pytest.raises(ValueError):import_with_preset(table(),recipe(),rows)


@pytest.mark.parametrize('value',['NaN','inf','1e999','382 mm','1_000','1,000',''])
def test_invalid_or_ambiguous_numeric_values_rejected(value):
    text=table().replace('382',value)
    with pytest.raises(ValueError):import_with_preset(text,recipe())


def test_shape_errors_and_all_or_nothing_batch():
    for text in [table().replace('Stack','Reach'),table().replace('Stack','Missing'),table().replace(',85\n','\n'),table().replace(',85\n',',85,extra\n'),table().replace('402','bogus')]:
        with pytest.raises(ValueError):import_with_preset(text,recipe())
    assert len(import_with_preset(table().replace('402','bogus'),recipe(),[0])['results'])==1
    with pytest.raises(ValueError):import_with_preset('Reach,Stack,HA,HT,SA,ST,CS,Drop\n',recipe())


def test_batch_limit_is_bounded():
    text=table().splitlines()[0]+'\n'+(table().splitlines()[1]+'\n')*101
    with pytest.raises(ValueError,match='100'):import_with_preset(text,recipe())
    assert len(import_with_preset(text,recipe(),[100])['results'])==1


def test_preset_storage_is_content_addressed_atomic_and_reusable(tmp_path):
    p=recipe()
    with ThreadPoolExecutor(max_workers=4) as pool:
        results=list(pool.map(lambda _:save_preset(p,root=tmp_path),range(4)))
    assert sum(x['created'] for x in results)==1
    assert len({x['id'] for x in results})==1
    assert load_preset(results[0]['id'],root=tmp_path)==p
    assert len(list_presets(root=tmp_path)['presets'])==1
    assert not list(tmp_path.glob('.preset-*'))
    modified=p.model_dump();modified['name']='Different recipe'
    assert preset_id(CSVImportPreset.model_validate(modified))!=results[0]['id']


def test_storage_rejects_traversal_corruption_and_symlinks(tmp_path):
    with pytest.raises(ValueError):load_preset('../secret',root=tmp_path)
    saved=save_preset(recipe(),root=tmp_path);path=Path(saved['path'])
    data=recipe().model_dump();data['name']='Tampered';path.write_text(json.dumps(data))
    with pytest.raises(ValueError,match='does not match'):load_preset(saved['id'],root=tmp_path)
    with pytest.raises(ValueError):save_preset(recipe(),root=tmp_path)
    assert len(list_presets(root=tmp_path)['errors'])==1
    path.unlink();path.symlink_to(tmp_path/'outside')
    with pytest.raises(ValueError):load_preset(saved['id'],root=tmp_path)


def test_cli_import_emits_buildable_document_and_refuses_multi_document_mode(tmp_path):
    import subprocess,sys
    command=[sys.executable,'-m','bikecraft.cli','import-csv','examples/geometry-table-multi.csv','--preset','examples/import-presets/geometry-table-v1.json','--document']
    assert subprocess.run(command,capture_output=True).returncode!=0
    single=subprocess.run(command+['--row','1'],capture_output=True,text=True,check=True)
    document=load_document(json.loads(single.stdout))
    assert document.geometry.reach==402
    assert document.evidence['reach'].basis=='imported'
