"""Derive a general ``kind: graph`` document from a saved frame document.

The conversion is deterministic and only covers frames whose material members
are straight circular tubes of uniform section. Anything the graph cannot
represent is refused with the list of reasons, never reduced silently. Members
the frame model generates without a declaration (the simplified rear-stay
proxies) are listed as excluded, not converted. Attachments in the interior of
a member use the graph's member anchors, so no tube is split.

The result is a nominal graph. It says nothing about weld, joint shaping,
contact, strength or fabrication.
"""
import math

from . import native_runtime
from .geometry import add, norm, scale, sub

_STANDARD = {'bb_shell': 'bb-shell', 'head_tube': 'head-tube', 'seat_tube': 'seat-tube',
             'top_tube': 'top-tube', 'down_tube': 'down-tube'}
_TOLERANCE = 1e-6  # mm: declared attachment points must lie on the host axis
_DATUM = 'frame-origin'
_PROXIES = ('chain_left', 'chain_drive', 'seat_left', 'seat_drive')


class FrameGraphError(ValueError):
    """The frame has data the graph cannot represent. ``reasons`` lists every cause."""

    def __init__(self, reasons):
        self.reasons = list(reasons)
        super().__init__('Frame cannot be converted to a general graph: ' + '; '.join(self.reasons))


def _lerp(a, b, t):
    return add(a, scale(sub(b, a), t))


def _fraction_on(start, end, point):
    """Fraction of ``point`` along the segment, or None when it is off the axis."""
    axis = sub(end, start)
    length2 = sum(v * v for v in axis)
    t = sum(p * a for p, a in zip(sub(point, start), axis)) / length2
    return t if norm(sub(point, _lerp(start, end, t))) <= _TOLERANCE and -1e-9 <= t <= 1 + 1e-9 else None


def _refusals(geometry):
    reasons = []
    topology = geometry.get('topology') or {}
    if geometry.get('rear_triangle'):
        reasons.append('a declared rear_triangle has dropout plates, flanges and arcs that are not graph members')
    if geometry.get('seat_sleeve') or geometry.get('seat_sleeve_lower'):
        reasons.append('seat sleeves are not graph members')
    if geometry.get('tube_overrides'):
        reasons.append('custom tube overrides have profiles a uniform graph member cannot carry')
    if geometry.get('head_upper_od') not in (None, geometry['head_od']):
        reasons.append('a tapered head tube cannot be a uniform tube')
    if geometry.get('chainstay_layout') != 'tubular':
        reasons.append('only tubular chainstay layouts are supported')
    if topology.get('joints'):
        reasons.append('nominal topology joints are not converted')
    return reasons


def frame_to_graph(document):
    """Return ``{"graph": <kind graph document>, "conversion": {...}}`` for a saved frame."""
    if (not isinstance(document, dict) or document.get('kind') in {'assembly', 'tandem', 'bakfiets', 'beam', 'power_unit', 'graph'}
            or 'assembly_version' in document or 'study_document_version' in document or 'graph_version' in document):
        raise FrameGraphError(['only a saved frame document is converted'])
    frame = native_runtime.run('document.normalize', {'document': document})['document']
    geometry = frame['geometry']
    reasons = _refusals(geometry)
    seatless = bool((geometry.get('topology') or {}).get('omit_seat_tube'))
    if reasons:
        raise FrameGraphError(reasons)
    resolved = native_runtime.run('frame.connectivity_geometry' if seatless else 'frame.solve', {'document': frame})
    points, proxies = resolved['points'], resolved['study_proxies']
    members = {}  # graph id -> dict(start, end, od, wall, source)
    bb_width = geometry['bb_width']
    bore = geometry['bb_bore'] or geometry['bb_od'] - 2 * proxies['bb_default_wall']
    members['bb-shell'] = dict(start=[points['bb'][0], -bb_width / 2, points['bb'][2]],
                               end=[points['bb'][0], bb_width / 2, points['bb'][2]],
                               od=geometry['bb_od'], wall=(geometry['bb_od'] - bore) / 2, source='bb_shell')
    members['head-tube'] = dict(start=points['head_bottom'], end=points['head_top'], od=geometry['head_od'],
                                wall=(geometry['head_od'] - geometry['head_id']) / 2, source='head_tube')
    if not seatless:
        curve = resolved['seat_curve']
        corner_fraction = _fraction_on(curve['points'][0], curve['points'][-1], curve['points'][1])
        if curve.get('radius') is not None or corner_fraction is None:
            reasons.append('a bent seat tube is not a straight graph member')
        else:
            members['seat-tube'] = dict(start=curve['points'][0], end=curve['points'][-1],
                                        od=geometry['seat_od'], wall=geometry['seat_wall'], source='seat_tube')
    for role in ('top_tube', 'down_tube'):
        tube = resolved['tubes'].get(role)
        if tube is None:
            continue
        walls = {wall for _, wall in tube['profile']}
        if max(walls) - min(walls) > 1e-9:
            reasons.append(f'{role} is a butted catalog tube (walls {min(walls):g}-{max(walls):g} mm), not a uniform wall')
            continue
        members[_STANDARD[role]] = dict(start=tube['start'], end=tube['end'], od=tube['stock']['od'],
                                        wall=min(walls), source=role)
    extras = resolved.get('extra_tubes', [])
    for tube in extras:
        if tube['id'] in members:
            reasons.append(f"extra tube id {tube['id']} collides with a frame member id")
        members[tube['id']] = dict(start=tube['start'], end=tube['end'], od=tube['diameter_mm'],
                                   wall=tube['wall_mm'], source='extra_tube:' + tube['id'])
    if reasons:
        raise FrameGraphError(reasons)

    def anchor_to(point, graph_id, hosts):
        """Attach to the first host the point lies on; otherwise place it relative to the datum."""
        for host in hosts:
            if host in members and host != graph_id:
                fraction = _fraction_on(members[host]['start'], members[host]['end'], point)
                if fraction is not None:
                    return {'member': host, 'fraction': fraction}
        return {'datum': _DATUM, 'offset_mm': list(point)}

    junctions = {  # standard tube endpoint -> hosts named by the frame's own nominal junctions
        ('seat-tube', 'start'): ['bb-shell'],
        ('down-tube', 'start'): ['bb-shell'], ('down-tube', 'end'): ['head-tube'],
        ('top-tube', 'start'): ['seat-tube'], ('top-tube', 'end'): ['head-tube'],
    }
    declared = {tube['id']: tube for tube in (geometry.get('topology') or {}).get('extra_tubes', [])}
    graph_members, attachments = [], {}
    for graph_id, member in members.items():
        ends = {}
        for endpoint in ('start', 'end'):
            if member['source'].startswith('extra_tube:'):
                attach = declared[graph_id][endpoint]
                host = attach['tube']
                if host in _STANDARD:
                    host = _STANDARD[host]
                if host not in members or host == 'rear_axle' or str(host).startswith(('rear_', 'joint:')):
                    reasons.append(f'extra tube {graph_id} {endpoint} is attached to {attach["tube"]}, which the graph does not represent')
                    continue
                fraction = attach['fraction']
                expected = _lerp(members[host]['start'], members[host]['end'], fraction)
                if norm(sub(expected, member[endpoint])) > _TOLERANCE:
                    reasons.append(f'extra tube {graph_id} {endpoint} does not lie on {attach["tube"]} at {fraction:g}')
                    continue
                ends[endpoint] = {'member': host, 'fraction': fraction}
            else:
                ends[endpoint] = anchor_to(member[endpoint], graph_id, junctions.get((graph_id, endpoint), []))
        graph_members.append({'id': graph_id, 'start': ends.get('start'), 'end': ends.get('end'),
                              'diameter_mm': member['od'], 'wall_mm': member['wall']})
        attachments[graph_id] = ends
    if reasons:
        raise FrameGraphError(reasons)
    graph = {'graph_version': 1, 'kind': 'graph', 'name': geometry['name'],
             'datums': [{'id': _DATUM, 'origin_mm': [0.0, 0.0, 0.0]}], 'joints': [], 'members': graph_members}
    try:
        report = native_runtime.run('project.connectivity', {'kind': 'graph', 'document': graph})['graph']
    except native_runtime.NativeCoreError as error:
        raise FrameGraphError([f'the derived graph was rejected by the graph validator: {error}']) from error

    # Self-checks: the derived graph must reproduce the geometry and the frame's own relations.
    for row in report['members']:
        source = members[row['id']]
        if (norm(sub(row['start_mm'], source['start'])) > _TOLERANCE
                or norm(sub(row['end_mm'], source['end'])) > _TOLERANCE):
            raise FrameGraphError([f"member {row['id']} does not reproduce the frame geometry"])
    frame_ids = {'bb_shell': 'bb-shell', 'head_tube': 'head-tube', 'seat_tube': 'seat-tube',
                 'top_tube': 'top-tube', 'down_tube': 'down-tube'}
    frame_ids.update({'extra_tube_' + tube['id']: tube['id'] for tube in extras})
    nominal = native_runtime.run('frame.connectivity', {'document': frame})
    frame_links = {tuple(sorted((frame_ids[c['a']], frame_ids[c['b']]))) for c in nominal['connections']
                   if c['a'] in frame_ids and c['b'] in frame_ids}
    graph_links = {tuple(sorted((c['a'], c['b']))) for c in report['connections']}
    if frame_links != graph_links:
        raise FrameGraphError([f'the derived links differ from the frame links: '
                               f'{sorted(frame_links ^ graph_links)}'])
    return {
        'graph': graph,
        'conversion': {
            'represented': [{'graph_id': graph_id, 'source': member['source']} for graph_id, member in members.items()],
            'excluded': [{'id': role, 'reason': 'undeclared simplified rear-stay proxy, not a declared member'}
                         for role in _PROXIES],
            'status': report['status'],
            'limitations': [
                'Nominal graph: no weld, joint shaping, contact, strength or fabrication is asserted.',
                'Members are straight circular tubes of uniform wall; the bottom bracket shell and head tube '
                'are reduced to their outer diameter and bore.',
                'Fork, wheels, rear triangle and every other assembly part are outside the converted subset.',
            ],
        },
    }
