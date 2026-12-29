//! The conversion solve and preview body, loaded with the panel drawings Online.

use super::*;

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
    let removed = lang.t("diagram.special.preview.removed");
    let replaced = lang.t("diagram.special.preview.replaced");
    let number = |value: &Value, unit| value.as_f64()
        .map(|v| crate::forms::with_unit(lang, units, unit, format(lang, units, unit, v)))
        .unwrap_or_else(|| "—".into());
    for (side, label) in [("front", "wheel.front"), ("rear", "wheel.rear")] {
        let old = &source["wheels"][side];
        let new = &next["wheels"][side];
        if !old.is_object() || old == new {
            continue;
        }
        let wheel_size = |wheel: &Value| {
            format!("{} × {}", number(&wheel["tire_bsd_mm"], Unit::Mm), number(&wheel["tire_width_mm"], Unit::Mm))
        };
        let wheel_detail = |wheel: &Value| [
            wheel["tire_label"].as_str(), wheel["rim_label"].as_str(), wheel["hub_label"].as_str(),
        ].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let label = lang.t(label);
        let old_size = wheel_size(old);
        let old_detail = wheel_detail(old);
        if !new.is_object() {
            delta.parts.push(format!("{label} · {old_size} · {removed}"));
            continue;
        }
        let new_size = wheel_size(new);
        let new_detail = wheel_detail(new);
        let size = if old_size == new_size { old_size } else { format!("{old_size} → {new_size}") };
        let detail = if old_detail == new_detail {
            ["tire_height_mm", "hub_old_mm", "rim_internal_width_mm", "rim_width_mm", "rim_depth_mm", "hub_diameter_mm", "axle_diameter_mm"]
                .into_iter().find_map(|key| {
                    let (a, b) = (number(&old[key], Unit::Mm), number(&new[key], Unit::Mm));
                    (a != b).then(|| format!("{} · {a} → {b}", lang.t(&format!("wheel.{key}"))))
                }).unwrap_or(new_detail)
        } else {
            format!("{} → {}", if old_detail.is_empty() { "—" } else { &old_detail }, if new_detail.is_empty() { "—" } else { &new_detail })
        };
        let detail = if detail.is_empty() { String::new() } else { format!(" · {detail}") };
        delta.parts.push(format!("{label} · {size}{detail} · {replaced}"));
    }
    let present = |value: &Value| match value {
        Value::Array(rows) => !rows.is_empty(),
        Value::Object(rows) => !rows.is_empty(),
        _ => !value.is_null(),
    };
    for (key, label) in [
        ("front_end", "cmd.handlebar"), ("seating", "cmd.saddle"), ("drivetrain", "tab.trasmissione"),
        ("brakes", "cmd.brakes"), ("rider", "cmd.rider_profile"), ("accessories", "group.accessori"),
        ("fenders", "cmd.fenders"), ("pump", "cmd.pump"), ("rack", "cmd.rack"),
        ("cables", "cmd.routing"), ("cargo", "group.cargo"),
    ] {
        if present(&source[key]) && source[key] != next[key] {
            let action = if present(&next[key]) { replaced } else { removed };
            delta.parts.push(format!("{} · {action}", lang.t(label)));
        }
    }
    if present(&before["headset_standard"]) && before["headset_standard"] != after["headset_standard"] {
        let standard = &before["headset_standard"];
        let detail = [standard["upper"].as_str(), standard["lower"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(" / ");
        delta.frame.push(format!("{} · {detail} · {removed}", lang.t("cmd.headset")));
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
            let detail = new.as_str().map_or_else(|| removed.to_owned(), localized);
            delta.frame.push(format!("{} · {tube} · {} → {detail}", lang.t("cmd.material"), localized(material)));
        }
    }
    if before["special_frame"].is_object() && !after["special_frame"].is_object() {
        delta.frame.push(lang.t("diagram.special.preview.markerLost").into());
    }
    for (key, study) in before["studies"].as_object().into_iter().flatten() {
        let next_study = &after["studies"][key];
        if present(study) && study != next_study {
            let action = if present(next_study) { replaced } else { removed };
            let label = lang.find(&format!("cmd.{key}")).unwrap_or_else(|| lang.t("tab.studi"));
            delta.frame.push(format!("{label} · {action}"));
        }
    }
    if present(&before["drawing_annotations"]) && before["drawing_annotations"] != after["drawing_annotations"] {
        let action = if present(&after["drawing_annotations"]) { replaced } else { removed };
        delta.frame.push(format!("{} · {action}", lang.t("annotation.item")));
    }
    if old_geo["name"] != new_geo["name"] {
        let old = old_geo["name"].as_str().unwrap_or("—");
        let new = new_geo["name"].as_str().unwrap_or("—");
        delta.frame.push(format!("{} · {old} → {new}", lang.t("project.name")));
    }
    for field in &form.fields {
        if let Some(key) = field.key.strip_prefix("cfg.") {
            let unit = field.unit().unwrap_or(Unit::Plain);
            let (old, new) = (number(&old_config[key], unit), number(&new_config[key], unit));
            if old != new {
                let letter = field.letter.unwrap_or(' ');
                delta.dimensions.push(format!("{letter} · {} · {old} → {new}", field.label));
            }
        }
    }
    for key in [
        "reach", "stack", "head_angle", "seat_angle", "chainstay", "bb_drop", "seat_length",
        "head_length", "head_id", "head_od", "front_center", "fork_length", "fork_offset",
        "front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "rear_old", "rear_tire_width",
        "seat_joint_inset", "seat_od", "seat_wall", "bb_width", "bb_od", "lower_headset_stack",
        "seat_bend_height", "seat_bend_offset", "top_joint_inset", "down_joint_inset",
    ] {
        // The destination drawing already names these two launch fields.
        if new_config[key].is_number() && form.field(&format!("cfg.{key}")).is_some() {
            continue;
        }
        let unit = if key.ends_with("_angle") { Unit::Deg } else { Unit::Mm };
        let (old, new) = (number(&old_geo[key], unit), number(&new_geo[key], unit));
        if old != new {
            if let Some(label) = lang.find(&format!("geometry.field.{key}")).or_else(|| lang.find(&format!("field.{key}"))) {
                delta.dimensions.push(format!("{label} · {old} → {new}"));
            }
        }
    }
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
        ["front", "rear"].into_iter().any(|side| !source["wheels"][side].is_null() && source["wheels"][side] != next["wheels"][side]);
    let dropped = source["assembly_version"].is_number()
        && (removed_wheel
            || result["reset"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|key| key.as_str().is_some_and(|key| source.get(key).is_some_and(|part| !part.is_null()) && next[key].is_null())));
    // D12: a conversion that drops the saved headset standard must say so,
    // on frame-only documents too (the parts notice above needs an assembly).
    let headset_dropped = result["reset"].as_array().into_iter().flatten().any(|key| key.as_str() == Some("headset_standard"));
    Ok((next != *source).then_some(SpecialCandidate { document: next, summary, dropped, headset_dropped }))
}

#[inline(never)]
pub(in crate::forms) fn draw(app: &BikeCraftApp, ui: &mut egui::Ui, delta: &SpecialDelta) {
    let lang = app.lang();
    ui.separator();
    ui.label(egui::RichText::new(lang.t("diagram.special.preview.title")).strong());
    if !delta.parts.is_empty() {
        ui.label(egui::RichText::new(lang.t("diagram.special.preview.parts")).strong());
        for row in &delta.parts {
            ui.label(row);
        }
    }
    for row in &delta.frame {
        ui.label(row);
    }
    if !delta.dimensions.is_empty() {
        let count = delta.dimensions.len().to_string();
        let title = lang.f("diagram.special.preview.dimensions", &[("n", &count)]);
        egui::CollapsingHeader::new(title).id_salt(("special-dimensions", app.panel().unwrap().opened)).show(ui, |ui| {
            for row in &delta.dimensions {
                ui.label(row);
            }
        });
    }
}
