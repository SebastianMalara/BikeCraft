"""Atomic provenance edits use the same domain transaction in both engines."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import native_runtime, reference_engine


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def execute(request):
    def run(operation, payload, ok=True):
        result = request.param({'contract_version': 1, 'operation': operation, 'payload': payload})
        assert result['ok'] is ok, result
        return result.get('result') if ok else result
    return run


@pytest.mark.parametrize('assembly', [False, True], ids=['frame', 'assembly'])
def test_atomic_evidence_update_preserves_project(execute, assembly):
    doc = execute('project.new', {'preset': 'road'})['document']
    if assembly:
        doc = execute('assembly.front_end', {'document': doc})['document']
    doc = execute('project.geometry', {'document': doc, 'constraints': {'frame_locked': True}})['document']
    original = copy.deepcopy(doc)
    frame = lambda value: value['frame'] if assembly else value
    changes = {'reach': {'basis': 'measured', 'reference': 'Gauge 7', 'note': 'Bench reading'},
               'stack': {'basis': 'assumed'}}
    updated = execute('project.evidence', {'document': doc, 'changes': changes})['document']
    assert doc == original
    assert frame(updated)['geometry'] == frame(original)['geometry']
    assert frame(updated)['constraints'] == frame(original)['constraints']
    assert frame(updated)['evidence']['reach'] == changes['reach']
    assert frame(updated)['evidence']['stack'] == {'basis': 'assumed', 'reference': None, 'note': ''}
    assert {k: v for k, v in frame(updated)['evidence'].items() if k not in changes} == {
        k: v for k, v in frame(original)['evidence'].items() if k not in changes}
    if assembly:
        assert {k: v for k, v in updated.items() if k != 'frame'} == {
            k: v for k, v in original.items() if k != 'frame'}
    diff = execute('document.compare', {'before': frame(original), 'after': frame(updated)})
    assert not diff['geometry_changes'] and not diff['requires_geometry_rebuild']
    assert {row['field'] for row in diff['evidence_changes']} == set(changes)
    assert execute('document.normalize', {'document': updated})['document'] == updated


@pytest.mark.parametrize('changes', [
    {}, {'reach': None}, {'not_a_field': {'basis': 'assumed'}},
    {'name': {'basis': 'assumed'}}, {'head_upper_od': {'basis': 'assumed'}},
    {'reach': {'basis': 'guessed'}}, {'reach': {'basis': 'measured'}},
    {'reach': {'basis': 'imported', 'reference': '   '}},
    {'reach': {'basis': 'catalog', 'reference': 'Source', 'extra': True}},
    {'reach': {'basis': 'assumed', 'note': 42}},
    {'reach': {'basis': 'declared'}, 'stack': {'basis': 'measured'}},
])
def test_invalid_changes_fail_without_partial_mutation(execute, changes):
    doc = execute('project.new', {'preset': 'road'})['document']
    original, supplied = copy.deepcopy(doc), copy.deepcopy(changes)
    result = execute('project.evidence', {'document': doc, 'changes': changes}, ok=False)
    assert result['errors'] and 'result' not in result
    assert doc == original and changes == supplied


def test_native_reference_documents_match():
    doc = reference_engine.execute({'contract_version': 1, 'operation': 'project.new',
                                    'payload': {'preset': 'road'}})['result']['document']
    payload = {'document': doc, 'changes': {'reach': {'basis': 'catalog', 'reference': 'Sample',
                                                     'note': 'Not independently verified'}}}
    request = {'contract_version': 1, 'operation': 'project.evidence', 'payload': payload}
    reference = reference_engine.execute(request)
    native = native_runtime.execute(request)
    assert reference['ok'] and native['ok']
    assert native['result'] == reference['result']


@pytest.mark.asyncio
async def test_frame_evidence_cli_matches_mcp_and_preserves_source(tmp_path):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client

    from bikecraft.solidcraft import decode_result

    source = Path('tests/fixtures/core_contract/v1/assembly_flat.json')
    original = source.read_bytes()
    document = json.loads(original)
    changes = {'reach': {'basis': 'measured', 'reference': 'Bench log 17'}}
    change_file = tmp_path / 'sources.json'
    change_file.write_text(json.dumps(changes))
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'frame-evidence',
        str(source), str(change_file)], env=env))
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('project_evidence', {'document': document, 'changes': changes})
            assert not result.isError
            assert decode_result(result)['document'] == cli
    assert cli['frame']['evidence']['reach'] == {'basis': 'measured', 'reference': 'Bench log 17', 'note': ''}
    assert source.read_bytes() == original
