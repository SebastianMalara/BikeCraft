//! The open project, its history and its drawing. No window code.
//!
//! Every area changes the project through [`Project::edit`]: it names a core
//! operation that returns a document, and the result becomes the new current
//! revision only if the core accepts it and it can be drawn. Undo, redo, the
//! modified marker and redraws then work the same for every tool.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::core::Engine;

/// As in Studio: older revisions are dropped beyond this many undo steps.
pub const HISTORY_LIMIT: usize = 50;

/// The drawing views of the project canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Side,
    Top,
    Cockpit,
}

impl View {
    pub const ALL: [Self; 3] = [Self::Side, Self::Top, Self::Cockpit];

    pub fn id(self) -> &'static str {
        match self {
            Self::Side => "side",
            Self::Top => "top",
            Self::Cockpit => "cockpit",
        }
    }

    /// Studio's label key for the view tab.
    pub fn label(self) -> &'static str {
        match self {
            Self::Side => "common.side",
            Self::Top => "common.rearPlan",
            Self::Cockpit => "common.cockpitPlan",
        }
    }
}

struct Step {
    document: Value,
    /// Consecutive changes of one gesture share a group and one undo step.
    group: Option<String>,
}

pub struct Project {
    engine: Engine,
    history: Vec<Step>,
    cursor: usize,
    preview: Value,
    view: View,
    language: String,
    canvas_grid: bool,
    /// Grows with every change of what must be drawn.
    revision: u64,
    /// Grows when the project is replaced (new, open, import).
    generation: u64,
    /// Drawing preferences, independent of the saved document and undo history.
    wheel_visibility: [bool; 2],
    saved_cursor: Option<usize>,
    pub path: Option<PathBuf>,
}

impl Project {
    pub fn new(engine: Engine, preset: &str, language: &str) -> Result<Self, String> {
        let document = engine.run("project.new", json!({ "preset": preset }))?["document"].take();
        let preview = engine.preview(&document, View::Side.id(), language)?;
        Ok(Self {
            engine,
            history: vec![Step { document, group: None }],
            cursor: 0,
            preview,
            view: View::Side,
            language: language.into(),
            canvas_grid: true,
            revision: 0,
            generation: 0,
            wheel_visibility: [true; 2],
            saved_cursor: Some(0),
            path: None,
        })
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn document(&self) -> &Value {
        &self.history[self.cursor].document
    }

    // Area 4 — comparison session history (read-only snapshots).
    pub fn undo_documents(&self) -> Vec<Value> {
        self.history[..self.cursor].iter().rev().take(HISTORY_LIMIT).map(|step| step.document.clone()).collect()
    }
    // End Area 4 comparison history.

    /// The core's solution and drawing of the current revision in the current view.
    pub fn preview(&self) -> &Value {
        &self.preview
    }

    pub fn view(&self) -> View {
        self.view
    }

    /// Language of the drawing and its exports, independent of interface text.
    pub fn drawing_language(&self) -> &str {
        &self.language
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn is_modified(&self) -> bool {
        self.saved_cursor != Some(self.cursor)
    }

    /// An archived snapshot is a save only while it is still the current revision.
    pub fn mark_archived(&mut self, document: &Value) {
        if self.document() == document {
            self.saved_cursor = Some(self.cursor);
        }
    }

    pub fn name(&self) -> &str {
        self.preview["effective_geometry"]["name"].as_str().unwrap_or("BikeCraft")
    }

    /// Run a read-only core operation (studies, checks, reports).
    pub fn query(&self, operation: &str, payload: Value) -> Result<Value, String> {
        self.engine.run(operation, payload)
    }

    /// A solved frame quantity of the current project, in millimetres or degrees.
    pub fn value(&self, key: &str) -> Option<f64> {
        self.preview["effective_geometry"][key].as_f64()
    }

    /// Position of a drawing datum, x forward and y up from the bottom bracket.
    pub fn datum(&self, name: &str) -> Option<(f64, f64)> {
        let point = &self.preview["drawing"]["datums"][name];
        Some((point[0].as_f64()?, point[1].as_f64()?))
    }

    fn draw(&self, document: &Value, view: View) -> Result<Value, String> {
        let mut preview = self.engine.preview(document, view.id(), &self.language)?;
        if let Some(svg) = preview["svg"].as_str() {
            let mut svg = svg.to_string();
            for (index, side) in ["front", "rear"].iter().enumerate() {
                if !self.wheel_visibility[index] {
                    svg = svg.replace(
                        &format!("data-wheel=\"wheel.{side}\""),
                        &format!("data-wheel=\"wheel.{side}\" visibility=\"hidden\""),
                    );
                }
            }
            preview["svg"] = Value::String(svg);
        }
        if !self.canvas_grid {
            if let Some(svg) = preview["svg"].as_str() {
                preview["svg"] = json!(svg.replace("fill=\"url(#bike-grid)\"", "fill=\"none\""));
            }
        }
        Ok(preview)
    }

    pub fn wheel_visible(&self, side: &str) -> bool {
        self.wheel_visibility[usize::from(side == "rear")]
    }

    /// Hide/show a wheel in all views without creating an edit or a dirty marker.
    pub fn set_wheel_visible(&mut self, side: &str, visible: bool) -> Result<(), String> {
        let index = usize::from(side == "rear");
        let previous = self.wheel_visibility[index];
        self.wheel_visibility[index] = visible;
        match self.draw(self.document(), self.view) {
            Ok(preview) => {
                self.preview = preview;
                self.revision += 1;
                Ok(())
            }
            Err(error) => {
                self.wheel_visibility[index] = previous;
                Err(error)
            }
        }
    }

    fn adopt(&mut self, document: Value, group: Option<&str>) -> Result<(), String> {
        // Draw first: a document that cannot be drawn never becomes current.
        let preview = self.draw(&document, self.view)?;
        let same_gesture = group.is_some() && self.history[self.cursor].group.as_deref() == group;
        if same_gesture {
            self.history[self.cursor].document = document;
        } else {
            self.history.truncate(self.cursor + 1);
            self.history.push(Step { document, group: group.map(str::to_string) });
            self.cursor += 1;
            if self.saved_cursor.is_some_and(|saved| saved >= self.cursor) {
                self.saved_cursor = None;
            }
            if self.history.len() > HISTORY_LIMIT + 1 {
                self.history.remove(0);
                self.cursor -= 1;
                self.saved_cursor = self.saved_cursor.and_then(|saved| saved.checked_sub(1));
            }
        }
        self.preview = preview;
        self.revision += 1;
        Ok(())
    }

    /// Change the project with a core operation that returns `{"document": …}`.
    ///
    /// The current document is added to `payload` as `"document"`. Changes
    /// with the same `group` in a row (one drag, one field being typed) are
    /// one undo step; call [`Project::end_gesture`] when the gesture ends. On
    /// an error the project is left exactly as it was.
    pub fn edit(&mut self, operation: &str, payload: Value, group: Option<&str>) -> Result<(), String> {
        let mut payload = match payload {
            Value::Object(object) => object,
            Value::Null => Default::default(),
            _ => return Err("The edit payload must be an object.".into()),
        };
        payload.insert("document".into(), self.document().clone());
        let mut result = self.engine.run(operation, Value::Object(payload))?;
        let document = result["document"].take();
        if !document.is_object() {
            return Err(format!("{operation} did not return a document."));
        }
        self.set_document(document, group)
    }

    /// Make `document` the next revision (for edits computed outside the core).
    pub fn set_document(&mut self, document: Value, group: Option<&str>) -> Result<(), String> {
        if &document == self.document() {
            return Ok(());
        }
        self.adopt(document, group)
    }

    /// Change frame quantities through `project.geometry`.
    pub fn apply(&mut self, changes: Value, group: Option<&str>) -> Result<(), String> {
        self.edit("project.geometry", json!({ "changes": changes }), group)
    }

    /// End the current gesture: the next change starts a new undo step.
    pub fn end_gesture(&mut self) {
        self.history[self.cursor].group = None;
    }

    fn show(&mut self, cursor: usize, view: View) -> Result<(), String> {
        let preview = self.draw(&self.history[cursor].document, view)?;
        self.cursor = cursor;
        self.view = view;
        self.preview = preview;
        self.revision += 1;
        Ok(())
    }

    pub fn set_view(&mut self, view: View) -> Result<(), String> {
        self.show(self.cursor, view)
    }

    /// Change the language of drawing labels; the project is unchanged.
    pub fn set_drawing_language(&mut self, language: &str) -> Result<(), String> {
        let previous = std::mem::replace(&mut self.language, language.into());
        self.show(self.cursor, self.view).inspect_err(|_| self.language = previous)
    }

    /// Working-canvas preference; independent of the project and undo history.
    pub fn set_canvas_grid(&mut self, visible: bool) {
        if self.canvas_grid != visible {
            self.canvas_grid = visible;
            let _ = self.show(self.cursor, self.view);
        }
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.history.len()
    }

    pub fn undo(&mut self) -> Result<(), String> {
        if self.can_undo() {
            self.end_gesture();
            self.show(self.cursor - 1, self.view)?;
        }
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), String> {
        if self.can_redo() {
            self.show(self.cursor + 1, self.view)?;
        }
        Ok(())
    }

    /// Replace the whole project (new, open, import, archive, wizard).
    pub fn replace(&mut self, document: Value, path: Option<PathBuf>) -> Result<(), String> {
        let preview = match self.draw(&document, self.view) {
            Ok(preview) => preview,
            // A new project may not have what the current view needs (the cockpit plan).
            Err(_) if self.view != View::Side => {
                let preview = self.draw(&document, View::Side)?;
                self.view = View::Side;
                preview
            }
            Err(error) => return Err(error),
        };
        self.history = vec![Step { document, group: None }];
        self.cursor = 0;
        self.saved_cursor = Some(0);
        self.preview = preview;
        self.path = path;
        self.revision += 1;
        self.generation += 1;
        Ok(())
    }

    pub fn presets(&self) -> Vec<(String, String)> {
        let presets = self.engine.run("project.presets", json!({})).unwrap_or_default();
        presets["presets"]
            .as_array()
            .map(|presets| {
                presets
                    .iter()
                    .filter_map(|preset| {
                        let id = preset["id"].as_str()?;
                        Some((id.to_string(), preset["name"].as_str().unwrap_or(id).to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    // Group 4 — new unsaved documents and linked-core recovery, without changing history.
    pub fn mark_unsaved(&mut self) {
        self.saved_cursor = None;
    }
    pub fn retry_core(&mut self) -> Result<(), String> {
        let engine = Engine::new()?;
        engine.preview(self.document(), self.view.id(), &self.language)?;
        let old = std::mem::replace(&mut self.engine, engine);
        match self.draw(self.document(), self.view) {
            Ok(preview) => {
                self.preview = preview;
                self.revision += 1;
                Ok(())
            }
            Err(error) => {
                self.engine = old;
                Err(error)
            }
        }
    }
    // End group 4.

    pub fn new_project(&mut self, preset: &str) -> Result<(), String> {
        let document = self.engine.run("project.new", json!({ "preset": preset }))?["document"].take();
        self.replace(document, None)
    }

    /// Open a project file saved by any BikeCraft edition.
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        let text = std::fs::read_to_string(path).map_err(|error| format!("Impossibile leggere il file: {error}"))?;
        let document: Value =
            serde_json::from_str(&text).map_err(|error| format!("Il file non è un progetto JSON valido: {error}"))?;
        self.replace(document, Some(path.to_path_buf()))
    }

    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        let mut text = serde_json::to_string_pretty(self.document()).map_err(|error| error.to_string())?;
        text.push('\n');
        std::fs::write(path, text).map_err(|error| format!("Impossibile salvare il file: {error}"))?;
        self.path = Some(path.to_path_buf());
        self.saved_cursor = Some(self.cursor);
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn road() -> Project {
    Project::new(Engine::new().unwrap(), "road", "it").unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_project_is_solved_and_drawn_by_the_core() {
        let project = road();
        assert_eq!(project.value("reach"), Some(385.0));
        assert_eq!(project.datum("head_top"), Some((385.0, 555.0)));
        assert!(project.preview()["svg"].as_str().unwrap().starts_with("<svg"));
        assert!(project.preview()["metrics"]["wheelbase"].as_f64().unwrap() > 900.0);
        assert!(!project.is_modified() && !project.can_undo());
        assert!(project.presets().iter().any(|(id, _)| id == "gravel"));
    }

    #[test]
    fn an_edit_goes_through_the_core_and_can_be_undone() {
        let mut project = road();
        let wheelbase = project.preview()["metrics"]["wheelbase"].as_f64().unwrap();
        project.apply(json!({ "reach": 395.0 }), Some("reach")).unwrap();
        project.end_gesture();
        assert_eq!(project.document()["geometry"]["reach"], json!(395.0));
        assert!(project.preview()["metrics"]["wheelbase"].as_f64().unwrap() > wheelbase + 9.0);
        assert!(project.is_modified() && project.can_undo());
        project.undo().unwrap();
        assert_eq!(project.value("reach"), Some(385.0));
        assert!(!project.is_modified());
        project.redo().unwrap();
        assert_eq!(project.value("reach"), Some(395.0));
    }

    #[test]
    fn any_document_operation_shares_the_same_history() {
        let mut project = road();
        project.edit("assembly.front_end", json!({}), None).unwrap();
        assert!(project.document()["front_end"].is_object(), "the core added a front end");
        assert!(project.can_undo());
        project.undo().unwrap();
        assert!(project.document().get("front_end").is_none());
        assert!(project.edit("no.such.operation", json!({}), None).is_err());
        assert!(project.edit("project.geometry", json!([1]), None).is_err());
        assert_eq!(project.query("project.presets", json!({})).unwrap()["presets"][0]["id"], "blank");
    }

    #[test]
    fn a_rejected_edit_leaves_the_project_unchanged() {
        let mut project = road();
        let before = (project.document().clone(), project.revision());
        assert!(!project.apply(json!({ "reach": -5.0 }), Some("reach")).unwrap_err().is_empty());
        assert_eq!((project.document().clone(), project.revision()), before);
        assert!(!project.is_modified() && !project.can_undo());
    }

    #[test]
    fn a_gesture_is_one_undo_step_and_history_is_bounded() {
        let mut project = road();
        project.apply(json!({ "reach": 390.0, "stack": 560.0 }), Some("head_top")).unwrap();
        project.apply(json!({ "reach": 400.0, "stack": 570.0 }), Some("head_top")).unwrap();
        project.end_gesture();
        project.undo().unwrap();
        assert_eq!(project.datum("head_top"), Some((385.0, 555.0)));
        for step in 0..HISTORY_LIMIT + 10 {
            project.apply(json!({ "stack": 556.0 + step as f64 }), None).unwrap();
        }
        let mut undone = 0;
        while project.can_undo() {
            project.undo().unwrap();
            undone += 1;
        }
        assert_eq!(undone, HISTORY_LIMIT);
        assert!(project.is_modified(), "the saved revision fell out of the history");
    }

    #[test]
    fn a_project_round_trips_through_the_shared_file_format() {
        let folder = std::env::temp_dir().join(format!("bikecraft-project-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("progetto.json");
        let mut project = road();
        project.apply(json!({ "stack": 570.0 }), None).unwrap();
        project.save(&path).unwrap();
        assert!(!project.is_modified());
        let mut reopened = Project::new(Engine::new().unwrap(), "gravel", "en").unwrap();
        let generation = reopened.generation();
        reopened.open(&path).unwrap();
        assert_eq!(reopened.document(), project.document());
        assert_eq!(reopened.value("stack"), Some(570.0));
        assert_eq!(reopened.generation(), generation + 1);
        std::fs::write(&path, "{\"not\": \"a project\"}").unwrap();
        assert!(reopened.open(&path).is_err());
        assert_eq!(reopened.value("stack"), Some(570.0), "a file that cannot be drawn is not opened");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn wheel_and_grid_visibility_compose_across_redraws_without_editing() {
        let mut project = road();
        project.edit("assembly.front_end", json!({}), None).unwrap();
        let document = project.document().clone();
        let cursor = project.cursor;
        project.set_wheel_visible("front", false).unwrap();
        project.set_canvas_grid(false);
        for view in [View::Top, View::Side] {
            project.set_view(view).unwrap();
            project.set_drawing_language("en").unwrap();
            let svg = project.preview()["svg"].as_str().unwrap();
            // Rear-triangle plan omits the front wheel entirely.
            assert_eq!(
                svg.contains("data-wheel=\"wheel.front\" visibility=\"hidden\""),
                svg.contains("data-wheel=\"wheel.front\"")
            );
            assert!(!svg.contains("fill=\"url(#bike-grid)\""));
        }
        project.set_canvas_grid(true);
        assert!(project.preview()["svg"].as_str().unwrap().contains("fill=\"url(#bike-grid)\""));
        assert!(!project.wheel_visible("front"));
        project.set_wheel_visible("front", true).unwrap();
        assert!(!project.preview()["svg"].as_str().unwrap().contains("visibility=\"hidden\""));
        assert_eq!(project.document(), &document);
        assert_eq!(project.cursor, cursor);
    }

    #[test]
    fn views_and_drawing_language_redraw_the_same_project() {
        let mut project = road();
        let side = project.preview()["svg"].as_str().unwrap().to_string();
        project.set_view(View::Top).unwrap();
        assert_ne!(project.preview()["svg"].as_str().unwrap(), side);
        project.set_view(View::Side).unwrap();
        project.set_drawing_language("en").unwrap();
        assert!(project.preview()["svg"].as_str().unwrap().contains("Frame side view"));
        assert!(project.set_drawing_language("xx").is_err());
        assert!(project.preview()["svg"].as_str().unwrap().contains("Frame side view"));
        assert_eq!(project.value("reach"), Some(385.0));
        assert!(project.set_view(View::Cockpit).is_err(), "no front end, no cockpit plan");
        assert_eq!(project.view(), View::Side);
    }
}
