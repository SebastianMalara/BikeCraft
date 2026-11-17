//! Read-only resolved-family drawings. The graph, not preset tube guesses, is authoritative.
use super::ui::{self, SvgPreview};
use crate::area::Cx;
use eframe::egui;
use serde_json::{json, Value};
use std::fmt::Write;
type Point = [f64; 3];
fn point(v: &Value) -> Option<Point> {
    Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?])
}
fn path(v: &Value) -> Vec<Point> {
    v.as_array().or_else(|| v["samples"].as_array()).into_iter().flatten().filter_map(point).collect()
}

/// Cargo plan keeps actual three-dimensional member paths, seat bends and extra members.
fn cargo_plan(resolved: &Value) -> Result<String, String> {
    let base = &resolved["base_geometry"];
    let study = &resolved["geometry"];
    let neutral = &study["neutral"];
    let mut rows: Vec<(String, Vec<Point>, bool)> = Vec::new();
    for (id, tube) in base["tubes"].as_object().into_iter().flatten() {
        if let (Some(a), Some(b)) = (point(&tube["start"]), point(&tube["end"])) {
            rows.push((id.clone(), vec![a, b], false));
        }
    }
    let seat = path(&base["seat_path"]);
    if !seat.is_empty() {
        rows.push(("seat_tube".into(), seat, false));
    }
    if let Some(stays) = base["rear_triangle"]["stays"].as_object() {
        for (id, stay) in stays {
            rows.push((id.clone(), path(stay), false));
        }
    } else {
        for (side, suffix) in [("Left", "left"), ("Drive", "drive")] {
            rows.push((format!("chain_{suffix}"), path(&base["chainstay_paths"][side]), false));
            let tube = &base["study_proxies"]["seatstays"][side];
            if let (Some(a), Some(b)) = (point(&tube["start"]), point(&tube["end"])) {
                rows.push((format!("seat_{suffix}"), vec![a, b], false));
            }
        }
    }
    for tube in base["extra_tubes"].as_array().into_iter().flatten() {
        if let (Some(a), Some(b)) = (point(&tube["start"]), point(&tube["end"])) {
            rows.push((format!("extra_tube_{}", tube["id"].as_str().unwrap_or_default()), vec![a, b], false));
        }
    }
    let graph = &study["frame_connectivity"];
    for (id, ends) in graph["members"].as_object().into_iter().flatten() {
        rows.push((
            id.clone(),
            ends.as_array()
                .into_iter()
                .flatten()
                .filter_map(|key| point(&graph["anchors_mm"][key.as_str().unwrap_or_default()]))
                .collect(),
            false,
        ));
    }
    if let (Some(a), Some(b)) = (point(&neutral["fork_crown_mm"]), point(&neutral["front_axle_mm"])) {
        rows.push(("fork".into(), vec![a, b], false));
    }
    if let (Some(a), Some(b)) = (point(&neutral["bucket_min_mm"]), point(&neutral["bucket_max_mm"])) {
        rows.insert(0, ("bucket".into(), vec![a, [b[0], a[1], a[2]], b, [a[0], b[1], a[2]]], true));
    }
    for (id, center, radius) in [
        ("rear-wheel", &neutral["rear_axle_mm"], &neutral["rear_tire_radius_mm"]),
        ("front-wheel", &neutral["front_axle_mm"], &study["configuration"]["front_tire_radius_mm"]),
    ] {
        if let (Some(center), Some(radius)) = (point(center), radius.as_f64()) {
            rows.push((
                id.into(),
                (0..=64)
                    .map(|i| {
                        let angle = i as f64 * std::f64::consts::TAU / 64.;
                        [center[0] + radius * angle.cos(), center[1], center[2] + radius * angle.sin()]
                    })
                    .collect(),
                true,
            ));
        }
    }
    let coords = rows.iter().flat_map(|(_, points, _)| points.iter()).collect::<Vec<_>>();
    if coords.is_empty() {
        return Err("Missing resolved cargo members".into());
    }
    let minx = coords.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 35.;
    let maxx = coords.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) + 35.;
    let miny = coords.iter().map(|p| -p[1]).fold(f64::INFINITY, f64::min) - 35.;
    let maxy = coords.iter().map(|p| -p[1]).fold(f64::NEG_INFINITY, f64::max) + 35.;
    let mut svg =
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{minx} {miny} {} {}\">", maxx - minx, maxy - miny);
    for (id, points, closed) in rows {
        let points = points.iter().map(|p| format!("{},{}", p[0], -p[1])).collect::<Vec<_>>().join(" ");
        let bucket = id == "bucket";
        write!(svg,"<{} data-member=\"{}\" points=\"{points}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",if closed{"polygon"}else{"polyline"},ui::escape(&id),if bucket{"#e1e8e2"}else{"none"},if bucket{"#96a99a"}else{"#345644"},if bucket||id.ends_with("wheel"){2}else{12}).unwrap();
    }
    svg.push_str("</svg>");
    Ok(svg)
}

#[derive(Default)]
pub struct FamilyDrawing {
    pub open: bool,
    plan: bool,
    resolved: Value,
    document: Value,
    source_generation: u64,
    preview: SvgPreview,
    error: String,
}
impl FamilyDrawing {
    pub fn proof(&mut self, cx: &Cx, plan: bool) {
        self.show(cx);
        self.plan = plan && self.resolved["family"] == "long_john";
    }
    pub fn show(&mut self, cx: &Cx) {
        self.open = true;
        self.plan = false;
        self.document = cx.project.document().clone();
        self.source_generation = cx.project.generation();
        match cx.project.query("project.special_frame.resolve", json!({"document":self.document})) {
            Ok(resolved) => {
                self.resolved = resolved;
                self.error.clear();
            }
            Err(error) => self.error = error,
        }
    }
    pub fn window(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if super::availability::ordinary(cx.project.document()) {
            self.open = false;
            return;
        }
        if cx.project.generation() != self.source_generation || cx.project.document() != &self.document {
            self.show(cx);
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("documents-family-drawing")).show(cx.egui, |ui| {
            ui.set_width(800.);
            ui.heading(cx.project.name());
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.plan, false, cx.t("common.side"));
                if self.resolved["family"] == "long_john" {
                    ui.selectable_value(&mut self.plan, true, cx.t("special.bakfiets.top"));
                }
            });
            let svg = if self.plan {
                cargo_plan(&self.resolved)
            } else {
                cx.project
                    .engine()
                    .preview(&self.document, "side", cx.project.drawing_language())
                    .map(|result| result["svg"].as_str().unwrap_or_default().into())
            };
            let mut scroll = egui::ScrollArea::vertical().max_height(570.);
            if super::proof::panel().as_deref() == Some("family-labels") {
                scroll = scroll.vertical_scroll_offset(500.);
            }
            scroll.show(ui, |ui| {
                match svg {
                    Ok(svg) => {
                        self.preview.show(ui, &svg, 340.);
                    }
                    Err(e) => {
                        ui.label(e);
                    }
                }
                ui.label(&self.error);
                egui::CollapsingHeader::new(cx.t("special.connectivity.title"))
                    .default_open(super::proof::panel().as_deref() == Some("family-labels"))
                    .show(ui, |ui| {
                        let prefix = if self.resolved["family"] == "tandem" {
                            "tandem.connectivity"
                        } else {
                            "bakfiets.connectivity"
                        };
                        for (member, anchors) in
                            self.resolved["geometry"]["frame_connectivity"]["members"].as_object().into_iter().flatten()
                        {
                            let label = cx.t(&format!("{prefix}.{member}"));
                            let names = anchors
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(Value::as_str)
                                .map(|id| cx.t(&format!("{prefix}.{id}")))
                                .collect::<Vec<_>>();
                            let ends = if names.len() == 1 {
                                names[0].clone()
                            } else {
                                cx.tr.f(
                                    "special.connectivity.endpoints",
                                    &[
                                        ("start", names.first().map_or("", String::as_str)),
                                        ("end", names.get(1).map_or("", String::as_str)),
                                    ],
                                )
                            };
                            ui.label(format!("{label} · {ends}"));
                        }
                        let graph = &self.resolved["geometry"]["frame_connectivity"]["front_frame"];
                        if graph.is_object() {
                            ui.label(cx.t("tandem.front.title"));
                            ui.label(cx.t("tandem.front.help"));
                            for member in graph["members"].as_array().into_iter().flatten() {
                                ui.label(member_label(member["id"].as_str().unwrap_or_default(), cx));
                            }
                            for link in graph["connections"].as_array().into_iter().flatten() {
                                ui.label(cx.tr.f(
                                    "tandem.front.link",
                                    &[
                                        ("a", &member_label(link["a"].as_str().unwrap_or_default(), cx)),
                                        ("b", &member_label(link["b"].as_str().unwrap_or_default(), cx)),
                                    ],
                                ));
                            }
                            for anchor in graph["anchors"].as_array().into_iter().flatten() {
                                ui.label(cx.tr.f(
                                    "tandem.front.anchor",
                                    &[
                                        ("member", &member_label(anchor["member"].as_str().unwrap_or_default(), cx)),
                                        ("host", &member_label(anchor["host"].as_str().unwrap_or_default(), cx)),
                                        (
                                            "percent",
                                            &anchor["fraction"].as_f64().map_or_else(
                                                || "—".into(),
                                                |v| super::metrics::decimal(v * 100., 1, cx.tr),
                                            ),
                                        ),
                                    ],
                                ));
                            }
                        }
                    });
            });
            close = ui.button(cx.t("common.close")).clicked();
        });
        if close || ui::close(&modal, cx) {
            self.open = false;
        }
    }
}
fn member_label(id: &str, cx: &Cx) -> String {
    let key = match id {
        "top_tube" => "tube.role.top_tube",
        "down_tube" => "tube.role.down_tube",
        "seat_tube" => "shop.memberLabels.seat_tube",
        "head_tube" => "shop.memberLabels.head_tube",
        "bb_shell" => "shop.memberLabels.bb_shell",
        "chain_left" | "rear_chain_left" => "shop.memberLabels.chainstay_left",
        "chain_drive" | "rear_chain_drive" => "shop.memberLabels.chainstay_drive",
        "seat_left" | "rear_seat_left" => "shop.memberLabels.seatstay_left",
        "seat_drive" | "rear_seat_drive" => "shop.memberLabels.seatstay_drive",
        "rear_chain_bridge" => "rear.part.chain_bridge",
        "rear_seat_bridge" => "rear.part.seat_bridge",
        "rear_dropout_left" => "rear.part.dropout_left",
        "rear_dropout_drive" => "rear.part.dropout_drive",
        "rear_dropout_reference_left" => "shop.pointLabels.dropout_left_reference",
        "rear_dropout_reference_drive" => "shop.pointLabels.dropout_drive_reference",
        "bb" => "shop.pointLabels.bb_center",
        "seat_top" => "shop.pointLabels.seat_top",
        "rear_axle" => "annotation.datum.rear_axle",
        _ => return id.strip_prefix("extra_tube_").unwrap_or(id).into(),
    };
    cx.t(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn study_member_and_attachment_labels_exist_for_every_applied_variant() {
        let project = crate::project::road();
        for family in ["tandem", "long_john"] {
            for variant in ["diamond", "step-through", "mixte", "branched"] {
                let applied = project
                    .query(
                        "project.special_frame.apply",
                        json!({"document":project.document(),"family":family,"variant":variant}),
                    )
                    .unwrap();
                let resolved =
                    project.query("project.special_frame.resolve", json!({"document":applied["document"]})).unwrap();
                let prefix = if family == "tandem" { "tandem.connectivity" } else { "bakfiets.connectivity" };
                for (member, anchors) in resolved["geometry"]["frame_connectivity"]["members"].as_object().unwrap() {
                    for id in std::iter::once(member.as_str())
                        .chain(anchors.as_array().into_iter().flatten().filter_map(Value::as_str))
                    {
                        let key = format!("{prefix}.{id}");
                        assert!(crate::i18n::I18n::has(&key), "{key}");
                    }
                }
            }
        }
    }
    #[test]
    fn all_cargo_topologies_have_finite_plan_bounds_bucket_and_resolved_cargo_members() {
        let project = crate::project::road();
        for variant in ["diamond", "step-through", "mixte", "branched"] {
            let applied = project
                .query(
                    "project.special_frame.apply",
                    json!({"document":project.document(),"family":"long_john","variant":variant}),
                )
                .unwrap();
            let resolved =
                project.query("project.special_frame.resolve", json!({"document":applied["document"]})).unwrap();
            let svg = cargo_plan(&resolved).unwrap();
            let box_ = crate::drawing::ViewBox::parse(&svg).unwrap();
            assert!(box_.width.is_finite() && box_.height > 0.);
            assert!(svg.contains("data-member=\"bucket\""));
            for id in resolved["geometry"]["frame_connectivity"]["members"].as_object().unwrap().keys() {
                assert!(svg.contains(&format!("data-member=\"{id}\"")));
            }
            assert!(crate::drawing::Renderer::new().render(&svg, 800).is_ok());
        }
    }
}
