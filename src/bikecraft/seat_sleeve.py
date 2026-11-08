"""Reference geometry for a sleeve on the upper straight seat tube."""
import math

from .geometry import add, norm, scale, sub, unit
from .steering import signed_section_distance


def resolve(sleeve, top, seat, custom, standard_od, rear, rear_radius):
    if custom:
        stations = custom['stations']
        if stations[0]['section']['kind'] != 'round':
            raise ValueError('Seat sleeve requires a circular seat tube section')
        terminal = custom['path']['segments'][-1]['start_mm']
        stations = [(s['s_mm'], s['section']['width_mm']) for s in stations]
    else:
        terminal = seat['samples'][0 if seat['radius'] is None else -2]
        stations = [(0., standard_od), (math.dist(top, terminal), standard_od)]
    travel = sub(top, terminal)
    if sleeve.setback_mm + sleeve.length_mm > norm(travel) + 1e-8:
        raise ValueError('Seat sleeve must stay on the upper straight segment')
    axis = unit(travel)
    radial = [axis[2], 0., -axis[0]]
    end = sub(top, scale(axis, sleeve.setback_mm))
    start = sub(end, scale(axis, sleeve.length_mm))
    last = stations[-1][0] - sleeve.setback_mm
    first = max(0., last - sleeve.length_mm)

    def radius_at(s):
        a, b = next(((a, b) for a, b in zip(stations, stations[1:]) if s <= b[0]), stations[-2:])
        t = max(0., min(1., (s - a[0]) / (b[0] - a[0])))
        return (a[1] + (b[1] - a[1]) * t) / 2 + sleeve.radial_gap_mm

    profile = [[0., radius_at(first)]]
    profile.extend([s - first, od / 2 + sleeve.radial_gap_mm] for s, od in stations
                   if first + 1e-8 < s < last - 1e-8)
    profile.append([sleeve.length_mm, radius_at(last)])

    def meridian(point, side):
        distance, radius = point
        x, _, z = add(add(start, scale(axis, distance)), scale(radial, side * (radius + sleeve.wall_mm)))
        return [x, z]

    outline = [meridian(p, 1) for p in profile] + [meridian(p, -1) for p in reversed(profile)]
    volume = math.pi * sleeve.wall_mm * sum(
        (b[0] - a[0]) * (a[1] + b[1] + sleeve.wall_mm) for a, b in zip(profile, profile[1:]))
    gap = signed_section_distance([rear[0], rear[2]], outline) - rear_radius
    return {'start_mm':start, 'end_mm':end, 'axis':axis, 'bore_profile_mm':profile,
            'length_mm':sleeve.length_mm, 'wall_mm':sleeve.wall_mm, 'radial_gap_mm':sleeve.radial_gap_mm,
            'outline_xz_mm':outline, 'volume_mm3':volume, 'rear_disk_gap_mm':gap}
