//! Real egui event harness for mounted component and study contracts.
use crate::{
    area::{Cx, Notice},
    i18n::I18n,
    project::{road, Project},
    service::HostService,
};
use eframe::egui;
use serde_json::Value;
use std::sync::Arc;
pub(super) struct Harness {
    pub context: egui::Context,
    pub project: Project,
    pub tr: I18n,
    pub notice: Option<Notice>,
    host: Arc<HostService>,
}
impl Harness {
    pub fn new() -> Self {
        let context = egui::Context::default();
        let mut style = (*context.style_of(egui::Theme::Light)).clone();
        style.animation_time = 0.;
        context.set_style_of(egui::Theme::Light, style);
        Self { context, project: road(), tr: I18n::new("en"), notice: None, host: Arc::new(HostService::new(|| {})) }
    }
    pub fn with<R>(&mut self, run: impl FnOnce(&mut Cx) -> R) -> R {
        run(&mut Cx {
            project: &mut self.project,
            tr: &self.tr,
            host: &self.host,
            egui: &self.context,
            notice: &mut self.notice,
            requests: &mut Vec::new(),
            events: &mut Vec::new(),
        })
    }
    pub fn frame(
        &mut self,
        events: Vec<egui::Event>,
        mut render: impl FnMut(&mut egui::Ui, &mut Cx),
    ) -> egui::FullOutput {
        let context = self.context.clone();
        let modifiers = events
            .iter()
            .rev()
            .find_map(|event| match event {
                egui::Event::Key { modifiers, .. } | egui::Event::PointerButton { modifiers, .. } => Some(*modifiers),
                _ => None,
            })
            .unwrap_or_default();
        context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 1800.))),
                events,
                modifiers,
                ..Default::default()
            },
            |ui| {
                self.with(|cx| {
                    render(ui, cx);
                });
            },
        )
    }
    pub fn texts(output: &egui::FullOutput) -> Vec<(String, egui::Pos2)> {
        output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::epaint::Shape::Text(t) => {
                    let pos = t.pos + t.galley.size() / 2.;
                    s.clip_rect.contains(pos).then(|| (t.galley.text().into(), pos))
                }
                _ => None,
            })
            .collect()
    }
    pub fn click(&mut self, label: &str, mut render: impl FnMut(&mut egui::Ui, &mut Cx)) {
        self.frame(Vec::new(), &mut render);
        let out = self.frame(Vec::new(), &mut render);
        let pos = Self::texts(&out)
            .into_iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("Missing control {label}"))
            .1;
        self.pointer(pos, true, &mut render);
        self.pointer(pos, false, render);
    }
    pub fn pointer(&mut self, pos: egui::Pos2, pressed: bool, render: impl FnMut(&mut egui::Ui, &mut Cx)) {
        self.frame(
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            render,
        );
    }
    pub fn evidence(&self, name: &str, value: &Value) {
        if let Ok(path) = std::env::var("BIKECRAFT_COMPONENTS_EVIDENCE_DIR") {
            let path = std::path::Path::new(&path);
            std::fs::create_dir_all(path).unwrap();
            std::fs::write(path.join(format!("{name}.json")), serde_json::to_vec_pretty(value).unwrap()).unwrap();
        }
    }
}

#[test]
fn all_new_entry_points_refuse_special_projects_and_keep_ordinary_longtail_tools() {
    use crate::area::{Area, Request};
    let mut h = Harness::new();
    // The existing family matrix covers every variant; exercise each new handler here.
    for family in ["tandem", "long_john", "longtail"] {
        h.project = road();
        h.project
            .edit("project.special_frame.apply", serde_json::json!({"family":family,"variant":"diamond"}), None)
            .unwrap();
        let before = h.project.document().clone();
        let mut areas: Vec<(Box<dyn Area>, &str)> = vec![
            (Box::new(super::drivetrain::Drivetrain::default()), "drivetrain"),
            (Box::new(super::fit::Fit::default()), "fit"),
            (Box::new(super::uci::Uci::default()), "uci"),
            (Box::new(super::lean::Lean::default()), "lean"),
        ];
        for (area, id) in &mut areas {
            h.notice = None;
            h.with(|cx| assert!(area.handle(&Request::Open((*id).into()), cx)));
            if family != "longtail" {
                assert_eq!(h.notice.as_ref().unwrap().text, h.tr.t("special.catalog.active"));
            } else {
                assert!(h.notice.is_none());
            }
            assert_eq!(&before, h.project.document());
        }
    }
}

pub(super) fn complete() -> Harness {
    let mut h = Harness::new();
    for op in ["assembly.front_end", "assembly.seating", "assembly.drivetrain"] {
        h.project.edit(op, serde_json::json!({}), None).unwrap();
    }
    h.project.edit("assembly.drivetrain",serde_json::json!({"changes":{"pedal_fit":{"left":{"mounting":"platform"},"right":{"mounting":"clipless"}}}}),None).unwrap();
    h
}
pub(super) fn wait(query: &mut super::analysis_ui::Query) -> Result<Value, String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        if let Some(result) = query.take() {
            return result;
        }
        assert!(std::time::Instant::now() < deadline, "Study query timed out");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}
