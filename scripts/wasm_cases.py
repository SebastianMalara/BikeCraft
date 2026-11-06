#!/usr/bin/env python3
"""Generate deterministic Python and native reference cases for browser WASM parity."""
import copy
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from bikecraft.assembly import load_project
from bikecraft.reference_engine import execute
from bikecraft.studio import reference_preview as preview
from bikecraft.projects import geometry_controls

FIXTURES = ROOT / 'tests/fixtures/core_contract/v1'
CATALOG = ROOT / 'src/bikecraft/data/catalog.json'


def main():
    manifest = json.loads((FIXTURES / 'manifest.json').read_text())
    documents = {entry['id']: json.loads((FIXTURES / entry['path']).read_text())
                 for entry in manifest['documents']}
    requests = []
    def add(label, operation, payload):
        requests.append({'label': label, 'request': {'contract_version': 1, 'operation': operation,
                                                      'payload': payload, 'request_id': label}})
    for name, document in documents.items():
        operation = 'assembly.solve' if name.startswith('assembly_') else 'frame.solve'
        add(name, operation, {'document': document})
        if not name.startswith('assembly_'):
            add(name + '-interfaces', 'frame.interfaces', {'document': document})
            add(name + '-normalize', 'document.normalize', {'document': document})
    road, gravel, assembly = (documents[k] for k in ('road', 'gravel', 'assembly_flat'))
    add('presets', 'project.presets', {})
    add('new', 'project.new', {'preset': 'road', 'name': 'Parity <bike>'})
    add('compare', 'document.compare', {'before': road, 'after': gravel})
    add('front-end', 'assembly.front_end', {'document': assembly})
    add('cut', 'tube.cut', {'code': 'ZONL12670', 'length': 500, 'trim_start': 23, 'reverse': True})
    add('place', 'component.place', {'request': {'source': {'name': 'source', 'origin_mm': [3,7,11], 'x_axis':[0,1,0], 'z_axis':[1,0,0], 'basis':'proxy'}, 'target': {'name':'target', 'origin_mm':[70,-5,32], 'x_axis':[1,0,0], 'z_axis':[0,1,0], 'basis':'derived'}, 'facing':'opposed', 'roll_deg':47, 'offset_mm':23}})
    target = copy.deepcopy(road)
    target['geometry']['reach'] += 4
    target['geometry']['stack'] += 4
    controls = geometry_controls(load_project(target))
    for mode, fields in [('reach_stack', ('reach','stack')),
                         ('effective_top_tube_stack', ('effective_top_tube','stack')),
                         ('effective_top_tube_angle', ('effective_top_tube','top_tube_angle')),
                         ('front_center_head_length', ('front_center','head_length'))]:
        add('mode-'+mode, 'project.geometry', {'document':road, 'mode':mode,
                                                'values':{key:controls[key] for key in fields}})
    locked = copy.deepcopy(gravel); locked['constraints']['locked_fields'] = ['reach']
    add('lock-error', 'project.geometry', {'document':locked, 'changes': {'reach':locked['geometry']['reach']+4}})
    add('invalid-mode', 'project.geometry', {'document':road, 'mode':'unknown', 'values':{}})
    binary = ROOT / 'target/release/bikecraft-core-cli'
    data = ''.join(json.dumps(case['request'], allow_nan=False)+'\n' for case in requests)
    result = subprocess.run([str(binary), '--catalog', str(CATALOG)], input=data, capture_output=True, text=True, check=True)
    native = [json.loads(line) for line in result.stdout.splitlines()]
    if len(native) != len(requests): raise RuntimeError('Native engine returned an unexpected number of responses')
    for case, response in zip(requests, native):
        case['python'] = execute(case['request'])
        case['native'] = response
    previews = []
    for name, document in documents.items():
        model = load_project(document)
        for view in ('side', 'top', 'cockpit'):
            if view == 'cockpit' and not name.startswith('assembly_'): continue
            previews.append({'label':name+'-'+view, 'document':document, 'view':view,
                             'python':preview(model, view)})
    print(json.dumps({'cases': requests, 'previews':previews, 'resources':{'tubes':json.loads(CATALOG.read_text())['tubes']}}, allow_nan=False))

if __name__ == '__main__': main()
