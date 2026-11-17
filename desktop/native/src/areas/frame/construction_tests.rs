//! Witnesses use the real core and shared document history, not a mock solver.
use super::{
    model::{Drag, Snapshot},
    profile::{self, Draft as Profile, Sleeve},
    topology_model::{self as topology, Draft as Topology},
};
use crate::{
    i18n::{I18n, LANGUAGES},
    project::road,
};
use serde_json::{json, Value};

fn apply(project: &mut crate::project::Project, changes: Value) -> Result<(), String> {
    project.edit("project.geometry", json!({"changes":changes}), None)
}
fn profile(project: &crate::project::Project, role: &str) -> Profile {
    Profile::initial(role, &project.preview()["effective_geometry"], &project.engine().resources().tubes)
}

#[test]
fn presets_are_atomic_and_preserve_dimensions_and_components() {
    let tr = I18n::new("en");
    for (id, _) in topology::PRESETS {
        let mut project = road();
        project.edit("assembly.front_end", json!({}), None).unwrap();
        let before = project.document().clone();
        assert!(topology::blockers(&before, id, &tr).is_empty());
        apply(&mut project, json!({"topology":topology::preset(id)})).unwrap();
        assert_eq!(project.document()["front_end"], before["front_end"]);
        assert_eq!(project.value("reach"), Some(385.0));
        assert_eq!(project.value("stack"), Some(555.0));
        assert!(topology::same(&project.preview()["effective_geometry"]["topology"], &topology::preset(id)), "{id}");
        if id != "diamond" {
            project.undo().unwrap();
            assert_eq!(project.document(), &before, "one undo restores {id}");
        }
    }
}

#[test]
fn preset_blockers_match_the_studio_priority_and_host_defaults() {
    let tr = I18n::new("en");
    let project = road();
    let base = project.document().clone();
    let mut doc = base.clone();
    doc["constraints"]["frame_locked"] = json!(true);
    doc["geometry"]["topology"] = json!({"omit_seat_tube":true});
    let reasons = topology::blockers(&doc, "mixte", &tr);
    assert_eq!(reasons, vec![tr.t("topology.preset.error.frameLocked"), tr.t("topology.preset.error.seatTubeLess")]);
    for (field, value, key) in [
        ("accessories", json!([{"tube":"top_tube"}]), "accessoryHost"),
        ("cargo", json!({"frame_bag":{}}), "frameBagOutline"),
        ("appearance", json!({"marks":[{"tube":"top_tube"}]}), "appearanceMark"),
        ("pump", json!({}), "pumpHost"),
        ("cables", json!({"guides":[{}]}), "cableGuideHost"),
    ] {
        let mut doc = base.clone();
        doc[field] = value;
        assert!(topology::blockers(&doc, "diamond", &tr).is_empty());
        assert!(!topology::blockers(&doc, "branched", &tr).is_empty(), "{key}");
    }
    let mut doc = base.clone();
    doc["geometry"]["tube_overrides"] = json!({"top_tube":{}});
    assert_eq!(topology::blockers(&doc, "mixte", &tr).len(), 1);
    let mut doc = base;
    doc["geometry"]["rear_triangle"] = json!({"stays":{"seat_left":{"start_host":{}}}});
    assert_eq!(topology::blockers(&doc, "diamond", &tr), vec![tr.t("topology.preset.error.rearStayHost")]);
    assert_eq!(
        topology::blockers(&json!({"kind":"beam"}), "diamond", &tr),
        vec![tr.t("topology.preset.error.unsupportedDocument")]
    );
}

#[test]
fn topology_defaults_compare_without_losing_material_or_member_order() {
    assert!(topology::same(&Value::Null, &json!({"omit_top_tube":false,"extra_tubes":[],"joints":[]})));
    assert!(!topology::same(&Value::Null, &json!({"omit_top_tube":true})));
    assert!(!topology::same(&json!({"extra_tubes":[1,2]}), &json!({"extra_tubes":[2,1]})));
    assert!(topology::same(
        &json!({"omit_top_tube":true,"extra_tubes":[]}),
        &json!({"extra_tubes":[],"omit_top_tube":true})
    ));
}

#[test]
fn topology_plural_matches_studio_locales() {
    for (language, _) in LANGUAGES {
        let tr = I18n::new(language);
        assert_eq!(topology::reference_label("rear_axle", &tr), tr.t("shop.pointLabels.rear_axle"));
        assert_eq!(topology::reference_label("head_top", &tr), tr.t("shop.pointLabels.head_upper"));
        assert_eq!(super::construction::member_label("head_top", &tr), "head_top");
        for count in [0, 1, 2, 8] {
            let key = if count == 1 || (language == "fr" && count == 0) {
                "topology.extra.one"
            } else {
                "topology.extra.other"
            };
            assert_eq!(topology::extra_count(&tr, count), tr.f(key, &[("count", &count.to_string())]));
        }
    }
}

#[test]
fn topology_drafts_keep_full_fraction_precision_and_abstract_joint_semantics() {
    let mut project = road();
    let mut draft = Topology::default();
    draft.add_tube();
    draft.add_joint();
    draft.joints[0].position = [120.0, 30.0, 180.0];
    draft.joints[0].reference = "head_bottom".into();
    draft.tubes[0].start.tube = "joint:nodo-1".into();
    draft.tubes[0].start.fraction = 0.9;
    draft.tubes[0].end.fraction = 0.7234567890123456;
    let value = draft.value(&project.preview()["effective_geometry"]).unwrap();
    assert_eq!(value["extra_tubes"][0]["start"]["fraction"], 0);
    assert_eq!(value["joints"][0]["reference"], "head_bottom");
    assert!(value["joints"][0].get("host").is_none());
    let reread = Topology::read(&value).value(&project.preview()["effective_geometry"]).unwrap();
    assert_eq!(reread, value);
    apply(&mut project, json!({"topology":value})).unwrap();
    let report = project.query("frame.connectivity", json!({"document":project.document()})).unwrap();
    assert!(report["anchors"].as_array().unwrap().iter().any(|anchor| anchor["member"] == "extra_tube_aggiuntivo-1"
        && anchor["host_kind"] == "nominal_joint"
        && anchor["joint_reference"] == "head_bottom"));
}

#[test]
fn construction_projects_reopen_with_the_same_resolved_sections_and_topology() {
    let output = std::env::var_os("BIKECRAFT_FRAME_FIXTURES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("bikecraft-frame-fixtures-{}", std::process::id())));
    std::fs::create_dir_all(&output).unwrap();
    for kind in profile::KINDS {
        let mut project = road();
        let mut draft = profile(&project, "top_tube");
        draft.kind = kind.into();
        for station in &mut draft.sections {
            station.width = 30.0;
            station.height = 50.0;
            station.wall = 1.0;
            station.corner = 3.0;
        }
        let changes = profile::override_changes(
            &project.preview()["effective_geometry"],
            "top_tube",
            Some(draft.value().unwrap()),
        );
        apply(&mut project, changes).unwrap();
        let path = output.join(format!("section-{kind}.json"));
        project.save(&path).unwrap();
        let mut reopened = road();
        reopened.open(&path).unwrap();
        assert_eq!(reopened.document(), project.document());
        assert_eq!(reopened.preview()["tubing"], project.preview()["tubing"]);
    }
    for (id, _) in topology::PRESETS {
        let mut project = road();
        apply(&mut project, json!({"topology":topology::preset(id)})).unwrap();
        project.save(&output.join(format!("topology-{id}.json"))).unwrap();
    }
    let mut project = road();
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        apply(&mut project, json!({key:Sleeve::default().value().unwrap()})).unwrap();
    }
    project.save(&output.join("sleeves.json")).unwrap();
    for family in ["tandem", "long_john", "longtail"] {
        let mut project = road();
        project.edit("project.special_frame.apply", json!({"family":family,"variant":"diamond"}), None).unwrap();
        project.save(&output.join(format!("{family}.json"))).unwrap();
    }
}

#[test]
fn hosted_joints_and_extra_member_dependencies_are_resolved_by_the_core() {
    let mut project = road();
    let mut draft = Topology::read(&topology::preset("branched"));
    draft.add_joint();
    draft.joints[0].reference = "member:trave-principale".into();
    draft.joints[0].fraction = 0.4234567890123456;
    draft.tubes[0].end.tube = "joint:nodo-1".into();
    let value = draft.value(&project.preview()["effective_geometry"]).unwrap();
    assert_eq!(value["joints"][0]["host"]["fraction"], json!(0.4234567890123456));
    apply(&mut project, json!({"topology":value})).unwrap();
    let report = project.query("frame.connectivity", json!({"document":project.document()})).unwrap();
    assert!(report["members"].as_array().unwrap().iter().any(|m| m["id"] == "extra_tube_trave-principale"));
    assert_eq!(report["components"].as_array().unwrap().len(), 1);
}

#[test]
fn missing_hosts_same_hosts_and_walls_are_validated_without_mutating_the_project() {
    let project = road();
    let spec = &project.preview()["effective_geometry"];
    let mut draft = Topology::default();
    draft.add_tube();
    draft.tubes[0].start.tube = "removed".into();
    assert_eq!(draft.value(spec).unwrap_err(), "topology.reassignHost");
    draft.tubes[0].start.tube = "down_tube".into();
    assert_eq!(draft.value(spec).unwrap_err(), "topology.invalidHosts");
    draft.tubes[0].start.tube = "rear_chain_drive".into();
    assert_eq!(draft.value(spec).unwrap_err(), "topology.invalidHosts");
    draft.tubes[0].start.tube = "seat_tube".into();
    draft.tubes[0].diameter_mm = 6.0;
    draft.tubes[0].wall_mm = 3.0;
    assert_eq!(draft.value(spec).unwrap_err(), "topology.invalidWall");
    let mut draft = Topology::default();
    for _ in 0..10 {
        draft.add_tube();
        draft.add_joint();
    }
    assert_eq!((draft.tubes.len(), draft.joints.len()), (8, 8));
}

#[test]
fn cycles_and_frame_locks_leave_document_and_history_unchanged() {
    let mut project = road();
    let before = project.document().clone();
    let mut draft = Topology::read(&topology::preset("branched"));
    draft.tubes[1].start.tube = draft.tubes[0].id.clone();
    let value = draft.value(&project.preview()["effective_geometry"]).unwrap();
    let error = apply(&mut project, json!({"topology":value})).unwrap_err();
    assert_eq!(
        super::model::error_message(&error, &Snapshot::new(project.preview(), project.document()), &I18n::new("en")),
        I18n::new("en").t("topology.cycle")
    );
    assert_eq!(project.document(), &before);
    assert!(!project.can_undo());
    project.edit("project.geometry", json!({"constraints":{"frame_locked":true}}), None).unwrap();
    let before = project.document().clone();
    assert!(apply(&mut project, json!({"topology":topology::preset("mixte")})).is_err());
    assert_eq!(project.document(), &before);
}

#[test]
fn all_four_section_kinds_resolve_contours_and_keep_other_overrides() {
    for kind in profile::KINDS {
        let mut project = road();
        let mut draft = profile(&project, "top_tube");
        draft.kind = kind.into();
        for s in &mut draft.sections {
            s.width = 30.0;
            s.height = 50.0;
            s.wall = 1.0;
            s.corner = 3.0;
        }
        let value = draft.value().unwrap();
        assert_eq!(value["stations"][0]["height_mm"], if kind == "round" { 30.0 } else { 50.0 });
        assert_eq!(value["stations"][0]["corner_radius_mm"], if kind == "rectangular" { 3.0 } else { 0.0 });
        let changes =
            profile::override_changes(&project.preview()["effective_geometry"], "top_tube", Some(value.clone()));
        apply(&mut project, changes).unwrap();
        assert_eq!(Profile::read(&value).value().unwrap(), value);
        let tube = &project.preview()["tubing"]["top_tube"];
        assert!(tube["stations"][0]["section"]["outer"].as_array().unwrap().len() > 3, "{kind}");
        assert!(tube["stations"][0]["section"]["inner"].as_array().unwrap().len() > 3);
        assert!(tube["path"]["length_mm"].as_f64().unwrap() > 100.0);
        let seat = profile(&project, "seat_tube").value().unwrap();
        let changes = profile::override_changes(&project.preview()["effective_geometry"], "seat_tube", Some(seat));
        assert!(changes["tube_overrides"]["top_tube"].is_object());
        apply(&mut project, changes).unwrap();
        let reset = profile::override_changes(&project.preview()["effective_geometry"], "top_tube", None);
        assert!(reset["tube_overrides"]["seat_tube"].is_object());
        assert!(reset["tube_overrides"].get("top_tube").is_none());
        apply(&mut project, reset).unwrap();
        assert!(project.preview()["tubing"]["top_tube"].is_null());
    }
}

#[test]
fn variable_stock_stations_bends_roll_reverse_and_trim_survive_roundtrip_and_undo() {
    let mut project = road();
    let before = project.document().clone();
    let mut draft = profile(&project, "top_tube");
    draft.uniform = false;
    draft.sections[1].width += 4.0;
    draft.sections[1].height += 4.0;
    draft.add_section();
    assert_eq!(draft.sections[1].s, 500.0);
    assert_eq!(draft.sections[1].width, (draft.sections[0].width + draft.sections[2].width) / 2.0);
    draft.add_section();
    assert_eq!(draft.sections[1].s, 250.0, "first widest interval wins ties");
    draft.add_bend();
    draft.add_bend();
    draft.add_bend();
    draft.add_bend();
    assert_eq!(draft.bends.iter().map(|b| b.fraction).collect::<Vec<_>>(), vec![0.25, 0.5, 0.75]);
    assert_eq!(draft.bends.len(), 3);
    draft.bends.clear();
    draft.add_bend();
    draft.bends[0].radius_mm = 100.0;
    draft.roll = 25.0;
    draft.reverse = true;
    draft.trim = 20.0;
    draft.source = "  Workshop trial  ".into();
    let value = draft.value().unwrap();
    assert_eq!(value["source"], "Workshop trial");
    apply(&mut project, profile::override_changes(&before["geometry"], "top_tube", Some(value.clone()))).unwrap();
    assert!(project.preview()["tubing"]["top_tube"]["path"]["segments"].as_array().unwrap().len() > 1);
    assert_eq!(project.document()["geometry"]["tube_overrides"]["top_tube"], value);
    project.undo().unwrap();
    assert_eq!(project.document(), &before);
}

#[test]
fn invalid_profiles_have_the_studio_error_and_leave_the_document_unchanged() {
    let mut project = road();
    let before = project.document().clone();
    let mut draft = profile(&project, "top_tube");
    draft.stock = 5.0;
    let value = draft.value().unwrap();
    let changes = profile::override_changes(&before["geometry"], "top_tube", Some(value.clone()));
    let error = apply(&mut project, changes).unwrap_err();
    assert_eq!(profile::error_key(&error, Some(&value)), Some("tube.stockError"));
    assert_eq!(project.document(), &before);
    draft.stock = 1000.0;
    draft.kind = "aero".into();
    let value = draft.value().unwrap();
    let error = apply(&mut project, profile::override_changes(&before["geometry"], "top_tube", Some(value.clone())))
        .unwrap_err();
    assert_eq!(profile::error_key(&error, Some(&value)), Some("tube.aeroError"));
    draft.roll = 181.0;
    assert_eq!(draft.value().unwrap_err(), "geometry.invalid");
}

#[test]
fn upper_and_lower_sleeves_resolve_and_remove_as_independent_undo_steps() {
    let mut project = road();
    let before = project.document().clone();
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        apply(&mut project, json!({key:Sleeve::default().value().unwrap()})).unwrap();
        assert!(project.preview()[key]["bore_profile_mm"].as_array().unwrap().len() >= 2);
        assert_eq!(project.preview()[key]["length_mm"], 60.0);
    }
    apply(&mut project, json!({"seat_sleeve":null})).unwrap();
    assert!(project.preview()["seat_sleeve"].is_null());
    assert!(project.preview()["seat_sleeve_lower"].is_object());
    project.undo().unwrap();
    project.undo().unwrap();
    project.undo().unwrap();
    assert_eq!(project.document(), &before);
}

#[test]
fn sleeve_bounds_and_round_section_requirement_use_the_studio_messages() {
    let mut project = road();
    let sleeve = Sleeve { length_mm: 301.0, ..Sleeve::default() };
    assert_eq!(sleeve.value().unwrap_err(), "sleeve.dimensions");
    let mut tube = profile(&project, "seat_tube");
    tube.kind = "oval".into();
    for section in &mut tube.sections {
        section.height += 5.0;
    }
    let changes =
        profile::override_changes(&project.preview()["effective_geometry"], "seat_tube", Some(tube.value().unwrap()));
    apply(&mut project, changes).unwrap();
    let before = project.document().clone();
    let error = apply(&mut project, json!({"seat_sleeve":Sleeve::default().value().unwrap()})).unwrap_err();
    assert_eq!(profile::error_key(&error, None), Some("sleeve.roundOnly"));
    assert_eq!(project.document(), &before);
}

#[test]
fn applied_families_lock_reference_dimensions_and_longtail_keeps_ordinary_controls() {
    for family in ["tandem", "long_john", "longtail"] {
        let mut project = road();
        project.edit("project.special_frame.apply", json!({"family":family,"variant":"diamond"}), None).unwrap();
        let tr = I18n::new("en");
        let snapshot = Snapshot::new(project.preview(), project.document());
        assert_eq!(snapshot.applied_special(), family != "longtail");
        for key in ["reach", "head_angle", "fork_length", "seat_length", "top_tube", "rear_old"] {
            let field = snapshot.field(key, &tr);
            assert_eq!(
                if super::model::choice_field(key) { field.disabled } else { field.read_only },
                family != "longtail",
                "{family}: {key}"
            );
        }
        assert_eq!(snapshot.can_drag(Drag::Head), family == "longtail");
        if family != "longtail" {
            assert!(project.apply(json!({"reach":390.0}), None).is_err());
        }
    }
}

#[test]
fn literal_and_dynamic_construction_messages_exist_in_all_languages() {
    for source in [
        include_str!("construction.rs"),
        include_str!("topology.rs"),
        include_str!("topology_model.rs"),
        include_str!("tubes.rs"),
        include_str!("profile.rs"),
        include_str!("appearance.rs"),
        include_str!("evidence.rs"),
        include_str!("assumptions.rs"),
        include_str!("cnc.rs"),
        include_str!("hand_contact.rs"),
        include_str!("miter.rs"),
        include_str!("miter_model.rs"),
        include_str!("rear.rs"),
        include_str!("rear_model.rs"),
        include_str!("special_frames.rs"),
        include_str!("workshop.rs"),
    ] {
        for text in source.split("#[cfg(test)]").next().unwrap().split('"').skip(1).step_by(2) {
            if [
                "topology.",
                "tube.",
                "sleeve.",
                "connectivity.",
                "shop.",
                "rear.",
                "special.",
                "geometry.",
                "cnc.",
                "miter.",
                "appearance.",
                "frameEvidence.",
                "import.",
                "comparison.evidenceBasis.",
                "front.",
            ]
            .iter()
            .any(|prefix| text.starts_with(prefix))
                && !text.contains(['{', ' ', '\n'])
                && !text.ends_with('.')
                && !text.ends_with("Labels")
            {
                assert!(I18n::has(text), "{text}");
                for (language, _) in LANGUAGES {
                    assert_ne!(I18n::new(language).t(text), text);
                }
            }
        }
    }
    for kind in profile::KINDS {
        assert!(I18n::has(&format!("tube.kind.{kind}")));
    }
    for side in ["Upper", "Lower"] {
        for prefix in ["title", "help", "datum", "edit", "add"] {
            assert!(I18n::has(&format!("sleeve.{prefix}{side}")));
        }
    }
    for (_, key) in topology::PRESETS {
        for suffix in ["label", "description", "apply"] {
            assert!(I18n::has(&format!("topology.preset.{key}.{suffix}")));
        }
    }
    let project = road();
    let tr = I18n::new("en");
    let snapshot = Snapshot::new(project.preview(), project.document());
    assert_eq!(
        super::model::error_message("Longtail deck does not provide the requested rear tyre clearance", &snapshot, &tr),
        tr.t("longtail.edit.clearance")
    );
}
