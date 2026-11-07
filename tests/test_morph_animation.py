"""Independent witnesses for solved motion and the GIF container."""
import base64
import io
import json
from pathlib import Path
import struct
import subprocess
import sys

import pytest

from bikecraft import native_runtime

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
    assert [sample['bb_drop_mm'] for sample in result['samples']] == [70,71.25,72.5,73.75,75]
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
    assert [sample['reach_mm'] for sample in result['samples']] == [reach,reach+4,reach+8]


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
