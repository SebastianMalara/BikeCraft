//! The conversion solve and preview body, loaded with the panel drawings Online.

use super::*;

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
        "headset_standard" => "cmd.headset",
        "bb_standard" => "features.bb.standard",
        "top_tube" => "geometry.field.top_tube",
        "down_tube" => "geometry.field.down_tube",
        _ => return None,
    })
}

macro_rules! covered {
    ($delta:ident, $($arg:tt)*) => {
        #[cfg(test)]
        $delta.covered.insert(format!($($arg)*));
    };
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
    let number = |value: &Value, unit| value.as_f64()
        .map(|v| crate::forms::with_unit(lang, units, unit, format(lang, units, unit, v)))
        .unwrap_or_else(|| "—".into());
    for (side, label) in [("front", "wheel.front"), ("rear", "wheel.rear")] {
        let old = &source["wheels"][side];
        let new = &next["wheels"][side];
        if !present(old) || old == new {
            continue;
        }
        covered!(delta, "root/wheels/{side}");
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
            delta.parts.push(SpecialRow { removed: true, text: format!("{label} · {old_size}") });
            continue;
        }
        let new_size = wheel_size(new);
        let new_detail = wheel_detail(new);
        let size = if old_size == new_size { old_size } else { format!("{old_size} → {new_size}") };
        let detail = if old_detail == new_detail {
            ["tire_height_mm", "hub_old_mm", "rim_internal_width_mm", "rim_width_mm", "rim_depth_mm", "hub_diameter_mm", "axle_diameter_mm"]
                .into_iter().find_map(|key| {
                    let (a, b) = (number(&old[key], Unit::Mm), number(&new[key], Unit::Mm));
                    if key == "tire_height_mm" && a == number(&old["tire_width_mm"], Unit::Mm) && b == number(&new["tire_width_mm"], Unit::Mm) {
                        return None;
                    }
                    (a != b).then(|| format!("{} · {a} → {b}", lang.t(&format!("wheel.{key}"))))
                }).unwrap_or(new_detail)
        } else {
            format!("{} → {}", if old_detail.is_empty() { "—" } else { &old_detail }, if new_detail.is_empty() { "—" } else { &new_detail })
        };
        let detail = if detail.is_empty() { String::new() } else { format!(" · {detail}") };
        delta.parts.push(SpecialRow { removed: false, text: format!("{label} · {size}{detail}") });
    }
    for (key, _, new) in changed(source, next) {
        if let Some(label) = component_label(key) {
            delta.parts.push(SpecialRow { removed: !present(new), text: lang.t(label).into() });
            covered!(delta, "root/{key}");
        }
    }
    if present(&source["suspension_kinematics"]) && source["suspension_kinematics"] != next["suspension_kinematics"] {
        delta.frame.push(SpecialRow { removed: !present(&next["suspension_kinematics"]), text: lang.t("cmd.kinematics").into() });
        covered!(delta, "root/suspension_kinematics");
    }
    for (key, _, new) in changed(before, after) {
        if let Some(label) = project_label(key) {
            delta.frame.push(SpecialRow { removed: !present(new), text: lang.t(label).into() });
            covered!(delta, "frame/{key}");
        }
    }
    if present(&before["headset_standard"]) && before["headset_standard"] != after["headset_standard"] {
        let standard = &before["headset_standard"];
        let detail = [standard["upper"].as_str(), standard["lower"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(" / ");
        let text = if detail.is_empty() { lang.t("cmd.headset").into() } else { format!("{} · {detail}", lang.t("cmd.headset")) };
        delta.frame.push(SpecialRow { removed: !present(&after["headset_standard"]), text });
        covered!(delta, "frame/headset_standard");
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
            covered!(delta, "geometry/member_materials/{key}");
        }
    }
    if before["special_frame"].is_object() && !after["special_frame"].is_object() {
        delta.frame.push(SpecialRow { removed: true, text: lang.t("diagram.special.preview.markerLost").into() });
        covered!(delta, "frame/special_frame");
    }
    for (key, study) in before["studies"].as_object().into_iter().flatten() {
        let next_study = &after["studies"][key];
        if present(study) && study != next_study {
            let label = lang.find(&format!("cmd.{key}")).unwrap_or_else(|| lang.t("tab.studi"));
            delta.frame.push(SpecialRow { removed: !present(next_study), text: label.into() });
            covered!(delta, "frame/studies/{key}");
        }
    }
    if old_geo["name"] != new_geo["name"] {
        let old = old_geo["name"].as_str().unwrap_or("—");
        let new = new_geo["name"].as_str().unwrap_or("—");
        delta.frame.push(SpecialRow { removed: false, text: format!("{} · {old} → {new}", lang.t("project.name")) });
        covered!(delta, "geometry/name");
    }
    let tubes = app.tubes();
    for old in old_geo["topology"]["extra_tubes"].as_array().into_iter().flatten() {
        if let Some(id) = old["id"].as_str() {
            let new = new_geo["topology"]["extra_tubes"].as_array().into_iter().flatten().find(|row| row["id"] == id);
            if new != Some(old) {
                delta.frame.push(SpecialRow { removed: new.is_none(), text: extra_tube_label(lang, &tubes, id) });
                covered!(delta, "geometry/topology/extra_tubes/{id}");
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
        }
    }
    for (key, old, new) in changed(old_geo, new_geo) {
        if let Some(label) = construction_label(key) {
            delta.frame.push(SpecialRow { removed: !present(new), text: lang.t(label).into() });
            covered!(delta, "geometry/{key}");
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
                covered!(delta, "geometry/{key}");
            }
        }
    }
    let rows = delta.parts.iter().chain(&delta.frame);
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
    let heading = ui.scope(|ui| widgets::section(ui, lang.t("diagram.special.preview.title"))).response;
    if ui.data_mut(|d| d.remove_temp::<bool>(special_reveal(app.panel().unwrap().opened))).unwrap_or(false) {
        heading.scroll_to_me(Some(egui::Align::Min));
    }
    let t = &app.tokens;
    for (title, rows) in [
        ("diagram.special.preview.parts", &delta.parts),
        ("diagram.special.preview.project", &delta.frame),
    ] {
        if rows.is_empty() && (title != "diagram.special.preview.project" || delta.dimensions.is_empty()) {
            continue;
        }
        widgets::section(ui, lang.t(title));
        // Keep the original order within each state.
        for removed in [true, false] {
            let (state, ink) = if removed {
                (lang.t("diagram.special.preview.removed"), t.error)
            } else {
                (lang.t("diagram.special.preview.replaced"), t.warning)
            };
            for row in rows.iter().filter(|row| row.removed == removed) {
                let mut text = egui::text::LayoutJob::default();
                text.append(state, 0.0, egui::TextFormat::simple(theme::font_semibold(size::FONT_BODY), ink));
                text.append(" · ", 0.0, egui::TextFormat::simple(theme::font(size::FONT_BODY), t.text));
                text.append(&row.text, 0.0, egui::TextFormat::simple(theme::font(size::FONT_BODY), t.text));
                ui.label(text);
            }
        }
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

#[inline(never)]
pub(in crate::forms) fn tandem_schematic(app: &BikeCraftApp, ui: &mut egui::Ui, height: f32) {
    let svg = app.lang().t("diagram.special_tandem.svg");
    crate::form_ui::form_svg(ui, app.engine.svg_options(), "", svg, height, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    // The preview groups a whole user-facing setting in a row. These are the
    // exceptions to that rule: storage metadata, derived geometry, and the
    // family or variant already named by the chooser and schematic.
    const INTERNAL: &[(&str, &str)] = &[
        ("root/assembly_version", "storage envelope"),
        ("frame/schema_version", "storage version"),
        ("frame/units", "storage units"),
        ("frame/conventions", "model coordinate conventions"),
        ("frame/origin_format", "file provenance"),
        ("frame/evidence", "metadata for the values themselves"),
        ("geometry/source_id", "starter provenance"),
        ("geometry/rear_triangle", "derived rear-triangle representation"),
        ("geometry/tandem_variant", "chosen variant"),
        ("geometry/front_cargo", "chosen family and variant"),
        ("geometry/longtail", "family and launch dimensions"),
        ("geometry/topology/joints", "named variant's solved joints"),
        ("geometry/topology/omit_top_tube", "named variant topology"),
        ("geometry/topology/omit_down_tube", "named variant topology"),
        ("geometry/topology/step_through", "named variant topology"),
    ];

    fn check_changes(
        scope: &str, old: &Value, new: &Value, delta: &SpecialDelta, app: &BikeCraftApp, missing: &mut Vec<String>,
    ) {
        for (key, before, after) in changed(old, new) {
            let path = format!("{scope}/{key}");
            match path.as_str() {
                "root/frame" | "frame/geometry" | "root/wheels" | "frame/studies" | "geometry/member_materials" | "geometry/topology" => {
                    if before.is_object() {
                        let scope = match path.as_str() {
                            "root/frame" => "frame",
                            "frame/geometry" => "geometry",
                            _ => &path,
                        };
                        let destination = if path == "root/frame" { engine::frame(new) } else { after };
                        check_changes(scope, before, destination, delta, app, missing);
                    }
                }
                "geometry/topology/extra_tubes" => {
                    for tube in before.as_array().unwrap() {
                        let id = tube["id"].as_str().unwrap();
                        let next = after.as_array().into_iter().flatten().find(|row| row["id"] == id);
                        let path = format!("{path}/{id}");
                        if next != Some(tube) && !delta.covered.contains(&path) {
                            missing.push(path);
                        }
                    }
                }
                "frame/special_frame" if after.is_object() => {} // Variant and shown launch dimensions.
                _ if INTERNAL.iter().any(|(key, _)| *key == path) || delta.covered.contains(&path) => {}
                _ if scope == "geometry" && before.as_f64().zip(after.as_f64()).is_some_and(|(x, y)| {
                    let shown = |n| format(app.lang(), app.settings.units, dimension_unit(key), n);
                    shown(x) == shown(y)
                }) => {} // Sub-display precision.
                _ => missing.push(path),
            }
        }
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
                assert!(unchanged.parts.is_empty() && unchanged.frame.is_empty() && unchanged.dimensions.is_empty());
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
                    let source = &app.doc().document;
                    let delta = delta(&app, &form, &candidate.document);
                    let mut paths = Vec::new();
                    if source["frame"].is_object() {
                        check_changes("root", source, &candidate.document, &delta, &app, &mut paths);
                    } else {
                        check_changes("frame", source, engine::frame(&candidate.document), &delta, &app, &mut paths);
                    }
                    missing.extend(paths.into_iter().map(|path| format!("{name}: {path}")));
                    coverage.extend(delta.covered);
                }
                app.close_panel();
            }
        }
        assert_eq!(exercised.len(), families().map(|f| f["variants"].as_array().unwrap().len()).sum::<usize>());
        for key in ["root/wheels/front", "root/suspension_kinematics", "frame/constraints", "geometry/chainstay_layout",
            "geometry/seat_sleeve", "geometry/seat_sleeve_lower", "geometry/seat_slot", "geometry/gussets", "geometry/tube_overrides",
            "geometry/topology/extra_tubes/traverso-diamante", "frame/size_family"] {
            assert!(coverage.contains(key), "fixture never changed {key}");
        }
        assert!(missing.is_empty(), "{missing:#?}");
    }
}
