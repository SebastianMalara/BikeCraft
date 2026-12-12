"""Joining methods per joint (#232): CLI and MCP round trips, rejections and legacy parity."""
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import native_runtime, server

FIXTURES = Path('tests/fixtures/core_contract/v1')
MIXED = {'default': {'method': 'tig', 'gap_mm': 0.1},
         'joints': {'top_head': {'method': 'fillet_brazed', 'fillet_radius_mm': 8},
                    'seat_left_seat': {'method': 'lugged_brazed', 'socket_depth_mm': 25},
                    'chain_drive_bb': {'gap_mm': 0.2}}}


def fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def joining(document, changes=None):
    return native_runtime.run('project.joining', {'document': document, 'changes': changes})


def cli(*args):
    return subprocess.run([sys.executable, '-m', 'bikecraft.cli', *map(str, args)], text=True, capture_output=True,
                          env={**os.environ, 'PYTHONPATH': str(Path('src').resolve())})


def by_id(report):
    return {row['id']: row for row in report['joints']}


def test_joining_cli_and_mcp_round_trip(tmp_path):
    rear = fixture('rear_miters')
    spec, changes = tmp_path / 'frame.json', tmp_path / 'changes.json'
    spec.write_text(json.dumps(rear))
    changes.write_text(json.dumps(MIXED))
    written = cli('joining', spec, '--changes', changes)
    assert written.returncode == 0, written.stderr
    document = json.loads(written.stdout)
    assert document['geometry']['joining'] == MIXED
    spec.write_text(written.stdout)
    read = cli('joining', spec)
    assert read.returncode == 0, read.stderr
    rows = by_id(json.loads(read.stdout))
    assert list(rows)[:9] == ['seat_bb', 'top_head', 'top_seat', 'down_head', 'down_bb_seat',
                              'seat_left_seat', 'seat_drive_seat', 'chain_left_bb', 'chain_drive_bb']
    assert rows['top_head']['method'] == 'fillet_brazed' and rows['top_head']['source'] == 'joint'
    assert rows['seat_left_seat']['parameters']['socket_depth_mm'] == {'value': 25.0, 'source': 'joint'}
    assert rows['seat_left_seat']['parameters']['filler_alloy'] == {'value': 'silver_56', 'source': 'method'}
    assert rows['chain_drive_bb']['method'] == 'tig' and rows['chain_drive_bb']['source'] == 'frame'
    assert rows['chain_drive_bb']['parameters']['gap_mm'] == {'value': 0.2, 'source': 'joint'}
    assert rows['down_head']['parameters']['gap_mm'] == {'value': 0.1, 'source': 'frame'}
    # The MCP tool reads the same report and clears an override.
    mcp = server.project_joining(document)
    assert mcp['joining']['joints'] == json.loads(read.stdout)['joints']
    cleared = server.project_joining(document, {'joints': {'top_head': None}})
    assert by_id(cleared['joining'])['top_head']['source'] == 'frame'
    assert 'top_head' not in cleared['document']['geometry']['joining']['joints']


def test_joining_rejects_invalid_and_incompatible_edits(tmp_path):
    road = fixture('road')
    for changes in ({'default': {'method': 'tig', 'gap_mm': 0.6}},
                    {'default': {'method': 'bonded', 'gap_mm': 0.1}},
                    {'joints': {'nope': {'method': 'tig'}}},
                    {'joints': {'top_head': {'gap_mm': 0.1}}}):
        with pytest.raises(native_runtime.NativeCoreError):
            joining(road, changes)
    titanium = json.loads(json.dumps(road))
    titanium['geometry']['top_tube']['code'] = 'MTO317T101'
    with pytest.raises(native_runtime.NativeCoreError, match='fillet_brazed cannot join titanium'):
        joining(titanium, {'default': {'method': 'fillet_brazed'}})
    spec = tmp_path / 'frame.json'
    spec.write_text(json.dumps(titanium))
    changes = tmp_path / 'changes.json'
    changes.write_text(json.dumps({'default': {'method': 'lugged_brazed'}}))
    failed = cli('joining', spec, '--changes', changes)
    assert failed.returncode == 2 and 'lugged_brazed cannot join titanium' in failed.stderr
    # A geometry edit that makes a brazed frame titanium is refused as well.
    brazed = joining(road, {'default': {'method': 'fillet_brazed'}})['document']
    top = dict(brazed['geometry']['top_tube'], code='MTO317T101')
    with pytest.raises(native_runtime.NativeCoreError, match='cannot join titanium'):
        native_runtime.run('project.geometry', {'document': brazed, 'changes': {'top_tube': top}})


def test_legacy_project_is_unset_and_unchanged():
    rear = fixture('rear_miters')
    report = joining(rear)
    assert report['document']['geometry'].get('joining') is None
    assert {row['source'] for row in report['joining']['joints']} == {'unset'}
    joined = joining(rear, MIXED)['document']
    # Joining never moves the geometry.
    before, after = (native_runtime.run('frame.solve', {'document': d}) for d in (report['document'], joined))
    assert strip_joining(before) == strip_joining(after)
    # The cuts and lengths follow the method (#233, #235): the unset project
    # keeps the zero-gap miter, the joined one names its method and the TIG
    # gap shortens the down tube.
    miter = {d: native_runtime.run('frame.miter', {'document': doc, 'joint': 'top_head'})['cut_profile']
             for d, doc in (('unset', report['document']), ('joined', joined))}
    assert (miter['unset']['method'], miter['unset']['kind'], miter['unset']['gap_mm']) == (None, 'miter', 0)
    assert miter['joined']['method'] == 'fillet_brazed'
    cut = {}
    for name, doc in (('unset', report['document']), ('joined', joined)):
        members = native_runtime.run('frame.workshop', {'document': doc})['cutlist']['members']
        cut[name] = next(m for m in members if m['id'] == 'down_tube')['lengths']['cut_mm']
    assert cut['joined'] < cut['unset']


def strip_joining(value):
    # The joining method, and the venting heat advisory read from it (#229).
    if isinstance(value, dict):
        heat = {'heat_methods', 'warnings'} if 'unvented' in value else {'heat_methods'}
        return {k: strip_joining(v) for k, v in value.items() if k != 'joining' and k not in heat}
    if isinstance(value, list):
        return [strip_joining(v) for v in value]
    return value


def test_joining_edits_pass_the_frame_lock_in_both_engines():
    from bikecraft.specifications import SpecDocument
    from bikecraft.projects import apply_geometry_transaction
    locked = fixture('rear_miters')
    locked['constraints']['frame_locked'] = True
    native = native_runtime.run('project.geometry', {'document': locked, 'changes': {'joining': MIXED}})
    native = native.get('document', native)
    assert native['geometry']['joining'] == MIXED
    python = apply_geometry_transaction(SpecDocument.model_validate(locked), changes={'joining': MIXED})
    assert python.model_dump(mode='json')['geometry']['joining'] == MIXED
