#!/usr/bin/env python3
"""Install the bundled wheels offline, verify the runtime, then start Studio."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys

ROOT = Path(__file__).resolve().parent


def corrupt_package(detail):
    raise SystemExit(f'BikeCraft package is damaged or incomplete ({detail}). '
                     'Verify the archive checksum and extract it again into a new directory.')


def verify_package():
    try:
        raw = (ROOT / 'package.json').read_bytes()
        manifest = json.loads(raw)
        host, wheel, hashes, runtime_check = (
            manifest[key] for key in ('host', 'wheel', 'sha256', 'runtime_check'))
        if (not isinstance(host, list) or len(host) != 3
                or not all(isinstance(part, str) for part in host)
                or not isinstance(wheel, str) or not isinstance(hashes, dict) or wheel not in hashes
                or not isinstance(runtime_check, str) or not runtime_check):
            raise ValueError('invalid manifest fields')
    except (OSError, ValueError, TypeError, KeyError):
        corrupt_package('cannot read a valid package.json')

    current = [sys.platform, platform.machine(), f'{sys.version_info.major}.{sys.version_info.minor}']
    if current != host or platform.python_implementation() != 'CPython':
        raise SystemExit(f'This archive requires CPython {host[2]} on {host[0]} {host[1]}. '
                         f'Found {platform.python_implementation()} {current[2]} on {current[0]} {current[1]}. '
                         'Set BIKECRAFT_PYTHON to the matching interpreter or use the archive for your platform.')
    for name, expected in hashes.items():
        path = ROOT / name
        if '..' in Path(name).parts or not path.resolve().is_relative_to(ROOT) or path.is_symlink():
            corrupt_package(f'invalid manifest path: {name}')
        try:
            actual = hashlib.sha256(path.read_bytes()).hexdigest()
        except OSError:
            corrupt_package(f'cannot read {name}')
        if actual != expected:
            corrupt_package(f'checksum mismatch for {name}')
    return raw, manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--port', type=int, default=8769)
    parser.add_argument('--multi-user', action='store_true',
                        default=os.environ.get('BIKECRAFT_MULTI_USER') == '1')
    parser.add_argument('--origin', help='Public HTTP(S) origin for multi-user mode')
    parser.add_argument('--install-only', action='store_true')
    args = parser.parse_args()
    raw, manifest = verify_package()
    env = {key: value for key, value in os.environ.items()
           if not key.startswith('PIP_') and key not in
           ('PYTHONPATH', 'PYTHONHOME', 'BIKECRAFT_CORE_BINARY', 'VIRTUAL_ENV')}
    env.update(PIP_CONFIG_FILE=os.devnull, PIP_NO_INPUT='1')
    runtime = ROOT / '.runtime' / hashlib.sha256(raw).hexdigest()[:16]
    python = runtime / 'bin/python'
    ready = runtime / 'ready'
    try:
        if not ready.is_file() or not python.is_file():
            print('Setting up BikeCraft from the bundled wheels (no downloads)…', file=sys.stderr, flush=True)
            subprocess.run([sys.executable, '-I', '-m', 'venv', str(runtime)],
                           check=True, env=env, stdout=sys.stderr)
            wheel = ROOT / manifest['wheel']
            subprocess.run([str(python), '-I', '-m', 'pip', 'install', '--no-index', '--only-binary=:all:',
                            '--find-links', str(ROOT / 'wheelhouse'), f'{wheel}[step-ocp]'],
                           check=True, env=env, stdout=sys.stderr)
            subprocess.run([str(python), '-I', '-c', manifest['runtime_check']],
                           check=True, env=env, stdout=sys.stderr)
            ready.write_text('verified\n')
        data = ROOT / 'data'
        data.mkdir(exist_ok=True, mode=0o700)
        env['BIKECRAFT_OUTPUT_DIR'] = str(data)
        if args.install_only:
            print(python)
            return
        os.chdir(ROOT)
        if args.multi_user:
            origin = args.origin or env.get('BIKECRAFT_PUBLIC_ORIGIN', f'http://127.0.0.1:{args.port}')
            os.execve(str(python), [str(python), '-I', '-m', 'bikecraft.selfhost', '--multi-user',
                                    '--port', str(args.port), '--origin', origin], env)
        os.execve(str(python), [str(python), '-I', '-m', 'bikecraft.cli', 'studio', '--port', str(args.port)], env)
    except subprocess.CalledProcessError as exc:
        raise SystemExit(f'BikeCraft setup failed (exit {exc.returncode}). Check the error above, '
                         'make sure CPython has venv and pip, and check the system requirements in README.md.')
    except OSError as exc:
        raise SystemExit(f'Cannot prepare or start BikeCraft: {exc}. Check that this directory is writable '
                         'and its executables can run, or extract the archive into a new directory.')


if __name__ == '__main__':
    main()
