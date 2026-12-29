"""The Python FrameSpec keeps the frame limits the two engines share.

The Rust side is pinned by `frame_field_limits_are_the_engines_and_the_open_ends_are_refused`
(apps/bikecraft-egui/app/src/forms/mod.rs); Python still validates projects and imports.
"""
import pytest
from annotated_types import Ge, Gt, Le, Lt

from bikecraft.models import FrameSpec

# field: (minimum, maximum, minimum included, maximum included)
LIMITS = {
    'stack': (200, 1000, False, False), 'head_angle': (45, 90, False, False),
    'head_length': (30, 400, False, False), 'seat_angle': (45, 90, False, False),
    'seat_length': (200, 800, False, False), 'chainstay': (200, 700, False, False),
    'bb_drop': (-100, 150, True, True), 'rear_old': (50, 250, False, False),
    'bb_width': (30, 150, False, False), 'bb_od': (20, 80, False, False),
    'head_od': (30, 90, False, False), 'head_id': (20, 80, False, False),
    'seat_od': (20, 50, False, False), 'seat_wall': (0, 5, False, False),
    'seat_bend_height': (20, 300, False, False), 'fork_length': (200, 700, False, False),
    'fork_offset': (0, 100, True, False), 'lower_headset_stack': (0, 50, True, False),
    'seat_joint_inset': (0, 100, True, False), 'top_joint_inset': (0, 100, True, False),
    'down_joint_inset': (0, 100, True, False), 'front_bsd': (100, 900, False, False),
    'front_tire_height': (10, 150, False, False), 'rear_bsd': (100, 900, False, False),
    'rear_tire_height': (10, 150, False, False),
}


@pytest.mark.parametrize('field', LIMITS)
def test_frame_spec_bounds(field):
    low, high, low_included, high_included = LIMITS[field]
    bounds = {type(item): getattr(item, type(item).__name__.lower())
              for item in FrameSpec.model_fields[field].metadata if type(item) in (Ge, Gt, Le, Lt)}
    assert bounds == {Ge if low_included else Gt: low, Le if high_included else Lt: high}


def test_reach_beyond_700_is_for_long_frames_only():
    assert FrameSpec(reach=699).reach == 699
    for reach in (100, 700):
        with pytest.raises(ValueError):
            FrameSpec(reach=reach)
