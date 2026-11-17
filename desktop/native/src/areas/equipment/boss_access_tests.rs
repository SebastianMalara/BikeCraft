use super::*;
use crate::i18n::LANGUAGES;
use crate::project::road;

fn project_with_mounts() -> Project {
    let mut project = road();
    project
        .edit(
            "assembly.accessories",
            json!({"mounts":[
                {"id":"seat","tube":"seat_tube","equipment":"bosses","count":1,"distance_mm":460.0,"clock_deg":0.0},
                {"id":"water","tube":"down_tube"}
            ]}),
            None,
        )
        .unwrap();
    project
}

#[test]
fn query_matches_the_core_and_leaves_history_and_document_untouched() {
    let project = project_with_mounts();
    let before = (project.document().clone(), project.revision());
    let mut study = Study::default();
    study.sync(project.document());
    study.run(&project).unwrap();
    let expected = project
        .query("project.boss_access", json!({"document":project.document(),"configuration":study.configuration()}))
        .unwrap();
    assert_eq!(study.report.as_ref(), Some(&expected));
    assert_eq!(selected_rows(&expected, "seat").len(), 1);
    assert_eq!(selected_rows(&expected, "water").len(), 2);
    assert_eq!((project.document().clone(), project.revision()), before);
    assert!(!report_rows(&expected, "seat", &I18n::new("it")).is_empty());
}

#[test]
fn direction_validation_and_outward_refusals_are_translated_and_do_not_reuse_old_results() {
    let project = project_with_mounts();
    let mut study = Study { selected: "seat".into(), tool_enabled: true, ..Default::default() };
    study.run(&project).unwrap();
    assert_eq!(study.error, Some("bossAccess.toolUnit"));
    assert!(study.focus_direction);
    assert!(study.report.is_none());
    study.direction = [0.0, -1.0, 0.0];
    assert!(study.run(&project).unwrap_err().contains("outward"));
    assert_eq!(study.error, Some("bossAccess.toolOutward"));
    assert!(study.report.is_none());
    study.direction = [3.0_f64.sqrt() / 2.0, 0.5, 0.0];
    study.run(&project).unwrap();
    assert!(study.error.is_none());
    let row = selected_rows(study.report.as_ref().unwrap(), "seat")[0];
    assert!((row["tool_approach"]["angle_from_boss_axis_deg"].as_f64().unwrap() - 60.0).abs() < 1e-8);
}

#[test]
fn geometry_or_mount_changes_invalidate_results_and_boss_choice_is_kept_per_mount() {
    let mut project = project_with_mounts();
    let mut study = Study { selected: "water".into(), ..Default::default() };
    study.sync(project.document());
    study.selected_bosses.insert("water".into(), 2);
    study.run(&project).unwrap();
    project.apply(json!({"reach":395.0}), None).unwrap();
    study.sync(project.document());
    assert_eq!(study.status, Some("bossAccess.stale"));
    assert!(study.report.is_none());
    study.selected = "seat".into();
    study.sync(project.document());
    assert_eq!(study.selected_bosses["seat"], 1);
    study.selected = "water".into();
    study.sync(project.document());
    assert_eq!(study.selected_bosses["water"], 2);
    project
        .edit("assembly.accessories", json!({"mounts":[{"id":"water","tube":"down_tube","count":1}]}), None)
        .unwrap();
    study.sync(project.document());
    assert_eq!(study.selected_bosses["water"], 1);
}

#[test]
fn frame_rack_and_bottle_pairs_and_missing_obstacles_are_rendered_in_six_languages() {
    let mut project = project_with_mounts();
    let mut study = Study::default();
    study.settings["include_rear_rack"] = json!(true);
    study.run(&project).unwrap();
    assert!(report_rows(study.report.as_ref().unwrap(), "seat", &I18n::new("en"))
        .contains(&I18n::new("en").t("bossAccess.rackMissing")));
    project.edit("assembly.rack", json!({"changes":{}}), None).unwrap();
    study.settings["include_frame_tubes"] = json!(true);
    study.settings["include_seat_tube"] = json!(true);
    study.run(&project).unwrap();
    let report = study.report.as_ref().unwrap();
    let row = selected_rows(report, "seat")[0];
    assert_eq!(row["rear_rack_pairs"].as_array().unwrap().len(), 5);
    assert!(!row["frame_tube_pairs"].as_array().unwrap().is_empty());
    for (code, _) in LANGUAGES {
        let tr = I18n::new(code);
        let rows = report_rows(report, "seat", &tr);
        assert!(rows.len() > 6);
        for text in rows {
            assert!(!text.contains("bossAccess."), "{code}: {text}");
        }
    }
}

#[test]
fn special_families_clear_and_disable_the_study_but_material_longtail_does_not() {
    let mut project = project_with_mounts();
    let mut study = Study { open: true, ..Default::default() };
    study.run(&project).unwrap();
    for family in ["tandem", "long_john"] {
        let special = project
            .query("project.special_frame.apply", json!({"family":family,"variant":"diamond"}))
            .unwrap()["document"]
            .clone();
        study.open = true;
        study.sync(&special);
        assert!(!study.open && study.report.is_none());
    }
    let longtail = project
        .query("project.special_frame.apply", json!({"family":"longtail","variant":"diamond"}))
        .unwrap()["document"]
        .clone();
    project.replace(longtail, None).unwrap();
    assert!(available(project.document()));
    study.open = true;
    study.sync(project.document());
    assert!(study.open);
}
