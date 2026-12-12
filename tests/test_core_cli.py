import json
import os
from pathlib import Path
import re
import subprocess
import sys


def invoke(*args):
    return subprocess.run([sys.executable, '-m', 'bikecraft.cli', *args], text=True,
                          capture_output=True, env={**os.environ, 'PYTHONPATH': str(Path('src').resolve())})


def python_operation_ids(inventory):
    return {
        row['id'] for row in inventory['operations']
        if row['boundary'] in {'core-target', 'host-compatibility'}
    }


def test_contract_cli_schema_success_and_structured_failure(tmp_path):
    schema = json.loads(invoke('core-schema').stdout)
    assert schema['contract_version'] == 1
    assert schema['operations']['assembly.brakes']['required'] == ['document']
    assert 'document' in schema['operations']['assembly.seating']['properties']
    assert 'document' in schema['operations']['frame.solve']['properties']
    path = tmp_path/'request.json'
    path.write_text(json.dumps({'contract_version':1,'operation':'project.new','payload':{'preset':'road'}}))
    result = invoke('core-run', str(path))
    assert result.returncode == 0, result.stderr
    created = json.loads(result.stdout)
    assert created['ok'] and created['engine']['id'] == 'rust-native'
    reference = invoke('core-run', str(path), '--reference')
    assert json.loads(reference.stdout)['engine']['id'] == 'python-reference'
    path.write_text(json.dumps({'contract_version':2,'operation':'project.new','payload':{}}))
    result = invoke('core-run', str(path))
    assert result.returncode == 2
    assert json.loads(result.stdout)['errors'][0]['code'] == 'unsupported_version'
    path.write_text('invalid JSON')
    result = invoke('core-run', str(path))
    assert result.returncode == 2 and not result.stdout
    assert 'error:' in result.stderr


def test_core_run_missing_reference_adapter_is_actionable(tmp_path):
    from bikecraft.core_contract import CoreResponse

    request = tmp_path / 'request.json'
    request.write_text(json.dumps({'contract_version':1, 'operation':'project.new',
                                   'payload':{'preset':'road'}, 'request_id':'missing-reference'}))
    program = """
import importlib.abc
import sys

mode = sys.argv.pop(1)
if mode == 'missing':
    sys.modules['bikecraft.reference_engine'] = None
else:
    class BrokenReference(importlib.abc.MetaPathFinder):
        def find_spec(self, fullname, path=None, target=None):
            if fullname == 'bikecraft.reference_engine':
                raise ModuleNotFoundError('broken dependency', name='missing_reference_dependency')
    sys.meta_path.insert(0, BrokenReference())
from bikecraft.cli import main
main()
"""

    def masked(mode, *args):
        return subprocess.run(
            [sys.executable, '-c', program, mode, 'core-run', str(request), *args],
            capture_output=True, text=True,
            env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())},
        )

    unavailable = masked('missing', '--reference')
    assert unavailable.returncode == 2 and not unavailable.stderr
    payload = json.loads(unavailable.stdout)
    assert 'result' not in payload
    response = CoreResponse.model_validate(payload)
    assert not response.ok and response.engine.id == 'python-reference'
    assert response.request_id == 'missing-reference'
    error, = response.errors
    assert error.code == 'reference_unavailable' and error.path == ''
    assert 'matching BikeCraft source checkout' in error.message and 'omit --reference' in error.message

    native = masked('missing')
    assert native.returncode == 0 and json.loads(native.stdout)['engine']['id'] == 'rust-native'
    reference = invoke('core-run', str(request), '--reference')
    assert reference.returncode == 0 and json.loads(reference.stdout)['engine']['id'] == 'python-reference'

    broken = masked('broken', '--reference')
    assert broken.returncode != 0 and not broken.stdout
    assert 'ModuleNotFoundError: broken dependency' in broken.stderr


def test_benchmark_report_is_reproducible_in_structure(tmp_path):
    output = tmp_path/'baseline.json'
    result = subprocess.run([sys.executable,'scripts/benchmark_core.py','--iterations','2',
                             '--warmups','0','--output',str(output)], text=True, capture_output=True,
                            env={**os.environ,'PYTHONPATH':str(Path('src').resolve())})
    assert result.returncode == 0, result.stderr
    report = json.loads(output.read_text())
    assert report['baseline_version'] == 1 and report['cad'] == []
    assert len(report['catalog_sha256']) == len(report['source_sha256']) == 64
    assert len(report['fixtures']) == 6
    for fixture in report['fixtures']:
        assert fixture['fixture_bytes'] > 0 and len(fixture['document_sha256']) == 64
        for kind in ('solve','preview'):
            measured = fixture[kind]
            assert len(measured['samples_ms']) == 2
            assert measured['p95_ms'] == max(measured['samples_ms'])
            assert 0 <= measured['p50_ms'] <= measured['p95_ms']
            assert measured['python_peak_bytes'] > 0


def test_core_schema_exports_all_operations_without_reference_engine():
    program = """
import sys

sys.modules['bikecraft.reference_engine'] = None
sys.argv = ['bikecraft', 'core-schema']
from bikecraft.cli import main
main()
"""
    exported = subprocess.check_output(
        [sys.executable, '-c', program], text=True,
        env={**os.environ, 'PYTHONPATH': str(Path('src').resolve())},
    )
    assert exported == invoke('core-schema').stdout
    inventory = json.loads(Path('docs/specs/core-operations-v1.json').read_text())
    assert set(json.loads(exported)['operations']) == python_operation_ids(inventory)


def test_inventory_operations_fixtures_and_proofs_remain_linked():
    import ast
    from bikecraft.core_payloads import operation_schemas
    matrix = json.loads(Path('docs/specs/core-operations-v1.json').read_text())
    assert python_operation_ids(matrix) == set(operation_schemas())
    for row in matrix['operations']:
        assert row['boundary'] in matrix['operation_boundaries']
        proof_file = Path(row.get('proof_suite', matrix['proof_suite']))
        source = proof_file.read_text()
        if row['boundary'] == 'rust-core':
            assert proof_file.suffix == '.rs'
            proofs = set(re.findall(r'#\[test\]\s*fn\s+(\w+)\(', source))
        else:
            assert proof_file.suffix == '.py'
            proofs = {node.name for node in ast.walk(ast.parse(source))
                      if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))}
        assert row['tests'] and set(row['tests']) <= proofs
        for fixture in row['fixtures']:
            assert (Path(matrix['fixture_root']) / fixture).is_file(), fixture


def test_accessories_cli_preserves_brazed_shifter_pair(tmp_path):
    from bikecraft import component_library, native_runtime
    from bikecraft.accessories import AccessoryMount

    preset = next(p for p in component_library.library()['presets'] if p['id'] == 'down-tube-shifters')
    component_library.validate_preset(preset)
    spec, mounts = tmp_path / 'frame.json', tmp_path / 'pair.json'
    spec.write_text(json.dumps(native_runtime.run('project.new', {'preset': 'road'})['document']))
    mounts.write_text(json.dumps([{'id': 'pair', **preset['parameters']}]))
    result = invoke('accessories', str(spec), str(mounts))
    assert result.returncode == 0, result.stderr
    doc = json.loads(result.stdout)
    assert AccessoryMount.model_validate(doc['accessories'][0]).trunnions.routing == 'exposed'
    report = native_runtime.run('frame.workshop', {'document': doc})
    assert report['drilling']['holes'] == [] and 'pair' not in report['drilling_csv']
