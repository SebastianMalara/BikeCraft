//! Shared, area-local helpers. All transactions still go through Project::edit.
use eframe::egui;
use serde_json::Value;

use super::model::{self, Snapshot};
use crate::{area::Cx, i18n::I18n};

pub fn frame(document: &Value) -> &Value {
    document.get("frame").unwrap_or(document)
}

pub fn can_edit(cx: &Cx, field: &str) -> bool {
    let snapshot = Snapshot::new(cx.project.preview(), cx.project.document());
    !snapshot.applied_special() && !snapshot.constraints.frame_field_locked(field)
}

pub fn number(ui: &mut egui::Ui, tr: &I18n, key: &str, value: &mut f64) {
    ui.horizontal(|ui| {
        let label = ui.label(tr.t(key));
        ui.add(egui::DragValue::new(value).speed(0.1).max_decimals(10)).labelled_by(label.id);
    });
}

pub fn percent(ui: &mut egui::Ui, tr: &I18n, key: &str, fraction: &mut f64) {
    let mut value = *fraction * 100.0;
    ui.horizontal(|ui| {
        let label = ui.label(tr.t(key));
        if ui.add(egui::DragValue::new(&mut value).speed(0.1).max_decimals(10)).labelled_by(label.id).changed() {
            *fraction = value / 100.0;
        }
    });
}

pub fn bounded(value: f64, min: f64, max: f64) -> bool {
    value.is_finite() && value >= min && value <= max
}

pub fn num(value: &Value, key: &str, default: f64) -> f64 {
    value[key].as_f64().unwrap_or(default)
}

pub fn edit(cx: &mut Cx, changes: Value, done: &str) -> Result<(), String> {
    cx.project.edit("project.geometry", serde_json::json!({"changes": changes}), None).map_err(|message| {
        model::error_message(&message, &Snapshot::new(cx.project.preview(), cx.project.document()), cx.tr)
    })?;
    cx.notify(cx.t(done));
    Ok(())
}

pub fn message(ui: &mut egui::Ui, error: &str) {
    if !error.is_empty() {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
}

/// Studio dialogs close on Escape or Cancel, never on a backdrop click.
pub fn cancelled<T>(response: &egui::ModalResponse<T>) -> bool {
    response.response.should_close()
        || (response.is_top_modal
            && !response.any_popup_open
            && response.response.ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)))
}

pub fn member_label(id: &str, tr: &I18n) -> String {
    let key = match id {
        "bb_shell" => "shop.memberLabels.bb_shell",
        "seat_tube" => "shop.memberLabels.seat_tube",
        "head_tube" => "shop.memberLabels.head_tube",
        "top_tube" => "tube.role.top_tube",
        "down_tube" => "tube.role.down_tube",
        "chain_left" | "rear_chain_left" => "shop.memberLabels.chainstay_left",
        "chain_drive" | "rear_chain_drive" => "shop.memberLabels.chainstay_drive",
        "seat_left" | "rear_seat_left" => "shop.memberLabels.seatstay_left",
        "seat_drive" | "rear_seat_drive" => "shop.memberLabels.seatstay_drive",
        "rear_chain_bridge" => "rear.part.chain_bridge",
        "rear_seat_bridge" => "rear.part.seat_bridge",
        "rear_dropout_left" => "rear.part.dropout_left",
        "rear_dropout_drive" => "rear.part.dropout_drive",
        "bb" => "shop.pointLabels.bb_center",
        "seat_top" => "shop.pointLabels.seat_top",
        "rear_axle" => "annotation.datum.rear_axle",
        "rear_dropout_reference_left" => "shop.pointLabels.dropout_left_reference",
        "rear_dropout_reference_drive" => "shop.pointLabels.dropout_drive_reference",
        _ => return id.strip_prefix("extra_tube_").unwrap_or(id).to_string(),
    };
    tr.t(key)
}
