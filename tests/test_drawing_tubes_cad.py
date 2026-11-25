"""The drawing's fitted tube remains identifiable after native and neutral CAD import."""
import json
import math
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import build_frame
from bikecraft.step_ocp import build_step_from_document


def fitted_frame():
    source = Path(__file__).parents[1] / 'examples/braced-diamond-study.json'
    frame = json.loads(source.read_text())
    member = frame['topology']['extra_tubes'][0]
    member.update(id='tube-1', material='steel', diameter_mm=16, wall_mm=.9)
    return frame


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft CLI')
async def test_fitted_tube_native_step_and_workshop(tmp_path):
    raw = fitted_frame()
    report = await build_frame(FrameSpec.model_validate(raw), root=tmp_path)
    folder = Path(report['directory'])
    validation = json.loads((folder / 'validation.json').read_text())
    body = next(b for b in validation['step_roundtrip']['body_checks'] if b['body'] == 'extra_tube_tube_1')
    assert body['closed'] and body['shells'] == 1 and body['miter_topology_passed']
    assert body['relative_volume_error'] < .001
    drawing = native_runtime.preview(raw)
    stock = drawing['tube_details']['extra_tube_tube-1']['fabrication']
    row = next(m for m in native_runtime.run('frame.workshop', {'document': raw})['cutlist']['members']
               if m['id'] == 'extra_tube_tube-1')
    assert stock['cuts'] == row['cuts'] and stock['finished'] == row['finished']
    assert {cut['joint'] for cut in row['cuts']} == {'extra:tube-1:start', 'extra:tube-1:end'}


def test_fitted_tube_ocp_reopened_axial_span(tmp_path):
    pytest.importorskip('OCP')
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
    from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt, gp_Trsf
    from bikecraft.step_ocp import _load_ocp, _measure, _solids

    raw = fitted_frame()
    step = tmp_path / 'fitted.step'
    report = build_step_from_document(raw, step)
    g = native_runtime.run('frame.solve', {'document': raw, 'space': 'ground'})
    tube = g['extra_tubes'][0]
    axis = [b - a for a, b in zip(tube['start'], tube['end'])]
    local = gp_Trsf()
    local.SetTransformation(gp_Ax3(gp_Pnt(*tube['start']), gp_Dir(*axis)))
    ocp = _load_ocp()
    reader = ocp['STEPControl_Reader']()
    assert reader.ReadFile(str(step)) == ocp['IFSelect_RetDone']
    reader.TransferRoots()
    volume = report['bodies']['extra_tube-1']['volume_mm3']
    solids = [s for s in _solids(ocp, reader.OneShape())
              if math.isclose(_measure(ocp, s, 'body')['volume_mm3'], volume, rel_tol=1e-7)]
    assert len(solids) == 1
    aligned = BRepBuilderAPI_Transform(solids[0], local, True).Shape()
    lower, upper = _measure(ocp, aligned, 'tube-1')['bbox_mm']
    assert upper[2] - lower[2] == pytest.approx(tube['fabrication']['finished']['axial_envelope_mm'], abs=.02)
