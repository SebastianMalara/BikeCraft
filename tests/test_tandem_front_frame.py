"""The tandem graph carries the resolved nominal front frame, not an invented one."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import native_runtime
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.solidcraft import compile_tandem
from bikecraft.tandem_document import load_tandem_document

ROAD = Path('tests/fixtures/core_contract/v1/road.json')
STEP = Path('examples/step-through-study.json')
SAVED = Path('examples/tandem-step-through-study-document.json')
# Studio-facing CAD names for the shared front-frame proxies.
SHARED = ['BB_shell_PROXY', 'Bent_seat_tube_PROXY']
REAR_PROXIES = {'chain_left', 'chain_drive', 'seat_left', 'seat_drive'}


def tandem(document):
    return native_runtime.run('project.tandem', {'document': document, 'configuration': {}})


def diamond_with_extra():
    document = json.loads(STEP.read_text())
    document['topology']['omit_top_tube'] = False
    return document


def cad_bodies(document, solved_graph):
    plan = compile_tandem(document, {})
    return {c['params']['body_name'] for c in plan['commands']
            if c['command'].startswith('solid.') and 'body_name' in c['params']}


def front_cad_names(graph):
    return {m['cad_body'] for m in graph['front_frame']['members']}


@pytest.mark.parametrize('document', [json.loads(ROAD.read_text()), json.loads(STEP.read_text()),
                                      diamond_with_extra()], ids=['diamond', 'step-through', 'diamond-extra'])
def test_front_frame_matches_standalone_graph_and_cad_membership(document):
    graph = tandem(document)['frame_connectivity']
    front = graph['front_frame']
    standalone = native_runtime.run('frame.connectivity', {'document': document})
    # Same graph as the ordinary frame query, minus the replaced rear-stay proxies.
    assert {m['id'] for m in standalone['members']} - {m['id'] for m in front['members']} == REAR_PROXIES
    assert front['connections'] == [c for c in standalone['connections']
                                    if not REAR_PROXIES & {c['a'], c['b']}]
    assert front['status'] == 'nominal_connected' and len(front['components']) == 1
    assert front['anchors'] == [a for a in standalone['anchors'] if a['member'] not in REAR_PROXIES]
    assert graph['front_frame_shared_cad_bodies'] == SHARED
    # Every front member is a solid of the tandem CAD plan, and no other
    # frame member appears; the tandem-only bodies come from the station graph.
    bodies = cad_bodies(document, graph)
    tandem_only = {name for name in graph['members'] if name.startswith('tandem_')}
    assert front_cad_names(graph) | tandem_only == bodies
    assert set(SHARED) <= front_cad_names(graph)


def test_step_through_has_no_phantom_top_tube():
    graph = tandem(json.loads(STEP.read_text()))['frame_connectivity']
    ids = {m['id'] for m in graph['front_frame']['members']}
    assert ids == {'bb_shell', 'seat_tube', 'head_tube', 'down_tube', 'extra_tube_traverso-basso'}
    assert not any('top_tube' in link[key] for link in graph['front_frame']['connections']
                   for key in ('a', 'b'))
    assert not any(m['cad_body'] == 'top_tube' for m in graph['front_frame']['members'])


def test_saved_study_and_freecad_membership_agree():
    raw = json.loads(SAVED.read_text())
    study, solved = load_tandem_document(raw)
    graph = solved['frame_connectivity']
    freecad = {body['name'] for body in make_freecad_plan(raw)['bodies']}
    aliases = {'BB_shell_PROXY': 'bb_shell', 'Bent_seat_tube_PROXY': 'seat_tube',
               'Head_tube_PROXY': 'head_tube', 'extra_tube_traverso-basso': 'extra_tube_traverso_basso'}
    expected = {aliases.get(name, name) for name in front_cad_names(graph)} | {
        n for n in graph['members'] if n.startswith('tandem_')}
    assert freecad == expected


def test_diamond_extra_tube_is_linked_only_to_declared_hosts():
    graph = tandem(diamond_with_extra())['frame_connectivity']['front_frame']
    extra = [c for c in graph['connections'] if 'extra_tube_traverso-basso' in (c['a'], c['b'])]
    assert {c['basis'] for c in extra} == {'declared_attachment'}
    assert {c['a'] if c['b'].startswith('extra') else c['b'] for c in extra} == {'seat_tube', 'down_tube'}
    assert {'top_tube', 'down_tube', 'seat_tube', 'head_tube', 'bb_shell'} <= {m['id'] for m in graph['members']}
    # Anchors stay abstract/declared: the rear axle is never a front-frame host.
    assert all(a['host'] != 'rear_axle' for a in graph['anchors'])


@pytest.mark.parametrize('edit', ['rear_axle_host', 'omit_top_no_extra'])
def test_unsupported_fronts_stay_unavailable_without_graph(edit):
    document = json.loads(STEP.read_text())
    if edit == 'rear_axle_host':
        document['topology']['extra_tubes'][0]['end']['tube'] = 'rear_axle'
    else:
        document['topology']['extra_tubes'] = []
    before = copy.deepcopy(document)
    assert tandem(document)['frame_connectivity'] is None
    assert document == before


@pytest.mark.parametrize('host', ['joint:unsupported', 'traverso-basso', 'top_tube'])
def test_invalid_hosts_are_refused_by_the_core(host):
    document = json.loads(STEP.read_text())
    document['topology']['extra_tubes'][0]['end']['tube'] = host
    with pytest.raises(Exception):
        tandem(document)


@pytest.mark.asyncio
async def test_cli_and_mcp_return_the_same_front_frame():
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    document = json.loads(STEP.read_text())
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'tandem', str(STEP)], env=env, text=True))
    assert cli['frame_connectivity']['front_frame'] == tandem(document)['frame_connectivity']['front_frame']
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        result = await session.call_tool('project_tandem', {'document': document, 'configuration': {}})
        assert not result.isError and decode_result(result) == cli
        saved = json.loads(SAVED.read_text())
        projected = await session.call_tool('project_connectivity', {'document': saved})
        assert not projected.isError
        assert decode_result(projected)['graph']['front_frame'] == cli['frame_connectivity']['front_frame']
