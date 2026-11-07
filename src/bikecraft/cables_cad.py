"""One-wall capsule cuts in the standard round front-triangle stock."""
import math

from .geometry import add, cross, norm, scale, sub
from .steering import dot


def _simpson(function, low, high, count):
    step = (high - low) / count
    total = function(low) + function(high)
    total += sum((4 if index % 2 else 2) * function(low + index * step) for index in range(1, count))
    return total * step / 3


def _removed_volume(tube, port):
    """Integrate the radial wall thickness across the projected capsule."""
    profile = tube['profile']
    radius = tube['stock']['od'] / 2
    station = port['station_mm']
    half_width = port['width_mm'] / 2
    straight = (port['length_mm'] - port['width_mm']) / 2

    def slice_area(theta):
        y = half_width * math.sin(theta)
        cap = half_width * math.cos(theta)
        lo, hi = station - straight - cap, station + straight + cap
        outer = math.sqrt(radius * radius - y * y)
        volume = 0.
        for (start, a), (end, b) in zip(profile, profile[1:]):
            left, right = max(start, lo), min(end, hi)
            if right <= left:
                continue

            def thickness(x):
                wall = a + (b - a) * (x - start) / (end - start)
                return outer - math.sqrt((radius - wall) ** 2 - y * y)

            volume += _simpson(thickness, left, right, 12)
        return volume * cap

    return _simpson(slice_area, -math.pi / 2, math.pi / 2, 128)


def compile_cuts(cables, geometry, command):
    cuts = {}
    commands = []
    footprints = {}
    for port in cables['guides']:
        if port['port_status'] != 'straight_round_host':
            continue
        host = port['tube']
        tube = geometry['tubes'][host]
        radius = tube['stock']['od'] / 2
        inner = radius - max(wall for _, wall in tube['profile'])
        if port['width_mm'] / 2 >= inner:
            raise ValueError(f"Cable port {port['id']} is too wide for a one-wall cut.")
        station = port['station_mm']
        half = port['length_mm'] / 2
        outward = port['outward']
        spread = math.asin(port['width_mm'] / (2 * inner))
        previous = footprints.setdefault(host, [])
        for prior, prior_half, axis, prior_spread in previous:
            angle = math.atan2(norm(cross(axis, outward)), sum(a * b for a, b in zip(axis, outward)))
            if abs(station - prior) < half + prior_half and angle < spread + prior_spread:
                raise ValueError(f"Cable port {port['id']} may overlap another cut on the same tube.")
        previous.append((station, half, outward, spread))
        tangent = port['tangent']
        height = norm(sub(port['surface_mm'], port['axis_origin_mm'])) + 2
        name = 'cable_port_' + port['id']
        sketch = name + '_profile'
        width = port['width_mm']
        straight = (port['length_mm'] - width) / 2
        if straight > 1e-7:
            outline = command('sketch.slot.center_to_center', p0=[-straight, 0], p1=[straight, 0], width=width)
            entities = ['l1', 'a1', 'l2', 'a2']
        else:
            outline = command('sketch.circle.center', center=[0, 0], radius=width / 2)
            entities = ['c1']
        commands.extend([
            command('sketch.create', name=sketch, plane={
                'origin': add(port['axis_origin_mm'], scale(outward, height)),
                'x_dir': tangent, 'y_dir': cross(outward, tangent)}),
            outline, command('sketch.constraint.fix', entities=entities, fixed=True), command('sketch.finish'),
            command('solid.extrude', sketch=sketch, profiles=[0], distance=height,
                    direction='negative', operation='cut', targets=[host], name=name),
        ])
        cuts.setdefault(host, []).append({'guide': port['id'], 'removed_volume_mm3': _removed_volume(tube, port),
            'centerline_mm': port['axis_origin_mm'], 'tangent': tangent, 'outward': outward,
            'round_end_offset_mm': straight, 'radius_mm': width / 2})
    return commands, cuts


def validate_topology(tube, cuts, topology):
    outer = tube['stock']['od'] / 2
    min_wall = min(wall for _, wall in tube['profile'])
    for cut in cuts:
        outward = cut['outward']
        half = cut['round_end_offset_mm']
        for offset in sorted({-half, half}):
            center = add(cut['centerline_mm'], scale(cut['tangent'], offset))
            found = False
            for face in topology['cylinders']:
                origin, axis = face['origin'], face['axis']
                radial = sub(origin, center)
                shift = dot(radial, outward)
                alignment = abs(dot(axis, outward))
                if (abs(face['radius'] - cut['radius_mm']) > .01 or alignment < 1 - 1e-6
                        or norm(sub(radial, scale(outward, shift))) > .01):
                    continue
                lo, hi = sorted(shift + dot(axis, outward) * t for t in face['extent'])
                if lo > 0 and outer - min_wall - .01 < hi <= outer + .01 and hi - lo >= min_wall - .01:
                    found = True
                    break
            if not found:
                return cut['guide']
    return None
