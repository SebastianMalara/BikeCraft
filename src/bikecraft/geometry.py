"""Frame coordinates: BB at zero, +X forward, +Y rider left, +Z up, mm."""
import math
from .models import FrameSpec
from .catalog import get_tube, trimmed_profile, tube_volume
from .tubing import resolve_tube, terminal_start
from . import rear_triangle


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


def top_seat_joint(spec: FrameSpec):
    cap, bend = seat_points(spec)
    if spec.seat_joint_inset == 0:
        return cap
    bb = [0, 0, 0]
    custom = spec.tube_overrides.get('seat_tube')
    if custom is not None:
        start = terminal_start(custom, bb, cap)
    else:
        path = rounded_path([bb, bend, cap], 80)
        start = bb if path['radius'] is None else path['samples'][-2]
    tangent = sub(cap, start)
    if spec.seat_joint_inset >= norm(tangent):
        raise ValueError("Seat joint inset must keep the joint on the upper straight section of the seat tube")
    return sub(cap, scale(unit(tangent), spec.seat_joint_inset))


def solve(spec: FrameSpec):
    ha=math.radians(spec.head_angle)
    u=[-math.cos(ha),0,math.sin(ha)]; f=[math.sin(ha),0,math.cos(ha)]
    ht=[spec.reach,0,spec.stack]; hb=sub(ht,scale(u,spec.head_length))
    st,bend=seat_points(spec)
    rear=[-math.sqrt(spec.chainstay**2-spec.bb_drop**2),0,spec.bb_drop]
    crown=sub(hb,scale(u,spec.lower_headset_stack))
    axle=add(sub(crown,scale(u,math.sqrt(spec.fork_length**2-spec.fork_offset**2))),scale(f,spec.fork_offset))
    points={"bb":[0,0,0],"head_top":ht,"head_bottom":hb,"seat_top":st,"seat_bend":bend,
            "rear_axle":rear,"fork_crown":crown,"front_axle":axle,
            "top_head_joint":sub(ht,scale(u,spec.top_joint_inset)),
            "down_head_joint":add(hb,scale(u,spec.down_joint_inset))}
    top_seat=top_seat_joint(spec)
    tubes={}
    tubing={}
    for name,start,end,assignment in [("top_tube",top_seat,points["top_head_joint"],spec.top_tube),
                                       ("down_tube",points["bb"],points["down_head_joint"],spec.down_tube)]:
        if (name == "top_tube" and not spec.has_top_tube) or (name == "down_tube" and not spec.has_down_tube):
            continue
        length=norm(sub(end,start))
        if name in spec.tube_overrides:
            custom=resolve_tube(spec.tube_overrides[name],start,end)
            tubing[name]=custom
            profile=[[x['s_mm'],x['section']['wall_mm']] for x in custom['stations']]
            volume=custom['volume_mm3']
            stock_info={'code':'CUSTOM','family':'user-defined','od':custom['stations'][0]['section']['height_mm'],
                        'length':spec.tube_overrides[name].stock_length_mm,'source_id':custom['source']}
            trim_start,trim_end=custom['trim_start_mm'],custom['trim_end_mm']
        else:
            stock=get_tube(assignment.code)
            profile=trimmed_profile(stock,length,assignment.trim_start,assignment.reverse)
            volume=tube_volume(stock,profile)
            stock_info=stock.model_dump()
            trim_start,trim_end=assignment.trim_start,stock.length-length-assignment.trim_start
        tubes[name]={"start":start,"end":end,"length":length,"stock":stock_info,
                     "profile":profile,"volume_mm3":volume,
                     "trim_start":trim_start,"trim_end":trim_end}
    # Pitch the whole rigid frame to seat the unequal tire envelopes on one ground plane.
    rf=spec.front_bsd/2+spec.front_tire_height; rr=spec.rear_bsd/2+spec.rear_tire_height
    d=sub(axle,rear); theta=math.asin((rf-rr)/math.hypot(d[0],d[2]))-math.atan2(d[2],d[0])
    # Rotate all frame geometry into a common ground frame. Trail is positive
    # when the steering-axis intersection is ahead of the front contact.
    sn, cs = math.sin(theta), math.cos(theta)
    def ground_xz(point): return [point[0]*cs-point[2]*sn, point[0]*sn+point[2]*cs]
    rear_ground = ground_xz(rear); front_ground = ground_xz(axle)
    ground_z = rear_ground[1]-rr
    steering_x = u[0]*cs-u[2]*sn
    steering_z = u[0]*sn+u[2]*cs
    head_ground = ground_xz(ht)
    trail = None if abs(steering_z) < 1e-12 else head_ground[0]+steering_x*(ground_z-head_ground[1])/steering_z-front_ground[0]
    standover = None
    if spec.has_top_tube:
        start_ground, end_ground = ground_xz(top_seat), ground_xz(points['top_head_joint'])
        tube_dx, tube_dz = (end_ground[0]-start_ground[0], end_ground[1]-start_ground[1])
        tube_length = math.hypot(tube_dx,tube_dz)
        standover = (start_ground[1]+end_ground[1])/2-ground_z + tubes['top_tube']['stock']['od']/2*abs(tube_dx)/tube_length
        if 'top_tube' in tubing:
            custom=tubing['top_tube']; midpoint=custom['path']['length_mm']/2
            section=min(custom['sections'],key=lambda p:abs(p['s_mm']-midpoint))
            def vertical(p): return p[0]*sn+p[2]*cs
            standover=vertical(section['origin_mm'])-ground_z+max(
                x*vertical(section['axis_u'])+y*vertical(section['axis_v']) for x,y in section['section']['outer'])
    ground_metrics = {'bb_height_mm': -ground_z, 'standover_mm':standover,
                      'trail_mm':trail, 'effective_head_angle_deg':math.degrees(math.atan2(steering_z,-steering_x)),
                      'front_center_ground_mm':front_ground[0], 'rear_center_ground_mm':-rear_ground[0]}
    seat = rounded_path([points["bb"], bend, st], 80)
    seat_path=[points['bb'],bend,st]
    if 'seat_tube' in spec.tube_overrides:
        custom=resolve_tube(spec.tube_overrides['seat_tube'],points['bb'],st)
        tubing['seat_tube']=custom
        seat_path=custom['path']['points']
        seat={'points':seat_path,'samples':[section['origin_mm'] for section in custom['sections']],'radius':None}
    chainstays = {}
    for side, sign in [('Left', 1), ('Drive', -1)]:
        start = [-15, sign*(spec.bb_width/2-8), 0]
        end = [rear[0], sign*spec.rear_old/2, rear[2]]
        if spec.chainstay_layout == 'tubular':
            # Preliminary packaging station; actual tire/corona/heel clearances need component geometry.
            flare = max((spec.rear_tire_width or 50)/2 + 16, abs(start[1]) + 8)
            corner = [-.27*abs(rear[0]), sign*flare, rear[2]*.23]
            chainstays[side] = rounded_path([start, corner, end], 100)
        else:
            path = [start, [-105, -48, 18], end] if side == 'Drive' else [start, end]
            chainstays[side] = {"points": path, "samples": path, "radius": None}
    # Explicit study envelopes for the CAD adapter; not qualified production parts.
    proxies = {"seatstays": {side: {"start": [st[0]+5, sign*spec.seat_od/2, st[2]-20],
                                    "end": [rear[0], sign*spec.rear_old/2, rear[2]],
                                    "od": 16, "wall": .8}
                              for side, sign in [('Left', 1), ('Drive', -1)]},
               "chainstay": {"od": 19, "wall": .9}, "legacy_yoke": {"diameter": 18},
               "bb_default_wall": 2, "seat_straight_radius_parameter": 80}
    result={"coordinates":"BB origin; X forward, Y left, Z up; millimetres", "points":points,
            "steering_axis":u,"tubes":tubes,"seat_path":seat_path,
            "seat_curve":seat,"chainstay_paths":chainstays,"study_proxies":proxies,
            "wheelbase_frame_coordinates":axle[0]-rear[0],"ground_pitch_deg":math.degrees(theta),"ground_metrics":ground_metrics,
            "warnings":["Any Columbus catalog assignment is illustrative, not Nordest OEM identification.",
                        "Seat bend, stay profiles, shell and tube junction insets are study dimensions. Tire and drivetrain clearance has not been verified.",
                        "Fork/headset/tire setup differs from Nordest nominal geometry; ground pitch is reported separately.",
                        "Fork length is interpreted as crown-to-axle straight distance; verify against a dimensioned drawing before fit decisions.",
                        "Butt transition interpolation is linear; actual mandrel profile is not specified."]}
    custom_seat = tubing.get('seat_tube')
    for key, lower in [('seat_sleeve', False), ('seat_sleeve_lower', True)]:
        if sleeve := getattr(spec, key):
            from .seat_sleeve import resolve
            result[key] = resolve(sleeve, seat, custom_seat, spec.seat_od, rear, rr, lower=lower)
    if spec.seat_sleeve and spec.seat_sleeve_lower:
        straight = len(custom_seat['path']['segments']) == 1 if custom_seat else seat['radius'] is None
        extent = sum(s.length_mm + s.setback_mm for s in (spec.seat_sleeve, spec.seat_sleeve_lower))
        if straight and extent > math.dist(st, points['bb']) + 1e-8:
            raise ValueError('Seat sleeves overlap on the straight seat tube')
    if tubing: result['tubing']=tubing
    if not spec.has_down_tube:
        result['theoretical_datums'] = ['down_head_joint']
    if not spec.has_top_tube:
        points['top_seat_joint'] = top_seat
    if spec.topology and spec.topology.extra_tubes:
        from .frame_topology import resolve_extra_tubes
        result['extra_tubes'] = resolve_extra_tubes(spec.topology, result, spec)
    if spec.rear_triangle is not None:
        result['rear_triangle']=rear_triangle.resolve(spec.rear_triangle,points['bb'],st,rear,spec.rear_old)
        from .rear_clearance import analyze
        result['rear_triangle']['clearance']=analyze(result['rear_triangle'],None,None)
    return result
