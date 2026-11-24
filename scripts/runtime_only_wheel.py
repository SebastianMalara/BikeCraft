"""Build the opt-in wheel from a committed source snapshot without the oracle."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib
from zipfile import ZipFile

from build_wasm import build_wasm


ORACLE_FILES = ('_reference_assembly.py', '_reference_geometry.py', 'reference_engine.py')
ASSETS = {'bikecraft-core-cli': '_native/bikecraft-core-cli'}
for name in ('bikecraft_wasm', 'bikecraft_sheet_pdf'):
    for filename in (f'{name}.js', f'{name}_bg.wasm'):
        ASSETS[filename] = f'studio_assets/wasm/{filename}'
MANIFEST = 'runtime_build.json'


def digest(data):
    return hashlib.sha256(data).hexdigest()


def source_snapshot(root, destination):
    def git(*args):
        return subprocess.check_output(['git', *args], cwd=root)

    if git('status', '--porcelain', '--untracked-files=normal'):
        raise SystemExit('Runtime-only wheel requires a clean source tree')
    revision = git('rev-parse', 'HEAD').decode().strip()
    archive = git('archive', '--format=tar', revision)
    subprocess.run(['tar', '-xf', '-', '-C', str(destination)], input=archive, check=True)
    return revision


def write_manifest(staging, revision, version, native_target, reference_hashes):
    inputs = {
        'schema_version': 1,
        'source_commit': revision,
        'package_version': version,
        'native_target': native_target,
        'runtime_sha256': {path: digest((staging / filename).read_bytes())
                           for filename, path in ASSETS.items()},
        'reference_source_sha256': reference_hashes,
    }
    identity = json.dumps(inputs, sort_keys=True, separators=(',', ':')).encode()
    manifest = {**inputs, 'build_id': digest(identity)}
    data = (json.dumps(manifest, sort_keys=True, indent=2) + '\n').encode()
    (staging / MANIFEST).write_bytes(data)
    return manifest


def validate_wheel(wheel, manifest, staging):
    with ZipFile(wheel) as archive:
        names = archive.namelist()
        if len(names) != len(set(names)) or any(f'bikecraft/{name}' in names for name in ORACLE_FILES):
            raise ValueError('Runtime-only wheel has duplicate entries or includes the Python oracle')
        for relative, expected in manifest['runtime_sha256'].items():
            if digest(archive.read(f'bikecraft/{relative}')) != expected:
                raise ValueError(f'Runtime-only wheel asset differs from its manifest: {relative}')
        if archive.read(f'bikecraft/_native/{MANIFEST}') != (staging / MANIFEST).read_bytes():
            raise ValueError('Runtime-only wheel manifest changed during packaging')


def publish(wheel, output):
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(prefix='.bikecraft-runtime-only-', dir=output, delete=False) as file:
        temporary = Path(file.name)
    try:
        shutil.copyfile(wheel, temporary)
        # Linking publishes the complete file atomically and refuses overwrite.
        os.link(temporary, output / wheel.name)
    finally:
        temporary.unlink(missing_ok=True)


def build_runtime_only(root, output, native_target, check_native, *, native_env=None):
    output = output.resolve()
    if output == (root / 'dist').resolve() or any(output.glob('*.whl')):
        raise SystemExit('Choose a separate output directory without existing wheels for the runtime-only build')
    with tempfile.TemporaryDirectory(prefix='bikecraft-runtime-only-') as directory:
        workspace = Path(directory)
        snapshot, target, staging = (workspace / name for name in ('source', 'target', 'runtime'))
        snapshot.mkdir()
        staging.mkdir()
        revision = source_snapshot(root, snapshot)
        version = tomllib.loads((snapshot / 'Cargo.toml').read_text())['workspace']['package']['version']
        package = snapshot / 'src/bikecraft'
        reference_hashes = {}
        for name in ORACLE_FILES:
            path = package / name
            reference_hashes[name] = digest(path.read_bytes())
            path.unlink()

        subprocess.run(['cargo', 'build', '--locked', '--release', '--target', native_target,
                        '--target-dir', str(target), '-p', 'bikecraft-core-cli'],
                       cwd=snapshot, check=True, env=native_env)
        binary = target / native_target / 'release' / 'bikecraft-core-cli'
        check_native(binary)
        shutil.copy2(binary, staging)
        build_wasm(staging, target_dir=target, source_root=snapshot)
        manifest = write_manifest(staging, revision, version, native_target, reference_hashes)
        wheels = workspace / 'wheel'
        subprocess.run([sys.executable, '-m', 'hatchling', 'build', '-t', 'wheel', '-d', str(wheels)],
                       cwd=snapshot, check=True, env={**os.environ,
                           'HATCH_BUILD_HOOK_ENABLE_CUSTOM':'true', 'BIKECRAFT_WHEEL_RUNTIME':str(staging)})
        artifacts = list(wheels.glob('*.whl'))
        if len(artifacts) != 1:
            raise ValueError('Expected exactly one staged runtime-only wheel')
        wheel, = artifacts
        validate_wheel(wheel, manifest, staging)
        publish(wheel, output)
