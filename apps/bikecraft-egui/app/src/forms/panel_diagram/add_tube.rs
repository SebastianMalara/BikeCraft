use std::borrow::Cow;
use std::fmt::Write;

use serde_json::{json, Value};

use super::{text, Slot};
use crate::app::BikeCraftApp;
use crate::engine;
use crate::forms::telaio::{extra_tube_label, host_label_for, tidy_topology, STANDARD_HOSTS};
use crate::forms::{Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Unit};
use crate::i18n::Lang;

pub(super) fn caption(lang: Lang, ends: [(&str, f32); 2], names: [&str; 2], slot: Option<&Slot>) -> Cow<'static, str> {
    let Some(slot) = slot else { return Cow::Borrowed(text(lang, "add_tube", "legend")) };
    let end = match slot.key {
        "start" | "start_fraction" => 0,
        "end" | "end_fraction" => 1,
        key => return Cow::Borrowed(text(lang, "add_tube", key)),
    };
    let host = ends[end].0;
    let datum = match host {
        "seat_tube" | "down_tube" => "bb",
        "head_tube" => "head",
        "top_tube" => "seat_joint",
        "bb_shell" | "rear_axle" => "right",
        _ => "other",
    };
    Cow::Owned(format!("{} · {}", names[end], text(lang, "add_tube", datum)))
}

/// The stock section is the same one used for the circular seatstay in Sections.
pub(super) fn svg(lang: Lang, ends: [(&str, f32); 2]) -> String {
    let mut guides = String::new();
    let mut points = [None; 2];
    let bb = (198., 240.);
    let seat = (146., 100.);
    let head_bottom = (316., 126.);
    let head_top = (303., 80.);
    let rear = (54., 218.);
    let mut origin = None;
    for (i, (host, fraction)) in ends.into_iter().enumerate() {
        let (a, b) = match host {
            "seat_tube" => (bb, seat),
            "down_tube" => (bb, head_bottom),
            "top_tube" => (seat, head_top),
            "head_tube" => (head_bottom, head_top),
            "bb_shell" => (bb, bb),
            "rear_axle" => (rear, rear),
            _ if i == 0 => ((164., 144.), (290., 151.)),
            _ => ((173., 174.), (261., 186.)),
        };
        let (x, y) = (a.0 + (b.0 - a.0) * fraction, a.1 + (b.1 - a.1) * fraction);
        points[i] = Some((x, y));
        let key = if i == 0 { "start" } else { "end" };
        let host_lead = if i == 0 { 44 } else { 216 };
        let pos_lead = host_lead + 77;
        let (ax, ay) = a;
        let (bx, by) = b;
        let _ = write!(
            guides,
            r##"<g data-d="{key}"><path d="M{host_lead} 43 L{bx} {by} L{ax} {ay}"/></g><g data-d="{key}_fraction"><path d="M{pos_lead} 43 L{x} {y} M{ax} {ay} L{x} {y}" stroke-dasharray="4 3"/><circle cx="{x}" cy="{y}" r="5" fill="#dbe9df"/></g>"##
        );
        if a != b && origin != Some(a) {
            origin = Some(a);
            let _ = write!(
                guides,
                r##"<circle cx="{ax}" cy="{ay}" r="4" fill="#fff"/><text x="{}" y="{}" fill="#24392d" stroke="none" font-family="sans-serif" font-size="17">0%</text>"##,
                ax - 14.,
                ay + 22.
            );
        }
    }
    if let [Some((x1, y1)), Some((x2, y2))] = points {
        let _ = write!(guides, r##"<path d="M{x1} {y1} L{x2} {y2}" stroke="#42694e" stroke-width="6"/>"##);
    }
    let stock = text(lang, "seatstay_section", "svg");
    // All five section primitives precede the frame context in the source.
    let stock: String = stock.lines().skip(1).take(5).collect();
    text(lang, "add_tube", "svg").replace("{guides}", &guides).replace("{section}", &stock)
}

fn extra_tubes(topo: &Value) -> &[Value] {
    topo["extra_tubes"].as_array().map_or(&[], Vec::as_slice)
}

fn available_host(topo: &Value, id: &str) -> bool {
    match id {
        "seat_tube" => topo["omit_seat_tube"] != true,
        "down_tube" => topo["omit_down_tube"] != true,
        "top_tube" => topo["omit_top_tube"] != true,
        _ => true,
    }
}

fn new_tube(topo: &Value) -> Value {
    let tubes = extra_tubes(topo);
    let id = (tubes.len() + 1..).map(|n| format!("aggiuntivo-{n}")).find(|id| !tubes.iter().any(|tube| tube["id"] == id.as_str())).unwrap();
    let mut hosts = STANDARD_HOSTS.iter().copied().filter(|id| available_host(topo, id));
    json!({"id": id, "start": {"tube": hosts.next().unwrap(), "fraction": 0.48},
        "end": {"tube": hosts.next().unwrap(), "fraction": 0.72}, "diameter_mm": 28.6, "wall_mm": 1.0})
}

#[inline(never)]
pub(in crate::forms) fn form(c: &Ctx) -> Form {
    if let Some(note) = crate::forms::telaio::fixed_tube_note(c.app) {
        return Form { read_only: true, notes: vec![note], ..Form::default() };
    }
    let mut f = Form { diagram: Some("add_tube"), ..Form::default() };
    if c.locked() {
        f.push(Field::new("unlock", c.t("cmd.lock"), Kind::Button, "").behaviour(Behaviour::Instant));
        return f;
    }
    let topo = &c.geometry()["topology"];
    let tubes = extra_tubes(topo);
    let member = c.sel("member", "");
    let saved = tubes.iter().find(|t| t["id"] == member.as_str());
    let provisional = new_tube(topo);
    let tube = saved.unwrap_or(&provisional);
    let id = tube["id"].as_str().unwrap_or("");
    if !tubes.is_empty() {
        let options = std::iter::once((String::new(), c.t("extraTube.new")))
            .chain(tubes.iter().filter_map(|t| t["id"].as_str()).map(|id| (id.into(), extra_tube_label(c.lang, &c.app.tubes(), id))))
            .collect();
        f.push(c.choice("member", "extraTube.member", options, &member).behaviour(Behaviour::Selector));
    }
    if c.sel.contains_key("remove") {
        f.notes.push(c.lang.f("extraTube.removing", &[("id", &extra_tube_label(c.lang, &c.app.tubes(), id))]));
        return f;
    }
    if tubes.is_empty() {
        f.heading(&c.t("extraTube.new"));
    }
    for (end, host_key, position_key, host_label, position_label, a, b) in [
        ("start", "start", "start_fraction", "topology.startAnchor", "topology.startPosition", 'A', 'B'),
        ("end", "end", "end_fraction", "topology.endAnchor", "topology.endPosition", 'C', 'D'),
    ] {
        let host = tube[end]["tube"].as_str().unwrap_or("");
        // Put saved tubes where they are visible even when the popup must scroll.
        let mut options: Vec<_> = tubes
            .iter()
            .filter_map(|t| t["id"].as_str())
            .filter(|host| *host != id)
            .map(|host| (host.into(), extra_tube_label(c.lang, &c.app.tubes(), host)))
            .chain(STANDARD_HOSTS.iter().copied().filter(|id| available_host(topo, id)).map(|id| (id.into(), host_label_for(c.lang, &c.app.tubes(), id))))
            .collect();
        if !options.iter().any(|(id, _)| id == host) {
            options.push((host.into(), host_label_for(c.lang, &c.app.tubes(), host)));
        }
        f.push(c.choice(host_key, host_label, options, host).letter(a));
        f.push(c.num(position_key, position_label, Unit::Pct, tube[end]["fraction"].as_f64()).letter(b));
    }
    f.push(c.num("diameter_mm", "extraTube.diameter", Unit::Mm, tube["diameter_mm"].as_f64()).letter('E'));
    f.push(c.num("wall_mm", "library.field.wall_mm", Unit::Mm, tube["wall_mm"].as_f64()).letter('F'));
    if saved.is_some() {
        f.push(Field::new("remove", c.lang.f("topology.remove", &[("id", &extra_tube_label(c.lang, &c.app.tubes(), id))]), Kind::Button, ""));
    }
    f.notes.push(c.t("topology.originHelp"));
    f.notes.push(c.t("topology.help"));
    f
}

#[inline(never)]
pub(in crate::forms) fn apply(d: &Draft) -> Outcome {
    if let Some(note) = crate::forms::telaio::fixed_tube_note(d.app) {
        return Err(note);
    }
    let mut topo = d.geometry()["topology"].clone();
    if !topo.is_object() {
        topo = json!({});
    }
    let mut tubes = extra_tubes(&topo).to_vec();
    let member = d.sel.get("member").map_or("", String::as_str);
    let index = tubes.iter().position(|t| t["id"] == member);
    if !member.is_empty() && index.is_none() {
        return Err(d.app.lang().t("extraTube.refused").into());
    }
    if d.sel.contains_key("remove") {
        let Some(i) = index else { return Ok(None) };
        tubes.remove(i);
    } else {
        if index.is_some() && d.edits.is_empty() {
            return Ok(None);
        }
        let mut tube = index.map_or_else(|| new_tube(&topo), |i| tubes[i].clone());
        for (f, v) in &d.edits {
            match f.key.as_str() {
                k @ ("start" | "end") => tube[k]["tube"] = v.clone(),
                "start_fraction" => tube["start"]["fraction"] = v.clone(),
                "end_fraction" => tube["end"]["fraction"] = v.clone(),
                k => tube[k] = v.clone(),
            }
        }
        let lang = d.app.lang();
        if tube["start"]["tube"] == tube["end"]["tube"] {
            return Err(lang.t("extraTube.distinct").into());
        }
        if ["start", "end"].iter().any(|end| !tube[end]["fraction"].as_f64().is_some_and(|v| (0.0..=1.0).contains(&v))) {
            return Err(lang.t("extraTube.percent").into());
        }
        let diameter = tube["diameter_mm"].as_f64().unwrap_or_default();
        let wall = tube["wall_mm"].as_f64().unwrap_or_default();
        if !(wall > 0.0 && wall * 2.0 < diameter) {
            return Err(lang.t("extraTube.thickness").into());
        }
        if let Some(i) = index {
            tubes[i] = tube;
        } else {
            tubes.push(tube);
        }
    }
    topo["extra_tubes"] = json!(tubes);
    d.engine()
        .set_fields(d.doc(), d.scene(), &[("topology", tidy_topology(topo))], false)
        .map(Some)
        .map_err(|_| d.app.lang().t("extraTube.refused").into())
}

#[inline(never)]
pub(in crate::forms) fn history(d: &Draft, next: &Value) -> String {
    let Some(tube) = extra_tubes(&engine::geometry(next)["topology"]).last().filter(|_| d.sel.get("member").is_none_or(String::is_empty))
    else {
        return d.app.lang().t(if d.sel.contains_key("remove") { "extraTube.removed" } else { "extraTube.edited" }).into();
    };
    let lang = d.app.lang();
    let tubes = crate::forms::telaio::tubes_of(next);
    let host = |end: &str| host_label_for(lang, &tubes, tube[end]["tube"].as_str().unwrap_or(""));
    lang.f("extraTube.added", &[("start", &host("start")), ("end", &host("end"))])
}

type TubePreview = ([[f32; 2]; 2], f32);

/// Solve on a copy once per draft, including curved hosts that lack straight guides.
#[inline(never)]
pub(in crate::forms) fn preview(app: &BikeCraftApp, ctx: &egui::Context) -> Option<TubePreview> {
    if crate::forms::telaio::fixed_tube_marker(&app.doc().document).is_some() {
        return None;
    }
    let p = app.panel()?;
    if p.sel.get("member").is_some_and(|id| !id.is_empty()) || app.doc().drawing.scene["constraints"]["frame_locked"] == true {
        return None;
    }
    let cache = egui::Id::NULL.with("add-tube-preview");
    let key = cache.with((app.doc().history.revision(), &p.draft, app.settings.units.suffix()));
    if let Some((_, preview)) = ctx.data(|d| d.get_temp::<(egui::Id, Option<TubePreview>)>(cache)).filter(|(k, _)| *k == key) {
        return preview;
    }
    let preview = (|| {
        let c = Ctx { lang: app.lang(), units: app.settings.units, app, sel: &p.sel };
        let form = form(&c);
        if p.draft.len() != form.fields.len() {
            return None;
        }
        let edits = super::super::changed(app, &form, &p.draft).ok()?;
        let d = Draft { app, cmd: "add_tube", form: &form, draft: &p.draft, sel: &p.sel, edits, error_field: Default::default() };
        let next = apply(&d).ok()??;
        let tube = extra_tubes(&engine::geometry(&next)["topology"]).last()?;
        let id = format!("extra_tube_{}", tube["id"].as_str()?);
        let drawing = app.engine.side(&next, c.lang.code()).ok()?;
        let part = drawing.parts.iter().find(|p| p.id == id)?;
        Some(([*part.points.first()?, *part.points.last()?], part.diameter))
    })();
    ctx.data_mut(|d| d.insert_temp(cache, (key, preview)));
    preview
}
