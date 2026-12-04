from pathlib import Path

import pytest

from bikecraft.geometry import solve
from bikecraft.models import FrameSpec
from bikecraft.presets import CSVImportPreset, import_with_preset

ROOT = Path('examples/import-presets')


def test_real_vertical_numeric_export_imports_with_provenance():
    csv_text = (ROOT / 'bikecad-pro-20.1-it-numeric.csv').read_text()
    preset = CSVImportPreset.model_validate_json((ROOT / 'bikecad-pro-20.1-it.json').read_text())
    result = import_with_preset(csv_text, preset)
    document = result['results'][0]['document']
    geometry = document['geometry']
    assert {k: geometry[k] for k in ('reach', 'stack', 'head_angle', 'head_length', 'seat_angle',
                                     'seat_length', 'chainstay', 'bb_drop', 'fork_length', 'fork_offset')} == {
        'reach': 392, 'stack': 566, 'head_angle': 73, 'head_length': 145, 'seat_angle': 74,
        'seat_length': 515, 'chainstay': 405, 'bb_drop': 70, 'fork_length': 378, 'fork_offset': 45,
    }
    assert document['evidence']['seat_angle']['basis'] == 'imported'
    assert 'Angolo da M.C. a sopra il tubo piantone' in document['evidence']['seat_angle']['reference']
    assert 'rows=4,5' in document['evidence']['head_angle']['reference']
    assert any('duplicate' in warning for warning in result['warnings'])
    assert document['evidence']['seat_bend_offset']['basis'] == 'assumed'
    assert solve(FrameSpec.model_validate(geometry))['wheelbase_frame_coordinates'] == pytest.approx(990, abs=1)


def test_vertical_rejects_conflicts_units_and_invalid_selection():
    csv_text = (ROOT / 'bikecad-pro-20.1-it-numeric.csv').read_text()
    preset = CSVImportPreset.model_validate_json((ROOT / 'bikecad-pro-20.1-it.json').read_text())
    with pytest.raises(ValueError, match='Conflicting duplicate'):
        import_with_preset(csv_text.replace('sterzo,,73.0,° ,Determinante \n', 'sterzo,,72.0,° ,Determinante \n', 1), preset)
    with pytest.raises(ValueError, match='unit does not match'):
        import_with_preset(csv_text.replace('392,mm ', '392,in '), preset)
    with pytest.raises(ValueError, match='only model row 0'):
        import_with_preset(csv_text, preset, [1])
    with pytest.raises(ValueError, match='cell count'):
        import_with_preset(csv_text.replace('Reach ,,392,mm ', 'Reach ,,392,extra,mm '), preset)
