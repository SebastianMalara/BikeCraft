#!/usr/bin/env python3
"""Measure one fresh host process per solve; not a UI or CAD benchmark."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import signal
import subprocess
import sys
import tempfile
import time

from benchmark_core import ROOT, FIXTURES, cpu_model, distribution, revision, source_digest
from benchmark_rust import digest
from bikecraft.reference_engine import catalog_metadata
import bikecraft

# This is the complete Python child workload, including imports and JSON I/O.
PYTHON_CHILD = '''import json, sys
from bikecraft.reference_engine import execute
for line in sys.stdin:
    print(json.dumps(execute(json.loads(line)), allow_nan=False), flush=True)
'''
ANGLE_FIELDS = {'head_angle', 'seat_angle', 'top_tube_angle', 'ground_pitch_deg',
                'declared_seat_chord_angle_deg', 'upper_seat_tangent_angle_deg'}


def assert_parity(actual, expected, path=()):
    """Match the contract suite's absolute tolerances for resolved results."""
    if isinstance(expected, dict):
        if not isinstance(actual, dict) or actual.keys() != expected.keys():
            raise ValueError(f'Result keys differ at {path}')
        for key, value in expected.items(): assert_parity(actual[key], value, (*path, key))
    elif isinstance(expected, list):
        if not isinstance(actual, list) or len(actual) != len(expected):
            raise ValueError(f'Result list differs at {path}')
        for index, value in enumerate(expected): assert_parity(actual[index], value, (*path, index))
    elif type(expected) in (float, int):
        key = next((str(k) for k in reversed(path) if isinstance(k, str)), '')
        tolerance = (1e-3 if 'volume' in key else 1e-8 if key in ANGLE_FIELDS or key.endswith('_deg')
                     else 1e-9 if any(k in path for k in ('rotation', 'x_axis', 'z_axis', 'steering_axis')) else 1e-6)
        if type(actual) not in (float, int) or not math.isfinite(actual) or abs(actual - expected) > tolerance:
            raise ValueError(f'Result differs at {path}')
    elif type(actual) is not type(expected) or actual != expected:
        raise ValueError(f'Result differs at {path}')


def measure_process(command, request, timeout):
    # Regular temporary files avoid pipe-buffer deadlocks. wait4 yields this child's
    # high-water RSS, not the parent process's cumulative RUSAGE_CHILDREN maximum.
    with tempfile.TemporaryFile() as src, tempfile.TemporaryFile() as dst, tempfile.TemporaryFile() as err:
        src.write(request); src.seek(0)
        start = time.perf_counter_ns()
        child = subprocess.Popen(command, stdin=src, stdout=dst, stderr=err, cwd=ROOT)
        deadline = time.monotonic() + timeout
        while True:
            pid, status, usage = os.wait4(child.pid, os.WNOHANG)
            if pid: break
            if time.monotonic() >= deadline:
                os.kill(child.pid, signal.SIGKILL)
                os.wait4(child.pid, 0)
                child.returncode = -signal.SIGKILL
                raise TimeoutError(f'Process timed out after {timeout} seconds')
            time.sleep(.001)
        elapsed = (time.perf_counter_ns() - start) / 1e6
        child.returncode = os.waitstatus_to_exitcode(status)
        dst.seek(0); err.seek(0)
        output, errors = dst.read(), err.read().decode('utf-8', errors='replace')
        if child.returncode: raise RuntimeError(f'Child exited {child.returncode}: {errors}')
        response = json.loads(output)
        return response, {'wall_ms': elapsed, 'peak_rss_bytes': int(usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--runs', type=int, default=5)
    parser.add_argument('--timeout', type=float, default=30)
    parser.add_argument('--binary', type=Path, default=ROOT/'target/release/bikecraft-core-cli')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if not 1 <= args.runs <= 50 or not math.isfinite(args.timeout) or not 0 < args.timeout <= 300:
        parser.error('runs must be 1–50 and timeout must be positive and at most 300 seconds')
    if sys.platform not in ('darwin', 'linux') or not hasattr(os, 'wait4'):
        parser.error('per-process RSS requires wait4 on macOS or Linux')
    if Path(bikecraft.__file__).resolve().parent != ROOT/'src/bikecraft':
        parser.error('Set PYTHONPATH=src or install this checkout editable')
    binary = args.binary.resolve()
    if not binary.is_file(): parser.error('Build the release core CLI or specify --binary')
    raw = (FIXTURES/'road.json').read_bytes()
    request = {'contract_version': 1, 'request_id': 'cold-benchmark', 'operation': 'frame.solve',
               'payload': {'document': json.loads(raw)}}
    request_bytes = (json.dumps(request, separators=(',', ':'), allow_nan=False)+'\n').encode()
    metadata = catalog_metadata()
    commands = {'python': [sys.executable, '-c', PYTHON_CHILD],
                'rust': [str(binary), '--catalog', str(ROOT/'src/bikecraft/data/catalog.json')]}
    samples = {'python': [], 'rust': []}
    # Alternate order to reduce systematic drift; no attempt to flush OS caches.
    for i in range(args.runs):
        replies = {}
        for engine in (('python', 'rust') if i % 2 == 0 else ('rust', 'python')):
            response, sample = measure_process(commands[engine], request_bytes, args.timeout)
            if (response.get('ok') is not True or response.get('errors') != [] or
                    response.get('contract_version') != 1 or response.get('request_id') != request['request_id'] or
                    response.get('engine', {}).get('id') != ('python-reference' if engine == 'python' else 'rust-native') or
                    response.get('host_adapter', {}).get('catalog_sha256') != metadata['catalog_sha256']):
                raise ValueError(f'Invalid {engine} response envelope')
            replies[engine] = response
            samples[engine].append(sample)
        assert_parity(replies['rust']['result'], replies['python']['result'])
    report = {'benchmark_version': 1, 'revision': revision(), 'python_source_sha256': source_digest(),
              'rust_source_sha256': digest([*ROOT.glob('crates/**/*.rs'), *ROOT.glob('crates/**/Cargo.toml'), ROOT/'Cargo.toml', ROOT/'Cargo.lock']),
              'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(), 'binary_path': str(binary),
              'runner_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'catalog_sha256': metadata['catalog_sha256'],
              'fixture': {'id':'road', 'document_sha256': hashlib.sha256(raw).hexdigest(),
                          'request_sha256': hashlib.sha256(request_bytes).hexdigest(), 'operation':'frame.solve'},
              'environment': {'python':platform.python_version(), 'python_executable':sys.executable,
                              'platform':platform.platform(), 'architecture':platform.machine(),
                              'cpu_count':os.cpu_count(), 'cpu_model':cpu_model()},
              'method': {'runs_per_engine':args.runs, 'timeout_seconds':args.timeout,
                         'wall':'parent monotonic clock from spawn through child exit and wait4; includes polling overhead',
                         'memory':'per-child wait4 ru_maxrss; bytes (macOS bytes, Linux KiB converted)',
                         'included':'process startup, Python imports, catalog read, JSON request parsing, solve, envelope construction and JSON output',
                         'excluded':'parent fixture loading, request generation, response parsing and parity checks; browser, rendering and CAD',
                         'cache':'fresh process per run; OS filesystem caches are not flushed; alternating engine order',
                         'interpretation':'Descriptive host-process comparison; not a performance gate, UI/WASM comparison or isolated machine measurement. Binary release provenance is supplied by the operator.'},
              'engines': {engine:{**distribution([x['wall_ms'] for x in rows]), 'runs':rows} for engine, rows in samples.items()}}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2, allow_nan=False)+'\n')
    print(args.output)


if __name__ == '__main__': main()
