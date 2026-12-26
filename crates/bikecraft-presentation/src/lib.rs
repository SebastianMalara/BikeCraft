//! SVG presentation of the shared, in-memory geometry engine.
mod annotations;
mod appearance;
pub mod builder_readings;
mod cable_drawing;
pub use cable_drawing::boss_cuts_wall;
pub mod comparison;
pub mod component_edit;
pub mod component_export;
pub mod construction;
mod copes;
pub mod direct_edit;
mod drawing_labels;
pub mod drawing_parts;
mod editable_parts;
pub mod export_variant;
#[cfg(not(target_family = "wasm"))]
mod joint_fillets;
pub use bikecraft_core::json;
pub mod morph;
pub mod rider_animation;
pub mod sheet;
pub mod side_dimensions;
mod special;
pub mod standard_dimensions;
pub mod stay_plane;
pub mod steering_animation;
mod svg_tree;
pub mod tube_bend;
mod tube_details;
pub mod tube_editor;
pub mod tube_shades;
use bikecraft_core::{
    appearance::{Appearance, ResolvedMark},
    assembly, documents, geometry,
    models::{frame_spec, FrameSpec},
    CoreError, CoreResult, Resources,
};
use copes::Copes;
use i_overlay::i_float::int::point::IntPoint;
use serde_json::{json, Value};
use sheet::{Drawing, Language, Style};
use std::fmt::Write;

fn n(v: &Value) -> f64 {
    v.as_f64().expect("validated geometry number")
}
fn p(v: &Value) -> [f64; 3] {
    [n(&v[0]), n(&v[1]), n(&v[2])]
}
fn sum(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}
fn scaled(a: [f64; 3], factor: f64) -> [f64; 3] {
    a.map(|x| x * factor)
}
fn normalized(a: [f64; 3]) -> [f64; 3] {
    scaled(a, 1. / a[0].hypot(a[1]).hypot(a[2]))
}
fn cross_product(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn esc(s: &str) -> String {
    s.replace(
        |c: char| {
            (c < '\u{20}' && !matches!(c, '\t' | '\n' | '\r'))
                || matches!(c, '\u{fffe}' | '\u{ffff}')
        },
        "",
    )
    .replace('&', "&amp;")
    .replace('<', "&lt;")
    .replace('>', "&gt;")
    .replace('"', "&quot;")
    .replace('\'', "&#x27;")
}
fn num(v: f64) -> String {
    if v == 0. {
        "0".into()
    } else {
        format!("{v}")
    }
}
fn pyfloat(v: f64) -> String {
    let s = format!("{v}");
    if !s.contains('.') && !s.contains('e') {
        format!("{s}.0")
    } else {
        s
    }
}
fn project(pt: [f64; 3], side: bool) -> (f64, f64) {
    let y = if side { -pt[2] } else { -pt[1] };
    (pt[0], if y == 0. { 0. } else { y })
}
fn poly(m: &mut String, pts: &[[f64; 3]], side: bool, color: &str, width: f64) {
    let coords = pts
        .iter()
        .map(|pt| {
            let (x, y) = project(*pt, side);
            format!("{x:.3},{y:.3}")
        })
        .collect::<Vec<_>>()
        .join(" ");
    write!(m,"<polyline points=\"{coords}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"1\"/>",num(width)).unwrap();
}
// The arguments mirror the SVG circle attributes used by both projections.
#[allow(clippy::too_many_arguments)]
fn ring(
    m: &mut String,
    pt: [f64; 3],
    side: bool,
    radius: f64,
    color: &str,
    width: f64,
    fill: &str,
    attrs: &str,
) {
    let (x, y) = project(pt, side);
    write!(m,"<circle cx=\"{x:.3}\" cy=\"{y:.3}\" r=\"{radius:.3}\" fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"{}\" {attrs}/>",num(width)).unwrap();
}
fn dimension(m: &mut String, a: [f64; 3], b: [f64; 3], side: bool) {
    poly(m, &[a, b], side, "#657568", 1.5);
    for pt in [a, b] {
        ring(m, pt, side, 3.5, "none", 0., "#657568", "");
    }
    let (x1, y1) = project(a, side);
    let (x2, y2) = project(b, side);
    write!(m,"<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" fill=\"#324539\" font-family=\"system-ui\" font-size=\"26\"></text>",(x1+x2)/2.,(y1+y2)/2.-10.).unwrap();
}
fn samples(v: &Value) -> Vec<[f64; 3]> {
    v.as_array().unwrap().iter().map(p).collect()
}
fn convex_hull(mut points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    // Rigid transforms can split coincident coordinates by a few ulps.
    // Use the same sub-nanometre grid before sorting silhouette vertices.
    for (x, y) in &mut points {
        *x = (*x * 1e9).round() / 1e9 + 0.;
        *y = (*y * 1e9).round() / 1e9 + 0.;
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    points.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    fn half<'a>(points: impl Iterator<Item = &'a (f64, f64)>) -> Vec<(f64, f64)> {
        let mut hull: Vec<(f64, f64)> = Vec::new();
        for &point in points {
            while hull.len() >= 2 {
                let (a, b) = (hull[hull.len() - 2], hull[hull.len() - 1]);
                if (b.0 - a.0) * (point.1 - a.1) - (b.1 - a.1) * (point.0 - a.0) > 1e-9 {
                    break;
                }
                hull.pop();
            }
            hull.push(point);
        }
        hull
    }
    let mut lower = half(points.iter());
    let mut upper = half(points.iter().rev());
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Mark each crimp or dimple (#167) at its deepest point, with a short leader
/// along the pressing direction and its declaration as the title.
fn deformation_marks(markup: &mut String, role: &str, stay: &Value, side: bool, style: Style) {
    let Some(items) = stay["section_profile"]["deformations"].as_array() else {
        return;
    };
    let planes = stay["sections"].as_array().unwrap();
    for item in items {
        let centre = n(&item["centre_s_mm"]);
        let Some(plane) = planes
            .iter()
            .filter(|plane| plane["section"]["kind"] == "outline")
            .min_by(|a, b| {
                (n(&a["s_mm"]) - centre)
                    .abs()
                    .total_cmp(&(n(&b["s_mm"]) - centre).abs())
            })
        else {
            continue;
        };
        let section = &plane["section"];
        let d = [n(&section["direction"][0]), n(&section["direction"][1])];
        let face = section["outer"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| [n(&q[0]), n(&q[1])])
            .filter(|q| q[0] * d[0] + q[1] * d[1] > 0.)
            .min_by(|a, b| {
                (a[1] * d[0] - a[0] * d[1])
                    .abs()
                    .total_cmp(&(b[1] * d[0] - b[0] * d[1]).abs())
            })
            .unwrap_or([0., 0.]);
        let origin = p(&plane["origin_mm"]);
        let u = p(&plane["axis_u"]);
        let v = p(&plane["axis_v"]);
        let at = |scale: f64| {
            project(
                [0, 1, 2].map(|i| origin[i] + face[0] * scale * u[i] + face[1] * scale * v[i]),
                side,
            )
        };
        let along = (face[0] * face[0] + face[1] * face[1]).sqrt().max(1e-9);
        let (x1, y1) = at(1.);
        let (x2, y2) = at((along + 6.) / along);
        let depth = fmt_mm(n(&item["depth_mm"]));
        let length = fmt_mm(n(&item["length_mm"]));
        let labels = if item["shape"] == "flat" {
            [
                format!("Schiacciatura: profondità {depth} mm, lunghezza {length} mm"),
                format!("Crimp: {depth} mm deep, {length} mm long"),
                format!("Quetschung: {depth} mm tief, {length} mm lang"),
                format!("Aplastado: {depth} mm de profundidad, {length} mm de longitud"),
                format!("Écrasement : {depth} mm de profondeur, {length} mm de longueur"),
                format!("Esmagamento: {depth} mm de profundidade, {length} mm de comprimento"),
            ]
        } else {
            [
                format!("Incavo: profondità {depth} mm, lunghezza {length} mm"),
                format!("Dimple: {depth} mm deep, {length} mm long"),
                format!("Delle: {depth} mm tief, {length} mm lang"),
                format!("Hendidura: {depth} mm de profundidad, {length} mm de longitud"),
                format!("Creux : {depth} mm de profondeur, {length} mm de longueur"),
                format!("Reentrância: {depth} mm de profundidade, {length} mm de comprimento"),
            ]
        };
        let (label, copy) = drawing_copy(style, labels.each_ref().map(String::as_str), "text");
        let index = item["index"].as_u64().unwrap_or(0);
        write!(markup, r##"<g data-stay-deformation="{role}-{index}"><title{copy}>{label}</title><path d="M {x1:.3} {y1:.3} L {x2:.3} {y2:.3}" stroke="#a75c2d"/><circle cx="{x1:.3}" cy="{y1:.3}" r="1.2" fill="white" stroke="#a75c2d"/></g>"##).unwrap();
    }
}

fn fmt_mm(value: f64) -> String {
    let rounded = (value * 100.).round() / 100.;
    format!("{rounded}")
}

const TUBE_OUTLINE: &str = r##"data-tube-outline="" fill="none" stroke="#365149" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round""##;

fn svg_microns(mm: f64) -> f64 {
    // Snap solver noise before making the half-micron rounding decision.
    ((mm * 1e6).round() / 1e3).round()
}

fn swept_outline(rings: &[Vec<(f64, f64)>], technical: bool) -> String {
    let bands = rings
        .windows(2)
        .map(|pair| convex_hull(pair[0].iter().chain(&pair[1]).copied().collect()));
    if technical {
        return union_outline(bands, false, &[]);
    }
    let mut path = String::new();
    for band in bands {
        append_contour(&mut path, band);
    }
    path
}

fn outline_points(points: impl IntoIterator<Item = (f64, f64)>) -> Vec<IntPoint> {
    points
        .into_iter()
        .map(|(x, y)| IntPoint::new(svg_microns(x) as i32, svg_microns(y) as i32))
        .collect()
}

fn union_outline(
    bands: impl Iterator<Item = Vec<(f64, f64)>>,
    exterior_only: bool,
    masks: &[Vec<IntPoint>],
) -> String {
    use i_overlay::core::{
        fill_rule::FillRule,
        overlay::{Overlay, ShapeType},
        overlay_rule::OverlayRule,
    };

    // Merge consecutive sampled bands into the actual projected silhouette.
    // Work at SVG precision so overlapping sections leave no internal seams.
    let mut overlay = Overlay::new(bands.size_hint().0 * 8);
    for band in bands {
        let contour = outline_points(band);
        overlay.add_contour(&contour, ShapeType::Subject);
    }
    let mut path = String::new();
    for contour in overlay
        .overlay(OverlayRule::Subject, FillRule::NonZero)
        .into_iter()
        .flat_map(|shape| {
            let count = if exterior_only { 1 } else { shape.len() };
            shape.into_iter().take(count)
        })
    {
        append_visible(&mut path, contour, masks);
    }
    path
}

fn append_visible(path: &mut String, contour: Vec<IntPoint>, masks: &[Vec<IntPoint>]) {
    use i_overlay::{
        core::fill_rule::FillRule,
        string::{clip::ClipRule, overlay::StringOverlay},
    };
    let mm = |pt: IntPoint| (f64::from(pt.x) / 1000., f64::from(pt.y) / 1000.);
    if masks.is_empty() {
        append_contour(path, contour.into_iter().map(mm));
        return;
    }
    // Clip the stroke, not the filled shape: closing a clipped path would
    // put the straight chord back across the rim.
    let mut overlay = StringOverlay::with_shape(masks);
    overlay.add_string_contour(&contour);
    for part in overlay.clip_string_lines(
        FillRule::NonZero,
        ClipRule {
            invert: true,
            boundary_included: true,
        },
    ) {
        append_path(path, part.into_iter().map(mm));
    }
}

fn append_contour(path: &mut String, points: impl IntoIterator<Item = (f64, f64)>) {
    let mut points = points.into_iter().peekable();
    if points.peek().is_some() {
        append_path(path, points);
        path.push_str(" Z");
    }
}

fn append_path(path: &mut String, points: impl IntoIterator<Item = (f64, f64)>) {
    let mut points = points.into_iter();
    if let Some((x, y)) = points.next() {
        if !path.is_empty() {
            path.push(' ');
        }
        write!(path, "M {x:.3},{y:.3}").unwrap();
        for (x, y) in points {
            write!(path, " L {x:.3},{y:.3}").unwrap();
        }
    }
}

fn tube_path(markup: &mut String, rings: &[Vec<(f64, f64)>], color: &str, style: Style) {
    let path = swept_outline(rings, style.technical);
    if style.technical {
        write!(markup, r#"<path d="{path}" {TUBE_OUTLINE}/>"#).unwrap();
    } else {
        write!(markup, r#"<path d="{path}" fill="{color}"/>"#).unwrap();
    }
}

fn round_tube(
    markup: &mut String,
    points: &[[f64; 3]],
    side: bool,
    color: &str,
    diameter: f64,
    style: Style,
) {
    if style.technical {
        // Use the same round caps and joins as the schematic projection.
        let radius = diameter / 2.;
        let circle: Vec<_> = (0..32)
            .map(|i| (f64::from(i) * std::f64::consts::TAU / 32.).sin_cos())
            .collect();
        let rings: Vec<_> = points
            .iter()
            .map(|&point| {
                let (x, y) = project(point, side);
                circle
                    .iter()
                    .map(|(sin, cos)| (x + radius * cos, y + radius * sin))
                    .collect()
            })
            .collect();
        tube_path(markup, &rings, color, style);
    } else {
        poly(markup, points, side, color, diameter);
    }
}

fn centerline(
    m: &mut String,
    points: impl IntoIterator<Item = [f64; 3]>,
    side: bool,
    style: Style,
) {
    if !style.centerlines() {
        return;
    }
    let mut coords = String::new();
    let svg_mm = |mm: f64| svg_microns(mm) / 1e3 + 0.;
    for point in points {
        let (x, y) = project(point, side);
        write!(coords, "{:.3},{:.3} ", svg_mm(x), svg_mm(y)).unwrap();
    }
    centerline_svg(m, coords.trim_end(), style);
}

fn centerline_svg(m: &mut String, coords: &str, style: Style) {
    let stroke = if style.technical {
        r##"stroke="#637d8e" stroke-width="1.6""##
    } else {
        r##"stroke="#f8fff9" stroke-width="2.6" stroke-opacity=".87""##
    };
    write!(m, r#"<polyline data-tube-centerline="" aria-hidden="true" pointer-events="none" points="{coords}" fill="none" {stroke} stroke-dasharray="11 4 2 4"/>"#).unwrap();
}

fn member_path(
    markup: &mut String,
    rings: &[Vec<(f64, f64)>],
    sections: &[Value],
    color: &str,
    style: Style,
    (role, copes): (&str, Option<&Copes>),
) {
    if let Some(path) =
        copes.and_then(|copes| copes.outline(role, sections.iter().map(|s| n(&s["s_mm"])), rings))
    {
        write!(markup, r#"<path d="{path}" {TUBE_OUTLINE}/>"#).unwrap();
    } else {
        tube_path(markup, rings, color, style);
    }
}

fn tube_projection(
    markup: &mut String,
    role: &str,
    resolved: &Value,
    legacy_outline: (&[[f64; 3]], f64),
    color: &str,
    (style, copes): (Style, Option<&Copes>),
    side: bool,
) -> Vec<(f64, f64)> {
    let (legacy_path, diameter) = legacy_outline;
    let painted = if color == "#24392d" {
        ""
    } else {
        " data-painted=\"true\""
    };
    write!(markup, "<g data-tube=\"{role}\"{painted}>").unwrap();
    let Some(sections) = resolved["sections"].as_array() else {
        let outline = copes.and_then(|copes| copes.round_outline(role, legacy_path, diameter / 2.));
        if let Some(path) = outline {
            write!(markup, r#"<path d="{path}" {TUBE_OUTLINE}/>"#).unwrap();
        } else {
            round_tube(markup, legacy_path, side, color, diameter, style);
        }
        centerline(markup, legacy_path.iter().copied(), side, style);
        markup.push_str("</g>");
        return if side {
            Vec::new()
        } else {
            legacy_path
                .iter()
                .flat_map(|point| {
                    let (x, y) = project(*point, false);
                    let r = diameter / 2.;
                    [(x - r, y - r), (x + r, y + r)]
                })
                .collect()
        };
    };
    let rings: Vec<Vec<(f64, f64)>> = sections
        .iter()
        .map(|station| {
            let origin = p(&station["origin_mm"]);
            let u = p(&station["axis_u"]);
            let v = p(&station["axis_v"]);
            station["section"]["outer"]
                .as_array()
                .unwrap()
                .iter()
                .map(|q| {
                    project(
                        [0, 1, 2].map(|i| origin[i] + n(&q[0]) * u[i] + n(&q[1]) * v[i]),
                        side,
                    )
                })
                .collect()
        })
        .collect();
    member_path(markup, &rings, sections, color, style, (role, copes));
    centerline(
        markup,
        sections.iter().map(|s| p(&s["origin_mm"])),
        side,
        style,
    );
    markup.push_str("</g>");
    rings.into_iter().flatten().collect()
}

fn step_through_plan(
    markup: &mut String,
    spec: &FrameSpec,
    geometry: &Value,
    look: &Appearance,
    style: Style,
) -> Vec<(f64, f64)> {
    if spec
        .topology
        .as_ref()
        .is_none_or(|t| t.step_through.is_none())
    {
        return Vec::new();
    }
    ["down_tube", "top_tube"]
        .into_iter()
        .filter_map(|role| geometry["tubes"].get(role).map(|tube| (role, tube)))
        .flat_map(|(role, tube)| {
            tube_projection(
                markup,
                role,
                &geometry["tubing"][role],
                (
                    &[p(&tube["start"]), p(&tube["end"])],
                    n(&tube["stock"]["od"]),
                ),
                look.color(role, "#24392d"),
                (style, None),
                false,
            )
        })
        .collect()
}

fn extra_tube_projection(
    markup: &mut String,
    geometry: &Value,
    side: bool,
    look: &Appearance,
    style: Style,
    copes: Option<&Copes>,
) -> Vec<(f64, f64)> {
    let mut bounds = Vec::new();
    for tube in geometry["extra_tubes"].as_array().into_iter().flatten() {
        let points = [p(&tube["start"]), p(&tube["end"])];
        let diameter = n(&tube["diameter_mm"]);
        let radius = diameter / 2.;
        write!(
            markup,
            r#"<g data-extra-tube="{}">"#,
            esc(tube["id"].as_str().unwrap())
        )
        .unwrap();
        let color = look.color("extra_tubes", "#375d49");
        let outline = copes.and_then(|copes| {
            let role = format!("extra_tube_{}", tube["id"].as_str().unwrap());
            copes.round_outline(&role, &points, radius)
        });
        if let Some(path) = outline {
            write!(markup, r#"<path d="{path}" {TUBE_OUTLINE}/>"#).unwrap();
        } else {
            round_tube(markup, &points, side, color, diameter, style);
        }
        centerline(markup, points, side, style);
        markup.push_str("</g>");
        for point in points {
            let (x, y) = project(point, side);
            bounds.extend([(x - radius, y - radius), (x + radius, y + radius)]);
        }
    }
    bounds
}

fn draw_length(style: Style, mm: f64) -> String {
    if style.scale.is_none() {
        let rounded = format!("{mm:.1}");
        let value = rounded.strip_suffix(".0").unwrap_or(&rounded);
        let value = if matches!(
            style.language,
            Language::De | Language::Es | Language::Fr | Language::Pt
        ) {
            value.replace('.', ",")
        } else {
            value.to_owned()
        };
        format!("{value} mm")
    } else {
        style.length(mm, 1)
    }
}

fn implicit_stay_projection(
    markup: &mut String,
    g: &Value,
    view: &str,
    look: &Appearance,
    style: Style,
) -> Vec<(f64, f64)> {
    let side = view == "side";
    let plane = stay_plane::family(view);
    let families = if plane == Some("seat") {
        ["chain", "seat"]
    } else {
        ["seat", "chain"]
    };
    let mut ends = Vec::new();
    for family in families {
        let projected = plane.is_some_and(|active| active != family);
        if projected && style.selected_stay.is_some() {
            continue;
        }
        let context = if projected {
            r#" data-projected-stay="true" opacity=".42""#
        } else {
            ""
        };
        write!(markup, r#"<g data-view-part="{family}_stays">"#).unwrap();
        for (key, suffix) in [("Left", "left"), ("Drive", "drive")] {
            let (points, diameter, color) = if family == "chain" {
                let stay = &g["chainstay_paths"][key];
                (samples(&stay["samples"]), 19., "#54735e")
            } else {
                let stay = &g["study_proxies"]["seatstays"][key];
                (
                    vec![p(&stay["start"]), p(&stay["end"])],
                    n(&stay["od"]),
                    if side { "#54735e" } else { "#496956" },
                )
            };
            write!(
                markup,
                r#"<g data-proxy-stay="{family}stay_{suffix}"{context}>"#
            )
            .unwrap();
            let selected = style.selected_stay == Some(suffix);
            round_tube(
                markup,
                &points,
                side,
                if selected {
                    "#20756c"
                } else {
                    look.color(&format!("{family}_stays"), color)
                },
                if selected { diameter + 5. } else { diameter },
                style,
            );
            centerline(markup, points.iter().copied(), side, style);
            markup.push_str("</g>");
            ends.extend(points.into_iter().map(|pt| project(pt, side)));
        }
        markup.push_str("</g>");
    }
    ends
}

fn plan_rear_dimension(
    markup: &mut String,
    id: &str,
    label: &str,
    x: f64,
    [drive, left]: [f64; 2],
    (color, font): (&str, f64),
    technical: bool,
) -> [(f64, f64); 2] {
    write!(markup, "<g data-rear-measure=\"{id}\">").unwrap();
    poly(markup, &[[x, drive, 0.], [x, left, 0.]], false, color, 1.5);
    for y in [drive, left] {
        ring(markup, [x, y, 0.], false, 3., "none", 0., color, "");
    }
    let top = (-left).min(-drive);
    let bottom = (-left).max(-drive);
    let (label_x, label_y, anchor) = match (technical, id) {
        (true, "old") => (x - 8., top - 8., "end"),
        (true, _) => (x + 8., bottom + font + 8., "start"),
        _ => (x + 8., -left - 10., "start"),
    };
    let attrs = if technical {
        format!(" text-anchor=\"{anchor}\"")
    } else {
        String::new()
    };
    write!(markup,"<text x=\"{label_x:.3}\" y=\"{label_y:.3}\"{attrs} fill=\"{color}\" font-family=\"system-ui\" font-size=\"{font}\">{label}</text></g>").unwrap();
    let width = font * label.chars().count() as f64 * 0.62;
    let (lo, hi) = if anchor == "end" {
        (label_x - width, label_x)
    } else {
        (label_x, label_x + width)
    };
    [(lo, label_y - font), (hi, label_y + font * 0.25)]
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlanChainline {
    Active,
    Mean,
}

// Studio keeps both variants on the affected SVG nodes for in-place language changes.
fn drawing_copy(
    style: Style,
    [italian, english, german, spanish, french, portuguese]: [&str; 6],
    attribute: &str,
) -> (String, String) {
    let label = esc(style
        .language
        .choose(italian, english, german, spanish, french, portuguese));
    let switch = if style.switchable_labels {
        format!(
            r#" data-drawing-{attribute}-it="{}" data-drawing-{attribute}-en="{}" data-drawing-{attribute}-de="{}" data-drawing-{attribute}-es="{}" data-drawing-{attribute}-fr="{}" data-drawing-{attribute}-pt="{}""#,
            esc(italian),
            esc(english),
            esc(german),
            esc(spanish),
            esc(french),
            esc(portuguese)
        )
    } else {
        String::new()
    };
    (label, switch)
}

fn drawing_title(style: Style, labels: [&str; 6], name: &str) -> (String, String, String) {
    let (aria, attributes) = drawing_copy(style, labels, "aria");
    let italian = format!("{} · {name}", labels[0]);
    let english = format!("{} · {name}", labels[1]);
    let german = format!("{} · {name}", labels[2]);
    let spanish = format!("{} · {name}", labels[3]);
    let french = format!("{} · {name}", labels[4]);
    let portuguese = format!("{} · {name}", labels[5]);
    let (title, copy) = drawing_copy(
        style,
        [&italian, &english, &german, &spanish, &french, &portuguese],
        "text",
    );
    (aria, attributes, format!("<title{copy}>{title}</title>"))
}

fn plan_chainline(
    markup: &mut String,
    drive: &Value,
    rear_x: f64,
    label_base: f64,
    style: Style,
) -> f64 {
    let metrics = &drive["metrics"];
    let mut extent: f64 = 0.;
    for (kind, mode, suffix, title, labels) in [
        (
            PlanChainline::Active,
            "active",
            "selected",
            [
                "Linea catena della marcia attiva",
                "Selected gear chainline",
                "Kettenlinie des gewählten Gangs",
                "Línea de cadena de la marcha seleccionada",
                "Ligne de chaîne du rapport sélectionné",
                "Linha de corrente da mudança selecionada",
            ],
            [
                [
                    "Pignone", "Sprocket", "Ritzel", "Piñón", "Pignon", "Carreto",
                ],
                [
                    "Corona",
                    "Chainring",
                    "Kettenblatt",
                    "Plato",
                    "Plateau",
                    "Prato",
                ],
            ],
        ),
        (
            PlanChainline::Mean,
            "mean",
            "mean",
            [
                "Linea catena media",
                "Mean chainline",
                "Mittlere Kettenlinie",
                "Línea de cadena media",
                "Ligne de chaîne moyenne",
                "Linha média de corrente",
            ],
            [
                [
                    "Media pignoni",
                    "Mean sprockets",
                    "Mittlere Ritzel",
                    "Media de piñones",
                    "Moyenne des pignons",
                    "Média dos carretos",
                ],
                [
                    "Media corone",
                    "Mean chainrings",
                    "Mittlere Kettenblätter",
                    "Media de platos",
                    "Moyenne des plateaux",
                    "Média dos pratos",
                ],
            ],
        ),
    ] {
        if style.chainline.is_some_and(|selected| selected != kind) {
            continue;
        }
        let visibility = if style.chainline.is_some() {
            ""
        } else {
            r#" display="none""#
        };
        let front = n(&metrics[format!("front_chainline_{suffix}_mm")]);
        let rear = n(&metrics[format!("rear_chainline_{suffix}_mm")]);
        let label_y = (front.max(rear) + 18.).max(label_base);
        let middle = rear_x / 2.;
        let delta = front - rear;
        let offset = if delta.abs() < 0.05 {
            "0.0".to_owned()
        } else {
            format!("{delta:+.1}")
        };
        extent = extent.max(label_y + 30.);
        let (title, title_copy) = drawing_copy(style, title, "text");
        write!(markup, r##"<g data-plan-chainline="{mode}"{visibility}><title{title_copy}>{title}</title><line x1="{rear_x:.3}" y1="0" x2="0" y2="0" stroke="#7c4b2b" stroke-dasharray="6 5"/><g fill="#7c4b2b" font-family="system-ui" font-size="15">"##).unwrap();
        for (x, distance, label, label_x, anchor) in [
            (rear_x, rear, labels[0], rear_x + 14., "start"),
            (0., front, labels[1], -14., "end"),
        ] {
            let italian = format!("{} {distance:.1} mm", label[0]);
            let english = format!("{} {distance:.1} mm", label[1]);
            let german = format!(
                "{} {} mm",
                label[2],
                format!("{distance:.1}").replace('.', ",")
            );
            let spanish = format!(
                "{} {} mm",
                label[3],
                format!("{distance:.1}").replace('.', ",")
            );
            let french = format!(
                "{} {} mm",
                label[4],
                format!("{distance:.1}").replace('.', ",")
            );
            let portuguese = format!(
                "{} {} mm",
                label[5],
                format!("{distance:.1}").replace('.', ",")
            );
            let (label, copy) = drawing_copy(
                style,
                [&italian, &english, &german, &spanish, &french, &portuguese],
                "text",
            );
            write!(markup, r##"<line x1="{x:.3}" y1="0" x2="{x:.3}" y2="{distance:.3}" stroke="#7c4b2b" stroke-width="1.5"/><circle cx="{x:.3}" cy="{distance:.3}" r="2.5"/><text x="{label_x:.3}" y="{label_y:.3}" text-anchor="{anchor}"{copy}>{label}</text>"##).unwrap();
        }
        write!(
            markup,
            r#"<text x="{middle:.3}" y="{:.3}" text-anchor="middle">Δ {offset} mm</text></g></g>"#,
            label_y + 22.
        )
        .unwrap();
    }
    extent
}

fn rear_projection(
    markup: &mut String,
    rear: &Value,
    view: &str,
    style: Style,
    look: &Appearance,
    copes: Option<&Copes>,
) -> Vec<(f64, f64)> {
    let side = view == "side";
    let mut extents = Vec::new();
    let mut members = [
        ("seat_left", "stays", "#829789"),
        ("seat_drive", "stays", "#698571"),
        ("chain_left", "stays", "#66836d"),
        ("chain_drive", "stays", "#496956"),
        ("seat_bridge", "bridges", "#496956"),
        ("chain_bridge", "bridges", "#496956"),
    ];
    if view == "seat_plan" {
        members[..4].rotate_left(2);
    }
    for (role, bucket, color) in members {
        let projected = stay_plane::family(view).is_some_and(|family| !role.starts_with(family));
        if style.selected_stay.is_some() && projected {
            continue;
        }
        let context = if projected && bucket == "stays" {
            r#" data-projected-stay="true" opacity=".42""#
        } else {
            ""
        };
        let stay = &rear[bucket][role];
        if stay.is_null() {
            continue;
        }
        let target = if role.starts_with("seat_") {
            "seat_stays"
        } else {
            "chain_stays"
        };
        let color = look.color(target, color);
        let sections = stay["sections"].as_array().unwrap();
        let rings: Vec<Vec<(f64, f64)>> = sections
            .iter()
            .map(|station| {
                // Each plane carries its own oriented section (#166).
                let (radius, normal_radius) =
                    bikecraft_core::stay_section::semi_axes(stay, station);
                let origin = p(&station["origin_mm"]);
                let u = p(&station["axis_u"]);
                let v = p(&station["axis_v"]);
                // A pressed plane (#167) draws its actual outer outline.
                let pressed: Vec<(f64, f64)> = station["section"]["outer"]
                    .as_array()
                    .map(|points| points.iter().map(|q| (n(&q[0]), n(&q[1]))).collect())
                    .unwrap_or_default();
                let count = if pressed.is_empty() {
                    32
                } else {
                    pressed.len()
                };
                (0..count)
                    .map(|index| {
                        let (a, b) = pressed.get(index).copied().unwrap_or_else(|| {
                            let angle = std::f64::consts::TAU * index as f64 / 32.;
                            (radius * angle.cos(), normal_radius * angle.sin())
                        });
                        let (x, y) =
                            project([0, 1, 2].map(|i| origin[i] + a * u[i] + b * v[i]), side);
                        if style.technical && !side && bucket == "stays" {
                            // Form both neighboring hulls from the same quantized section.
                            // Rounding after the hulls are built can separate their common edge.
                            (svg_microns(x) / 1e3, svg_microns(y) / 1e3)
                        } else if bucket == "bridges" {
                            // Sort coincident projected bridge coordinates at SVG precision.
                            let snap = |mm: f64| (mm * 1000. + 0.5).floor() / 1000.;
                            (snap(x), snap(y))
                        } else {
                            (x, y)
                        }
                    })
                    .collect()
            })
            .collect();
        let accent = if style.selected_stay.is_some_and(|s| role.ends_with(s)) {
            r##" stroke="#20756c" stroke-width="5" stroke-linejoin="round""##
        } else {
            ""
        };
        write!(markup, "<g data-rear-part=\"{role}\"{context}{accent}>").unwrap();
        member_path(markup, &rings, sections, color, style, (role, copes));
        deformation_marks(markup, role, stay, side, style);
        centerline(
            markup,
            sections.iter().map(|s| p(&s["origin_mm"])),
            side,
            style,
        );
        if let Some(hole) = stay.get("brake_hole") {
            let (x1, y1) = project(p(&hole["start_face_mm"]), side);
            let (x2, y2) = project(p(&hole["end_face_mm"]), side);
            let (x, y) = project(p(&hole["center_mm"]), side);
            let (hole_label, copy) = drawing_copy(
                style,
                [
                    "Foro passante",
                    "Through-hole",
                    "Durchgangsbohrung",
                    "Agujero pasante",
                    "Trou traversant",
                    "Furo passante",
                ],
                "text",
            );
            write!(markup, r##"<g data-rear-bridge-hole="true"><title{copy}>{hole_label}</title><path d="M {x1:.3} {y1:.3} L {x2:.3} {y2:.3}" stroke="#a75c2d" stroke-dasharray="2 1"/><circle cx="{x:.3}" cy="{y:.3}" r="1.3" fill="white" stroke="#a75c2d"/></g>"##).unwrap();
            if let Some(recess) = hole.get("nut_recess") {
                let (x1, y1) = project(p(&recess["mouth_center_mm"]), side);
                let (x2, y2) = project(p(&recess["floor_center_mm"]), side);
                let (nut_label, copy) = drawing_copy(
                    style,
                    [
                        "Sede per il dado",
                        "Nut recess",
                        "Muttersitz",
                        "Asiento de la tuerca",
                        "Logement d’écrou",
                        "Alojamento da porca",
                    ],
                    "text",
                );
                write!(markup, r##"<g data-rear-bridge-nut-recess="true"><title{copy}>{nut_label}</title><path d="M {x1:.3} {y1:.3} L {x2:.3} {y2:.3}" stroke="#a75c2d"/><circle cx="{x2:.3}" cy="{y2:.3}" r="1.1" fill="white" stroke="#a75c2d"/></g>"##).unwrap();
            }
        }
        markup.push_str("</g>");
        extents.extend(rings.into_iter().flatten());
    }
    let d = &rear["dropouts"];
    let [carrier_x, _, carrier_z] = p(&d["carrier_origin_mm"]);
    let [axle_x, _, axle_z] = p(&d["rear_axle_mm"]);
    let length = n(&d["plate_length_mm"]);
    let height = n(&d["plate_height_mm"]);
    let thickness = n(&d["plate_thickness_mm"]);
    let radius = n(&d["axle_diameter_mm"]) / 2.;
    let left = n(&d["left_reference_y_mm"]);
    let drive = n(&d["drive_reference_y_mm"]);
    let along = p(&d["plate_x_axis"]);
    let projected_length = if side {
        length
    } else {
        length * along[0].abs() + height * along[2].abs()
    };
    let xmin = carrier_x - projected_length / 2.;
    let xmax = carrier_x + projected_length / 2.;
    let old = n(&d["old_mm"]);
    for (role, reference, sign, color) in [
        ("dropout_left", left, 1., "#869e90"),
        ("dropout_drive", drive, -1., "#506c5e"),
    ] {
        let rotation = if side {
            format!(
                " transform=\"rotate({:.6} {:.3} {:.3})\"",
                -along[2].atan2(along[0]).to_degrees(),
                carrier_x,
                -carrier_z
            )
        } else {
            String::new()
        };
        write!(markup, "<g data-rear-part=\"{role}\"{rotation}>").unwrap();
        if d["binding"]["interfaces"]["motion"] == "horizontal" {
            let (key, copy) = drawing_copy(
                style,
                [
                    "D corsa asse · K ruota · G–I, L–M ipotesi",
                    "D axle travel · K wheel · G–I, L–M assumed",
                    "D Achsweg · K Rad · G–I, L–M angenommen",
                    "D recorrido eje · K rueda · G–I, L–M supuestos",
                    "D course axe · K roue · G–I, L–M supposés",
                    "D curso do eixo · K roda · G–I, L–M estimados",
                ],
                "text",
            );
            let axle =
                if d["binding"]["unofficial_values"]["dimensions_mm.axle_diameter"].is_object() {
                    "secondary"
                } else {
                    "maker"
                };
            write!(markup, r#"<title{copy}>{key}</title><desc data-slider-seat="{axle}">D {} · J {} ({axle})</desc>"#, draw_length(style, n(&d["slider_max_mm"])-n(&d["slider_min_mm"])),draw_length(style,2.*radius)).unwrap();
        }
        let surface = if style.technical {
            TUBE_OUTLINE.to_owned()
        } else {
            format!(r#"fill="{color}""#)
        };
        if side {
            let y = -carrier_z;
            let top = y - height / 2.;
            let bottom = y + height / 2.;
            let slot_left = carrier_x - n(&d["slider_max_mm"]);
            let slot_right = carrier_x - n(&d["slider_min_mm"]);
            // Fitting holes of the shared plate profile (#239), at plate offsets.
            let side_name = if role == "dropout_left" {
                "left"
            } else {
                "drive"
            };
            let mut fittings = String::new();
            for hole in bikecraft_core::dropout_plate::profiles(d)
                .map(|[l, r]| if side_name == "left" { l } else { r })
                .map(|p| p.holes)
                .unwrap_or_default()
                .iter()
                .skip(1)
            {
                let (cx, cy, r) = (carrier_x + hole.x_mm, y - hole.z_mm, hole.diameter_mm / 2.);
                write!(fittings, " M {:.3} {cy:.3} A {r:.3} {r:.3} 0 1 0 {:.3} {cy:.3} A {r:.3} {r:.3} 0 1 0 {:.3} {cy:.3} Z", cx + r, cx - r, cx + r).unwrap();
            }
            write!(markup,"<path d=\"M {xmin:.3} {top:.3} H {xmax:.3} V {bottom:.3} H {xmin:.3} Z M {slot_left:.3} {:.3} H {slot_right:.3} A {radius:.3} {radius:.3} 0 0 1 {slot_right:.3} {:.3} H {slot_left:.3} A {radius:.3} {radius:.3} 0 0 1 {slot_left:.3} {:.3} Z{fittings}\" {surface} fill-rule=\"evenodd\"/>",
                y-radius,y+radius,y-radius).unwrap();
            extents.extend([(xmin, top), (xmax, bottom)]);
        } else {
            let y = (-reference).min(-(reference + sign * thickness));
            write!(markup,"<rect x=\"{xmin:.3}\" y=\"{y:.3}\" width=\"{projected_length:.3}\" height=\"{thickness:.3}\" {surface}/>").unwrap();
            extents.extend([(xmin, y), (xmax, y + thickness)]);
        }
        markup.push_str("</g>");
    }
    // The small inspector supplies its own readable dimensions.
    if style.selected_stay.is_some() {
        return extents;
    }
    extents.extend(kickstand_projection(
        markup,
        &rear["kickstand_plate"],
        side,
        style,
    ));
    if !side {
        let old_x = axle_x.min(xmin) - 22.;
        let ds_x = xmax + 24.;
        let old_label = plan_rear_dimension(
            markup,
            "old",
            &format!("OLD {}", draw_length(style, old)),
            old_x,
            [-old / 2., old / 2.],
            ("#48665a", style.font(13.)),
            style.technical,
        );
        let spacing_label = plan_rear_dimension(
            markup,
            "references",
            &format!("DS {}", draw_length(style, n(&d["reference_spacing_mm"]))),
            ds_x,
            [drive, left],
            ("#825c3c", style.font(13.)),
            style.technical,
        );
        write!(markup,"<line x1=\"{axle_x:.3}\" y1=\"{:.3}\" x2=\"{axle_x:.3}\" y2=\"{:.3}\" stroke=\"#48665a\" stroke-dasharray=\"5 4\" data-rear-datum=\"axle\"/>", -old / 2., old / 2.).unwrap();
        ring(
            markup,
            [carrier_x, 0., carrier_z],
            false,
            4.,
            "#825c3c",
            1.5,
            "none",
            "data-rear-datum=\"carrier\"",
        );
        extents.extend([
            (old_x, -old / 2. - 12.),
            (ds_x + 85., -left - 12.),
            (ds_x, -drive),
            (old_x, old / 2.),
        ]);
        if style.technical {
            extents.extend(old_label.into_iter().chain(spacing_label));
        } else if style.scale.is_some() {
            let font = style.font(13.);
            for (x, y, value) in [
                (old_x, -old / 2., old),
                (ds_x, -left, n(&d["reference_spacing_mm"])),
            ] {
                extents.push((
                    x + 8. + font * (draw_length(style, value).chars().count() + 4) as f64,
                    y - 10. - font,
                ));
            }
        }
    } else if d["mode"] == "slider" && style.interactive() {
        ring(
            markup,
            [axle_x, 0., axle_z],
            true,
            3.5,
            "none",
            0.,
            "#d3ff78",
            "data-rear-datum=\"axle\"",
        );
    }
    extents
}

/// The kickstand plate (#246): its projected outline with both bolt holes cut
/// out, plus each hole's axis through the plate, dashed.
fn kickstand_projection(
    markup: &mut String,
    plate: &Value,
    side: bool,
    style: Style,
) -> Vec<(f64, f64)> {
    let Some(corners) = bikecraft_core::kickstand_plate::corners(plate) else {
        return Vec::new();
    };
    let hull = convex_hull(corners.iter().map(|c| project(*c, side)).collect());
    let mut path = String::new();
    append_contour(&mut path, hull.iter().copied());
    let (x, y, normal) = (
        p(&plate["x_axis"]),
        p(&plate["y_axis"]),
        p(&plate["normal"]),
    );
    let half = n(&plate["thickness_mm"]) / 2.;
    let mut axes = String::new();
    for hole in plate["holes"].as_array().into_iter().flatten() {
        let (center, r) = (p(&hole["center_mm"]), n(&hole["diameter_mm"]) / 2.);
        if !side {
            // The hole seen from above: its circle on the upper face.
            let top = sum(center, scaled(normal, half));
            append_contour(
                &mut path,
                (0..24).map(|i| {
                    let (sin, cos) = (std::f64::consts::TAU * f64::from(i) / 24.).sin_cos();
                    project(sum(top, sum(scaled(x, r * cos), scaled(y, r * sin))), side)
                }),
            );
        }
        let (x1, y1) = project(sum(center, scaled(normal, half + 1.5)), side);
        let (x2, y2) = project(sum(center, scaled(normal, -half - 1.5)), side);
        write!(axes, r##"<path d="M {x1:.3} {y1:.3} L {x2:.3} {y2:.3}" stroke="#a75c2d" stroke-dasharray="2 1" data-kickstand-hole="true"/>"##).unwrap();
    }
    let surface = if style.technical {
        TUBE_OUTLINE.to_owned()
    } else {
        r##"fill="#506c5e""##.to_owned()
    };
    let (label, copy) = drawing_copy(
        style,
        [
            "Piastra cavalletto",
            "Kickstand plate",
            "Ständerplatte",
            "Placa de caballete",
            "Plaque de béquille",
            "Placa do descanso",
        ],
        "text",
    );
    write!(markup, r#"<g data-rear-part="kickstand_plate"><title{copy}>{label}</title><path d="{path}" {surface} fill-rule="evenodd"/>{axes}</g>"#).unwrap();
    hull
}

fn wheel(m: &mut String, w: &Value, side: bool) {
    let [x, _, z] = p(&w["center_mm"]);
    write!(
        m,
        "<g data-wheel=\"{}\"><title>{}</title>",
        esc(w["id"].as_str().unwrap()),
        esc(w["parameters"]["tire_label"].as_str().unwrap())
    )
    .unwrap();
    for (role, color) in [("tire", "#809186"), ("rim", "#9aab9e"), ("hub", "#556960")] {
        let profile: Vec<(f64, f64)> = w["profiles"][role]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| (n(&v[0]), n(&v[1])))
            .collect();
        let outer = profile
            .iter()
            .map(|x| x.1)
            .fold(f64::NEG_INFINITY, f64::max);
        let inner = profile.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
        write!(m, "<g data-wheel-part=\"{role}\">").unwrap();
        if side {
            ring(m, [x, 0., z], true, outer, color, 3., "none", "");
            ring(m, [x, 0., z], true, inner, color, 1.5, "none", "");
        } else {
            let mut stations: Vec<f64> = profile.iter().map(|x| x.0).collect();
            stations.sort_by(f64::total_cmp);
            stations.dedup();
            let edge: Vec<(f64, f64)> = stations
                .into_iter()
                .map(|station| {
                    let mut max = f64::NEG_INFINITY;
                    for i in 0..profile.len() {
                        let (y1, r1) = profile[i];
                        let (y2, r2) = profile[(i + 1) % profile.len()];
                        if station >= y1.min(y2) && station <= y1.max(y2) {
                            let r = if y1 == y2 {
                                r1.max(r2)
                            } else {
                                r1 + (r2 - r1) * (station - y1) / (y2 - y1)
                            };
                            max = max.max(r);
                        }
                    }
                    (station, max)
                })
                .collect();
            let coords = edge
                .iter()
                .map(|(y, r)| format!("{:.3},{:.3}", x + r, -y))
                .chain(
                    edge.iter()
                        .rev()
                        .map(|(y, r)| format!("{:.3},{:.3}", x - r, -y)),
                )
                .collect::<Vec<_>>()
                .join(" ");
            write!(m,"<polygon points=\"{coords}\" fill=\"{color}\" fill-opacity=\".18\" stroke=\"{color}\"/>").unwrap();
        }
        m.push_str("</g>");
    }
    m.push_str("</g>");
}
// Orthographic projections of the same generic seating envelopes used by CAD.
fn smooth_closed_path(points: &[(f64, f64)]) -> (String, Vec<(f64, f64)>) {
    let len = points.len();
    let mut path = format!("M {:.3} {:.3}", points[0].0, points[0].1);
    let mut controls = Vec::new();
    for i in 0..len {
        let prev = points[(i + len - 1) % len];
        let p = points[i];
        let next = points[(i + 1) % len];
        let after = points[(i + 2) % len];
        // A cubic stays in its control hull; bound it by the resolved section endpoints.
        let bx = |v: f64| v.clamp(p.0.min(next.0), p.0.max(next.0));
        let by = |v: f64| v.clamp(p.1.min(next.1), p.1.max(next.1));
        let first = (
            bx(p.0 + (next.0 - prev.0) / 6.),
            by(p.1 + (next.1 - prev.1) / 6.),
        );
        let second = (
            bx(next.0 - (after.0 - p.0) / 6.),
            by(next.1 - (after.1 - p.1) / 6.),
        );
        controls.extend([first, second]);
        write!(
            path,
            " C {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
            first.0, first.1, second.0, second.1, next.0, next.1
        )
        .unwrap();
    }
    path.push_str(" Z");
    (path, controls)
}
fn seating_projection(
    m: &mut String,
    seating: Option<&Value>,
    side: bool,
) -> CoreResult<Vec<(f64, f64)>> {
    let Some(seating) = seating else {
        return Ok(vec![]);
    };
    let mut extent = Vec::new();
    let mut primitives: Vec<&Value> = seating["primitives"]
        .as_array()
        .ok_or_else(|| CoreError::validation("Invalid seating primitives"))?
        .iter()
        .collect();
    primitives.sort_by_key(|c| c["kind"] == "saddle_shell");
    for c in primitives {
        match c["kind"].as_str() {
            Some("cylinder") => {
                let start = p(&c["start_mm"]);
                let end = p(&c["end_mm"]);
                let radius = n(&c["diameter_mm"]) / 2.;
                let rail = c["id"].as_str().unwrap_or("").starts_with("saddle_rail_");
                let (group, color) = if rail {
                    ("saddle", "#8f9a92")
                } else {
                    ("post", "#718b7b")
                };
                write!(m, "<g data-seating=\"{group}\">").unwrap();
                poly(m, &[start, end], side, color, radius * 2.);
                m.push_str("</g>");
                for point in [start, end] {
                    let y = if side { -point[2] } else { -point[1] };
                    for dx in [-1., 1.] {
                        for dy in [-1., 1.] {
                            extent.push((point[0] + dx * radius, y + dy * radius));
                        }
                    }
                }
            }
            Some("saddle_shell") => {
                let origin = p(&c["origin_mm"]);
                let x = p(&c["x_axis"]);
                let y = p(&c["y_axis"]);
                let z = p(&c["z_axis"]);
                let sections = c["sections"]
                    .as_array()
                    .ok_or_else(|| CoreError::validation("Invalid saddle sections"))?;
                let mut coords = Vec::new();
                for (section, reverse) in sections
                    .iter()
                    .map(|v| (v, false))
                    .chain(sections.iter().rev().map(|v| (v, true)))
                {
                    let height = if side {
                        if reverse {
                            n(&section["bottom_mm"])
                        } else {
                            n(&section["top_mm"])
                        }
                    } else {
                        (n(&section["top_mm"]) + n(&section["bottom_mm"])) / 2.
                    };
                    let lateral = if side {
                        0.
                    } else if reverse {
                        -n(&section["half_width_mm"])
                    } else {
                        n(&section["half_width_mm"])
                    };
                    let pos = [0, 1, 2].map(|i| {
                        origin[i] + n(&section["x_mm"]) * x[i] + lateral * y[i] + height * z[i]
                    });
                    let (px, py) = (pos[0], if side { -pos[2] } else { -pos[1] });
                    coords.push((px, py));
                    extent.push((px, py));
                }
                let (path, controls) = smooth_closed_path(&coords);
                extent.extend(controls);
                m.push_str("<g data-seating=\"saddle\">");
                if !side {
                    for section in sections {
                        let height = (n(&section["top_mm"]) + n(&section["bottom_mm"])) / 2.;
                        let cx = origin[0] + n(&section["x_mm"]) * x[0] + height * z[0];
                        let cy = -(origin[1] + n(&section["x_mm"]) * x[1] + height * z[1]);
                        let rx =
                            z[0].abs() * (n(&section["top_mm"]) - n(&section["bottom_mm"])) / 2.;
                        let ry = y[1].abs() * n(&section["half_width_mm"]);
                        if rx > 1e-9 {
                            write!(m,"<ellipse cx=\"{cx:.3}\" cy=\"{cy:.3}\" rx=\"{rx:.3}\" ry=\"{ry:.3}\" fill=\"#333b37\"/>").unwrap();
                        }
                        extent.push((cx - rx, cy - ry));
                        extent.push((cx + rx, cy + ry));
                    }
                }
                let outline = if side {
                    " stroke=\"#202823\" stroke-width=\"2\" stroke-linejoin=\"round\""
                } else {
                    ""
                };
                write!(
                    m,
                    "<path data-saddle-shell=\"true\" d=\"{}\" fill=\"#333b37\"{outline}/></g>",
                    path
                )
                .unwrap();
            }
            _ => return Err(CoreError::validation("Unsupported seating primitive")),
        }
    }
    Ok(extent)
}
fn cable_projection(
    m: &mut String,
    cables: Option<&Value>,
    side: bool,
    style: Style,
    spec: &bikecraft_core::models::FrameSpec,
) -> CoreResult<Vec<(f64, f64)>> {
    let Some(cables) = cables else {
        return Ok(vec![]);
    };
    let mut extent = mechanical_projection(m, Some(cables), side, "cable-guide")?;
    let tubes = bikecraft_core::FamilyTubes::of_spec(spec);
    cable_drawing::lines(m, cables, side, style, &mut extent, &tubes);
    Ok(extent)
}

/// #243: the seat slot and relief hole outlined on the seat tube, with the
/// collar or binder ears.
fn seat_slot_projection(m: &mut String, slot: &Value, side: bool) -> CoreResult<Vec<(f64, f64)>> {
    if !slot.is_object() {
        return Ok(vec![]);
    }
    let mut extent = mechanical_projection(m, Some(slot), side, "seat-clamp")?;
    for hole in slot["holes"].as_array().into_iter().flatten() {
        let points: Vec<_> = hole["points_mm"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| project(p(v), side))
            .collect();
        let coords: Vec<String> = points
            .iter()
            .map(|(x, y)| format!("{x:.3},{y:.3}"))
            .collect();
        write!(
            m,
            r##"<polygon data-seat-slot="{}" points="{}" fill="#fff" stroke="#79517b" stroke-width="1"/>"##,
            esc(hole["id"].as_str().unwrap_or("")),
            coords.join(" ")
        )
        .unwrap();
        extent.extend(points);
    }
    Ok(extent)
}

fn mechanical_projection(
    m: &mut String,
    component: Option<&Value>,
    side: bool,
    family: &str,
) -> CoreResult<Vec<(f64, f64)>> {
    let Some(d) = component else {
        return Ok(vec![]);
    };
    let mut extent = Vec::new();
    for c in d["primitives"]
        .as_array()
        .ok_or_else(|| CoreError::validation("Invalid mechanical primitives"))?
    {
        let id = c["id"].as_str().unwrap();
        let group = if family == "accessory" {
            c["mount_id"].as_str().unwrap()
        } else if family == "cargo" {
            id
        } else if family == "cable-guide" {
            c["guide_id"].as_str().unwrap()
        } else if family == "seat-clamp" {
            "seat-clamp"
        } else if family == "gusset" {
            c["gusset_id"].as_str().unwrap()
        } else if matches!(family, "pump" | "rack") {
            "frame"
        } else if matches!(family, "brake" | "fender") {
            id.split('_').next().unwrap()
        } else if ["pedal_", "cleat_", "shoe_"]
            .iter()
            .any(|prefix| id.starts_with(prefix))
        {
            "pedals"
        } else if id.starts_with("front_derailleur_") {
            "front-derailleur"
        } else if id.starts_with("derailleur_") {
            "rear-derailleur"
        } else if id.starts_with("cog_") {
            "cassette"
        } else {
            "crankset"
        };
        let gear_index = if family == "drivetrain" && c["kind"] == "annulus" {
            id.strip_prefix("chainring_")
                .or_else(|| id.strip_prefix("cog_"))
                .and_then(|index| index.parse::<usize>().ok())
        } else {
            None
        };
        let gear_attribute = gear_index
            .map(|index| format!(" data-drive-index=\"{index}\""))
            .unwrap_or_default();
        write!(
            m,
            "<g data-{family}=\"{group}\" data-{family}-part=\"{}\"{gear_attribute}>",
            esc(id)
        )
        .unwrap();
        match c["kind"].as_str() {
            Some("fender_shell") => {
                let center = p(&c["center_mm"]);
                let profile: Vec<_> = c["profile_mm"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| (n(&p[0]), n(&p[1])))
                    .collect();
                let start = n(&c["start_deg"]);
                let sweep = n(&c["sweep_deg"]);
                let count = (sweep / 3.).ceil() as u32;
                let angles: Vec<_> = (0..=count)
                    .map(|i| (start + f64::from(i) * sweep / f64::from(count)).to_radians())
                    .collect();
                let station = |y, r, angle: f64| {
                    project(
                        [
                            center[0] + r * angle.cos(),
                            center[1] + y,
                            center[2] + r * angle.sin(),
                        ],
                        side,
                    )
                };
                let vertices: Vec<_> = if side {
                    let low = profile.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
                    let high = profile.iter().map(|p| p.1).fold(0., f64::max);
                    angles
                        .iter()
                        .map(|&a| station(0., high, a))
                        .chain(angles.iter().rev().map(|&a| station(0., low, a)))
                        .collect()
                } else {
                    convex_hull(
                        angles
                            .into_iter()
                            .flat_map(|a| profile.iter().map(move |&(y, r)| station(y, r, a)))
                            .collect(),
                    )
                };
                let coords = vertices
                    .iter()
                    .map(|(x, y)| format!("{x:.3},{y:.3}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                write!(m, "<polygon points=\"{coords}\" fill=\"#cfab88\" fill-opacity=\".72\" stroke=\"#7a573c\" stroke-width=\"1.2\"/>").unwrap();
                extent.extend(vertices);
            }
            Some(kind @ ("annulus" | "cylinder"))
                if matches!(family, "accessory" | "pump" | "rack" | "cable-guide")
                    || (family == "drivetrain" && !side && id.starts_with("chainring_bolt_")) =>
            {
                let (axis, ends, radius) = if kind == "annulus" {
                    let axis = p(&c["axis"]);
                    let center = p(&c["center_mm"]);
                    let half = n(&c["thickness_mm"]) / 2.;
                    (
                        axis,
                        [
                            sum(center, scaled(axis, -half)),
                            sum(center, scaled(axis, half)),
                        ],
                        n(&c["outer_radius_mm"]),
                    )
                } else {
                    let a = p(&c["start_mm"]);
                    let b = p(&c["end_mm"]);
                    (
                        normalized(sum(b, scaled(a, -1.))),
                        [a, b],
                        n(&c["diameter_mm"]) / 2.,
                    )
                };
                let u = if axis[1].abs() > 0.9 {
                    normalized(sum([1., 0., 0.], scaled(axis, -axis[0])))
                } else {
                    normalized(cross_product(axis, [0., 1., 0.]))
                };
                let v = cross_product(axis, u);
                let vertices: Vec<_> = ends
                    .into_iter()
                    .flat_map(|end| {
                        (0..32).map(move |i| {
                            let (sn, cs) = (std::f64::consts::TAU * f64::from(i) / 32.).sin_cos();
                            project(
                                sum(end, sum(scaled(u, radius * cs), scaled(v, radius * sn))),
                                side,
                            )
                        })
                    })
                    .collect();
                let coords = convex_hull(vertices.clone())
                    .iter()
                    .map(|(x, y)| format!("{x:.3},{y:.3}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                write!(m, "<polygon points=\"{coords}\" fill=\"#b99a69\" fill-opacity=\".68\" stroke=\"#77592f\" stroke-width=\"1\"/>").unwrap();
                extent.extend(vertices);
            }
            Some("trunnion") => {
                let sections = c["saddle_sections"].as_array().unwrap();
                for i in [1, 2] {
                    let points: Vec<_> = sections.iter().map(|q| project(p(&q[i]), side)).collect();
                    let coords = points
                        .iter()
                        .map(|(x, y)| format!("{x:.3},{y:.3}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    let fill = if i == 1 { "#b99a69" } else { "white" };
                    write!(m,r##"<polygon points="{coords}" fill="{fill}" stroke="#77592f" stroke-width=".6"/>"##).unwrap();
                    extent.extend(points);
                }
            }
            Some("annulus") => {
                let center = p(&c["center_mm"]);
                let (x, y) = project(center, side);
                let outer = n(&c["outer_radius_mm"]);
                let inner = n(&c["inner_radius_mm"]);
                if id == "front_derailleur_clamp" {
                    let axis = p(&c["axis"]);
                    let half = n(&c["thickness_mm"]) / 2.;
                    let count = if side { 2 } else { 32 };
                    let vertices: Vec<_> = [-half, half]
                        .into_iter()
                        .flat_map(|offset| {
                            (0..count).map(move |i| {
                                let (sn, cs) = (std::f64::consts::TAU * f64::from(i)
                                    / f64::from(count))
                                .sin_cos();
                                project(
                                    [
                                        center[0] + offset * axis[0] + outer * axis[2] * cs,
                                        center[1] + outer * sn,
                                        center[2] + offset * axis[2] - outer * axis[0] * cs,
                                    ],
                                    side,
                                )
                            })
                        })
                        .collect();
                    extent.extend(vertices.iter().copied());
                    let coords = convex_hull(vertices)
                        .iter()
                        .map(|(x, y)| format!("{x:.3},{y:.3}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    write!(m, r##"<polygon points="{coords}" fill="#63766a" stroke="#44564b" stroke-width="1"/>"##).unwrap();
                } else if side {
                    let stroke = if family == "brake" {
                        "#805d46"
                    } else {
                        "#55635c"
                    };
                    ring(m, center, true, outer, stroke, 2., "none", "");
                    ring(m, center, true, inner, "#84968b", 1.2, "none", "");
                    extent.extend([(x - outer, y - outer), (x + outer, y + outer)]);
                } else {
                    let h = n(&c["thickness_mm"]) / 2.;
                    write!(m,"<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"#697970\"/>",x-outer,y-h,outer*2.,h*2.).unwrap();
                    extent.extend([(x - outer, y - h), (x + outer, y + h)]);
                }
            }
            Some("extruded_outline") => {
                let origin = p(&c["origin_mm"]);
                let axes = [p(&c["x_axis"]), p(&c["y_axis"]), p(&c["z_axis"])];
                let outline = c["outline_mm"]
                    .as_array()
                    .ok_or_else(|| CoreError::validation("Invalid extruded outline"))?;
                let height = n(&c["height_mm"]);
                // #244: a plate gusset lies in the centre plane; its own
                // outline keeps a concave edge that a hull would fill.
                let layers: &[f64] = if side && family == "gusset" && c["form"] == "plate" {
                    &[0.]
                } else {
                    &[0., 1.]
                };
                let points: Vec<_> = outline
                    .iter()
                    .flat_map(|point| {
                        let (u, v) = (n(&point[0]), n(&point[1]));
                        layers.iter().map(move |f| {
                            let z = f * height;
                            project(
                                [0, 1, 2].map(|i| {
                                    origin[i] + u * axes[0][i] + v * axes[1][i] + z * axes[2][i]
                                }),
                                side,
                            )
                        })
                    })
                    .collect();
                extent.extend(points.iter().copied());
                let outline = if layers.len() == 1 {
                    points
                } else {
                    convex_hull(points)
                };
                let coords = outline
                    .iter()
                    .map(|(x, y)| format!("{x:.3},{y:.3}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                let (fill, opacity, stroke) = if family == "cargo" {
                    ("#b28055", ".44", "#865938")
                } else if family == "gusset" {
                    ("#8a8f99", ".85", "#4d525c")
                } else {
                    ("#657e71", ".72", "#304e40")
                };
                write!(m, r#"<polygon points="{coords}" fill="{fill}" fill-opacity="{opacity}" stroke="{stroke}" stroke-width="1.6"/>"#).unwrap();
            }
            Some("stepped_bore") => {
                let origin = p(&c["origin_mm"]);
                let axis = p(&c["axis"]);
                let u = if axis[1].abs() > 0.9 {
                    normalized(sum([1., 0., 0.], scaled(axis, -axis[0])))
                } else {
                    normalized(cross_product(axis, [0., 1., 0.]))
                };
                let v = cross_product(axis, u);
                let mut station = 0.;
                for step in c["steps_mm"].as_array().unwrap() {
                    let (length, radius) = (n(&step[0]), n(&step[1]));
                    let points: Vec<_> = [station, station + length]
                        .into_iter()
                        .flat_map(|s| {
                            let end = sum(origin, scaled(axis, s));
                            (0..32).map(move |i| {
                                let (sn, cs) =
                                    (std::f64::consts::TAU * f64::from(i) / 32.).sin_cos();
                                project(
                                    sum(end, sum(scaled(u, radius * cs), scaled(v, radius * sn))),
                                    side,
                                )
                            })
                        })
                        .collect();
                    extent.extend(points.iter().copied());
                    let coords = convex_hull(points)
                        .iter()
                        .map(|(x, y)| format!("{x:.3},{y:.3}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    write!(m,r##"<polygon points="{coords}" fill="#b99a69" fill-opacity=".86" stroke="#77592f" stroke-width=".7"/>"##).unwrap();
                    station += length;
                }
                let (x1, y1) = project(origin, side);
                let (x2, y2) = project(sum(origin, scaled(axis, n(&c["bore_length_mm"]))), side);
                write!(m,r##"<path d="M {x1:.3} {y1:.3} L {x2:.3} {y2:.3}" fill="none" stroke="#fff0cf" stroke-width=".8" stroke-dasharray="1.5 1"/>"##).unwrap();
            }
            Some("oriented_box") => {
                let center = p(&c["center_mm"]);
                let axes = [p(&c["x_axis"]), p(&c["y_axis"]), p(&c["z_axis"])];
                let size = p(&c["dimensions_mm"]).map(|v| v / 2.);
                let mut points = Vec::new();
                for a in [-1., 1.] {
                    for b in [-1., 1.] {
                        for z in [-1., 1.] {
                            let signs = [a, b, z];
                            let pos = [0, 1, 2].map(|i| {
                                center[i]
                                    + (0..3).map(|j| signs[j] * size[j] * axes[j][i]).sum::<f64>()
                            });
                            points.push(project(pos, side));
                        }
                    }
                }
                extent.extend(points.iter().copied());
                let coords = convex_hull(points)
                    .iter()
                    .map(|(x, y)| format!("{x:.3},{y:.3}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                let (fill, opacity, stroke) = if family == "cargo" {
                    ("#b28055", ".44", "#865938")
                } else {
                    ("#63766a", "1", "#44564b")
                };
                write!(m,r#"<polygon points="{coords}" fill="{fill}" fill-opacity="{opacity}" stroke="{stroke}" stroke-width="1" stroke-linejoin="round"/>"#).unwrap();
            }
            Some("cylinder") => {
                let a = p(&c["start_mm"]);
                let b = p(&c["end_mm"]);
                let radius = n(&c["diameter_mm"]) / 2.;
                if side && family == "drivetrain" {
                    ring(m, a, true, radius, "#52665a", 2., "#90a298", "");
                    let (x, y) = project(a, true);
                    extent.extend([(x - radius, y - radius), (x + radius, y + radius)]);
                } else {
                    poly(m, &[a, b], side, "#778a7f", radius * 2.);
                    for point in [a, b] {
                        let (x, y) = project(point, side);
                        extent.extend([(x - radius, y - radius), (x + radius, y + radius)]);
                    }
                }
            }
            _ => return Err(CoreError::validation("Unsupported mechanical primitive")),
        }
        m.push_str("</g>");
    }
    if let Some(points) = d["rear_derailleur"]["route"]["points_mm"]
        .as_array()
        .filter(|points| family == "drivetrain" && !points.is_empty())
    {
        let projected: Vec<_> = points.iter().map(|point| project(p(point), side)).collect();
        let coords = projected
            .iter()
            .map(|(x, y)| format!("{x:.3},{y:.3}"))
            .collect::<Vec<_>>()
            .join(" ");
        write!(m, r##"<g data-drivetrain="rear-derailleur" data-drivetrain-part="chain_route"><polyline points="{coords}" fill="none" stroke="#71522e" stroke-width="3" stroke-dasharray="6 4" stroke-linejoin="round"/></g>"##).unwrap();
        extent.extend(projected);
    }
    // A belt: a closed loop on the two sprockets, outlined like the chain
    // (without the chain's link dashes).
    if let Some(points) = d["drive_loop"]["points_mm"]
        .as_array()
        .filter(|points| family == "drivetrain" && !points.is_empty())
    {
        let projected: Vec<_> = points.iter().map(|point| project(p(point), side)).collect();
        let coords = projected
            .iter()
            .map(|(x, y)| format!("{x:.3},{y:.3}"))
            .collect::<Vec<_>>()
            .join(" ");
        write!(m, r##"<g data-drivetrain="belt" data-drivetrain-part="chain_route"><polygon points="{coords}" fill="none" stroke="#71522e" stroke-width="3" stroke-linejoin="round"/></g>"##).unwrap();
        extent.extend(projected);
    }
    Ok(extent)
}
fn render(
    spec: &FrameSpec,
    g: &Value,
    wheels: Option<&Value>,
    front: Option<&Value>,
    seating: Option<&Value>,
    mechanical: [Option<&Value>; 8],
    (view, layer, style, look, marks, copes): (
        &str,
        &mut annotations::Layer,
        Style,
        &Appearance,
        &[ResolvedMark<'_>],
        Option<&Copes>,
    ),
) -> CoreResult<Drawing> {
    let [drivetrain, brakes, accessories, fenders, pump, rack, cables, cargo] = mechanical;
    if view == "cockpit" {
        return cockpit(
            spec,
            front.ok_or_else(|| {
                CoreError::validation("Cockpit view requires a mounted front end")
            })?,
            style,
        );
    }
    if view != "side" && stay_plane::family(view).is_none() {
        return Err(CoreError::validation(
            "View must be side, top, seat_plan or cockpit",
        ));
    }
    let side = view == "side";
    let pts = &g["points"];
    let rear_triangle = &g["rear_triangle"];
    let rear = p(&pts["rear_axle"]);
    let front_ax = p(&pts["front_axle"]);
    let rr = spec.rear_bsd / 2. + spec.rear_tire_height;
    let fr = spec.front_bsd / 2. + spec.front_tire_height;
    let mut m = String::new();
    let bounds = if side {
        if let Some(w) = wheels {
            for wheel_value in w.as_object().unwrap().values() {
                wheel(&mut m, wheel_value, true);
            }
        } else {
            for (position, ax, r, bsd) in [
                ("rear", rear, rr, spec.rear_bsd),
                ("front", front_ax, fr, spec.front_bsd),
            ] {
                write!(m, r#"<g data-wheel="wheel.{position}">"#).unwrap();
                m.push_str(r#"<g data-wheel-part="tire">"#);
                ring(&mut m, ax, true, r, "#bccac1", 3., "none", "");
                m.push_str(r#"</g><g data-wheel-part="rim">"#);
                ring(&mut m, ax, true, bsd / 2., "#dce5de", 1.5, "none", "");
                m.push_str(r#"</g><g data-wheel-part="hub">"#);
                ring(&mut m, ax, true, 7., "#657568", 2., "#fff", "");
                m.push_str("</g></g>");
            }
        }
        if let Some(f) = front {
            for c in f["primitives"].as_array().unwrap() {
                if c["kind"] != "cylinder" {
                    return Err(CoreError::validation("Unsupported front-end primitive"));
                }
                let id = c["id"].as_str().unwrap();
                let mut group = id.split('_').next().unwrap();
                if group == "spacers" {
                    group = "headset";
                }
                write!(
                    m,
                    "<g data-front-end=\"{}\" data-component=\"{}\">",
                    esc(id),
                    esc(group)
                )
                .unwrap();
                let axis = [p(&c["start_mm"]), p(&c["end_mm"])];
                let diameter = n(&c["diameter_mm"]);
                if group == "fork" {
                    round_tube(
                        &mut m,
                        &axis,
                        true,
                        look.color("fork", "#718b7b"),
                        diameter,
                        style,
                    );
                    centerline(&mut m, axis, true, style);
                } else {
                    poly(&mut m, &axis, true, "#718b7b", diameter);
                }
                m.push_str("</g>");
            }
        } else {
            m.push_str(r#"<g data-view-part="fork">"#);
            round_tube(
                &mut m,
                &[p(&pts["fork_crown"]), front_ax],
                true,
                look.color("fork", "#8b9f92"),
                12.,
                style,
            );
            centerline(&mut m, [p(&pts["fork_crown"]), front_ax], true, style);
            m.push_str("</g>");
        }
        m.push_str(r#"<g data-view-part="head_tube">"#);
        let [lower, upper] = spec.head_diameters();
        let start = p(&pts["head_bottom"]);
        let end = p(&pts["head_top"]);
        let color = look.color("head_tube", "#24392d");
        if lower == upper && !style.technical {
            poly(&mut m, &[start, end], true, color, lower);
        } else {
            let normal = normalized([start[2] - end[2], 0., end[0] - start[0]]);
            let corners = [
                sum(start, scaled(normal, lower / 2.)),
                sum(end, scaled(normal, upper / 2.)),
                sum(end, scaled(normal, -upper / 2.)),
                sum(start, scaled(normal, -lower / 2.)),
            ];
            let points = corners.map(|point| project(point, true));
            if let Some(copes) = copes.filter(|_| style.technical) {
                let mut path = String::new();
                append_visible(&mut path, outline_points(points), &copes.masks("head_tube"));
                write!(m, r#"<path d="{path}" {TUBE_OUTLINE}/>"#).unwrap();
            } else {
                let points = points.map(|(x, y)| format!("{x:.3},{y:.3}")).join(" ");
                write!(m, r#"<polygon points="{points}" fill="{color}"/>"#).unwrap();
            }
        }
        centerline(&mut m, [start, end], true, style);
        m.push_str("</g>");
        let mut tube_extents = Vec::new();
        for (role, t) in g["tubes"].as_object().unwrap() {
            let resolved = &g["tubing"][role];
            tube_extents.extend(tube_projection(
                &mut m,
                role,
                resolved,
                (&[p(&t["start"]), p(&t["end"])], n(&t["stock"]["od"])),
                look.color(role, "#24392d"),
                (style, copes),
                true,
            ));
        }
        tube_extents.extend(tube_projection(
            &mut m,
            "seat_tube",
            &g["tubing"]["seat_tube"],
            (&samples(&g["seat_curve"]["samples"]), spec.seat_od),
            look.color("seat_tube", "#24392d"),
            (style, copes),
            true,
        ));
        for (key, labels) in [
            (
                "seat_sleeve",
                [
                    "Manicotto superiore del piantone",
                    "Upper seat tube sleeve",
                    "Obere Sitzrohrhülse",
                    "Manguito superior del tubo del sillín",
                    "Manchon supérieur du tube de selle",
                    "Casquilho superior do tubo do selim",
                ],
            ),
            (
                "seat_sleeve_lower",
                [
                    "Manicotto inferiore del piantone",
                    "Lower seat tube sleeve",
                    "Untere Sitzrohrhülse",
                    "Manguito inferior del tubo del sillín",
                    "Manchon inférieur du tube de selle",
                    "Casquilho inferior do tubo do selim",
                ],
            ),
        ] {
            let Some(outline) = g[key]["outline_xz_mm"].as_array() else {
                continue;
            };
            let points: Vec<_> = outline
                .iter()
                .map(|point| (n(&point[0]), -n(&point[1])))
                .collect();
            let coords = points
                .iter()
                .map(|(x, y)| format!("{x:.3},{y:.3}"))
                .collect::<Vec<_>>()
                .join(" ");
            let (label, copy) = drawing_copy(style, labels, "text");
            let surface = if style.technical {
                TUBE_OUTLINE
            } else {
                r##"fill="#6d8c76""##
            };
            write!(m, r#"<g data-tube="seat_tube" data-seat-sleeve="{key}"><polygon points="{coords}" {surface}><title{copy}>{label}</title></polygon>"#).unwrap();
            let sleeve = &g[key];
            centerline(
                &mut m,
                [p(&sleeve["start_mm"]), p(&sleeve["end_mm"])],
                true,
                style,
            );
            m.push_str("</g>");
            tube_extents.extend(points);
        }
        tube_extents.extend(extra_tube_projection(&mut m, g, true, look, style, copes));
        if rear_triangle.is_null() {
            tube_extents.extend(implicit_stay_projection(&mut m, g, view, look, style));
        } else {
            tube_extents.extend(rear_projection(
                &mut m,
                rear_triangle,
                view,
                style,
                look,
                copes,
            ));
        }
        m.push_str(r#"<g data-view-part="bb_shell">"#);
        let bb = p(&pts["bb"]);
        let radius = spec.bb_od / 2.;
        if style.technical {
            let (x, y) = project(bb, true);
            write!(
                m,
                r#"<circle cx="{x:.3}" cy="{y:.3}" r="{radius:.3}" {TUBE_OUTLINE}/>"#
            )
            .unwrap();
            let [x, y, z] = bb;
            let tick = radius + 5.;
            centerline(&mut m, [[x - tick, y, z], [x + tick, y, z]], true, style);
            centerline(&mut m, [[x, y, z - tick], [x, y, z + tick]], true, style);
        } else {
            ring(
                &mut m,
                bb,
                true,
                radius,
                look.color("bb_shell", "#24392d"),
                3.,
                "#edf3ef",
                "",
            );
        }
        m.push_str("</g>");
        #[cfg(not(target_family = "wasm"))]
        joint_fillets::draw(&mut m, &g["joint_fillets"], style);
        tube_extents.extend(appearance::artwork(&mut m, marks));
        let drop_label = if style.scale.is_none() {
            let drop = format!("{:.1}", rear[2]);
            format!("{} mm", drop.trim_end_matches('0').trim_end_matches('.'))
        } else {
            style.length(rear[2], 1)
        };
        let font = style.font(26.);
        if !style.overlay {
            m.push_str(r#"<g data-view-part="dimensions">"#);
            poly(&mut m, &[rear, [55., 0., rear[2]]], true, "#a5b6a8", 1.5);
            dimension(&mut m, [55., 0., rear[2]], [55., 0., 0.], true);
            write!(m,"<text x=\"73\" y=\"{:.3}\" fill=\"#324539\" font-family=\"system-ui\" font-size=\"{font}\">BB {drop_label}</text>",-rear[2]/2.+8.).unwrap();
            m.push_str("</g>");
        }
        if style.interactive() {
            ring(
                &mut m,
                p(&pts["head_top"]),
                true,
                13.,
                "#253e32",
                2.,
                "#d3ff78",
                "data-drag=\"head\"",
            );
            ring(
                &mut m,
                rear,
                true,
                if rear_triangle.is_null() { 13. } else { 7. },
                "#253e32",
                2.,
                "#d3ff78",
                "data-drag=\"rear\"",
            );
        }
        let (mut x0, mut x1, mut z0, mut z1) = (
            (rear[0] - rr).min(-spec.seat_length) - 65.,
            (front_ax[0] + fr).max(n(&pts["head_top"][0])) + 65.,
            (rear[2] - rr).min(front_ax[2] - fr) - 55.,
            (rear[2] + rr)
                .max(front_ax[2] + fr)
                .max(n(&pts["head_top"][2]))
                .max(n(&pts["seat_top"][2]))
                + 65.,
        );
        if style.scale.is_some() {
            x1 = x1.max(90. + font * (drop_label.chars().count() + 3) as f64);
            z1 = z1.max(rear[2] / 2. + font + 8.);
        }
        if let Some(f) = front {
            for c in f["primitives"].as_array().unwrap() {
                let r = n(&c["diameter_mm"]) / 2.;
                for point in [p(&c["start_mm"]), p(&c["end_mm"])] {
                    x0 = x0.min(point[0] - r - 25.);
                    x1 = x1.max(point[0] + r + 25.);
                    z0 = z0.min(point[2] - r - 25.);
                    z1 = z1.max(point[2] + r + 25.);
                }
            }
        }
        for (x, y) in tube_extents
            .into_iter()
            .chain(seating_projection(&mut m, seating, true)?)
            .chain(mechanical_projection(
                &mut m,
                drivetrain,
                true,
                "drivetrain",
            )?)
            .chain(mechanical_projection(&mut m, brakes, true, "brake")?)
            .chain(mechanical_projection(
                &mut m,
                accessories,
                true,
                "accessory",
            )?)
            .chain(mechanical_projection(&mut m, fenders, true, "fender")?)
            .chain(mechanical_projection(&mut m, pump, true, "pump")?)
            .chain(mechanical_projection(&mut m, rack, true, "rack")?)
            .chain(cable_projection(&mut m, cables, true, style, spec)?)
            .chain(seat_slot_projection(&mut m, &g["seat_slot"], true)?)
            .chain(mechanical_projection(
                &mut m,
                g.get("gussets").filter(|v| v.is_object()),
                true,
                "gusset",
            )?)
            .chain(mechanical_projection(&mut m, cargo, true, "cargo")?)
        {
            x0 = x0.min(x - 25.);
            x1 = x1.max(x + 25.);
            z0 = z0.min(-y - 25.);
            z1 = z1.max(-y + 25.);
        }
        [x0, -z1, x1 - x0, z1 - z0]
    } else if view == "seat_plan" {
        let width = spec.rear_tire_width.unwrap_or(50.);
        if let Some(w) = wheels {
            wheel(&mut m, &w["rear"], false);
        } else {
            write!(m, r##"<g data-wheel="wheel.rear"><rect x="{:.3}" y="{:.3}" width="{:.3}" height="{width:.3}" rx="{:.3}" fill="#e0e9e0" stroke="#a4b9a9"/></g>"##, rear[0]-rr,-width/2.,2.*rr,width/2.).unwrap();
        }
        let mut extents = if rear_triangle.is_null() {
            implicit_stay_projection(&mut m, g, view, look, style)
        } else {
            rear_projection(&mut m, rear_triangle, view, style, look, None)
        };
        if spec
            .topology
            .as_ref()
            .is_some_and(|t| t.step_through.is_some())
        {
            extents.extend(step_through_plan(&mut m, spec, g, look, style));
            extents.extend(extra_tube_projection(&mut m, g, false, look, style, None));
        }
        let rear_brake = brakes.map(|b| json!({"primitives": b["primitives"].as_array().into_iter().flatten().filter(|p|p["id"].as_str().is_some_and(|id| id.starts_with("rear_"))).collect::<Vec<_>>() }));
        extents.extend(mechanical_projection(
            &mut m,
            rear_brake.as_ref(),
            false,
            "brake",
        )?);
        let mut x0 = rear[0] - 50.;
        let mut x1 = rear[0] + rr + 25.;
        let mut half = spec.rear_old / 2. + 50.;
        for (x, y) in extents {
            x0 = x0.min(x - 25.);
            x1 = x1.max(x + 25.);
            half = half.max(y.abs() + 25.);
        }
        // Use the SVG viewBox precision for the backing grid on all math runtimes.
        [x0, -half, x1 - x0, 2. * half].map(|mm| (mm * 1000.).round() / 1000.)
    } else {
        let width = spec.rear_tire_width.unwrap_or(50.);
        let tf = rear[0] + rr;
        let mut x0 = (rear[0] - 48.).min(-100.);
        let mut x1 = 80f64.max(tf + 25.);
        if let Some(w) = wheels {
            wheel(&mut m, &w["rear"], false);
        } else if tf > x0 {
            m.push_str(r#"<g data-wheel="wheel.rear">"#);
            write!(m,"<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{width:.3}\" rx=\"{:.3}\" fill=\"#e0e9e0\" stroke=\"#a4b9a9\"/>",rear[0]-rr,-width/2.,2.*rr,width/2.).unwrap();
            m.push_str("</g>");
        }
        m.push_str(r#"<g data-view-part="bb_shell">"#);
        let surface = if style.technical {
            TUBE_OUTLINE.to_owned()
        } else {
            format!(r#"fill="{}""#, look.color("bb_shell", "#24392d"))
        };
        write!(
            m,
            r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" {surface}/>"#,
            -spec.bb_od / 2.,
            -spec.bb_width / 2.,
            spec.bb_od,
            spec.bb_width,
        )
        .unwrap();
        centerline(
            &mut m,
            [[0., -spec.bb_width / 2., 0.], [0., spec.bb_width / 2., 0.]],
            false,
            style,
        );
        m.push_str("</g>");
        if let Some(drive) = drivetrain {
            stay_plane::chainring_envelopes(&mut m, drive);
        }
        let rear_extents = if rear_triangle.is_null() {
            let ends = implicit_stay_projection(&mut m, g, view, look, style);
            m.push_str(r#"<g data-view-part="dimensions">"#);
            dimension(
                &mut m,
                [rear[0], -spec.rear_old / 2., 0.],
                [rear[0], spec.rear_old / 2., 0.],
                false,
            );
            let font = style.font(13.);
            let value = draw_length(style, spec.rear_old);
            write!(m,"<text x=\"{:.3}\" y=\"{:.3}\" fill=\"#324539\" font-family=\"system-ui\" font-size=\"{font}\">OLD {value}</text>",rear[0]+10.,-(spec.rear_old/2.+15.)).unwrap();
            m.push_str("</g>");
            ends
        } else {
            rear_projection(&mut m, rear_triangle, view, style, look, None)
        };
        let font = style.font(13.);
        let value = draw_length(style, spec.bb_width);
        let mut half = (spec.rear_old / 2.)
            .max(spec.bb_width / 2.)
            .max(width / 2. + 16.)
            + 50.;
        if style.scale.is_some() {
            x1 = x1.max(font * (value.chars().count() + 3) as f64 / 2. + 16.);
            if rear_triangle.is_null() {
                x1 = x1.max(
                    rear[0]
                        + 28.
                        + font * (draw_length(style, spec.rear_old).chars().count() + 4) as f64,
                );
            }
            half = half.max(spec.rear_old / 2. + 20. + font);
        }
        for (x, y) in rear_extents
            .into_iter()
            .chain(step_through_plan(&mut m, spec, g, look, style))
            .chain(extra_tube_projection(&mut m, g, false, look, style, None))
            .chain(seating_projection(&mut m, seating, false)?)
            .chain(mechanical_projection(
                &mut m,
                drivetrain,
                false,
                "drivetrain",
            )?)
            .chain(mechanical_projection(&mut m, brakes, false, "brake")?)
            .chain(mechanical_projection(
                &mut m,
                accessories,
                false,
                "accessory",
            )?)
            .chain(mechanical_projection(&mut m, fenders, false, "fender")?)
            .chain(mechanical_projection(&mut m, pump, false, "pump")?)
            .chain(mechanical_projection(&mut m, rack, false, "rack")?)
            .chain(cable_projection(&mut m, cables, false, style, spec)?)
            .chain(seat_slot_projection(&mut m, &g["seat_slot"], false)?)
            .chain(mechanical_projection(
                &mut m,
                g.get("gussets").filter(|v| v.is_object()),
                false,
                "gusset",
            )?)
            .chain(mechanical_projection(&mut m, cargo, false, "cargo")?)
        {
            x0 = x0.min(x - 25.);
            x1 = x1.max(x + 25.);
            half = half.max(y.abs() + 25.);
        }
        // The BB label is centred on the shell: at 1:100 half of it is wider
        // than the stays reach behind it.
        if style.scale.is_some() {
            x0 = x0.min(-font * 0.35 * (value.chars().count() + 3) as f64);
        }
        if let Some(drive) = drivetrain.filter(|_| style.interactive()) {
            let label_base = (spec.rear_old / 2. + 24.).max(spec.bb_width / 2. + 44.);
            half = half.max(plan_chainline(&mut m, drive, rear[0], label_base, style));
        }
        // Keep the printed dimensions below the entire crank and pedal projection.
        let mut bottom = half;
        let bb_y = if style.scale.is_some() {
            half
        } else {
            spec.bb_width / 2. + 25.
        };
        m.push_str(r##"<g data-view-part="dimensions" data-stay-key="true" fill="#324539" font-family="system-ui">"##);
        write!(
            m,
            r#"<text x="0" y="{bb_y:.3}" text-anchor="middle" font-size="{font}">BB {value}</text>"#
        )
        .unwrap();
        if style.scale.is_some() {
            for (id, ring) in [("chainstay_tire_gap", false), ("chainring_gap", true)] {
                let mut line = builder_readings::title(id, style.language).to_owned();
                let mut found = false;
                for (role, side) in [("chain_left", "L"), ("chain_drive", "D")] {
                    if let Some(row) = builder_readings::stay_gap(g, role, ring) {
                        found = true;
                        write!(line, " · {side} {}", style.length(n(&row["lower_mm"]), 2)).unwrap();
                    }
                }
                if found {
                    bottom += font * 1.3;
                    write!(
                        m,
                        r#"<text x="{}" y="{bottom}" font-size="{}">{}</text>"#,
                        x0 + font,
                        font * 0.8,
                        esc(&line)
                    )
                    .unwrap();
                }
            }
            bottom += font * 0.5;
        }
        m.push_str("</g>");
        [x0, -half, x1 - x0, half + bottom]
    };
    layer.finish(&m, bounds);
    let mut bounds = layer.extend_viewbox(bounds);
    if let Some(layout) = cables.filter(|_| !style.overlay && view != "seat_plan") {
        let tubes = bikecraft_core::FamilyTubes::of_spec(spec);
        cable_drawing::schedule(&mut m, layout, style, &tubes, &mut bounds);
    }
    if !style.overlay
        && view != "seat_plan"
        && (accessories.is_some() || cables.is_some() || g["seat_slot"].is_object())
    {
        let resolved = serde_json::json!({"accessories": accessories, "cables": cables,
            "geometry": {"seat_slot": g["seat_slot"]}});
        let tubes = bikecraft_core::FamilyTubes::of_spec(spec);
        cable_drawing::hole_table(&mut m, &resolved, style, &tubes, &mut bounds);
    }
    m.push_str(&layer.svg);
    let labels = if side {
        [
            "Profilo del telaio",
            "Frame side view",
            "Rahmen-Seitenansicht",
            "Vista lateral del cuadro",
            "Vue latérale du cadre",
            "Vista lateral do quadro",
        ]
    } else if view == "seat_plan" {
        [
            "Piano foderi alti",
            "Seatstay plane",
            "Sitzstrebenebene",
            "Plano de los tirantes",
            "Plan des haubans",
            "Plano das escoras superiores",
        ]
    } else {
        [
            "Piano foderi bassi",
            "Chainstay plane",
            "Kettenstrebenebene",
            "Plano de las vainas",
            "Plan des bases",
            "Plano das escoras inferiores",
        ]
    };
    let (aria, copy, title) = drawing_title(style, labels, &spec.name);
    let boxstr = bounds
        .iter()
        .map(|v| format!("{v:.3}"))
        .collect::<Vec<_>>()
        .join(" ");
    let grid = if style.overlay {
        String::new()
    } else {
        drawing_grid(bounds, style.grid())
    };
    Ok(Drawing::new(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{boxstr}\" role=\"img\" aria-label=\"{aria}\"{copy}>{title}{grid}{m}</svg>"), bounds[2], bounds[3]))
}
fn drawing_grid(bounds: [f64; 4], show_grid: bool) -> String {
    let [x, y, w, h] = bounds;
    if show_grid {
        format!("<defs><pattern id=\"bike-grid\" width=\"25\" height=\"25\" patternUnits=\"userSpaceOnUse\"><path d=\"M25 0H0V25\" fill=\"none\" stroke=\"#dce6dc\" stroke-width=\"1.5\"/></pattern></defs><rect x=\"{x:.3}\" y=\"{y:.3}\" width=\"{w:.3}\" height=\"{h:.3}\" fill=\"#f7faf6\"/><rect x=\"{x:.3}\" y=\"{y:.3}\" width=\"{w:.3}\" height=\"{h:.3}\" fill=\"url(#bike-grid)\"/>")
    } else {
        String::new()
    }
}
fn cockpit(spec: &FrameSpec, f: &Value, style: Style) -> CoreResult<Drawing> {
    let primitives: Vec<&Value> = f["primitives"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| {
            let id = c["id"].as_str().unwrap();
            id.starts_with("stem_")
                || id.starts_with("handlebar_")
                || id.starts_with("headset_")
                || id == "spacers"
        })
        .collect();
    if primitives.is_empty() {
        return Err(CoreError::validation(
            "Cockpit view requires stem and handlebar geometry",
        ));
    }
    let (mut minx, mut maxx, mut miny, mut maxy) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    let mut m = String::new();
    for c in &primitives {
        if c["kind"] != "cylinder" {
            return Err(CoreError::validation("Unsupported front-end primitive"));
        }
        let r = n(&c["diameter_mm"]) / 2.;
        for pt in [p(&c["start_mm"]), p(&c["end_mm"])] {
            minx = minx.min(pt[0] - r);
            maxx = maxx.max(pt[0] + r);
            miny = miny.min(-pt[1] - r);
            maxy = maxy.max(-pt[1] + r);
        }
    }
    let d = &f["datums"];
    let l = p(d
        .get("handlebar_left_shoulder")
        .unwrap_or(&d["handlebar_left"]));
    let r = p(d
        .get("handlebar_right_shoulder")
        .unwrap_or(&d["handlebar_right"]));
    let stem = p(&d["stem_center"]);
    let bar = p(&d["handlebar_center"]);
    let dx = maxx + 35.;
    let dy = maxy + 40.;
    let (x0, x1, y0, y1) = (
        (minx - 40.).min((stem[0] + bar[0]) / 2. - 110.),
        (dx + 200.).max((stem[0] + bar[0]) / 2. + 110.),
        miny - 40.,
        dy + 45.,
    );
    for c in primitives {
        let id = c["id"].as_str().unwrap();
        let mut group = id.split('_').next().unwrap();
        if group == "spacers" {
            group = "headset";
        }
        let labels = match group {
            "headset" => [
                "Serie sterzo",
                "Headset",
                "Steuersatz",
                "Juego de dirección",
                "Jeu de direction",
                "Caixa de direção",
            ],
            "stem" => ["Attacco", "Stem", "Vorbau", "Potencia", "Potence", "Avanço"],
            _ => [
                "Manubrio",
                "Handlebar",
                "Lenker",
                "Manillar",
                "Cintre",
                "Guiador",
            ],
        };
        let (label, copy) = drawing_copy(style, labels, "text");
        let a = p(&c["start_mm"]);
        let b = p(&c["end_mm"]);
        write!(m,"<g data-front-end=\"{}\" data-component=\"{}\"><polyline points=\"{:.3},{:.3} {:.3},{:.3}\" fill=\"none\" stroke=\"#718b7b\" stroke-width=\"{}\" stroke-linecap=\"round\"/><title{copy}>{label}</title></g>",esc(id),esc(group),a[0],-a[1],b[0],-b[1],pyfloat(n(&c["diameter_mm"]))).unwrap();
    }
    let (ly, ry) = (-l[1], -r[1]);
    let font = style.font(15.);
    let bar_width = style.length((l[1] - r[1]).abs(), 1);
    let stem_reach = style.length(bar[0] - stem[0], 1);
    let width_it = format!("Larghezza {bar_width}");
    let width_en = format!("Width {bar_width}");
    let reach_it = format!("Avanc. attacco {stem_reach}");
    let reach_en = format!("Stem reach {stem_reach}");
    let width_de = format!("Breite {}", bar_width.replace('.', ","));
    let reach_de = format!("Vorbau-Reach {}", stem_reach.replace('.', ","));
    let width_es = format!("Anchura {}", bar_width.replace('.', ","));
    let reach_es = format!("Alcance de potencia {}", stem_reach.replace('.', ","));
    let width_fr = format!("Largeur {}", bar_width.replace('.', ","));
    let reach_fr = format!("Avancée potence {}", stem_reach.replace('.', ","));
    let width_pt = format!("Largura {}", bar_width.replace('.', ","));
    let reach_pt = format!("Alcance do avanço {}", stem_reach.replace('.', ","));
    let (width_label, width_copy) = drawing_copy(
        style,
        [
            &width_it, &width_en, &width_de, &width_es, &width_fr, &width_pt,
        ],
        "text",
    );
    let (reach_label, reach_copy) = drawing_copy(
        style,
        [
            &reach_it, &reach_en, &reach_de, &reach_es, &reach_fr, &reach_pt,
        ],
        "text",
    );
    write!(m,"<g data-view-part=\"dimensions\"><g fill=\"none\" stroke=\"#657568\" stroke-width=\"1.5\"><path d=\"M {dx:.3} {ly:.3} V {ry:.3} M {:.3} {ly:.3} h 10 M {:.3} {ry:.3} h 10 M {:.3} {dy:.3} H {:.3} M {:.3} {:.3} v 10 M {:.3} {:.3} v 10\"/></g><g fill=\"#324539\" font-family=\"system-ui\" font-size=\"{font}\"><text x=\"{:.3}\" y=\"{:.3}\"{width_copy}>{width_label}</text><text x=\"{:.3}\" y=\"{:.3}\" text-anchor=\"middle\"{reach_copy}>{reach_label}</text></g></g>",dx-5.,dx-5.,stem[0],bar[0],stem[0],dy-5.,bar[0],dy-5.,dx+8.,(ly+ry)/2.,(stem[0]+bar[0])/2.,dy+20.).unwrap();
    let (x0, x1, y1) = if style.scale.is_some() {
        let center = (stem[0] + bar[0]) / 2.;
        let half_label = font * (stem_reach.chars().count() + 15) as f64 / 2.;
        (
            x0.min(center - half_label - 12.),
            x1.max(dx + 20. + font * (bar_width.chars().count() + 10) as f64)
                .max(center + half_label + 12.),
            y1.max(dy + font + 24.),
        )
    } else {
        (x0, x1, y1)
    };
    let (w, h) = (x1 - x0, y1 - y0);
    let background = if style.scale.is_some() {
        drawing_grid([x0, y0, w, h], style.grid())
    } else {
        format!("<rect x=\"{x0:.3}\" y=\"{y0:.3}\" width=\"{w:.3}\" height=\"{h:.3}\" fill=\"#f7faf6\"/>")
    };
    let (aria, copy, title) = drawing_title(
        style,
        [
            "Cockpit in pianta",
            "Cockpit plan",
            "Cockpit-Draufsicht",
            "Planta del cockpit",
            "Poste de pilotage en plan",
            "Vista superior do guiador",
        ],
        &spec.name,
    );
    Ok(Drawing::new(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x0:.3} {y0:.3} {w:.3} {h:.3}\" role=\"img\" aria-label=\"{aria}\"{copy}>{title}{background}{m}</svg>"),w,h))
}

/// Produce the same preview data as the studio, using only supplied resources.
pub fn preview(document: &Value, view: &str, resources: &Resources) -> CoreResult<Value> {
    preview_inner(document, view, resources, None, Style::default())
}

/// Render a Studio preview whose labels can be switched without re-solving geometry.
pub fn preview_switchable(
    document: &Value,
    view: &str,
    resources: &Resources,
) -> CoreResult<Value> {
    let mut style = Style::default();
    style.switchable_labels = true;
    preview_inner(document, view, resources, None, style)
}

/// Render the sheet's linework without a paper frame, for drawing exports.
pub fn technical_preview(document: &Value, view: &str, resources: &Resources) -> CoreResult<Value> {
    let mut style = Style::default();
    style.technical = true;
    style.switchable_labels = true;
    preview_inner(document, view, resources, None, style)
}

/// Render technical linework and any selected fabrication readings without a paper frame.
pub fn technical_preview_with_readings(
    document: &Value,
    view: &str,
    resources: &Resources,
    language: &str,
    readings: &Value,
) -> CoreResult<Value> {
    let mut style = Style::default();
    style.technical = true;
    style.switchable_labels = true;
    style.language = drawing_language(Some(&json!(language)))?;
    style.builder_readings = builder_readings::Selection::read(Some(readings))?;
    preview_inner(document, view, resources, None, style)
}

fn drawing_language(value: Option<&Value>) -> CoreResult<Language> {
    match value {
        None => Ok(Language::It),
        Some(value) if value == "it" => Ok(Language::It),
        Some(value) if value == "en" => Ok(Language::En),
        Some(value) if value == "de" => Ok(Language::De),
        Some(value) if value == "es" => Ok(Language::Es),
        Some(value) if value == "fr" => Ok(Language::Fr),
        Some(value) if value == "pt" => Ok(Language::Pt),
        _ => Err(CoreError::new(
            "validation_error",
            "/payload/language",
            "Expected it, en, de, es, fr or pt",
        )),
    }
}

/// Render localized drawing labels without modifying document data or geometry.
pub fn preview_in_language(
    document: &Value,
    view: &str,
    resources: &Resources,
    language: Option<&Value>,
    chainline: Option<PlanChainline>,
) -> CoreResult<Value> {
    if chainline.is_some() && view != "top" {
        return Err(CoreError::new(
            "validation_error",
            "/payload/chainline",
            "Chainline dimensions require the top view",
        ));
    }
    let mut style = Style::default();
    style.language = drawing_language(language)?;
    style.chainline = chainline;
    preview_inner(document, view, resources, None, style)
}

pub fn dxf_source(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    dxf_source_inner(payload, resources, None)
}

/// Supply editable model-space linework for the technical drawing DXF.
pub fn technical_dxf_source(
    payload: &Value,
    resources: &Resources,
    centerlines: bool,
) -> CoreResult<Value> {
    dxf_source_inner(payload, resources, Some(centerlines))
}

fn dxf_source_inner(
    payload: &Value,
    resources: &Resources,
    technical_centerlines: Option<bool>,
) -> CoreResult<Value> {
    if payload.as_object().is_none_or(|fields| {
        fields.keys().any(|key| {
            !(["document", "view", "language", "components", "revision"].contains(&key.as_str())
                || (technical_centerlines.is_some() && key == "builder_readings"))
        })
    }) {
        return Err(CoreError::new(
            "validation_error",
            "/payload",
            "Expected document, view and optional language",
        ));
    }
    let document = payload
        .get("document")
        .ok_or_else(|| CoreError::new("validation_error", "/payload/document", "Field required"))?;
    let view = payload
        .get("view")
        .map_or(Some("side"), Value::as_str)
        .ok_or_else(|| CoreError::new("validation_error", "/payload/view", "Expected string"))?;
    let mut style = Style::default();
    style.scale = Some(1);
    style.technical = technical_centerlines.is_some();
    style.legacy_dxf_text = technical_centerlines.is_none();
    style.centerlines = technical_centerlines.unwrap_or_default();
    style.language = drawing_language(payload.get("language"))?;
    style.builder_readings = builder_readings::Selection::read(payload.get("builder_readings"))?;
    let mut source = preview_inner(document, view, resources, None, style)?;
    if let Some(components) = payload.get("components") {
        source["svg"] = json!(component_export::filter_svg(
            source["svg"].as_str().unwrap(),
            components
        )?);
    }
    let revision = match payload.get("revision") {
        Some(value) => sheet::revision_field(value, "/payload/revision")?,
        None => sheet::document_revision(&source["document"]),
    };
    Ok(json!({"svg":source["svg"].take(),"view":view,"revision":revision}))
}

pub fn preview_with_chainline(
    document: &Value,
    view: &str,
    resources: &Resources,
    chainline: PlanChainline,
) -> CoreResult<Value> {
    preview_in_language(document, view, resources, None, Some(chainline))
}

struct SolvedDrawing {
    doc: Value,
    resolved: Option<Value>,
    effective: Value,
    spec: FrameSpec,
    geometry: Value,
}

fn solve_drawing(document: &Value, resources: &Resources) -> CoreResult<SolvedDrawing> {
    if document["special_frame"].is_object() {
        return Err(CoreError::validation("Use the applied special frame SVG or its family study exports; this tool supports only ordinary frame geometry"));
    }

    let is_assembly = document.get("assembly_version").is_some();
    let doc = if is_assembly {
        assembly::normalize(document)?
    } else {
        documents::load_document(document)?
    };
    let resolved = if is_assembly {
        Some(assembly::solve(&doc, resources)?)
    } else {
        None
    };
    let effective = if is_assembly {
        assembly::effective_geometry(&doc)?
    } else {
        doc["geometry"].clone()
    };
    let spec = frame_spec(&effective)?;
    let geometry = if let Some(r) = &resolved {
        r["geometry"].clone()
    } else {
        geometry::solve(&spec, resources)?
    };
    Ok(SolvedDrawing {
        doc,
        resolved,
        effective,
        spec,
        geometry,
    })
}

fn preview_inner(
    document: &Value,
    view: &str,
    resources: &Resources,
    sheet: Option<&sheet::Settings>,
    style: Style,
) -> CoreResult<Value> {
    if document["special_frame"].is_object() {
        if view != "side" || sheet.is_some() {
            return Err(CoreError::validation("Applied tandem and long-john projects currently support the side SVG view; use the family study for other exports"));
        }
        let normalized = documents::load_document(document)?;
        let resolved = bikecraft_core::special_frames::resolve(&normalized, resources)?;
        let base = bikecraft_core::special_frames::bare(&normalized);
        let mut preview = preview_inner(&base, view, resources, None, style)?;
        let (svg, metrics) = special::svg(&normalized, &resolved, style)?;
        preview["document"] = normalized;
        preview["svg"] = json!(svg);
        preview["special_frame"] = resolved;
        // The family SVG replaces the reference drawing in this document format.
        preview["tube_editor"] = json!({});
        preview["drawing_nodes"] = json!({});
        preview["drawing"] = Value::Null;
        preview["metrics"] = metrics;
        preview["project_review"] = project_review(&preview, None);
        preview["reference_frame_controls"] = json!(true);
        component_edit::special_parts(&mut preview);
        preview["editable_parts"]["seat_tube"] = json!({
            "nodes":[], "primary":[{"key":"seat_joint_inset","value":base["geometry"]["seat_joint_inset"]}],
            "context":[], "destination":{"panel":"tubes","field":"field-seat_joint_inset"}
        });
        return Ok(preview);
    }
    let SolvedDrawing {
        doc,
        resolved,
        effective,
        spec,
        geometry,
    } = solve_drawing(document, resources)?;
    let frame = if resolved.is_some() {
        &doc["frame"]
    } else {
        &doc
    };
    let sa = spec.seat_angle.to_radians();
    let [sx, _, sz] = if spec.has_top_tube() {
        p(&geometry["tubes"]["top_tube"]["start"])
    } else {
        p(&geometry["points"]["top_seat_joint"])
    };
    let [jx, _, jz] = p(&geometry["points"]["top_head_joint"]);
    let front = p(&geometry["points"]["front_axle"]);
    let rear = p(&geometry["points"]["rear_axle"]);
    let rf = spec.front_bsd / 2. + spec.front_tire_height;
    let rr = spec.rear_bsd / 2. + spec.rear_tire_height;
    let theta = ((rf - rr) / (front[0] - rear[0]).hypot(front[2] - rear[2])).asin()
        - (front[2] - rear[2]).atan2(front[0] - rear[0]);
    let height = rr - (rear[0] * theta.sin() + spec.bb_drop * theta.cos());
    let rear_gap = bikecraft_core::rear_gap::measure(&spec);
    let mut controls = json!({"rear_wheel_gap":rear_gap["rear_wheel_gap_mm"],"rear_wheel_gap_detail":rear_gap,"reach":spec.reach,"stack":spec.stack,"effective_top_tube":spec.reach+spec.stack/sa.tan(),"top_tube_angle":(jz-sz).atan2(jx-sx).to_degrees(),"front_center":front[0],"head_length":spec.head_length,"chainstay":spec.chainstay,"rear_horizontal":(spec.chainstay*spec.chainstay-spec.bb_drop*spec.bb_drop).sqrt(),"bb_drop":spec.bb_drop,"bb_height":height});
    controls["rear_axle_to_seat_tube"] =
        json!(bikecraft_core::projects::rear_axle_to_seat_tube(&spec));
    if let Some(height) = resolved
        .as_ref()
        .and_then(|r| r["ground"].get("pedal_axle_height_mm"))
    {
        controls["pedal_axle_height"] = height.clone();
    }
    let suspension_active = doc["front_end"]["suspension"].is_object();
    if suspension_active {
        // Keep the editable dimensions aligned with the frame solver at full extension.
        let mut nominal = effective.clone();
        nominal["fork_length"] = frame["geometry"]["fork_length"].clone();
        let nominal_height = bikecraft_core::projects::bb_height(&nominal)?;
        controls["bb_height"] = json!(nominal_height);
        controls["front_center"] = json!(bikecraft_core::projects::axle(&nominal)?.0);
        if let Some(crank) = doc["drivetrain"]["crank_length_mm"].as_f64() {
            controls["pedal_axle_height"] = json!(nominal_height - crank);
        }
    }
    let pose = bikecraft_core::ground::GroundPose::for_geometry(&geometry);
    let nodes = direct_edit::nodes(&doc, &spec, &geometry, view)?;
    let mut tube_editor = tube_editor::guides(&spec, &geometry, &effective, view);

    let plane_pose = stay_plane::family(view).map(|family| stay_plane::pose(&geometry, family));
    let plane_scene = plane_pose.map(|plane| {
        let mut components = resolved.clone();
        if let Some(assembly) = &mut components {
            plane.components(assembly);
        }
        (plane.geometry_in_axes(geometry.clone()), components)
    });
    let mut placed_assembly = resolved.clone();
    if let Some(assembly) = &mut placed_assembly {
        pose.components(assembly);
    }
    let local_assembly = resolved;
    let resolved = placed_assembly;
    let wheels = resolved.as_ref().map(|r| &r["wheels"]);
    let front_end = resolved
        .as_ref()
        .map(|r| &r["front_end"])
        .filter(|v| !v.is_null());
    if let Some(front) = local_assembly
        .as_ref()
        .and_then(|r| r.get("front_end"))
        .filter(|v| !v.is_null())
    {
        let bar = &front["datums"]["handlebar_center"];
        controls["handlebar_x"] = bar[0].clone();
        controls["handlebar_z"] = bar[2].clone();
        let (distance, angle) =
            bikecraft_core::frontend::hand_polar(p(&front["datums"]["hand_left"]));
        controls["bb_to_hands"] = json!(distance);
        controls["bb_to_hands_angle"] = json!(angle);
    }
    let seating = resolved
        .as_ref()
        .map(|r| &r["seating"])
        .filter(|v| !v.is_null());
    if let (Some(front), Some(seat)) = (front_end, seating) {
        let (bb, saddle) = bikecraft_core::frontend::handlebar_distances(
            p(&front["datums"]["handlebar_center"]),
            p(&seat["datums"]["extended_saddle_reference"]),
        );
        controls["bb_to_handlebar"] = json!(bb);
        controls["saddle_to_handlebar"] = json!(saddle);
    }
    let drivetrain = resolved
        .as_ref()
        .map(|r| &r["drivetrain"])
        .filter(|v| !v.is_null());
    if style.chainline.is_some() && drivetrain.is_none() {
        return Err(CoreError::new(
            "validation_error",
            "/payload/chainline",
            "Chainline dimensions require a mounted drivetrain",
        ));
    }
    let brakes = resolved
        .as_ref()
        .and_then(|r| r.get("brakes"))
        .filter(|v| !v.is_null());
    let accessories = resolved.as_ref().and_then(|r| r.get("accessories"));
    let fenders = resolved.as_ref().and_then(|r| r.get("fenders"));
    let pump = resolved.as_ref().and_then(|r| r.get("pump"));
    let rack = resolved.as_ref().and_then(|r| r.get("rack"));
    let cables = resolved.as_ref().and_then(|r| r.get("cables"));
    let cargo = resolved.as_ref().and_then(|r| r.get("cargo"));
    let rows = if view == "side" {
        frame
            .get("drawing_annotations")
            .map(bikecraft_core::annotations::read)
            .transpose()?
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let uses_appearance = sheet.is_none() && !style.technical && !style.overlay;
    let look = if uses_appearance {
        frame
            .get("appearance")
            .map(bikecraft_core::appearance::read)
            .transpose()?
            .unwrap_or_default()
    } else {
        Appearance::default()
    };
    let mut marks = if uses_appearance && view == "side" {
        look.resolve_marks(&geometry, &spec)?
    } else {
        Vec::new()
    };
    for mark in &mut marks {
        mark.origin = pose.place(mark.origin);
        mark.tangent = pose.place(mark.tangent);
    }
    let rider = if doc["rider"].is_object() {
        Some(bikecraft_core::rider_study(
            &doc, None, None, None, resources,
        )?)
    } else {
        None
    };
    // A frame without features still shows its sealed tubes and proposed vents (#229).
    let venting = bikecraft_core::venting_report(
        &spec,
        &geometry,
        resolved.as_ref().unwrap_or(&Value::Null),
        &doc["cables"],
        resources,
    );
    let copes = (view == "side" && (sheet.is_some() || style.technical))
        .then(|| Copes::resolve(&spec, &geometry, pose));
    #[cfg_attr(target_family = "wasm", allow(unused_mut))]
    let mut geometry = pose.geometry(geometry);
    // #234: each fillet's outline and radius in the side view (native builds, Q170).
    #[cfg(not(target_family = "wasm"))]
    if view == "side" && spec.joining.is_some() {
        geometry["joint_fillets"] = joint_fillets::outlines(&spec, resources, pose);
    }
    let draw = |style: Style| {
        let mut layer = if view == "side" {
            annotations::build(
                if style.overlay { &[] } else { &rows },
                &geometry,
                resolved.as_ref(),
                style,
            )
        } else {
            annotations::Layer::new(style)
        };
        if view == "side" {
            builder_readings::side(&mut layer, &spec, &geometry, wheels, style);
        } else if let Some((family, plane)) = stay_plane::family(view).zip(plane_pose) {
            builder_readings::clearances(&mut layer, &geometry, family, plane, style);
        }
        if view == "side" {
            if let Some(report) = &rider {
                component_edit::draw_rider(&mut layer, report);
            }
        }
        if style.interactive() {
            // A free joint need not have incident tubes yet. It must still be
            // visible on first fit, even outside the extent of the material.
            for (id, node) in nodes.as_object().into_iter().flatten() {
                if id.starts_with("joint:") {
                    layer.include([n(&node["xy"][0]), n(&node["xy"][1])]);
                }
            }
        }
        let component = |key: &str, ground| match &plane_scene {
            Some((_, scene)) => scene
                .as_ref()
                .and_then(|a| a.get(key))
                .filter(|v| !v.is_null()),
            None => ground,
        };
        let result = render(
            &spec,
            plane_scene.as_ref().map_or(&geometry, |(g, _)| g),
            component("wheels", wheels),
            component("front_end", front_end),
            component("seating", seating),
            [
                component("drivetrain", drivetrain),
                component("brakes", brakes),
                component("accessories", accessories),
                component("fenders", fenders),
                component("pump", pump),
                component("rack", rack),
                component("cables", cables),
                component("cargo", cargo),
            ],
            (view, &mut layer, style, &look, &marks, copes.as_ref()),
        )?;
        Ok((result, layer.data))
    };
    if let Some(settings) = sheet {
        // #236: the side view of a project that sets joining lists its joints.
        let joints = if view == "side" && spec.joining.is_some() {
            bikecraft_core::joining::resolve(&spec, resources)
        } else {
            Vec::new()
        };
        return sheet::compose(&doc, &spec, view, settings, &joints, draw);
    }
    let (Drawing { svg, .. }, drawing) = draw(style)?;
    let mut metrics = geometry["ground_metrics"].clone();
    let fields = metrics.as_object_mut().expect("ground metrics object");
    fields.insert(
        "wheelbase".into(),
        geometry["ground_metrics"]["wheelbase_mm"].clone(),
    );
    fields.insert("pitch".into(), geometry["ground_pitch_deg"].clone());
    if suspension_active {
        fields.insert("front_center_frame_mm".into(), json!(front[0]));
    }
    fields.insert(
        "seat_id".into(),
        if geometry["tubing"]["seat_tube"].is_null() {
            json!(spec.seat_od - 2. * spec.seat_wall)
        } else {
            Value::Null
        },
    );
    let mut result = json!({"drawing":drawing,"document":doc,"controls":controls,"constraints":frame["constraints"],"effective_geometry":effective,"svg":svg,"ground":resolved.as_ref().map(|r|&r["ground"]),"front_end":front_end,"front_hub_fit":resolved.as_ref().map(|r|&r["front_hub_fit"]).unwrap_or(&json!("not_evaluated")),"seating":seating,"drivetrain":drivetrain,"brakes":brakes,"accessories":accessories,"fenders":fenders,"pump":pump,"rack":rack,"cables":cables,"venting":venting,"cargo":cargo,"tubing":geometry.get("tubing"),"rear_triangle":geometry.get("rear_triangle"),"seat_slot":geometry.get("seat_slot"),"gussets":geometry.get("gussets"),"mass_properties":resolved.as_ref().map(|r|&r["mass_properties"]).filter(|v|!v.is_null()),"metrics":metrics});
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        if let Some(sleeve) = geometry.get(key) {
            result[key] = sleeve.clone();
        }
    }
    result["tube_details"] = tube_details::details(&spec, &geometry);
    result["editable_parts"] = editable_parts::index(&doc, &nodes);
    if tube_editor["hosts"].is_object() {
        let mut removal = json!({});
        for id in result["tube_details"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(id, _)| id)
        {
            removal[id] = tube_editor::removal(&doc, id);
        }
        tube_editor["removal"] = removal;
    }
    result["tube_editor"] = tube_editor;

    // Per-side state of both stay families and the brake gap of each stay
    // (#136/#137): the cards read them in every view.
    if let Ok(rear) = serde_json::from_value::<bikecraft_core::rear_triangle::RearTriangle>(
        effective["rear_triangle"].clone(),
    ) {
        result["stay_sides"] = rear.sides_report();
    }
    if let Some(stays) = geometry.get("rear_triangle") {
        result["stay_brake_clearance"] = bikecraft_core::rear_clearance::stay_brake(
            stays,
            brakes,
            &["chain_drive", "chain_left", "seat_drive", "seat_left"],
        );
    }
    if let Some(family) = stay_plane::family(view) {
        let rear = &effective["rear_triangle"];
        result[format!("{family}_bends_matched")] = json!(stay_plane::matched(rear, family));
        let (plane, _) = plane_scene.as_ref().unwrap();
        result[format!("{family}_out_of_plane")] = json!(stay_plane::out_of_plane(plane, family));
        if family == "seat" {
            let stays = geometry
                .get("rear_triangle")
                .or_else(|| geometry.get("proxy_seat_stays"));
            result["seat_brake_clearance"] =
                bikecraft_core::rear_clearance::seat_brake(stays.unwrap_or(&Value::Null), brakes);
        }
    }
    if let Some(stays) = geometry.get("proxy_seat_stays") {
        result["proxy_seat_stays"] = stays.clone();
    }
    result["drawing_nodes"] = nodes;
    result["ground_points"] = geometry["points"].clone();
    if let Some(seat) = local_assembly
        .as_ref()
        .and_then(|a| a["seating"]["datums"].as_object())
    {
        let mut setup = json!({});
        for key in [
            "extended_saddle_reference",
            "extended_clamp",
            "seat_axis_origin",
            "seat_axis",
        ] {
            setup[key] = seat[key].clone();
        }
        result["seating_setup_datums"] = setup;
    }
    result["ground_controls"] =
        bikecraft_core::ground::controls(&spec, &geometry, resolved.as_ref());
    if let Some(report) = &rider {
        if view == "side" {
            if let Some(shoulder) = component_edit::rider_point(&report["pose"]["shoulder_xz_mm"]) {
                result["rider_shoulder"] = json!(shoulder);
            }
        }
        result["rider_drawing"] = json!({
            "status": report["status"],
            "missing": report.get("missing").cloned().unwrap_or_else(|| json!([])),
            "avatar_basis": report["avatar_source"]["basis"],
            "view_supported": view == "side",
        });
    }
    let component_projection = plane_pose
        .map(|plane| bikecraft_core::ground::GroundPose::from_pitch(plane.pitch - pose.pitch));
    component_edit::handles(&mut result, view, component_projection);
    if view == "side" {
        side_dimensions::annotate(&mut result, &geometry, spec.bb_width);
    }
    result["project_review"] = project_review(&result, local_assembly.as_ref());
    Ok(result)
}

fn project_review(preview: &Value, assembly: Option<&Value>) -> Value {
    let mut findings = Vec::new();
    if preview["front_hub_fit"] == "matched_old_only" {
        findings.push(json!({"kind":"fork_axle_diameter_missing"}));
    }
    if let Some(sides) = preview["fenders"]["sides"].as_object() {
        for (side, fender) in sides {
            if fender["shell_clearance"]["status"] == "overlap" {
                // Signed radial clearance at the crown: negative when the shell's
                // inner radius sits inside the tyre (the gap), otherwise the
                // sides (inner width or lip depth) cut into the tyre.
                let crown = fender["crown_clearance_mm"].as_f64();
                let cause = if crown.is_some_and(|value| value >= 0.) {
                    "profile"
                } else {
                    "gap"
                };
                findings.push(json!({"kind":"fender_tire_overlap","subject":side,
                    "crown_clearance_mm":crown,"cause":cause}));
            }
        }
    }
    if preview["rack"]["clearance"]
        .as_object()
        .is_some_and(|rows| rows.values().any(|row| row["status"] == "overlap"))
    {
        findings.push(json!({"kind":"rack_overlap"}));
    }
    for subject in ["frame_bag", "rack_load", "pannier_left", "pannier_right"] {
        if preview["cargo"][subject]["clearance"]
            .as_object()
            .is_some_and(|rows| rows.values().any(|row| row["status"] == "overlap"))
        {
            findings.push(json!({"kind":"cargo_overlap","subject":subject}));
        }
    }
    if let Some(mounts) = preview["accessories"]["mounts"].as_array() {
        for mount in mounts
            .iter()
            .filter(|mount| mount["equipment_status"] == "incompatible")
        {
            let kind = if mount["bosses"]
                .as_array()
                .is_some_and(|bosses| bosses.len() < 2)
            {
                "cage_boss_count"
            } else {
                "cage_boss_misalignment"
            };
            findings.push(json!({"kind":kind,"subject":mount["id"]}));
        }
    }
    if let Some(rows) = preview["rear_triangle"]["clearance"]["rows"].as_array() {
        let mut affected = Vec::new();
        for row in rows.iter().filter(|row| row["status"] == "overlap") {
            let stay = row["stay_id"].as_str().unwrap_or_default();
            let target = row["target_kind"].as_str().unwrap_or_default();
            let is_stay = matches!(
                stay,
                "chain_left" | "chain_drive" | "seat_left" | "seat_drive"
            );
            let kind = match target {
                "tire" if is_stay || matches!(stay, "chain_bridge" | "seat_bridge") => {
                    "rear_member_tire_overlap"
                }
                "chainring_pitch_proxy"
                | "crank_proxy"
                | "crank_sweep"
                | "sprocket_outer_envelope"
                | "chainring_bolt_sweep"
                    if is_stay =>
                {
                    "stay_drivetrain_overlap"
                }
                _ => continue,
            };
            if !affected.contains(&(kind, stay)) {
                affected.push((kind, stay));
                findings.push(json!({"kind":kind,"subject":stay}));
            }
        }
    }
    let gap = &preview["controls"]["rear_wheel_gap_detail"];
    if let Some(body @ ("seat_tube" | "bb_shell")) = gap["limiting_body"].as_str() {
        let error_bound = gap["outline_error_bound_mm"].as_f64().unwrap_or(0.);
        if gap["rear_wheel_gap_mm"]
            .as_f64()
            .is_some_and(|gap| gap < -error_bound)
        {
            findings.push(json!({"kind":"rear_wheel_side_overlap","subject":body}));
        }
    }
    let metrics = &preview["metrics"];
    if let Some(drop) = metrics["bb_drop_mm"].as_f64().filter(|&drop| drop < 0.) {
        findings.push(json!({"kind":"negative_bb_drop","severity":"advisory","value_mm":drop}));
    }
    // Broad screening limits for conventional bikes. Handling requirements
    // vary with riding discipline and the rest of the steering geometry.
    let trail_band = 25. ..=130.;
    if let Some(trail) = metrics["trail_mm"]
        .as_f64()
        .filter(|trail| !trail_band.contains(trail))
    {
        findings.push(
            json!({"kind":"unusual_trail","severity":"advisory","value_mm":trail,
            "lower_mm":trail_band.start(),"upper_mm":trail_band.end()}),
        );
    }
    if let Some(angle) =
        assembly.and_then(|solved| bikecraft_core::first_toe_overlap(solved).ok().flatten())
    {
        findings.push(json!({"kind":"toe_overlap","severity":"advisory","angle_deg":angle}));
    }
    json!({"scope":"nominal_study_model","findings":findings})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_review_flags_confirmed_toe_overlap_at_a_sampled_turn() {
        let preview = json!({"metrics":{"trail_mm":60.,"bb_drop_mm":70.}});
        let angle = 15_f64.to_radians();
        let mut assembly = json!({
            "geometry":{"points":{"head_top":[0.,0.,0.]},"steering_axis":[0.,0.,1.]},
            "wheels":{"front":{"center_mm":[0.,0.,0.],
                "profiles":{"tire":[[-5.,95.],[5.,95.],[5.,105.],[-5.,105.]]}}},
            "drivetrain":{"primitives":[{"id":"shoe_left",
                "origin_mm":[100. * angle.cos(),100. * angle.sin(),0.],
                "x_axis":[1.,0.,0.],"y_axis":[0.,1.,0.],"z_axis":[0.,0.,1.],
                "outline_mm":[[-1.,-1.],[1.,-1.],[1.,1.],[-1.,1.]],"height_mm":2.}]}
        });
        assert_eq!(
            project_review(&preview, Some(&assembly))["findings"],
            json!([{"kind":"toe_overlap","severity":"advisory","angle_deg":15.}]),
        );
        assembly["drivetrain"]["primitives"][0]["origin_mm"] = json!([200., 0., 0.]);
        assert_eq!(
            project_review(&preview, Some(&assembly))["findings"],
            json!([])
        );
        assembly["drivetrain"]["primitives"] = json!([]);
        assert_eq!(
            project_review(&preview, Some(&assembly))["findings"],
            json!([])
        );
    }

    fn resources() -> Resources {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }
    #[test]
    fn a_given_revision_is_printed_on_the_sheet_and_the_dxf() {
        // #256: a sheet of an annotated copy names the project's own revision.
        let resources = resources();
        let document = bikecraft_core::projects::new("blank", Some("Copy"), &resources).unwrap();
        let given = "ab".repeat(32);
        let sheet = |revision: Option<&str>| {
            let mut payload = json!({"document": document, "view": "side"});
            if let Some(revision) = revision {
                payload["revision"] = json!(revision);
            }
            sheet::from_payload(&payload, &resources)
        };
        assert_eq!(
            sheet(None).unwrap()["sheet"]["revision"],
            crate::json::revision(&document)
        );
        let printed = sheet(Some(&given)).unwrap();
        assert_eq!(printed["sheet"]["revision"], given.as_str());
        assert!(printed["svg"].as_str().unwrap().contains(&given[..12]));
        assert_eq!(sheet(Some("ABC")).unwrap_err().path, "/payload/revision");
        let payload = json!({"document": document, "view": "side", "revision": given});
        let dxf = technical_dxf_source(&payload, &resources, true).unwrap();
        assert_eq!(dxf["revision"], given.as_str());
    }

    #[test]
    fn the_side_sheet_lists_the_joints_of_a_project_that_sets_joining() {
        // #236: one row per resolved joint, with its method, gap, radius and socket.
        let resources = resources();
        let mut document = bikecraft_core::projects::new("road", None, &resources).unwrap();
        let sheet = |document: &Value, view: &str| {
            let payload =
                json!({"document": document, "view": view, "settings": {"language": "en"}});
            sheet::from_payload(&payload, &resources).unwrap()["svg"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let plain = sheet(&document, "side");
        assert!(!plain.contains("joint-table"));
        let geometry = if document["frame"].is_object() {
            &mut document["frame"]["geometry"]
        } else {
            &mut document["geometry"]
        };
        geometry["joining"] = json!({"default": {"method": "tig", "gap_mm": 0.1},
            "joints": {"top_head": {"method": "fillet_brazed", "fillet_radius_mm": 8},
                       "down_head": {"method": "lugged_brazed", "socket_depth_mm": 22}}});
        let svg = sheet(&document, "side");
        let table = &svg[svg.find("<g id=\"joint-table\"").unwrap()..];
        let table = &table[..table.find("</g>").unwrap()];
        let texts: Vec<&str> = table
            .split("<text ")
            .skip(1)
            .map(|t| &t[t.find('>').unwrap() + 1..t.find("</text>").unwrap()])
            .collect();
        assert_eq!(
            texts.chunks(5).collect::<Vec<_>>(),
            [
                ["Joints", "Method", "Gap", "r", "Socket"],
                ["Seat tube → bottom bracket", "TIG", "0.1", "2", "—"],
                ["Top tube → head tube", "Fillet brazing", "0", "8", "—"],
                ["Top tube → seat tube", "TIG", "0.1", "2", "—"],
                ["Down tube → head tube", "Lugged brazing", "0.05", "—", "22"],
                ["Down tube → bottom bracket and seat tube", "TIG", "0.1", "2", "—"],
            ]
        );
        // The other views keep the whole sheet for the drawing.
        assert!(!sheet(&document, "top").contains("joint-table"));
        // #234 (native builds): the side view outlines each modelled fillet
        // above and below its joint, with its radius; a lugged joint has none.
        #[cfg(not(target_family = "wasm"))]
        {
            assert!(!plain.contains("joint_fillets"));
            let part = &svg[svg.find(r#"data-view-part="joint_fillets""#).unwrap()..];
            let head = &part[part.find(r#"data-joint-fillet="top_head""#).unwrap()..];
            let head = &head[..head.find("</g>").unwrap()];
            assert_eq!(head.matches("<polygon ").count(), 2, "{head}");
            assert!(head.contains(">R 8"), "{head}");
            assert!(!part.contains(r#"data-joint-fillet="down_head""#));
        }
    }

    #[test]
    fn preview_uses_geometry_and_escapes_name() {
        let resources = resources();
        let document =
            bikecraft_core::projects::new("blank", Some("<bike & rider>"), &resources).unwrap();
        let result = preview(&document, "side", &resources).unwrap();
        let svg = result["svg"].as_str().unwrap();
        assert!(svg.contains("&lt;bike &amp; rider&gt;"));
        assert!(svg.contains("data-drag=\"head\""));
        assert!(svg.contains("data-drag=\"rear\""));
        assert!(
            (n(&result["controls"]["effective_top_tube"])
                - (390. + 580. / 73f64.to_radians().tan()))
            .abs()
                < 1e-9
        );
        assert!((n(&result["metrics"]["seat_id"]) - 27.).abs() < 1e-9);
        assert!(preview(&document, "cockpit", &resources).is_err());
    }
    #[test]
    fn centerlines_follow_the_same_projection_in_preview_and_sheet() {
        let resources = resources();
        let document = bikecraft_core::projects::new("blank", None, &resources).unwrap();
        let axis = r#"data-tube-centerline="" aria-hidden="true" pointer-events="none""#;
        for view in ["side", "top", "seat_plan"] {
            let result = preview(&document, view, &resources).unwrap();
            let count = result["svg"].as_str().unwrap().matches(axis).count();
            assert!(count >= 4, "{view}");
            let render = |enabled| {
                sheet::from_payload(
                    &json!({"document":document,"view":view,"centerlines":enabled}),
                    &resources,
                )
                .unwrap()
            };
            let dashed = render(true);
            let plain = render(false);
            let end_on_bb = usize::from(view == "side") * 2;
            let with_axes = dashed["svg"].as_str().unwrap();
            assert_eq!(with_axes.matches(axis).count(), count + end_on_bb);
            assert!(with_axes
                .contains(r##"stroke="#637d8e" stroke-width="1.6" stroke-dasharray="11 4 2 4""##));
            assert!(!plain["svg"].as_str().unwrap().contains(axis));
            assert_eq!(dashed["sheet"], plain["sheet"]);
        }
    }

    #[test]
    fn plain_sheet_breaks_only_the_host_outline_at_each_cope() {
        let resources = resources();
        let mut document = bikecraft_core::projects::new("road", None, &resources).unwrap();
        document["geometry"]["seat_od"] = json!(38.);
        let sheet = sheet::from_payload(
            &json!({"document":document,"view":"side","builder_readings":[],"centerlines":true}),
            &resources,
        )
        .unwrap();
        let svg = roxmltree::Document::parse(sheet["svg"].as_str().unwrap()).unwrap();
        for (role, gaps) in [
            ("seat_tube", 2),
            ("head_tube", 3),
            ("top_tube", 0),
            ("down_tube", 0),
        ] {
            let group = svg
                .descendants()
                .find(|node| {
                    node.attribute("data-tube")
                        .or(node.attribute("data-view-part"))
                        == Some(role)
                        && node
                            .children()
                            .any(|c| c.has_attribute("data-tube-outline"))
                })
                .unwrap();
            assert!(group
                .children()
                .any(|c| c.has_attribute("data-tube-centerline")));
            let path = group
                .children()
                .find(|c| c.has_attribute("data-tube-outline"))
                .unwrap()
                .attribute("d")
                .unwrap();

            assert_eq!(path.matches('Z').count(), usize::from(gaps == 0), "{role}");
            if gaps > 0 {
                // Pairs of endpoints internal to a continuous line cancel.
                let mut tips = std::collections::BTreeSet::new();
                for line in path.split("M ").skip(1) {
                    let mut points = line.split_whitespace();
                    for tip in [points.next().unwrap(), points.next_back().unwrap()] {
                        if !tips.insert(tip) {
                            tips.remove(tip);
                        }
                    }
                }
                assert_eq!(tips.len(), 2 * gaps, "{role}: {tips:?}");
            }
        }
    }

    #[test]
    fn side_drawing_and_pdf_sheet_follow_both_top_tube_cut_profiles() {
        let resources = resources();
        let mut document = bikecraft_core::projects::new("road", None, &resources).unwrap();
        let svg_text = |result: Value| result["svg"].as_str().unwrap().to_owned();
        let drawing = |doc: &Value| svg_text(technical_preview(doc, "side", &resources).unwrap());
        let outline = |svg: &str, role: &str| {
            let svg = roxmltree::Document::parse(svg).unwrap();
            svg.descendants()
                .find(|node| node.attribute("data-tube") == Some(role))
                .unwrap()
                .children()
                .find(roxmltree::Node::is_element)
                .unwrap()
                .attributes()
                .find(|attribute| matches!(attribute.name(), "d" | "points"))
                .unwrap()
                .value()
                .to_owned()
        };
        let top = |svg: &str| outline(svg, "top_tube");
        let seat = |svg: &str| outline(svg, "seat_tube");
        let seat_plain = seat(&drawing(&document));
        let artistic = top(&svg_text(preview(&document, "side", &resources).unwrap()));
        let plain = top(&drawing(&document));
        document["geometry"]["joining"] = json!({"default":{"method":"tig","gap_mm":0.4}});
        assert_ne!(
            seat_plain,
            seat(&drawing(&document)),
            "the BB cope follows the seat tube gap"
        );
        let gapped = top(&drawing(&document));
        assert_ne!(
            plain, gapped,
            "a wider fit-up gap must retreat from the mating tubes"
        );
        assert_eq!(
            artistic,
            top(&svg_text(preview(&document, "side", &resources).unwrap()))
        );

        let solved = solve_drawing(&document, &resources).unwrap();
        let pose = bikecraft_core::ground::GroundPose::for_geometry(&solved.geometry);
        for id in ["top_seat", "top_head"] {
            let report =
                bikecraft_core::resolved_miter_profile(&solved.spec, &solved.geometry, id).unwrap();
            let origin = project(pose.place(p(&report["source"]["origin_mm"])), true);
            let axis = project(pose.place(p(&report["source"]["inward_axis"])), true);
            let nearest = gapped
                .split_whitespace()
                .filter_map(|token| token.split_once(','))
                .map(|(x, y)| {
                    (x.parse::<f64>().unwrap() - origin.0) * axis.0
                        + (y.parse::<f64>().unwrap() - origin.1) * axis.1
                })
                .reduce(f64::min)
                .unwrap();
            assert!(
                (nearest
                    - report["drawing_outer"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|s| n(&s[0]))
                        .reduce(f64::min)
                        .unwrap())
                .abs()
                    < 0.05,
                "{id}: {nearest}"
            );
        }
        let sheet =
            sheet::from_payload(&json!({"document":document,"view":"side"}), &resources).unwrap();
        assert_eq!(top(sheet["svg"].as_str().unwrap()), gapped);
        let pdf = bikecraft_sheet_pdf::encode(&[bikecraft_sheet_pdf::Sheet {
            svg: sheet["svg"].as_str().unwrap().to_owned(),
            page_mm: [0, 1].map(|i| n(&sheet["sheet"]["page_mm"][i]) as f32),
        }])
        .unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn stay_planes_keep_the_uncoped_bridge_outline() {
        let resources = resources();
        let document: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        let bridge = |view| {
            let drawing = technical_preview(&document, view, &resources).unwrap();
            let svg = roxmltree::Document::parse(drawing["svg"].as_str().unwrap()).unwrap();
            svg.descendants()
                .find(|node| node.attribute("data-rear-part") == Some("seat_bridge"))
                .unwrap()
                .children()
                .find(|node| node.has_attribute("data-tube-outline"))
                .unwrap()
                .attribute("d")
                .unwrap()
                .to_owned()
        };
        let SolvedDrawing { geometry, .. } = solve_drawing(&document, &resources).unwrap();
        let look = Appearance::default();
        let mut style = Style::default();
        style.technical = true;
        for view in ["top", "seat_plan"] {
            let family = stay_plane::family(view).unwrap();
            let placed = stay_plane::pose(&geometry, family).geometry_in_axes(geometry.clone());
            let mut plain = String::new();
            rear_projection(
                &mut plain,
                &placed["rear_triangle"],
                view,
                style,
                &look,
                None,
            );
            assert!(plain.contains(&bridge(view)), "{view}");
        }
    }

    #[test]
    fn swept_tube_outline_drops_internal_section_edges() {
        let sections = vec![
            vec![(0., -5.), (0., 5.)],
            vec![(15., -5.), (15., 5.)],
            vec![(27., 4.), (23., 14.)],
        ];
        let outline = swept_outline(&sections, true);
        assert_eq!(outline.matches("M ").count(), 1);
        assert_eq!(outline.matches(" Z").count(), 1);
    }

    #[test]
    fn technical_stay_planes_have_one_outline_and_centreline_per_stay() {
        let resources = resources();
        let document =
            bikecraft_core::projects::new("metal_aluminium_gravel_m", None, &resources).unwrap();
        for view in ["top", "seat_plan"] {
            for show_components in [true, false] {
                let drawing = sheet::from_payload(
                    &json!({"document":document,"view":view,"show_components":show_components}),
                    &resources,
                )
                .unwrap();
                let svg = roxmltree::Document::parse(drawing["svg"].as_str().unwrap()).unwrap();
                for id in ["chain_left", "chain_drive", "seat_left", "seat_drive"] {
                    let stay = svg
                        .descendants()
                        .find(|node| node.attribute("data-rear-part") == Some(id))
                        .unwrap();
                    let mut paths = stay
                        .children()
                        .filter(|n| n.has_attribute("data-tube-outline"));
                    let outline = paths.next().unwrap();
                    assert!(paths.next().is_none(), "{view} {id} has multiple outlines");
                    let path = outline.attribute("d").unwrap();
                    assert_eq!(path.matches("M ").count(), 1, "{view} {id} has seams");
                    assert_eq!(path.matches(" Z").count(), 1, "{view} {id} is open");
                    let mut axes = stay
                        .children()
                        .filter(|n| n.has_attribute("data-tube-centerline"));
                    assert_eq!(
                        axes.next().unwrap().attribute("stroke-dasharray"),
                        Some("11 4 2 4")
                    );
                    assert!(axes.next().is_none(), "{view} {id} has multiple axes");
                }
            }
        }
    }

    #[test]
    fn sheet_geometry_is_identical_for_painted_and_unpainted_projects() {
        let resources = resources();
        let document: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-mounted-assembly-study.json"
        ))
        .unwrap();
        let mut painted = document.clone();
        painted["frame"]["appearance"] = json!({
            "base": "#d62ab5",
            "colors": {"fork": "#f35b19", "chain_stays": "#32de71", "bb_shell": "#127cef"},
            "marks": [{
                "id": "test-decal", "tube": "seat_tube", "station_pct": 50, "offset_mm": 0,
                "size_mm": 24, "rotation_deg": 0, "color": "#e9c61d",
                "art": {"kind": "text", "text": "Painted Mixte"}
            }]
        });
        for view in ["side", "top", "seat_plan", "cockpit"] {
            let render = |project: &Value| {
                sheet::from_payload(&json!({"document":project,"view":view}), &resources).unwrap()
            };
            let plain = render(&document);
            let painted = render(&painted);
            let plain_revision = plain["sheet"]["revision"].as_str().unwrap();
            let painted_revision = painted["sheet"]["revision"].as_str().unwrap();
            let original = plain["svg"].as_str().unwrap();
            let colored = painted["svg"].as_str().unwrap();
            assert_ne!(plain_revision, painted_revision);
            assert_eq!(
                original,
                colored
                    .replace(painted_revision, plain_revision)
                    .replace(&painted_revision[..12], &plain_revision[..12])
            );
            if view != "cockpit" {
                assert!(colored.contains("data-tube-outline"));
                assert!(colored.contains("data-tube-centerline"));
                assert!(colored.contains("data-rear-part=\"chain_left\""));
            }
        }
    }

    #[test]
    fn kickstand_plate_is_drawn_with_its_hole_pair_in_every_rear_view() {
        let resources = resources();
        let mut document: Value = serde_json::from_str(include_str!(
            "../../../examples/mixte-mounted-assembly-study.json"
        ))
        .unwrap();
        let plain =
            sheet::from_payload(&json!({"document":document,"view":"top"}), &resources).unwrap();
        assert!(!plain["svg"].as_str().unwrap().contains("kickstand_plate"));
        document["frame"]["geometry"]["rear_triangle"]["kickstand_plate"] =
            serde_json::from_str(bikecraft_core::kickstand_plate::DEFAULT_JSON).unwrap();
        for view in ["side", "top", "seat_plan"] {
            let sheet =
                sheet::from_payload(&json!({"document":document,"view":view}), &resources).unwrap();
            let svg = sheet["svg"].as_str().unwrap();
            let start = svg
                .find(r#"<g data-rear-part="kickstand_plate">"#)
                .unwrap_or_else(|| panic!("{view}: no kickstand plate"));
            let markup = &svg[start..start + svg[start..].find("</g>").unwrap()];
            assert_eq!(markup.matches("data-kickstand-hole").count(), 2, "{view}");
            // Seen from above, both holes are cut out of the outline: three contours.
            let contours = markup
                .split(" d=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap();
            let expected = if view == "side" { 1 } else { 3 };
            assert_eq!(contours.matches('Z').count(), expected, "{view}");
            assert!(markup.contains("<title"), "{view}: titled");
        }
    }

    #[test]
    fn shifter_table_distinguishes_brazing_from_tube_holes() {
        let r = resources();
        let road = bikecraft_core::projects::new("road", None, &r).unwrap();
        let pair = json!({"id":"shift","equipment":"bosses","thread":"M5","trunnions":{},
            "placement":{"reference":"joint","joint":"down_head_joint","offset_mm":-120,"angle_deg":90}});
        let doc = assembly::set_accessories(&road, &[pair], &r).unwrap();
        let drawing = preview_in_language(&doc, "side", &r, Some(&json!("en")), None).unwrap();
        let table = drawing["svg"]
            .as_str()
            .unwrap()
            .split_once("data-hole-table")
            .unwrap()
            .1;
        for text in ["shift · Right", "shift · Left", "90.0°", "-90.0°"] {
            assert!(table.contains(text), "{text}");
        }
        assert_eq!(table.matches("Braze only").count(), 2);
        assert!(!table.contains("Ø5"));
    }

    #[test]
    fn drawing_language_changes_labels_without_changing_project_data() {
        let resources = resources();
        let document =
            bikecraft_core::projects::new("blank", Some("Carro in pianta"), &resources).unwrap();
        let assembly = assembly::add_front_end(&document, &json!({}), &resources).unwrap();
        for (view, italian, english) in [
            ("side", "Profilo del telaio", "Frame side view"),
            ("top", "Piano foderi bassi", "Chainstay plane"),
            ("seat_plan", "Piano foderi alti", "Seatstay plane"),
            ("cockpit", "Cockpit in pianta", "Cockpit plan"),
        ] {
            let mut original = preview(&assembly, view, &resources).unwrap();
            assert_eq!(
                original,
                preview_in_language(&assembly, view, &resources, Some(&json!("it")), None).unwrap()
            );
            let mut translated =
                preview_in_language(&assembly, view, &resources, Some(&json!("en")), None).unwrap();
            let original_svg = original.as_object_mut().unwrap().remove("svg").unwrap();
            let translated_svg = translated.as_object_mut().unwrap().remove("svg").unwrap();
            assert!(original_svg
                .as_str()
                .unwrap()
                .contains(&format!("aria-label=\"{italian}\"")));
            assert!(translated_svg
                .as_str()
                .unwrap()
                .contains(&format!("aria-label=\"{english}\"")));
            assert!(translated_svg
                .as_str()
                .unwrap()
                .contains(" · Carro in pianta</title>"));
            assert_eq!(translated, original);
        }
        let localized = preview_switchable(&assembly, "side", &resources).unwrap();
        let svg = localized["svg"].as_str().unwrap();
        assert!(svg.contains("data-drawing-aria-en=\"Frame side view\""));
        assert!(svg.contains("data-drawing-text-en=\"Frame side view · Carro in pianta\""));
        let dxf = dxf_source(
            &json!({"document": assembly, "view": "cockpit", "language": "en"}),
            &resources,
        )
        .unwrap();
        assert!(dxf["svg"].as_str().unwrap().contains(">Stem reach "));
        assert!(!dxf["svg"].as_str().unwrap().contains("data-drawing-text"));
        let sheet = sheet::from_payload(
            &json!({"document": assembly, "view": "cockpit", "settings": {"language": "en"}}),
            &resources,
        )
        .unwrap();
        assert!(sheet["svg"].as_str().unwrap().contains(">Stem reach "));
        let error = preview_in_language(&assembly, "side", &resources, Some(&json!("xx")), None)
            .unwrap_err();
        assert_eq!(error.path, "/payload/language");
    }
    #[test]
    fn german_presentation_preserves_geometry_and_reports() {
        let resources = resources();
        let document = bikecraft_core::projects::new("road", Some("Referenz"), &resources).unwrap();
        let assembly = assembly::add_front_end(&document, &json!({}), &resources).unwrap();
        for (view, label) in [
            ("side", "Rahmen-Seitenansicht"),
            ("top", "Kettenstrebenebene"),
            ("cockpit", "Cockpit-Draufsicht"),
        ] {
            let mut base = preview(&assembly, view, &resources).unwrap();
            let mut translated =
                preview_in_language(&assembly, view, &resources, Some(&json!("de")), None).unwrap();
            base.as_object_mut().unwrap().remove("svg");
            let svg = translated.as_object_mut().unwrap().remove("svg").unwrap();
            assert!(svg
                .as_str()
                .unwrap()
                .contains(&format!("aria-label=\"{label}\"")));
            assert_eq!(translated, base);
        }
        let svg = preview_switchable(&assembly, "side", &resources).unwrap()["svg"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(svg.contains("data-drawing-aria-de=\"Rahmen-Seitenansicht\""));
        let sheet = sheet::from_payload(
            &json!({"document": assembly, "view":"cockpit", "settings":{"language":"de"}}),
            &resources,
        )
        .unwrap();
        let svg = sheet["svg"].as_str().unwrap();
        assert!(svg.contains("Technische Zeichnung"));
        assert!(svg.contains("50 mm auf dem Blatt"));
        assert!(svg.contains("Vorbau-Reach"));
        assert_eq!(sheet["sheet"]["ruler_mm"], 50);
        let invalid = sheet::from_payload(
            &json!({"document":document, "ui_language":"de", "settings":{"scale":201}}),
            &resources,
        )
        .unwrap_err();
        assert!(invalid.message.contains("Maßstab"));
        let comparison = comparison::from_payload(
            &json!({"current":document, "reference":document, "language":"de"}),
            &resources,
        )
        .unwrap();
        assert!(comparison["svg"]
            .as_str()
            .unwrap()
            .contains("Geometrievergleich"));
        assert!(comparison["deltas"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["label"] == "Tretlagerabsenkung"));
        let animation = steering_animation::from_payload(&json!({"document":document, "from_deg":-30, "to_deg":30, "frame_count":3, "analysis":"front", "language":"de"}), &resources).unwrap();
        assert!(animation["frames"][0]
            .as_str()
            .unwrap()
            .contains("Lenkung -30,0°"));
        let morph = morph::from_payload(
            &json!({"from":document, "to":document, "frame_count":2, "language":"de"}),
            &resources,
        )
        .unwrap();
        assert_eq!(morph["frames"].as_array().unwrap().len(), 2);
        let seated: Value =
            serde_json::from_str(include_str!("../../../examples/gravel-seating.json")).unwrap();
        let rider_bike = assembly::add_drivetrain(&seated, &json!({}), &resources).unwrap();
        let rider_payload = json!({"document":rider_bike, "phase_deg":17.3, "frame_count":3});
        let mut original = rider_animation::from_payload(&rider_payload, &resources).unwrap();
        let mut localized_payload = rider_payload.clone();
        localized_payload["language"] = json!("de");
        let mut localized = rider_animation::from_payload(&localized_payload, &resources).unwrap();
        original.as_object_mut().unwrap().remove("frames");
        let frames = localized.as_object_mut().unwrap().remove("frames").unwrap();
        assert!(frames[0]
            .as_str()
            .unwrap()
            .contains("Rechte Kurbel · 17,3°"));
        assert_eq!(localized, original);
    }
    #[test]
    fn spanish_presentation_preserves_geometry_and_reports() {
        let resources = resources();
        let document = bikecraft_core::projects::new("road", Some("Referenz"), &resources).unwrap();
        let assembly = assembly::add_front_end(&document, &json!({}), &resources).unwrap();
        for (view, label) in [
            ("side", "Vista lateral del cuadro"),
            ("top", "Plano de las vainas"),
            ("cockpit", "Planta del cockpit"),
        ] {
            let mut base = preview(&assembly, view, &resources).unwrap();
            let mut translated =
                preview_in_language(&assembly, view, &resources, Some(&json!("es")), None).unwrap();
            base.as_object_mut().unwrap().remove("svg");
            let svg = translated.as_object_mut().unwrap().remove("svg").unwrap();
            assert!(svg
                .as_str()
                .unwrap()
                .contains(&format!("aria-label=\"{label}\"")));
            assert_eq!(translated, base);
        }
        let svg = preview_switchable(&assembly, "side", &resources).unwrap()["svg"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(svg.contains("data-drawing-aria-es=\"Vista lateral del cuadro\""));
        assert!(svg.contains("data-drawing-text-es=\"Vista lateral del cuadro · Referenz\""));
        let mut annotated = assembly.clone();
        annotated["frame"]["drawing_annotations"] = json!([{
            "id":"note-1", "kind":"note", "label":"Original note", "anchors":[{"kind":"datum", "datum":"bb"}], "offset_mm":15
        }]);
        let annotated_svg = preview_switchable(&annotated, "side", &resources).unwrap()["svg"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(annotated_svg.contains("data-drawing-aria-es=\"Cotas y notas\""));
        assert!(annotated_svg.contains("Original note"));
        let calibration_error =
            comparison::calibration(&json!({"language":"es"}), &resources).unwrap_err();
        assert!(calibration_error.message.contains("tamaño de imagen"));
        let sheet = sheet::from_payload(
            &json!({"document": assembly, "view":"cockpit", "settings":{"language":"es"}}),
            &resources,
        )
        .unwrap();
        let svg = sheet["svg"].as_str().unwrap();
        assert!(svg.contains("Dibujo técnico"));
        assert!(svg.contains("50 mm en la hoja"));
        assert!(svg.contains("Alcance de potencia"));
        assert_eq!(sheet["sheet"]["ruler_mm"], 50);
        let invalid = sheet::from_payload(
            &json!({"document":document, "ui_language":"es", "settings":{"scale":201}}),
            &resources,
        )
        .unwrap_err();
        assert!(invalid.message.contains("escala"));
        let comparison = comparison::from_payload(
            &json!({"current":document, "reference":document, "language":"es"}),
            &resources,
        )
        .unwrap();
        assert!(comparison["svg"]
            .as_str()
            .unwrap()
            .contains("Comparación geométrica"));
        assert!(comparison["deltas"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["label"] == "Caída del pedalier"));
        let animation = steering_animation::from_payload(&json!({"document":document, "from_deg":-30, "to_deg":30, "frame_count":3, "analysis":"front", "language":"es"}), &resources).unwrap();
        assert!(animation["frames"][0]
            .as_str()
            .unwrap()
            .contains("Dirección -30,0°"));
        let morph = morph::from_payload(
            &json!({"from":document, "to":document, "frame_count":2, "language":"es"}),
            &resources,
        )
        .unwrap();
        assert_eq!(morph["frames"].as_array().unwrap().len(), 2);
        let seated: Value =
            serde_json::from_str(include_str!("../../../examples/gravel-seating.json")).unwrap();
        let rider_bike = assembly::add_drivetrain(&seated, &json!({}), &resources).unwrap();
        let rider_payload = json!({"document":rider_bike, "phase_deg":17.3, "frame_count":3});
        let mut original = rider_animation::from_payload(&rider_payload, &resources).unwrap();
        let mut localized_payload = rider_payload.clone();
        localized_payload["language"] = json!("es");
        let mut localized = rider_animation::from_payload(&localized_payload, &resources).unwrap();
        original.as_object_mut().unwrap().remove("frames");
        let frames = localized.as_object_mut().unwrap().remove("frames").unwrap();
        assert!(frames[0]
            .as_str()
            .unwrap()
            .contains("Biela derecha · 17,3°"));
        assert_eq!(localized, original);
    }
    #[test]
    fn french_presentation_preserves_geometry_and_reports() {
        let resources = resources();
        let document = bikecraft_core::projects::new("road", Some("Referenz"), &resources).unwrap();
        let assembly = assembly::add_front_end(&document, &json!({}), &resources).unwrap();
        for (view, label) in [
            ("side", "Vue latérale du cadre"),
            ("top", "Plan des bases"),
            ("cockpit", "Poste de pilotage en plan"),
        ] {
            let mut base = preview(&assembly, view, &resources).unwrap();
            let mut translated =
                preview_in_language(&assembly, view, &resources, Some(&json!("fr")), None).unwrap();
            base.as_object_mut().unwrap().remove("svg");
            let svg = translated.as_object_mut().unwrap().remove("svg").unwrap();
            assert!(svg
                .as_str()
                .unwrap()
                .contains(&format!("aria-label=\"{label}\"")));
            assert_eq!(translated, base);
        }
        let svg = preview_switchable(&assembly, "side", &resources).unwrap()["svg"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(svg.contains("data-drawing-aria-fr=\"Vue latérale du cadre\""));
        assert!(svg.contains("data-drawing-text-fr=\"Vue latérale du cadre · Referenz\""));
        let mut annotated = assembly.clone();
        annotated["frame"]["drawing_annotations"] = json!([{
            "id":"note-1", "kind":"note", "label":"Original note", "anchors":[{"kind":"datum", "datum":"bb"}], "offset_mm":15
        }]);
        let annotated_svg = preview_switchable(&annotated, "side", &resources).unwrap()["svg"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(annotated_svg.contains("data-drawing-aria-fr=\"Cotes et notes\""));
        assert!(annotated_svg.contains("Original note"));
        let calibration_error =
            comparison::calibration(&json!({"language":"fr"}), &resources).unwrap_err();
        assert!(calibration_error.message.contains("dimensions de l’image"));
        let sheet = sheet::from_payload(
            &json!({"document": assembly, "view":"cockpit", "settings":{"language":"fr"}}),
            &resources,
        )
        .unwrap();
        let svg = sheet["svg"].as_str().unwrap();
        assert!(svg.contains("Plan technique"));
        assert!(svg.contains("50 mm sur la feuille"));
        assert!(svg.contains("Avancée potence"));
        assert_eq!(sheet["sheet"]["ruler_mm"], 50);
        let invalid = sheet::from_payload(
            &json!({"document":document, "ui_language":"fr", "settings":{"scale":201}}),
            &resources,
        )
        .unwrap_err();
        assert!(invalid.message.contains("échelle"));
        let comparison = comparison::from_payload(
            &json!({"current":document, "reference":document, "language":"fr"}),
            &resources,
        )
        .unwrap();
        assert!(comparison["svg"]
            .as_str()
            .unwrap()
            .contains("Comparaison géométrique"));
        assert!(comparison["deltas"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["label"] == "Abaissement du pédalier"));
        let animation = steering_animation::from_payload(&json!({"document":document, "from_deg":-30, "to_deg":30, "frame_count":3, "analysis":"front", "language":"fr"}), &resources).unwrap();
        assert!(animation["frames"][0]
            .as_str()
            .unwrap()
            .contains("Direction -30,0°"));
        let morph = morph::from_payload(
            &json!({"from":document, "to":document, "frame_count":2, "language":"fr"}),
            &resources,
        )
        .unwrap();
        assert_eq!(morph["frames"].as_array().unwrap().len(), 2);
        let seated: Value =
            serde_json::from_str(include_str!("../../../examples/gravel-seating.json")).unwrap();
        let rider_bike = assembly::add_drivetrain(&seated, &json!({}), &resources).unwrap();
        let rider_payload = json!({"document":rider_bike, "phase_deg":17.3, "frame_count":3});
        let mut original = rider_animation::from_payload(&rider_payload, &resources).unwrap();
        let mut localized_payload = rider_payload.clone();
        localized_payload["language"] = json!("fr");
        let mut localized = rider_animation::from_payload(&localized_payload, &resources).unwrap();
        original.as_object_mut().unwrap().remove("frames");
        let frames = localized.as_object_mut().unwrap().remove("frames").unwrap();
        assert!(frames[0]
            .as_str()
            .unwrap()
            .contains("Manivelle droite · 17,3°"));
        assert_eq!(localized, original);
    }
    #[test]
    fn portuguese_presentation_preserves_geometry_and_reports() {
        let resources = resources();
        let document = bikecraft_core::projects::new("road", Some("Referenz"), &resources).unwrap();
        let assembly = assembly::add_front_end(&document, &json!({}), &resources).unwrap();
        for (view, label) in [
            ("side", "Vista lateral do quadro"),
            ("top", "Plano das escoras inferiores"),
            ("cockpit", "Vista superior do guiador"),
        ] {
            let mut base = preview(&assembly, view, &resources).unwrap();
            let mut translated =
                preview_in_language(&assembly, view, &resources, Some(&json!("pt")), None).unwrap();
            base.as_object_mut().unwrap().remove("svg");
            let svg = translated.as_object_mut().unwrap().remove("svg").unwrap();
            assert!(svg
                .as_str()
                .unwrap()
                .contains(&format!("aria-label=\"{label}\"")));
            assert_eq!(translated, base);
        }
        let svg = preview_switchable(&assembly, "side", &resources).unwrap()["svg"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(svg.contains("data-drawing-aria-pt=\"Vista lateral do quadro\""));
        assert!(svg.contains("data-drawing-text-pt=\"Vista lateral do quadro · Referenz\""));
        let mut annotated = assembly.clone();
        annotated["frame"]["drawing_annotations"] = json!([{
            "id":"note-1", "kind":"note", "label":"Original note", "anchors":[{"kind":"datum", "datum":"bb"}], "offset_mm":15
        }]);
        let annotated_svg = preview_switchable(&annotated, "side", &resources).unwrap()["svg"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(annotated_svg.contains("data-drawing-aria-pt=\"Cotas e notas\""));
        assert!(annotated_svg.contains("Original note"));
        let calibration_error =
            comparison::calibration(&json!({"language":"pt"}), &resources).unwrap_err();
        assert!(calibration_error.message.contains("dimensões da imagem"));
        let sheet = sheet::from_payload(
            &json!({"document": assembly, "view":"cockpit", "settings":{"language":"pt"}}),
            &resources,
        )
        .unwrap();
        let svg = sheet["svg"].as_str().unwrap();
        assert!(svg.contains("Desenho técnico"));
        assert!(svg.contains("50 mm na folha"));
        assert!(svg.contains("Alcance do avanço"));
        assert_eq!(sheet["sheet"]["ruler_mm"], 50);
        let invalid = sheet::from_payload(
            &json!({"document":document, "ui_language":"pt", "settings":{"scale":201}}),
            &resources,
        )
        .unwrap_err();
        assert!(invalid.message.contains("escala"));
        let comparison = comparison::from_payload(
            &json!({"current":document, "reference":document, "language":"pt"}),
            &resources,
        )
        .unwrap();
        assert!(comparison["svg"]
            .as_str()
            .unwrap()
            .contains("Comparação geométrica"));
        assert!(comparison["deltas"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["label"] == "Descida do pedaleiro"));
        let animation = steering_animation::from_payload(&json!({"document":document, "from_deg":-30, "to_deg":30, "frame_count":3, "analysis":"front", "language":"pt"}), &resources).unwrap();
        assert!(animation["frames"][0]
            .as_str()
            .unwrap()
            .contains("Direção -30,0°"));
        let morph = morph::from_payload(
            &json!({"from":document, "to":document, "frame_count":2, "language":"pt"}),
            &resources,
        )
        .unwrap();
        assert_eq!(morph["frames"].as_array().unwrap().len(), 2);
        let seated: Value =
            serde_json::from_str(include_str!("../../../examples/gravel-seating.json")).unwrap();
        let rider_bike = assembly::add_drivetrain(&seated, &json!({}), &resources).unwrap();
        let rider_payload = json!({"document":rider_bike, "phase_deg":17.3, "frame_count":3});
        let mut original = rider_animation::from_payload(&rider_payload, &resources).unwrap();
        let mut localized_payload = rider_payload.clone();
        localized_payload["language"] = json!("pt");
        let mut localized = rider_animation::from_payload(&localized_payload, &resources).unwrap();
        original.as_object_mut().unwrap().remove("frames");
        let frames = localized.as_object_mut().unwrap().remove("frames").unwrap();
        assert!(frames[0]
            .as_str()
            .unwrap()
            .contains("Braço direito do pedaleiro · 17,3°"));
        assert_eq!(localized, original);
    }
    #[test]
    fn assembly_views_have_component_and_wheel_geometry() {
        let resources = resources();
        let document = bikecraft_core::projects::new("blank", None, &resources).unwrap();
        let assembly = assembly::add_front_end(&document, &json!({}), &resources).unwrap();
        for (view, expected) in [
            ("side", "data-wheel=\"wheel.front\""),
            ("top", "data-wheel=\"wheel.rear\""),
            ("cockpit", "data-component=\"handlebar\""),
        ] {
            let result = preview(&assembly, view, &resources).unwrap();
            assert!(result["svg"].as_str().unwrap().contains(expected));
            assert!(result["ground"].is_object());
            assert!(result["front_end"].is_object());
        }
    }

    #[test]
    fn printed_ports_distinguish_the_drive_clock_from_the_wrap_angle() {
        let resources = resources();
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/cad_features/feature-frame.json"
        ))
        .unwrap();
        doc["cables"]["guides"][0]["placement"]["angle_deg"] = json!(90);
        let stations = [0, 450, 900].map(|s| json!({"s_mm":s,"kind":"rectangular","width_mm":30,"height_mm":40,"wall_mm":1,"corner_radius_mm":0}));
        doc["frame"]["geometry"]["tube_overrides"] =
            json!({"down_tube":{"stock_length_mm":900,"source":"Bench","stations":stations}});
        let drawing = sheet::from_payload(
            &json!({"document":doc,"view":"side","settings":{"language":"en"}}),
            &resources,
        )
        .unwrap();
        let svg = drawing["svg"].as_str().unwrap();
        let (schedule, holes) = svg.split_once("data-hole-table").unwrap();
        let schedule = schedule.split_once("data-cable-schedule").unwrap().1;
        assert!(!svg.contains("NaN"));
        let clock = schedule.split_once("From drive side (°)</text>").unwrap().1;
        // The BB shell runs along the drive axis, so there is no drive-side zero.
        let values: Vec<_> = clock
            .split("</text>")
            .take(3)
            .map(|s| s.rsplit_once('>').unwrap().1)
            .collect();
        assert_eq!(values, ["0.0", "-90.0", "—"]);
        for text in ["From TOP ·", "use for wrap", ">90.0<", ">150.0<", ">drain<"] {
            assert!(holes.contains(text), "{text}");
        }
        let scale = drawing["sheet"]["scale"].as_f64().unwrap();
        let xml = roxmltree::Document::parse(svg).unwrap();
        for key in ["data-cable-schedule", "data-hole-table"] {
            let group = xml.descendants().find(|n| n.has_attribute(key)).unwrap();
            let size = group
                .attribute("font-size")
                .unwrap()
                .parse::<f64>()
                .unwrap();
            assert!(size / scale >= 2.5);
        }
        assert!(holes.contains("bottle · Boss 2"));
        assert_eq!(holes.matches(">Marker<").count(), 2);
        assert!(holes.contains(">CAD cut<"));
    }

    #[test]
    fn stay_schedules_fit_a4_and_keep_the_same_top_angle_on_both_wraps() {
        let r = resources();
        let mut frame: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/rear_miters.json"
        ))
        .unwrap();
        let stays = &mut frame["geometry"]["rear_triangle"]["stays"];
        stays["chain_left"]["bends"] = json!([{"fraction":0.5,"offset_y_mm":15,"radius_mm":150}]);
        stays["chain_drive"]["section"] = json!({"stations":[
            {"from_tip_mm":0,"side_mm":18,"plan_mm":14},
            {"from_tip_mm":450,"side_mm":24,"plan_mm":18}]});
        let port = |host: &str, length| {
            json!({"id":host.replace('_',"-"),"kind":"port","tube":host,
            "length_mm":length,"width_mm":4,"channels":1,"stand_off_mm":0,
            "placement":{"reference":"start","offset_mm":197,"around":"angle","angle_deg":65},
            "tool":{"tilt_along_deg":15,"slot_angle_deg":20}})
        };
        let doc = assembly::set_cables(
            &frame,
            &json!({"guides":[port("chain_left",4),port("chain_drive",9)],"routes":[]}),
            &r,
        )
        .unwrap();
        for language in ["it", "en", "de", "fr", "es", "pt"] {
            let sheet = sheet::from_payload(
                &json!({"document":doc,"settings":{"language":language}}),
                &r,
            )
            .unwrap_or_else(|e| panic!("{language}: {e:?}"));
            let (schedule, holes) = sheet["svg"]
                .as_str()
                .unwrap()
                .split_once("data-hole-table")
                .unwrap();
            let written = |number: &str| {
                let number = if language == "en" {
                    number.to_owned()
                } else {
                    number.replace('.', ",")
                };
                format!(">{number}<")
            };
            assert!(schedule.contains(&written("153.5")) && schedule.contains(&written("156.4")));
            assert_eq!(holes.matches(&written("65.0")).count(), 2);
        }
    }
}
