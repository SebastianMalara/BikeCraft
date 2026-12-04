import hashlib

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.bcad import MAX_BYTES, import_bcad, read_properties

DTD = '<!DOCTYPE properties SYSTEM "http://java.sun.com/dtd/properties.dtd">'


def bcad(fields):
    return '<?xml version="1.0" encoding="UTF-8"?>\n' + DTD + '\n<properties>' + ''.join(
        f'<entry key="{key}">{value}</entry>' for key, value in fields.items()) + '</properties>'


def test_reach_stack_import_preserves_source_evidence():
    source = '\ufeff' + bcad({'Version':'15.0', 'Head angle':73,
        'Top tube front center measure style':3, 'FCD textfield':392.3, 'Stack':565.6,
        'Head tube length textfield':145, 'BB measure style':0, 'BB textfield':70,
        'CS measure style':0, 'CS textfield':405, 'Seat tube length':466, 'ST measure style':0,
        'Wheel diameter front':674, 'Wheel diameter rear':674, 'Wheel width rear':23,
        'Seat angle':82, 'Private notes':'excluded from output'})
    result = import_bcad(source, 'road')
    doc = result['document']
    g = doc['geometry']
    assert result['source_version'] == '15.0'
    assert result['bcad_sha256'] == hashlib.sha256(source.encode()).hexdigest()
    assert doc['origin_format'] == 'bikecad_bcad'
    assert (g['reach'], g['stack'], g['head_angle'], g['bb_drop'], g['chainstay']) == (392.3, 565.6, 73, 70, 405)
    assert g['seat_length'] != 466 and g['seat_angle'] != 82
    assert {'seat_length', 'seat_angle', 'head_length'} <= set(result['assumed_fields'])
    assert g['front_bsd'] + 2*g['front_tire_height'] == 674
    assert 'Top tube front center measure style=3' in doc['evidence']['reach']['reference']
    assert 'Private notes' not in repr(result) and 'excluded from output' not in repr(result)
    solved = native_runtime.run('frame.solve', {'document':doc})
    assert solved['points']['head_top'] == pytest.approx([392.3,0,565.6])
    assert native_runtime.run('document.normalize', {'document':doc})['document'] == doc


def test_front_center_and_bb_height_keep_their_modes():
    source = bcad({'Top tube front center measure style':1, 'FCD textfield':595,
                   'Head tube length textfield':150, 'BB measure style':1, 'BB textfield':267})
    result = import_bcad(source,'road')
    doc = result['document']
    assert doc['constraints']['mode'] == 'front_center_head_length'
    assert doc['constraints']['bb_mode'] == 'bb_height'
    preview = native_runtime.preview(doc)
    assert preview['controls']['front_center'] == pytest.approx(595)
    assert preview['controls']['bb_height'] == pytest.approx(267)
    assert doc['evidence']['head_length']['basis'] == 'imported'
    assert doc['evidence']['bb_drop']['basis'] == 'assumed'


def test_effective_top_tube_and_missing_pair():
    source = bcad({'Top tube front center measure style':0, 'FCD textfield':553,
                   'Top tube angle textfield':7.9, 'ST measure style':1, 'Seat tube length':515})
    result = import_bcad(source,'road')
    doc = result['document']
    preview = native_runtime.preview(doc)
    assert doc['constraints']['mode'] == 'effective_top_tube_angle'
    assert preview['controls']['effective_top_tube'] == pytest.approx(553)
    assert preview['controls']['top_tube_angle'] == pytest.approx(7.9)
    assert doc['geometry']['seat_length'] == 515
    missing = import_bcad(bcad({'Top tube front center measure style':3, 'FCD textfield':650, 'Head angle':73}), 'road')
    assert missing['document']['geometry']['reach'] != 650
    assert any('incompleta' in message for message in missing['warnings'])


def test_unsupported_modes_do_not_reinterpret_overloaded_values():
    source = bcad({'Top tube front center measure style':2, 'FCD textfield':500,
                   'Stack':850, 'BB measure style':9, 'BB textfield':300,
                   'CS measure style':1, 'CS textfield':15, 'Head angle':71})
    result = import_bcad(source,'gravel')
    assert [field['field'] for field in result['mapped_fields']] == ['head_angle']
    assert {'reach','stack','bb_drop','chainstay'} <= set(result['assumed_fields'])
    assert len(result['warnings']) >= 4


@pytest.mark.parametrize('source', [
    '<!DOCTYPE properties [<!ENTITY x "data">]><properties>&x;</properties>',
    '<!DOCTYPE properties SYSTEM "https://invalid.example/test"><properties/>',
    '<properties><entry key="a">1</entry><entry key="a">1</entry></properties>',
    '<properties><entry key="a"><entry key="b">1</entry></entry></properties>',
    '<?xml version="1.0" encoding="UTF-16"?><properties/>',
    '<unsupported/>', 'x'*(MAX_BYTES+1), '\x00<properties/>',
])
def test_bcad_rejects_unsafe_or_invalid_xml(source):
    with pytest.raises(ValueError):
        read_properties(source)


def test_reference_contract_and_native_host_boundary():
    payload = {'bcad_text':bcad({'Head angle':72,'BB measure style':0,'BB textfield':75}), 'preset':'road'}
    request = {'contract_version':1,'operation':'import.bcad','payload':payload}
    response = reference_engine.execute(request)
    assert response['ok'], response
    assert response['result']['document'] == import_bcad(payload['bcad_text'],'road')['document']
    assert native_runtime.execute(request)['errors'][0]['code'] == 'host_operation'


@pytest.mark.parametrize('fields', [{'Head angle':'NaN'}, {'Head angle':'1e309'}, {'Version':'15.0'}])
def test_invalid_or_absent_dimensions_are_explicit(fields):
    with pytest.raises(ValueError):
        import_bcad(bcad(fields),'road')
