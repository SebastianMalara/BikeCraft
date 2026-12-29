#!/usr/bin/env python3
"""Measure the Python reference without mixing preview timing with CAD work.

Run from an installed/editable BikeCraft checkout. Measurements are descriptive,
not CI performance gates. Input JSON loading and model construction are outside
steady-state timings; the legacy solver's internal catalog reads remain inside.
"""
import argparse
import asyncio
import gc
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import tempfile
import time
import tracemalloc
try:
    import resource
except ImportError:
    resource = None

import bikecraft
from bikecraft.assembly import AssemblyDocument, load_project
from bikecraft.reference_engine import catalog_metadata, execute
from bikecraft.reference_preview import reference_preview as preview

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / 'tests/fixtures/core_contract/v1'


def distribution(samples):
    ordered = sorted(samples)
    return {'p50_ms': statistics.median(ordered),
            'p95_ms': ordered[math.ceil(.95*len(ordered))-1], 'samples_ms': samples}


def rss_highwater():
    if resource is None: return None
    value = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return int(value * (1 if sys.platform == 'darwin' else 1024))


def measure(action, warmups, iterations):
    first_start = time.perf_counter_ns()
    action()
    first_ms = (time.perf_counter_ns()-first_start)/1e6
    for _ in range(warmups): action()
    samples = []
    for _ in range(iterations):
        start = time.perf_counter_ns()
        action()
        samples.append((time.perf_counter_ns()-start)/1e6)
    gc.collect()
    tracemalloc.start()
    try:
        action()
        _, peak = tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()
    return {**distribution(samples), 'first_call_ms': first_ms,
            'python_peak_bytes': peak, 'rss_highwater_bytes': rss_highwater()}


def revision():
    def git(*args):
        result = subprocess.run(['git', *args], cwd=ROOT, capture_output=True, text=True)
        return result.stdout.strip() if result.returncode == 0 else None
    return {'head': git('rev-parse','HEAD'), 'dirty': bool(git('status','--porcelain'))}


def source_digest():
    digest = hashlib.sha256()
    for path in sorted((ROOT/'src/bikecraft').rglob('*.py')):
        digest.update(str(path.relative_to(ROOT)).encode())
        digest.update(path.read_bytes())
    return digest.hexdigest()


def cpu_model():
    if sys.platform == 'darwin':
        result = subprocess.run(['sysctl','-n','machdep.cpu.brand_string'], capture_output=True, text=True)
        if result.returncode == 0: return result.stdout.strip()
    return platform.processor() or None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--iterations', type=int, default=100)
    parser.add_argument('--warmups', type=int, default=10)
    parser.add_argument('--cad-runs', type=int, default=0)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if args.iterations < 1 or args.warmups < 0 or args.cad_runs < 0:
        parser.error('iterations must be positive; warmups and cad-runs cannot be negative')
    if Path(bikecraft.__file__).resolve().parent != ROOT / 'src/bikecraft':
        parser.error('Run against this checkout: set PYTHONPATH=src or install this checkout editable')
    metadata = catalog_metadata()
    report = {
        'baseline_version': 1, 'reference_revision': revision(), 'source_sha256': source_digest(),
        'environment': {'python': platform.python_version(), 'platform': platform.platform(),
                        'architecture': platform.machine(), 'cpu_count': os.cpu_count(),
                        'cpu_model': cpu_model()},
        'catalog_sha256': metadata['catalog_sha256'],
        'method': {'warmups': args.warmups, 'iterations': args.iterations,
                   'percentile': 'p50 median; p95 nearest-rank',
                   'memory': 'separate single-call tracemalloc peak; process RSS highwater, not per-operation RSS',
                   'cache': 'first_call is warm-process first call per fixture, not cold startup; steady-state follows warmup',
                   'excluded': 'input file reads/JSON decoding, preview model parsing, process/import startup, browser layout/paint',
                   'included': 'solve includes request/domain validation and response envelope; legacy internal catalog reads; preview includes SVG and model serialization'},
        'fixtures': [], 'cad': [],
    }
    manifest = json.loads((FIXTURES/'manifest.json').read_text())
    for entry in manifest['documents']:
        raw = (FIXTURES/entry['path']).read_bytes()
        document = json.loads(raw)
        model = load_project(document)
        operation = 'assembly.solve' if isinstance(model, AssemblyDocument) else 'frame.solve'
        request = {'contract_version': 1, 'operation': operation, 'payload': {'document': document}}
        def solve():
            result = execute(request, host_metadata=metadata)
            if not result['ok']: raise RuntimeError(result['errors'])
            return result
        report['fixtures'].append({
            'id': entry['id'], 'document_sha256': hashlib.sha256(raw).hexdigest(),
            'fixture_bytes': len(raw), 'operation': operation,
            'solve': measure(solve, args.warmups, args.iterations),
            'preview': measure(lambda: preview(model), args.warmups, args.iterations),
        })
    if args.cad_runs:
        from bikecraft.solidcraft import build_assembly
        for fixture_id in ('assembly_flat', 'assembly_drop'):
            model = load_project(json.loads((FIXTURES/(fixture_id+'.json')).read_text()))
            samples, bodies, all_checks = [], [], []
            with tempfile.TemporaryDirectory(prefix='bikecraft-core-cad-') as folder:
                for _ in range(args.cad_runs):
                    start = time.perf_counter_ns()
                    result = asyncio.run(build_assembly(model, root=Path(folder)))
                    samples.append((time.perf_counter_ns()-start)/1e6)
                    bodies.append(result['body_count'])
                    validation = json.loads((Path(result['directory'])/'validation.json').read_text())
                    all_checks.append(all(check['passed'] for group in ('tube_checks','wheel_checks','front_end_checks')
                                          for check in validation.get(group, [])))
            report['cad'].append({'fixture_id': fixture_id, 'runs': args.cad_runs,
                                   **distribution(samples), 'body_counts': bodies,
                                   'validation_passed': all(all_checks),
                                   'includes': 'SolidCraft process/session startup, build, validation, native/STEP export; excludes STEP reimport'})
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2, allow_nan=False)+'\n')
    print(args.output)


if __name__ == '__main__': main()
