#!/usr/bin/env python3
"""Build a full runtime wheel from the current source tree (also without .git).

Reuses the platform builders' checks, WASM builder and Hatch staging hook.
Linux wheels deliberately make no manylinux compatibility claim.
"""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

from build_static_bundle import rust_remap_env, scan_bundle
from build_wasm import ROOT, build_wasm
from egui_stage_headers import response_headers


def stage_egui(web_dist, output):
    shutil.copytree(web_dist, output, ignore=shutil.ignore_patterns("*.br", "*.gz"))
    for name in ("selfhost-tools.js", "selfhost-tools.css"):
        shutil.copyfile(ROOT / "deploy/selfhost/studio" / name, output / name)
    index = output / "index.html"
    html = index.read_text(encoding="utf-8").replace(
        "</head>", '<link rel="icon" href="data:,"><link rel="stylesheet" href="./selfhost-tools.css">'
        '<script defer src="./selfhost-tools.js"></script></head>', 1,
    )
    index.write_text(html, encoding="utf-8")
    headers = response_headers(html)
    headers.pop("Cache-Control")  # The authenticated server uses no-store.
    (output / "headers.json").write_text(json.dumps(headers), encoding="utf-8")
    assets = ROOT / "apps/bikecraft-egui/app/assets/i18n"
    archive = json.loads((assets / "shell-archivio.json").read_text(encoding="utf-8"))
    keys = ("archive.alreadySaved", "archive.empty", "archive.more", "archive.note", "archive.open", "archive.save",
            "archive.saved", "archive.search", "build.step", "freecad.download")
    translations = {}
    for language in ("it", "en", "de", "es", "fr", "pt"):
        source = assets / f"studio.{language}.json"
        text = json.loads(source.read_text(encoding="utf-8"))
        translations[language] = {key: text[key] for key in keys}
        translations[language]["template_use_archive"] = archive["template_use_archive"][language]
    (output / "selfhost-tools-text.json").write_text(json.dumps(translations), encoding="utf-8")
    scan_bundle(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out-dir', required=True, type=Path)
    parser.add_argument('--target-dir', type=Path, help='Dedicated, exclusively owned Cargo cache for this builder')
    parser.add_argument('--egui-dist', type=Path, help='Use the web distribution already built from this checkout')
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
    rust_env = rust_remap_env(ROOT, env)
    with tempfile.TemporaryDirectory(prefix='bikecraft-selfhost-') as temporary:
        workspace = Path(temporary)
        target, staging = (args.target_dir or workspace / 'target').resolve(), workspace / 'runtime'
        staging.mkdir()
        subprocess.run(['cargo', 'build', '--locked', '--release', '--target', targets[host],
                        '--target-dir', str(target), '-p', 'bikecraft-core-cli'], cwd=ROOT, check=True, env=rust_env)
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
        build_wasm(staging, target_dir=target, env=rust_env)
        web_dist = args.egui_dist
        if web_dist is None:
            subprocess.run([ROOT / 'apps/bikecraft-egui/build-web.sh'], check=True,
                           env={**env, 'CARGO_TARGET_DIR': str(target), 'BIKECRAFT_REQUIRE_WASM_OPT': '1'})
            subprocess.run([ROOT / 'apps/bikecraft-egui/tools/check-startup-size.sh', target / 'web-dist'],
                           check=True)
            web_dist = target / 'web-dist'
        stage_egui(web_dist, staging / 'egui')
        subprocess.run([sys.executable, '-m', 'hatchling', 'build', '-t', 'wheel',
                        '-d', str(args.out_dir.resolve())], cwd=ROOT, check=True,
                       env={**env, 'HATCH_BUILD_HOOK_ENABLE_CUSTOM': 'true',
                            'BIKECRAFT_WHEEL_RUNTIME': str(staging)})


if __name__ == '__main__':
    main()
