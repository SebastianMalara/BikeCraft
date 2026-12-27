//! Frame features (#226): bosses, rivnuts, bottle and accessory mounts, eyelets,
//! cable stops, guides and clips, ports, grommets, vents and drains, grouped by
//! host tube. Each one sits on the shared feature placement (#225,
//! `docs/specs/feature-placement.md`). Mounts are `accessories`, the rest are
//! `cables.guides`, so routes and the Bottles and Cable routing panels keep
//! their references. The drawing and 3D markers ([`markers`], [`hit`],
//! [`open`]) open this editor on the feature they show.

use super::tubi::section;
use super::{Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::app::BikeCraftApp;
use egui::{Pos2, Stroke};
use super::record_names::{record, Of};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const PANELS: &[Panel] = &[
    Panel { cmd: "features", frame_lock: false, build, apply, instant, action },
    Panel { cmd: "vents", frame_lock: false, build: vents, apply: no_apply, instant: vents_instant, action: vents_action },
];

fn build(c: &Ctx) -> Form {
    super::diagram::frame_report(c, false)
}

fn vents(c: &Ctx) -> Form {
    super::diagram::frame_report(c, true)
}

/// Host tubes in list order; mounts may also sit on the fork blades.
const TUBES: &[&str] = &[
    "down_tube",
    "top_tube",
    "seat_tube",
    "head_tube",
    "bb_shell",
    "chain_left",
    "chain_drive",
    "seat_left",
    "seat_drive",
    "fork_left",
    "fork_right",
];
const REFERENCES: &[&str] = &["start", "end", "joint", "percent", "miter_start", "miter_end"];
const AROUND: &[&str] = &["angle", "perimeter", "face"];
const FACES: &[&str] = &["top", "bottom", "left", "right"];
const THREADS: &[&str] = &["M5", "M4", "M5_rivnut", "plain"];
const KINDS: &[&str] = &["guide", "stop", "port", "clip"];
const FITTINGS: &[&str] = &["cable", "grommet", "electronic", "vent", "drain"];
const EQUIPMENT: &[(&str, &str)] = &[("bosses", "attachment.bosses"), ("cage", "attachment.cage"), ("bottle", "attachment.bottle")];

/// The core's closed input ranges, shown as hints and checked before solving.
fn bounds(key: &str) -> Option<(f64, f64)> {
    Some(match key {
        "from_head" => (1., 2000.),
        "pair_angle" => (1., 179.),
        "pair.flat_deg" | "pair.start_deg" | "pair.end_deg" => (-180., 180.),
        "pair.lever_length_mm" => (0., 150.),
        "pair.lever_width_mm" => (0., 50.),
        "pair.lock_deg" => (0., 110.),
        "offset_mm" | "perimeter_mm" => (-2000.0, 2000.0),
        "percent" => (0.0, 100.0),
        "angle_deg" => (-180.0, 180.0),
        "face_offset_mm" => (-200.0, 200.0),
        "bore_diameter_mm" => (3.0, 12.0),
        "spacing_mm" => (20.0, 160.0),
        "boss_diameter_mm" => (7.0, 20.0),
        "boss_height_mm" => (1.0, 30.0),
        "length_mm" => (2.0, 60.0),
        "width_mm" => (2.0, 15.0),
        "opening_mm" | "stand_off_mm" => (0.0, 20.0),
        "channels" => (1.0, 4.0),
        "tilt_along_deg" | "tilt_side_deg" => (-60.0, 60.0),
        "slot_angle_deg" => (-90.0, 90.0),
        "end_radius_mm" => (0.0, 7.5),
        _ => return None,
    })
}

/// One feature: a mount (`m:<id>`) or a cable fitting (`g:<id>`), with its
/// saved record and its solved report.
struct Item<'a> {
    key: String,
    mount: bool,
    value: &'a Value,
    report: &'a Value,
}

impl Item<'_> {
    fn id(&self) -> &str {
        self.value["id"].as_str().unwrap_or("")
    }
    fn tube(&self) -> &str {
        self.value["tube"].as_str().unwrap_or(if self.mount { "down_tube" } else { "" })
    }
    /// Ports report the adapter's own limits. Bosses use the same host
    /// and section restrictions. Guides and clips have no wall hole.
    fn cuts_wall(&self) -> bool {
        if self.mount {
            self.report["tube_hole_mm"].is_number()
                && bikecraft_presentation::boss_cuts_wall(self.tube(), &self.report["placement"]["section_kind"])
        } else {
            self.report["tool"]["cut_limits"].as_array().is_some_and(Vec::is_empty)
        }
    }

    /// The saved placement, else the legacy position migrated to one that
    /// resolves to the same point (saving writes it).
    fn placement(&self) -> Value {
        [&self.value["placement"], &self.report["migrated_placement"]]
            .into_iter()
            .find(|p| p.is_object())
            .cloned()
            .unwrap_or_else(|| json!({"reference":"start","offset_mm":0,"around":"angle","angle_deg":0}))
    }
    /// The type shown in the list (`features.type.*`).
    fn kind(&self) -> &str {
        let v = self.value;
        if !self.mount {
            return match (v["kind"].as_str(), v["fitting"].as_str()) {
                (Some("port"), Some(f)) if f != "cable" => f,
                (Some(k), _) => k,
                _ => "guide",
            };
        }
        let tube = self.tube();
        if v["trunnions"].is_object() {
            "trunnions"
        } else if v["thread"] == "M5_rivnut" {
            "rivnut"
        } else if v["equipment"].as_str().is_some_and(|e| e != "bosses") {
            "mount"
        // A pattern of bosses holds a bottle or a cage; an eyelet is one hole
        // at a stay or fork (the seat tube has only bottle bosses).
        } else if v["count"].as_u64().unwrap_or(1) < 2
            && tube != "seat_tube"
            && (tube.starts_with("seat_") || tube.starts_with("chain_") || tube.starts_with("fork_"))
        {
            "eyelet"
        } else {
            "boss"
        }
    }
}

fn find<'a>(rows: &'a Value, id: &str) -> &'a Value {
    rows.as_array().into_iter().flatten().find(|r| r["id"] == id).unwrap_or(&Value::Null)
}

/// Every feature, grouped by host tube in [`TUBES`] order.
fn items(app: &BikeCraftApp) -> Vec<Item<'_>> {
    let (doc, scene) = (&app.doc().document, &app.doc().drawing.scene);
    let mut out: Vec<Item> = Vec::new();
    for (mount, rows, reports, prefix) in [
        (true, &doc["accessories"], &scene["accessories"]["mounts"], "m"),
        (false, &doc["cables"]["guides"], &scene["cables"]["guides"], "g"),
    ] {
        for value in rows.as_array().into_iter().flatten() {
            let id = value["id"].as_str().unwrap_or("");
            out.push(Item { key: format!("{prefix}:{id}"), mount, value, report: find(reports, id) });
        }
    }
    out.sort_by_key(|i| TUBES.iter().position(|t| *t == i.tube()).unwrap_or(TUBES.len()));
    out
}

fn selected<'a>(app: &'a BikeCraftApp, sel: &BTreeMap<String, String>) -> Option<Item<'a>> {
    let mut all = items(app);
    let at = sel.get("item").and_then(|k| all.iter().position(|i| &i.key == k)).unwrap_or(0);
    (at < all.len()).then(|| all.swap_remove(at))
}

pub(super) fn placement_diagram(app: &BikeCraftApp) -> Option<(&Value, f64)> {
    let item = selected(app, &app.panel()?.sel)?;
    Some((&item.report["placement"], item.report["tube_length_mm"].as_f64()?))
}

pub(super) fn preset_host(app: &BikeCraftApp, id: &str) -> Option<&'static str> {
    presets(app).iter().find(|p| p["id"] == id)?["parameters"]["tube"].as_str()
}

/// The built-in presets of the two feature families.
fn presets(app: &BikeCraftApp) -> &'static [Value] {
    static PRESETS: OnceLock<Vec<Value>> = OnceLock::new();
    PRESETS.get_or_init(|| {
        super::componenti::registry(app)["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| matches!(p["family"].as_str(), Some("feature_boss" | "feature_port" | "feature_trunnion")))
            .cloned()
            .collect()
    })
}

pub(super) fn tube_label(c: &Ctx, tube: &str) -> String {
    host_name(c.lang, &c.app.tubes(), tube)
}

/// A feature's host: a frame or fork tube, else an added one.
pub(crate) fn host_name(lang: crate::i18n::Lang, tubes: &bikecraft_core::FamilyTubes, tube: &str) -> String {
    if !TUBES.contains(&tube) {
        return super::telaio::extra_tube_label(lang, tubes, tube);
    }
    lang.t(&if tube.starts_with("fork_") { format!("attachment.tube.{tube}") } else { format!("cables.tube.{tube}") }).to_owned()
}

fn options(c: &Ctx, prefix: &str, values: &[&str]) -> Vec<(String, String)> {
    values.iter().map(|v| ((*v).into(), c.t(&format!("{prefix}{v}")))).collect()
}

fn tube_options(c: &Ctx, mount: bool, current: &str) -> Vec<(String, String)> {
    let geo = c.geometry();
    let topo = &geo["topology"];
    TUBES
        .iter()
        .filter(|t| {
            **t == current
                || match **t {
                    "top_tube" => topo["omit_top_tube"] != true,
                    "down_tube" => topo["omit_down_tube"] != true,
                    "seat_tube" | "head_tube" | "bb_shell" => true,
                    t if t.starts_with("fork_") => mount && c.app.doc().document["front_end"].is_object(),
                    _ => geo["rear_triangle"].is_object(),
                }
        })
        .map(|t| ((*t).into(), tube_label(c, t)))
        .chain(topo["extra_tubes"].as_array().into_iter().flatten().filter_map(|tube| {
            let id = tube["id"].as_str()?;
            Some((format!("extra_tube_{id}"), super::telaio::extra_tube_label(c.lang, &c.app.tubes(), id)))
        }))
        .collect()
}

fn number(c: &Ctx, key: &str, label: &str, unit: Unit, v: Option<f64>) -> Field {
    let field = c.num(key, label, unit, v);
    match bounds(key) {
        Some((lo, hi)) => {
            let u = super::unit_text(c.units, unit);
            field.hint(format!("{}{u} … {}{u}", super::format(c.lang, c.units, unit, lo), super::format(c.lang, c.units, unit, hi)))
        }
        None => field,
    }
}

fn mm(c: &Ctx, v: &Value) -> String {
    c.mm(v.as_f64())
}

/// A short reading of a placement, for the panels that show it without editing it.
pub fn summary(c: &Ctx, p: &Value) -> String {
    let reference = p["reference"].as_str().unwrap_or("start");
    let mut at = c.t(&format!("features.ref.{reference}"));
    match reference {
        "joint" => at = format!("{at} {}", p["joint"].as_str().map_or(String::new(), |id| joint_label(c.lang, id))),
        "percent" => at = format!("{at} {} %", super::format(c.lang, c.units, Unit::Plain, p["percent"].as_f64().unwrap_or(0.0))),
        _ => {}
    }
    let around = match p["around"].as_str().unwrap_or("angle") {
        "perimeter" => mm(c, &p["perimeter_mm"]),
        "face" => format!("{} {}", c.t(&format!("features.face.{}", p["face"].as_str().unwrap_or("top"))), mm(c, &p["face_offset_mm"])),
        _ => format!("{}°", super::format(c.lang, c.units, Unit::Deg, p["angle_deg"].as_f64().unwrap_or(0.0))),
    };
    let offset = p["offset_mm"].as_f64().unwrap_or(0.0);
    format!("{at} {}{} · {around}", if offset < 0.0 { "" } else { "+" }, c.mm(Some(offset)))
}

#[inline(never)]
pub(super) fn panel_diagram_features(c: &Ctx) -> Form {
    let mut f = Form { window: true, ..Default::default() };
    if c.app.doc().document["special_frame"].is_object() {
        f.notes.push(c.t("componenti.special"));
        return f;
    }
    f.diagram = Some("frame_feature");
    let all = items(c.app);
    let list = presets(c.app);
    let mut choices: Vec<(String, String)> =
        list.iter().map(|p| (p["id"].as_str().unwrap_or("").into(), preset_name(c, p["id"].as_str().unwrap_or("")))).collect();
    choices.sort_by(|a, b| a.1.cmp(&b.1));
    // The default is the library's first preset, the one "add" takes when nothing is picked.
    let preset = c.sel("preset", list.first().and_then(|p| p["id"].as_str()).unwrap_or(""));
    f.push(c.choice("preset", "features.preset", choices, &preset).behaviour(Behaviour::Selector).letter('A'));
    if let Some(host) = preset_host(c.app, &preset) {
        f.info("preset_host", &c.t("features.tube"), tube_label(c, host));
    }
    f.push(Field::new("add", c.t("features.add"), Kind::Button, ""));
    let rows: Vec<Vec<String>> = all
        .iter()
        .map(|i| {
            let p = &i.report["placement"];
            vec![
                tube_label(c, i.tube()),
                item_name(c.lang, &c.app.doc().document, i.mount, i.id()),
                c.t(&format!("features.type.{}", i.kind())),
                mm(c, &p["station_mm"]),
                p["angle_deg"].as_f64().map_or("—".into(), |a| format!("{}°", c.lang.number(a, 1))),
            ]
        })
        .collect();
    if !rows.is_empty() {
        let columns = ["features.tube", "features.item", "features.type", "features.station", "features.angle"];
        f.push(Field::new("list", c.t("cmd.features"), Kind::Table { columns: columns.iter().map(|k| c.t(k)).collect(), rows }, ""));
    }
    let Some(item) = selected(c.app, c.sel) else {
        f.notes.push(c.t("features.empty"));
        return f;
    };
    let name = |i: &Item| item_name(c.lang, &c.app.doc().document, i.mount, i.id());
    // Records that read the same on one tube also say the end, or show their ids.
    let shown: Vec<String> = all.iter().map(|i| format!("{} · {}", tube_label(c, i.tube()), name(i))).collect();
    let guides = guide_rows(c.lang, &c.app.tubes(), &c.app.doc().document);
    let picks = all
        .iter()
        .zip(&shown)
        .map(|(i, text)| {
            let guide = guides.iter().find(|(id, _)| !i.mount && id == i.id());
            (i.key.clone(), guide.map_or_else(|| bikecraft_core::unique(text.clone(), i.id(), &shown), |g| g.1.clone()))
        })
        .collect();
    f.push(c.choice("item", "features.item", picks, &item.key).behaviour(Behaviour::Selector));
    f.push(Field::new("duplicate", c.t("features.duplicate"), Kind::Button, ""));
    f.push(Field::new("delete", c.t("features.delete"), Kind::Button, ""));
    editor(c, &mut f, &item);
    let mut detail = false;
    for field in &mut f.fields {
        if let Kind::PanelDiagram(view) = field.kind {
            detail = matches!(view, "frame_boss" | "frame_guide" | "frame_port");
        }
        field.letter =
            field.letter.or_else(|| feature_letter(&field.key).map(|letter| if detail { (letter as u8 + 9) as char } else { letter }));
    }
    f.notes.push(c.t("features.help"));
    f
}

fn feature_letter(key: &str) -> Option<char> {
    Some(match key {
        "tube" | "count" | "kind" | "from_head" => 'B',
        "axial" | "spacing_mm" | "length_mm" | "pair_angle" => 'C',
        "joint" | "percent" | "boss_diameter_mm" | "width_mm" => 'D',
        "offset_mm" | "boss_height_mm" | "opening_mm" => 'E',
        "around" | "bore_diameter_mm" | "channels" | "pair.flat_deg" => 'F',
        "perimeter_mm" | "face_offset_mm" | "angle_deg" | "stand_off_mm" | "r.spacing" => 'G',
        "r.station" | "slot_angle_deg" => 'H',
        "r.surface" | "end_radius_mm" => 'I',
        "r.angle" | "tool_axis" => 'J',
        "tilt_along_deg" | "pair.lever_length_mm" => 'K',
        "tilt_side_deg" | "pair.lever_width_mm" => 'L',
        "r.tool" | "pair.start_deg" => 'M',
        "r.opening" | "pair.end_deg" => 'N',
        "pair.lock_deg" => 'O',
        "r.limit" => 'P',
        "lever_deg" => 'Q',
        "steering_deg" => 'R',
        _ => return None,
    })
}

/// What the clearance check hits: a datum, or a part of a mount.
pub(super) fn obstacle_label(lang: crate::i18n::Lang, id: &str) -> String {
    let name = |mount: &str| bikecraft_core::record_name(lang.index(), bikecraft_core::Named::Mount(mount));
    match id {
        "fork_crown" => lang.t("annotation.datum.fork_crown").into(),
        "front_tyre" => lang.t("useVariant.frontTire").into(),
        _ => {
            if let Some(mount) = id.strip_suffix("_bottle") {
                return lang.f("bossAccess.bottle", &[("id", &name(mount))]);
            }
            ["_cage_", "_rail", "_boss_", "_right", "_left"]
                .iter()
                .filter_map(|part| id.rfind(part))
                .find_map(|at| super::record_names::mount_part(lang, &id[..at], &id[at..]))
                .unwrap_or_else(|| name(id))
        }
    }
}

/// Each guide as "tube · name", no two alike: `(id, text)`.
fn guide_rows(lang: crate::i18n::Lang, tubes: &bikecraft_core::FamilyTubes, document: &Value) -> Vec<(String, String)> {
    bikecraft_core::guide_names(lang.index(), tubes, &document["cables"]["guides"], true)
}

/// A feature's name: a mount's, or a guide record's.
fn item_name(lang: crate::i18n::Lang, document: &Value, mount: bool, id: &str) -> String {
    if mount {
        record(lang, document, Of::Mount, id)
    } else {
        super::record_names::part(lang, document, id)
    }
}

fn shifters(c: &Ctx, f: &mut Form, item: &Item) {
    let m = item.report;
    let v = item.value;
    let p = &v["placement"];
    let pair = &v["trunnions"];
    let controls = |k: &str, u| number(c, &format!("pair.{k}"), &format!("pair.{k}"), u, pair[k].as_f64());
    f.dimension_view("frame_pair");
    f.heading(&c.t("features.preset.down-tube-shifters"));
    f.push(number(c, "from_head", "pair.from", Unit::Mm, p["offset_mm"].as_f64().map(|d| -d)));
    f.push(number(c, "pair_angle", "pair.angle", Unit::Deg, p["angle_deg"].as_f64()));
    let b = &m["bosses"];
    if let Some(svg) = section::placement_view(c, &b[0]["placement"], Some(&b[1]["placement"])) {
        f.push(Field::new("r.section", c.t("pair.view"), Kind::Diagram { svg, height: 175., marks: vec![] }, ""));
    }
    for (i, side, letter) in [(0, "right", 'S'), (1, "left", 'T')] {
        f.push(
            Field::new(
                format!("r.{side}"),
                c.t(&format!("pair.{side}")),
                Kind::Info,
                format!(
                    "{}° · {} {}",
                    c.lang.signed_number(b[i]["placement"]["angle_deg"].as_f64().unwrap_or_default(), 1),
                    c.t("pair.edge"),
                    mm(c, &b[i]["edge_mm"])
                ),
            )
            .letter(letter),
        );
    }
    for (key, label) in [("coaxial", "pair.axes"), ("supported", "pair.support")] {
        if m[key] == false {
            f.info(key, "", c.t(label));
        }
    }
    f.push(c.choice("pair.style", "pair.style", options(c, "pair.", &["flats", "square"]), pair["style"].as_str().unwrap_or("flats")));
    f.push(controls("flat_deg", Unit::Deg));
    let shape = if pair["style"] == "square" { "M-24 -24h48v48h-48Z" } else { "M-18 -24H18A30 30 0 0 1 18 24H-18A30 30 0 0 1 -18 -24Z" };
    let angle = -pair["flat_deg"].as_f64().unwrap_or_default();
    // Under the tube's line: the head tube's word is long in some languages.
    let [_, bb, head, ..] = bikecraft_core::short_terms(c.lang.index());
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 260 90" font-family="DejaVu Sans" font-size="12"><g stroke="black" fill="none"><path d="M35 44H220L209 39M220 44L209 49" stroke-dasharray="6 2"/><path transform="translate(130 44) rotate({angle})" d="{shape}" stroke-width="2"/><circle cx="130" cy="44" r="11"/></g><text x="4" y="86">{bb}</text><text x="256" y="86" text-anchor="end">{head}</text><text x="121" y="48">M5</text></svg>"#
    );
    f.push(Field::new("r.face", c.t("pair.outside"), Kind::Diagram { svg, height: 93., marks: vec![] }, ""));
    for (key, label) in [("boss_diameter_mm", "attachment.bossDiameter"), ("boss_height_mm", "attachment.bossHeight")] {
        f.push(number(c, key, label, Unit::Mm, v[key].as_f64()));
    }
    f.push(Field::new("pair.hardware", c.t("pair.hardware"), Kind::Text, pair["hardware"].as_str().unwrap_or_default()));
    f.heading(&c.t("pair.route"));
    f.push(
        c.choice(
            "pair.routing",
            "pair.route",
            options(c, "pair.", &["exposed", "stops", "adapters", "continuous"]),
            pair["routing"].as_str().unwrap_or("exposed"),
        )
        .behaviour(Behaviour::Instant),
    );
    if pair["routing"] == "stops" {
        for (side, sign) in [("right", -1.), ("left", 1.)] {
            let key = format!("{side}_stop");
            let mut list = vec![("".into(), c.t("pair.auto"))];
            for g in c.scene()["cables"]["guides"].as_array().into_iter().flatten() {
                if g["kind"] == "stop"
                    && g["tube"] == "down_tube"
                    && g["surface_mm"][1].as_f64().unwrap_or_default() * sign > 0.
                    && g["station_mm"].as_f64() < m["placement"]["station_mm"].as_f64()
                {
                    let id = g["id"].as_str().unwrap_or_default();
                    list.push((id.into(), super::record_names::guide(c.lang, &c.app.tubes(), &c.app.doc().document, id)));
                }
            }
            f.push(c.choice(&format!("pair.{key}"), &format!("pair.{side}"), list, pair[&key].as_str().unwrap_or_default()));
        }
        let entries = m["routes"].as_array().into_iter().flatten().filter(|r| r["entry_deg"].is_number());
        // The drawings' short bottom bracket word; their table may still be on its way on the web.
        let bb = c.lang.t("features.bbShort");
        for (letter, run) in ('U'..).zip(entries) {
            let id = run["fittings"][0].as_str().unwrap_or_default();
            f.push(
                Field::new(
                    format!("r.{id}"),
                    c.t("pair.entry"),
                    Kind::Info,
                    format!(
                        "{} · {}° → {bb}",
                        super::record_names::guide(c.lang, &c.app.tubes(), &c.app.doc().document, id),
                        c.lang.number(run["entry_deg"].as_f64().unwrap(), 1)
                    ),
                )
                .letter(letter),
            );
        }
    }
    if m["spacing_mm"].is_number() {
        let label = if m["spacing_mm"].as_f64().unwrap_or_default() <= 0. { "pair.overlap" } else { "pair.gap" };
        f.info("r.spacing", &c.t(label), mm(c, &m["spacing_mm"]));
    }
    f.push(c.check("pair.bar_shifters", "pair.bar", pair["bar_shifters"] == true));
    if pair["bar_shifters"] == true && pair["routing"] != "adapters" {
        f.info("r.bar", "", c.t("pair.tip"));
    }
    if pair["routing"] != "adapters" {
        f.dimension_view("frame_lever");
        f.heading(&c.t("pair.check"));
        for k in ["lever_length_mm", "lever_width_mm"] {
            f.push(controls(k, Unit::Mm));
        }
        for k in ["start_deg", "end_deg", "lock_deg"] {
            f.push(controls(k, Unit::Deg));
        }
        let check = &m["clearance"];
        f.info("r.clearance", "", c.t(&format!("pair.{}", check["status"].as_str().unwrap_or("missing_lever"))));
        if let Some(obstacle) = check["obstacle"].as_str() {
            let obstacle = obstacle_label(c.lang, obstacle);
            let side = c.t(&format!("pair.{}", check["side"].as_str().unwrap_or_default()));
            let label = if check["contact"] == true { c.t("pair.contact") } else { c.t("pair.gap") };
            f.info("r.limit", &label, format!("{side} · {obstacle} · {}", mm(c, &check["gap_mm"])));
            for (key, label) in [("lever_deg", "pair.lever"), ("steering_deg", "pair.steer")] {
                f.info(key, &c.t(label), format!("{}°", c.lang.signed_number(check[key].as_f64().unwrap_or_default(), 1)));
            }
        }
    }
    f.info("r.verify", "", c.t("pair.verify"));
}

fn editor(c: &Ctx, f: &mut Form, item: &Item) {
    let v = item.value;
    if v["trunnions"].is_object() {
        return shifters(c, f, item);
    }
    let p = item.placement();
    let n = |key: &str| p[key].as_f64();
    f.dimension_view("frame_placement");
    f.heading(&c.t("features.placement"));
    if !item.value["placement"].is_object() {
        f.notes.push(c.t("features.legacy"));
    }
    f.push(c.choice("tube", "features.tube", tube_options(c, item.mount, item.tube()), item.tube()));
    let reference = p["reference"].as_str().unwrap_or("start");
    f.push(c.choice("axial", "features.reference", options(c, "features.ref.", REFERENCES), reference).behaviour(Behaviour::Instant));
    match reference {
        "joint" => {
            let names = JOINTS.iter().map(|k| ((*k).into(), joint_label(c.lang, k))).collect();
            f.push(c.choice("joint", "features.joint", names, p["joint"].as_str().unwrap_or(first_joint(item.tube()))));
        }
        "percent" => f.push(number(c, "percent", "features.percent", Unit::Plain, Some(n("percent").unwrap_or(50.0)))),
        _ => {}
    }
    f.push(number(c, "offset_mm", "features.offset", Unit::Mm, Some(n("offset_mm").unwrap_or(0.0))));
    let around = p["around"].as_str().unwrap_or("angle");
    f.push(c.choice("around", "features.around", options(c, "features.around.", AROUND), around).behaviour(Behaviour::Instant));
    match around {
        "perimeter" => f.push(number(c, "perimeter_mm", "features.perimeter", Unit::Mm, Some(n("perimeter_mm").unwrap_or(0.0)))),
        "face" => {
            f.push(c.choice("face", "features.face", options(c, "features.face.", FACES), p["face"].as_str().unwrap_or("top")));
            f.push(number(c, "face_offset_mm", "features.faceOffset", Unit::Mm, Some(n("face_offset_mm").unwrap_or(0.0))));
        }
        _ => f.push(number(c, "angle_deg", "features.angle", Unit::Deg, Some(n("angle_deg").unwrap_or(0.0)))),
    }
    let r = &item.report["placement"];
    if let Some(svg) = section::placement(c, r) {
        f.heading(&c.t("features.resolved"));
        f.push(Field::new("r.section", c.t("section.view"), Kind::Diagram { svg, height: 200., marks: vec![] }, ""));
        let status = c.t(if item.cuts_wall() { "section.real" } else { "section.marker" });
        f.push(Field::new("r.status", "", Kind::Chips(vec![(status.clone(), status.clone())]), status));
        if let Some(face) = r["face"].as_str() {
            f.info("r.face", &c.t("features.face"), c.t(&format!("features.face.{face}")));
        }
        if let Some(angle) = item.report["tool"]["tool_angle_deg"].as_f64().filter(|v| *v > 1e-5) {
            f.push(Field::new("r.axis", "", Kind::Diagram { svg: section::tool_view(c, angle), height: 92., marks: vec![] }, ""));
        }
    }
    if r.is_object() {
        f.heading(&c.t("features.resolved"));
        f.info("r.station", &c.t("features.station"), mm(c, &r["station_mm"]));
        let xyz: Vec<String> =
            (0..3).map(|i| super::format(c.lang, c.units, Unit::Mm, r["surface_mm"][i].as_f64().unwrap_or(f64::NAN))).collect();
        f.info("r.surface", &c.t("features.surface"), format!("{} {}", xyz.join(" · "), c.units.suffix()));
        f.info("r.angle", &c.t("features.angle"), r["angle_deg"].as_f64().map_or("—".into(), |a| format!("{}°", c.lang.number(a, 1))));
        let reference = &r["reference"];
        if let Some(status) = reference["miter_status"].as_str() {
            let edge = mm(c, &reference["edge_station_mm"]);
            let status = match status {
                "lateral_contact" => "lateral_contact",
                "target_end_contact" => "target_end_contact",
                "incomplete" => "incomplete",
                _ => "unknown",
            };
            let status = c.t(&format!("diagram.frame_placement.status.{status}"));
            let basis = match reference["cut_basis"].as_str() {
                Some("socket_mouth") => "socket_mouth",
                Some("zero_gap_outer_cut") => "zero_gap_outer_cut",
                Some("method_outer_cut") => "method_outer_cut",
                _ => "unknown_basis",
            };
            let basis = c.t(&format!("diagram.frame_placement.status.{basis}"));
            f.info("r.miter", &c.t("features.miter"), format!("{edge} · {status} · {basis}"));
        }
    }
    let num = |key: &str| v[key].as_f64();
    if item.mount {
        f.dimension_view("frame_boss");
        f.heading(&c.t(&format!("features.type.{}", item.kind())));
        let equipment = EQUIPMENT.iter().map(|(k, l)| ((*k).into(), c.t(l))).collect();
        f.push(c.choice("equipment", "attachment.equipment", equipment, v["equipment"].as_str().unwrap_or("bottle")));
        let counts = ["1", "2", "3"].iter().map(|k| ((*k).into(), (*k).into())).collect();
        f.push(c.choice("count", "attachment.bossCount", counts, &v["count"].as_u64().unwrap_or(2).to_string()));
        let thread = v["thread"].as_str().unwrap_or("M5");
        f.push(c.choice("thread", "features.thread", options(c, "features.thread.", THREADS), thread).behaviour(Behaviour::Instant));
        if thread == "plain" {
            f.push(number(c, "bore_diameter_mm", "features.bore", Unit::Mm, Some(num("bore_diameter_mm").unwrap_or(5.0))));
        }
        f.push(number(c, "spacing_mm", "attachment.spacing", Unit::Mm, Some(num("spacing_mm").unwrap_or(64.0))));
        f.push(number(c, "boss_diameter_mm", "attachment.bossDiameter", Unit::Mm, Some(num("boss_diameter_mm").unwrap_or(10.0))));
        f.push(number(c, "boss_height_mm", "attachment.bossHeight", Unit::Mm, Some(num("boss_height_mm").unwrap_or(6.0))));
    } else {
        let kind = v["kind"].as_str().unwrap_or("guide");
        f.dimension_view(if kind == "port" { "frame_port" } else { "frame_guide" });
        f.heading(&c.t(&format!("features.type.{}", item.kind())));
        f.push(c.choice("kind", "cables.guide.type", options(c, "cables.kind.", KINDS), kind).behaviour(Behaviour::Instant));
        if kind == "port" {
            f.push(c.choice(
                "fitting",
                "features.fitting",
                options(c, "features.type.", FITTINGS),
                v["fitting"].as_str().unwrap_or("cable"),
            ));
            // The drilling tool (#227): axis, tilts and the slot's turn and end radius.
            let tool = &v["tool"];
            let axis = tool["axis"].as_str().unwrap_or("normal");
            f.push(c.choice("tool_axis", "features.toolAxis", options(c, "features.toolAxis.", &["normal", "radial"]), axis));
            for (key, label) in
                [("tilt_along_deg", "features.tiltAlong"), ("tilt_side_deg", "features.tiltSide"), ("slot_angle_deg", "features.slotAngle")]
            {
                f.push(number(c, key, label, Unit::Deg, Some(tool[key].as_f64().unwrap_or(0.0))));
            }
        }
        f.push(number(c, "length_mm", "cables.guide.length", Unit::Mm, num("length_mm")));
        f.push(number(c, "width_mm", if kind == "clip" { "cables.clip.bore" } else { "cables.guide.width" }, Unit::Mm, num("width_mm")));
        if kind == "clip" {
            f.push(number(c, "opening_mm", "cables.clip.opening", Unit::Mm, Some(num("opening_mm").unwrap_or(2.0))));
        }
        if kind == "port" {
            let radius = v["tool"]["end_radius_mm"].as_f64().unwrap_or(num("width_mm").unwrap_or(5.0) / 2.0);
            f.push(number(c, "end_radius_mm", "features.endRadius", Unit::Mm, Some(radius)));
        }
        if kind != "port" {
            f.push(number(c, "channels", "cables.guide.channels", Unit::Plain, num("channels")));
            f.push(number(c, "stand_off_mm", "cables.guide.standoff", Unit::Mm, num("stand_off_mm")));
        }
    }
    if r.is_object() {
        let tool = &item.report["tool"];
        if let Some(angle) = tool["tool_angle_deg"].as_f64() {
            f.info("r.tool", &c.t("features.toolAngle"), format!("{}°", c.lang.number(angle, 1)));
            let opening = &tool["opening"];
            f.info("r.opening", &c.t("features.opening"), format!("{} × {}", mm(c, &opening["along_mm"]), mm(c, &opening["around_mm"])));
            let limits: Vec<String> = tool["cut_limits"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|l| c.t(&format!("features.limit.{l}")))
                .collect();
            let cut = if limits.is_empty() {
                c.t("features.cut.planned")
            } else {
                format!("{} · {}", c.t("features.cut.marker"), limits.join(" · "))
            };
            f.info("r.cut", &c.t("features.cut"), cut);
        }
    }
    if let Some(preset) = v["preset"].as_str() {
        f.info("r.preset", &c.t("features.preset"), preset_name(c, preset));
    }
}

/// A built-in preset's name in the interface language, by its stable id
/// (the library keeps one Italian name); unknown ids show the library name.
fn preset_name(c: &Ctx, id: &str) -> String {
    if let Some(text) = c.lang.find(&format!("features.preset.{id}")) {
        return text.into();
    }
    presets(c.app).iter().find(|p| p["id"] == id).and_then(|p| p["name"].as_str()).unwrap_or(id).into()
}

/// Write one record back: `value` replaces the feature `id` (or is added),
/// `None` removes it. One engine edit, one undo step.
fn save(app: &BikeCraftApp, mount: bool, id: &str, value: Option<Value>) -> Outcome {
    save_in(app, &app.doc().document, mount, id, value)
}

fn save_in(app: &BikeCraftApp, doc: &Value, mount: bool, id: &str, value: Option<Value>) -> Outcome {
    let rows = if mount { &doc["accessories"] } else { &doc["cables"]["guides"] };
    let mut list: Vec<Value> = rows.as_array().cloned().unwrap_or_default();
    let at = list.iter().position(|r| r["id"] == id);
    match (value, at) {
        (Some(v), Some(i)) => list[i] = v,
        (Some(v), None) => list.push(v),
        (None, Some(i)) => {
            list.remove(i);
        }
        (None, None) => return Ok(None),
    }
    let payload = if mount { json!({"document":doc,"mounts":list}) } else { json!({"document":doc,"changes":{"guides":list}}) };
    app.engine
        .operation(if mount { "assembly.accessories" } else { "assembly.cables" }, payload)
        .map(Some)
        .map_err(|e| super::tubi::cable_error(app, doc, &e))
}

fn fresh(app: &BikeCraftApp, mount: bool) -> Result<String, String> {
    let (prefix, limit, error) = if mount { ("attacco", 24, "componenti.mountLimit") } else { ("guida", 32, "cables.error.guideLimit") };
    let all = items(app);
    let taken = all.iter().filter(|i| i.mount == mount).count();
    if taken >= limit {
        return Err(app.lang().t(error).into());
    }
    Ok((1..).map(|i| format!("{prefix}-{i}")).find(|id| !all.iter().any(|i| i.mount == mount && i.id() == id.as_str())).unwrap_or_default())
}

/// Replace the legacy position with the placement.
fn place(record: &mut Value, placement: Value) {
    if let Some(o) = record.as_object_mut() {
        for key in ["reference", "distance_mm", "clock_deg"] {
            o.remove(key);
        }
        o.insert("placement".into(), placement);
    }
}

/// The defaults a reference, an around mode, a thread or a guide kind brings
/// with it, so the record stays valid while the editor shows the new fields.
fn settle(record: &mut Value, placement: &mut Value, mount: bool, joint: &str) {
    let p = placement.as_object_mut().expect("placement object");
    let reference = p.get("reference").and_then(Value::as_str).unwrap_or("start").to_owned();
    if reference == "joint" {
        p.entry("joint").or_insert(json!(joint));
    } else {
        p.remove("joint");
    }
    if reference == "percent" {
        p.entry("percent").or_insert(json!(50));
    } else {
        p.remove("percent");
    }
    let around = p.get("around").and_then(Value::as_str).unwrap_or("angle").to_owned();
    for (key, mode, default) in [("angle_deg", "angle", json!(0)), ("perimeter_mm", "perimeter", json!(0))] {
        if around == mode {
            p.entry(key).or_insert(default);
        } else {
            p.remove(key);
        }
    }
    if around == "face" {
        p.entry("face").or_insert(json!("top"));
        p.entry("face_offset_mm").or_insert(json!(0));
    } else {
        p.remove("face");
        p.remove("face_offset_mm");
    }
    let r = record.as_object_mut().expect("feature object");
    if mount {
        if r.get("thread").and_then(Value::as_str) == Some("plain") {
            r.entry("bore_diameter_mm").or_insert(json!(5));
        } else {
            r.remove("bore_diameter_mm");
        }
        return;
    }
    let kind = r.get("kind").and_then(Value::as_str).unwrap_or("guide").to_owned();
    let width = r.get("width_mm").and_then(Value::as_f64).unwrap_or(5.0);
    if kind == "clip" {
        let opening = r.get("opening_mm").and_then(Value::as_f64).filter(|o| *o < width).unwrap_or(width / 2.0);
        r.insert("opening_mm".into(), json!(opening));
    } else {
        r.remove("opening_mm");
    }
    if kind == "port" {
        r.insert("channels".into(), json!(1));
        r.insert("stand_off_mm".into(), json!(0));
        let length = r.get("length_mm").and_then(Value::as_f64).unwrap_or(width);
        r.insert("length_mm".into(), json!(length.max(width)));
        // A full round end follows the width; a smaller radius stays within it.
        if let Some(tool) = r.get_mut("tool").and_then(Value::as_object_mut) {
            if tool.get("end_radius_mm").and_then(Value::as_f64).is_some_and(|e| e >= width / 2.0) {
                tool.remove("end_radius_mm");
            }
        }
    } else {
        r.remove("fitting");
        r.remove("tool");
    }
    // Only a vent or drain may be shorter than 3 mm (#229).
    let small = matches!(r.get("fitting").and_then(Value::as_str), Some("vent" | "drain"));
    if !small && r.get("length_mm").and_then(Value::as_f64).is_some_and(|l| l < 3.0) {
        r.insert("length_mm".into(), json!(3.0));
    }
}

fn apply(d: &Draft) -> Outcome {
    let Some(item) = selected(d.app, d.sel) else { return Ok(None) };
    let lang = d.app.lang();
    let mut record = item.value.clone();
    let mut placement = item.placement();
    for (field, value) in &d.edits {
        let key = field.key.as_str();
        if value.is_null() {
            return Err(lang.f("field_invalid", &[("field", &field.label), ("text", "")]));
        }
        if let (Some(v), Some((lo, hi)), Some(unit)) = (value.as_f64(), bounds(key), field.unit()) {
            if v < lo - 1e-9 || v > hi + 1e-9 {
                let units = d.app.settings.units;
                let read = |v, upper| super::limit_text(lang, units, unit, v, upper);
                let (a, b) = (read(lo, false), read(hi, true));
                return Err(lang.f("geometry.range.closed", &[("field", &field.label), ("min", &a), ("max", &b)]));
            }
        }
        match key {
            "from_head" => placement["offset_mm"] = json!(-value.as_f64().unwrap_or_default()),
            "pair_angle" => placement["angle_deg"] = value.clone(),
            _ if key.starts_with("pair.") => record["trunnions"][&key[5..]] = value.clone(),
            // `reference` is the shell's frame reference toggle, so the field is `axial`.
            "axial" => placement["reference"] = value.clone(),
            "joint" | "percent" | "offset_mm" | "around" | "angle_deg" | "perimeter_mm" | "face" | "face_offset_mm" => {
                placement[key] = value.clone();
            }
            "count" => record[key] = json!(value.as_str().and_then(|s| s.parse::<u8>().ok()).unwrap_or(1)),
            "tool_axis" => record["tool"]["axis"] = value.clone(),
            "tilt_along_deg" | "tilt_side_deg" | "slot_angle_deg" | "end_radius_mm" => record["tool"][key] = value.clone(),
            "channels" => record[key] = json!(value.as_f64().unwrap_or(1.0).round() as u64),
            _ => record[key] = value.clone(),
        }
    }
    if record["tube"] == "bb_shell" && item.tube() != "bb_shell" {
        // Onto the shell (#228): under it, on the centre plane.
        placement = json!({"reference":"joint","joint":"bb","offset_mm":0,"around":"angle","angle_deg":180});
    }
    settle(&mut record, &mut placement, item.mount, first_joint(item.tube()));
    place(&mut record, placement);
    save(d.app, item.mount, item.id(), Some(record))
}

/// The core's named frame points a joint reference can use (`geometry.points`).
pub const JOINTS: &[&str] = &[
    "bb",
    "down_head_joint",
    "top_head_joint",
    "seat_bend",
    "seat_stay_joint",
    "seat_top",
    "head_top",
    "head_bottom",
    "fork_crown",
    "rear_axle",
    "front_axle",
];

/// The joint's name; the saved value stays the id.
pub fn joint_label(lang: crate::i18n::Lang, id: &str) -> String {
    let key = match id {
        "seat_stay_joint" => "shop.pointLabels.seat_stay_joint".to_owned(),
        _ => format!("annotation.datum.{id}"),
    };
    lang.t(&key).to_owned()
}

/// A joint on the host tube to start from.
fn first_joint(tube: &str) -> &'static str {
    match tube {
        "down_tube" => "down_head_joint",
        "top_tube" => "top_head_joint",
        "head_tube" => "head_top",
        "seat_tube" | "seat_left" | "seat_drive" => "seat_stay_joint",
        "fork_left" | "fork_right" => "fork_crown",
        _ => "bb",
    }
}

/// A mode field changed (reference, around, thread, guide kind): save it at
/// once with the defaults it needs, so the editor shows the matching fields.
fn instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let Some(item) = selected(app, &sel) else { return Ok(None) };
    let mut record = item.value.clone();
    let mut placement = item.placement();
    let before = placement["reference"].as_str().unwrap_or("start").to_owned();
    if key == "pair.routing" {
        record["trunnions"]["routing"] = json!(value);
    } else if key == "axial" {
        placement["reference"] = json!(value);
    } else if key == "around" {
        placement[key] = json!(value);
    } else {
        record[key] = json!(value);
    }
    settle(&mut record, &mut placement, item.mount, first_joint(item.tube()));
    if key == "axial" {
        keep_station(app, &item, &before, &mut placement);
    }
    place(&mut record, placement);
    save(app, item.mount, item.id(), Some(record))
}

/// A new axial reference keeps the features where they are: the offset (or
/// percent) comes from the solved station. Miter edges keep their defaults,
/// since the edge is only known once that reference is solved.
fn keep_station(app: &BikeCraftApp, item: &Item, before: &str, placement: &mut Value) {
    let here = &item.report["placement"];
    // Both resolvers report the host length for every tube (the solved
    // geometry's `tubes` only holds the top and down tubes).
    let (Some(s), Some(length)) = (here["station_mm"].as_f64(), item.report["tube_length_mm"].as_f64()) else { return };
    let xyz = |v: &Value| -> Option<[f64; 3]> { Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]) };
    // The run covers [low, high]: end references count back from the end.
    let v = item.value;
    let span = if item.mount { (v["count"].as_f64().unwrap_or(1.0) - 1.0) * v["spacing_mm"].as_f64().unwrap_or(0.0) } else { 0.0 };
    let low = if matches!(before, "end" | "miter_end") { s - span } else { s };
    let round = |x: f64| (x * 100.0).round() / 100.0;
    match placement["reference"].as_str() {
        Some("start") => placement["offset_mm"] = json!(round(low)),
        Some("end") => placement["offset_mm"] = json!(round(length - low - span)),
        Some("percent") if length > 0.0 => {
            // The offset still adds to the percent station.
            placement["percent"] = json!(round(100.0 * low / length));
            placement["offset_mm"] = json!(0.0);
        }
        Some("joint") => {
            // The joint's station: its projection on the tangent at the feature.
            let Ok(solved) = app.engine.query("assembly.solve", json!({"document": app.doc().document})) else { return };
            let joint = placement["joint"].as_str().and_then(|n| xyz(&solved["geometry"]["points"][n]));
            let (Some(j), Some(p), Some(t)) = (joint, xyz(&here["surface_mm"]), xyz(&here["tangent"])) else { return };
            let along = s + (j[0] - p[0]) * t[0] + (j[1] - p[1]) * t[1] + (j[2] - p[2]) * t[2];
            placement["offset_mm"] = json!(round(low - along.clamp(0.0, length)));
        }
        _ => {}
    }
}

/// Select `key` in the open Features panel.
fn select(app: &mut BikeCraftApp, key: String) {
    if app.panel().is_some_and(|p| p.cmd == "features") {
        app.form_select("item", key);
    }
}

fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        super::componenti::deferred::retry_module();
        return Ok(None);
    }
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let (mount, id, record) = match key {
        "add" => {
            let all = presets(app);
            let wanted = sel.get("preset").cloned();
            let Some(preset) = all.iter().find(|p| wanted.as_deref().is_none_or(|w| p["id"] == w)) else { return Ok(None) };
            let mount = preset["family"] != "feature_port";
            let mut record = preset["parameters"].clone();
            record["preset"] = preset["id"].clone();
            (mount, fresh(app, mount)?, record)
        }
        "duplicate" => {
            let Some(item) = selected(app, &sel) else { return Ok(None) };
            let panel = app.panel().unwrap();
            let form = super::build(app, "features", &sel);
            let edited = super::apply(app, "features", &form, &panel.draft, &sel)?.map(|(doc, _)| doc);
            let doc = edited.as_ref().unwrap_or(&app.doc().document);
            let mount = item.mount;
            let id = fresh(app, mount)?;
            let rows = if mount { &doc["accessories"] } else { &doc["cables"]["guides"] };
            let mut record = find(rows, item.id()).clone();
            record["id"] = json!(id);
            let out = save_in(app, doc, mount, &id, Some(record))?;
            select(app, format!("{}:{id}", if mount { "m" } else { "g" }));
            return Ok(out);
        }
        "delete" => {
            let Some(item) = selected(app, &sel) else { return Ok(None) };
            let id = item.id().to_owned();
            let used = |r: &Value| {
                r["waypoints"].as_array().into_iter().flatten().any(|p| p["guide"] == id.as_str())
                    || r["internal_spans"].as_array().into_iter().flatten().any(|s| s["entry"] == id.as_str() || s["exit"] == id.as_str())
            };
            if !item.mount && app.doc().document["cables"]["routes"].as_array().into_iter().flatten().any(used) {
                return Err(app.lang().t("cables.error.inUse").into());
            }
            return save(app, item.mount, &id, None);
        }
        _ => return Ok(None),
    };
    let mut record = record;
    record["id"] = json!(id);
    let out = save(app, mount, &id, Some(record))?;
    select(app, format!("{}:{id}", if mount { "m" } else { "g" }));
    Ok(out)
}

// ----- Vents and drains (#229) -----

fn no_apply(_: &Draft) -> Outcome {
    Ok(None)
}

/// Vents and drains (#229): each tube's sealing and what vents it, one
/// proposed vent per sealed tube without one, the low points that take a
/// drain, and the heat advisories. Adding vents or drains is one edit.
#[inline(never)]
pub(super) fn panel_diagram_vents(c: &Ctx) -> Form {
    let mut f = Form { window: true, ..Default::default() };
    if c.app.doc().document["special_frame"].is_object() {
        f.notes.push(c.t("componenti.special"));
        return f;
    }
    f.diagram = Some("frame_vents");
    let report = &c.scene()["venting"];
    let Some(tubes) = report["tubes"].as_array() else {
        f.notes.push(c.t("features.vents.unavailable"));
        return f;
    };
    let ids = |v: &Value| {
        let named = v.as_array().into_iter().flatten().filter_map(Value::as_str);
        named.map(|id| super::record_names::vent(c.lang, &c.app.tubes(), &c.app.doc().document, id)).collect::<Vec<_>>().join(", ")
    };
    let rows = tubes
        .iter()
        .map(|r| {
            let tube = r["tube"].as_str().unwrap_or("");
            let sealing = match (r["sealed"].as_bool(), r["source"].as_str()) {
                (None, _) => c.t("features.vents.uncertain"),
                (Some(s), Some(source)) => format!(
                    "{} ({})",
                    c.t(if s { "features.vents.sealed" } else { "features.vents.open" }),
                    c.t(&format!("features.vents.source.{source}"))
                ),
                _ => String::new(),
            };
            let by = ids(&r["vented_by"]);
            vec![tube_label(c, tube), sealing, if by.is_empty() { "—".into() } else { by }]
        })
        .collect();
    let columns = ["features.tube", "features.vents.sealing", "features.vents.ventedBy"].iter().map(|k| c.t(k)).collect();
    for (key, action, label) in
        [("proposed_vents", "add_vents", "features.vents.add"), ("proposed_drains", "add_drains", "features.vents.addDrains")]
    {
        let count = report[key].as_array().map_or(0, Vec::len);
        if count > 0 {
            f.push(Field::new(action, format!("{} ({count})", c.t(label)), Kind::Button, ""));
        }
    }
    f.push(Field::new("tubes", c.t("cmd.vents"), Kind::Table { columns, rows }, ""));
    // Marks: the user decides for the stays; any tube can be overridden.
    f.heading(&c.t("features.vents.marks"));
    let layout = &c.app.doc().document["cables"]["sealed_tubes"];
    let mut letters = 'A'..='Z';
    for r in tubes {
        let tube = r["tube"].as_str().unwrap_or("");
        let mark = layout[tube].as_bool().map_or("auto", |s| if s { "sealed" } else { "open" });
        let options = ["auto", "sealed", "open"].iter().map(|o| ((*o).to_string(), c.t(&format!("features.vents.mark.{o}")))).collect();
        f.push(
            Field::new(format!("seal:{tube}"), tube_label(c, tube), Kind::Choice(options), mark)
                .behaviour(Behaviour::Instant)
                .letter(letters.next().unwrap()),
        );
    }
    f.heading(&c.t("features.vents.proposed"));
    for r in tubes.iter().filter(|r| r["proposal"].is_object()) {
        let tube = r["tube"].as_str().unwrap_or("");
        let p = &r["proposal"];
        let hidden = c.t(&format!("features.vents.hidden.{}", p["hidden"].as_str().unwrap_or("")));
        let host = tube_label(c, p["guide"]["tube"].as_str().unwrap_or(tube));
        f.push(
            Field::new(
                format!("vent:{tube}"),
                format!("{} → {host}", tube_label(c, tube)),
                Kind::Info,
                format!("{hidden} · {host} · {}", summary(c, &p["guide"]["placement"])),
            )
            .letter(letters.next().unwrap()),
        );
    }
    for key in ["unvented", "uncertain"] {
        let list: Vec<String> = report[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(|t| tube_label(c, t)).collect();
        if !list.is_empty() {
            let label = if key == "uncertain" { "features.vents.uncertain_list" } else { "features.vents.unvented" };
            f.info(key, &c.t(label), list.join(", "));
        }
    }
    f.heading(&c.t("features.vents.lowPoints"));
    for r in report["low_points"].as_array().into_iter().flatten() {
        let tube = r["tube"].as_str().unwrap_or("");
        let drains = ids(&r["drains"]);
        let station = c.mm(r["station_mm"].as_f64());
        let state = if !drains.is_empty() {
            drains
        } else if r["blocked_by_hole"] == true && c.lang.has("diagram.frame_vents.blocked") {
            c.t("diagram.frame_vents.blocked")
        } else {
            c.t("features.vents.noDrain")
        };
        f.push(
            Field::new(
                format!("low:{tube}"),
                tube_label(c, tube),
                Kind::Info,
                if ids(&r["drains"]).is_empty() { format!("{station} · {state}") } else { state },
            )
            .letter(letters.next().unwrap()),
        );
    }
    for w in report["warnings"].as_array().into_iter().flatten() {
        let tube = w["tube"].as_str().unwrap_or("");
        let methods: Vec<String> =
            w["methods"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|m| c.t(&format!("joints.method.{m}"))).collect();
        f.notes.push(c.app.lang().f("features.vents.warning", &[("tube", &tube_label(c, tube)), ("methods", &methods.join(", "))]));
    }
    f.notes.push(c.t("features.vents.help"));
    f
}

/// A tube's sealing mark: `auto` drops it, so inference decides again.
fn vents_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let Some(tube) = key.strip_prefix("seal:") else { return Ok(None) };
    let doc = &app.doc().document;
    let mut marks = doc["cables"]["sealed_tubes"].as_object().cloned().unwrap_or_default();
    match value {
        "sealed" | "open" => {
            marks.insert(tube.into(), json!(value == "sealed"));
        }
        _ => {
            marks.remove(tube);
        }
    }
    app.engine.operation("assembly.cables", json!({"document":doc,"changes":{"sealed_tubes":marks}})).map(Some).map_err(|e| super::tubi::cable_error(app, doc, &e))
}

/// Add every proposed vent, or every proposed drain, in one edit.
fn vents_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        super::componenti::deferred::retry_module();
        return Ok(None);
    }
    let list = match key {
        "add_vents" => "proposed_vents",
        "add_drains" => "proposed_drains",
        _ => return Ok(None),
    };
    let doc = &app.doc().document;
    let proposed = app.doc().drawing.scene["venting"][list].as_array().cloned().unwrap_or_default();
    if proposed.is_empty() {
        return Ok(None);
    }
    let mut guides = doc["cables"]["guides"].as_array().cloned().unwrap_or_default();
    guides.extend(proposed);
    app.engine.operation("assembly.cables", json!({"document":doc,"changes":{"guides":guides}})).map(Some).map_err(|e| super::tubi::cable_error(app, doc, &e))
}

pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    if app.doc().document["special_frame"].is_object() {
        return Vec::new();
    }
    let lang = app.lang();
    let guides = guide_rows(lang, &app.tubes(), &app.doc().document);
    let rows: Vec<TreeRow> = items(app)
        .iter()
        .map(|i| {
            let tube = i.tube();
            let guide = guides.iter().find(|(id, _)| !i.mount && id == i.id());
            TreeRow {
                label: guide.map_or_else(
                    || format!("{} · {}", host_name(lang, &app.tubes(), tube), item_name(lang, &app.doc().document, i.mount, i.id())),
                    |g| g.1.clone(),
                ),
                value: lang.t(&format!("features.type.{}", i.kind())).into(),
                cmd: "features",
                sel: vec![("item".into(), i.key.clone())],
                eye: None,
            }
        })
        .collect();
    if rows.is_empty() {
        return Vec::new();
    }
    vec![TreeGroup { icon: "bc-down-tube", label: lang.t("cmd.features").into(), rows }]
}

// ----- markers (drawing and 3D) ----------------------------------------------------------

/// Each feature's resolved surface points (one per boss), model millimetres.
pub fn markers(app: &BikeCraftApp) -> Vec<(String, [f32; 3], bool)> {
    let point = |v: &Value| Some([v[0].as_f64()? as f32, v[1].as_f64()? as f32, v[2].as_f64()? as f32]);
    let mut out = Vec::new();
    for item in items(app) {
        let bosses = item.report["bosses"].as_array().into_iter().flatten().filter_map(|b| point(&b["placement"]["surface_mm"]));
        let mut points: Vec<_> = bosses.collect();
        if points.is_empty() {
            points.extend(point(&item.report["placement"]["surface_mm"]));
        }
        out.extend(points.into_iter().map(|p| (item.key.clone(), p, item.cuts_wall())));
    }
    out
}

/// The wall outline of each hole (#231), as the CAD plan cuts it: a port's
/// opening, or a circle of the tube hole around each boss.
pub fn outlines(app: &BikeCraftApp) -> Vec<Vec<[f32; 3]>> {
    let point = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
    let mut out = Vec::new();
    // #243: the seat slot and relief hole.
    for hole in app.doc().drawing.scene["seat_slot"]["holes"].as_array().into_iter().flatten() {
        let points = hole["points_mm"].as_array().into_iter().flatten();
        out.push(points.filter_map(point).map(|p| p.map(|x| x as f32)).collect());
    }
    for item in items(app).into_iter().filter(Item::cuts_wall) {
        let r = item.report;
        if let Some(points) = r["tool"]["opening"]["points_mm"].as_array() {
            out.push(points.iter().filter_map(point).map(|p| p.map(|x| x as f32)).collect());
        }
        let radius = r["tube_hole_mm"].as_f64().unwrap_or(0.) / 2.;
        for boss in r["bosses"].as_array().into_iter().flatten() {
            let p = &boss["placement"];
            let (Some(c), Some(t), Some(n)) = (point(&p["surface_mm"]), point(&p["tangent"]), point(&boss["axis"])) else { continue };
            let s = [n[1] * t[2] - n[2] * t[1], n[2] * t[0] - n[0] * t[2], n[0] * t[1] - n[1] * t[0]];
            out.push(
                (0..24)
                    .map(|i| {
                        let (sn, cs) = (std::f64::consts::TAU * f64::from(i) / 24.).sin_cos();
                        std::array::from_fn(|k| (c[k] + radius * (cs * t[k] + sn * s[k])) as f32)
                    })
                    .collect(),
            );
        }
    }
    out
}

/// Draw the hole outlines over the model.
pub fn paint_outlines(app: &BikeCraftApp, painter: &egui::Painter, project: impl Fn([f32; 3]) -> Pos2) {
    let screen = |q: &Value| project([0, 1, 2].map(|i| q[i].as_f64().unwrap_or_default() as f32));
    for m in app.doc().drawing.scene["accessories"]["mounts"].as_array().into_iter().flatten().filter(|m| m["trunnions"].is_object()) {
        for run in m["routes"].as_array().into_iter().flatten() {
            let width = if run["diameter_mm"] == 4. { 3. } else { 1.3 };
            let Some(points) = run["points_mm"].as_array() else { continue };
            for ab in points.windows(2) {
                let (a, b) = (screen(&ab[0]), screen(&ab[1]));
                let stroke = Stroke::new(width, app.tokens.accent);
                painter.line_segment([a, b], stroke);
                let arrow = (b - a).normalized() * (b - a).length().min(28.);
                painter.arrow(b - arrow, arrow, stroke);
            }
        }
        let check = &m["clearance"];
        if check["pivot_mm"].is_array() {
            let color = if check["contact"] == true { app.tokens.error } else { app.tokens.accent };
            painter.line_segment([screen(&check["pivot_mm"]), screen(&check["tip_mm"])], Stroke::new(4., color));
            painter.circle_stroke(screen(&check["point_mm"]), 7., Stroke::new(2., color));
        }
    }
    let stroke = Stroke::new(1.2, app.tokens.text);
    for ring in outlines(app) {
        let points: Vec<Pos2> = ring.iter().map(|p| project(*p)).collect();
        painter.add(egui::Shape::closed_line(points, stroke));
    }
}

const MARKER_RADIUS: f32 = 3.5;
const HIT_RADIUS: f32 = 12.0;

/// Paint the markers through `project` (model millimetres to the screen); the
/// selected feature of an open Features panel is drawn larger.
pub fn paint(app: &BikeCraftApp, painter: &egui::Painter, markers: &[(String, [f32; 3], bool)], project: impl Fn([f32; 3]) -> Pos2) {
    let t = app.tokens;
    let chosen = app.panel().filter(|p| p.cmd == "features").and_then(|p| p.sel.get("item").cloned());
    for (key, p, cut) in markers {
        let at = project(*p);
        let r = if chosen.as_ref() == Some(key) { MARKER_RADIUS * 1.6 } else { MARKER_RADIUS };
        if *cut {
            painter.circle(at, r, t.accent.gamma_multiply(0.85), Stroke::new(1.0, t.on_accent));
        } else {
            painter.circle_stroke(at, r + 1., Stroke::new(3., t.on_accent));
            painter.circle_stroke(at, r + 1., Stroke::new(1.5, t.accent));
        }
    }
    if let Some(item) = chosen.and_then(|key| items(app).into_iter().find(|i| i.key == key)) {
        position_dimension(app, painter, &item, &project);
    }
}

/// #230: the selected feature's station along its host, dimensioned from the
/// host's start as in the hole table.
fn position_dimension(app: &BikeCraftApp, painter: &egui::Painter, item: &Item, project: &impl Fn([f32; 3]) -> Pos2) {
    let r = item.report;
    let p = if r["bosses"][0].is_object() { &r["bosses"][0]["placement"] } else { &r["placement"] };
    let v = |v: &Value| Some([v[0].as_f64()? as f32, v[1].as_f64()? as f32, v[2].as_f64()? as f32]);
    let (Some(at), Some(t), Some(station)) = (v(&p["surface_mm"]), v(&p["tangent"]), p["station_mm"].as_f64()) else { return };
    let start = std::array::from_fn(|i| at[i] - t[i] * station as f32);
    let (a, b) = (project(start), project(at));
    if (b - a).length() < 4.0 {
        return;
    }
    let dir = (b - a).normalized();
    let offset = egui::vec2(-dir.y, dir.x) * 18.0;
    let stroke = Stroke::new(1.0, app.tokens.accent);
    painter.line_segment([a, a + offset * 1.25], stroke);
    painter.line_segment([b, b + offset * 1.25], stroke);
    painter.arrow(a + offset + (b - a) / 2.0, (b - a) / 2.0, stroke);
    painter.arrow(a + offset + (b - a) / 2.0, (a - b) / 2.0, stroke);
    let units = app.settings.units;
    let name = item_name(app.lang(), &app.doc().document, item.mount, item.id());
    let mut text = format!("{name} · {} {}", units.format(station, app.lang()), units.suffix());
    if !item.cuts_wall() {
        text.push_str(" · ");
        text.push_str(app.lang().t("section.marker"));
    }
    let font = bikecraft_ui_kit::theme::font(bikecraft_ui_kit::theme::size::FONT_SMALL);
    painter.text(a + offset * 1.6 + (b - a) / 2.0, egui::Align2::CENTER_CENTER, text, font, app.tokens.text);
}

/// The feature whose marker is under `at`, if any.
pub fn hit(markers: &[(String, [f32; 3], bool)], at: Pos2, project: impl Fn([f32; 3]) -> Pos2) -> Option<String> {
    markers
        .iter()
        .map(|(key, p, _)| (key, project(*p).distance(at)))
        .filter(|(_, d)| *d <= HIT_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(key, _)| key.clone())
}

/// Open the Features editor on `key` (`m:<id>` or `g:<id>`).
pub fn open(app: &mut BikeCraftApp, key: &str) {
    if !app.panel().is_some_and(|p| p.cmd == "features") {
        app.open_panel_selection("features", vec![("item".into(), key.into())]);
        return;
    }
    if !app.panel_pending() {
        select(app, key.into());
    }
}

#[cfg(test)]
mod obstacle_tests {
    use super::*;
    use crate::i18n::Lang;
    /// R13-06: a bottle boss pattern is never an eyelet.
    #[test]
    fn a_bottle_boss_is_not_an_eyelet() {
        for (tube, count, kind) in
            [("seat_tube", 2, "boss"), ("down_tube", 2, "boss"), ("seat_tube", 1, "boss"), ("seat_left", 1, "eyelet"), ("fork_left", 1, "eyelet")]
        {
            let value = serde_json::json!({"tube": tube, "count": count, "equipment": "bosses"});
            let item = Item { key: String::new(), mount: true, value: &value, report: &Value::Null };
            assert_eq!(item.kind(), kind, "{tube} {count}");
        }
    }

    #[test]
    fn known_obstacles_are_localized_without_losing_mount_ids() {
        for lang in [Lang::It, Lang::En] {
            assert_eq!(obstacle_label(lang, "fork_crown"), lang.t("annotation.datum.fork_crown"));
            assert_eq!(obstacle_label(lang, "front_tyre"), lang.t("useVariant.frontTire"));
            assert_eq!(obstacle_label(lang, "water_bottle"), lang.f("bossAccess.bottle", &[("id", "water")]));
            assert_eq!(obstacle_label(lang, "my_water_cage_2"), format!("my_water · {} 2", lang.t("attachment.cage")));
            assert_eq!(obstacle_label(lang, "custom"), "custom");
        }
    }
}
