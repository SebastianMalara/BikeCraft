"""Scale-preserving SVG projections from the same geometry used for CAD."""
from html import escape

from .geometry import solve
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


def draw_assembly(document, view="side", *, resolved=None):
    resolved = resolve_assembly(document) if resolved is None else resolved
    return draw_frame(effective_frame(document), view, geometry=resolved["geometry"], wheels=resolved["wheels"],
                      front_end=resolved.get("front_end"))


def draw_frame(spec, view="side", *, geometry=None, wheels=None, front_end=None):
    if view not in {"side", "top"}:
        raise ValueError("View must be side or top")
    geometry = geometry if geometry is not None else solve(spec)
    points = geometry["points"]
    rear, front = points["rear_axle"], points["front_axle"]
    rear_radius = spec.rear_bsd / 2 + spec.rear_tire_height
    front_radius = spec.front_bsd / 2 + spec.front_tire_height
    markup = []
    project = (lambda p: (p[0], -p[2])) if view == "side" else (lambda p: (p[0], -p[1]))

    def polyline(path, color, width, opacity=1):
        coords = " ".join(f"{x:.3f},{y:.3f}" for x, y in map(project, path))
        markup.append(f'<polyline points="{coords}" fill="none" stroke="{color}" stroke-width="{width}" '
                      f'stroke-linecap="round" stroke-linejoin="round" opacity="{opacity}"/>')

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

    if view == "side":
        if wheels:
            for wheel in wheels.values():
                wheel_projection(wheel)
        else:
            for axle, radius, bsd in ((rear, rear_radius, spec.rear_bsd), (front, front_radius, spec.front_bsd)):
                ring(axle, radius, "#bccac1", 3)
                ring(axle, bsd / 2, "#dce5de", 1.5)
                ring(axle, 7, "#657568", 2, "#fff")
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
            polyline([points["fork_crown"], front], "#8b9f92", 12)
        polyline([points["head_bottom"], points["head_top"]], "#24392d", spec.head_od)
        for tube in geometry["tubes"].values():
            polyline([tube["start"], tube["end"]], "#24392d", tube["stock"]["od"])
        polyline(geometry["seat_curve"]["samples"], "#24392d", spec.seat_od)
        polyline([points["seat_top"], rear], "#54735e", 16)
        polyline(geometry["chainstay_paths"]["Drive"]["samples"], "#54735e", 19)
        ring(points["bb"], spec.bb_od/2, "#24392d", 3, "#edf3ef")
        polyline([rear, [55, 0, rear[2]]], "#a5b6a8", 1.5)
        dimension([55, 0, rear[2]], [55, 0, 0], "")
        markup.append(f'<text x="73" y="{-rear[2]/2+8:.3f}" fill="#324539" '
                      f'font-family="system-ui" font-size="26">BB {spec.bb_drop:g} mm</text>')
        ring(points["head_top"], 13, "#253e32", 2, "#d3ff78", 'data-drag="head"')
        ring(rear, 13, "#253e32", 2, "#d3ff78", 'data-drag="rear"')
        x0 = min(rear[0]-rear_radius, -spec.seat_length) - 65
        x1 = max(front[0]+front_radius, points["head_top"][0]) + 65
        z0 = min(rear[2]-rear_radius, front[2]-front_radius) - 55
        z1 = max(rear[2]+rear_radius, front[2]+front_radius, spec.stack, points["seat_top"][2]) + 65
        if front_end:
            for component in front_end["primitives"]:
                radius = component["diameter_mm"] / 2
                for point in (component["start_mm"], component["end_mm"]):
                    x0 = min(x0, point[0] - radius - 25)
                    x1 = max(x1, point[0] + radius + 25)
                    z0 = min(z0, point[2] - radius - 25)
                    z1 = max(z1, point[2] + radius + 25)
        bounds = (x0, -z1, x1-x0, z1-z0)
    else:
        width = spec.rear_tire_width or 50
        tire_front = rear[0] + rear_radius
        x0 = min(rear[0]-48, -100)
        x1 = max(80, tire_front + 25)
        tire_rear = rear[0] - rear_radius
        if wheels:
            wheel_projection(wheels["rear"])
        elif tire_front > x0:
            markup.append(f'<rect x="{tire_rear:.3f}" y="{-width/2:.3f}" width="{2*rear_radius:.3f}" '
                          f'height="{width:.3f}" rx="{width/2:.3f}" fill="#e0e9e0" stroke="#a4b9a9"/>')
        polyline([[0, -spec.bb_width/2, 0], [0, spec.bb_width/2, 0]], "#24392d", spec.bb_od)
        for stay in geometry["chainstay_paths"].values():
            polyline(stay["samples"], "#54735e", 19)
        dimension([rear[0], -spec.rear_old/2, 0], [rear[0], spec.rear_old/2, 0], "")
        markup.append(f'<text x="{rear[0]+10:.3f}" y="{-(spec.rear_old/2+15):.3f}" '
                      f'fill="#324539" font-family="system-ui" font-size="13">OLD {spec.rear_old:g} mm</text>')
        markup.append(f'<text x="0" y="{spec.bb_width/2+25:.3f}" text-anchor="middle" '
                      f'fill="#324539" font-family="system-ui" font-size="13">BB {spec.bb_width:g} mm</text>')
        half = max(spec.rear_old/2, spec.bb_width/2, width/2+16) + 50
        bounds = (x0, -half, x1-x0, 2*half)
    box = " ".join(f"{n:.3f}" for n in bounds)
    title = "Profilo del telaio" if view == "side" else "Carro in pianta"
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" role="img" aria-label="{title}">'
            f'<title>{title} · {escape(spec.name)}</title>'
            '<defs><pattern id="bike-grid" width="25" height="25" patternUnits="userSpaceOnUse">'
            '<path d="M25 0H0V25" fill="none" stroke="#dce6dc" stroke-width="1.5"/>'
            '</pattern></defs>'
            f'<rect x="{bounds[0]}" y="{bounds[1]}" width="{bounds[2]}" height="{bounds[3]}" fill="#f7faf6"/>'
            f'<rect x="{bounds[0]}" y="{bounds[1]}" width="{bounds[2]}" height="{bounds[3]}" fill="url(#bike-grid)"/>'
            + "".join(markup) + '</svg>')
