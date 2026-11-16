"""Wizard longtails are connected saved projects, not detached deck studies."""
import copy
import json
import math
from pathlib import Path

import pytest

from bikecraft.assembly import load_project
from bikecraft.native_runtime import NativeCoreError, preview, run
from bikecraft.project_wizard import wizard_action


def make(topology='diamond', **inputs):
    return wizard_action('confirm', {'wizard_version': 2, 'step': 'review', 'answers': {
        'use': 'longtail', 'topology': topology, 'longtail': inputs}})


def test_longtail_project_members_and_roundtrip():
    result = make()
    document = result['document']
    assert document == json.loads(Path('examples/longtail-wizard-project.json').read_text())
    spec = document['geometry']
    assert spec['front_bsd'] == 559 and spec['rear_bsd'] == 406
    assert spec['longtail']['deck_length_mm'] == 800
    assert result['summary']['special_study'] is None
    assert result['summary']['longtail']['clearance_mm'] == pytest.approx(19.004126715)
    normalized = run('document.normalize', {'document': json.loads(json.dumps(document))})['document']
    assert normalized == document
    assert load_project(document).model_dump(mode='json') == document
    solved = run('frame.solve', {'document': document})
    rear = solved['points']['rear_axle']
    tubes = {t['id']: t for t in solved['extra_tubes']}
    assert len(tubes) == 6 and len(spec['topology']['joints']) == 4
    # Independent expected coordinates for all four deck corners.
    for side, sign in [('left', 1), ('drive', -1)]:
        rail = tubes['longtail-rail-' + side]
        for endpoint, x in [('start', rear[0] + 515), ('end', rear[0] + 515 - 800)]:
            assert rail[endpoint] == pytest.approx([x, sign * 75, rear[2] + 297 - 12.5])
        brace = tubes['longtail-brace-' + side]
        stay = solved['rear_triangle']['stays']['chain_' + side]
        assert brace['start'] == pytest.approx([a + .8 * (b-a) for a,b in zip(stay['start_mm'], stay['end_mm'])])
        assert brace['end'] == pytest.approx([a + .65 * (b-a) for a,b in zip(rail['start'], rail['end'])])
    axes = [tuple(tuple(t[end]) for end in ['start','end']) for t in tubes.values()]
    assert len(set(tuple(sorted(axis)) for axis in axes)) == 6
    assert all(t['length_mm'] > 1 and math.isfinite(t['length_mm']) for t in tubes.values())
    graph = run('frame.connectivity', {'document': document})
    assert graph['status'] == 'nominal_connected' and len(graph['components']) == 1
    assert all(s['start_host'] and s['end_on_dropout'] for s in spec['rear_triangle']['stays'].values())
    svg = preview(document)['svg']
    assert all(member in svg for member in tubes), 'Active project drawing contains every tail member'


@pytest.mark.parametrize('topology', ['diamond', 'step-through', 'mixte', 'branched'])
def test_longtail_wizard_variants(topology):
    result = make(topology)
    document = result['document']
    assert run('frame.connectivity', {'document': document})['status'] == 'nominal_connected'
    assert len(document['geometry']['topology']['extra_tubes']) == (6 if topology in ['diamond','step-through'] else 8)
    assert run('document.normalize', {'document': document})['document'] == document


def test_longtail_parameters_regenerate_and_survive_rider_promotion():
    result = make(deck_length_mm=900., deck_width_mm=200., deck_top_from_axle_mm=330., load_height_mm=400.)
    assert result['document']['geometry']['longtail']['deck_length_mm'] == 900
    draft = {'wizard_version': 2, 'step': 'review', 'answers': {
        'use': 'longtail', 'longtail': {'deck_length_mm': 900.}, 'posture': 'upright'}}
    assembled = wizard_action('confirm', draft)['document']
    assert assembled['frame']['geometry']['longtail']['deck_length_mm'] == 900
    assert load_project(assembled).model_dump(mode='json') == assembled
    assert run('assembly.solve', {'document': assembled})


@pytest.mark.parametrize('patch', [{'deck_length_mm':100.}, {'deck_top_from_axle_mm':150.},
                                {'deck_front_from_axle_mm':900., 'deck_length_mm':1500.},
                                {'deck_thickness_mm':5.}, {'unknown_field':1.}])
def test_longtail_refuses_invalid_projects_without_mutating_source(patch):
    document = make()['document']
    before = copy.deepcopy(document)
    with pytest.raises((NativeCoreError, ValueError)):
        run('project.longtail.apply', {'document': document, 'configuration': patch})
    assert document == before


def test_longtail_declaration_cannot_be_saved_without_its_members():
    document = make()['document']
    for changed in ['member', 'configuration', 'dropout']:
        bad = copy.deepcopy(document)
        if changed == 'member': bad['geometry']['topology']['extra_tubes'].pop()
        elif changed == 'configuration': bad['geometry']['longtail']['deck_length_mm'] += 50
        else: bad['geometry']['rear_triangle']['stays']['chain_left']['end_on_dropout'] = False
        with pytest.raises(NativeCoreError): run('document.normalize', {'document': bad})
    assert run('document.normalize', {'document': document})['document'] == document


def test_longtail_wizard_draft_resume_and_switching_use():
    initial = wizard_action('start', version=2)
    chosen = wizard_action('update', initial['draft'], {'use':'longtail','longtail':{'deck_length_mm':900.}}, 'next')
    assert wizard_action('resume', json.loads(json.dumps(chosen['draft']))) == chosen
    switched = wizard_action('update', chosen['draft'], {'use':'road'})
    assert 'longtail' not in switched['draft']['answers']
    assert 'longtail' not in switched['summary'] and 'longtail' not in switched['summary'].get('inputs', {})


def test_saved_longtail_requires_numeric_configuration_in_both_loaders():
    document = make()['document']
    document['geometry']['longtail']['deck_length_mm'] = True
    with pytest.raises(ValueError): load_project(document)
    with pytest.raises(NativeCoreError): run('document.normalize', {'document': document})
