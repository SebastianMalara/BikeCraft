"""Explicit, non-product rear-clearance assembly and independent geometric witnesses."""
import copy
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from seat_inset_expectations import with_default_seat_inset

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

FIXTURE = Path('tests/fixtures/rear_clearance_assumed_29.json')


def load_fixture():
    return json.loads(FIXTURE.read_text(encoding='utf-8'))


def norm(v):
    return math.sqrt(sum(x*x for x in v))


def cylinder(point, center, radius, half_width):
    radial = math.hypot(point[0]-center[0], point[2]-center[2])-radius
    lateral = abs(point[1]-center[1])-half_width
    return math.hypot(max(radial, 0), max(lateral, 0)) + min(max(radial, lateral), 0)


def tire_distance(point, center, outline):
    # Independent point-to-polygon calculation in axial/radial coordinates.
    x = point[1]-center[1]
    y = math.hypot(point[0]-center[0], point[2]-center[2])
    inside = False
    nearest = math.inf
    for a, b in zip(outline, outline[1:] + outline[:1]):
        dx, dy = b[0]-a[0], b[1]-a[1]
        length2 = dx*dx+dy*dy
        t = max(0, min(1, ((x-a[0])*dx+(y-a[1])*dy)/length2)) if length2 else 0
        nearest = min(nearest, math.hypot(x-a[0]-t*dx, y-a[1]-t*dy))
        if (a[1] > y) != (b[1] > y) and x < a[0]+(y-a[1])*dx/dy:
            inside = not inside
    return -nearest if inside else nearest


def box_distance(point, box):
    relative = [a-b for a,b in zip(point,box['center_mm'])]
    offsets = [abs(sum(a*b for a,b in zip(relative,box[axis]))) - size/2
               for axis,size in zip(('x_axis','y_axis','z_axis'),box['dimensions_mm'])]
    return norm([max(value,0) for value in offsets]) + min(max(offsets),0)


def rows(result):
    return {(row['stay_id'],row['target_id']):row
            for row in result['geometry']['rear_triangle']['clearance']['rows']}


def test_saved_assembly_bounds_phase_and_reopening(tmp_path):
    document = load_fixture()
    assert document['frame']['geometry']['source_id'] == 'user-project'
    assert document['frame']['evidence']['rear_triangle']['basis'] == 'assumed'
    for field in ('chainstay', 'rear_tire_width', 'bb_drop'):
        assert document['frame']['evidence'][field]['basis'] == 'assumed'
    wheel = document['wheels']['rear']
    assert (wheel['tire_bsd_mm'], wheel['tire_width_mm'], wheel['tire_height_mm'], wheel['tire_basis']) == (622,55.88,55.88,'assumed')
    assert document['drivetrain']['chainrings'][0]['outer_diameter_mm'] == 180
    before = native_runtime.run('assembly.solve', {'document':document})
    rowset = rows(before)
    stay = before['geometry']['rear_triangle']['stays']['chain_drive']
    assert stay['segments'][0]['kind'] == 'line' and len(stay['segments']) == 1
    rear = before['wheels']['rear']
    tyre_center, tyre_profile = rear['center_mm'], rear['profiles']['tire']
    ring = before['drivetrain']['sprocket_outer_envelopes'][0]
    crank = next(p for p in before['drivetrain']['primitives'] if p['id'] == 'crank_right')
    arm_length, arm_thickness, arm_width = crank['dimensions_mm']
    checks = {
        'rear_tire': (lambda p: tire_distance(p,tyre_center,tyre_profile), 'overlap'),
        'chainring_0_outer': (lambda p: cylinder(p,ring['center_mm'],ring['radius_mm'],ring['thickness_mm']/2), 'clear'),
        'crank_right': (lambda p: box_distance(p,crank), 'clear'),
        'crank_right_sweep': (lambda p: cylinder(p,[0,crank['center_mm'][1],0],math.hypot(arm_length,arm_width/2),arm_thickness/2), 'clear'),
    }
    a, b = stay['start_mm'], stay['end_mm']
    radius = stay['diameter_mm']/2
    # A dense independent line sample brackets the minimum with its 0.05 mm
    # spacing. This is a numerical witness, not proof of physical fit.
    intervals = math.ceil(math.dist(a,b)/0.05)
    for target,(distance,status) in checks.items():
        row = rowset['chain_drive',target]
        assert row['status'] == status
        witness = distance(row['witness_center_mm'])-radius
        assert row['upper_mm'] == pytest.approx(witness,abs=1e-6)
        dense = min(distance([x+(y-x)*i/intervals for x,y in zip(a,b)])-radius
                    for i in range(intervals+1))
        assert row['lower_mm'] <= dense + 1e-7
        assert row['upper_mm'] <= dense + 0.05 + 1e-7
        if status == 'overlap':
            assert row['upper_mm'] < 0
        else:
            assert row['lower_mm'] > 0
    changed = copy.deepcopy(document)
    changed['drivetrain']['crank_phase_deg'] = 180
    rotated = rows(native_runtime.run('assembly.solve', {'document':changed}))
    assert rotated['chain_drive','crank_right']['upper_mm'] != pytest.approx(rowset['chain_drive','crank_right']['upper_mm'])
    assert rotated['chain_drive','crank_right_sweep'] == rowset['chain_drive','crank_right_sweep']
    path = tmp_path/'reopened.json'
    path.write_text(json.dumps(document,ensure_ascii=False),encoding='utf-8')
    reopened = json.loads(path.read_text(encoding='utf-8'))
    assert reopened == document
    normalized = native_runtime.run('document.normalize', {'document':reopened})['document']
    frame = with_default_seat_inset(document['frame'])
    # In this fixture the two explicit starts intrude into the collar space.
    # Normalization moves each along the straight upper seat axis to -40 mm.
    geometry = frame['geometry']
    angle = math.radians(geometry['seat_angle'])
    top = (-geometry['seat_length'] * math.cos(angle), geometry['seat_length'] * math.sin(angle))
    bend = (-geometry['seat_bend_height'] / math.tan(angle) + geometry['seat_bend_offset'],
            geometry['seat_bend_height'])
    length = math.dist(top, bend)
    axis = [(top[0] - bend[0]) / length, 0, (top[1] - bend[1]) / length]
    actual_stays = normalized['frame']['geometry']['rear_triangle']['stays']
    for role in ('seat_left', 'seat_drive'):
        stay = geometry['rear_triangle']['stays'][role]
        vector = stay['start_offset_mm']
        excess = 40 + sum(a*b for a,b in zip(vector, axis))
        assert excess > 0
        actual = actual_stays[role]['start_offset_mm']
        assert actual == pytest.approx([x - excess*a for x,a in zip(vector, axis)])
        stay['start_offset_mm'] = actual
    assert normalized == {**document, 'frame': frame}
    assert rows(native_runtime.run('assembly.solve', {'document':normalized})) == rowset


@pytest.mark.asyncio
async def test_saved_assembly_cli_and_mcp_agree(tmp_path):
    document = load_fixture()
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve()), 'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    process = subprocess.run([sys.executable,'-m','bikecraft.cli','assembly-solve',str(FIXTURE)],
                             env=env,check=True,capture_output=True,text=True)
    cli = json.loads(process.stdout)
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read,write):
        async with ClientSession(read,write) as session:
            await session.initialize()
            response = await session.call_tool('assembly_solve',{'document':document})
            assert not response.isError, response
            mcp = decode_result(response)
    assert rows(cli) == rows(mcp)
    assert rows(cli)['chain_drive','rear_tire']['status'] == 'overlap'
    assert rows(cli)['chain_drive','chainring_0_outer']['status'] == 'clear'
    assert rows(cli)['chain_drive','crank_right_sweep']['status'] == 'clear'
