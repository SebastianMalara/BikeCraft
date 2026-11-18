//! Component UI contracts and core-backed evidence projects. No host is started.
use super::*;
use crate::area::{Event, Notice};
use crate::i18n::{I18n, LANGUAGES};
use crate::project::{road, Project};
use crate::service::HostService;
use serde_json::json;
use std::sync::Arc;

struct TestUi {
    context: egui::Context,
    project: Project,
    components: Components,
    tr: I18n,
    host: Arc<HostService>,
    notice: Option<Notice>,
    requests: Vec<Request>,
    events: Vec<Event>,
}
impl TestUi {
    fn new() -> Self {
        let context = egui::Context::default();
        let mut style = (*context.style_of(egui::Theme::Light)).clone();
        style.animation_time = 0.0;
        context.set_style_of(egui::Theme::Light, style);
        Self {
            context,
            project: road(),
            components: Components { open: true, ..Default::default() },
            tr: I18n::new("en"),
            host: Arc::new(HostService::new(|| {})),
            notice: None,
            requests: Vec::new(),
            events: Vec::new(),
        }
    }
    fn cx<R>(&mut self, run: impl FnOnce(&mut Components, &mut Cx) -> R) -> R {
        run(
            &mut self.components,
            &mut Cx {
                project: &mut self.project,
                tr: &self.tr,
                host: &self.host,
                egui: &self.context,
                notice: &mut self.notice,
                requests: &mut self.requests,
                events: &mut self.events,
            },
        )
    }
    fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let context = self.context.clone();
        context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1500., 1000.))),
                events,
                ..Default::default()
            },
            |_| {
                self.cx(|area, cx| area.windows(cx));
            },
        )
    }
    fn texts(output: &egui::FullOutput) -> Vec<(String, egui::Pos2)> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => {
                    let center = text.pos + text.galley.size() / 2.;
                    clipped.clip_rect.contains(center).then(|| (text.galley.text().to_owned(), center))
                }
                _ => None,
            })
            .collect()
    }
    fn click(&mut self, key: &str) {
        self.frame(Vec::new());
        let output = self.frame(Vec::new());
        let label = self.tr.t(key);
        let position = Self::texts(&output)
            .into_iter()
            .find(|(text, _)| text == &label)
            .unwrap_or_else(|| panic!("Control not painted: {label}"))
            .1;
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
fn mounted() -> Project {
    let mut project = road();
    project.edit("assembly.front_end", json!({}), None).unwrap();
    project.edit("assembly.seating", json!({}), None).unwrap();
    project.edit("assembly.brakes", json!({"changes":{"front":{},"rear":{"kind":"rim"}}}), None).unwrap();
    project
}

#[test]
fn wheels_owns_brakes_and_keeps_the_other_panel_contributors() {
    let components = Components::default();
    assert!(components.panels().contains(&Panel::Wheels));
    assert!(!components.panels().contains(&Panel::Drivetrain));
    assert_eq!(brakes::Brakes::default().panels(), [Panel::Wheels]);
    assert_eq!(Section::request("brakes"), Some(Section::Brakes));
    assert_eq!(Section::Wheels.key(), "panel.wheels");
}

#[test]
fn actual_egui_buttons_mount_components_and_toggle_automatic_caliper_pose() {
    let mut ui = TestUi::new();
    ui.click("equipment.attachFront");
    assert!(ui.project.document()["front_end"].is_object());
    ui.click("equipment.attachSeating");
    assert!(ui.project.document()["seating"].is_object());
    ui.click("brake.add");
    assert!(ui.project.document()["brakes"]["front"].is_object());
    assert!(ui.project.document()["brakes"]["front"]["caliper_angle_deg"].is_null());
    let angle = ui.project.preview()["brakes"]["sides"]["front"]["caliper_angle_deg"].clone();
    ui.click("brake.automaticPlacement");
    assert_eq!(ui.project.document()["brakes"]["front"]["caliper_angle_deg"], angle);
    ui.click("brake.automaticPlacement");
    assert!(ui.project.document()["brakes"]["front"]["caliper_angle_deg"].is_null());
    ui.project.undo().unwrap();
    assert_eq!(ui.project.document()["brakes"]["front"]["caliper_angle_deg"], angle);
    ui.project.redo().unwrap();
    assert_eq!(ui.project.preview()["brakes"]["sides"]["front"]["placement"], "automatic");
}

#[test]
fn hand_contact_request_reveals_the_correct_mounted_cockpit_controls() {
    let mut ui = TestUi::new();
    ui.project = mounted();
    for kind in ["flat", "drop"] {
        ui.project.edit("project.geometry", json!({"front_end_changes":{"handlebar_kind":kind}}), None).unwrap();
        assert!(ui.cx(|area, cx| area.handle(&Request::Open("hand-contact".into()), cx)));
        ui.frame(Vec::new());
        let output = ui.frame(Vec::new());
        let texts = TestUi::texts(&output);
        assert!(texts.iter().any(|(text, _)| text == &ui.tr.t("front.hand_offset_x_mm")));
        assert!(texts.iter().any(|(text, _)| text == &ui.tr.t("front.hand_offset_z_mm")));
        if kind == "drop" {
            assert!(texts.iter().any(|(text, _)| text == &ui.tr.t("front.handPosition")));
        }
        assert!(ui.components.open);
        assert_eq!(ui.components.focus, Some(Section::Cockpit));
    }
}

#[test]
fn catalogue_family_matrix_gates_mounted_tools_but_leaves_material_longtail_ordinary() {
    for family in ["tandem", "long_john", "longtail"] {
        for variant in ["diamond", "step-through", "mixte", "branched"] {
            let mut project = road();
            project.edit("project.special_frame.apply", json!({"family":family,"variant":variant}), None).unwrap();
            assert_eq!(ordinary_tools(project.document()), family == "longtail", "{family}/{variant}");
            let mut ui = TestUi::new();
            ui.project = project;
            if family == "longtail" {
                ui.click("equipment.attachFront");
                assert!(ui.project.document()["front_end"].is_object());
            } else {
                let before = ui.project.document().clone();
                ui.click("equipment.attachFront");
                ui.click("equipment.attachSeating");
                ui.click("brake.add");
                assert_eq!(*ui.project.document(), before, "disabled native actions changed the special project");
                ui.components.open = false;
                for id in [
                    "components",
                    "wheels",
                    "cockpit",
                    "hand-contact",
                    "seating",
                    "brakes",
                    "steering",
                    "fork-travel",
                    "fork-steering-envelope",
                    "rider",
                    "rider-profile",
                    "rider-view",
                    "fit",
                    "uci",
                    "lean",
                ] {
                    assert!(ui.cx(|area, cx| area.handle(&Request::Open(id.into()), cx)), "{id}");
                    assert!(!ui.components.open, "{id}");
                    assert_eq!(ui.notice.as_ref().unwrap().text, ui.tr.t("special.catalog.active"));
                }
                assert_eq!(*ui.project.document(), before);
            }
        }
    }
}

#[test]
fn final_studies_reject_special_projects_without_changing_document_or_history() {
    let mut h = test_support::Harness::new();
    for family in ["tandem", "long_john"] {
        h.project = road();
        h.project.edit("project.special_frame.apply", json!({"family":family,"variant":"mixte"}), None).unwrap();
        let before = h.project.document().clone();
        let mut areas: Vec<Box<dyn Area>> = vec![
            Box::new(steering::Steering::default()),
            Box::new(fork_travel::ForkTravel::default()),
            Box::new(rider::Rider::default()),
        ];
        for (area, id) in areas.iter_mut().zip(["steering", "fork-travel", "rider-view"]) {
            assert!(h.with(|cx| area.handle(&Request::Open(id.into()), cx)));
            assert_eq!(h.notice.as_ref().unwrap().text, h.tr.t("special.catalog.active"));
            assert_eq!(&before, h.project.document());
        }
        h.project.undo().unwrap();
        assert!(ordinary_tools(h.project.document()));
    }
}

#[test]
fn native_mounted_sections_render_studios_texts_in_each_language() {
    let mut ui = TestUi::new();
    ui.project = mounted();
    let before = ui.project.document().clone();
    for (language, _) in LANGUAGES {
        ui.tr = I18n::new(language);
        ui.frame(Vec::new());
        let output = ui.frame(Vec::new());
        let texts = TestUi::texts(&output);
        for key in [
            "wheel.front",
            "wheel.rear",
            "wheel.visibility",
            "front.stem",
            "equipment.post",
            "brake.automaticPlacement",
            "brake.automaticHelp",
        ] {
            assert!(texts.iter().any(|(text, _)| text == &ui.tr.t(key)), "{language}: {key}");
        }
        let angle = ui.project.preview()["brakes"]["sides"]["front"]["caliper_angle_deg"].as_f64().unwrap();
        assert!(
            texts.iter().any(|(text, _)| text.parse::<f64>().ok().is_some_and(|value| (value - angle).abs() <= 0.051)),
            "resolved automatic angle must be painted"
        );
    }
    assert_eq!(*ui.project.document(), before, "painting native fields must preserve full-precision saved values");
}

#[test]
fn mounted_field_audit_and_evidence_projects_use_the_real_core() {
    let folder = std::env::var_os("BIKECRAFT_COMPONENTS_EVIDENCE_DIR").map(std::path::PathBuf::from);
    if let Some(folder) = &folder {
        std::fs::create_dir_all(folder).unwrap();
    }
    let write = |name: &str, p: &Project| {
        if let Some(folder) = &folder {
            std::fs::write(folder.join(format!("{name}.json")), serde_json::to_string_pretty(p.document()).unwrap())
                .unwrap();
        }
    };
    let mut p = mounted();
    write("mounted", &p);
    for key in wheels::FIELDS {
        assert!(p.document()["wheels"]["front"][key].is_number(), "{key}");
    }
    for (_, fields) in cockpit::GROUPS {
        for key in *fields {
            assert!(p.document()["front_end"][key].is_number(), "{key}");
        }
    }
    p.edit("project.geometry", json!({"front_end_changes":{"suspension":{"travel_mm":80,"compression_mm":20}}}), None)
        .unwrap();
    assert_eq!(p.preview()["front_end"]["suspension"]["compression_percent"], 25.0);
    write("suspension", &p);
    for position in ["tops", "hoods", "drops"] {
        p.edit("project.geometry",json!({"front_end_changes":{"handlebar_kind":"drop","drop_hand_position":position,"hand_offset_x_mm":12,"hand_offset_z_mm":-7}}),None).unwrap();
        write(&format!("drop-{position}"), &p);
    }
    p.edit("project.geometry",json!({"seating_changes":{"post_kind":"dropper","dropper_travel_mm":100,"dropper_compression_mm":20,"free_insertion_depth_mm":180}}),None).unwrap();
    write("dropper", &p);
    let r = &p.preview()["seating"]["datums"]["extended_saddle_reference"];
    let target = json!({"mode":"saddle_xy","x_mm":r[0],"z_mm":r[2]});
    p.edit("project.geometry", json!({"seating_changes":{"position_control":target}}), None).unwrap();
    write("saddle-xy", &p);
    p.edit("project.geometry",json!({"seating_changes":{"independent_fit_datum":{"origin_mm":[0,0,500],"axis":[-0.3,0,1]},"position_control":null}}),None).unwrap();
    write("independent", &p);
    p.edit(
        "assembly.brakes",
        json!({"changes":{"front":{"caliper_angle_deg":125},"rear":{"kind":"disc","mount_family":"post_mount"}}}),
        None,
    )
    .unwrap();
    write("manual-brake", &p);
    p.edit("assembly.brakes", json!({"changes":{"front":{"caliper_angle_deg":null}}}), None).unwrap();
    assert_eq!(p.preview()["brakes"]["sides"]["front"]["placement"], "automatic");
    let before = p.document().clone();
    assert!(p
        .edit(
            "project.geometry",
            json!({"front_end_changes":{"suspension":{"travel_mm":80,"compression_mm":81}}}),
            None
        )
        .is_err());
    assert_eq!(*p.document(), before, "invalid component edits must be atomic");
    for family in ["tandem", "long_john", "longtail"] {
        let mut p = road();
        p.edit("project.special_frame.apply", json!({"family":family,"variant":"mixte"}), None).unwrap();
        write(family, &p);
    }
}

#[test]
fn real_wheel_selector_and_visibility_never_edit_the_project_or_undo_history() {
    let mut ui = TestUi::new();
    ui.project = mounted();
    let document = ui.project.document().clone();
    ui.project.replace(document.clone(), None).unwrap();
    ui.click("wheel.front");
    assert_eq!(
        ui.components.selected,
        Some(picking::Target::Wheel("front")),
        "inspector selection must follow through to the drawing"
    );
    ui.click("wheel.visibility");
    assert!(!ui.project.wheel_visible("front"));
    assert!(ui.project.wheel_visible("rear"));
    assert_eq!(*ui.project.document(), document);
    assert!(!ui.project.is_modified() && !ui.project.can_undo());
    ui.click("wheel.visibility");
    assert!(ui.project.wheel_visible("front"));
    assert!(!ui.project.is_modified() && !ui.project.can_undo());
}

#[test]
fn actual_post_selector_remembers_dropper_settings_after_rigid_and_optional_depth_clears() {
    let mut ui = TestUi::new();
    ui.project = mounted();
    ui.click("seat.rigid");
    ui.click("seat.dropper");
    assert_eq!(ui.project.document()["seating"]["post_kind"], "dropper");
    assert_eq!(ui.project.document()["seating"]["dropper_travel_mm"], 100.0);
    ui.project
        .edit(
            "project.geometry",
            json!({"seating_changes":{"dropper_compression_mm":25,"free_insertion_depth_mm":180}}),
            None,
        )
        .unwrap();
    ui.click("seat.dropper");
    ui.click("seat.rigid");
    assert_eq!(ui.project.document()["seating"]["post_kind"], "rigid");
    assert_eq!(ui.project.document()["seating"]["dropper_travel_mm"], 0.0);
    assert_eq!(ui.project.document()["seating"]["dropper_compression_mm"], 0.0);
    ui.click("seat.rigid");
    ui.click("seat.dropper");
    assert_eq!(ui.project.document()["seating"]["dropper_travel_mm"], 100.0);
    assert_eq!(ui.project.document()["seating"]["dropper_compression_mm"], 25.0);
    ui.click("seat.postAdvanced");
    ui.click("seat.free_insertion_depth_mm");
    assert!(ui.project.document()["seating"]["free_insertion_depth_mm"].is_null());
    ui.project.undo().unwrap();
    assert_eq!(ui.project.document()["seating"]["free_insertion_depth_mm"], 180.0);
}

#[test]
fn shared_wheels_panel_draws_wheels_before_brakes_and_leaves_the_hint_to_frame_area() {
    let mut ui = TestUi::new();
    ui.project = mounted();
    let context = ui.context.clone();
    let mut frame = || {
        context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500., 1600.))),
                ..Default::default()
            },
            |native| {
                ui.cx(|area, cx| area.panel(Panel::Wheels, native, cx));
            },
        )
    };
    frame();
    let output = frame();
    let texts = TestUi::texts(&output);
    let hint = ui.tr.t("geometry.review.mountedWheelHint");
    assert!(
        !texts.iter().any(|(text, _)| text == &hint),
        "frame geometry already supplies this hint in the shared panel"
    );
    let wheel = texts.iter().find(|(text, _)| text == &ui.tr.t("wheel.axle_diameter_mm")).unwrap();
    let brake = texts.iter().find(|(text, _)| text == &ui.tr.t("brake.panel")).unwrap();
    assert!(wheel.1.y < brake.1.y, "brakes must follow the wheel editors, as in Studio");
}
