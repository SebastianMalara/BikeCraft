//! Stay plane selector and the seatstay panel preview.
use super::{Behaviour, Ctx, Field, Form, Kind};
use crate::{app::BikeCraftApp, i18n::Lang, settings::Units};
use bikecraft_presentation::stay_plane::{plan, Plan};
use serde_json::Value;
use std::{cell::RefCell, fmt::Write, rc::Rc};

type Cached = ((String, bool, bool), Option<Rc<Plan>>);
thread_local! {
    static LAST: RefCell<Option<Cached>> = const { RefCell::new(None) };
}

pub(super) fn view(c: &Ctx, f: &mut Form, chain: bool, side: &str) {
    let choice = c.sel("diagram_view", "side");
    let options = [("side", c.t("plan.side")), ("plan", c.t("plan.plan"))];
    f.push(Field::new("diagram_view", c.t("plan.view"), Kind::Switch(options), &choice).behaviour(Behaviour::Selector));
    if choice != "plan" {
        return;
    }
    f.schematic = false;
    if c.scene()["effective_geometry"]["chainstay_layout"] == "legacy_yoke" {
        f.heading(&c.t("plan.yoke"));
        return;
    }
    if chain {
        return; // The Project canvas is the chainstay plan preview.
    }
    let doc = c.app.doc();
    let drive = side == "drive";
    let key = (doc.history.revision().to_owned(), chain, drive);
    let result = LAST.with_borrow_mut(|last| {
        if let Some((_, value)) = last.as_ref().filter(|(k, _)| *k == key) {
            return value.clone();
        }
        let value = plan(&doc.document, c.app.engine.resources(), chain, drive).ok().map(Rc::new);
        *last = Some((key, value.clone()));
        value
    });
    let Some(p) = result else {
        f.heading(&c.t("plan.na"));
        return;
    };
    let scale = (238. / (p.end_x - p.axle_x + 45.)).min(55. / p.half_width);
    let tx = 36. - scale * p.axle_x;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 164" font-size="14" fill="#24392d" text-anchor="middle"><g transform="translate({tx} 82) scale({scale})">{}</g>"##,
        p.markup
    );
    for (x, w) in [(23., p.old), (tx + 16., p.bb_width)].into_iter().take(if chain { 2 } else { 1 }) {
        let half = w * scale / 2.;
        write!(svg, r##"<path d="M{x} {}h-4h8h-4v{}h-4h8" stroke="#324539" fill="none"/>"##, 82. - half, 2. * half).unwrap();
    }
    let mut hint = format!("OLD {} ", c.mm(Some(p.old)));
    if chain {
        write!(
            hint,
            "· {} {}\n{}",
            c.t("geometry.field.bb_width"),
            c.mm(Some(p.bb_width)),
            p.ring.map_or_else(
                || c.t("plan.noRing"),
                |(i, outer)| c
                    .lang
                    .f(if outer { "rear.target.chainringOuter" } else { "rear.target.ringPitch" }, &[("index", &(i + 1).to_string())])
            )
        )
        .unwrap();
    }
    let precision = if c.units == crate::settings::Units::Inches { 3 } else { 2 };
    let number = |mm| format!("{:.*}", precision, c.units.show(mm));
    for (ring, key) in [(false, "rear.target.tyre"), (true, "plan.ring")] {
        if (!ring || p.ring.is_some()) && !p.gaps.iter().any(|g| g.ring == ring) {
            write!(hint, "\n{} · {}", c.t(key), c.t("plan.na")).unwrap();
        }
    }
    let unit = c.units.suffix();
    for g in &p.gaps {
        let x = tx + g.at[0] * scale;
        let y = 82. + g.at[1] * scale;
        let lx = if g.ring { 224 } else { 95 };
        let (ly, base) = if g.drive { (143, 159) } else { (21, 15) };
        let low = number(g.lower);
        write!(svg,r##"<path d="M{x} {y}L{lx} {ly}h-26h52" stroke="#88562f" fill="none"/><circle cx="{x}" cy="{y}" r="2.5" fill="#88562f"/><text x="{lx}" y="{base}">{low} {unit}</text>"##).unwrap();
    }
    if let Some(g) = p.gaps.iter().min_by(|a, b| a.lower.total_cmp(&b.lower)) {
        let target = c.t(if g.ring { "plan.ring" } else { "rear.target.tyre" });
        let side = c.t(if g.drive { "plan.drive" } else { "plan.left" });
        write!(hint, "\n⚠ {} · {target} · {side}\n{} … {} {}", c.t("plan.worst"), number(g.lower), number(g.upper), c.units.suffix())
            .unwrap();
    }
    svg.push_str("</svg>");
    let marks = vec![('A', [0.23, if drive { 0.77 } else { 0.23 }]), ('B', [if chain { 0.075 } else { 0.94 }, 0.5])];
    let kind = Kind::Diagram { svg, height: 175., marks };
    f.push(Field::new("stay_plan", c.t(&format!("plan.{side}")), kind, "").hint(hint));
}

pub(crate) fn active(app: &BikeCraftApp) -> bool {
    app.workspace == 0
        && app.panel_shown()
        && !app.view3d
        && app.panel().is_some_and(|p| p.cmd == "chainstays" && p.sel.get("diagram_view").is_some_and(|view| view == "plan"))
}

pub(crate) fn independent(app: &BikeCraftApp) -> bool {
    app.doc().drawing.scene["effective_geometry"]["rear_triangle"]["chain_stays_per_side"] == true
}

pub(crate) fn selected_side(app: &BikeCraftApp) -> &'static str {
    if independent(app) && app.panel().and_then(|p| p.sel.get("side")).is_some_and(|side| side == "left") {
        "left"
    } else {
        "drive"
    }
}

pub(crate) fn locked(scene: &Value) -> bool {
    let c = &scene["constraints"];
    c["frame_locked"] == true || c["locked_fields"].as_array().is_some_and(|fields| fields.iter().any(|f| f == "rear_triangle"))
}

/// Ignore sub-micron numerical residue from projecting catalogue bends.
pub(crate) fn vertical_offset(mm: f64) -> f64 {
    if mm.abs() <= 0.001 {
        0.0
    } else {
        mm
    }
}

pub(crate) fn clearance_labels(lang: Lang, units: Units, projection: &Plan, drive: bool) -> [(String, bool); 2] {
    [false, true].map(|ring| {
        let bounds = projection.gaps.iter().find(|g| g.drive == drive && g.ring == ring).map(|g| [g.lower, g.upper]);
        clearance_label(lang, units, ring, bounds, projection.ring.is_some(), projection.nominal_tyre)
    })
}

pub(crate) fn clearances(lang: Lang, units: Units, scene: &Value, role: &str) -> [String; 2] {
    let have_ring = scene["drivetrain"]["primitives"]
        .as_array()
        .is_some_and(|p| p.iter().any(|r| r["id"].as_str().is_some_and(|id| id.starts_with("chainring_"))));
    [false, true].map(|ring| {
        let bounds = bikecraft_presentation::stay_plane::clearance(scene, role, ring);
        clearance_label(lang, units, ring, bounds, have_ring, false).0
    })
}

fn clearance_label(lang: Lang, units: Units, ring: bool, bounds: Option<[f64; 2]>, have_ring: bool, nominal_tyre: bool) -> (String, bool) {
    let label = lang.t(if ring {
        "plan.ring"
    } else if nominal_tyre {
        "plan.nominalTyre"
    } else {
        "rear.target.tyre"
    });
    let Some([low, high]) = bounds else {
        let reason = lang.t(if ring && !have_ring { "plan.noRing" } else { "plan.na" });
        return (format!("{label} · {reason}"), false);
    };
    let precision = if units == Units::Inches { 3 } else { 2 };
    let number = |mm| format!("{:.*}", precision, units.show(mm));
    let distance = if high - low > 0.05 { format!("{}…{}", number(low), number(high)) } else { number(low) };
    let status = if low < 0.0 {
        lang.t("plan.interference")
    } else if low < if ring { 2.0 } else { 4.0 } {
        lang.t("plan.tight")
    } else {
        ""
    };
    let value = format!("{label} {distance} {}", units.suffix());
    if status.is_empty() {
        (value, false)
    } else {
        (format!("⚠ {value} · {status}"), true)
    }
}
