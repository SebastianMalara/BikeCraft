"""Non-round and tapered stay sections (#166); reference twin of stay_section.rs.

Stations are measured along the developed centreline from the uncut tip of
the tube (the dropout end). ``side_mm`` lies in the side view, normal to the
centreline, and ``plan_mm`` across it. Axes vary linearly between stations
and hold beyond them; the wall is the stay's ``wall_mm``.
"""
import math

from pydantic import BaseModel, ConfigDict, Field, field_validator, model_validator

from .stay_deformation import (HOLD_INTERVAL_MM, MIN_BORE_MM, TRANSITION_PLANES, face_direction,
                              outlines_cross, press_section)

ASSUMPTIONS = ('orientation', 'transition', 'extent')


class _Strict(BaseModel):
    model_config = ConfigDict(extra='forbid')


class SectionStation(_Strict):
    from_tip_mm: float = Field(ge=0, le=2000)
    side_mm: float = Field(gt=2, lt=80)
    plan_mm: float = Field(gt=2, lt=80)

    @field_validator('*', mode='before')
    @classmethod
    def numeric(cls, value):
        if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value):
            raise ValueError('Invalid stay section station')
        return value


class StaySection(_Strict):
    stations: list[SectionStation] = Field(min_length=1, max_length=8)
    clock_deg: float = Field(default=0.0, ge=-90, le=90, exclude_if=lambda value: value == 0)
    source: str | None = Field(default=None, max_length=160, exclude_if=lambda value: value is None)
    assumed: list[str] = Field(default_factory=list, max_length=3, exclude_if=lambda value: not value)

    @field_validator('clock_deg', mode='before')
    @classmethod
    def numeric(cls, value):
        if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value):
            raise ValueError('Stay section clocking must lie within ±90°')
        return value

    @model_validator(mode='after')
    def ordered(self):
        if any(a.from_tip_mm >= b.from_tip_mm for a, b in zip(self.stations, self.stations[1:])):
            raise ValueError('Stay section stations must increase from the tip')
        if any(a not in ASSUMPTIONS for a in self.assumed) or len(set(self.assumed)) != len(self.assumed):
            raise ValueError('Invalid stay section assumption')
        return self

    def envelope(self):
        return max(max(s.side_mm, s.plan_mm) for s in self.stations)

    def kind(self):
        return 'round' if all(s.side_mm == s.plan_mm for s in self.stations) else 'oval'

    def dims(self, from_tip):
        first, last = self.stations[0], self.stations[-1]
        if from_tip <= first.from_tip_mm:
            return first.side_mm, first.plan_mm
        if from_tip >= last.from_tip_mm:
            return last.side_mm, last.plan_mm
        i = next(i for i, (_, b) in enumerate(zip(self.stations, self.stations[1:])) if from_tip <= b.from_tip_mm)
        a, b = self.stations[i], self.stations[i + 1]
        t = (from_tip - a.from_tip_mm) / (b.from_tip_mm - a.from_tip_mm)
        return a.side_mm + (b.side_mm - a.side_mm) * t, a.plan_mm + (b.plan_mm - a.plan_mm) * t

    def check_wall(self, wall):
        if any(2 * wall >= min(s.side_mm, s.plan_mm) for s in self.stations):
            raise ValueError('Stay wall must be below the smaller section semi-axis')


def _add(a, b): return [x + y for x, y in zip(a, b)]
def _sub(a, b): return [x - y for x, y in zip(a, b)]
def _mul(a, k): return [x * k for x in a]
def _dot(a, b): return sum(x * y for x, y in zip(a, b))
def _cross(a, b): return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]


def _unit(a):
    n = math.sqrt(_dot(a, a))
    if n < 1e-8:
        raise ValueError('Degenerate stay path')
    return _mul(a, 1 / n)


def _annulus_area(side, plan, wall):
    a, b = side / 2, plan / 2
    return math.pi * (a * b - (a - wall) * (b - wall))


def path_frame(segments, s):
    segment = next((x for x in segments if s <= x['s1_mm'] + 1e-9), segments[-1])
    s0, s1 = segment['s0_mm'], segment['s1_mm']
    fraction = min(1., max(0., (s - s0) / (s1 - s0))) if s1 > s0 else 0.
    start = segment['start_mm']
    if segment['kind'] == 'arc':
        center, normal = segment['center_mm'], segment['normal']
        angle = segment['angle_rad'] * fraction
        radial = _sub(start, center)
        turned = _add(_mul(radial, math.cos(angle)), _mul(_cross(normal, radial), math.sin(angle)))
        return _add(center, turned), _unit(_cross(normal, turned))
    end = segment['end_mm']
    return _add(start, _mul(_sub(end, start), fraction)), _unit(_sub(end, start))


def _rotate(u, v, clock_deg):
    if clock_deg == 0:
        return u, v
    angle = math.radians(clock_deg)
    sin, cos = math.sin(angle), math.cos(angle)
    return _add(_mul(u, cos), _mul(v, sin)), _add(_mul(v, cos), _mul(u, -sin))


def frame(tangent, clock_deg):
    reference = [0, 1, 0] if abs(tangent[1]) < .9 else [0, 0, 1]
    u = _unit(_cross(reference, tangent))
    return _rotate(u, _cross(tangent, u), clock_deg)


def _dedup(values):
    values = sorted(values)
    out = []
    for value in values:
        if not out or abs(value - out[-1]) > 1e-9:
            out.append(value)
    return out


def _segment_at(segments, s):
    return next((x for x in segments if s <= x['s1_mm'] + 1e-9), segments[-1])


class _Pressing:
    """The stay's deformations (#167) along its resolved centreline."""

    def __init__(self, segments, length, tip_cut, section, deformations):
        self.segments, self.length, self.tip_cut = segments, length, tip_cut
        self.section, self.deformations = section, list(deformations)
        self.inboard = 0.
        self.zones = []
        if not self.deformations:
            return
        middle, _ = path_frame(segments, length / 2)
        if abs(middle[1]) < 1:
            raise ValueError('A deformation needs a stay that leaves the centre plane')
        self.inboard = -1. if middle[1] > 0 else 1.
        margin = section.envelope()
        for index, deformation in enumerate(self.deformations):
            start, end = deformation.zone()
            if start < tip_cut + margin - 1e-9 or end > tip_cut + length - margin + 1e-9:
                raise ValueError('A stay deformation must lie inside the tube, '
                                 'one section envelope from each end')
            t = deformation.transition()
            edges = _dedup([length - (f - tip_cut) for f in (start, start + t, end - t, end)])
            self.zones.append((index, deformation, edges))

    def knots(self):
        return [s for _, _, edges in self.zones for s in edges]

    def samples(self):
        result = []
        for _, _, edges in self.zones:
            pairs = list(zip(edges, edges[1:]))
            for k, (a, b) in enumerate(pairs):
                n = TRANSITION_PLANES if k in (0, len(pairs) - 1) else max(1, math.ceil((b - a) / HOLD_INTERVAL_MM))
                result += [a + (b - a) * i / n for i in range(1, n)]
        return result

    def active(self, s):
        """Index, declaration and depth of the deformation pressing at ``s``."""
        from_tip = self.length - s + self.tip_cut
        for index, deformation, edges in self.zones:
            if edges[0] - 1e-9 <= s <= edges[-1] + 1e-9:
                depth = deformation.depth_at(from_tip)
                if depth > 0:
                    return index, deformation, depth
        return None

    def press(self, s, tangent, u, v, side, plan, wall):
        found = self.active(s)
        if found is None:
            return None
        index, deformation, depth = found
        direction = face_direction(tangent, u, v, self.inboard, deformation.face_deg)
        pressed = press_section(side / 2, plan / 2, wall, direction, depth, deformation.radius())
        return index, depth, direction, pressed


def apply(resolved, section, wall, tip_cut, deformations=()):
    """Add per-plane sections, a CAD loft and the material volume."""
    segments = resolved['segments']
    length = resolved['length_mm']
    kind = section.kind()
    pressing = _Pressing(segments, length, tip_cut, section, deformations)

    def dims(s):
        return section.dims(length - s + tip_cut)

    def value(s, tangent, u, v):
        side, plan = dims(s)
        found = pressing.press(s, tangent, u, v, side, plan, wall)
        if found is None:
            return {'kind': kind, 'width_mm': side, 'height_mm': plan, 'wall_mm': wall}
        index, depth, direction, pressed = found
        return {'kind': 'outline', 'width_mm': side, 'height_mm': plan, 'wall_mm': wall,
                'deformation': index, 'depth_mm': depth, 'direction': direction,
                'outer': pressed['outer'], 'inner': pressed['inner'], 'area_mm2': pressed['area']}

    knots = [0., length]
    for segment in segments:
        knots += [segment['s0_mm'], segment['s1_mm']]
    stations = []
    for station in section.stations:
        s = length - (station.from_tip_mm - tip_cut)
        if 0 < s < length:
            knots.append(s)
        stations.append({'from_tip_mm': station.from_tip_mm, 's_mm': s,
                         'side_mm': station.side_mm, 'plan_mm': station.plan_mm})
    knots = _dedup(knots + pressing.knots())
    samples = list(knots) + pressing.samples()
    for segment in segments:
        if segment['kind'] == 'arc':
            n = max(math.ceil(segment['angle_rad'] / math.radians(5)), 2)
            s0, s1 = segment['s0_mm'], segment['s1_mm']
            samples += [s0 + (s1 - s0) * i / n for i in range(1, n)]
    samples = _dedup(samples)
    if len(samples) > 300:
        raise ValueError('Stay section requires more than 300 loft planes')

    def pressed_area(s, segment):
        # A pressed section's centroid leaves the centreline: on a bend the
        # material nearer the bend centre sweeps a shorter path (Pappus).
        origin, tangent = path_frame(segments, s)
        u, v = frame(tangent, section.clock_deg)
        side, plan = dims(s)
        found = pressing.press(s, tangent, u, v, side, plan, wall)
        if found is None:
            return _annulus_area(side, plan, wall)
        area, moment = found[3]['area'], found[3]['moment']
        if segment['kind'] == 'arc':
            toward = _unit(_sub(segment['center_mm'], origin))
            area -= (moment[0] * _dot(toward, u) + moment[1] * _dot(toward, v)) / segment['radius_mm']
        return area

    volume = 0.
    for a, b in zip(knots, knots[1:]):
        if pressing.active((a + b) / 2) is None:
            area = [_annulus_area(*dims(s), wall) for s in (a, (a + b) / 2, b)]
            volume += (b - a) / 6 * (area[0] + 4 * area[1] + area[2])
            continue
        segment = _segment_at(segments, (a + b) / 2)
        panels = [s for s in samples if a - 1e-9 <= s <= b + 1e-9]
        for p, q in zip(panels, panels[1:]):
            volume += (q - p) / 6 * (pressed_area(p, segment) + 4 * pressed_area((p + q) / 2, segment)
                                     + pressed_area(q, segment))
    loft = []
    for s in samples:
        origin, tangent = path_frame(segments, s)
        u, v = frame(tangent, section.clock_deg)
        loft.append({'s_mm': s, 'origin_mm': origin, 'tangent': tangent, 'axis_u': u, 'axis_v': v,
                     'section': value(s, tangent, u, v)})
    for plane in resolved['sections']:
        u, v = _rotate(plane['axis_u'], plane['axis_v'], section.clock_deg)
        plane['axis_u'], plane['axis_v'] = u, v
        plane['section'] = value(plane['s_mm'], plane['tangent'], u, v)
    resolved_deformations = []
    for index, deformation, edges in pressing.zones:
        t = deformation.transition()
        bores = []
        for from_tip in (deformation.zone()[0] + t, deformation.from_tip_mm, deformation.zone()[1] - t):
            s = length - (from_tip - tip_cut)
            _, tangent = path_frame(segments, s)
            u, v = frame(tangent, section.clock_deg)
            pressed = pressing.press(s, tangent, u, v, *dims(s), wall)[3]
            if pressed['bore'] < MIN_BORE_MM:
                raise ValueError('The deformation collapses the stay bore')
            if outlines_cross(pressed['outer'], pressed['inner']):
                raise ValueError('The deformation folds the stay section')
            bores.append(pressed['bore'])
        s = length - (deformation.from_tip_mm - tip_cut)
        centre, tangent = path_frame(segments, s)
        u, v = frame(tangent, section.clock_deg)
        local = face_direction(tangent, u, v, pressing.inboard, deformation.face_deg)
        resolved_deformations.append({
            'index': index, 'shape': deformation.shape, 'from_tip_mm': deformation.from_tip_mm,
            'length_mm': deformation.length_mm, 'transition_mm': t, 'depth_mm': deformation.depth_mm,
            'radius_mm': deformation.radius_mm, 'face_deg': deformation.face_deg,
            's_start_mm': edges[0], 's_end_mm': edges[-1], 'centre_s_mm': s, 'centre_mm': centre,
            'direction': [local[0] * u[k] + local[1] * v[k] for k in range(3)],
            'minimum_bore_mm': min(bores)})
    ends = [list(dims(0.)), list(dims(length))]
    resolved['diameter_mm'] = section.envelope()
    method = 'Simpson integration of the linear elliptic annulus; exact for centred sections'
    if pressing.zones:
        method += ('. Pressed planes: composite Simpson over the exact annulus less the polygon area the die '
                   'removes, with the centroid shift on bends')
    resolved['section_profile'] = {
        'kind': kind, 'clock_deg': section.clock_deg, 'source': section.source,
        'assumed': list(section.assumed), 'stations': stations, 'wall_mm': wall,
        'envelope_mm': section.envelope(),
        'minimum_dimension_mm': min(min(s.side_mm, s.plan_mm) for s in section.stations),
        'start_section_mm': ends[0], 'end_section_mm': ends[1], 'tip_cut_mm': tip_cut,
        'volume_mm3': volume,
        'loft': {'path': {'segments': segments, 'length_mm': length},
                 'stations': [{'s_mm': s} for s in knots], 'sections': loft, 'volume_mm3': volume,
                 'volume_method': method},
    }
    if pressing.zones:
        resolved['section_profile'].update(deformations=resolved_deformations, inboard=pressing.inboard)
    return resolved


def semi_axes(stay, plane):
    section = plane.get('section')
    if isinstance(section, dict):
        return section['width_mm'] / 2, section['height_mm'] / 2
    radial = stay['diameter_mm'] / 2
    return radial, stay.get('normal_diameter_mm', stay['diameter_mm']) / 2


def published(record):
    """Twin of ``stay_section::published``: nominal diameter and section."""
    def positive(key):
        value = record.get(key)
        return value if isinstance(value, (int, float)) and value > 0 else None
    od = positive('od_mm')
    oval = record.get('oval_mm')
    assumed = []
    if oval:
        a, b = oval
        if record.get('oval_axes') == 'side_plan':
            side, plan = a, b
        else:
            assumed.append('orientation')
            side, plan = max(a, b), min(a, b)
    elif od is not None:
        side = plan = od
    else:
        raise ValueError('The catalogue record publishes no stay section')
    diameter = od if od is not None else max(side, plan)
    source = (f"{record['source_id']} p. {record['section_page']}"
              if record.get('source_id') and record.get('section_page') else None)
    tip, taper = positive('tip_diameter_mm'), positive('taper_length_mm')
    if tip is not None and taper is not None:
        stations = [{'from_tip_mm': 0., 'side_mm': tip, 'plan_mm': tip}]
        if oval and od is not None:
            assumed += ['transition', 'extent']
        stations.append({'from_tip_mm': taper, 'side_mm': side, 'plan_mm': plan})
    elif oval:
        if od is not None:
            assumed.append('extent')
        stations = [{'from_tip_mm': 0., 'side_mm': side, 'plan_mm': plan}]
    else:
        return diameter, None
    section = {'stations': stations}
    if source is not None:
        section['source'] = source
    if assumed:
        section['assumed'] = assumed
    return diameter, StaySection.model_validate(section)
