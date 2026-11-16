"""Longtail cargo study adapter and deterministic 2D side-view export."""
from __future__ import annotations

from html import escape

from .native_runtime import run


def study_longtail(document: dict, configuration: dict) -> dict:
    """Run the native longtail geometry study; the input is never mutated."""
    return run("project.longtail", {"document": document, "configuration": configuration})


def _point_string(points) -> str:
    return " ".join(f"{float(point[0]):.2f},{float(point[1]):.2f}" for point in points)


def render_svg(result: dict) -> str:
    """Render the side-view polylines of a resolved longtail study.

    The SVG is a study drawing, not a construction or structural document.
    Coordinates are millimetres on the ground plane; Z points up in the model
    and is flipped for SVG.
    """
    drawing = result["drawing"]
    bounds = drawing["bounds_mm"]
    margin = 46.0
    min_x = float(bounds["min_x_mm"]) - margin
    max_x = float(bounds["max_x_mm"]) + margin
    min_z = min(0.0, float(bounds["min_z_mm"])) - margin
    max_z = float(bounds["max_z_mm"]) + margin
    width = max_x - min_x
    height = max_z - min_z

    def project(point) -> tuple[float, float]:
        return float(point[0]) - min_x, max_z - float(point[1])

    colors = {"frame": "#334155", "cargo": "#b45309", "wheel": "#475569"}
    widths = {"frame": 2.2, "cargo": 1.8, "wheel": 1.8}
    body = []
    body.append(
        f'<rect x="0" y="0" width="{width:.2f}" height="{height:.2f}" fill="#ffffff"/>'
    )
    ground_y = max_z
    body.append(
        f'<line x1="0" y1="{ground_y:.2f}" x2="{width:.2f}" y2="{ground_y:.2f}" '
        'stroke="#94a3b8" stroke-width="1"/>'
    )
    for polyline in drawing["polylines"]:
        name = str(polyline["name"])
        role = str(polyline["role"])
        points = [project(point) for point in polyline["points"]]
        if len(points) < 2:
            continue
        fill = "rgba(180,83,9,0.14)" if role == "cargo" else "none"
        attributes = (
            f'fill="{fill}" '
            f'stroke="{colors.get(role, "#334155")}" '
            f'stroke-width="{widths.get(role, 1.5)}" '
            f'stroke-linejoin="round" stroke-linecap="round"'
        )
        if name == "load_envelope":
            attributes += ' stroke-dasharray="7 5"'
        tag = "polygon" if polyline.get("closed") else "polyline"
        body.append(f'<{tag} points="{_point_string(points)}" {attributes}/>')

    front = result["wheels"]["front"]["ground"]
    rear = result["wheels"]["rear"]["ground"]
    wheelbase = float(result["ground"]["wheelbase_mm"])
    deck_top = float(result["deck"]["ground"]["top_at_axle_mm"])
    rear_overhang = float(result["deck"]["ground"]["rear_overhang_mm"])
    dimension_y = ground_y + 24.0
    front_x = float(front["x_mm"]) - min_x
    rear_x = float(rear["x_mm"]) - min_x
    body.append(
        f'<line x1="{rear_x:.2f}" y1="{dimension_y:.2f}" x2="{front_x:.2f}" y2="{dimension_y:.2f}" '
        'stroke="#64748b" stroke-width="0.8" stroke-dasharray="3 3"/>'
    )
    body.append(
        f'<text x="{(rear_x + front_x) / 2:.2f}" y="{dimension_y + 15:.2f}" text-anchor="middle" '
        f'font-family="sans-serif" font-size="11" fill="#334155">interasse {wheelbase:.1f} mm</text>'
    )
    axle_x = rear_x
    body.append(
        f'<line x1="{axle_x + 8:.2f}" y1="{ground_y:.2f}" x2="{axle_x + 8:.2f}" '
        f'y2="{ground_y - deck_top:.2f}" stroke="#64748b" stroke-width="0.8" stroke-dasharray="3 3"/>'
    )
    body.append(
        f'<text x="{axle_x + 12:.2f}" y="{ground_y - deck_top - 6:.2f}" '
        f'font-family="sans-serif" font-size="11" fill="#334155">piano {deck_top:.1f} mm</text>'
    )
    body.append(
        f'<text x="{axle_x + 12:.2f}" y="{ground_y - deck_top + 14:.2f}" '
        f'font-family="sans-serif" font-size="10" fill="#64748b">sbalzo {rear_overhang:.1f} mm</text>'
    )
    title = (
        f'Longtail {result["wheels"]["front"]["bsd_mm"]:.0f}/'
        f'{result["wheels"]["rear"]["bsd_mm"]:.0f}'
    )
    body.append(
        f'<text x="18" y="26" font-family="sans-serif" font-size="15" fill="#0f172a">{title}</text>'
    )
    body.append(
        f'<text x="18" y="42" font-family="sans-serif" font-size="10" fill="#64748b">'
        "studio geometrico: nessuna verifica strutturale</text>"
    )
    body.append(
        f'<text x="{width - 18:.2f}" y="{height - 14:.2f}" text-anchor="end" '
        'font-family="sans-serif" font-size="10" fill="#64748b">'
        f'passo {float(result["ground"]["pitch_deg"]):.3f}° · '
        f'BB {float(result["ground"]["bb_height_mm"]):.1f} mm</text>'
    )
    return (
        f'<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.2f} {height:.2f}" '
        f'width="{width:.2f}mm" height="{height:.2f}mm" role="img" '
        f'aria-label="{escape(title)}">\n'
        '  <g id="longtail-study">\n    '
        + "\n    ".join(body)
        + "\n  </g>\n</svg>\n"
    )
