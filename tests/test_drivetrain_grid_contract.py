"""The Studio drivetrain grids only build `drivetrain_changes`; the model validates them.

The layout rules live in `drivetrain-grid-model.js`. These tests run that module
under Node and feed its output to the same validated edit path used by Studio
and MCP, so a gesture can never produce a document the model would reject.
"""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

from bikecraft.assembly import add_drivetrain, load_project, resolve_assembly
from bikecraft.project_edits import apply_project_changes

MODEL = Path('src/bikecraft/studio_assets/drivetrain-grid-model.js').resolve()
pytestmark = pytest.mark.skipif(shutil.which('node') is None, reason='Node is required to run the grid rules')

SCRIPT = """
import fs from 'node:fs';
import * as grid from %s;
const {drivetrain, steps} = JSON.parse(fs.readFileSync(0, 'utf8'));
let current = drivetrain;
const results = [];
for (const step of steps) {
  let changes = null;
  let refused = null;
  try {
    const args = step.args ?? [];
    changes = grid[step.op](current, step.key, ...args, ...(step.options ? [step.options] : []));
  } catch (error) { refused = error.code; }
  if (changes) current = {...current, ...changes};
  results.push({changes, refused});
}
console.log(JSON.stringify(results));
""" % json.dumps(MODEL.as_uri())


def run_steps(drivetrain, steps):
    out = subprocess.run(['node', '--input-type=module', '-e', SCRIPT], input=json.dumps({'drivetrain': drivetrain, 'steps': steps}),
                         capture_output=True, text=True, check=True)
    return json.loads(out.stdout)


def project():
    return add_drivetrain(load_project(json.loads(Path('examples/albarda-custom-assembly.json').read_text())))


def apply(assembly, changes):
    return apply_project_changes(assembly, {}, {}, drivetrain_changes=changes)


def test_fifty_then_forty_two_from_an_emptied_bar_is_accepted_by_the_model():
    assembly = project()
    drive = assembly.drivetrain.model_dump(mode='json')
    first, second = run_steps(drive, [
        {'op': 'addElement', 'key': 'chainrings', 'args': [50], 'options': {'cleared': True}},
        {'op': 'addElement', 'key': 'chainrings', 'args': [42]},
    ])
    one = apply(assembly, first['changes'])
    assert [ring.teeth for ring in one.drivetrain.chainrings] == [50]
    assert len(resolve_assembly(one)['drivetrain']['metrics']['combinations']) == len(one.drivetrain.cassette)
    two = apply(one, second['changes'])
    assert [ring.teeth for ring in two.drivetrain.chainrings] == [50, 42]
    ratios = {(c['chainring_index'], c['cog_index']): c['ratio'] for c in resolve_assembly(two)['drivetrain']['metrics']['combinations']}
    assert ratios[(0, 0)] == pytest.approx(50 / two.drivetrain.cassette[0].teeth)
    assert ratios[(1, 0)] == pytest.approx(42 / two.drivetrain.cassette[0].teeth)
    # Everything outside the two lists is untouched.
    assert two.drivetrain.crank_length_mm == assembly.drivetrain.crank_length_mm
    assert two.drivetrain.cassette == assembly.drivetrain.cassette


def test_every_gesture_and_preset_yields_a_valid_document_and_refusals_are_named():
    assembly = project()
    drive = assembly.drivetrain.model_dump(mode='json')
    steps = [
        {'op': 'addElement', 'key': 'chainrings', 'args': [30]},
        {'op': 'addElement', 'key': 'chainrings', 'args': [20]},
        {'op': 'addElement', 'key': 'chainrings', 'args': [40]},
        {'op': 'moveElement', 'key': 'chainrings', 'args': [1, 44]},
        {'op': 'moveElement', 'key': 'chainrings', 'args': [1, 24]},
        {'op': 'removeElement', 'key': 'cassette', 'args': [0]},
        {'op': 'addElement', 'key': 'cassette', 'args': [12]},
        {'op': 'selectElement', 'key': 'cassette', 'args': [3]},
        {'op': 'addElement', 'key': 'cassette', 'args': [7]},
    ]
    results = run_steps(drive, steps)
    assert [r['refused'] for r in results] == [None, 'limit', 'limit', None, 'occupied', None, None, None, 'range']
    current = assembly
    for step in results:
        if step['changes']:
            current = apply(current, step['changes'])
    assert [ring.teeth for ring in current.drivetrain.chainrings] == [44, 40, 24]
    assert 11 not in [cog.teeth for cog in current.drivetrain.cassette]
    for key, count in [('chainrings', 3), ('cassette', 10)]:
        for preset in json.loads(subprocess.run(
                ['node', '--input-type=module', '-e', f"import {{PARTS}} from {json.dumps(MODEL.as_uri())}; console.log(JSON.stringify(PARTS.{key}.presets))"],
                capture_output=True, text=True, check=True).stdout):
            [applied] = run_steps(current.drivetrain.model_dump(mode='json'),
                                  [{'op': 'applyPreset', 'key': key, 'args': [preset['teeth']]}])
            checked = apply(current, applied['changes'])
            assert sorted(r.teeth for r in getattr(checked.drivetrain, key)) == sorted(preset['teeth'])
            resolve_assembly(checked)


def test_legacy_rows_keep_their_settings_through_a_gesture():
    assembly = project()
    drive = assembly.drivetrain.model_dump(mode='json')
    bolts = {'count': 4, 'bolt_circle_mm': 64, 'head_diameter_mm': 10, 'inward_projection_mm': 3, 'phase_offset_deg': 0}
    drive['chainrings'] = [
        {'teeth': 36, 'chainline_mm': 52, 'thickness_mm': 3, 'outer_diameter_mm': 160, 'bolt_heads': bolts},
        {'teeth': 24, 'chainline_mm': 40, 'thickness_mm': 3},
    ]
    drive['selected_chainring'] = 0
    legacy = apply(assembly, {'chainrings': drive['chainrings'], 'selected_chainring': 0})
    [added, moved] = run_steps(drive, [
        {'op': 'addElement', 'key': 'chainrings', 'args': [30]},
        {'op': 'moveElement', 'key': 'chainrings', 'args': [0, 38]},
    ])
    after = apply(legacy, added['changes'])
    kept = after.drivetrain.chainrings
    assert [r.teeth for r in kept] == [36, 30, 24]
    assert kept[0] == legacy.drivetrain.chainrings[0] and kept[2] == legacy.drivetrain.chainrings[1]
    assert after.drivetrain.selected_chainring == 0
    shifted = apply(legacy, moved['changes']).drivetrain.chainrings[0]
    assert (shifted.teeth, shifted.chainline_mm, shifted.thickness_mm) == (38, 52, 3)
    assert shifted.bolt_heads == legacy.drivetrain.chainrings[0].bolt_heads
    assert shifted.outer_diameter_mm == 160


@pytest.mark.asyncio
async def test_grid_output_through_mcp_stdio_matches_the_core_and_keeps_other_settings():
    """Direct MCP evidence: grid gestures -> assembly_drivetrain over stdio -> same document as the core."""
    import os
    import sys
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft import native_runtime
    from bikecraft.solidcraft import decode_result

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)) as (r, w):
        async with ClientSession(r, w) as session:
            await session.initialize()
            frame = decode_result(await session.call_tool('project_new', {'preset': 'road'}))['document']
            mounted = decode_result(await session.call_tool('assembly_drivetrain', {
                'document': frame, 'changes': {'crank_phase_deg': 37, 'cadence_rpm': 100}}))
            document = mounted['document']
            drive = document['drivetrain']
            first, second, preset = run_steps(drive, [
                {'op': 'addElement', 'key': 'chainrings', 'args': [50], 'options': {'cleared': True}},
                {'op': 'addElement', 'key': 'chainrings', 'args': [42]},
                {'op': 'applyPreset', 'key': 'cassette', 'args': [[11, 13, 15, 17, 19, 21, 24, 28, 32, 36, 42]]},
            ])
            # Each step is one gesture applied to the document the previous gesture produced.
            current = document
            for step in (first, second, preset):
                changes = step['changes']
                over_mcp = decode_result(await session.call_tool('assembly_drivetrain', {'document': current, 'changes': changes}))
                core = native_runtime.run('assembly.drivetrain', {'document': current, 'changes': changes})
                assert over_mcp['document'] == core['document'], 'MCP and core disagree on the edited document'
                current = over_mcp['document']
                if step is second:
                    solved = over_mcp['drivetrain']
            assert [ring['teeth'] for ring in current['drivetrain']['chainrings']] == [50, 42]
            assert len(current['drivetrain']['cassette']) == 11
            assert current['drivetrain']['crank_phase_deg'] == 37 and current['drivetrain']['cadence_rpm'] == 100
            ratios = {(c['chainring_index'], c['cog_index']): c['ratio'] for c in solved['metrics']['combinations']}
            cog0 = drive['cassette'][0]['teeth']
            assert ratios[(0, 0)] == pytest.approx(50 / cog0) and ratios[(1, 0)] == pytest.approx(42 / cog0)
