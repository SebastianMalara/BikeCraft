#!/usr/bin/env python3
"""Summarize existing comparison reports without asserting complete parity."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def read_json(path):
    data = Path(path).read_bytes()
    return json.loads(data), hashlib.sha256(data).hexdigest()


def worker_evidence(report):
    if report is None:
        return None
    scenarios = report.get('scenarios')
    if (not isinstance(scenarios, list) or not isinstance(report.get('browser'), str)
            or not isinstance(report.get('pageErrors'), list)
            or not isinstance(report.get('forbiddenPosts'), list)):
        raise ValueError('Unsupported or incomplete Worker recovery report')
    if any(not isinstance(row, dict) or not isinstance(row.get('name'), str)
           or type(row.get('passed')) is not bool for row in scenarios):
        raise ValueError('Invalid Worker recovery scenario')
    if len({row['name'] for row in scenarios}) != len(scenarios):
        raise ValueError('Duplicate Worker recovery scenario')
    return {
        'browser':report['browser'],
        'scenarios':scenarios,
        'page_errors':report['pageErrors'],
        'forbidden_posts':report['forbiddenPosts'],
        'revision':'not_recorded_in_report',
        'scope':'Studio Worker report only. This does not bind the browser run to the parity revision or a wheel.',
    }


def build_matrix(inventory, parity=None, installed=None, *, worker=None, expected_revision=None):
    rows = inventory['operations']
    ids = [row['id'] for row in rows]
    if len(ids) != len(set(ids)):
        raise ValueError('Duplicate inventory operation')
    if parity is not None and (parity.get('version') != 1 or not isinstance(parity.get('coverage'), dict)):
        raise ValueError('Unsupported or incomplete WASM parity report')
    if installed is not None and (installed.get('schema_version') != 1 or not isinstance(installed.get('comparison_scope'), dict)):
        raise ValueError('Unsupported or incomplete installed-wheel report')
    installed_build = installed.get('runtime_build', {}) if installed else {}
    if (not isinstance(installed_build, dict)
            or (installed_build and not all(isinstance(installed_build.get(key), str)
                                            for key in ('source_commit', 'build_id')))):
        raise ValueError('Invalid runtime build evidence in installed-wheel report')
    coverage = parity['coverage'] if parity else {}
    core = coverage.get('core', [])
    by_operation = {row['operation']: row['witnesses'] for row in core}
    if len(by_operation) != len(core) or any(key not in ids for key in by_operation):
        raise ValueError('Invalid operation coverage in parity report')
    matrix=[]
    for row in rows:
        witnesses=by_operation.get(row['id'], [])
        matrix.append({
            'operation':row['id'], 'boundary':row['boundary'],
            'declared_comparison':row.get('comparison', []),
            'inventory_fixtures':row.get('fixtures', []),
            'proof_suite':row.get('proof_suite', inventory.get('proof_suite')),
            'wasm_status':'reported_witnesses' if witnesses else 'not_reported',
            'witnesses':witnesses,
            'python_reference_witness_count':sum('python-reference' in w.get('compared_with', []) for w in witnesses),
            'limitations':['Witnesses cover listed inputs only; absence is not proof of incompatibility.'],
        })
    revision=parity.get('revision') if parity else None
    identity='not_provided'
    if revision:
        if revision.get('dirty') is not False:
            identity='dirty_or_unknown'
        elif expected_revision is None:
            identity='clean_revision_reported_unchecked'
        else:
            identity='matches_expected' if revision.get('head') == expected_revision else 'revision_mismatch'
    assets=[]
    for name in ('bikecraft_wasm.js','bikecraft_wasm_bg.wasm'):
        a=(parity or {}).get('asset_sha256', {}).get('/wasm/'+name)
        b=(installed or {}).get('runtime_sha256', {}).get(name)
        assets.append({'file':name,'wasm_report_sha256':a,'installed_report_sha256':b,
                       'comparison':'equal' if a and b and a==b else 'different' if a and b else 'not_available'})
    return {
        'schema_version':1,
        'basis':'Summary of supplied reports; report authenticity and successful execution are not independently established.',
        'parity_revision':revision, 'expected_revision':expected_revision, 'revision_assessment':identity,
        'operations':matrix, 'comparison_rules':inventory.get('comparison', {}),
        'presentation':coverage.get('presentation', []),
        'legacy_and_import_workflows':coverage.get('project_compatibility'),
        'host_compatibility':coverage.get('host_compatibility', []),
        'studio_worker_recovery':worker_evidence(worker),
        'installed_wheel':None if installed is None else {
            'comparison_scope':installed['comparison_scope'],
            'legacy_browser_reopens':installed.get('legacy_browser_reopens'),
            'legacy_assembly_offline_edit':installed.get('legacy_assembly_offline_edit'),
            'host_import_replays':installed.get('host_import_replays'),
            'legacy_miter_pdf':installed.get('legacy_miter_pdf'),
            'encrypted_sharing':installed.get('encrypted_sharing'),
            'runtime_sha256':installed.get('runtime_sha256'),
            'revision':installed_build.get('source_commit', 'not_recorded_in_report'),
            **({'build_id':installed_build['build_id']} if installed_build else {}),
        },
        'wasm_assets':assets,
        'python_host_paths':[
            {'path':'src/bikecraft/bcad.py','scope':'BCAD host import'},
            {'path':'src/bikecraft/importers.py','scope':'CSV host import'},
            {'path':'src/bikecraft/catalog.py','scope':'catalog I/O, search and SQLite export'},
            {'path':'src/bikecraft/solidcraft.py','scope':'CAD process orchestration'},
            {'path':'src/bikecraft/reference_engine.py','scope':'explicit Python reference and comparison oracle'},
        ],
        'limits':[
            'The reports cover the recorded cases. Solver retirement and physical validation require separate evidence.',
            'Standard installed-wheel reports omit the source revision. Runtime-only reports declare a build ID and commit. Matching WASM hashes alone do not prove common provenance.',
            'Host adapters, other projects, operations and platforms outside the supplied reports remain unproven.',
        ],
    }


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--inventory',type=Path,default=ROOT/'docs/specs/core-operations-v1.json')
    parser.add_argument('--parity',type=Path)
    parser.add_argument('--installed',type=Path)
    parser.add_argument('--worker-recovery',type=Path)
    parser.add_argument('--expected-revision')
    parser.add_argument('--output',type=Path)
    args=parser.parse_args()
    inventory, inventory_hash=read_json(args.inventory)
    parity, parity_hash=read_json(args.parity) if args.parity else (None,None)
    installed, installed_hash=read_json(args.installed) if args.installed else (None,None)
    worker, worker_hash=read_json(args.worker_recovery) if args.worker_recovery else (None,None)
    result=build_matrix(inventory,parity,installed,worker=worker,expected_revision=args.expected_revision)
    result['input_sha256']={'inventory':inventory_hash,'parity':parity_hash,'installed':installed_hash}
    if worker_hash is not None:
        result['input_sha256']['worker_recovery'] = worker_hash
    encoded=json.dumps(result,ensure_ascii=False,indent=2)+'\n'
    if args.output:
        args.output.write_text(encoded,encoding='utf-8')
    else:
        print(encoded,end='')


if __name__ == '__main__':
    main()
