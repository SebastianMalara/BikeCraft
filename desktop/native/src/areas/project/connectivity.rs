//! Translated study member endpoints and the resolved tandem front-frame graph.
use crate::area::Cx;
use eframe::egui;
use serde_json::Value;
pub fn member(cx: &Cx, id: &str) -> String {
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
        _ => return id.strip_prefix("extra_tube_").unwrap_or(id).into(),
    };
    cx.t(key)
}
pub fn show(ui: &mut egui::Ui, cx: &Cx, kind: &str, graph: &Value, stale: bool) {
    egui::CollapsingHeader::new(cx.t("special.connectivity.title")).show(ui, |ui| {
        ui.weak(cx.t(&format!("{kind}.connectivity.help")));
        if stale {
            ui.label(cx.t("special.stale"));
            return;
        }
        if !graph.is_object() {
            ui.label(cx.t(&format!("{kind}.connectivity.unavailable")));
            return;
        }
        let label = |id: &str| {
            let key = format!("{kind}.connectivity.{id}");
            if crate::i18n::I18n::has(&key) {
                cx.t(&key)
            } else {
                member(cx, id)
            }
        };
        if let Some(members) = graph["members"].as_object() {
            for (id, ends) in members {
                let ends = ends.as_array().cloned().unwrap_or_default();
                let description = if ends.len() == 1 {
                    label(ends[0].as_str().unwrap_or_default())
                } else {
                    cx.tr.f(
                        "special.connectivity.endpoints",
                        &[
                            ("start", &label(ends.first().and_then(Value::as_str).unwrap_or_default())),
                            ("end", &label(ends.get(1).and_then(Value::as_str).unwrap_or_default())),
                        ],
                    )
                };
                ui.label(format!("{}: {description}", label(id)));
            }
        }
        let frame = &graph["front_frame"];
        if frame.is_object() {
            egui::CollapsingHeader::new(cx.t("tandem.front.title")).show(ui, |ui| {
                ui.weak(cx.t("tandem.front.help"));
                ui.strong(cx.t("tandem.front.members"));
                for row in frame["members"].as_array().into_iter().flatten() {
                    ui.label(member(cx, row["id"].as_str().unwrap_or_default()));
                }
                ui.strong(cx.t("tandem.front.connections"));
                for link in frame["connections"].as_array().into_iter().flatten() {
                    ui.label(cx.tr.f(
                        "tandem.front.link",
                        &[
                            ("a", &member(cx, link["a"].as_str().unwrap_or_default())),
                            ("b", &member(cx, link["b"].as_str().unwrap_or_default())),
                        ],
                    ));
                }
                ui.strong(cx.t("tandem.front.anchors"));
                for anchor in frame["anchors"].as_array().into_iter().flatten() {
                    let fraction = anchor["fraction"]
                        .as_f64()
                        .map_or("—".into(), |v| super::text::number(v * 100., 1, cx.tr.language()));
                    ui.label(cx.tr.f(
                        "tandem.front.anchor",
                        &[
                            ("member", &member(cx, anchor["member"].as_str().unwrap_or_default())),
                            ("host", &member(cx, anchor["host"].as_str().unwrap_or_default())),
                            ("percent", &fraction),
                        ],
                    ));
                }
            });
        }
    });
}
