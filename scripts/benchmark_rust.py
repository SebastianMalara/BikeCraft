#!/usr/bin/env python3
"""Compare in-process solve costs for Python and optimized Rust, not UI latency.

Build with `cargo build --release --locked`. Native host transport, catalog
loading, parsing and result serialization are outside the measured loop.
Python timings use the same request/catalog metadata as CORE-01; the legacy
solver's internal catalog reads remain included. No performance pass/fail gate.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from benchmark_core import ROOT, FIXTURES, distribution, measure, revision, source_digest, cpu_model
from bikecraft.native_runtime import binary_path
from bikecraft.reference_engine import catalog_metadata, execute
import bikecraft
import platform
import os


def digest(paths):
    result = hashlib.sha256()
    for path in sorted(paths):
        result.update(str(path.relative_to(ROOT)).encode())
        result.update(path.read_bytes())
    return result.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--iterations',type=int,default=100)
    parser.add_argument('--output',type=Path,required=True)
    args = parser.parse_args()
    if args.iterations < 1: parser.error('iterations must be positive')
    if Path(bikecraft.__file__).resolve().parent != ROOT/'src/bikecraft':
        parser.error('Set PYTHONPATH=src or install this checkout editable')
    binary = binary_path()
    if not binary.is_file(): parser.error('Run cargo build --release --locked first')
    metadata = catalog_metadata()
    manifest = json.loads((FIXTURES/'manifest.json').read_text())
    requests, fixtures = [], []
    for row in manifest['documents']:
        raw = (FIXTURES/row['path']).read_bytes()
        requests.append({'contract_version':1,'operation':'assembly.solve' if row['kind']=='assembly' else 'frame.solve',
                         'payload':{'document':json.loads(raw)}})
        fixtures.append({'id':row['id'],'fixture_bytes':len(raw),'document_sha256':hashlib.sha256(raw).hexdigest()})
    process = subprocess.run([str(binary),'--catalog',str(ROOT/'src/bikecraft/data/catalog.json'),
                              '--benchmark',str(args.iterations)],
                             input='\n'.join(json.dumps(r) for r in requests)+'\n',
                             text=True,capture_output=True,check=True)
    native = [json.loads(line) for line in process.stdout.splitlines()]
    if len(native) != len(fixtures): raise RuntimeError('Incomplete native measurements')
    for fixture, request, sample in zip(fixtures,requests,native):
        def solve():
            response = execute(request,host_metadata=metadata)
            if not response['ok']: raise RuntimeError(response['errors'])
            return response
        if sample['result']['host_adapter']['catalog_sha256'] != metadata['catalog_sha256']:
            raise RuntimeError('Catalog mismatch')
        fixture['operation'] = request['operation']
        fixture['python'] = measure(solve,10,args.iterations)
        fixture['rust'] = {**distribution(sample['samples_ms']),'first_call_ms':sample['first_call_ms']}
    report = {
        'baseline_version':1,'reference_revision':revision(),
        'python_source_sha256':source_digest(),
        'rust_source_sha256':digest([*ROOT.glob('crates/**/*.rs'),*ROOT.glob('crates/**/Cargo.toml'),ROOT/'Cargo.toml',ROOT/'Cargo.lock']),
        'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),
        'catalog_sha256':metadata['catalog_sha256'],
        'environment':{'python':platform.python_version(),'platform':platform.platform(),
                       'architecture':platform.machine(),'cpu_count':os.cpu_count(),'cpu_model':cpu_model(),
                       'rustc':subprocess.run(['rustc','--version'],text=True,capture_output=True,check=True).stdout.strip()},
        'method':{'iterations':args.iterations,'warmups':10,'native_profile':'release',
                  'included':'request/domain validation, solving, construction of JSON-compatible response values; legacy Python internal catalog reads remain included',
                  'excluded':'process/import startup, catalog injection/loading, host JSON parsing and serialization, transport, rendering, CAD',
                  'memory':'Python allocation/RSS from CORE-01 helper only; no native allocation measurement in this report',
                  'interpretation':'Repeated warm-process microbenchmark. Different catalog caching strategies. No UI or WASM speed claim.'},
        'fixtures':fixtures,
    }
    args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    print(args.output)


if __name__ == '__main__': main()
