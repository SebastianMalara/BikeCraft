import hashlib
import json
import re
from pathlib import Path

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
    assert {'seat_length', 'seat_angle'} <= set(result['assumed_fields'])
    assert g['head_length'] == 145 and doc['evidence']['head_length']['basis'] == 'imported'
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
    # BikeCAD's front centre is the straight line to the front hub; the drop is
    # 339 (rear radius) - 267 = 72, so the horizontal one is 590.63.
    assert preview['controls']['front_center'] == pytest.approx((595**2 - 72**2)**0.5)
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


# A bike that is level by construction: fork, lower stack and head tube close
# the front axle at the rear axle's height (equal wheels).
LEVEL = {'Version': '20.1', 'Head angle': 72, 'Top tube front center measure style': 3,
    'FCD textfield': 380, 'Stack': 571, 'BB measure style': 0, 'BB textfield': 72,
    'CS measure style': 0, 'CS textfield': 415, 'Head tube length textfield': 150,
    'Lower stack height': 10, 'Fork type': 0, 'ForkLengthMeasurement0': 1, 'FORK0L': 380,
    'FORK0R': 47, 'Wheel diameter front': 680, 'Wheel diameter rear': 680}
FRONT_CENTRE = {'Top tube front center measure style': 1, 'FCD textfield': 595.93, 'Stack': None}
FORK_WARNING = ('Forcella, serie sterzo o tubo sterzo del file non sono stati letti del tutto. '
                'Si usano i valori del preset: controllali.')
FRONT_WARNING = 'La coppia di quote anteriori è incompleta o non supportata. Si usano reach e stack del preset.'
FRONT_CENTRE_WARNING = ('L’avancentro del file è misurato in linea retta e qui non si può convertire in orizzontale: '
                        'controlla Reach e avancentro.')
SAG_WARNING = 'Forcella ammortizzata: lunghezza presa dal file, senza togliere il sag.'
STACK_WARNING = ('Lo stack non si può ricavare da questo file: si usa quello del preset, '
                 'controllalo.')
PRESET_FORK = (370, 45)


def test_studio_names_every_bcad_sentence_in_its_own_words():
    assets = Path(__file__).parents[1] / 'src/bikecraft/studio_assets'
    studio = (assets / 'studio.js').read_text(encoding='utf-8')
    known = json.loads(re.search(r'const importWarnings = (\{.*?\});\n', studio).group(1))
    for sentence, key in ((FORK_WARNING, 'fork'), (SAG_WARNING, 'sag'),
                          (FRONT_CENTRE_WARNING, 'frontCenter'), (STACK_WARNING, 'stack')):
        assert known.get(sentence) == f'import.warning.{key}'
        for name in ('messages.js', 'messages-de.js', 'messages-es.js', 'messages-fr.js', 'messages-pt.js'):
            assert f'"import.warning.{key}": ' in (assets / name).read_text(encoding='utf-8')
    assert '"front_center_straight"' in re.search(r'const importFieldKeys = .*', studio).group(0)
    root = Path(__file__).parents[1]
    rust = (root / 'crates/bikecraft-host/src/bcad.rs').read_text(encoding='utf-8')
    for language in ('it', 'en', 'de', 'es', 'fr', 'pt'):
        table = json.loads((root / f'apps/bikecraft-egui/app/assets/i18n/studio.{language}.json').read_text(encoding='utf-8'))
        for key in ('fork', 'sag', 'frontCenter', 'stack'):
            assert table[f'import.warning.{key}'] and f'"import.warning.{key}"' in rust


def level(**changed):
    fields = {**LEVEL, **{key.replace('_', ' '): value for key, value in changed.items()}}
    return {key: value for key, value in fields.items() if value is not None}


def imported(fields):
    result = import_bcad(bcad(fields), 'road')
    return result, result['document'], result['document']['geometry']


def ground(doc):
    return native_runtime.run('frame.solve', {'document': doc})


def assert_level_at_file_values(doc, stack=571, reach=380):
    solved = ground(doc)
    metrics = solved['ground_metrics']
    assert abs(solved['ground_pitch_deg']) < 0.01
    assert metrics['reach_mm'] == pytest.approx(reach, abs=0.1)
    assert metrics['stack_mm'] == pytest.approx(stack, abs=0.1)
    assert metrics['effective_head_angle_deg'] == pytest.approx(72, abs=0.01)
    assert metrics['bb_drop_mm'] == pytest.approx(72, abs=0.1)


def test_1_reach_stack_reads_the_files_fork_and_is_level():
    result, doc, g = imported(level())
    assert g['fork_length'] == pytest.approx(382.8955, abs=1e-3)
    assert (g['fork_offset'], g['lower_headset_stack'], g['head_length']) == (47, 10, 150)
    assert_level_at_file_values(doc)
    assert FORK_WARNING not in result['warnings'] and SAG_WARNING not in result['warnings']
    assert not {'fork_length', 'fork_offset', 'lower_headset_stack', 'head_length'} & set(result['assumed_fields'])


@pytest.mark.parametrize('bb', [
    {},                                                           # 2: BB drop style
    {'BB measure style': 1, 'BB textfield': 340 - 72},            # 3: BB height style
])
def test_2_3_front_centre_computes_the_level_stack(bb):
    fields = {**level(**FRONT_CENTRE), **bb}
    result, doc, g = imported(fields)
    assert doc['constraints']['mode'] == 'front_center_head_length'
    assert g['stack'] == pytest.approx(571, abs=0.1)
    assert doc['evidence']['stack']['basis'] == 'assumed'
    assert_level_at_file_values(doc)
    # 595.93 straight, 72 below the hubs: 591.56 horizontal, shown and held.
    row, = [row for row in result['mapped_fields'] if row['field'] == 'front_center']
    assert row['value'] == pytest.approx(591.5646, abs=1e-3)
    assert native_runtime.preview(doc)['controls']['front_center'] == pytest.approx(591.5646, abs=1e-3)
    assert not {FORK_WARNING, FRONT_WARNING, STACK_WARNING} & set(result['warnings'])


@pytest.mark.parametrize('changed', [{'Wheel_diameter_front': 700}, {'BB_textfield': None}])
def test_front_centre_is_not_converted_without_a_drop_and_equal_wheels(changed):
    result, _, _ = imported(level(**FRONT_CENTRE, **changed))
    row, = [row for row in result['mapped_fields'] if row['key'] == 'FCD textfield']
    assert (row['field'], row['value']) == ('front_center_straight', 595.93)
    assert FRONT_CENTRE_WARNING in result['warnings'] and FRONT_WARNING not in result['warnings']


@pytest.mark.parametrize('changed,part_fell_back', [
    ({'Wheel_diameter_front': 700}, False),  # 4: unequal wheels
    ({'Fork_type': None}, True),             # 5: fork not accepted
    ({'BB_textfield': None}, False),         # drop not known
    ({'Fork_type': None, 'Wheel_diameter_front': 700}, True),
])
def test_4_5_front_centre_keeps_the_preset_stack_and_says_so(changed, part_fell_back):
    result, doc, g = imported(level(**FRONT_CENTRE, **changed))
    assert g['stack'] == 555
    assert STACK_WARNING in result['warnings']
    assert (FORK_WARNING in result['warnings']) == part_fell_back


def test_no_stack_is_derived_from_a_front_centre_shorter_than_the_drop():
    result, doc, g = imported({**level(**FRONT_CENTRE), 'FCD textfield': 130, 'Head angle': 89,
                               'Head tube length textfield': 65, 'FORK0L': 210, 'FORK0R': 0,
                               'BB textfield': 150})
    # The preset's own evidence also says "assumed": what must not appear is a solved stack.
    assert g['stack'] == 555 and 'Solved' not in doc['evidence']['stack']['note']
    assert STACK_WARNING in result['warnings'] and FRONT_CENTRE_WARNING in result['warnings']


def test_a_stack_outside_the_solvers_limits_is_the_presets():
    # 70 + (399 + 49 + 690)·sin 72° = 1152, over the solver's 1000.
    result, _, g = imported({**level(**FRONT_CENTRE), 'Head tube length textfield': 399,
                             'Lower stack height': 49, 'FORK0L': 690, 'FORK0R': 0, 'BB textfield': 70})
    assert (g['stack'], g['head_length'], g['fork_length']) == (555, 399, 690)
    assert STACK_WARNING in result['warnings'] and FORK_WARNING not in result['warnings']


@pytest.mark.parametrize('key,value,field,preset', [
    ('FORK0R', -5, 'fork_offset', 45),
    ('Lower stack height', -1, 'lower_headset_stack', 12),
    ('FORK0L', 720, 'fork_length', 370),
])
def test_negative_and_over_long_parts_are_the_presets(key, value, field, preset):
    result, _, g = imported({**level(), key: value})
    assert g[field] == preset and FORK_WARNING in result['warnings']


def test_6_effective_top_tube_reads_the_parts_and_says_nothing_false():
    result, doc, g = imported(level(Top_tube_front_center_measure_style=0, FCD_textfield=540,
                                    Top_tube_angle_textfield=5, Stack=None))
    assert g['fork_offset'] == 47 and g['lower_headset_stack'] == 10 and g['head_length'] == 150
    assert g['fork_length'] == pytest.approx(382.8955, abs=1e-3)
    # All three parts were read and the stack is solved from the file's top tube.
    assert not {FORK_WARNING, STACK_WARNING} & set(result['warnings'])


@pytest.mark.parametrize('changed', [
    {'Fork_type': None}, {'Fork_type': 9}, {'ForkLengthMeasurement0': 2},
    {'ForkLengthMeasurement0': None}, {'FORK0L': None}, {'FORK0R': None},
])
def test_7_a_fork_not_accepted_keeps_the_presets(changed):
    result, doc, g = imported(level(**changed))
    assert (g['fork_length'], g['fork_offset']) == PRESET_FORK
    assert {'fork_length', 'fork_offset'} <= set(result['assumed_fields'])
    assert FORK_WARNING in result['warnings']
    assert not any(row['field'] in ('fork_length', 'fork_offset') for row in result['mapped_fields'])


@pytest.mark.parametrize('fork_type', [1, 2])
def test_7_types_1_and_2_take_their_own_pair(fork_type):
    result, doc, g = imported(level(**{'Fork_type': fork_type, f'ForkLengthMeasurement{fork_type}': 1,
                                       f'FORK{fork_type}L': 500, f'FORK{fork_type}R': 44}))
    assert (g['fork_length'], g['fork_offset']) == (pytest.approx(501.9323, abs=1e-3), 44)
    assert (SAG_WARNING in result['warnings']) == (fork_type == 1)
    assert FORK_WARNING not in result['warnings']


@pytest.mark.parametrize('changed, field, preset_value', [
    ({'FORK0L': 150}, 'fork_length', 370),
    ({'FORK0R': 110}, 'fork_offset', 45),
    ({'FORK0L': -380}, 'fork_length', 370),
    ({'FORK0L': 'n/a'}, 'fork_length', 370),
    ({'Lower_stack_height': 60}, 'lower_headset_stack', 12),
    ({'Head_tube_length_textfield': 55}, 'head_length', 141.7),
    ({'Head_tube_length_textfield': 420}, 'head_length', 141.7),
])
def test_8_out_of_limits_keeps_the_preset_and_imports(changed, field, preset_value):
    result, doc, g = imported(level(**changed))
    assert g[field] == preset_value
    assert field in result['assumed_fields']
    assert FORK_WARNING in result['warnings']
    assert not any(row['field'] == field for row in result['mapped_fields'])


def test_8_front_centre_with_a_head_tube_out_of_limits_still_imports():
    result, doc, g = imported(level(**FRONT_CENTRE, Head_tube_length_textfield=55))
    assert doc['constraints']['mode'] == 'front_center_head_length'
    assert g['head_length'] == 141.7 and g['stack'] == 555
    assert 'head_length' in result['assumed_fields'] and FORK_WARNING in result['warnings']


def test_9_a_fork_without_offset_is_a_value():
    result, doc, g = imported(level(FORK0R=0))
    assert (g['fork_length'], g['fork_offset']) == (380, 0)
    assert FORK_WARNING not in result['warnings']


@pytest.mark.parametrize('changed', [{}, FRONT_CENTRE])
def test_10_rows_show_the_straight_fork_length_once(changed):
    result, _, _ = imported(level(**changed))
    rows = {row['key']: row for row in result['mapped_fields']}
    assert rows['FORK0L']['field'] == 'fork_length'
    assert rows['FORK0L']['value'] == pytest.approx(382.8955, abs=1e-3)
    assert (rows['FORK0R']['field'], rows['FORK0R']['value']) == ('fork_offset', 47)
    assert [row['field'] for row in result['mapped_fields']].count('head_length') == 1
