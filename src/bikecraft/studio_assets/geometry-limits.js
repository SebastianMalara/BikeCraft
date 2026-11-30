// Admissible frame values, mirrored from FrameSpec (crates/bikecraft-core/src/models.rs
// and src/bikecraft/models.py; tests/test_geometry_limits.py keeps them equal). Studio
// checks a typed value against them before any solve, so an out-of-range entry states
// the range at the field instead of a solver or lock message.
// [minimum, maximum, minimumIncluded, maximumIncluded]
export const geometryLimits = Object.freeze({
  reach: [100, 700, false, false],
  stack: [200, 1000, false, false],
  head_angle: [45, 90, false, false],
  head_length: [30, 400, false, false],
  seat_angle: [45, 90, false, false],
  seat_length: [200, 800, false, false],
  chainstay: [200, 700, false, false],
  bb_drop: [-100, 150, true, true],
  rear_old: [50, 250, false, false],
  bb_width: [30, 150, false, false],
  bb_od: [20, 80, false, false],
  head_od: [30, 90, false, false],
  head_id: [20, 80, false, false],
  seat_od: [20, 50, false, false],
  seat_wall: [0, 5, false, false],
  seat_bend_height: [20, 300, false, false],
  fork_length: [200, 700, false, false],
  fork_offset: [0, 100, true, false],
  lower_headset_stack: [0, 50, true, false],
  seat_joint_inset: [0, 100, true, false],
  top_joint_inset: [0, 100, true, false],
  down_joint_inset: [0, 100, true, false],
  front_bsd: [100, 900, false, false],
  front_tire_height: [10, 150, false, false],
  rear_bsd: [100, 900, false, false],
  rear_tire_height: [10, 150, false, false],
});

// Front-cargo and tandem frames reach further forward.
export const longReach = 2400;

export function limitFor(key, geometry) {
  const limit = geometryLimits[key];
  if (key === "reach" && (geometry?.front_cargo || geometry?.tandem_variant)) return [limit[0], longReach, limit[2], limit[3]];
  return limit;
}

export function withinLimit(value, [minimum, maximum, minimumIncluded, maximumIncluded]) {
  return (minimumIncluded ? value >= minimum : value > minimum) && (maximumIncluded ? value <= maximum : value < maximum);
}
