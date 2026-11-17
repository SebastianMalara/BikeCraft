//! Studio host declarations: only an explicit false removes a capability.
use eframe::egui;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub cad: bool,
    pub study_documents: bool,
}
impl Default for Capabilities {
    fn default() -> Self {
        Self { cad: true, study_documents: true }
    }
}
impl Capabilities {
    pub fn declared(value: &Value) -> Self {
        Self { cad: value["cad"] != false, study_documents: value["study_documents"] != false }
    }
    pub fn store(self, context: &egui::Context) {
        context.data_mut(|data| data.insert_temp(egui::Id::new("bikecraft.host-capabilities"), self));
    }
}
/// Study areas share the declaration without adding fields to the shell or project.
pub fn current(context: &egui::Context) -> Capabilities {
    context.data(|data| data.get_temp(egui::Id::new("bikecraft.host-capabilities"))).unwrap_or_default()
}
pub fn ordinary_cad(document: &Value) -> bool {
    !document["special_frame"].is_object()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn missing_declarations_mean_complete_local_service_only_false_removes_controls() {
        for value in [Value::Null, json!({}), json!({"cad":null,"study_documents":0}), json!({"cad":"false"})] {
            assert_eq!(Capabilities::declared(&value), Capabilities::default());
        }
        let context = egui::Context::default();
        let declared = Capabilities::declared(&json!({"cad":false,"study_documents":true}));
        declared.store(&context);
        assert_eq!(current(&context), declared);
        assert!(!declared.cad && declared.study_documents);
        assert!(!ordinary_cad(&json!({"special_frame":{"family":"tandem"}})));
        assert!(ordinary_cad(&json!({"geometry":{"longtail":{}}})));
    }
}
