"""The bakfiets graph also carries the resolved nominal base frame."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import native_runtime
from bikecraft.bakfiets_document import load_bakfiets_document
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.solidcraft import compile_bakfiets

ROAD = Path('tests/fixtures/core_contract/v1/road.json')
STEP = Path('examples/step-through-study.json')
CONFIG = Path('examples/bakfiets-long-john-study.json')
SAVED = Path('examples/bakfiets-study-document.json')
BUCKET = Path('examples/bakfiets-bucket-study-document.json')
# Studio-facing CAD name of the one body shared by the base frame and the
# fixed two-steerer subgraph.
SHARED = ['Head_tube_PROXY']
FIXED = {'Head_tube_PROXY', 'bakfiets_front_head', 'bakfiets_upper_boom', 'bakfiets_lower_boom'}
STUDY_TUBES = {'bakfiets_' + role for role in
               ('front_head', 'upper_boom', 'lower_boom', 'input_arm', 'output_arm', 'tie_rod',
                'fork_proxy')}
# The FreeCAD backend names frame bodies after member ids, not CAD proxies.
FREECAD_ALIASES = {'BB_shell_PROXY': 'bb_shell', 'Bent_seat_tube_PROXY': 'seat_tube',
                   'Head_tube_PROXY': 'head_tube', 'Left_chainstay_PROXY': 'chainstay_left',
                   'Drive_chainstay_PROXY': 'chainstay_drive', 'Left_seatstay_PROXY': 'seatstay_left',
                   'Drive_seatstay_PROXY': 'seatstay_drive',
                   'extra_tube_traverso_basso': 'extra_traverso-basso'}


def bakfiets(document, configuration, angle=32):
    return native_runtime.run('project.bakfiets', {'document': document, 'configuration': configuration,
                                                   'handlebar_deg': angle})


def diamond():
    document = json.loads(ROAD.read_text())
    return document, {'front_head_angle_deg': document['geometry']['head_angle']}, 0


def step_through():
    return json.loads(STEP.read_text()), json.loads(CONFIG.read_text()), 32


def base_cad_names(graph):
    return {m['cad_body'] for m in graph['base_frame']['members']}


def plan_bodies(plan):
    return {c['params']['body_name'] for c in plan['commands']
            if c['command'].startswith('solid.') and 'body_name' in c['params']}


@pytest.mark.parametrize('document,configuration,angle', [diamond(), step_through()],
                         ids=['diamond', 'step-through'])
def test_base_frame_matches_standalone_graph_and_solidcraft_membership(document, configuration, angle):
    graph = bakfiets(document, configuration, angle)['frame_connectivity']
    # The pre-existing fixed subgraph is untouched; the extension is additive.
    assert set(graph) == {'basis', 'anchors_mm', 'members', 'base_frame', 'base_frame_shared_cad_bodies'}
    assert graph['basis'] == 'shared_nominal_centerline_datum'
    assert set(graph['members']) == FIXED
    assert set(graph['anchors_mm']) == {'middle_bottom', 'middle_top', 'front_bottom', 'front_top'}
    assert graph['base_frame_shared_cad_bodies'] == SHARED
    # The whole base bicycle stays in the cargo, so the additive graph is the
    # full standalone report, not a subset: same code as frame.connectivity.
    base = graph['base_frame']
    assert base == native_runtime.run('frame.connectivity', {'document': document})
    assert base['status'] == 'nominal_connected' and len(base['components']) == 1
    # CAD membership: plan bodies are exactly the base-frame bodies plus the
    # seven study tubes; the shared body exists on both sides.
    bodies = plan_bodies(compile_bakfiets(document, configuration, angle))
    assert base_cad_names(graph) | STUDY_TUBES == bodies
    assert set(SHARED) <= base_cad_names(graph)


def test_step_through_base_frame_has_no_phantom_top_tube():
    document, configuration, angle = step_through()
    base = bakfiets(document, configuration, angle)['frame_connectivity']['base_frame']
    ids = {m['id'] for m in base['members']}
    assert ids == {'bb_shell', 'seat_tube', 'head_tube', 'down_tube', 'extra_tube_traverso-basso',
                   'chain_left', 'chain_drive', 'seat_left', 'seat_drive'}
    assert not any('top_tube' in link[key] for link in base['connections'] for key in ('a', 'b'))
    assert not any(m['cad_body'] == 'top_tube' for m in base['members'])


def test_base_frame_is_available_even_when_the_pose_is_unreachable():
    document, configuration, _ = diamond()
    result = bakfiets(document, {**configuration, 'handlebar_arm_mm': 150, 'fork_arm_mm': 25}, 65)
    assert result['state'] == 'unreachable' and result['pose'] is None
    graph = result['frame_connectivity']
    assert set(graph['members']) == FIXED
    assert graph['base_frame'] == native_runtime.run('frame.connectivity', {'document': document})


def test_saved_bucket_document_keeps_bucket_and_linkage_out_of_the_graph():
    raw = json.loads(BUCKET.read_text())
    _, solved = load_bakfiets_document(raw)
    graph = solved['frame_connectivity']
    assert set(graph['members']) == FIXED
    assert graph['base_frame'] == native_runtime.run('frame.connectivity', {'document': raw['document']})
    # No invented members or joints for the bucket or the tie rod, anywhere.
    assert 'bucket' not in json.dumps(graph) and 'tie_rod' not in json.dumps(graph['base_frame'])
    # The bucket is only an extra CAD body; the rest of the plan is unchanged.
    bodies = plan_bodies(compile_bakfiets(raw['document'], raw['configuration'], 32, raw['bucket_wall_mm']))
    assert bodies == base_cad_names(graph) | STUDY_TUBES | {'bakfiets_bucket'}
    # The saved study flows through the generic native connectivity query.
    payload = {key: raw[key] for key in ('document', 'configuration', 'handlebar_deg')}
    projected = native_runtime.run('project.connectivity', {'kind': 'bakfiets', **payload})
    assert projected['kind'] == 'bakfiets' and projected['state'] == 'available'
    assert projected['graph'] == graph
    assert projected['nominal_graph']['topology'] == 'bakfiets'


def test_supported_extra_tube_hosts_are_declared_attachments():
    document, configuration, angle = step_through()
    base = bakfiets(document, configuration, angle)['frame_connectivity']['base_frame']
    links = [c for c in base['connections'] if 'extra_tube_traverso-basso' in (c['a'], c['b'])]
    assert {c['basis'] for c in links} == {'declared_attachment'}
    assert {c['a'] if c['b'].startswith('extra') else c['b'] for c in links} == {'seat_tube', 'down_tube'}
    anchors = [a for a in base['anchors'] if a['member'] == 'extra_tube_traverso-basso']
    assert [(a['endpoint'], a['host'], a['host_kind']) for a in anchors] == [
        ('end', 'down_tube', 'modeled_member'), ('start', 'seat_tube', 'modeled_member')]


def test_abstract_rear_axle_host_stays_a_datum_without_a_link():
    document, configuration, angle = step_through()
    document['topology']['extra_tubes'][0]['end']['tube'] = 'rear_axle'
    base = bakfiets(document, configuration, angle)['frame_connectivity']['base_frame']
    anchors = [a for a in base['anchors'] if a['member'] == 'extra_tube_traverso-basso']
    assert [(a['endpoint'], a['host'], a['host_kind']) for a in anchors] == [
        ('end', 'rear_axle', 'abstract_datum'), ('start', 'seat_tube', 'modeled_member')]
    links = [c for c in base['connections'] if 'extra_tube_traverso-basso' in (c['a'], c['b'])]
    assert links == [{'a': 'extra_tube_traverso-basso', 'b': 'seat_tube', 'basis': 'declared_attachment'}]


@pytest.mark.parametrize('host', ['joint:missing', 'top_tube', 'traverso-basso'])
def test_invalid_extra_tube_hosts_are_refused_by_the_core(host):
    document, configuration, angle = step_through()
    document['topology']['extra_tubes'][0]['end']['tube'] = host
    before = copy.deepcopy(document)
    with pytest.raises(Exception):
        bakfiets(document, configuration, angle)
    assert document == before


def test_saved_study_freecad_membership_agrees():
    raw = json.loads(SAVED.read_text())
    _, solved = load_bakfiets_document(raw)
    graph = solved['frame_connectivity']
    bodies = {body['name'] for body in make_freecad_plan(raw)['bodies']}
    assert bodies == {FREECAD_ALIASES.get(name, name) for name in base_cad_names(graph)} | STUDY_TUBES


@pytest.mark.asyncio
async def test_cli_and_mcp_return_the_same_base_frame():
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    document, configuration, angle = step_through()
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'bakfiets', str(STEP), '--configuration', str(CONFIG),
         '--angle-deg', str(angle)], env=env, text=True))
    graph = bakfiets(document, configuration, angle)['frame_connectivity']
    assert cli['frame_connectivity'] == graph
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        result = await session.call_tool('project_bakfiets', {'document': document, 'configuration': configuration,
                                                              'handlebar_deg': angle})
        assert not result.isError and decode_result(result) == cli
        saved = json.loads(BUCKET.read_text())
        projected = await session.call_tool('project_connectivity', {'document': saved})
        assert not projected.isError and decode_result(projected)['graph'] == graph
