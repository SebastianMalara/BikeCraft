//! Independent rear-cargo geometry study, never an active-project edit or CAD build.
use crate::area::{Area, Cx, Panel, Request};
use crate::drawing::Renderer;
use eframe::egui;
use serde_json::{json, Value};
#[derive(Default)]
pub struct Longtail {
    open: bool,
    frame: Value,
    configuration: Value,
    geometry: Value,
    result: Value,
    dirty: bool,
    focus: Option<String>,
    source: String,
    error: String,
    status: String,
    renderer: Option<Renderer>,
    texture: Option<egui::TextureHandle>,
}
fn preset() -> Value {
    json!({"document":serde_json::from_str::<Value>(include_str!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../examples/longtail-559-406-frame.json"))).expect("longtail frame fixture"),"configuration":serde_json::from_str::<Value>(include_str!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../examples/longtail-559-406-study.json"))).expect("longtail configuration fixture")})
}
fn read(study: Value) -> Result<Value, &'static str> {
    if study["longtail_study_version"].as_f64() != Some(1.)
        || !study["document"].is_object()
        || study["document"].get("assembly_version").is_some()
        || !study["configuration"].is_object()
        || study.as_object().is_none_or(|o| {
            o.keys().any(|k| !matches!(k.as_str(), "longtail_study_version" | "document" | "configuration"))
        })
    {
        return Err("longtail.error.file");
    }
    Ok(study)
}
fn drawing(result: &Value, tr: &crate::i18n::I18n) -> String {
    let b = &result["drawing"]["bounds_mm"];
    let x = b["min_x_mm"].as_f64().unwrap_or_default() - 60.;
    let y = -b["max_z_mm"].as_f64().unwrap_or_default() - 60.;
    let w = b["max_x_mm"].as_f64().unwrap_or_default() - x + 60.;
    let h = b["max_z_mm"].as_f64().unwrap_or_default() - b["min_z_mm"].as_f64().unwrap_or_default().min(0.) + 250.;
    let mut body = String::new();
    for line in result["drawing"]["polylines"].as_array().into_iter().flatten() {
        let role = line["role"].as_str().unwrap_or_default();
        let points = line["points"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| Some(format!("{},{}", p[0].as_f64()?, -p[1].as_f64()?)))
            .collect::<Vec<_>>()
            .join(" ");
        let closed = line["closed"] == true;
        let color = match role {
            "deck" => "#a7783b",
            "load" => "#957c52",
            "tire" | "wheel" => "#536d5f",
            _ => "#385947",
        };
        body.push_str(&format!(
            "<{} points=\"{points}\" fill=\"{}\" stroke=\"{color}\" stroke-width=\"3\"/>",
            if closed { "polygon" } else { "polyline" },
            if closed && role == "deck" { "#eee5d8" } else { "none" }
        ));
    }
    let front = result["wheels"]["front"]["ground"]["x_mm"].as_f64().unwrap_or_default();
    let rear = result["wheels"]["rear"]["ground"]["x_mm"].as_f64().unwrap_or_default();
    let deck = result["deck"]["ground"]["top_at_axle_mm"].as_f64().unwrap_or_default();
    let overhang = result["deck"]["ground"]["rear_overhang_mm"].as_f64().unwrap_or_default();
    let tail = rear - overhang;
    for (a, b, y) in [(rear, front, 60.), (tail, rear, 120.)] {
        body.push_str(&format!("<path d=\"M{a} {y}H{b}\" stroke=\"#778c7b\"/>"));
    }
    body.push_str(&format!("<path d=\"M{} 0V{}\" stroke=\"#778c7b\"/>", rear - 30., -deck));
    for (key, value, x, y) in [
        ("wheelbase", result["ground"]["wheelbase_mm"].as_f64().unwrap_or_default(), (rear + front) / 2., 94.),
        ("deck", deck, rear - 30., -deck - 50.),
        ("overhang", overhang, (tail + rear) / 2., 154.),
    ] {
        let text =
            tr.f(&format!("longtail.dimension.{key}"), &[("value", &super::text::number(value, 1, tr.language()))]);
        body.push_str(&format!("<text x=\"{x}\" y=\"{y}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"28\" fill=\"#365149\">{text}</text>"));
    }
    body = body.replace("stroke-width=\"3\"", &format!("stroke-width=\"{}\"", 3. * w / 700.));
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1200\" height=\"{}\" viewBox=\"{x} {y} {w} {h}\"><path d=\"M{x} 0h{w}\" stroke=\"#9cae9f\"/>{body}</svg>",1200.*h/w)
}
impl Longtail {
    fn start(&mut self, cx: &mut Cx, project: bool) {
        let fixture = preset();
        let document = if project {
            cx.project.document().get("frame").unwrap_or(cx.project.document()).clone()
        } else {
            fixture["document"].clone()
        };
        self.load_fields(document, fixture["configuration"].clone());
        self.source = cx
            .t(if project { "longtail.source.project" } else { "longtail.source.preset" })
            .replace("{name}", self.frame["geometry"]["name"].as_str().unwrap_or_default());
        self.calculate(cx);
    }
    fn load_fields(&mut self, document: Value, configuration: Value) {
        self.geometry = document["geometry"].clone();
        self.frame = document;
        self.configuration = configuration;
        self.dirty = true;
        self.texture = None;
        self.error.clear();
        self.status.clear();
    }
    fn calculate(&mut self, cx: &mut Cx) {
        self.error.clear();
        super::handoff::clear_study(cx.egui, "longtail");
        self.focus = None;
        for fields in [
            super::bike_wizard::GEOMETRY,
            super::bike_wizard::TIRES,
            super::bike_wizard::DECK,
            super::bike_wizard::LOAD,
        ] {
            for (key, min, max) in fields {
                let config = fields == super::bike_wizard::DECK || fields == super::bike_wizard::LOAD;
                let value = if config { &self.configuration[*key] } else { &self.geometry[*key] };
                if fields == super::bike_wizard::LOAD && value.is_null() {
                    continue;
                }
                let min = if *key == "deck_thickness_mm" { 5. } else { *min };
                if !value.as_f64().is_some_and(|v| v.is_finite() && (min..=*max).contains(&v)) {
                    self.error = cx.tr.f("longtail.error.field", &[("label", &cx.t(&format!("longtail.field.{key}")))]);
                    self.focus = Some((*key).into());
                    self.dirty = true;
                    return;
                }
            }
        }
        let mut changes = json!({});
        for fields in [super::bike_wizard::GEOMETRY, super::bike_wizard::TIRES] {
            for (key, _, _) in fields {
                if self.geometry[*key] != self.frame["geometry"][*key] {
                    changes[*key] = self.geometry[*key].clone();
                }
            }
        }
        for key in ["front_bsd", "rear_bsd"] {
            if self.geometry[key] != self.frame["geometry"][key] {
                changes[key] = self.geometry[key].clone();
            }
        }
        if !changes["rear_tire_height"].is_null() {
            changes["rear_tire_width"] = changes["rear_tire_height"].clone();
        }
        let candidate = if changes.as_object().unwrap().is_empty() {
            Ok(self.frame.clone())
        } else {
            cx.project
                .query("project.geometry", json!({"document":self.frame,"changes":changes}))
                .map(|v| v["document"].clone())
        };
        let geometry_failed = candidate.is_err();
        match candidate.and_then(|document| {
            cx.project
                .query("project.longtail", json!({"document":document,"configuration":self.configuration}))
                .map(|result| (document, result))
        }) {
            Ok((document, result)) => {
                self.frame = document;
                self.configuration = result["configuration"].clone();
                self.result = result;
                self.dirty = false;
                self.texture = None;
                super::handoff::publish_study(
                    cx.egui,
                    super::handoff::StudyDraft {
                        kind: "longtail".into(),
                        document: self.frame.clone(),
                        configuration: self.configuration.clone(),
                        result: self.result.clone(),
                        source: cx.project.document().clone(),
                        generation: cx.project.generation(),
                        ..Default::default()
                    },
                );
            }
            Err(error) => {
                self.dirty = true;
                super::handoff::clear_study(cx.egui, "longtail");
                self.error = if error.to_lowercase().contains("long-john") || error.to_lowercase().contains("bakfiets")
                {
                    cx.t("longtail.error.longJohn")
                } else if error.contains("behind the rear axle") {
                    cx.t("longtail.error.deckBehind")
                } else if geometry_failed {
                    cx.t("longtail.error.geometry")
                } else {
                    cx.tr.f("longtail.error.core", &[("message", &error)])
                };
            }
        }
    }
    fn import(&mut self, cx: &mut Cx, value: Value) {
        match read(value) {
            Ok(study) => {
                if cx
                    .project
                    .query(
                        "project.longtail",
                        json!({"document":study["document"],"configuration":study["configuration"]}),
                    )
                    .is_err()
                {
                    self.error = cx.t("longtail.error.file");
                    return;
                }
                self.load_fields(study["document"].clone(), study["configuration"].clone());
                self.calculate(cx);
                if self.error.is_empty() {
                    self.source = cx.tr.f(
                        "longtail.source.file",
                        &[("name", self.frame["geometry"]["name"].as_str().unwrap_or_default())],
                    );
                    self.status = cx.t("longtail.opened");
                } else {
                    self.error = cx.t("longtail.error.file");
                }
            }
            Err(key) => self.error = cx.t(key),
        }
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.label(cx.t("longtail.scope"));
        ui.horizontal(|ui| {
            if ui.button(cx.t("longtail.usePreset")).clicked() {
                self.start(cx, false);
            }
            if ui.button(cx.t("longtail.useProject")).clicked() {
                self.start(cx, true);
            }
        });
        ui.label(&self.source);
        let before = (self.geometry.clone(), self.configuration.clone());
        for (label, fields) in [
            ("longtail.wheels", super::bike_wizard::TIRES),
            ("longtail.deck", super::bike_wizard::DECK),
            ("longtail.geometry", super::bike_wizard::GEOMETRY),
            ("longtail.load", super::bike_wizard::LOAD),
        ] {
            egui::CollapsingHeader::new(cx.t(label))
                .open(if self.focus.as_ref().is_some_and(|key| fields.iter().any(|(field, _, _)| *field == key)) {
                    Some(true)
                } else {
                    None
                })
                .default_open(matches!(label, "longtail.wheels" | "longtail.deck"))
                .show(ui, |ui| {
                    if fields == super::bike_wizard::TIRES {
                        for side in ["front_bsd", "rear_bsd"] {
                            let mut value = self.geometry[side].as_f64().unwrap_or_default().to_string();
                            let mut labels = [406, 451, 507, 559, 584, 622]
                                .map(|v| (v.to_string(), cx.t(&format!("longtail.bsd.{v}"))))
                                .to_vec();
                            if !labels.iter().any(|(v, _)| v == &value) {
                                labels.push((
                                    value.clone(),
                                    cx.tr.f(
                                        "longtail.bsd.other",
                                        &[(
                                            "value",
                                            &super::text::number(
                                                self.geometry[side].as_f64().unwrap_or_default(),
                                                0,
                                                cx.tr.language(),
                                            ),
                                        )],
                                    ),
                                ));
                            }
                            let choices = labels.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>();
                            super::preferences::choice(ui, cx, &format!("longtail.field.{side}"), &mut value, &choices);
                            if let Ok(v) = value.parse::<f64>() {
                                self.geometry[side] = json!(v);
                            }
                        }
                    }
                    egui::Grid::new(label).show(ui, |ui| {
                        for (key, min, max) in fields {
                            let configuration =
                                fields == super::bike_wizard::DECK || fields == super::bike_wizard::LOAD;
                            let value =
                                if configuration { &mut self.configuration[*key] } else { &mut self.geometry[*key] };
                            let optional = fields == super::bike_wizard::LOAD;
                            if optional {
                                let mut on = !value.is_null();
                                if ui.checkbox(&mut on, cx.t(&format!("longtail.field.{key}"))).changed() {
                                    *value = if on { json!(*min) } else { Value::Null };
                                }
                            } else {
                                ui.label(cx.t(&format!("longtail.field.{key}")));
                            }
                            if !optional || !value.is_null() {
                                let mut v = value.as_f64().unwrap_or(*min);
                                let response = ui.add(
                                    egui::DragValue::new(&mut v)
                                        .range((if *key == "deck_thickness_mm" { 5. } else { *min })..=*max)
                                        .speed(0.1)
                                        .max_decimals(8),
                                );
                                if self.focus.as_deref() == Some(key) {
                                    response.request_focus();
                                }
                                if response.changed() {
                                    *value = json!(v);
                                    self.focus = None;
                                }
                            }
                            ui.end_row();
                        }
                    });
                });
        }
        if before != (self.geometry.clone(), self.configuration.clone()) {
            self.dirty = true;
            self.error.clear();
            super::handoff::clear_study(cx.egui, "longtail");
        }
        if ui.button(cx.t("longtail.calculate")).clicked() {
            self.calculate(cx);
        }
        if self.result.is_object() {
            ui.heading(cx.t("longtail.result"));
            ui.weak(cx.t(if self.dirty && !self.error.is_empty() {
                "longtail.lastValid"
            } else if self.dirty {
                "longtail.stale"
            } else {
                "longtail.fresh"
            }));
            if self.texture.is_none() {
                let renderer = self.renderer.get_or_insert_with(Renderer::new);
                if let Ok(image) = renderer.render(&drawing(&self.result, cx.tr), 1200) {
                    self.texture = Some(cx.egui.load_texture(
                        "longtail-study",
                        egui::ColorImage::from_rgba_premultiplied(image.size, &image.pixels),
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
            if let Some(t) = &self.texture {
                let s = t.size_vec2();
                ui.image((t.id(), s * (ui.available_width() / s.x).min(250. / s.y)));
            }
            ui.label(cx.tr.f(
                "longtail.wheelsSummary",
                &[
                    (
                        "front",
                        &super::text::number(
                            self.result["wheels"]["front"]["bsd_mm"].as_f64().unwrap_or_default(),
                            0,
                            cx.tr.language(),
                        ),
                    ),
                    (
                        "rear",
                        &super::text::number(
                            self.result["wheels"]["rear"]["bsd_mm"].as_f64().unwrap_or_default(),
                            0,
                            cx.tr.language(),
                        ),
                    ),
                ],
            ));
            egui::Grid::new("longtail-metrics").show(ui, |ui| {
                for (label, path, digits, unit) in [
                    ("wheelbase", "/ground/wheelbase_mm", 1, "mm"),
                    ("length", "/ground/overall_length_envelope_mm", 1, "mm"),
                    ("deckTop", "/deck/ground/top_at_axle_mm", 1, "mm"),
                    ("overhang", "/deck/ground/rear_overhang_mm", 1, "mm"),
                    ("bb", "/ground/bb_height_mm", 1, "mm"),
                    ("trail", "/ground/trail_mm", 1, "mm"),
                    ("pitch", "/ground/pitch_deg", 2, "°"),
                ] {
                    ui.label(cx.t(&format!("longtail.metric.{label}")));
                    ui.label(format!(
                        "{} {unit}",
                        self.result.pointer(path).and_then(Value::as_f64).map_or("—".into(), |v| super::text::number(
                            v,
                            digits,
                            cx.tr.language()
                        ))
                    ));
                    ui.end_row();
                }
            });
            let checks = &self.result["checks"];
            ui.label(format!(
                "{}: {}",
                cx.t("longtail.metric.clearance"),
                checks["tire_deck_clearance_mm"].as_f64().map_or_else(
                    || cx.t("longtail.state.not_overlapping"),
                    |v| format!(
                        "{} mm · {}",
                        super::text::number(v, 1, cx.tr.language()),
                        cx.t(&format!("longtail.state.{}", checks["state"].as_str().unwrap_or_default()))
                    )
                )
            ));
            if checks["state"] == "overlap" {
                ui.colored_label(ui.visuals().error_fg_color, cx.t("longtail.conflict"));
            }
        }
        egui::CollapsingHeader::new(cx.t("longtail.document")).show(ui, |ui| {
            if ui.button(cx.t("longtail.open")).clicked() {
                if let Some(path) = super::files::open_json(cx) {
                    match super::files::read_limited(&path, 512_000)
                        .ok()
                        .and_then(|b| super::files::parse_json(&b).ok())
                    {
                        Some(study) => self.import(cx, study),
                        None => self.error = cx.t("longtail.error.file"),
                    }
                }
            }
            ui.add_enabled_ui(!self.dirty && self.result.is_object(), |ui| {
                if ui.button(cx.t("longtail.save")).clicked() {
                    match super::files::save_json(
                        cx,
                        &json!({"longtail_study_version":1,"document":self.frame,"configuration":self.configuration}),
                        "bikecraft-longtail-study.json",
                    ) {
                        Ok(()) => self.status = cx.t("longtail.saved"),
                        Err(e) => self.error = e,
                    }
                }
                if ui.button(cx.t("longtail.exportSvg")).clicked() {
                    if let Some(path) = super::files::dialog(cx).set_file_name("bikecraft-longtail.svg").save_file() {
                        if let Err(e) = super::files::write_bytes(&path, drawing(&self.result, cx.tr).as_bytes()) {
                            self.error = e;
                        }
                    }
                }
            });
        });
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
        if ui.button(cx.t("common.close")).clicked() {
            self.open = false;
        }
    }
}
impl Area for Longtail {
    fn id(&self) -> &'static str {
        "longtail"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.button(cx.t("topologyStudies.longtail")).clicked() {
            self.open = true;
            if self.frame.is_null() {
                self.start(cx, false);
            }
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::OpenWith { id, payload } = request {
            if id == self.id() {
                self.open = true;
                self.import(cx, payload["study"].clone());
                crate::smoke::proof_result(&json!({"ok":self.error.is_empty(),"error":self.error}));
                return true;
            }
        }
        if matches!(request,Request::Open(id)if id==self.id()) {
            self.open = true;
            if self.frame.is_null() {
                self.start(cx, false);
            }
            true
        } else {
            false
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let context = cx.egui.clone();
        let mut open = true;
        egui::Window::new(cx.t("longtail.title"))
            .id(egui::Id::new(self.id()))
            .default_width(740.)
            .default_height(740.)
            .open(&mut open)
            .show(&context, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(700.)
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.form(ui, cx));
            });
        self.open &= open;
        if !self.open {
            super::handoff::clear_study(cx.egui, "longtail");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_fixture_geometry_import_and_clearance_never_edit_the_active_project() {
        let mut h = super::super::test_support::Harness::without_host();
        let original = h.project.document().clone();
        let mut area = Longtail::default();
        h.cx(|cx| area.start(cx, false));
        assert!(area.error.is_empty(), "{}", area.error);
        assert_eq!(area.result["wheels"]["front"]["bsd_mm"], 559.);
        assert_eq!(area.result["wheels"]["rear"]["bsd_mm"], 406.);
        assert!(area.result["checks"]["tire_deck_clearance_mm"].as_f64().unwrap() >= 10.);
        let saved = json!({"longtail_study_version":1,"document":area.frame,"configuration":area.configuration});
        h.cx(|cx| area.import(cx, saved));
        assert!(area.error.is_empty(), "{}", area.error);
        assert_eq!(h.project.document(), &original);
        let svg = drawing(&area.result, &h.tr);
        Renderer::new().render(&svg, 1200).unwrap();
        area.geometry["fork_length"] = json!(-1.);
        h.cx(|cx| area.calculate(cx));
        assert!(area.dirty);
        assert!(!area.error.is_empty());
        assert_eq!(h.project.document(), &original);
        assert!(super::super::handoff::study(&h.egui, "longtail").is_none());
        assert!(read(json!({"longtail_study_version":2})).is_err());
    }
}

#[cfg(test)]
mod parity_tests {
    use super::*;
    #[test]
    fn failed_import_keeps_the_previous_frame_configuration_and_valid_export() {
        let mut h = super::super::test_support::Harness::without_host();
        let mut a = Longtail::default();
        h.cx(|cx| a.start(cx, false));
        let before = (a.frame.clone(), a.configuration.clone(), a.result.clone());
        let mut invalid = json!({"longtail_study_version":1,"document":a.frame,"configuration":a.configuration});
        invalid["configuration"]["deck_length_mm"] = json!(-1);
        h.cx(|cx| a.import(cx, invalid));
        assert!(!a.error.is_empty());
        assert_eq!((a.frame.clone(), a.configuration.clone(), a.result.clone()), before);
        assert!(!a.dirty);
        a.geometry["reach"] = json!(999.);
        h.cx(|cx| a.calculate(cx));
        assert!(a.dirty);
        assert_eq!(a.focus.as_deref(), Some("reach"));
        assert_eq!(a.result, before.2);
    }
}
