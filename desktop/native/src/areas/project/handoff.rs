//! Area 5 handoffs for the documents owner. No project edits or hidden dialogs.
//!
//! The documents area advertises a comparison handler with `comparison_ready`.
//! An archive action stores a reference and sends `Request::Open("comparison")`;
//! the handler consumes `take_comparison` and uses Studio's revision caption.
use eframe::egui;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArchiveReference {
    pub document: Value,
    pub revision: String,
}

pub fn comparison_ready(context: &egui::Context, ready: bool) {
    context.data_mut(|data| data.insert_temp(egui::Id::new("bikecraft.archive.comparison.ready"), ready));
}
pub fn can_compare(context: &egui::Context) -> bool {
    context.data(|data| data.get_temp(egui::Id::new("bikecraft.archive.comparison.ready"))).unwrap_or(false)
}
pub fn offer_comparison(context: &egui::Context, reference: ArchiveReference) {
    context.data_mut(|data| data.insert_temp(egui::Id::new("bikecraft.archive.comparison"), reference));
}
pub fn take_comparison(context: &egui::Context) -> Option<ArchiveReference> {
    context.data_mut(|data| data.remove_temp(egui::Id::new("bikecraft.archive.comparison")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comparison_is_explicitly_advertised_and_delivered_once_with_full_revision() {
        let context = egui::Context::default();
        assert!(!can_compare(&context));
        comparison_ready(&context, true);
        assert!(can_compare(&context));
        let reference = ArchiveReference {
            document: serde_json::json!({"geometry":{"reach":385}}),
            revision: "0123456789abcdef".into(),
        };
        offer_comparison(&context, reference.clone());
        assert_eq!(take_comparison(&context), Some(reference));
        assert!(take_comparison(&context).is_none());
    }
}

/// A fresh ordinary-frame build requested by the miter owner.
#[derive(Clone, Debug, Default)]
pub struct BuildRequest {
    pub document: Value,
    pub generation: u64,
    pub miter_joints: Vec<String>,
}
pub fn offer_build(context: &egui::Context, request: BuildRequest) {
    context.data_mut(|data| data.insert_temp(egui::Id::new("bikecraft.project.miter-build"), request));
}
pub fn take_build(context: &egui::Context) -> Option<BuildRequest> {
    context.data_mut(|data| data.remove_temp(egui::Id::new("bikecraft.project.miter-build")))
}
/// Exact calculated study inputs and result, shared with drawing/GIF consumers.
#[derive(Clone, Debug, Default)]
pub struct StudyDraft {
    pub kind: String,
    pub document: Value,
    pub configuration: Value,
    pub result: Value,
    pub handlebar_deg: f64,
    pub bucket_wall_mm: Option<f64>,
    pub source: Value,
    pub generation: u64,
}
impl StudyDraft {
    pub fn is_current(&self, document: &Value, generation: u64) -> bool {
        self.source == *document && self.generation == generation
    }
}
pub fn publish_study(context: &egui::Context, draft: StudyDraft) {
    context.data_mut(|data| data.insert_temp(egui::Id::new(("bikecraft.project.study", draft.kind.clone())), draft));
}
pub fn study(context: &egui::Context, kind: &str) -> Option<StudyDraft> {
    context.data(|data| data.get_temp(egui::Id::new(("bikecraft.project.study", kind))))
}
pub fn clear_study(context: &egui::Context, kind: &str) {
    context.data_mut(|data| data.remove::<StudyDraft>(egui::Id::new(("bikecraft.project.study", kind))));
}

#[cfg(test)]
mod study_tests {
    use super::*;
    #[test]
    fn study_drafts_preserve_exact_inputs_and_expire_independently() {
        let context = egui::Context::default();
        let source = serde_json::json!({"geometry":{"name":"Road"}});
        let draft = StudyDraft {
            kind: "bakfiets".into(),
            source: source.clone(),
            generation: 7,
            handlebar_deg: 22.,
            bucket_wall_mm: Some(4.),
            ..Default::default()
        };
        publish_study(&context, draft);
        let clone = study(&context, "bakfiets").unwrap();
        assert!(clone.is_current(&source, 7));
        assert!(!clone.is_current(&source, 8));
        assert_eq!(clone.handlebar_deg, 22.);
        clear_study(&context, "tandem");
        assert!(study(&context, "bakfiets").is_some());
        clear_study(&context, "bakfiets");
        assert!(study(&context, "bakfiets").is_none());
    }
}
pub fn offer_share(context: &egui::Context, reference: ArchiveReference) {
    context.data_mut(|data| data.insert_temp(egui::Id::new("bikecraft.project.archive-share"), reference));
}
pub fn take_share(context: &egui::Context) -> Option<ArchiveReference> {
    context.data_mut(|data| data.remove_temp(egui::Id::new("bikecraft.project.archive-share")))
}

/// Documents advertises current sheet/visibility snapshots; template actions are delivered once.
#[derive(Clone, Debug, Default)]
pub struct ViewTemplate {
    pub kind: String,
    pub data: Value,
}
pub fn view_settings(context: &egui::Context, kind: &str) -> Option<Value> {
    context
        .data(|d| d.get_temp::<Value>(egui::Id::new(("bikecraft.project.view-settings", kind))))
        .filter(|v| !v.is_null())
}
pub fn publish_view_settings(context: &egui::Context, kind: &str, data: Value) {
    context.data_mut(|d| d.insert_temp(egui::Id::new(("bikecraft.project.view-settings", kind)), data));
}
pub fn offer_view_template(context: &egui::Context, value: ViewTemplate) {
    context.data_mut(|d| d.insert_temp(egui::Id::new("bikecraft.project.view-template"), value));
}
pub fn take_view_template(context: &egui::Context) -> Option<ViewTemplate> {
    context.data_mut(|d| d.remove_temp(egui::Id::new("bikecraft.project.view-template")))
}

/// Area 3 may advertise validated personal battery and power-housing library presets.
pub fn publish_component_presets(context: &egui::Context, presets: Vec<Value>) {
    context.data_mut(|d| d.insert_temp(egui::Id::new("bikecraft.project.component-presets"), presets));
}
pub fn component_presets(context: &egui::Context) -> Vec<Value> {
    context.data(|d| d.get_temp(egui::Id::new("bikecraft.project.component-presets"))).unwrap_or_default()
}
