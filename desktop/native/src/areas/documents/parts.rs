//! Studio visibility profiles are local presentation state, never project edits.
use std::collections::{BTreeMap, BTreeSet};

use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use usvg::roxmltree::Node;

use crate::area::Cx;
use crate::project::View;

struct Part {
    id: &'static str,
    group: &'static str,
    selectors: &'static [(&'static str, &'static str)],
}

macro_rules! part {
    ($group:literal, $id:literal, $( $attr:literal $(= $value:literal)? ),+ ) => {
        Part { id: $id, group: $group, selectors: &[$(($attr, part!(@value $($value)?))),+] }
    };
    (@value $value:literal) => { $value };
    (@value) => { "" };
}

const PARTS: &[Part] = &[
    part!("frame", "top-tube", "data-tube" = "top_tube", "data-artwork-tube" = "top_tube"),
    part!("frame", "down-tube", "data-tube" = "down_tube", "data-artwork-tube" = "down_tube"),
    part!("frame", "seat-tube", "data-tube" = "seat_tube", "data-artwork-tube" = "seat_tube"),
    part!("frame", "head-tube", "data-view-part" = "head_tube", "data-artwork-tube" = "head_tube"),
    part!("frame", "bb-shell", "data-view-part" = "bb_shell"),
    part!("frame", "seat-stays", "data-view-part" = "seat_stays"),
    part!("frame", "chain-stays", "data-view-part" = "chain_stays"),
    part!("frame", "seat-left", "data-rear-part" = "seat_left"),
    part!("frame", "seat-drive", "data-rear-part" = "seat_drive"),
    part!("frame", "chain-left", "data-rear-part" = "chain_left"),
    part!("frame", "chain-drive", "data-rear-part" = "chain_drive"),
    part!("frame", "dropout-left", "data-rear-part" = "dropout_left"),
    part!("frame", "dropout-drive", "data-rear-part" = "dropout_drive"),
    part!("frame", "bridges", "data-rear-part" = "seat_bridge", "data-rear-part" = "chain_bridge"),
    part!("frame", "extra-tubes", "data-extra-tube"),
    part!("wheels", "front-wheel", "data-wheel" = "wheel.front"),
    part!("wheels", "rear-wheel", "data-wheel" = "wheel.rear"),
    part!("front", "fork", "data-component" = "fork", "data-view-part" = "fork"),
    part!("front", "headset", "data-component" = "headset"),
    part!("front", "stem", "data-component" = "stem"),
    part!("front", "handlebar", "data-component" = "handlebar"),
    part!("front", "saddle", "data-seating" = "saddle"),
    part!("front", "seatpost", "data-seating" = "post"),
    part!("drive", "crankset", "data-drivetrain" = "crankset"),
    part!("drive", "cassette", "data-drivetrain" = "cassette"),
    part!("drive", "front-derailleur", "data-drivetrain" = "front-derailleur"),
    part!("drive", "rear-derailleur", "data-drivetrain" = "rear-derailleur"),
    part!("drive", "chain", "data-drivetrain-part" = "chain_route"),
    part!("drive", "pedals", "data-drivetrain" = "pedals"),
    part!("drive", "front-brake", "data-brake" = "front"),
    part!("drive", "rear-brake", "data-brake" = "rear"),
    part!("accessories", "accessories", "data-accessory"),
    part!("accessories", "front-fender", "data-fender" = "front"),
    part!("accessories", "rear-fender", "data-fender" = "rear"),
    part!("accessories", "rack", "data-rack"),
    part!("accessories", "pump", "data-pump"),
    part!("accessories", "cargo", "data-cargo"),
    part!("accessories", "cables", "data-cable-guide", "data-cable-route"),
    part!("references", "grid", "fill" = "url(#bike-grid)"),
    part!("references", "dimensions", "data-view-part" = "dimensions", "data-rear-measure"),
    part!("references", "annotations", "data-drawing-annotations"),
    part!("references", "handles", "data-drag"),
];

impl Part {
    fn matches(&self, node: Node<'_, '_>) -> bool {
        if self.id == "rear-derailleur" && node.attribute("data-drivetrain-part") == Some("chain_route") {
            return false;
        }
        // The shared grid preference changes the grid's fill, preserving its rect.
        if self.id == "grid"
            && node.has_tag_name("rect")
            && node.attribute("fill") == Some("none")
            && node.prev_sibling_element().is_some_and(|n| n.attribute("fill") == Some("#f7faf6"))
        {
            return true;
        }
        self.selectors.iter().any(|(key, value)| node.attribute(*key).is_some_and(|v| value.is_empty() || v == *value))
    }
    fn keep_for_frame(&self) -> bool {
        self.group == "frame" || self.id == "fork"
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Wheel {
    #[default]
    Complete,
    Rim,
    Tire,
}
impl Wheel {
    fn id(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Rim => "rim",
            Self::Tire => "tire",
        }
    }
    fn shows(self, role: &str) -> bool {
        self == Self::Complete || role == "tire" || (self == Self::Rim && role == "rim")
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    hidden: BTreeSet<String>,
    wheels: BTreeMap<String, Wheel>,
}
impl Profile {
    fn reset(&mut self, grid: bool) {
        self.hidden.clear();
        self.wheels.clear();
        self.grid(grid);
    }
    fn grid(&mut self, visible: bool) {
        self.visible("grid", visible);
    }
    fn visible(&mut self, id: &str, visible: bool) {
        if visible {
            self.hidden.remove(id);
        } else {
            self.hidden.insert(id.into());
        }
    }
    fn validate(value: Value) -> Result<Self, ()> {
        let hidden = value["hidden"].as_array().ok_or(())?;
        let unique: BTreeSet<_> = hidden.iter().filter_map(Value::as_str).collect();
        if unique.len() != hidden.len() || unique.iter().any(|id| !PARTS.iter().any(|part| part.id == *id)) {
            return Err(());
        }
        let profile: Self = serde_json::from_value(value).map_err(|_| ())?;
        if profile.wheels.keys().any(|side| side != "front" && side != "rear") {
            return Err(());
        }
        Ok(profile)
    }
}

#[derive(Default)]
pub struct Parts {
    shared: Profile,
    separate: BTreeMap<String, (bool, Profile)>,
    generation: Option<u64>,
    view: String,
    grid: bool,
    wheels: [bool; 2],
    has_defaults: bool,
    pub revision: u64,
    pub open_requested: bool,
    status: Option<&'static str>,
}

impl Parts {
    fn active(&self) -> &Profile {
        self.separate.get(&self.view).filter(|(enabled, _)| *enabled).map_or(&self.shared, |(_, p)| p)
    }
    fn active_mut(&mut self) -> &mut Profile {
        match self.separate.get_mut(&self.view) {
            Some((true, profile)) => profile,
            _ => &mut self.shared,
        }
    }
    pub fn handles(&self) -> bool {
        !self.active().hidden.contains("handles")
    }
    fn defaults_path(cx: &Cx) -> Option<std::path::PathBuf> {
        cx.host.paths.as_ref().ok().map(|p| p.config_dir.join("drawing-visibility.json"))
    }
    pub fn snapshot(&self) -> Value {
        let mut data = json!({"shared":self.shared});
        for (view, (enabled, profile)) in &self.separate {
            let mut value = json!(profile);
            value["enabled"] = json!(enabled);
            data[view] = value;
        }
        data
    }
    pub fn restore(&mut self, data: Value) -> Result<(), ()> {
        let fields = data.as_object().ok_or(())?;
        if fields.keys().any(|key| !["shared", "top", "cockpit"].contains(&key.as_str())) {
            return Err(());
        }
        let shared = Profile::validate(data["shared"].clone())?;
        let mut separate = BTreeMap::new();
        for view in ["top", "cockpit"] {
            if let Some(value) = fields.get(view) {
                let mut value = value.clone();
                let enabled = value.as_object_mut().ok_or(())?.remove("enabled").and_then(|v| v.as_bool()).ok_or(())?;
                separate.insert(view.into(), (enabled, Profile::validate(value)?));
            }
        }
        self.shared = shared;
        self.separate = separate;
        self.revision += 1;
        Ok(())
    }
    pub fn prepare(&mut self, cx: &mut Cx) {
        let grid = cx.project.preview()["svg"].as_str().is_some_and(|s| s.contains("fill=\"url(#bike-grid)\""));
        let observed = [cx.project.wheel_visible("front"), cx.project.wheel_visible("rear")];
        let replaced = self.generation != Some(cx.project.generation());
        if replaced {
            self.generation = Some(cx.project.generation());
            self.shared.reset(grid);
            self.separate.clear();
            self.has_defaults = false;
            if let Some(path) = Self::defaults_path(cx).filter(|p| p.exists()) {
                self.has_defaults = true;
                let result = std::fs::read(path)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                    .filter(|v| v["template_version"] == 1 && v["kind"] == "visibility")
                    .ok_or(())
                    .and_then(|v| self.restore(v["data"].clone()));
                self.status = result.err().map(|_| "drawingLayers.defaults.unreadable");
            }
            self.revision += 1;
        } else if grid != self.grid {
            self.shared.grid(grid);
            for (_, profile) in self.separate.values_mut() {
                profile.grid(grid);
            }
            self.revision += 1;
        }
        self.grid = grid;
        let changed_view = self.view != cx.project.view().id();
        self.view = cx.project.view().id().into();
        if !replaced && !changed_view && observed != self.wheels {
            for (i, id) in ["front-wheel", "rear-wheel"].iter().enumerate() {
                if observed[i] != self.wheels[i] {
                    self.active_mut().visible(id, observed[i]);
                }
            }
            self.revision += 1;
        }
        self.apply_wheels(cx);
        if replaced && super::proof::panel().as_deref() == Some("parts-frame") {
            self.frame();
            self.revision += 1;
            self.apply_wheels(cx);
        }
    }
    fn apply_wheels(&mut self, cx: &mut Cx) {
        for (i, side) in ["front", "rear"].iter().enumerate() {
            let visible = !self.active().hidden.contains(&format!("{side}-wheel"));
            if cx.project.wheel_visible(side) != visible {
                let result = cx.project.set_wheel_visible(side, visible);
                cx.report(result, None);
            }
            self.wheels[i] = cx.project.wheel_visible(side);
        }
    }
    fn reset(&mut self) {
        self.shared.reset(self.grid);
        for (_, p) in self.separate.values_mut() {
            p.reset(self.grid);
        }
        self.status = Some("drawingLayers.reset");
    }
    fn frame(&mut self) {
        for part in PARTS.iter().filter(|p| p.group != "references") {
            self.active_mut().visible(part.id, part.keep_for_frame());
        }
        self.status = Some("drawingLayers.frameApplied");
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if !super::availability::ordinary(cx.project.document()) {
            return;
        }
        let svg = cx.project.preview()["svg"].as_str().unwrap_or_default().to_string();
        let Ok(tree) = usvg::roxmltree::Document::parse(&svg) else { return };
        let present: BTreeSet<_> =
            PARTS.iter().filter(|p| tree.descendants().any(|n| n.is_element() && p.matches(n))).map(|p| p.id).collect();
        let before = self.snapshot();
        let response = ui.menu_button(cx.t("drawing.parts"), |ui| {
            ui.set_max_width(420.);
            let mut scroll = egui::ScrollArea::vertical().max_height(540.);
            if super::proof::panel().as_deref() == Some("parts-wheels") {
                scroll = scroll.vertical_scroll_offset(360.);
            }
            scroll.show(ui, |ui| {
                ui.label(cx.t("drawing.partsHelp"));
                if cx.project.view() != View::Side {
                    let mut enabled = self.separate.get(&self.view).is_some_and(|(e, _)| *e);
                    let key = if cx.project.view() == View::Cockpit {
                        "drawingLayers.separateCockpit"
                    } else {
                        "drawing.partsSeparate"
                    };
                    if ui.checkbox(&mut enabled, cx.t(key)).on_hover_text(cx.t("drawing.partsSeparateHelp")).changed() {
                        self.separate.entry(self.view.clone()).or_insert_with(|| (false, self.shared.clone())).0 =
                            enabled;
                        self.status = None;
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(cx.t("drawing.partsFrame")).clicked() {
                        self.frame();
                    }
                    if ui.button(cx.t("drawing.partsReset")).clicked() {
                        self.reset();
                    }
                });
                ui.collapsing(cx.t("drawingLayers.defaults.title"), |ui| {
                    ui.label(cx.t("drawingLayers.defaults.help"));
                    if ui.button(cx.t("drawingLayers.defaults.save")).clicked() {
                        let result = Self::defaults_path(cx).ok_or(()).and_then(|path| {
                            std::fs::create_dir_all(path.parent().unwrap()).map_err(|_| ())?;
                            std::fs::write(
                                path,
                                json!({"template_version":1,"kind":"visibility","data":self.snapshot()}).to_string(),
                            )
                            .map_err(|_| ())
                        });
                        if result.is_ok() {
                            self.has_defaults = true;
                        }
                        self.status = Some(if result.is_ok() {
                            "drawingLayers.defaults.saved"
                        } else {
                            "drawingLayers.defaults.saveError"
                        });
                    }
                    if ui
                        .add_enabled(self.has_defaults, egui::Button::new(cx.t("drawingLayers.defaults.remove")))
                        .clicked()
                    {
                        let result =
                            Self::defaults_path(cx).ok_or(()).and_then(|p| std::fs::remove_file(p).map_err(|_| ()));
                        if result.is_ok() {
                            self.has_defaults = false;
                        }
                        self.status = Some(if result.is_ok() {
                            "drawingLayers.defaults.removed"
                        } else {
                            "drawingLayers.defaults.removeError"
                        });
                    }
                });
                if let Some(key) = self.status {
                    ui.label(cx.t(key));
                }
                for group in ["frame", "wheels", "front", "drive", "accessories", "references"] {
                    let entries: Vec<_> = PARTS.iter().filter(|p| p.group == group && present.contains(p.id)).collect();
                    if entries.is_empty() {
                        continue;
                    }
                    ui.group(|ui| {
                        ui.label(cx.t(&format!("drawingLayers.group.{group}")));
                        for part in entries {
                            let mut visible = !self.active().hidden.contains(part.id);
                            if ui.checkbox(&mut visible, cx.t(&format!("drawingLayers.part.{}", part.id))).changed() {
                                self.active_mut().visible(part.id, visible);
                                self.status = None;
                            }
                            if let Some(side) = part.id.strip_suffix("-wheel") {
                                let has_detail = tree.descendants().filter(|n| part.matches(*n)).any(|n| {
                                    n.descendants().any(|s| s.attribute("data-wheel-part").is_some_and(|p| p != "tire"))
                                });
                                if has_detail {
                                    ui.add_enabled_ui(visible, |ui| {
                                        let mut detail = self.active().wheels.get(side).copied().unwrap_or_default();
                                        ui.horizontal(|ui| {
                                            ui.label(cx.t(&format!("drawingLayers.detail.{side}")));
                                            egui::ComboBox::from_id_salt(side)
                                                .selected_text(cx.t(&format!("drawingLayers.wheel.{}", detail.id())))
                                                .show_ui(ui, |ui| {
                                                    for mode in [Wheel::Complete, Wheel::Rim, Wheel::Tire] {
                                                        ui.selectable_value(
                                                            &mut detail,
                                                            mode,
                                                            cx.t(&format!("drawingLayers.wheel.{}", mode.id())),
                                                        );
                                                    }
                                                });
                                        });
                                        if detail != self.active().wheels.get(side).copied().unwrap_or_default() {
                                            self.active_mut().wheels.insert(side.into(), detail);
                                            self.status = None;
                                        }
                                    });
                                }
                            }
                        }
                    });
                }
            });
        });
        super::proof::menu(ui, &response.response, "parts");
        if std::mem::take(&mut self.open_requested) {
            egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&response.response));
        }
        if before != self.snapshot() {
            self.revision += 1;
            self.apply_wheels(cx);
        }
    }

    pub fn filter(&self, svg: &str) -> Result<String, String> {
        let tree = usvg::roxmltree::Document::parse(svg).map_err(|e| e.to_string())?;
        let profile = self.active();
        let mut edits = Vec::new();
        for node in tree.descendants().filter(Node::is_element) {
            let matched: Vec<_> = PARTS.iter().filter(|part| part.matches(node)).collect();
            let mut hidden = matched.iter().any(|part| profile.hidden.contains(part.id));
            if let Some(role) = node.attribute("data-wheel-part") {
                if let Some(side) =
                    node.ancestors().find_map(|n| n.attribute("data-wheel")).and_then(|s| s.strip_prefix("wheel."))
                {
                    hidden |= !profile.wheels.get(side).copied().unwrap_or_default().shows(role);
                }
            }
            let grid = matched.iter().any(|p| p.id == "grid");
            if !hidden && !grid {
                continue;
            }
            let start = node.range().start;
            let end = start + svg[start..].find('>').ok_or("Invalid SVG element")?;
            let mut tag = svg[start..end].to_string();
            if hidden {
                if let Some(attr) = node.attributes().find(|a| a.name() == "display") {
                    tag.replace_range(attr.range_value().start - start..attr.range_value().end - start, "none");
                } else {
                    let at = tag.trim_end_matches('/').len();
                    tag.insert_str(at, " display=\"none\"");
                }
            }
            if grid {
                tag = tag.replace("fill=\"none\"", "fill=\"url(#bike-grid)\"");
            }
            edits.push((start..end, tag));
        }
        let mut result = svg.to_string();
        for (range, tag) in edits.into_iter().rev() {
            result.replace_range(range, &tag);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_studio_profiles_atomically_and_rejects_unknown_duplicate_and_malformed_fields() {
        let valid = json!({"shared":{"hidden":["top-tube"],"wheels":{"rear":"rim"}},"top":{"hidden":["grid"],"wheels":{"front":"tire"},"enabled":true}});
        let mut parts = Parts::default();
        parts.restore(valid.clone()).unwrap();
        assert_eq!(parts.snapshot(), valid);
        for invalid in [
            json!({"shared":{"hidden":["unknown"],"wheels":{}}}),
            json!({"shared":{"hidden":["grid","grid"],"wheels":{}}}),
            json!({"shared":{"hidden":[],"wheels":{"front":"hub"}}}),
            json!({"shared":{"hidden":[],"wheels":{"middle":"rim"}}}),
            json!({"shared":{"hidden":[],"wheels":{},"other":false}}),
            json!({"shared":{"hidden":[],"wheels":{}},"side":{}}),
            json!({"shared":{"hidden":[],"wheels":{}},"top":{"hidden":[],"wheels":{},"enabled":1}}),
        ] {
            assert!(parts.restore(invalid).is_err());
            assert_eq!(parts.snapshot(), valid);
        }
        parts.view = "top".into();
        assert!(parts.active().hidden.contains("grid"));
        parts.view = "cockpit".into();
        assert!(parts.active().hidden.contains("top-tube"));
    }

    #[test]
    fn selectors_and_wheel_modes_preserve_chain_routes_and_existing_hidden_layers() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><g data-wheel="wheel.front"><path data-wheel-part="tire"/><path data-wheel-part="rim"/><path data-wheel-part="hub"/></g><g data-drivetrain="rear-derailleur"/><g data-drivetrain="rear-derailleur" data-drivetrain-part="chain_route"/><g data-tube="top_tube" display="inline"><g data-view-part="dimensions" display="none"/></g><rect fill="#f7faf6"/><rect fill="none" display="inline"/></svg>"##;
        let mut parts = Parts::default();
        parts.shared.hidden.insert("rear-derailleur".into());
        parts.shared.hidden.insert("top-tube".into());
        parts.shared.wheels.insert("front".into(), Wheel::Rim);
        let filtered = parts.filter(svg).unwrap();
        let tree = usvg::roxmltree::Document::parse(&filtered).unwrap();
        let find = |attr, value| tree.descendants().find(|n| n.attribute(attr) == Some(value)).unwrap();
        assert_eq!(find("data-wheel-part", "rim").attribute("display"), None);
        assert_eq!(find("data-wheel-part", "hub").attribute("display"), Some("none"));
        assert_eq!(find("data-tube", "top_tube").attribute("display"), Some("none"));
        assert_eq!(find("data-view-part", "dimensions").attribute("display"), Some("none"));
        assert_eq!(find("data-drivetrain-part", "chain_route").attribute("display"), None);
        assert!(filtered.contains("fill=\"url(#bike-grid)\""));
        parts.shared.wheels.insert("front".into(), Wheel::Tire);
        let filtered = parts.filter(svg).unwrap();
        let tree = usvg::roxmltree::Document::parse(&filtered).unwrap();
        assert_eq!(
            tree.descendants().find(|n| n.attribute("data-wheel-part") == Some("rim")).unwrap().attribute("display"),
            Some("none")
        );
    }

    #[test]
    fn profiles_compose_external_wheels_grid_and_view_changes_without_document_or_history_edits() {
        super::super::testing::with_cx(|cx| {
            let mut parts = Parts::default();
            parts.prepare(cx);
            let document = cx.project.document().clone();
            let history = cx.project.can_undo();
            cx.project.set_wheel_visible("rear", false).unwrap();
            parts.prepare(cx);
            assert!(parts.shared.hidden.contains("rear-wheel"));
            parts.separate.insert("top".into(), (true, Profile::default()));
            cx.project.set_view(View::Top).unwrap();
            parts.prepare(cx);
            assert!(cx.project.wheel_visible("rear"));
            cx.project.set_view(View::Side).unwrap();
            parts.prepare(cx);
            assert!(!cx.project.wheel_visible("rear"));
            cx.project.set_canvas_grid(false);
            parts.prepare(cx);
            assert!(parts.shared.hidden.contains("grid"));
            assert!(parts.separate["top"].1.hidden.contains("grid"));
            parts.frame();
            assert!(parts.shared.hidden.contains("saddle"));
            assert!(!parts.shared.hidden.contains("fork"));
            parts.reset();
            parts.apply_wheels(cx);
            assert!(cx.project.wheel_visible("rear"));
            assert!(parts.shared.hidden.contains("grid"));
            let svg = parts.filter(cx.project.preview()["svg"].as_str().unwrap()).unwrap();
            let tree = usvg::roxmltree::Document::parse(&svg).unwrap();
            assert!(tree
                .descendants()
                .any(|n| n.attribute("fill") == Some("url(#bike-grid)") && n.attribute("display") == Some("none")));
            assert_eq!(cx.project.document(), &document);
            assert_eq!(cx.project.can_undo(), history);
            assert!(!cx.project.is_modified());
        });
    }

    #[test]
    fn saved_defaults_reload_per_project_and_invalid_defaults_leave_a_valid_profile() {
        super::super::testing::with_cx(|cx| {
            let path = Parts::defaults_path(cx).unwrap();
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let template = json!({"template_version":1,"kind":"visibility","data":{"shared":{"hidden":["rear-wheel","handles"],"wheels":{}}}});
            std::fs::write(&path, template.to_string()).unwrap();
            let mut parts = Parts::default();
            parts.prepare(cx);
            assert!(parts.has_defaults);
            assert!(!parts.handles());
            assert!(!cx.project.wheel_visible("rear"));
            std::fs::write(path, "invalid JSON").unwrap();
            parts.generation = None;
            parts.prepare(cx);
            assert_eq!(parts.status, Some("drawingLayers.defaults.unreadable"));
            assert!(parts.handles());
            assert!(cx.project.wheel_visible("rear"));
        });
    }

    #[test]
    fn all_dynamic_part_group_and_wheel_labels_exist_in_every_studio_language() {
        use crate::i18n::{I18n, LANGUAGES};
        let mut keys = BTreeSet::new();
        for part in PARTS {
            keys.insert(format!("drawingLayers.part.{}", part.id));
            keys.insert(format!("drawingLayers.group.{}", part.group));
        }
        for mode in [Wheel::Complete, Wheel::Rim, Wheel::Tire] {
            keys.insert(format!("drawingLayers.wheel.{}", mode.id()));
        }
        for side in ["front", "rear"] {
            keys.insert(format!("drawingLayers.detail.{side}"));
        }
        for key in keys {
            assert!(I18n::has(&key), "{key}");
            for (language, _) in LANGUAGES {
                assert!(!I18n::new(language).t(&key).is_empty());
            }
        }
    }
}
