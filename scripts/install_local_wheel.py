#!/usr/bin/env python3
"""Install a checked local BikeCraft wheel into a new, separate environment."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shlex
import shutil
import subprocess
import sys
import tempfile


RUNTIME_CHECK = '''
import json, pathlib, sys
from bikecraft import native_runtime, wheel_integrity
package = pathlib.Path(native_runtime.__file__).resolve().parent
assert package.is_relative_to(pathlib.Path(sys.prefix).resolve())
assert wheel_integrity.installed_record() is not None
for name in ('_native/bikecraft-core-cli', 'studio_assets/wasm/bikecraft_wasm.js',
             'studio_assets/wasm/bikecraft_wasm_bg.wasm', 'studio_assets/wasm/bikecraft_sheet_pdf.js',
             'studio_assets/wasm/bikecraft_sheet_pdf_bg.wasm'):
    wheel_integrity.verify(name)
assert native_runtime.run('project.new', {'preset':'road'})['document']
'''


def clean_environment():
    return {**{key:value for key,value in os.environ.items()
               if not key.startswith('PIP_') and key not in {
                   'PYTHONPATH', 'PYTHONHOME', 'BIKECRAFT_CORE_BINARY', 'VIRTUAL_ENV'}},
            'PIP_CONFIG_FILE':os.devnull, 'PIP_NO_INPUT':'1'}


def install(wheel, expected, wheelhouse, destination, project=None):
    wheel, wheelhouse, destination = Path(wheel), Path(wheelhouse), Path(destination).absolute()
    if not re.fullmatch(r'[0-9a-fA-F]{64}', expected):
        raise ValueError('Expected SHA-256 must contain exactly 64 hexadecimal characters.')
    tags = {
        ('darwin', 'arm64'): r'macosx_[^/]+_arm64',
        ('linux', 'aarch64'): r'linux_aarch64',
    }
    tag = tags.get((sys.platform, platform.machine()))
    if tag is None:
        raise ValueError('The local installer supports macOS arm64 and Linux aarch64.')
    if not wheel.is_file() or not re.fullmatch(rf'bikecraft-[^-]+-[^-]+-[^-]+-{tag}\.whl', wheel.name):
        raise ValueError('Select a local BikeCraft wheel matching this host platform.')
    if not wheelhouse.is_dir():
        raise ValueError('The local wheelhouse directory does not exist.')
    if destination.exists() or destination.is_symlink():
        raise ValueError('The destination already exists; choose a new environment.')
    if project is not None:
        project_text = Path(project).read_text(encoding='utf-8')
        original = json.loads(project_text)
    env = clean_environment()
    with tempfile.TemporaryDirectory(prefix='bikecraft-wheel-update-') as temporary:
        temporary = Path(temporary)
        snapshot = temporary / wheel.name
        shutil.copyfile(wheel, snapshot)
        with snapshot.open('rb') as stream:
            actual = hashlib.file_digest(stream, 'sha256').hexdigest()
        if actual != expected.lower():
            raise ValueError('Wheel SHA-256 differs from the expected value.')
        destination.mkdir()
        try:
            subprocess.run([sys.executable, '-m', 'venv', str(destination)], check=True, cwd=temporary, env=env)
            python = destination / 'bin/python'
            subprocess.run([str(python), '-I', '-m', 'pip', 'install', '--no-index', '--only-binary=:all:', '--find-links',
                            str(wheelhouse.resolve()), str(snapshot)], check=True, cwd=temporary, env=env)
            subprocess.run([str(python), '-I', '-c', RUNTIME_CHECK], check=True, cwd=temporary, env=env)
            if project is not None:
                project_snapshot = temporary / 'project.json'
                project_snapshot.write_text(project_text, encoding='utf-8')
                normalized = subprocess.check_output([str(python), '-I', '-m', 'bikecraft.cli', 'normalize', str(project_snapshot)],
                                                     cwd=temporary, env=env, timeout=30)
                if json.loads(normalized) != original:
                    raise ValueError('Project normalization changed its JSON; retain the old environment and review compatibility.')
            evidence = {'wheel_sha256':actual, 'project_checked':project is not None,
                        'native_and_wasm_record_verified':True}
            marker = destination / 'BIKECRAFT-INSTALL-VERIFIED.json'
            pending = marker.with_suffix('.json.tmp')
            pending.write_text(json.dumps(evidence, indent=2)+'\n', encoding='utf-8')
            pending.replace(marker)
        except BaseException:
            print(f'Installation incomplete at {destination}; the previous environment was not changed.', file=sys.stderr)
            raise
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('wheel', type=Path)
    parser.add_argument('--sha256', required=True, help='Expected SHA-256 from a trusted source')
    parser.add_argument('--wheelhouse', required=True, type=Path, help='Local dependency wheel directory')
    parser.add_argument('--destination', required=True, type=Path, help='New environment path; must not exist')
    parser.add_argument('--project', type=Path, help='Optionally check a saved JSON without changing it')
    args = parser.parse_args()
    try:
        install(args.wheel, args.sha256, args.wheelhouse, args.destination, args.project)
    except (ValueError, OSError, subprocess.SubprocessError) as exc:
        print(f'Installation failed: {exc}', file=sys.stderr)
        return 1
    executable = shlex.quote(str(args.destination.absolute() / 'bin/bikecraft'))
    print(f'Installed and verified. Start: {executable} studio')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
