#!/usr/bin/env python3
"""Opt-in linear static bending and extension benchmarks for one synthetic tube."""

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import subprocess


LENGTH_MM = 600.0
OUTER_RADIUS_MM = 14.0
INNER_RADIUS_MM = 12.5
YOUNG_MPA = 200_000.0
POISSON = 0.3
FORCE_X_N = -100.0
AXIAL_FORCE_N = 1_000.0
MESHES = ((24, 1, 30), (48, 2, 60))


def make_deck(angles, wall, spans, *, axial=False):
    """Generate positively oriented annular C3D8I solids and a centred end load."""
    def node(span, layer, angle):
        return (span * (wall + 1) + layer) * angles + angle % angles + 1

    lines = ['*HEADING', 'Synthetic hollow tube cantilever, units N and mm', '*NODE']
    fixed = {}
    tip = set()
    for span in range(spans + 1):
        z = LENGTH_MM * span / spans
        for layer in range(wall + 1):
            radius = INNER_RADIUS_MM + (OUTER_RADIUS_MM - INNER_RADIUS_MM) * layer / wall
            for angle in range(angles):
                theta = math.tau * angle / angles
                x, y = radius * math.cos(theta), radius * math.sin(theta)
                number = node(span, layer, angle)
                lines.append(f'{number},{x:.12g},{y:.12g},{z:.12g}')
                if span == 0:
                    fixed[number] = (x, y)
                if span == spans:
                    tip.add(number)

    lines.append('*ELEMENT,TYPE=C3D8I,ELSET=TUBE')
    element = 0
    for span in range(spans):
        for layer in range(wall):
            for angle in range(angles):
                vertices = [node(z, r, a) for z in (span, span + 1)
                            for r, a in ((layer, angle), (layer + 1, angle),
                                         (layer + 1, angle + 1), (layer, angle + 1))]
                element += 1
                lines.append(','.join(map(str, [element, *vertices])))

    lines.extend([
        '*NSET,NSET=FIXED,GENERATE', f'{min(fixed)},{max(fixed)},1',
        '*NSET,NSET=TIP,GENERATE', f'{min(tip)},{max(tip)},1',
        '*MATERIAL,NAME=LINEAR', '*ELASTIC', f'{YOUNG_MPA},{POISSON}',
        '*SOLID SECTION,ELSET=TUBE,MATERIAL=LINEAR',
        '*BOUNDARY', 'FIXED,1,3',
        '*STEP', '*STATIC', '*CLOAD',
    ])
    axis, total_force = (3, AXIAL_FORCE_N) if axial else (1, FORCE_X_N)
    lines.append(f'TIP,{axis},{total_force / len(tip):.15g}')
    lines.extend([
        '*NODE PRINT,NSET=TIP', 'U', '*NODE PRINT,NSET=FIXED', 'RF',
        '*END STEP',
    ])
    return '\n'.join(lines) + '\n', fixed, tip, element


def read_vectors(path):
    """Read the one-step CalculiX displacement and support force tables."""
    tables = {'TIP': {}, 'FIXED': {}}
    current = None
    for line in path.read_text().splitlines():
        if 'displacements' in line and 'TIP' in line:
            current = tables['TIP']
        elif 'forces' in line and 'FIXED' in line:
            current = tables['FIXED']
        elif line.strip() and line.split() not in (['S', 'T', 'E', 'P', '1'], ['INCREMENT', '1']):
            columns = line.split()
            if current is None or len(columns) != 4 or not columns[0].isdigit():
                raise ValueError(f'Unexpected CalculiX output in {path.name}')
            number = int(columns[0])
            vector = tuple(map(float, columns[1:]))
            if number in current or not all(map(math.isfinite, vector)):
                raise ValueError(f'Invalid nodal vector in {path.name}')
            current[number] = vector
    return tables


def run_mesh(solver, folder, mesh, *, axial=False):
    deck, fixed, tip, elements = make_deck(*mesh, axial=axial)
    folder.mkdir()
    (folder / 'tube.inp').write_text(deck, encoding='ascii')
    with (folder / 'solver.log').open('w', encoding='utf-8') as log:
        subprocess.run([solver, '-i', 'tube'], cwd=folder, env={**os.environ, 'OMP_NUM_THREADS': '1'},
                       stdout=log, stderr=subprocess.STDOUT, check=True, timeout=180)
    tables = read_vectors(folder / 'tube.dat')
    if tables['FIXED'].keys() != fixed.keys() or tables['TIP'].keys() != tip:
        raise ValueError(f'Missing or unexpected nodes in {folder.name}')
    reactions = tables['FIXED']
    result = {
        'mesh': dict(zip(('circumferential', 'through_wall', 'axial'), mesh, strict=True)),
        'elements': elements,
        'deck_sha256': hashlib.sha256(deck.encode('ascii')).hexdigest(),
        'support_force_n': [math.fsum(row[axis] for row in reactions.values()) for axis in range(3)],
    }
    if axial:
        result['tip_uz_mm'] = math.fsum(uz for _, _, uz in tables['TIP'].values()) / len(tip)
    else:
        result['tip_ux_mm'] = math.fsum(ux for ux, _, _ in tables['TIP'].values()) / len(tip)
        result['support_moment_y_n_mm'] = math.fsum(-fixed[node][0]*force[2] for node, force in reactions.items())
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--ccx', default='ccx', help='Path to CalculiX CrunchiX')
    parser.add_argument('--load', choices=('bending', 'axial'), default='bending')
    parser.add_argument('--output', type=Path, required=True, help='New output directory')
    args = parser.parse_args()
    executable = shutil.which(args.ccx)
    if not executable:
        parser.error('CalculiX executable not found')
    solver = Path(executable).resolve()
    # CalculiX 2.23 prints its version but exits with status 201 for -v.
    version = subprocess.run([solver, '-v'], text=True, capture_output=True, timeout=10)
    version_text = (version.stdout + version.stderr).strip()
    if not version_text.startswith('This is Version '):
        parser.error('Could not identify the CalculiX version')
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)

    axial = args.load == 'axial'
    second_moment = math.pi * (OUTER_RADIUS_MM**4 - INNER_RADIUS_MM**4) / 4
    if axial:
        area = math.pi * (OUTER_RADIUS_MM**2 - INNER_RADIUS_MM**2)
        expected = AXIAL_FORCE_N * LENGTH_MM / (YOUNG_MPA * area)
        tip_key = 'tip_uz_mm'
        expected_force = [0, 0, -AXIAL_FORCE_N]
        analytical = {'area_mm2': area}
        loading = {'tip_force_z_n': AXIAL_FORCE_N}
    else:
        expected = FORCE_X_N * LENGTH_MM**3 / (3 * YOUNG_MPA * second_moment)
        tip_key = 'tip_ux_mm'
        expected_force = [-FORCE_X_N, 0, 0]
        analytical = {'second_moment_mm4': second_moment, 'support_force_x_n': -FORCE_X_N,
                      'support_moment_y_n_mm': -FORCE_X_N * LENGTH_MM}
        loading = {'tip_force_x_n': FORCE_X_N}
    results = [run_mesh(solver, output / label, mesh, axial=axial)
               for label, mesh in zip(('coarse', 'fine'), MESHES, strict=True)]
    for row in results:
        row['relative_tip_error'] = abs(row[tip_key] / expected - 1)
    convergence = abs(results[1][tip_key] - results[0][tip_key]) / abs(expected)
    limits = {'fine_tip_relative_error': .01, 'relative_coarse_fine_difference': .02,
              'force_abs_n': .05, 'moment_abs_n_mm': 30}
    passed = (
        results[1]['relative_tip_error'] < min(limits['fine_tip_relative_error'], results[0]['relative_tip_error'])
        and convergence < limits['relative_coarse_fine_difference']
        and all(max(abs(actual - target) for actual, target in
                    zip(row['support_force_n'], expected_force, strict=True)) < limits['force_abs_n']
                for row in results)
        and (axial or all(abs(row['support_moment_y_n_mm'] - analytical['support_moment_y_n_mm'])
                          < limits['moment_abs_n_mm'] for row in results))
    )
    report = {
        'version': 1,
        'load_case': args.load,
        'solver': version_text,
        'solver_sha256': hashlib.sha256(solver.read_bytes()).hexdigest(),
        'inputs': {'length_mm': LENGTH_MM, 'outer_diameter_mm': 2 * OUTER_RADIUS_MM,
                   'inner_diameter_mm': 2 * INNER_RADIUS_MM, 'young_mpa': YOUNG_MPA,
                   'poisson': POISSON, **loading},
        'analytical': {**analytical, tip_key: expected, 'support_force_n': expected_force},
        'results': results,
        'relative_coarse_fine_difference': convergence,
        'limits': limits,
        'passed': passed,
    }
    (output / 'report.json').write_text(json.dumps(report, indent=2, allow_nan=False) + '\n')
    print(json.dumps(report, indent=2, allow_nan=False))
    return 0 if passed else 1


if __name__ == '__main__':
    raise SystemExit(main())
