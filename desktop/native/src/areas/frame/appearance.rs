//! Frame paint, text decals and inert normalized vector logos from Studio.
use super::{
    construction as c,
    form::{self, Field},
    miter_model,
};
use crate::area::{Area, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};

const PARTS: [&str; 8] =
    ["top_tube", "down_tube", "seat_tube", "head_tube", "seat_stays", "chain_stays", "bb_shell", "fork"];
const MAIN: [Field; 2] = [
    Field("station_pct", "appearance.station_pct", 0.0, 100.0, false),
    Field("size_mm", "appearance.size_mm", 4.0, 120.0, false),
];
const POSITION: [Field; 2] = [
    Field("offset_mm", "appearance.offset_mm", -60.0, 60.0, false),
    Field("rotation_deg", "appearance.rotation_deg", -180.0, 180.0, false),
];
#[derive(Clone, PartialEq)]
struct Colour {
    enabled: bool,
    value: [u8; 3],
}
#[derive(Clone, PartialEq)]
struct Draft {
    base: Colour,
    colours: [Colour; 8],
    marks: Vec<Value>,
}
fn rgb(hex: &str) -> Option<[u8; 3]> {
    if hex.len() != 7 || !hex.starts_with('#') || !hex.is_ascii() {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[1..3], 16).ok()?,
        u8::from_str_radix(&hex[3..5], 16).ok()?,
        u8::from_str_radix(&hex[5..7], 16).ok()?,
    ])
}
fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}
fn logo(bytes: &[u8]) -> Result<Value, &'static str> {
    let key = "appearance.invalidLogo";
    if bytes.len() > 64 * 1024 {
        return Err(key);
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| key)?;
    let polygons = value["polygons"].as_array().ok_or(key)?;
    if !(1..=24).contains(&polygons.len())
        || polygons.iter().any(|polygon| {
            !polygon.as_array().is_some_and(|p| {
                (3..=64).contains(&p.len())
                    && p.iter().all(|point| {
                        point.as_array().is_some_and(|p| {
                            p.len() == 2 && p.iter().all(|n| n.as_f64().is_some_and(|n| c::bounded(n, -0.5, 0.5)))
                        })
                    })
            })
        })
    {
        return Err(key);
    }
    Ok(json!({"kind":"vector","polygons":polygons}))
}
impl Draft {
    fn read(look: &Value) -> Self {
        let base = look["base"].as_str().unwrap_or("#375d49");
        Self {
            base: Colour { enabled: look["base"].is_string(), value: rgb(base).unwrap_or([55, 93, 73]) },
            colours: PARTS.map(|part| Colour {
                enabled: look["colors"][part].is_string(),
                value: rgb(look["colors"][part].as_str().unwrap_or_else(|| look["base"].as_str().unwrap_or("#24392d")))
                    .unwrap_or([36, 57, 45]),
            }),
            marks: look["marks"].as_array().cloned().unwrap_or_default(),
        }
    }
    fn add(&mut self, art: Value) {
        if self.marks.len() >= 12 {
            return;
        }
        let Some(id) = (1..=12).map(|i| format!("decal-{i}")).find(|id| !self.marks.iter().any(|m| m["id"] == *id))
        else {
            return;
        };
        let logo = art["kind"] == "vector";
        self.marks.push(json!({"id":id,"tube":if logo{"head_tube"}else{"down_tube"},"station_pct":50.0,"offset_mm":0.0,"size_mm":if logo{16.0}else{20.0},"rotation_deg":0.0,"color":"#ffffff","art":art}));
    }
    fn value(&self) -> Result<Value, &'static str> {
        if self.marks.len() > 12 {
            return Err("geometry.invalid");
        }
        for mark in &self.marks {
            form::validate(mark, &MAIN)?;
            form::validate(mark, &POSITION)?;
            if mark["art"]["kind"] == "text"
                && mark["art"]["text"].as_str().is_none_or(|text| text.is_empty() || text.encode_utf16().count() > 40)
            {
                return Err("geometry.invalid");
            }
        }
        let colors = PARTS
            .iter()
            .zip(&self.colours)
            .filter(|(_, colour)| colour.enabled)
            .map(|(part, colour)| ((*part).to_string(), json!(hex(colour.value))))
            .collect::<serde_json::Map<_, _>>();
        let mut value = json!({"colors":colors,"marks":self.marks});
        if self.base.enabled {
            value["base"] = json!(hex(self.base.value));
        }
        Ok(value)
    }
}
#[derive(Default)]
pub struct Appearance {
    draft: Option<Draft>,
    error: String,
    marks_open: Option<bool>,
    colours_open: Option<bool>,
    screenshot_checked: bool,
}
impl Appearance {
    fn open(&mut self, cx: &Cx) {
        if !miter_model::ordinary(cx.project) {
            return;
        }
        let look = &c::frame(cx.project.document())["appearance"];
        self.draft = Some(Draft::read(look));
        self.marks_open = Some(look["marks"].as_array().is_some_and(|m| !m.is_empty()));
        self.colours_open = Some(false);
        self.error.clear();
    }
}
impl Area for Appearance {
    fn id(&self) -> &'static str {
        "frame-appearance"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.add_enabled(miter_model::ordinary(cx.project), egui::Button::new(cx.t("appearance.title"))).clicked() {
            self.open(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if matches!(request,Request::Open(id) if id=="frame-appearance") {
            self.open(cx);
            true
        } else {
            false
        }
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.draft = None;
        self.error.clear();
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.screenshot_checked && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.screenshot_checked = true;
            if std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() == Ok("appearance") {
                self.open(cx);
            }
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        let Some(draft) = &mut self.draft else { return };
        let before = draft.clone();
        let marks_open = self.marks_open.take();
        let colours_open = self.colours_open.take();
        let tr = cx.tr;
        let (mut apply, mut cancel, mut import) = (false, false, false);
        let response = egui::Modal::new(egui::Id::new("frame-appearance")).show(cx.egui, |ui| {
            ui.set_width(660.0);
            ui.heading(tr.t("appearance.title"));
            ui.label(tr.t("appearance.help"));
            egui::ScrollArea::vertical().max_height(590.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut draft.base.enabled, tr.t("appearance.frameColour"));
                    ui.add_enabled_ui(draft.base.enabled, |ui| {
                        ui.color_edit_button_srgb(&mut draft.base.value).on_hover_text(tr.t("appearance.baseColour"));
                    });
                });
                egui::CollapsingHeader::new(tr.t("appearance.partColours")).open(colours_open).show(ui, |ui| {
                    for (part, colour) in PARTS.into_iter().zip(&mut draft.colours) {
                        ui.push_id(part, |ui| {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut colour.enabled, tr.t(&format!("appearance.{part}")));
                                ui.add_enabled_ui(colour.enabled, |ui| {
                                    ui.color_edit_button_srgb(&mut colour.value).on_hover_text(
                                        tr.f(
                                            "appearance.partColour",
                                            &[("part", &tr.t(&format!("appearance.{part}")))],
                                        ),
                                    );
                                });
                            });
                        });
                    }
                });
                egui::CollapsingHeader::new(tr.t("appearance.marks")).open(marks_open).show(ui, |ui| {
                    let mut remove = None;
                    for (index, mark) in draft.marks.iter_mut().enumerate() {
                        let id = mark["id"].as_str().unwrap_or_default().to_string();
                        ui.push_id(&id, |ui| {
                            ui.group(|ui| {
                                let text = mark["art"]["kind"] == "text";
                                ui.strong(tr.f(
                                    if text { "appearance.textLegend" } else { "appearance.logoLegend" },
                                    &[("id", &id)],
                                ));
                                if text {
                                    ui.label(tr.t("appearance.decalText"));
                                    let mut value = mark["art"]["text"].as_str().unwrap_or_default().to_string();
                                    if ui.add(egui::TextEdit::singleline(&mut value).char_limit(40)).changed() {
                                        self.error.clear();
                                    }
                                    mark["art"]["text"] = json!(value);
                                }
                                form::choice(
                                    ui,
                                    tr,
                                    mark,
                                    "tube",
                                    "appearance.tube",
                                    &[
                                        ("top_tube", "appearance.top_tube"),
                                        ("down_tube", "appearance.down_tube"),
                                        ("seat_tube", "appearance.seat_tube"),
                                        ("head_tube", "appearance.head_tube"),
                                    ],
                                );
                                ui.horizontal(|ui| {
                                    ui.label(tr.t("appearance.decalColour"));
                                    let mut colour =
                                        rgb(mark["color"].as_str().unwrap_or("#ffffff")).unwrap_or([255; 3]);
                                    ui.color_edit_button_srgb(&mut colour);
                                    mark["color"] = json!(hex(colour));
                                });
                                form::fields(ui, tr, mark, &MAIN);
                                egui::CollapsingHeader::new(tr.t("appearance.rotation"))
                                    .show(ui, |ui| form::fields(ui, tr, mark, &POSITION));
                                if ui.button(tr.t("appearance.remove")).clicked() {
                                    remove = Some(index);
                                }
                            });
                        });
                    }
                    if let Some(index) = remove {
                        draft.marks.remove(index);
                        self.error.clear();
                    }
                    let available = draft.marks.len() < 12;
                    if ui.add_enabled(available, egui::Button::new(tr.t("appearance.addText"))).clicked() {
                        draft.add(json!({"kind":"text","text":"BikeCraft"}));
                        self.error.clear();
                    }
                    import = ui.add_enabled(available, egui::Button::new(tr.t("appearance.import"))).clicked();
                });
            });
            c::message(ui, &self.error);
            ui.horizontal(|ui| {
                cancel = ui.button(tr.t("common.cancel")).clicked();
                apply = ui.button(tr.t("appearance.apply")).clicked();
            });
        });
        if *draft != before {
            self.error.clear();
        }
        if import {
            if let Some(path) = rfd::FileDialog::new().add_filter(tr.t("appearance.import"), &["json"]).pick_file() {
                let result = std::fs::metadata(&path)
                    .map_err(|_| "appearance.invalidLogo")
                    .and_then(|m| if m.len() > 64 * 1024 { Err("appearance.invalidLogo") } else { Ok(()) })
                    .and_then(|()| std::fs::read(path).map_err(|_| "appearance.invalidLogo"))
                    .and_then(|data| logo(&data));
                match result {
                    Ok(art) => {
                        draft.add(art);
                        self.error.clear();
                    }
                    Err(key) => self.error = tr.t(key),
                }
            }
        }
        if apply {
            match draft
                .value()
                .map_err(|key| tr.t(key))
                .and_then(|appearance| cx.project.edit("project.appearance", json!({"appearance":appearance}), None))
            {
                Ok(()) => {
                    self.draft = None;
                    cx.notify(tr.t("appearance.saved"));
                }
                Err(error) => {
                    self.error = error;
                    self.marks_open = Some(true);
                }
            }
        } else if cancel || c::cancelled(&response) {
            self.draft = None;
            self.error.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;
    #[test]
    fn paint_text_and_vector_art_are_one_undoable_assembly_edit() {
        let mut p = road();
        p.edit("assembly.front_end", json!({}), None).unwrap();
        let before = p.document().clone();
        let mut draft = Draft::read(&Value::Null);
        draft.base.enabled = true;
        draft.base.value = [17, 34, 51];
        draft.colours[0] = Colour { enabled: true, value: [68, 85, 102] };
        draft.add(json!({"kind":"text","text":"A & <B>"}));
        draft.add(logo(br#"{"polygons":[[[-0.5,-0.5],[0.5,-0.5],[0,0.5]]]}"#).unwrap());
        assert_eq!(draft.marks[0]["tube"], "down_tube");
        assert_eq!(draft.marks[1]["tube"], "head_tube");
        p.edit("project.appearance", json!({"appearance":draft.value().unwrap()}), None).unwrap();
        assert_eq!(p.document()["front_end"], before["front_end"]);
        let look = &c::frame(p.document())["appearance"];
        assert_eq!(look["base"], "#112233");
        assert_eq!(look["colors"]["top_tube"], "#445566");
        assert_eq!(look["marks"].as_array().unwrap().len(), 2);
        let svg = p.preview()["svg"].as_str().unwrap();
        assert!(svg.contains("#112233") && svg.contains("#445566"));
        assert!(svg.contains("A &amp; &lt;B&gt;"));
        let path = std::path::PathBuf::from(
            std::env::var_os("BIKECRAFT_FRAME_FIXTURES").unwrap_or_else(|| std::env::temp_dir().into_os_string()),
        )
        .join("appearance.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        p.save(&path).unwrap();
        let mut opened = road();
        opened.open(&path).unwrap();
        assert_eq!(opened.document(), p.document());
        p.undo().unwrap();
        assert_eq!(p.document(), &before);
    }
    #[test]
    fn artwork_limits_logo_bounds_and_empty_paint_follow_studio() {
        let mut d = Draft::read(&Value::Null);
        for _ in 0..13 {
            d.add(json!({"kind":"text","text":"BikeCraft"}));
        }
        assert_eq!(d.marks.len(), 12);
        d.marks.remove(2);
        d.add(json!({"kind":"text","text":"BikeCraft"}));
        assert_eq!(d.marks.last().unwrap()["id"], "decal-3");
        d.marks[0]["station_pct"] = json!(101);
        assert!(d.value().is_err());
        d.marks[0]["station_pct"] = json!(50);
        d.marks[0]["art"]["text"] = json!("😀".repeat(21));
        assert!(d.value().is_err());
        for invalid in [b"[]".as_slice(), br#"{"polygons":[]}"#, br#"{"polygons":[[[0,0],[0.6,0],[0,0.1]]]}"#] {
            assert_eq!(logo(invalid).unwrap_err(), "appearance.invalidLogo");
        }
        assert!(logo(&vec![b' '; 64 * 1024 + 1]).is_err());
        let mut p = road();
        p.edit("project.appearance", json!({"appearance":{"base":"#AABBCC"}}), None).unwrap();
        assert_eq!(p.document()["appearance"]["base"], "#aabbcc");
        p.edit("project.appearance", json!({"appearance":Draft::read(&Value::Null).value().unwrap()}), None).unwrap();
        assert!(p.document().get("appearance").is_none());
    }
}
