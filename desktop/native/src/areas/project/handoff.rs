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
