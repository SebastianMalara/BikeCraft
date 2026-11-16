//! Area "Disegno e documenti": views, canvas, drawing tools, annotations,
//! comparison, sheets, drawing export and animations.
//!
//! Owned files: everything under `src/areas/documents/` and `src/drawing.rs`.
//! Status against Studio: `desktop/PARITY.md`.

mod canvas;

use eframe::egui;

use crate::area::{Area, Bar, Cx};
use crate::project::View;

pub use canvas::Canvas;

/// The drawing area of the window. The shell keeps it apart from the other
/// areas because it owns the central canvas, on which the others draw.
#[derive(Default)]
pub struct Documents {
    pub canvas: Canvas,
}

impl Area for Documents {
    fn id(&self) -> &'static str {
        "documents"
    }

    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar != Bar::Drawing {
            return;
        }
        let mut chosen = cx.project.view();
        for view in View::ALL {
            ui.selectable_value(&mut chosen, view, cx.t(view.label()));
        }
        if chosen != cx.project.view() {
            let outcome = cx.project.set_view(chosen);
            self.canvas.fit();
            cx.report(outcome, None);
        }
        if ui.button(cx.t("drawing.fit")).clicked() {
            self.canvas.fit();
        }
    }

    fn project_replaced(&mut self, _cx: &mut Cx) {
        self.canvas.fit();
    }
}
