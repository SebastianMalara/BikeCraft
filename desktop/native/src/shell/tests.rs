use super::*;
use serde_json::{json, Value};
fn shell() -> Shell {
    let project = crate::project::road();
    let mut host = HostService::new(|| {});
    host.paths = Err("No user storage in shell unit tests".into());
    Shell {
        presets: project.presets(),
        generation: project.generation(),
        project,
        tr: I18n::new("en"),
        host: Arc::new(host),
        documents: Documents::default(),
        areas: areas::all(),
        workbench: workbench::Workbench::default(),
        notice: None,
        pending: None,
        close_confirmed: false,
        hooks: TestHooks::default(),
    }
}
fn frame(s: &mut Shell, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
    ctx.set_theme(egui::Theme::Light);
    let mut style = (*ctx.style_of(egui::Theme::Light)).clone();
    style.animation_time = 0.;
    ctx.set_style_of(egui::Theme::Light, style);
    let modifiers = events
        .iter()
        .rev()
        .find_map(|e| if let egui::Event::Key { modifiers, .. } = e { Some(*modifiers) } else { None })
        .unwrap_or_default();
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600., 1200.))),
            events,
            modifiers,
            ..Default::default()
        },
        |ui| s.draw(ui),
    )
}
fn texts(o: &egui::FullOutput) -> String {
    o.shapes
        .iter()
        .filter_map(
            |s| if let egui::epaint::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None },
        )
        .collect::<Vec<_>>()
        .join("\n")
}
fn click(s: &mut Shell, ctx: &egui::Context, o: &egui::FullOutput, label: &str) -> egui::FullOutput {
    let pos = o
        .shapes
        .iter()
        .rev()
        .find_map(|s| {
            if let egui::epaint::Shape::Text(t) = &s.shape {
                (t.galley.text() == label).then(|| t.pos + t.galley.size() / 2.)
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("Missing {label}: {}", texts(o)));
    let event = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(s, ctx, vec![egui::Event::PointerMoved(pos), event(true)]);
    frame(s, ctx, vec![event(false)])
}
fn review_document() -> Value {
    let mut p: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/core_contract/v1/assembly_flat.json"
    )))
    .unwrap();
    p["accessories"] = json!([{"id":"cage","count":1,"equipment":"cage"}]);
    p["fenders"] = json!({"rear":{"fixed_inner_radius_mm":320}});
    p["rack"] = json!({"deck_height_mm":315});
    p
}
#[test]
fn named_creation_validates_and_covers_all_presets_without_mutating_the_active_project() {
    let mut s = shell();
    let before = s.project.document().clone();
    for language in ["it", "en", "de", "es", "fr", "pt"] {
        s.tr = I18n::new(language);
        s.open_new();
        assert_eq!(s.workbench.creation.name, s.tr.t("project.newDefault"));
        s.workbench.creation.name = "  ".into();
        assert_eq!(s.workbench.creation.candidate(&s.project, &s.tr).unwrap_err(), s.tr.t("project.nameRequired"));
    }
    for preset in ["blank", "road", "gravel", "rigid_mtb", "minivelo_406", "minivelo_451", "longtail"] {
        s.workbench.creation.name = "  Named native frame  ".into();
        s.workbench.creation.preset = preset.into();
        let doc = s.workbench.creation.candidate(&s.project, &s.tr).unwrap();
        let preview = s.project.engine().preview(&doc, "side", "en").unwrap();
        assert_eq!(preview["effective_geometry"]["name"], "Named native frame");
        if preset == "longtail" {
            assert!(
                doc["frame"]["geometry"]["longtail"].is_object()
                    || doc["geometry"]["longtail"].is_object()
                    || preview["effective_geometry"]["longtail"].is_object(),
                "{doc}"
            );
        }
        assert_eq!(s.project.document(), &before);
    }
}
#[test]
fn new_creation_uses_the_unsaved_guard_and_produces_a_new_dirty_project() {
    let ctx = egui::Context::default();
    let mut s = shell();
    s.project.apply(json!({"reach":400.}), None).unwrap();
    let before = s.project.document().clone();
    s.open_new();
    s.workbench.creation.name = "Created frame".into();
    let candidate = s.workbench.creation.candidate(&s.project, &s.tr).unwrap();
    s.request(Pending::New { document: candidate }, &ctx);
    assert!(s.pending.is_some());
    assert_eq!(s.project.document(), &before);
    let action = s.pending.take().unwrap();
    s.perform(action, &ctx);
    assert_eq!(s.project.name(), "Created frame");
    assert!(s.project.is_modified());
    assert!(!s.project.can_undo());
    assert!(s.project.path.is_none());
}
#[test]
fn tasks_buttons_route_to_real_owners_without_editing_project_or_history() {
    for task in ["geometry", "wheels", "steering", "export"] {
        let ctx = egui::Context::default();
        let mut s = shell();
        frame(&mut s, &ctx, vec![]);
        let before = (s.project.document().clone(), s.project.revision());
        s.dispatch(Request::Open("studio-tasks".into()), &ctx);
        let mut out = frame(&mut s, &ctx, vec![]);
        for _ in 0..3 {
            out = frame(&mut s, &ctx, vec![]);
        }
        let label = s.tr.t(match task {
            "geometry" => "tasks.geometry",
            "wheels" => "tasks.wheels",
            "steering" => "tasks.steering",
            _ => "drawing.export",
        });
        click(&mut s, &ctx, &out, &label);
        assert!(!s.workbench.tasks, "Task did not route: {task}");
        for _ in 0..3 {
            out = frame(&mut s, &ctx, vec![]);
        }
        assert_eq!((s.project.document().clone(), s.project.revision()), before);
        assert!(!texts(&out).contains("desktop.notYet"));
        if task == "geometry" {
            assert!(s.workbench.palettes.open.contains(&Panel::Geometry));
            assert!(ctx.memory(|m| m.focused()).is_some());
        }
        if task == "wheels" {
            assert!(texts(&out).contains(&s.tr.t("tasks.correct")));
        }
    }
}
#[test]
fn rejected_draft_is_visible_correctable_retryable_and_restorable_from_the_shell() {
    let ctx = egui::Context::default();
    let mut s = shell();
    frame(&mut s, &ctx, vec![]);
    let before = (s.project.document().clone(), s.project.revision(), s.project.is_modified());
    s.dispatch(
        Request::OpenWith { id: "geometry-draft".into(), payload: json!({"field":"head_angle","text":"invalid"}) },
        &ctx,
    );
    let mut out = frame(&mut s, &ctx, vec![]);
    assert!(crate::area::editor_recovery(&ctx).is_some());
    let label = s.tr.t("tasks.correct");
    click(&mut s, &ctx, &out, &label);
    for _ in 0..3 {
        out = frame(&mut s, &ctx, vec![]);
    }
    assert!(texts(&out).contains(&s.tr.t("tasks.correct")));
    assert!(ctx.memory(|m| m.focused()).is_some());
    s.dispatch(Request::Open("geometry-retry".into()), &ctx);
    assert!(crate::area::editor_recovery(&ctx).is_some());
    let label = s.tr.t("inspector.restore");
    click(&mut s, &ctx, &out, &label);
    frame(&mut s, &ctx, vec![]);
    assert!(crate::area::editor_recovery(&ctx).is_none());
    assert_eq!((s.project.document().clone(), s.project.revision(), s.project.is_modified()), before);
}
#[test]
fn review_buttons_open_the_exact_existing_editors_and_updates_remove_resolved_checks() {
    let mut base = shell();
    base.project.replace(review_document(), None).unwrap();
    let checks = checks::findings(base.project.preview(), &I18n::new("it"));
    assert_eq!(checks.len(), 4);
    for check in checks {
        let ctx = egui::Context::default();
        let mut s = shell();
        s.project.replace(review_document(), None).unwrap();
        frame(&mut s, &ctx, vec![]);
        let before = (s.project.document().clone(), s.project.revision());
        s.dispatch(Request::Open("project-checks".into()), &ctx);
        let mut out = frame(&mut s, &ctx, vec![]);
        for _ in 0..3 {
            out = frame(&mut s, &ctx, vec![]);
        }
        click(&mut s, &ctx, &out, &check.label);
        for _ in 0..3 {
            out = frame(&mut s, &ctx, vec![]);
        }
        assert!(s.workbench.palettes.open.contains(&check.panel), "{}: {:?}", check.label, s.workbench.palettes.open);
        assert_eq!((s.project.document().clone(), s.project.revision()), before);
        assert!(!texts(&out).is_empty());
        if matches!(check.request,Request::OpenWith{ref id,..}if id=="component-focus") {
            let axle = s.project.document()["wheels"]["front"]["axle_diameter_mm"].clone();
            let label = s.tr.t("front.axleDiameter");
            click(&mut s, &ctx, &out, &label);
            assert_eq!(s.project.document()["front_end"]["fork_axle_diameter_mm"], axle);
            assert_eq!(checks::findings(s.project.preview(), &s.tr).len(), 3);
            s.project.undo().unwrap();
            assert_eq!(checks::findings(s.project.preview(), &s.tr).len(), 4);
        }
    }
    let axle = base.project.document()["wheels"]["front"]["axle_diameter_mm"].clone();
    base.project.edit("project.geometry", json!({"front_end_changes":{"fork_axle_diameter_mm":axle}}), None).unwrap();
    assert!(checks::findings(base.project.preview(), &base.tr)
        .iter()
        .all(|c| c.label != base.tr.t("projectChecks.axle")));
}

#[test]
fn all_studio_review_kinds_have_localized_and_actionable_destinations() {
    let kinds = [
        ("fork_axle_diameter_missing", ""),
        ("fender_tire_overlap", "front"),
        ("rack_overlap", ""),
        ("cargo_overlap", "frame_bag"),
        ("cargo_overlap", "rack_load"),
        ("cargo_overlap", "pannier_left"),
        ("cargo_overlap", "pannier_right"),
        ("cage_boss_count", "cage"),
        ("cage_boss_misalignment", "cage"),
        ("rear_member_tire_overlap", "chain_left"),
        ("stay_drivetrain_overlap", "chain_drive"),
        ("rear_wheel_side_overlap", "seat_tube"),
    ];
    let preview = json!({"project_review":{"findings":kinds.iter().map(|(kind,subject)|json!({"kind":kind,"subject":subject})).collect::<Vec<_>>()}});
    for language in ["it", "en", "de", "es", "fr", "pt"] {
        let tr = I18n::new(language);
        let checks = checks::findings(&preview, &tr);
        assert_eq!(checks.len(), kinds.len());
        for check in checks {
            assert!(!check.label.contains("projectChecks.") && !check.label.contains('{'));
        }
    }
    assert!(checks::findings(&json!({"project_review":{"findings":[{"kind":"future_unknown"}]}}), &I18n::new("en"))
        .is_empty());
}
#[test]
fn linked_core_retry_redraws_without_changing_dirty_marker_history_or_document() {
    let mut p = crate::project::road();
    p.apply(json!({"reach":400.}), None).unwrap();
    let before = (p.document().clone(), p.is_modified(), p.can_undo(), p.can_redo());
    p.retry_core().unwrap();
    assert_eq!((p.document().clone(), p.is_modified(), p.can_undo(), p.can_redo()), before);
}
#[test]
fn shell_dialog_texts_are_available_in_every_language() {
    for language in ["it", "en", "de", "es", "fr", "pt"] {
        let ctx = egui::Context::default();
        let mut s = shell();
        s.tr = I18n::new(language);
        s.open_new();
        let mut output = frame(&mut s, &ctx, vec![]);
        for _ in 0..3 {
            output = frame(&mut s, &ctx, vec![]);
        }
        for key in ["project.newTitle", "project.name", "project.initialGeometry", "wizard.start"] {
            assert!(texts(&output).contains(&s.tr.t(key)));
        }
        s.workbench.creation.open = false;
        s.workbench.tasks = true;
        for _ in 0..3 {
            output = frame(&mut s, &ctx, vec![]);
        }
        for key in ["tasks.help", "tasks.geometry", "tasks.wheels", "tasks.steering"] {
            assert!(texts(&output).contains(&s.tr.t(key)));
        }
    }
}

#[test]
fn new_dialog_create_button_validates_and_adopts_the_prepared_document() {
    let ctx = egui::Context::default();
    let mut s = shell();
    frame(&mut s, &ctx, vec![]);
    s.open_new();
    s.workbench.creation.name = "  ".into();
    let mut out = frame(&mut s, &ctx, vec![]);
    for _ in 0..3 {
        out = frame(&mut s, &ctx, vec![]);
    }
    let label = s.tr.t("project.create");
    click(&mut s, &ctx, &out, &label);
    assert_eq!(s.workbench.creation.error, s.tr.t("project.nameRequired"));
    s.workbench.creation.name = "  Created via button  ".into();
    out = frame(&mut s, &ctx, vec![]);
    click(&mut s, &ctx, &out, &label);
    assert_eq!(s.project.name(), "Created via button");
    assert!(s.project.is_modified());
    assert!(!s.workbench.creation.open);
}

#[test]
fn drawing_and_resume_shortcuts_restore_the_last_editor_control() {
    let ctx = egui::Context::default();
    let mut s = shell();
    frame(&mut s, &ctx, vec![]);
    s.dispatch(Request::OpenWith { id: "task".into(), payload: json!({"task":"geometry"}) }, &ctx);
    for _ in 0..3 {
        frame(&mut s, &ctx, vec![]);
    }
    let control = s.workbench.last_control.expect("Geometry mode selector focused");
    let key =
        |modifiers| egui::Event::Key { key: Key::F6, physical_key: None, pressed: true, repeat: false, modifiers };
    frame(&mut s, &ctx, vec![key(Modifiers::NONE)]);
    assert_ne!(ctx.memory(|m| m.focused()), Some(control));
    frame(
        &mut s,
        &ctx,
        vec![egui::Event::Key {
            key: Key::F6,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    frame(&mut s, &ctx, vec![key(Modifiers::SHIFT)]);
    assert_eq!(ctx.memory(|m| m.focused()), Some(control));
}

#[test]
fn rear_review_selects_and_reveals_the_member_clearances_without_an_edit() {
    let ctx = egui::Context::default();
    let mut s = shell();
    let doc: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/rear_clearance_assumed_29.json"
    )))
    .unwrap();
    s.project.replace(doc, None).unwrap();
    frame(&mut s, &ctx, vec![]);
    let before = s.project.document().clone();
    let check = checks::findings(s.project.preview(), &s.tr)
        .into_iter()
        .find(|c| matches!(&c.request,Request::OpenWith{id,..}if id=="rear-review"))
        .expect("Rear tyre finding");
    s.workbench.palettes.show(check.panel);
    s.dispatch(check.request, &ctx);
    let mut out = frame(&mut s, &ctx, vec![]);
    for _ in 0..5 {
        out = frame(&mut s, &ctx, vec![]);
    }
    assert!(texts(&out).contains(&s.tr.t("rear.clearance.title")), "{}", texts(&out));
    assert!(ctx.memory(|m| m.focused()).is_some());
    assert_eq!(s.project.document(), &before);
    assert!(!s.project.can_undo());
}

#[test]
fn drawing_menu_stays_inside_a_narrow_toolbar_in_all_languages() {
    for language in ["it", "en", "de", "es", "fr", "pt"] {
        let ctx = egui::Context::default();
        let mut s = shell();
        frame(&mut s, &ctx, vec![]);
        s.tr = I18n::new(language);
        let mut output = None;
        for _ in 0..4 {
            output = Some(ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(650., 900.))),
                    ..Default::default()
                },
                |ui| s.draw(ui),
            ));
        }
        let label = s.tr.t("steering.gif");
        let rect = output
            .unwrap()
            .shapes
            .into_iter()
            .find_map(|s| {
                if let egui::epaint::Shape::Text(t) = s.shape {
                    (t.galley.text() == label).then(|| egui::Rect::from_min_size(t.pos, t.galley.size()))
                } else {
                    None
                }
            })
            .expect("Visible GIF menu");
        assert!(rect.right() <= 650., "{language}: {rect:?}");
    }
}

#[test]
fn replacement_save_state_preserves_close_guards_for_created_and_imported_documents() {
    for unsaved in [false, true] {
        let ctx = egui::Context::default();
        let mut s = shell();
        let doc = s.project.query("project.new", json!({"preset":"gravel","name":"Incoming frame"})).unwrap()
            ["document"]
            .clone();
        s.dispatch(Request::ReplaceProject { document: doc, message: None, unsaved }, &ctx);
        assert_eq!(s.project.is_modified(), unsaved);
        assert!(!s.project.can_undo());
        s.request(Pending::Close, &ctx);
        assert_eq!(s.pending.is_some(), unsaved);
    }
}
