"""Cable lines and drilling schedule for the Italian reference drawings."""
import json
from functools import lru_cache
from pathlib import Path
from xml.sax.saxutils import escape


@lru_cache
def _labels():
    return json.loads((Path(__file__).parent / 'data' / 'cable_drawing_labels.json').read_text())


def lines(markup, cables, project, extent):
    def tag(point, identifier, dy):
        x, y = project(point)
        markup.append(f'<text x="{x+6:.3f}" y="{y+dy-4:.3f}" font-size="10" fill="#303832">{escape(identifier)}</text>')
        extent.extend([(x, y+dy-15), (x+6+7*len(identifier), y+dy)])

    for g in cables['guides']:
        x, y = project(g['surface_mm'])
        if g['kind'] == 'port':
            markup.append(f'<circle data-cable-guide="{g["id"]}" cx="{x:.3f}" cy="{y:.3f}" r="5" fill="#fff" stroke="#79517b" stroke-width="2"/>')
        tag(g['surface_mm'], g['id'], 0)
    for r in cables['routes']:
        for section in r.get('sections', [r]):
            mode = section.get('routing', 'unspecified')
            points = [project(p) for p in section['points_mm']]
            extent.extend(points)
            coords = ' '.join(f'{x:.3f},{y:.3f}' for x, y in points)
            color, dash = '#765288', ''
            if r['status'] != 'feasible':
                color, dash = '#a44228', ' stroke-dasharray="7 4"'
            elif mode == 'internal':
                color, dash = '#15556d', ' stroke-dasharray="12 3 2 3"'
            elif mode == 'clip_on':
                color, dash = '#2f6f4e', ' stroke-dasharray="3 3"'
            markup.append(f'<polyline data-cable-route="{r["id"]}" data-routing="{mode}" points="{coords}" fill="none" stroke="{color}" stroke-width="{max(2,r["diameter_mm"]):.3f}"{dash}/>')
        tag(r['points_mm'][0], r['id'], 16)


def schedule(markup, cables, bounds):
    x, top, width, height = bounds
    font = 11
    line_height = font * 1.5
    y = top + height + line_height

    def label(key):
        return _labels().get(key, [key])

    internal = any(r.get('routing') in ('mixed', 'internal') for r in cables['routes'])
    clip_on = any(r.get('routing') == 'clip_on' for r in cables['routes'])
    failed = any(r['status'] != 'feasible' for r in cables['routes'])
    holes = cables.get('drillings', [])
    classified = [r for r in cables['routes'] if 'routing' in r]
    if not (internal or clip_on or failed or holes or classified):
        return bounds
    markup.append(f'<g data-cable-schedule="true" font-family="system-ui" font-size="{font}" fill="#24342d">')

    def table(rows, y):
        nonlocal width
        left = x + 12
        for column in zip(*rows):
            for index, translations in enumerate(column):
                markup.append(f'<text x="{left:.2f}" y="{y+line_height*index:.2f}">{escape(translations[0])}</text>')
            # Studio can switch drawing language without laying out the table again.
            longest = max(len(text) for translations in column for text in translations)
            left += (longest * 0.68 + 1) * font
        width = max(width, left-x)
        return y + len(rows) * line_height

    for present, key, color, dash in [(internal,'legend','#15556d','12 3 2 3'), (clip_on,'clip_legend','#2f6f4e','3 3'),
                                      (failed,'error','#a44228','7 4')]:
        if present:
            markup.append(f'<path d="M{x+12} {y-4}h40" stroke="{color}" stroke-width="3" stroke-dasharray="{dash}"/><text x="{x+62:.2f}" y="{y:.2f}">{label(key)[0]}</text>')
            y += line_height
    if holes:
        rows = [[label(k) for k in ('port','line','purpose','mode','tube','station','clock','size','status')]]
        for h in holes:
            for r in h['routes'] or [{}]:
                rows.append([[h['id']], [r.get('id','—')], label(r.get('purpose','—')), label(r.get('routing','—')),
                             label(h['tube']), [f"{h['station_mm']:.1f}"], [f"{h['clock_deg']:.1f}"],
                             [f"{h['length_mm']:g} × {h['width_mm']:g}"], label(h['port_status'])])
        y = table(rows, y)
    if classified:
        if holes:
            y += line_height / 2
        rows = [[label(k) for k in ('line', 'purpose', 'mode', 'fittings', 'length')]]
        for r in classified:
            rows.append([[r['id']], label(r['purpose']), label(r['routing']), [', '.join(r.get('fittings') or []) or '—'],
                         [f"{r['length_mm']:.1f}" if r['length_mm'] is not None else '—']])
        y = table(rows, y)
    markup.append('</g>')
    return x, top, width, y-top
