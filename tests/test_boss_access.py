"""Explicit, bounded study of modeled bottle/boss access pairs."""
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

from bikecraft import native_runtime, reference_engine
from bikecraft.solidcraft import decode_result


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def core(request):
    def call(operation, payload, ok=True):
        response = request.param({'contract_version': 1, 'operation': operation, 'payload': payload})
        assert response['ok'] is ok, response
        return response['result'] if ok else response
    return call


def fixture(core, offset=-20, equipment='bottle'):
    document = core('project.new', {'preset':'road'})['document']
    return core('assembly.accessories', {'document':document, 'mounts':[
        {'id':'water','tube':'down_tube','equipment':equipment,'bottle_height_mm':60 if offset == 120 else 190,
         'bottle_offset_mm':offset}]})['document']


def test_boss_capsule_witness_and_unmodeled_scope(core):
    document = fixture(core)
    original = copy.deepcopy(document)
    config = {'tool_radius_mm':5, 'approach_length_mm':100}
    solved = core('assembly.solve', {'document':document})
    report = core('project.boss_access', {'document':document, 'configuration':config})
    assert report['scope'] == 'modeled_bottle_pairs_only' and len(report['rows']) == 2
    bottle = next(p for p in solved['accessories']['primitives'] if p['id'] == 'water_bottle')
    start, end = bottle['start_mm'], bottle['end_mm']
    axis = [b-a for a,b in zip(start,end)]
    length = math.sqrt(sum(v*v for v in axis))
    axis = [v / length for v in axis]
    for row, boss in zip(report['rows'], solved['accessories']['mounts'][0]['bosses'], strict=True):
        assert row['insertion_direction'] == pytest.approx([-v for v in boss['axis']])
        corridor = row['corridor']
        assert corridor['start_mm'] == pytest.approx(boss['face_mm'])
        assert math.dist(corridor['start_mm'], corridor['end_mm']) == pytest.approx(100)
        assert corridor['radius_mm'] == 5 and corridor['kind'] == 'capsule'
        assert corridor['end_caps'] == 'hemispherical' and corridor['inward_cap_depth_mm'] == 5
        pair, = row['bottle_pairs']
        assert pair['status'] == 'overlap' and pair['lower_mm'] <= pair['upper_mm'] < 0
        point = pair['witness_center_mm']
        # The witness center itself lies inside the independently checked finite cylinder.
        relative = [p-s for p,s in zip(point,start)]
        axial = sum(a*b for a,b in zip(relative,axis))
        radial = math.sqrt(sum((v-axial*a)**2 for v,a in zip(relative,axis)))
        assert 0 < axial < length and radial < bottle['diameter_mm']/2
    assert document == original
    empty = core('project.boss_access', {'document':core('project.new', {'preset':'road'})['document'], 'configuration':config})
    assert empty == {'scope':'modeled_bottle_pairs_only', 'rows':[]}
    absent = core('project.boss_access', {'document':fixture(core, equipment='bosses'), 'configuration':config})
    assert all(row['bottle_status'] == 'not_evaluated' and not row['bottle_pairs'] for row in absent['rows'])
    clear = core('project.boss_access', {'document':fixture(core, offset=120), 'configuration':config})
    assert all(row['bottle_pairs'][0]['status'] == 'separated' and row['bottle_pairs'][0]['lower_mm'] > 0
               for row in clear['rows'])


def test_cage_ring_obstructions_bound_independent_wall_and_axial_witnesses(core):
    document = fixture(core, offset=-41.8, equipment='cage')
    config = {'tool_radius_mm':2, 'approach_length_mm':32}
    legacy = core('project.boss_access', {'document':document, 'configuration':config})
    assert legacy == core('project.boss_access', {
        'document':document, 'configuration':{**config, 'include_cage_rings':False}})
    assert all('cage_ring_pairs' not in row for row in legacy['rows'])
    result = core('project.boss_access', {
        'document':document, 'configuration':{**config, 'include_cage_rings':True}})
    assert result['scope'] == 'modeled_bottle_and_cage_ring_pairs'
    row = result['rows'][0]
    assert row['bottle_status'] == 'not_evaluated'
    assert row['cage_rail_pairs'] == [{'rail_id':'water_rail', 'mount_id':'water',
                                      'status':'not_evaluated', 'reason':'rail_fastener_openings_not_modeled'}]
    first, second = row['cage_ring_pairs']
    assert (first['ring_id'], first['status']) == ('water_cage_1', 'overlap')
    assert (second['ring_id'], second['status']) == ('water_cage_2', 'separated')
    # At 5 mm from the first boss face the tool center lies midway through
    # the 2 mm radial wall at the first ring's axial midplane.
    face, witness = row['face_mm'], first['witness_center_mm']
    assert math.dist(face, witness) == pytest.approx(5)
    # The second ring is axially 68.4 mm away. In the same radial band the
    # exact gap subtracts its 3 mm half-thickness and the 2 mm tool radius.
    for pair, exact in [(first, -3.), (second, 190 * (.58 - .22) - 3 - 2)]:
        assert pair['lower_mm'] <= exact <= pair['upper_mm']
        assert pair['upper_mm'] == pytest.approx(exact, abs=2e-7)


def rack_tool_fixture(core):
    document = core('project.new', {'preset':'road'})['document']
    # With the 40 mm collar allowance the upper rack rod starts lower at the
    # stay. A boss 451 mm from the BB still intersects both test obstacles
    # in their respective rack setups, with a clear tilted approach below.
    return core('assembly.accessories', {'document':document, 'mounts':[
        {'id':'seat', 'tube':'seat_tube', 'count':1, 'distance_mm':451, 'clock_deg':0, 'equipment':'bosses'},
    ]})['document']


def test_rack_tool_obstructions_use_finite_rods_and_oriented_deck(core):
    document = rack_tool_fixture(core)
    config = {'tool_radius_mm':2, 'approach_length_mm':80, 'include_rear_rack':True}
    absent, = core('project.boss_access', {'document':document, 'configuration':config})['rows']
    assert absent['rear_rack_status'] == 'not_evaluated' and absent['rear_rack_pairs'] == []

    for changes, blocked in [
        ({'deck_offset_mm':150, 'deck_height_mm':370, 'deck_thickness_mm':16}, 'deck'),
        ({'deck_offset_mm':200, 'deck_height_mm':380, 'deck_length_mm':350,
          'upper_fraction':.08, 'rod_diameter_mm':18}, 'upper_left'),
    ]:
        equipped = core('assembly.rack', {'document':document, 'changes':changes})['document']
        original = copy.deepcopy(equipped)
        request = {'document':equipped, 'configuration':config}
        result = core('project.boss_access', request)
        assert result['scope'] == 'modeled_bottle_and_rear_rack_pairs'
        row, = result['rows']
        assert row['rear_rack_status'] == 'pairs_evaluated'
        parts = {p['id']: p for p in core('assembly.solve', {'document':equipped})['rack']['primitives']}
        pairs = {p['part_id']: p for p in row['rear_rack_pairs']}
        assert pairs.keys() == parts.keys() == {'deck', 'upper_left', 'lower_left', 'upper_drive', 'lower_drive'}
        assert {key for key, pair in pairs.items() if pair['status'] == 'overlap'} == {blocked}
        assert all(pair['status'] == 'separated' for key, pair in pairs.items() if key != blocked)
        hit, part = pairs[blocked], parts[blocked]
        witness = hit['witness_center_mm']
        assert witness[::2] == pytest.approx(row['face_mm'][::2])
        assert 0 <= witness[1] - row['face_mm'][1] <= 80

        if blocked == 'deck':
            relative = [p - c for p, c in zip(witness, part['center_mm'])]
            face_gaps = [size / 2 - abs(sum(a * b for a, b in zip(relative, part[f'{axis}_axis'])))
                         for axis, size in zip('xyz', part['dimensions_mm'])]
            # The normal of the nearest face has no Y component, so this
            # penetration is also maximal anywhere on the lateral approach.
            assert min(face_gaps) == face_gaps[2] > 0 and part['z_axis'][1] == 0
            exact = -face_gaps[2] - config['tool_radius_mm']
            assert hit['lower_mm'] <= exact <= hit['upper_mm']
        else:
            start, end = part['start_mm'], part['end_mm']
            axis = [(b-a) / math.dist(start, end) for a, b in zip(start, end)]
            offset = [p - a for p, a in zip(witness, start)]
            axial = sum(a * b for a, b in zip(axis, offset))
            radial = math.dist(offset, [axial * a for a in axis])
            assert 0 < axial < math.dist(start, end) and radial < part['diameter_mm'] / 2
        assert equipped == original
        legacy = core('project.boss_access', {'document':equipped, 'configuration':{
            'tool_radius_mm':2, 'approach_length_mm':80}})
        assert legacy == core('project.boss_access', {'document':equipped, 'configuration':{
            **config, 'include_rear_rack':False}})
        assert 'rear_rack_pairs' not in legacy['rows'][0]


def test_declared_tool_pose_avoids_a_rod_without_changing_bolt_axis(core):
    document = rack_tool_fixture(core)
    document['accessories'].append({'id':'other','tube':'down_tube','equipment':'bosses','count':1})
    document = core('assembly.rack', {'document':document, 'changes':{
        'deck_offset_mm':200,'deck_height_mm':380,'deck_length_mm':350,
        'upper_fraction':.08,'rod_diameter_mm':18}})['document']
    original = copy.deepcopy(document)
    configuration = {'tool_radius_mm':2,'approach_length_mm':80,'include_rear_rack':True}
    baseline = core('project.boss_access', {'document':document,'configuration':configuration})
    direction = [math.sqrt(3)/2, .5, 0]
    approach = {'mount_id':'seat','boss_index':1,'outward_direction':direction}
    tilted = core('project.boss_access', {'document':document,'configuration':{
        **configuration,'tool_approach':approach}})
    before, other = baseline['rows']
    after, unaffected = tilted['rows']
    assert unaffected == other
    assert after['insertion_direction'] == before['insertion_direction'] == [0,-1,0]
    assert after['corridor']['start_mm'] == before['corridor']['start_mm']
    end = after['corridor']['end_mm']
    assert [b-a for a,b in zip(after['face_mm'],end)] == pytest.approx([80*v for v in direction])
    assert after['tool_approach']['outward_direction'] == pytest.approx(direction)
    assert after['tool_approach']['angle_from_boss_axis_deg'] == pytest.approx(60)
    assert before['rear_rack_pairs'][1]['part_id'] == after['rear_rack_pairs'][1]['part_id'] == 'upper_left'
    assert before['rear_rack_pairs'][1]['status'] == 'overlap'
    assert after['rear_rack_pairs'][1]['status'] == 'separated'

    # Independent lower bound: distance between the infinite axis lines
    # minus the two radii. Restricting both axes to their segments can only
    # increase this gap, and the flat-ended rod is inside its full capsule.
    rod = core('assembly.solve', {'document':document})['rack']['primitives'][1]
    dx, dy, dz = [b-a for a,b in zip(rod['start_mm'],rod['end_mm'])]
    x, y, _ = direction
    normal = [y*dz, -x*dz, x*dy-y*dx]
    offset = [a-b for a,b in zip(after['face_mm'],rod['start_mm'])]
    gap = abs(sum(a*b for a,b in zip(offset,normal))) / math.hypot(*normal) - rod['diameter_mm']/2 - 2
    assert gap == pytest.approx(7.62799089) and gap > 0
    assert after['rear_rack_pairs'][1]['lower_mm'] > 0
    assert core('project.boss_access', {'document':document,'configuration':{
        **configuration,'tool_approach':None}}) == baseline
    assert document == original


@pytest.mark.parametrize('changes', [
    {'outward_direction':[0,-1,0]}, {'outward_direction':[1,0,0]},
    {'outward_direction':[0,2,0]}, {'outward_direction':[0,True,0]},
    {'outward_direction':[0,1]}, {'mount_id':'missing'}, {'boss_index':2},
    {'boss_index':True}, {'extra':0},
])
def test_invalid_declared_tool_orientation_is_rejected(core, changes):
    document = rack_tool_fixture(core)
    original = copy.deepcopy(document)
    approach = {'mount_id':'seat','boss_index':1,'outward_direction':[0,1,0],**changes}
    error = core('project.boss_access', {'document':document,'configuration':{
        'tool_radius_mm':2,'approach_length_mm':80,'tool_approach':approach}}, ok=False)
    assert 'result' not in error and document == original


@pytest.mark.parametrize('configuration', [{}, {'tool_radius_mm':0,'approach_length_mm':100},
    {'tool_radius_mm':5,'approach_length_mm':301}, {'tool_radius_mm':True,'approach_length_mm':100},
    {'tool_radius_mm':5,'approach_length_mm':100,'unknown':1},
    {'tool_radius_mm':5,'approach_length_mm':100,'include_frame_tubes':1},
    {'tool_radius_mm':5,'approach_length_mm':100,'include_seat_tube':1},
    {'tool_radius_mm':5,'approach_length_mm':100,'include_cage_rings':1},
    {'tool_radius_mm':5,'approach_length_mm':100,'include_rear_rack':1}])
def test_invalid_tool_geometry_is_rejected(core, configuration):
    doc = fixture(core)
    original = copy.deepcopy(doc)
    assert 'result' not in core('project.boss_access', {'document':doc, 'configuration':configuration}, ok=False)
    assert doc == original


@pytest.mark.asyncio
@pytest.mark.parametrize('rack', [False, True], ids=['bottle', 'rack'])
async def test_cli_mcp_agree_for_same_saved_assembly(tmp_path, rack):
    def ref(operation, payload):
        response = reference_engine.execute({'contract_version':1,'operation':operation,'payload':payload})
        assert response['ok'], response
        return response['result']
    document = fixture(ref)
    configuration = {'tool_radius_mm':5, 'approach_length_mm':100, 'include_frame_tubes':True,
                     'include_seat_tube':True, 'include_cage_rings':True}
    if rack:
        document = ref('assembly.rack', {'document':rack_tool_fixture(ref), 'changes':{
            'deck_offset_mm':150, 'deck_height_mm':370, 'deck_thickness_mm':16}})['document']
        configuration['include_rear_rack'] = True
        configuration['tool_approach'] = {'mount_id':'seat','boss_index':1,
                                           'outward_direction':[math.sqrt(3)/2,.5,0]}
    project, parameters = tmp_path/'project.json', tmp_path/'tool.json'
    project.write_text(json.dumps(document)); parameters.write_text(json.dumps(configuration))
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    output = subprocess.check_output([sys.executable, '-m','bikecraft.cli', 'boss-access', str(project),
                                      '--configuration', str(parameters)], text=True, env=env)
    spec = StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=env)
    async with stdio_client(spec) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('project_boss_access', {'document':document, 'configuration':configuration})
            assert not result.isError
            report = json.loads(output)
            assert report == decode_result(result)
            if rack:
                assert report['rows'][0]['rear_rack_pairs'][0]['status'] == 'overlap'
                assert report['rows'][0]['tool_approach']['angle_from_boss_axis_deg'] == pytest.approx(60)


def test_tangent_is_indeterminate_in_both_engines():
    def request(engine, operation, payload):
        result = engine({'contract_version':1, 'operation':operation, 'payload':payload})
        assert result['ok'], result
        return result['result']
    doc = request(reference_engine.execute, 'project.new', {'preset':'road'})['document']
    doc = request(reference_engine.execute, 'assembly.accessories', {'document':doc, 'mounts':[
        {'id':'water','equipment':'bottle','bottle_height_mm':60,'bottle_offset_mm':10}]})['document']
    payload = {'document':doc, 'configuration':{'tool_radius_mm':10, 'approach_length_mm':100}}
    ref = request(reference_engine.execute, 'project.boss_access', payload)
    native = request(native_runtime.execute, 'project.boss_access', payload)
    for left, right in zip(ref['rows'], native['rows'], strict=True):
        a, b = left['bottle_pairs'][0], right['bottle_pairs'][0]
        assert a['status'] == b['status']
        assert a['lower_mm'] == pytest.approx(b['lower_mm'], abs=1e-6)
        assert a['upper_mm'] == pytest.approx(b['upper_mm'], abs=1e-6)
    pair = ref['rows'][0]['bottle_pairs'][0]
    assert pair['status'] == 'indeterminate' and pair['lower_mm'] <= 0 <= pair['upper_mm']



def test_frame_pair_witness_lies_inside_nonhost_tube(core):
    road = core('project.new', {'preset': 'road'})['document']
    document = core('assembly.accessories', {'document': road, 'mounts': [
        {'id':'tool', 'tube':'down_tube', 'distance_mm':400, 'clock_deg':90, 'count':1, 'equipment':'bosses'},
    ]})['document']
    config = {'tool_radius_mm':10, 'approach_length_mm':250}
    default = core('project.boss_access', {'document':document, 'configuration':config})
    row, = core('project.boss_access', {'document':document,
        'configuration':{**config, 'include_frame_tubes':True}})['rows']
    assert 'frame_tube_pairs' not in default['rows'][0]
    assert row['bottle_status'] == 'not_evaluated'
    top, head = row['frame_tube_pairs']
    assert [top['tube_id'], head['tube_id']] == ['top_tube', 'head_tube']
    assert top['status'] == 'overlap' and top['upper_mm'] < 0
    assert head['status'] == 'separated' and head['lower_mm'] > 0

    def separation(point, origin, end):
        delta = [b - a for a, b in zip(origin, end, strict=True)]
        offset = [p - a for p, a in zip(point, origin, strict=True)]
        fraction = sum(a * b for a, b in zip(delta, offset, strict=True)) / sum(v * v for v in delta)
        projected = [a + max(0, min(1, fraction)) * d for a, d in zip(origin, delta, strict=True)]
        return fraction, math.dist(point, projected)

    solved = core('assembly.solve', {'document':document})
    tube = solved['geometry']['tubes']['top_tube']
    point = top['witness_mm']
    station, radial = separation(point, tube['start'], tube['end'])
    assert 0 <= station <= 1 and radial < tube['stock']['od'] / 2
    corridor = row['corridor']
    _, clearance = separation(point, corridor['start_mm'], corridor['end_mm'])
    assert clearance - config['tool_radius_mm'] == pytest.approx(top['upper_mm'], abs=1e-6)


def test_seat_tube_tool_obstruction_has_independent_witness(core):
    frame = core('project.new', {'preset':'road'})['document']
    document = core('assembly.accessories', {'document':frame,'mounts':[
        {'id':'tool','tube':'down_tube','distance_mm':10,'clock_deg':45,
         'count':1,'equipment':'bosses'}]})['document']
    config = {'tool_radius_mm':10,'approach_length_mm':250,'include_seat_tube':True}
    report = core('project.boss_access', {'document':document,'configuration':config})
    row, = report['rows']
    pair, = row['frame_tube_pairs']
    assert pair['tube_id'] == 'seat_tube' and pair['tube_basis'] == 'straight_ellipse'
    assert pair['status'] == 'overlap' and pair['upper_mm'] < 0
    solved = core('assembly.solve', {'document':document})
    start,end = (solved['geometry']['points'][name] for name in ('bb','seat_top'))
    point = pair['witness_mm']
    def line_distance(a,b,p):
        v = [y-x for x,y in zip(a,b)]
        w = [x-y for x,y in zip(p,a)]
        t = max(0,min(1,sum(x*y for x,y in zip(v,w))/sum(x*x for x in v)))
        return t,math.dist(p,[x+t*y for x,y in zip(a,v)])
    t,radial = line_distance(start,end,point)
    assert 0 <= t <= 1 and radial < document['frame']['geometry']['seat_od']/2
    corridor = row['corridor']
    _, tool_distance = line_distance(corridor['start_mm'],corridor['end_mm'],point)
    assert tool_distance < corridor['radius_mm']
    assert tool_distance-corridor['radius_mm'] == pytest.approx(pair['upper_mm'],abs=1e-6)
    unchanged = core('project.boss_access', {'document':document,'configuration':{
        'tool_radius_mm':10,'approach_length_mm':250}})
    assert 'frame_tube_pairs' not in unchanged['rows'][0]
    clear_doc = core('assembly.accessories', {'document':frame,'mounts':[
        {'id':'tool','tube':'down_tube','distance_mm':100,'clock_deg':0,
         'count':1,'equipment':'bosses'}]})['document']
    clear, = core('project.boss_access',{'document':clear_doc,'configuration':config})['rows'][0]['frame_tube_pairs']
    assert clear['status'] == 'separated' and clear['lower_mm'] > 0


def test_seat_host_excluded_and_unsupported_bend_explicit(core):
    frame = core('project.new', {'preset':'road'})['document']
    config = {'tool_radius_mm':10,'approach_length_mm':250,'include_seat_tube':True}
    seat_host = core('assembly.accessories', {'document':frame,'mounts':[
        {'id':'tool','tube':'seat_tube','count':1,'equipment':'bosses'}]})['document']
    row, = core('project.boss_access',{'document':seat_host,'configuration':config})['rows']
    assert row['frame_tube_pairs'] == []
    bent = core('project.geometry', {'document':frame,'changes':{'seat_bend_offset':10}})['document']
    mounted = core('assembly.accessories', {'document':bent,'mounts':[
        {'id':'tool','tube':'down_tube','distance_mm':10,'clock_deg':45,
         'count':1,'equipment':'bosses'}]})['document']
    row, = core('project.boss_access',{'document':mounted,'configuration':config})['rows']
    assert row['frame_tube_pairs'] == [{'tube_id':'seat_tube','status':'not_evaluated',
                                        'reason':'standard_bent_seat_not_supported'}]


def test_custom_bent_seat_uses_profile_bound(core):
    frame = core('project.new', {'preset':'road'})['document']
    stock = {'source':'independent study','stock_length_mm':900,
             'stations':[{'s_mm':s,'kind':'round','width_mm':30,'height_mm':30,'wall_mm':1} for s in (0,900)],
             'bends':[{'fraction':.5,'offset_mm':15,'radius_mm':80}]}
    custom = core('project.geometry', {'document':frame,'changes':{'tube_overrides':{'seat_tube':stock}}})['document']
    mounted = core('assembly.accessories', {'document':custom,'mounts':[
        {'id':'tool','tube':'down_tube','distance_mm':10,'clock_deg':45,
         'count':1,'equipment':'bosses'}]})['document']
    row, = core('project.boss_access',{'document':mounted,'configuration':{
        'tool_radius_mm':10,'approach_length_mm':250,'include_seat_tube':True}})['rows']
    pair, = row['frame_tube_pairs']
    assert pair['tube_id'] == 'seat_tube' and pair['tube_basis'] == 'bounded_profile_envelope'
    assert pair['status'] == 'indeterminate' and pair['lower_mm'] <= 0 <= pair['upper_mm']


def test_seat_clearance_native_reference_parity():
    def call(engine, op, payload):
        reply = engine({'contract_version':1,'operation':op,'payload':payload})
        assert reply['ok'], reply
        return reply['result']
    frame = call(reference_engine.execute,'project.new',{'preset':'road'})['document']
    doc = call(reference_engine.execute,'assembly.accessories',{'document':frame,'mounts':[
        {'id':'tool','tube':'down_tube','distance_mm':10,'clock_deg':45,'count':1,'equipment':'bosses'}]})['document']
    payload = {'document':doc,'configuration':{'tool_radius_mm':10,'approach_length_mm':250,'include_seat_tube':True}}
    reference = call(reference_engine.execute,'project.boss_access',payload)['rows'][0]['frame_tube_pairs'][0]
    native = call(native_runtime.execute,'project.boss_access',payload)['rows'][0]['frame_tube_pairs'][0]
    assert native['status'] == reference['status'] == 'overlap'
    for key in ('lower_mm','upper_mm'):
        assert native[key] == pytest.approx(reference[key],abs=1e-6)
    assert native['witness_mm'] == pytest.approx(reference['witness_mm'],abs=1e-6)
