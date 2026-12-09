"""Verify the packaged starting geometry in the solver used by both Studio editions."""
import json
from pathlib import Path

import pytest

from bikecraft import native_runtime as core
from bikecraft.projects import create_project, list_project_presets

MAX_STOCK_PITCH = 0.005  # Degrees; half a tenth of a millimetre over a short wheelbase.
EXAMPLES = Path(__file__).resolve().parents[1] / 'examples'
# These files contain component settings, standalone topology graphs or CLI configuration.
# Their complete bicycles are exercised through the study/project documents below.
PARTIAL = {
    'appearance-study', 'bakfiets-long-john-study', 'general-graph-coaxial-joint-study',
    'general-graph-study', 'longtail-559-406-study', 'mcp-server', 'open-branched-frame-graph',
    'power-unit-study', 'tandem-two-station-study',
}


def frame_pitch(document):
    if 'assembly_version' in document:
        return core.run('assembly.solve', {'document': document})['ground']['pitch_deg']
    topology = document.get('geometry', document).get('topology') or {}
    operation = 'frame.connectivity_geometry' if topology.get('omit_seat_tube') else 'frame.solve'
    return core.run(operation, {'document': document})['ground_pitch_deg']


def test_all_project_factories_start_level():
    for preset in list_project_presets():
        stock = core.run('project.new', {'preset': preset['id']})['document']
        python_stock = create_project(preset['id']).model_dump(mode='json')
        assert python_stock['geometry'] == stock['geometry']
        solved = core.run('frame.solve', {'document': stock})
        assert abs(solved['ground_pitch_deg']) < MAX_STOCK_PITCH, preset['id']
        g = stock['geometry']
        top = solved['ground_points']['head_top']
        for value, key in ((top[0], 'reach'), (top[2], 'stack'),
                           (solved['ground_points']['rear_axle'][2], 'bb_drop')):
            assert round(value, 1) == g[key], (preset['id'], key)
        for key in ('head_angle', 'seat_angle'):
            assert g[key] - solved['ground_pitch_deg'] == pytest.approx(g[key], abs=MAX_STOCK_PITCH)


def test_every_applicable_family_and_variant_starts_level():
    families = core.run('project.special_frame.catalog', {})['families']
    for family in families:
        if not family['apply']:
            continue
        for variant in family['variants']:
            # The wizard now creates material frame documents for each family
            # (docs/specs/special-frames.md). Check the default and each named cargo size.
            request = {'family': family['id'], 'variant': variant}
            result = core.run('project.special_frame.apply', request)
            tolerance = 1e-9 if family.get('cargo_presets') else MAX_STOCK_PITCH
            assert abs(frame_pitch(result['document'])) < tolerance, (family['id'], variant)
            for preset in family.get('cargo_presets', []):
                cargo = core.run('project.special_frame.apply', {**request, 'configuration': preset['inputs']})
                assert abs(frame_pitch(cargo['document'])) < 1e-9, (family['id'], variant, preset)


@pytest.mark.parametrize('path', [p for p in sorted(EXAMPLES.glob('*.json')) if p.stem not in PARTIAL],
                         ids=lambda p: p.stem)
def test_shipped_example_starts_level(path):
    study = json.loads(path.read_text())
    container = study.get('payload', study)
    document = container.get('document', container.get('reference_assembly', container))
    if path.stem.startswith('albarda-'):
        expected = 0.6344 if path.stem == 'albarda-m' else 0.3646
        assert frame_pitch(document) == pytest.approx(expected, abs=0.0001)
        return
    if study.get('kind') not in ('bakfiets', 'tandem'):
        assert abs(frame_pitch(document)) < MAX_STOCK_PITCH
    if study.get('kind') in ('bakfiets', 'tandem'):
        result = core.run('project.' + study['kind'], {'document': document, 'configuration': study['configuration']})
        pitch = (result['neutral']['ground_pitch_deg'] if study['kind'] == 'bakfiets'
                 else result['ground']['pitch_deg'])
        assert abs(pitch) < MAX_STOCK_PITCH
