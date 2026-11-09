"""Run one BikeCraft simulation fixture on LinuxCNC with virtual XYZA joints."""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic, sleep

import linuxcnc


SERVO_SECONDS = .001
LIMITS = (
    ('X', -30, 650, 5, 100),
    ('Y', -30, 30, 5, 100),
    ('Z', -10, 20, 1, 100),
    ('A', -370, 370, 15, 360),
)


class ControllerError(RuntimeError):
    def __init__(self, message, position):
        super().__init__(message)
        self.position = position


def configure(directory, g54=None):
    ui = directory / 'wait-ui'
    ui.write_text('#!/bin/sh\nexec sleep 300\n')
    ui.chmod(0o755)
    ini = f"""[EMC]
VERSION = 1.1
MACHINE = BikeCraft virtual XYZA
[DISPLAY]
DISPLAY = {ui}
[RS274NGC]
PARAMETER_FILE = simulation.var
[EMCMOT]
EMCMOT = motmod
BASE_PERIOD = 0
SERVO_PERIOD = {round(SERVO_SECONDS * 1e9)}
[TASK]
TASK = milltask
CYCLE_TIME = 0.002
[HAL]
HALFILE = virtual.hal
[TRAJ]
COORDINATES = X Y Z A
LINEAR_UNITS = mm
ANGULAR_UNITS = degree
DEFAULT_LINEAR_VELOCITY = 4
MAX_LINEAR_VELOCITY = 15
NO_FORCE_HOMING = 1
[KINS]
KINEMATICS = trivkins coordinates=XYZA
JOINTS = 4
[EMCIO]
EMCIO = io
TOOL_TABLE = simulation.tbl
"""
    hal = """loadrt [KINS]KINEMATICS
loadrt [EMCMOT]EMCMOT servo_period_nsec=[EMCMOT]SERVO_PERIOD num_joints=[KINS]JOINTS
loadrt sampler depth=8192 cfg=ffff
addf motion-command-handler servo-thread
addf motion-controller servo-thread
addf sampler.0 servo-thread
net enable iocontrol.0.user-enable-out => iocontrol.0.emc-enable-in
net prepare iocontrol.0.tool-prepare => iocontrol.0.tool-prepared
net change iocontrol.0.tool-change => iocontrol.0.tool-changed
"""
    for joint, (axis, minimum, maximum, velocity, acceleration) in enumerate(LIMITS):
        limits = (f'MIN_LIMIT = {minimum}\nMAX_LIMIT = {maximum}\n'
                  f'MAX_VELOCITY = {velocity}\nMAX_ACCELERATION = {acceleration}\n')
        axis_type = 'ANGULAR' if axis == 'A' else 'LINEAR'
        ini += f'[AXIS_{axis}]\n{limits}[JOINT_{joint}]\nTYPE = {axis_type}\n{limits}'
        ini += 'HOME = 0\nFERROR = 1\nMIN_FERROR = 0.05\n'
        hal += f'net virtual-{axis} joint.{joint}.motor-pos-cmd => joint.{joint}.motor-pos-fb\n'
    for index, axis in enumerate('XYZA'):
        hal += f'net virtual-{axis} => sampler.0.pin.{index}\n'
    (directory / 'virtual.ini').write_text(ini)
    (directory / 'virtual.hal').write_text(hal)
    # Parameters 5221-5224 hold the G54 X/Y/Z/A offsets (millimetres and degrees).
    parameters = ''.join(f'{5221 + index} {value!r}\n' for index, value in enumerate(g54 or ()) )
    (directory / 'simulation.var').write_text(parameters)
    (directory / 'simulation.tbl').touch()


@contextmanager
def child(args, output, **options):
    process = subprocess.Popen(args, stdout=output, start_new_session=True, **options)
    try:
        yield process
    finally:
        if process.poll() is None:
            os.killpg(process.pid, signal.SIGTERM)
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                process.wait()


def wait_until(predicate, seconds, interval=.01):
    deadline = monotonic() + seconds
    while monotonic() < deadline:
        if predicate():
            return
        sleep(interval)
    raise TimeoutError(f'LinuxCNC did not reach the expected state in {seconds} s')


def run(directory, program):
    expected_ini = directory / 'virtual.ini'
    program_path = directory / 'witness.ngc'
    program_path.write_text(program, encoding='ascii')
    log_path = directory / 'controller.log'
    trace_path = directory / 'samples.txt'
    env = {**os.environ, 'HOME': str(directory), 'RUNTESTS': '1'}
    with log_path.open('w') as log, child(
        ['linuxcnc', '-r', str(expected_ini)], log, stderr=subprocess.STDOUT, cwd=directory, env=env
    ) as controller:
        def ready():
            if controller.poll() is not None:
                raise RuntimeError(log_path.read_text())
            return subprocess.run(['halcmd', 'getp', 'sampler.0.curr-depth'],
                                  capture_output=True).returncode == 0
        wait_until(ready, 10, .25)
        sleep(.5)
        status = linuxcnc.stat()
        errors = linuxcnc.error_channel()
        command = linuxcnc.command()

        def poll(predicate):
            status.poll()
            message = errors.poll()
            if message and message[0] in (linuxcnc.NML_ERROR, linuxcnc.OPERATOR_ERROR):
                raise ControllerError(message[1], status.actual_position[:4])
            return predicate()

        def complete():
            if command.wait_complete(5) != linuxcnc.RCS_DONE:
                raise RuntimeError('LinuxCNC command did not complete')

        wait_until(lambda: poll(lambda: status.axis_mask == 15), 10)
        if Path(status.ini_filename).resolve() != expected_ini:
            raise RuntimeError('Expected the private virtual machine configuration')
        command.state(linuxcnc.STATE_ESTOP_RESET)
        complete()
        command.state(linuxcnc.STATE_ON)
        complete()
        command.mode(linuxcnc.MODE_AUTO)
        complete()
        command.program_open(str(program_path))
        complete()
        wait_until(lambda: poll(lambda: status.file == str(program_path)), 5)
        initial = status.actual_position[:4]
        command.auto(linuxcnc.AUTO_RUN, 0)
        wait_until(lambda: poll(lambda: status.interp_state == linuxcnc.INTERP_PAUSED), 10)
        paused = status.actual_position[:4]
        offset = dict(g5x_index=status.g5x_index, g5x_offset=list(status.g5x_offset[:4]))
        try:
            with trace_path.open('w') as trace, child(['halsampler', '-t'], trace) as sampler:
                # Capture the stationary state before resuming, even on immediate rejection.
                sleep(.2)
                start = monotonic()
                command.auto(linuxcnc.AUTO_RESUME)
                wait_until(lambda: poll(lambda: status.interp_state == linuxcnc.INTERP_IDLE and status.inpos), 135)
                elapsed = monotonic() - start
                final = status.actual_position[:4]
                sleep(.3)
                if sampler.poll() is not None:
                    raise RuntimeError('HAL sampler exited before the run finished')
        except ControllerError as error:
            error.evidence = {'phase': 'after_resume', 'initial': initial, 'paused': paused,
                              **summarize(trace_path)}
            raise
    return {'initial':initial, 'paused':paused, **offset, 'final':final, 'seconds':elapsed, **summarize(trace_path)}


def summarize(path):
    """Summarize the HAL trace: columns are the sample index, then X, Y, Z, A."""
    with path.open() as trace:
        previous_index, *initial = map(float, next(trace).split())
        if len(initial) != 4:
            raise RuntimeError('HAL trace is incomplete')
        previous = initial
        minimum = initial.copy()
        maximum = initial.copy()
        peak_rate = [0.] * 4
        indexing_z = None
        samples = 1
        for line in trace:
            index, *point = map(float, line.split())
            if index != previous_index + 1 or len(point) != 4:
                raise RuntimeError('HAL trace is incomplete')
            rates = [abs(b - a) / SERVO_SECONDS for a, b in zip(previous, point, strict=True)]
            for axis, value in enumerate(point):
                minimum[axis] = min(minimum[axis], value)
                maximum[axis] = max(maximum[axis], value)
                peak_rate[axis] = max(peak_rate[axis], rates[axis])
            if rates[0] > .005 or rates[3] > .005:
                indexing_z = point[2] if indexing_z is None else min(indexing_z, point[2])
            previous, previous_index = point, index
            samples += 1
    pick = lambda values: [values[0], values[2], values[3]]
    return dict(samples=samples, minimum_xza=pick(minimum), maximum_xza=pick(maximum),
                peak_rate_xza=pick(peak_rate), minimum_z_during_index=indexing_z,
                y=dict(minimum=minimum[1], maximum=maximum[1], peak_rate=peak_rate[1]))


if not Path('/.dockerenv').is_file() or os.geteuid() == 0:
    raise SystemExit('Run the witness as an unprivileged user in a dedicated Docker container.')
with TemporaryDirectory(prefix='bikecraft-motion-') as folder:
    directory = Path(folder)
    os.chdir(directory)
    os.environ["HOME"] = folder
    # Optional argument: JSON list [X, Y, Z, A] of the G54 offset to preload.
    g54 = json.loads(sys.argv[1]) if len(sys.argv) > 1 else None
    if g54 is not None and (len(g54) != 4 or not all(isinstance(v, (int, float)) for v in g54)):
        raise SystemExit('The G54 offset must be four numbers: X, Y, Z, A.')
    configure(directory, g54)
    try:
        print(json.dumps(run(directory, sys.stdin.read()), allow_nan=False))
    except ControllerError as error:
        print(json.dumps({'rejected': str(error), 'position': error.position,
                          **getattr(error, 'evidence', {'phase': 'before_resume'})}, allow_nan=False))
        raise SystemExit(1) from None
