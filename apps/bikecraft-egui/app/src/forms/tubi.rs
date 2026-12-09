//! Tubi tab: Tubi da catalogo, Profilo e curve, Sezioni, Manicotti, Foderi
//! verticali e orizzontali, Carro (U2c). U3 adds Materiale and Instradamento cavi
//! and the station-by-station profile editor here.

use serde_json::{json, Value};

use super::{no_action, no_instant, Anchor, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, Unit};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[
    Panel { cmd: "tube_catalog", frame_lock: true, build: tube_catalog, apply: apply_catalog, instant: no_instant, action: no_action },
    Panel { cmd: "profile", frame_lock: true, build: profile, apply: apply_profile, instant: no_instant, action: profile_action },
    Panel { cmd: "sections", frame_lock: true, build: sections, apply: apply_fields, instant: no_instant, action: no_action },
    Panel { cmd: "sleeves", frame_lock: true, build: sleeves, apply: apply_sleeves, instant: no_instant, action: no_action },
    Panel { cmd: "seatstays", frame_lock: true, build: seatstays, apply: apply_stays, instant: stays_instant, action: no_action },
    Panel { cmd: "chainstays", frame_lock: true, build: chainstays, apply: apply_stays, instant: stays_instant, action: no_action },
    Panel {
        cmd: "rear_triangle",
        frame_lock: true,
        build: rear_triangle,
        apply: apply_rear_triangle,
        instant: no_instant,
        action: rear_triangle_action,
    },
];

/// Rows this tab adds to the project tree (none yet: the frame's tubes are built in).
pub fn tree(_: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}

fn seatstays(c: &Ctx) -> Form {
    stays(c, false)
}

fn chainstays(c: &Ctx) -> Form {
    stays(c, true)
}

fn tube_catalog(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("seat_top", "head_top"), ("bb", "head_bottom")], ..Default::default() };
    let tubes = c.app.engine.tubes();
    let mut suppliers: Vec<String> = tubes.iter().map(|t| t.supplier.clone()).filter(|s| !s.is_empty()).collect();
    suppliers.sort();
    suppliers.dedup();
    for (member, anchor) in [("top_tube", Anchor::Between("seat_top", "head_top")), ("down_tube", Anchor::Between("bb", "head_bottom"))] {
        f.heading(&c.t(&format!("geometry.field.{member}")));
        let code = c.geometry()[member]["code"].as_str().unwrap_or("").to_string();
        let own = tubes.iter().find(|t| t.code == code).map(|t| t.supplier.clone()).unwrap_or_default();
        let supplier = c.sel(&format!("{member}.supplier"), &own);
        let mut sup: Vec<(String, String)> = vec![(String::new(), "—".into())];
        sup.extend(suppliers.iter().map(|s| (s.clone(), s.clone())));
        f.push(c.choice(&format!("{member}.supplier"), "catalog.tubeSupplier", sup, &supplier).behaviour(Behaviour::Selector));
        let mut codes: Vec<(String, String)> = tubes
            .iter()
            .filter(|t| supplier.is_empty() || t.supplier == supplier || t.code == code)
            .map(|t| (t.code.clone(), format!("{} · {} · Ø{:.1}", t.code, t.family, t.od)))
            .collect();
        if !code.is_empty() && !codes.iter().any(|(k, _)| *k == code) {
            codes.insert(0, (code.clone(), code.clone()));
        }
        f.push(c.choice(member, "catalog.tubeCode", codes, &code).at(anchor));
    }
    f
}

/// The wall at a tube's start, from its butting profile (`[[s, wall], …]`).
fn end_wall(details: &Value) -> Option<f64> {
    details["profile"][0][1].as_f64().or_else(|| details["wall"].as_f64())
}

pub const PROFILE_MEMBERS: &[&str] = &["top_tube", "down_tube", "seat_tube"];

fn tube_axis(member: &str) -> (&'static str, &'static str) {
    match member {
        "down_tube" => ("bb", "head_bottom"),
        "seat_tube" => ("bb", "seat_top"),
        _ => ("seat_top", "head_top"),
    }
}

fn profile(c: &Ctx) -> Form {
    let member = c.sel("member", "top_tube");
    let axis = tube_axis(&member);
    let mut f = Form { schematic: true, highlight: vec![axis], ..Default::default() };
    f.push(
        c.choice(
            "member",
            "tube.member",
            PROFILE_MEMBERS.iter().map(|m| (m.to_string(), c.t(&format!("tube.role.{m}")))).collect(),
            &member,
        )
        .behaviour(Behaviour::Selector),
    );
    let o = &c.scene()["effective_geometry"]["tube_overrides"][member.as_str()];
    let st = &o["stations"][0];
    let details = &c.scene()["tube_details"][member.as_str()];
    let od = details["diameters"][0].as_f64();
    let length = c.app.doc().drawing.parts.iter().find(|p| p.id == member).and_then(|p| p.length);
    let n = |v: &Value, d: Option<f64>| v.as_f64().or(d);
    let kind = st["kind"].as_str().unwrap_or("round");
    f.push(c.choice(
        "kind",
        "tube.shape",
        ["round", "oval", "rectangular", "aero"].iter().map(|k| (k.to_string(), c.t(&format!("tube.kind.{k}")))).collect(),
        kind,
    ));
    f.push(c.num("width_mm", "tube.width", Unit::Mm, n(&st["width_mm"], od)).at(Anchor::Between(axis.0, axis.1)));
    f.push(c.num("height_mm", "tube.height", Unit::Mm, n(&st["height_mm"], od)));
    f.push(c.num("wall_mm", "tube.wall", Unit::Mm, n(&st["wall_mm"], end_wall(details).or(Some(0.9)))));
    f.push(c.num("corner_radius_mm", "tube.cornerRadius", Unit::Mm, n(&st["corner_radius_mm"], Some(0.0))));
    f.push(c.num("stock_length_mm", "tube.stockLength", Unit::Mm, n(&o["stock_length_mm"], length.map(|l| l.ceil() + 20.0))));
    f.push(c.num("trim_start_mm", "tube.trim", Unit::Mm, n(&o["trim_start_mm"], Some(0.0))).at(Anchor::Point(axis.0)));
    f.push(c.num("roll_deg", "tube.roll", Unit::Deg, n(&o["roll_deg"], Some(0.0))));
    f.push(c.check("reverse", "tube.reverse", o["reverse"] == true));
    f.push(Field::new("source", c.t("tube.source"), Kind::Text, o["source"].as_str().unwrap_or("BikeCraft")));
    f.heading(&c.t("tube.chordPosition"));
    for i in 0..3 {
        let b = &o["bends"][i];
        f.push(c.num(&format!("bend{i}.fraction"), "tube.chordPosition", Unit::Pct, b["fraction"].as_f64()));
        f.push(c.num(&format!("bend{i}.offset_mm"), "tube.offset", Unit::Mm, b["offset_mm"].as_f64()));
        f.push(c.num(&format!("bend{i}.radius_mm"), "tube.radius", Unit::Mm, b["radius_mm"].as_f64()));
    }
    if o.is_object() {
        let reset = if member == "seat_tube" { "tube.resetStandard" } else { "tube.resetCatalogue" };
        f.push(Field::new("reset", c.t(reset), Kind::Button, ""));
    }
    f
}

fn sections(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("bb", "seat_top"), ("head_top", "head_bottom")], ..Default::default() };
    f.heading(&c.t("tube.role.seat_tube"));
    f.push(c.geo("seat_od", Unit::Mm).at(Anchor::Between("bb", "seat_top")));
    f.push(c.geo("seat_wall", Unit::Mm));
    f.heading(&crate::workspace::part_label(c.lang, "head_tube"));
    f.push(c.geo("head_od", Unit::Mm).at(Anchor::Between("head_top", "head_bottom")));
    f.push(c.geo("head_id", Unit::Mm));
    if c.geometry()["head_upper_od"].is_number() {
        f.push(c.geo("head_upper_od", Unit::Mm));
    }
    f.heading(&crate::workspace::part_label(c.lang, "bb_shell"));
    f.push(c.geo("bb_od", Unit::Mm).at(Anchor::Point("bb")));
    if c.geometry()["bb_bore"].is_number() {
        f.push(c.geo("bb_bore", Unit::Mm));
    }
    f.heading(&c.t("tube.section"));
    let details = &c.scene()["tube_details"];
    for member in ["top_tube", "down_tube", "chainstay_drive", "seatstay_drive"] {
        let d = &details[member];
        let Some(od) = d["diameters"][0].as_f64() else { continue };
        let wall = end_wall(d).map_or(String::new(), |w| format!(" × {}", c.units.format(w)));
        f.info(member, &crate::workspace::part_label(c.lang, member), format!("Ø{}{wall} {}", c.units.format(od), c.units.suffix()));
    }
    f
}

fn sleeves(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("bb", "seat_top")], ..Default::default() };
    for (key, title, datum, anchor) in [
        ("seat_sleeve", "sleeve.titleUpper", "sleeve.datumUpper", Anchor::Point("seat_top")),
        ("seat_sleeve_lower", "sleeve.titleLower", "sleeve.datumLower", Anchor::Point("bb")),
    ] {
        let s = &c.geometry()[key];
        f.heading(&c.t(title));
        let on = s.is_object();
        f.push(c.check(&format!("{key}.on"), if key == "seat_sleeve" { "sleeve.addUpper" } else { "sleeve.addLower" }, on));
        let n = |k: &str, d: f64| Some(s[k].as_f64().unwrap_or(d));
        f.push(c.num(&format!("{key}.length_mm"), "sleeve.length", Unit::Mm, n("length_mm", 60.0)).at(anchor));
        f.push(c.num(&format!("{key}.wall_mm"), "sleeve.wall", Unit::Mm, n("wall_mm", 1.5)));
        f.push(c.num(&format!("{key}.setback_mm"), datum, Unit::Mm, n("setback_mm", 0.0)));
        f.push(c.num(&format!("{key}.radial_gap_mm"), "sleeve.gap", Unit::Mm, n("radial_gap_mm", 0.0)));
    }
    f
}

fn stays(c: &Ctx, chain: bool) -> Form {
    let family = if chain { "chain" } else { "seat" };
    let side = c.sel("side", "drive");
    let member = format!("{family}stay_{side}");
    let axis = if chain { ("rear_axle", "bb") } else { ("rear_axle", "seat_top") };
    let mut f = Form { schematic: true, highlight: vec![axis], ..Default::default() };
    f.push(
        c.choice(
            "side",
            "rear.perSide",
            ["drive", "left"].iter().map(|s| (s.to_string(), c.t(&format!("rear.part.{family}_{s}")))).collect(),
            &side,
        )
        .behaviour(Behaviour::Selector),
    );
    let d = &c.scene()["tube_details"][member.as_str()];
    let length = c.app.doc().drawing.parts.iter().find(|p| p.id == member).and_then(|p| p.length);
    f.info("length", &crate::workspace::part_label(c.lang, &member), c.mm(length));
    f.push(c.num("diameter_mm", "rear.field.stayDiameter", Unit::Mm, d["diameters"][0].as_f64()).at(Anchor::Between(axis.0, axis.1)));
    f.push(c.num("wall_mm", "rear.field.stayWall", Unit::Mm, end_wall(d)));
    let rear = &c.scene()["rear_triangle"];
    let per_side =
        rear[format!("{family}_stays_per_side")] == true || c.geometry()["rear_triangle"][format!("{family}_stays_per_side")] == true;
    f.push(c.check("per_side", "rear.perSide", per_side).behaviour(Behaviour::Instant));
    // A schematic yoke has no stays of its own to edit (the core refuses).
    let layout = c.scene()["effective_geometry"]["chainstay_layout"].as_str().unwrap_or("tubular").to_string();
    if layout == "legacy_yoke" {
        for field in &mut f.fields {
            if matches!(field.key.as_str(), "diameter_mm" | "wall_mm" | "per_side") {
                field.enabled = false;
            }
        }
        f.notes.push(c.t("stays_tubular"));
    }
    if chain {
        f.push(c.geo("rear_old", Unit::Mm).at(Anchor::Point("rear_axle")));
        f.push(c.choice(
            "chainstay_layout",
            "geometry.field.chainstay_layout",
            vec![("tubular".into(), c.t("geometry.tubular")), ("legacy_yoke".into(), c.t("geometry.yoke"))],
            &layout,
        ));
    } else {
        let drop = c.geometry()["seat_stay_drop"].as_f64().or(Some(0.0));
        f.push(c.num("seat_stay_drop", "geometry.field.seat_stay_drop", Unit::Mm, drop).at(Anchor::Point("seat_top")));
    }
    f
}

fn rear_triangle(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("rear_axle", "bb"), ("rear_axle", "seat_top")], ..Default::default() };
    let r = &c.geometry()["rear_triangle"];
    if !r.is_object() {
        f.push(Field::new("seed", c.t("rear.configure"), Kind::Button, ""));
        f.notes.push(c.t("rear.panel"));
        return f;
    }
    let d = &r["dropouts"];
    let n = |k: &str| d[k].as_f64();
    let mode = d["mode"].as_str().unwrap_or("fixed");
    f.push(c.choice(
        "mode",
        "rear.dropout.type",
        vec![("fixed".into(), c.t("rear.dropout.fixed")), ("slider".into(), c.t("rear.dropout.slider"))],
        mode,
    ));
    if mode == "slider" {
        f.push(c.num("slider_position_mm", "rear.slider.position", Unit::Mm, n("slider_position_mm")).at(Anchor::Point("rear_axle")));
        f.push(c.num("slider_min_mm", "rear.field.forwardLimit", Unit::Mm, n("slider_min_mm")));
        f.push(c.num("slider_max_mm", "rear.field.rearwardLimit", Unit::Mm, n("slider_max_mm")));
    }
    f.push(c.num("left_reference_y_mm", "rear.field.leftY", Unit::Mm, n("left_reference_y_mm")));
    f.push(c.num("drive_reference_y_mm", "rear.field.driveY", Unit::Mm, n("drive_reference_y_mm")));
    f.push(c.num("plate_length_mm", "rear.field.plateLength", Unit::Mm, n("plate_length_mm")).at(Anchor::Point("rear_axle")));
    f.push(c.num("plate_height_mm", "rear.field.plateHeight", Unit::Mm, n("plate_height_mm")));
    f.push(c.num("plate_thickness_mm", "rear.field.plateThickness", Unit::Mm, n("plate_thickness_mm")));
    f.push(c.num("axle_diameter_mm", "rear.field.axleHole", Unit::Mm, n("axle_diameter_mm")));
    if c.locked() {
        for field in &mut f.fields {
            field.enabled = field.key == "slider_position_mm";
        }
    }
    f
}

// ----- applying ----------------------------------------------------------------------------

fn apply_fields(d: &Draft) -> Outcome {
    d.engine().set_fields(d.doc(), d.scene(), &d.pairs(), d.app.reference_frame).map(Some)
}

fn apply_catalog(d: &Draft) -> Outcome {
    let pairs: Vec<(&str, Value)> = d
        .edits
        .iter()
        .filter(|(f, _)| f.key == "top_tube" || f.key == "down_tube")
        .map(|(f, v)| (f.key.as_str(), json!({"code": v, "trim_start": 0, "reverse": false})))
        .collect();
    if pairs.is_empty() {
        return Ok(None);
    }
    d.engine().set_fields(d.doc(), d.scene(), &pairs, false).map(Some)
}

fn apply_profile(d: &Draft) -> Outcome {
    let member = d.sel("member", "top_tube");
    let kind = d.text("kind").unwrap_or_else(|| "round".into());
    let width = d.num("width_mm", Unit::Mm).ok_or("width")?;
    let height = if kind == "round" { width } else { d.num("height_mm", Unit::Mm).ok_or("height")? };
    let wall = d.num("wall_mm", Unit::Mm).ok_or("wall")?;
    let corner = d.num("corner_radius_mm", Unit::Mm).unwrap_or(0.0);
    let stock = d.num("stock_length_mm", Unit::Mm).ok_or("stock")?;
    let station =
        |s: f64| json!({"s_mm": s, "kind": kind, "width_mm": width, "height_mm": height, "wall_mm": wall, "corner_radius_mm": corner});
    let mut bends = Vec::new();
    for i in 0..3 {
        if let (Some(fr), Some(off), Some(r)) = (
            d.num(&format!("bend{i}.fraction"), Unit::Pct),
            d.num(&format!("bend{i}.offset_mm"), Unit::Mm),
            d.num(&format!("bend{i}.radius_mm"), Unit::Mm),
        ) {
            bends.push(json!({"fraction": fr, "offset_mm": off, "radius_mm": r}));
        }
    }
    let o = json!({
        "stock_length_mm": stock,
        "trim_start_mm": d.num("trim_start_mm", Unit::Mm).unwrap_or(0.0),
        "reverse": d.text("reverse").as_deref() == Some("true"),
        "roll_deg": d.num("roll_deg", Unit::Deg).unwrap_or(0.0),
        "source": d.text("source").filter(|s| !s.is_empty()).unwrap_or_else(|| "BikeCraft".into()),
        "stations": [station(0.0), station(stock)],
        "bends": bends,
    });
    let mut all = d.scene()["effective_geometry"]["tube_overrides"].as_object().cloned().unwrap_or_default();
    all.insert(member, o);
    d.engine().set_fields(d.doc(), d.scene(), &[("tube_overrides", Value::Object(all))], false).map(Some)
}

fn apply_sleeves(d: &Draft) -> Outcome {
    let mut pairs = Vec::new();
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        if !d.touched(&format!("{key}.")) {
            continue;
        }
        let value = if d.text(&format!("{key}.on")).as_deref() == Some("true") {
            let n = |k: &str| d.num(&format!("{key}.{k}"), Unit::Mm).unwrap_or(0.0);
            json!({"length_mm": n("length_mm"), "wall_mm": n("wall_mm"), "setback_mm": n("setback_mm"), "radial_gap_mm": n("radial_gap_mm")})
        } else {
            Value::Null
        };
        pairs.push((key, value));
    }
    d.engine().set_fields(d.doc(), d.scene(), &pairs, false).map(Some)
}

fn apply_stays(d: &Draft) -> Outcome {
    let family = if d.cmd == "chainstays" { "chain" } else { "seat" };
    let member = format!("{family}stay_{}", d.sel("side", "drive"));
    let eng = d.engine();
    let mut next = d.doc().clone();
    let mut scene = d.scene().clone();
    if d.get("diameter_mm").is_some() || d.get("wall_mm").is_some() {
        let section = json!({"diameter_mm": d.num("diameter_mm", Unit::Mm), "wall_mm": d.num("wall_mm", Unit::Mm)});
        next = eng.stay_edit(&next, &scene, &member, json!({"set_section": section}))?;
        scene = eng.side(&next, d.app.lang().code())?.scene;
    }
    let others: Vec<(&str, Value)> = d.pairs().into_iter().filter(|(k, _)| !matches!(*k, "diameter_mm" | "wall_mm")).collect();
    if !others.is_empty() {
        next = eng.set_fields(&next, &scene, &others, false)?;
    }
    Ok(Some(next))
}

fn apply_rear_triangle(d: &Draft) -> Outcome {
    let mut r = d.geometry()["rear_triangle"].clone();
    for (f, v) in &d.edits {
        r["dropouts"][f.key.as_str()] = v.clone();
    }
    d.engine().set_fields(d.doc(), d.scene(), &[("rear_triangle", r)], false).map(Some)
}

fn stays_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if key != "per_side" {
        return Ok(None);
    }
    let Some(cmd) = app.panel().map(|p| p.cmd) else { return Ok(None) };
    let family = if cmd == "chainstays" { "chain" } else { "seat" };
    let d = app.doc();
    app.engine.stay_edit(&d.document, &d.drawing.scene, &format!("{family}stay_drive"), json!({"set_per_side": value == "true"})).map(Some)
}

fn profile_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key != "reset" {
        return Ok(None);
    }
    let member = app.panel().and_then(|p| p.sel.get("member").cloned()).unwrap_or_else(|| "top_tube".into());
    let d = app.doc();
    // As Studio: the remaining overrides, an empty object when none is left.
    let mut all = d.drawing.scene["effective_geometry"]["tube_overrides"].as_object().cloned().unwrap_or_default();
    all.remove(&member);
    app.engine.set_fields(&d.document, &d.drawing.scene, &[("tube_overrides", Value::Object(all))], false).map(Some)
}

fn rear_triangle_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key != "seed" {
        return Ok(None);
    }
    app.engine.operation("project.rear_triangle", json!({"document": app.doc().document})).map(Some)
}
