//! Stay plan selector and labels shared by the panel and canvas.
use super::{Behaviour, Ctx, Field, Form, Kind};
use crate::{app::BikeCraftApp, i18n::Lang, settings::Units};
use bikecraft_presentation::stay_plane::Plan;
use serde_json::Value;

/// Geometry identity of the row inserted by the latest actual stay edit.
#[derive(Clone, Debug)]
pub(crate) struct BendKey {
    pub family: &'static str,
    pub side: &'static str,
    pub index: usize,
    pub fraction: f64,
}

/// Identity of the bend added in this opening, for the selection and focus.
#[derive(Clone, Debug, Default)]
pub(crate) struct StaySession {
    pub new_bend: Option<BendKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditKind {
    Add,
    Remove,
    Change,
    Other,
}

#[derive(Clone, Debug)]
pub(crate) struct EditContext {
    pub before_doc: Value,
    pub before_scene: Value,
    pub family: &'static str,
    pub side: &'static str,
}

pub(crate) fn session_pending(app: &BikeCraftApp) -> bool {
    app.panel().is_some_and(|p| family(p.cmd).is_some()) && app.panel_pending()
}

pub(crate) fn end_session(app: &mut BikeCraftApp) {
    if let Some(panel) = app.panel_mut().filter(|p| family(p.cmd).is_some()) {
        panel.stay_session = None;
    }
}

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
    if mm.abs() <= 0.001 { 0.0 } else { mm }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClearanceLocation {
    Canvas,
    Panel,
    Side,
}

pub(crate) fn clearance_labels(
    lang: Lang,
    units: Units,
    projection: &Plan,
    drive: bool,
    chain: bool,
    location: ClearanceLocation,
) -> impl Iterator<Item = (String, bool)> + '_ {
    [false, true].into_iter().take(1 + usize::from(chain)).map(move |ring| {
        let bounds = projection.gaps.iter().find(|g| g.drive == drive && g.ring == ring).map(|g| [g.lower, g.upper]);
        clearance_label(lang, units, ring, bounds, projection.ring.is_some(), projection.nominal_tyre, location)
    })
}

/// The values of `rings` (0 is H, 1 is I) alone on one line, in the full lines' numbers, and
/// whether one of them warns: what stands in for the lines that have no room.
pub(crate) fn clearance_short(lang: Lang, units: Units, projection: &Plan, drive: bool, rings: &[usize]) -> (String, bool) {
    let precision = if units == Units::Inches { 3 } else { 1 };
    let number = |mm| lang.number(units.show(mm), precision);
    let mut warn = false;
    let values: Vec<String> = rings
        .iter()
        .map(|&index| {
            let ring = index == 1;
            let badge = if ring { "I" } else { "H" };
            let Some(gap) = projection.gaps.iter().find(|g| g.drive == drive && g.ring == ring) else {
                return format!("{badge}\u{a0}—");
            };
            warn |= gap.lower < if ring { 2.0 } else { 4.0 };
            let (low, high) = (number(gap.lower), number(gap.upper));
            if low == high { format!("{badge}\u{a0}{low}") } else { format!("{badge}\u{a0}{low}…{high}") }
        })
        .collect();
    (format!("{}\u{a0}{}", values.join(" · "), units.suffix()), warn)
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
            clearance_label(lang, units, ring, bounds, have_ring, false, ClearanceLocation::Side).0
        })
        .collect()
}

fn clearance_label(
    lang: Lang,
    units: Units,
    ring: bool,
    bounds: Option<[f64; 2]>,
    have_ring: bool,
    nominal_tyre: bool,
    location: ClearanceLocation,
) -> (String, bool) {
    let label = lang.t(if location == ClearanceLocation::Canvas {
        if ring {
            "plan.sc2.ring"
        } else if nominal_tyre {
            "plan.sc2.nominalTyre"
        } else {
            "plan.sc2.fittedTyre"
        }
    } else if ring {
        "plan.ring"
    } else if nominal_tyre {
        "plan.nominalTyre"
    } else if location == ClearanceLocation::Panel {
        "plan.fittedTyre"
    } else {
        "rear.target.tyre"
    });
    let canvas = location != ClearanceLocation::Side;
    let badge = if ring { "I" } else { "H" };
    let Some([low, high]) = bounds else {
        let reason = lang.t(if ring && !have_ring {
            "plan.noRing"
        } else if canvas {
            "plan.sc2.unavailable"
        } else {
            "plan.na"
        });
        return (format!("{badge} · {label}{} {reason}", if canvas { ":" } else { " ·" }), false);
    };
    let precision = if units == Units::Inches { 3 } else { 1 };
    let number = |mm| lang.number(units.show(mm), precision);
    let low_text = number(low);
    let high_text = number(high);
    let distance = if low_text != high_text { format!("{low_text}…{high_text}") } else { low_text };
    let status = if low < 0.0 {
        lang.t("plan.interference")
    } else if low < if ring { 2.0 } else { 4.0 } {
        lang.t("plan.tight")
    } else {
        ""
    };
    let value = if canvas {
        format!("{badge} · {label}: {distance} {}", units.suffix())
    } else {
        format!("{badge} · {label} {distance} {}", units.suffix())
    };
    if status.is_empty() { (value, false) } else { (format!("⚠ {value} · {status}"), true) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ClearanceLocation::{Canvas, Side};

    /// The panel's note names its clearances with the drawing's letters.
    #[test]
    fn the_panel_clearances_carry_the_drawing_letters() {
        for (ring, badge) in [(false, "H"), (true, "I")] {
            let (measured, _) = clearance_label(Lang::En, Units::Millimetres, ring, Some([22.0, 23.0]), true, false, Side);
            let (missing, _) = clearance_label(Lang::En, Units::Millimetres, ring, None, true, false, Side);
            let (warned, warn) = clearance_label(Lang::En, Units::Millimetres, ring, Some([-1.0, 2.0]), true, false, Side);
            assert!(measured.starts_with(&format!("{badge} · ")), "{measured}");
            assert!(missing.starts_with(&format!("{badge} · ")), "{missing}");
            assert!(warn && warned.starts_with(&format!("⚠ {badge} · ")), "{warned}");
        }
    }

    #[test]
    fn clearance_text_is_exact_localized_and_startup_safe() {
        let (italian, warn) = clearance_label(Lang::It, Units::Millimetres, false, Some([22.16, 23.16]), false, true, Canvas);
        assert!(!warn);
        assert_eq!(italian, "H · Luce pneumatico posteriore (nominale): 22,2…23,2 mm");
        let (fitted, _) = clearance_label(Lang::It, Units::Millimetres, false, Some([22.16, 23.16]), false, false, Canvas);
        assert_eq!(fitted, "H · Luce pneumatico posteriore (effettivo): 22,2…23,2 mm");
        let (ring, _) = clearance_label(Lang::It, Units::Millimetres, true, None, false, false, Canvas);
        assert_eq!(ring, "I · Luce corona: Nessuna corona selezionata");
        let (interference, warn) = clearance_label(Lang::It, Units::Millimetres, false, Some([-1.0, 2.0]), false, true, Canvas);
        assert!(warn && interference.contains("Interferenza"));

        let expected = [
            (Lang::It, "Luce pneumatico posteriore (nominale)"),
            (Lang::En, "Rear tyre clearance (nominal)"),
            (Lang::De, "Hinterradreifen-Abstand (Nennmaß)"),
            (Lang::Es, "Holgura del neumático trasero (nominal)"),
            (Lang::Fr, "Garde au pneu arrière (nominal)"),
            (Lang::Pt, "Folga do pneu traseiro (nominal)"),
        ];
        for (lang, wording) in expected {
            for units in [Units::Millimetres, Units::Inches] {
                let (canvas, _) = clearance_label(lang, units, false, Some([22.16, 23.16]), false, true, Canvas);
                let (side, _) = clearance_label(lang, units, false, Some([22.16, 23.16]), false, true, Side);
                assert!(canvas.contains(wording), "{lang:?} {units:?}: {canvas}");
                assert!(!canvas.contains('?'), "{lang:?} {units:?}: {canvas}");
                assert!(!side.contains('?'), "{lang:?} {units:?}: {side}");
                assert!(!side.contains("plan.sc2"), "cold side view must use startup keys");
            }
        }
    }
}
