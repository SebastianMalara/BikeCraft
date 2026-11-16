//! Studio's "Genera 3D": direct STEP, FreeCAD and SolidCraft through the bundled host.

use std::path::PathBuf;

use eframe::egui;

use crate::area::{Area, Bar, Cx, Event, Pending, Request};
use crate::service::{ExportKind, Exported};

#[derive(Default)]
pub struct Export3d {
    running: Option<ExportKind>,
    work: Pending<Result<Exported, String>>,
}

impl Export3d {
    fn choose(&mut self, kind: ExportKind, cx: &mut Cx) {
        let dialog = rfd::FileDialog::new().add_filter(cx.t(kind.label()), &[kind.extension()]).set_file_name(format!(
            "{}.{}",
            cx.project.name(),
            kind.extension()
        ));
        if let Some(destination) = dialog.save_file() {
            self.start(kind, destination, cx);
        }
    }

    fn start(&mut self, kind: ExportKind, destination: PathBuf, cx: &mut Cx) {
        if self.running.is_some() {
            return;
        }
        let client = match cx.host.client(cx.tr) {
            Ok(client) => client,
            Err(text) => {
                cx.fail(text.clone());
                cx.emit(Event::Exported(Err(text)));
                return;
            }
        };
        self.running = Some(kind);
        cx.notify(cx.tr.f("desktop.export.running", &[("format", &cx.t(kind.label()))]));
        let document = cx.project.document().clone();
        // CAD work can take minutes: the window stays responsive.
        self.work.start(cx.egui, move || client.export(kind, &document, &destination));
    }
}

impl Area for Export3d {
    fn id(&self) -> &'static str {
        "export3d"
    }

    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar != Bar::Project {
            return;
        }
        let mut chosen = None;
        ui.add_enabled_ui(self.running.is_none(), |ui| {
            ui.menu_button(cx.t("build.generate"), |ui| {
                for kind in ExportKind::ALL {
                    if ui.button(cx.t(kind.label())).clicked() {
                        chosen = Some(kind);
                        ui.close();
                    }
                }
            });
        });
        if self.running.is_some() {
            ui.spinner();
        }
        if let Some(kind) = chosen {
            self.choose(kind, cx);
        }
    }

    fn poll(&mut self, cx: &mut Cx) {
        if let Some(outcome) = self.work.take() {
            self.running = None;
            match &outcome {
                Ok(exported) => cx.notify(exported.summary(cx.tr)),
                Err(text) => cx.fail(text.clone()),
            }
            cx.emit(Event::Exported(outcome));
        }
    }

    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        match request {
            Request::Export { kind, path } => {
                self.start(*kind, path.clone(), cx);
                true
            }
            _ => false,
        }
    }
}
