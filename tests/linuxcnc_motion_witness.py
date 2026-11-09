"""Read full-precision motion callbacks from LinuxCNC's optional gcode module."""

import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import gcode


class CanonicalMotion:
    def __init__(self, parameter_file):
        self.parameter_file = str(parameter_file)
        self.motions = []
        self.feed = None

    def get_external_length_units(self):
        return 1 / 25.4

    def get_external_angular_units(self):
        return 1.0

    def get_axis_mask(self):
        return 0b1111  # XYZA

    def get_tool(self, _slot):
        return (0,) + (0.0,) * 12 + (0,)

    def check_abort(self):
        return False

    def next_line(self, _state):
        pass

    def comment(self, _comment):
        pass

    def set_g5x_offset(self, _index, *offsets):
        if any(offsets):
            raise ValueError('Expected a zero G54 offset')

    def set_g92_offset(self, *offsets):
        if any(offsets):
            raise ValueError('Expected a zero G92 offset')

    tool_offset = set_g92_offset

    def set_xy_rotation(self, angle):
        if angle:
            raise ValueError('Expected zero XY rotation')

    def set_feed_rate(self, feed):
        # The Python bridge converts this scalar to inches even for pure A.
        self.feed = feed * 25.4

    def straight_traverse(self, x, y, z, a, *_axes):
        self.motions.append(('TRAVERSE', (x * 25.4, y * 25.4, z * 25.4, a), None))

    def straight_feed(self, x, y, z, a, *_axes):
        self.motions.append(('FEED', (x * 25.4, y * 25.4, z * 25.4, a), self.feed))
        self.feed = None


with TemporaryDirectory() as folder:
    program = Path(folder) / 'study.ngc'
    program.write_text(sys.stdin.read(), encoding='ascii')
    parameters = Path(folder) / 'fresh.var'
    parameters.touch()
    witness = CanonicalMotion(parameters)
    result, line = gcode.parse(str(program), witness, '', '')
    if result >= gcode.MIN_ERROR:
        raise ValueError(f'LinuxCNC line {line}: {gcode.strerror(result)}')
    print(json.dumps(witness.motions, allow_nan=False))
