"""A general declared member graph is independent from bicycle frame roles."""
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
from bikecraft.general_graph import graph_connectivity
from bikecraft.project_connectivity import query_project_connectivity
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/general-graph-study.json'
ROAD = ROOT / 'tests/fixtures/core_contract/v1/road.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_general_graph_has_no_fixed_frame_members_and_separate_datums():
    document = fixture()
    before = copy.deepcopy(document)
    report = graph_connectivity(document)
    assert document == before
    assert report['topology'] == 'graph' and report['status'] == 'nominal_connected'
    ids = {member['id'] for member in report['members']}
    assert ids == {'lower', 'upper', 'stay-left', 'stay-right', 'seat-left', 'seat-right'}
    assert not ids & {'seat_tube', 'head_tube', 'bb_shell', 'down_tube', 'top_tube'}
    assert all(member['cad_body'] is None and member['kind'] == 'declared_member'
               for member in report['members'])
    assert {datum['id'] for datum in report['datums']} == {'bb', 'head', 'rear'}
    assert not {datum['id'] for datum in report['datums']} & ids
    joint = next(row for row in report['declared_joints'] if row['id'] == 'knee')
    assert joint['members'] == ['lower', 'seat-left', 'seat-right', 'upper']
    assert joint['position_mm'] == [200, 0, 320]
    assert all(anchor['host_kind'] in ('datum', 'joint') for anchor in report['anchors'])
    assert all(anchor['host'] in ({'bb', 'head', 'rear'} |
                                  {row['id'] for row in report['declared_joints']})
               for anchor in report['anchors'])
    assert report['connections'] and all(edge['basis'].startswith('declared_joint:')
                                          for edge in report['connections'])
    assert report['abstract_datums'] == []


def test_general_graph_validation_rejects_bad_ids_and_anchors_atomically():
    cases = []
    duplicate = fixture(); duplicate['members'][0]['id'] = 'bb'; cases.append(duplicate)
    missing_datum = fixture(); missing_datum['members'][0]['start']['datum'] = 'missing'; cases.append(missing_datum)
    missing_joint = fixture(); missing_joint['members'][0]['end']['joint'] = 'missing'; cases.append(missing_joint)
    both = fixture(); both['members'][0]['start']['joint'] = 'knee'; cases.append(both)
    joint_both = fixture(); joint_both['joints'][0]['datum'] = 'bb'; cases.append(joint_both)
    same = fixture(); same['members'][0]['end'] = same['members'][0]['start']; cases.append(same)
    axes = fixture(); axes['datums'][0]['z_axis'] = [1, 0, 0]; cases.append(axes)
    for document in cases:
        before = copy.deepcopy(document)
        with pytest.raises(ValueError):
            graph_connectivity(document)
        assert document == before


@pytest.mark.asyncio
async def test_general_graph_cli_and_mcp_match_the_host_report(tmp_path):
    document = fixture()
    expected = query_project_connectivity({'document': document, 'kind': 'graph'})
    assert expected['kind'] == 'graph' and expected['state'] == 'available'
    assert expected['nominal_graph'] == expected['graph']
    source = tmp_path / 'graph.json'
    source.write_text(json.dumps(document))
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    for options in ([], ['--kind', 'graph']):
        output = subprocess.run([sys.executable, '-m', 'bikecraft.cli',
                                 'project-connectivity', str(source), *options],
                                env=env, text=True, capture_output=True)
        assert output.returncode == 0, output.stderr
        assert json.loads(output.stdout) == expected
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for arguments in ({'document': document}, {'document': document, 'kind': 'graph'}):
            reply = await session.call_tool('project_connectivity', arguments)
            assert not reply.isError and decode_result(reply) == expected


@pytest.mark.asyncio
async def test_general_graph_rejects_wrong_kind_and_overrides(tmp_path):
    document = fixture()
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    source = tmp_path / 'graph.json'
    source.write_text(json.dumps(document))
    output = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'project-connectivity',
                             str(source), '--kind', 'frame'], env=env, text=True, capture_output=True)
    assert output.returncode == 2 and 'does not match' in output.stderr
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('project_connectivity', {'document': document, 'kind': 'frame'})
        assert reply.isError and 'does not match' in reply.content[0].text


@pytest.mark.parametrize('overrides', [
    {'configuration': {}},
    {'configuration': None},
    {'configuration': 'not-an-object'},
    {'handlebar_deg': 0},
    {'handlebar_deg': None},
])
def test_graph_rejects_override_key_presence(overrides):
    envelope = native_runtime.execute({
        'contract_version': 1, 'operation': 'project.connectivity',
        'payload': {'kind': 'graph', 'document': fixture(), **overrides},
        'request_id': 'graph-overrides'})
    assert envelope['ok'] is False
    assert 'configuration or handlebar' in envelope['errors'][0]['message']


def test_existing_frame_connectivity_is_unchanged():
    road = json.loads(ROAD.read_text())
    frame = query_project_connectivity({'document': road, 'kind': 'frame'})
    assert frame['kind'] == 'frame' and frame['state'] == 'available'
    assert 'seat_tube' in {member['id'] for member in frame['graph']['members']}
