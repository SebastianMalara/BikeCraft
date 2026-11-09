#!/usr/bin/env python3
"""Opt-in macOS CUPS filter witness; no print queue or printer is used."""
import argparse
import hashlib
import json
import os
import platform
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'tests/fixtures/core_contract/v1/road.json'


def run(command, **kwargs):
    try:
        return subprocess.run(command, check=True, timeout=45, **kwargs)
    except (OSError, subprocess.TimeoutExpired, subprocess.CalledProcessError) as exc:
        raise RuntimeError(f'Command failed: {command[0]} ({exc})') from exc


def raster_ruler(path):
    with path.open('rb') as stream:
        if stream.readline().strip() != b'P5':
            raise RuntimeError('Ghostscript did not produce a binary grayscale PGM')
        line = stream.readline()
        while line.startswith(b'#'):
            line = stream.readline()
        width, height = map(int, line.split())
        if stream.readline().strip() != b'255':
            raise RuntimeError('Unexpected PGM grayscale depth')
        pixels = stream.read()
    # 254 dpi is 10 pixels per mm. Scan the page foot for the thick,
    # horizontal 100 mm ruler; the dark run includes the line's end caps.
    if abs(width - 2100) > 1 or height != 2970 or len(pixels) != width * height:
        raise RuntimeError(f'Unexpected A4 raster dimensions: {width} × {height}')
    runs = []
    for y in range(height - 700, height):
        start = None
        for x, value in enumerate(pixels[y * width:(y + 1) * width] + b'\xff'):
            if value < 100 and start is None:
                start = x
            elif value >= 100 and start is not None:
                if x - start > 800:
                    runs.append((x - start, y, start))
                start = None
    if not runs:
        raise RuntimeError('No ruler-like horizontal dark run was found')
    length, row, start = max(runs)
    return {'page_pixels': [width, height], 'dark_run_pixels': length,
            'dark_run_mm_including_stroke': length / 10, 'row': row, 'start': start}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output-parent', type=Path, help='directory for a new, uniquely named evidence folder')
    args = parser.parse_args()
    if sys.platform != 'darwin':
        raise RuntimeError('This optional witness requires macOS CUPS cgpdftops')
    cups = Path('/usr/sbin/cupsfilter')
    gs = shutil.which('gs')
    pdf_filter = Path('/usr/libexec/cups/filter/cgpdftops')
    if not cups.is_file() or not os.access(cups, os.X_OK):
        raise RuntimeError('macOS cupsfilter is unavailable')
    if not pdf_filter.is_file() or not os.access(pdf_filter, os.X_OK):
        raise RuntimeError('macOS CUPS cgpdftops filter is unavailable')
    if not gs:
        raise RuntimeError('Ghostscript executable gs is unavailable')
    if args.output_parent is not None and not args.output_parent.is_dir():
        raise RuntimeError('The output parent must already be a directory')
    output = Path(tempfile.mkdtemp(prefix='bikecraft-cups-scale-', dir=args.output_parent))
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src') + os.pathsep + os.environ.get('PYTHONPATH', '')}
    pdf = output / 'input.pdf'
    with pdf.open('wb') as stream:
        run([sys.executable, '-m', 'bikecraft.cli', 'miter', str(FIXTURE), 'top_head',
             '--format', 'pdf', '--paper', 'a4'], cwd=ROOT, env=env, stdout=stream)
    filters = run([str(cups), '--list-filters', '-i', 'application/pdf', '-m',
                   'application/postscript', str(pdf)], capture_output=True, text=True).stdout.splitlines()
    if filters != ['cgpdftops']:
        raise RuntimeError(f'Unsupported CUPS filter chain: {filters!r}; evidence retained in {output}')
    results = {}
    for mode, option in [('actual', 'print-scaling=none'), ('fit', 'fit-to-page')]:
        ps, log, pgm = (output / (mode + ext) for ext in ('.ps', '.log', '.pgm'))
        with ps.open('wb') as stream, log.open('wb') as diagnostics:
            run([str(cups), '-i', 'application/pdf', '-m', 'application/postscript',
                 '-o', 'media=A4', '-o', option, str(pdf)], stdout=stream, stderr=diagnostics)
        run([gs, '-q', '-dSAFER', '-dBATCH', '-dNOPAUSE', '-dFIXEDMEDIA', '-sPAPERSIZE=a4',
             '-sDEVICE=pgmraw', '-r254', '-sOutputFile=' + str(pgm), str(ps)])
        measure = raster_ruler(pgm)
        diagnostics = log.read_text(errors='replace')
        match = re.findall(r'pdf_transform=\[([^]]+)\]', diagnostics)
        scale = float(match[-1].split()[0]) if match else None
        if mode == 'actual':
            passed = ('fitToPage=0' in diagnostics and 'do_scale=0' in diagnostics
                      and scale == 1 and 997 <= measure['dark_run_pixels'] <= 1006)
        else:
            passed = ('fitToPage=1' in diagnostics and 'do_scale=1' in diagnostics
                      and scale is not None and .85 <= scale <= .99
                      and abs(measure['dark_run_pixels'] - 1000 * scale) <= 7)
        if not passed:
            raise RuntimeError(f'{mode} ruler or filter scaling did not match; evidence retained in {output}')
        results[mode] = {'option': option, **measure, 'filter_scale': scale}
    binary = Path(env.get('BIKECRAFT_CORE_BINARY') or ROOT / 'target/release/bikecraft-core-cli')
    results['provenance'] = {
        'macos': platform.mac_ver()[0],
        'fixture_sha256': hashlib.sha256(FIXTURE.read_bytes()).hexdigest(),
        'native_binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest() if binary.is_file() else None,
        'pdf_sha256': hashlib.sha256(pdf.read_bytes()).hexdigest(),
        'filter_chain': filters,
        'filter_sha256': hashlib.sha256(pdf_filter.read_bytes()).hexdigest(),
        'ghostscript': run([gs, '--version'], capture_output=True, text=True).stdout.strip(),
        'raster_dpi': 254,
        'scope': 'Software filter only: no print queue, printer driver, physical printer or paper verified.',
    }
    (output / 'results.json').write_text(json.dumps(results, indent=2) + '\n')
    print(json.dumps({'directory': str(output), **results}, indent=2))


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, ValueError, OSError) as exc:
        print(f'CUPS witness unavailable or failed: {exc}', file=sys.stderr)
        raise SystemExit(1) from exc
