//! The interface between the window shell and the feature areas.
//!
//! Each Studio feature lives in one area module under `src/areas/`. An area
//! keeps its own state and draws its own controls; it reaches the rest of the
//! application only through [`Cx`]:
//!
//! - the project (`cx.project`): document, history, core operations, drawing;
//! - interface text (`cx.tr`) from Studio's catalogue;
//! - the bundled host (`cx.host`) for what only Python can do;
//! - the status line (`cx.notify`, `cx.fail`, `cx.report`);
//! - requests to the shell (`cx.request`), such as replacing the project.
//!
//! Areas never call each other. What two areas share goes into this file or
//! into `project.rs`, `core.rs`, `service.rs` or `i18n.rs`.

use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use eframe::egui;
use serde_json::Value;

use crate::drawing::Camera;
use crate::i18n::I18n;
use crate::project::{Project, View};
use crate::service::{ExportKind, Exported, HostService};

/// Inspector panels, in Studio's order, with Studio's label keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Panel {
    Topology,
    Geometry,
    Tubes,
    Wheels,
    Cockpit,
    Seating,
    Drivetrain,
    Mass,
    Rider,
    Project,
}

impl Panel {
    pub const ALL: [Self; 10] = [
        Self::Topology,
        Self::Geometry,
        Self::Tubes,
        Self::Wheels,
        Self::Cockpit,
        Self::Seating,
        Self::Drivetrain,
        Self::Mass,
        Self::Rider,
        Self::Project,
    ];

    /// Studio's key for the panel title; the hint is the same key + `Hint`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Topology => "panel.topology",
            Self::Geometry => "panel.geometry",
            Self::Tubes => "panel.tubes",
            Self::Wheels => "panel.wheels",
            Self::Cockpit => "panel.cockpit",
            Self::Seating => "panel.seating",
            Self::Drivetrain => "panel.drivetrain",
            Self::Mass => "panel.mass",
            Self::Rider => "panel.rider",
            Self::Project => "panel.project",
        }
    }

    /// Open by default, as in Studio.
    pub fn open_by_default(self) -> bool {
        self == Self::Geometry
    }
}

/// Where the shell places an area's toolbar controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    /// Studio's project bar: new, wizard, open, import, save, 3D.
    Project,
    /// Studio's drawing bar: views, annotations, comparison, sheet, export.
    Drawing,
}

/// Requests from an area to the shell or to other areas.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Apply a supported interface language without changing the project.
    SetUiLanguage(String),
    /// Replace the project, asking first if unsaved changes would be lost.
    ReplaceProject {
        document: Value,
        message: Option<String>,
        /// Newly created/imported projects need a save; archive and share opens do not.
        unsaved: bool,
    },
    /// Open an area's window by id (Studio tasks, smoke tests).
    Open(String),
    // Areas 1/2/4/5 — immutable study/build routes; no project edit.
    OpenWith {
        id: String,
        payload: Value,
    },
    BuildFrameWithMiters {
        document: Value,
        miter_joints: Vec<String>,
    },
    // End study/build routes.
    /// Export the current project (menu, smoke tests).
    Export {
        kind: ExportKind,
        path: std::path::PathBuf,
    },
}

/// Results areas publish for the shell (status line, test hooks).
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Exported(Result<Exported, String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub text: String,
    pub error: bool,
}

// Group 4 — transient rejected editor drafts advertised to the status line.
#[derive(Clone, Debug)]
pub struct EditorRecovery {
    pub field: Option<String>,
    pub message: String,
}
pub fn editor_recovery(ctx: &egui::Context) -> Option<EditorRecovery> {
    ctx.data(|d| d.get_temp(egui::Id::new("bikecraft.editor.recovery")))
}
pub fn publish_editor_recovery(ctx: &egui::Context, recovery: Option<EditorRecovery>) {
    ctx.data_mut(|d| {
        let id = egui::Id::new("bikecraft.editor.recovery");
        if let Some(recovery) = recovery {
            d.insert_temp(id, recovery);
        } else {
            d.remove::<EditorRecovery>(id);
        }
    });
}
// End group 4.

pub struct Cx<'a> {
    pub project: &'a mut Project,
    pub tr: &'a I18n,
    pub host: &'a Arc<HostService>,
    pub egui: &'a egui::Context,
    pub(crate) notice: &'a mut Option<Notice>,
    pub(crate) requests: &'a mut Vec<Request>,
    pub(crate) events: &'a mut Vec<Event>,
}

impl Cx<'_> {
    pub fn notify(&mut self, text: impl Into<String>) {
        *self.notice = Some(Notice { text: text.into(), error: false });
    }

    pub fn fail(&mut self, text: impl Into<String>) {
        *self.notice = Some(Notice { text: text.into(), error: true });
    }

    /// Show an error, or `done` (if any) on success. A failure never changes the project.
    pub fn report(&mut self, outcome: Result<(), String>, done: Option<String>) {
        match outcome {
            Ok(()) => {
                if let Some(text) = done {
                    self.notify(text);
                }
            }
            Err(text) => self.fail(text),
        }
    }

    pub fn clear_notice(&mut self) {
        *self.notice = None;
    }

    pub fn request(&mut self, request: Request) {
        self.requests.push(request);
    }

    pub fn emit(&mut self, event: Event) {
        self.events.push(event);
    }

    /// Shorthand for `cx.tr.t(key)`.
    pub fn t(&self, key: &str) -> String {
        self.tr.t(key)
    }
}

/// The drawing canvas as overlays see it: where the drawing is on screen.
pub struct CanvasView {
    pub rect: egui::Rect,
    pub view: View,
    pub camera: Camera,
    /// Final rendered projection after all local display filters, in SVG coordinates.
    pub source_svg: std::sync::Arc<str>,
    /// Changes when source_svg changes, independently of document history.
    pub source_revision: u64,
}

impl CanvasView {
    /// Screen position of a frame point in millimetres (x forward, y up from the bottom bracket).
    pub fn to_screen(&self, (x, y): (f64, f64)) -> egui::Pos2 {
        let centre = self.rect.center();
        let point = self.camera.to_screen([centre.x, centre.y], self.rect.size().into(), [x as f32, -(y as f32)]);
        egui::pos2(point[0], point[1])
    }

    /// Frame point in millimetres under a screen position.
    pub fn to_frame(&self, position: egui::Pos2) -> (f64, f64) {
        let centre = self.rect.center();
        let point = self.camera.to_drawing([centre.x, centre.y], self.rect.size().into(), [position.x, position.y]);
        (point[0] as f64, -point[1] as f64)
    }
}

/// One Studio feature area. Every method has a default, so an area
/// implements only what it shows.
pub trait Area {
    /// A stable id, also used by [`Request::Open`].
    fn id(&self) -> &'static str;

    /// Panels this area fills. A panel nobody claims says it is not available yet.
    fn panels(&self) -> &[Panel] {
        &[]
    }

    /// Controls inside one of [`Area::panels`].
    fn panel(&mut self, _panel: Panel, _ui: &mut egui::Ui, _cx: &mut Cx) {}

    /// Buttons and menus in one of the toolbars.
    fn toolbar(&mut self, _bar: Bar, _ui: &mut egui::Ui, _cx: &mut Cx) {}

    /// Dialogs and windows, drawn after the panels.
    fn windows(&mut self, _cx: &mut Cx) {}

    /// Handles and marks drawn over the drawing; may take pointer input.
    fn canvas(&mut self, _canvas: &CanvasView, _ui: &mut egui::Ui, _cx: &mut Cx) {}

    /// Called every frame before drawing, to collect finished background work.
    fn poll(&mut self, _cx: &mut Cx) {}

    /// The project was replaced: drop state that belonged to the old one.
    fn project_replaced(&mut self, _cx: &mut Cx) {}

    /// Handle a request addressed to areas. Return true when handled.
    fn handle(&mut self, _request: &Request, _cx: &mut Cx) -> bool {
        false
    }

    /// The application is closing.
    fn exit(&mut self) {}
}

/// Work running away from the window thread, polled each frame.
pub struct Pending<T> {
    receiver: Option<Receiver<T>>,
}

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Self { receiver: None }
    }
}

impl<T: Send + 'static> Pending<T> {
    /// Run `work` on another thread; the window repaints when it ends.
    /// Starting again replaces (and ignores) a previous unfinished run.
    pub fn start(&mut self, egui: &egui::Context, work: impl FnOnce() -> T + Send + 'static) {
        let (sender, receiver) = channel();
        let egui = egui.clone();
        std::thread::spawn(move || {
            let _ = sender.send(work());
            egui.request_repaint();
        });
        self.receiver = Some(receiver);
    }

    pub fn busy(&self) -> bool {
        self.receiver.is_some()
    }

    /// The result, once, when the work has ended.
    pub fn take(&mut self) -> Option<T> {
        match self.receiver.as_ref()?.try_recv() {
            Ok(value) => {
                self.receiver = None;
                Some(value)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.receiver = None;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_work_delivers_its_result_once() {
        let egui = egui::Context::default();
        let mut pending = Pending::default();
        assert!(!pending.busy() && pending.take().is_none());
        pending.start(&egui, || 6 * 7);
        assert!(pending.busy());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut result = None;
        while result.is_none() && std::time::Instant::now() < deadline {
            result = pending.take();
        }
        assert_eq!(result, Some(42));
        assert!(!pending.busy() && pending.take().is_none());
    }

    #[test]
    fn panels_follow_studio_order_and_keys() {
        assert_eq!(Panel::ALL[0].key(), "panel.topology");
        assert_eq!(Panel::ALL[9].key(), "panel.project");
        for panel in Panel::ALL {
            assert!(I18n::has(panel.key()) && I18n::has(&format!("{}Hint", panel.key())), "{:?}", panel);
        }
        assert_eq!(Panel::ALL.iter().filter(|panel| panel.open_by_default()).count(), 1);
    }

    #[test]
    fn the_canvas_maps_frame_points_both_ways() {
        let view = crate::drawing::ViewBox { x: -800.0, y: -620.0, width: 1800.0, height: 940.0 };
        let canvas = CanvasView {
            rect: egui::Rect::from_min_size(egui::pos2(300.0, 60.0), egui::vec2(1000.0, 700.0)),
            view: View::Side,
            camera: Camera::fit(view),
            source_svg: "".into(),
            source_revision: 0,
        };
        let screen = canvas.to_screen((385.0, 555.0));
        let (x, y) = canvas.to_frame(screen);
        assert!((x - 385.0).abs() < 1e-3 && (y - 555.0).abs() < 1e-3);
        assert!(canvas.rect.contains(screen));
    }
}
