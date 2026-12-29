//! Lazy diagrams, steering plot, and miter zoom lightbox for SC2-6 and SC2-7.
//! Lives under `forms::panel_diagram::tubes` so `build-web.sh` splits all of it
//! into the deferred WASM chunk (zero startup WASM growth).

use std::borrow::Cow;

use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::widgets;
use egui::{pos2, vec2, Align2, CornerRadius, Id, Key, Modifiers, Rect, Sense, Stroke, StrokeKind, Ui};
use serde_json::Value;

use super::{text, Slot, Spec};
use crate::app::BikeCraftApp;
use crate::form_ui::form_svg;
use crate::forms::Form;
use crate::i18n::{fill, Lang};

pub(crate) fn is_tubes_diagram(id: &str) -> bool {
    matches!(id, "miter_joint" | "miter_joint-wrap" | "cable_overview" | "boss_access" | "cable_steering")
}

/// Format an XML-escaped string for SVG text elements.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// 3D point decoded from a JSON array `[x, svg_y]` (side-view SVG Y-down → frame Z-up) or `[x, y, z]`.
fn pt3(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    match a.len() {
        2 => Some([a[0].as_f64()?, 0.0, -a[1].as_f64()?]),
        3 => Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?]),
        _ => None,
    }
}

fn unit3(a: [f64; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    (n > 1e-9).then_some([d[0] / n, d[1] / n, d[2] / n])
}

fn tube_axis(scene: &Value, role: &str, at_end: bool) -> Option<[f64; 3]> {
    if let Some(segs) = scene["tubing"][role]["path"]["segments"].as_array().filter(|s| !s.is_empty()) {
        let seg = if at_end { segs.last()? } else { segs.first()? };
        if let (Some(a), Some(b)) = (pt3(&seg["start_mm"]), pt3(&seg["end_mm"])) {
            if let Some(u) = unit3(a, b) {
                return Some(u);
            }
        }
    }
    if role == "seat_tube" && scene["tubing"]["seat_tube"].is_null() {
        let g = &scene["effective_geometry"];
        let offset = g["seat_bend_offset"].as_f64().unwrap_or(0.0);
        if offset.abs() > 1e-6 {
            if let (Some(sa_deg), Some(sl), Some(bh)) =
                (g["seat_angle"].as_f64(), g["seat_length"].as_f64(), g["seat_bend_height"].as_f64())
            {
                let sa = sa_deg.to_radians();
                let st = [-sl * sa.cos(), 0.0, sl * sa.sin()];
                let bend = [-bh / sa.tan() + offset, 0.0, bh];
                let (ps, pc) = scene["metrics"]["pitch"].as_f64().unwrap_or(0.0).to_radians().sin_cos();
                let rot = |[x, y, z]: [f64; 3]| [x * pc - z * ps, y, x * ps + z * pc];
                return if at_end { unit3(rot(bend), rot(st)) } else { unit3([0.0, 0.0, 0.0], rot(bend)) };
            }
        }
    }
    if let Some(pts) = scene["editable_parts"][role]["side"]["points"].as_array() {
        if pts.len() >= 2 {
            let (pa, pb) = if at_end { (&pts[pts.len() - 2], &pts[pts.len() - 1]) } else { (&pts[0], &pts[1]) };
            if let (Some(a), Some(b)) = (pt3(pa), pt3(pb)) {
                return unit3(a, b);
            }
        }
    }
    let t = &scene["tubes"][role];
    if let (Some(a), Some(b)) = (pt3(&t["start"]), pt3(&t["end"])) {
        return unit3(a, b);
    }
    let pts = if scene["ground_points"].is_object() { &scene["ground_points"] } else { &scene["points"] };
    match role {
        "seat_tube" => unit3(pt3(&pts["bb"])?, pt3(&pts["seat_top"])?),
        "head_tube" => unit3(pt3(&pts["head_bottom"])?, pt3(&pts["head_top"])?),
        "top_tube" => unit3(
            pt3(&pts["top_tube_seat"]).or_else(|| pt3(&pts["seat_top"]))?,
            pt3(&pts["top_tube_head"]).or_else(|| pt3(&pts["head_top"]))?,
        ),
        "down_tube" => unit3(pt3(&pts["bb"])?, pt3(&pts["down_tube_head"]).or_else(|| pt3(&pts["head_bottom"]))?),
        _ => None,
    }
}

fn stay_axis(scene: &Value, role: &str, at_end: bool) -> Option<[f64; 3]> {
    let segs = scene["rear_triangle"]["stays"][role]["segments"].as_array()?;
    let seg = if at_end { segs.last()? } else { segs.first()? };
    unit3(pt3(&seg["start_mm"])?, pt3(&seg["end_mm"])?)
}

/// Real 3D joint angle in degrees matching `bikecraft-core::miters` (`dot(source, target).abs().acos()`).
pub(in crate::forms) fn joint_angle_deg(scene: &Value, joint: &str) -> Option<f64> {
    let bb_axis = [0.0, 1.0, 0.0];
    let (src, tgt) = match joint {
        "seat_bb" => (tube_axis(scene, "seat_tube", false)?, bb_axis),
        "down_bb" | "down_bb_seat" => (tube_axis(scene, "down_tube", false)?, bb_axis),
        "top_head" => (tube_axis(scene, "top_tube", true)?, tube_axis(scene, "head_tube", true)?),
        "down_head" => (tube_axis(scene, "down_tube", true)?, tube_axis(scene, "head_tube", false)?),
        "top_seat" => (tube_axis(scene, "top_tube", false)?, tube_axis(scene, "seat_tube", true)?),
        _ => {
            let (stay, host) = joint_roles(joint);
            if stay.is_empty() || host == "dropout" {
                return None;
            }
            let t = if host == "bb_shell" { bb_axis } else { tube_axis(scene, host, true)? };
            (stay_axis(scene, stay, false)?, t)
        }
    };
    let dot = (src[0] * tgt[0] + src[1] * tgt[1] + src[2] * tgt[2]).abs().min(1.0);
    Some(dot.acos().to_degrees())
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm3(v: [f64; 3]) -> Option<[f64; 3]> {
    let n = dot3(v, v).sqrt();
    (n > 1e-9).then_some([v[0] / n, v[1] / n, v[2] / n])
}

/// Paper wrap orientation `(left_on_right, front_back_sides, flip_sides)` matching
/// `bikecraft-core::miters`, `curved_bridge`, and `Template::with_guides` for every joint (MUST 2).
pub(in crate::forms) fn miter_wrap_spec(scene: &Value, joint: &str) -> (bool, bool, bool) {
    let neg = |v: [f64; 3]| [-v[0], -v[1], -v[2]];
    let is_bridge = joint.starts_with("chain_bridge_") || joint.starts_with("seat_bridge_");
    let reverse_bridge = is_bridge && joint.ends_with("_left");
    if is_bridge {
        let bridge_role = if joint.starts_with("chain_bridge_") { "chain_bridge" } else { "seat_bridge" };
        let b = &scene["rear_triangle"]["bridges"][bridge_role];
        let seg = &b["segments"][0];
        let curved = seg["kind"] == "arc" || seg["radius_mm"].as_f64().is_some_and(f64::is_finite);
        let fwd = pt3(&b["start_mm"])
            .zip(pt3(&b["end_mm"]))
            .and_then(|(s, e)| unit3(s, e))
            .or_else(|| pt3(&seg["start_mm"]).zip(pt3(&seg["end_mm"])).and_then(|(s, e)| unit3(s, e)))
            .unwrap_or([0.0, 1.0, 0.0]);
        let axis = if reverse_bridge { neg(fwd) } else { fwd };
        let d = axis[2];
        let up = norm3([-axis[0] * d, -axis[1] * d, 1.0 - axis[2] * d]).unwrap_or([0.0, 0.0, 1.0]);
        let side = if curved { cross3(up, axis) } else { cross3(fwd, up) };
        let front_back = side[0].abs() > side[1].abs();
        let positive = if front_back { side[0] } else { side[1] };
        return (dot3(cross3(axis, up), side) > 0.0, front_back, positive < 0.0);
    }
    let (stay, host) = joint_roles(joint);
    let inward = match joint {
        "seat_bb" => tube_axis(scene, "seat_tube", false).or(Some([-0.28, 0.0, 0.96])),
        "top_head" => tube_axis(scene, "top_tube", true).map(neg).or(Some([-1.0, 0.0, 0.0])),
        "down_head" => tube_axis(scene, "down_tube", true).map(neg).or(Some([-0.7, 0.0, -0.7])),
        "top_seat" => tube_axis(scene, "top_tube", false).or(Some([1.0, 0.0, 0.0])),
        "down_bb" | "down_bb_seat" => tube_axis(scene, "down_tube", false).or(Some([0.7, 0.0, 0.7])),
        _ if joint.starts_with("drill:") => {
            let role = joint.trim_start_matches("drill:");
            tube_axis(scene, role, false)
        }
        _ if !stay.is_empty() => {
            if host == "dropout" {
                stay_axis(scene, stay, true).map(neg).or(Some([1.0, 0.0, 0.0]))
            } else {
                stay_axis(scene, stay, false).or(Some([-1.0, 0.0, 0.0]))
            }
        }
        _ => None,
    };
    let Some(axis) = inward else { return (false, false, false) };
    let ref_up = if joint == "seat_bb" { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let d = dot3(ref_up, axis);
    let Some(up) = norm3([ref_up[0] - axis[0] * d, ref_up[1] - axis[1] * d, ref_up[2] - axis[2] * d]) else {
        return (false, false, false);
    };
    let side = if !stay.is_empty() {
        let q = cross3(axis, up);
        if q[1] < 0.0 {
            [-q[0], -q[1], -q[2]]
        } else {
            q
        }
    } else {
        [0.0, 1.0, 0.0]
    };
    let front_back = side[0].abs() > side[1].abs();
    let positive = if front_back { side[0] } else { side[1] };
    (dot3(cross3(axis, up), side) > 0.0, front_back, positive < 0.0)
}

fn pack_wrap_spec((left_on_right, front_back, flip_sides): (bool, bool, bool)) -> String {
    let bits = u8::from(left_on_right) | (u8::from(front_back) << 1) | (u8::from(flip_sides) << 2);
    bits.to_string()
}

fn unpack_wrap_spec(s: &str) -> (bool, bool, bool) {
    let bits: u8 = s.parse().unwrap_or(0);
    ((bits & 1) != 0, (bits & 2) != 0, (bits & 4) != 0)
}

fn tube_od(scene: &Value, role: &str) -> Option<f64> {
    let g = &scene["effective_geometry"];
    match role {
        "seat_tube" => g["seat_od"].as_f64(),
        "head_tube" => g["head_od"].as_f64(),
        "bb_shell" => g["bb_od"].as_f64(),
        "top_tube" | "down_tube" => scene["tube_details"][role]["diameters"][0].as_f64(),
        r if r.starts_with("seat_") || r.starts_with("chain_") => {
            scene["rear_triangle"]["stays"][r]["diameter_mm"].as_f64().or_else(|| {
                let d = match r {
                    "chain_left" => "chainstay_left",
                    "chain_drive" => "chainstay_drive",
                    "seat_left" => "seatstay_left",
                    "seat_drive" => "seatstay_drive",
                    _ => r,
                };
                scene["tube_details"][d]["diameters"][0].as_f64()
            })
        }
        _ => None,
    }
}

fn joint_roles(joint: &str) -> (&'static str, &'static str) {
    match joint {
        "seat_bb" => ("seat_tube", "bb_shell"),
        "top_head" => ("top_tube", "head_tube"),
        "top_seat" => ("top_tube", "seat_tube"),
        "down_head" => ("down_tube", "head_tube"),
        "down_bb" | "down_bb_seat" => ("down_tube", "bb_shell"),
        _ => {
            let stay = ["seat_left", "seat_drive", "chain_left", "chain_drive"].into_iter().find(|s| joint.starts_with(s)).unwrap_or("");
            let host = if joint.ends_with("_dropout") {
                "dropout"
            } else if joint.ends_with("_seat") {
                "seat_tube"
            } else if joint.ends_with("_bb") {
                "bb_shell"
            } else {
                ""
            };
            (stay, host)
        }
    }
}

fn format_od(lang: Lang, od: Option<f64>) -> String {
    od.map_or_else(String::new, |v| ["Ø", &lang.number(v, 1), " mm"].concat())
}

fn draft_of<'a>(form: &'a Form, draft: &'a [String], key: &str) -> &'a str {
    form.fields
        .iter()
        .position(|f| f.key == key)
        .and_then(|i| draft.get(i).map(String::as_str))
        .or_else(|| form.field(key).map(|f| f.value.as_str()))
        .unwrap_or("")
}

/// Build the serialized state string for `miter_joint`, `boss_access`, `cable_steering`, `cable_overview`.
#[inline(never)]
pub(in crate::forms) fn draft_state(app: &BikeCraftApp, id: &str, form: &Form, draft: &[String]) -> String {
    let lang = app.lang();
    if id == "boss_access" {
        let on = if draft_of(form, draft, "b.tool") == "true" { "1" } else { "0" };
        let x = draft_of(form, draft, "b.x");
        let y = draft_of(form, draft, "b.y");
        let z = draft_of(form, draft, "b.z");
        return [on, "\x1f", x, "\x1f", y, "\x1f", z].concat();
    }
    if id == "cable_steering" || id == "cable_overview" {
        return String::new();
    }
    let joint = draft_of(form, draft, "joint");
    let scene = &app.doc().drawing.scene;
    let joint_field = form.field("joint");
    let joint_label = joint_field
        .and_then(|f| match &f.kind {
            crate::forms::Kind::Choice(opts) => opts.iter().find(|(k, _)| k == joint).map(|(_, l)| l.clone()),
            _ => None,
        })
        .unwrap_or_else(|| joint.to_owned());
    let (coping_name, host_name) = joint_label
        .split_once('→')
        .map(|(a, b)| (a.trim().to_owned(), b.trim().to_owned()))
        .unwrap_or_else(|| (joint_label.clone(), String::new()));
    // A gusset's full name is in the selector above: the drawing, too narrow
    // for it beside the diameter, says what it is.
    let coping_name = if joint.starts_with("gusset:") {
        lang.t("miter.gusset.joint").split('{').next().unwrap_or_default().trim().to_owned()
    } else {
        coping_name
    };
    let (src_role, tgt_role) = joint_roles(joint);
    let coping_od = format_od(lang, tube_od(scene, src_role));
    let head_on = draft_of(form, draft, "head_override") == "true";
    let host_od = if joint.ends_with("_head") {
        let lo = if head_on { draft_of(form, draft, "head_lower").trim().to_owned() } else { String::new() };
        let hi = if head_on { draft_of(form, draft, "head_upper").trim().to_owned() } else { String::new() };
        if !lo.is_empty() && !hi.is_empty() {
            if lo == hi {
                ["Ø", &lo, " mm"].concat()
            } else {
                ["Ø", &lo, " / Ø", &hi, " mm"].concat()
            }
        } else {
            let g = &scene["effective_geometry"];
            let lo = g["head_od"].as_f64();
            let hi = g["head_upper_od"].as_f64().or(lo);
            match (lo, hi) {
                (Some(a), Some(b)) if (a - b).abs() > 1e-6 => ["Ø", &lang.number(a, 1), " / Ø", &lang.number(b, 1), " mm"].concat(),
                (Some(a), _) => ["Ø", &lang.number(a, 1), " mm"].concat(),
                _ => String::new(),
            }
        }
    } else {
        format_od(lang, tube_od(scene, tgt_role))
    };
    let angle = joint_angle_deg(scene, joint).map(|a| [&lang.number(a, 1), "°"].concat()).unwrap_or_default();
    let unavailable = joint_field.and_then(|f| f.unavailable.get(joint)).cloned().unwrap_or_default();
    let line_text =
        |key: &str| form.field(key).map(|f| f.hint.as_deref().filter(|s| !s.is_empty()).unwrap_or(&f.value).to_owned()).unwrap_or_default();
    let result_text = line_text("result");
    let cut_text = line_text("cut");
    let wrap_spec = pack_wrap_spec(miter_wrap_spec(scene, joint));
    [
        joint,
        &joint_label,
        &coping_name,
        &host_name,
        &coping_od,
        &host_od,
        &angle,
        if head_on { "1" } else { "0" },
        &unavailable,
        &result_text,
        &cut_text,
        &wrap_spec,
    ]
    .join("\x1f")
}

/// Extract short wrap and depth snippets from the computed result line so the drawing
/// uses the exact same words as the printed `result` and `cut` lines (MUST 4).
fn split_result_parts(lang: Lang, result: &str, cut: &str, _joint: &str) -> (String, String, String) {
    let wrap_idle = text(lang, "miter_joint", "wrap_idle").to_owned();
    let depth_idle = text(lang, "miter_joint", "depth_idle").to_owned();
    if result.is_empty() {
        return (wrap_idle, depth_idle, String::new());
    }
    let parts: Vec<&str> = result.split(" · ").map(str::trim).filter(|s| !s.is_empty()).collect();
    let has_any = |s: &str, list: &[&[u8]]| {
        let b = s.as_bytes();
        list.iter().any(|w| b.len() >= w.len() && b.windows(w.len()).any(|win| win.eq_ignore_ascii_case(w)))
    };
    let wrap = parts
        .iter()
        .copied()
        .find(|p| has_any(p, &[b"svil", b"wrap", b"abw", b"desarr", b"env", b"sett", b"sect", b"sek", b"setor", b"velopp"]))
        .or_else(|| parts.first().copied())
        .unwrap_or(&wrap_idle);
    let depth_raw = parts
        .iter()
        .copied()
        .find(|p| has_any(p, &[b"profond", b"depth", b"tief", b"profund"]))
        .or_else(|| parts.last().copied().filter(|s| *s != wrap))
        .unwrap_or(&depth_idle);
    // Keep the exact printed depth words + range up to " mm" so it never clips at 11.5 px.
    let depth_short = depth_raw.find(" mm").map_or(depth_raw, |i| &depth_raw[..i + 3]);
    (truncate_chars(wrap, 36), truncate_chars(depth_short, 36), truncate_chars(cut, 36))
}

fn miter_state_fields(state: &str) -> [&str; 12] {
    let mut out = [""; 12];
    for (slot, part) in out.iter_mut().zip(state.split('\x1f')) {
        *slot = part;
    }
    out
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut cut = s.len();
    for (n, (i, _)) in s.char_indices().enumerate() {
        if n == max.saturating_sub(1) {
            cut = i;
        }
        if n == max {
            return [&s[..cut], "…"].concat();
        }
    }
    s.to_owned()
}

/// Quarter reference labels matching `bikecraft-core::miter_exports::quarters()` (MUST 5).
pub(in crate::forms) fn quarter_words(lang: Lang) -> [String; 5] {
    let seam = lang.t("shop.labelSeam");
    [
        [seam, " 0°"].concat(),
        text(lang, "miter_joint", "q_left").to_owned(),
        text(lang, "miter_joint", "q_bottom").to_owned(),
        text(lang, "miter_joint", "q_right").to_owned(),
        seam.to_owned(),
    ]
}

/// Quarter reference labels in left-to-right paper order matching `Template::paper()`
/// and `Template::with_guides()` (including ANT/POST on bridges, MUST 2 & 5).
pub(in crate::forms) fn quarter_words_from_spec(lang: Lang, (left_on_right, front_back, flip_sides): (bool, bool, bool)) -> [String; 5] {
    let seam = lang.t("shop.labelSeam");
    let seam_0 = [seam, " 0°"].concat();
    let (mut s1, mut s2) = if front_back {
        (text(lang, "miter_joint", "q_front"), text(lang, "miter_joint", "q_back"))
    } else {
        (text(lang, "miter_joint", "q_left"), text(lang, "miter_joint", "q_right"))
    };
    if flip_sides {
        std::mem::swap(&mut s1, &mut s2);
    }
    let bot = text(lang, "miter_joint", "q_bottom");
    if left_on_right {
        [seam.to_owned(), s2.to_owned(), bot.to_owned(), s1.to_owned(), seam_0]
    } else {
        [seam_0, s1.to_owned(), bot.to_owned(), s2.to_owned(), seam.to_owned()]
    }
}

#[cfg(not(target_family = "wasm"))]
pub(in crate::forms) fn quarter_words_for_joint(lang: Lang, scene: &Value, joint: &str) -> [String; 5] {
    quarter_words_from_spec(lang, miter_wrap_spec(scene, joint))
}

#[inline(never)]
pub(in crate::forms) fn svg(lang: Lang, spec: &Spec<'_>, slots: &[Slot<'_>]) -> String {
    match spec.id {
        "miter_joint" | "miter_joint-wrap" => {
            let [joint, _label, coping, host, coping_od, host_od, angle, head_s, _unavail, result, cut, wrap_s] =
                miter_state_fields(spec.state);
            let head_on = head_s == "1";
            let wrap_spec = unpack_wrap_spec(wrap_s);
            let mirrored = wrap_spec.0;
            let seam_0 = quarter_words(lang)[0].clone();
            let [q0, q1, q2, q3, q4] = quarter_words_from_spec(lang, wrap_spec);
            let (q0_col, q4_col, q0_wt, q4_wt) =
                if mirrored { ("#516257", "#963a00", "normal", "bold") } else { ("#963a00", "#516257", "bold", "normal") };
            let (wrap_label, depth_label, extra_label) = split_result_parts(lang, result, cut, joint);
            let raw = text(lang, spec.id, "svg")
                .lines()
                .filter(|line| {
                    let Some((_, key)) = line.split_once(r#"data-optional="1" data-d=""#) else { return true };
                    key.split_once('"').is_some_and(|(k, _)| slots.iter().any(|s| s.key == k))
                })
                .map(|line| {
                    if !head_on && (line.contains(r#"data-d="head_lower""#) || line.contains(r#"data-d="head_upper""#)) {
                        line.replace(r#"data-optional="1""#, text(lang, "miter_joint", "opt_dim"))
                    } else {
                        line.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            // Names too long for the title's line are squeezed into it, not cut.
            let title = if host.is_empty() { coping } else { host };
            let lengths = [title.chars().count(), coping.chars().count()];
            let total = lengths[0] + if spec.id.ends_with("-wrap") { 0 } else { lengths[1] };
            let [host_fit, coping_fit] = lengths.map(|n| match total > 30 {
                true => format!(r#" textLength="{}" lengthAdjust="spacingAndGlyphs""#, 232 * n / total),
                false => String::new(),
            });
            fill(
                &raw,
                &[
                    ("host_fit", &host_fit),
                    ("coping_fit", &coping_fit),
                    ("host_name", &esc(title)),
                    ("coping_name", &esc(coping)),
                    ("host_od", &esc(host_od)),
                    ("coping_od", &esc(coping_od)),
                    ("angle", &esc(angle)),
                    ("seam_0", &esc(&seam_0)),
                    ("q0", &esc(&q0)),
                    ("q1", &esc(&q1)),
                    ("q2", &esc(&q2)),
                    ("q3", &esc(&q3)),
                    ("q4", &esc(&q4)),
                    ("q0_col", q0_col),
                    ("q4_col", q4_col),
                    ("q0_wt", q0_wt),
                    ("q4_wt", q4_wt),
                    ("wrap_label", &esc(&wrap_label)),
                    ("depth_label", &esc(&depth_label)),
                    ("extra_label", &esc(&extra_label)),
                ],
            )
        }
        "cable_overview" => fill(
            text(lang, "cable_overview", "svg"),
            &[
                ("guides_title", &esc(lang.t("cables.guide.title"))),
                ("routes_title", &esc(lang.t("cables.route.title"))),
                ("bb", &esc(text(lang, "cable_route", "bb"))),
            ],
        ),
        "boss_access" => {
            let tool_on = spec.state.starts_with("1\x1f");
            let dim = text(lang, "miter_joint", "opt_dim");
            let raw = text(lang, "boss_access", "svg")
                .lines()
                .map(|line| {
                    if !tool_on && line.contains(r#"data-d="boss_dir""#) {
                        line.replace(r#"data-d="boss_dir""#, &[r#"data-d="boss_dir" "#, dim].concat())
                    } else {
                        line.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            fill(&raw, &[("obstruction", &esc(text(lang, "boss_access", "obstruction")))])
        }
        "cable_steering" => fill(
            text(lang, "cable_steering", "svg"),
            &[
                ("left_pos", &esc(text(lang, "cable_steering", "left_pos"))),
                ("right_neg", &esc(text(lang, "cable_steering", "right_neg"))),
                ("bottle", &esc(text(lang, "cable_steering", "bottle"))),
                ("top_view", &esc(text(lang, "cable_steering", "top_view"))),
            ],
        ),
        _ => String::new(),
    }
}

#[inline(never)]
pub(in crate::forms) fn caption(lang: Lang, spec: &Spec<'_>, slot: Option<&Slot<'_>>) -> Cow<'static, str> {
    match spec.id {
        "miter_joint" | "miter_joint-wrap" => {
            let [joint, label, coping, host, _coping_od, _host_od, angle, head_s, unavailable, _result, _cut, _mirrored] =
                miter_state_fields(spec.state);
            let head_on = head_s == "1";
            let base = match slot.map(|s| s.key) {
                Some("head_lower") => {
                    let t = text(lang, "miter_joint", "head_lower");
                    if head_on {
                        t.to_owned()
                    } else {
                        [t, " ", text(lang, "miter_joint", "head_inactive")].concat()
                    }
                }
                Some("head_upper") => {
                    let t = text(lang, "miter_joint", "head_upper");
                    if head_on {
                        t.to_owned()
                    } else {
                        [t, " ", text(lang, "miter_joint", "head_inactive")].concat()
                    }
                }
                _ => {
                    let seam_0 = quarter_words(lang)[0].clone();
                    if spec.id == "miter_joint-wrap" {
                        fill(text(lang, "miter_joint", "wrap_caption"), &[("label", label), ("seam_0", &seam_0)])
                    } else {
                        let coping = if coping.is_empty() { label } else { coping };
                        let angle = if angle.is_empty() { "—" } else { angle };
                        let mut c = fill(
                            text(lang, "miter_joint", "coping_on_host"),
                            &[
                                ("coping", coping),
                                ("host", if host.is_empty() { label } else { host }),
                                ("angle", angle),
                                ("seam_0", &seam_0),
                            ],
                        );
                        if joint == "seat_bb" {
                            c = [&c, " ", text(lang, "miter_joint", "seat_bb_plane"), "."].concat();
                        }
                        c
                    }
                }
            };
            if unavailable.is_empty() {
                Cow::Owned(base)
            } else {
                Cow::Owned([&base, "\n", unavailable].concat())
            }
        }
        "cable_overview" => Cow::Borrowed(text(lang, "cable_overview", "idle")),
        "boss_access" => match slot.map(|s| s.key) {
            Some("boss_dir") => {
                let mut parts = spec.state.split('\x1f').skip(1);
                let (x, y, z) = (parts.next().unwrap_or("0"), parts.next().unwrap_or("1"), parts.next().unwrap_or("0"));
                Cow::Owned([text(lang, "boss_access", "boss_dir"), " (", x, ", ", y, ", ", z, ")."].concat())
            }
            Some(key) => Cow::Borrowed(text(lang, "boss_access", key)),
            None => Cow::Borrowed(text(lang, "boss_access", "idle")),
        },
        "cable_steering" => match slot.map(|s| s.key) {
            Some(key) => Cow::Borrowed(text(lang, "cable_steering", key)),
            None => Cow::Borrowed(text(lang, "cable_steering", "idle")),
        },
        _ => Cow::Borrowed(""),
    }
}

/// Interactive steering clearance / bend-radius plot (MUST 3):
/// - Draws route's own `bend_radius_mm` threshold line and `0 mm` clearance line (when bottles checked)
/// - Marks poses with `status != feasible` by distinct `×` shape + label (not colour alone)
/// - Labels X axis with right `−` / left `+`, 6-language legends, and hover tooltip.
#[inline(never)]
pub(in crate::forms) fn show_steering_plot(app: &BikeCraftApp, ui: &mut Ui) {
    let lang = app.lang();
    let Some(raw) = app.panel().and_then(|p| p.sel.get("steer.report")) else { return };
    let Ok(report) = serde_json::from_str::<Value>(raw) else { return };
    let routes = report["routes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    if routes.is_empty() {
        return;
    }
    let doc_routes = app.doc().document["cables"]["routes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let t = theme::tokens(ui.ctx());
    let colours = [t.accent, t.success, t.warning, t.error];
    let title = text(lang, "cable_steering", "plot_title");
    let x_label = text(lang, "cable_steering", "plot_x");
    ui.label(egui::RichText::new(title).size(size::FONT_SMALL).color(t.text_dim));

    struct Series {
        name: String,
        colour: egui::Color32,
        dashed: bool,
        points: Vec<[f64; 2]>,
    }
    let mut series: Vec<Series> = Vec::new();
    let mut has_clearance = false;
    let mut has_infeasible = false;
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);

    for (ri, r) in routes.iter().enumerate() {
        let id = r["id"].as_str().unwrap_or("");
        let bend_r = doc_routes.iter().find(|x| x["id"] == id).and_then(|x| x["bend_radius_mm"].as_f64());
        let base_col = colours[ri % colours.len()];
        let poses = r["poses"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let mut rad_pts = Vec::new();
        let mut clr_pts = Vec::new();
        let mut len_pts = Vec::new();
        let route = crate::forms::record_names::titled(lang, &app.doc().document, "cables.route.title", crate::forms::record_names::Of::Route, id);
        for p in poses {
            let Some(ang) = p["angle_deg"].as_f64() else { continue };
            if p["status"].as_str().unwrap_or("") != "feasible" {
                has_infeasible = true;
                x0 = x0.min(ang);
                x1 = x1.max(ang);
            }
            if let Some(rad) = p["available_radius_mm"].as_f64().filter(|v| v.is_finite()) {
                rad_pts.push([ang, rad]);
            }
            if let Some(bc) = p["bottle_clearances"].as_object() {
                if let Some(min_c) = bc.values().filter_map(|v| v["lower_mm"].as_f64()).filter(|v| v.is_finite()).reduce(f64::min) {
                    clr_pts.push([ang, min_c]);
                    has_clearance = true;
                }
            }
            if let Some(len) = p["length_mm"].as_f64().filter(|v| v.is_finite()) {
                len_pts.push([ang, len]);
            }
        }
        if !rad_pts.is_empty() {
            series.push(Series {
                name: [&route, " · ", text(lang, "cable_steering", "plot_radius")].concat(),
                colour: base_col,
                dashed: false,
                points: rad_pts,
            });
            if let Some(min_r) = bend_r.filter(|v| v.is_finite() && *v > 0.0) {
                y0 = y0.min(min_r);
                y1 = y1.max(min_r);
            }
        }
        if !clr_pts.is_empty() {
            series.push(Series {
                name: [&route, " · ", text(lang, "cable_steering", "plot_clearance")].concat(),
                colour: t.success,
                dashed: true,
                points: clr_pts,
            });
        }
        if series.is_empty() && !len_pts.is_empty() {
            series.push(Series {
                name: [&route, " · ", text(lang, "cable_steering", "plot_length")].concat(),
                colour: base_col,
                dashed: false,
                points: len_pts,
            });
        }
    }
    if has_clearance {
        y0 = y0.min(0.0);
        y1 = y1.max(0.0);
    }

    for p in series.iter().flat_map(|s| s.points.iter()) {
        x0 = x0.min(p[0]);
        x1 = x1.max(p[0]);
        y0 = y0.min(p[1]);
        y1 = y1.max(p[1]);
    }
    if !x0.is_finite() {
        return;
    }
    if !y0.is_finite() {
        (y0, y1) = (0.0, 50.0);
    }
    if (x1 - x0).abs() < 1e-6 {
        (x0, x1) = (x0 - 10.0, x1 + 10.0);
    }
    let pad_y = ((y1 - y0) * 0.12).max(2.0);
    y0 = if has_clearance { y0 - pad_y } else { (y0 - pad_y).max(0.0) };
    y1 += pad_y;

    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 172.0), Sense::hover());
    ui.ctx().accesskit_node_builder(resp.id, |n| {
        n.set_role(egui::Role::Image);
        n.set_label(title);
    });
    let plot = Rect::from_min_max(rect.min + vec2(4.0, 4.0), rect.max - vec2(4.0, 20.0));
    let p = ui.painter_at(rect);
    p.rect_filled(plot, CornerRadius::same(size::RADIUS_SM), t.drawing.bg);
    p.rect_stroke(plot, CornerRadius::same(size::RADIUS_SM), Stroke::new(1.0, t.border), StrokeKind::Inside);

    let at = |x: f64, y: f64| {
        pos2(plot.left() + ((x - x0) / (x1 - x0)) as f32 * plot.width(), plot.bottom() - ((y - y0) / (y1 - y0)) as f32 * plot.height())
    };
    let small = theme::font(size::FONT_SMALL);
    let paint_text = |anchor: egui::Pos2, align: Align2, s: &str, col: egui::Color32| {
        let g = p.layout_no_wrap(s.to_owned(), small.clone(), col);
        let r = align.anchor_size(anchor, g.size());
        p.galley(r.min, g, col);
    };

    // Phase 1: threshold dashed lines (drawn under the series curves).
    let mut thresh_labels: Vec<(f32, String, egui::Color32, bool)> = Vec::new();
    let mut draw_thresh_line = |val: f64, lbl: String, col: egui::Color32, align_left: bool| {
        let y = at(x0, val).y;
        let mut sx = plot.left() + 2.0;
        while sx < plot.right() - 4.0 {
            let ex = (sx + 6.0).min(plot.right() - 2.0);
            p.line_segment([pos2(sx, y), pos2(ex, y)], Stroke::new(1.2, col));
            sx += 10.0;
        }
        thresh_labels.push((y, lbl, col, align_left));
    };
    for r in routes {
        let id = r["id"].as_str().unwrap_or("");
        let has_rad =
            r["poses"].as_array().is_some_and(|a| a.iter().any(|x| x["available_radius_mm"].as_f64().is_some_and(f64::is_finite)));
        if has_rad {
            if let Some(min_r) =
                doc_routes.iter().find(|x| x["id"] == id).and_then(|x| x["bend_radius_mm"].as_f64()).filter(|v| v.is_finite() && *v > 0.0)
            {
                let lbl = crate::i18n::fill(text(lang, "cable_steering", "plot_min_radius"), &[("r", &lang.number(min_r, 1))]);
                draw_thresh_line(min_r, lbl, t.warning, false);
            }
        }
    }
    if has_clearance {
        draw_thresh_line(0.0, text(lang, "cable_steering", "plot_zero_clear").to_owned(), t.error, true);
    }

    // Series curves + hover hit test.
    let mut nearest: Option<(f32, &str, [f64; 2], egui::Color32)> = None;
    let hover = ui.input(|i| i.pointer.hover_pos()).filter(|h| rect.contains(*h));
    for s in &series {
        let pts: Vec<_> = s.points.iter().map(|pt| at(pt[0], pt[1])).collect();
        if pts.len() == 1 {
            p.circle_filled(pts[0], 3.0, s.colour);
        } else if pts.len() > 1 {
            if s.dashed {
                for seg in pts.windows(2) {
                    let mid = seg[0].lerp(seg[1], 0.65);
                    p.line_segment([seg[0], mid], Stroke::new(1.8, s.colour));
                }
            } else {
                p.add(egui::Shape::line(pts.clone(), Stroke::new(1.8, s.colour)));
            }
            for &pt in &pts {
                p.circle_filled(pt, 2.2, s.colour);
            }
        }
        if let Some(h) = hover {
            for pt in &s.points {
                let d = at(pt[0], pt[1]).distance(h);
                if d < 14.0 && nearest.is_none_or(|(best, ..)| d < best) {
                    nearest = Some((d, &s.name, *pt, s.colour));
                }
            }
        }
    }

    // Non-feasible poses marked by distinct × shape + "!" label (never colour only).
    let mut hover_infeasible: Option<String> = None;
    if has_infeasible {
        let s = Stroke::new(1.8, t.error);
        for r in routes {
            let id = r["id"].as_str().unwrap_or("");
            for pose in r["poses"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                let status = pose["status"].as_str().unwrap_or("");
                let Some(ang) = pose["angle_deg"].as_f64().filter(|_| status != "feasible") else { continue };
                let c = pos2(at(ang, y0).x, plot.bottom() - 12.0);
                p.line_segment([c - vec2(4.0, 4.0), c + vec2(4.0, 4.0)], s);
                p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], s);
                paint_text(c - vec2(0.0, 8.0), Align2::CENTER_BOTTOM, "!", t.error);
                if hover.is_some_and(|h| h.distance(c) < 14.0) {
                    hover_infeasible = Some([id, ": ", status].concat());
                }
            }
        }
    }

    // Axis ticks & labels (y-axis labels get a subtle halo so no threshold line strikes through them).
    let paint_halo_text = |anchor: egui::Pos2, align: Align2, s: &str, col: egui::Color32| {
        let g = p.layout_no_wrap(s.to_owned(), small.clone(), col);
        let r = align.anchor_size(anchor, g.size());
        p.rect_filled(r.expand2(vec2(3.0, 0.5)), CornerRadius::same(2), t.drawing.bg);
        p.galley(r.min, g, col);
    };
    let lx0 = [&lang.number(x0, 0), "°"].concat();
    let lx1 = [&lang.number(x1, 0), "°"].concat();
    let ly1 = [&lang.number(y1, 1), " mm"].concat();
    let ly0 = [&lang.number(y0, 1), " mm"].concat();
    paint_text(pos2(plot.left(), plot.bottom() + 3.0), Align2::LEFT_TOP, lx0.as_str(), t.text_dim);
    paint_text(pos2(plot.center().x, plot.bottom() + 3.0), Align2::CENTER_TOP, x_label, t.text_dim);
    paint_text(pos2(plot.right(), plot.bottom() + 3.0), Align2::RIGHT_TOP, lx1.as_str(), t.text_dim);
    paint_halo_text(plot.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, ly1.as_str(), t.text_dim);
    paint_halo_text(plot.left_bottom() + vec2(4.0, -3.0), Align2::LEFT_BOTTOM, ly0.as_str(), t.text_dim);

    // Phase 2: threshold labels drawn AFTER all curves & axis labels with opaque halos (MUST 3, SHOULD 2).
    for (y, lbl, col, align_left) in thresh_labels {
        let g = p.layout_no_wrap(lbl, small.clone(), col);
        let (anchor, align) = if align_left {
            (pos2(plot.left() + 72.0, (y + 1.0).min(plot.bottom() - g.size().y - 1.0)), Align2::LEFT_TOP)
        } else {
            (pos2(plot.right() - 4.0, (y - 2.0).max(plot.top() + g.size().y + 2.0)), Align2::RIGHT_BOTTOM)
        };
        let r = align.anchor_size(anchor, g.size());
        p.rect_filled(r.expand2(vec2(3.0, 1.0)), CornerRadius::same(2), t.drawing.bg);
        p.galley(r.min, g, col);
    }

    if let Some(note) = hover_infeasible {
        resp.on_hover_text(note);
    } else if let Some((_, name, pt, col)) = nearest {
        p.circle_stroke(at(pt[0], pt[1]), 4.5, Stroke::new(1.6, col));
        resp.on_hover_text([name, " · ", &lang.number(pt[0], 1), "° · ", &lang.number(pt[1], 1), " mm"].concat());
    }

    // Legend row (six-language labels + infeasible shape legend when present).
    ui.horizontal_wrapped(|ui| {
        for s in &series {
            let (sw, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
            ui.painter().rect_filled(sw.shrink(2.0), CornerRadius::same(2), s.colour);
            ui.label(egui::RichText::new(&s.name).size(size::FONT_SMALL).color(t.text));
        }
        if has_infeasible {
            ui.label(egui::RichText::new(text(lang, "cable_steering", "plot_infeasible")).size(size::FONT_SMALL).color(t.error));
        }
    });
    ui.add_space(6.0);
}

/// High-resolution Miter Wrap Preview Lightbox body rendered inside `diagram::show_miter_zoom`'s
/// `egui::Modal` (MUST 9, MUST 10, SHOULD 4; zero Modal/Area primary exports!).
/// Returns: `1` = open, `2` = download requested, `3` = close requested.
#[inline(never)]
pub(in crate::forms) fn show_miter_zoom_body(app: &BikeCraftApp, ui: &mut Ui, svg: &str, screen: Rect) -> u8 {
    let zoom_key = Id::NULL.with("mz1");
    let scroll_key = Id::NULL.with("mzp");
    let init_key = Id::NULL.with("mzi");
    let ctx = ui.ctx().clone();
    let lang = app.lang();
    let t = app.tokens;
    let form = app.form();
    let joint_label = form
        .as_ref()
        .and_then(|f| f.field("joint"))
        .and_then(|f| match &f.kind {
            crate::forms::Kind::Choice(opts) => opts.iter().find(|(k, _)| k == &f.value).map(|(_, l)| l.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let result_alt = form
        .as_ref()
        .and_then(|f| f.field("result"))
        .map(|f| f.hint.as_deref().filter(|s| !s.is_empty()).unwrap_or(&f.value).to_owned())
        .unwrap_or_default();
    let download_label = form.as_ref().and_then(|f| f.field("download")).map(|f| (f.label.clone(), f.enabled));
    let title = crate::i18n::fill(text(lang, "miter_joint", "zoom_title"), &[("joint", &joint_label)]);

    let mut zoom_150 = ctx.data(|d| d.get_temp::<bool>(zoom_key).unwrap_or(false));
    let mut pan_delta = vec2(0.0, 0.0);
    let mut close_now = false;

    // The shell handles Esc. The lightbox owns zoom and pan keys.
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::Plus) || i.consume_key(Modifiers::NONE, Key::Equals) {
            zoom_150 = true;
        }
        if i.consume_key(Modifiers::NONE, Key::Minus) || i.consume_key(Modifiers::NONE, Key::Num0) {
            zoom_150 = false;
        }
        if i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
            pan_delta.x -= 120.0;
        }
        if i.consume_key(Modifiers::NONE, Key::ArrowRight) {
            pan_delta.x += 120.0;
        }
        if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
            pan_delta.y -= 120.0;
        }
        if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
            pan_delta.y += 120.0;
        }
    });

    let narrow = screen.width() < 560.0;
    let modal_w = if narrow { screen.width() - 32.0 } else { (screen.width() - 64.0).min(900.0) };
    let mut actions = vec![(lang.t("common.close"), widgets::Kind::Primary, true)];
    actions.extend(download_label.as_ref().map(|(label, enabled)| (label.as_str(), widgets::Kind::Secondary, *enabled)));
    let (actions_h, stacked) = widgets::actions_height(ui, modal_w, &actions);
    let room = screen.height() - actions_h + size::CONTROL_HEIGHT;
    let body_h = if narrow { (room - 200.0).clamp(80.0, 560.0) } else { (room - 160.0).clamp(80.0, 720.0) };
    let mut trigger_download = false;

    let (vb_w, vb_h) = parse_viewbox(svg).unwrap_or((220.0, 115.0));
    let aspect = (vb_h / vb_w).clamp(0.32, 1.2);
    // Guarantee >= 11 CSS px for 3.2 mm wrap text: 3.2 / vb_w * render_w >= 11 => render_w >= 3.44 * vb_w (~756 px),
    // while fitting the whole wrap page vertically when the viewport allows (SHOULD 5).
    let min_legible_w = (vb_w * 3.6).clamp(640.0, 820.0);

    ui.set_width(modal_w);
    ctx.accesskit_node_builder(ui.unique_id(), |n| {
        n.set_role(egui::Role::Dialog);
        n.set_label(title.as_str());
        if !result_alt.is_empty() {
            n.set_description(result_alt.as_str());
        }
    });

    // Header bar (pinned outside scroll).
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(egui::RichText::new(&title).size(size::FONT_SUBTITLE).strong().color(t.text)).wrap());
    });
    ui.separator();

    // Toolbar row (Adatta / 150% + subtitle text alternative).
    let mut fit_btn_id = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let fit_r = widgets::button(
            ui,
            text(lang, "miter_joint", "zoom_fit"),
            if !zoom_150 { widgets::Kind::Primary } else { widgets::Kind::Secondary },
            true,
        );
        fit_btn_id = Some(fit_r.id);
        if fit_r.clicked() {
            zoom_150 = false;
        }
        let z150_r = widgets::button(
            ui,
            text(lang, "miter_joint", "zoom_150"),
            if zoom_150 { widgets::Kind::Primary } else { widgets::Kind::Secondary },
            true,
        );
        if z150_r.clicked() {
            zoom_150 = true;
        }
    });

    // Move focus into the modal once on open (MUST 9).
    let focused_already = ctx.data(|d| d.get_temp::<bool>(init_key).unwrap_or(false));
    if !focused_already {
        if let Some(id) = fit_btn_id {
            ctx.memory_mut(|m| m.request_focus(id));
            ctx.data_mut(|d| d.insert_temp(init_key, true));
        }
    }
    ui.add_space(6.0);

    // Scrollable wrap canvas ("Adatta" fits both width and page height while staying >= 11 CSS px).
    let fit_w = ((body_h - 32.0) / aspect).min(modal_w - 16.0).max(min_legible_w);
    let render_w = if zoom_150 { (fit_w * 1.5).round() } else { fit_w.round() };
    let render_h = (render_w * aspect + 8.0).max(260.0).round();
    let mut scroll = egui::ScrollArea::both().id_salt("mzs").max_height(body_h).auto_shrink([false, false]);
    if pan_delta != vec2(0.0, 0.0) {
        let prev = ctx.data(|d| d.get_temp::<egui::Vec2>(scroll_key).unwrap_or(vec2(0.0, 0.0)));
        let next = vec2((prev.x + pan_delta.x).max(0.0), (prev.y + pan_delta.y).max(0.0));
        scroll = scroll.scroll_offset(next);
    }
    let out = scroll.show(ui, |ui| {
        ui.set_width(render_w);
        let alt = if result_alt.is_empty() { title.clone() } else { [&title, " — ", &result_alt].concat() };
        // The drawing is wider than a narrow window. Its caption wraps to what shows.
        ui.label(ui.painter().layout(alt.clone(), theme::font(size::FONT_SMALL), t.text_dim, modal_w - 16.0));
        let drawing = ui.next_auto_id();
        form_svg(ui, app.engine.svg_options(), "", svg, render_h, false);
        ctx.accesskit_node_builder(drawing, |n| n.set_label(alt));
    });
    ctx.data_mut(|d| d.insert_temp(scroll_key, out.state.clamped_offset()));

    // Footer bar (pinned outside scroll — ALWAYS visible at 390×844!).
    ui.separator();
    match widgets::dialog_actions(ui, stacked, &actions, None) {
        Some(0) => close_now = true,
        Some(_) => trigger_download = true,
        None => {}
    }

    if close_now {
        ctx.data_mut(|d| {
            d.remove_temp::<bool>(init_key);
            d.remove_temp::<bool>(zoom_key);
        });
        3
    } else {
        ctx.data_mut(|d| d.insert_temp(zoom_key, zoom_150));
        if trigger_download {
            2
        } else {
            1
        }
    }
}

fn parse_viewbox(svg: &str) -> Option<(f32, f32)> {
    let (_, tail) = svg.split_once(r#"viewBox=""#)?;
    let (vb, _) = tail.split_once('"')?;
    let mut nums = vb.split(' ').filter(|s| !s.is_empty()).filter_map(|n| n.parse::<f32>().ok());
    let _x = nums.next()?;
    let _y = nums.next()?;
    let w = nums.next()?;
    let h = nums.next()?;
    (w > 0.0 && h > 0.0).then_some((w, h))
}

fn insert_field(fields: &mut Vec<crate::forms::Field>, pos: usize, item: crate::forms::Field) {
    let at = pos.min(fields.len());
    fields.push(item);
    let mut i = fields.len() - 1;
    while i > at {
        fields.swap(i - 1, i);
        i -= 1;
    }
}

/// Deferred SC2-6/SC2-7 form decoration (keeps all strings and layout tweaks out of startup WASM).
#[inline(never)]
pub(in crate::forms) fn decorate(app: &BikeCraftApp, mode: &str, pending_base: Option<&Value>, f: &mut Form) {
    let lang = app.lang();
    if mode == "miter" {
        if let Some(pos) = f.fields.iter().position(|x| x.key == "template") {
            if let crate::forms::Kind::Svg { svg, height } = &mut f.fields[pos].kind {
                let (w, h) = parse_viewbox(svg).unwrap_or((220.0, 115.0));
                *height = (320.0 * (h / w).clamp(0.45, 0.85)).clamp(150.0, 260.0);
            }
            insert_field(
                &mut f.fields,
                pos,
                crate::forms::Field::new("zoom_preview", text(lang, "miter_joint", "zoom_open"), crate::forms::Kind::Button, ""),
            );
        }
        if app.panel().is_some_and(|p| p.cmd == "export_miter_pack") {
            let study_open = app.panel().is_some_and(|p| p.sel.contains_key("study_open"));
            let mut paper = None;
            let mut pack = None;
            let mut pack_cancel = None;
            let mut i = 0;
            while i < f.fields.len() {
                match f.fields[i].key.as_str() {
                    "paper" => paper = Some(f.fields.remove(i)),
                    "pack" => pack = Some(f.fields.remove(i)),
                    "pack_cancel" => pack_cancel = Some(f.fields.remove(i)),
                    _ => i += 1,
                }
            }
            if !study_open {
                f.fields.clear();
                f.diagram = None;
                let pack_status = app.panel().and_then(|p| p.sel.get("pack_status").cloned());
                f.notes.retain(|n| pack_status.as_deref() == Some(n.as_str()));
            }
            let mut head = 0;
            insert_field(
                &mut f.fields,
                head,
                crate::forms::Field::new("", text(lang, "miter_joint", "pack_heading"), crate::forms::Kind::Heading, ""),
            );
            head += 1;
            if let Some(p) = paper {
                insert_field(&mut f.fields, head, p);
                head += 1;
            }
            if let Some(p) = pack {
                insert_field(&mut f.fields, head, p);
                head += 1;
            }
            if let Some(p) = pack_cancel {
                insert_field(&mut f.fields, head, p);
                head += 1;
            }
            insert_field(
                &mut f.fields,
                head,
                crate::forms::Field::new(
                    "toggle_study",
                    text(lang, "miter_joint", if study_open { "study_hide" } else { "study_open" }),
                    crate::forms::Kind::Button,
                    "",
                ),
            );
        }
        return;
    }
    let view = mode;
    if let Some(vf) = f.fields.iter_mut().find(|x| x.key == "view") {
        if let crate::forms::Kind::Switch(opts) = &mut vf.kind {
            for (k, lbl) in opts.iter_mut() {
                let tk = match *k {
                    "lines" => "tab_lines",
                    "boss" => "tab_boss",
                    _ => "tab_steering",
                };
                *lbl = text(lang, "routing", tk).to_owned();
            }
        }
    }
    if let Some(base) = pending_base {
        let cur = &app.doc().document;
        let len_of = |v: &Value| v.as_array().map_or(0, Vec::len);
        fn last_id(v: &Value) -> &str {
            v.as_array().and_then(|a| a.last()?.get("id")?.as_str()).unwrap_or("")
        }
        let dg = len_of(&cur["cables"]["guides"]).saturating_sub(len_of(&base["cables"]["guides"]));
        let dr = len_of(&cur["cables"]["routes"]).saturating_sub(len_of(&base["cables"]["routes"]));
        let db = len_of(&cur["accessories"]).saturating_sub(len_of(&base["accessories"]));
        let added = dg + dr + db;
        use crate::forms::record_names::Of;
        let named = |of: Of, id: &str| crate::forms::record_names::id_in_text(lang, cur, of, id);
        let note = if added > 1 {
            crate::i18n::fill(text(lang, "routing", "pending_multi"), &[("count", &added.to_string())])
        } else if dg == 1 {
            let guide = crate::forms::record_names::guide(lang, &app.tubes(), cur, last_id(&cur["cables"]["guides"]));
            crate::i18n::fill(text(lang, "routing", "pending_guide"), &[("id", &guide)])
        } else if dr == 1 {
            let id = last_id(&cur["cables"]["routes"]);
            let route = crate::forms::record_names::titled(lang, cur, "cables.route.title", Of::Route, id);
            crate::i18n::fill(text(lang, "routing", "pending_route"), &[("id", &route)])
        } else if db == 1 {
            crate::i18n::fill(text(lang, "routing", "pending_bottle"), &[("id", &named(Of::Mount, last_id(&cur["accessories"])))])
        } else {
            crate::i18n::fill(text(lang, "routing", "pending_removed"), &[("id", "")])
        };
        insert_field(&mut f.fields, 1, crate::forms::Field::new("session_pending", "", crate::forms::Kind::Info, note));
    }
    if view == "boss" {
        boss_view(app, f);
    } else if view == "steering" {
        steering_view(app, f);
    }
}

fn study_report(app: &BikeCraftApp, key: &str) -> Option<Value> {
    let doc = app.doc().document.to_string();
    let sel = &app.panel()?.sel;
    let stamp = sel.get(&[key, ".doc"].concat())?;
    if *stamp != fingerprint(&doc) {
        return None;
    }
    sel.get(key).and_then(|s| serde_json::from_str(s).ok())
}

fn fingerprint(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    [&h.to_string(), ":", &s.len().to_string()].concat()
}

fn boss_view(app: &BikeCraftApp, f: &mut Form) {
    let lang = app.lang();
    let units = app.settings.units;
    let empty_sel = std::collections::BTreeMap::new();
    let sel = app.panel().map_or(&empty_sel, |p| &p.sel);
    f.diagram = Some("boss_access");
    f.notes.push(lang.t("bossAccess.help").to_owned());
    let mounts = app.doc().document["accessories"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    if mounts.is_empty() {
        f.notes.push(lang.t("bossAccess.unavailable").to_owned());
        f.push(crate::forms::Field::new("add_bottle_mount", text(lang, "boss_access", "add_bottle"), crate::forms::Kind::Button, ""));
        return;
    }
    let last: Value = sel.get("boss.config").and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
    let ids: Vec<(String, String)> = mounts.iter().filter_map(|m| m["id"].as_str()).map(|id| (id.to_owned(), crate::forms::record_names::record(lang, &app.doc().document, crate::forms::record_names::Of::Mount, id))).collect();
    let mount = last["mount"].as_str().map(str::to_owned).filter(|m| ids.iter().any(|(k, _)| k == m)).unwrap_or_else(|| ids[0].0.clone());
    f.push(crate::forms::Field::new("b.mount", lang.t("bossAccess.mount"), crate::forms::Kind::Choice(ids), &mount));
    let num_field = |key: &str, label: &str, unit: crate::forms::Unit, v: f64| {
        crate::forms::Field::new(
            key,
            label,
            crate::forms::Kind::Number { unit, min: None, max: None },
            crate::forms::format(lang, units, unit, v),
        )
    };
    let n = |k: &str, d: f64| last[k].as_f64().unwrap_or(d);
    f.push(num_field("b.tool_radius_mm", lang.t("bossAccess.radius"), crate::forms::Unit::Mm, n("tool_radius_mm", 5.0)).letter('A'));
    f.push(
        num_field("b.approach_length_mm", lang.t("bossAccess.length"), crate::forms::Unit::Mm, n("approach_length_mm", 100.0)).letter('B'),
    );
    f.push(crate::forms::Field::new(
        "b.include_frame_tubes",
        lang.t("bossAccess.frame"),
        crate::forms::Kind::Check,
        (last["include_frame_tubes"] == true).to_string(),
    ));
    f.push(crate::forms::Field::new(
        "b.include_seat_tube",
        lang.t("bossAccess.seat"),
        crate::forms::Kind::Check,
        (last["include_seat_tube"] == true).to_string(),
    ));
    f.push(
        crate::forms::Field::new(
            "b.include_rear_rack",
            lang.t("bossAccess.rack"),
            crate::forms::Kind::Check,
            (last["include_rear_rack"] == true).to_string(),
        )
        .hint(lang.t("bossAccess.rackHelp")),
    );
    f.heading(lang.t("bossAccess.tool"));
    let tool = &last["tool_approach"];
    f.push(
        crate::forms::Field::new("b.tool", lang.t("bossAccess.toolEnable"), crate::forms::Kind::Check, tool.is_object().to_string())
            .hint(lang.t("bossAccess.toolHelp")),
    );
    let count = mounts.iter().find(|m| m["id"] == mount.as_str()).and_then(|m| m["count"].as_u64()).unwrap_or(2).max(1);
    let bosses: Vec<(String, String)> = (1..=count).map(|i| (i.to_string(), i.to_string())).collect();
    f.push(crate::forms::Field::new(
        "b.boss",
        lang.t("bossAccess.toolBoss"),
        crate::forms::Kind::Choice(bosses),
        tool["boss_index"].as_u64().unwrap_or(1).to_string(),
    ));
    for (i, (axis, up)) in [("b.x", "X"), ("b.y", "Y"), ("b.z", "Z")].into_iter().enumerate() {
        let v = tool["outward_direction"][i].as_f64().unwrap_or(if i == 1 { 1.0 } else { 0.0 });
        f.push(num_field(axis, up, crate::forms::Unit::Plain, v).letter('C'));
    }
    f.push(crate::forms::Field::new("run_boss", lang.t("bossAccess.run"), crate::forms::Kind::Button, ""));
    f.push(crate::forms::Field::new("edit_bottles", text(lang, "boss_access", "edit_bottles"), crate::forms::Kind::Button, ""));
    if let Some(err) = sel.get("boss.error") {
        f.notes.push(lang.t(err).to_owned());
    }
    let Some(report) = study_report(app, "boss.report") else {
        if sel.contains_key("boss.report") {
            f.notes.push(lang.t("bossAccess.stale").to_owned());
        }
        return;
    };
    let target = |pair: &Value| {
        if let Some(p) = pair["part_id"].as_str() {
            lang.t(&["bossAccess.rackPart.", p].concat()).to_owned()
        } else if let Some(t) = pair["tube_id"].as_str() {
            lang.t(&["attachment.tube.", t].concat()).to_owned()
        } else {
            lang.f("bossAccess.bottle", &[("id", &crate::forms::record_names::id_in_text(lang, &app.doc().document, crate::forms::record_names::Of::Mount, pair["bottle_id"].as_str().unwrap_or_default()))])
        }
    };
    let xyz = |v: &Value| {
        v.as_array().map_or(String::new(), |a| a.iter().map(|x| lang.number(x.as_f64().unwrap_or(0.0), 2)).collect::<Vec<_>>().join(" · "))
    };
    let mut rows = Vec::new();
    let selected = last["mount"].as_str().unwrap_or("");
    for row in report["rows"].as_array().into_iter().flatten().filter(|r| r["mount_id"] == selected) {
        let boss = [&row["boss_index"].as_u64().unwrap_or(0).to_string(), " · ", &xyz(&row["insertion_direction"])].concat();
        let pairs: Vec<&Value> =
            ["bottle_pairs", "frame_tube_pairs", "rear_rack_pairs"].iter().flat_map(|k| row[*k].as_array().into_iter().flatten()).collect();
        if pairs.is_empty() {
            rows.push(vec![boss.clone(), lang.t("bossAccess.noPairs").to_owned(), String::new()]);
        }
        for pair in pairs {
            let bounds = match (pair["lower_mm"].as_f64(), pair["upper_mm"].as_f64()) {
                (Some(a), Some(b)) => [&lang.number(a, 2), " – ", &lang.number(b, 2)].concat(),
                _ => String::new(),
            };
            let st_key = ["bossAccess.", pair["status"].as_str().unwrap_or("not_evaluated")].concat();
            rows.push(vec![boss.clone(), [&target(pair), " · ", lang.t(&st_key)].concat(), bounds]);
        }
        if row["rear_rack_status"] == "not_evaluated" {
            rows.push(vec![boss, lang.t("bossAccess.rackMissing").to_owned(), String::new()]);
        }
    }
    let done = lang.f(
        "bossAccess.done",
        &[("count", &report["rows"].as_array().map_or(0, |r| r.iter().filter(|x| x["mount_id"] == selected).count()).to_string())],
    );
    f.push(crate::forms::Field::new(
        "boss.results",
        done,
        crate::forms::Kind::Table {
            columns: vec![
                lang.t("bossAccess.toolBoss").to_owned(),
                lang.t("bossAccess.mount").to_owned(),
                [lang.t("boss_clearance"), " (", units.suffix(), ")"].concat(),
            ],
            rows,
        },
        "",
    ));
}

fn steering_view(app: &BikeCraftApp, f: &mut Form) {
    let lang = app.lang();
    let units = app.settings.units;
    let empty_sel = std::collections::BTreeMap::new();
    let sel = app.panel().map_or(&empty_sel, |p| &p.sel);
    f.diagram = Some("cable_steering");
    f.notes.push(lang.t("cableStudy.help").to_owned());
    let routes = app.doc().document["cables"]["routes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let has_free = routes.iter().any(|r| r["waypoints"].as_array().is_some_and(|w| w.iter().any(Value::is_array)));
    if !has_free {
        if routes.is_empty() {
            f.notes.push(lang.t("cableStudy.unavailable").to_owned());
        } else {
            f.notes.push(text(lang, "cable_steering", "no_free_waypoints").to_owned());
            f.push(crate::forms::Field::new("go_to_route", text(lang, "cable_steering", "go_to_route"), crate::forms::Kind::Button, ""));
        }
        f.push(
            crate::forms::Field::new("add_steering_route", lang.t("cables.route.add"), crate::forms::Kind::Button, "")
                .enabled(routes.len() < 12),
        );
        return;
    }
    let last: Value = sel.get("steer.config").and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
    let deg_field = |key: &str, label: &str, v: f64| {
        crate::forms::Field::new(
            key,
            label,
            crate::forms::Kind::Number { unit: crate::forms::Unit::Deg, min: None, max: None },
            crate::forms::format(lang, units, crate::forms::Unit::Deg, v),
        )
    };
    let n = |k: &str, d: f64| last[k].as_f64().unwrap_or(d);
    f.push(deg_field("s.from_deg", text(lang, "cable_steering", "from_angle"), n("from_deg", -70.0)).letter('A'));
    f.push(deg_field("s.to_deg", text(lang, "cable_steering", "to_angle"), n("to_deg", 70.0)).letter('B'));
    f.push(deg_field("s.step_deg", lang.t("cableStudy.step"), n("step_deg", 10.0)).letter('C'));
    let has_saved = last["moving_waypoints"].as_object().is_some_and(|m| !m.is_empty());
    let mut preselected = false;
    for r in routes {
        let id = r["id"].as_str().unwrap_or("");
        let purpose = lang.t(&["cables.purpose.", r["purpose"].as_str().unwrap_or("other")].concat());
        f.heading(&[purpose, " · ", &crate::forms::record_names::titled(lang, &app.doc().document, "cables.route.title", crate::forms::record_names::Of::Route, id)].concat());
        let wps = r["waypoints"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let last_free = wps.iter().rposition(Value::is_array);
        for (i, p) in wps.iter().enumerate() {
            let index = (i + 1).to_string();
            if let Some(a) = p.as_array() {
                let xyz = a.iter().map(|v| lang.number(v.as_f64().unwrap_or(0.0), 1)).collect::<Vec<_>>().join(" · ");
                let mut moving =
                    last["moving_waypoints"][id].as_array().is_some_and(|m| m.iter().any(|v| v.as_u64() == Some(i as u64 + 1)));
                if !has_saved && !preselected && last_free == Some(i) {
                    moving = true;
                    preselected = true;
                }
                f.push(crate::forms::Field::new(
                    ["mv:", id, ":", &index].concat(),
                    lang.f("cableStudy.point", &[("index", &index), ("xyz", &xyz)]),
                    crate::forms::Kind::Check,
                    moving.to_string(),
                ));
            } else {
                let channel = p["channel"].as_u64().unwrap_or(1).to_string();
                f.info(
                    &["fixed:", id, ":", &index].concat(),
                    &lang.f("cableStudy.fixed", &[("index", &index), ("guide", &crate::forms::record_names::guide(lang, &app.tubes(), &app.doc().document, p["guide"].as_str().unwrap_or(""))),("channel", &channel)]),
                    String::new(),
                );
            }
        }
    }
    f.heading(lang.t("cableStudy.clearance"));
    f.push(
        crate::forms::Field::new(
            "s.bottles",
            lang.t("cableStudy.bottles"),
            crate::forms::Kind::Check,
            (last["include_frame_bottles"] == true).to_string(),
        )
        .hint(lang.t("cableStudy.bottlesHelp")),
    );
    f.push(crate::forms::Field::new("run_steering", lang.t("cableStudy.run"), crate::forms::Kind::Button, ""));
    if let Some(err) = sel.get("steer.error") {
        f.notes.push(lang.t(err).to_owned());
    }
    f.notes.push(lang.t("cableStudy.scope").to_owned());
    let Some(report) = study_report(app, "steer.report") else {
        if sel.contains_key("steer.report") {
            f.notes.push(lang.t("cableStudy.projectChanged").to_owned());
        }
        return;
    };
    f.push(crate::forms::Field::new(
        "steering_plot",
        text(lang, "cable_steering", "plot_title"),
        crate::forms::Kind::Plot { x: String::new(), y: String::new(), series: Vec::new() },
        "",
    ));
    let mut rows = Vec::new();
    for route in report["routes"].as_array().into_iter().flatten() {
        let id = route["id"].as_str().unwrap_or("");
        rows.push(vec![
            lang.f(
                "cableStudy.summary",
                &[
                    ("id", &crate::forms::record_names::titled(lang, &app.doc().document, "cables.route.title", crate::forms::record_names::Of::Route, id)),
                    ("feasible", &route["feasible_pose_count"].as_u64().unwrap_or(0).to_string()),
                    ("failed", &route["failed_pose_count"].as_u64().unwrap_or(0).to_string()),
                ],
            ),
            String::new(),
        ]);
        for pose in route["poses"].as_array().into_iter().flatten() {
            let status = pose["status"].as_str().unwrap_or("");
            let known = ["feasible", "sharp_waypoint", "insufficient_length", "unresolved"].contains(&status);
            let status_txt = if known { lang.t(&["cableStudy.status.", status].concat()).to_owned() } else { status.to_owned() };
            let mut txt = lang
                .f("cableStudy.pose", &[("angle", &lang.number(pose["angle_deg"].as_f64().unwrap_or(0.0), 2)), ("status", &status_txt)]);
            if let Some(l) = pose["length_mm"].as_f64() {
                txt = [&txt, " · ", &lang.f("cableStudy.length", &[("value", &lang.number(l, 1))])].concat();
            }
            let mut radius = pose["available_radius_mm"]
                .as_f64()
                .map_or(String::new(), |r| lang.f("cableStudy.radius", &[("value", &lang.number(r, 1))]));
            if let Some(min_c) = pose["bottle_clearances"]
                .as_object()
                .and_then(|m| m.values().filter_map(|v| v["lower_mm"].as_f64()).filter(|v| v.is_finite()).reduce(f64::min))
            {
                let c_txt = crate::i18n::fill(text(lang, "cable_steering", "row_clear"), &[("v", &lang.number(min_c, 1))]);
                radius = if radius.is_empty() { c_txt } else { [&radius, " · ", &c_txt].concat() };
            }
            rows.push(vec![txt, radius]);
        }
    }
    let step = lang.f("cableStudy.actualStep", &[("step", &lang.number(report["step_deg"].as_f64().unwrap_or(0.0), 2))]);
    f.push(crate::forms::Field::new(
        "steer.results",
        step,
        crate::forms::Kind::Table { columns: vec![lang.t("cableStudy.title").to_owned(), String::new()], rows },
        "",
    ));
}

fn typed_fields(app: &BikeCraftApp) -> std::collections::BTreeMap<String, String> {
    let Some(form) = app.form() else { return Default::default() };
    let draft = app.panel().map(|p| p.draft.as_slice()).unwrap_or(&[]);
    form.fields.iter().enumerate().map(|(i, f)| (f.key.clone(), draft.get(i).cloned().unwrap_or_else(|| f.value.clone()))).collect()
}

fn run_boss(app: &mut BikeCraftApp) {
    let t = typed_fields(app);
    let lang = app.lang();
    let units = app.settings.units;
    let num = |k: &str, unit: crate::forms::Unit| t.get(k).and_then(|s| crate::forms::parse(units, unit, s));
    let (Some(radius), Some(length)) =
        (num("b.tool_radius_mm", crate::forms::Unit::Mm), num("b.approach_length_mm", crate::forms::Unit::Mm))
    else {
        if let Some(p) = app.panel_mut() {
            p.error = Some(lang.t("bossAccess.failed").to_owned());
        }
        return;
    };
    // The core's limits, said here because the study is not asked outside them.
    for (key, value, lo, hi) in [("b.tool_radius_mm", radius, 1.0, 30.0), ("b.approach_length_mm", length, 5.0, 300.0)] {
        if !(lo..=hi).contains(&value) {
            return refuse_box(app, key, crate::forms::Unit::Mm, (lo, hi), None);
        }
    }
    let mount = t.get("b.mount").cloned().unwrap_or_default();
    let on = |k: &str| t.get(k).map(String::as_str) == Some("true");
    let mut configuration = serde_json::json!({
        "tool_radius_mm": radius,
        "approach_length_mm": length,
        "include_frame_tubes": on("b.include_frame_tubes"),
        "include_seat_tube": on("b.include_seat_tube"),
        "include_rear_rack": on("b.include_rear_rack"),
    });
    if on("b.tool") {
        let outward: Vec<f64> = ["b.x", "b.y", "b.z"].iter().map(|a| num(a, crate::forms::Unit::Plain).unwrap_or(f64::NAN)).collect();
        if ((outward[0].powi(2) + outward[1].powi(2) + outward[2].powi(2)).sqrt() - 1.0).abs() > 1e-6 {
            if let Some(p) = app.panel_mut() {
                p.error = Some(lang.t("bossAccess.toolUnit").to_owned());
            }
            return;
        }
        let boss: u64 = t.get("b.boss").and_then(|s| s.parse().ok()).unwrap_or(1);
        configuration["tool_approach"] = serde_json::json!({"mount_id": mount, "boss_index": boss, "outward_direction": outward});
    }
    let document = app.doc().document.clone();
    let response = bikecraft_core::execute(
        &serde_json::json!({"contract_version": 1, "operation": "project.boss_access", "payload": {"document": document, "configuration": configuration}}),
        app.engine.resources(),
    );
    let mut last = configuration;
    last["mount"] = serde_json::json!(mount);
    let stamp = fingerprint(&document.to_string());
    let outward_error = response["errors"].as_array().into_iter().flatten().any(|e| e["path"] == "/payload/configuration/tool_approach");
    if let Some(p) = app.panel_mut() {
        p.sel.insert("boss.config".into(), last.to_string());
        p.sel.remove("boss.error");
        if response["ok"] == true {
            p.sel.insert("boss.report".into(), response["result"].to_string());
            p.sel.insert("boss.report.doc".into(), stamp);
        } else {
            p.sel.remove("boss.report");
            p.sel.insert("boss.error".into(), if outward_error { "bossAccess.toolOutward" } else { "bossAccess.failed" }.into());
        }
        p.error = None;
    }
    app.reset_draft();
}

/// A study's own check: the box it refuses, marked, with its limits, or with what was
/// typed there when that is not a number.
fn refuse_box(app: &mut BikeCraftApp, key: &str, unit: crate::forms::Unit, (lo, hi): (f64, f64), not_a_number: Option<String>) {
    let (lang, units) = (app.lang(), app.settings.units);
    let name = app.form().and_then(|form| form.field(key).map(|field| field.label.clone())).unwrap_or_default();
    let said = match not_a_number {
        Some(text) => lang.f("field_invalid", &[("field", &name), ("text", &text)]),
        None => {
            let bound = |v, upper| crate::forms::limit_text(lang, units, unit, v, upper);
            lang.f("geometry.range.closed", &[("field", &name), ("min", &bound(lo, false)), ("max", &bound(hi, true))])
        }
    };
    if let Some(p) = app.panel_mut() {
        p.error_field = p.draft_keys.iter().position(|k| k == key);
        p.error = Some(said);
    }
}

fn run_steering(app: &mut BikeCraftApp) {
    let t = typed_fields(app);
    let lang = app.lang();
    let units = app.settings.units;
    let num = |k: &str| t.get(k).and_then(|s| crate::forms::parse(units, crate::forms::Unit::Deg, s));
    for (key, lo, hi) in [("s.from_deg", -70.0, 70.0), ("s.to_deg", -70.0, 70.0), ("s.step_deg", 1.0, 35.0)] {
        if !num(key).is_some_and(|v| (lo..=hi).contains(&v)) {
            let typed = num(key).is_none().then(|| t.get(key).cloned().unwrap_or_default());
            return refuse_box(app, key, crate::forms::Unit::Deg, (lo, hi), typed);
        }
    }
    let (Some(from), Some(to), Some(step)) = (num("s.from_deg"), num("s.to_deg"), num("s.step_deg")) else { return };
    if from >= to {
        if let Some(p) = app.panel_mut() {
            p.error = Some(lang.t("cableStudy.badRange").to_owned());
        }
        return;
    }
    let mut moving = serde_json::Map::new();
    for (k, v) in &t {
        let Some((route, index)) = k.strip_prefix("mv:").and_then(|r| r.rsplit_once(':')) else { continue };
        if v == "true" {
            let list = moving.entry(route.to_owned()).or_insert_with(|| serde_json::json!([]));
            if let (Some(a), Ok(i)) = (list.as_array_mut(), index.parse::<u64>()) {
                a.push(serde_json::json!(i));
            }
        }
    }
    if moving.is_empty() {
        if let Some(p) = app.panel_mut() {
            p.error = Some(lang.t("cableStudy.selectPoint").to_owned());
        }
        return;
    }
    let mut configuration = serde_json::json!({"moving_waypoints": moving, "from_deg": from, "to_deg": to, "step_deg": step});
    if t.get("s.bottles").map(String::as_str) == Some("true") {
        configuration["include_frame_bottles"] = serde_json::json!(true);
    }
    let document = app.doc().document.clone();
    let response = bikecraft_core::execute(
        &serde_json::json!({"contract_version": 1, "operation": "project.cable_steering", "payload": {"document": document, "configuration": configuration}}),
        app.engine.resources(),
    );
    let budget = response["errors"][0]["message"].as_str().is_some_and(|m| m.contains("Bottle clearance study exceeds"));
    let stamp = fingerprint(&document.to_string());
    if let Some(p) = app.panel_mut() {
        p.sel.insert("steer.config".into(), configuration.to_string());
        p.sel.remove("steer.error");
        if response["ok"] == true {
            p.sel.insert("steer.report".into(), response["result"].to_string());
            p.sel.insert("steer.report.doc".into(), stamp);
        } else {
            p.sel.remove("steer.report");
            p.sel.insert("steer.error".into(), if budget { "cableStudy.bottleBudget" } else { "cableStudy.failed" }.into());
        }
        p.error = None;
    }
    app.reset_draft();
}

/// Deferred SC2-7 routing actions (`add_steering_route`, `go_to_route`, `add_bottle_mount`, `edit_bottles`).
/// Returns `(outcome, open_bottles_mount_id)` so `diagram.rs` runs `apply_panel` in primary.
#[inline(never)]
pub(in crate::forms) fn routing_action(
    app: &mut BikeCraftApp,
    key: &str,
    default_mount: Option<Value>,
) -> (Option<crate::forms::Outcome>, Option<String>) {
    let lang = app.lang();
    match key {
        "add_steering_route" => {
            let routes = app.doc().document["cables"]["routes"].as_array().cloned().unwrap_or_default();
            let id = (1usize..)
                .map(|i| ["percorso-", &i.to_string()].concat())
                .find(|id| !routes.iter().any(|x| x["id"] == id.as_str()))
                .unwrap_or_default();
            let scene = &app.doc().drawing.scene;
            let ht_pts = scene["editable_parts"]["head_tube"]["side"]["points"].as_array();
            let hb = ht_pts
                .and_then(|a| a.first()?.as_array())
                .and_then(|p| Some([p.first()?.as_f64()?, -p.get(1)?.as_f64()?]))
                .unwrap_or([420.0, 420.0]);
            let ht = ht_pts
                .and_then(|a| a.last()?.as_array())
                .and_then(|p| Some([p.first()?.as_f64()?, -p.get(1)?.as_f64()?]))
                .unwrap_or([380.0, 560.0]);
            let [x1, z1, x2, z2, x3, z3] = [
                (hb[0] * 0.55).round().to_string(),
                (hb[1] * 0.55).round().to_string(),
                (ht[0] - 10.0).round().to_string(),
                (ht[1] - 25.0).round().to_string(),
                (ht[0] + 65.0).round().to_string(),
                (ht[1] + 55.0).round().to_string(),
            ];
            let route_json = crate::i18n::fill(
                text(lang, "cable_steering", "route_tpl"),
                &[("id", &id), ("x1", &x1), ("z1", &z1), ("x2", &x2), ("z2", &z2), ("x3", &x3), ("z3", &z3)],
            );
            let mut values = routes;
            if let Ok(v) = serde_json::from_str::<Value>(&route_json) {
                values.push(v);
            }
            let out = app
                .engine
                .operation("assembly.cables", serde_json::json!({"document": app.doc().document, "changes": {"routes": values}}))
                .map(Some)
                .map_err(|e| crate::forms::tubi::cable_error(app, &app.doc().document, &e));
            if out.is_ok() {
                if let Some(p) = app.panel_mut() {
                    p.sel.insert("view".into(), "steering".into());
                    p.sel.insert("steer.config".into(), crate::i18n::fill(text(lang, "cable_steering", "steer_tpl"), &[("id", &id)]));
                }
            }
            (Some(out), None)
        }
        "go_to_route" => {
            if let Some(id) =
                app.doc().document["cables"]["routes"].as_array().and_then(|a| a.first()?.get("id")?.as_str().map(str::to_owned))
            {
                if let Some(p) = app.panel_mut() {
                    p.sel.insert("view".into(), "lines".into());
                    p.sel.insert("item".into(), ["r:", &id].concat());
                }
                app.reset_draft();
            }
            (Some(Ok(None)), None)
        }
        "add_bottle_mount" => {
            let doc = &app.doc().document;
            let mut list = doc["accessories"].as_array().cloned().unwrap_or_default();
            let Some(id) = (1usize..=25).map(|i| ["attacco-", &i.to_string()].concat()).find(|id| list.iter().all(|row| row["id"] != *id))
            else {
                return (Some(Err(lang.t("componenti.mountLimit").to_string())), None);
            };
            let Some(mut mount) = default_mount else {
                return (None, None);
            };
            mount["id"] = Value::String(id.clone());
            list.push(mount);
            let out = app.engine.operation("assembly.accessories", serde_json::json!({"document": doc, "mounts": list})).map(Some).map_err(|e| crate::forms::tubi::cable_error(app, &app.doc().document, &e));
            if out.is_ok() {
                if let Some(p) = app.panel_mut() {
                    p.sel.insert("view".into(), "boss".into());
                    p.sel.insert("boss.config".into(), ["{\"mount\":\"", &id, "\"}"].concat());
                }
            }
            (Some(out), None)
        }
        "edit_bottles" => {
            let mount_id = app
                .form()
                .zip(app.panel())
                .and_then(|(f, p)| {
                    f.fields.iter().position(|field| field.key == "b.mount").and_then(|i| p.draft.get(i)).filter(|s| !s.is_empty()).cloned()
                })
                .or_else(|| app.doc().document["accessories"].as_array().and_then(|a| a.first()?.get("id")?.as_str().map(str::to_owned)))
                .unwrap_or_default();
            (None, Some(mount_id))
        }
        "run_boss" => {
            run_boss(app);
            (Some(Ok(None)), None)
        }
        "run_steering" => {
            run_steering(app);
            (Some(Ok(None)), None)
        }
        _ => (None, None),
    }
}
