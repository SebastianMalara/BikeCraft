import pytest
from bikecraft.importers import import_geometry_csv, REQUIRED_GEOMETRY


def fixture_csv():
    header='Reach,Stack,HA,HT,SA,ST,CS,Drop'
    mapping=dict(zip(header.split(','),['reach','stack','head_angle','head_length','seat_angle','seat_length','chainstay','bb_drop']))
    return header+'\n382,600,69.5,155,74,500,420,85\n',mapping


def test_explicit_csv_mapping_reports_defaults():
    text,mapping=fixture_csv(); result=import_geometry_csv(text,mapping)
    assert result['spec']['head_angle']==69.5
    assert result['spec']['source_id']=='user-csv'
    assert 'head_od' in result['defaulted_fields']
    assert set(result['imported_fields'])==REQUIRED_GEOMETRY


def test_missing_mapping_unit_ambiguity_and_missing_row_rejected():
    text,mapping=fixture_csv()
    with pytest.raises(ValueError): import_geometry_csv(text,{'Reach':'reach'})
    with pytest.raises(ValueError): import_geometry_csv(text.replace('382','382 mm'),mapping)
    with pytest.raises(ValueError): import_geometry_csv(text,mapping,row=1)
    with pytest.raises(ValueError): import_geometry_csv(text.replace('382','NaN'),mapping)
