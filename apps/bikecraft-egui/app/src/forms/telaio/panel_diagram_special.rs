//! The conversion solve and preview body, loaded with the panel drawings Online.

use super::*;
use std::collections::BTreeSet;

fn present(value: &Value) -> bool {
    match value {
        Value::Array(rows) => !rows.is_empty(),
        Value::Object(rows) => !rows.is_empty(),
        _ => !value.is_null(),
    }
}

fn changed<'a>(before: &'a Value, after: &'a Value) -> impl Iterator<Item = (&'a str, &'a Value, &'a Value)> {
    before.as_object().into_iter().flatten().filter_map(|(key, old)| {
        let new = &after[key];
        (present(old) && old != new).then_some((key.as_str(), old, new))
    })
}

fn component_label(key: &str) -> Option<&'static str> {
    Some(match key {
        "front_end" => "cmd.handlebar",
        "seating" => "cmd.saddle",
        "drivetrain" => "tab.trasmissione",
        "brakes" => "cmd.brakes",
        "rider" => "cmd.rider_profile",
        "accessories" => "group.accessori",
        "fenders" => "cmd.fenders",
        "pump" => "cmd.pump",
        "rack" => "cmd.rack",
        "cables" => "cmd.routing",
        "cargo" => "group.cargo",
        "mass_properties" => "cmd.mass",
        "component_presets" => "library.field.component_presets",
        _ => return None,
    })
}

fn project_label(key: &str) -> Option<&'static str> {
    Some(match key {
        "drawing_annotations" => "annotation.item",
        "appearance" => "cmd.colours",
        "dimension_layout" => "dim_layout",
        "inspection" => "cmd.inspection",
        "constraints" => "cmd.solve_modes",
        "size_family" => "cmd.size_run",
        "suspension_kinematics" => "cmd.kinematics",
        _ => return None,
    })
}

fn construction_label(key: &str) -> Option<&'static str> {
    Some(match key {
        "seat_sleeve" => "sleeve.titleUpper",
        "seat_sleeve_lower" => "sleeve.titleLower",
        "seat_slot" => "slot.title",
        "gussets" => "gusset.title",
        "tube_overrides" => "cmd.profile",
        "chainstay_layout" => "geometry.field.chainstay_layout",
        "joining" => "cmd.joints",
        "parts_used" => "diagram.special.preview.pinnedParts",
        "bb_standard" => "features.bb.standard",
        "top_tube" => "geometry.field.top_tube",
        "down_tube" => "geometry.field.down_tube",
        _ => return None,
    })
}

// Paths already explained by the chooser, or belonging to storage or the solve.
const INTERNAL: &[(&str, &str)] = &[
    ("root/assembly_version", "storage envelope"),
    ("frame/schema_version", "storage version"),
    ("frame/units", "storage units"),
    ("frame/conventions", "model coordinate conventions"),
    ("frame/origin_format", "file provenance"),
    ("frame/evidence", "metadata for the values themselves"),
    ("geometry/source_id", "starter provenance"),
    ("geometry/tandem_variant", "chosen variant"),
    ("geometry/front_cargo/family", "chosen family"),
    ("geometry/front_cargo/variant", "chosen variant"),
    ("geometry/topology/joints", "named variant's solved joints"),
    ("geometry/topology/omit_top_tube", "named variant topology"),
    ("geometry/topology/omit_down_tube", "named variant topology"),
    ("geometry/topology/omit_seat_tube", "named variant topology"),
    ("frame/special_frame/family", "chosen family"),
    ("frame/special_frame/variant", "chosen variant"),
];

#[derive(Default)]
struct Unlisted {
    found: bool,
    removed: bool,
    #[cfg(test)]
    paths: Vec<String>,
}

impl Unlisted {
    fn add(&mut self, _path: &str, removed: bool) {
        self.found = true;
        self.removed |= removed;
        #[cfg(test)]
        self.paths.push(_path.into());
    }

    fn walk(&mut self, path: &str, old: &Value, new: &Value, covered: &BTreeSet<String>, app: &BikeCraftApp) {
        if !present(old) || old == new || covered.contains(path) || INTERNAL.iter().any(|(key, _)| *key == path) {
            return;
        }
        match (path, old) {
            ("geometry/topology/extra_tubes", Value::Array(tubes)) => {
                for (i, tube) in tubes.iter().enumerate() {
                    if let Some(id) = tube["id"].as_str() {
                        let next = new.as_array().into_iter().flatten().find(|row| row["id"] == id);
                        self.walk(&format!("{path}/{id}"), tube, next.unwrap_or(&Value::Null), covered, app);
                    } else {
                        self.walk(&format!("{path}/{i}"), tube, &new[i], covered, app);
                    }
                }
            }
            (_, Value::Object(_)) => {
                if !matches!(path, "root" | "frame" | "geometry" | "root/wheels" | "frame/studies"
                    | "geometry/member_materials" | "geometry/topology" | "geometry/topology/step_through"
                    | "geometry/front_cargo" | "geometry/longtail" | "frame/special_frame" | "frame/special_frame/configuration")
                    && new.as_object().is_some_and(|fields| fields.iter().any(|(key, value)| !present(&old[key]) && present(value)))
                {
                    self.add(path, false);
                }
                for (key, before, after) in changed(old, new) {
                    let (child, after) = match (path, key) {
                        ("root", "frame") => ("frame".into(), engine::frame(new)),
                        ("frame", "geometry") => ("geometry".into(), after),
                        _ => (format!("{path}/{key}"), after),
                    };
                    self.walk(&child, before, after, covered, app);
                }
            }
            (_, Value::Array(elements)) => {
                if new.as_array().is_some_and(|next| next.len() > elements.len()) {
                    self.add(path, false);
                }
                for (i, element) in elements.iter().enumerate() {
                    self.walk(&format!("{path}/{i}"), element, &new[i], covered, app);
                }
            }
            _ => {
                if path.strip_prefix("geometry/").filter(|key| !key.contains('/')).is_some_and(|key| {
                    old.as_f64().zip(new.as_f64()).is_some_and(|(x, y)| {
                        let shown = |n| format(app.lang(), app.settings.units, dimension_unit(key), n);
                        shown(x) == shown(y)
                    })
                }) {
                    return;
                }
                self.add(path, !present(new));
            }
        }
    }
}

fn rear_settings(geometry: &Value) -> Value {
    let mut rear = geometry["rear_triangle"].clone();
    if let Some(fields) = rear.as_object_mut() {
        fields.remove("clearance");
        if let Some(dropouts) = fields.get_mut("dropouts").and_then(Value::as_object_mut) {
            dropouts.remove("interface_check");
            if let Some(old) = geometry["rear_old"].as_f64() {
                for (key, reference) in [("left_reference_y_mm", old / 2.), ("drive_reference_y_mm", -old / 2.)] {
                    if dropouts.get(key).and_then(Value::as_f64) == Some(reference) {
                        dropouts.remove(key);
                    }
                }
            }
        }
        fields.retain(|_, value| present(value));
    }
    rear
}

fn dimension_unit(key: &str) -> Unit {
    if key.ends_with("_angle") || key.ends_with("_deg") { Unit::Deg } else { Unit::Mm }
}

#[inline(never)]
pub(in crate::forms) fn delta(app: &BikeCraftApp, form: &Form, next: &Value) -> SpecialDelta {
    let source = &app.doc().document;
    let before = engine::frame(source);
    let after = engine::frame(next);
    let old_geo = &before["geometry"];
    let new_geo = &after["geometry"];
    let (old_family, old_variant, old_config) = current_special(source);
    let (new_family, new_variant, new_config) = current_special(next);
    let mut delta = SpecialDelta {
        conversion: old_family != new_family || old_variant != new_variant
            || before["special_frame"].is_object() != after["special_frame"].is_object()
            || old_geo["tandem_variant"].is_string() != new_geo["tandem_variant"].is_string(),
        ..SpecialDelta::default()
    };
    let lang = app.lang();
    let units = app.settings.units;
    let mut covered = BTreeSet::new();
    let number = |value: &Value, unit| value.as_f64()
        .map(|v| crate::forms::with_unit(lang, units, unit, format(lang, units, unit, v)))
        .unwrap_or_else(|| "—".into());
    for (side, label) in [("front", "wheel.front"), ("rear", "wheel.rear")] {
        let old = &source["wheels"][side];
        let new = &next["wheels"][side];
        if !present(old) || old == new {
            continue;
        }
        covered.insert(format!("root/wheels/{side}"));
        let measure = |wheel: &Value, key: &str| wheel[key].as_f64().map(|n| format(lang, units, Unit::Mm, n));
        let show_height = [old, new].into_iter().any(|wheel| {
            measure(wheel, "tire_height_mm").is_some_and(|height| Some(height) != measure(wheel, "tire_width_mm"))
        });
        let wheel_size = |wheel: &Value| {
            let bsd = measure(wheel, "tire_bsd_mm").unwrap_or_else(|| "—".into());
            let width = number(&wheel["tire_width_mm"], Unit::Mm);
            let mut size = format!("{bsd} × {width}");
            if show_height {
                if let Some(height) = measure(wheel, "tire_height_mm") {
                    use std::fmt::Write as _;
                    let _ = write!(size, " (h {height})");
                }
            }
            size
        };
        let label = lang.t(label);
        let old_size = wheel_size(old);
        if !new.is_object() {
            delta.parts.push(SpecialRow { removed: true, text: format!("{label} · {old_size}") });
            continue;
        }
        let new_size = wheel_size(new);
        let size = if old_size == new_size { old_size } else { format!("{old_size} → {new_size}") };
        let labels = ["tire_label", "rim_label", "hub_label"].into_iter().filter_map(|key| {
            let (a, b) = (old[key].as_str().unwrap_or("—"), new[key].as_str().unwrap_or("—"));
            (a != b).then(|| format!("{a} → {b}"))
        }).collect::<Vec<_>>();
        let detail = if labels.is_empty() {
            ["hub_old_mm", "rim_internal_width_mm", "rim_width_mm", "rim_depth_mm", "hub_diameter_mm", "axle_diameter_mm"]
                .into_iter().find_map(|key| {
                    let (a, b) = (number(&old[key], Unit::Mm), number(&new[key], Unit::Mm));
                    (a != b).then(|| format!("{} · {a} → {b}", lang.t(&format!("wheel.{key}"))))
                }).unwrap_or_default()
        } else {
            labels.join(" · ")
        };
        let detail = if detail.is_empty() { String::new() } else { format!(" · {detail}") };
        delta.parts.push(SpecialRow { removed: false, text: format!("{label} · {size}{detail}") });
    }
    for (key, _, new) in changed(source, next) {
        if let Some(label) = component_label(key) {
            delta.parts.push(SpecialRow { removed: !present(new), text: lang.t(label).into() });
            covered.insert(format!("root/{key}"));
        }
        let label = match key {
            "previous_drivetrain" => "diagram.special.preview.previousDrive",
            "drivetrain_lab" => "drivetrainLab.title",
            "suspension_kinematics" => "cmd.kinematics",
            _ => continue,
        };
        delta.frame.push(SpecialRow { removed: !present(new), text: lang.t(label).into() });
        covered.insert(format!("root/{key}"));
    }
    for (key, _, new) in changed(before, after) {
        if let Some(label) = project_label(key) {
            delta.frame.push(SpecialRow { removed: !present(new), text: lang.t(label).into() });
            covered.insert(format!("frame/{key}"));
        }
    }
    if present(&before["headset_standard"]) && before["headset_standard"] != after["headset_standard"] {
        let standard = &before["headset_standard"];
        let detail = [standard["upper"].as_str(), standard["lower"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(" / ");
        let text = if detail.is_empty() { lang.t("cmd.headset").into() } else { format!("{} · {detail}", lang.t("cmd.headset")) };
        delta.frame.push(SpecialRow { removed: !present(&after["headset_standard"]), text });
        covered.insert("frame/headset_standard".into());
    }
    for (key, member) in [
        ("head_tube", "head_tube"), ("chain_left", "chainstay_left"), ("chain_drive", "chainstay_drive"),
        ("seat_left", "seatstay_left"), ("seat_drive", "seatstay_drive"), ("chain_bridge", "chain_bridge"),
        ("seat_bridge", "seat_bridge"), ("steering_column", "steering_column"),
    ] {
        let old = &old_geo["member_materials"][key];
        let new = &new_geo["member_materials"][key];
        if let Some(material) = old.as_str().filter(|_| old != new) {
            let tube = crate::workspace::part_label(lang, &app.tubes(), member);
            let localized = |m: &str| lang.find(&format!("tube.authored.material.{m}")).unwrap_or(m).to_owned();
            let old = localized(material);
            let detail = new.as_str().map_or_else(|| old.clone(), |m| format!("{old} → {}", localized(m)));
            delta.frame.push(SpecialRow { removed: !present(new), text: format!("{} · {tube} · {detail}", lang.t("cmd.material")) });
            covered.insert(format!("geometry/member_materials/{key}"));
        }
    }
    if before["special_frame"].is_object() && !after["special_frame"].is_object() {
        delta.frame.push(SpecialRow { removed: true, text: lang.t("diagram.special.preview.markerLost").into() });
        covered.insert("frame/special_frame".into());
    }
    for (key, study) in before["studies"].as_object().into_iter().flatten() {
        let next_study = &after["studies"][key];
        if present(study) && study != next_study {
            let label = lang.find(&format!("cmd.{key}")).unwrap_or_else(|| lang.t("tab.studi"));
            delta.frame.push(SpecialRow { removed: !present(next_study), text: label.into() });
            covered.insert(format!("frame/studies/{key}"));
        }
    }
    if old_geo["name"] != new_geo["name"] {
        let old = old_geo["name"].as_str().unwrap_or("—");
        let new = new_geo["name"].as_str().unwrap_or("—");
        delta.frame.push(SpecialRow { removed: false, text: format!("{} · {old} → {new}", lang.t("project.name")) });
        covered.insert("geometry/name".into());
    }
    let tubes = app.tubes();
    for old in old_geo["topology"]["extra_tubes"].as_array().into_iter().flatten() {
        if let Some(id) = old["id"].as_str() {
            let new = new_geo["topology"]["extra_tubes"].as_array().into_iter().flatten().find(|row| row["id"] == id);
            if new != Some(old) {
                delta.frame.push(SpecialRow { removed: new.is_none(), text: extra_tube_label(lang, &tubes, id) });
                covered.insert(format!("geometry/topology/extra_tubes/{id}"));
            }
        }
    }
    for field in &form.fields {
        if let Some(key) = field.key.strip_prefix("cfg.") {
            let unit = field.unit().unwrap_or(Unit::Plain);
            let (old, new) = (number(&old_config[key], unit), number(&new_config[key], unit));
            if old != new {
                let letter = field.letter.unwrap_or(' ');
                delta.dimensions.push(format!("{letter} · {} · {old} → {new}", field.label));
            }
            if before["special_frame"].is_object() && after["special_frame"].is_object() {
                covered.insert(format!("frame/special_frame/configuration/{key}"));
            }
            if old_family == "longtail" && new_family == "longtail" {
                covered.insert(format!("geometry/longtail/{key}"));
            }
        }
    }
    if before["special_frame"].is_object() && after["special_frame"].is_object() {
        let remaining = changed(&old_config, &new_config)
            .filter(|(key, _, _)| form.field(&format!("cfg.{key}")).is_none())
            .fold(None, |removed, (_, _, new)| Some(removed.unwrap_or(false) || !present(new)));
        if let Some(removed) = remaining {
            delta.frame.push(SpecialRow { removed, text: lang.t("diagram.special.preview.markerSettings").into() });
            covered.insert("frame/special_frame/configuration".into());
        }
    }
    if present(&old_geo["longtail"]) && changed(&old_geo["longtail"], &new_geo["longtail"])
        .any(|(key, _, _)| new_family != "longtail" || form.field(&format!("cfg.{key}")).is_none())
    {
        delta.frame.push(SpecialRow { removed: !present(&new_geo["longtail"]), text: lang.t("cmd.longtail").into() });
        covered.insert("geometry/longtail".into());
    }
    let (old_step, new_step) = (&old_geo["topology"]["step_through"], &new_geo["topology"]["step_through"]);
    let mut step_change = None;
    for (key, default) in [("spacing_diameters", 1.5), ("head_offset_mm", 0.), ("seat_offset_mm", 0.)] {
        let old = old_step[key].as_f64().unwrap_or(default);
        let new = new_step[key].as_f64().unwrap_or(default);
        if old != new {
            step_change = Some(step_change.unwrap_or(false) || !present(new_step));
        }
        covered.insert(format!("geometry/topology/step_through/{key}"));
    }
    if let Some(removed) = step_change {
        delta.frame.push(SpecialRow { removed, text: lang.t("stepThrough.layout").into() });
    }
    if old_geo["rear_triangle"] != new_geo["rear_triangle"] && present(&old_geo["rear_triangle"]) {
        let (old, new) = (rear_settings(old_geo), rear_settings(new_geo));
        if present(&old) && old != new {
            delta.frame.push(SpecialRow { removed: !present(&new), text: lang.t("cmd.rear").into() });
        }
        covered.insert("geometry/rear_triangle".into());
    }
    for (key, old, new) in changed(old_geo, new_geo) {
        if let Some(label) = construction_label(key) {
            delta.frame.push(SpecialRow { removed: !present(new), text: lang.t(label).into() });
            covered.insert(format!("geometry/{key}"));
        } else if old.is_number() {
            let unit = dimension_unit(key);
            let (old, new) = (number(old, unit), number(new, unit));
            if old == new {
                continue;
            }
            if let Some(label) = lang.find(&format!("geometry.field.{key}")).or_else(|| lang.find(&format!("field.{key}"))) {
                // The destination drawing already labels launch dimensions.
                let lettered = form.field(&format!("cfg.{key}")).is_some()
                    && number(&old_config[key], unit) == old && number(&new_config[key], unit) == new;
                if !lettered {
                    delta.dimensions.push(format!("{label} · {old} → {new}"));
                }
                covered.insert(format!("geometry/{key}"));
            }
        }
    }
    let mut unlisted = Unlisted::default();
    if source["frame"].is_object() {
        unlisted.walk("root", source, next, &covered, app);
    } else {
        unlisted.walk("frame", before, after, &covered, app);
    }
    if unlisted.found {
        delta.other = Some(SpecialRow { removed: unlisted.removed, text: lang.t("diagram.special.preview.other").into() });
    }
    #[cfg(test)]
    {
        delta.covered = covered;
        delta.unlisted = unlisted.paths;
    }
    let rows = delta.parts.iter().chain(&delta.frame).chain(&delta.other);
    let removed = rows.clone().filter(|row| row.removed).count();
    let counts = [
        ("diagram.special.preview.removedCount", removed),
        ("diagram.special.preview.changedCount", rows.count() - removed),
        ("diagram.special.preview.dimensionCount", delta.dimensions.len()),
    ];
    delta.summary = counts.into_iter().filter(|(_, n)| *n > 0)
        .map(|(key, n)| lang.f(key, &[("n", &n.to_string())])).collect::<Vec<_>>().join(" · ");
    delta
}

#[inline(never)]
pub(in crate::forms) fn result(d: &Draft) -> Result<Option<SpecialCandidate>, String> {
    let app = d.app;
    let lang = app.lang();
    if special_locked(app) {
        return Err(lang.t("special.catalog.locked").into());
    }
    let source = &app.doc().document;
    let (active, active_variant, config) = current_special(source);
    let family = d.sel.get("family").map_or(active, String::as_str);
    let fam = family_def(family).ok_or_else(|| lang.t("special.choose").to_string())?;
    let variant = d.text("variant").unwrap_or_default();
    let mut configuration =
        if family == "longtail" && active == family { config.as_object().cloned().unwrap_or_default() } else { Map::new() };
    for field in fam["launch_fields"].as_array().into_iter().flatten() {
        let key = field["key"].as_str().unwrap_or("");
        let range = (field["min"].as_f64().unwrap_or(f64::MIN), field["max"].as_f64().unwrap_or(f64::MAX));
        let exact = config[key].as_f64().filter(|_| active == family).or(field["default"].as_f64());
        configuration.insert(key.into(), json!(read_number(d, &format!("cfg.{key}"), exact, range)?));
    }
    if let Some(presets) = fam["cargo_presets"].as_array().filter(|a| !a.is_empty()) {
        let inputs = cargo_inputs(presets, d.sel, active == family, &config);
        for (key, range) in cargo_bounds(family) {
            configuration.insert(key.into(), json!(read_number(d, &format!("cfg.{key}"), inputs[key].as_f64(), range)?));
        }
    }
    if family == active && variant == active_variant && configuration.iter().all(|(key, value)| value.as_f64() == config[key].as_f64()) {
        return Ok(None);
    }
    let mut payload = json!({"document": source, "family": family, "variant": variant, "change_type": true});
    if !configuration.is_empty() {
        payload["configuration"] = Value::Object(configuration);
    }
    let result = app.engine.query("project.special_frame.apply", payload).map_err(|e| {
        if e.contains("behind the rear axle") {
            lang.t("longtail.error.deckBehind").into()
        } else {
            e
        }
    })?;
    let mut next = result["document"].clone();
    if active != family && generated_frame_name(app, source, active) {
        let path = if next["frame"].is_object() { &mut next["frame"] } else { &mut next };
        path["geometry"]["name"] = json!(lang.t(fam["label_key"].as_str().unwrap_or_default()));
        path["evidence"]["name"] = engine::frame(source)["evidence"]["name"].clone();
    }
    let next = app.engine.settle(&next)?;
    let (family, variant, _) = current_special(&next);
    let label = family_def(family).and_then(|f| f["label_key"].as_str()).map_or(family, |k| lang.t(k));
    let summary = format!("{label} ({})", variant_label(lang, variant));
    let removed_wheel =
        ["front", "rear"].into_iter().any(|side| present(&source["wheels"][side]) && source["wheels"][side] != next["wheels"][side]);
    let dropped = source["assembly_version"].is_number()
        && (removed_wheel
            || changed(source, &next).any(|(key, _, part)| component_label(key).is_some() && !present(part)));
    // D12: a conversion that drops the saved headset standard must say so,
    // on frame-only documents too (the parts notice above needs an assembly).
    let headset_dropped = result["reset"].as_array().into_iter().flatten().any(|key| key.as_str() == Some("headset_standard"));
    Ok((next != *source).then_some(SpecialCandidate { document: next, summary, dropped, headset_dropped }))
}

#[inline(never)]
pub(in crate::forms) fn draw(app: &BikeCraftApp, ui: &mut egui::Ui, delta: &SpecialDelta) {
    use bikecraft_ui_kit::{theme::{self, size}, widgets};
    let lang = app.lang();
    let opened = app.panel().unwrap().opened;
    let mut reveal = ui.data_mut(|d| d.remove_temp::<bool>(special_reveal(opened))).unwrap_or(false);
    let short = crate::form_ui::short_screen(ui.ctx());
    let spacing = ui.spacing().item_spacing.y;
    if short {
        ui.spacing_mut().item_spacing.y = spacing.min(2.0);
    }
    let t = &app.tokens;
    for (title, rows, other) in [
        ("diagram.special.preview.parts", &delta.parts, None),
        ("diagram.special.preview.project", &delta.frame, delta.other.as_ref()),
    ] {
        if rows.is_empty() && other.is_none() {
            continue;
        }
        let heading = ui.scope(|ui| widgets::section(ui, lang.t(title))).response;
        // Keep the original order within each state and put other project data last.
        let rows = rows.iter().filter(|row| row.removed).chain(rows.iter().filter(|row| !row.removed)).chain(other);
        for row in rows {
            let (state, ink) = if row.removed {
                (lang.t("diagram.special.preview.removed"), t.error)
            } else {
                (lang.t("diagram.special.preview.replaced"), t.warning)
            };
            let mut text = egui::text::LayoutJob::default();
            text.append(state, 0.0, egui::TextFormat::simple(theme::font_semibold(size::FONT_BODY), ink));
            text.append(" · ", 0.0, egui::TextFormat::simple(theme::font(size::FONT_BODY), t.text));
            text.append(&row.text, 0.0, egui::TextFormat::simple(theme::font(size::FONT_BODY), t.text));
            let row = ui.label(text);
            if reveal {
                if short {
                    row.scroll_to_me(Some(egui::Align::Max));
                } else {
                    ui.scroll_to_rect(heading.rect.union(row.rect), Some(egui::Align::Min));
                }
                reveal = false;
            }
        }
    }
    if !delta.dimensions.is_empty() {
        let count = delta.dimensions.len().to_string();
        let title = lang.f("diagram.special.preview.dimensions", &[("n", &count)]);
        let details = egui::CollapsingHeader::new(title).id_salt(("special-dimensions", opened)).open(reveal.then_some(true)).show(ui, |ui| {
            for row in &delta.dimensions {
                ui.label(row);
            }
        });
        if reveal {
            details.header_response.scroll_to_me(Some(egui::Align::Min));
        }
    }
    ui.spacing_mut().item_spacing.y = spacing;
}

#[inline(never)]
pub(in crate::forms) fn tandem_schematic(app: &BikeCraftApp, ui: &mut egui::Ui, height: f32) {
    let lang = app.lang();
    let svg = lang.t("diagram.special_tandem.svg");
    crate::form_ui::form_svg(ui, app.engine.svg_options(), lang.t("cmd.tandem"), svg, height, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};

    fn preview_fixture(ctx: &egui::Context) -> BikeCraftApp {
        let mut app = BikeCraftApp::new(ctx, Default::default(), false);
        let doc = serde_json::from_str(include_str!("../../../../../../examples/gravel-drivetrain.json")).unwrap();
        assert!(app.load(doc, None, "opened", true));
        app.open_command("special");
        app
    }

    #[test]
    fn r3_unknown_losses_and_replacements_share_one_row() {
        let mut app = preview_fixture(&egui::Context::default());
        let mut doc = app.doc().document.clone();
        doc["future_root"] = json!(42);
        doc["frame"]["geometry"]["future_geometry"] = json!({"part": "brace"});
        // A future payload may be present even before the app has a label for it.
        app.doc_mut().document = doc.clone();
        doc["future_root"] = json!(43);
        let changes = delta(&app, &app.form().unwrap(), &doc);
        assert!(changes.frame.is_empty());
        assert!(!changes.other.unwrap().removed);
        doc["frame"]["geometry"].as_object_mut().unwrap().remove("future_geometry");
        let losses = delta(&app, &app.form().unwrap(), &doc);
        assert!(losses.frame.is_empty());
        let other = losses.other.unwrap();
        assert!(other.removed);
        assert_eq!(other.text, "Altri dati del progetto");
    }

    #[test]
    fn r3_named_drivetrain_and_construction_losses() {
        let mut app = preview_fixture(&egui::Context::default());
        let original = app.doc().document.clone();
        let mut doc = original.clone();
        doc["previous_drivetrain"] = json!({"name":"old"});
        doc["drivetrain_lab"] = json!({"name":"study"});
        doc["frame"]["geometry"]["joining"] = json!("brazing");
        doc["frame"]["geometry"]["parts_used"] = json!([{"id":"tube"}]);
        app.doc_mut().document = doc;
        let losses = delta(&app, &app.form().unwrap(), &original);
        for key in ["diagram.special.preview.previousDrive", "drivetrainLab.title", "cmd.joints", "diagram.special.preview.pinnedParts"] {
            assert!(losses.frame.iter().any(|row| row.removed && row.text == app.lang().t(key)), "{key}");
        }
        assert!(losses.unlisted.is_empty());
    }

    #[test]
    fn r3_retained_marker_accounts_for_settings_outside_launch_fields() {
        let mut app = preview_fixture(&egui::Context::default());
        let configuration: Value = serde_json::from_str(include_str!("../../../../../../examples/tandem-two-station-study.json")).unwrap();
        let marker = app.engine.operation("project.special_frame.apply", json!({
            "family":"tandem", "variant":"diamond", "configuration":configuration
        })).unwrap();
        assert!(app.load(marker, None, "opened", true));
        app.open_command("special");
        let mut next = app.doc().document.clone();
        next["special_frame"]["configuration"]["timing_captain_teeth"] = json!(44);
        let changes = delta(&app, &app.form().unwrap(), &next);
        assert!(changes.frame.iter().any(|row| !row.removed && row.text == app.lang().t("diagram.special.preview.markerSettings")));
        assert!(changes.unlisted.is_empty());
    }

    #[test]
    fn r3_only_authored_rear_triangle_changes_need_a_row() {
        let mut app = preview_fixture(&egui::Context::default());
        let mut source = app.doc().document.clone();
        source["frame"]["geometry"]["rear_triangle"] = json!({
            "dropouts":{"plate_thickness_mm":9,"interface_check":{"width":11}},
            "clearance":{"width":10}
        });
        app.doc_mut().document = source.clone();
        source["frame"]["geometry"]["rear_triangle"]["clearance"]["width"] = json!(12);
        source["frame"]["geometry"]["rear_triangle"]["dropouts"]["interface_check"]["width"] = json!(13);
        assert!(delta(&app, &app.form().unwrap(), &source).frame.is_empty());
        source["frame"]["geometry"].as_object_mut().unwrap().remove("rear_triangle");
        let losses = delta(&app, &app.form().unwrap(), &source);
        assert!(losses.frame.iter().any(|row| row.removed && row.text == app.lang().t("cmd.rear")));
        assert!(losses.unlisted.is_empty());
    }

    fn preview_window() -> egui_kittest::Harness<'static, Option<BikeCraftApp>> {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(460.0, 280.0)).build_ui_state(
            |ui, app: &mut Option<BikeCraftApp>| app.get_or_insert_with(|| preview_fixture(ui.ctx())).ui(ui),
            None,
        );
        h.state_mut().as_mut().unwrap().form_select("family", "long_john".into());
        h.run_steps(5);
        h
    }

    #[test]
    fn r3_short_summary_still_announces_counts() {
        let mut h = preview_window();
        let preview = h.state_mut().as_mut().unwrap().panel_mut().unwrap().special_preview.as_mut().unwrap();
        preview.delta.summary = "Rimossi: 100 · Cambiati: 200 · Quote: 300".into();
        h.run_steps(3);
        let button = h.get_by_label_contains("Vedi cosa cambia");
        assert!(button.accesskit_node().label().unwrap().contains("Quote: 300"));
    }

    #[test]
    fn r3_wrapped_refusal_sits_above_buttons() {
        let mut h = preview_window();
        let preview = h.state_mut().as_mut().unwrap().panel_mut().unwrap().special_preview.as_mut().unwrap();
        let reason = "La modifica non entra nel telaio. Controlla la posizione dei tubi, gli attacchi, la ruota anteriore e la distanza dal pianale. ".repeat(3);
        preview.result = Err(reason.clone());
        preview.failure = None;
        h.run_steps(3);
        let refusal = h.get_by_label(&reason).rect();
        let button = h.get_by_role_and_label(egui::Role::Button, "Conferma conversione").rect();
        assert!(button.top() - refusal.bottom() < 24.0, "{button:?} {refusal:?}");
    }

    #[test]
    fn r3_unchanged_tyre_description_is_omitted() {
        let app = preview_fixture(&egui::Context::default());
        let mut doc = app.doc().document.clone();
        doc["wheels"]["front"]["tire_bsd_mm"] = json!(559);
        let changes = delta(&app, &app.form().unwrap(), &doc);
        let tire = app.doc().document["wheels"]["front"]["tire_label"].as_str().unwrap();
        assert!(!changes.parts[0].text.contains(tire));
    }

    #[test]
    fn r3_tyre_height_is_inline_when_it_changes_on_its_own() {
        let mut app = preview_fixture(&egui::Context::default());
        let mut doc = app.doc().document.clone();
        doc["wheels"]["front"]["tire_bsd_mm"] = json!(559);
        doc["wheels"]["front"]["tire_height_mm"] = json!(50);
        let changes = delta(&app, &app.form().unwrap(), &doc);
        assert!(changes.parts[0].text.contains("622 × 42 mm (h 42) → 559 × 42 mm (h 50)"), "{}", changes.parts[0].text);
        app.settings.units = crate::settings::Units::Inches;
        let changes = delta(&app, &app.form().unwrap(), &doc);
        assert!(changes.parts[0].text.contains("24,49 × 1,65 in (h 1,65) → 22,01 × 1,65 in (h 1,97)"), "{}", changes.parts[0].text);
    }

    #[test]
    fn r3_preview_starts_with_the_first_group() {
        let h = preview_window();
        assert!(h.query_by_label("Cosa cambia").is_none());
        assert!(h.query_by_label("Componenti montati").is_some());
    }

    #[test]
    fn special_preview_accounts_for_every_changed_populated_key() {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Default::default(), false);
        let fixture = |name| -> Value {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../examples/{name}.json"));
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
        };
        let mut boost = fixture("gravel-mass");
        boost["wheels"]["front"]["hub_old_mm"] = json!(110);
        boost["front_end"]["fork_hub_old_mm"] = json!(110);
        boost["component_presets"] = json!({"fork": {"catalog_version":1, "id":"coverage-fork", "brand":"Coverage", "model":"Fork",
            "variant":"Test", "parameters":{"steerer_diameter_mm":28.6}, "interfaces":{"upper_steerer":28.6, "crown_race_seat":30}}});
        boost = app.engine.operation("project.kinematics.apply", json!({
            "document":boost, "study":crate::kinematics::Preset::Horst.study()
        })).unwrap();
        let mut pinned = fixture("gravel-drivetrain");
        pinned["previous_drivetrain"] = json!({"drivetrain":pinned["drivetrain"]});
        pinned = app.engine.query("project.drivetrain_lab.save", json!({
            "document":pinned, "study":{"personal_margin_percent":9}
        })).unwrap()["document"].clone();
        let fork = serde_json::from_str(include_str!("../../../../../../tests/fixtures/parts/v1/fork-measured.bcpart.json")).unwrap();
        let pinned = bikecraft_core::parts::apply(
            &pinned, "fork", &fork, bikecraft_core::parts::Origin::User, &Value::Null, app.engine.resources(),
        ).unwrap()["document"].clone();
        let mut built = fixture("braced-diamond-study");
        let mut road = app.engine.new_project("road", "en").unwrap();
        road["geometry"]["topology"] = built["topology"].take();
        road["geometry"]["seat_sleeve"] = json!({"length_mm":45, "wall_mm":1});
        road["geometry"]["seat_sleeve_lower"] = json!({"length_mm":35, "wall_mm":1});
        road["geometry"]["seat_slot"] = json!({"length_mm":26, "width_mm":2.5});
        road["geometry"]["gussets"] = json!([{"id":"head-gusset","joint":"down_head","length_mm":25,"height_mm":20,"thickness_mm":1}]);
        road["appearance"] = json!({"base":"#d62ab5"});
        road["dimension_layout"] = json!({"stack":-3});
        road["inspection"] = json!({"records":[{"id":"workshop", "measured_on":"2026-12-20", "revision":"a".repeat(64),
            "readings":[{"id":"head_angle", "unit":"deg", "design":73.0, "measured":72.9, "tolerance":0.5}]}]});
        let mut graded = json!({"action":"preview","document":road,"rules":{"base":"M","smaller":0,"larger":1,"up":[10,5,10]}});
        let run = |payload: &Value| bikecraft_core::size_run::run(payload, app.engine.resources()).unwrap();
        graded["expected"] = run(&graded)["expected"].clone();
        graded["action"] = json!("apply");
        let graded = run(&graded)["document"].clone();
        road["constraints"]["bb_mode"] = json!("bb_height");
        let mut yoke = app.engine.new_project("road", "en").unwrap();
        yoke["geometry"]["chainstay_layout"] = json!("legacy_yoke");
        yoke["geometry"]["joining"] = json!({"default":{"method":"tig","gap_mm":0.2}});
        let mut step = app.engine.new_project("road", "en").unwrap();
        step["geometry"]["topology"] = json!({"step_through":{"spacing_diameters":1.6,"head_offset_mm":1,"seat_offset_mm":2}});
        let mut rear = fixture("rear-chain-braced-study");
        rear["rear_triangle"]["dropouts"]["plate_thickness_mm"] = json!(9);
        let marker = app.engine.operation("project.special_frame.apply", json!({
            "family":"tandem", "variant":"diamond", "configuration":fixture("tandem-two-station-study")
        })).unwrap();
        let mut samples = std::collections::VecDeque::from([
            ("gravel-drivetrain", fixture("gravel-drivetrain")),
            ("gravel-seating", fixture("gravel-seating")),
            ("gravel-mass", fixture("gravel-mass")),
            ("albarda-custom-assembly", fixture("albarda-custom-assembly")),
            ("boost", boost),
            ("advanced-tubing", fixture("advanced-tubing")),
            ("built Road", road),
            ("graded Road", graded),
            ("legacy yoke", yoke),
            ("pinned fork and drivetrain studies", pinned),
            ("tuned step-through", step),
            ("authored rear triangle", rear),
            ("marker Tandem", marker),
        ].map(|(name, document)| (name.to_owned(), document)));
        let mut exercised = std::collections::BTreeSet::new();
        let mut coverage = std::collections::BTreeSet::new();
        let mut missing = std::collections::BTreeSet::new();
        while let Some((name, source)) = samples.pop_front() {
            assert!(app.load(source, None, "opened", true), "{name}: {:?}", app.toasts.last().map(|toast| &toast.text));
            for family in families() {
                let id = family["id"].as_str().unwrap();
                app.open_command("special");
                app.form_select("family", id.into());
                let unchanged = delta(&app, &app.form().unwrap(), &app.doc().document);
                assert!(unchanged.parts.is_empty() && unchanged.frame.is_empty() && unchanged.other.is_none() && unchanged.dimensions.is_empty());
                for variant in family["variants"].as_array().unwrap() {
                    let variant = variant.as_str().unwrap();
                    let form = app.form().unwrap();
                    let panel = app.panel().unwrap();
                    let mut values = panel.draft.clone();
                    let index = form.fields.iter().position(|f| f.key == "variant").unwrap();
                    values[index] = variant.into();
                    let draft = Draft {
                        app: &app, cmd: "special", form: &form, draft: &values, sel: &panel.sel, edits: vec![], error_field: Default::default(),
                    };
                    let Ok(Some(candidate)) = result(&draft) else { continue };
                    if exercised.insert((id, variant)) {
                        samples.push_back((format!("converted {id}/{variant}"), candidate.document.clone()));
                    }
                    let delta = delta(&app, &form, &candidate.document);
                    if name == "marker Tandem" && id == "tandem" && variant != "diamond" {
                        assert!(candidate.document["special_frame"].is_object());
                    }
                    missing.extend(delta.unlisted.into_iter().map(|path| format!("{name} → {id}/{variant}: {path}")));
                    coverage.extend(delta.covered);
                }
                app.close_panel();
            }
        }
        assert_eq!(exercised.len(), families().map(|f| f["variants"].as_array().unwrap().len()).sum::<usize>());
        for key in ["root/wheels/front", "root/suspension_kinematics", "frame/constraints", "geometry/chainstay_layout",
            "geometry/seat_sleeve", "geometry/seat_sleeve_lower", "geometry/seat_slot", "geometry/gussets", "geometry/tube_overrides",
            "geometry/topology/extra_tubes/traverso-diamante", "frame/size_family",
            "root/previous_drivetrain", "root/drivetrain_lab", "geometry/parts_used", "geometry/rear_triangle"] {
            assert!(coverage.contains(key), "fixture never changed {key}");
        }
        assert!(missing.is_empty(), "{missing:#?}");
    }
}
