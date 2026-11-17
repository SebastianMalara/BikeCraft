//! Mounted drivetrain component forms, with Studio defaults and conditional fields.
use super::{
    controls::{self, Edits},
    study_ui as s,
};
use crate::area::Cx;
use eframe::egui;
use serde_json::{json, Value};

pub(super) fn merge(current: &Value, edits: &Edits) -> Value {
    let mut next = current.clone();
    for (k, v) in &edits.changes {
        next[k] = v.clone();
    }
    next
}
pub(super) fn integer(
    ui: &mut egui::Ui,
    cx: &Cx,
    edits: &mut Edits,
    current: &Value,
    key: &str,
    label: &str,
    range: std::ops::RangeInclusive<i64>,
) {
    ui.horizontal(|ui| {
        let label = ui.label(cx.t(label));
        let mut v = current[key].as_i64().unwrap_or(0);
        let r = ui.add(egui::DragValue::new(&mut v).range(range)).labelled_by(label.id);
        if r.changed() {
            edits.changes.insert(key.into(), json!(v));
            edits.group = Some(key.into());
        }
        edits.ended |= r.drag_stopped() || r.lost_focus();
    });
}
pub(super) fn rear(ui: &mut egui::Ui, cx: &Cx, drive: &Value, resolved: &Value) -> Option<(Value, Edits)> {
    let current = &drive["rear_derailleur"];
    let mut mode = json!({"type":if current.is_object(){"study"}else{"none"}});
    let mut edits = Edits::default();
    edits.select(ui, cx.tr, &mode, "type", "drive.rearMounted", &[("none", "common.absent"), ("study", "drive.study")]);
    if let Some(v) = edits.changes.remove("type") {
        mode["type"] = v;
        if mode["type"] == "none" {
            return Some((Value::Null, edits));
        }
        return Some((json!({}), edits));
    }
    if !current.is_object() {
        return None;
    }
    for (key, label, min, max) in [
        ("pitch_gap_mm", "rearShift.pitchGap", 0., 80.),
        ("cage_length_mm", "rearShift.pulleySpacing", 25., 200.),
        ("cage_angle_deg", "rearShift.cageAngle", -75., 85.),
    ] {
        edits.bounded(ui, cx.tr, current, key, label, min..=max);
    }
    ui.weak(cx.t("drive.cageAngle"));
    if resolved.is_object() {
        let i = drive["selected_cog"].as_u64().unwrap_or(0) as usize;
        ui.label(s::text(
            cx,
            "rearShift.metrics",
            &[
                ("count", drive["cassette"][i]["teeth"].to_string()),
                ("gap", controls::compact(&resolved["pitch_gap_mm"], cx.tr, 1)),
                ("spacing", controls::compact(&resolved["cage_length_mm"], cx.tr, 1)),
            ],
        ));
        let key = match resolved["route"]["status"].as_str() {
            Some("resolved") => "rearShift.route",
            Some("overlapping_pitch_circles") => "rearShift.overlap",
            _ => "rearShift.obstructed",
        };
        ui.label(s::text(cx, key, &[("length", controls::compact(&resolved["route"]["length_mm"], cx.tr, 1))]));
    }
    ui.collapsing(cx.t("drive.pulleys"), |ui| {
        edits.bounded(ui, cx.tr, current, "guide_angle_deg", "rearShift.upperAngle", -60. ..=80.);
        integer(ui, cx, &mut edits, current, "guide_teeth", "rearShift.upperTeeth", 8..=30);
        integer(ui, cx, &mut edits, current, "tension_teeth", "rearShift.lowerTeeth", 8..=30);
        ui.weak(cx.t("drive.pulleyAngle"));
    });
    ui.weak(cx.t("drive.rearCaveat"));
    (!edits.changes.is_empty()).then(|| (merge(current, &edits), edits))
}
pub(super) fn front(ui: &mut egui::Ui, cx: &Cx, drive: &Value, resolved: &Value) -> Option<(Value, Edits)> {
    let saved = &drive["front_derailleur"];
    let current = if saved.is_object() { saved.clone() } else { json!({"mount_family":"none"}) };
    let mut edits = Edits::default();
    edits.select(
        ui,
        cx.tr,
        &current,
        "mount_family",
        "drive.frontMount",
        &[
            ("none", "common.absent"),
            ("braze_on", "drive.brazeOn"),
            ("clamp", "drive.clamp"),
            ("direct", "drive.direct"),
        ],
    );
    if edits.changes.contains_key("mount_family") {
        let next = merge(&current, &edits);
        return Some((if next["mount_family"] == "none" { Value::Null } else { next }, edits));
    }
    if !saved.is_object() {
        return None;
    }
    edits.bounded(ui, cx.tr, &current, "mount_height_mm", "frontShift.height", 25. ..=300.);
    if current["mount_family"] == "direct" {
        edits.bounded(ui, cx.tr, &current, "direct_spacing_mm", "frontShift.spacing", 12. ..=50.);
    }
    let mount = &resolved["mount"];
    let key = match mount["status"].as_str() {
        Some("resolved") => {
            if mount["clamp_diameter_mm"].is_null() {
                "frontShift.positioned"
            } else {
                "frontShift.clampDiameter"
            }
        }
        Some("outside_seat_tube") => "frontShift.outside",
        _ => "frontShift.needsRound",
    };
    if mount.is_object() {
        ui.label(s::text(cx, key, &[("value", controls::number(&mount["clamp_diameter_mm"], cx.tr))]));
    }
    let mut cage = current["show_cage"] != false;
    if ui.checkbox(&mut cage, cx.t("drive.showCage")).changed() {
        edits.changes.insert("show_cage".into(), json!(cage));
        edits.ended = true;
    }
    let key = match resolved["cage_status"].as_str() {
        Some("hidden") => "frontShift.hidden",
        Some("requires_multiple_chainrings") => "frontShift.needsRing",
        _ => "frontShift.metrics",
    };
    if resolved.is_object() {
        let i = resolved["active_chainring_index"].as_u64().unwrap_or(0) as usize;
        ui.label(s::text(
            cx,
            key,
            &[
                ("count", drive["chainrings"][i]["teeth"].to_string()),
                ("gap", controls::number(&resolved["active_pitch_gap_mm"], cx.tr)),
            ],
        ));
    }
    if cage {
        edits.bounded(ui, cx.tr, &current, "pitch_gap_mm", "frontShift.pitchGap", 0. ..=40.);
        ui.collapsing(cx.t("drive.cageDimensions"), |ui| {
            edits.select(
                ui,
                cx.tr,
                &current,
                "swing",
                "drive.shiftMotion",
                &[("radial_and_lateral", "drive.radialLateral"), ("lateral", "drive.lateral")],
            );
            for (key, label, min, max) in [
                ("cage_length_mm", "frontShift.cageLength", 25., 120.),
                ("cage_width_mm", "frontShift.cageWidth", 5., 35.),
                ("cage_angle_deg", "frontShift.cageAngle", -15., 60.),
                ("cage_yaw_deg", "frontShift.cageYaw", -20., 20.),
            ] {
                edits.bounded(ui, cx.tr, &current, key, label, min..=max);
            }
        });
    }
    ui.weak(cx.t("drive.frontCaveat"));
    (!edits.changes.is_empty()).then(|| (merge(&current, &edits), edits))
}
pub(super) fn shoe_defaults() -> Value {
    json!({"mounting":"platform","fore_aft_reference":"toe","length_mm":270,"width_mm":100,"fore_aft_mm":95,"height_mm":48,"lateral_offset_mm":0,"pitch_deg":0,"yaw_deg":0,"cleat_length_mm":35,"cleat_width_mm":35,"cleat_stack_mm":6})
}
pub(super) fn shoe_reference(current: &Value, reference: &str) -> Value {
    let mut v = current.clone();
    if current["fore_aft_reference"] != reference {
        v["fore_aft_reference"] = json!(reference);
        v["fore_aft_mm"] = json!(
            ((current["length_mm"].as_f64().unwrap_or(270.) - current["fore_aft_mm"].as_f64().unwrap_or(95.)) * 1e9)
                .round()
                / 1e9
        );
    }
    v
}
pub(super) fn shoe(ui: &mut egui::Ui, cx: &Cx, side: &str, saved: &Value, result: &Value) -> Option<(Value, Edits)> {
    let mut mode = json!({"mounting":saved["mounting"].as_str().unwrap_or("none")});
    let mut edits = Edits::default();
    edits.select(
        ui,
        cx.tr,
        &mode,
        "mounting",
        if side == "left" { "drive.leftShoe" } else { "drive.rightShoe" },
        &[("none", "drive.noShoe"), ("platform", "drive.platform"), ("clipless", "drive.clipless")],
    );
    if let Some(v) = edits.changes.remove("mounting") {
        mode["mounting"] = v;
        if mode["mounting"] == "none" {
            return Some((Value::Null, edits));
        }
        let mut next = if saved.is_object() { saved.clone() } else { shoe_defaults() };
        next["mounting"] = mode["mounting"].clone();
        return Some((next, edits));
    }
    if !saved.is_object() {
        return None;
    }
    for (key, label, min, max) in [("length_mm", "shoe.length", 120., 400.), ("width_mm", "shoe.width", 40., 170.)] {
        edits.bounded(ui, cx.tr, saved, key, label, min..=max);
    }
    edits.select(
        ui,
        cx.tr,
        saved,
        "fore_aft_reference",
        "drive.reference",
        &[("toe", "drive.toe"), ("heel", "drive.heel")],
    );
    if let Some(v) = edits.changes.remove("fore_aft_reference") {
        return Some((shoe_reference(saved, v.as_str().unwrap()), edits));
    }
    edits.bounded(
        ui,
        cx.tr,
        saved,
        "fore_aft_mm",
        if saved["fore_aft_reference"] == "heel" { "shoe.heelDistance" } else { "shoe.toeDistance" },
        0. ..=400.,
    );
    if result.is_object() {
        ui.label(s::text(
            cx,
            "shoe.metrics",
            &[
                ("toe", controls::number(&result["axle_to_toe_mm"], cx.tr)),
                ("heel", controls::number(&result["axle_to_heel_mm"], cx.tr)),
            ],
        ));
    }
    ui.collapsing(cx.t("drive.shoeEnvelope"), |ui| {
        for (key, label, min, max) in [
            ("height_mm", "shoe.height", 15., 130.),
            ("lateral_offset_mm", "shoe.lateral", -30., 30.),
            ("pitch_deg", "shoe.pitch", -45., 45.),
            ("yaw_deg", "shoe.yaw", -30., 30.),
        ] {
            edits.bounded(ui, cx.tr, saved, key, label, min..=max);
        }
        if saved["mounting"] == "clipless" {
            for (key, label, min, max) in [
                ("cleat_length_mm", "shoe.cleatLength", 15., 95.),
                ("cleat_width_mm", "shoe.cleatWidth", 15., 90.),
                ("cleat_stack_mm", "shoe.cleatStack", 1., 30.),
            ] {
                edits.bounded(ui, cx.tr, saved, key, label, min..=max);
            }
        }
    });
    if edits.changes.is_empty() {
        return None;
    }
    let next = merge(saved, &edits);
    let distance = next["fore_aft_mm"].as_f64().unwrap_or(0.);
    if distance <= 0. || distance >= next["length_mm"].as_f64().unwrap_or(0.) {
        ui.colored_label(egui::Color32::RED, cx.t("shoe.invalidDistance"));
        return None;
    }
    Some((next, edits))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_toe_heel_keeps_the_same_contact_and_the_two_feet_stay_independent() {
        let mut p = crate::project::road();
        p.edit("assembly.drivetrain", json!({"changes":{"pedal_fit":{"left":shoe_defaults(),"right":null}}}), None)
            .unwrap();
        let before = p.document().clone();
        let foot = &p.document()["drivetrain"]["pedal_fit"]["left"];
        let next = shoe_reference(foot, "heel");
        assert_eq!(next["fore_aft_mm"], 175.);
        let datums = p.preview()["drivetrain"]["pedal_fit"]["feet"]["left"].clone();
        p.edit("assembly.drivetrain", json!({"changes":{"pedal_fit":{"left":next,"right":null}}}), None).unwrap();
        let now = &p.preview()["drivetrain"]["pedal_fit"]["feet"]["left"];
        assert_eq!(datums["axle_to_toe_mm"], now["axle_to_toe_mm"]);
        assert_eq!(datums["axle_to_heel_mm"], now["axle_to_heel_mm"]);
        assert!(p.document()["drivetrain"]["pedal_fit"]["right"].is_null());
        p.undo().unwrap();
        assert_eq!(p.document(), &before);
    }
}
