#!/usr/bin/env python3
"""Build a local Linux aarch64 wheel with matching native and browser cores.

The linux_aarch64 tag intentionally makes no manylinux/glibc-baseline claim.
"""
import argparse
from importlib.util import find_spec
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

from build_wasm import ROOT, build_wasm

NATIVE_TARGET = 'aarch64-unknown-linux-gnu'


def check_native(binary):
    # ELF64, little endian, current version, executable or PIE, AArch64.
    try:
        header = Path(binary).read_bytes()[:20]
    except OSError as exc:
        raise SystemExit(f'Cannot read native core: {exc}') from exc
    if (len(header) != 20 or header[:7] != b'\x7fELF\x02\x01\x01'
            or int.from_bytes(header[16:18], 'little') not in (2, 3)
            or int.from_bytes(header[18:20], 'little') != 183):
        raise SystemExit('Expected an ELF64 little-endian AArch64 native executable')


def source_revision():
    def git(*args):
        return subprocess.check_output(['git', *args], cwd=ROOT, text=True).strip()
    if git('status', '--porcelain', '--untracked-files=normal'):
        raise SystemExit('Linux wheel requires a clean source tree (including untracked files)')
    return git('rev-parse', 'HEAD')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out-dir', type=Path, default=ROOT / 'dist')
    parser.add_argument('--runtime-only', action='store_true',
                        help='Build from a committed snapshot without the Python reference adapter')
    args = parser.parse_args()
    if sys.platform != 'linux' or platform.machine() != 'aarch64':
        parser.error('this build requires a native Linux aarch64 host')
    if find_spec('hatchling') is None:
        parser.error('install hatchling in the Python environment running this script')

    if args.runtime_only:
        if args.out_dir.resolve() == (ROOT / 'dist').resolve():
            parser.error('--runtime-only requires a separate --out-dir')
        from runtime_only_wheel import build_runtime_only

        build_runtime_only(ROOT, args.out_dir, NATIVE_TARGET, check_native)
        return
    revision = source_revision()
    with tempfile.TemporaryDirectory(prefix='bikecraft-linux-wheel-') as directory:
        workspace = Path(directory)
        target, staging = workspace / 'target', workspace / 'runtime'
        staging.mkdir()
        subprocess.run(['cargo','build','--locked','--release','--target',NATIVE_TARGET,
                        '--target-dir',str(target),'-p','bikecraft-core-cli'], cwd=ROOT, check=True)
        binary = target / NATIVE_TARGET / 'release' / 'bikecraft-core-cli'
        check_native(binary)
        shutil.copy2(binary, staging)
        build_wasm(staging, target_dir=target)
        if source_revision() != revision:
            raise SystemExit('Source revision changed during Linux wheel build')
        wheel_stage = workspace / 'wheel'
        wheel_stage.mkdir()
        subprocess.run([sys.executable,'-m','hatchling','build','-t','wheel',
                        '-d',str(wheel_stage)], cwd=ROOT, check=True,
                       env={**os.environ,'HATCH_BUILD_HOOK_ENABLE_CUSTOM':'true',
                            'BIKECRAFT_WHEEL_RUNTIME':str(staging)})
        if source_revision() != revision:
            raise SystemExit('Source revision changed during Linux wheel build')
        wheels = list(wheel_stage.glob('*.whl'))
        if len(wheels) != 1:
            raise SystemExit('Expected exactly one staged wheel')
        destination = args.out_dir.resolve()
        destination.mkdir(parents=True, exist_ok=True)
        # Copy to a temporary sibling and atomically publish after all checks.
        with tempfile.NamedTemporaryFile(prefix='.bikecraft-wheel-', dir=destination, delete=False) as temp:
            temporary = Path(temp.name)
        try:
            shutil.copyfile(wheels[0], temporary)
            os.replace(temporary, destination / wheels[0].name)
        finally:
            temporary.unlink(missing_ok=True)


if __name__ == '__main__':
    main()
