#!/usr/bin/env python3
"""Reproducible size inventory of the standard sleeve editor and the opt-in Leptos path.

Counts files, lines and packages only. It says nothing about effort, defects or
productivity, and it never executes either editor.
"""
import argparse
import gzip
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / 'src/bikecraft/studio_assets'


def lines(path):
    return len((ROOT / path).read_text(encoding='utf-8').splitlines())


def size(path):
    return (ROOT / path).stat().st_size


def gz_size(path):
    return len(gzip.compress((ROOT / path).read_bytes(), mtime=0))


def dialog_block(html):
    start = html.index('<dialog id="seat-sleeve-dialog"')
    return len(html[start:html.index('</dialog>', start)].splitlines()) + 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path)
    args = parser.parse_args()
    html = (ASSETS / 'index.html').read_text(encoding='utf-8')
    studio_js = sorted(ASSETS.glob('*.js'))
    standard = ['src/bikecraft/studio_assets/seat-sleeve.js']
    leptos_sources = sorted(str(p.relative_to(ROOT)) for p in (ROOT / 'pilot/leptos/src').glob('*.rs'))
    leptos_glue = ['pilot/leptos/assets/pilot-bridge.js', 'pilot/leptos/assets/studio-sleeve-experiment.js',
                   'pilot/leptos/host-experiment/bridge.mjs']
    leptos_build = ['pilot/leptos/build.py', 'pilot/leptos/serve.py', 'src/bikecraft/leptos_pilot.py']
    lock = (ROOT / 'pilot/leptos/Cargo.lock').read_text(encoding='utf-8')
    messages = sorted(ASSETS.glob('messages*.js'))
    wasm = ROOT / 'build/leptos-pilot/bikecraft_leptos_pilot_bg.wasm'
    report = {
        'scope': 'Counts only; not effort, defect risk or productivity. Standard path covers upper and lower sleeve; the Leptos path covers both in the embedded Studio but still needs the standard editor as fallback.',
        'revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
        'studio_surface': {
            'javascript_modules': len(studio_js),
            'javascript_lines': sum(len(p.read_text(encoding='utf-8').splitlines()) for p in studio_js),
            'studio_js_lines': lines('src/bikecraft/studio_assets/studio.js'),
            'index_html_lines': lines('src/bikecraft/studio_assets/index.html'),
            'details_elements': len(re.findall(r'<details\b', html)),
            'dialog_elements': len(re.findall(r'<dialog\b', html)),
        },
        'standard_sleeve': {
            'script_lines': {path: lines(path) for path in standard},
            'dialog_markup_lines': dialog_block(html),
            'sleeve_message_lines_per_locale': {p.name: sum('sleeve.' in line for line in p.read_text(encoding='utf-8').splitlines())
                                                for p in messages},
        },
        'leptos_sleeve': {
            'rust_lines': {path: lines(path) for path in leptos_sources},
            'glue_lines': {path: lines(path) for path in leptos_glue},
            'build_and_serve_lines': {path: lines(path) for path in leptos_build},
            'direct_dependencies': len(re.findall(r'^[a-z_-]+ = ', (ROOT / 'pilot/leptos/Cargo.toml').read_text().split('[dependencies]')[1], re.M)),
            'lock_packages': lock.count('[[package]]'),
            'wasm_bytes': size(wasm.relative_to(ROOT)) if wasm.is_file() else None,
            'wasm_gzip_bytes': gz_size(wasm.relative_to(ROOT)) if wasm.is_file() else None,
        },
    }
    text = json.dumps(report, indent=2) + '\n'
    if args.out:
        args.out.write_text(text, encoding='utf-8')
    print(text, end='')


if __name__ == '__main__':
    main()
