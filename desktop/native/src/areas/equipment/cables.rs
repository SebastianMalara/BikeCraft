//! Cable guides and ordered routes, using the same list patches as Studio.
use eframe::egui;
use serde_json::{json, Value};

use super::{
    available, cable_steering,
    controls::{self, Field},
    pump,
};
use crate::area::{Area, Bar, Cx, Panel, Request};
use crate::i18n::I18n;

pub const GUIDE_FIELDS: &[Field] = &[
    Field::new("distance_mm", "cables.guide.distance", 130.0, 0.0, 2000.0),
    Field::new("clock_deg", "cables.guide.clock", 0.0, -180.0, 180.0),
    Field::new("length_mm", "cables.guide.length", 12.0, 3.0, 60.0),
    Field::new("width_mm", "cables.guide.width", 5.0, 2.0, 15.0),
    Field::new("stand_off_mm", "cables.guide.standoff", 1.0, 0.0, 20.0),
];
pub const ROUTE_FIELDS: &[Field] = &[
    Field::new("diameter_mm", "cables.route.diameter", 4.0, 1.0, 12.0),
    Field::new("bend_radius_mm", "cables.route.radius", 30.0, 5.0, 200.0),
];
pub const PURPOSES: [&str; 6] = ["other", "front_shift", "rear_shift", "dropper", "rear_brake", "front_brake"];
const TUBES: [&str; 8] =
    ["down_tube", "top_tube", "seat_tube", "head_tube", "chain_left", "chain_drive", "seat_left", "seat_drive"];

pub fn error_text(message: &str, tr: &I18n) -> String {
    for (raw, key) in [
        ("Cable guides require unique IDs and at most 32 entries.", "cables.error.guideLimit"),
        ("Cable routes require unique IDs and at most 12 entries.", "cables.error.routeLimit"),
        ("Invalid cable guide parameters.", "cables.error.guideParameters"),
        ("Invalid cable route parameters.", "cables.error.routeParameters"),
        ("A cable port needs one channel and a length at least its width.", "cables.error.portLength"),
    ] {
        if message == raw {
            return tr.t(key);
        }
    }
    for (prefix, suffix, key) in [
        ("Cable guide ", " exceeds the usable tube length.", "cables.error.guideTubeLength"),
        ("Cable guide ", " requires a modeled rear triangle.", "cables.error.guideRear"),
        ("Cable route ", " references a missing guide or channel.", "cables.error.missingChannel"),
        ("Cable route ", " is wider than its guide channel.", "cables.error.channelWidth"),
        ("Cable route ", " has coincident consecutive waypoints.", "cables.error.coincidentPoints"),
    ] {
        if let Some(id) = message.strip_prefix(prefix).and_then(|text| text.strip_suffix(suffix)) {
            return tr.f(key, &[("id", id)]);
        }
    }
    message.to_string()
}

pub fn rows(document: &Value, kind: &str) -> Vec<Value> {
    document["cables"][kind].as_array().cloned().unwrap_or_default()
}

pub fn available_tubes(document: &Value) -> Vec<&'static str> {
    let rear = document["frame"]["geometry"]["rear_triangle"].is_object();
    TUBES.into_iter().filter(|tube| (rear || tube.ends_with("_tube")) && !pump::omitted(document, tube)).collect()
}

#[derive(Clone)]
pub struct Point {
    pub position: [f64; 3],
    pub guide: String,
    pub channel: u64,
    pub attached: bool,
}

impl Point {
    pub fn new(value: &Value, guides: &[Value]) -> Self {
        Self {
            position: std::array::from_fn(|index| value[index].as_f64().unwrap_or_default()),
            guide: value["guide"]
                .as_str()
                .or_else(|| guides.first().and_then(|guide| guide["id"].as_str()))
                .unwrap_or("")
                .into(),
            channel: value["channel"].as_u64().unwrap_or(1),
            attached: value.is_object(),
        }
    }
    pub fn value(&self) -> Value {
        if self.attached {
            json!({"guide":self.guide,"channel":self.channel})
        } else {
            json!(self.position)
        }
    }
}

pub struct Editor {
    pub kind: &'static str,
    pub editing: Option<String>,
    pub draft: Value,
    pub points: Vec<Point>,
    pub details: bool,
    error: Option<String>,
    focus_point: Option<usize>,
}

impl Editor {
    pub fn new(document: &Value, kind: &'static str, id: Option<&str>) -> Self {
        let list = rows(document, kind);
        let saved = list.iter().find(|row| row["id"] == id.unwrap_or("")).unwrap_or(&Value::Null);
        let mut draft = controls::draft(saved, if kind == "guides" { GUIDE_FIELDS } else { ROUTE_FIELDS });
        if kind == "guides" {
            draft["kind"] = json!(saved["kind"].as_str().unwrap_or("guide"));
            let tubes = available_tubes(document);
            draft["tube"] = json!(saved["tube"].as_str().unwrap_or(if tubes.contains(&"down_tube") {
                "down_tube"
            } else {
                "seat_tube"
            }));
            draft["reference"] = json!(saved["reference"].as_str().unwrap_or("start"));
            draft["channels"] = json!(saved["channels"].as_u64().unwrap_or(1));
        } else {
            draft["purpose"] = json!(saved["purpose"].as_str().unwrap_or("other"));
        }
        let guides = rows(document, "guides");
        let defaults = json!([[0, 0, 0], [100, 0, 0]]);
        let points = saved["waypoints"]
            .as_array()
            .unwrap_or(defaults.as_array().unwrap())
            .iter()
            .map(|point| Point::new(point, &guides))
            .collect();
        Self {
            kind,
            editing: saved["id"].as_str().map(str::to_string),
            draft,
            points,
            details: false,
            error: None,
            focus_point: None,
        }
    }

    pub fn changes(&self, document: &Value, remove: bool) -> Result<Value, &'static str> {
        let mut list = rows(document, self.kind);
        if remove
            && self.kind == "guides"
            && rows(document, "routes").iter().any(|route| {
                route["waypoints"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|point| point["guide"].as_str() == self.editing.as_deref())
            })
        {
            return Err("cables.error.inUse");
        }
        if self.kind == "routes" && !remove && self.points.len() < 2 {
            return Err("cables.error.needPoints");
        }
        if remove {
            list.retain(|row| row["id"].as_str() != self.editing.as_deref());
            return Ok(json!({"changes":{self.kind:list}}));
        }
        let mut data = self.draft.clone();
        if self.kind == "guides" && data["kind"] == "port" {
            data["channels"] = json!(1);
            data["stand_off_mm"] = json!(0.0);
            if data["length_mm"].as_f64() < data["width_mm"].as_f64() {
                return Err("cables.error.portLength");
            }
        }
        if self.kind == "routes" {
            data["waypoints"] = Value::Array(self.points.iter().map(Point::value).collect());
        }
        let id = self.editing.clone().unwrap_or_else(|| {
            let prefix = if self.kind == "guides" { "guida" } else { "percorso" };
            (1..).map(|index| format!("{prefix}-{index}")).find(|id| !list.iter().any(|row| row["id"] == *id)).unwrap()
        });
        if remove {
            list.retain(|row| row["id"] != id);
        } else {
            data["id"] = json!(id);
            if let Some(previous) = list.iter_mut().find(|row| row["id"] == id) {
                *previous = data;
            } else {
                list.push(data);
            }
        }
        Ok(json!({"changes":{self.kind:list}}))
    }

    fn form(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        let tr = cx.tr;
        if self.kind == "guides" {
            egui::Grid::new("cable-guide-basic").num_columns(2).show(ui, |ui| {
                controls::choice(
                    ui,
                    &mut self.draft,
                    "kind",
                    "cables.guide.type",
                    &[("guide", "cables.kind.guide"), ("stop", "cables.kind.stop"), ("port", "cables.kind.port")],
                    tr,
                );
                let options: Vec<_> = available_tubes(cx.project.document())
                    .into_iter()
                    .map(|id| (id, format!("cables.tube.{id}")))
                    .collect();
                let refs: Vec<_> = options.iter().map(|(id, key)| (*id, key.as_str())).collect();
                controls::choice(ui, &mut self.draft, "tube", "cables.guide.tube", &refs, tr);
                GUIDE_FIELDS[0].show(ui, &mut self.draft, tr, None);
                controls::choice(
                    ui,
                    &mut self.draft,
                    "reference",
                    "cables.guide.reference",
                    &[("start", "cables.guide.start"), ("end", "cables.guide.end")],
                    tr,
                );
            });
            let response =
                egui::CollapsingHeader::new(tr.t("cables.guide.dimensions")).open(Some(self.details)).show(ui, |ui| {
                    ui.label(tr.t("cables.guide.orientation"));
                    egui::Grid::new("cable-guide-dimensions").num_columns(2).show(ui, |ui| {
                        for field in &GUIDE_FIELDS[1..4] {
                            field.show(ui, &mut self.draft, tr, None);
                        }
                        if self.draft["kind"] != "port" {
                            let mut channels = self.draft["channels"].as_u64().unwrap_or(1);
                            let label = ui.label(tr.t("cables.guide.channels"));
                            ui.add(egui::DragValue::new(&mut channels).range(1..=4)).labelled_by(label.id);
                            ui.end_row();
                            self.draft["channels"] = json!(channels);
                            GUIDE_FIELDS[4].show(ui, &mut self.draft, tr, None);
                        }
                    });
                });
            if response.header_response.clicked() {
                self.details = !self.details;
            }
        } else {
            ui.label(tr.t("cables.route.help"));
            egui::Grid::new("cable-route-purpose").num_columns(2).show(ui, |ui| {
                let names: Vec<_> = PURPOSES.iter().map(|id| (*id, format!("cables.purpose.{id}"))).collect();
                controls::choice(
                    ui,
                    &mut self.draft,
                    "purpose",
                    "cables.route.purpose",
                    &names.iter().map(|(id, key)| (*id, key.as_str())).collect::<Vec<_>>(),
                    tr,
                );
            });
            let response = egui::CollapsingHeader::new(tr.t("cables.route.dimensions"))
                .open(Some(self.details))
                .show(ui, |ui| controls::fields(ui, "cable-route-dimensions", &mut self.draft, ROUTE_FIELDS, tr, None));
            if response.header_response.clicked() {
                self.details = !self.details;
            }
            let guides = rows(cx.project.document(), "guides");
            let mut action = None;
            let point_count = self.points.len();
            for (index, point) in self.points.iter_mut().enumerate() {
                ui.push_id(index, |ui| {
                    ui.separator();
                    ui.strong(tr.f("cables.point.number", &[("index", &(index + 1).to_string())]));
                    ui.horizontal(|ui| {
                        ui.label(tr.t("cables.point.reference"));
                        let response = egui::ComboBox::from_id_salt("type")
                            .selected_text(tr.t(if point.attached {
                                "cables.point.guideChannel"
                            } else {
                                "cables.point.free"
                            }))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut point.attached, false, tr.t("cables.point.free"));
                                ui.add_enabled_ui(!guides.is_empty(), |ui| {
                                    ui.selectable_value(&mut point.attached, true, tr.t("cables.point.guideChannel"));
                                });
                            });
                        if self.focus_point == Some(index) {
                            response.response.request_focus();
                        }
                    });
                    if point.attached {
                        ui.horizontal(|ui| {
                            ui.label(tr.t("cables.point.guide"));
                            egui::ComboBox::from_id_salt("guide").selected_text(&point.guide).show_ui(ui, |ui| {
                                for guide in &guides {
                                    let id = guide["id"].as_str().unwrap_or("");
                                    if ui.selectable_value(&mut point.guide, id.to_string(), id).changed() {
                                        point.channel = 1;
                                    }
                                }
                            });
                            ui.label(tr.t("cables.point.channel"));
                            let count = guides
                                .iter()
                                .find(|guide| guide["id"] == point.guide)
                                .and_then(|guide| guide["channels"].as_u64())
                                .unwrap_or(1);
                            egui::ComboBox::from_id_salt("channel").selected_text(point.channel.to_string()).show_ui(
                                ui,
                                |ui| {
                                    for channel in 1..=count {
                                        ui.selectable_value(&mut point.channel, channel, channel.to_string());
                                    }
                                },
                            );
                        });
                    } else {
                        egui::Grid::new("coordinates").num_columns(2).show(ui, |ui| {
                            for (axis, value) in ["x", "y", "z"].into_iter().zip(&mut point.position) {
                                let label = ui.label(tr.t(&format!("cables.point.{axis}")));
                                ui.add(egui::DragValue::new(value).range(-2000.0..=2000.0).speed(0.1).max_decimals(12))
                                    .labelled_by(label.id);
                                ui.end_row();
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        if ui.add_enabled(index > 0, egui::Button::new(tr.t("cables.point.moveUp"))).clicked() {
                            action = Some((index, -1));
                        }
                        // Upper bound is checked after drawing, where the vector is not borrowed.
                        if ui
                            .add_enabled(index + 1 < point_count, egui::Button::new(tr.t("cables.point.moveDown")))
                            .clicked()
                        {
                            action = Some((index, 1));
                        }
                        if ui.button(tr.t("cables.point.remove")).clicked() {
                            action = Some((index, 0));
                        }
                    });
                });
            }
            self.focus_point = None;
            if let Some((index, delta)) = action {
                if delta == 0 {
                    self.points.remove(index);
                    self.focus_point = Some(index.min(self.points.len().saturating_sub(1)));
                } else if let Some(next) = index.checked_add_signed(delta).filter(|next| *next < self.points.len()) {
                    self.points.swap(index, next);
                    self.focus_point = Some(next);
                }
            }
            if ui.add_enabled(self.points.len() < 32, egui::Button::new(tr.t("cables.route.addPoint"))).clicked() {
                self.points.push(Point::new(&json!([0, 0, 0]), &guides));
                self.focus_point = Some(self.points.len() - 1);
            }
        }
    }

    fn window(&mut self, cx: &mut Cx) -> bool {
        if !available(cx.project.document()) {
            return true;
        }
        let prefix = if self.kind == "guides" { "cables.guide" } else { "cables.route" };
        let mut action = None;
        let escape = cx.egui.input(|input| input.key_pressed(egui::Key::Escape));
        let response = egui::Modal::new(egui::Id::new("equipment-cable-editor")).show(cx.egui, |ui| {
            ui.set_width(610.0);
            ui.heading(cx.t(&format!("{prefix}.title")));
            egui::ScrollArea::vertical()
                .max_height((cx.egui.content_rect().height() - 180.0).max(200.0))
                .show(ui, |ui| self.form(ui, cx));
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            ui.horizontal(|ui| {
                if self.editing.is_some() && ui.button(cx.t(&format!("{prefix}.remove"))).clicked() {
                    action = Some(Some(true));
                }
                if ui.button(cx.t("common.cancel")).clicked() {
                    action = Some(None);
                }
                if ui.button(cx.t(&format!("{prefix}.save"))).clicked() {
                    action = Some(Some(false));
                }
            });
        });
        if response.is_top_modal && !response.any_popup_open && escape {
            return true;
        }
        match action {
            Some(Some(remove)) => {
                let changes = match self.changes(cx.project.document(), remove) {
                    Ok(changes) => changes,
                    Err(key) => {
                        self.details |= key == "cables.error.portLength";
                        self.error = Some(cx.t(key));
                        return false;
                    }
                };
                match cx.project.edit("assembly.cables", changes, None) {
                    Ok(()) => {
                        cx.notify(cx.t("cables.updated"));
                        true
                    }
                    Err(error) => {
                        self.details |= error.contains("is wider than its guide channel");
                        let message = error_text(&error, cx.tr);
                        cx.fail(message.clone());
                        self.error = Some(message);
                        false
                    }
                }
            }
            Some(None) => true,
            None => false,
        }
    }
}

#[derive(Default)]
pub struct Cables {
    pub editor: Option<Editor>,
    pub study: cable_steering::Study,
    open: bool,
    checked: bool,
}

impl Cables {
    fn entries(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let enabled = available(cx.project.document());
        for (kind, key) in [("guides", "cables.guide.add"), ("routes", "cables.route.add")] {
            if ui.add_enabled(enabled, egui::Button::new(cx.t(key))).clicked() {
                self.editor = Some(Editor::new(cx.project.document(), kind, None));
            }
            for item in rows(cx.project.document(), kind) {
                let id = item["id"].as_str().unwrap_or("");
                let name = if kind == "guides" {
                    format!("cables.kind.{}", item["kind"].as_str().unwrap_or("guide"))
                } else {
                    format!("cables.purpose.{}", item["purpose"].as_str().unwrap_or("other"))
                };
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(cx.tr.f("cables.item", &[("kind", &cx.t(&name)), ("id", id)])),
                    )
                    .clicked()
                {
                    self.editor = Some(Editor::new(cx.project.document(), kind, Some(id)));
                }
                if let Some(report) = cx.project.preview()["cables"][kind]
                    .as_array()
                    .and_then(|rows| rows.iter().find(|row| row["id"] == id))
                {
                    let key = if kind == "guides" {
                        "cables.guide.row"
                    } else {
                        match report["status"].as_str() {
                            Some("feasible") => "cables.route.length",
                            Some("sharp_waypoint") => "cables.route.sharp",
                            _ => "cables.route.availableRadius",
                        }
                    };
                    let marker = if report["port_status"] == "marker_only" {
                        cx.t("cables.guide.marker")
                    } else {
                        String::new()
                    };
                    ui.label(
                        cx.tr.f(
                            key,
                            &[
                                ("tube", &cx.t(&format!("cables.tube.{}", item["tube"].as_str().unwrap_or("")))),
                                (
                                    "distance",
                                    &controls::format_digits(
                                        item["distance_mm"].as_f64().unwrap_or_default(),
                                        1,
                                        cx.tr,
                                    ),
                                ),
                                ("marker", marker.as_str()),
                                (
                                    "length",
                                    &controls::format_digits(
                                        report["length_mm"].as_f64().unwrap_or_default(),
                                        1,
                                        cx.tr,
                                    ),
                                ),
                                (
                                    "radius",
                                    &controls::format_digits(
                                        report["available_radius_mm"].as_f64().unwrap_or_default(),
                                        1,
                                        cx.tr,
                                    ),
                                ),
                                (
                                    "points",
                                    &report["sharp_waypoints"]
                                        .as_array()
                                        .into_iter()
                                        .flatten()
                                        .map(Value::to_string)
                                        .collect::<Vec<_>>()
                                        .join(", "),
                                ),
                            ],
                        ),
                    );
                }
            }
        }
        if !cable_steering::has_points(cx.project.document()) {
            ui.label(cx.t("cableStudy.unavailable"));
        }
        if ui
            .add_enabled(
                enabled && cable_steering::has_points(cx.project.document()),
                egui::Button::new(cx.t("cableStudy.title")),
            )
            .clicked()
        {
            self.study.open(cx.project.document());
        }
    }
}

impl Area for Cables {
    fn id(&self) -> &'static str {
        "equipment-cables"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Tubes]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.collapsing(cx.t("cables.heading"), |ui| self.entries(ui, cx));
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project
            && ui.add_enabled(available(cx.project.document()), egui::Button::new(cx.t("cables.heading"))).clicked()
        {
            self.open = true;
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if self.open {
            let mut open = true;
            egui::Window::new(cx.t("cables.heading"))
                .open(&mut open)
                .default_pos([350.0, 100.0])
                .default_width(520.0)
                .fade_in(false)
                .show(cx.egui, |ui| self.entries(ui, cx));
            self.open = open;
        }
        if self.editor.as_mut().is_some_and(|editor| editor.window(cx)) {
            self.editor = None;
        }
        self.study.window(cx);
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        let Request::Open(id) = request else {
            return false;
        };
        let target = if id == "cables" {
            Some(("", None))
        } else if id == "cable-steering" {
            Some(("study", None))
        } else if id == "cable-guide" {
            Some(("guides", None))
        } else if id == "cable-route" {
            Some(("routes", None))
        } else if let Some(id) = id.strip_prefix("cable-guide:") {
            Some(("guides", Some(id)))
        } else {
            id.strip_prefix("cable-route:").map(|id| ("routes", Some(id)))
        };
        let Some((kind, id)) = target else {
            return false;
        };
        if available(cx.project.document()) {
            match kind {
                "" => self.open = true,
                "study" => self.study.open(cx.project.document()),
                _ => self.editor = Some(Editor::new(cx.project.document(), kind, id)),
            }
        }
        true
    }
    fn project_replaced(&mut self, cx: &mut Cx) {
        self.editor = None;
        self.study.sync(cx.project.document());
    }
    fn poll(&mut self, cx: &mut Cx) {
        self.study.poll(cx);
        if !available(cx.project.document()) {
            self.editor = None;
            self.open = false;
        }
        if !self.checked {
            self.checked = true;
            if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
                if let Ok(id) = std::env::var("BIKECRAFT_NATIVE_EQUIPMENT_PANEL") {
                    let details = id.ends_with("+details");
                    self.handle(&Request::Open(id.trim_end_matches("+details").into()), cx);
                    if let Some(editor) = self.editor.as_mut() {
                        editor.details = details;
                    }
                    if self.study.is_open() {
                        self.study.screenshot(cx);
                    }
                }
            }
        }
    }
}
