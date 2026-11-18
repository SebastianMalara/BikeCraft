//! Independent power-unit/battery study under Drivetrain, including portable library bindings.
use crate::area::{Area, Cx, Panel, Pending, Request};
use crate::drawing::Renderer;
use eframe::egui;
use serde_json::{json, Value};
#[derive(Clone, Copy)]
enum Action {
    Load,
    Save,
    Preset,
}
type Field = (&'static str, f64, f64);
const HOUSING: &[Field] = &[
    ("housing_length_mm", 60., 500.),
    ("housing_width_mm", 40., 250.),
    ("housing_height_mm", 50., 320.),
    ("housing_center_x_mm", -150., 150.),
    ("housing_center_z_mm", -150., 150.),
    ("output_x_mm", -180., 180.),
    ("output_z_mm", -180., 180.),
    ("output_chainline_mm", 15., 120.),
];
const BATTERY: &[Field] = &[
    ("battery_length_mm", 80., 650.),
    ("battery_width_mm", 25., 200.),
    ("battery_height_mm", 25., 250.),
    ("battery_station_pct", 0., 100.),
    ("battery_gap_mm", 0., 120.),
];
#[derive(Default)]
pub struct Power {
    open: bool,
    fixture: Option<Value>,
    document: Value,
    source: Value,
    generation: u64,
    stale_source: bool,
    portable: bool,
    configuration: Value,
    result: Value,
    dirty: bool,
    battery: Value,
    housing: Value,
    presets: Vec<Value>,
    battery_choice: usize,
    housing_choice: usize,
    pending: Pending<Result<(Action, Value), String>>,
    error: String,
    renderer: Option<Renderer>,
    texture: Option<egui::TextureHandle>,
}
fn equal(a: &Value, b: &Value) -> bool {
    a.as_f64().zip(b.as_f64()).map_or(a == b, |(a, b)| a == b)
}
fn bound(configuration: &Value, preset: &Value) -> bool {
    preset["parameters"].as_object().is_some_and(|p| p.iter().all(|(k, v)| equal(&configuration[k], v)))
}
fn plot(result: &Value) -> String {
    let f = &result["frame_geometry"];
    let mut paths: Vec<(String, Vec<[f64; 3]>, bool)> = Vec::new();
    let point = |v: &Value| {
        v.as_array().filter(|a| a.len() == 3).and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?]))
    };
    let points = |v: &Value| v.as_array().into_iter().flatten().filter_map(point).collect::<Vec<_>>();
    paths.push(("frame".into(), points(&f["seat_curve"]["samples"]), false));
    paths.push((
        "frame".into(),
        [&f["points"]["head_bottom"], &f["points"]["head_top"]].into_iter().filter_map(point).collect(),
        false,
    ));
    for (kind, part) in f["tubes"].as_object().into_iter().flatten() {
        let sampled = f["tubing"][kind]["sections"]
            .as_array()
            .map(|s| s.iter().filter_map(|s| point(&s["origin_mm"])).collect::<Vec<_>>());
        paths.push((
            "frame".into(),
            sampled.unwrap_or_else(|| [&part["start"], &part["end"]].into_iter().filter_map(point).collect()),
            false,
        ));
    }
    if let Some(stays) = f["rear_triangle"]["stays"].as_object() {
        for stay in stays.values() {
            paths.push((
                "frame".into(),
                stay["sections"].as_array().into_iter().flatten().filter_map(|s| point(&s["origin_mm"])).collect(),
                false,
            ));
        }
    } else {
        for path in f["chainstay_paths"].as_object().into_iter().flatten().map(|(_, v)| v) {
            paths.push(("frame".into(), points(&path["samples"]), false));
        }
        for stay in f["study_proxies"]["seatstays"].as_object().into_iter().flatten().map(|(_, v)| v) {
            paths.push(("frame".into(), [&stay["start"], &stay["end"]].into_iter().filter_map(point).collect(), false));
        }
    }
    for tube in f["extra_tubes"].as_array().into_iter().flatten() {
        paths.push(("frame".into(), [&tube["start"], &tube["end"]].into_iter().filter_map(point).collect(), false));
    }
    for body in result["primitives"].as_array().into_iter().flatten() {
        if let Some(center) = point(&body["center_mm"]) {
            let axis = point(&body["x_axis"]).unwrap_or([1., 0., 0.]);
            let up = point(&body["z_axis"]).unwrap_or([0., 0., 1.]);
            let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(a, b)| {
                std::array::from_fn(|i| {
                    center[i]
                        + a * axis[i] * body["dimensions_mm"][0].as_f64().unwrap_or_default() / 2.
                        + b * up[i] * body["dimensions_mm"][2].as_f64().unwrap_or_default() / 2.
                })
            });
            paths.push((body["id"].as_str().unwrap_or_default().into(), corners.to_vec(), true));
        }
    }
    for pair in result["mounting"]["pairs"].as_array().into_iter().flatten() {
        paths.push((
            "mount".into(),
            [&pair["unit_mm"], &pair["frame_mm"]].into_iter().filter_map(point).collect(),
            false,
        ));
    }
    let mut bounds = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut body = String::new();
    for (kind, path, closed) in paths {
        for p in &path {
            bounds[0] = bounds[0].min(p[0]);
            bounds[1] = bounds[1].min(-p[2]);
            bounds[2] = bounds[2].max(p[0]);
            bounds[3] = bounds[3].max(-p[2]);
        }
        let coords = path.iter().map(|p| format!("{},{}", p[0], -p[2])).collect::<Vec<_>>().join(" ");
        let color = match kind.as_str() {
            "frame" => "#526b5e",
            "battery" => "#4e6776",
            "housing" => "#795235",
            _ => "#91631d",
        };
        let fill = match kind.as_str() {
            "battery" => "#bdcfd8",
            "housing" => "#d9baa0",
            _ => "none",
        };
        let width = if kind == "frame" { 4 } else { 2 };
        body.push_str(&format!(
            "<{} points=\"{coords}\" stroke=\"{color}\" stroke-width=\"@{width}@\" fill=\"{fill}\"/>",
            if closed { "polygon" } else { "polyline" }
        ));
    }
    for (key, radius) in [("output_mm", 5.), ("crank_axis", 11.)] {
        let p = if key == "crank_axis" { point(&result[key]["origin_mm"]) } else { point(&result[key]) };
        if let Some(p) = p {
            for (i, v) in [p[0], -p[2]].into_iter().enumerate() {
                bounds[i] = bounds[i].min(v);
                bounds[i + 2] = bounds[i + 2].max(v);
            }
            let (fill, stroke, width) =
                if key == "crank_axis" { ("none", "#263f34", 3) } else { ("#795235", "#fff", 2) };
            body.push_str(&format!("<circle cx=\"{}\" cy=\"{}\" r=\"{radius}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"@{width}@\"/>", p[0], -p[2]));
        }
    }
    for pair in result["mounting"]["pairs"].as_array().into_iter().flatten() {
        if let Some(p) = point(&pair["unit_mm"]) {
            body.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"none\" stroke=\"#91631d\" stroke-width=\"@2@\"/>",
                p[0], -p[2]
            ));
        }
    }
    let [x, y, right, bottom] = [bounds[0] - 25., bounds[1] - 25., bounds[2] + 25., bounds[3] + 25.];
    let w = right - x;
    let h = bottom - y;
    for width in [2, 3, 4] {
        body = body
            .replace(&format!("stroke-width=\"@{width}@\""), &format!("stroke-width=\"{}\"", width as f64 * w / 700.));
    }

    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1200\" height=\"{}\" viewBox=\"{x} {y} {w} {h}\">{body}</svg>",1200.*h/w)
}
impl Power {
    fn changed(&self, cx: &Cx) -> bool {
        self.stale_source || self.source != *cx.project.document() || self.generation != cx.project.generation()
    }
    fn fresh(&self, cx: &Cx) -> bool {
        !self.dirty && !self.changed(cx) && self.result.is_object()
    }
    fn show(&mut self, cx: &mut Cx) {
        self.open = true;
        self.document = cx.project.document().clone();
        self.source = self.document.clone();
        self.generation = cx.project.generation();
        self.stale_source = false;
        self.portable = false;
        self.battery = Value::Null;
        self.housing = Value::Null;
        self.configuration = Value::Null;
        self.result = Value::Null;
        self.error.clear();
        self.pending = Pending::default();
        self.presets = cx
            .project
            .query("component.library", json!({}))
            .ok()
            .and_then(|v| v["presets"].as_array().cloned())
            .unwrap_or_default();
        self.calculate(cx);
    }
    fn calculate(&mut self, cx: &mut Cx) {
        self.error.clear();
        self.texture = None;
        super::handoff::clear_study(cx.egui, "power_unit");
        let mut payload = json!({"document":self.document});
        if self.configuration.is_object() {
            payload["configuration"] = self.configuration.clone();
        }
        match cx.project.query("project.power_unit", payload) {
            Ok(result) => {
                self.configuration = result["configuration"].clone();
                if !bound(&self.configuration, &self.battery) || self.configuration["battery_mount"] == "none" {
                    self.battery = Value::Null;
                }
                if !bound(&self.configuration, &self.housing) {
                    self.housing = Value::Null;
                }
                self.result = result;
                self.dirty = false;
                if !self.changed(cx) {
                    super::handoff::publish_study(
                        cx.egui,
                        super::handoff::StudyDraft {
                            kind: "power_unit".into(),
                            document: self.document.clone(),
                            configuration: self.configuration.clone(),
                            result: self.result.clone(),
                            source: self.source.clone(),
                            generation: self.generation,
                            ..Default::default()
                        },
                    );
                }
            }
            Err(error) => {
                self.dirty = true;
                self.error = cx.t(if error.contains("requires a configured rear rack") {
                    "special.power.rackError"
                } else {
                    "special.failure"
                });
            }
        }
    }
    fn envelope(&self) -> Value {
        json!({"study_document_version":1,"kind":"power_unit","document":self.document,"configuration":self.configuration,"battery_preset":self.battery,"housing_preset":self.housing})
    }
    fn validate(&mut self, cx: &mut Cx, payload: Value, action: Action) {
        if self.pending.busy() {
            return;
        }
        if !super::capabilities::current(cx.egui).study_documents {
            self.error = cx.t("topologyStudies.localOnly");
            return;
        }
        match cx.host.client(cx.tr) {
            Ok(client) => {
                self.error.clear();
                self.pending.start(cx.egui, move || {
                    client.post("/api/power-unit-document", &payload).map(|v| (action, v["study"].clone()))
                });
            }
            Err(_) => self.error = cx.t("tandem.study.unavailable"),
        }
    }
    fn preset(&mut self, ui: &mut egui::Ui, cx: &mut Cx, housing: bool) {
        let family = if housing { "power_housing" } else { "battery" };
        let prefix = if housing { "power.housingPreset" } else { "power.batteryPreset" };
        egui::CollapsingHeader::new(cx.t(&format!("{prefix}.title"))).default_open(super::remote::proof("power")).show(
            ui,
            |ui| {
                ui.weak(cx.t(&format!("{prefix}.help")));
                let selected = if housing { &mut self.housing_choice } else { &mut self.battery_choice };
                let personal = super::handoff::component_presets(cx.egui);
                let presets =
                    self.presets.iter().chain(personal.iter()).filter(|p| p["family"] == family).collect::<Vec<_>>();
                if presets.is_empty() {
                    ui.weak(cx.t("library.noMatches"));
                    return;
                }
                *selected = (*selected).min(presets.len() - 1);
                let label = |p: &Value| {
                    cx.tr.f(
                        "library.itemRevision",
                        &[
                            (
                                "name",
                                &if p["id"] == "generic-battery" && p["revision"] == 1 {
                                    cx.t("library.builtin.battery")
                                } else if p["id"] == "generic-power-housing" && p["revision"] == 1 {
                                    cx.t("library.builtin.powerHousing")
                                } else {
                                    p["name"].as_str().unwrap_or_default().into()
                                },
                            ),
                            ("revision", &p["revision"].to_string()),
                        ],
                    )
                };
                egui::ComboBox::from_id_salt(prefix).selected_text(label(presets[*selected])).show_ui(ui, |ui| {
                    for (i, p) in presets.iter().enumerate() {
                        ui.selectable_value(selected, i, label(p));
                    }
                });
                let preset = presets[*selected].clone();
                let available = self.fresh(cx)
                    && !self.pending.busy()
                    && (housing || self.configuration["battery_mount"] != "none");
                if ui.add_enabled(available, egui::Button::new(cx.t(&format!("{prefix}.apply")))).clicked() {
                    let mut payload = json!({"study":self.envelope()});
                    payload[if housing { "housing_preset" } else { "preset" }] = preset;
                    self.validate(cx, payload, Action::Preset);
                }
                let bound = if housing { &self.housing } else { &self.battery };
                if bound.is_object() {
                    ui.label(cx.tr.f(
                        "power.batteryPreset.bound",
                        &[
                            ("name", bound["name"].as_str().unwrap_or_default()),
                            ("revision", &bound["revision"].to_string()),
                        ],
                    ));
                }
            },
        );
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if !super::capabilities::ordinary_cad(cx.project.document()) {
            ui.label(cx.t("special.catalog.active"));
            return;
        }
        ui.label(cx.t("power.help"));
        let before = self.configuration.clone();
        let mut kind = self.configuration["kind"].as_str().unwrap_or("mid_drive").to_string();
        super::preferences::choice(
            ui,
            cx,
            "power.kind",
            &mut kind,
            &[("mid_drive", "power.mid"), ("gearbox", "power.gearbox"), ("motor_gearbox", "power.motorGearbox")],
        );
        self.configuration["kind"] = json!(kind);
        ui.horizontal(|ui| {
            ui.label(cx.t("power.rotation"));
            let mut v = self.configuration["rotation_deg"].as_f64().unwrap_or_default();
            if ui.add(egui::DragValue::new(&mut v).range(-90.0..=90.0).speed(0.1)).changed() {
                self.configuration["rotation_deg"] = json!(v);
            }
        });
        for (label, fields) in [("power.housing", HOUSING), ("power.battery", BATTERY)] {
            egui::CollapsingHeader::new(cx.t(label))
                .default_open(super::remote::proof(if fields == HOUSING { "power-housing" } else { "power-battery" }))
                .show(ui, |ui| {
                    if fields == BATTERY {
                        let mut mount = self.configuration["battery_mount"].as_str().unwrap_or("none").to_string();
                        super::preferences::choice(
                            ui,
                            cx,
                            "power.mount",
                            &mut mount,
                            &[
                                ("none", "power.none"),
                                ("downtube_inner", "power.inner"),
                                ("downtube_outer", "power.outer"),
                                ("rear_rack", "power.rack"),
                            ],
                        );
                        self.configuration["battery_mount"] = json!(mount);
                    }
                    egui::Grid::new(label).show(ui, |ui| {
                        for (key, min, max) in fields {
                            ui.label(cx.t(&format!("special.power-unit.{key}")));
                            let mut value = self.configuration[*key].as_f64().unwrap_or(*min);
                            if ui
                                .add(egui::DragValue::new(&mut value).range(*min..=*max).speed(0.1).max_decimals(8))
                                .changed()
                            {
                                self.configuration[*key] = json!(value);
                            }
                            ui.end_row();
                        }
                    });
                    self.preset(ui, cx, fields == HOUSING);
                });
        }
        if before != self.configuration {
            self.dirty = true;
            self.error.clear();
            super::handoff::clear_study(cx.egui, "power_unit");
        }
        egui::CollapsingHeader::new(cx.t("power.importGroup")).show(ui, |ui| {
            ui.weak(cx.t("power.importHelp"));
            if ui.button(cx.t("power.json")).clicked() {
                if let Some(path) = super::files::open_json(cx) {
                    match super::files::read_limited(&path, 64 * 1024)
                        .ok()
                        .and_then(|b| super::files::parse_json(&b).ok())
                        .filter(Value::is_object)
                    {
                        Some(value) => {
                            self.configuration = value;
                            self.battery = Value::Null;
                            self.housing = Value::Null;
                            self.calculate(cx);
                        }
                        None => self.error = cx.t("special.power.importError"),
                    }
                }
            }
        });
        egui::CollapsingHeader::new(cx.t("power.study.title")).default_open(super::remote::proof("power-study")).show(ui,|ui|{ui.weak(cx.t("power.study.help"));ui.label(if self.portable{cx.tr.f("power.study.loaded",&[("name",self.document.get("frame").unwrap_or(&self.document)["geometry"]["name"].as_str().unwrap_or_default())])}else{cx.t("power.study.current")});
            if ui.button(cx.t("power.study.open")).clicked(){if let Some(path)=super::files::open_json(cx){match super::files::read_limited(&path,512_000).ok().and_then(|b|super::files::parse_json(&b).ok()){Some(value)=>self.validate(cx,json!({"study":value}),Action::Load),None=>self.error=cx.t("power.study.invalid")}}}
            if ui.add_enabled(self.fresh(cx)&&super::capabilities::current(cx.egui).study_documents,egui::Button::new(cx.t("power.study.save"))).clicked(){self.validate(cx,json!({"document":self.document,"configuration":self.configuration,"battery_preset":self.battery,"housing_preset":self.housing}),Action::Save);}
            if !super::capabilities::current(cx.egui).study_documents{ui.weak(cx.t("topologyStudies.localOnly"));}
        });
        if ui.button(cx.t("power.calculate")).clicked() {
            self.calculate(cx);
        }
        self.readouts(ui, cx);
        if ui
            .add_enabled(self.configuration.is_object() && !self.dirty, egui::Button::new(cx.t("special.export")))
            .clicked()
        {
            if let Err(error) = super::files::save_json(cx, &self.configuration, "studio-gruppo-motore.json") {
                self.error = error;
            }
        }
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
        if ui.button(cx.t("common.close")).clicked() {
            self.open = false;
        }
    }
    fn readouts(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if !self.result.is_object() {
            return;
        }
        if self.texture.is_none() {
            let renderer = self.renderer.get_or_insert_with(Renderer::new);
            if let Ok(image) = renderer.render(&plot(&self.result), 1200) {
                self.texture = Some(cx.egui.load_texture(
                    "power-study",
                    egui::ColorImage::from_rgba_premultiplied(image.size, &image.pixels),
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        if let Some(t) = &self.texture {
            let s = t.size_vec2();
            ui.image((t.id(), s * (ui.available_width() / s.x).min(250. / s.y)));
        }
        ui.weak(cx.t("power.legend"));
        if self.dirty {
            ui.label(cx.t("special.stale"));
        }
        let r = &self.result;
        ui.label(cx.t(&format!("special.power.{}", r["mounting"]["status"].as_str().unwrap_or_default())));
        ui.label(if let Some(source) = r["configuration"]["source"].as_str().filter(|s| !s.is_empty()) {
            cx.tr.f("special.power.source", &[("source", source)])
        } else {
            cx.t("special.power.generic")
        });
        let number = |v: &Value| v.as_f64().map_or("—".into(), |v| super::text::number(v, 2, cx.tr.language()));
        ui.label(format!("{}: {} mm", cx.t("power.offset"), number(&r["output_to_rear_center_distance_mm"])));
        if r["mounting"]["pairs"].as_array().is_some_and(|p| !p.is_empty()) {
            egui::CollapsingHeader::new(cx.t("power.mountOffsets")).show(ui, |ui| {
                for pair in r["mounting"]["pairs"].as_array().into_iter().flatten() {
                    ui.label(format!(
                        "{}: {}",
                        cx.tr.f("special.power.point", &[("index", &pair["index"].to_string())]),
                        cx.tr.f(
                            "special.power.pointOffsets",
                            &[
                                ("radial", &number(&pair["radial_offset_mm"])),
                                ("axial", &number(&pair["axial_offset_mm"]))
                            ]
                        )
                    ));
                }
            });
        }
        egui::CollapsingHeader::new(cx.t("power.placement.title")).show(ui, |ui| {
            if !self.fresh(cx) {
                ui.label(cx.t("special.stale"));
                return;
            }
            let links = r["frame_connectivity"]["links"].as_array().cloned().unwrap_or_default();
            if !links.iter().any(|l| l["basis"] == "crank_referenced_pose") {
                ui.label(cx.t("power.placement.unavailable"));
                return;
            }
            ui.weak(cx.t("power.placement.help"));
            ui.label(format!("{}: {}", cx.t("special.power.housing"), cx.t("power.placement.crank")));
            let battery = links.iter().find(|l| l["member"] == "battery" && l["basis"] == "nominal_surface_offset");
            ui.label(battery.map_or_else(
                || cx.t("power.none"),
                |b| {
                    cx.tr.f(
                        "power.placement.surface",
                        &[
                            (
                                "support",
                                &cx.t(if b["host"] == "rear_rack" {
                                    "power.placement.rack"
                                } else if b["member_face"] == "positive_local_z" {
                                    "power.outer"
                                } else {
                                    "power.inner"
                                }),
                            ),
                            ("station", &number(&b["station_pct"])),
                            ("gap", &number(&b["gap_mm"])),
                        ],
                    )
                },
            ));
        });
        egui::CollapsingHeader::new(cx.t("power.clearances")).show(ui, |ui| {
            for (part, checks) in r["clearance"].as_object().into_iter().flatten() {
                for (target, row) in checks.as_object().into_iter().flatten() {
                    ui.label(format!(
                        "{}: {}",
                        cx.tr.f(
                            "special.pair",
                            &[
                                ("first", &cx.t(&format!("special.power.{part}"))),
                                ("second", &cx.t(&format!("special.power.{target}")))
                            ]
                        ),
                        cx.tr.f(
                            "special.power.bounds",
                            &[
                                (
                                    "state",
                                    &cx.t(&format!("special.power.{}", row["status"].as_str().unwrap_or_default()))
                                ),
                                ("lower", &number(&row["lower_mm"])),
                                ("upper", &number(&row["upper_mm"]))
                            ]
                        )
                    ));
                }
            }
        });
    }
}
impl Area for Power {
    fn id(&self) -> &'static str {
        "power-unit"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Drivetrain]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui
            .add_enabled(
                super::capabilities::ordinary_cad(cx.project.document()),
                egui::Button::new(cx.t("special.power.open")),
            )
            .clicked()
        {
            self.show(cx);
        }
    }
    fn handle(&mut self, r: &Request, cx: &mut Cx) -> bool {
        if let Request::OpenWith { id, payload } = r {
            if id == self.id() {
                self.show(cx);
                self.fixture = Some(payload.clone());
                return true;
            }
        }
        if matches!(r,Request::Open(id)if id==self.id()) {
            self.show(cx);
            true
        } else {
            false
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if cx.host.client(cx.tr).is_ok() {
            if let Some(value) = self.fixture.take() {
                self.validate(cx, value, Action::Load);
            }
        }
        if self.open && self.changed(cx) {
            self.stale_source = true;
            super::handoff::clear_study(cx.egui, "power_unit");
        }
        if let Some(outcome) = self.pending.take() {
            if self.changed(cx) {
                self.error = cx.t("special.stale");
                return;
            }
            match outcome {
                Ok((Action::Save, study)) => {
                    if let Err(e) = super::files::save_json(cx, &study, "bikecraft-power-unit-study.json") {
                        self.error = e;
                    }
                }
                Ok((action, study)) => {
                    self.document = study["document"].clone();
                    self.configuration = study["configuration"].clone();
                    self.battery = study["battery_preset"].clone();
                    self.housing = study["housing_preset"].clone();
                    self.portable |= matches!(action, Action::Load);
                    self.calculate(cx);
                    crate::smoke::proof_result(
                        &json!({"ok":self.error.is_empty(),"configuration":self.configuration,"battery_bound":self.battery.is_object(),"housing_bound":self.housing.is_object()}),
                    );
                }
                Err(_) => {
                    self.error = cx.t("power.study.invalid");
                    crate::smoke::proof_result(&json!({"ok":false}));
                }
            }
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let context = cx.egui.clone();
        let mut open = true;
        egui::Window::new(cx.t("power.title"))
            .id(egui::Id::new(self.id()))
            .default_width(740.)
            .default_height(740.)
            .open(&mut open)
            .show(&context, |ui| {
                egui::ScrollArea::vertical().max_height(700.).auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_enabled_ui(!self.pending.busy(), |ui| self.form(ui, cx));
                    if self.pending.busy() {
                        ui.spinner();
                        context.request_repaint_after(std::time::Duration::from_millis(100));
                    }
                });
            });
        self.open &= open;
        if !self.open {
            self.pending = Pending::default();
            super::handoff::clear_study(cx.egui, "power_unit");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::Harness;
    use super::*;
    #[test]
    fn power_inputs_pose_clearance_and_parameter_edits_never_mutate_the_project() {
        let mut h = Harness::without_host();
        let before = h.project.document().clone();
        let mut area = Power::default();
        h.cx(|cx| area.show(cx));
        assert!(area.error.is_empty(), "{}", area.error);
        assert!(area.result["primitives"].as_array().unwrap().len() >= 2);
        assert!(!area.presets.is_empty());
        let first = plot(&area.result);
        assert!(!first.contains('@'));
        Renderer::new().render(&first, 1200).unwrap();
        area.configuration["rotation_deg"] = json!(30.);
        h.cx(|cx| area.calculate(cx));
        assert!(area.error.is_empty(), "{}", area.error);
        assert_ne!(first, plot(&area.result));
        assert_eq!(h.project.document(), &before);
        area.configuration["battery_mount"] = json!("rear_rack");
        h.cx(|cx| area.calculate(cx));
        assert_eq!(area.error, h.tr.t("special.power.rackError"));
        assert!(area.dirty);
        assert!(super::super::handoff::study(&h.egui, "power_unit").is_none());
        assert_eq!(h.project.document(), &before);
    }
    #[test]
    #[ignore = "Requires isolated folders and current portable power-unit study routes"]
    fn real_portable_power_study_and_library_bindings_round_trip() {
        let mut h = Harness::start();
        let before = h.project.document().clone();
        let mut area = Power::default();
        h.cx(|cx| area.show(cx));
        fn wait(h: &mut Harness, a: &mut Power) {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while a.pending.busy() {
                h.cx(|cx| a.poll(cx));
                assert!(std::time::Instant::now() < end);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(a.error.is_empty(), "{}", a.error);
        }
        for (family, key) in [("battery", "preset"), ("power_housing", "housing_preset")] {
            let preset = area.presets.iter().find(|p| p["family"] == family).unwrap().clone();
            let mut payload = json!({"study":area.envelope()});
            payload[key] = preset;
            h.cx(|cx| area.validate(cx, payload, Action::Preset));
            wait(&mut h, &mut area);
            assert!(if family == "battery" { area.battery.is_object() } else { area.housing.is_object() });
        }
        let saved = area.envelope();
        h.cx(|cx| area.show(cx));
        h.cx(|cx| area.validate(cx, json!({"study":saved}), Action::Load));
        wait(&mut h, &mut area);
        assert!(area.portable);
        assert!(area.battery.is_object());
        assert!(area.housing.is_object());
        assert_eq!(h.project.document(), &before);
        assert!(!h.project.can_undo());
        assert!(super::super::handoff::study(&h.egui, "power_unit").is_some());
        h.project.apply(json!({"reach":400.}), None).unwrap();
        h.cx(|cx| area.poll(cx));
        assert!(!h.cx(|cx| area.fresh(cx)));
        assert!(super::super::handoff::study(&h.egui, "power_unit").is_none());
    }
}
