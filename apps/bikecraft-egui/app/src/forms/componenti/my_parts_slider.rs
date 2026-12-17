//! Horizontal slider studies. Only componenti::deferred enters this split module.
//! Keep the four entry points out of their always-loaded callers so wasm-split
//! can identify and move them even after release link-time optimization.
use super::{action as button, engine, selector, string, Behaviour, BikeCraftApp, Ctx, Field, Form, Kind, Outcome, Unit};
use crate::i18n::Lang;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

static SHARD: OnceLock<Value> = OnceLock::new();

#[cfg(target_family = "wasm")]
thread_local! {
    static LOADING:std::cell::Cell<Option<bool>>=const{std::cell::Cell::new(None)};
}

fn catalog(c: &Ctx, f: &mut Form) -> Option<&'static Value> {
    #[cfg(not(target_family = "wasm"))]
    {
        let _ = (c, f);
        Some(SHARD.get_or_init(bikecraft_core::parts::slider_catalog))
    }
    #[cfg(target_family = "wasm")]
    {
        if let Some(data) = SHARD.get() {
            return Some(data);
        }
        match LOADING.get() {
            None => {
                LOADING.set(Some(true));
                wasm_bindgen_futures::spawn_local(async {
                    let data = crate::i18n::fetch_text("sliding-dropouts-v1.json")
                        .await
                        .ok()
                        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                        .filter(|v| v["components"].as_array().is_some_and(|a| !a.is_empty()) && v["sources"].is_array());
                    if let Some(data) = data {
                        let _ = SHARD.set(data);
                    } else {
                        LOADING.set(Some(false));
                    }
                    super::deferred::wake_slider();
                });
                f.notes.push(c.t("parts.loading"));
            }
            Some(true) => f.notes.push(c.t("parts.loading")),
            Some(false) => {
                f.notes.push(c.t("parts.failed"));
                button(c, f, "slide.retry", "parts.retry");
            }
        }
        None
    }
}

fn snapshot(data: &Value, row: &Value) -> Option<Value> {
    let sources: BTreeMap<_, _> = data["sources"].as_array()?.iter().map(|s| (string(s, "id"), s)).collect();
    bikecraft_core::parts::reference_snapshots(row, &sources).into_iter().next()
}

fn label(lang: Lang, key: &str) -> String {
    lang.t(&format!("slide.{key}")).to_string()
}

fn pair(lang: Lang, row: &Value) -> String {
    let i = &row["interfaces"];
    let show = |k| match string(i, k) {
        "" => "—".into(),
        v => label(lang, v),
    };
    format!("{} · {} · {}", show("axle_standard"), show("brake_mount"), show("derailleur_mount"))
}

fn position(s: &Value) -> f64 {
    s["slider_position_mm"].as_f64().unwrap_or_default()
}
fn num(s: &Value, key: &str) -> f64 {
    s[key].as_f64().unwrap_or_default()
}

fn decimal(lang: Lang, text: String) -> String {
    if lang == Lang::En {
        text
    } else {
        text.replace('.', ",")
    }
}

fn mm(c: &Ctx, value: Option<f64>) -> String {
    decimal(c.lang, c.mm(value)).replace(' ', " ")
}

fn source(lang: Lang, row: &Value, key: &str) -> String {
    if row["field_sources"][key].is_null() {
        "—".to_owned()
    } else {
        label(lang, if row["unofficial_values"][key].is_object() { "secondary" } else { "maker" })
    }
}

fn spacing_source(lang: Lang, row: &Value) -> String {
    match string(&row["interfaces"], "spacing") {
        "fixed" => source(lang, row, "dimensions_mm.hub_spacing"),
        "fixture" => label(lang, "fixture"),
        _ => "—".into(),
    }
}

fn geared(c: &Ctx) -> bool {
    let drive = &c.app.doc().document["drivetrain"];
    drive["cassette"].as_array().is_some_and(|cogs| cogs.len() > 1)
        && drive["sizing"]["mode"] != "belt"
        && drive["sizing"]["mode"] != "single_speed"
}

fn view(c: &Ctx, f: &mut Form, s: &Value, binding: &Value, picker: bool) {
    let shell = c.sel("slide.view", "fit") == "shell";
    f.diagram = Some(if shell { "slider_shell" } else { "slider_fit" });
    f.push(
        Field::new(
            "slide.view",
            "",
            Kind::Chips(vec![("fit".into(), c.t("slide.fit")), ("shell".into(), c.t("slide.shell"))]),
            if shell { "shell" } else { "fit" },
        )
        .behaviour(Behaviour::Selector),
    );
    let bound = binding["interfaces"]["motion"] == "horizontal";
    let axle = string(&binding["interfaces"], "axle_standard");
    let (a, b, end) = (position(s), num(s, "slider_min_mm"), num(s, "slider_max_mm"));
    let e = num(c.geometry(), "chainstay");
    let h = num(c.geometry(), "bb_drop");
    let wheelbase = num(&c.scene()["metrics"], "wheelbase_mm");
    let travel = s["slider_min_mm"].is_number() && end > b;
    let abc = if travel { format!("{a}:{b}:{end}") } else { "::".into() };
    f.push(Field::new("slide.state", "", Kind::Hidden, format!("{abc}:{e}:{wheelbase}:{axle}:{h}")));
    let lock = c.locked() || picker || bound;
    let position_lock = picker || c.scene()["constraints"]["locked_fields"].as_array().is_some_and(|v| v.iter().any(|k| k == "chainstay"));
    let field = |key: &str, name: &str, v: Option<f64>, letter: char, read: bool| {
        let mut item = if read {
            Field::new(key, c.t(name), Kind::Info, mm(c, v))
        } else {
            let mut field = c.num(key, name, Unit::Mm, v);
            if let Some(n) = v {
                field.value = decimal(c.lang, c.units.show(n).to_string());
            }
            field
        };
        if letter == 'A' && travel && !read {
            item.kind = Kind::Number { unit: Unit::Mm, min: Some(b), max: Some(end) };
            if let Some(text) = c.app.panel().and_then(|p| {
                let i = p.draft_keys.iter().position(|k| k == key)?;
                p.draft.get(i).filter(|v| *v != &item.value)
            }) {
                let read = |x| decimal(c.lang, format!("{} {}", c.units.show(x), c.units.suffix()));
                item.error = match crate::forms::parse(c.units, Unit::Mm, text) {
                    Some(v) if (b..=end).contains(&v) => None,
                    _ => Some(c.lang.f("geometry.range.closed", &[("field", &item.label), ("min", &read(b)), ("max", &read(end))])),
                };
            }
        }
        if (letter >= 'G') == shell {
            item.letter = Some(letter);
        }
        item
    };
    f.heading(&c.t(if bound || c.locked() { "slide.fixedStays" } else { "slide.fixedWheel" }));
    f.push(field("slider_position_mm", "rear.slider.position", s["slider_position_mm"].as_f64(), 'A', position_lock));
    if !position_lock && travel {
        f.info("slide.controls", "", abc.clone());
    }
    let measure = |x| mm(c, Some(x));
    let x = (e * e - h * h).max(0.).sqrt();
    let at = |p: f64| (x + p - a).hypot(h);
    let mut length = field("chainstay", "slide.chainstay", Some(e), 'E', true);
    if travel {
        length = length.hint(format!("{} – {}", measure(at(b)), measure(at(end))))
    }
    f.push(length);
    let mut base = field("wheelbase", "slide.wheelbase", Some(wheelbase), 'F', true);
    if let Ok(start) = c.sel("slide.opening", "").parse::<f64>() {
        base.value.push_str(&decimal(c.lang, format!(" ({:+.1})", c.units.show(wheelbase - start))));
    }
    f.push(base);
    if bound {
        for (k, name) in [("brake_mount", "slide.left"), ("derailleur_mount", "slide.right")] {
            let doc = &c.app.doc().document;
            let mounted = if k == "brake_mount" {
                doc["brakes"]["rear"].is_object()
            } else {
                geared(c)
                    || doc["drivetrain"]["rear_derailleur"].is_object()
                    || doc["drivetrain"]["catalog"]["rear_derailleur_id"].is_string()
            };
            let interface = string(&binding["interfaces"], k);
            let name = &c.t(name);
            f.info(
                k,
                name,
                if interface.is_empty() {
                    "—".into()
                } else {
                    format!(
                        "{} · {} · {}",
                        label(c.lang, interface),
                        c.t(if mounted { "slide.mounted" } else { "slide.absent" }),
                        measure(a)
                    )
                },
            );
        }
    }
    if travel {
        f.info("slide.room", &c.t("slide.room"), format!("{} / {}", measure(a - b), measure(end - a)));
    }
    tension(c, f, at(b), at(end), travel, picker);
    if !shell {
        f.push(field("slider_min_mm", "slide.forward", s["slider_min_mm"].as_f64(), 'B', lock));
        f.push(field("slider_max_mm", "slide.rearward", s["slider_max_mm"].as_f64(), 'C', lock));
        f.push(field("slider_travel_mm", "slide.travel", travel.then_some(end - b), 'D', true));
    } else {
        for (key, name, letter) in [
            ("plate_length_mm", "rear.field.plateLength", 'G'),
            ("plate_height_mm", "rear.field.plateHeight", 'H'),
            ("plate_thickness_mm", "rear.field.plateThickness", 'I'),
            ("axle_diameter_mm", "slide.seat", 'J'),
            ("hub_old_mm", "slide.old", 'K'),
            ("left_reference_y_mm", "rear.field.leftY", 'L'),
            ("drive_reference_y_mm", "rear.field.driveY", 'M'),
        ] {
            let v = if letter == 'K' {
                binding["dimensions_mm"]["hub_spacing"]
                    .as_f64()
                    .or_else(|| c.scene()["rear_triangle"]["dropouts"]["old_mm"].as_f64())
                    .or_else(|| c.geometry()["rear_old"].as_f64())
            } else {
                s[key].as_f64()
            };
            let mut item = field(key, name, v, letter, lock || letter == 'K');
            item = item.hint(match letter {
                'K' if bound => spacing_source(c.lang, binding),
                'K' => c.t("slide.fixture"),
                'J' if bound => source(c.lang, binding, "dimensions_mm.axle_diameter"),
                _ => c.t("slide.assumed"),
            });
            f.push(item)
        }
    }
}

fn tension(c: &Ctx, f: &mut Form, min: f64, max: f64, travel: bool, picker: bool) {
    let sizing = &c.scene()["drivetrain"]["metrics"]["sizing"];
    let mut fit = &sizing["fixed_chain_fit"];
    let mut count = &sizing["links"];
    if let Some(rows) = sizing["candidates"].as_array().filter(|v| !v.is_empty()) {
        let key = |r: &Value| r["id"].as_str().map_or_else(|| r["teeth"].to_string(), str::to_owned);
        let mut opts = rows.iter().map(|r| (key(r), format!("{} {}", r["teeth"], string(r, "part_number")))).collect::<Vec<_>>();
        let mut default = key(&rows[0]);
        if rows.len() > 1 || !opts.iter().any(|(id, _)| id == &c.sel("slide.belt", &default)) {
            default.clear();
            opts.insert(0, (String::new(), "—".into()));
        }
        let choice = selector(c, "slide.belt", "slide.belt", opts, &default);
        fit = rows.iter().find(|r| key(r) == choice.value).unwrap_or(&Value::Null);
        count = &fit["teeth"];
        f.push(choice);
    }
    let name = c.t("slide.tension");
    if let Some(t) = fit["center_distance_mm"].as_f64().filter(|_| travel) {
        let measure = |n| mm(c, Some(n));
        // Preview keeps the current axle and replaces the limits.
        let within = if picker { (min - 1e-7..=max + 1e-7).contains(&t) } else { fit["within_travel"] == true };
        let margins = if picker { (t - min, max - t) } else { (num(fit, "shorter_travel_mm"), num(fit, "longer_travel_mm")) };
        f.info("slide.target", &format!("{name} · {count}"), measure(t));
        f.info("slide.delta", "Δ", mm(c, fit["delta_mm"].as_f64()));
        f.info("slide.range", &c.t("slide.range"), c.t(if within { "componenti.yes" } else { "componenti.no" }));
        f.info("slide.reserve", &c.t("slide.reserve"), format!("{} / {}", measure(margins.0), measure(margins.1)));
        if within {
            let h = num(c.geometry(), "bb_drop");
            let x = |e: f64| (e * e - h * h).max(0.).sqrt();
            f.info("slide.adjust", "Δ A", measure(x(t) - x(num(c.geometry(), "chainstay"))));
        }
        if let Some(ok) = fit["tensioning_range_ok"].as_bool().filter(|_| !picker) {
            f.info("slide.install", &c.t("slide.install"), c.t(if ok { "componenti.yes" } else { "componenti.no" }));
        }
    } else {
        f.info(
            "slide.target",
            &name,
            c.t(if sizing["mode"] == "derailleur" || geared(c) {
                "slide.derailleur"
            } else if sizing.is_null() {
                "slide.noDrive"
            } else if sizing["mode"] == "single_speed" && sizing["chainline_offset_mm"].as_f64().is_some_and(|d| d.abs() > 1e-6) {
                "slide.align"
            } else {
                "slide.unknown"
            }),
        );
    }
}

#[inline(never)]
pub(super) fn legend(lang: Lang, row: &Value) -> String {
    format!(
        "D {} · J {} · K {} · {}",
        source(lang, row, "dimensions_mm.travel"),
        source(lang, row, "dimensions_mm.axle_diameter"),
        spacing_source(lang, row),
        label(lang, "legend")
    )
}

fn details(c: &Ctx, f: &mut Form, row: &Value, sources: &Value) {
    f.notes.push(legend(c.lang, row));
    let open = c.sel("slide.details", "false") == "true";
    let arrow = if open { "▾" } else { "▸" };
    f.push(Field::new("slide.details", format!("{arrow} {}", c.t("slide.evidence")), Kind::Button, ""));
    if !open {
        return;
    }
    let mut rows = Vec::new();
    for (path, ids) in row["field_sources"].as_object().into_iter().flatten() {
        let value = path.split('.').fold(row, |v, k| &v[k]);
        if value.is_null() {
            continue;
        }
        let key = path.rsplit('.').next().unwrap_or(path);
        let raw = value.as_str().unwrap_or_default();
        let shown = match key {
            "motion" | "axle_standard" | "brake_mount" | "derailleur_mount" | "spacing" | "revision_status" => label(c.lang, raw),
            "mass_g" => format!("{value} g"),
            "adapted_rotors" | "fixture_applications" | "hub_options" => format!("{raw} mm"),
            "mass_conditions" => raw.replace("receiver", &c.t("slide.receiver")).replace("hardware", &c.t("slide.hardware")),
            "material" => raw.replace("stainless steel", &c.t("slide.stainless")),
            _ if path.starts_with("dimensions_mm.") => decimal(c.lang, format!("{value} mm")),
            _ => raw.to_owned(),
        };
        let citations = ids
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|id| sources.as_array()?.iter().find(|s| s["id"] == *id))
            .map(|source| {
                let basis = c.t(if source["official"] == true { "slide.maker" } else { "slide.secondary" });
                format!("{} · {} · {}", basis, string(source, "publisher"), string(source, "title"))
            })
            .collect::<Vec<_>>()
            .join("\n");
        rows.push(vec![label(c.lang, key), shown, citations]);
    }
    super::table(c, f, "slide.sources", "slide.evidence", &["slide.field", "componenti.value", "componenti.sources"], rows);
}

#[inline(never)]
pub(super) fn build(c: &Ctx, f: &mut Form, picker: bool) {
    let doc = &c.app.doc().document;
    let saved = &doc["component_presets"]["rear_dropout"];
    let current = &c.geometry()["rear_triangle"]["dropouts"];
    if !picker {
        view(c, f, current, saved, false);
        button(c, f, "slide.pick", "library.family.rear_dropout");
        if saved["interfaces"]["motion"] == "horizontal" {
            details(c, f, saved, &saved["sources"]);
            if !c.locked() {
                let confirm = c.sel("slide.detach", "false") == "true";
                button(c, f, "slide.detach", if confirm { "cancel" } else { "slide.custom" });
                if confirm {
                    f.notes.push(format!(
                        "{} → {} · A {} → 0 · {}",
                        pair(c.lang, saved),
                        c.t("slide.custom"),
                        decimal(c.lang, c.units.show(position(current)).to_string()),
                        c.t("slide.fixedWheel")
                    ));
                    button(c, f, "slide.custom", "slide.confirm");
                }
            }
        }
        return;
    }
    let Some(data) = catalog(c, f) else { return };
    let rows: Vec<_> = data["components"].as_array().into_iter().flatten().filter(|v| v["interfaces"]["motion"] == "horizontal").collect();
    let default = rows.iter().find(|r| r["id"] == saved["id"]).or_else(|| rows.first()).map_or("", |r| string(r, "id"));
    let items = rows
        .iter()
        .map(|r| {
            let name = if !r["dimensions_mm"]["travel"].is_number() {
                c.t("slide.missing")
            } else if !r["interfaces"]["revision_status"].is_null() {
                c.t("slide.conflict")
            } else {
                pair(c.lang, r)
            };
            (string(r, "id").into(), format!("{} · {} · {name}", string(r, "brand"), string(r, "model")))
        })
        .collect();
    let choice = selector(c, "slide.pair", "catalogPreset.variant", items, default);
    let Some(row) = rows.iter().find(|r| r["id"] == choice.value) else { return };
    f.push(choice);
    let selected = snapshot(data, row);
    let mut triangle = c.geometry()["rear_triangle"].clone();
    if !triangle.is_object() {
        button(c, f, "slide.seed", "rear.configure");
    }
    let d = &mut triangle["dropouts"];
    let travel = row["dimensions_mm"]["travel"].as_f64();
    d["slider_min_mm"] = json!(travel.map(|v| -v / 2.));
    d["slider_max_mm"] = json!(travel.map(|v| v / 2.));
    d["slider_position_mm"] = json!(travel.map(|_| 0.));
    d["axle_diameter_mm"] = row["dimensions_mm"]["axle_diameter"].clone();
    d["mode"] = json!("slider");
    let resize = needs_resize(d);
    let has_triangle = current.is_object();
    let mut enabled = has_triangle && !c.locked() && selected.is_some();
    if resize && enabled {
        super::super::tubi::fit_plate(&mut triangle, false);
        let new = &triangle["dropouts"];
        let key = format!("resize.{}.{}.{}", string(row, "id"), new["plate_length_mm"], new["plate_height_mm"]);
        enabled = c.sel(&key, "false") == "true";
        let sizes = |v: &Value| format!("{} × {}", v["plate_length_mm"], v["plate_height_mm"]);
        f.push(c.check(&key, "slide.resize", enabled).behaviour(Behaviour::Selector).hint(format!(
            "{} → {} mm",
            sizes(current),
            sizes(new)
        )));
    }
    if selected.is_none() {
        f.heading(&c.t(if travel.is_none() { "slide.missing" } else { "slide.conflict" }));
    } else if has_triangle {
        if saved["interfaces"]["motion"] == "horizontal" && (saved["id"] != row["id"] || position(current) != 0.) {
            let (before, after) = (pair(c.lang, saved), pair(c.lang, row));
            if before != after {
                f.info("slide.oldPair", &c.t("catalogPreset.component"), format!("{before} → {after}"));
            }
            f.info(
                "slide.oldGeometry",
                "E · K",
                format!("{} · {}", mm(c, c.geometry()["chainstay"].as_f64()), mm(c, c.geometry()["rear_old"].as_f64())),
            );
            f.notes.push(format!(
                "D {} → {} · A {} → 0 · {}",
                mm(c, Some(num(current, "slider_max_mm") - num(current, "slider_min_mm"))),
                mm(c, travel),
                decimal(c.lang, c.units.show(position(current)).to_string()),
                c.t("slide.recenter")
            ));
        }
        if doc["wheels"].is_null() {
            let diameter = row["dimensions_mm"]["axle_diameter"].as_f64().unwrap_or_default();
            let key = format!("slide.wheel.{diameter}");
            let consent = c.sel(&key, "false") == "true";
            f.push(c.check(&key, "slide.wheel", consent).behaviour(Behaviour::Selector).hint(format!(
                "Ø {} · OLD {}",
                mm(c, Some(diameter)),
                mm(c, c.geometry()["rear_old"].as_f64())
            )));
            enabled &= consent;
        }
        if !current["fittings"].is_null()
            || !current["hub_seat_diameter_mm"].is_null()
            || current["hoods"].as_object().is_some_and(|o| !o.is_empty())
        {
            f.notes.push(c.t("slide.fittings"));
            enabled = false;
        }
        if let Some(reason) = selected.as_ref().and_then(|pair| conflict(c, pair, resize)) {
            f.info("slide.warning", &c.t("slide.check"), reason);
            enabled = false;
        }
        f.push(Field::new("slide.apply", c.t("catalogPreset.apply"), Kind::Button, "").enabled(enabled));
    }
    button(c, f, "slide.edit", "slide.open");
    view(c, f, &triangle["dropouts"], row, true);
    details(c, f, row, &data["sources"]);
}

// Preview and Apply share all the core compatibility checks. Revalidate on Apply.
fn proposal(app: &BikeCraftApp, pair: &Value, resize: bool) -> Result<Value, String> {
    let doc = &app.doc().document;
    let mut triangle = engine::geometry(doc)["rear_triangle"].clone();
    let mut input = doc.clone();
    if resize {
        let mut study = triangle.clone();
        let d = &mut study["dropouts"];
        for k in ["slider_min_mm", "slider_max_mm", "axle_diameter_mm"] {
            d[k] = pair["parameters"][k].clone();
        }
        super::super::tubi::fit_plate(&mut study, false);
        for k in ["plate_length_mm", "plate_height_mm"] {
            triangle["dropouts"][k] = study["dropouts"][k].clone();
        }
        input = app.engine.set_fields(doc, &app.doc().drawing.scene, &[("rear_triangle", triangle)], false)?;
    }
    if input["wheels"].is_null() {
        input = bikecraft_core::assembly::promote_document(&input).map_err(|e| e.message)?;
        input["wheels"]["rear"]["axle_diameter_mm"] = pair["parameters"]["axle_diameter_mm"].clone();
    }
    app.engine.operation("component.catalog_apply", json!({"document":input,"slot":"rear_dropout","snapshot":pair}))
}

// A form is rebuilt several times per frame. Keep just the last diagnostic,
// invalidating it on document/part changes, including undo and redo.
fn conflict(c: &Ctx, pair: &Value, resize: bool) -> Option<String> {
    thread_local! {
        static CHECK:std::cell::RefCell<(String,Option<String>)>=const{std::cell::RefCell::new((String::new(),None))};
    }
    let doc = c.app.doc();
    let key = format!("{}:{}:{}:{resize}", doc.id, doc.history.revision(), pair["id"]);
    CHECK.with_borrow_mut(|entry| {
        if entry.0 != key {
            *entry = (key, proposal(c.app, pair, resize).err());
        }
        entry.1.clone()
    })
}

fn needs_resize(d: &Value) -> bool {
    let diameter = num(d, "axle_diameter_mm").max(num(d, "hub_seat_diameter_mm"));
    2. * num(d, "slider_min_mm").abs().max(num(d, "slider_max_mm").abs()) + diameter >= num(d, "plate_length_mm")
        || diameter >= num(d, "plate_height_mm")
}

#[inline(never)]
pub(super) fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let doc = &app.doc().document;
    let mut triangle = engine::geometry(doc)["rear_triangle"].clone();
    match key {
        "slide.details" | "slide.detach" => {
            let open = app.panel().and_then(|p| p.sel.get(key)).is_some_and(|v| v == "true");
            app.form_select(key, (!open).to_string());
            Ok(None)
        }
        "slide.retry" => {
            #[cfg(target_family = "wasm")]
            LOADING.set(None);
            app.reset_draft();
            Ok(None)
        }
        "slide.seed" => app.engine.operation("project.rear_triangle", json!({"document":doc})).map(Some),
        "slide.edit" => {
            app.open_command("rear_triangle");
            Ok(None)
        }
        "slide.apply" => {
            let form = app.form().ok_or("Missing panel")?;
            if !form.field("slide.apply").is_some_and(|field| field.enabled) {
                return Err(label(app.lang(), "unknown"));
            }
            let data = SHARD.get().ok_or("Missing catalog")?;
            let id = &form.field("slide.pair").ok_or("Missing pair")?.value;
            let pair = data["components"]
                .as_array()
                .and_then(|v| v.iter().find(|r| r["id"] == *id))
                .and_then(|r| snapshot(data, r))
                .ok_or_else(|| label(app.lang(), "missing"))?;
            proposal(app, &pair, form.fields.iter().any(|f| f.key.starts_with("resize.") && f.value == "true")).map(Some)
        }
        "slide.custom" => {
            if app.panel_pending() || !app.form().is_some_and(|form| form.field("slide.custom").is_some()) {
                return Err(app.lang().t("plan.pending").into());
            }
            let mut input = doc.clone();
            if let Some(map) = input["component_presets"].as_object_mut() {
                map.remove("rear_dropout");
            }
            triangle["dropouts"]["slider_position_mm"] = json!(0.);
            app.engine.operation("project.geometry", json!({"document":input,"changes":{"rear_triangle":triangle}})).map(Some)
        }
        _ => {
            if app.panel_pending() {
                return Err(app.lang().t("plan.pending").into());
            }
            let Some(pos) = key.strip_prefix("slide.move.").and_then(|s| s.parse::<f64>().ok()) else { return Ok(None) };
            triangle["dropouts"]["slider_position_mm"] = json!(pos);
            app.engine.operation("project.geometry", json!({"document":doc,"changes":{"rear_triangle":triangle}})).map(Some)
        }
    }
}

#[inline(never)]
pub(super) fn control(ui: &mut egui::Ui, lang: Lang, value: &str) -> Option<f64> {
    let mut values = value.split(':').filter_map(|s| s.parse::<f64>().ok());
    let (a, b, c) = (values.next()?, values.next()?, values.next()?);
    let mut at = a;
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = ui.available_width();
        ui.spacing_mut().interact_size.y = 32.;
        let r =
            ui.add(egui::Slider::new(&mut at, c..=b).show_value(false).smart_aim(false)).accessible_name(lang.t("rear.slider.position"));
        if r.changed() && at != b && at != c {
            at = (at * 10.).round() / 10.;
        }
        if r.has_focus() {
            if ui.input(|i| i.key_pressed(egui::Key::Home)) {
                at = b
            }
            if ui.input(|i| i.key_pressed(egui::Key::End)) {
                at = c
            }
        }
        ui.horizontal(|ui| {
            let width = ((ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.).floor().max(32.);
            for (name, target) in [("rearward", c), ("mid", (b + c) / 2.), ("forward", b)] {
                let desc = label(lang, name);
                let caption = match name {
                    "forward" => "B",
                    "mid" => "½",
                    _ => "C",
                };
                if ui.add_sized([width, 32.], egui::Button::new(caption)).accessible_name(desc.clone()).on_hover_text(desc).clicked() {
                    at = target
                }
            }
        });
    });
    (at != a).then_some(at.clamp(b, c))
}
