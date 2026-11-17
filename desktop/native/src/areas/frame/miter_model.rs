//! Joint availability, paired-end rules and result texts from Studio's miter tools.
use super::{
    model::Snapshot,
    study::{length, number},
};
use crate::{i18n::I18n, project::Project};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const JOINTS: [&str; 17] = [
    "top_head",
    "top_seat",
    "down_head",
    "down_bb",
    "down_bb_seat",
    "seat_left_seat",
    "seat_drive_seat",
    "chain_left_bb",
    "chain_drive_bb",
    "seat_left_dropout",
    "seat_drive_dropout",
    "chain_left_dropout",
    "chain_drive_dropout",
    "chain_bridge_drive",
    "chain_bridge_left",
    "seat_bridge_drive",
    "seat_bridge_left",
];
pub struct Joint {
    pub id: &'static str,
    pub enabled: bool,
    pub visible: bool,
    pub curved: bool,
    pub flange: bool,
    pub buildable: bool,
}
pub fn ordinary(project: &Project) -> bool {
    !Snapshot::new(project.preview(), project.document()).applied_special()
}
pub fn role(joint: &str) -> &str {
    joint.rsplit_once('_').map_or(joint, |(role, _)| role)
}
pub fn joints(preview: &Value, cnc: bool) -> Vec<Joint> {
    let rear = &preview["rear_triangle"];
    let topology = &preview["effective_geometry"]["topology"];
    JOINTS
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !cnc || *index < 13)
        .map(|(index, id)| {
            let rear_joint = index >= 5;
            let dropout = id.ends_with("_dropout");
            let bridge = index >= 13;
            let role = role(id);
            let side = if role.ends_with("_left") { "left" } else { "drive" };
            let flange = rear["stays"][role]["dropout_flange"].is_object();
            let eligible = if bridge {
                rear["bridges"][role]["segments"][0].is_object()
            } else {
                !dropout || flange || rear["dropouts"]["hood_envelopes"][side].is_object()
            };
            let omitted = (id.starts_with("top_") && topology["omit_top_tube"] == true)
                || (id.starts_with("down_") && topology["omit_down_tube"] == true);
            Joint {
                id,
                enabled: if rear_joint { rear.is_object() && eligible } else { cnc || !omitted },
                visible: !rear_joint || (rear.is_object() && eligible),
                curved: bridge && rear["bridges"][role]["segments"][0]["kind"] == "arc",
                flange,
                buildable: if bridge {
                    eligible
                } else if rear_joint {
                    rear.is_object() && (!dropout || rear["stays"][role]["dropout_flange"]["wall_mm"].is_number())
                } else {
                    !omitted
                },
            }
        })
        .collect()
}
pub fn paired(joint: &str, preview: &Value) -> Vec<&'static str> {
    match joint {
        "top_head" => vec!["top_seat"],
        "top_seat" => vec!["top_head"],
        "down_head" => vec!["down_bb", "down_bb_seat"],
        "down_bb" | "down_bb_seat" => vec!["down_head"],
        _ => {
            let role = role(joint);
            if preview["rear_triangle"]["stays"][role]["segments"].as_array().is_some_and(|s| s.len() == 1) {
                joints(preview, true)
                    .into_iter()
                    .filter(|j| j.enabled && j.id != joint && self::role(j.id) == role)
                    .map(|j| j.id)
                    .collect()
            } else {
                vec![]
            }
        }
    }
}
pub fn select_build(selected: &mut BTreeSet<String>, joint: &str, on: bool) {
    if on {
        if ["down_bb", "down_bb_seat"].contains(&joint) {
            selected.remove(if joint == "down_bb" { "down_bb_seat" } else { "down_bb" });
        }
        selected.insert(joint.into());
    } else {
        selected.remove(joint);
    }
}
pub fn payload(document: &Value, joint: &str, head: Option<[f64; 2]>, language: &str) -> Result<Value, &'static str> {
    let mut payload = json!({"document":document,"joint":joint,"template_language":language});
    if joint.ends_with("_head") {
        if let Some(values) = head {
            if values.iter().any(|n| !n.is_finite() || *n < 30.0 || *n > 90.0) {
                return Err("miter.error.headRange");
            }
            payload["head_diameters_mm"] = json!(values);
        }
    }
    Ok(payload)
}
pub fn accepted(result: &Value) -> bool {
    result["template_svg"].is_string()
        || (result["source"]["path_kind"] == "arc" && result["status"] == "lateral_contact")
}
pub fn status(result: &Value, joint: &str) -> &'static str {
    let sector = result["target"]["flange_sector"]["status"].as_str().unwrap_or_default();
    if !accepted(result) {
        return match sector {
            "outside_sector" => "miter.status.outsideSector",
            "axial_edge" => "miter.status.axialEdge",
            "unresolved_footprint" => "miter.status.unresolvedFootprint",
            _ => {
                if joint.ends_with("_dropout") {
                    "miter.status.incompleteDropout"
                } else if role(joint).ends_with("_bridge") {
                    "miter.status.incompleteBridge"
                } else if !joint.starts_with("top_") && !joint.starts_with("down_") {
                    "miter.status.incompleteRear"
                } else {
                    "miter.status.incomplete"
                }
            }
        };
    }
    if result["source"]["path_kind"] == "arc" && result["status"] == "lateral_contact" {
        "miter.status.curved"
    } else if result["status"] == "target_end_contact" {
        "miter.status.targetEdge"
    } else if sector == "within_sector" {
        "miter.status.withinSector"
    } else {
        "miter.status.calculated"
    }
}
pub fn failure(error: &str, tr: &I18n) -> String {
    for (part, key) in [
        ("Miter development requires", "miter.error.development"),
        ("round seat target", "miter.error.seat"),
        ("straight mating stay segment", "miter.error.stay"),
        ("curved mating stay segment end", "miter.error.curvedEdge"),
        ("may reach a mating stay segment end", "miter.error.straightEdge"),
        ("cannot prove one continuous cut", "miter.error.continuity"),
    ] {
        if error.contains(part) {
            return tr.t(key);
        }
    }
    if I18n::has(error) {
        tr.t(error)
    } else {
        error.into()
    }
}
pub fn measurements(result: &Value, joint: &str, explicit: bool, tr: &I18n) -> String {
    let mut parts = Vec::new();
    let source = &result["source"];
    let target = &result["target"];
    let section = &source["outside_section"];
    let curved = source["path_kind"] == "arc" && result["status"] == "lateral_contact";
    let host = if target["path_kind"] == "blend" {
        tr.t("miter.measure.blend")
    } else if target["path_kind"] == "arc" {
        tr.f("miter.measure.curvedStay", &[("radius", &number(tr, &target["radius_mm"]))])
    } else {
        String::new()
    };
    if curved {
        parts.push(tr.f("miter.measure.curvedSource", &[("radius", &number(tr, &source["bend_radius_mm"]))]));
    } else if role(joint).ends_with("_bridge") && section["kind"] == "oval" {
        parts.push(tr.f(
            "miter.measure.ovalBridge",
            &[("width", &number(tr, &section["width_mm"])), ("height", &number(tr, &section["height_mm"]))],
        ));
    } else if !joint.starts_with("top_") && !joint.starts_with("down_") {
        parts.push(tr.f("miter.measure.straightSpan", &[("span", &number(tr, &source["straight_span_mm"]))]));
    } else if section["kind"] == "round_taper" {
        parts.push(tr.f(
            "miter.measure.taper",
            &[("from", &number(tr, &section["joint_diameter_mm"])), ("to", &number(tr, &section["far_diameter_mm"]))],
        ));
    } else if section.is_object() {
        parts.push(tr.f(
            "miter.measure.oval",
            &[("width", &number(tr, &section["width_mm"])), ("height", &number(tr, &section["height_mm"]))],
        ));
    }
    if !host.is_empty() {
        parts.push(host);
    } else if !curved && (explicit || target["outside_diameters_mm"][0] != target["outside_diameters_mm"][1]) {
        parts.push(
            tr.f(
                if explicit { "miter.measure.studyHead" } else { "miter.measure.projectHead" },
                &[(
                    "diameters",
                    &target["outside_diameters_mm"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|n| number(tr, n))
                        .collect::<Vec<_>>()
                        .join(" / "),
                )],
            ),
        );
    }
    if !curved {
        parts.push(if section["kind"] == "round_taper" {
            tr.f("miter.measure.sector", &[("angle", &number(tr, &section["sector_angle_deg"]))])
        } else {
            tr.f("miter.measure.wrap", &[("wrap", &number(tr, &result["wrap_mm"]))])
        });
    }
    parts.push(tr.f(
        if curved { "miter.measure.curvedDepth" } else { "miter.measure.depth" },
        &[
            ("low", &number(tr, &result["outer_depth_range_mm"][0])),
            ("high", &number(tr, &result["outer_depth_range_mm"][1])),
        ],
    ));
    parts.join(" · ")
}
pub fn head_edges(result: &Value, tr: &I18n) -> (String, String) {
    let setup = &result["head_setup"];
    let edge = |edge: &Value| {
        if edge["on_target_end"] == true {
            tr.f("miter.head.endFace", &[("size", &number(tr, &edge["target_diameter_mm"]))])
        } else {
            length(tr, &edge["target_diameter_mm"])
        }
    };
    let edges =
        tr.f("miter.head.edges", &[("top", &edge(&setup["outer_top"])), ("bottom", &edge(&setup["outer_bottom"]))]);
    let precut = &setup["precut_reference"];
    let reference = if precut.is_object() {
        tr.f(
            "miter.head.precutReference",
            &[
                ("angle", &number(tr, &precut["angle_to_source_axis_deg"])),
                ("diameter", &number(tr, &precut["sampled_target_diameter_range_mm"][0])),
            ],
        )
    } else {
        tr.t("miter.head.precutUnavailable")
    };
    (edges, reference)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{i18n::LANGUAGES, project::road};
    #[test]
    fn physical_template_formats_and_languages_keep_core_geometry_unchanged() {
        let p = road();
        let before = p.document().clone();
        for (language, _) in LANGUAGES {
            let mut request = payload(&before, "top_head", None, language).unwrap();
            let result = p.query("frame.miter", request.clone()).unwrap();
            assert!(accepted(&result));
            assert_eq!(status(&result, "top_head"), "miter.status.calculated");
            assert!(result["template_svg"].as_str().unwrap().contains("<svg"));
            let (a, b) = head_edges(&result, &I18n::new(language));
            assert!(!a.is_empty() && !b.is_empty());
            assert!(!measurements(&result, "top_head", false, &I18n::new(language)).is_empty());
            for format in ["pdf", "dxf"] {
                request["template_format"] = json!(format);
                if format == "pdf" {
                    request["paper"] = json!("a4");
                } else {
                    request.as_object_mut().unwrap().remove("paper");
                }
                let export = p.query("frame.miter", request.clone()).unwrap();
                let bytes =
                    super::super::study::decode_file(export["template_export"]["content_base64"].as_str().unwrap())
                        .unwrap();
                assert!(bytes.len() > 100);
                if format == "pdf" {
                    assert!(bytes.starts_with(b"%PDF-"));
                } else {
                    assert!(String::from_utf8_lossy(&bytes).contains("$INSUNITS"));
                }
                assert_eq!(export["samples"], result["samples"]);
                if language == "en" {
                    if let Some(folder) = std::env::var_os("BIKECRAFT_FRAME_FIXTURES") {
                        let folder = std::path::PathBuf::from(folder);
                        std::fs::create_dir_all(&folder).unwrap();
                        std::fs::write(folder.join(format!("miter-top-head.{format}")), bytes).unwrap();
                    }
                }
            }
        }
        assert_eq!(p.document(), &before);
        assert!(!p.can_undo());
    }
    #[test]
    fn head_study_bounds_and_build_lower_end_selection_are_independent() {
        let p = road();
        for bad in [29.99, 90.01, f64::NAN] {
            assert_eq!(
                payload(p.document(), "top_head", Some([bad, 52.0]), "en").unwrap_err(),
                "miter.error.headRange"
            );
        }
        let request = payload(p.document(), "top_head", Some([56.0, 60.0]), "en").unwrap();
        let result = p.query("frame.miter", request).unwrap();
        assert_eq!(result["target"]["diameter_basis"], "explicit_analysis_input");
        assert!(payload(p.document(), "down_bb", Some([0.0, 0.0]), "en").unwrap().get("head_diameters_mm").is_none());
        let mut selected = BTreeSet::new();
        select_build(&mut selected, "down_bb", true);
        select_build(&mut selected, "down_bb_seat", true);
        select_build(&mut selected, "top_head", true);
        assert_eq!(selected.iter().map(String::as_str).collect::<Vec<_>>(), ["down_bb_seat", "top_head"]);
        select_build(&mut selected, "top_head", false);
        assert_eq!(selected.len(), 1);
    }
    #[test]
    fn topology_omissions_and_rear_interfaces_limit_joint_and_pair_choices() {
        let mut p = road();
        p.apply(json!({"topology":{"omit_top_tube":true}}), None).unwrap();
        assert!(!joints(p.preview(), false).iter().find(|j| j.id == "top_head").unwrap().enabled);
        p = road();
        p.edit("project.rear_triangle", json!({}), None).unwrap();
        assert!(joints(p.preview(), false).iter().any(|j| j.id == "chain_left_bb" && j.enabled));
        assert!(!joints(p.preview(), false).iter().any(|j| j.id.ends_with("_dropout") && j.enabled));
        assert_eq!(paired("top_head", p.preview()), ["top_seat"]);
        assert_eq!(paired("down_head", p.preview()), ["down_bb", "down_bb_seat"]);
        for joint in JOINTS {
            assert!(I18n::has(&format!("miter.joint.{joint}")));
            assert!(I18n::has(&format!("shop.jointLabels.{joint}")));
        }
    }
}
