//! Studio dimensions/notes, persisted exclusively through project.annotations.
use super::ui::{self, SvgPreview};
use crate::area::Cx;
use eframe::egui;
use serde_json::{json, Value};

const DATUMS: &[&str] = &[
    "bb",
    "head_top",
    "head_bottom",
    "seat_top",
    "seat_bend",
    "rear_axle",
    "front_axle",
    "fork_crown",
    "top_head_joint",
    "down_head_joint",
    "top_seat_joint",
    "handlebar_center",
    "saddle_reference",
];
const KINDS: &[&str] = &["aligned", "horizontal", "vertical", "angle", "inclination", "note"];

#[derive(Default)]
struct HitGeometry {
    lines: Vec<(egui::Pos2, egui::Pos2)>,
    boxes: Vec<egui::Rect>,
}
impl HitGeometry {
    fn contains(&self, p: egui::Pos2, tolerance: f32) -> bool {
        self.boxes.iter().any(|r| r.expand(tolerance).contains(p))
            || self.lines.iter().any(|(a, b)| {
                let delta = *b - *a;
                let fraction =
                    if delta.length_sq() > 0. { ((p - *a).dot(delta) / delta.length_sq()).clamp(0., 1.) } else { 0. };
                p.distance(*a + delta * fraction) <= tolerance + 1.
            })
    }
    fn read(&mut self, group: &usvg::Group, convert: impl Fn(egui::Pos2) -> egui::Pos2 + Copy) {
        for node in group.children() {
            match node {
                usvg::Node::Group(group) => self.read(group, convert),
                usvg::Node::Path(path) if path.fill().is_none() => {
                    let transform = path.abs_transform();
                    let point = |mut p: resvg::tiny_skia::Point| {
                        transform.map_point(&mut p);
                        convert(egui::pos2(p.x, p.y))
                    };
                    let (mut current, mut start) = (egui::Pos2::ZERO, egui::Pos2::ZERO);
                    for segment in path.data().segments() {
                        match segment {
                            resvg::tiny_skia::PathSegment::MoveTo(p) => {
                                current = point(p);
                                start = current;
                            }
                            resvg::tiny_skia::PathSegment::LineTo(p) => {
                                let next = point(p);
                                self.lines.push((current, next));
                                current = next;
                            }
                            resvg::tiny_skia::PathSegment::QuadTo(a, b) => {
                                let (origin, a, b) = (current, point(a), point(b));
                                for i in 1..=256 {
                                    let t = i as f32 / 256.;
                                    let next = egui::pos2(
                                        (1. - t).powi(2) * origin.x + 2. * (1. - t) * t * a.x + t * t * b.x,
                                        (1. - t).powi(2) * origin.y + 2. * (1. - t) * t * a.y + t * t * b.y,
                                    );
                                    self.lines.push((current, next));
                                    current = next;
                                }
                            }
                            resvg::tiny_skia::PathSegment::CubicTo(a, b, c) => {
                                let (origin, a, b, c) = (current, point(a), point(b), point(c));
                                for i in 1..=256 {
                                    let t = i as f32 / 256.;
                                    let s = 1. - t;
                                    let next = egui::pos2(
                                        s.powi(3) * origin.x
                                            + 3. * s * s * t * a.x
                                            + 3. * s * t * t * b.x
                                            + t.powi(3) * c.x,
                                        s.powi(3) * origin.y
                                            + 3. * s * s * t * a.y
                                            + 3. * s * t * t * b.y
                                            + t.powi(3) * c.y,
                                    );
                                    self.lines.push((current, next));
                                    current = next;
                                }
                            }
                            resvg::tiny_skia::PathSegment::Close => {
                                self.lines.push((current, start));
                                current = start;
                            }
                        }
                    }
                }
                _ => {
                    if let Some(r) = node.abs_layer_bounding_box() {
                        self.boxes.push(egui::Rect::from_two_pos(
                            convert(egui::pos2(r.x(), r.y())),
                            convert(egui::pos2(r.right(), r.bottom())),
                        ));
                    }
                }
            }
        }
    }
}

#[derive(Clone)]
struct Anchor {
    source: String,
    x: String,
    z: String,
}
impl Anchor {
    fn from(value: &Value, datum: &str) -> Self {
        Self {
            source: if value["kind"] == "point" {
                "point".into()
            } else {
                value["datum"].as_str().unwrap_or(datum).into()
            },
            x: value["x_mm"].as_f64().unwrap_or(0.).to_string(),
            z: value["z_mm"].as_f64().unwrap_or(0.).to_string(),
        }
    }
    fn value(&self) -> Value {
        if self.source == "point" {
            json!({"kind":"point","x_mm":ui::number(&self.x),"z_mm":ui::number(&self.z)})
        } else {
            json!({"kind":"datum","datum":self.source})
        }
    }
}

pub fn error_key(error: &str) -> &'static str {
    for (needle, key) in [
        ("Choose distinct annotation anchors", "annotation.errorDistinct"),
        ("Invalid anchor count or annotation offset", "annotation.errorCount"),
        ("Annotation labels must", "annotation.errorText"),
        ("Drawing coordinates must", "annotation.errorCoordinates"),
        ("at most 40 annotations", "annotation.errorLimit"),
    ] {
        if error.contains(needle) {
            return key;
        }
    }
    "annotation.errorGeneric"
}

pub struct Annotations {
    pub open: bool,
    id: String,
    kind: String,
    label: String,
    offset: String,
    anchors: [Anchor; 3],
    error: Option<&'static str>,
    picker: SvgPreview,
    pick_index: usize,
    pick_hint: String,
    hit_source: String,
    hits: Vec<(String, egui::Rect)>,
    hit_geometry: Vec<HitGeometry>,
    reset_picker: bool,
}
impl Default for Annotations {
    fn default() -> Self {
        Self {
            open: false,
            id: String::new(),
            kind: "aligned".into(),
            label: String::new(),
            offset: "55".into(),
            anchors: [
                Anchor::from(&Value::Null, "bb"),
                Anchor::from(&Value::Null, "head_top"),
                Anchor::from(&Value::Null, "seat_top"),
            ],
            error: None,
            picker: SvgPreview::default(),
            pick_index: 0,
            pick_hint: String::new(),
            hit_source: String::new(),
            hits: Vec::new(),
            hit_geometry: Vec::new(),
            reset_picker: true,
        }
    }
}
fn items(document: &Value) -> Vec<Value> {
    document.get("frame").unwrap_or(document)["drawing_annotations"].as_array().cloned().unwrap_or_default()
}

impl Annotations {
    pub fn show(&mut self, cx: &Cx, id: &str) {
        self.draft(cx, id);
        self.open = true;
        self.pick_hint.clear();
        self.reset_picker = true;
    }
    fn draft(&mut self, cx: &Cx, id: &str) {
        let item = items(cx.project.document()).into_iter().find(|v| v["id"] == id).unwrap_or(Value::Null);
        self.id = item["id"].as_str().unwrap_or_default().into();
        self.kind = item["kind"].as_str().unwrap_or("aligned").into();
        self.label = item["label"].as_str().unwrap_or_default().into();
        self.offset = item["offset_mm"].as_f64().unwrap_or(55.).to_string();
        self.anchors = std::array::from_fn(|i| Anchor::from(&item["anchors"][i], ["bb", "head_top", "seat_top"][i]));
        self.pick_index = 0;
        self.error = None;
    }
    fn count(&self) -> usize {
        if self.kind == "note" {
            1
        } else if self.kind == "angle" {
            3
        } else {
            2
        }
    }
    fn apply(&mut self, cx: &mut Cx, remove: bool) -> Result<(), String> {
        let mut next = items(cx.project.document());
        let id = if self.id.is_empty() {
            let mut i = 1;
            loop {
                let id = format!("a-native-{i}");
                if !next.iter().any(|v| v["id"] == id) {
                    break id;
                }
                i += 1;
            }
        } else {
            self.id.clone()
        };
        if remove {
            next.retain(|v| v["id"] != id);
        } else {
            let item = json!({"id":id,"kind":self.kind,"label":self.label.trim(),"offset_mm":ui::number(&self.offset),"anchors":self.anchors.iter().take(self.count()).map(Anchor::value).collect::<Vec<_>>()});
            if let Some(existing) = next.iter_mut().find(|v| v["id"] == id) {
                *existing = item;
            } else {
                next.push(item);
            }
        }
        match cx.project.edit("project.annotations", json!({"annotations":next}), None) {
            Ok(()) => {
                cx.notify(cx.t("annotation.updated"));
                self.draft(cx, if remove { "" } else { &id });
                Ok(())
            }
            Err(error) => {
                self.error = Some(error_key(&error));
                Err(error)
            }
        }
    }
    fn pick(&mut self, cx: &Cx, screen: egui::Pos2, rect: egui::Rect, view: crate::drawing::ViewBox) {
        let row = &mut self.anchors[self.pick_index];
        if row.source == "point" {
            let tr = crate::i18n::I18n::new("en");
            row.x = super::metrics::decimal(
                f64::from(view.x + (screen.x - rect.left()) / rect.width() * view.width),
                2,
                &tr,
            );
            row.z = super::metrics::decimal(
                f64::from(-(view.y + (screen.y - rect.top()) / rect.height() * view.height)),
                2,
                &tr,
            );
            self.pick_hint = cx.t("annotation.fixedUpdated");
            return;
        }
        let mut nearest = None;
        let mut distance = 16.;
        if let Some(datums) = cx.project.preview()["drawing"]["datums"].as_object() {
            for (id, point) in datums {
                let (Some(x), Some(z)) = (point[0].as_f64(), point[1].as_f64()) else { continue };
                let p = egui::pos2(
                    rect.left() + (x as f32 - view.x) / view.width * rect.width(),
                    rect.top() + (-z as f32 - view.y) / view.height * rect.height(),
                );
                let d = screen.distance(p);
                if d < distance {
                    distance = d;
                    nearest = Some(id.clone());
                }
            }
        }
        self.pick_hint = if let Some(id) = nearest {
            row.source = id.clone();
            cx.tr.f("annotation.chosen", &[("datum", &cx.t(&format!("annotation.datum.{id}")))])
        } else {
            cx.t("annotation.nearPoint")
        };
    }
    pub fn window(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if !super::availability::ordinary(cx.project.document()) {
            self.open = false;
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("documents-annotations")).show(cx.egui, |ui| {
            ui.set_width(540.);
            ui.heading(cx.t("drawing.annotations"));
            ui.label(cx.t("annotation.help"));
            egui::ScrollArea::vertical().max_height(560.).show(ui, |ui| {
                let all = items(cx.project.document());
                let mut chosen = self.id.clone();
                egui::ComboBox::from_label(cx.t("annotation.item"))
                    .selected_text(all.iter().find(|v| v["id"] == self.id).map_or_else(
                        || cx.t("annotation.new"),
                        |v| {
                            let label = v["label"].as_str().unwrap_or_default();
                            if label.trim().is_empty() {
                                cx.t(&format!("annotation.kind.{}", v["kind"].as_str().unwrap_or("aligned")))
                            } else {
                                label.into()
                            }
                        },
                    ))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut chosen, String::new(), cx.t("annotation.new"));
                        for item in &all {
                            let id = item["id"].as_str().unwrap_or_default();
                            let label = item["label"].as_str().unwrap_or_default();
                            ui.selectable_value(
                                &mut chosen,
                                id.into(),
                                if label.trim().is_empty() {
                                    cx.t(&format!("annotation.kind.{}", item["kind"].as_str().unwrap_or("aligned")))
                                } else {
                                    label.into()
                                },
                            );
                        }
                    });
                if chosen != self.id {
                    self.draft(cx, &chosen);
                }
                let choices = KINDS.iter().map(|kind| (*kind, format!("annotation.kind.{kind}"))).collect::<Vec<_>>();
                if ui::select(
                    ui,
                    cx,
                    "annotation-kind",
                    "annotation.kind",
                    &mut self.kind,
                    &choices.iter().map(|(v, k)| (*v, k.as_str())).collect::<Vec<_>>(),
                ) && ["angle", "inclination"].contains(&self.kind.as_str())
                    && !ui::number(&self.offset).is_some_and(|v| (15. ..=500.).contains(&v))
                {
                    self.offset = "55".into();
                }
                ui::field(
                    ui,
                    cx,
                    if ["angle", "inclination"].contains(&self.kind.as_str()) {
                        "annotation.arcRadius"
                    } else {
                        "annotation.offset"
                    },
                    &mut self.offset,
                );
                ui::field(ui, cx, "annotation.text", &mut self.label);
                let count = self.count();
                self.pick_index = self.pick_index.min(count - 1);
                for i in 0..count {
                    ui.push_id(i, |ui| {
                        ui.group(|ui| {
                            ui.label(cx.t(if self.kind == "angle" {
                                ["annotation.ray1", "annotation.vertex", "annotation.ray2"][i]
                            } else {
                                ["annotation.start", "annotation.end"][i]
                            }));
                            let row = &mut self.anchors[i];
                            let datums = &cx.project.preview()["drawing"]["datums"];
                            let mut choices = DATUMS
                                .iter()
                                .filter(|id| !datums[**id].is_null() || **id == row.source)
                                .map(|id| {
                                    (
                                        (*id).to_string(),
                                        if datums[*id].is_null() {
                                            cx.tr.f(
                                                "annotation.unavailable",
                                                &[("datum", &cx.t(&format!("annotation.datum.{id}")))],
                                            )
                                        } else {
                                            cx.t(&format!("annotation.datum.{id}"))
                                        },
                                    )
                                })
                                .collect::<Vec<_>>();
                            choices.push(("point".into(), cx.t("annotation.fixed")));
                            egui::ComboBox::from_label(cx.t("annotation.anchor"))
                                .selected_text(
                                    choices
                                        .iter()
                                        .find(|(id, _)| id == &row.source)
                                        .map_or_else(String::new, |(_, s)| s.clone()),
                                )
                                .show_ui(ui, |ui| {
                                    for (id, label) in choices {
                                        ui.selectable_value(&mut row.source, id, label);
                                    }
                                });
                            if row.source == "point" {
                                ui.horizontal(|ui| {
                                    ui.label("X (mm)");
                                    ui.text_edit_singleline(&mut row.x);
                                    ui.label("Z (mm)");
                                    ui.text_edit_singleline(&mut row.z);
                                });
                            }
                        });
                    });
                }
                egui::CollapsingHeader::new(cx.t("annotation.pick"))
                    .open(self.reset_picker.then_some(super::proof::panel().as_deref() == Some("annotations-picker")))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(cx.t("annotation.pickIndex"));
                            for i in 0..count {
                                ui.selectable_value(
                                    &mut self.pick_index,
                                    i,
                                    cx.t(if self.kind == "angle" {
                                        ["annotation.ray1", "annotation.vertex", "annotation.ray2"][i]
                                    } else {
                                        ["annotation.start", "annotation.end"][i]
                                    }),
                                );
                            }
                        });
                        let svg = cx.project.preview()["svg"].as_str().unwrap_or_default().to_string();
                        if let Some((response, view)) = self.picker.show(ui, &svg, 260.) {
                            if response.clicked() {
                                if let Some(point) = response.interact_pointer_pos() {
                                    self.pick(cx, point, response.rect, view);
                                }
                            }
                        }
                        ui.label(&self.pick_hint);
                    });
                if let Some(measurement) = cx.project.preview()["drawing"]["annotations"]
                    .as_array()
                    .and_then(|rows| rows.iter().find(|v| v["id"] == self.id))
                {
                    if let Some(value) = measurement["value"].as_f64() {
                        ui.label(cx.tr.f(
                            "annotation.measurement",
                            &[
                                ("value", &super::metrics::decimal(value, 2, cx.tr)),
                                ("unit", measurement["unit"].as_str().unwrap_or_default()),
                            ],
                        ));
                    } else if ["missing_datum", "degenerate"].iter().any(|status| measurement["status"] == *status) {
                        ui.label(cx.t(if measurement["status"] == "missing_datum" {
                            "annotation.missing"
                        } else {
                            "annotation.degenerate"
                        }));
                    }
                }
                if let Some(key) = self.error {
                    ui.colored_label(egui::Color32::DARK_RED, cx.t(key));
                }
            });
            ui.horizontal(|ui| {
                close = ui.button(cx.t("common.close")).clicked();
                if ui.add_enabled(!self.id.is_empty(), egui::Button::new(cx.t("annotation.remove"))).clicked() {
                    let _ = self.apply(cx, true);
                }
                if ui
                    .add_enabled(
                        !self.id.is_empty() || items(cx.project.document()).len() < 40,
                        egui::Button::new(cx.t("annotation.apply")),
                    )
                    .clicked()
                {
                    let _ = self.apply(cx, false);
                }
            });
        });
        if close || ui::close(&modal, cx) {
            self.open = false;
        }
        self.reset_picker = false;
    }

    pub fn canvas(
        &mut self,
        cx: &Cx,
        svg: &str,
        rect: egui::Rect,
        camera: crate::drawing::Camera,
        ui: &egui::Ui,
    ) -> bool {
        if self.hit_source != svg {
            self.hit_source = svg.into();
            self.hits.clear();
            self.hit_geometry.clear();
            if let Ok(xml) = usvg::roxmltree::Document::parse(svg) {
                let nodes = xml.descendants().filter(|n| n.attribute("data-annotation").is_some()).collect::<Vec<_>>();
                let mut marked = svg.to_string();
                for (i, n) in nodes.iter().enumerate().rev() {
                    marked.insert_str(n.range().start + 2, &format!(" id=\"native-annotation-{i}\" "));
                }
                let mut options = usvg::Options::default();
                options.fontdb_mut().load_system_fonts();
                if let Ok(tree) = usvg::Tree::from_str(&marked, &options) {
                    let Some(view) = crate::drawing::ViewBox::parse(svg) else { return false };
                    let scale = (tree.size().width() / view.width).min(tree.size().height() / view.height);
                    let origin = egui::vec2(
                        (tree.size().width() - view.width * scale) / 2.,
                        (tree.size().height() - view.height * scale) / 2.,
                    );
                    for (i, n) in nodes.iter().enumerate() {
                        if let Some(bounds) =
                            tree.node_by_id(&format!("native-annotation-{i}")).and_then(|n| n.abs_layer_bounding_box())
                        {
                            self.hits.push((
                                n.attribute("data-annotation").unwrap().into(),
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        (bounds.x() - origin.x) / scale + view.x,
                                        (bounds.y() - origin.y) / scale + view.y,
                                    ),
                                    egui::vec2(bounds.width() / scale, bounds.height() / scale),
                                ),
                            ));
                            let mut geometry = HitGeometry::default();
                            if let Some(usvg::Node::Group(group)) = tree.node_by_id(&format!("native-annotation-{i}")) {
                                geometry.read(group, |p| {
                                    egui::pos2((p.x - origin.x) / scale + view.x, (p.y - origin.y) / scale + view.y)
                                });
                            }
                            self.hit_geometry.push(geometry);
                        }
                    }
                }
            }
        }
        let Some(pointer) = ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p)) else { return false };
        let local = camera.to_drawing(rect.center().to_vec2().into(), rect.size().into(), pointer.to_vec2().into());
        let tolerance = 6. / camera.scale(rect.size().into());
        let hit = self
            .hits
            .iter()
            .enumerate()
            .find(|(i, (_, r))| {
                r.expand(tolerance).contains(egui::pos2(local[0], local[1]))
                    && self.hit_geometry[*i].contains(egui::pos2(local[0], local[1]), tolerance)
            })
            .map(|(_, (id, _))| id.clone());
        if let Some(id) = hit {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if ui.input(|i| i.pointer.primary_clicked()) {
                self.show(cx, &id);
            }
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagonal_dimension_whitespace_does_not_steal_frame_pointer_input() {
        super::super::testing::with_cx(|cx| {
            let mut editor = Annotations::default();
            editor.apply(cx, false).unwrap();
            editor.open = false;
            let svg = cx.project.preview()["svg"].as_str().unwrap().to_string();
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 700.));
            let camera = crate::drawing::Camera::fit(crate::drawing::ViewBox::parse(&svg).unwrap());
            let context = cx.egui.clone();
            let point = egui::pos2(40., -500.);
            let p = camera.to_screen(rect.center().to_vec2().into(), rect.size().into(), point.to_vec2().into());
            let input = egui::RawInput {
                events: vec![egui::Event::PointerMoved(egui::pos2(p[0], p[1]))],
                ..Default::default()
            };
            let mut hovered = false;
            let _ = context.run_ui(input, |ui| {
                hovered = editor.canvas(cx, &svg, rect, camera, ui);
            });
            assert!(editor.hits[0].1.contains(point));
            assert!(!hovered);
            assert!(!editor.open);
        });
    }
    #[test]
    fn forty_item_limit_allows_updates_and_refuses_new_items_atomically() {
        super::super::testing::with_cx(|cx| {
            let items=(0..40).map(|i|json!({"id":format!("a-{i}"),"kind":"note","label":format!("Note {i}"),"offset_mm":55.,"anchors":[{"kind":"datum","datum":"bb"}]})).collect::<Vec<_>>();
            cx.project.edit("project.annotations", json!({"annotations":items}), None).unwrap();
            let mut editor = Annotations::default();
            editor.show(cx, "");
            editor.kind = "note".into();
            editor.label = "New note".into();
            let before = cx.project.document().clone();
            assert!(editor.apply(cx, false).is_err());
            assert_eq!(editor.error, Some("annotation.errorLimit"));
            assert_eq!(cx.project.document(), &before);
            editor.show(cx, "a-0");
            editor.label = "Updated".into();
            editor.apply(cx, false).unwrap();
            assert_eq!(super::items(cx.project.document()).len(), 40);
        });
    }
    #[test]
    fn clicking_the_rendered_note_opens_that_item_in_the_editor() {
        super::super::testing::with_cx(|cx| {
            let mut editor = Annotations { kind: "note".into(), label: "A note".into(), ..Default::default() };
            editor.apply(cx, false).unwrap();
            let id = editor.id.clone();
            editor.open = false;
            let svg = cx.project.preview()["svg"].as_str().unwrap().to_string();
            let rect = egui::Rect::from_min_size(egui::pos2(0., 0.), egui::vec2(1000., 700.));
            let camera = crate::drawing::Camera::fit(crate::drawing::ViewBox::parse(&svg).unwrap());
            let ctx = cx.egui.clone();
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                editor.canvas(cx, &svg, rect, camera, ui);
            });
            let index = editor.hits.iter().position(|(item, _)| item == &id).unwrap();
            let hit = editor.hit_geometry[index].boxes.last().unwrap().center();
            let p = camera.to_screen(rect.center().to_vec2().into(), rect.size().into(), hit.to_vec2().into());
            let pos = egui::pos2(p[0], p[1]);
            let input = egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| {
                editor.canvas(cx, &svg, rect, camera, ui);
            });
            assert!(
                editor.open,
                "pointer={pos:?}, hit={hit:?}, bounds={rect:?}, source={:?}",
                crate::drawing::ViewBox::parse(&svg)
            );
            assert_eq!(editor.id, id);
        });
    }
    #[test]
    fn every_annotation_kind_round_trips_and_one_edit_is_one_undo_step() {
        super::super::testing::with_cx(|cx| {
            let original = cx.project.document().clone();
            let mut editor = Annotations::default();
            for kind in KINDS {
                editor.show(cx, "");
                editor.kind = (*kind).into();
                editor.label = "<test> & note".into();
                editor.apply(cx, false).unwrap();
                assert!(cx.project.preview()["drawing"]["annotations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["id"] == editor.id));
                assert!(cx.project.preview()["svg"].as_str().unwrap().contains("&lt;test&gt;"));
            }
            assert_eq!(items(cx.project.document()).len(), 6);
            super::super::testing::fixture("annotations", cx.project.document());
            editor.apply(cx, true).unwrap();
            assert_eq!(items(cx.project.document()).len(), 5);
            cx.project.undo().unwrap();
            assert_eq!(items(cx.project.document()).len(), 6);
            for _ in 0..6 {
                cx.project.undo().unwrap();
            }
            assert_eq!(cx.project.document(), &original);
        });
    }
    #[test]
    fn invalid_anchors_offsets_and_note_text_keep_the_document_unchanged() {
        super::super::testing::with_cx(|cx| {
            let original = cx.project.document().clone();
            let mut editor = Annotations::default();
            editor.anchors[1] = editor.anchors[0].clone();
            assert!(editor.apply(cx, false).is_err());
            assert_eq!(editor.error, Some("annotation.errorDistinct"));
            editor.show(cx, "");
            editor.offset = "2001".into();
            assert!(editor.apply(cx, false).is_err());
            editor.show(cx, "");
            editor.kind = "note".into();
            assert!(editor.apply(cx, false).is_err());
            assert_eq!(cx.project.document(), &original);
            assert!(!cx.project.can_undo());
        });
    }
    #[test]
    fn picker_uses_xz_rounding_and_only_snaps_within_sixteen_screen_points() {
        super::super::testing::with_cx(|cx| {
            let mut editor = Annotations::default();
            let rect = egui::Rect::from_min_size(egui::pos2(10., 20.), egui::vec2(1000., 600.));
            let view = crate::drawing::ViewBox { x: -500., y: -600., width: 1000., height: 600. };
            editor.anchors[0].source = "point".into();
            editor.pick(cx, egui::pos2(600.125, 200.125), rect, view);
            assert_eq!(editor.anchors[0].x, "90.13");
            assert_eq!(editor.anchors[0].z, "419.88");
            editor.anchors[0].source = "head_top".into();
            editor.pick(cx, egui::pos2(510., 620.), rect, view);
            assert_eq!(editor.anchors[0].source, "bb");
            editor.pick(cx, egui::pos2(1000., 100.), rect, view);
            assert_eq!(editor.pick_hint, cx.t("annotation.nearPoint"));
        });
    }
}
