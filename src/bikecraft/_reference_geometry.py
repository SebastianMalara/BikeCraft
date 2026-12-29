"""Python frame solver retained as the explicit reference implementation."""
import math

from . import rear_triangle
from .catalog import get_tube, trimmed_profile, tube_volume
from .geometry import add, norm, rounded_path, scale, seat_points, seat_stay_joint, sub, top_seat_joint
from .models import FrameSpec
from .tubing import resolve_tube


def _step_through_joints(spec, layout, down, head_bottom, head_axis, seat_frame):
    from .accessories import dot, tube_path
    from .geometry import unit
    from .tubing import _at

    stock = spec.tube_overrides.get('top_tube')
    od = (stock.stations or stock.centreline_stations)[0].height_mm if stock else get_tube(spec.top_tube.code).od
    axis = unit(down)
    normal = [-axis[2], 0, axis[0]]
    spacing = layout.spacing_diameters * od
    head_projection = dot(normal, head_axis)
    along_head = (spacing - dot(normal, head_bottom)) / head_projection + layout.head_offset_mm
    error = 'Step-through joints must lie on the head and seat tubes, above the down tube'
    if not 0 <= along_head <= spec.head_length:
        raise ValueError(error)
    head = add(head_bottom, scale(head_axis, along_head))
    path, _, _ = tube_path(seat_frame, spec, None, 'seat_tube')
    length = path[-1]['s1_mm']
    if dot(normal, _at(path, length)[0]) < spacing:
        raise ValueError(error)
    lower, upper = 0, length
    for _ in range(44):
        middle = (lower + upper) / 2
        if dot(normal, _at(path, middle)[0]) < spacing:
            lower = middle
        else:
            upper = middle
    along_seat = (lower + upper) / 2 + layout.seat_offset_mm
    if not 0 <= along_seat <= length:
        raise ValueError(error)
    seat = _at(path, along_seat)[0]
    if min(dot(normal, seat), dot(normal, head)) <= 0:
        raise ValueError(error)
    return head, seat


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
    nominal_top_seat = top_seat = top_seat_joint(spec)
    stay_seat=seat_stay_joint(spec)
    if not (spec.topology and spec.topology.omit_seat_tube):
        points["seat_stay_joint"] = stay_seat
    tubes={}
    tubing={}
    seat = rounded_path([points["bb"], bend, st], 80)
    seat_path=[points['bb'],bend,st]
    if 'seat_tube' in spec.tube_overrides:
        custom=resolve_tube(spec.tube_overrides['seat_tube'],points['bb'],st)
        tubing['seat_tube']=custom
        seat_path=custom['path']['points']
        seat={'points':seat_path,'samples':[section['origin_mm'] for section in custom['sections']],'radius':None}
    layout = spec.topology.step_through if spec.topology else None
    if layout is not None and spec.has_top_tube:
        seat_frame = {'points': points, 'seat_curve': seat, 'tubing': tubing}
        points['top_head_joint'], top_seat = _step_through_joints(
            spec, layout, points['down_head_joint'], hb, u, seat_frame)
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
                        'length':custom['path']['length_mm'] if spec.tube_overrides[name].on_centreline() else spec.tube_overrides[name].stock_length_mm,'source_id':custom['source']}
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
                      'reach_mm':head_ground[0], 'stack_mm':head_ground[1], 'bb_drop_mm':rear_ground[1],
                      'effective_seat_angle_deg':spec.seat_angle-math.degrees(theta),
                      'wheelbase_mm':front_ground[0]-rear_ground[0],
                      'trail_mm':trail, 'effective_head_angle_deg':math.degrees(math.atan2(steering_z,-steering_x)),
                      'front_center_ground_mm':front_ground[0], 'rear_center_ground_mm':-rear_ground[0]}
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
    proxies = {"seatstays": {side: {"start": [stay_seat[0], sign*spec.seat_od/2, stay_seat[2]],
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
    if spec.source_id.startswith("metal_"):
        result["warnings"][0] = "Tube assignments are nominal study stock."
        result["warnings"][2] = "The nominal fork, headset and tyres set the ground reference for this study."
    from .geometry import seat_fit_datum
    fit_origin, fit_axis = seat_fit_datum(spec)
    result['seat_fit_datum'] = {'origin_mm':fit_origin, 'axis':fit_axis, 'basis':'seat_parameters'}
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
    if not spec.has_top_tube or layout is not None:
        points['top_seat_joint'] = top_seat
    if spec.rear_triangle is not None:
        result['rear_triangle']=rear_triangle.resolve(spec.rear_triangle, points['bb'], st, rear, spec.rear_old,
            seat_joint=stay_seat, seat_shift=sub(stay_seat, nominal_top_seat))
        from .catalog_stay import zone_issues
        for role, stay in result['rear_triangle']['stays'].items():
            joint = ((points['bb'], [0, 1, 0], spec.bb_od / 2) if role.startswith('chain_')
                     else (st, fit_axis, spec.seat_od / 2))
            zone_issues(stay, result['rear_triangle']['dropouts'], *joint)
        from .rear_clearance import analyze
        result['rear_triangle']['clearance']=analyze(result['rear_triangle'],None,None)
    elif spec.seat_stay_drop:
        from .assembly import assumed_wheel, wheel_profiles
        from .rear_clearance import seat_tire
        stays = {}
        for side, proxy in proxies['seatstays'].items():
            config = rear_triangle.Stay(diameter_mm=proxy['od'], wall_mm=proxy['wall'],
                                       start_offset_mm=(0, 0, 0), end_offset_mm=(0, 0, 0))
            stays['seat_' + side.lower()] = rear_triangle.resolve_stay(config, proxy['start'], proxy['end'])
        wheel = assumed_wheel(spec.rear_bsd, spec.rear_tire_height, spec.rear_tire_width or 50, spec.rear_old)
        result['proxy_seat_stays'] = {'stays':stays, 'clearance':seat_tire(stays, {
            'center_mm':rear, 'profiles':wheel_profiles(wheel)})}
    if spec.topology and spec.topology.extra_tubes:
        from .frame_topology import resolve_extra_tubes
        result['extra_tubes'] = resolve_extra_tubes(spec.topology, result, spec)
    def clearance(start, tangent, diameter):
        from .geometry import unit, cross
        sine = norm(cross(fit_axis, unit(tangent)))
        return sum(d*a for d,a in zip(sub(st,start),fit_axis)) - diameter/(2*max(sine,1e-9))
    clearances = []
    if spec.has_top_tube:
        section = tubing.get('top_tube', {}).get('sections', [{}])[0]
        clearances.append(clearance(top_seat, section.get('tangent',sub(points['top_head_joint'],top_seat)),
                                    tubes['top_tube']['stock']['od']))
    for role, side in [('seat_left','Left'),('seat_drive','Drive')]:
        if spec.rear_triangle:
            stay = result['rear_triangle']['stays'][role]
            clearances.append(clearance(stay['start_mm'],stay['sections'][0]['tangent'],stay['diameter_mm']))
        else:
            stay = proxies['seatstays'][side]
            clearances.append(clearance(stay['start'],sub(stay['end'],stay['start']),stay['od']))
    if spec.topology and (spec.front_cargo or spec.longtail):
        for member, solved in zip(spec.topology.extra_tubes, result.get('extra_tubes', [])):
            for end, other in [('start','end'), ('end','start')]:
                if getattr(member, end).tube == 'seat_tube':
                    clearances.append(clearance(solved[end], sub(solved[other],solved[end]), solved['diameter_mm']))
    free = min(clearances)
    result['seat_clamp'] = {'clearance_mm':free, 'minimum_mm':15., 'insufficient':free < 15}
    result['ground_points'] = {key: [ground_xz(p)[0], p[1], ground_xz(p)[1]]
                               for key, p in result['points'].items()}
    return result


def ground_scene(geometry, assembly=None, *, pitch=None):
    """Independent reference projection for the browser comparison fixtures."""
    import json
    pitch = geometry['ground_pitch_deg'] if pitch is None else pitch
    sine, cosine = math.sin(math.radians(pitch)), math.cos(math.radians(pitch))

    def rotate(v):
        x, y, z = v
        return [cosine*x-sine*z, y, sine*x+cosine*z]

    vectors = {'start','end','origin_mm','start_mm','end_mm','center_mm','carrier_origin_mm',
               'rear_axle_mm','surface_mm','start_face_mm','end_face_mm','mouth_center_mm',
               'floor_center_mm','axis_origin_mm','axis','axis_u','axis_v','x_axis','y_axis',
               'z_axis','normal','tangent','deck_center_mm','upper_mm','lower_mm','upper_deck_mm','lower_deck_mm','base_mm','face_mm',
               'eyelet_mm','shell_contact_mm','surface_anchor_mm','witness_mm','witness_center_mm',
               'point_mm','seam_direction','quarter_turn_direction','rotor_center_mm','mount_center_mm',
               'host_center_mm','mount_axis','inward_axis','outward','steering_axis','pedal_axis_point_mm','sole_reference_mm','guide_center_mm','tension_center_mm',
               'cage_center_mm','heel_mm','toe_mm','pedal_contact_mm'}
    def spatial(node):
        if isinstance(node, list):
            for value in node:
                spatial(value)
        if not isinstance(node, dict):
            return
        if node.get('kind') == 'fender_shell':
            node['start_deg'] += pitch
        if 'center_angle_deg' in node:
            node['center_angle_deg'] += pitch
        for key, value in node.items():
            if key in vectors and isinstance(value, (list,tuple)) and len(value)==3 and all(isinstance(x,(int,float)) for x in value):
                node[key] = rotate(value)
            elif key in ('pad_centers_mm','axis_mm','bolt_centers_mm','points','samples','points_mm','seat_path') and isinstance(value,(list,tuple)):
                node[key] = [rotate(p) for p in value]
            elif key=='outline_xz_mm':
                node[key] = [rotate((x,0,z))[::2] for x,z in value]
            elif key=='datums':
                for datum, point in value.items():
                    if isinstance(point,(list,tuple)) and point and isinstance(point[0],(list,tuple)):
                        value[datum] = [rotate(p) for p in point]
                    elif isinstance(point,(list,tuple)) and len(point)==3:
                        value[datum] = rotate(point)
                    elif isinstance(point,dict):
                        spatial(point)
            elif key not in ('ground_points','ground_metrics','stock','configuration','parameters',
                             'section','profiles','profile','clearance','mass_properties'):
                spatial(value)
    # Cross the JSON boundary just as a client does, so reused Python objects
    # in a component and its primitive inventory have independent placements.
    placed = json.loads(json.dumps(geometry))
    spatial(placed)
    placed['points'] = {key: rotate(point) for key, point in geometry['points'].items()}
    placed['coordinates'] = 'BB origin; X horizontal forward, Y left, Z vertical; millimetres'
    if rear := placed.get('rear_triangle'):
        axes = geometry['rear_triangle']['dropouts']
        rear['dropouts'].update(plate_x_axis=rotate(axes.get('plate_x_axis', [1,0,0])),
                               plate_z_axis=rotate(axes.get('plate_z_axis', [0,0,1])))
    if assembly:
        assembly = json.loads(json.dumps(assembly))
        assembly['geometry'] = placed
        for key in ('wheels','front_end','seating','drivetrain','brakes','accessories','cables','fenders','rack','pump','cargo'):
            spatial(assembly.get(key))
        if seat := assembly.get("seating"):
            x, _, z = seat["datums"]["saddle_reference"]
            seat["metrics"].update(saddle_vertical_mm=z, saddle_setback_mm=-x)
    return placed, assembly
