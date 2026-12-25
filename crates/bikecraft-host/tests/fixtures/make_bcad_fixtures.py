"""Write the .bcad parity fixtures of bikecraft-host from the Python reference
(src/bikecraft/bcad.py). Run from the repository root:

    PYTHONPATH=src python crates/bikecraft-host/tests/fixtures/make_bcad_fixtures.py

Each case is <name>.bcad (the input) and <name>.json: {"preset", "result"} with the
Python document and report, or {"preset", "error"} with its message.
"""
import json
from pathlib import Path

from bikecraft.bcad import import_bcad

HERE = Path(__file__).parent / 'bcad'
DTD = '<!DOCTYPE properties SYSTEM "http://java.sun.com/dtd/properties.dtd">'
ROOT = Path(__file__).resolve().parents[4]


def bcad(fields):
    return '<?xml version="1.0" encoding="UTF-8"?>\n' + DTD + '\n<properties>' + ''.join(
        f'<entry key="{key}">{value}</entry>' for key, value in fields.items()) + '</properties>'


CASES = {
    'contract-fixture': ('road', (ROOT / 'tests/fixtures/core_contract/v1/bcad_geometry.bcad').read_text(encoding='utf-8')),
    'reach-stack-bom': ('road', '﻿' + bcad({'Version': '15.0', 'Head angle': 73,
        'Top tube front center measure style': 3, 'FCD textfield': 392.3, 'Stack': 565.6,
        'Head tube length textfield': 145, 'BB measure style': 0, 'BB textfield': 70,
        'CS measure style': 0, 'CS textfield': 405, 'Seat tube length': 466, 'ST measure style': 0,
        'Wheel diameter front': 674, 'Wheel diameter rear': 674, 'Wheel width rear': 23,
        'Seat angle': 82, 'Private notes': 'excluded from output'})),
    'front-center-bb-height': ('road', bcad({'Top tube front center measure style': 1, 'FCD textfield': 595,
        'Head tube length textfield': 150, 'BB measure style': 1, 'BB textfield': 267})),
    'effective-top-tube': ('road', bcad({'Top tube front center measure style': 0, 'FCD textfield': 553,
        'Top tube angle textfield': 7.9, 'ST measure style': 1, 'Seat tube length': 515})),
    'missing-pair': ('road', bcad({'Top tube front center measure style': 3, 'FCD textfield': 650, 'Head angle': 73})),
    'unsupported-modes-gravel': ('gravel', bcad({'Top tube front center measure style': 2, 'FCD textfield': 500,
        'Stack': 850, 'BB measure style': 9, 'BB textfield': 300,
        'CS measure style': 1, 'CS textfield': 15, 'Head angle': 71})),
    'comment-and-whitespace': ('blank', '<?xml version="1.0"?>\n' + DTD + '\n<properties version="1.0">\n'
        '  <comment>BikeCAD Pro</comment>\n  <!-- a comment -->\n  <entry key="Head angle"> 71.5 </entry>\n'
        '  <entry key="Version">bad version</entry>\n  <entry key="Wheel diameter front">700</entry>\n</properties>\n'),
    # Level by construction: the fork, lower stack and head tube close the front
    # axle at the rear axle's height (equal wheels). Synthetic numbers.
    'level-fork': ('road', bcad({'Version': '20.1', 'Head angle': 72,
        'Top tube front center measure style': 3, 'FCD textfield': 380, 'Stack': 571,
        'BB measure style': 0, 'BB textfield': 72, 'CS measure style': 0, 'CS textfield': 415,
        'Head tube length textfield': 150, 'Lower stack height': 10, 'Fork type': 0,
        'ForkLengthMeasurement0': 1, 'FORK0L': 380, 'FORK0R': 47,
        'Wheel diameter front': 680, 'Wheel diameter rear': 680})),
    'error-entity': ('road','<!DOCTYPE properties [<!ENTITY x "data">]><properties>&x;</properties>'),
    'error-not-properties': ('road', '<unsupported/>'),
    'error-nul': ('road', '\x00<properties/>'),
    'error-latin1': ('road', '<?xml version="1.0" encoding="ISO-8859-1"?><properties/>'),
    'error-duplicate': ('road', '<properties><entry key="Head angle">72</entry><entry key="Head angle">73</entry></properties>'),
    'error-nested': ('road', '<properties><entry key="a"><b/></entry></properties>'),
    'error-tail': ('road', '<properties><entry key="a">1</entry>text</properties>'),
    'error-nan': ('road', bcad({'Head angle': 'NaN'})),
    'error-overflow': ('road', bcad({'Head angle': '1e309'})),
    'error-no-geometry': ('road', bcad({'Version': '15.0'})),
    'error-bad-xml': ('road', '<properties><entry key="a">1</properties>'),
}

for name, (preset, text) in CASES.items():
    (HERE / f'{name}.bcad').write_bytes(text.encode('utf-8'))
    # The Rust host still writes "BCAD" where Python now writes ".bcad" (default
    # project name and error texts): the fixtures hold the Rust wording.
    try:
        result = import_bcad(text, preset, name='Progetto BCAD')
        out = {'preset': preset, 'result': result}
    except ValueError as exc:
        out = {'preset': preset, 'error': str(exc).replace('.bcad', 'BCAD')}
    (HERE / f'{name}.json').write_text(json.dumps(out, ensure_ascii=False, indent=1) + '\n', encoding='utf-8')
    print(name, 'error' if 'error' in out else 'ok', out.get('error', ''))
