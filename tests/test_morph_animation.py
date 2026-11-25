"""Independent witnesses for solved motion and the GIF container."""
import base64
import io
import json
import os
from pathlib import Path
import struct
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

FIXTURES = Path('tests/fixtures/core_contract/v1')


def project(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def gif_blocks(data):
    """Return GIF image blocks, delays and the repeat extension."""
    stream = io.BytesIO(data)
    assert stream.read(6) == b'GIF89a'
    width, height, flags, _, _ = struct.unpack('<HHBBB', stream.read(7))
    if flags & 128:
        stream.read(3 * (2 << (flags & 7)))

    def subblocks():
        chunks = []
        while size := stream.read(1)[0]:
            chunks.append(stream.read(size))
        return chunks

    delays = []
    frames = []
    repeat = None
    while marker := stream.read(1):
        if marker == b';':
            break
        if marker == b'!':
            label = stream.read(1)
            chunks = subblocks()
            if label == b'\xf9':
                delays.append(struct.unpack_from('<H', chunks[0], 1)[0])
            if label == b'\xff' and chunks[0] == b'NETSCAPE2.0':
                repeat = struct.unpack_from('<H', chunks[1], 1)[0]
            continue
        assert marker == b','
        start = stream.tell()
        x, y, w, h, flags = struct.unpack('<HHHHB', stream.read(9))
        assert (x,y,w,h) == (0,0,width,height)
        if flags & 128:
            stream.read(3 * (2 << (flags & 7)))
        stream.read(1)
        subblocks()
        frames.append(data[start:stream.tell()])
    return (width,height), frames, delays, repeat


def test_solved_intermediates_and_fixed_view_box():
    road, gravel = project('road'), project('gravel')
    result = native_runtime.run('studio.morph', {'from':road,'to':gravel,'frame_count':5})
    assert [sample['bb_drop_mm'] for sample in result['samples']] == pytest.approx(
        [70.653742,71.963908,73.318901,74.719183,76.165190], abs=1e-6)
    assert result['from_revision'] == native_runtime.drawing_sheet(road)['sheet']['revision']
    assert result['to_revision'] == native_runtime.drawing_sheet(gravel)['sheet']['revision']
    roots = [frame.split('><svg ',1)[0] for frame in result['frames']]
    assert len(set(roots)) == 1
    assert len(set(result['frames'])) == 5


def test_gif_order_timing_and_cli_output():
    road, gravel = project('road'), project('gravel')
    result = native_runtime.morph_gif(road, gravel, frame_count=4, width_px=240,
                                     delay_ms=110, boomerang=True)
    data = base64.b64decode(result['content_base64'],validate=True)
    dimensions, frames, delays, repeat = gif_blocks(data)
    assert dimensions == (240,result['height_px'])
    assert result['frame_count'] == len(frames) == 6
    assert delays == [11] * 6
    assert repeat == 0
    assert frames[1] == frames[-1] and frames[2] == frames[-2]
    assert len(set(frames)) == 4
    cli = [sys.executable,'-m','bikecraft.cli','morph',str(FIXTURES/'road.json'),str(FIXTURES/'gravel.json'),
           '--frames','4','--width-px','240','--delay-ms','110','--boomerang']
    assert subprocess.check_output(cli) == data
    finite = subprocess.check_output([*cli,'--no-repeat'])
    _, frames, delays, repeat = gif_blocks(finite)
    assert repeat is None and len(frames) == len(delays) == 7
    assert frames[0] == frames[-1]


def test_assembly_with_same_mounted_components_solves_in_between():
    start = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    end = json.loads(json.dumps(start))
    end['frame']['geometry']['reach'] += 8
    result = native_runtime.run('studio.morph', {'from':start,'to':end,'frame_count':3})
    reach = start['frame']['geometry']['reach']
    expected = []
    for value in (reach, reach+4, reach+8):
        start['frame']['geometry']['reach'] = value
        geometry = native_runtime.run('assembly.solve', {'document':start})['geometry']
        expected.append(geometry['ground_points']['head_top'][0])
    assert [sample['reach_mm'] for sample in result['samples']] == expected


def test_incompatible_inputs_are_rejected():
    road, gravel = project('road'), project('gravel')
    assembly = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    with pytest.raises(native_runtime.NativeCoreError,match='condividere') as error:
        native_runtime.morph_gif(road,assembly)
    assert error.value.errors[0]['code'] == 'morph_incompatible'
    for options in ({'frame_count':1},{'width_px':1201},{'delay_ms':33}):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.morph_gif(road,gravel,**options)


def test_steering_gif_reuses_pose_solver_and_fixed_camera():
    document = project('gravel')
    sequence = native_runtime.run('studio.steering_animation', {
        'document':document, 'from_deg':-30, 'to_deg':30, 'frame_count':3, 'analysis':'front',
    })
    assert sequence['camera'] == 'plan_xy'
    assert sequence['analysis'] == 'front'
    assert sequence['revision'] == native_runtime.drawing_sheet(document)['sheet']['revision']
    assert [sample['angle_deg'] for sample in sequence['samples']] == [-30,0,30]
    assert 'Sterzo -30.0°' in sequence['frames'][0]
    for language, label in [('en','Steering -30.0°'),('it','Sterzo -30,0°')]:
        translated = native_runtime.run('studio.steering_animation', {
            'document':document, 'from_deg':-30, 'to_deg':30, 'frame_count':3,
            'analysis':'front', 'language':language,
        })
        assert label in translated.pop('frames')[0]
        assert translated == {key:value for key,value in sequence.items() if key != 'frames'}
    assert len({frame.split('>',1)[0] for frame in sequence['frames']}) == 1
    for sample in sequence['samples']:
        pose = native_runtime.run('project.steering', {
            'document':document,'analysis':'front','angle_deg':sample['angle_deg'],
        })
        assert sample['front_axle_mm'] == pose['front_axle_mm']
        assert sample['clearances'] == pose['front_clearances']
    animation = native_runtime.steering_gif(document,-30,30,frame_count=3,width_px=320,repeat=False)
    raw = base64.b64decode(animation['content_base64'],validate=True)
    dimensions, frames, delays, repeat = gif_blocks(raw)
    assert dimensions == (320,animation['height_px'])
    assert len(set(frames)) == 3 and delays == [12,12,12] and repeat is None
    cli = [sys.executable,'-m','bikecraft.cli','steering-gif',str(FIXTURES/'gravel.json'),
           '--from-deg','-30','--to-deg','30','--frames','3','--width-px','320','--no-repeat']
    assert subprocess.check_output(cli) == raw
    with pytest.raises(native_runtime.NativeCoreError,match='70'):
        native_runtime.steering_gif(document,-100,30,analysis='toe')


def rider_bike():
    seated = json.loads(Path('examples/gravel-seating.json').read_text())
    return native_runtime.run('assembly.drivetrain', {'document':seated, 'changes':{
        'pedal_fit': {'right': {'pitch_deg':7,'yaw_deg':5}},
    }})['document']


def test_rider_gif_uses_fixed_camera_and_actual_ordered_poses():
    document = rider_bike()
    configuration = {'torso_deg': 50, 'foot_motion': {
        'phase_a_deg':330, 'pitch_a_deg':-10, 'phase_b_deg':30, 'pitch_b_deg':15,
    }}
    payload = {'document':document, 'configuration':configuration, 'phase_deg':17.3, 'frame_count':7}
    sequence = native_runtime.run('studio.rider_animation', payload)
    assert sequence['camera'] == 'side_xz'
    assert sequence['direction'] == 'decreasing_phase'
    assert 'Pedivella destra · 17.3°' in sequence['frames'][0]
    for language, label in [('en','Right crank · 17.3°'),('it','Pedivella destra · 17,3°')]:
        translated = native_runtime.run('studio.rider_animation', {**payload, 'language':language})
        assert label in translated.pop('frames')[0]
        assert translated == {key:value for key,value in sequence.items() if key != 'frames'}
    assert sequence['revision'] == native_runtime.drawing_sheet(document)['sheet']['revision']
    assert sequence['configuration']['torso_deg'] == 50
    assert len({frame.split('>',1)[0] for frame in sequence['frames']}) == 1
    assert len(set(sequence['frames'])) == 7
    assert [sample['phase_deg'] for sample in sequence['samples']] == pytest.approx([
        (17.3 - index * 360/7) % 360 for index in range(7)
    ])
    for sample in sequence['samples']:
        pose = native_runtime.run('project.rider', {
            'document':document,'configuration':configuration,'phase_deg':sample['phase_deg'],
        })['pose']
        for side in ('right','left'):
            assert sample[f'{side}_pedal_axis_xz_mm'] == pytest.approx(pose[side]['pedal_axis_xz_mm'])
            assert sample[f'{side}_knee_deg'] == pytest.approx(pose[side]['knee']['angle_deg'])

    gif = native_runtime.rider_gif(document,configuration=configuration,phase_deg=17.3,
                                   frame_count=7,width_px=240,delay_ms=140)
    dimensions, frames, delays, repeat = gif_blocks(base64.b64decode(gif['content_base64'],validate=True))
    assert dimensions == (240,gif['height_px'])
    assert len(set(frames)) == len(frames) == gif['frame_count'] == 7
    assert delays == [14] * 7 and repeat == 0
    for kwargs in ({'frame_count':49}, {'phase_deg':361}, {'delay_ms':33}):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.rider_gif(document, **kwargs)
    with pytest.raises(native_runtime.NativeCoreError,match='Monta sella'):
        native_runtime.rider_gif(project('road'))


@pytest.mark.asyncio
async def test_rider_gif_cli_and_real_mcp_agree(tmp_path):
    document = rider_bike()
    path = tmp_path / 'bike.json'
    path.write_text(json.dumps(document))
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = [sys.executable,'-m','bikecraft.cli','rider-gif',str(path),
           '--phase-deg','90','--frames','4','--width-px','240','--delay-ms','110','--no-repeat']
    data = subprocess.check_output(cli,env=env)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            report = decode_result(await session.call_tool('rider_gif', {
                'document':document, 'phase_deg':90, 'frame_count':4,
                'width_px':240, 'delay_ms':110, 'repeat':False,
            }))
    assert report['filename'] == 'pedalata-bikecraft.gif'
    assert base64.b64decode(report['content_base64'],validate=True) == data
    assert gif_blocks(data)[2:] == ([11]*4,None)
