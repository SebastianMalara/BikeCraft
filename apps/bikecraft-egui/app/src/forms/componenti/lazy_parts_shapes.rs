//! Parts-only library and datum rows, loaded by the shared Parts door.
use super::*;

fn personal_library(app: &BikeCraftApp) -> Result<Value, String> {
    let Some(text) = load_library_text().map_err(|detail| storage_error(app, &detail))? else {
        return Ok(json!({"library_version":1,"presets":[]}));
    };
    serde_json::from_str(&text).map_err(|e| storage_error(app, &e.to_string()))
}

fn storage_error(app: &BikeCraftApp, detail: &str) -> String {
    app.lang().f("componenti.storageError", &[("detail", detail)])
}

#[cfg(not(target_family = "wasm"))]
fn library_path() -> std::path::PathBuf {
    let dir = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        if cfg!(target_os = "macos") {
            home.join("Library/Application Support")
        } else if cfg!(target_os = "windows") {
            std::env::var_os("APPDATA").map_or_else(|| home.join("AppData/Roaming"), std::path::PathBuf::from)
        } else {
            home.join(".local/share")
        }
    });
    dir.join("BikeCraft/component-library.json")
}

#[cfg(not(target_family = "wasm"))]
fn load_library_text() -> Result<Option<String>, String> {
    match std::fs::read_to_string(library_path()) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(not(target_family = "wasm"))]
fn update_library(app: &BikeCraftApp, additions: &[Value]) -> Result<(), String> {
    use std::io::Write;
    let path = library_path();
    let dir = path.parent().expect("library directory");
    let io = |error: std::io::Error| storage_error(app, &error.to_string());
    std::fs::create_dir_all(dir).map_err(io)?;
    let guard = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("component-library.lock"))
        .map_err(io)?;
    guard.lock().map_err(io)?;
    let text = merge_library(app, additions)?;
    let staged = dir.join(format!("component-library.{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = std::fs::File::create(&staged)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&staged, &path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(staged);
    }
    result.map_err(io)
}

#[cfg(target_family = "wasm")]
fn library_storage() -> Result<web_sys::Storage, String> {
    web_sys::window().ok_or("window")?.local_storage().map_err(|error| format!("{error:?}"))?.ok_or_else(|| "localStorage".into())
}

#[cfg(target_family = "wasm")]
const LIBRARY_KEY: &str = "bikecraft:component-library:v1";

#[cfg(target_family = "wasm")]
fn load_library_text() -> Result<Option<String>, String> {
    library_storage()?.get_item(LIBRARY_KEY).map_err(|error| format!("{error:?}"))
}

#[cfg(target_family = "wasm")]
fn update_library(app: &BikeCraftApp, additions: &[Value]) -> Result<(), String> {
    let text = merge_library(app, additions)?;
    library_storage()
        .map_err(|error| storage_error(app, &error))?
        .set_item(LIBRARY_KEY, &text)
        .map_err(|error| storage_error(app, &format!("{error:?}")))
}

fn preset_id(preset: &Value) -> String {
    format!("{}:{}", string(preset, "id"), preset["revision"])
}

fn merge_library(app: &BikeCraftApp, additions: &[Value]) -> Result<String, String> {
    let saved = personal_library(app)?;
    let known = saved["presets"].as_array().ok_or_else(|| storage_error(app, app.lang().t("componenti.invalidLibrary")))?;
    let mut presets: BTreeMap<_, _> = known.iter().map(|p| (preset_id(p), p.clone())).collect();
    for preset in additions {
        let id = preset_id(preset);
        if presets.get(&id).is_some_and(|p| p != preset) {
            return Err(app.lang().t("componenti.revisionExists").into());
        }
        presets.insert(id, preset.clone());
    }
    let input = json!({"library_version":1,"presets":presets.into_values().collect::<Vec<_>>()});
    let valid = app.engine.query("component.validate_library", json!({"library":input}))?;
    Ok(valid["library"].to_string())
}

fn library_slots(app: &BikeCraftApp, family: &Value) -> Vec<String> {
    let mut slots: Vec<_> = family["slots"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let kind = string(family, "family");
    let doc = &app.doc().document;
    let prefix = match kind {
        "bottle" => "accessory_mount",
        "bottle_cage" => "accessory_cage",
        "accessory_boss" => "accessory_boss",
        _ => "",
    };
    if !prefix.is_empty() {
        slots.extend(
            doc["accessories"].as_array().into_iter().flatten().filter_map(|row| row["id"].as_str()).map(|id| format!("{prefix}:{id}")),
        );
    } else if matches!(kind, "cable_guide" | "cable_stop" | "cable_port" | "cable_clip") {
        let guide_kind = kind.trim_start_matches("cable_");
        slots.extend(
            doc["cables"]["guides"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|row| row["kind"] == guide_kind)
                .filter(|row| match kind {
                    "bottle" => row["equipment"] == "bottle",
                    "bottle_cage" => row["equipment"] == "cage",
                    _ => true,
                })
                .filter_map(|row| row["id"].as_str())
                .map(|id| format!("{kind}:{id}")),
        );
    }
    slots
}

const LIBRARY_MODES: &[(&str, &str)] = &[
    ("parts", "library.part"),
    ("extract", "library.saveCurrent"),
    ("placement", "componenti.placement"),
    ("transfer", "library.transfer"),
];

fn library_name(c: &Ctx, preset: &Value, personal: bool) -> String {
    // Studio's displayName localizes generic built-in presets by their stable id.
    if !personal && preset["revision"] == 1 {
        let key = match string(preset, "id") {
            "generic-fork" => "parts.review.genericFork",
            "generic-hub-front" => "library.builtin.hubFront",
            "generic-hub-rear" => "library.builtin.hubRear",
            "generic-rim-622" => "library.builtin.rim",
            "generic-tire-622" => "library.builtin.tire",
            "generic-bb-shell" => "library.builtin.bbShell",
            "generic-power-housing" => "library.builtin.powerHousing",
            "generic-battery" => "library.builtin.battery",
            "generic-rack-load" => "library.builtin.rackLoad",
            "generic-cable-clip" => "library.family.cable_clip",
            "generic-cable-stop" => "library.builtin.cableStop",
            "generic-cable-port" => "library.builtin.cablePort",
            "generic-cable-guide" => "library.builtin.cableGuide",
            "generic-chainring-set" => "library.builtin.chainringSet",
            "generic-crank-arms" => "library.builtin.crankArms",
            "generic-disc-caliper" => "library.builtin.discCaliper",
            "generic-accessory-boss" => "library.builtin.accessoryBoss",
            "generic-bottle-cage" => "library.builtin.bottleCage",
            "generic-bottle" => "library.builtin.bottle",
            "generic-seat-sleeve" => "library.builtin.seatSleeve",
            "generic-stay-bridge" => "library.builtin.stayBridge",
            "generic-rear-dropout-plate" => "library.builtin.rearDropout",
            "generic-frame-bag" => "library.builtin.frameBag",
            _ => return string(preset, "name").into(),
        };
        return c.t(key);
    }
    string(preset, "name").into()
}

#[inline(never)]
pub(super) fn library(c: &Ctx, form: &mut Form) {
    if !supported(c, form) {
        return;
    }
    let mode = c.sel("library_mode", "parts");
    form.push(selector(c, "library_mode", "componenti.mode", translated(c, LIBRARY_MODES), "parts"));
    if mode == "placement" {
        placement_form(c, form);
        return;
    }
    let personal = personal_library(c.app).unwrap_or_else(|error| {
        form.notes.push(error);
        Value::Null
    });
    if mode == "transfer" {
        if personal.is_object() {
            form.notes.push(c.t("componenti.transferHint"));
            form.push(Field::new("library_json", c.t("componenti.libraryJson"), Kind::Text, c.sel("library_json", &personal.to_string())));
            action(c, form, "library_import", "library.import");
        }
        return;
    }
    let reg = registry(c.app);
    let families = reg["families"].as_array().map_or(&[][..], Vec::as_slice);
    let targets: Vec<_> = families
        .iter()
        .filter_map(|f| {
            let slots = library_slots(c.app, f);
            (!slots.is_empty()).then_some((f, slots))
        })
        .collect();
    let family = selector(
        c,
        "family",
        "library.family",
        targets
            .iter()
            .map(|(f, _)| {
                let kind = string(f, "family");
                (kind.into(), slot_label(c, kind))
            })
            .collect(),
        "wheel",
    );
    let kind = family.value.clone();
    form.push(family);
    let Some((_, slots)) = targets.iter().find(|(f, _)| f["family"] == kind) else { return };
    let slot = selector(
        c,
        "library_slot",
        "library.destination",
        slots.iter().map(|slot| (slot.clone(), slot_label(c, slot))).collect(),
        &slots[0],
    );
    let destination = slot.value.clone();
    form.push(slot);
    inspector(c, form, &[&destination]);
    if mode == "extract" {
        form.notes.push(c.t("library.saveHelp"));
        form.push(Field::new("name", c.t("library.name"), Kind::Text, c.sel("name", "")));
        form.push(Field::new("id", c.t("library.code"), Kind::Text, c.sel("id", "")));
        let mut revision = c.num("revision", "library.revision", Unit::Plain, Some(1.0));
        revision.value = c.sel("revision", &revision.value);
        form.push(revision);
        action(c, form, "library_extract", "library.save");
        return;
    }
    let mut entries = BTreeMap::new();
    for (parts, personal) in [(&reg["presets"], false), (&personal["presets"], true)] {
        for preset in parts.as_array().into_iter().flatten().filter(|row| row["family"] == kind) {
            entries.insert(preset_id(preset), (preset, personal));
        }
    }
    let mut options = vec![(String::new(), c.t("catalogPreset.choose"))];
    options.extend(entries.iter().map(|(id, (preset, personal))| {
        let rev = preset["revision"].to_string();
        (id.clone(), c.lang.f("library.itemRevision", &[("name", &library_name(c, preset, *personal)), ("revision", &rev)]))
    }));
    let pick = selector(c, "preset", "library.part", options, "");
    let preset = entries.get(&pick.value);
    form.push(pick);
    if let Some((preset, personal)) = preset {
        form.info("preset_scope", &c.t("library.part"), c.t(if *personal { "library.personal" } else { "library.builtIn" }));
        action(c, form, "library_review", "library.review");
        let preview = c.sel("library_review", "");
        let revision = c.app.doc().history.revision();
        let fingerprint = json!([revision, &destination, preset]).to_string();
        if let Ok(value) = serde_json::from_str::<Value>(&preview) {
            if value["fingerprint"] == fingerprint {
                let report = &value["result"];
                for (index, warning) in
                    report["warnings"].as_array().into_iter().flatten().filter_map(|v| v.as_str().or(v["message"].as_str())).enumerate()
                {
                    let key = match warning {
                        "Promoted frame to assembly with generic wheel assumptions." => "parts.review.assumedWheels",
                        "Added generic front_end assumptions." => "parts.review.assumedFrontEnd",
                        "Front hub fit checks OLD only; fork axle diameter is unknown." => "parts.review.frontHubFit",
                        _ => "",
                    };
                    let message = if key.is_empty() { warning } else { c.lang.t(key) };
                    form.info(&format!("library_warning_{index}"), message, String::new());
                }
                let changes = report["changes"].as_array().map_or(&[][..], Vec::as_slice);
                let mut rows = Vec::new();
                // Promotion nests the existing frame under /frame. Compare those values
                // in place, so unchanged geometry doesn't appear removed and added.
                let promoted = changes.iter().find(|row| row["path"] == "/frame" && row["before"].is_null());
                for change in changes {
                    let path = string(change, "path");
                    if let Some(promotion) = promoted {
                        let frame = &promotion["after"];
                        if path == "/frame" {
                            let old = &c.app.doc().document;
                            let before = frame
                                .as_object()
                                .into_iter()
                                .flatten()
                                .filter_map(|(key, _)| old.get(key).map(|value| (key.clone(), value.clone())))
                                .collect();
                            review_rows(c, &kind, path, &Value::Object(before), frame, &mut rows);
                            continue;
                        }
                        if change["after"].is_null() && path.strip_prefix('/').is_some_and(|key| frame.get(key).is_some()) {
                            continue;
                        }
                    }
                    review_rows(c, &kind, path, &change["before"], &change["after"], &mut rows);
                }
                show_rows(form, &c.t("library.preview"), rows);
                if !changes.is_empty() {
                    action(c, form, "library_apply", "library.apply");
                }
            }
        }
        let mut rows = Vec::new();
        parameter_rows(c, &kind, "preset", &preset["parameters"], &mut rows);
        show_rows(form, &c.t("library.parameters"), rows);
    }
}

fn panel_text(app: &BikeCraftApp, key: &str) -> Option<String> {
    let panel = app.panel()?;
    let form = app.form()?;
    let _ = form.field(key)?;
    panel.draft_keys.iter().zip(&panel.draft).find(|(k, _)| k.as_str() == key).map(|(_, v)| v.trim().to_owned())
}

#[inline(never)]
pub(super) fn library_action(app: &mut BikeCraftApp, action: &str) -> Outcome {
    let panel = app.panel().unwrap();
    let form = crate::forms::build(app, panel.cmd, &panel.sel);
    let Some(slot) = form.field("library_slot").map(|field| field.value.as_str()) else {
        return match action {
            "library_place" => {
                let mut number = |key, unit| {
                    let text = panel_text(app, key).unwrap_or_default();
                    crate::forms::parse(app.settings.units, unit, &text).ok_or_else(|| {
                        let error = app.lang().f("field_invalid", &[("field", &form.field(key).unwrap().label), ("text", &text)]);
                        app.invalid_panel_field(key, error)
                    })
                };
                let roll = number("roll_deg", Unit::Deg)?;
                let offset = number("offset_mm", Unit::Mm)?;
                let facing = panel_text(app, "facing").unwrap_or_else(|| "same".into());
                let result = placement(app, &app.panel().unwrap().sel, roll, offset, &facing)?;
                remember_shape_input(app);
                let panel = app.panel().unwrap();
                let input = alignment_input(app, &panel.sel, &form);
                let stored = json!({"input":input,"matrix":result["matrix4x4"]});
                app.panel_mut().unwrap().sel.insert("placement_result".into(), stored.to_string());
                app.refresh_draft();
                Ok(None)
            }
            "library_import" => {
                let raw = panel_text(app, "library_json").unwrap_or_default();
                let input: Value = serde_json::from_str(&raw)
                    .map_err(|_| app.invalid_panel_field("library_json", app.lang().t("componenti.invalidLibrary").into()))?;
                let valid = app
                    .engine
                    .query("component.validate_library", json!({"library":input}))
                    .map_err(|error| app.invalid_panel_field("library_json", error))?;
                update_library(app, valid["library"]["presets"].as_array().map_or(&[], Vec::as_slice))
                    .map_err(|error| library_conflict(app, "library_json", error))?;
                app.panel_mut().unwrap().sel.remove("library_json");
                app.reset_draft();
                app.toast(app.lang().t("library.saved"), false);
                Ok(None)
            }
            _ => Ok(None),
        };
    };
    if action == "library_extract" {
        // Studio's library-save-form extracts, then stores a personal revision.
        let name = panel_text(app, "name").unwrap_or_default();
        let id = panel_text(app, "id").unwrap_or_default();
        for (key, text) in [("name", &name), ("id", &id)] {
            if text.trim().is_empty() || text.chars().count() > 200 {
                let label = form.field(key).map_or(key, |field| field.label.as_str());
                let message = app.lang().f("componenti.invalidIdentity", &[("field", label)]);
                return Err(app.invalid_panel_field(key, message));
            }
        }
        let revision = panel_text(app, "revision")
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| (1..=1_000_000).contains(value))
            .ok_or_else(|| app.invalid_panel_field("revision", app.lang().t("componenti.invalidRevision").into()))?;
        let result = app
            .engine
            .query("component.extract", json!({"document":app.doc().document,"slot":slot,"id":id,"name":name,"revision":revision}))?;
        let preset = &result["preset"];
        update_library(app, std::slice::from_ref(preset)).map_err(|error| library_conflict(app, "revision", error))?;
        app.form_select("preset", preset_id(preset));
        app.form_select("library_mode", "parts".into());
        app.toast(app.lang().t("library.saved"), false);
        return Ok(None);
    }
    let Some(id) = form.field("preset").map(|field| field.value.as_str()).filter(|id| !id.is_empty()) else { return Ok(None) };
    let personal = personal_library(app)?;
    let preset = personal["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(registry(app)["presets"].as_array().into_iter().flatten())
        .find(|preset| preset_id(preset) == id)
        .ok_or_else(|| app.lang().t("catalogPreset.chooseVariant").to_string())?;
    let payload = json!({"document":app.doc().document,"slot":slot,"preset":preset});
    let revision = app.doc().history.revision();
    let fingerprint = json!([revision, slot, preset]).to_string();
    match action {
        "library_review" => {
            // Studio's library preview runs component.apply without changing the
            // project. Confirming uses the same payload and adds one undo step.
            let result = app.engine.query("component.apply", payload)?;
            let report = json!({"fingerprint":fingerprint,"result":{"changes":result["changes"],"warnings":result["warnings"]}});
            app.form_select("library_review", report.to_string());
            Ok(None)
        }
        "library_apply" if form.field("library_apply").is_some() => app.engine.operation("component.apply", payload).map(Some),
        _ => Ok(None),
    }
}

fn library_conflict(app: &mut BikeCraftApp, field: &str, error: String) -> String {
    if error == app.lang().t("componenti.revisionExists") { app.invalid_panel_field(field, error) } else { error }
}

const POINTS: &[(&str, &str)] = &[
    ("bb", "componenti.bb"),
    ("head_top", "componenti.headTop"),
    ("seat_top", "componenti.seatTop"),
    ("front_axle", "componenti.frontAxle"),
    ("rear_axle", "componenti.rearAxle"),
];

fn placement_form(c: &Ctx, form: &mut Form) {
    form.diagram = Some("parts_alignment");
    for (field, label, default) in [("source", "componenti.sourceDatum", "bb"), ("target", "componenti.targetDatum", "head_top")] {
        let options: Vec<_> = POINTS.iter().filter(|(point, _)| c.scene()["ground_points"][*point].is_array()).copied().collect();
        form.push(selector(c, field, label, translated(c, &options), default).letter(if field == "source" { 'A' } else { 'B' }));
    }
    form.notes.push(c.t("componenti.placementHelp"));
    form.push(choice(c, "facing", "componenti.facing", &[("same", "componenti.same"), ("opposed", "componenti.opposed")], "same"));
    for (key, label, unit, letter) in [("roll_deg", "componenti.roll", Unit::Deg, 'C'), ("offset_mm", "componenti.offset", Unit::Mm, 'D')] {
        let mut field = c.num(key, label, unit, Some(0.0)).letter(letter);
        field.value = c.sel(key, &field.value);
        form.push(field);
    }
    action(c, form, "library_place", "componenti.place");
    if let Ok(result) = serde_json::from_str::<Value>(&c.sel("placement_result", "")) {
        if result["input"] == alignment_input(c.app, c.sel, form) {
            let entries = result["matrix"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_array)
                .map(|r| {
                    r.iter().map(|value| crate::forms::format(c.lang, c.units, Unit::Plain, value.as_f64().unwrap_or_default())).collect()
                })
                .collect();
            table(
                c,
                form,
                "placement_matrix",
                "componenti.transform",
                &["componenti.x", "componenti.y", "componenti.z", "componenti.offset"],
                entries,
            );
        }
    }
}

fn placement(app: &BikeCraftApp, sel: &BTreeMap<String, String>, roll: f64, offset: f64, facing: &str) -> Result<Value, String> {
    // component.place returns a rigid alignment, separately from component.apply,
    // which actually installs a preset in the selected destination.
    let points = &app.doc().drawing.scene["ground_points"];
    let datum = |key, fallback| {
        let id = sel.get(key).map_or(fallback, String::as_str);
        json!({"name":id,"origin_mm":points[id],"basis":"derived"})
    };
    app.engine.query(
        "component.place",
        json!({"request":{
            "source":datum("source","bb"),"target":datum("target","head_top"),"roll_deg":roll,"offset_mm":offset,"facing":facing,
        }}),
    )
}

fn alignment_input(app: &BikeCraftApp, sel: &BTreeMap<String, String>, form: &Form) -> Value {
    let source = form.field("source").map(|f| f.value.as_str());
    let target = form.field("target").map(|f| f.value.as_str());
    let value = |key| {
        let typed = app.panel().and_then(|p| p.draft_keys.iter().zip(&p.draft).find(|(k, _)| k.as_str() == key).map(|(_, v)| v.as_str()));
        typed.or_else(|| sel.get(key).map(String::as_str)).or_else(|| form.field(key).map(|f| f.value.as_str()))
    };
    json!([app.doc().history.revision(), source, target, value("facing"), value("roll_deg"), value("offset_mm")])
}
fn display_value(c: &Ctx, key: &str, val: &Value) -> String {
    if let Some(string) = val.as_str() {
        return string.into();
    }
    if val.is_null() {
        return "—".into();
    }
    if let Some(value) = val.as_f64() {
        let frame_length = matches!(
            key,
            "fork_length"
                | "fork_offset"
                | "lower_headset_stack"
                | "bb_width"
                | "bb_od"
                | "bb_bore"
                | "rear_old"
                | "reach"
                | "stack"
                | "head_length"
                | "seat_length"
                | "chainstay"
                | "bb_drop"
                | "head_od"
                | "head_upper_od"
                | "head_id"
                | "seat_od"
                | "seat_wall"
                | "front_bsd"
                | "rear_bsd"
                | "front_tire_height"
                | "rear_tire_height"
                | "rear_tire_width"
        );
        if key.ends_with("_mm") || frame_length {
            return c.mm(Some(value));
        }
        if key.ends_with("_deg") || matches!(key, "head_angle" | "seat_angle") {
            return format!("{}°", crate::forms::format(c.lang, c.units, Unit::Deg, value));
        }
    }
    if let Some(value) = val.as_bool() {
        return c.t(if value { "componenti.yes" } else { "componenti.no" });
    }
    val.to_string()
}

fn label_field(c: &Ctx, key: &str) -> String {
    let key = key.rsplit('/').find(|s| s.parse::<usize>().is_err()).unwrap_or(key);
    match key {
        "assembly_version" => return c.t("parts.review.assemblyVersion"),
        "drop_hand_position" => return c.t("front.handPosition"),
        "spacer_stack_mm" => return c.t("parts.review.spacerStack"),
        _ => {}
    }
    for prefix in ["library.field", "geometry.field", "front", "seat", "wheel"] {
        let message = format!("{prefix}.{key}");
        if c.lang.has(&message) {
            return c.t(&message);
        }
    }
    key.trim_end_matches("_mm").trim_end_matches("_deg").replace('_', " ")
}

struct Row {
    path: String,
    label: String,
    value: String,
    datum: Option<(&'static str, String)>,
}

#[inline(never)]
pub(super) fn catalog_details(c: &Ctx, form: &mut Form, snapshot: &Value) {
    let family = string(snapshot, "family");
    let mut rows = Vec::new();
    parameter_rows(c, family, "catalog", &snapshot["parameters"], &mut rows);
    for (label, value) in snapshot["other"].as_object().into_iter().flatten() {
        let field = match label.as_str() {
            "catalogPreset.uncut" => "uncut_steerer",
            "catalogPreset.clearance" => "tire_clearance",
            "catalogPreset.stock" => "stock_length",
            "catalogPreset.outside" => "outside_width",
            "catalogPreset.tails" => "tail_width",
            _ => "",
        };
        rows.push(Row {
            path: format!("facts/{label}"),
            label: c.t(label),
            value: if value.is_null() {
                c.t("catalogPreset.unpublished")
            } else {
                if field.is_empty() {
                    display_value(c, "", value)
                } else {
                    c.mm(value.as_f64())
                }
            },
            datum: value.is_number().then(|| datum(c, family, field)).flatten(),
        });
    }
    for key in ["upper_shis", "lower_shis", "rotor_mount"] {
        if let Some(value) = snapshot["interfaces"].get(key) {
            let label = if key == "rotor_mount" { "vendor.rotorMount".into() } else { format!("vendor.field.{key}") };
            rows.push(Row { path: format!("interfaces/{key}"), label: c.t(&label), value: display_value(c, "", value), datum: None });
        }
    }
    show_rows(form, &c.t("library.parameters"), rows);
    let sources = snapshot["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|source| vec![string(source, "title").into(), string(source, "url").into()])
        .collect();
    table(c, form, "sources", "componenti.sources", &["componenti.sources", "componenti.reference"], sources);
}

fn parameter_rows(c: &Ctx, family: &str, path: &str, params: &Value, rows: &mut Vec<Row>) {
    if let Some(fields) = params.as_object() {
        for (key, value) in fields {
            parameter_rows(c, family, &format!("{path}/{key}"), value, rows);
        }
    } else if let Some(items) = params.as_array().filter(|items| items.iter().any(Value::is_object)) {
        for (index, value) in items.iter().enumerate() {
            parameter_rows(c, family, &format!("{path}/{index}"), value, rows);
        }
    } else {
        let key = path.rsplit('/').next().unwrap_or(path);
        rows.push(Row {
            path: path.into(),
            label: label_field(c, key),
            value: display_value(c, key, params),
            datum: (!params.is_null()).then(|| datum(c, family, path)).flatten(),
        });
    }
}

// The engine reports a newly introduced section as one change. Walk that section
// as well, so assembly promotion and the selected component get their own datums.
fn review_rows(c: &Ctx, family: &str, path: &str, before: &Value, after: &Value, rows: &mut Vec<Row>) {
    if before == after {
        return;
    }
    let binding = path.strip_prefix("/component_presets/").filter(|slot| !slot.contains('/'));
    let metadata = path.starts_with("/component_presets/") || path.starts_with("/evidence/") || path.contains("/evidence/");
    if !metadata {
        if before.is_object() || after.is_object() {
            let keys: std::collections::BTreeSet<_> =
                [before, after].into_iter().flat_map(|v| v.as_object().into_iter().flatten().map(|(key, _)| key)).collect();
            for key in keys {
                review_rows(c, family, &format!("{path}/{}", key.replace('~', "~0").replace('/', "~1")), &before[key], &after[key], rows);
            }
            return;
        }
        if before.as_array().into_iter().flatten().chain(after.as_array().into_iter().flatten()).any(Value::is_object) {
            let len = [before, after].into_iter().filter_map(Value::as_array).map(Vec::len).max().unwrap_or_default();
            for index in 0..len {
                review_rows(c, family, &format!("{path}/{index}"), &before[index], &after[index], rows);
            }
            return;
        }
    }
    let key = path.rsplit('/').next().unwrap_or(path);
    let label = if let Some(slot) = binding {
        format!("{} · {}", c.t("library.field.component_presets"), slot_label(c, slot))
    } else if let Some(side) = wheel_side(path) {
        format!("{} · {}", c.t(side_label(side)), label_field(c, key))
    } else {
        label_field(c, key)
    };
    let value = |v: &Value| {
        if binding.is_some() && v.is_object() {
            return c.lang.f("library.itemRevision", &[("name", &library_name(c, v, false)), ("revision", &v["revision"].to_string())]);
        }
        let translation = match (key, v.as_str()) {
            ("tire_label", Some("Generic assumed tire")) => "parts.review.assumedTire",
            ("tire_basis", Some("assumed")) => "library.basis.assumed",
            ("tire_basis", Some("measured")) => "library.basis.measured",
            ("handlebar_kind", Some("flat")) => "front.flat",
            ("handlebar_kind", Some("drop")) => "front.drop",
            ("drop_hand_position", Some("drops")) => "front.drops",
            ("drop_hand_position", Some("hoods")) => "front.hoods",
            ("drop_hand_position", Some("tops")) => "front.tops",
            _ => "",
        };
        if !translation.is_empty() {
            return c.t(translation);
        }
        display_value(c, key, v)
    };
    rows.push(Row {
        path: format!("review{path}"),
        label,
        value: format!("{} → {}", value(before), value(after)),
        datum: (!metadata).then(|| datum(c, family, path)).flatten(),
    });
}

fn wheel_side(path: &str) -> Option<&str> {
    path.strip_prefix("/wheels/").and_then(|tail| tail.split_once('/')).map(|(side, _)| side)
}

fn side_label(side: &str) -> &'static str {
    if side == "front" {
        "componenti.front"
    } else {
        "componenti.rear"
    }
}

// Scope equal leaf names by the actual document branch. In particular, picking
// a shape on a frame-only project also creates both generic wheel envelopes.
fn datum(c: &Ctx, family: &str, path: &str) -> Option<(&'static str, String)> {
    let key = path.rsplit('/').next().unwrap_or(path);
    let (view, mark) = match key {
        "front_bsd" | "rear_bsd" => ("wheels", "tire_bsd_mm"),
        "front_tire_height" | "rear_tire_height" => ("wheels", "tire_height_mm"),
        "rear_tire_width" => ("wheels", "tire_width_mm"),
        "bb_width" | "bb_od" | "bb_bore" | "rear_old" => ("rear", key),
        "reach" | "stack" | "head_angle" | "head_length" | "seat_angle" | "seat_length" | "chainstay" | "bb_drop" => ("import_frame", key),
        "head_od" | "head_upper_od" | "head_id" | "seat_od" | "seat_wall" => ("tube_sections", key),
        "fork_length"
        | "fork_offset"
        | "steerer_diameter_mm"
        | "fork_hub_old_mm"
        | "fork_axle_diameter_mm"
        | "fork_blade_diameter_mm"
        | "uncut_steerer"
        | "crown_race_seat" => ("fork", key),
        "suspension_travel_mm" => ("fork", "travel_mm"),
        "tire_clearance" => ("parts_fork_clearance", key),
        "lower_headset_stack" | "upper_headset_stack_mm" | "spacer_stack_mm" => ("headset", key),
        "stock_length" => ("parts_post_stock", key),
        "outside_width" | "tail_width" => ("parts_bar_width", key),
        "plate_height_mm" | "plate_length_mm" | "plate_thickness_mm" => ("parts_plate", key),
        "chain_pitch_mm" => ("chain", key),
        "chainring_teeth" => ("chainrings", "teeth"),
        "chainline_mm" if !path.contains("/cassette/") => ("chainrings", key),
        "bolt_circle_mm" => ("chainrings", "bolts/bolt_circle_mm"),
        "head_diameter_mm" | "inward_projection_mm" | "phase_offset_deg" if path.contains("/bolts/") => {
            ("chainrings", path.rsplit_once("/bolts/").map_or(key, |(parent, _)| &path[parent.len() + 1..]))
        }
        "cassette_teeth" => ("chainrings-cassette", "teeth"),
        "rotor_diameter_mm" | "rotor_thickness_mm" | "track_width_mm" => ("acc_disc", key),
        "radial_length_mm" | "cheek_thickness_mm" | "tangential_width_mm" => ("acc_caliper", key),
        "pad_height_mm" | "pad_length_mm" => ("acc_rim", key),
        "diameter_mm" | "wall_mm" if family == "stay_bridge" => ("parts_round", key),
        "length_mm" | "wall_mm" if family == "seat_sleeve" => ("parts_round", key),
        "cage_width_mm" => ("derailleur_front", key),
        "clamp_diameter_mm" | "direct_spacing_mm" | "mount_height_mm" | "cage_yaw_deg" if family == "front_derailleur" => {
            ("derailleur_front", key)
        }
        "width_mm" | "length_mm" | "opening_mm" | "stand_off_mm" | "channels"
            if family.starts_with("cable_") || family == "feature_port" =>
        {
            return Some(("cable_guide", format!("g.{key}")));
        }
        _ if path.contains("/cassette/") => ("chainrings-cassette", key),
        _ if path.contains("/chainrings/") || path.contains("/chainring_shapes/") => ("chainrings", key),
        _ if path.starts_with("/wheels/") => ("wheels", key),
        _ if key.starts_with("stem_") => ("stem", key),
        "travel_mm" | "compression_mm" if path.starts_with("/front_end/suspension/") => ("fork", key),
        _ if key.starts_with("drop_") && key != "drop_mm" => ("handlebar-drop", key),
        "hand_offset_x_mm" | "hand_offset_z_mm" => ("handlebar-flat", key),
        _ if key.starts_with("handlebar_") && key != "handlebar_kind" => ("handlebar-flat", key),
        _ if key.starts_with("saddle_") || key == "rail_to_top_mm" => ("saddle", key),
        _ if key.starts_with("post_") && key != "post_kind" || key.contains("insertion") => ("seatpost-rigid", key),
        _ if key.starts_with("dropper_") => ("seatpost-dropper", key),
        _ if key.starts_with("crank_") || matches!(key, "q_factor_mm" | "spindle_diameter_mm") => ("cranks", key),
        _ if key.starts_with("pedal_") => ("pedals", key),
        _ if key.starts_with("battery_") || key.starts_with("housing_") => ("motor-none", key),
        _ if key.starts_with("bottle_") => ("acc_bottle_body", key),
        _ if key.starts_with("boss_") || key == "spacing_mm" => ("acc_bottle", key),
        _ if key.starts_with("deck_") => ("acc_rack", key),
        _ => (
            match family {
                "wheel" | "hub" | "rim" | "tire" => "wheels",
                "front_derailleur" => "derailleur_front",
                "rear_derailleur" => "derailleur_rear",
                "frame_bag" => "acc_bag",
                "pannier" => "acc_pannier",
                "rack_load" => "acc_load",
                "rear_rack" => "acc_rack_stays",
                "frame_pump" if key == "barrel_diameter_mm" => "acc_pump_angles",
                "frame_pump" => "acc_pump",
                "fender" if matches!(key, "inner_width_mm" | "lip_depth_mm" | "thickness_mm") => "acc_fender_section",
                "fender" => "acc_fender",
                _ => return None,
            },
            key,
        ),
    };
    let marks = c.lang.t(&format!("diagram.{view}.marks"));
    marks.split(';').any(|entry| entry.split_whitespace().next() == Some(mark)).then(|| (view, mark.into()))
}

fn show_rows(form: &mut Form, title: &str, rows: Vec<Row>) {
    if rows.is_empty() {
        return;
    }
    form.heading(title);
    let group = |row: &Row| {
        let (view, _) = row.datum.as_ref()?;
        let side = row.path.strip_prefix("review").and_then(wheel_side).map(|side| if side == "front" { "front" } else { "rear" });
        Some((*view, side))
    };
    let mut views = Vec::new();
    for row in &rows {
        if let Some(view) = group(row) {
            if !views.contains(&view) {
                views.push(view);
            }
        }
    }
    for (view, side) in views {
        form.dimension_view(view);
        let marker = form.fields.last_mut().unwrap();
        marker.label = title.into();
        marker.value = side.unwrap_or_default().into();
        let mut letters = Vec::new();
        for row in rows.iter().filter(|row| group(row) == Some((view, side))) {
            let (_, mark) = row.datum.as_ref().unwrap();
            let index = letters.iter().position(|key| *key == mark).unwrap_or(letters.len());
            if index == letters.len() {
                letters.push(mark);
            }
            let key = format!("part:{}:{mark}", row.path);
            form.push(Field::new(key, &row.label, Kind::Info, &row.value).letter((b'A' + index as u8) as char));
        }
    }
    for row in rows.into_iter().filter(|row| row.datum.is_none()) {
        form.info(&row.path, &row.label, row.value);
    }
}
