//! Same review finding labels and owning-control destinations as Studio.
use crate::{
    area::{Panel, Request},
    i18n::I18n,
};
use serde_json::{json, Value};
#[derive(Clone, Debug)]
pub(super) struct Check {
    pub label: String,
    pub panel: Panel,
    pub request: Request,
}
pub(super) fn findings(preview: &Value, tr: &I18n) -> Vec<Check> {
    preview["project_review"]["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let kind = f["kind"].as_str()?;
            let subject = f["subject"].as_str().unwrap_or_default();
            let (key, part, panel, request) = match kind {
                "fork_axle_diameter_missing" => (
                    "projectChecks.axle",
                    None,
                    Panel::Cockpit,
                    Request::OpenWith {
                        id: "component-focus".into(),
                        payload: json!({"field":"fork_axle_diameter_mm"}),
                    },
                ),
                "fender_tire_overlap" if ["front", "rear"].contains(&subject) => (
                    "projectChecks.fender",
                    Some(format!("fender.{subject}")),
                    Panel::Wheels,
                    Request::Open(format!("fender-{subject}")),
                ),
                "rack_overlap" => ("projectChecks.rack", None, Panel::Tubes, Request::Open("rack".into())),
                "cargo_overlap" => {
                    let part = match subject {
                        "frame_bag" => "cargo.bag.title",
                        "rack_load" => "cargo.load.title",
                        "pannier_left" => "cargo.pannier.left",
                        "pannier_right" => "cargo.pannier.right",
                        _ => return None,
                    };
                    ("projectChecks.cargo", Some(part.into()), Panel::Tubes, Request::Open(format!("cargo:{subject}")))
                }
                "cage_boss_count" | "cage_boss_misalignment" => (
                    if kind == "cage_boss_count" {
                        "projectChecks.cageNeedsBosses"
                    } else {
                        "projectChecks.cageMisaligned"
                    },
                    None,
                    Panel::Tubes,
                    Request::Open(format!("accessory:{subject}")),
                ),
                "rear_member_tire_overlap" | "stay_drivetrain_overlap" => (
                    if kind == "rear_member_tire_overlap" {
                        "projectChecks.rearTyre"
                    } else {
                        "projectChecks.rearDrivetrain"
                    },
                    Some(format!("rear.part.{subject}")),
                    Panel::Tubes,
                    Request::OpenWith { id: "rear-review".into(), payload: json!({"part":subject}) },
                ),
                "rear_wheel_side_overlap" => (
                    "projectChecks.rearGap",
                    match subject {
                        "seat_tube" => Some("geometry.clearance.seatTube".into()),
                        "bb_shell" => Some("geometry.clearance.bbShell".into()),
                        _ => None,
                    },
                    Panel::Geometry,
                    Request::OpenWith { id: "geometry-focus".into(), payload: json!({"field":"rear_wheel_gap"}) },
                ),
                _ => return None,
            };
            let label = if kind.starts_with("cage_boss_") {
                tr.f(key, &[("id", subject)])
            } else {
                tr.f(key, &[("part", &part.map_or(String::new(), |p| tr.t(&p)))])
            };
            Some(Check { label, panel, request })
        })
        .collect()
}
