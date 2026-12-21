//! Stay plan selector and labels shared by the panel and canvas.
use super::{Behaviour, Ctx, Field, Form, Kind};
use crate::{app::BikeCraftApp, i18n::Lang, settings::Units};
use bikecraft_presentation::stay_plane::Plan;
use serde_json::Value;

pub(super) fn view(c: &Ctx, f: &mut Form) {
    let choice = c.sel("diagram_view", "side");
    let options = vec![("side", c.t("plan.side")), ("plan", c.t("plan.plan"))];
    f.push(Field::new("diagram_view", c.t("plan.view"), Kind::Switch(options), &choice).behaviour(Behaviour::Selector));
    if choice == "plan" {
        f.schematic = false; // The Project canvas hosts the stay plan.
        if c.scene()["effective_geometry"]["chainstay_layout"] == "legacy_yoke" {
            f.heading(&c.t("plan.yoke"));
        }
    }
}

pub(crate) fn family(cmd: &str) -> Option<&'static str> {
    match cmd {
        "chainstays" => Some("chain"),
        "seatstays" => Some("seat"),
        _ => None,
    }
}

pub(crate) fn active(app: &BikeCraftApp) -> bool {
    app.workspace == 0
        && app.panel_shown()
        && !app.view3d
        && app.panel().is_some_and(|p| family(p.cmd).is_some() && p.sel.get("diagram_view").is_some_and(|view| view == "plan"))
}

pub(crate) fn independent(app: &BikeCraftApp, family: &str) -> bool {
    app.doc().drawing.scene["stay_sides"][family]["per_side"] == true
}

pub(crate) fn selected_side(app: &BikeCraftApp, family: &str) -> &'static str {
    if independent(app, family) && app.panel().and_then(|p| p.sel.get("side")).is_some_and(|side| side == "left") {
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

pub(crate) fn clearance_labels(
    lang: Lang,
    units: Units,
    projection: &Plan,
    drive: bool,
    chain: bool,
) -> impl Iterator<Item = (String, bool)> + '_ {
    [false, true].into_iter().take(1 + usize::from(chain)).map(move |ring| {
        let bounds = projection.gaps.iter().find(|g| g.drive == drive && g.ring == ring).map(|g| [g.lower, g.upper]);
        clearance_label(lang, units, ring, bounds, projection.ring.is_some(), projection.nominal_tyre)
    })
}

pub(crate) fn clearances(lang: Lang, units: Units, scene: &Value, role: &str) -> Vec<String> {
    let chain = role.starts_with("chain_");
    let have_ring = scene["drivetrain"]["primitives"]
        .as_array()
        .is_some_and(|p| p.iter().any(|r| r["id"].as_str().is_some_and(|id| id.starts_with("chainring_"))));
    [false, true]
        .into_iter()
        .take(1 + usize::from(chain))
        .map(|ring| {
            let bounds = bikecraft_presentation::stay_plane::clearance(scene, role, ring);
            clearance_label(lang, units, ring, bounds, have_ring, false).0
        })
        .collect()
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
