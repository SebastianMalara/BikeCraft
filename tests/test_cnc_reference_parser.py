"""Cross-check emitted X/A programs using a separate modal decoder."""
from decimal import Decimal
import json
import math
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

import pytest

from cnc_reference_parser import ProgramError, decode, decode_drill, check_canonical_limits, check_canonical_drill_limits
from bikecraft import native_runtime

ROAD = Path('tests/fixtures/core_contract/v1/road.json')
MACHINE = Path('apps/bikecraft-egui/app/assets/cnc/miter-cnc-example.json')


def test_actual_cli_output_decodes_with_independent_modal_state():
    machine = json.loads(MACHINE.read_text())
    document = json.loads(ROAD.read_text())
    for joint in ('top_head', 'down_bb'):
        report = native_runtime.run('frame.miter_cnc', {'document': document, 'joint': joint, 'machine': machine})
        program = subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'miter-cnc', str(ROAD),
                                           joint, '--machine', str(MACHINE), '--format', 'gcode'], text=True)
        moves = decode(program)
        assert len(moves) == len(report['points']) - 1
        assert tuple(map(float, moves[0][0])) == pytest.approx(
            (report['points'][0]['x_mm'], report['points'][0]['a_deg']), abs=1e-6)
        for (_, target, feed), point in zip(moves, report['points'][1:], strict=True):
            assert tuple(map(float, target)) == pytest.approx((point['x_mm'], point['a_deg']), abs=1e-6)
            assert feed > 0
        # In G93 each block takes 1/F minutes, independently sum decoded words.
        assert float(sum((Decimal(1)/feed for _, _, feed in moves), Decimal(0))) == pytest.approx(
            report['contour_feed_minutes'], abs=1e-10)
        assert float(moves[-1][1][1] - moves[0][0][1]) == pytest.approx(360 * machine['a_direction'], abs=1e-6)


VALID = '''(A reference program)
G21 G90 G54 G40 G49 G80 G61 G94
M0
G0 X2 A0
G93
G1 X3 A180 F5
G1 X2 A360 F4
G94
M2
'''


def test_decoder_witnesses_inverse_time_from_handwritten_program():
    moves = decode(VALID)
    assert moves == [((Decimal(2), Decimal(0)), (Decimal(3), Decimal(180)), Decimal(5)),
                     ((Decimal(3), Decimal(180)), (Decimal(2), Decimal(360)), Decimal(4))]
    assert sum(Decimal(1)/feed for _, _, feed in moves) == Decimal('.45')


@pytest.mark.parametrize('bad', [
    VALID.replace('G93\n', ''),
    VALID.replace('G93\n', 'G94\n'),
    VALID.replace('G1 X2 A360 F4', 'G0 X2 A360'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 A360'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 A360 F0'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 X3 A360 F4'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 A360 Z2 F4'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 A360 F4 ;hidden'),
    VALID.replace('G90', 'G91'),
    VALID.replace('M0\n', ''),
    VALID.replace('M2\n', 'M3\n'),
    VALID.replace('G94\nM2', 'M2'),
])
def test_decoder_rejects_mutated_programs(bad):
    with pytest.raises(ProgramError):
        decode(bad)


def test_both_cli_ends_and_mutated_real_output(tmp_path):
    document_path = ROAD.with_name('dropout_miters.json')
    machine = {**json.loads(MACHINE.read_text()), 'x_range_mm': [-30, 500]}
    profile = tmp_path / 'machine.json'
    profile.write_text(json.dumps(machine))
    common = [sys.executable, '-m', 'bikecraft.cli', 'miter-cnc', str(document_path), 'chain_left_bb',
              '--end-joint', 'chain_left_dropout', '--machine', str(profile)]
    for form in ('gcode', 'end-gcode'):
        text = subprocess.check_output([*common, '--format', form], text=True)
        moves = decode(text)
        assert len(moves) >= 4
        for corrupted in (text.replace('\nG93\n', '\nG94\n', 1),
                          text.replace('\nG1 X', '\nG0 X', 1),
                          text.replace('\nM0\n', '\n', 1)):
            assert corrupted != text
            with pytest.raises(ProgramError):
                decode(corrupted)


DRILL_DOCUMENT = ROAD.with_name('cnc_boss_drill.json')
DRILL_MACHINE = MACHINE.with_name('miter-cnc-drill-example.json')


def top_tube_span(geometry):
    # The fixture has a straight seat-tube chord and straight top tube.
    assert geometry['seat_bend_offset'] == 0 and 'seat_tube' not in geometry['tube_overrides']
    seat = math.radians(geometry['seat_angle'])
    head = math.radians(geometry['head_angle'])
    seat_joint = ((geometry['seat_length'] - geometry['seat_joint_inset']) * -math.cos(seat),
                  (geometry['seat_length'] - geometry['seat_joint_inset']) * math.sin(seat))
    head_joint = (geometry['reach'] + geometry['top_joint_inset'] * math.cos(head),
                  geometry['stack'] - geometry['top_joint_inset'] * math.sin(head))
    return math.dist(seat_joint, head_joint)


def assert_fixture_drill(holes, expected, drill, section):
    assert len(holes) == len(expected)
    retract, surface = (Decimal(str(drill[key])) for key in ('retract_z_mm', 'surface_z_mm'))
    radius, tool = section['width_mm'] / 2, drill['tool_diameter_mm'] / 2
    # Along the outermost cutting-tool generator, solve the inner cylinder.
    inner = radius - section['wall_mm']
    inner_intersection = math.sqrt(inner**2 - tool**2)
    for (x, a, z, f), (expected_x, expected_a, expected_z, expected_feed) in zip(holes, expected, strict=True):
        assert float(x) == pytest.approx(expected_x, abs=5.1e-7, rel=0)
        assert float(a) == pytest.approx(expected_a, abs=5.1e-7, rel=0)
        assert (z, f) == (expected_z, expected_feed)
        assert radius - inner_intersection < float(surface - z) < radius + inner_intersection
    minutes = sum((retract - z) / feed for _, _, z, feed in holes)
    assert minutes == sum((retract - z) / feed for _, _, z, feed in expected)


@pytest.mark.parametrize('reverse', [False, True])
@pytest.mark.parametrize('reference', ['start', 'end'])
def test_actual_drill_cli_program_matches_independent_fixture(tmp_path, reverse, reference):
    document = json.loads(DRILL_DOCUMENT.read_text())
    machine = json.loads(DRILL_MACHINE.read_text())
    geometry = document['frame']['geometry']
    span = top_tube_span(geometry)
    mount, = [row for row in document['accessories'] if row['tube'] == 'top_tube']
    # Include a nonzero clock and work offset. Cover both mounting station
    # references independently of the drilling datum and machine directions.
    mount.update(clock_deg=30 if not reverse else -35, reference=reference)
    machine.update(x_origin_mm=600 if reverse else 11, x_direction=-1 if reverse else 1,
                   a_seam_deg=5, a_direction=-1 if reverse else 1)
    drill = machine['drill']
    drill.update(surface_z_mm=1.25, retract_z_mm=7.3, depth_mm=2, feed_mm_min=60.125)
    document_path, profile = tmp_path / 'fixture.json', tmp_path / 'machine.json'
    document_path.write_text(json.dumps(document))
    profile.write_text(json.dumps(machine))
    joints = ('top_head', 'top_seat') if reverse else ('top_seat', 'top_head')
    program = subprocess.check_output([
        sys.executable, '-m', 'bikecraft.cli', 'miter-cnc', str(document_path), joints[0],
        '--end-joint', joints[1], '--machine', str(profile), '--format', 'drill-gcode',
    ], text=True)

    retract, surface, depth, feed = (Decimal(str(drill[key])) for key in
                                    ('retract_z_mm', 'surface_z_mm', 'depth_mm', 'feed_mm_min'))
    args = {'retract_z': retract, 'surface_z': surface}
    # Boss clock starts at rider left, the top-tube wrap starts at projected
    # up. For this forward-running planar tube, wrap clock is 90° minus
    # boss clock. Choosing the other end keeps the same left/up directions.
    expected_a = machine['a_seam_deg'] + machine['a_direction'] * (90 - mount['clock_deg'])
    positions = [mount['distance_mm'] + i * mount['spacing_mm'] for i in range(mount['count'])]
    if mount['reference'] == 'end':
        positions = [span - distance for distance in positions]
    if reverse:
        positions = [span - position for position in positions]
    expected = [(machine['x_origin_mm'] + machine['x_direction'] * station,
                 expected_a, surface - depth, feed) for station in positions]
    section = geometry['tube_overrides']['top_tube']['stations'][0]
    holes = decode_drill(program, **args)
    assert_fixture_drill(holes, expected, drill, section)

    retract_block = f'G0 Z{retract:.6f}'
    plunge_block = f'G1 Z{surface - depth:.6f} F{feed:.6f}'
    for corrupt in (
        program.replace('G94', 'G93', 1),
        program.replace('G90', 'G91', 1),
        program.replace('M0\n', '', 1),
        program.replace(retract_block + '\nG0 X', 'G0 X', 1),
        program.replace(plunge_block + '\n' + retract_block, plunge_block, 1),
        program.replace(retract_block + '\nM2', 'M2'),
        program.replace(retract_block, 'G0 Z2.000000', 1),
        program.replace(plunge_block, 'G0 Z-0.750000', 1),
        program.replace(plunge_block, 'G1 X1 Z-0.750000 F60.125000', 1),
        program.replace(plunge_block, 'G1 Z-0.750000 F0', 1),
        program.replace(plunge_block, 'G1 Z-0.750000', 1),
        program.replace(plunge_block, 'G1 Z1.250000 F60.125000', 1),
        program.replace('M2', 'M3\nM2', 1),
    ):
        assert corrupt != program
        with pytest.raises(ProgramError):
            decode_drill(corrupt, **args)

    # Correctly ordered but geometrically wrong programs still fail the
    # independent fixture comparison.
    for old, new in (
        (f'X{holes[0][0]:.6f}', 'X55.000000'),
        (f'A{holes[0][1]:.6f}', 'A55.000000'),
        (plunge_block, 'G1 Z-1.000000 F60.125000'),
        (plunge_block, 'G1 Z-0.750000 F61.000000'),
    ):
        corrupt = program.replace(old, new, 1)
        assert corrupt != program
        decoded = decode_drill(corrupt, **args)
        with pytest.raises(AssertionError):
            assert_fixture_drill(decoded, expected, drill, section)


def assert_canonical_moves(program, trace):
    position = dict.fromkeys('XYZA', Decimal(0))
    expected = []
    for line in program.splitlines():
        if line.startswith(('G0 ', 'G1 ')):
            position.update((axis, Decimal(value)) for axis, value in re.findall(r'([XYZA])([-0-9.]+)', line))
            expected.append(('TRAVERSE' if line.startswith('G0 ') else 'FEED', tuple(position.values())))
    observed = re.findall(r'STRAIGHT_(TRAVERSE|FEED)\(([^)]+)\)', trace)
    assert len(observed) == len(expected)
    assert trace.index('PROGRAM_STOP()') < trace.index('STRAIGHT_TRAVERSE(') < trace.index('PROGRAM_END()')
    assert 'START_SPINDLE_TURNING' not in trace
    # LinuxCNC 2.9.4 prints its canonical coordinates with four decimals.
    tolerance = Decimal('0.00005')
    for (kind, payload), (expected_kind, target) in zip(observed, expected, strict=True):
        assert kind == expected_kind
        actual_position = tuple(map(Decimal, payload.split(',')))[:4]
        assert all(abs(actual - planned) <= tolerance
                   for actual, planned in zip(actual_position, target, strict=True))
    return len(observed)


def linuxcnc_program_cases(tmp_path):
    pair = tmp_path/'paired-profile.json'
    pair.write_text(json.dumps({**json.loads(MACHINE.read_text()), 'x_range_mm':[-30,500]}))
    cli = [sys.executable, '-m', 'bikecraft.cli', 'miter-cnc']
    paired = [str(ROAD.with_name('dropout_miters.json')), 'chain_left_bb', '--end-joint', 'chain_left_dropout']
    cases = [
        ('top-head', [str(ROAD), 'top_head'], MACHINE, 'gcode', 721),
        ('down-bb', [str(ROAD), 'down_bb'], MACHINE, 'gcode', 721),
        ('chain-start', paired, pair, 'gcode', 721),
        ('chain-end', paired, pair, 'end-gcode', 721),
        ('top-drill', [str(DRILL_DOCUMENT), 'top_seat', '--end-joint', 'top_head'],
         DRILL_MACHINE, 'drill-gcode', 7),
    ]
    for name, inputs, profile, format, movements in cases:
        program = subprocess.check_output([*cli, *inputs, '--machine', str(profile), '--format', format], text=True)
        yield name, program, json.loads(profile.read_text()), movements


def test_linuxcnc_rs274_interprets_real_cli_programs(tmp_path):
    interpreter = os.environ.get('BIKECRAFT_RS274') or shutil.which('rs274')
    if not interpreter:
        pytest.skip('LinuxCNC standalone rs274 is optional')
    for name, program, machine, movements in linuxcnc_program_cases(tmp_path):
        source = tmp_path/f'{name}.ngc'
        canonical = tmp_path/f'{name}.canon'
        source.write_text(program)
        output = subprocess.run([interpreter, '-g', '-n', '2', str(source), str(canonical)], cwd=tmp_path,
                                text=True, capture_output=True, timeout=20)
        assert output.returncode == 0, output.stderr
        trace = canonical.read_text()
        assert assert_canonical_moves(program, trace) == movements
        if name != 'top-drill':
            bounds=check_canonical_limits(program,trace, x_range=machine['x_range_mm'],
                a_range=machine['a_range_deg'], x_feed_max=machine['x_max_mm_min'],
                a_feed_max=machine['a_max_deg_min'])
            assert bounds['feed_moves']==movements-1
        if name == 'top-drill':
            assert trace.count('SET_FEED_RATE(60.0000)') == 2
            drill=machine['drill']
            checked=check_canonical_drill_limits(program,trace,x_range=machine['x_range_mm'],
                a_range=machine['a_range_deg'],z_range=drill['z_range_mm'],retract_z=drill['retract_z_mm'],
                surface_z=drill['surface_z_mm'],feed_max=drill['feed_mm_min'])
            assert checked=={'drill_holes':2,'motions':7}

    source = tmp_path/'missing-inverse-feed.ngc'
    top = (tmp_path/'top-head.ngc').read_text()
    bad, count = re.subn(r'(?m)^(G1 X[^\n]+) F[0-9.]+$', r'\1', top, count=1)
    assert count == 1
    source.write_text(bad)
    output = subprocess.run([interpreter, '-g', '-n', '2', str(source), str(source.with_suffix('.canon'))], cwd=tmp_path,
                            text=True, capture_output=True, timeout=20)
    assert output.returncode != 0
    assert 'F word missing with inverse time' in output.stderr


def check_full_precision_xa(program, motions, machine):
    moves = decode(program)
    assert len(motions) == len(moves) + 1
    assert motions[0][0] == 'TRAVERSE'
    assert motions[0][1] == pytest.approx(
        (float(moves[0][0][0]), 0., 0., float(moves[0][0][1])), abs=1e-9, rel=0)
    for _, (x, _, _, a), _ in motions:
        assert machine['x_range_mm'][0] - 1e-9 <= x <= machine['x_range_mm'][1] + 1e-9
        assert machine['a_range_deg'][0] - 1e-9 <= a <= machine['a_range_deg'][1] + 1e-9
    max_x = max_a = 0.
    for (start, target, feed), previous, (kind, point, rate) in zip(moves, motions[:-1], motions[1:], strict=True):
        assert kind == 'FEED'
        assert point == pytest.approx((float(target[0]), 0., 0., float(target[1])), abs=1e-9, rel=0)
        linear = target[0] != start[0]
        axis = 0 if linear else 3
        expected_length = abs(target[0] - start[0]) if linear else abs(target[1] - start[1])
        assert rate == pytest.approx(float(expected_length * feed), abs=1e-9, rel=0)
        previous_point = previous[1]
        interpreted_inverse_time = rate / abs(point[axis] - previous_point[axis])
        max_x = max(max_x, abs(point[0] - previous_point[0]) * interpreted_inverse_time)
        max_a = max(max_a, abs(point[3] - previous_point[3]) * interpreted_inverse_time)
    assert max_x <= machine['x_max_mm_min'] + 1e-9
    # Reconstructing time from a difference of near-coincident X coordinates
    # loses precision even with double-precision interpreter callbacks.
    assert max_a <= machine['a_max_deg_min'] + 1e-5
    return max_x, max_a


def test_linuxcnc_full_precision_xa(tmp_path):
    python = os.environ.get('BIKECRAFT_LINUXCNC_PYTHON')
    if not python:
        pytest.skip('LinuxCNC Python gcode module is optional')
    witness = Path(__file__).with_name('linuxcnc_motion_witness.py').read_text()

    def interpret(program):
        result = subprocess.run([python, '-c', witness], input=program, text=True,
                                capture_output=True, timeout=20)
        assert result.returncode == 0, result.stderr
        return json.loads(result.stdout)

    for name, program, machine, count in linuxcnc_program_cases(tmp_path):
        if name == 'top-drill':
            continue
        motions = interpret(program)
        assert len(motions) == count
        check_full_precision_xa(program, motions, machine)

    short_and_rotary = """G21 G90 G54 G40 G49 G80 G61 G94
M0
G0 X2 A0
G93
G1 X2.000010 A0.500000 F1800.000000
G1 X2.000010 A1.000000 F1799.000000
G94
M2
"""
    machine = json.loads(MACHINE.read_text())
    motions = interpret(short_and_rotary)
    assert [motion[2] for motion in motions[1:]] == pytest.approx([0.018, 899.5], abs=1e-9, rel=0)
    assert check_full_precision_xa(short_and_rotary, motions, machine) == pytest.approx((0.018, 900.))
    with pytest.raises(AssertionError):
        check_full_precision_xa(short_and_rotary, motions, {**machine, 'a_max_deg_min':899.9})


def assert_y_still(report):
    """Y must stay at zero in every sample of the contiguous HAL trace.

    summarize() already rejects gaps and rows without exactly X, Y, Z, A, so
    these extremes and the peak rate cover the whole trace, not only the
    initial, paused and final checkpoints.
    """
    assert report['samples'] > 1
    assert report['y'] == {'minimum': 0., 'maximum': 0., 'peak_rate': 0.}


def test_linuxcnc_virtual_planner_runs_miter_and_drill(tmp_path):
    python = os.environ.get('BIKECRAFT_LINUXCNC_SIMULATOR')
    if not python:
        pytest.skip('LinuxCNC virtual XYZA planner is optional')
    witness = Path(__file__).with_name('linuxcnc_planner_witness.py').read_text()
    for name, program, machine, _ in linuxcnc_program_cases(tmp_path):
        if name not in {'chain-start', 'chain-end', 'top-drill'}:
            continue
        result = subprocess.run([python, '-c', witness], input=program, text=True,
                                capture_output=True, timeout=175)
        assert result.returncode == 0, result.stderr
        report = json.loads(result.stdout)
        assert report['initial'] == report['paused'] == [0., 0., 0., 0.]
        assert report['samples'] > 1_000
        assert_y_still(report)
        min_x, min_z, min_a = report['minimum_xza']
        max_x, max_z, max_a = report['maximum_xza']
        assert machine['x_range_mm'][0] <= min_x < max_x <= machine['x_range_mm'][1]
        assert machine['a_range_deg'][0] <= min_a < max_a <= machine['a_range_deg'][1]
        x_rate, z_rate, a_rate = report['peak_rate_xza']
        # Six-decimal HAL samples are one nominal servo cycle apart.
        assert 0 < x_rate <= machine['x_max_mm_min']/60 + .002
        assert 0 < a_rate <= machine['a_max_deg_min']/60 + .002
        if name in {'chain-start', 'chain-end'}:
            _, (x, a), _ = decode(program)[-1]
            assert report['final'] == pytest.approx([float(x), 0., 0., float(a)], abs=1e-5, rel=0)
            assert min_z == max_z == z_rate == 0.
        else:
            drill = machine['drill']
            retract = drill['retract_z_mm']
            hole = decode_drill(program, retract_z=retract, surface_z=drill['surface_z_mm'])[-1]
            assert report['final'] == pytest.approx([float(hole[0]), 0., retract, float(hole[1])],
                                                    abs=1e-5, rel=0)
            assert min_z == pytest.approx(-drill['depth_mm'], abs=.001)
            assert report['minimum_z_during_index'] >= retract - .001


def test_linuxcnc_virtual_planner_rejects_profile_beyond_travel(tmp_path):
    python = os.environ.get('BIKECRAFT_LINUXCNC_SIMULATOR')
    if not python:
        pytest.skip('LinuxCNC virtual XYZA planner is optional')
    profile = tmp_path / 'too-wide-for-virtual-machine.json'
    profile.write_text(json.dumps({
        **json.loads(MACHINE.read_text()), 'x_origin_mm': 700, 'x_range_mm': [-30, 800],
    }))
    program = subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'miter-cnc', str(ROAD), 'top_head',
         '--machine', str(profile), '--format', 'gcode'],
        text=True,
    )
    _, (x, _), _ = decode(program)[0]
    assert x > 650  # Independent limit of the virtual controller.
    witness = Path(__file__).with_name('linuxcnc_planner_witness.py').read_text()
    result = subprocess.run([python, '-c', witness], input=program, text=True,
                            capture_output=True, timeout=25)
    assert result.returncode == 1 and result.stdout, result.stderr
    report = json.loads(result.stdout)
    assert re.search(r"(?:X's|axis X|joint 0(?:'s)?) positive limit",
                     report['rejected'], re.IGNORECASE), report
    assert report['position'] == [0., 0., 0., 0.]
    assert_y_still(report)


def test_linuxcnc_virtual_planner_rejects_drill_retract_beyond_z_travel(tmp_path):
    python = os.environ.get('BIKECRAFT_LINUXCNC_SIMULATOR')
    if not python:
        pytest.skip('LinuxCNC virtual XYZA planner is optional')
    machine = json.loads(DRILL_MACHINE.read_text())
    machine['drill'].update(retract_z_mm=25, z_range_mm=[-10, 30])
    profile = tmp_path / 'drill-exceeds-controller-z.json'
    profile.write_text(json.dumps(machine))
    program = subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'miter-cnc', str(DRILL_DOCUMENT),
         'top_seat', '--end-joint', 'top_head', '--machine', str(profile),
         '--format', 'drill-gcode'], text=True,
    )
    assert re.search(r'^G0 Z25(?:\.0+)?$', program, re.MULTILINE)
    witness = Path(__file__).with_name('linuxcnc_planner_witness.py').read_text()
    result = subprocess.run([python, '-c', witness], input=program, text=True,
                            capture_output=True, timeout=25)
    assert result.returncode == 1 and result.stdout, result.stderr
    report = json.loads(result.stdout)
    assert re.search(r"(?:Z's|axis Z|joint 2(?:'s)?) positive limit",
                     report['rejected'], re.IGNORECASE), report
    assert report['phase'] == 'after_resume'
    assert report['initial'] == report['paused'] == report['position'] == [0., 0., 0., 0.]
    assert report['samples'] > 1
    assert report['minimum_xza'] == report['maximum_xza'] == [0., 0., 0.]
    assert_y_still(report)


def test_linuxcnc_virtual_planner_applies_a_nonzero_g54_offset_to_the_drill_program(tmp_path):
    """The unchanged drill program must land at program pose + G54 offset in machine coordinates.

    The expected machine poses come from the independent decoder plus the
    configured offset; the HAL trace is the controller's commanded joint
    positions, so an ignored offset moves every extreme and the final pose.
    The offset is preloaded in the parameter file (5221-5224). The generator is
    unchanged, so the program is still simulation only, and Y (offset 4 but
    never commanded) must stay at 0. This says nothing about shop offsets.
    """
    python = os.environ.get('BIKECRAFT_LINUXCNC_SIMULATOR')
    if not python:
        pytest.skip('LinuxCNC virtual XYZA planner is optional')
    offset = [12.5, 4.0, -3.25, 7.0]
    (_, program, machine, _), = [case for case in linuxcnc_program_cases(tmp_path) if case[0] == 'top-drill']
    assert program.startswith('(BIKECRAFT BOSS DRILL SIMULATION ONLY') and 'G54' in program
    assert not re.search(r'G10|G5[5-9]|G92|G43|G52', program)  # no offset changes inside the program
    drill = machine['drill']
    retract, surface = Decimal(str(drill['retract_z_mm'])), Decimal(str(drill['surface_z_mm']))
    holes = decode_drill(program, retract_z=retract, surface_z=surface)
    program_x = [float(hole[0]) for hole in holes]
    program_z = [float(hole[2]) for hole in holes]
    program_a = [float(hole[1]) for hole in holes]
    x, y, z, a = offset
    machine_x = [value + x for value in program_x]
    machine_z = [float(retract) + z, *(value + z for value in program_z)]
    machine_a = [value + a for value in program_a]
    # Axes start at machine zero: the trace extremes include that starting sample.
    expected = {
        'minimum_xza': [min(0., *machine_x), min(0., *machine_z), min(0., *machine_a)],
        'maximum_xza': [max(0., *machine_x), max(0., *machine_z), max(0., *machine_a)],
        'final': [machine_x[-1], 0., float(retract) + z, machine_a[-1]],
    }
    # An ignored offset would land elsewhere, so this comparison can fail.
    assert expected['maximum_xza'][0] != max(0., *program_x)
    assert expected['final'][2] != float(retract)
    witness = Path(__file__).with_name('linuxcnc_planner_witness.py').read_text()
    result = subprocess.run([python, '-c', witness, json.dumps(offset)], input=program, text=True,
                            capture_output=True, timeout=175)
    assert result.returncode == 0, result.stderr
    report = json.loads(result.stdout)
    assert report['g5x_index'] == 1 and report['g5x_offset'] == pytest.approx(offset)
    assert report['initial'] == report['paused'] == [0., 0., 0., 0.]
    assert_y_still(report)
    tolerance = dict(abs=1e-5, rel=0)
    assert report['final'] == pytest.approx(expected['final'], **tolerance)
    # X and A reach their targets at HAL's six-decimal resolution. The plunge
    # depth uses the 0.001 mm tolerance of the zero-offset planner test above,
    # because the trajectory planner stops a few microns short of the Z target.
    for extreme in ('minimum_xza', 'maximum_xza'):
        got, want = report[extreme], expected[extreme]
        assert [got[0], got[2]] == pytest.approx([want[0], want[2]], abs=2e-6, rel=0)
        assert got[1] == pytest.approx(want[1], abs=.001, rel=0)
    assert report['minimum_z_during_index'] >= float(retract) + z - .001


def test_real_cli_programs_never_command_y_and_decoders_reject_it(tmp_path):
    """Static Y-axis contract: no simulator, no controller, no machine limits.

    The generator targets X/Z/A only. This proves that real CLI output has no
    Y word and that the independent decoders reject a Y word injected into any
    motion block. It does not prove how a controller reacts to Y.
    """
    y_word = re.compile(r'(?<![A-Z(])Y[-+0-9.]')
    document_path = ROAD.with_name('dropout_miters.json')
    machine = {**json.loads(MACHINE.read_text()), 'x_range_mm': [-30, 500]}
    profile = tmp_path / 'machine.json'
    profile.write_text(json.dumps(machine))
    common = [sys.executable, '-m', 'bikecraft.cli', 'miter-cnc']
    miter = [*common, str(document_path), 'chain_left_bb', '--end-joint', 'chain_left_dropout',
             '--machine', str(profile)]
    drill_args = [*common, str(DRILL_DOCUMENT), 'top_seat', '--end-joint', 'top_head',
                  '--machine', str(DRILL_MACHINE), '--format', 'drill-gcode']
    drill_machine = json.loads(DRILL_MACHINE.read_text())['drill']
    programs = [(subprocess.check_output([*miter, '--format', form], text=True), None)
                for form in ('gcode', 'end-gcode')]
    programs.append((subprocess.check_output(drill_args, text=True), drill_machine))
    for text, drill in programs:
        assert text.count('\n') > 5 and not y_word.search(text.upper())
        motion_lines = [i for i, line in enumerate(text.splitlines()) if re.match(r'G[01] ', line)]
        assert motion_lines
        for index in motion_lines:
            lines = text.splitlines()
            lines[index] += ' Y1'
            corrupted = '\n'.join(lines) + '\n'
            with pytest.raises(ProgramError, match='unsupported or duplicate address'):
                if drill:
                    decode_drill(corrupted, retract_z=Decimal(str(drill['retract_z_mm'])),
                                 surface_z=Decimal(str(drill['surface_z_mm'])))
                else:
                    decode(corrupted)


CANONICAL = """PROGRAM_STOP()
STRAIGHT_TRAVERSE(2.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000)
SET_FEED_RATE(5.0000)
STRAIGHT_FEED(3.0000, 0.0000, 0.0000, 180.0000, 0.0000, 0.0000)
SET_FEED_RATE(4.0000)
STRAIGHT_FEED(2.0000, 0.0000, 0.0000, 360.0000, 0.0000, 0.0000)
PROGRAM_END()
"""


def test_canonical_limits_find_outliers_and_report_rounding_uncertainty():
    settings={'x_range':[0,4],'a_range':[0,360],'x_feed_max':10,'a_feed_max':1000}
    assert check_canonical_limits(VALID,CANONICAL,**settings)=={'feed_moves':2,'position_rounding_ambiguous':2,'x_rate_rounding_ambiguous':0,'a_rate_rounding_ambiguous':0}
    for damaged in (CANONICAL.replace('3.0000, 0.0000','5.0000, 0.0000',1),
                    CANONICAL.replace('180.0000','400.0000',1),
                    CANONICAL.replace('SET_FEED_RATE(5.0000)','SET_FEED_RATE(11.0000)',1),
                    CANONICAL.replace('SET_FEED_RATE(5.0000)\n','',1)):
        with pytest.raises(ProgramError):check_canonical_limits(VALID,damaged,**settings)
    with pytest.raises(ProgramError,match='X feed'):
        check_canonical_limits(VALID,CANONICAL,**{**settings,'x_feed_max':4})
    with pytest.raises(ProgramError,match='A feed'):
        check_canonical_limits(VALID,CANONICAL,**{**settings,'a_feed_max':800})
    boundary={**settings,'a_feed_max':900}
    assert check_canonical_limits(VALID,CANONICAL,**boundary)['a_rate_rounding_ambiguous']==1


DRILL_VALID = """G21 G90 G54 G40 G49 G80 G61 G94
M0
G0 Z5
G0 X10 A90
G1 Z-2 F60
G0 Z5
M2
"""
DRILL_CANONICAL = """PROGRAM_STOP()
STRAIGHT_TRAVERSE(0.0000, 0.0000, 5.0000, 0.0000, 0.0000, 0.0000)
STRAIGHT_TRAVERSE(10.0000, 0.0000, 5.0000, 90.0000, 0.0000, 0.0000)
SET_FEED_RATE(60.0000)
STRAIGHT_FEED(10.0000, 0.0000, -2.0000, 90.0000, 0.0000, 0.0000)
STRAIGHT_TRAVERSE(10.0000, 0.0000, 5.0000, 90.0000, 0.0000, 0.0000)
PROGRAM_END()
"""


def test_canonical_drill_limits_and_retracted_indexing():
    settings={'x_range':[0,20],'a_range':[-180,180],'z_range':[-3,6],
              'retract_z':5,'surface_z':0,'feed_max':60}
    assert check_canonical_drill_limits(DRILL_VALID,DRILL_CANONICAL,**settings)=={'drill_holes':1,'motions':4}
    for bad in (DRILL_CANONICAL.replace('10.0000, 0.0000, 5.0000','21.0000, 0.0000, 5.0000',1),
                DRILL_CANONICAL.replace('10.0000, 0.0000, 5.0000','10.0000, 0.0000, 0.0000',1),
                DRILL_CANONICAL.replace('SET_FEED_RATE(60.0000)','SET_FEED_RATE(61.0000)')):
        with pytest.raises(ProgramError):check_canonical_drill_limits(DRILL_VALID,bad,**settings)
