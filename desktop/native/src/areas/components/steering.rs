//! All three Studio steering studies: toe, front end and declared hands/levers.
use super::{
    analysis_ui::{self as a, Query, Scene},
    animation, controls, ordinary_tools, study_ui as s,
};
use crate::area::{Area, Bar, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
#[derive(Clone, Default)]
struct Mounted {
    hand: String,
    lever: bool,
    fields: BTreeMap<String, String>,
}
fn mounted_payload(document: &Value, sides: &[Mounted; 2]) -> Result<Value, &'static str> {
    if !document["front_end"].is_object() {
        return Err("steering.mountedNeedCockpit");
    }
    let mut out = serde_json::Map::new();
    for (side, v) in ["left", "right"].into_iter().zip(sides) {
        let mut model = serde_json::Map::new();
        if !v.hand.trim().is_empty() {
            let r = v
                .hand
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| (5. ..=100.).contains(n))
                .ok_or("steering.handRadiusError")?;
            model.insert("hand_radius_mm".into(), json!(r));
        }
        if v.lever {
            let radius = v
                .fields
                .get("radius")
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|r| (1. ..=50.).contains(r))
                .ok_or("steering.leverRadiusError")?;
            let mut ends = [[0.; 3]; 2];
            for (e, prefix) in ["start", "end"].into_iter().enumerate() {
                for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                    ends[e][i] = v
                        .fields
                        .get(&format!("{prefix}{axis}"))
                        .and_then(|s| s.parse::<f64>().ok())
                        .filter(|v| (-250. ..=250.).contains(v))
                        .ok_or("steering.leverOffsetError")?;
                }
            }
            let length = (0..3).map(|i| (ends[0][i] - ends[1][i]).powi(2)).sum::<f64>().sqrt();
            if !(1. ..=250.).contains(&length) {
                return Err("steering.leverLengthError");
            }
            model.insert("lever".into(), json!({"start_offset_mm":ends[0],"end_offset_mm":ends[1],"radius_mm":radius}));
        }
        if !model.is_empty() {
            out.insert(side.into(), Value::Object(model));
        }
    }
    if out.is_empty() {
        return Err("steering.mountedNeedShapes");
    }
    out.insert("include_frame_tubes".into(), json!(true));
    out.insert("include_frame_bag".into(), json!(true));
    out.insert("include_frame_pump".into(), json!(true));
    Ok(Value::Object(out))
}
pub(super) fn clearance(cx: &Cx, row: &Value) -> String {
    s::text(
        cx,
        "steering.range",
        &[
            ("state", cx.t(&format!("steering.state.{}", row["status"].as_str().unwrap_or("indeterminate")))),
            ("lower", controls::number(&row["lower_mm"], cx.tr)),
            ("upper", controls::number(&row["upper_mm"], cx.tr)),
        ],
    )
}
fn part(cx: &Cx, id: &str, mounted: bool) -> String {
    if !mounted {
        return cx.t(&format!("steering.part.{id}"));
    }
    let (moving, fixed) = id.split_once(':').unwrap_or((id, ""));
    let label = cx.t(&format!("steering.part.{moving}"));
    if let Some(id) = fixed.strip_suffix("_bottle") {
        s::text(cx, "steering.mountedPair", &[("part", label), ("id", id.into())])
    } else {
        let fixed =
            if fixed == "frame_bag" { cx.t("cargo.bag.title") } else { cx.t(&format!("steering.fixed.{fixed}")) };
        format!("{label} · {fixed}")
    }
}
#[derive(Default)]
pub(super) struct Steering {
    open: bool,
    capture: bool,
    snapshot: Value,
    mode: String,
    angle: f64,
    step: f64,
    mounted: [Mounted; 2],
    report: Option<Value>,
    query: Query,
    ticket: u64,
    active: u64,
    due: Option<Instant>,
    sweep: bool,
    error: Option<String>,
    gif: animation::Export,
    settings: Option<animation::Settings>,
    from: f64,
    to: f64,
}
impl Steering {
    fn open(&mut self, cx: &Cx) {
        self.open = true;
        self.snapshot = cx.project.document().clone();
        if self.mode.is_empty() {
            self.mode = "toe".into();
            self.step = 5.;
            self.from = -30.;
            self.to = 30.;
            self.settings = Some(animation::Settings::steering());
        }
        if missing_down(&self.snapshot) && self.mode == "front" {
            self.mode = "toe".into();
        }
        self.angle = 0.;
        self.report = None;
        self.gif.discard();
        self.schedule(false);
        if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.due = None;
            match self.payload(cx).and_then(|payload| cx.project.query("project.steering", payload)) {
                Ok(r) => self.report = Some(r),
                Err(e) => self.error = Some(e),
            }
        }
    }
    fn limit(&self) -> f64 {
        if self.mode == "front" {
            110.
        } else {
            70.
        }
    }
    fn schedule(&mut self, sweep: bool) {
        self.ticket += 1;
        self.sweep = sweep;
        self.due = Some(Instant::now() + if sweep { Duration::ZERO } else { Duration::from_millis(90) });
        self.error = None;
    }
    fn payload(&self, cx: &Cx) -> Result<Value, String> {
        let limit = self.limit();
        if !(-limit..=limit).contains(&self.angle) {
            return Err(s::text(cx, "steering.angleError", &[("limit", limit.to_string())]));
        }
        if self.sweep && !(1. ..=35.).contains(&self.step) {
            return Err(cx.t("steering.stepError"));
        }
        let mut payload = json!({"document":self.snapshot,"analysis":self.mode,"angle_deg":self.angle});
        if self.sweep {
            payload["step_deg"] = json!(self.step);
        }
        if self.mode == "mounted" {
            payload["mounted_clearance"] = mounted_payload(&self.snapshot, &self.mounted).map_err(|key| cx.t(key))?;
        }
        Ok(payload)
    }
    fn poll_query(&mut self, cx: &Cx) {
        if let Some(result) = self.query.take() {
            if self.active == self.ticket && self.open {
                match result {
                    Ok(r) => {
                        self.report = Some(r);
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
        if self.open && self.due.is_some_and(|t| t <= Instant::now()) && !self.query.busy() {
            self.due = None;
            match self.payload(cx) {
                Ok(p) => {
                    self.active = self.ticket;
                    self.query.start(cx.egui, "project.steering", p);
                }
                Err(e) => self.error = Some(e),
            }
        }
        if self.due.is_some() {
            cx.egui.request_repaint_after(Duration::from_millis(90));
        }
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let busy = self.gif.busy();
        ui.add_enabled_ui(!busy,|ui|{
            let before=self.mode.clone();
let options=[("toe",cx.t("steering.toe")),("front",cx.t("steering.front")),("mounted",cx.t("steering.mounted"))];ui.label(cx.t("steering.analysis"));egui::ComboBox::from_id_salt("components.steering.mode").selected_text(cx.t(&format!("steering.{}",self.mode))).show_ui(ui,|ui|{for(id,label)in options{let r=ui.add_enabled(!(id=="front"&&missing_down(&self.snapshot)),egui::Button::new(label).selected(self.mode==id));
if r.clicked(){self.mode=id.into();ui.close();}}});
            if before!=self.mode{if self.angle.abs()>self.limit(){self.angle=0.;}
if self.from.abs()>self.limit(){self.from= -30.;}
if self.to.abs()>self.limit(){self.to=30.;}self.report=None;self.gif.discard();self.schedule(false);}
            if missing_down(&self.snapshot){ui.weak(cx.t("topology.requiresDown"));}ui.weak(cx.t(&format!("steering.{}Help",self.mode)));
            if self.mode=="mounted"{let mut changed=false;ui.collapsing(cx.t("steering.mountedInputs"),|ui|{ui.weak(cx.t("steering.mountedInputHelp"));ui.weak(cx.t("steering.leverHelp"));for(i,side)in["left","right"].into_iter().enumerate(){ui.push_id(side,|ui|{let v=&mut self.mounted[i];ui.strong(cx.t(&format!("steering.mounted.{side}")));changed|=s::input(ui,&cx.t("steering.handRadius"),&mut v.hand).changed();changed|=ui.checkbox(&mut v.lever,cx.t("steering.includeLever")).changed();
if v.lever{changed|=s::input(ui,&cx.t("steering.leverRadius"),v.fields.entry("radius".into()).or_default()).changed();for prefix in["start","end"]{for axis in["X","Y","Z"]{let id=format!("{prefix}{axis}");changed|=s::input(ui,&cx.t(&format!("steering.{id}")),v.fields.entry(id).or_default()).changed();}}}});}});
if changed{self.report=None;self.schedule(false);}}
            let limit=self.limit();
let mut changed=a::number(ui,&cx.t("steering.angle"),&mut self.angle,-limit..=limit);changed|=ui.add(egui::Slider::new(&mut self.angle,-limit..=limit).text(cx.t("steering.slider"))).changed();
if changed{self.schedule(false);}
if a::number(ui,&cx.t("steering.step"),&mut self.step,1. ..=35.){if let Some(r)=self.report.as_mut(){r.as_object_mut().unwrap().remove("sweep");}}
            if self.query.busy()||self.due.is_some(){ui.spinner();ui.label(cx.t(if self.sweep{"steering.sweeping"}else{"analysis.calculatingPose"}));}
            if let Some(r)=self.report.clone(){let mounted=self.mode=="mounted";
let rows=if mounted{&r["mounted_clearances"]}else if self.mode=="front"{&r["front_clearances"]}else{&r["feet"]};
                if !mounted{steering_scene(&r).draw(ui,None,300.);ui.weak(cx.t(&format!("steering.{}Legend",self.mode)));}for(id,row)in rows.as_object().into_iter().flatten(){ui.label(s::text(cx,"steering.poseRow",&[("part",part(cx,id,mounted)),("range",clearance(cx,row))]));}
                if self.mode=="toe"&&rows.as_object().is_none_or(|m|m.is_empty()){ui.weak(cx.t("steering.needShoes"));
if ui.button(cx.t("steering.configureShoes")).clicked(){self.open=false;cx.request(Request::Open("shoes".into()));}}
                if self.mode=="front"&&r["front_clearances"]["crown_to_tire"].is_null(){ui.weak(cx.t("steering.noCrown"));}
if r["down_tube_basis"]=="bounded_profile_envelope"{ui.weak(cx.t("steering.profile"));}
                if let Some(sweep)=r.get("sweep"){let samples=sweep["samples"].as_array().map_or(0,Vec::len);
if samples>0{ui.label(s::text(cx,"steering.samples",&[("count",samples.to_string()),("limit",limit.to_string()),("step",controls::number(&sweep["step_deg"],cx.tr))]));
let rows=&sweep[if mounted{"mounted_clearances"}else if self.mode=="front"{"front_clearances"}else{"feet"}];for(id,row)in rows.as_object().into_iter().flatten(){ui.label(s::text(cx,"steering.sweepRow",&[("part",part(cx,id,mounted)),("range",clearance(cx,row))]));
if ui.button(s::text(cx,"steering.worst",&[("angle",controls::number(&row["worst_sample_deg"],cx.tr))])).clicked(){self.angle=row["worst_sample_deg"].as_f64().unwrap();self.schedule(false);}}}}
                ui.label(s::text(cx,"analysis.pose",&[("angle",controls::number(&r["angle_deg"],cx.tr))]));
if mounted&&!rows.as_object().into_iter().flat_map(|m|m.values()).any(|row|row["fixed_id"].as_str().is_some_and(|id|id.ends_with("_bottle"))){ui.weak(cx.t("steering.mountedNoBottles"));}
            }
            ui.weak(cx.t(&format!("steering.{}Scope",self.mode)));s::error(ui,&self.error);
if self.error.is_some()&&ui.button(cx.t("analysis.retry")).clicked(){self.schedule(self.sweep);}
            if self.mode!="mounted"{ui.collapsing(cx.t("steering.gif"),|ui|{ui.weak(cx.t("steering.gifHelp"));a::number(ui,&cx.t("steering.gifFrom"),&mut self.from,-limit..=limit);a::number(ui,&cx.t("steering.gifTo"),&mut self.to,-limit..=limit);
if let Some(settings)=self.settings.as_mut(){settings.controls(ui,cx,false);}
if ui.button(cx.t("steering.download")).clicked(){self.query.discard();self.due=None;self.gif.start(cx,false,json!({"document":self.snapshot,"analysis":self.mode,"language":cx.project.drawing_language(),"from_deg":self.from,"to_deg":self.to}),self.settings.clone().unwrap());}});}
            ui.horizontal(|ui|{if ui.add_enabled(!self.query.busy(),egui::Button::new(cx.t("steering.sweep"))).clicked(){self.schedule(true);}
if ui.button(cx.t("common.close")).clicked(){self.open=false;}});
        });
        if busy {
            ui.spinner();
            ui.label(cx.t("steering.gifEncoding"));
        }
        s::error(ui, &self.gif.error);
        if self.gif.ready {
            ui.label(cx.t("steering.gifReady"));
        }
    }
}
fn missing_down(doc: &Value) -> bool {
    let frame = doc.get("frame").unwrap_or(doc);
    frame["geometry"]["topology"]["omit_down_tube"] == true
}
fn steering_scene(r: &Value) -> Scene {
    let mut scene = Scene::default();
    let front = r["front_vertices_mm"].is_object();
    for (name, vertices) in std::iter::once(("tire", &r["tire_vertices_mm"])).chain(
        r[if front { "front_vertices_mm" } else { "shoe_vertices_mm" }]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.as_str(), v)),
    ) {
        let points =
            vertices.as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()?, -p[1].as_f64()?])).collect();
        scene.polygon(
            s::hull(points),
            if name == "tire" {
                a::BIKE
            } else if name == "crown" {
                a::BLUE
            } else {
                a::BROWN
            },
        );
    }
    if let (Some(c), Some(ax)) = (a::point(&r["fork_crown_mm"]), a::point(&r["front_axle_mm"])) {
        scene.path(vec![[c[0], -c[1]], [ax[0], -ax[1]]], a::BIKE, 2.);
    }
    for row in r[if front { "front_clearances" } else { "feet" }].as_object().into_iter().flatten().map(|(_, v)| v) {
        if let Some(p) = a::point(&row["witness_mm"]) {
            scene.circle([p[0], -p[1]], 4., a::RED, true);
        }
    }
    scene
}
impl Area for Steering {
    fn id(&self) -> &'static str {
        "steering"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Cockpit]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.add_enabled(ordinary_tools(cx.project.document()), egui::Button::new(cx.t("steering.title"))).clicked() {
            self.open(cx);
        }
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Drawing {
            self.panel(Panel::Cockpit, ui, cx);
        }
    }
    fn handle(&mut self, r: &Request, cx: &mut Cx) -> bool {
        if matches!(r,Request::Open(id)if id=="steering") {
            if ordinary_tools(cx.project.document()) {
                self.open(cx);
            } else {
                cx.fail(cx.t("special.catalog.active"));
            }
            true
        } else {
            false
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        let mut open = self.open;
        egui::Window::new(cx.t("steering.title"))
            .id(egui::Id::new("components.steering"))
            .open(&mut open)
            .default_size([820., 690.])
            .show(cx.egui, |ui| {
                egui::ScrollArea::vertical().max_height(720.).show(ui, |ui| self.content(ui, cx));
            });
        self.open &= open;
        if !self.open {
            self.query.discard();
            self.due = None;
            self.gif.discard();
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.capture {
            self.capture = true;
            if std::env::var("BIKECRAFT_COMPONENTS_STUDY").as_deref() == Ok("steering") {
                self.open(cx);
            }
        }
        self.poll_query(cx);
        if self.open {
            self.gif.poll("sterzo-bikecraft.gif");
        }
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        *self = Self { capture: true, ..Self::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::{complete, wait, Harness};
    #[test]
    fn all_three_core_studies_and_real_sweep_button_leave_project_and_history_unchanged() {
        let mut h = complete();
        let before = h.project.document().clone();
        let revision = h.project.revision();
        let mut study = Steering::default();
        h.with(|cx| study.open(cx));
        study.due = None;
        for mode in ["toe", "front", "mounted"] {
            study.mode = mode.into();
            study.step = 35.;
            study.sweep = true;
            study.mounted[0].hand = "35".into();
            let payload = h.with(|cx| study.payload(cx)).unwrap();
            let report = h.project.query("project.steering", payload).unwrap();
            assert!(report["sweep"]["samples"].as_array().unwrap().len() >= 5);
            assert!(report[if mode == "mounted" {
                "mounted_clearances"
            } else if mode == "front" {
                "front_clearances"
            } else {
                "feet"
            }]
            .is_object());
            h.evidence(&format!("steering-{mode}"), &report);
            study.report = Some(report);
            let out = h.frame(Vec::new(), |ui, cx| study.content(ui, cx));
            assert!(!Harness::texts(&out).is_empty());
        }
        study.mode = "toe".into();
        study.report = None;
        study.step = 35.;
        study.due = None;
        let label = h.tr.t("steering.sweep");
        h.click(&label, |ui, cx| study.content(ui, cx));
        assert!(study.sweep);
        h.with(|cx| study.poll_query(cx));
        let report = wait(&mut study.query).unwrap();
        assert!(report["sweep"].is_object());
        assert_eq!(&before, h.project.document());
        assert_eq!(revision, h.project.revision());
        h.evidence("study-bike", &before);
        h.with(|cx| study.project_replaced(cx));
        assert!(!study.open && !study.query.busy() && study.report.is_none() && study.snapshot.is_null());
    }
    #[test]
    fn mounted_shapes_validate_every_boundary_and_never_supply_guessed_dimensions() {
        let mut h = complete();
        let document = h.project.document().clone();
        let mut sides = [Mounted::default(), Mounted::default()];
        assert_eq!(mounted_payload(&document, &sides), Err("steering.mountedNeedShapes"));
        sides[0].hand = "NaN".into();
        assert_eq!(mounted_payload(&document, &sides), Err("steering.handRadiusError"));
        sides[0].hand = "5".into();
        sides[0].lever = true;
        assert_eq!(mounted_payload(&document, &sides), Err("steering.leverRadiusError"));
        sides[0].fields.insert("radius".into(), "1".into());
        assert_eq!(mounted_payload(&document, &sides), Err("steering.leverOffsetError"));
        for prefix in ["start", "end"] {
            for axis in ["X", "Y", "Z"] {
                sides[0].fields.insert(format!("{prefix}{axis}"), "0".into());
            }
        }
        assert_eq!(mounted_payload(&document, &sides), Err("steering.leverLengthError"));
        sides[0].fields.insert("endX".into(), "250".into());
        let payload = mounted_payload(&document, &sides).unwrap();
        assert_eq!(payload["left"]["lever"]["end_offset_mm"], json!([250., 0., 0.]));
        assert!(payload.get("right").is_none());
        assert_eq!(payload["include_frame_pump"], true);
        h.project
            .edit(
                "project.geometry",
                json!({"front_end_changes":{"suspension":{"travel_mm":80,"compression_mm":20}}}),
                None,
            )
            .unwrap();
    }
    #[test]
    fn study_texts_and_clearance_bases_render_in_all_six_languages() {
        let mut h = complete();
        let mut study = Steering::default();
        h.with(|cx| study.open(cx));
        study.due = None;
        study.query.discard();
        study.mode = "front".into();
        study.report = Some(
            h.project
                .query("project.steering", json!({"document":h.project.document(),"analysis":"front","angle_deg":15}))
                .unwrap(),
        );
        for (lang, _) in crate::i18n::LANGUAGES {
            h.tr = crate::i18n::I18n::new(lang);
            let out = h.frame(Vec::new(), |ui, cx| study.content(ui, cx));
            let texts = Harness::texts(&out);
            assert!(texts.iter().any(|(t, _)| t == &h.tr.t("steering.frontHelp")));
            assert!(texts.iter().any(|(t, _)| t.contains(&h.tr.t("steering.part.tire_to_down_tube"))))
        }
    }
}
