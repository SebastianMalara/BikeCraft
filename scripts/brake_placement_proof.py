#!/usr/bin/env python3
"""Reproduce issue 121 from the Python reference; render with proof HTML in a browser.

Run before/after from the corresponding checkout. Outputs stay under build/.
The API accepts continuous rotor diameters 120–240 mm; the render matrix samples
the boundaries and catalogue sizes. Tests sweep every integer in that interval.
"""
import argparse
import json
import math
from pathlib import Path
from xml.etree import ElementTree as ET

from bikecraft import reference_engine
from bikecraft.assembly import AssemblyDocument, resolve_assembly
from bikecraft.drawing import draw_assembly


def call(operation, **payload):
    response = reference_engine.execute(dict(contract_version=1, operation=operation, payload=payload))
    assert response['ok'], response
    return response['result']


def main():
    parser = argparse.ArgumentParser(__doc__)
    parser.add_argument('phase', choices=('before', 'after'))
    args = parser.parse_args()
    folder = Path('build/issue121') / args.phase
    folder.mkdir(parents=True, exist_ok=True)
    rows, cards = [], []
    sizes = [120, 140, 160, 180, 200, 203, 220, 223, 240]
    for preset in ('blank', 'road', 'gravel', 'rigid_mtb'):
        base = call('project.new', preset=preset)['document']
        base = call('project.rear_triangle', document=base)['document']
        base = call('assembly.front_end', document=base)['document']
        for family in ('flat_mount', 'flat_thru', 'post_mount', 'is_mount'):
            for diameter in sizes:
                doc = call('assembly.brakes', document=base, changes={
                    'front': dict(mount_family=family, rotor_diameter_mm=diameter),
                    'rear': dict(mount_family='flat_mount' if family == 'flat_thru' else family,
                                 rotor_diameter_mm=diameter)})['document']
                model = AssemblyDocument.model_validate(doc)
                solved = resolve_assembly(model)
                slug = f'{preset}-{family}-{diameter}'
                (folder / (slug + '.json')).write_text(json.dumps(doc, indent=2))
                svg = draw_assembly(model, resolved=solved)
                (folder / (slug + '.svg')).write_text(svg)
                for side in ('front', 'rear'):
                    part = next(p for p in solved['brakes']['primitives'] if p['id'] == side + '_caliper_outboard')
                    axis = part['z_axis']
                    mount = solved['brakes']['sides'][side]
                    row = dict(preset=preset, side=side, family=doc['brakes'][side]['mount_family'],
                               rotor_diameter_mm=diameter, stored_angle_deg=doc['brakes'][side]['caliper_angle_deg'],
                               caliper_center_mm=part['center_mm'],
                               long_axis_angle_deg=math.degrees(math.atan2(axis[2], axis[0])), **mount)
                    rows.append(row)
                    root = ET.fromstring(svg)
                    # Side projection is X/-Z at drawing scale 1, before ground transform.
                    # Find a generous crop around the actual SVG rotor circle.
                    ns = {'s': 'http://www.w3.org/2000/svg'}
                    group = root.find(f'.//s:g[@data-brake-part="{side}_rotor"]', ns)
                    circle = group.find('s:circle', ns)
                    x, y = float(circle.attrib['cx']), float(circle.attrib['cy'])
                    root.set('viewBox', f'{x-145} {y-155} 290 290')
                    root.set('width', '290'); root.set('height', '290')
                    crop = slug + '-' + side + '.svg'
                    (folder / crop).write_text(ET.tostring(root, encoding='unicode'))
                    if preset == 'gravel':
                        cards.append(f'<figure><img src="{crop}"><figcaption>{side} / {row["family"]} / {diameter} mm<br>'
                                     f'Body axis {row["long_axis_angle_deg"]:.1f}°<br>'
                                     f'Center X/Z {part["center_mm"][0]:.1f}, {part["center_mm"][2]:.1f} mm</figcaption></figure>')
    (folder / 'placements.json').write_text(json.dumps(rows, indent=2))
    (folder / 'index.html').write_text('<!doctype html><meta charset="utf-8"><style>'
        'body{font:16px system-ui;background:#fff;color:#222}main{display:grid;grid-template-columns:repeat(6,310px)}'
        'figure{margin:5px;border:1px solid #aaa}figcaption{padding:8px}img{display:block}</style>'
        f'<h1>Issue 121 — {args.phase} — gravel defaults, all mount standards and rotor samples</h1>'
        '<p>Frame coordinates, BB origin. Angles from +X towards +Z. Full side SVG and JSON for all four project presets alongside.</p><main>'
        + ''.join(cards) + '</main>')
    print(f'{len(rows)} front/rear placement records; {folder}/index.html')


if __name__ == '__main__':
    main()
