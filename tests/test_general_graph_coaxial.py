"""Declared coaxial butt joints are geometric faces, not welds."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.freecad_plan import make_freecad_plan
from bikecraft import native_runtime
from bikecraft.general_graph import graph_connectivity
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/general-graph-coaxial-joint-study.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_coaxial_butt_reports_matching_annular_contact_without_physical_claims():
    document = fixture()
    before = copy.deepcopy(document)
    assert document == before
    report = native_runtime.run('project.connectivity', {
        'kind': 'graph', 'document': document})['graph']
    assert report['status'] == 'nominal_connected'
    splice = next(row for row in report['declared_joints'] if row['id'] == 'splice')
    assert splice['type'] == 'coaxial_butt'
    assert splice['members'] == ['boom-front', 'boom-rear']
    contact = splice['contact']
    assert contact['kind'] == 'annular_butt'
    assert contact['status'] == 'declared_nominal_contact'
    assert contact['outer_diameter_mm'] == 40
    assert contact['inner_diameter_mm'] == pytest.approx(37.6)
    assert contact['annular_area_mm2'] == pytest.approx(
        3.141592653589793 * (20 ** 2 - 18.8 ** 2))
    assert contact['position_mm'] == [400, 0, 0]
    assert 'no weld' in contact['note']
    nominal = next(row for row in report['declared_joints'] if row['id'] == 'crown')
    assert nominal['type'] == 'nominal' and nominal['contact'] is None
    assert {datum['id'] for datum in report['datums']} == {'rear', 'front'}
    rear = next(member for member in report['members'] if member['id'] == 'boom-rear')
    assert rear['start_mm'] == [0, 0, 0] and rear['end_mm'] == [400, 0, 0]


def test_coaxial_butt_rejects_incompatible_member_geometry():
    cases = []
    section = fixture()
    next(m for m in section['members'] if m['id'] == 'boom-front')['diameter_mm'] = 42
    cases.append(section)
    wall = fixture()
    next(m for m in wall['members'] if m['id'] == 'boom-front')['wall_mm'] = 1.4
    cases.append(wall)
    same_direction = fixture()
    next(m for m in same_direction['members'] if m['id'] == 'boom-rear').update(
        start={'joint': 'splice'}, end={'datum': 'front'})
    cases.append(same_direction)
    not_at_joint = fixture()
    next(m for m in not_at_joint['members'] if m['id'] == 'boom-rear')['end'] = {'datum': 'front'}
    cases.append(not_at_joint)
    missing_pair = fixture()
    missing_pair['joints'][0]['members'] = ['boom-rear']
    cases.append(missing_pair)
    for document in cases:
        before = copy.deepcopy(document)
        with pytest.raises(ValueError):
            graph_connectivity(document)
        assert document == before


@pytest.mark.asyncio
async def test_coaxial_fixture_cli_and_mcp_use_the_same_report(tmp_path):
    document = fixture()
    expected = graph_connectivity(document)
    source = tmp_path / 'coaxial.json'
    source.write_text(json.dumps(document))
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    output = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'project-connectivity',
                             str(source), '--kind', 'graph'], env=env, text=True, capture_output=True)
    assert output.returncode == 0, output.stderr
    assert json.loads(output.stdout)['nominal_graph'] == expected
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('project_connectivity', {'document': document, 'kind': 'graph'})
        assert not reply.isError
        assert decode_result(reply)['nominal_graph'] == expected

def test_resolved_geometry_must_be_finite_before_graph_or_cad():
    document = fixture()
    document['datums'][0]['origin_mm'] = [1e308, 0, 0]
    document['members'][0]['start']['offset_mm'] = [1e308, 0, 0]
    before = copy.deepcopy(document)
    with pytest.raises(Exception, match='finite'):
        native_runtime.run('project.connectivity', {'kind': 'graph', 'document': document})
    with pytest.raises(ValueError, match='finite'):
        graph_connectivity(document)
    with pytest.raises(ValueError, match='finite'):
        make_freecad_plan(document)
    assert document == before
