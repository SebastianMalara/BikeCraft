"""Scale-preserving SVG projections from the same geometry used for CAD."""
from html import escape
import itertools
import math

from .geometry import add, cross, radial_axis, scale, solve, sub, unit
from .assembly import effective_frame, resolve_assembly


def _radial_outline(profile):
    edges = list(zip(profile, profile[1:] + profile[:1]))
    outline = []
    for station in sorted({y for y, _ in profile}):
        # Inner vertices can share an axial station with an outer edge.
        radii = []
        for (y1, r1), (y2, r2) in edges:
            if min(y1, y2) <= station <= max(y1, y2):
                if y1 == y2:
                    radii.append(max(r1, r2))
                else:
                    radii.append(r1 + (r2 - r1) * (station - y1) / (y2 - y1))
        outline.append((station, max(radii)))
    return outline


def _convex_hull(vertices):
    points = sorted({(round(x, 9), round(y, 9)) for x, y in vertices})

    def half(sequence):
        hull = []
        for x, y in sequence:
            while len(hull) >= 2:
                a, b = hull[-2:]
                if (b[0]-a[0])*(y-a[1]) - (b[1]-a[1])*(x-a[0]) > 1e-9:
                    break
                hull.pop()
            hull.append((x, y))
        return hull

    return half(points)[:-1] + half(reversed(points))[:-1]


def _swept_outline(rings):
    bands = [_convex_hull(a+b) for a, b in zip(rings, rings[1:])]
    return " ".join("M " + " L ".join(f"{x:.3f},{y:.3f}" for x, y in band) + " Z" for band in bands)


def _smooth_closed_path(points):
    """Interpolate the projected resolved sections with short cubic segments."""
    if len(points)<3: raise ValueError('Saddle requires at least three sections')
    path=[f'M {points[0][0]:.3f} {points[0][1]:.3f}']; controls=[]
    for index, point in enumerate(points):
        previous=points[index-1]; following=points[(index+1)%len(points)]; after=points[(index+2)%len(points)]
        # Cubic control points stay in the projected interval between these
        # sections; their convex hull cannot exceed either resolved endpoint.
        def bound(value,j): return min(max(value,min(point[j],following[j])),max(point[j],following[j]))
        first=tuple(bound(point[j]+(following[j]-previous[j])/6,j) for j in range(2))
        second=tuple(bound(following[j]-(after[j]-point[j])/6,j) for j in range(2))
        controls.extend((first,second))
        path.append(f'C {first[0]:.3f} {first[1]:.3f} {second[0]:.3f} {second[1]:.3f} {following[0]:.3f} {following[1]:.3f}')
    return ' '.join(path)+' Z',controls


def _plan_chainline(markup, metrics, rear_x, label_base):
    extent = 0
    for mode, suffix, title, labels in (
        ("active", "selected", "Linea catena della marcia attiva", ("Pignone", "Corona")),
        ("mean", "mean", "Linea catena media", ("Media pignoni", "Media corone")),
    ):
        front = metrics[f"front_chainline_{suffix}_mm"]
        rear = metrics[f"rear_chainline_{suffix}_mm"]
        label_y = max(front + 18, rear + 18, label_base)
        delta = front - rear
        offset = "0.0" if abs(delta) < 0.05 else f"{delta:+.1f}"
        extent = max(extent, label_y + 30)
        markup.append(f'<g data-plan-chainline="{mode}" display="none"><title>{title}</title>'
                      f'<line x1="{rear_x:.3f}" y1="0" x2="0" y2="0" stroke="#7c4b2b" stroke-dasharray="6 5"/>'
                      '<g fill="#7c4b2b" font-family="system-ui" font-size="15">')
        for x, distance, label, label_x, anchor in (
            (rear_x, rear, labels[0], rear_x + 14, "start"),
            (0, front, labels[1], -14, "end"),
        ):
            markup.append(f'<line x1="{x:.3f}" y1="0" x2="{x:.3f}" y2="{distance:.3f}" '
                          'stroke="#7c4b2b" stroke-width="1.5"/>'
                          f'<circle cx="{x:.3f}" cy="{distance:.3f}" r="2.5"/>'
                          f'<text x="{label_x:.3f}" y="{label_y:.3f}" text-anchor="{anchor}">'
                          f'{label} {distance:.1f} mm</text>')
        markup.append(f'<text x="{rear_x/2:.3f}" y="{label_y+22:.3f}" text-anchor="middle">'
                      f'Δ {offset} mm</text></g></g>')
    return extent


def _plan_length(mm):
    return f"{mm:.1f}".removesuffix(".0") + " mm"


def draw_assembly(document, view="side", *, resolved=None):
    resolved = resolve_assembly(document) if resolved is None else resolved
    return draw_frame(effective_frame(document), view, geometry=resolved["geometry"], wheels=resolved["wheels"],
                      front_end=resolved.get("front_end"), seating=resolved.get("seating"), drivetrain=resolved.get("drivetrain"),
                      brakes=resolved.get("brakes"), accessories=resolved.get("accessories"), fenders=resolved.get("fenders"), pump=resolved.get("pump"), rack=resolved.get("rack"), cables=resolved.get("cables"), cargo=resolved.get("cargo"))


def draw_frame(spec, view="side", *, geometry=None, wheels=None, front_end=None, seating=None, drivetrain=None, brakes=None, accessories=None, fenders=None, pump=None, rack=None, cables=None, cargo=None):
    geometry = geometry if geometry is not None else solve(spec)
    pitch = None
    if view in ("top", "seat_plan"):
        family = "seat" if view == "seat_plan" else "chain"
        stays = (geometry.get("rear_triangle") or {}).get("stays")
        if stays:
            chords = [sub(stays[role]["end_mm"], stays[role]["start_mm"]) for role in (family+"_left", family+"_drive")]
            chord = add(*chords)
        elif family == "seat":
            proxy = geometry["study_proxies"]["seatstays"]["Left"]
            chord = sub(proxy["end"], proxy["start"])
        else:
            path = geometry["chainstay_paths"]["Left"]["points"]
            chord = sub(path[-1], path[0])
        pitch = math.degrees(math.atan2(chord[2], -chord[0]))
    if pitch is not None or geometry['coordinates'] == 'BB origin; X forward, Y left, Z up; millimetres':
        from ._reference_geometry import ground_scene
        geometry, mounted = ground_scene(geometry, dict(wheels=wheels, front_end=front_end,
            seating=seating, drivetrain=drivetrain, brakes=brakes, accessories=accessories,
            fenders=fenders, pump=pump, rack=rack, cables=cables, cargo=cargo), pitch=pitch)
        wheels, front_end, seating, drivetrain, brakes, accessories, fenders, pump, rack, cables, cargo = (
            mounted[k] for k in ("wheels","front_end","seating","drivetrain","brakes","accessories","fenders","pump","rack","cables","cargo"))
    if view == "cockpit":
        if front_end is None: raise ValueError("Cockpit view requires a mounted front end")
        return draw_cockpit(spec, front_end)
    if view not in {"side", "top", "seat_plan"}:
        raise ValueError("View must be side, top, seat_plan or cockpit")
    points = geometry["points"]
    rear_triangle = geometry.get("rear_triangle")
    rear, front = points["rear_axle"], points["front_axle"]
    rear_radius = spec.rear_bsd / 2 + spec.rear_tire_height
    front_radius = spec.front_bsd / 2 + spec.front_tire_height
    markup = []
    project = (lambda p: (p[0], -p[2])) if view == "side" else (lambda p: (p[0], -p[1]))

    def polyline(path, color, width, opacity=1):
        coords = " ".join(f"{x:.3f},{y:.3f}" for x, y in map(project, path))
        markup.append(f'<polyline points="{coords}" fill="none" stroke="{color}" stroke-width="{width}" '
                      f'stroke-linecap="round" stroke-linejoin="round" opacity="{opacity}"/>')

    def implicit_stay_projection():
        plane = {"top": "chain", "seat_plan": "seat"}.get(view)
        families = ("chain", "seat") if plane == "seat" else ("seat", "chain")
        extents = []
        for family in families:
            context = ' data-projected-stay="true" opacity=".42"' if plane and plane != family else ""
            markup.append(f'<g data-view-part="{family}_stays">')
            for side in ("Left", "Drive"):
                if family == "chain":
                    path = geometry["chainstay_paths"][side]["samples"]
                    color, diameter = "#54735e", 19
                else:
                    stay = geometry["study_proxies"]["seatstays"][side]
                    path = [stay["start"], stay["end"]]
                    color, diameter = "#54735e" if view == "side" else "#496956", stay["od"]
                markup.append(f'<g data-proxy-stay="{family}stay_{side.lower()}"{context}>')
                polyline(path, color, diameter)
                markup.append("</g>")
                extents.extend(map(project, path))
            markup.append("</g>")
        return extents

    def ring(point, radius, color, width, fill="none", attrs=""):
        x, y = project(point)
        markup.append(f'<circle cx="{x:.3f}" cy="{y:.3f}" r="{radius:.3f}" fill="{fill}" '
                      f'stroke="{color}" stroke-width="{width}" {attrs}/>')

    def dimension(a, b, label, text_y=-10):
        polyline([a, b], "#657568", 1.5)
        for point in (a, b):
            ring(point, 3.5, "none", 0, "#657568")
        (x1, y1), (x2, y2) = project(a), project(b)
        markup.append(f'<text x="{(x1+x2)/2:.2f}" y="{(y1+y2)/2+text_y:.2f}" text-anchor="middle" '
                      f'fill="#324539" font-family="system-ui" font-size="26">{escape(label)}</text>')

    def extra_tube_projection():
        bounds = []
        for tube in geometry.get('extra_tubes', []):
            path = [tube['start'], tube['end']]
            radius = tube['diameter_mm'] / 2
            markup.append(f'<g data-extra-tube="{escape(tube["id"])}">')
            polyline(path, "#375d49", tube['diameter_mm'])
            markup.append('</g>')
            for x, y, z in path:
                ordinate = -z if view == 'side' else -y
                bounds.extend([(x-radius, ordinate-radius), (x+radius, ordinate+radius)])
        return bounds

    def tube_projection(role, path, diameter):
        markup.append(f'<g data-tube="{role}">')
        resolved = geometry.get("tubing", {}).get(role)
        points = []
        if resolved:
            rings = []
            for sample in resolved["sections"]:
                origin, axis_u, axis_v = (sample[key] for key in ("origin_mm", "axis_u", "axis_v"))
                rings.append([project([origin[i] + u*axis_u[i] + v*axis_v[i] for i in range(3)])
                              for u, v in sample["section"]["outer"]])
            shape = _swept_outline(rings)
            markup.append(f'<path d="{shape}" fill="#24392d"/>')
            points = list(itertools.chain.from_iterable(rings))
        else:
            polyline(path, "#24392d", diameter)
        markup.append("</g>")
        return points

    def step_through_plan():
        if not (spec.topology and spec.topology.step_through):
            return []
        extents = []
        for role in ('down_tube', 'top_tube'):
            if tube := geometry['tubes'].get(role):
                path = [tube['start'], tube['end']]
                diameter = tube['stock']['od']
                extents.extend(tube_projection(role, path, diameter))
                if role not in geometry.get('tubing', {}):
                    for point in path:
                        x, y = project(point)
                        extents.extend([(x - diameter/2, y - diameter/2), (x + diameter/2, y + diameter/2)])
        return extents

    def rear_dimension(identifier, label, x, drive, left, color):
        markup.append(f'<g data-rear-measure="{identifier}">')
        polyline([[x, drive, 0], [x, left, 0]], color, 1.5)
        for y in (drive, left):
            ring([x, y, 0], 3, "none", 0, color)
        markup.append(f'<text x="{x+8:.3f}" y="{-left-10:.3f}" fill="{color}" '
                      f'font-family="system-ui" font-size="13">{label}</text></g>')

    def rear_projection():
        extents = []
        members = (("seat_left", "stays", "#829789"), ("seat_drive", "stays", "#698571"),
                                    ("chain_left", "stays", "#66836d"), ("chain_drive", "stays", "#496956"),
                                    ("seat_bridge", "bridges", "#496956"), ("chain_bridge", "bridges", "#496956"))
        if view == "seat_plan":
            members = members[2:4] + members[:2] + members[4:]
        for role, bucket, color in members:
            projected = bucket == "stays" and view != "side" and not role.startswith(family)
            context = ' data-projected-stay="true" opacity=".42"' if projected else ''
            stay = rear_triangle.get(bucket, {}).get(role)
            if stay is None:
                continue
            radius = stay["diameter_mm"]/2
            normal_radius = stay.get("normal_diameter_mm", stay["diameter_mm"])/2
            rings = []
            for sample in stay["sections"]:
                origin, u, v = (sample[key] for key in ("origin_mm", "axis_u", "axis_v"))
                ring_points = []
                for index in range(32):
                    angle = math.tau*index/32
                    ring_points.append(project([origin[i] + radius*math.cos(angle)*u[i] +
                                                normal_radius*math.sin(angle)*v[i] for i in range(3)]))
                if bucket == 'bridges':
                    ring_points = [(math.floor(x*1000 + .5)/1000, math.floor(y*1000 + .5)/1000)
                                   for x, y in ring_points]
                rings.append(ring_points)
            shape = _swept_outline(rings)
            markup.append(f'<g data-rear-part="{role}"{context}><path d="{shape}" fill="{color}"/>')
            if hole := stay.get("brake_hole"):
                x1, y1 = project(hole["start_face_mm"])
                x2, y2 = project(hole["end_face_mm"])
                x, y = project(hole["center_mm"])
                markup.append(f'<g data-rear-bridge-hole="true"><title>Foro passante</title><path d="M {x1:.3f} {y1:.3f} L {x2:.3f} {y2:.3f}" stroke="#a75c2d" stroke-dasharray="2 1"/><circle cx="{x:.3f}" cy="{y:.3f}" r="1.3" fill="white" stroke="#a75c2d"/></g>')
                if recess := hole.get("nut_recess"):
                    x1, y1 = project(recess["mouth_center_mm"])
                    x2, y2 = project(recess["floor_center_mm"])
                    markup.append(f'<g data-rear-bridge-nut-recess="true"><title>Sede per il dado</title><path d="M {x1:.3f} {y1:.3f} L {x2:.3f} {y2:.3f}" stroke="#a75c2d"/><circle cx="{x2:.3f}" cy="{y2:.3f}" r="1.1" fill="white" stroke="#a75c2d"/></g>')
            markup.append("</g>")
            extents.extend(itertools.chain.from_iterable(rings))
        d = rear_triangle["dropouts"]
        carrier_x, _, carrier_z = d["carrier_origin_mm"]
        axle_x, _, axle_z = d["rear_axle_mm"]
        length, height, thickness = (d[key] for key in ("plate_length_mm", "plate_height_mm", "plate_thickness_mm"))
        radius, old = d["axle_diameter_mm"]/2, d["old_mm"]
        left, drive = d["left_reference_y_mm"], d["drive_reference_y_mm"]
        along = d.get('plate_x_axis', [1,0,0])
        projected = length if view=='side' else length*abs(along[0])+height*abs(along[2])
        xmin, xmax = carrier_x-projected/2, carrier_x+projected/2
        for role, reference, sign, color in (("dropout_left", left, 1, "#869e90"),
                                             ("dropout_drive", drive, -1, "#506c5e")):
            rotate = f' transform="rotate({-math.degrees(math.atan2(along[2],along[0])):.6f} {carrier_x:.3f} {-carrier_z:.3f})"' if view=='side' else ''
            markup.append(f'<g data-rear-part="{role}"{rotate}>')
            if view == "side":
                y = -carrier_z
                top, bottom = y-height/2, y+height/2
                slot_left, slot_right = carrier_x-d["slider_max_mm"], carrier_x-d["slider_min_mm"]
                markup.append(
                    f'<path d="M {xmin:.3f} {top:.3f} H {xmax:.3f} V {bottom:.3f} H {xmin:.3f} Z '
                    f'M {slot_left:.3f} {y-radius:.3f} H {slot_right:.3f} A {radius:.3f} {radius:.3f} 0 0 1 '
                    f'{slot_right:.3f} {y+radius:.3f} H {slot_left:.3f} A {radius:.3f} {radius:.3f} 0 0 1 '
                    f'{slot_left:.3f} {y-radius:.3f} Z" fill="{color}" fill-rule="evenodd"/>')
                extents.extend(((xmin, top), (xmax, bottom)))
            else:
                y = min(-reference, -(reference+sign*thickness))
                markup.append(f'<rect x="{xmin:.3f}" y="{y:.3f}" width="{projected:.3f}" height="{thickness:.3f}" fill="{color}"/>')
                extents.extend(((xmin, y), (xmax, y+thickness)))
            markup.append("</g>")
        if view in ("top", "seat_plan"):
            old_x, ds_x = min(axle_x, xmin)-22, xmax+24
            rear_dimension("old", f"OLD {_plan_length(old)}", old_x, -old/2, old/2, "#48665a")
            rear_dimension("references", f"DS {_plan_length(d['reference_spacing_mm'])}", ds_x, drive, left, "#825c3c")
            markup.append(f'<line x1="{axle_x:.3f}" y1="{-old/2:.3f}" x2="{axle_x:.3f}" y2="{old/2:.3f}" '
                          f'stroke="#48665a" stroke-dasharray="5 4" data-rear-datum="axle"/>')
            ring([carrier_x, 0, carrier_z], 4, "#825c3c", 1.5, "none", 'data-rear-datum="carrier"')
            extents.extend(((old_x, -old/2-12), (ds_x+85, -left-12), (ds_x, -drive), (old_x, old/2)))
        elif d["mode"] == "slider":
            ring([axle_x, 0, axle_z], 3.5, "none", 0, "#d3ff78", 'data-rear-datum="axle"')
        return extents

    def wheel_projection(wheel):
        x, _, z = wheel["center_mm"]
        markup.append(f'<g data-wheel="{wheel["id"]}"><title>{escape(wheel["parameters"]["tire_label"])}</title>')
        for role, color in (("tire", "#809186"), ("rim", "#9aab9e"), ("hub", "#556960")):
            profile = wheel["profiles"][role]
            outer = max(radius for _, radius in profile)
            inner = min(radius for _, radius in profile)
            markup.append(f'<g data-wheel-part="{role}">')
            if view == "side":
                ring([x, 0, z], outer, color, 3)
                ring([x, 0, z], inner, color, 1.5)
            else:
                edge = _radial_outline(profile)
                outline = [(x + radius, -y) for y, radius in edge] + [
                    (x - radius, -y) for y, radius in reversed(edge)]
                coords = " ".join(f"{px:.3f},{py:.3f}" for px, py in outline)
                markup.append(f'<polygon points="{coords}" fill="{color}" fill-opacity=".18" stroke="{color}"/>')
            markup.append("</g>")
        markup.append("</g>")

    def seating_projection():
        """Draw generic envelope proxies; return conservative projected bounds."""
        if not seating:
            return []
        extents = []
        # Draw structural cylinders before the shell so the shell stays in front.
        for component in sorted(seating["primitives"], key=lambda c: c["kind"] == "saddle_shell"):
            if component["kind"] == "cylinder":
                a, b = project(component["start_mm"]), project(component["end_mm"])
                radius = component["diameter_mm"] / 2
                rail = component['id'].startswith('saddle_rail_')
                group, color = ('saddle', '#8f9a92') if rail else ('post', '#718b7b')
                markup.append(f'<g data-seating="{group}">')
                polyline([component["start_mm"], component["end_mm"]], color, component["diameter_mm"])
                markup.append('</g>')
                extents.extend([(x + dx*radius, y + dy*radius) for x, y in (a, b) for dx in (-1, 1) for dy in (-1, 1)])
            elif component["kind"] == "saddle_shell":
                origin = component['origin_mm']
                xaxis, yaxis, zaxis = (component[key] for key in ('x_axis','y_axis','z_axis'))
                def world(section, y, z):
                    return [origin[i]+section['x_mm']*xaxis[i]+y*yaxis[i]+z*zaxis[i] for i in range(3)]
                points = []
                for section in component['sections']:
                    z = section['top_mm'] if view == 'side' else (section['top_mm']+section['bottom_mm'])/2
                    y = 0 if view == 'side' else section['half_width_mm']
                    points.append(project(world(section,y,z)))
                for section in reversed(component['sections']):
                    z = section['bottom_mm'] if view == 'side' else (section['top_mm']+section['bottom_mm'])/2
                    y = 0 if view == 'side' else -section['half_width_mm']
                    points.append(project(world(section,y,z)))
                path, controls = _smooth_closed_path(points)
                markup.append('<g data-seating="saddle">')
                if view in ('top', 'seat_plan'):
                    # Each section projects to an ellipse in the horizontal plane.
                    # Fill its projection as well as the longitudinal connecting
                    # polygon so tilt and thickness contribute to the silhouette.
                    for section in component['sections']:
                        height=(section['top_mm']+section['bottom_mm'])/2
                        center=project(world(section,0,height))
                        rx=abs(zaxis[0])*(section['top_mm']-section['bottom_mm'])/2
                        ry=abs(yaxis[1])*section['half_width_mm']
                        if rx > 1e-9:
                            markup.append(f'<ellipse cx="{center[0]:.3f}" cy="{center[1]:.3f}" rx="{rx:.3f}" ry="{ry:.3f}" fill="#333b37"/>')
                        extents.extend([(center[0]-rx,center[1]-ry),(center[0]+rx,center[1]+ry)])
                outline=' stroke="#202823" stroke-width="2" stroke-linejoin="round"' if view == 'side' else ''
                markup.append(f'<path data-saddle-shell="true" d="{path}" fill="#333b37"{outline}/></g>')
                extents.extend(points+controls)
            else:
                raise ValueError("Unsupported seating primitive")
        return extents

    def cable_projection():
        if not cables:
            return []
        extent = mechanical_projection(cables, 'cable-guide')
        from .cable_drawing import lines
        lines(markup, cables, project, extent)
        return extent

    def mechanical_projection(assembly_part, family):
        """Project the resolved study solids; keep their bounds available to the view."""
        if not assembly_part:
            return []
        extents = []
        for component in assembly_part['primitives']:
            if family == 'accessory':
                group = component['mount_id']
            elif family == 'cargo':
                group = component['id']
            elif family == 'cable-guide':
                group = component['guide_id']
            elif family in ('pump', 'rack'):
                group = 'frame'
            elif family in ('brake', 'fender'):
                group = component['id'].split('_', 1)[0]
            elif component['id'].startswith(('pedal_', 'cleat_', 'shoe_')):
                group = 'pedals'
            elif component['id'].startswith('front_derailleur_'):
                group = 'front-derailleur'
            elif component['id'].startswith('derailleur_'):
                group = 'rear-derailleur'
            else:
                group = 'cassette' if component['id'].startswith('cog_') else 'crankset'
            part = component['id']
            gear_index = part.split('_', 1)[-1]
            gear_attribute = (
                f' data-drive-index="{gear_index}"'
                if family == 'drivetrain' and component['kind'] == 'annulus'
                and part.startswith(('chainring_', 'cog_')) and gear_index.isdigit()
                else ''
            )
            markup.append(f'<g data-{family}="{group}" data-{family}-part="{escape(part, quote=True)}"{gear_attribute}>')
            if component['kind'] == 'fender_shell':
                center = component['center_mm']
                profile = component['profile_mm']
                start, sweep = component['start_deg'], component['sweep_deg']
                n = math.ceil(sweep / 3)
                angles = [math.radians(start + i * sweep / n) for i in range(n + 1)]

                def station(y, radius, angle):
                    return project([center[0] + radius * math.cos(angle), center[1] + y,
                                    center[2] + radius * math.sin(angle)])

                if view == 'side':
                    low, high = min(r for _, r in profile), max(r for _, r in profile)
                    vertices = [station(0, high, a) for a in angles] + [station(0, low, a) for a in reversed(angles)]
                else:
                    vertices = _convex_hull([station(y, r, a) for a in angles for y, r in profile])
                coords = ' '.join(f'{x:.3f},{y:.3f}' for x, y in vertices)
                markup.append(f'<polygon points="{coords}" fill="#cfab88" fill-opacity=".72" stroke="#7a573c" stroke-width="1.2"/>')
                extents.extend(vertices)
            elif ((family in ('accessory', 'pump', 'rack', 'cable-guide') and component['kind'] in ('annulus', 'cylinder'))
                  or (family == 'drivetrain' and view in ('top', 'seat_plan') and component['id'].startswith('chainring_bolt_'))):
                if component['kind'] == 'annulus':
                    axis, center = component['axis'], component['center_mm']
                    half = scale(axis, component['thickness_mm'] / 2)
                    endpoints, radius = (sub(center, half), add(center, half)), component['outer_radius_mm']
                else:
                    endpoints = component['start_mm'], component['end_mm']
                    axis, radius = unit(sub(endpoints[1], endpoints[0])), component['diameter_mm'] / 2
                u = radial_axis(axis)
                v = cross(axis, u)
                vertices = [project(add(end, add(scale(u, radius * math.cos(i * math.tau / 32)),
                                                  scale(v, radius * math.sin(i * math.tau / 32)))))
                            for end in endpoints for i in range(32)]
                coords = ' '.join(f'{x:.3f},{y:.3f}' for x, y in _convex_hull(vertices))
                markup.append(f'<polygon points="{coords}" fill="#b99a69" fill-opacity=".68" stroke="#77592f" stroke-width="1"/>')
                extents.extend(vertices)
            elif component['kind'] == 'annulus':
                center=component['center_mm']; x,y=project(center)
                outer,inner=component['outer_radius_mm'],component['inner_radius_mm']
                if component['id'] == 'front_derailleur_clamp':
                    axis = component['axis']
                    half = component['thickness_mm'] / 2
                    angles = [math.tau * i / 32 for i in range(32)] if view in ('top', 'seat_plan') else [0, math.pi]
                    vertices = [project([center[0] + offset*axis[0] + outer*axis[2]*math.cos(angle),
                                         center[1] + outer*math.sin(angle),
                                         center[2] + offset*axis[2] - outer*axis[0]*math.cos(angle)])
                                for offset in (-half, half) for angle in angles]
                    coords = ' '.join(f'{px:.3f},{py:.3f}' for px, py in _convex_hull(vertices))
                    markup.append(f'<polygon points="{coords}" fill="#63766a" stroke="#44564b" stroke-width="1"/>')
                    extents.extend(vertices)
                elif view == 'side':
                    ring(center,outer,'#805d46' if family == 'brake' else '#55635c',2)
                    ring(center,inner,'#84968b',1.2)
                    extents.extend([(x-outer,y-outer),(x+outer,y+outer)])
                else:
                    half=component['thickness_mm']/2
                    markup.append(f'<rect x="{x-outer:.3f}" y="{y-half:.3f}" width="{2*outer:.3f}" height="{2*half:.3f}" fill="#697970"/>')
                    extents.extend([(x-outer,y-half),(x+outer,y+half)])
            elif component['kind'] == 'extruded_outline':
                origin = component['origin_mm']
                axes = [component[key] for key in ('x_axis', 'y_axis', 'z_axis')]
                points = [project([origin[i] + u*axes[0][i] + v*axes[1][i] + z*axes[2][i] for i in range(3)])
                          for u, v in component['outline_mm'] for z in (0, component['height_mm'])]
                coords = ' '.join(f'{x:.3f},{y:.3f}' for x, y in _convex_hull(points))
                fill, opacity, stroke = ('#b28055', '.44', '#865938') if family == 'cargo' else ('#657e71', '.72', '#304e40')
                markup.append(f'<polygon points="{coords}" fill="{fill}" fill-opacity="{opacity}" stroke="{stroke}" stroke-width="1.6"/>')
                extents.extend(points)
            elif component['kind'] == 'stepped_bore':
                origin, axis = component['origin_mm'], component['axis']
                u = radial_axis(axis)
                v = cross(axis, u)
                station = 0.
                for length, radius in component['steps_mm']:
                    ends = [add(origin,scale(axis,s)) for s in (station,station+length)]
                    points = [project(add(end,add(scale(u,radius*math.cos(i*math.tau/32)),
                                                   scale(v,radius*math.sin(i*math.tau/32)))))
                              for end in ends for i in range(32)]
                    extents.extend(points)
                    coords = ' '.join(f'{x:.3f},{y:.3f}' for x,y in _convex_hull(points))
                    markup.append(f'<polygon points="{coords}" fill="#b99a69" fill-opacity=".86" stroke="#77592f" stroke-width=".7"/>')
                    station += length
                x1,y1 = project(origin)
                x2,y2 = project(add(origin,scale(axis,component['bore_length_mm'])))
                markup.append(f'<path d="M {x1:.3f} {y1:.3f} L {x2:.3f} {y2:.3f}" fill="none" stroke="#fff0cf" stroke-width=".8" stroke-dasharray="1.5 1"/>')
            elif component['kind'] == 'oriented_box':
                center=component['center_mm']; axes=[component[k] for k in ('x_axis','y_axis','z_axis')]
                half=[v/2 for v in component['dimensions_mm']]
                vertices=[]
                for signs in itertools.product((-1,1),repeat=3):
                    point=[center[i]+sum(signs[j]*half[j]*axes[j][i] for j in range(3)) for i in range(3)]
                    vertices.append(project(point))
                hull = _convex_hull(vertices)
                coords=' '.join(f'{x:.3f},{y:.3f}' for x,y in hull)
                fill, opacity, stroke = ('#b28055', '.44', '#865938') if family == 'cargo' else ('#63766a', '1', '#44564b')
                markup.append(f'<polygon points="{coords}" fill="{fill}" fill-opacity="{opacity}" stroke="{stroke}" stroke-width="1" stroke-linejoin="round"/>')
                extents.extend(vertices)
            elif component['kind'] == 'cylinder':
                a,b=component['start_mm'],component['end_mm']; radius=component['diameter_mm']/2
                if view == 'side' and family == 'drivetrain':
                    ring(a,radius,'#52665a',2,'#90a298')
                    x,y=project(a); extents.extend([(x-radius,y-radius),(x+radius,y+radius)])
                else:
                    polyline([a,b],'#778a7f',component['diameter_mm'])
                    for point in (a,b):
                        x,y=project(point); extents.extend([(x-radius,y-radius),(x+radius,y+radius)])
            else: raise ValueError('Unsupported mechanical primitive')
            markup.append('</g>')
        route = assembly_part.get('rear_derailleur', {}).get('route')
        if family == 'drivetrain' and route and route['points_mm']:
            coords = ' '.join(f'{x:.3f},{y:.3f}' for x, y in map(project, route['points_mm']))
            markup.append(f'<g data-drivetrain="rear-derailleur" data-drivetrain-part="chain_route">'
                          f'<polyline points="{coords}" fill="none" stroke="#71522e" '
                          'stroke-width="3" stroke-dasharray="6 4" stroke-linejoin="round"/></g>')
            extents.extend(map(project, route['points_mm']))
        return extents

    if view == "side":
        if wheels:
            for wheel in wheels.values():
                wheel_projection(wheel)
        else:
            for position, axle, radius, bsd in (("rear", rear, rear_radius, spec.rear_bsd),
                                               ("front", front, front_radius, spec.front_bsd)):
                markup.append(f'<g data-wheel="wheel.{position}">')
                markup.append('<g data-wheel-part="tire">')
                ring(axle, radius, "#bccac1", 3)
                markup.append('</g><g data-wheel-part="rim">')
                ring(axle, bsd / 2, "#dce5de", 1.5)
                markup.append('</g><g data-wheel-part="hub">')
                ring(axle, 7, "#657568", 2, "#fff")
                markup.append("</g></g>")
        if front_end:
            for component in front_end["primitives"]:
                if component["kind"] != "cylinder": raise ValueError("Unsupported front-end primitive")
                component_id = escape(component['id'], quote=True)
                group = component['id'].split('_', 1)[0]
                if group == 'spacers': group = 'headset'
                markup.append(f'<g data-front-end="{component_id}" data-component="{escape(group, quote=True)}">')
                polyline([component["start_mm"], component["end_mm"]], "#718b7b", component["diameter_mm"])
                markup.append('</g>')
        else:
            markup.append('<g data-view-part="fork">')
            polyline([points["fork_crown"], front], "#8b9f92", 12)
            markup.append("</g>")
        markup.append('<g data-view-part="head_tube">')
        start, end = points["head_bottom"], points["head_top"]
        lower, upper = spec.head_diameters
        if lower == upper:
            polyline([start, end], "#24392d", lower)
        else:
            normal = radial_axis(unit(sub(end, start)))
            corners = [add(origin, scale(normal, radius)) for origin, radius in
                       ((start, lower/2), (end, upper/2), (end, -upper/2), (start, -lower/2))]
            coords = " ".join(f"{x:.3f},{y:.3f}" for x, y in map(project, corners))
            markup.append(f'<polygon points="{coords}" fill="#24392d"/>')
        markup.append("</g>")
        tube_extents = []
        for role, tube in geometry["tubes"].items():
            tube_extents.extend(tube_projection(role, [tube["start"], tube["end"]], tube["stock"].get("od")))
        tube_extents.extend(tube_projection("seat_tube", geometry["seat_curve"]["samples"], spec.seat_od))
        for key, label in (("seat_sleeve", "superiore"), ("seat_sleeve_lower", "inferiore")):
            if key not in geometry:
                continue
            sleeve = geometry[key]
            outline = [(x, -z) for x, z in sleeve["outline_xz_mm"]]
            coords = " ".join(f"{x:.3f},{y:.3f}" for x, y in outline)
            markup.append(f'<g data-tube="seat_tube" data-seat-sleeve="{key}"><polygon points="{coords}" fill="#6d8c76"><title>Manicotto {label} del piantone</title></polygon></g>')
            tube_extents.extend(outline)
        tube_extents.extend(extra_tube_projection())
        if rear_triangle:
            tube_extents.extend(rear_projection())
        else:
            tube_extents.extend(implicit_stay_projection())
        markup.append('<g data-view-part="bb_shell">')
        ring(points["bb"], spec.bb_od/2, "#24392d", 3, "#edf3ef")
        markup.append('</g><g data-view-part="dimensions">')
        polyline([rear, [55, 0, rear[2]]], "#a5b6a8", 1.5)
        dimension([55, 0, rear[2]], [55, 0, 0], "")
        drop_label = f'{rear[2]:.1f}'.rstrip('0').rstrip('.')
        markup.append(f'<text x="73" y="{-rear[2]/2+8:.3f}" fill="#324539" '
                      f'font-family="system-ui" font-size="26">BB {drop_label} mm</text>')
        markup.append("</g>")
        ring(points["head_top"], 13, "#253e32", 2, "#d3ff78", 'data-drag="head"')
        ring(rear, 7 if rear_triangle else 13, "#253e32", 2, "#d3ff78", 'data-drag="rear"')
        x0 = min(rear[0]-rear_radius, -spec.seat_length) - 65
        x1 = max(front[0]+front_radius, points["head_top"][0]) + 65
        z0 = min(rear[2]-rear_radius, front[2]-front_radius) - 55
        z1 = max(rear[2]+rear_radius, front[2]+front_radius, points["head_top"][2], points["seat_top"][2]) + 65
        if front_end:
            for component in front_end["primitives"]:
                radius = component["diameter_mm"] / 2
                for point in (component["start_mm"], component["end_mm"]):
                    x0 = min(x0, point[0] - radius - 25)
                    x1 = max(x1, point[0] + radius + 25)
                    z0 = min(z0, point[2] - radius - 25)
                    z1 = max(z1, point[2] + radius + 25)
        for x, y in tube_extents + seating_projection() + mechanical_projection(drivetrain, 'drivetrain') + mechanical_projection(brakes, 'brake') + mechanical_projection(accessories, 'accessory') + mechanical_projection(fenders, 'fender') + mechanical_projection(pump, 'pump') + mechanical_projection(rack, 'rack') + cable_projection() + mechanical_projection(cargo, 'cargo'):
            x0, x1 = min(x0, x-25), max(x1, x+25)
            z0, z1 = min(z0, -y-25), max(z1, -y+25)
        bounds = (x0, -z1, x1-x0, z1-z0)
    elif view == "seat_plan":
        width = spec.rear_tire_width or 50
        if wheels:
            wheel_projection(wheels["rear"])
        else:
            markup.append(f'<g data-wheel="wheel.rear"><rect x="{rear[0]-rear_radius:.3f}" y="{-width/2:.3f}" width="{2*rear_radius:.3f}" height="{width:.3f}" rx="{width/2:.3f}" fill="#e0e9e0" stroke="#a4b9a9"/></g>')
        if rear_triangle:
            extents = rear_projection()
        else:
            extents = implicit_stay_projection()
        if spec.topology and spec.topology.step_through:
            extents.extend(step_through_plan())
            extents.extend(extra_tube_projection())
        if brakes:
            extents.extend(mechanical_projection({"primitives":[p for p in brakes["primitives"] if p["id"].startswith("rear_")]}, "brake"))
        x0, x1, half = rear[0]-50, rear[0]+rear_radius+25, spec.rear_old/2+50
        for x, y in extents:
            x0, x1, half = min(x0,x-25), max(x1,x+25), max(half,abs(y)+25)
        bounds = tuple(round(mm, 3) for mm in (x0, -half, x1-x0, 2*half))
    else:
        width = spec.rear_tire_width or 50
        tire_front = rear[0] + rear_radius
        x0 = min(rear[0]-48, -100)
        x1 = max(80, tire_front + 25)
        tire_rear = rear[0] - rear_radius
        if wheels:
            wheel_projection(wheels["rear"])
        elif tire_front > x0:
            markup.append('<g data-wheel="wheel.rear">')
            markup.append(f'<rect x="{tire_rear:.3f}" y="{-width/2:.3f}" width="{2*rear_radius:.3f}" '
                          f'height="{width:.3f}" rx="{width/2:.3f}" fill="#e0e9e0" stroke="#a4b9a9"/>')
            markup.append("</g>")
        markup.append('<g data-view-part="bb_shell">')
        markup.append(f'<rect x="{-spec.bb_od/2:.3f}" y="{-spec.bb_width/2:.3f}" width="{spec.bb_od:.3f}" height="{spec.bb_width:.3f}" fill="#24392d"/>')
        markup.append("</g>")
        if drivetrain:
            envelopes = {e["id"]: e for e in drivetrain.get("sprocket_outer_envelopes", [])}
            for gear in drivetrain["primitives"]:
                if gear["kind"] != "annulus" or not gear["id"].startswith("chainring_"):
                    continue
                outer = envelopes.get(gear["id"]+"_outer")
                radius = outer["radius_mm"] if outer else gear["outer_radius_mm"]
                x, y, _ = gear["center_mm"]
                width_mm = gear["thickness_mm"]
                basis = "outer" if outer else "pitch"
                markup.append(f'<rect data-chainring-envelope="{basis}" x="{x-radius:.3f}" y="{-y-width_mm/2:.3f}" width="{2*radius:.3f}" height="{width_mm:.3f}" fill="#ac7141" fill-opacity=".45" stroke="#88562f" stroke-width=".7"/>')
        rear_extents = []
        if rear_triangle:
            rear_extents = rear_projection()
        else:
            rear_extents = implicit_stay_projection()
            markup.append('<g data-view-part="dimensions">')
            dimension([rear[0], -spec.rear_old/2, 0], [rear[0], spec.rear_old/2, 0], "")
            markup.append(f'<text x="{rear[0]+10:.3f}" y="{-(spec.rear_old/2+15):.3f}" '
                          f'fill="#324539" font-family="system-ui" font-size="13">OLD {_plan_length(spec.rear_old)}</text>')
            markup.append("</g>")
        markup.append('<g data-view-part="dimensions">')
        markup.append(f'<text x="0" y="{spec.bb_width/2+25:.3f}" text-anchor="middle" '
                      f'fill="#324539" font-family="system-ui" font-size="13">BB {_plan_length(spec.bb_width)}</text>')
        markup.append("</g>")
        half = max(spec.rear_old/2, spec.bb_width/2, width/2+16) + 50
        for x, y in rear_extents + step_through_plan() + extra_tube_projection() + seating_projection() + mechanical_projection(drivetrain, 'drivetrain') + mechanical_projection(brakes, 'brake') + mechanical_projection(accessories, 'accessory') + mechanical_projection(fenders, 'fender') + mechanical_projection(pump, 'pump') + mechanical_projection(rack, 'rack') + cable_projection() + mechanical_projection(cargo, 'cargo'):
            x0, x1, half = min(x0, x-25), max(x1, x+25), max(half, abs(y)+25)
        if drivetrain and (metrics := drivetrain.get("metrics")):
            label_base = max(spec.rear_old / 2 + 24, spec.bb_width / 2 + 44)
            half = max(half, _plan_chainline(markup, metrics, rear[0], label_base))
        bounds = (x0, -half, x1-x0, 2*half)
    if cables and view != "seat_plan":
        from .cable_drawing import schedule
        bounds = schedule(markup, cables, bounds)
    box = " ".join(f"{n:.3f}" for n in bounds)
    title = "Profilo del telaio" if view == "side" else "Piano foderi verticali" if view == "seat_plan" else "Piano foderi orizzontali"
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" role="img" aria-label="{title}">'
            f'<title>{title} · {escape(spec.name)}</title>'
            '<defs><pattern id="bike-grid" width="25" height="25" patternUnits="userSpaceOnUse">'
            '<path d="M25 0H0V25" fill="none" stroke="#dce6dc" stroke-width="1.5"/>'
            '</pattern></defs>'
            f'<rect x="{bounds[0]:.3f}" y="{bounds[1]:.3f}" width="{bounds[2]:.3f}" height="{bounds[3]:.3f}" fill="#f7faf6"/>'
            f'<rect x="{bounds[0]:.3f}" y="{bounds[1]:.3f}" width="{bounds[2]:.3f}" height="{bounds[3]:.3f}" fill="url(#bike-grid)"/>'
            + "".join(markup) + '</svg>')


def draw_cockpit(spec, front_end):
    """Plan view in frame XY: X forward to the right, Y left upwards."""
    primitives = [p for p in front_end['primitives']
                  if p['id'].startswith(('stem_', 'handlebar_', 'headset_')) or p['id'] == 'spacers']
    if not primitives:
        raise ValueError('Cockpit view requires stem and handlebar geometry')
    for p in primitives:
        if p['kind'] != 'cylinder': raise ValueError('Unsupported front-end primitive')
    def xy(point): return point[0], -point[1]
    xs, ys = [], []
    for p in primitives:
        radius = p['diameter_mm']/2
        for point in (p['start_mm'], p['end_mm']):
            x, y = xy(point)
            xs.extend((x-radius, x+radius)); ys.extend((y-radius, y+radius))
    datums = front_end['datums']
    left = datums.get('handlebar_left_shoulder', datums['handlebar_left'])
    right = datums.get('handlebar_right_shoulder', datums['handlebar_right'])
    stem, bar = datums['stem_center'], datums['handlebar_center']
    width = abs(left[1]-right[1])
    reach = bar[0]-stem[0]
    # Reserve room for the dimension lines and text in model-space millimetres.
    dim_x = max(xs) + 35
    dim_y = max(ys) + 40
    x0, x1 = min(min(xs)-40, (stem[0]+bar[0])/2-110), max(dim_x+200, (stem[0]+bar[0])/2+110)
    y0, y1 = min(ys)-40, dim_y+45
    bounds = (x0, y0, x1-x0, y1-y0)
    markup = []
    for p in primitives:
        component_id = escape(p['id'], quote=True)
        group = p['id'].split('_', 1)[0]
        if group == 'spacers': group = 'headset'
        label = {'headset': 'Serie sterzo', 'stem': 'Attacco', 'handlebar': 'Manubrio'}[group]
        points = ' '.join(f'{x:.3f},{y:.3f}' for x, y in map(xy, (p['start_mm'], p['end_mm'])))
        markup.append(f'<g data-front-end="{component_id}" data-component="{escape(group, quote=True)}">'
                      f'<polyline points="{points}" fill="none" stroke="#718b7b" '
                      f'stroke-width="{p["diameter_mm"]}" stroke-linecap="round"/>'
                      f'<title>{label}</title></g>')
    # Lines indicate projected width between left/right endpoints (or drop-bar shoulders) and
    # horizontal stem-center to bar-center reach (not stem centerline length).
    ly, ry = -left[1], -right[1]
    markup.append(f'<g data-view-part="dimensions"><g fill="none" stroke="#657568" stroke-width="1.5">'
                  f'<path d="M {dim_x:.3f} {ly:.3f} V {ry:.3f} M {dim_x-5:.3f} {ly:.3f} h 10 '
                  f'M {dim_x-5:.3f} {ry:.3f} h 10 M {stem[0]:.3f} {dim_y:.3f} H {bar[0]:.3f} '
                  f'M {stem[0]:.3f} {dim_y-5:.3f} v 10 M {bar[0]:.3f} {dim_y-5:.3f} v 10"/></g>')
    markup.append(f'<g fill="#324539" font-family="system-ui" font-size="15">'
                  f'<text x="{dim_x+8:.3f}" y="{(ly+ry)/2:.3f}">Larghezza {width:.1f} mm</text>'
                  f'<text x="{(stem[0]+bar[0])/2:.3f}" y="{dim_y+20:.3f}" text-anchor="middle">'
                  f'Avanc. attacco {reach:.1f} mm</text></g></g>')
    box = ' '.join(f'{n:.3f}' for n in bounds)
    title = 'Cockpit in pianta'
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" role="img" aria-label="{title}">'
            f'<title>{title} · {escape(spec.name)}</title>'
            f'<rect x="{x0:.3f}" y="{y0:.3f}" width="{x1-x0:.3f}" height="{y1-y0:.3f}" fill="#f7faf6"/>'
            + ''.join(markup) + '</svg>')
