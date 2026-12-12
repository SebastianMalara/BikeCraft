import json
import os
from pathlib import Path
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.native_runtime import NativeCoreError, run
from bikecraft.project_wizard import wizard_action
from bikecraft.solidcraft import decode_result


def test_wizard_defaults_back_and_resume_leave_a_portable_draft():
    initial = wizard_action('start')
    assert initial['draft'] == {'wizard_version': 1, 'step': 'preset', 'answers': {}}
    assert initial['next_step'] == 'wheels' and initial['previous_step'] is None
    assert 'document' not in initial
    chosen = wizard_action('update', initial['draft'], {'preset': 'gravel'}, 'next')
    assert chosen['summary']['reach_mm'] == 395
    assert chosen['summary']['front_bsd_mm'] == 622
    wheel = wizard_action('update', chosen['draft'], {'wheel_format': '650b'}, 'next')
    back = wizard_action('update', wheel['draft'], move='back')
    assert back['draft']['step'] == 'wheels'
    assert back['draft']['answers']['wheel_format'] == '650b'
    assert wizard_action('resume', json.loads(json.dumps(back['draft']))) == back
    reset = wizard_action('update', back['draft'], {'wheel_format': None})
    assert reset['summary']['front_bsd_mm'] == 622
    assert 'wheel_format' not in reset['draft']['answers']


def test_wizard_refuses_invalid_geometry_and_premature_confirmation():
    draft = wizard_action('start')['draft']
    with pytest.raises(ValueError, match='review|Review'):
        wizard_action('confirm', draft)
    with pytest.raises(ValueError, match='Wizard version'):
        wizard_action('resume', {**draft, 'wizard_version': True})
    with pytest.raises(NativeCoreError):
        wizard_action('update', draft, {'reach_mm': 900}, 'next')
    assert wizard_action('resume', draft) == wizard_action('start')


@pytest.mark.asyncio
async def test_wizard_draft_crosses_mcp_boundary_and_confirms_same_document():
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'],
                                       env={**os.environ, 'PYTHONPATH': str(Path('src').resolve())})
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()

            async def call(action, **options):
                result = await session.call_tool('project_wizard', {'action': action, **options})
                assert not result.isError
                return decode_result(result)

            created = await call('start')
            from_studio = wizard_action('update', created['draft'], {'preset': 'gravel', 'name': 'Studio'},
                                        'next')
            resumed = await call('resume', draft=from_studio['draft'])
            assert resumed == from_studio
            wheels = await call('update', draft=resumed['draft'], answers={'wheel_format': '650b'},
                                move='next')
            reviewed = wizard_action('update', wheels['draft'], {'reach_mm': 405, 'stack_mm': 600}, 'next')
            confirmed = await call('confirm', draft=reviewed['draft'])
    assert confirmed == wizard_action('confirm', reviewed['draft'])
    project = run('document.normalize', {'document': json.loads(json.dumps(confirmed['document']))})['document']
    geometry = project['geometry']
    assert [geometry[key] for key in ('name', 'front_bsd', 'rear_bsd', 'reach', 'stack')] == [
        'Studio', 584, 584, 405, 600,
    ]


# --- Version 2: Studio bike wizard ---------------------------------------------------------

from bikecraft.project_wizard import topology_changes  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
AVATAR = {'thigh_mm': 460.0, 'shank_mm': 440.0, 'torso_mm': 500.0, 'upper_arm_mm': 320.0, 'forearm_mm': 300.0}
BODY = {'body_height_mm': 1780.0, 'body_inseam_mm': 840.0, 'body_torso_mm': 610.0, 'body_arm_mm': 640.0,
        'body_foot_mm': 272.0, 'body_provenance': 'self_measured'}
requires_core = pytest.mark.skipif(not Path(__import__('bikecraft.native_runtime', fromlist=['x']).binary_path()).is_file(),
                                   reason='Requires a local native core build')


@requires_core
def test_bike_wizard_walks_use_topology_rider_posture_review_without_a_document():
    start = wizard_action('start', version=2)
    assert start['draft'] == {'wizard_version': 2, 'step': 'use', 'answers': {}}
    assert start['steps'] == ['use', 'topology', 'rider', 'posture', 'review']
    assert start['summary']['use'] == 'gravel' and start['summary']['document_kind'] == 'frame'
    use = wizard_action('update', start['draft'], {'use': 'city', 'name': 'Città'}, 'next')
    assert use['draft']['step'] == 'topology' and use['summary']['topology'] == 'step-through'
    topology = wizard_action('update', use['draft'], {'topology': 'mixte'}, 'next')
    rider = wizard_action('update', topology['draft'], {**BODY, **AVATAR}, 'next')
    posture = wizard_action('update', rider['draft'], {'posture': 'upright'}, 'next')
    assert posture['draft']['step'] == 'review' and posture['next_step'] is None
    for step in (start, use, topology, rider, posture):
        assert 'document' not in step
    back = wizard_action('update', posture['draft'], move='back')
    assert back['draft']['step'] == 'posture' and back['draft']['answers']['posture'] == 'upright'
    assert wizard_action('resume', json.loads(json.dumps(posture['draft']))) == posture
    confirmed = wizard_action('confirm', posture['draft'])
    document = run('document.normalize', {'document': confirmed['document']})['document']
    assert document['frame']['geometry']['name'] == 'Città'
    assert document['frame']['geometry']['topology']['omit_top_tube'] is True
    assert 'seat_stay_drop' not in document['frame']['geometry']
    assert 'seat_stay_drop' not in document['frame']['evidence']
    rider = document['rider']
    assert {key: rider[key] for key in AVATAR} == AVATAR and rider['avatar_basis'] == 'entered'
    assert rider['body_measurements'] == {'protocol': 'bikecraft-body-v1', 'provenance': 'self_measured',
                                          'height_mm': 1780.0, 'inseam_mm': 840.0, 'torso_mm': 610.0,
                                          'arm_mm': 640.0, 'foot_mm': 272.0}
    # A declared posture is stored as a preference; it assigns no torso angle.
    assert rider['posture_preference'] == 'upright' and rider['torso_deg'] == 40.0
    assert confirmed['summary']['special_study'] is None


@requires_core
def test_bike_wizard_body_values_estimate_avatar_without_changing_frame_geometry():
    from bikecraft.rider import estimate_avatar_from_body
    plain = wizard_action('confirm', {'wizard_version': 2, 'step': 'review', 'answers': {'use': 'road'}})
    measured = wizard_action('confirm', {'wizard_version': 2, 'step': 'review', 'answers': {
        'use': 'road', 'body_inseam_mm': 900.0, 'body_provenance': 'fitter'}})
    assert 'assembly_version' not in plain['document'] and plain['summary']['rider_saved'] is False
    rider = measured['document']['rider']
    expected = estimate_avatar_from_body({'inseam_mm': 900.0})['values']
    assert rider['avatar_basis'] == 'profile_estimated' and measured['summary']['avatar_basis'] == 'profile_estimated'
    assert rider['thigh_mm'] == expected['thigh_mm'] and rider['shank_mm'] == expected['shank_mm']
    # Unmapped segments remain at mannequin example values.
    assert rider['torso_mm'] == 490.0 and rider['upper_arm_mm'] == 310.0 and rider['forearm_mm'] == 295.0
    assert rider['body_measurements'] == {'protocol': 'bikecraft-body-v1', 'provenance': 'fitter', 'inseam_mm': 900.0}
    assert 'posture_preference' not in rider and rider['torso_deg'] == 40.0
    assert measured['document']['frame']['geometry'] == plain['document']['geometry']
    assert measured['document']['seating'] is None and measured['document']['front_end'] is None
    assert measured['document']['drivetrain'] is None


@requires_core
def test_bike_wizard_preserves_prefill_provenance_and_manual_overrides():
    from bikecraft.rider import PREFILL_METHOD, estimate_body_from_height
    est = estimate_body_from_height(1756.0, 'male')
    confirmed = wizard_action('confirm', {'wizard_version': 2, 'step': 'review', 'answers': {
        'use': 'road', 'road_setup': 'equipped',
        'body_height_mm': 1756.0,
        'body_inseam_mm': 860.0,  # manual override
        'body_torso_mm': est['torso_mm'],
        'body_arm_mm': est['arm_mm'],
        'body_foot_mm': est['foot_mm'],
        'body_provenance': 'self_measured',
        'body_reference_group': 'male',
        'body_prefill_method': PREFILL_METHOD,
        'body_estimated_fields': ['torso_mm', 'arm_mm', 'foot_mm'],
    }})
    body = confirmed['document']['rider']['body_measurements']
    assert body['reference_group'] == 'male'
    assert body['prefill_method'] == PREFILL_METHOD
    assert body['estimated_fields'] == ['torso_mm', 'arm_mm', 'foot_mm']
    assert body['inseam_mm'] == 860.0
    assert confirmed['document']['rider']['avatar_basis'] == 'profile_estimated'
    with pytest.raises(ValueError, match='Estimated body fields'):
        wizard_action('update', wizard_action('start', version=2)['draft'], {
            'body_height_mm': 1756.0, 'body_inseam_mm': 845.0, 'body_provenance': 'self_measured',
            'body_estimated_fields': ['inseam_mm'],
        })


@requires_core
def test_bike_wizard_defaults_keep_a_frame_and_reset_restores_defaults():
    draft = wizard_action('update', wizard_action('start', version=2)['draft'], {'use': 'road'}, 'next')['draft']
    review = wizard_action('update', {**draft, 'step': 'review'})
    assert review['summary']['posture_preference'] is None and review['summary']['rider_saved'] is False
    document = wizard_action('confirm', review['draft'])['document']
    assert 'assembly_version' not in document and 'rider' not in document
    chosen = wizard_action('update', review['draft'], {'topology': 'branched'})
    assert chosen['summary']['topology'] == 'branched'
    reset = wizard_action('update', chosen['draft'], {'topology': None})
    assert reset['summary']['topology'] == 'diamond' and 'topology' not in reset['draft']['answers']


@requires_core
@pytest.mark.parametrize(('use', 'study', 'operation'), [('tandem', None, 'project.special_frame.resolve'),
                                                         ('long_john', None, 'project.special_frame.resolve'),
                                                         ('wheel_deck', None, 'project.special_frame.resolve')])
def test_bike_wizard_special_uses_skip_rider_and_hand_a_frame_to_the_real_study(use, study, operation):
    measured = wizard_action('update', wizard_action('start', version=2)['draft'], {**BODY, **AVATAR, 'posture': 'aero'})
    chosen = wizard_action('update', measured['draft'], {'use': use, 'topology': 'step-through'}, 'next')
    assert chosen['steps'] == ['use', 'topology', 'review']
    assert set(chosen['draft']['answers']) == {'use', 'topology'}
    review = wizard_action('update', chosen['draft'], move='next')
    assert review['draft']['step'] == 'review' and review['previous_step'] == 'topology'
    confirmed = wizard_action('confirm', review['draft'])
    assert confirmed['summary']['special_study'] == study
    assert 'assembly_version' not in confirmed['document']
    resolved = run(operation, {'document': confirmed['document']})
    assert resolved['configuration'] if study else resolved['geometry']['extra_tubes']
    with pytest.raises(ValueError, match='Tandem and long-john'):
        wizard_action('update', review['draft'], {'posture': 'upright'})


@requires_core
def test_bike_wizard_refuses_partial_avatar_missing_provenance_invalid_values_and_early_confirm():
    draft = wizard_action('start', version=2)['draft']
    with pytest.raises(ValueError, match='all five'):
        wizard_action('update', draft, {'thigh_mm': 460.0}, 'next')
    with pytest.raises(ValueError, match='who took'):
        wizard_action('update', draft, {'body_inseam_mm': 840.0})
    with pytest.raises(ValueError):
        wizard_action('update', draft, {'body_foot_mm': 40.0, 'body_provenance': 'self_measured'})
    with pytest.raises(ValueError):
        wizard_action('update', draft, {**AVATAR, 'thigh_mm': 20.0})
    with pytest.raises(ValueError):
        wizard_action('update', draft, {'use': 'folding'})
    with pytest.raises(ValueError, match='review|Review'):
        wizard_action('confirm', draft)
    with pytest.raises(ValueError, match='Wizard version'):
        wizard_action('resume', {**draft, 'wizard_version': True})
    assert wizard_action('resume', draft) == wizard_action('start', version=2)
    assert wizard_action('start')['draft']['wizard_version'] == 1


@pytest.mark.skipif(__import__('shutil').which('node') is None, reason='Node is required')
def test_bike_wizard_topologies_match_the_studio_preset_module(tmp_path):
    import subprocess
    road = ROOT / 'tests/fixtures/core_contract/v1/road.json'
    script = """
import fs from 'node:fs';
import {pathToFileURL} from 'node:url';
const [modulePath, documentPath] = process.argv.slice(1);
const {topologyPresetPayload} = await import(pathToFileURL(modulePath));
const document = JSON.parse(fs.readFileSync(documentPath, 'utf8'));
const ids = ['diamond', 'step-through', 'mixte', 'branched'];
process.stdout.write(JSON.stringify(Object.fromEntries(ids.map(id => [id, topologyPresetPayload(document, id).changes.topology]))));
"""
    result = subprocess.run(['node', '--input-type=module', '-e', script,
                             str(ROOT / 'src/bikecraft/studio_assets/topology-presets.js'), str(road)],
                            check=True, capture_output=True, text=True, timeout=30)
    for choice, expected in json.loads(result.stdout).items():
        assert topology_changes(choice) == expected, choice


@requires_core
@pytest.mark.parametrize('wheel', ['406', '451'])
def test_bike_wizard_minivelo_sets_small_wheels_on_a_rigid_frame(wheel):
    draft = wizard_action('start', version=2)['draft']
    chosen = wizard_action('update', draft, {'use': 'minivelo', 'wheel_format': wheel}, 'next')
    assert chosen['summary']['front_bsd_mm'] == chosen['summary']['rear_bsd_mm'] == float(wheel)
    assert chosen['steps'] == ['use', 'topology', 'rider', 'posture', 'review']
    document = wizard_action('confirm', {**chosen['draft'], 'step': 'review'})['document']
    assert document['geometry']['front_bsd'] == document['geometry']['rear_bsd'] == float(wheel)
    assert 'folding' not in json.dumps(document)
    run('frame.solve', {'document': document})
    default = wizard_action('update', draft, {'use': 'minivelo'})
    assert default['summary']['wheel_format'] == '406' and default['summary']['front_bsd_mm'] == 406
    away = wizard_action('update', chosen['draft'], {'use': 'road'})
    assert 'wheel_format' not in away['draft']['answers'] and away['summary']['front_bsd_mm'] == 622
    with pytest.raises(ValueError, match='only for a minivelo'):
        wizard_action('update', away['draft'], {'wheel_format': '451'})


@requires_core
def test_bike_wizard_lists_unmodelled_uses_only_as_unavailable():
    from bikecraft.project_wizard import USES, UNAVAILABLE_USES, WHEEL_BSD
    assert set(UNAVAILABLE_USES) == {'folding','beam','power_unit','seatless','free_graph'} and not set(UNAVAILABLE_USES) & set(USES)
    assert WHEEL_BSD['406'] == 406 and WHEEL_BSD['451'] == 451
    for use in UNAVAILABLE_USES:
        with pytest.raises(ValueError):
            wizard_action('update', wizard_action('start', version=2)['draft'], {'use': use})
    with pytest.raises(ValueError):
        wizard_action('update', wizard_action('start')['draft'], {'wheel_format': '406'})


@requires_core
@pytest.mark.asyncio
@pytest.mark.parametrize('answers', [
    {'use': 'minivelo', 'wheel_format': '451'},
    {'use': 'road', 'road_setup': 'equipped'},
])
async def test_bike_wizard_draft_crosses_mcp_boundary(answers):
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'],
                                       env={**os.environ, 'PYTHONPATH': str(Path('src').resolve())})
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()

            async def call(action, **options):
                result = await session.call_tool('project_wizard', {'action': action, **options})
                assert not result.isError
                return decode_result(result)

            started = await call('start', version=2)
            assert started == wizard_action('start', version=2)
            studio = wizard_action('update', started['draft'], answers, 'next')
            resumed = await call('resume', draft=studio['draft'])
            assert resumed == studio
            review = {**resumed['draft'], 'step': 'review'}
            confirmed = await call('confirm', draft=review)
    assert confirmed == wizard_action('confirm', review)
    if answers['use'] == 'minivelo':
        assert confirmed['document']['geometry']['front_bsd'] == 451
    else:
        assert confirmed['summary']['road_setup'] == 'equipped'
        assert all(confirmed['document'][key] for key in ('front_end', 'seating', 'drivetrain'))


def test_road_starter_matches_existing_mounts_and_keeps_frame_only_available():
    from bikecraft import native_runtime

    start = wizard_action('start', version=2)['draft']
    road = wizard_action('update', start, {'use': 'road', 'road_setup': 'equipped'}, 'next')['draft']
    review = {**road, 'step': 'review'}
    equipped = wizard_action('confirm', review)
    frame = wizard_action('confirm', {**review, 'answers': {'use': 'road', 'road_setup': 'frame'}})
    assert equipped['summary']['document_kind'] == 'assembly'
    assert equipped['summary']['rider_saved'] is False
    assert frame['summary']['document_kind'] == 'frame'
    expected = frame['document']
    for operation in ('assembly.front_end', 'assembly.seating', 'assembly.drivetrain'):
        expected = native_runtime.run(operation, {'document': expected})['document']
    assert equipped['document'] == expected

    changed = wizard_action('update', road, {'use': 'gravel'})
    assert 'road_setup' not in changed['draft']['answers']
    with pytest.raises(ValueError):
        wizard_action('update', start, {'use': 'gravel', 'road_setup': 'equipped'})


@requires_core
def test_assisted_body_wizard_preserves_v2_without_changing_the_bike():
    answers = {'use': 'road', 'body_provenance': 'self_measured',
               'body_thigh_mm': 426, 'body_shank_mm': 402, 'body_leg_provenance': 'assisted',
               'body_shoulder_width_mm': 390, 'body_shoulder_provenance': 'fitter'}
    confirmed = wizard_action('confirm', {'wizard_version': 2, 'step': 'review', 'answers': answers})
    rider = confirmed['document']['rider']
    assert confirmed['summary']['body_protocol'] == 'bikecraft-body-v2'
    assert rider['thigh_mm'] == 426 and rider['shank_mm'] == 402
    assert rider['body_measurements']['leg_provenance'] == 'assisted'
    assert rider['body_measurements']['shoulder_provenance'] == 'fitter'
