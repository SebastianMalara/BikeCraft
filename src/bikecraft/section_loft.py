"""CAD plan bodies for non-round tubes and stays (#166).

A ``section_loft`` body lists the resolved section planes of one member, each
with explicit outer and inner outlines in its own (u, v) coordinates, and the
pieces to build between them:

* ``ruled``: a ruled loft along a straight stretch, exact for the linearly
  interpolated round, oval and rectangular sections the core resolves; a
  ``linear`` piece (a shape change between stations, #181) is lofted between
  its end planes only, since its intermediate planes lie on that surface;
* ``revolve``: a constant section revolved about a circular bend, exact;
* ``smooth``: a smooth loft through the sampled planes of a bend whose
  section changes along it, a sampled approximation.

The outlines are the single description every CAD backend draws (OCP and
FreeCAD here, SolidCraft through ``tubing_cad``). Nothing in this module
substitutes a round body for a section it cannot describe: it raises instead.
"""
import math

ARC_STEP_DEG = .5


def _number(value):
    return float(value)


def outline(section, inner=False):
    """Closed outline of a section as edges in (u, v), counter-clockwise.

    Ellipses and circles start at +u. Lines and arcs keep one edge layout for
    every plane of a member, so a loft can pair them.
    """
    kind = section['kind']
    wall = section['wall_mm'] if inner else 0.
    if kind in ('round', 'oval', 'circle'):
        a, b = section['width_mm'] / 2 - wall, section['height_mm'] / 2 - wall
        if min(a, b) <= 0:
            raise ValueError('The section wall leaves no bore')
        return [{'kind': 'ellipse', 'a': a, 'b': b}]
    if kind == 'rectangular':
        x, y = section['width_mm'] / 2 - wall, section['height_mm'] / 2 - wall
        r = max(section.get('corner_radius_mm', 0) - wall, 0) if inner else section.get('corner_radius_mm', 0)
        if min(x, y) <= 0 or r >= min(x, y) - 1e-8:
            raise ValueError('The rectangular section leaves no straight edge or bore')
        if r <= 1e-9:
            corners = [[x, -y], [x, y], [-x, y], [-x, -y]]
            return [{'kind': 'line', 'start': a, 'end': b} for a, b in zip(corners, corners[1:] + corners[:1])]
        corners = ((x - r, y - r), (-x + r, y - r), (-x + r, -y + r), (x - r, -y + r))
        sides = (([x, -y + r], [x, y - r]), ([x - r, y], [-x + r, y]),
                 ([-x, y - r], [-x, -y + r]), ([-x + r, -y], [x - r, -y]))
        edges = []
        for index, ((start, end), center) in enumerate(zip(sides, corners)):
            edges.append({'kind': 'line', 'start': start, 'end': end})
            edges.append({'kind': 'arc', 'center': list(center), 'radius': r,
                          'start_deg': 90 * index, 'sweep_deg': 90})
        return edges
    if kind == 'aero':
        profile = section['analytic_profile']['inner' if inner else 'outer']
        center, start, end, tip = profile['center'], profile['start'], profile['end'], profile['tip']
        radius = math.dist(center, start)
        angle = math.degrees(math.atan2(start[1] - center[1], start[0] - center[0]))
        return [{'kind': 'arc', 'center': center, 'radius': radius, 'start_deg': angle,
                 'sweep_deg': profile['sweep_deg']},
                {'kind': 'line', 'start': end, 'end': tip},
                {'kind': 'line', 'start': tip, 'end': start}]
    if kind == 'outline':
        points = section['inner' if inner else 'outer']
        return [{'kind': 'spline', 'points': points}]
    if kind == 'blend':
        # A shape change between stations (#181): the core's radial polygon,
        # the same point count on every plane so a ruled loft pairs them.
        points = section['inner' if inner else 'outer']
        return [{'kind': 'line', 'start': list(a), 'end': list(b)} for a, b in zip(points, points[1:] + points[:1])]
    raise ValueError(f'Unsupported section kind {kind!r}')


def edge_points(edge, count=512):
    """Sample one outline edge, start included and end excluded."""
    if edge['kind'] == 'ellipse':
        return [[edge['a'] * math.cos(t), edge['b'] * math.sin(t)]
                for t in (2 * math.pi * i / count for i in range(count))]
    if edge['kind'] == 'line':
        (x0, y0), (x1, y1) = edge['start'], edge['end']
        return [[x0 + (x1 - x0) * i / 8, y0 + (y1 - y0) * i / 8] for i in range(8)]
    if edge['kind'] == 'arc':
        cx, cy = edge['center']
        return [[cx + edge['radius'] * math.cos(math.radians(edge["start_deg"] + edge["sweep_deg"] * i / 64)),
                 cy + edge['radius'] * math.sin(math.radians(edge["start_deg"] + edge["sweep_deg"] * i / 64))]
                for i in range(64)]
    return [list(point) for point in edge['points']]


def polygon(edges):
    return [point for edge in edges for point in edge_points(edge)]


def area_centroid(points):
    area = cx = cy = 0.
    for (x0, y0), (x1, y1) in zip(points, points[1:] + points[:1]):
        cross = x0 * y1 - x1 * y0
        area += cross
        cx += (x0 + x1) * cross
        cy += (y0 + y1) * cross
    area /= 2
    return area, (cx / (6 * area), cy / (6 * area)) if area else (0., 0.)


def _section_key(section):
    keys = ('kind', 'width_mm', 'height_mm', 'wall_mm', 'corner_radius_mm')
    return tuple(section.get(key) for key in keys) + (repr(section.get('outer')),)


def pieces(tube):
    """Split the resolved planes at material and path boundaries."""
    sections = tube['sections']
    boundaries = {0, len(sections) - 1}
    positions = [s['s_mm'] for s in tube.get('stations', [])]
    positions += [seg[key] for seg in tube['path']['segments'] for key in ('s0_mm', 's1_mm')]
    for position in positions:
        matches = [i for i, plane in enumerate(sections) if abs(plane['s_mm'] - position) < 1e-7]
        if not matches:
            raise ValueError('Resolved planes omit a material or path boundary')
        boundaries.add(matches[0])
    ordered = sorted(boundaries)
    result = []
    for first, last in zip(ordered, ordered[1:]):
        middle = (sections[first]['s_mm'] + sections[last]['s_mm']) / 2
        segment = next(seg for seg in tube['path']['segments'] if middle <= seg['s1_mm'] + 1e-9)
        piece = {'first': first, 'last': last}
        constant = all(_section_key(plane['section']) == _section_key(sections[first]['section'])
                       for plane in sections[first:last + 1])
        # A pressed stretch (#167) varies non-linearly between its planes.
        pressed = any(plane['section']['kind'] == 'outline' for plane in sections[first:last + 1])
        if segment['kind'] == 'line' and (constant or not pressed):
            piece['mode'] = 'ruled'
            # A shape change (#181) is linear point by point between two
            # stations, so the end planes alone describe the ruled surface.
            if all(plane['section']['kind'] == 'blend' for plane in sections[first:last + 1]):
                piece['linear'] = True
        elif segment['kind'] == 'arc' and constant:
            piece.update(mode='revolve', center_mm=segment['center_mm'], normal=segment['normal'],
                         angle_rad=(sections[last]['s_mm'] - sections[first]['s_mm']) / segment['radius_mm'])
        else:
            piece['mode'] = 'smooth'
        result.append(piece)
    return result


def _plane(plane):
    section = plane['section']
    return {'s_mm': plane['s_mm'], 'origin_mm': plane['origin_mm'], 'tangent': plane['tangent'],
            'axis_u': plane['axis_u'], 'axis_v': plane['axis_v'], 'kind': section['kind'],
            'outer': outline(section), 'inner': outline(section, inner=True)}


def _annulus(outer, inner):
    """Area and centroid (u, v) of the material between two polygons."""
    (ao, (uo, vo)), (ai, (ui, vi)) = area_centroid(outer), area_centroid(inner)
    area = ao - ai
    return area, ((ao * uo - ai * ui) / area, (ao * vo - ai * vi) / area)


def _world(plane, point):
    return [o + point[0] * u + point[1] * v
            for o, u, v in zip(plane['origin_mm'], plane['axis_u'], plane['axis_v'])]


def sampled_volume(body):
    """Independent estimate from polygon areas along the centroid path.

    A ruled piece interpolates corresponding outline points linearly, so its
    polygon area is quadratic along the piece and Simpson's rule with the
    point-wise mean outline is exact up to the polygon sampling, also when the
    larger axis of an oval changes sides or the centroid drifts sideways. Smooth pieces use the trapezoid rule
    between their dense planes; revolve pieces use Pappus.
    """
    planes = body['sections']
    total = 0.
    for piece in body['pieces']:
        chain = planes[piece['first']:piece['last'] + 1]
        shapes = [(polygon(plane['outer']), polygon(plane['inner'])) for plane in chain]
        stats = []
        for plane, (outer, inner) in zip(chain, shapes):
            area, centre = _annulus(outer, inner)
            stats.append((area, _world(plane, centre)))
        if piece['mode'] == 'revolve':
            area, centre = stats[0]
            q = [c - p for c, p in zip(centre, piece['center_mm'])]
            axial = sum(a * b for a, b in zip(q, piece['normal']))
            radius = math.sqrt(max(0., sum(x * x for x in q) - axial * axial))
            total += area * radius * piece['angle_rad']
            continue
        for index, ((a0, c0), (a1, c1)) in enumerate(zip(stats, stats[1:])):
            first, last = shapes[index], shapes[index + 1]
            if piece['mode'] == 'ruled' and all(len(x) == len(y) for x, y in zip(first, last)):
                mean = [[[(p + q) / 2 for p, q in zip(a, b)] for a, b in zip(x, y)] for x, y in zip(first, last)]
                middle = _annulus(*mean)[0]
                # Ruled pieces lie on straights between parallel planes: their
                # length is the axial distance, also when the centroid drifts.
                length = math.dist(chain[index]['origin_mm'], chain[index + 1]['origin_mm'])
                total += (a0 + 4 * middle + a1) / 6 * length
            else:
                total += (a0 + a1) / 2 * math.dist(c0, c1)
    return total


def plan_body(name, tube, bbox, *, volume=None):
    """A ``section_loft`` body from a resolved tube or profiled stay loft."""
    body = {'name': name, 'kind': 'section_loft',
            'sections': [_plane(plane) for plane in tube['sections']],
            'pieces': pieces(tube),
            'volume_mm3': tube['volume_mm3'] if volume is None else volume,
            'bbox_mm': [list(bbox['min']), list(bbox['max'])],
            'volume_tolerance': 1e-3, 'bbox_tolerance_mm': .25}
    return body


def _dims_at(profile, s, length):
    stations = profile['stations']
    from_tip = length - s + profile['tip_cut_mm']
    first, last = stations[0], stations[-1]
    if from_tip <= first['from_tip_mm']:
        return first['side_mm'], first['plan_mm']
    if from_tip >= last['from_tip_mm']:
        return last['side_mm'], last['plan_mm']
    for a, b in zip(stations, stations[1:]):
        if from_tip <= b['from_tip_mm']:
            t = (from_tip - a['from_tip_mm']) / (b['from_tip_mm'] - a['from_tip_mm'])
            return (a['side_mm'] + (b['side_mm'] - a['side_mm']) * t,
                    a['plan_mm'] + (b['plan_mm'] - a['plan_mm']) * t)
    raise AssertionError


def profiled_stay_bounds(stay):
    """Bounds of a profiled stay's outer surface.

    Lines: the elliptic support function is convex in the semi-axes, so the
    linear pieces attain their extrema at the knots. Arcs: sampled every half
    degree with the exact ellipse support at each plane (sag below 1e-5 R).
    """
    from .stay_deformation import Deformation, face_direction, press_section
    from .stay_section import frame, path_frame

    profile = stay['section_profile']
    length = stay['length_mm']
    # Pressed stretches (#167) are bounded by their outline points at every
    # loft plane and arc sample; the die only removes material.
    pressed = [(item, Deformation.model_validate({key: item[key] for key in (
        'from_tip_mm', 'length_mm', 'depth_mm', 'shape', 'radius_mm', 'transition_mm', 'face_deg')}))
        for item in profile.get('deformations', [])]
    positions = [s['s_mm'] for s in profile['loft']['stations']]
    positions += [s['s_mm'] for s in profile['loft']['sections']
                  if any(item['s_start_mm'] < s['s_mm'] < item['s_end_mm'] for item, _ in pressed)]
    for segment in stay['segments']:
        if segment['kind'] == 'arc':
            count = max(2, math.ceil(math.degrees(segment['angle_rad']) / ARC_STEP_DEG))
            positions += [segment['s0_mm'] + (segment['s1_mm'] - segment['s0_mm']) * i / count
                          for i in range(count + 1)]
    lower, upper = [math.inf] * 3, [-math.inf] * 3
    for s in positions:
        origin, tangent = path_frame(stay['segments'], s)
        u, v = frame(tangent, profile['clock_deg'])
        side, plan = _dims_at(profile, s, length)
        found = next(((item, d) for item, d in pressed if item['s_start_mm'] < s < item['s_end_mm']), None)
        if found is not None:
            item, deformation = found
            depth = deformation.depth_at(length - s + profile['tip_cut_mm'])
            local = face_direction(tangent, u, v, profile['inboard'], deformation.face_deg)
            outline = press_section(side / 2, plan / 2, profile['wall_mm'], local, depth,
                                    deformation.radius())['outer']
            for x, y in outline:
                for k in range(3):
                    value = origin[k] + x * u[k] + y * v[k]
                    lower[k], upper[k] = min(lower[k], value), max(upper[k], value)
            continue
        for k in range(3):
            extent = math.hypot(side / 2 * u[k], plan / 2 * v[k])
            lower[k] = min(lower[k], origin[k] - extent)
            upper[k] = max(upper[k], origin[k] + extent)
    return {'min': lower, 'max': upper}
