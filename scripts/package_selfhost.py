#!/usr/bin/env python3
"""Collect a platform wheel and dependencies into an offline startable archive."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

from build_wasm import ROOT
from install_local_wheel import RUNTIME_CHECK, clean_environment


def collect_dependencies(wheel, wheelhouse, source_wheels, host):
    inventory = json.loads((ROOT / 'docs/deploy/selfhost-runtime-inputs.json').read_text())['wheels']
    expected = inventory.get('-'.join(host))
    if expected is None:
        raise SystemExit(f'No audited dependency wheels for {" ".join(host)}. '
                         f'Choose a supported builder: {", ".join(sorted(inventory))}.')
    download = [sys.executable, '-m', 'pip', 'download', '--only-binary=:all:', '--no-input']
    with tempfile.TemporaryDirectory(prefix='bikecraft-dependencies-') as temporary:
        staging = Path(temporary)
        pins = staging / 'requirements.txt'
        with pins.open('w', encoding='utf-8') as stream:
            for filename, digest in sorted(expected.items()):
                name, version, _ = filename.split('-', 2)
                stream.write(f'{name}=={version} --hash=sha256:{digest}\n')

        # Honor the builder's pip config only while fetching the audited inputs.
        env = dict(os.environ) if source_wheels is None else clean_environment()
        links = [] if source_wheels is None else ['--no-index', '--find-links', str(source_wheels)]
        result = subprocess.run([*download, *links, '--require-hashes', '--no-deps', '-r', str(pins),
                                 '--dest', str(staging)], env=env)
        if result.returncode:
            raise SystemExit('Could not collect the pinned dependency wheels. Check the pip diagnostics above '
                             'for missing wheels, index access errors or a hash mismatch.')

        # Resolve against the verified wheels without contacting any index.
        result = subprocess.run([*download, '--no-index', '--find-links', str(staging),
                                 '-c', str(ROOT / 'deploy/selfhost/requirements.lock'),
                                 '--dest', str(wheelhouse), f'{wheel}[step-ocp]'], env=clean_environment())
        if result.returncode:
            raise SystemExit('Could not resolve the BikeCraft wheel against the collected dependency wheels. '
                             'Check the wheel platform and the dependency constraints above.')
    resolved = {path.name for path in wheelhouse.glob('*.whl')} - {wheel.name}
    if resolved != set(expected):
        raise SystemExit('The resolved wheelhouse differs from the audited dependency inventory.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--wheel', required=True, type=Path)
    parser.add_argument('--out-dir', required=True, type=Path)
    parser.add_argument('--wheelhouse', type=Path, help='Resolve dependencies offline from this directory')
    args = parser.parse_args()
    wheel = args.wheel.resolve(strict=True)
    version = f'{sys.version_info.major}.{sys.version_info.minor}'
    host = [sys.platform, platform.machine(), version]
    release = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']
    if wheel.name.split('-')[:2] != ['bikecraft', release]:
        parser.error(f'Expected BikeCraft wheel for version {release}')
    name = f'bikecraft-selfhost-{release}-{sys.platform}-{platform.machine()}-py{version}'
    destination = args.out_dir.resolve()
    destination.mkdir(parents=True, exist_ok=True)
    archive = destination / f'{name}.tar.gz'
    if archive.exists():
        parser.error(f'Output already exists: {archive}')
    with tempfile.TemporaryDirectory(prefix='bikecraft-package-') as temporary:
        package = Path(temporary) / name
        wheelhouse = package / 'wheelhouse'
        wheelhouse.mkdir(parents=True)
        collect_dependencies(wheel, wheelhouse, args.wheelhouse, host)
        # Some pip versions do not copy direct local wheel requirements.
        shutil.copy2(wheel, wheelhouse / wheel.name)
        for filename in ('start.py', 'start.sh'):
            shutil.copy2(ROOT / 'deploy/selfhost' / filename, package / filename)
        for filename in ('LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE'):
            shutil.copy2(ROOT / filename, package / filename)
        for filename in ('THIRD-PARTY-NOTICES.txt', 'licenses.md', 'selfhost-sources.tsv'):
            shutil.copy2(ROOT / 'docs/deploy' / filename, package)
        (package / 'start.sh').chmod(0o755)
        shutil.copy2(ROOT / 'docs/deploy/archive-quick-start.md', package / 'README.md')
        shutil.copy2(ROOT / 'docs/deploy/self-hosting.md', package / 'LEGGIMI.md')
        (package / 'PYTHON_VERSION').write_text(version + '\n')
        hashes = {str(path.relative_to(package)): hashlib.sha256(path.read_bytes()).hexdigest()
                  for path in sorted(package.rglob('*')) if path.is_file()}
        manifest = {'version': release, 'host': host,
                    'wheel': f'wheelhouse/{wheel.name}', 'sha256': hashes,
                    'runtime_check': RUNTIME_CHECK + '\nimport OCP\n'}
        (package / 'package.json').write_text(json.dumps(manifest, indent=2) + '\n')
        with tarfile.open(archive, 'w:gz') as output:
            output.add(package, arcname=name)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_suffix(archive.suffix + '.sha256').write_text(f'{digest}  {archive.name}\n')
    print(archive)


if __name__ == '__main__':
    main()
