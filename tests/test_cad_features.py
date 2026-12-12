"""Frame features in the native CAD plan and STEP (#231), checked with OCP.

The fixture carries two cage bosses and a 30° slotted port on the down tube,
a vent and a guide with a stop on the top tube, and an M5 boss and a drain in
the BB shell. The reopened STEP must keep one solid per plan body, and each
hole must leave cylinder faces at the resolved feature points, along the tool.
"""
import importlib.util
import json
import math
from pathlib import Path

import pytest

from bikecraft import native_runtime

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'tests/fixtures/cad_features/feature-frame.json'
HAS_OCP = importlib.util.find_spec('OCP') is not None


def run(operation, payload):
    return native_runtime.run(operation, payload)


def native_step():
    if not native_runtime.binary_path().is_file():
        return False
    try:
        run('project.cad_step', {'document': {}})
    except Exception as error:  # noqa: BLE001 - the CLI names the missing operation
        return 'Unknown operation' not in str(error)
    return True


pytestmark = [
    pytest.mark.skipif(not HAS_OCP, reason='Requires the optional OCP dependency'),
    pytest.mark.skipif(not native_step(), reason='Requires a native core built with --features step'),
]


def sub(a, b):
    return [x - y for x, y in zip(a, b)]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def unit(a):
    n = math.sqrt(dot(a, a))
    return [x / n for x in a]


def reopen(path):
    """Solids in file order, each with its volume and cylinder faces."""
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepGProp import BRepGProp
    from OCP.GeomAbs import GeomAbs_Cylinder
    from OCP.GProp import GProp_GProps
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.STEPControl import STEPControl_Reader
    from OCP.TopAbs import TopAbs_FACE, TopAbs_SOLID
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS

    reader = STEPControl_Reader()
    assert reader.ReadFile(str(path)) == IFSelect_RetDone
    assert reader.TransferRoots() > 0
    solids = []
    explorer = TopExp_Explorer(reader.OneShape(), TopAbs_SOLID)
    while explorer.More():
        shape = explorer.Current()
        assert BRepCheck_Analyzer(shape).IsValid()
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(shape, props)
        cylinders = []
        faces = TopExp_Explorer(shape, TopAbs_FACE)
        while faces.More():
            surface = BRepAdaptor_Surface(TopoDS.Face(faces.Current()))
            if surface.GetType() == GeomAbs_Cylinder:
                cylinder = surface.Cylinder()
                axis = cylinder.Axis()
                origin, direction = axis.Location(), axis.Direction()
                cylinders.append((cylinder.Radius(), [origin.X(), origin.Y(), origin.Z()],
                                  [direction.X(), direction.Y(), direction.Z()]))
            faces.Next()
        solids.append((props.Mass(), cylinders))
        explorer.Next()
    return solids


def has_cylinder(cylinders, radius, point, axis):
    """A cylinder face of `radius` whose axis is parallel to `axis` through `point`."""
    for r, origin, direction in cylinders:
        if abs(r - radius) > 1e-4 or abs(abs(dot(direction, axis)) - 1) > 1e-6:
            continue
        offset = sub(point, origin)
        off_axis = sub(offset, [dot(offset, direction) * d for d in direction])
        if math.sqrt(dot(off_axis, off_axis)) < 0.01:
            return True
    return False


def test_feature_step_keeps_bodies_volumes_and_hole_positions(tmp_path):
    document = json.loads(FIXTURE.read_text(encoding='utf-8'))
    plan = run('project.cad_plan', {'document': document})
    solved = run('assembly.solve', {'document': document, 'space': 'ground'})
    exported = run('project.cad_step', {'document': document})
    path = tmp_path / 'features.step'
    path.write_text(exported['step'], encoding='utf-8')
    solids = reopen(path)
    names = [body['name'] for body in plan['bodies']]
    assert len(solids) == len(names) == exported['report']['solid_count']
    assert {'feature_bottle_boss_1', 'feature_bottle_boss_2', 'feature_guide-bolt_boss_1',
            'feature_guide_base', 'feature_stop_1_stop', 'envelope_bottle_cage_1'} <= set(names)
    for (volume, _), row in zip(solids, exported['report']['bodies']):
        assert volume == pytest.approx(row['reopened_volume_mm3'], rel=1e-6)

    # Hole centres come from the resolved feature rows, not the CAD plan.
    resolved = {}
    for mount in solved['accessories']['mounts']:
        for boss in mount['bosses']:
            resolved[boss['placement']['feature_id']] = boss['placement']['surface_mm']
    for guide in solved['cables']['guides']:
        resolved[guide['id']] = guide['placement']['surface_mm']
    holes = plan['features']['holes']
    assert sorted(h['id'] for h in holes) == sorted(
        ['bottle_boss_1', 'bottle_boss_2', 'port', 'vent', 'drain', 'guide-bolt_boss_1'])
    for hole in holes:
        assert hole['center_mm'] == pytest.approx(resolved[hole['id']], abs=1e-9)
        _, cylinders = solids[names.index(hole['host'])]
        axis, long = unit(hole['axis']), unit(hole['long_axis'])
        across = cross(axis, long)
        a, b, r = hole['length_mm'] / 2, hole['width_mm'] / 2, hole['end_radius_mm']
        corners = {(sx * (a - r), sy * (b - r)) for sx in (-1, 1) for sy in (-1, 1)}
        for x, y in corners:
            point = [c + x * l + y * s for c, l, s in zip(hole['center_mm'], long, across)]
            assert has_cylinder(cylinders, r, point, axis), (hole['id'], x, y)

    # The 30° port is drilled along its tool, not the surface normal.
    port = next(h for h in holes if h['id'] == 'port')
    guide = next(g for g in solved['cables']['guides'] if g['id'] == 'port')
    assert port['axis'] == pytest.approx(guide['tool']['tool_axis'], abs=1e-4)
    assert guide['tool']['tool_angle_deg'] == pytest.approx(30)
    assert abs(dot(unit(port['axis']), guide['placement']['radial'])) < math.cos(math.radians(29))

    # Each drilled tube lost about the wall its holes cross.
    for host in ('down_tube', 'top_tube', 'bb_shell'):
        body = next(b for b in plan['bodies'] if b['name'] == host)
        assert body['kind'] == 'drilled'
        base = body['base']
        if base['kind'] == 'bb_shell':
            stock = math.pi * (base['diameter'] ** 2 - base['bore'] ** 2) * base['width'] / 4
        else:
            profile = base['profile']
            moment = sum((s0 * r1 - s1 * r0) * (r0 + r1) / 6
                          for (s0, r0), (s1, r1) in zip(profile, profile[1:] + profile[:1]))
            stock = 2 * math.pi * abs(moment)
        volume, _ = solids[names.index(host)]
        assert 0 < stock - volume < 0.01 * stock, host


@pytest.mark.parametrize(('style', 'section'), [
    ('flats', None), ('square', None), ('flats', 'oval'), ('square', 'rectangular'),
])
def test_shifter_step_keeps_bores_on_bosses_and_down_tube_intact(tmp_path, style, section):
    pair = {'id': 'shift', 'equipment': 'bosses', 'thread': 'M5',
            'placement': {'reference': 'joint', 'joint': 'down_head_joint', 'offset_mm': -120, 'angle_deg': 90},
            'trunnions': {'style': style, 'routing': 'stops', 'flat_deg': 20}}
    frame = run('project.new', {'preset': 'road'})['document']
    if section:
        frame['geometry']['tube_overrides'] = {'down_tube': {
            'stock_length_mm': 1000, 'source': 'Test section',
            'stations': [{'kind': section, 's_mm': station, 'width_mm': 40, 'height_mm': 28,
                          'wall_mm': 1.2, 'corner_radius_mm': 3 if section == 'rectangular' else 0}
                         for station in (0, 1000)],
        }}
    document = run('assembly.accessories', {'document': frame, 'mounts': [pair]})['document']
    plan = run('project.cad_plan', {'document': document})
    assert plan['features']['holes'] == []
    solved = run('assembly.solve', {'document': document, 'space': 'ground'})
    path = tmp_path / 'shifters.step'
    path.write_text(run('project.cad_step', {'document': document})['step'])
    solids = dict(zip([b['name'] for b in plan['bodies']], reopen(path), strict=True))
    for boss in solved['accessories']['mounts'][0]['bosses']:
        name = 'feature_' + boss['placement']['feature_id']
        assert has_cylinder(solids[name][1], 2.5, boss['base_mm'], boss['axis'])
        assert not has_cylinder(solids['down_tube'][1], 2.5, boss['base_mm'], boss['axis'])


def test_tapered_rectangle_slot_reopens_on_the_drill_axis(tmp_path):
    document = run('project.new', {'preset': 'road'})['document']
    document['geometry']['tube_overrides'] = {'down_tube': {
        'stock_length_mm': 1000, 'source': 'Tapered rectangle',
        'stations': [
            dict(s_mm=0, kind='rectangular', width_mm=44, height_mm=34, wall_mm=1, corner_radius_mm=4),
            dict(s_mm=1000, kind='rectangular', width_mm=51, height_mm=40, wall_mm=2, corner_radius_mm=5),
        ],
    }}
    slot = dict(id='slot', kind='port', tube='down_tube', length_mm=12, width_mm=4,
                channels=1, stand_off_mm=0, placement=dict(offset_mm=410, angle_deg=0),
                tool=dict(tilt_along_deg=20, tilt_side_deg=10, slot_angle_deg=35))
    document = run('assembly.cables', {'document': document, 'changes': {'guides': [slot]}})['document']
    payload = {'document': document, 'space': 'frame'}
    row, = run('frame.workshop', {'document': document})['drilling']['holes']
    guide, = run('assembly.solve', payload)['cables']['guides']
    assert row['port_status'] == 'cad_cut'
    assert not run('project.cad_mesh', payload).get('markers')
    path = tmp_path / 'slot.step'
    path.write_text(run('project.cad_step', {**payload, 'body_name': 'down_tube'})['step'], encoding='utf-8')
    (_, cylinders), = reopen(path)
    for offset in (-4, 4):
        center = [x + offset * u for x, u in zip(row['surface_mm'], guide['tool']['slot_axis'])]
        assert has_cylinder(cylinders, 2, center, row['axis'])
