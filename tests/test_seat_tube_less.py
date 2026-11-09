"""Seat-tube-less topology is a connectivity-only contract."""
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
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import compile_frame, decode_result

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/seat-tube-less-connectivity-study.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_seatless_connectivity_has_no_seat_member_edge_or_anchor():
    document = fixture()
    before = copy.deepcopy(document)
    graph = native_runtime.run('frame.connectivity', {'document': document})
    assert document == before
    assert graph['status'] == 'nominal_disconnected'
    assert 'seat_tube' not in {member['id'] for member in graph['members']}
    assert not any('seat_tube' in (edge['a'], edge['b']) for edge in graph['connections'])
    assert not any('seat_tube' in (anchor.get('member'), anchor.get('host'))
                   for anchor in graph['anchors'])
    assert 'seat_top' in graph['abstract_datums']
    joined = [component for component in graph['components']
              if {'bb_shell', 'head_tube', 'extra_tube_beam-base', 'extra_tube_brace'}
              <= set(component)]
    assert len(joined) == 1

    projected = native_runtime.run('project.connectivity', {'kind': 'frame',
                                                            'document': document})
    assert projected['graph'] == graph
    common = projected['nominal_graph']
    assert 'seat_tube' not in {member['id'] for member in common['members']}
    assert set(projected) == {'kind', 'state', 'graph', 'nominal_graph'}


def test_seatless_ordinary_operations_return_explicit_errors():
    document = fixture()
    for operation in ('frame.solve', 'frame.interfaces'):
        with pytest.raises(native_runtime.NativeCoreError) as error:
            native_runtime.run(operation, {'document': document})
        assert error.value.errors[0]['path'].endswith('/omit_seat_tube')
        assert 'only by frame.connectivity' in error.value.errors[0]['message']
    with pytest.raises(ValueError, match='only by frame.connectivity'):
        compile_frame(FrameSpec.model_validate(document['geometry']))

    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    source = ROOT / 'examples/seat-tube-less-connectivity-study.json'
    for args in (('solve', str(source)),
                 ('draw', str(source), '--view', 'side'),
                 ('workshop', str(source))):
        result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', *args],
                                env=env, text=True, capture_output=True)
        assert result.returncode == 2 and 'only by frame.connectivity' in result.stderr


def test_seatless_rejects_material_seat_hosts_without_mutation():
    document = fixture()
    document['geometry']['topology']['extra_tubes'][0]['start']['tube'] = 'seat_tube'
    before = copy.deepcopy(document)
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.run('frame.connectivity', {'document': document})
    assert document == before


@pytest.mark.asyncio
async def test_seatless_cli_mcp_use_only_the_supported_channels(tmp_path):
    document = fixture()
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    expected = native_runtime.run('project.connectivity', {'kind': 'frame',
                                                           'document': document})
    source = tmp_path / 'seatless.json'
    source.write_text(json.dumps(document))
    cli = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'project-connectivity',
         str(source), '--kind', 'frame'], env=env, text=True))
    assert cli == expected
    params = StdioServerParameters(command=sys.executable,
                                   args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        frame_reply = await session.call_tool('frame_connectivity', {'document': document})
        assert not frame_reply.isError
        assert decode_result(frame_reply) == expected['graph']
        project_reply = await session.call_tool('project_connectivity', {
            'kind': 'frame', 'document': document})
        assert not project_reply.isError and decode_result(project_reply) == expected
        rejected = await session.call_tool('core_execute', {'request': {
            'contract_version': 1, 'operation': 'frame.solve',
            'payload': {'document': document}}})
        envelope = json.loads(rejected.content[0].text)
        assert not envelope['ok'] and 'only by frame.connectivity' in envelope['errors'][0]['message']

def test_ordinary_frame_still_has_the_seat_member_and_legacy_shape():
    road = json.loads((ROOT / 'tests/fixtures/core_contract/v1/road.json').read_text())
    graph = native_runtime.run('frame.connectivity', {'document': road})
    assert 'seat_tube' in {member['id'] for member in graph['members']}
    solved = native_runtime.run('frame.solve', {'document': road})
    assert solved['seat_path'] and solved['seat_fit_datum']
    normalized = native_runtime.run('document.normalize', {'document': road})['document']
    assert 'omit_seat_tube' not in normalized['geometry'].get('topology', {})

def test_native_common_guard_covers_visual_project_and_assembly_entries():
    document = fixture()
    for operation, payload in (
        ('studio.preview', {'document': document, 'view': 'side'}),
        ('studio.sheet', {'document': document, 'view': 'side', 'settings': {}}),
        ('studio.dxf', {'document': document, 'view': 'side'}),
        ('frame.workshop', {'document': document, 'setup': {}}),
        ('frame.miter', {'document': document, 'joint': 'top_head'}),
        ('project.geometry', {'document': document,
                              'changes': {'reach': document['geometry']['reach']}}),
    ):
        with pytest.raises(native_runtime.NativeCoreError) as error:
            native_runtime.run(operation, payload)
        assert 'only by frame.connectivity' in error.value.errors[0]['message']
    assembly = json.loads((ROOT / 'tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    assembly['frame'] = document
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.run('assembly.solve', {'document': assembly})
    normalized = native_runtime.run('document.normalize', {'document': document})['document']
    assert normalized['geometry']['topology']['omit_seat_tube'] is True
    assert native_runtime.run('document.compare', {'before': document,
                                                   'after': normalized})['geometry_changes'] == []


@pytest.mark.asyncio
async def test_mcp_core_execute_guard_covers_the_same_entries():
    document = fixture()
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    params = StdioServerParameters(command=sys.executable,
                                   args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for operation, payload in (
            ('studio.preview', {'document': document, 'view': 'side'}),
            ('project.geometry', {'document': document,
                                  'changes': {'reach': document['geometry']['reach']}}),
        ):
            reply = await session.call_tool('core_execute', {'request': {
                'contract_version': 1, 'operation': operation, 'payload': payload}})
            envelope = json.loads(reply.content[0].text)
            assert not envelope['ok']
            assert 'only by frame.connectivity' in envelope['errors'][0]['message']



def test_native_envelopes_reject_the_reproduced_bypasses():
    document = fixture()
    for operation, payload in (
        ('studio.preview', {'document': document, 'view': 'side'}),
        ('studio.sheet', {'document': document, 'view': 'side', 'settings': {}}),
        ('project.power_unit', {'document': document, 'configuration': {}}),
        ('project.fit', {'document': document}),
        ('project.fit.apply', {'document': document, 'target': 'saddle_height'}),
        ('frame.solve', {'document': document}),
    ):
        envelope = native_runtime.execute({
            'contract_version': 1, 'operation': operation,
            'payload': payload, 'request_id': operation})
        assert envelope['ok'] is False
        assert envelope['errors'][0]['path'] == (
            '/payload/document/geometry/topology/omit_seat_tube')
        assert 'only by frame.connectivity' in envelope['errors'][0]['message']
    connectivity = native_runtime.execute({
        'contract_version': 1, 'operation': 'project.connectivity',
        'payload': {'kind': 'frame', 'document': document},
        'request_id': 'connectivity'})
    assert connectivity['ok'] is True
    assert connectivity['result']['graph']['status'] == 'nominal_disconnected'
