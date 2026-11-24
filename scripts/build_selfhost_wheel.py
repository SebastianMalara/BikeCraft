#!/usr/bin/env python3
"""Build a full runtime wheel from the current source tree (also without .git).

Reuses the platform builders' checks, WASM builder and Hatch staging hook.
Linux wheels deliberately make no manylinux compatibility claim.
"""
import argparse
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

from build_wasm import ROOT, build_wasm


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out-dir', required=True, type=Path)
    parser.add_argument('--target-dir', type=Path, help='Dedicated, exclusively owned Cargo cache for this builder')
    args = parser.parse_args()
    host = (sys.platform, platform.machine())
    targets = {('darwin', 'arm64'): 'aarch64-apple-darwin',
               ('linux', 'aarch64'): 'aarch64-unknown-linux-gnu',
               ('linux', 'x86_64'): 'x86_64-unknown-linux-gnu'}
    if host not in targets:
        parser.error('Supported builders: macOS arm64, Linux arm64/x86_64.')
    env = dict(os.environ)
    env.pop('BIKECRAFT_WHEEL_LEPTOS', None)
    if sys.platform == 'darwin':
        env['MACOSX_DEPLOYMENT_TARGET'] = '11.0'
    with tempfile.TemporaryDirectory(prefix='bikecraft-selfhost-') as temporary:
        workspace = Path(temporary)
        target, staging = (args.target_dir or workspace / 'target').resolve(), workspace / 'runtime'
        staging.mkdir()
        subprocess.run(['cargo', 'build', '--locked', '--release', '--target', targets[host],
                        '--target-dir', str(target), '-p', 'bikecraft-core-cli'], cwd=ROOT, check=True, env=env)
        binary = target / targets[host] / 'release/bikecraft-core-cli'
        if sys.platform == 'darwin':
            from build_macos_wheel import check_native
            check_native(binary)
        elif platform.machine() == 'aarch64':
            from build_linux_arm64_wheel import check_native
            check_native(binary)
        else:
            header = binary.read_bytes()[:20]
            if (header[:7] != b'\x7fELF\x02\x01\x01'
                    or int.from_bytes(header[16:18], 'little') not in (2, 3)
                    or int.from_bytes(header[18:20], 'little') != 62):
                raise SystemExit('Expected an ELF64 x86_64 executable.')
        shutil.copy2(binary, staging)
        build_wasm(staging, target_dir=target)
        subprocess.run([sys.executable, '-m', 'hatchling', 'build', '-t', 'wheel',
                        '-d', str(args.out_dir.resolve())], cwd=ROOT, check=True,
                       env={**env, 'HATCH_BUILD_HOOK_ENABLE_CUSTOM': 'true',
                            'BIKECRAFT_WHEEL_RUNTIME': str(staging)})


if __name__ == '__main__':
    main()
