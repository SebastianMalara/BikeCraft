#!/usr/bin/env python3
"""Write the Wave 3 workshop fixtures for #240 (cutting stock), #241 (tube-end
labels) and #245 (facing and reaming allowance) into tests/fixtures/workshop_wave3/.

The fixtures are prepared ahead of the behaviour (Wave 3 sub-wave A). Each one
records the core's current output for the road fixture as `baseline` (the cut
list and the wrap-template seam references at the commit named in `generated_at`)
and hand-computed `expected` results that the implementation must reproduce.
Run with the core CLI built (`BIKECRAFT_CORE_BINARY`), from the repository root:

    PYTHONPATH=src python scripts/wave3_workshop_fixtures.py [--check]

`--check` compares the files with a fresh run and fails on any difference.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from bikecraft import native_runtime

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'tests/fixtures/workshop_wave3'
ROAD = 'tests/fixtures/core_contract/v1/road.json'


def road():
    return json.loads((ROOT / ROAD).read_text())


def commit():
    return subprocess.run(['git', 'rev-parse', '--short=8', 'HEAD'], cwd=ROOT, text=True,
                          capture_output=True, check=True).stdout.strip()


def rounded(value, digits=6):
    if isinstance(value, float):
        return round(value, digits)
    if isinstance(value, list):
        return [rounded(v, digits) for v in value]
    if isinstance(value, dict):
        return {k: rounded(v, digits) for k, v in value.items()}
    return value


def cut_rows(report):
    rows = {}
    for m in report['cutlist']['members']:
        rows[m['id']] = rounded({
            'center_to_center_mm': m['center_to_center_mm'],
            'developed_length_mm': m['developed_length_mm'],
            'stock': {k: m['stock'].get(k) for k in ('code', 'length_mm', 'trim_start_mm', 'trim_end_mm', 'reversed')},
            'cuts': [c['joint'] for c in m['cuts']],
        })
    return rows


def allowance(report, document):
    g = document['geometry']
    head, bb = g['head_length'], g['bb_width']
    allowance = {'head_top_allowance_mm': 1.0, 'head_bottom_allowance_mm': 2.5,
                 'bb_left_allowance_mm': 0.5, 'bb_drive_allowance_mm': 1.5}
    return {
        'issue': 245,
        'status': 'Landed: `allowance` is the frame.workshop setup; tests in workshop.rs and tests/test_workshop.py.',
        'document': ROAD,
        'allowance': allowance,
        'baseline': {'head_length_mm': head, 'bb_width_mm': bb, 'cutlist': cut_rows(report)},
        'expected': {
            'head_tube': {'finished_mm': head, 'cut_mm': head + 1.0 + 2.5},
            'bb_shell': {'finished_mm': bb, 'cut_mm': bb + 0.5 + 1.5},
            'unchanged': [
                'Every other cut-list row (centre-to-centre, developed length, stock and trims).',
                'Drawing and sheet dimensions: head_length and bb_width stay the finished values.',
                'The 17-column tube purchase CSV of #208: its procurement allowance stays separate.',
            ],
            'zero_allowance': 'With no allowance the cut length equals the finished length and the report equals the baseline.',
        },
    }


def allocation(report):
    def part(member, spec, cut, trims=(0.0, 0.0), reversed=False):
        return {'member': member, 'spec': spec, 'cut_mm': cut, 'trim_start_mm': trims[0],
                'trim_end_mm': trims[1], 'reversed': reversed}

    def piece(id, spec, length):
        return {'id': id, 'spec': spec, 'length_mm': length}

    plain, zona_a, zona_l = 'CUSTOM-25.4x0.9', 'ZONA12750', 'ZONL12670'
    cases = [
        {
            'id': 'kerf_and_offcut',
            'why': 'Plain gauge: parts pack first-fit decreasing; each part consumes its cut length plus one kerf.',
            'kerf_mm': 2.5,
            'stock': [piece('P1', plain, 1000.0)],
            'parts': [part('chain_bridge', plain, 120.0), part('seat_bridge', plain, 95.0), part('extra_tube_1', plain, 300.0)],
            'expected': {'pieces': [{'id': 'P1', 'cuts': [['extra_tube_1', 0.0, 300.0], ['chain_bridge', 302.5, 422.5],
                                                          ['seat_bridge', 425.0, 520.0]], 'offcut_mm': 477.5}],
                         'buy': []},
        },
        {
            'id': 'butt_layout_blocks_length_packing',
            'why': ('ZONA12750 butts are 60/40/410/40/200 mm. The down tube keeps its declared trims; '
                    'the 100 mm start-butt part fits the 120 mm offcut by length, but the offcut is the '
                    '200 mm end butt, so it takes the start of a second piece.'),
            'kerf_mm': 2.5,
            'stock': [piece('P1', zona_a, 750.0), piece('P2', zona_a, 750.0)],
            'parts': [part('down_tube', zona_a, 620.0, (10.0, 120.0)), part('extra_tube_1', zona_a, 100.0, (0.0, 650.0))],
            'expected': {'pieces': [{'id': 'P1', 'cuts': [['down_tube', 10.0, 630.0]], 'offcut_mm': 117.5},
                                    {'id': 'P2', 'cuts': [['extra_tube_1', 0.0, 100.0]], 'offcut_mm': 647.5}],
                         'buy': []},
        },
        {
            'id': 'reversed_orientation',
            'why': ('A reversed member runs from the stock end: with trims 15 (member start) and 30 '
                    '(member end) on 670 mm stock it occupies 30–655 mm from the stock start.'),
            'kerf_mm': 2.5,
            'stock': [piece('P1', zona_l, 670.0)],
            'parts': [part('top_tube', zona_l, 625.0, (15.0, 30.0), reversed=True)],
            'expected': {'pieces': [{'id': 'P1', 'cuts': [['top_tube', 30.0, 655.0]], 'reversed': ['top_tube'],
                                     'offcut_mm': 12.5}], 'buy': []},
        },
        {
            'id': 'insufficient_length_buys',
            'why': 'Trim plus cut (780 mm) exceeds every 750 mm piece: the member is bought, not squeezed.',
            'kerf_mm': 2.5,
            'stock': [piece('P1', zona_a, 750.0)],
            'parts': [part('down_tube', zona_a, 770.0, (10.0, 0.0))],
            'expected': {'pieces': [{'id': 'P1', 'cuts': [], 'offcut_mm': 750.0}], 'buy': [{'member': 'down_tube', 'spec': zona_a}]},
        },
        {
            'id': 'one_piece_never_twice',
            'why': 'Two 480 mm stays and one 500 mm piece: one stay gets the piece, the other is bought.',
            'kerf_mm': 2.5,
            'stock': [piece('P1', plain, 500.0)],
            'parts': [part('seatstay_left', plain, 480.0), part('seatstay_drive', plain, 480.0)],
            'expected': {'pieces': [{'id': 'P1', 'cuts': [['seatstay_left', 0.0, 480.0]], 'offcut_mm': 17.5}],
                         'buy': [{'member': 'seatstay_drive', 'spec': plain}]},
        },
    ]
    return {
        'issue': 240,
        'status': 'Landed: crates/bikecraft-core/src/stock.rs replays every case; the matcher is reused by #247.',
        'conventions': {
            'positions': 'Cut intervals are [from, to] in mm from the stock piece start.',
            'kerf': ('Each cut consumes one kerf after its interval. offcut_mm = stock length − end of the last '
                     'interval − kerf (the whole piece when unused); material before the first interval is a declared trim.'),
            'butted': 'A butted piece serves one member at its declared trims and orientation; its offcut is not repacked.',
            'allocation': 'A non-consuming estimate (user decision of 2026-12-10): stock is not reserved.',
        },
        'catalog_butts_mm': {'ZONA12750': [60.0, 40.0, 410.0, 40.0, 200.0], 'ZONL12670': [60.0, 40.0, 410.0, 40.0, 120.0]},
        'cases': cases,
        'baseline': {'document': ROAD, 'cutlist': cut_rows(report)},
    }


def labels(report, document):
    seams = {}
    for joint in ('top_head', 'top_seat', 'down_head', 'down_bb_seat'):
        result = native_runtime.run('frame.miter', {'document': document, 'joint': joint})
        source = result['source']
        seams[joint] = rounded({
            'role': source['role'],
            'origin_mm': source['origin_mm'],
            'inward_axis': source['inward_axis'],
            'seam_direction': source['seam_direction'],
            'quarter_turn_direction': source['quarter_turn_direction'],
            'wrap_mm': result['wrap_mm'],
            'status': result['status'],
        })
    rows = cut_rows(report)
    return {
        'issue': 241,
        'status': 'Fixture only. #241 waits for the canonical seam of #225/#230 and the cut lengths of #235/#245.',
        'document': ROAD,
        'baseline': {
            'seam_note': ('Current wrap templates put 0° on the upper seam (seam_direction) at X=0; '
                          'labels must point their 0° arrow at the same generator for the same end.'),
            'ends': seams,
            'cut_lengths_mm': {m: rows[m]['developed_length_mm'] for m in ('top_tube', 'down_tube')},
        },
        'expected': {
            'opposite_ends': 'top_head and top_seat are the two ends of top_tube: each label shows its own end and the same seam generator.',
            'paper_mm': {'A4': [210.0, 297.0], 'US Letter': [215.9, 279.4]},
            'margin_mm': 10.0,
            'calibration_mark_mm': 100.0,
            'pdf_scale': '1:1; a printed 100 mm calibration mark measures 100 mm.',
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    document = road()
    report = native_runtime.run('frame.workshop', {'document': document})
    files = {
        'allowance-245.json': allowance(report, document),
        'stock-240.json': allocation(report),
        'labels-241.json': labels(report, document),
    }
    stamp = commit()
    failed = False
    for name, data in files.items():
        path = OUT / name
        if args.check:
            old = json.loads(path.read_text())
            old.pop('generated_at', None)
            if old != json.loads(json.dumps(data)):
                print(f'{name}: differs from the core output', file=sys.stderr)
                failed = True
            continue
        OUT.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({'generated_at': stamp, **data}, indent=2, ensure_ascii=False) + '\n')
        print(f'wrote {path.relative_to(ROOT)}')
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
