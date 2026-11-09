"""A declared joint between two custom members is a nominal graph witness."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/custom-joint-frame-study.json'
DATUM_FIXTURE = ROOT / 'examples/datum-joint-single-member-study.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_custom_joint_frame_solve_and_connectivity_are_explicit():
    document = fixture()
    before = copy.deepcopy(document)
    solved = native_runtime.run('frame.solve', {'document': document})
    assert document == before and len(solved['extra_tubes']) == 3
    graph = native_runtime.run('frame.connectivity', {'document': document})
    assert document == before and graph['status'] == 'nominal_connected'
    joint_links = [edge for edge in graph['connections']
                   if 'joint:knee' in edge['basis']]
    assert {(edge['a'], edge['b']) for edge in joint_links} >= {
        ('extra_tube_beam-base', 'extra_tube_brace'),
        ('extra_tube_beam-base', 'extra_tube_cross'),
    }
    assert all(edge['basis'].startswith(('declared_hosted_joint:',
                                         'declared_nominal_joint:'))
               for edge in joint_links)

    projected = native_runtime.run('project.connectivity', {'kind': 'frame',
                                                            'document': document})
    assert projected['graph'] == graph
    common = projected['nominal_graph']
    assert common['topology'] == 'frame'
    joint = next(row for row in common['declared_joints'] if row['id'] == 'joint:knee')
    assert joint['basis'] == 'declared_joint'
    assert set(joint['members']) == {'extra_tube_beam-base', 'extra_tube_brace',
                                     'extra_tube_cross'}
    assert joint['host'] == {'member': 'extra_tube_beam-base', 'fraction': .5}
    member_ids = {member['id'] for member in common['members']}
    assert set(joint['members']) <= member_ids
    assert all(member['kind'] == 'physical' for member in common['members'])
    assert not any(row['id'].startswith('joint:') for row in common['members'])


@pytest.mark.asyncio
async def test_custom_joint_frame_cli_and_mcp_keep_the_same_graph(tmp_path):
    document = fixture()
    before = FIXTURE.read_text()
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    source = tmp_path / 'custom-joint.json'
    source.write_text(json.dumps(document))
    expected = native_runtime.run('project.connectivity', {'kind': 'frame',
                                                           'document': document})
    cli = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'project-connectivity',
         str(source), '--kind', 'frame'], env=env, text=True))
    assert cli == expected and cli['graph']['status'] == 'nominal_connected'
    params = StdioServerParameters(command=sys.executable,
                                   args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('project_connectivity', {
            'kind': 'frame', 'document': document})
        assert not reply.isError and decode_result(reply) == expected
    assert FIXTURE.read_text() == before

def _expected_declared_joints(graph):
    expected = {}
    for edge in graph['connections']:
        basis = edge['basis']
        joint = None
        for prefix in ('declared_hosted_joint:', 'declared_nominal_joint:'):
            if basis.startswith(prefix):
                joint = basis.removeprefix(prefix).removeprefix('joint:')
        if joint is None:
            continue
        row = expected.setdefault(joint, {'id': 'joint:' + joint,
                                          'basis': 'declared_joint', 'members': []})
        for member in (edge['a'], edge['b']):
            if member not in row['members']:
                row['members'].append(member)
    for anchor in graph['anchors']:
        host = anchor.get('host', '')
        if not host.startswith('joint:'):
            continue
        joint = host.removeprefix('joint:')
        row = expected.setdefault(joint, {'id': 'joint:' + joint,
                                          'basis': 'declared_joint', 'members': []})
        member = anchor['member']
        if member not in row['members']:
            row['members'].append(member)
        if 'joint_host' in anchor:
            tube = anchor['joint_host']['tube']
            known = {member['id'] for member in graph['members']}
            if tube not in known:
                tube = 'extra_tube_' + tube
            row['host'] = {'member': tube,
                           'fraction': anchor['joint_host']['fraction']}
        elif 'joint_reference' in anchor:
            row['reference'] = anchor['joint_reference']
            row['position_offset_mm'] = anchor['joint_offset_mm']
    return sorted(expected.values(), key=lambda row: row['id'])


def test_native_declared_joints_match_the_source_graph_and_are_deduplicated():
    document = fixture()
    graph = native_runtime.run('frame.connectivity', {'document': document})
    projected = native_runtime.run('project.connectivity', {'kind': 'frame',
                                                            'document': document})
    common = projected['nominal_graph']
    assert set(projected) == {'kind', 'state', 'graph', 'nominal_graph'}
    assert projected['graph'] == graph
    assert common['declared_joints'] == _expected_declared_joints(graph)
    joint = next(row for row in common['declared_joints'] if row['id'] == 'joint:knee')
    assert len(joint['members']) == len(set(joint['members'])) == 3


def test_datum_relative_joint_with_one_anchor_member_has_no_edge():
    document = json.loads(DATUM_FIXTURE.read_text())
    solved = native_runtime.run('frame.solve', {'document': document})
    assert len(solved['extra_tubes']) == 1
    graph = native_runtime.run('frame.connectivity', {'document': document})
    assert not any('joint:node' in (edge['a'], edge['b'], edge['basis'])
                   for edge in graph['connections'])
    common = native_runtime.run('project.connectivity', {
        'kind': 'frame', 'document': document})['nominal_graph']
    joint = next(row for row in common['declared_joints'] if row['id'] == 'joint:node')
    assert joint == {'id': 'joint:node', 'basis': 'declared_joint',
                     'members': ['extra_tube_brace'], 'reference': 'bb',
                     'position_offset_mm': [180.0, 0.0, 320.0]}
    assert not any(row['id'] == 'joint:node' for row in common['members'])
    assert not any('joint:node' in (edge['a'], edge['b'])
                   for edge in common['connections'])
