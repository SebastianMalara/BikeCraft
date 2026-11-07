import json
import math
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.assembly import AssemblyDocument
from bikecraft.solidcraft import build_assembly, compile_assembly


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def core(request):
    def call(operation, payload, error=None):
        response = request.param({'contract_version': 1, 'operation': operation, 'payload': payload})
        if error:
            assert not response['ok'] and error in response['errors'][0]['message'], response
        else:
            assert response['ok'], response
            return response['result']
    return call


def set_pump(core, document, changes):
    return core('assembly.pump', {'document': document, 'changes': changes})['document']


def test_parallel_pump_bounds_and_stroke(core):
    frame = core('project.new', {'preset': 'road'})['document']
    doc = set_pump(core, frame, {})
    result = core('assembly.solve', {'document': doc})
    pump = result['pump']
    host = result['geometry']['tubes']['top_tube']
    tangent = [(b-a) / host['length'] for a, b in zip(host['start'], host['end'])]
    surface = [a + 40*t for a, t in zip(host['start'], tangent)]
    radius = host['stock']['od'] / 2
    # At clock -90° the round profile's outward normal is [t.z, 0, -t.x].
    assert pump['surface_anchor_mm'] == pytest.approx(
        [surface[0] + radius*tangent[2], 0, surface[2] - radius*tangent[0]])
    assert math.dist(*pump['axis_mm']) == pytest.approx(380)
    assert pump['minimum_length_mm'] == 360
    # Handle OD 30, lift 15.05 and offset 6. All other cylinders are farther.
    for row in pump['clearance'].values():
        assert row['lower_mm'] <= 6.05 <= row['upper_mm'] + 1e-8
        assert row['status'] == 'separated'

    stroke = set_pump(core, doc, {'travel_mm': 80, 'compression_mm': 80, 'tilt_deg': -4, 'offset_mm': 25})
    states = core('assembly.solve', {'document': stroke})['pump']['clearance']
    assert states['installed']['status'] == 'separated'
    assert states['extended']['status'] == states['travel']['status'] == 'overlap'


def test_pump_on_bent_rolled_tube_follows_reference_and_roll(core):
    frame = core('project.new', {'preset': 'road'})['document']
    stock = {'source': 'test', 'stock_length_mm': 900, 'roll_deg': 30,
             'stations': [{'s_mm': s, 'kind': 'oval', 'width_mm': 42, 'height_mm': 32, 'wall_mm': 1}
                          for s in (0, 900)],
             'bends': [{'fraction': .45, 'offset_mm': 30, 'radius_mm': 65}]}
    frame = core('project.geometry', {'document': frame, 'changes': {'tube_overrides': {'down_tube': stock}}})['document']
    cockpit = core('assembly.front_end', {'document': frame})['document']
    tube = core('assembly.solve', {'document': cockpit})['geometry']['tubing']['down_tube']['path']
    arc = next(piece for piece in tube['segments'] if piece['kind'] == 'arc')
    station = (arc['s0_mm'] + arc['s1_mm']) / 2
    doc = set_pump(core, cockpit, {'tube': 'down_tube', 'reference': 'end', 'distance_mm': tube['length_mm'] - station,
                                  'clock_deg': 0, 'head_at_anchor': False, 'head_roll_deg': 90})
    report = core('assembly.solve', {'document': doc})['pump']
    point = report['surface_anchor_mm']
    assert report['station_mm'] == pytest.approx(station)
    assert point[1] == pytest.approx(1 / math.hypot(2*math.cos(math.pi/6)/42, 2*math.sin(math.pi/6)/32))
    assert math.hypot(point[0] - arc['center_mm'][0], point[2] - arc['center_mm'][2]) == pytest.approx(65)
    head = next(p for p in report['primitives'] if p['id'] == 'head')
    assert head['end_mm'] == pytest.approx(report['axis_mm'][1])
    nozzle = next(p for p in report['primitives'] if p['id'] == 'nozzle')
    assert nozzle['start_mm'][1] == pytest.approx(head['start_mm'][1])
    assert core('document.normalize', {'document': doc})['document'] == doc
    changed = core('project.geometry', {'document': doc, 'changes': {'reach': 400}})['document']
    assert changed['pump'] == doc['pump']
    assert core('assembly.solve', {'document': changed})['pump']['surface_anchor_mm'] != point
    assert 'pump' not in set_pump(core, changed, None)


def test_pump_errors_and_mass_inventory(core):
    frame = core('project.new', {'preset': 'road'})['document']
    core('assembly.pump', {'document': frame, 'changes': {'compression_mm': 31}}, 'Pump compression')
    core('assembly.pump', {'document': frame, 'changes': {'distance_mm': 999}}, 'anchor lies beyond')
    doc = set_pump(core, frame, {})
    inventory = core('assembly.solve', {'document': doc})['mass_properties']['inventory']
    assert next(row for row in inventory if row['id'] == 'frame_pump')['status'] == 'missing'


def sample():
    frame = native_runtime.run('project.new', {'preset': 'road'})['document']
    return set_pump(native_runtime.run, frame, {
        'reference': 'end', 'head_at_anchor': False, 'head_roll_deg': 90, 'tilt_deg': 3,
    })


def test_pump_feeds_svg_and_cad():
    doc = sample()
    for view in ('side', 'top'):
        assert 'data-pump-part="nozzle"' in native_runtime.preview(doc, view)['svg']
    plan = compile_assembly(AssemblyDocument.model_validate(doc))
    assert plan['assembly']['pump'] == native_runtime.preview(doc)['pump']
    assert 'pump_shaft' in json.dumps(plan['commands'])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_pump_solidcraft_and_step(tmp_path):
    result = await build_assembly(AssemblyDocument.model_validate(sample()), root=tmp_path)
    validation = json.loads((Path(result['directory']) / 'validation.json').read_text())
    assert len(validation['pump_checks']) == 5
    assert all(row['passed'] for row in validation['pump_checks'])
    assert Path(result['step']).read_text().startswith('ISO-10303-21')
