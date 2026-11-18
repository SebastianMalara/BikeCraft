use super::*;
use crate::areas::equipment::controls;
use crate::i18n::{I18n, LANGUAGES};
use crate::project::{road, Project};

fn save(project: &mut Project, editor: &Editor) {
    project.edit(editor.kind.operation(), editor.kind.payload(editor.changes()), None).unwrap();
}

#[test]
fn form_defaults_match_the_core_and_saved_drafts_round_trip_without_losing_fields() {
    for kind in [Kind::Rack, Kind::Pump, Kind::Fender("front"), Kind::Fender("rear")] {
        let mut project = road();
        let editor = Editor::new(kind, project.document());
        let defaults = project
            .query(
                kind.operation(),
                json!({"document": project.document(), "changes": match kind {
                    Kind::Fender(side) => json!({side: {}}), _ => json!({}),
                }}),
            )
            .unwrap();
        save(&mut project, &editor);
        assert_eq!(project.document(), &defaults["document"], "{kind:?}");
        assert_eq!(Editor::new(kind, project.document()).changes(), editor.changes());
        assert!(project.preview()[kind.prefix()].is_object() || matches!(kind, Kind::Fender(_)));
        project.undo().unwrap();
        assert!(!kind.saved(project.document()).is_object());
        project.redo().unwrap();
        assert!(kind.saved(project.document()).is_object());
    }
}

#[test]
fn rack_edits_keep_percentages_in_core_units_and_loaded_racks_cannot_be_removed() {
    let mut project = road();
    let mut editor = Editor::new(Kind::Rack, project.document());
    editor.draft = json!({
        "deck_height_mm": 410.125, "deck_offset_mm": -75, "deck_length_mm": 320,
        "deck_width_mm": 140, "lower_reference": "axle", "lower_radius_mm": 18,
        "lower_angle_deg": 120, "lower_outboard_mm": 6, "upper_fraction": 0.45678,
        "upper_outboard_mm": 7, "rod_diameter_mm": 12, "deck_thickness_mm": 8, "deck_pitch_deg": 3,
    });
    for field in rack::FIELDS {
        editor.draft[field.name] = json!(editor.draft[field.name].as_f64().unwrap());
    }
    save(&mut project, &editor);
    assert_eq!(project.document()["rack"], editor.draft);
    assert_eq!(Editor::new(Kind::Rack, project.document()).draft, editor.draft);
    project.edit("assembly.cargo", json!({"changes": {"rack_load": {}}}), None).unwrap();
    let before = (project.document().clone(), project.revision());
    let error = project.edit(Kind::Rack.operation(), Kind::Rack.payload(Value::Null), None).unwrap_err();
    assert_eq!(rack::error_key(&error), Some(("rack.needsUnload", "deck_height_mm")));
    assert_eq!((project.document().clone(), project.revision()), before);
    project.edit("assembly.cargo", json!({"changes": {"rack_load": null}}), None).unwrap();
    project.edit(Kind::Rack.operation(), Kind::Rack.payload(Value::Null), None).unwrap();
    assert!(project.document().get("rack").is_none());
}

#[test]
fn pump_preserves_every_setting_and_rejects_stroke_and_anchor_without_changing_the_project() {
    let mut project = road();
    let mut editor = Editor::new(Kind::Pump, project.document());
    editor.draft = json!({
        "tube": "down_tube", "reference": "end", "distance_mm": 30, "offset_mm": 8,
        "extended_length_mm": 320, "compression_mm": 12, "travel_mm": 35,
        "barrel_diameter_mm": 25, "clock_deg": 90, "tilt_deg": 5,
        "head_roll_deg": 45, "head_at_anchor": false,
    });
    for field in pump::FIELDS {
        editor.draft[field.name] = json!(editor.draft[field.name].as_f64().unwrap());
    }
    save(&mut project, &editor);
    assert_eq!(project.document()["pump"], editor.draft);
    assert_eq!(project.preview()["pump"]["installed_length_mm"], 308.0);
    assert_eq!(Editor::new(Kind::Pump, project.document()).draft, editor.draft);
    for (changes, key, field) in [
        (json!({"compression_mm": 40, "travel_mm": 10}), "pump.strokeError", "compression_mm"),
        (json!({"distance_mm": 1000}), "pump.anchorError", "distance_mm"),
    ] {
        let before = (project.document().clone(), project.revision());
        let error = project.edit(Kind::Pump.operation(), Kind::Pump.payload(changes), None).unwrap_err();
        assert_eq!(pump::error_key(&error), Some((key, field)));
        assert_eq!((project.document().clone(), project.revision()), before);
    }
    project.edit(Kind::Pump.operation(), Kind::Pump.payload(Value::Null), None).unwrap();
    assert!(project.document().get("pump").is_none());
}

#[test]
fn pump_falls_back_to_seat_tube_for_omitted_top_tubes_in_frames_and_assemblies() {
    let mut project = road();
    project.apply(json!({"topology": {"omit_top_tube": true, "omit_down_tube": true}}), None).unwrap();
    assert!(pump::omitted(project.document(), "top_tube"));
    assert!(pump::omitted(project.document(), "down_tube"));
    assert!(!pump::omitted(project.document(), "seat_tube"));
    let editor = Editor::new(Kind::Pump, project.document());
    assert_eq!(editor.draft["tube"], "seat_tube");
    save(&mut project, &editor);
    assert!(pump::omitted(project.document(), "top_tube"));
    assert_eq!(project.document()["pump"]["tube"], "seat_tube");
}

#[test]
fn fender_edits_preserve_the_other_wheel_and_clear_optional_radius_and_stays() {
    let mut project = road();
    let rear_editor = Editor::new(Kind::Fender("rear"), project.document());
    save(&mut project, &rear_editor);
    let rear = project.document()["fenders"]["rear"].clone();
    let mut editor = Editor::new(Kind::Fender("front"), project.document());
    let fender = editor.fender.as_mut().unwrap();
    fender.shell = json!({"gap_mm": 8, "inner_width_mm": 65, "start_deg": 25, "sweep_deg": 170, "lip_depth_mm": 14, "thickness_mm": 2});
    fender.radius = "420,125".into();
    fender.with_stays = true;
    fender.stay =
        json!({"angle_deg": 130, "diameter_mm": 5, "eyelet_x_mm": 10, "eyelet_z_mm": 12, "eyelet_outboard_mm": 8});
    for field in fenders::FIELDS {
        fender.shell[field.name] = json!(fender.shell[field.name].as_f64().unwrap());
    }
    for field in fenders::STAY_FIELDS {
        fender.stay[field.name] = json!(fender.stay[field.name].as_f64().unwrap());
    }
    save(&mut project, &editor);
    assert_eq!(project.document()["fenders"]["rear"], rear);
    assert_eq!(project.document()["fenders"]["front"]["fixed_inner_radius_mm"], 420.125);
    assert_eq!(Editor::new(Kind::Fender("front"), project.document()).changes(), editor.changes());
    let mut reopened = Editor::new(Kind::Fender("front"), project.document());
    let fender = reopened.fender.as_mut().unwrap();
    fender.radius.clear();
    fender.with_stays = false;
    save(&mut project, &reopened);
    assert!(project.document()["fenders"]["front"]["stay"].is_null());
    assert!(project.document()["fenders"]["front"]["fixed_inner_radius_mm"].is_null());
    project.edit(Kind::Fender("front").operation(), Kind::Fender("front").payload(Value::Null), None).unwrap();
    assert_eq!(project.document()["fenders"]["rear"], rear);
    project.edit(Kind::Fender("rear").operation(), Kind::Fender("rear").payload(Value::Null), None).unwrap();
    assert!(project.document().get("fenders").is_none());
}

#[test]
fn invalid_fender_stays_and_radius_are_rejected_and_fixed_radius_does_not_save_an_invalid_driving_gap() {
    let mut project = road();
    let mut editor = Editor::new(Kind::Fender("front"), project.document());
    let fender = editor.fender.as_mut().unwrap();
    fender.with_stays = true;
    fender.stay["angle_deg"] = json!(0);
    let before = project.document().clone();
    let error = project.edit(editor.kind.operation(), editor.kind.payload(editor.changes()), None).unwrap_err();
    assert_eq!(fenders::error_key(&error), Some(("fender.arcError", "angle_deg")));
    assert_eq!(project.document(), &before);
    let fender = editor.fender.as_mut().unwrap();
    fender.with_stays = false;
    for radius in ["49", "801", "NaN", "inf", "abc"] {
        fender.radius = radius.into();
        assert!(fender.invalid_radius());
        assert!(
            project
                .edit(Kind::Fender("front").operation(), Kind::Fender("front").payload(fender.changes()), None)
                .is_err(),
            "{radius}"
        );
        assert_eq!(project.document(), &before);
    }
    fender.radius = "500".into();
    fender.shell["gap_mm"] = json!(100);
    assert!(fender.changes().get("gap_mm").is_none());
    save(&mut project, &editor);
    assert_eq!(project.document()["fenders"]["front"]["fixed_inner_radius_mm"], 500.0);
}

#[test]
fn numeric_limits_reject_out_of_range_settings_without_a_history_step() {
    let mut project = road();
    for (kind, schema) in
        [(Kind::Rack, rack::FIELDS), (Kind::Pump, pump::FIELDS), (Kind::Fender("front"), fenders::FIELDS)]
    {
        controls::check_fields(schema);
        for field in schema {
            for invalid in [field.min - 1.0, field.max + 1.0] {
                let before = (project.document().clone(), project.revision());
                let mut editor = Editor::new(kind, project.document());
                if let Some(fender) = editor.fender.as_mut() {
                    fender.shell[field.name] = json!(invalid);
                } else {
                    editor.draft[field.name] = json!(invalid);
                }
                assert!(
                    project.edit(kind.operation(), kind.payload(editor.changes()), None).is_err(),
                    "{kind:?} {}",
                    field.name
                );
                assert_eq!((project.document().clone(), project.revision()), before);
            }
        }
    }
    controls::check_fields(fenders::STAY_FIELDS);
}

#[test]
fn summaries_use_studio_statuses_and_conservative_localized_numbers_in_all_six_languages() {
    let mut project = road();
    for kind in [Kind::Rack, Kind::Pump, Kind::Fender("front"), Kind::Fender("rear")] {
        let editor = Editor::new(kind, project.document());
        save(&mut project, &editor);
    }
    for (code, _) in LANGUAGES {
        let tr = I18n::new(code);
        assert_eq!(rack::summary(&project.preview()["rack"], &tr).len(), 3);
        assert_eq!(pump::summary(&project.preview()["pump"], &tr).len(), 4);
        assert_eq!(fenders::summary(&project.preview()["fenders"], &tr).len(), 3);
        let text = controls::clearance(
            &tr,
            &json!({"status": "separated", "lower_mm": 1.239}),
            "attachment.clearance.overlap",
        );
        assert!(text.contains(if code == "en" { "1.23" } else { "1,23" }), "{code}: {text}");
        assert_eq!(controls::clearance(&tr, &json!({"status": "overlap"}), "pump.overlap"), tr.t("pump.overlap"));
        assert_eq!(
            controls::clearance(&tr, &json!({"status": "indeterminate"}), "pump.overlap"),
            tr.t("attachment.clearance.indeterminate")
        );
        for key in [
            "rack.axleNominal",
            "rack.mount.inside_outline",
            "rack.mount.outside_outline",
            "rack.mount.inside_axle_opening",
            "rack.zeroLength",
            "rack.needsUnload",
            "pump.strokeError",
            "pump.anchorError",
            "fender.arcError",
            "fender.fixedNote",
            "fender.scope",
        ] {
            assert_ne!(tr.t(key), key);
        }
    }
    assert!(rack::summary(&Value::Null, &I18n::new("it")).is_empty());
    assert!(pump::summary(&Value::Null, &I18n::new("it")).is_empty());
    assert!(fenders::summary(&Value::Null, &I18n::new("it")).is_empty());
}

/// Drive the actual egui modal, including its Save/Cancel/Remove buttons.
struct TestUi {
    context: egui::Context,
    project: Project,
    mounted: Mounted,
    tr: I18n,
    host: std::sync::Arc<crate::service::HostService>,
}

impl TestUi {
    fn new(kind: Kind, language: &str) -> Self {
        let project = road();
        let editor = Editor::new(kind, project.document());
        Self {
            context: egui::Context::default(),
            project,
            mounted: Mounted { editor: Some(editor), ..Default::default() },
            tr: I18n::new(language),
            host: std::sync::Arc::new(crate::service::HostService::new(|| {})),
        }
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let mut notice = None;
        let mut requests = Vec::new();
        let mut events_out = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 1000.0))),
            events,
            ..Default::default()
        };
        self.context.run_ui(input, |ui| {
            let mut cx = Cx {
                project: &mut self.project,
                tr: &self.tr,
                host: &self.host,
                egui: ui.ctx(),
                notice: &mut notice,
                requests: &mut requests,
                events: &mut events_out,
            };
            self.mounted.windows(&mut cx);
        })
    }

    fn click(&mut self, key: &str) {
        self.frame(Vec::new());
        let output = self.frame(Vec::new());
        let label = self.tr.t(key);
        let position = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(shape) if shape.galley.text() == label => {
                    Some(shape.pos + shape.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Button not painted: {label}"));
        self.frame(vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        self.frame(vec![egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
    }
}

#[test]
fn native_save_remove_and_cancel_buttons_use_real_history_and_do_not_commit_drafts_on_cancel() {
    for kind in [Kind::Rack, Kind::Pump, Kind::Fender("front"), Kind::Fender("rear")] {
        let mut ui = TestUi::new(kind, "en");
        let initial = ui.project.document().clone();
        ui.click("common.cancel");
        assert!(ui.mounted.editor.is_none());
        assert_eq!(ui.project.document(), &initial);
        assert!(!ui.project.is_modified());
        ui.mounted.editor = Some(Editor::new(kind, ui.project.document()));
        ui.click(&format!("{}.save", kind.prefix()));
        assert!(ui.mounted.editor.is_none(), "Save closes the editor: {kind:?}");
        assert!(kind.saved(ui.project.document()).is_object(), "Save added {kind:?}");
        assert!(ui.project.can_undo());
        ui.mounted.editor = Some(Editor::new(kind, ui.project.document()));
        ui.click(&format!("{}.remove", kind.prefix()));
        assert!(ui.mounted.editor.is_none());
        assert!(!kind.saved(ui.project.document()).is_object());
        ui.project.undo().unwrap();
        assert!(kind.saved(ui.project.document()).is_object());
    }
}

#[test]
fn all_native_forms_render_in_six_languages_without_mutating_saved_values() {
    for (language, _) in LANGUAGES {
        for kind in [Kind::Rack, Kind::Pump, Kind::Fender("front")] {
            let mut ui = TestUi::new(kind, language);
            let editor = ui.mounted.editor.as_mut().unwrap();
            editor.details = true;
            if let Some(fender) = editor.fender.as_mut() {
                fender.radius = "410.123456789".into();
                fender.with_stays = true;
            }
            let draft = editor.changes();
            for _ in 0..3 {
                ui.frame(Vec::new());
            }
            assert_eq!(ui.mounted.editor.as_ref().unwrap().changes(), draft);
            assert!(!ui.project.is_modified());
        }
    }
}

#[test]
fn modal_keyboard_cancel_submit_and_translated_errors_preserve_the_document() {
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let mut ui = TestUi::new(Kind::Rack, "it");
    ui.frame(Vec::new());
    ui.frame(Vec::new());
    assert!(ui.context.memory(|memory| memory.top_modal_layer().is_some()));
    ui.frame(vec![key(egui::Key::Escape)]);
    assert!(ui.mounted.editor.is_none());
    assert!(!ui.project.is_modified());

    ui.mounted.editor = Some(Editor::new(Kind::Pump, ui.project.document()));
    ui.mounted.editor.as_mut().unwrap().draft["compression_mm"] = json!(50.0);
    ui.click("pump.save");
    let editor = ui.mounted.editor.as_ref().unwrap();
    assert!(editor.details);
    assert!(editor.error.as_ref().unwrap().contains("Pump compression must fit"));
    assert!(!ui.project.is_modified());
    let output = ui.frame(Vec::new());
    assert!(output.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::epaint::Shape::Text(shape) if shape.galley.text() == ui.tr.t("pump.strokeError"))));
    ui.mounted.editor.as_mut().unwrap().draft["compression_mm"] = json!(10.0);
    ui.frame(vec![key(egui::Key::Enter)]);
    assert!(ui.mounted.editor.is_none());
    assert!(ui.project.document()["pump"].is_object());
}

#[test]
fn accessory_dialog_buttons_cancel_save_edit_remove_and_undo_the_real_core_document() {
    let mut ui = TestUi::new(Kind::Rack, "en");
    ui.mounted.editor = None;
    ui.mounted.accessory_editor = Some(accessories::Editor::new(ui.project.document(), None));
    ui.click("common.cancel");
    assert!(ui.mounted.accessory_editor.is_none() && !ui.project.is_modified());
    ui.mounted.accessory_editor = Some(accessories::Editor::new(ui.project.document(), None));
    ui.click("attachment.save");
    assert!(ui.mounted.accessory_editor.is_none());
    assert_eq!(ui.project.document()["accessories"][0]["id"], "attacco-1");
    let mut editor = accessories::Editor::new(ui.project.document(), Some("attacco-1"));
    editor.draft["distance_mm"] = json!(160.123456789);
    ui.mounted.accessory_editor = Some(editor);
    ui.click("attachment.save");
    assert_eq!(ui.project.document()["accessories"][0]["distance_mm"], 160.123456789);
    ui.mounted.accessory_editor = Some(accessories::Editor::new(ui.project.document(), Some("attacco-1")));
    ui.click("attachment.remove");
    assert!(accessories::mounts(ui.project.document()).is_empty());
    ui.project.undo().unwrap();
    assert_eq!(accessories::mounts(ui.project.document()).len(), 1);
}

#[test]
fn accessory_advanced_disabled_fields_and_boss_window_render_in_all_languages_without_an_edit() {
    for (language, _) in LANGUAGES {
        let mut ui = TestUi::new(Kind::Rack, language);
        ui.mounted.editor = None;
        let mut editor = accessories::Editor::new(ui.project.document(), None);
        editor.details = true;
        editor.draft["count"] = json!(1);
        editor.draft["equipment"] = json!("bosses");
        let before = editor.draft.clone();
        ui.mounted.accessory_editor = Some(editor);
        for _ in 0..3 {
            ui.frame(Vec::new());
        }
        assert_eq!(ui.mounted.accessory_editor.as_ref().unwrap().draft, before);
        assert!(!ui.project.is_modified());
        ui.mounted.accessory_editor = None;
        ui.mounted.boss_access.open = true;
        ui.frame(Vec::new());
        ui.click("common.close");
        assert!(!ui.mounted.boss_access.open && !ui.project.is_modified());
    }
}

#[test]
fn special_project_ui_and_requests_are_disabled_for_every_family_variant_and_longtail_stays_editable() {
    let mut ui = TestUi::new(Kind::Rack, "en");
    for family in ["tandem", "long_john"] {
        for variant in ["diamond", "step-through", "mixte", "branched"] {
            let document =
                ui.project.query("project.special_frame.apply", json!({"family":family,"variant":variant})).unwrap()
                    ["document"]
                    .clone();
            ui.project.replace(document, None).unwrap();
            ui.mounted = Mounted::default();
            let mut notice = None;
            let mut requests = Vec::new();
            let mut events = Vec::new();
            let mut cx = Cx {
                project: &mut ui.project,
                tr: &ui.tr,
                host: &ui.host,
                egui: &ui.context,
                notice: &mut notice,
                requests: &mut requests,
                events: &mut events,
            };
            for id in ["accessory", "accessory:water", "boss-access", "rack", "pump", "fender-front", "fender-rear"] {
                assert!(ui.mounted.handle(&Request::Open(id.into()), &mut cx));
                assert!(!ui.mounted.editor_open(), "{family} {variant}: {id}");
            }
            ui.mounted.overview = true;
            let before = ui.project.document().clone();
            let output = ui.frame(Vec::new());
            // Draw once more after egui's first sizing pass.
            let next = ui.frame(Vec::new());
            assert!(output.shapes.iter().chain(&next.shapes).any(|clipped| matches!(&clipped.shape,
                egui::epaint::Shape::Text(shape) if shape.galley.text() == ui.tr.t("special.catalog.active"))));
            assert_eq!(ui.project.document(), &before);
        }
    }
    let document =
        ui.project.query("project.special_frame.apply", json!({"family":"longtail","variant":"diamond"})).unwrap()
            ["document"]
            .clone();
    ui.project.replace(document, None).unwrap();
    assert!(available(ui.project.document()));
    ui.mounted.editor = Some(Editor::new(Kind::Rack, ui.project.document()));
    ui.click("rack.save");
    assert!(ui.project.document()["rack"].is_object());
}

#[test]
fn equipped_json_round_trips_and_supplies_current_core_fixtures_for_the_real_window_audit() {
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
    for kind in [Kind::Rack, Kind::Pump, Kind::Fender("front"), Kind::Fender("rear")] {
        let mut editor = Editor::new(kind, project.document());
        if let Some(fender) = editor.fender.as_mut() {
            fender.with_stays = true;
        }
        save(&mut project, &editor);
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/equipment-proof");
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("mounted.json");
    project.save(&path).unwrap();
    let mut reopened = road();
    reopened.open(&path).unwrap();
    assert_eq!(reopened.document(), project.document());
    for family in ["tandem", "long_john", "longtail"] {
        let document = project
            .query("project.special_frame.apply", json!({"family":family,"variant":"diamond"}))
            .unwrap()["document"]
            .clone();
        std::fs::write(root.join(format!("{family}.json")), serde_json::to_vec_pretty(&document).unwrap()).unwrap();
    }
}
