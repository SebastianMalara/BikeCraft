"""Frame coordinates: BB at zero, +X forward, +Y rider left, +Z up, mm."""
import math
from .models import FrameSpec
from .tubing import terminal_start


def add(a,b): return [x+y for x,y in zip(a,b)]
def sub(a,b): return [x-y for x,y in zip(a,b)]
def scale(a,s): return [x*s for x in a]
def norm(a): return math.sqrt(sum(x*x for x in a))
def unit(a): return scale(a,1/norm(a))
def cross(a,b): return [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]


def radial_axis(axis):
    if abs(axis[1]) > .9:
        return unit(sub([1, 0, 0], scale(axis, axis[0])))
    return unit(cross(axis, [0, 1, 0]))


def rounded_path(points, preferred_radius):
    """One circular blend through a two-leg construction path."""
    start, corner, end = points
    incoming = unit(sub(corner, start))
    outgoing = unit(sub(end, corner))
    normal = cross(incoming, outgoing)
    if norm(normal) < 1e-8:
        return {"points": points, "samples": points, "radius": None}
    normal = unit(normal)
    angle = math.atan2(norm(cross(incoming, outgoing)), sum(a*b for a,b in zip(incoming, outgoing)))
    half_tangent = math.tan(angle / 2)
    radius = min(preferred_radius, .45 * min(norm(sub(corner, start)), norm(sub(end, corner))) / half_tangent)
    tangent = radius * half_tangent
    entry = sub(corner, scale(incoming, tangent))
    exit = add(corner, scale(outgoing, tangent))
    centre = add(entry, scale(cross(normal, incoming), radius))
    radial = sub(entry, centre)
    arc = [add(centre, add(scale(radial, math.cos(angle*i/16)), scale(incoming, radius*math.sin(angle*i/16))))
           for i in range(1, 16)]
    return {"points": points, "samples": [start, entry, *arc, exit, end], "radius": radius}


def seat_points(spec: FrameSpec):
    angle = math.radians(spec.seat_angle)
    top = [-spec.seat_length*math.cos(angle), 0, spec.seat_length*math.sin(angle)]
    bend = [-spec.seat_bend_height/math.tan(angle)+spec.seat_bend_offset, 0, spec.seat_bend_height]
    return top, bend


def seat_fit_datum(spec: FrameSpec):
    """Fit origin and direction; this does not establish physical insertion."""
    from .tubing import _path
    top, corner = seat_points(spec)
    tube = spec.tube_overrides.get('seat_tube')
    if tube is not None:
        points, _, _ = _path([0, 0, 0], top, tube.bends)
        corner = points[-2]
    return top, unit(sub(top, corner))


def top_seat_joint(spec: FrameSpec):
    return _seat_joint(spec, spec.seat_joint_inset, "Seat joint inset")


def seat_stay_joint(spec: FrameSpec):
    return _seat_joint(spec, spec.seat_joint_inset + spec.seat_stay_drop, "Seat stay drop")


def _seat_joint(spec: FrameSpec, inset, label):
    cap, bend = seat_points(spec)
    if inset == 0:
        return cap
    bb = [0, 0, 0]
    custom = spec.tube_overrides.get('seat_tube')
    if custom is not None:
        start = terminal_start(custom, bb, cap)
    else:
        path = rounded_path([bb, bend, cap], 80)
        start = bb if path['radius'] is None else path['samples'][-2]
    tangent = sub(cap, start)
    if inset >= norm(tangent):
        raise ValueError(f"{label} must keep the joint on the upper straight section of the seat tube")
    return sub(cap, scale(unit(tangent), inset))


def follow_cargo_clamp(geometry, previous=None):
    tandem = previous is not None and geometry.get('tandem_variant')
    if not (tandem or geometry.get('front_cargo') or geometry.get('longtail')):
        return
    limit = 1 - geometry['seat_joint_inset'] / geometry['seat_length']
    for key, stay in ((geometry.get('rear_triangle') or {}).get('stays') or {}).items():
        host = stay.get('start_host')
        if key.startswith('seat_') and host and host['tube'] == 'seat_tube' and not stay.get('start_at_seat_stay_joint'):
            host['fraction'] = min(host['fraction'], limit)
    old = 1 - previous['seat_joint_inset'] / previous['seat_length'] if previous else None
    for member in (geometry.get('topology') or {}).get('extra_tubes', []):
        if tandem and member['id'] != 'stoker-upper':
            continue
        for end in (member['start'], member['end']):
            if end['tube'] == 'seat_tube' and (end['fraction'] > limit or old is not None and abs(end['fraction'] - old) < 1e-9):
                end['fraction'] = limit


def reserve_seat_stays(spec):
    rear = spec.rear_triangle
    if not rear or not spec.seat_joint_inset or (spec.topology and spec.topology.omit_seat_tube):
        return rear
    rear = rear.model_copy(deep=True)
    _, axis = seat_fit_datum(spec)
    for role, stay in rear.stays.items():
        if not role.startswith('seat_') or stay.start_at_seat_stay_joint:
            continue
        if stay.start_host:
            if stay.start_host.tube == 'seat_tube':
                stay.start_host.fraction = min(stay.start_host.fraction, 1 - spec.seat_joint_inset/spec.seat_length)
        else:
            excess = spec.seat_joint_inset + sum(x*y for x,y in zip(stay.start_offset_mm, axis))
            if excess > 1e-8:
                stay.start_offset_mm = tuple(sub(stay.start_offset_mm, scale(axis, excess)))
    return rear


def solve(spec: FrameSpec):
    """Run the retained Python frame reference solver."""
    if spec.topology and any(tube.material for tube in spec.topology.extra_tubes):
        from . import native_runtime
        return native_runtime.run("frame.solve", {"document": spec.model_dump(mode="json")})
    from ._reference_geometry import solve as reference_solve

    return reference_solve(spec)
