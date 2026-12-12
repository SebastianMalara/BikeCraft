//! Plate outlines use the exporter's absolute DXF coordinates. Only the SVG
//! transform flips Z and fits the drawing into the available space.
use super::{Behaviour, Ctx, Field, Form, Kind, Value};
use bikecraft_core::dropout_plate;
use std::fmt::Write;

pub(super) fn dropout(c: &Ctx, f: &mut Form, slider: bool, eligible: bool) {
    let d = &c.scene()["rear_triangle"]["dropouts"];
    if slider {
        let n = |k: &str| d[k].as_f64().unwrap_or_default();
        let (min, max, pos) = (n("slider_min_mm"), n("slider_max_mm"), n("slider_position_mm"));
        // Frame X is forward. Positive travel moves the axle rearward.
        let x = if max > min { 250. - 200. * (pos - min) / (max - min) } else { 150. };
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 94" fill="#24392d" text-anchor="middle" font-size="14">
<path d="M25 42H275m-8 -5 8 5-8 5M50 32V52M250 32V52" fill="none" stroke="#324539" stroke-width="2"/>
<circle cx="{x}" cy="42" r="7" stroke="#20756c" stroke-width="4" fill="white"/>
<text x="50" y="71">{}</text><text x="250" y="71">{}</text><text x="150" y="88">{}</text></svg>"##,
            c.mm(Some(max)),
            c.mm(Some(min)),
            c.mm(Some(pos))
        );
        let marks = vec![('A', [0.5, 0.16]), ('B', [0.83, 0.16]), ('C', [0.17, 0.16])];
        f.push(Field::new("slider_axis", c.t("rear.slider.position"), Kind::Diagram { svg, height: 104., marks }, ""));
        return;
    }
    if !eligible {
        f.heading(&c.t("plate.hubSeat"));
        return;
    }
    let Ok(profiles) = dropout_plate::profiles(d) else {
        f.heading(&c.t("plate.missing"));
        return;
    };
    let side = c.sel("diagram_view", "left");
    let options = [("left", c.t("plate.left")), ("drive", c.t("rear.side.drive"))];
    f.push(Field::new("diagram_view", c.t("plate.preview"), Kind::Switch(options), &side).behaviour(Behaviour::Selector));
    let p = &profiles[usize::from(side == "drive")];
    let [ox, oz] = dropout_plate::dxf_origin(&profiles, p.side);
    let (w, h) = (p.length_mm, p.height_mm);
    let min = (ox - w / 2.).min(0.);
    let scale = (218. / (ox + w / 2. - min)).min(111. / h);
    let x = 150. - (min + ox + w / 2.) * scale / 2.;
    let right = x + (ox + w / 2.) * scale;
    let left = x + (ox - w / 2.) * scale;
    let bottom = 75. + h * scale / 2.;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 177" fill="#24392d" font-size="14">
<g transform="translate({x} 75) scale({scale} -{scale})" stroke="#24392d" stroke-width="{}"><polygon fill="#c6d9cd" points=""##,
        1.5 / scale
    );
    for [dx, dz] in p.outline() {
        write!(svg, "{},{} ", ox + dx, oz + dz).unwrap();
    }
    svg.push_str("\"/>");
    if p.side == "drive" {
        let hanger = &d["fittings"]["hanger"];
        if let (Some(cx), Some(cz), Some(l), Some(height)) =
            (hanger["x_mm"].as_f64(), hanger["z_mm"].as_f64(), hanger["length_mm"].as_f64(), hanger["height_mm"].as_f64())
        {
            write!(
                svg,
                r##"<rect x="{}" y="{}" width="{l}" height="{height}" fill="#ac7141" opacity=".45"/>"##,
                ox + cx - l / 2.,
                oz + cz - height / 2.
            )
            .unwrap();
        }
    }
    for hole in &p.holes {
        write!(
            svg,
            r#"<circle data-hole="{}" cx="{}" cy="{}" r="{}" fill="white"/>"#,
            hole.role,
            ox + hole.x_mm,
            oz + hole.z_mm,
            hole.diameter_mm / 2.
        )
        .unwrap();
    }
    write!(
        svg,
        r##"</g><g stroke="#88562f" stroke-width="1.6" fill="none">
<path d="M{x} 84V43m-4 7 4-7 4 7M{} 75h41m-7-4 7 4-7 4"/>
<path d="M{left} {bottom}V144H{right}V{bottom}M{right} {}h9V{bottom}h-9"/></g>
<text x="{}" y="71">X</text><text x="{}" y="39">Z</text></svg>"##,
        x - 9.,
        150. - bottom,
        x + 34.,
        x - 4.
    )
    .unwrap();
    let marks = vec![('A', [((left + right) / 600.) as f32, 0.90]), ('B', [((right + 24.) / 300.) as f32, 0.42])];
    let size = format!("{} × {} · X {} · Z {}", c.mm(Some(w)), c.mm(Some(h)), c.mm(Some(ox)), c.mm(Some(oz)));
    f.push(Field::new("plate_profile", size, Kind::Diagram { svg, height: 186., marks }, "").hint(c.t("plate.dxf")));
}

pub(super) fn kickstand(c: &Ctx, f: &mut Form, p: &Value, letter: char) {
    let (Some(l), Some(w), Some(pitch), Some(front), Some(holes)) = (
        p["length_mm"].as_f64(),
        p["width_mm"].as_f64(),
        p["hole_spacing_mm"].as_f64(),
        p["front_edge_mm"].as_f64(),
        p["holes"].as_array(),
    ) else {
        f.heading(&c.t("plan.na"));
        return;
    };
    let scale = (172. / l).min(92. / w);
    let x = l * scale / 2.;
    let y = w * scale / 2.;
    let half = pitch * scale / 2.;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 154" fill="#24392d" font-size="14" text-anchor="middle">
<g transform="translate(128 60)"><rect x="-{x}" y="-{y}" width="{}" height="{}" fill="#c6d9cd" stroke="#24392d"/>
<path d="M{x} -{y}V{y}M-{half} 0V60H{half}V0" fill="none" stroke="#88562f" stroke-width="1.6"/>
<text x="0" y="80">{}</text>"##,
        2. * x,
        2. * y,
        c.mm(Some(pitch))
    );
    for hole in holes {
        if let (Some(dx), Some(d)) = (hole["x_mm"].as_f64(), hole["diameter_mm"].as_f64()) {
            write!(svg, r##"<circle cx="{}" cy="0" r="{}" fill="white" stroke="#24392d"/>"##, dx * scale, d * scale / 2.).unwrap();
        }
    }
    write!(svg, r##"<path d="M{x} 0H147m-7 -4 7 4-7 4" stroke="#88562f" fill="none"/></g></svg>"##).unwrap();
    let marks = vec![(letter, [0.81, 0.39])];
    let mut title = format!("{} · {}", crate::forms::clean(c.lang.t("rear.kickstand.frontEdge")), c.mm(Some(front)));
    if p["asymmetric"] == true {
        for side in ["left", "drive"] {
            let at = &p["attachments_mm"][side];
            if let (Some(x), Some(z)) = (at[0].as_f64(), at[2].as_f64()) {
                write!(title, "\n{} · BB (XZ) {}", c.t(&format!("plan.{side}")), c.mm(Some(x.hypot(z)))).unwrap();
            }
        }
        write!(title, "\n{} · {} / {}", c.t("plate.fromEdge"), c.mm(Some((l - pitch) / 2.)), c.mm(Some((l + pitch) / 2.))).unwrap();
    }
    f.push(Field::new("kickstand_plan", title, Kind::Diagram { svg, height: 162., marks }, ""));
}
