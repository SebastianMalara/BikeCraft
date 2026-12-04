"""Studio longtail study: preset agreement, served assets, worker operation and saved-study shape."""
import json
from pathlib import Path
import shutil
import subprocess

import pytest

from bikecraft import native_runtime
from bikecraft.studio import ASSETS

ROOT = Path(__file__).resolve().parents[1]
STUDIO = ROOT / 'src/bikecraft/studio_assets'
node = shutil.which('node')
requires_node = pytest.mark.skipif(node is None, reason='Node is required for the Studio module test')
requires_core = pytest.mark.skipif(not native_runtime.binary_path().is_file(), reason='Requires a local native core build')


def module(script):
    return json.loads(subprocess.run([node, '--input-type=module', '-e', script], cwd=ROOT, check=True,
                                     capture_output=True, text=True, timeout=30).stdout)


@requires_node
def test_studio_preset_is_the_documented_559_406_fixture():
    preset = module("import {LONGTAIL_PRESET} from './src/bikecraft/studio_assets/longtail-preset.js';"
                    "process.stdout.write(JSON.stringify(LONGTAIL_PRESET));")
    assert preset['document'] == json.loads((ROOT / 'examples/longtail-559-406-frame.json').read_text())
    assert preset['configuration'] == json.loads((ROOT / 'examples/longtail-559-406-study.json').read_text())
    assert (preset['document']['geometry']['front_bsd'], preset['document']['geometry']['rear_bsd']) == (559, 406)


@requires_node
def test_saved_study_shape_is_checked_before_the_core():
    result = module("""
import {readStudy, studyDocument, DECK_FIELDS, GEOMETRY_FIELDS} from './src/bikecraft/studio_assets/longtail.js';
const frame = {geometry: {reach: 480}};
const ok = readStudy(JSON.parse(JSON.stringify(studyDocument(frame, {deck_length_mm: 800}))));
const refuse = value => { try { readStudy(value); return false; } catch { return true; } };
process.stdout.write(JSON.stringify({ok: ok.longtail_study_version, refused: [
  refuse({tandem_study_version: 1}), refuse({longtail_study_version: 2, document: frame, configuration: {}}),
  refuse({longtail_study_version: 1, document: {assembly_version: 1}, configuration: {}}),
  refuse({longtail_study_version: 1, document: frame, configuration: {}, extra: 1})],
  deck: DECK_FIELDS, geometry: GEOMETRY_FIELDS}));
""")
    assert result['ok'] == 1 and result['refused'] == [True, True, True, True]
    # UI limits match the core's deck validation and stay inside the frame model's open intervals.
    assert dict((k, [lo, hi]) for k, lo, hi in result['deck']) == {
        'deck_front_from_axle_mm': [-300, 900], 'deck_length_mm': [200, 1500], 'deck_width_mm': [80, 700],
        'deck_thickness_mm': [5, 100], 'deck_top_from_axle_mm': [50, 700], 'min_tire_clearance_mm': [0, 200]}
    assert dict((k, [lo, hi]) for k, lo, hi in result['geometry'])['chainstay'] == [400, 699]


def test_assets_and_worker_expose_the_study():
    assert ASSETS['/longtail.js'][0] == 'longtail.js' and ASSETS['/longtail-preset.js'][0] == 'longtail-preset.js'
    worker = (STUDIO / 'core-worker.js').read_text()
    assert '"project.longtail"' in worker.splitlines()[1], 'read-only operation in the worker'
    page = (STUDIO / 'index.html').read_text()
    presets, studies = page.index('id="topology-presets"'), page.index('id="topology-studies"')
    assert presets < studies
    for study in ('tandem', 'longjohn', 'longtail'):
        assert page.count(f'<button id="topology-study-{study}"') == 1
    assert page.count('class="topology-study-local"') == 2  # Tandem and Long John need the local service


@requires_core
def test_core_contract_lists_longtail_and_solves_the_preset():
    assert '"project.longtail"' in (ROOT / 'docs/specs/core-operations-v1.json').read_text()
    result = native_runtime.run('project.longtail', {
        'document': json.loads((ROOT / 'examples/longtail-559-406-frame.json').read_text()),
        'configuration': json.loads((ROOT / 'examples/longtail-559-406-study.json').read_text())})
    assert result['layout'] == 'longtail' and result['checks']['state'] == 'clear'
