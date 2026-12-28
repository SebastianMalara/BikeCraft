//! Mass and support edits, and read-only engineering reports.

use super::record_names::Of;
use serde_json::{json, Map, Value};

use super::ciclista::{button, cached, choices, context, run_with_button, setting, store, table, unchanged};
use super::{no_instant, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, Unit};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[
    Panel { cmd: "mass", frame_lock: false, build: mass, apply: save_mass, instant: no_instant, action: mass_action },
    Panel {
        cmd: "tolerances",
        frame_lock: false,
        build: tolerances,
        apply: save_tolerances,
        instant: no_instant,
        action: clear_tolerances,
    },
    Panel { cmd: "steering", frame_lock: false, build: steering, apply: apply_check, instant: no_instant, action: run_check },
    Panel { cmd: "lean", frame_lock: false, build: lean, apply: apply_check, instant: no_instant, action: run_check },
    Panel { cmd: "fork_travel", frame_lock: false, build: fork, apply: apply_check, instant: no_instant, action: run_check },
    Panel { cmd: "uci", frame_lock: false, build: uci, apply: apply_check, instant: no_instant, action: run_check },
    Panel { cmd: "project_checks", frame_lock: false, build: project, apply: unchanged, instant: no_instant, action: retry_weights },
    Panel { cmd: "connections", frame_lock: false, build: connections, apply: unchanged, instant: no_instant, action: super::no_action },
    // #242: finished-frame measurements against the design (`ispezione.rs`).
    Panel {
        cmd: "inspection",
        frame_lock: false,
        build: super::ispezione::build,
        apply: super::ispezione::save,
        instant: no_instant,
        action: super::ispezione::action,
    },
];

pub fn tree(_: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}

fn window() -> Form {
    Form { window: true, ..Form::default() }
}

fn display(ctx: &Ctx, value: &Value, suffix: &str) -> String {
    value.as_f64().map_or_else(|| "—".into(), |x| format!("{}{suffix}", ctx.lang.number(x, 1)))
}

fn localized(ctx: &Ctx, prefix: &str, id: &str) -> String {
    ctx.lang.find(&format!("{prefix}{id}")).unwrap_or(id).to_string()
}

fn text_input(ctx: &Ctx, key: &str, label: &str, value: &Value) -> Field {
    Field::new(key, ctx.t(label), Kind::Text, value.as_str().unwrap_or(""))
}

fn mass_label(ctx: &Ctx, row: &Value) -> String {
    mass_name(ctx.lang, &ctx.app.tubes(), &ctx.app.doc().document, row)
}

/// What a row of the mass report is called, on screen and in the BOM files.
pub(crate) fn mass_name(lang: crate::i18n::Lang, tubes: &bikecraft_core::FamilyTubes, document: &Value, row: &Value) -> String {
    let id = row["id"].as_str().unwrap_or("");
    let label = lang.find(&format!("mass.part.{id}")).unwrap_or(id).to_string();
    if label == id {
        let label = row["label"].as_str().unwrap_or(id);
        // The core puts cable inventory entries under `cable_<kind>:<id>`.
        match id.split_once(':') {
            Some((family, key)) if family.starts_with("cable_") => {
                let name = if family == "cable_route" {
                    super::record_names::titled(lang, document, "cables.route.title", Of::Route, key)
                } else {
                    super::record_names::guide(lang, tubes, document, key)
                };
                // Keep any preset/length/status suffix and localize route values.
                let mut rest = label.strip_prefix(id).unwrap_or("").to_owned();
                if family == "cable_route" {
                    if let Some(v) = row["nominal_length_mm"].as_f64() {
                        rest = rest.replace(&format!("{v:.1} mm"), &format!("{} mm", lang.number(v, 1)));
                    }
                    if let Some(status) = row["route_status"].as_str() {
                        let key = format!("cableStudy.status.{status}");
                        if lang.has(&key) {
                            rest = rest.replace(status, lang.t(&key));
                        }
                    }
                }
                [name, rest].concat()
            }
            _ => label.to_string(),
        }
    } else {
        label
    }
}

const AXES: [(&str, &str, &str); 3] =
    [("x", "mass.centerX", "mass.uncertaintyX"), ("y", "mass.centerY", "mass.uncertaintyY"), ("z", "mass.centerZ", "mass.uncertaintyZ")];

fn mass(ctx: &Ctx) -> Form {
    let mut form = window();
    form.diagram = Some("check_mass");
    let report = &ctx.scene()["mass_properties"];
    if report.is_null() {
        form.push(button(ctx, "enable", "mass.enable"));
        return form;
    }
    let display_kg = |v: &Value| v.as_f64().map_or_else(|| "—".into(), |g| format!("{} kg", ctx.lang.number(g / 1000., 3)));
    let groups = ["bike", "rider", "cargo", "combined"];
    let rows = groups
        .into_iter()
        .map(|name| {
            let group = &report["groups"][name];
            vec![
                ctx.t(&format!("mass.group.{name}")),
                display_kg(&group["known_mass_g"]),
                display_kg(&group["mass_g"]),
                group["center_of_mass_mm"]
                    .as_array()
                    .map_or_else(|| "—".into(), |coords| coords.iter().map(|v| ctx.mm(v.as_f64())).collect::<Vec<_>>().join(" / ")),
            ]
        })
        .collect();
    form.push(table(ctx, "totals", &["mass.category", "p4.knownMass", "p4.totalMass", "mass.center"], rows));
    let reactions = &report["ground_loads"];
    let rows = [("front", "mass.frontReaction"), ("rear", "mass.rearReaction")]
        .into_iter()
        .map(|(side, label)| {
            let range = &reactions[format!("{side}_load_interval_N")];
            let status = if reactions.is_null() {
                "p4.unknown"
            } else if reactions["outside_support"] == true {
                "p4.fail"
            } else {
                "p4.pass"
            };
            vec![
                ctx.t(label),
                ctx.t(status),
                display(ctx, &reactions[format!("{side}_load_N")], " N"),
                if range.is_array() {
                    format!("{} … {}", display(ctx, &range[0], " N"), display(ctx, &range[1], " N"))
                } else {
                    "—".into()
                },
            ]
        })
        .collect();
    form.push(table(ctx, "reactions", &["mass.ground", "p4.status", "p4.current", "p4.range"], rows));
    if reactions["outside_support"] == true {
        form.notes.push(ctx.t("mass.outside"));
    }

    let selected = ctx.sel("item", "new");
    let mut options = vec![("new".into(), ctx.t("mass.add"))];
    let mut rows = Vec::new();
    let mut selected_row = None;
    for (group, prefix) in [("inventory", "component"), ("orphan_components", "orphan"), ("loads", "load")] {
        for row in report[group].as_array().into_iter().flatten() {
            let id = row["id"].as_str().unwrap_or_default();
            let key = format!("{prefix}:{id}");
            let label = mass_label(ctx, row);
            let status = match row["status"].as_str() {
                Some("current") if row["unit_mass_g"].is_null() => "missing",
                Some(status) => status,
                None => "missing",
            };
            let status_text = localized(ctx, "mass.state.", status);
            rows.push(vec![label.clone(), status_text.clone(), row["quantity"].to_string(), display(ctx, &row["unit_mass_g"], " g")]);
            if prefix != "orphan" {
                if selected == key {
                    selected_row = Some((prefix, row));
                }
                options.push((key, format!("{label} · {status_text}")));
            }
        }
    }
    let selected = selected_row.map_or("new", |_| selected.as_str());
    form.push(table(ctx, "inventory", &["mass.item", "p4.status", "mass.quantity", "mass.mass"], rows));
    form.push(ctx.choice("item", "mass.item", options, selected).behaviour(Behaviour::Selector));
    let empty = Value::Null;
    let (kind, item) = selected_row.unwrap_or(("load", &empty));
    let is_load = kind == "load";
    let record = &item["record"];
    if is_load {
        form.push(text_input(ctx, "label", "mass.itemName", &item["label"]));
        form.push(ctx.choice(
            "category",
            "mass.category",
            choices(ctx, &[("extra_component", "mass.extraComponent"), ("cargo", "mass.group.cargo"), ("rider", "mass.group.rider")]),
            item["category"].as_str().unwrap_or("extra_component"),
        ));
    }
    form.push(ctx.choice(
        "basis",
        "mass.basis",
        choices(ctx, &[("measured", "mass.basis.measured"), ("declared", "mass.basis.declared"), ("calculated", "mass.basis.calculated")]),
        record["basis"].as_str().unwrap_or("declared"),
    ));
    for (key, label, letter) in
        [("mass_g", "mass.mass", 'A'), ("mass_uncertainty_g", "mass.massUncertainty", 'B'), ("quantity", "mass.quantity", 'I')]
    {
        if key != "quantity" || is_load {
            form.push(ctx.num(key, label, Unit::Plain, record[key].as_f64().or((key == "quantity").then_some(1.))).letter(letter));
        }
    }
    form.push(text_input(ctx, "source", "mass.source", &record["source"]));
    form.push(text_input(ctx, "variant", "mass.variant", &record["variant"]));
    form.heading(&ctx.t("mass.center"));
    form.push(ctx.choice(
        "center_basis",
        "mass.centerBasis",
        choices(
            ctx,
            &[
                ("", "mass.state.missing"),
                ("measured", "mass.basis.measured"),
                ("declared", "mass.basis.declared"),
                ("assumed", "mass.basis.assumed"),
            ],
        ),
        record["center_basis"].as_str().unwrap_or(""),
    ));
    for (i, ((key, center, uncertainty), (cl, ul))) in AXES.into_iter().zip([('C', 'D'), ('E', 'F'), ('G', 'H')]).enumerate() {
        form.push(ctx.num(&format!("center_{key}"), center, Unit::Mm, record["center_mm"][i].as_f64()).letter(cl));
        form.push(ctx.num(&format!("uncertainty_{key}"), uncertainty, Unit::Mm, record["center_uncertainty_mm"][i].as_f64()).letter(ul));
    }
    form.push(text_input(ctx, "center_source", "mass.centerSource", &record["center_source"]));
    form.heading(&ctx.t("mass.materialDetails"));
    let material = &record["material"];
    form.push(ctx.check("qualified", "mass.qualify", record["volume_basis"] == "qualified_physical"));
    for (key, label, letter) in [("volume_mm3", "mass.volume", 'J'), ("volume_uncertainty_mm3", "mass.volumeUncertainty", 'K')] {
        form.push(ctx.num(key, label, Unit::Plain, record[key].as_f64()).letter(letter));
    }
    form.push(text_input(ctx, "volume_source", "mass.volumeSource", &record["volume_source"]));
    form.push(text_input(ctx, "material_name", "mass.material", &material["name"]));
    form.push(text_input(ctx, "material_source", "mass.densitySource", &material["source"]));
    for (key, label, letter) in [("density_g_cm3", "mass.density", 'L'), ("density_uncertainty_g_cm3", "mass.densityUncertainty", 'M')] {
        form.push(ctx.num(key, label, Unit::Plain, material[key].as_f64()).letter(letter));
    }
    if selected != "new" && is_load {
        form.push(button(ctx, "remove", "mass.remove"));
    }
    if kind == "component" && item["status"] == "stale" {
        form.push(button(ctx, "reconfirm", "mass.reconfirm"));
    }
    form
}

fn mass_edit(app: &BikeCraftApp, changes: Value) -> Outcome {
    // studio.js commitMassChanges: attach via assembly.mass_properties,
    // then send mass_properties_changes through project.geometry.
    let doc = app.doc();
    if doc.document["mass_properties"].is_null() {
        app.engine.operation("assembly.mass_properties", json!({"document":doc.document,"changes":changes})).map(Some)
    } else {
        app.engine
            .geometry_edit(
                &doc.document,
                &doc.drawing.scene,
                &[],
                app.reference_frame,
                Map::from_iter([("mass_properties_changes".into(), changes)]),
            )
            .map(Some)
    }
}

/// The Mass boxes a record can leave out: without a centre basis, without the calculated
/// basis, and with it.
pub(crate) const LEFT_OUT: [&[&str]; 3] = [
    &["center_x", "center_y", "center_z", "uncertainty_x", "uncertainty_y", "uncertainty_z", "center_source"],
    &[
        "volume_mm3",
        "volume_uncertainty_mm3",
        "volume_source",
        "material_name",
        "material_source",
        "density_g_cm3",
        "density_uncertainty_g_cm3",
    ],
    &["mass_g", "mass_uncertainty_g"],
];

fn save_mass(d: &Draft) -> Outcome {
    let item = d.sel("item", "new");
    let (kind, id) = item.split_once(':').unwrap_or(("load", ""));
    let loads = d.doc()["mass_properties"]["loads"].as_array().cloned().unwrap_or_default();
    let current = if kind == "component" {
        &d.doc()["mass_properties"]["components"][id]
    } else {
        loads.iter().find(|row| row["id"] == id).map_or(&Value::Null, |row| &row["record"])
    };
    // The box that is missing is the one highlighted.
    let err = |key: &str| d.field_error(key, d.app.lang().t("mass.invalid").to_string());
    let number = |key: &str, previous: &Value| d.get(key).unwrap_or(previous).clone();
    let text = |key: &str| d.text(key).filter(|s| !s.is_empty());
    let basis = text("basis").ok_or_else(|| err("basis"))?;
    let calculated = basis == "calculated";
    let mass = if calculated { Value::Null } else { number("mass_g", &current["mass_g"]) };
    let source = if calculated || mass.is_number() {
        text("source").ok_or_else(|| err("source"))?
    } else {
        text("source").unwrap_or_else(|| d.app.lang().t("mass.state.missing").into())
    };
    let quantity = if kind == "component" { json!(1) } else { number("quantity", current.get("quantity").unwrap_or(&json!(1))) };
    let quantity = quantity.as_f64().filter(|n| n.fract() == 0. && (1. ..=1000.).contains(n)).ok_or_else(|| err("quantity"))? as u32;
    let center_basis = text("center_basis");
    // A typed value the chosen basis leaves out of the record is not dropped without a word.
    let typed = |key: &&str| {
        d.form.fields.iter().zip(d.draft).any(|(f, t)| f.key == **key && !t.trim().is_empty() && t.trim() != f.value.trim())
    };
    let [center, volume, value] = LEFT_OUT;
    let unused: [(bool, &str, &str, &[&str]); 3] = [
        (center_basis.is_none(), "center_basis", "diagram.refusal.massCenter", center),
        (!calculated, "basis", "diagram.refusal.massVolume", volume),
        (calculated, "basis", "diagram.refusal.massValue", value),
    ];
    if let Some(&(_, on, said, _)) = unused.iter().find(|(applies, _, _, keys)| *applies && keys.iter().any(typed)) {
        let lang = d.app.lang();
        // The sentences load with the panel's drawing; until then the general one.
        let text = if lang.has(said) { lang.t(said).to_string() } else { super::tubi::awaited(d.app, said) };
        return Err(d.field_error(on, text));
    }
    // studio.js massRecordFromEditor. Omit unqualified calculated geometry.
    let mut record = json!({"basis":basis,"source":source,"quantity":quantity,
        "variant":text("variant"),"mass_g":mass,
        "mass_uncertainty_g":if calculated { Value::Null } else { number("mass_uncertainty_g", &current["mass_uncertainty_g"]) },
        "center_basis":center_basis});
    if center_basis.is_some() {
        let center = AXES
            .map(|(key, _, _)| key)
            .into_iter()
            .enumerate()
            .map(|(i, axis)| number(&format!("center_{axis}"), &current["center_mm"][i]))
            .collect::<Vec<_>>();
        let uncertainty = AXES
            .map(|(key, _, _)| key)
            .into_iter()
            .enumerate()
            .map(|(i, axis)| number(&format!("uncertainty_{axis}"), &current["center_uncertainty_mm"][i]))
            .collect::<Vec<_>>();
        record["center_mm"] = json!(center);
        record["center_source"] = json!(text("center_source").ok_or_else(|| err("center_source"))?);
        if uncertainty.iter().any(Value::is_number) {
            record["center_uncertainty_mm"] = json!(uncertainty);
        }
    }
    if calculated {
        if d.text("qualified").as_deref() != Some("true") {
            return Err(d.app.lang().t("mass.volumeRequired").into());
        }
        record["volume_basis"] = json!("qualified_physical");
        record["volume_mm3"] = number("volume_mm3", &current["volume_mm3"]);
        record["volume_source"] = json!(text("volume_source").ok_or_else(|| err("volume_source"))?);
        record["volume_uncertainty_mm3"] = number("volume_uncertainty_mm3", &current["volume_uncertainty_mm3"]);
        record["material"] = json!({"name":text("material_name").ok_or_else(|| err("material_name"))?,
            "source":text("material_source").ok_or_else(|| err("material_source"))?,
            "density_g_cm3":number("density_g_cm3",&current["material"]["density_g_cm3"]),
            "density_uncertainty_g_cm3":number("density_uncertainty_g_cm3",&current["material"]["density_uncertainty_g_cm3"])});
    }
    let changes = if kind == "component" {
        json!({"components":{(id):record}})
    } else {
        let (mut loads, id) = if id.is_empty() {
            // Stable per-document identifiers survive undo and need no platform RNG.
            let mut next = 1;
            while loads.iter().any(|row| row["id"] == format!("load_{next}")) {
                next += 1;
            }
            (loads, format!("load_{next}"))
        } else {
            (loads, id.to_string())
        };
        let row = json!({"id":id,"label":text("label").ok_or_else(|| err("label"))?,"category":text("category").ok_or_else(|| err("category"))?,"record":record});
        if let Some(existing) = loads.iter_mut().find(|entry| entry["id"] == id) {
            *existing = row;
        } else {
            loads.push(row);
        }
        json!({"loads":loads})
    };
    mass_edit(d.app, changes)
}

fn mass_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let item = context(app).sel("item", "new");
    let (_, id) = item.split_once(':').unwrap_or(("", ""));
    match key {
        "enable" => mass_edit(app, json!({})),
        "reconfirm" => mass_edit(app, json!({"reconfirm_components":[id]})),
        "remove" => {
            let rows = app.doc().document["mass_properties"]["loads"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|row| row["id"] != id)
                .collect::<Vec<_>>();
            let result = mass_edit(app, json!({"loads":rows}))?;
            app.panel_mut().expect("active form").sel.remove("item");
            Ok(result)
        }
        _ => Ok(None),
    }
}

const SUPPORT: [(&str, &str, &str, Option<usize>); 6] = [
    ("front_x", "massSupport.frontX", "front_axle_xz_mm", Some(0)),
    ("front_z", "massSupport.frontZ", "front_axle_xz_mm", Some(1)),
    ("rear_x", "massSupport.rearX", "rear_axle_xz_mm", Some(0)),
    ("rear_z", "massSupport.rearZ", "rear_axle_xz_mm", Some(1)),
    ("front_radius", "massSupport.frontRadius", "front_radius_mm", None),
    ("rear_radius", "massSupport.rearRadius", "rear_radius_mm", None),
];

fn support_value<'a>(uncertainty: &'a Value, key: &str, index: Option<usize>) -> &'a Value {
    index.map_or(&uncertainty[key], |i| &uncertainty[key][i])
}

fn tolerances(ctx: &Ctx) -> Form {
    let mut form = Form { diagram: Some("check_tolerances"), ..Form::default() };
    let support = &ctx.scene()["mass_properties"]["ground_support"];
    let uncertainty = &ctx.app.doc().document["mass_properties"]["ground_uncertainty"];
    for (letter, (field, label, key, index)) in ('A'..='F').zip(SUPPORT) {
        form.push(ctx.num(field, label, Unit::Mm, support_value(uncertainty, key, index).as_f64()).letter(letter));
    }
    form.push(text_input(ctx, "source", "massSupport.source", &uncertainty["source"]));
    form.push(button(ctx, "remove", "massSupport.remove").enabled(uncertainty.is_object()));
    form.notes.push(ctx.t("massSupport.help"));
    let (state, result) = match support["status"].as_str() {
        Some("bounded") => (
            "p4.pass",
            format!("{} … {}", ctx.mm(support["wheelbase_interval_mm"][0].as_f64()), ctx.mm(support["wheelbase_interval_mm"][1].as_f64())),
        ),
        Some("indeterminate") => ("p4.unknown", localized(ctx, "massSupport.", support["reason"].as_str().unwrap_or("indeterminate"))),
        _ => ("p4.unknown", ctx.t("massSupport.default")),
    };
    form.push(table(ctx, "support", &["p4.status", "wheelbase"], vec![vec![ctx.t(state), result]]));
    form
}

fn save_tolerances(d: &Draft) -> Outcome {
    let current = &d.doc()["mass_properties"]["ground_uncertainty"];
    let err = || d.app.lang().t("massSupport.invalid").to_string();
    // What is typed wrong is said before what is still empty.
    for (field, ..) in SUPPORT {
        if let Some(value) = d.get(field).and_then(Value::as_f64) {
            d.in_range(field, Unit::Mm, value, 0., 500.)?;
        }
    }
    let mut values = Vec::with_capacity(SUPPORT.len());
    for (field, _, key, index) in SUPPORT {
        let value = d
            .get(field)
            .unwrap_or_else(|| support_value(current, key, index))
            .as_f64()
            .ok_or_else(|| d.field_error(field, err()))?;
        d.in_range(field, Unit::Mm, value, 0., 500.)?;
        values.push(value);
    }
    let source = d.text("source").filter(|s| !s.is_empty()).ok_or_else(|| d.field_error("source", err()))?;
    // mass-support.js submit, including axial tolerance order.
    mass_edit(
        d.app,
        json!({"ground_uncertainty":{"front_axle_xz_mm":values[..2],"rear_axle_xz_mm":values[2..4],
        "front_radius_mm":values[4],"rear_radius_mm":values[5],"source":source}}),
    )
}

fn clear_tolerances(app: &mut BikeCraftApp, _: &str) -> Outcome {
    mass_edit(app, json!({"ground_uncertainty":null}))
}

#[allow(clippy::too_many_arguments)]
fn study_num(ctx: &Ctx, form: &mut Form, args: &Value, key: &str, label: &str, unit: Unit, default: Option<f64>, letter: char) {
    form.push(ctx.num(key, label, unit, args[key].as_f64().or(default)).letter(letter));
}

fn clearance_rows(ctx: &Ctx, results: &Value) -> Vec<Vec<String>> {
    results
        .as_object()
        .into_iter()
        .flat_map(Map::iter)
        .filter(|(_, row)| row.is_object())
        .map(|(id, row)| {
            let part = if let Some((moving, fixed)) = id.split_once(':') {
                let part = localized(ctx, "steering.part.", moving);
                if let Some(id) = fixed.strip_suffix("_bottle") {
                    ctx.lang.f("steering.mountedPair", &[("part", &part), ("id", &super::record_names::id_in_text(ctx.lang, &ctx.app.doc().document, Of::Mount, id))])
                } else {
                    let item = if fixed == "frame_bag" { ctx.t("cargo.bag.title") } else { localized(ctx, "steering.fixed.", fixed) };
                    format!("{part} · {item}")
                }
            } else {
                localized(ctx, "steering.part.", id)
            };
            let status = localized(ctx, "steering.state.", row["status"].as_str().unwrap_or("indeterminate"));
            let worst =
                row["worst_sample_deg"].as_f64().or_else(|| row["worst_angle_deg"].as_f64()).map(|v| format!("{}°", ctx.lang.number(v, 1)));
            let compression = row["worst_sample_mm"].as_f64().or_else(|| row["worst_compression_mm"].as_f64()).map(|v| ctx.mm(Some(v)));
            let position = worst.into_iter().chain(compression).collect::<Vec<_>>().join(" / ");
            vec![part, status, ctx.mm(row["lower_mm"].as_f64()), ctx.mm(row["upper_mm"].as_f64()), position]
        })
        .collect()
}

fn clearances(ctx: &Ctx, form: &mut Form, name: &str, data: &Value) {
    let rows = clearance_rows(ctx, data);
    if !rows.is_empty() {
        form.push(table(ctx, name, &["p4.measure", "p4.status", "p4.lower", "p4.upper", "p4.worst"], rows));
    }
}

fn steering(ctx: &Ctx) -> Form {
    let mut form = Form { transient_draft: true, ..window() };
    let mode = ctx.sel("analysis", "toe");
    form.diagram = Some(match mode.as_str() {
        "front" => "check_steering-front",
        "mounted" => "check_steering-mounted",
        _ => "check_steering-toe",
    });
    let args = setting(ctx, &format!("steering_{mode}"));
    form.push(
        ctx.choice(
            "analysis",
            "steering.analysis",
            choices(ctx, &[("toe", "steering.toe"), ("front", "steering.front"), ("mounted", "steering.mounted")]),
            &mode,
        )
        .behaviour(Behaviour::Selector),
    );
    study_num(ctx, &mut form, &args, "angle_deg", "steering.angle", Unit::Deg, Some(0.), 'A');
    study_num(ctx, &mut form, &args, "step_deg", "steering.step", Unit::Deg, Some(5.), 'B');
    if mode == "mounted" {
        for side in ["left", "right"] {
            let primary = side == "left";
            form.heading(&ctx.t(&format!("steering.mounted.{side}")));
            let model = &args["mounted_clearance"][side];
            let mut f = ctx.num(&format!("{side}:hand"), "steering.handRadius", Unit::Mm, model["hand_radius_mm"].as_f64());
            f.letter = primary.then_some('C');
            form.push(f);
            let lever = &model["lever"];
            form.push(ctx.check(&format!("{side}:lever"), "steering.includeLever", lever.is_object()));
            let mut f = ctx.num(&format!("{side}:radius"), "steering.leverRadius", Unit::Mm, lever["radius_mm"].as_f64());
            f.letter = primary.then_some('D');
            form.push(f);
            for (end, labels) in [
                ("start", ["steering.startX", "steering.startY", "steering.startZ"]),
                ("end", ["steering.endX", "steering.endY", "steering.endZ"]),
            ] {
                for (i, (label, letter)) in labels.into_iter().zip(['E', 'F', 'G']).enumerate() {
                    let v = lever[format!("{end}_offset_mm")][i].as_f64();
                    let mut f = ctx.num(&format!("{side}:{end}{i}"), label, Unit::Mm, v);
                    f.letter = (primary && end == "start").then_some(letter);
                    form.push(f);
                }
            }
        }
        form.notes.push(ctx.t("steering.mountedInputHelp"));
    }
    form.push(button(ctx, "pose", "p4.calculatePose"));
    form.push(button(ctx, "sweep", "steering.sweep"));
    if mode == "mounted" && args.is_null() {
        return form;
    }
    let input = if args.is_null() { json!({"analysis":mode,"angle_deg":0}) } else { args };
    match cached(ctx, "steering", "project.steering", input) {
        Ok(result) => {
            let rows = steering_pairs(&result);
            if rows.as_object().is_some_and(Map::is_empty) && mode == "toe" {
                let (action, label, hint_key, fallback) = if ctx.app.doc().document["drivetrain"].is_null() {
                    ("open_drivetrain", "lean.drivetrain", "diagram.check_steering.no_drive_cta", "rider.shoesSetup")
                } else {
                    ("open_shoes", "steering.configureShoes", "diagram.check_steering.no_shoes_cta", "steering.noShoes")
                };
                let hint = if ctx.lang.has(hint_key) { ctx.t(hint_key) } else { ctx.t(fallback) };
                form.push(button(ctx, action, label).hint(hint));
            }
            clearances(ctx, &mut form, "pose_results", rows);
            clearances(ctx, &mut form, "sweep_results", steering_pairs(&result["sweep"]));
        }
        Err(e) => form.notes.push(report_note(ctx.app, e)),
    }
    form
}

fn steering_pairs(result: &Value) -> &Value {
    result.get("mounted_clearances").or_else(|| result.get("front_clearances")).unwrap_or(&result["feet"])
}

fn lean(ctx: &Ctx) -> Form {
    let mut form = Form { transient_draft: true, ..window() };
    form.diagram = Some("check_lean");
    let args = setting(ctx, "lean");
    let args = if args.is_null() { json!({"side":"right","phase":"lowest","angle_deg":0}) } else { args };
    form.push(
        ctx.choice(
            "side",
            "lean.side",
            choices(ctx, &[("left", "lean.left"), ("right", "lean.right")]),
            args["side"].as_str().unwrap_or("right"),
        )
        .letter('A'),
    );
    form.push(
        ctx.choice(
            "phase",
            "lean.phase",
            choices(ctx, &[("lowest", "lean.lowest"), ("current", "lean.current")]),
            args["phase"].as_str().unwrap_or("lowest"),
        )
        .letter('B'),
    );
    study_num(ctx, &mut form, &args, "angle_deg", "lean.angle", Unit::Deg, Some(0.), 'C');
    form.push(button(ctx, "pose", "p4.calculatePose"));
    match cached(ctx, "lean", "project.lean", args) {
        Ok(result) => {
            let contact = &result["first_contact"];
            let bb = &result["bb_height_mm"];
            let rows = std::iter::once(("bb", bb))
                .chain(result["part_clearances_mm"].as_object().into_iter().flat_map(Map::iter).map(|(part, v)| (part.as_str(), v)))
                .map(|(part, v)| {
                    let state = match v.as_f64() {
                        Some(v) if v < -0.001 => "p4.fail",
                        Some(v) if v <= 0.001 => "p4.touching",
                        Some(_) => "p4.pass",
                        None => "p4.unknown",
                    };
                    vec![localized(ctx, "lean.", part), ctx.t(state), ctx.mm(v.as_f64())]
                })
                .collect();
            form.push(table(ctx, "clearance", &["p4.measure", "p4.status", "lean.clearances"], rows));
            if let (Some(part), Some(angle)) = (contact["part"].as_str(), contact["angle_deg"].as_f64()) {
                form.notes
                    .push(ctx.lang.f("lean.first", &[("part", &localized(ctx, "lean.", part)), ("angle", &ctx.lang.number(angle, 1))]));
            } else if result["has_drivetrain"] == true {
                form.notes.push(ctx.lang.f("lean.noContact", &[("limit", &display(ctx, &result["limit_deg"], ""))]));
            } else if result["has_drivetrain"] == false {
                form.push(button(ctx, "open_drivetrain", "lean.drivetrain").hint(ctx.t("lean.missing")));
            }
        }
        Err(e) => form.notes.push(report_note(ctx.app, e)),
    }
    form
}

const FORK_DEFAULT: [(&str, &str, Unit, f64); 3] = [
    ("steering_angle_deg", "steering.angle", Unit::Deg, 0.),
    ("max_step_mm", "fork-travel.step", Unit::Mm, 5.),
    ("tolerance_mm", "fork-travel.tolerance", Unit::Mm, 1.),
];
const FORK_DOMAIN: [(&str, &str, Unit, f64); 5] = [
    ("from_deg", "forkDomain.from", Unit::Deg, -30.),
    ("to_deg", "forkDomain.to", Unit::Deg, 30.),
    ("max_step_deg", "forkDomain.angleStep", Unit::Deg, 15.),
    ("max_step_mm", "forkDomain.travelStep", Unit::Mm, 10.),
    ("tolerance_mm", "fork-travel.tolerance", Unit::Mm, 1.),
];

fn fork(ctx: &Ctx) -> Form {
    let mut form = Form { transient_draft: true, ..window() };
    let mode = ctx.sel("domain", "travel");
    let domain = mode == "domain";
    form.diagram = Some(if domain { "check_fork_domain" } else { "check_fork_travel" });
    let args = setting(ctx, &format!("fork_{mode}"));
    form.push(
        ctx.choice(
            "domain",
            "steering.analysis",
            choices(ctx, &[("travel", "fork-travel.title"), ("domain", "forkDomain.heading")]),
            &mode,
        )
        .behaviour(Behaviour::Selector),
    );
    let fields = if domain { FORK_DOMAIN.as_slice() } else { FORK_DEFAULT.as_slice() };
    for (letter, &(key, label, unit, default)) in ('A'..='Z').zip(fields) {
        study_num(ctx, &mut form, &args, key, label, unit, Some(default), letter);
    }
    form.push(button(ctx, "run", if domain { "forkDomain.run" } else { "fork-travel.run" }));
    if args.is_null() && (domain || ctx.scene()["front_end"]["suspension"].is_null()) {
        form.notes.push(ctx.t(if domain { "forkDomain.help" } else { "fork-travel.help" }));
        return form;
    }
    let (slot, operation) = if domain { ("fork_domain", "project.fork_steering_envelope") } else { ("fork_travel", "project.fork_travel") };
    match cached(ctx, slot, operation, if args.is_null() { json!({}) } else { args }) {
        Ok(report) if domain => {
            let results = json!({"tire_to_down_tube":report["tire_to_down_tube"],"crown_to_tire":report["crown_to_tire"]});
            clearances(ctx, &mut form, "envelope", &results);
            if let (Some(angles), Some(compressions)) = (report["angles"].as_array(), report["compression_samples_mm"].as_array()) {
                form.notes.push(ctx.lang.f("forkDomain.complete", &[("count", &(angles.len() * compressions.len()).to_string())]));
            }
        }
        Ok(report) => {
            clearances(ctx, &mut form, "travel", &report["clearances"]);
            if let Some(samples) = report["samples"].as_array() {
                form.notes.push(ctx.lang.f("fork-travel.complete", &[("count", &samples.len().to_string())]));
            }
        }
        Err(e) => form.notes.push(report_note(ctx.app, e)),
    }
    form
}

const UCI: [(&str, &str); 2] = [("uci-road-mass-2026-02", "uci.february"), ("uci-road-mass-2026-10-19", "uci.october")];

fn uci(ctx: &Ctx) -> Form {
    let mut form = Form { transient_draft: true, ..window() };
    form.diagram = Some("check_uci");
    let profile = ctx.sel("profile", UCI[0].0);
    let args = setting(ctx, &profile);
    form.push(ctx.choice("profile", "uci.profile", choices(ctx, &UCI), &profile).behaviour(Behaviour::Selector));
    form.push(button(ctx, "run", "uci.recalculate"));
    let args = if args.is_null() { json!({"profile":profile,"measurements":{}}) } else { args };
    match cached(ctx, "uci", "project.uci", args.clone()) {
        Ok(report) => {
            // No "within limits" beside a refused value: it is of the values saved before.
            let refused = ctx.app.panel().is_some_and(|p| p.error.is_some());
            let entries = report["checks"].as_array().into_iter().flatten();
            let rows = entries
                .clone()
                .map(|row| {
                    let id = row["id"].as_str().unwrap_or_default();
                    let unit = match row["unit"].as_str() {
                        Some("deg") => "°",
                        Some("mm") => ctx.units.suffix(),
                        _ => "",
                    };
                    let fmt = |v: &Value| if unit == ctx.units.suffix() { ctx.mm(v.as_f64()) } else { display(ctx, v, unit) };
                    let limit = if row["min"].is_null() {
                        format!("≤ {}", fmt(&row["max"]))
                    } else if row["max"].is_null() {
                        format!("≥ {}", fmt(&row["min"]))
                    } else {
                        format!("{} … {}", fmt(&row["min"]), fmt(&row["max"]))
                    };
                    vec![
                        localized(ctx, "uci.field.", id),
                        match row["status"].as_str().unwrap_or("needs_measurement") {
                            "within_limits" if refused => "—".into(),
                            status => localized(ctx, "uci.state.", status),
                        },
                        fmt(&row["value"]),
                        limit,
                        localized(ctx, "uci.basis.", row["basis"].as_str().unwrap_or("missing")),
                        row["article"].as_str().unwrap_or("").into(),
                    ]
                })
                .collect();
            form.push(table(
                ctx,
                "rules",
                &["uci.rules", "p4.status", "p4.current", "p4.range", "frameEvidence.basis", "p4.article"],
                rows,
            ));
            for (group, base) in [("frame", b'A'), ("wheels", b'H'), ("fit", b'P')] {
                form.heading(&ctx.t(&format!("uci.group.{group}")));
                for (i, row) in entries.clone().filter(|row| row["group"] == group).enumerate() {
                    let id = row["id"].as_str().unwrap_or_default();
                    let unit = match row["unit"].as_str() {
                        Some("deg") => Unit::Deg,
                        Some("mm") => Unit::Mm,
                        _ => Unit::Plain,
                    };
                    form.push(
                        ctx.num(id, &format!("uci.field.{id}"), unit, args["measurements"][id].as_f64()).letter((base + i as u8) as char),
                    );
                }
            }
            form.notes.push(ctx.t("uci.intro"));
        }
        Err(e) => form.notes.push(report_note(ctx.app, e)),
    }
    form
}

/// Apply here only sends to the button, but a value the core refuses is said first.
fn apply_check(d: &Draft) -> Outcome {
    let ctx = context(d.app);
    let said = |key: Option<String>, message: String| match key {
        Some(key) => d.field_error(&key, message),
        None => message,
    };
    let inputs = super::ciclista::draft_values_with_focus(d.app, d.form)
        .map_err(|(field, message)| said(field.and_then(|i| d.form.fields.get(i)).map(|f| f.key.clone()), message))?;
    // The sweep reads the step too.
    let action = if d.touched("step_deg") { "sweep" } else { "" };
    if let Some((_, slot, op, args)) =
        check_request(&ctx, d.form, d.cmd, action, inputs).map_err(|(key, message)| said(key, message))?
    {
        cached(&ctx, slot, op, args).map_err(|e| prerequisite(&ctx, e))?;
    }
    run_with_button(d)
}

/// A part the study needs and the bike has not got, in words.
fn prerequisite(ctx: &Ctx, error: String) -> String {
    if error.contains("requires a fitted cockpit") && ctx.lang.has("diagram.check_steering.need_cockpit") {
        ctx.t("diagram.check_steering.need_cockpit")
    } else {
        worded(ctx.app, error)
    }
}

/// What the panel's button asks the core: state key, cache slot, operation and arguments.
type Request = (String, &'static str, &'static str, Value);

/// An `Err` names the box that is wrong, or none when the sentence is about no one box.
fn check_request(
    ctx: &Ctx,
    form: &Form,
    cmd: &str,
    action: &str,
    mut inputs: Map<String, Value>,
) -> Result<Option<Request>, (Option<String>, String)> {
    Ok(Some(match cmd {
        "steering" => {
            let mode = ctx.sel("analysis", "toe");
            let mut args = json!({"analysis":mode,"angle_deg":inputs["angle_deg"]});
            // steering.js run/prepare, sweep options and mounted models.
            if action == "sweep" {
                if !inputs["step_deg"].is_number() {
                    return Err((Some("step_deg".into()), ctx.t("steering.stepError")));
                }
                args["step_deg"] = inputs["step_deg"].clone();
            }
            if mode == "mounted" {
                let mut mounted = json!({"include_frame_tubes":true,"include_frame_bag":true,"include_frame_pump":true});
                for side in ["left", "right"] {
                    if inputs[&format!("{side}:hand")].is_number() {
                        mounted[side]["hand_radius_mm"] = inputs[&format!("{side}:hand")].clone();
                    }
                    if inputs[&format!("{side}:lever")] == true {
                        // Name the empty box, and mark it: the core would only say it read `null`.
                        let needed = [
                            ("radius", "steering.leverRadius"),
                            ("start0", "steering.startX"),
                            ("start1", "steering.startY"),
                            ("start2", "steering.startZ"),
                            ("end0", "steering.endX"),
                            ("end1", "steering.endY"),
                            ("end2", "steering.endZ"),
                        ];
                        for (field, label) in needed {
                            let key = format!("{side}:{field}");
                            if !inputs[&key].is_number() {
                                let field = format!("{} · {}", ctx.t(&format!("steering.mounted.{side}")), ctx.t(label));
                                return Err((Some(key), ctx.lang.f("refusal.empty", &[("field", &field)])));
                            }
                        }
                        let triplet = |end: &str| (0..3).map(|i| inputs[&format!("{side}:{end}{i}")].clone()).collect::<Vec<_>>();
                        mounted[side]["lever"] = json!({"start_offset_mm":triplet("start"),"end_offset_mm":triplet("end"),
                            "radius_mm":inputs[&format!("{side}:radius")]});
                    }
                }
                if mounted["left"].is_null() && mounted["right"].is_null() {
                    // A size no lever can have is wrong ticked or not: the core's own limits.
                    for side in ["left", "right"] {
                        for part in ["radius", "start0", "start1", "start2", "end0", "end1", "end2"] {
                            let (min, max) = if part == "radius" { (1., 50.) } else { (-250., 250.) };
                            let key = format!("{side}:{part}");
                            if inputs[&key].as_f64().is_some_and(|v| !(min..=max).contains(&v)) {
                                let label = form.field(&key).map_or(key.as_str(), |f| f.label.as_str());
                                // No limits in the sentence: a size inside them still needs a shape.
                                let said = if ctx.lang.has("diagram.check_steering.stray_lever") {
                                    ctx.lang.f("diagram.check_steering.stray_lever", &[("field", label)])
                                } else {
                                    ctx.t("steering.mountedNeedShapes")
                                };
                                return Err((Some(key), said));
                            }
                        }
                    }
                    // No shape at all is a rule about the hands and levers together: no box.
                    return Err((None, ctx.t("steering.mountedNeedShapes")));
                }
                args["mounted_clearance"] = mounted;
            }
            (format!("steering_{mode}"), "steering", "project.steering", args)
        }
        // lean.js schedule; fork-travel.js run and runDomain; uci.js solve.
        "lean" => ("lean".into(), "lean", "project.lean", Value::Object(inputs)),
        "fork_travel" if ctx.sel("domain", "travel") == "domain" => {
            ("fork_domain".into(), "fork_domain", "project.fork_steering_envelope", Value::Object(inputs))
        }
        "fork_travel" => ("fork_travel".into(), "fork_travel", "project.fork_travel", Value::Object(inputs)),
        "uci" => {
            let profile = ctx.sel("profile", UCI[0].0);
            inputs.retain(|_, v| v.is_number());
            (profile.clone(), "uci", "project.uci", json!({"profile":profile,"measurements":inputs}))
        }
        _ => return Ok(None),
    }))
}

fn run_check(app: &mut BikeCraftApp, action: &str) -> Outcome {
    if action == "open_shoes" {
        app.open_command("shoes");
        return Ok(None);
    }
    if action == "open_drivetrain" {
        app.open_command(crate::app::DRIVE_CONFIG);
        return Ok(None);
    }
    let cmd = app.panel().expect("active form").cmd;
    let form = app.form().expect("registered form");
    let inputs = match super::ciclista::draft_values_with_focus(app, &form) {
        Ok(inputs) => inputs,
        Err((field, message)) => {
            return Err(match field.and_then(|i| form.fields.get(i)) {
                Some(f) => app.mark_panel_field(&f.key, message),
                None => message,
            });
        }
    };
    let ctx = context(app);
    let request = check_request(&ctx, &form, cmd, action, inputs);
    let request = match request {
        Ok(request) => request,
        Err((Some(key), message)) => return Err(app.mark_panel_field(&key, message)),
        Err((None, message)) => return Err(message),
    };
    let Some((state_key, slot, op, args)) = request else { return Ok(None) };
    cached(&context(app), slot, op, args.clone()).map_err(|e| prerequisite(&context(app), e))?;
    store(app, &state_key, &args);
    Ok(None)
}

/// The core's refusals a check can show, in the panel's language.
fn worded(app: &BikeCraftApp, message: String) -> String {
    if message == "Mount a telescopic fork before studying its travel" {
        return app.lang().t("verifiche.needTelescopicFork").to_owned();
    }
    message
}

fn report_note(app: &BikeCraftApp, message: String) -> String {
    super::localize_refusal(app, &app.engine.failure(worded(app, message))).1
}

fn retry_weights(_: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        super::member_mass_door::retry();
    }
    Ok(None)
}

fn project(ctx: &Ctx) -> Form {
    let mut form = window();
    let mut rows: Vec<_> = ctx.scene()["project_review"]["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|finding| {
            let status = if finding["severity"] == "advisory" { "p4.advisory" } else { "p4.fail" };
            vec![crate::bottom::finding_text(ctx.lang, ctx.units, finding), ctx.t(status)]
        })
        .collect();
    // #236: the joint sheet's material diagnostics and fabrication notes.
    let (joint_rows, waits) = super::officina::joint_checks(ctx.app);
    for (hard, text) in joint_rows {
        rows.push(vec![text, ctx.t(if hard { "p4.fail" } else { "p4.advisory" })]);
    }
    if rows.is_empty() {
        rows.push(vec![ctx.t("p4.noFindings"), "—".into()]);
    }
    form.push(table(ctx, "findings", &["p4.measure", "p4.status"], rows));
    if waits {
        super::member_mass_door::hold_part(ctx.lang, &mut form);
    }
    form.notes.push(ctx.t("p4.projectChecksScope"));
    let constraints = &ctx.scene()["constraints"];
    if constraints.is_object() {
        let rows = [
            ("geometry.frontMode", "geometry.mode.", "mode"),
            ("geometry.rearMode", "geometry.field.", "rear_mode"),
            ("geometry.bbMode", "geometry.field.", "bb_mode"),
        ]
        .into_iter()
        .filter_map(|(label, prefix, key)| constraints[key].as_str().map(|value| vec![ctx.t(label), localized(ctx, prefix, value)]))
        .chain(std::iter::once(vec![ctx.t("inspector.lock"), ctx.t(if constraints["frame_locked"] == true { "p4.on" } else { "p4.off" })]))
        .chain(
            constraints["locked_fields"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|field| vec![ctx.t("geometry.locked"), localized(ctx, "geometry.field.", field)]),
        )
        .collect();
        form.push(table(ctx, "constraints", &["p4.measure", "p4.current"], rows));
    }
    form
}

fn member(ctx: &Ctx, id: &str) -> String {
    let key = match id {
        "bb_shell" => "shop.memberLabels.bb_shell",
        "seat_tube" => "shop.memberLabels.seat_tube",
        "head_tube" => "shop.memberLabels.head_tube",
        "top_tube" => "tube.role.top_tube",
        "down_tube" => "tube.role.down_tube",
        "chain_left" | "rear_chain_left" => "shop.memberLabels.chainstay_left",
        "chain_drive" | "rear_chain_drive" => "shop.memberLabels.chainstay_drive",
        "seat_left" | "rear_seat_left" => "shop.memberLabels.seatstay_left",
        "seat_drive" | "rear_seat_drive" => "shop.memberLabels.seatstay_drive",
        "chain_bridge" | "rear_chain_bridge" => "rear.part.chain_bridge",
        "seat_bridge" | "rear_seat_bridge" => "rear.part.seat_bridge",
        "rear_dropout_left" => "rear.part.dropout_left",
        "rear_dropout_drive" => "rear.part.dropout_drive",
        "bb" => "shop.pointLabels.bb_center",
        "seat_top" => "shop.pointLabels.seat_top",
        "rear_axle" => "annotation.datum.rear_axle",
        "rear_dropout_reference_left" => "shop.pointLabels.dropout_left_reference",
        "rear_dropout_reference_drive" => "shop.pointLabels.dropout_drive_reference",
        _ => return super::telaio::extra_tube_label(ctx.lang, &ctx.app.tubes(), id),
    };
    ctx.t(key)
}

fn connections(ctx: &Ctx) -> Form {
    let mut form = window();
    // frame-connectivity.js consumes the raw frame graph returned by
    // studio.js bindFrameConnectivity. project.connectivity wraps that same
    // report in graph and also exposes the nominal graph.
    match cached(ctx, "connections", "project.connectivity", json!({"kind":"frame"})) {
        Ok(report) => {
            let graph = &report["graph"];
            let groups = graph["components"].as_array().map_or(&[][..], Vec::as_slice);
            let members = graph["members"].as_array();
            form.heading(&ctx.t(match groups.len() {
                0 => "connectivity.noGroups",
                1 => "connectivity.oneGroup",
                _ => "connectivity.separateGroups",
            }));
            let rows = groups
                .iter()
                .enumerate()
                .map(|(i, group)| {
                    let ids = group
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(|id| {
                            let name = member(ctx, id);
                            let proxy = members
                                .into_iter()
                                .flatten()
                                .find(|row| row["id"] == id)
                                .is_some_and(|row| row["basis"].as_str().is_some_and(|basis| basis.contains("proxy")));
                            if proxy {
                                format!("{name} · {}", ctx.t("connectivity.proxy"))
                            } else {
                                name
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    vec![(i + 1).to_string(), ids]
                })
                .collect();
            form.push(table(ctx, "groups", &["p4.group", "p4.members"], rows));
            let anchors: Vec<_> = graph["anchors"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|row| row["host_kind"] == "abstract_datum")
                .map(|row| {
                    let id = row["member"].as_str().unwrap_or_default();
                    let host = row["host"].as_str().unwrap_or_default();
                    let group = groups.iter().position(|g| g.as_array().is_some_and(|ids| ids.iter().any(|entry| entry == id)));
                    vec![group.map_or_else(|| "—".into(), |i| (i + 1).to_string()), member(ctx, id), member(ctx, host)]
                })
                .collect();
            if !anchors.is_empty() {
                form.push(table(ctx, "anchors", &["p4.group", "p4.members", "connectivity.datums"], anchors));
            }
            form.notes.push(ctx.t("connectivity.projectChecks"));
            let proxies = graph["non_material_proxies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| row["id"].as_str())
                .map(|id| super::modello::body_label(ctx.lang, &ctx.app.tubes(), &ctx.app.doc().document, &ctx.app.doc().drawing.scene, id))
                .collect::<Vec<_>>()
                .join(", ");
            if !proxies.is_empty() {
                form.notes.push(ctx.lang.f("connectivity.envelopes", &[("ids", &proxies)]));
            }
            form.notes.push(ctx.t("connectivity.scope"));
        }
        Err(e) => form.notes.push(report_note(ctx.app, e)),
    }
    form
}
