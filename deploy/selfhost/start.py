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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--port', type=int, default=8769)
    parser.add_argument('--install-only', action='store_true')
    args = parser.parse_args()
    raw = (ROOT / 'package.json').read_bytes()
    manifest = json.loads(raw)
    host = [sys.platform, platform.machine(), f'{sys.version_info.major}.{sys.version_info.minor}']
    if host != manifest['host']:
        raise SystemExit(f'Pacchetto per {manifest["host"]}; interprete corrente: {host}.')
    for name, expected in manifest['sha256'].items():
        path = ROOT / name
        if not path.is_relative_to(ROOT) or '..' in Path(name).parts or path.is_symlink():
            raise SystemExit('Percorso non valido nel manifest.')
        if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
            raise SystemExit(f'Pacchetto danneggiato: {name}. Estrai nuovamente l’archivio.')
    env = {key: value for key, value in os.environ.items()
           if not key.startswith('PIP_') and key not in
           ('PYTHONPATH', 'PYTHONHOME', 'BIKECRAFT_CORE_BINARY', 'VIRTUAL_ENV')}
    env.update(PIP_CONFIG_FILE=os.devnull, PIP_NO_INPUT='1')
    runtime = ROOT / '.runtime' / hashlib.sha256(raw).hexdigest()[:16]
    python = runtime / 'bin/python'
    ready = runtime / 'ready'
    if not ready.is_file():
        print('Preparazione locale di BikeCraft (senza download)…', flush=True)
        subprocess.run([sys.executable, '-I', '-m', 'venv', str(runtime)], check=True, env=env)
        wheel = ROOT / manifest['wheel']
        subprocess.run([str(python), '-I', '-m', 'pip', 'install', '--no-index', '--only-binary=:all:',
                        '--find-links', str(ROOT / 'wheelhouse'), f'{wheel}[step-ocp]'], check=True, env=env)
        subprocess.run([str(python), '-I', '-c', manifest['runtime_check']], check=True, env=env)
        ready.write_text('verified\n')
    data = ROOT / 'data'
    data.mkdir(exist_ok=True, mode=0o700)
    env['BIKECRAFT_OUTPUT_DIR'] = str(data)
    if args.install_only:
        print(f'Installazione verificata: {python}')
        return
    os.chdir(ROOT)
    os.execve(str(python), [str(python), '-I', '-m', 'bikecraft.cli', 'studio', '--port', str(args.port)], env)


if __name__ == '__main__':
    main()
