"""Continuous two-parameter bounds and independent tire witnesses."""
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

from bikecraft import native_runtime
from bikecraft.steering import signed_section_distance


def document():
    frame = native_runtime.run('project.new', {'preset':'road'})['document']
    return native_runtime.run('assembly.front_end', {'document':frame, 'changes':{
        'suspension':{'travel_mm':100, 'compression_mm':23.5}}})['document']


def rotate(point, origin, axis, degrees):
    x = [p-o for p,o in zip(point,origin)]
    angle = math.radians(degrees)
    cross = [axis[1]*x[2]-axis[2]*x[1], axis[2]*x[0]-axis[0]*x[2], axis[0]*x[1]-axis[1]*x[0]]
    dot = sum(a*b for a,b in zip(axis,x))
    return [o + v*math.cos(angle) + c*math.sin(angle) + a*dot*(1-math.cos(angle))
            for o,v,c,a in zip(origin,x,cross,axis)]


def test_joint_envelope_bounds_continuous_rectangle_and_witnesses():
    doc = document()
    original = copy.deepcopy(doc)
    payload = {'document':doc, 'from_deg':-30, 'to_deg':30, 'max_step_deg':15,
               'max_step_mm':25, 'tolerance_mm':1}
    report = native_runtime.run('project.fork_steering_envelope', payload)
    assert report['angles'] == [-30,-15,0,15,30]
    assert report['compression_samples_mm'] == [0,23.5,25,50,75,100]
    summary = report['tire_to_down_tube']
    assert summary['status'] == 'overlap' and summary['lower_mm'] <= summary['upper_mm'] < 0
    assert doc == original
    solved = native_runtime.run('assembly.solve', {'document':doc})
    axis = solved['geometry']['steering_axis']
    origin = solved['geometry']['points']['head_top']
    axle = solved['wheels']['front']['center_mm']
    profile = solved['wheels']['front']['profiles']['tire']
    # Full section revolved around the axle is contained by the reported bound,
    # including intermediate angles along every profile edge.
    for lateral, radius in profile:
        for i in range(72):
            t = 2*math.pi*i/72
            p = [axle[0]+radius*math.cos(t), axle[1]+lateral, axle[2]+radius*math.sin(t)]
            delta = [x-y for x,y in zip(p,origin)]
            projection = sum(x*y for x,y in zip(delta,axis))
            radial = math.sqrt(sum((x-projection*y)**2 for x,y in zip(delta,axis)))
            assert radial <= report['tire_axis_radius_bound_mm'] + 1e-8
    # Independently reconstruct a returned sample's signed tire distance from its witness.
    angle_index = report['angles'].index(summary['worst_angle_deg'])
    compression_index = report['compression_samples_mm'].index(summary['worst_compression_mm'])
    row = report['grid'][angle_index][compression_index]['clearance']
    witness = rotate(row['witness_mm'], origin, axis, -summary['worst_angle_deg'])
    compression = summary['worst_compression_mm']
    center = [a+(compression-23.5)*v for a,v in zip(axle,axis)]
    x,y,z = [a-b for a,b in zip(witness,center)]
    assert signed_section_distance((y, math.hypot(x,z)), profile) == pytest.approx(row['upper_mm'], abs=1e-5)
    for angle, compression in [(-22,12), (7,37), (24,88), (30,100)]:
        changed = native_runtime.run('assembly.front_end', {'document':doc, 'changes':{
            'suspension':{'travel_mm':100, 'compression_mm':compression}}})['document']
        pose = native_runtime.run('project.steering', {'document':changed,'analysis':'front','angle_deg':angle})
        point = pose['front_clearances']['tire_to_down_tube']
        assert summary['lower_mm'] <= point['upper_mm'] + 1e-8
    straight = native_runtime.run('project.fork_travel', {'document':doc,'max_step_mm':25,'steering_angle_deg':0})
    assert report['crown_to_tire'] == straight['clearances']['crown_to_tire']


@pytest.mark.parametrize('fork_length, expected', [(450, 'indeterminate'), (500, 'separated')])
def test_conservative_classification_when_sampled_poses_are_clear(fork_length, expected):
    frame = native_runtime.run('project.new', {'preset':'road'})['document']
    frame = native_runtime.run('project.geometry', {'document':frame,'changes':{'fork_length':fork_length}})['document']
    doc = native_runtime.run('assembly.front_end', {'document':frame,'changes':{
        'suspension':{'travel_mm':60,'compression_mm':10}}})['document']
    report = native_runtime.run('project.fork_steering_envelope', {'document':doc,
        'from_deg':-10,'to_deg':10,'max_step_deg':10,'max_step_mm':20})
    assert report['tire_to_down_tube']['status'] == expected
    assert all(sample['clearance']['lower_mm'] > 0 for row in report['grid'] for sample in row)
    if expected == 'indeterminate':
        assert report['tire_to_down_tube']['lower_mm'] <= 0 < report['tire_to_down_tube']['upper_mm']
    else:
        assert report['tire_to_down_tube']['lower_mm'] > 0


def test_tiny_nonzero_angle_interval_keeps_two_endpoints():
    result = native_runtime.run('project.fork_steering_envelope', {'document':document(),
        'from_deg':0, 'to_deg':5e-324, 'max_step_mm':25})
    assert len(result['angles']) == 2
    assert math.isfinite(result['tire_to_down_tube']['lower_mm'])


def test_requires_telescopic_fork():
    frame = native_runtime.run('project.new', {'preset':'road'})['document']
    with pytest.raises(native_runtime.NativeCoreError, match='telescopic fork'):
        native_runtime.run('project.fork_steering_envelope', {'document':frame})


@pytest.mark.parametrize('options', [
    {'from_deg':0,'to_deg':0}, {'from_deg':-111}, {'to_deg':111},
    {'max_step_deg':4}, {'max_step_mm':2}, {'tolerance_mm':0},
    {'from_deg':True}, {'from_deg':-110,'to_deg':110,'max_step_deg':5,'max_step_mm':2.5},
])
def test_invalid_or_oversized_grids_fail(options):
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.run('project.fork_steering_envelope', {'document':document(), **options})


@pytest.mark.asyncio
async def test_cli_and_mcp_share_envelope(tmp_path):
    doc = document()
    path = tmp_path/'suspension.json'
    path.write_text(json.dumps(doc))
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    output = subprocess.check_output([sys.executable,'-m','bikecraft.cli','fork-steering-envelope',str(path),
                                      '--from-deg=-15','--to-deg=15','--max-step-deg=15','--max-step-mm=25'],
                                     text=True,env=env)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            result = await session.call_tool('project_fork_steering_envelope', {'document':doc,
                'from_deg':-15,'to_deg':15,'max_step_deg':15,'max_step_mm':25})
            assert not result.isError, result
            from bikecraft.solidcraft import decode_result
            assert json.loads(output) == decode_result(result)
