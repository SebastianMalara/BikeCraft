//! Project's overhead view uses the same stay projection as the drawing sheet.
//! Online it loads on first use through the guarded `plan_door.rs` and `forms/diagram.rs` doors.
use super::{drag_to, finish_drag, handle_size, navigate, start_drag};
use crate::app::{BikeCraftApp, Drag, DragTarget, ViewXf};
use crate::forms::componenti::deferred::{self, Status};
use crate::forms::tubi::plan::{self, ClearanceLocation};
use bikecraft_presentation::stay_plane::{self, Plan};
use bikecraft_ui_kit::theme;
use egui::{Color32, CursorIcon, Id, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
use std::sync::Arc;

type CachedPlan = ((u64, u64, bool, bool), Option<Arc<CanvasPlan>>);

#[inline(never)]
fn context(app: &BikeCraftApp) -> plan::EditContext {
    let family = app.panel().and_then(|p| plan::family(p.cmd)).expect("stay panel");
    let side = plan::selected_side(app, family);
    plan::EditContext { before_doc: app.doc().document.clone(), before_scene: app.doc().drawing.scene.clone(), family, side }
}

#[inline(never)]
fn ensure_session(app: &mut BikeCraftApp) {
    if app.panel().and_then(|p| p.stay_session.as_ref()).is_some() {
        return;
    }
    app.panel_mut().unwrap().stay_session = Some(Box::default());
}

/// Capture the baseline before a canvas drag changes the displayed document.
#[inline(never)]
pub(crate) fn begin(app: &mut BikeCraftApp) {
    ensure_session(app);
}

fn document_rows(document: &Value, role: &str) -> Vec<Value> {
    crate::engine::geometry(document)["rear_triangle"]["stays"][role]["bends"].as_array().cloned().unwrap_or_default()
}

fn scene_rows(scene: &Value, role: &str) -> Vec<Value> {
    scene["effective_geometry"]["rear_triangle"]["stays"][role]["bends"].as_array().cloned().unwrap_or_default()
}

fn number(bend: &Value, key: &str) -> f64 {
    bend[key].as_f64().unwrap_or(0.0)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6
}

fn same_bend(a: &Value, b: &Value) -> bool {
    ["fraction", "offset_y_mm", "offset_z_mm", "radius_mm"].iter().all(|key| close(number(a, key), number(b, key)))
}

fn same_without_fraction(a: &Value, b: &Value) -> bool {
    ["offset_y_mm", "offset_z_mm", "radius_mm"].iter().all(|key| close(number(a, key), number(b, key)))
}

fn set_key(app: &mut BikeCraftApp, key: Option<plan::BendKey>) {
    if let Some(session) = app.panel_mut().and_then(|p| p.stay_session.as_mut()) {
        session.new_bend = key;
    }
}

fn track_add(app: &mut BikeCraftApp, ctx: &plan::EditContext) {
    let role = format!("{}_{}", ctx.family, ctx.side);
    let after = document_rows(&app.doc().document, &role);
    let mut before = document_rows(&ctx.before_doc, &role);
    before.extend(scene_rows(&ctx.before_scene, &role));
    if crate::engine::geometry(&ctx.before_doc)["rear_triangle"].is_null() {
        // A cloned actual edit materializes implicit rows without adding a bend.
        // Comparing the real Add result with this baseline distinguishes the
        // inherited row from the inserted one, without predicting its fraction.
        let member = format!("{}stay_{}", ctx.family, ctx.side);
        if let Ok(materialized) = app.engine.stay_edit(&ctx.before_doc, &ctx.before_scene, &member, json!({"set_per_side": true})) {
            before = document_rows(&materialized, &role);
        }
    }
    let unmatched: Vec<usize> =
        after.iter().enumerate().filter(|(_, bend)| !before.iter().any(|old| same_bend(old, bend))).map(|(index, _)| index).collect();
    let key = (unmatched.len() == 1).then(|| plan::BendKey {
        family: ctx.family,
        side: ctx.side,
        index: unmatched[0],
        fraction: number(&after[unmatched[0]], "fraction"),
    });
    set_key(app, key);
}

fn removed_index(before: &[Value], after: &[Value]) -> Option<usize> {
    if before.len() != after.len() + 1 {
        return None;
    }
    let prefix = before.iter().zip(after).take_while(|(a, b)| same_bend(a, b)).count();
    let suffix = before[prefix..].iter().rev().zip(after[prefix..].iter().rev()).take_while(|(a, b)| same_bend(a, b)).count();
    (prefix + suffix == after.len()).then_some(prefix)
}

fn reconcile_key(app: &mut BikeCraftApp, mut key: plan::BendKey, before: &[Value], after: &[Value]) {
    if after.get(key.index).is_some_and(|bend| close(number(bend, "fraction"), key.fraction)) {
        set_key(app, Some(key));
        return;
    }
    if let Some(index) = after.iter().position(|bend| close(number(bend, "fraction"), key.fraction)) {
        key.index = index;
        set_key(app, Some(key));
        return;
    }
    if let Some(old) = before.get(key.index) {
        let mut candidates = after.iter().enumerate().filter(|(_, bend)| same_without_fraction(old, bend));
        if let Some((index, bend)) = candidates.next() {
            if candidates.next().is_none() {
                key.index = index;
                key.fraction = number(bend, "fraction");
                set_key(app, Some(key));
                return;
            }
        }
    }
    set_key(app, None);
}

fn track_change(app: &mut BikeCraftApp, ctx: &plan::EditContext, kind: plan::EditKind) {
    let Some(key) = app.panel().and_then(|p| p.stay_session.as_ref()).and_then(|s| s.new_bend.clone()) else { return };
    let role = format!("{}_{}", key.family, key.side);
    let before = document_rows(&ctx.before_doc, &role);
    let after = document_rows(&app.doc().document, &role);
    if kind == plan::EditKind::Remove {
        if let Some(index) = removed_index(&before, &after) {
            if index == key.index || close(number(&before[index], "fraction"), key.fraction) {
                set_key(app, None);
                return;
            }
        }
    }
    reconcile_key(app, key, &before, &after);
}

#[inline(never)]
fn preview(app: &mut BikeCraftApp, next: Value, detail: String, kind: plan::EditKind, ctx: plan::EditContext) -> bool {
    ensure_session(app);
    if let Err(error) = app.stage_panel_document(next, &detail) {
        app.panel_mut().unwrap().error = Some(error);
        return false;
    }
    match kind {
        plan::EditKind::Add => track_add(app, &ctx),
        plan::EditKind::Remove | plan::EditKind::Change => track_change(app, &ctx, kind),
        plan::EditKind::Other => {}
    }
    app.reset_draft();
    if kind == plan::EditKind::Add {
        focus_new(app);
    }
    app.staged_panel()
}

#[inline(never)]
pub(crate) fn new_bend_index(app: &BikeCraftApp) -> Option<usize> {
    let panel = app.panel()?;
    let key = panel.stay_session.as_ref()?.new_bend.clone()?;
    let family = plan::family(panel.cmd)?;
    if plan::selected_side(app, family) != key.side {
        return None;
    }
    let role = format!("{}_{}", key.family, key.side);
    let rows = scene_rows(&app.doc().drawing.scene, &role);
    if rows.get(key.index).is_some_and(|bend| close(number(bend, "fraction"), key.fraction)) {
        return Some(key.index);
    }
    let mut matches = rows.iter().enumerate().filter(|(_, bend)| close(number(bend, "fraction"), key.fraction));
    let (index, _) = matches.next()?;
    matches.next().is_none().then_some(index)
}

#[inline(never)]
pub(crate) fn new_heading(app: &BikeCraftApp, label: &str) -> Option<String> {
    app.panel().and_then(|p| plan::family(p.cmd))?;
    let index = label.strip_prefix('B')?.parse::<usize>().ok()?.checked_sub(1)?;
    if new_bend_index(app) != Some(index) || deferred::status_for(app.lang()) != Status::Ready {
        return None;
    }
    Some(format!("{label} · {}", app.lang().t("plan.sc2.newBend")))
}

fn focus_new(app: &mut BikeCraftApp) {
    let Some(index) = new_bend_index(app) else { return };
    focus_offset_field(app, index);
}

/// Focus the bend's own number field in the stay panel. A tap on the canvas bend
/// opens its number this way, as a freshly added bend does; on a touch screen
/// there are no arrow keys to nudge with, so the tap takes this path.
fn focus_offset_field(app: &mut BikeCraftApp, index: usize) {
    let key = format!("bend:{index}:offset_y_mm");
    let Some(form) = app.form() else { return };
    let Some(field) = form.fields.iter().position(|field| field.key == key) else { return };
    if let Some(panel) = app.panel_mut() {
        panel.focus = Some(field);
    }
}

#[inline(never)]
pub(crate) fn action(app: &mut BikeCraftApp, key: &str) -> bool {
    let Some(family) = app.panel().and_then(|p| plan::family(p.cmd)) else { return false };
    if app.typed_panel_pending() {
        app.panel_mut().unwrap().error = Some(app.lang().t("plan.pending").into());
        return false;
    }
    let side = plan::selected_side(app, family);
    let (edit, kind) = match key {
        "add_bend" => (json!({"view": if family == "chain" { "top" } else { "seat_plan" }}), plan::EditKind::Add),
        key => {
            let Some(index) = key.strip_prefix("remove_bend:").and_then(|index| index.parse::<usize>().ok()) else { return false };
            (json!({"remove": index}), plan::EditKind::Remove)
        }
    };
    let ctx = context(app);
    let doc = app.doc();
    let result = app.engine.stay_edit(&doc.document, &doc.drawing.scene, &format!("{family}stay_{side}"), edit);
    match result {
        Ok(next) => {
            let detail = if kind == plan::EditKind::Add {
                app.lang().t("plan.add").to_string()
            } else {
                let index = key.trim_start_matches("remove_bend:").parse::<usize>().unwrap_or(0) + 1;
                app.lang().f("rear.stay.removeBend", &[("index", &index.to_string())])
            };
            preview(app, next, detail, kind, ctx);
            true
        }
        Err(error) => {
            app.panel_mut().unwrap().error = Some(error);
            false
        }
    }
}

#[inline(never)]
pub(crate) fn apply(app: &mut BikeCraftApp) -> bool {
    let Some(panel) = app.panel() else { return false };
    let (cmd, sel, draft) = (panel.cmd, panel.sel.clone(), panel.draft.clone());
    let form = crate::forms::build(app, cmd, &sel);
    if draft.len() != form.fields.len() {
        app.reset_draft();
        return true;
    }
    match crate::forms::apply_with_focus(app, cmd, &form, &draft, &sel) {
        Ok(applied) => {
            if applied.is_some() || app.staged_panel() {
                app.confirm_preview(applied);
                plan::end_session(app);
            }
            true
        }
        Err((field, error)) => app.refuse_panel(field, error),
    }
}

#[inline(never)]
pub(crate) fn preview_numeric(app: &mut BikeCraftApp) -> bool {
    let Some(panel) = app.panel() else { return false };
    let (cmd, sel, draft) = (panel.cmd, panel.sel.clone(), panel.draft.clone());
    let form = crate::forms::build(app, cmd, &sel);
    if draft.len() != form.fields.len() {
        app.reset_draft();
        return true;
    }
    let ctx = context(app);
    match crate::forms::apply_with_focus(app, cmd, &form, &draft, &sel) {
        Ok(Some((next, detail))) => {
            preview(app, next, detail, plan::EditKind::Change, ctx);
            true
        }
        Ok(None) => true,
        Err((field, error)) => app.refuse_panel(field, error),
    }
}

struct CanvasPlan {
    projection: Plan,
    image: Option<PlanImage>,
}

/// A fixed drawing-space image moves with the camera without being rasterised again.
struct PlanImage {
    bounds: [f32; 4],
    svg: String,
}

impl PlanImage {
    fn new(markup: &str, options: &usvg::Options<'_>) -> Option<Self> {
        // With no viewBox, the SVG's canvas coordinates are the plan's coordinates.
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1">{markup}</svg>"#);
        let tree = usvg::Tree::from_str(&svg, options).ok()?;
        let bbox = tree.root().abs_layer_bounding_box();
        let bounds = [bbox.x(), bbox.y(), bbox.width(), bbox.height()];
        let [x, y, w, h] = bounds;
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}">{markup}</svg>"#);
        Some(Self { bounds, svg })
    }

    fn paint(&self, app: &BikeCraftApp, ui: &Ui, work: Rect, xf: ViewXf) {
        let ppp = ui.pixels_per_point();
        let max_side = ui.input(|i| i.max_texture_side) as f32;
        let pixels = |points: f32| (points * ppp).round().clamp(1.0, max_side) as u32;
        let Ok(texture) =
            crate::preview::svg_texture(ui.ctx(), app.engine.svg_options(), &self.svg, pixels(work.width()), pixels(work.height()))
        else {
            return;
        };
        let rect = xf.to_screen(work, self.bounds);
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        ui.painter().with_clip_rect(work).image(texture.id(), rect, uv, Color32::WHITE);
    }
}

#[derive(Clone, Copy)]
struct NudgeGroup {
    widget: Id,
    generation: u64,
    time: f64,
    start: f64,
}

fn nudge_group_id() -> Id {
    Id::NULL.with("plan-bend-nudges")
}

#[inline(never)]
pub(crate) fn clear_nudges(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<NudgeGroup>(nudge_group_id()));
}

#[inline(never)]
pub(super) fn show(app: &mut BikeCraftApp, ui: &Ui, work: Rect, fit_area: Rect, free: Rect, covered: &[Rect]) {
    let Some(family) = app.panel().and_then(|p| plan::family(p.cmd)) else { return };
    let chain = family == "chain";
    let side = plan::selected_side(app, family);
    let role = format!("{family}_{side}");
    let lang = app.lang();
    let title = lang.t(if chain { "plan.overhead" } else { "plan.seatOverhead" });
    let ink = app.tokens.drawing.frame;
    let touch_navigation = ui.input(|i| {
        i.multi_touch().is_some() || i.events.iter().any(|e| matches!(e, egui::Event::Touch { phase: egui::TouchPhase::Cancel, .. }))
    });
    let (pos, down, space) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.key_down(Key::Space)));
    let bend_drag = app.plan_bend_dragging();
    let focused = ui.memory(|m| m.focused());
    if ui.input(|i| i.pointer.any_pressed())
        || ui.data(|d| d.get_temp::<NudgeGroup>(nudge_group_id())).is_some_and(|group| Some(group.widget) != focused)
    {
        clear_nudges(ui.ctx());
    }
    if touch_navigation {
        app.cancel_drag();
    } else if bend_drag {
        if let Some(pos) = pos {
            drag_to(app, ui.ctx(), pos, 1.0); // Plan drags retain their start scale.
        }
        if !down {
            finish_drag(app, ui.ctx());
        }
    }

    let Some(plan) = projection(app, ui, chain, side == "drive") else {
        let mut texts = Texts::new(ui.painter().with_clip_rect(free), free, covered, app.tokens.drawing.bg);
        let top = free.top() + inset(free.height(), 8.0);
        let mut y = texts.banner(top, title, ink).map_or(top, |r| r.bottom() + 5.0);
        let scene = &app.doc().drawing.scene;
        let unavailable = if scene["effective_geometry"]["chainstay_layout"] == "legacy_yoke" { "plan.yoke" } else { "plan.na" };
        for text in plan::clearances(lang, app.settings.units, scene, &role) {
            y = texts.banner(y, &text, ink).map_or(y, |r| r.bottom() + 4.0);
        }
        texts.banner(y, &format!("⚠ {}", lang.t(unavailable)), app.tokens.warning);
        return;
    };
    let projection = &plan.projection;
    let half = projection.half_width as f32 + 22.0;
    let start = projection.axle_x as f32 - 40.0;
    let content = [start, -half, projection.end_x as f32 + 36.0 - start, 2.0 * half];
    if !bend_drag || touch_navigation {
        let canvas = navigate(app, ui, work, covered, 2);
        if super::finger(ui) && !space {
            super::finger_pan(app, ui, &canvas, 2);
        }
    }
    let mut fit_area = fit_area;
    if !chain && fit_area.width() < 380.0 {
        // Leave room for the narrow canvas's wrapped clearance and side labels.
        fit_area.min.y += 85.0_f32.min(fit_area.height() * 0.3);
    }
    let narrow = free.width() < 480.0;
    // Keep the projection above the view bar / status strip: the covered rects that
    // intrude into the lower half of the canvas (the Fit View control on a phone).
    let safe_bottom =
        covered.iter().filter(|r| r.intersects(free) && r.min.y > free.center().y).map(|r| r.min.y).fold(free.bottom(), f32::min);
    if narrow {
        fit_area.max.y = fit_area.max.y.min(safe_bottom - 4.0);
    }
    if narrow {
        // Narrow canvas: the wrapped clearance/warning banners stack tall and would reach
        // into the fitted projection, letting the H/I and bend badges overdraw the text.
        // Measure the stack and fit the projection below it (every stay family), but keep
        // a minimum height so a tall stack (expanded sheet) cannot push it under the strip.
        let reserve = banner_stack_height(app, ui, free, title, side, family, projection);
        let banners_bottom = free.top() + reserve;
        let want = fit_area.min.y.max(banners_bottom + 6.0);
        let cap = (fit_area.max.y - 76.0).max(fit_area.min.y);
        fit_area.min.y = want.min(cap);
    }
    // Re-fit the projection when the canvas area moves: on a phone the schematic sheet
    // opening or closing takes the top of the canvas, and a stale fit would leave the
    // projection hidden under it. As on the main drawing, a view the person moved stays,
    // unless none of the drawing would be left on screen. Small moves are ignored.
    let fit_key = Id::NULL.with(("stay-fit", app.doc().id));
    let last = ui.data(|d| d.get_temp::<(Rect, ViewXf)>(fit_key));
    if let (Some((prev, fitted)), Some(view)) = (last, app.doc().plan_view) {
        let area_moved = (prev.min - fit_area.min).length() > 24.0 || (prev.max - fit_area.max).length() > 24.0;
        let at = |x: f32, y: f32| work.center() + vec2((x - view.center[0]) * view.scale, (y - view.center[1]) * view.scale);
        let drawn = Rect::from_min_max(at(content[0], content[1]), at(content[0] + content[2], content[1] + content[3]));
        if area_moved && (view == fitted || !free.intersects(drawn)) {
            app.doc_mut().plan_view = None;
        }
    }
    let new = app.doc().plan_view.is_none();
    let xf = *app.doc_mut().plan_view.get_or_insert_with(|| ViewXf::fit(content, fit_area.shrink2(vec2(12.0, 28.0)), work));
    let fitted = last.filter(|_| !new).map_or(xf, |(_, fitted)| fitted);
    ui.data_mut(|d| d.insert_temp(fit_key, (fit_area, fitted)));
    let to_screen = |[x, y]: [f32; 2]| work.center() + vec2((x - xf.center[0]) * xf.scale, (y - xf.center[1]) * xf.scale);
    ui.painter().rect_filled(work, 0.0, app.tokens.drawing.bg);
    if let Some(image) = &plan.image {
        image.paint(app, ui, work, xf);
    }
    // Top-down projection uses -Y as drawing Y, keeping the rear axle on the left.
    let painter = ui.painter().with_clip_rect(free);
    let side_label = |side: &str| lang.t(if side == "drive" { "plan.driveR" } else { "plan.leftL" });
    let bg = app.tokens.drawing.bg;
    let warning = app.tokens.warning;
    let unit = app.settings.units;
    let mut texts = Texts::new(painter.clone(), free, covered, bg);
    let top = free.top() + inset(free.height(), 8.0);
    // The title, then the sides' names; where they do not all fit, the names are worth more.
    let names = |texts: &mut Texts, titled: bool| {
        let heading = titled.then(|| texts.banner(top, title, ink)).flatten();
        (heading, texts.side(side_label("left"), ink, false), texts.side(side_label("drive"), ink, true))
    };
    let mut fits = |titled| {
        texts.dry = true;
        let (_, left, drive) = names(&mut texts, titled);
        texts.dry = false;
        texts.placed.clear();
        left.is_some() && drive.is_some()
    };
    let titled = fits(true) || !fits(false);
    let mode = if plan::independent(app, family) { "plan.independent" } else { "plan.linked" };
    let mode = format!("{} · {}", side_label(side), lang.t(mode));
    let shown_drive = side == "drive";
    let clearance_rows: Vec<(String, bool)> = plan::clearance_labels(lang, unit, projection, shown_drive, chain, ClearanceLocation::Canvas).collect();
    // What stands above the clearances, from all of it to none: (title, left name, drive
    // name, mode line). The mode line goes first, then the title, then the name of the side
    // not shown, then the other.
    let headers = [
        (titled, true, true, true),
        (titled, true, true, false),
        (false, true, true, false),
        (false, !shown_drive, shown_drive, false),
        (false, shown_drive, !shown_drive, false),
        (false, false, false, false),
    ];
    // Paint the header, then each clearance on its own line except those in `short`, which
    // share one. Returns the title's place, what was placed, what found no room and where
    // the next text goes.
    let stack = |texts: &mut Texts, header: (bool, bool, bool, bool), short: &[usize]| {
        let (titled, left, drive, moded) = header;
        let heading = titled.then(|| texts.banner(top, title, ink)).flatten();
        let top_side = left.then(|| texts.side(side_label("left"), ink, false)).flatten();
        if drive {
            texts.side(side_label("drive"), ink, true);
        }
        let mut y = heading.map_or(top, |r| r.bottom() + 5.0);
        y = y.max(top_side.map_or(y, |r| r.bottom()));
        if moded {
            y = texts.banner(y, &mode, ink).map_or(y, |r| r.bottom() + 4.0);
        }
        let (mut placed, mut missed) = (Vec::new(), Vec::new());
        for (index, (text, warn)) in clearance_rows.iter().enumerate().filter(|(index, _)| !short.contains(index)) {
            match texts.banner(y, text, if *warn { warning } else { ink }) {
                Some(rect) => {
                    placed.push((rect, text.clone()));
                    y = rect.bottom() + 2.0;
                }
                None => missed.push(index),
            }
        }
        if !short.is_empty() {
            let (line, warn) = plan::clearance_short(lang, unit, projection, shown_drive, short);
            match texts.banner(y, &line, if warn { warning } else { ink }) {
                Some(rect) => {
                    let full: Vec<&str> = short.iter().map(|&index| clearance_rows[index].0.as_str()).collect();
                    placed.push((rect, full.join("\n")));
                    y = rect.bottom() + 2.0;
                }
                None => missed.extend_from_slice(short),
            }
        }
        (heading, placed, missed, y)
    };
    let mut missed = |header, short: &[usize]| {
        texts.dry = true;
        let missed = stack(&mut texts, header, short).2;
        texts.dry = false;
        texts.placed.clear();
        missed
    };
    // Every clearance on its own line; else one short line for those without room, or for
    // all of them; else as much as there is room for.
    let all: Vec<usize> = (0..clearance_rows.len()).collect();
    let full = headers.into_iter().find(|&header| missed(header, &[]).is_empty()).map(|header| (header, Vec::new()));
    let (header, short) = full
        .or_else(|| {
            headers.into_iter().find_map(|header| {
                let rest = missed(header, &[]);
                [rest, all.clone()].into_iter().find(|short| missed(header, short).is_empty()).map(|short| (header, short))
            })
        })
        .unwrap_or((headers[0], Vec::new()));
    let (heading, placed, _, mut banner_y) = stack(&mut texts, header, &short);
    for (index, (rect, text)) in placed.iter().enumerate() {
        let response = ui.interact(*rect, ui.unique_id().with(("stay-clearance", index)), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    }
    let scene = &app.doc().drawing.scene;
    let config = &scene["effective_geometry"]["rear_triangle"]["stays"][&role];
    let bends = config["bends"].as_array().cloned().unwrap_or_default();
    let active = app.plan_bend_dragging();
    let pending = !active && app.typed_panel_pending();
    let notice = if plan::locked(scene) {
        Some(lang.t("plan.locked").to_owned())
    } else if let Some(code) = config["catalog_tube"]["code"].as_str() {
        Some(lang.f("plan.catalogue", &[("code", code)]))
    } else if bends.is_empty() {
        Some(lang.t("plan.straight").to_owned())
    } else if pending {
        Some(lang.t("plan.pending").to_owned())
    } else {
        None
    };
    let fixed = notice.is_some();
    if let Some(notice) = &notice {
        texts.banner(banner_y, &format!("⚠ {notice}"), warning);
    }
    let mut notices = Vec::new();
    for (index, bend) in bends.iter().enumerate().filter(|_| !fixed) {
        let y = bend["offset_y_mm"].as_f64().unwrap_or(0.0);
        let z = plan::vertical_offset(bend["offset_z_mm"].as_f64().unwrap_or(0.0));
        let warning = if y == 0.0 || projection.bend_vertices.get(index).is_none_or(Option::is_none) {
            Some(lang.t("plan.sideOnly").to_owned())
        } else if z != 0.0 {
            Some(lang.f("plan.compound", &[("value", &length(lang, unit, z))]))
        } else {
            None
        };
        if let Some(warning) = warning {
            notices.push(format!("B{} · {warning}", index + 1));
        }
    }
    for (index, text) in notices.into_iter().enumerate() {
        let Some(rect) = texts.banner(banner_y, &format!("⚠ {text}"), warning) else { continue };
        let response = ui.interact(rect, ui.unique_id().with(("stay-warning", index)), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
        banner_y = rect.bottom() + 4.0;
    }

    // What gave way to the clearances comes back wherever room is left, the names first.
    for (name, shown, bottom) in [("left", header.1, false), ("drive", header.2, true)] {
        if !shown {
            texts.side(side_label(name), ink, bottom);
        }
    }
    if let Some(heading) = heading.or_else(|| texts.banner(top, title, ink)) {
        let label = ui.interact(heading, ui.unique_id().with("stay-plan-title"), Sense::hover());
        crate::a11y::heading(ui, &label, title);
    }

    let mut placed = texts.placed.clone();
    let mut layout = BadgeLayout { free, active: narrow, obstacles: covered, texts: &texts.placed, placed: &mut placed };
    let gaps = || projection.gaps.iter().filter(|gap| gap.drive == (side == "drive"));
    for gap in gaps() {
        let others: Vec<Pos2> =
            gaps().filter(|other| other.ring != gap.ring).map(|other| to_screen([other.at[0] as f32, other.at[1] as f32])).collect();
        let index = usize::from(gap.ring);
        let Some((text, warn)) = clearance_rows.get(index) else { continue };
        let at = to_screen([gap.at[0] as f32, gap.at[1] as f32]);
        gap_marker(ui, &painter, at, if gap.ring { "I" } else { "H" }, text, (if *warn { warning } else { ink }, bg), &others, &mut layout);
    }

    if fixed || touch_navigation {
        return;
    }
    let drag_active = app.drag.is_some();
    for (index, (vertex, bend)) in projection.bend_vertices.iter().zip(&bends).enumerate() {
        let Some(vertex) = vertex else { continue };
        let offset = bend["offset_y_mm"].as_f64().unwrap_or(0.0);
        if offset == 0.0 {
            continue;
        }
        let at = to_screen(*vertex);
        let hit = Rect::from_center_size(at, vec2(handle_size(ui), handle_size(ui)));
        let enabled = !space && !covered.iter().any(|r| r.contains(at)) && free.contains(at);
        let id = format!("bend:{family}stay_{side}:{index}");
        if enabled {
            app.probe.handles.push(hit.intersect(free));
        }
        let resp =
            enabled.then(|| ui.interact(hit.intersect(free), Id::NULL.with(("plan-bend", app.doc().id, &id)), Sense::click_and_drag()));
        let dragging = matches!(&app.drag, Some(Drag { target: DragTarget::PlanBend { id: active_id, .. }, .. }) if *active_id == id);
        let highlighted = dragging || resp.as_ref().is_some_and(|r| r.hovered() || r.has_focus());
        let rejection = app.drag.as_ref().filter(|_| dragging).and_then(|d| d.rejection.as_deref());
        let accent = if rejection.is_some() { warning } else { app.tokens.accent };
        if highlighted {
            let rail = if let Some(drag) = app.drag.as_ref().filter(|_| dragging) {
                let DragTarget::PlanBend { ghost, .. } = &drag.target else { unreachable!() };
                let points: Vec<_> = ghost.iter().copied().map(to_screen).collect();
                for shape in egui::Shape::dashed_line(&points, Stroke::new(1.0, ink.gamma_multiply(0.6)), 4.0, 3.0) {
                    painter.add(shape);
                }
                let origin = to_screen(drag.start_xy);
                painter.line_segment([origin - vec2(5.0, 0.0), origin + vec2(5.0, 0.0)], Stroke::new(1.0, ink));
                origin
            } else {
                at
            };
            let range = [at.y.min(rail.y) - 30.0, at.y.max(rail.y) + 30.0];
            painter.line_segment([pos2(rail.x, range[0]), pos2(rail.x, range[1])], Stroke::new(1.0, accent.gamma_multiply(0.65)));
        }
        painter.circle(at, 6.0, bg, Stroke::new(if highlighted { 2.0 } else { 1.5 }, accent));
        painter.line_segment([at - vec2(0.0, 3.0), at + vec2(0.0, 3.0)], Stroke::new(1.0, accent));
        let label = new_heading(app, &format!("B{}", index + 1)).unwrap_or_else(|| format!("B{}", index + 1));
        bend_label(&painter, at, &label, ink, bg, &mut layout);

        if dragging {
            let live = app.doc().drawing.scene["effective_geometry"]["rear_triangle"]["stays"][&role]["bends"][index]["offset_y_mm"]
                .as_f64()
                .unwrap_or(offset);
            hud(app, &painter, free, pos.unwrap_or(at), live, rejection);
        }
        let Some(resp) = resp else { continue };
        let label = format!("{} B{} · {} ({})", side_label(side), index + 1, lang.t("plan.lateral"), unit.suffix());
        resp.widget_info(|| egui::WidgetInfo::slider(true, unit.show(offset), &label));
        if resp.clicked() {
            resp.request_focus();
            // On a touch screen there are no arrow keys to nudge with: the tap
            // opens the bend's own number in the stay panel instead.
            if super::finger(ui) {
                focus_offset_field(app, index);
                super::keep_focus(app, ui.ctx());
            }
        }
        if resp.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { vertical_arrows: true, ..Default::default() }));
        }
        if resp.hovered() || dragging {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }
        if !drag_active && resp.drag_started_by(PointerButton::Primary) {
            if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                let target = DragTarget::PlanBend { id, scale: xf.scale, ghost: projection.centerline.clone() };
                begin(app);
                start_drag(app, target, origin, offset, *vertex);
                drag_to(app, ui.ctx(), pos.unwrap_or(origin), xf.scale);
                ui.ctx().request_repaint();
                break;
            }
        } else if !drag_active && resp.has_focus() {
            if let Some(step) = nudge(ui) {
                // A key arriving just after focus can already have queued focus navigation.
                ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                let doc = app.doc();
                match app.engine.move_plan_bend(&doc.document, &doc.drawing.scene, &id, offset + step) {
                    Ok(next) => {
                        let time = ui.input(|i| i.time);
                        let group = ui
                            .data(|d| d.get_temp::<NudgeGroup>(nudge_group_id()))
                            .filter(|group| group.widget == resp.id && group.generation == app.generation && time - group.time <= 0.65);
                        let start = group.map_or(offset, |group| group.start);
                        let changed = record_bend(app, next, &id, start);
                        if changed {
                            ui.data_mut(|d| {
                                d.insert_temp(nudge_group_id(), NudgeGroup { widget: resp.id, generation: app.generation, time, start })
                            });
                        } else {
                            clear_nudges(ui.ctx());
                        }
                        ui.ctx().request_repaint();
                    }
                    Err(error) => app.toast(limit(lang, &error), true),
                }
                break;
            }
        }
    }
}

pub(super) fn panel_clearances(app: &BikeCraftApp, ui: &mut Ui, family: &str) -> bool {
    let chain = family == "chain";
    let drive = plan::selected_side(app, family) == "drive";
    let Some(canvas_plan) = projection(app, ui, chain, drive) else { return false };
    let rows = ui.scope(|ui| {
        for (label, warning) in plan::clearance_labels(
            app.lang(), app.settings.units, &canvas_plan.projection, drive, chain, ClearanceLocation::Panel,
        ) {
            let ink = if warning { app.tokens.warning } else { app.tokens.text_dim };
            ui.add(egui::Label::new(egui::RichText::new(label).size(theme::size::FONT_SMALL).color(ink)).wrap());
        }
    }).response.rect;
    let clip = ui.clip_rect();
    if app.plan_bend_dragging() && (rows.top() < clip.top() || rows.bottom() > clip.bottom()) {
        ui.scroll_to_rect(rows, None);
    }
    true
}

fn projection(app: &BikeCraftApp, ui: &Ui, chain: bool, drive: bool) -> Option<Arc<CanvasPlan>> {
    let key = (app.doc().id, app.generation, chain, drive);
    let id = Id::NULL.with("chainstay-plan");
    if let Some((cached_key, plan)) = ui.ctx().data(|d| d.get_temp::<CachedPlan>(id)) {
        if cached_key == key {
            return plan;
        }
    }
    let result = stay_plane::plan(&app.doc().document, app.engine.resources(), chain, drive).ok().map(|projection| {
        let image = PlanImage::new(&projection.markup, app.engine.svg_options());
        Arc::new(CanvasPlan { projection, image })
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, (key, result.clone())));
    result
}

fn nudge(ui: &Ui) -> Option<f64> {
    ui.input_mut(|input| {
        for (key, step, fine) in
            [(Key::ArrowUp, 0.5, 0.1), (Key::ArrowDown, -0.5, -0.1), (Key::PageUp, 5.0, 5.0), (Key::PageDown, -5.0, -5.0)]
        {
            if input.consume_key(Modifiers::SHIFT, key) {
                return Some(fine);
            }
            if input.consume_key(Modifiers::NONE, key) {
                return Some(step);
            }
        }
        None
    })
}

fn length(lang: crate::i18n::Lang, units: crate::settings::Units, mm: f64) -> String {
    let precision = if units == crate::settings::Units::Inches { 3 } else { 1 };
    format!("{} {}", lang.number(units.show(mm), precision), units.suffix())
}

#[inline(never)]
pub(super) fn commit(app: &mut BikeCraftApp, document: Value, id: &str, from: f64) {
    record_bend(app, document, id, from);
}

fn record_bend(app: &mut BikeCraftApp, document: Value, id: &str, from: f64) -> bool {
    let (member, index) = id.trim_start_matches("bend:").split_once(':').expect("stay bend ID");
    let (family, side) = member.split_once("stay_").expect("stay member ID");
    let index: usize = index.parse().expect("bend index");
    let lang = app.lang();
    let side_label = if plan::independent(app, family) {
        lang.t(if side == "drive" { "plan.driveR" } else { "plan.leftL" })
    } else {
        lang.t("plan.linked")
    };
    let next = crate::engine::geometry(&document)["rear_triangle"]["stays"][format!("{family}_{side}")]["bends"][index]["offset_y_mm"]
        .as_f64()
        .unwrap_or(from);
    let units = app.settings.units;
    let detail = format!("{side_label} B{} · {} → {}", index + 1, length(lang, units, from), length(lang, units, next));
    let ctx = plan::EditContext {
        before_doc: app.doc().document.clone(),
        before_scene: app.doc().drawing.scene.clone(),
        family: if family == "chain" { "chain" } else { "seat" },
        side: if side == "left" { "left" } else { "drive" },
    };
    preview(app, document, detail, plan::EditKind::Other, ctx)
}

fn limit(lang: crate::i18n::Lang, error: &str) -> String {
    let key = match error {
        "Stay bends overlap or leave no tangent length" => "rear.error.bendOverlap",
        "Stay bend radius is too small for its section" => "rear.error.bendRadius",
        "Stay bend has no definable angle" => "rear.error.bendAngle",
        crate::engine::Engine::ZERO_PLAN_OFFSET => "plan.zero",
        "Node no longer exists" => "plan.sideOnly",
        msg if msg.starts_with("Locked geometry fields cannot change: ") => "plan.locked",
        _ => "rear.error.bendDimensions",
    };
    format!("{} · {}", lang.t("plan.limit"), lang.t(key))
}

fn hud(app: &BikeCraftApp, painter: &Painter, free: Rect, pointer: Pos2, offset: f64, rejection: Option<&str>) {
    let units = app.settings.units;
    let lang = app.lang();
    let drag = app.drag.as_ref().expect("bend drag");
    let shift = units.show(offset - drag.start_value);
    let precision = if units == crate::settings::Units::Inches { 3 } else { 2 };
    let offset = format!("{} {} ({})", lang.t("plan.lateral"), length(lang, units, offset), lang.signed_number(shift, precision));
    let tokens = app.tokens;
    let ink = tokens.drawing.frame;
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = (free.width() - 24.0).max(1.0);
    let font = theme::font_semibold(12.0);
    job.append(&offset, 0.0, egui::TextFormat::simple(font.clone(), ink));
    if let Some(error) = rejection {
        job.append(&format!("\n⚠ {}", limit(lang, error)), 0.0, egui::TextFormat::simple(font, tokens.warning));
    }
    let galley = painter.layout_job(job);
    let gap = if painter.ctx().input(|i| i.has_touch_screen()) { 44.0 } else { 28.0 };
    let y = pointer.y - gap - galley.size().y - 12.0;
    let y = if y < free.top() { pointer.y + gap } else { y };
    let max_x = (free.right() - galley.size().x - 16.0).max(free.left());
    let max_y = (free.bottom() - galley.size().y - 12.0).max(free.top());
    let at = pos2((pointer.x + 12.0).clamp(free.left(), max_x), y.clamp(free.top(), max_y));
    let rect = Rect::from_min_size(at, galley.size() + vec2(16.0, 12.0));
    painter.rect_filled(rect, 5.0, tokens.drawing.bg);
    painter.rect_stroke(rect, 5.0, Stroke::new(1.0, ink), egui::StrokeKind::Inside);
    painter.galley(at + vec2(8.0, 6.0), galley, ink);
}

/// Height of the stacked title/mode/clearance/warning banners on a narrow canvas, so the
/// projection can be fitted below them instead of letting the badges overdraw the text.
/// Mirrors the banner texts `show` draws; kept generous so the reserve never under-fits.
fn banner_stack_height(app: &BikeCraftApp, ui: &Ui, free: Rect, title: &str, side: &str, family: &str, projection: &Plan) -> f32 {
    let chain = family == "chain";
    let lang = app.lang();
    let unit = app.settings.units;
    let painter = ui.painter();
    let font = theme::font_semibold(banner_font(free));
    let max_w = banner_wrap(free);
    let side_label = |s: &str| lang.t(if s == "drive" { "plan.driveR" } else { "plan.leftL" });
    let mut texts: Vec<String> = vec![title.to_owned()];
    let mode = if plan::independent(app, family) { "plan.independent" } else { "plan.linked" };
    texts.push(format!("{} · {}", side_label(side), lang.t(mode)));
    for (text, _) in plan::clearance_labels(lang, unit, projection, side == "drive", chain, ClearanceLocation::Canvas) {
        texts.push(text);
    }
    let scene = &app.doc().drawing.scene;
    let role = format!("{family}_{side}");
    let config = &scene["effective_geometry"]["rear_triangle"]["stays"][&role];
    let bends = config["bends"].as_array().cloned().unwrap_or_default();
    let active = app.plan_bend_dragging();
    let pending = !active && app.typed_panel_pending();
    let notice = if plan::locked(scene) {
        Some(lang.t("plan.locked").to_owned())
    } else if let Some(code) = config["catalog_tube"]["code"].as_str() {
        Some(lang.f("plan.catalogue", &[("code", code)]))
    } else if bends.is_empty() {
        Some(lang.t("plan.straight").to_owned())
    } else if pending {
        Some(lang.t("plan.pending").to_owned())
    } else {
        None
    };
    if let Some(n) = notice {
        texts.push(format!("⚠ {n}"));
    } else {
        for (index, bend) in bends.iter().enumerate() {
            let y = bend["offset_y_mm"].as_f64().unwrap_or(0.0);
            let z = plan::vertical_offset(bend["offset_z_mm"].as_f64().unwrap_or(0.0));
            let warning = if y == 0.0 || projection.bend_vertices.get(index).is_none_or(Option::is_none) {
                Some(lang.t("plan.sideOnly").to_owned())
            } else if z != 0.0 {
                Some(lang.f("plan.compound", &[("value", &length(lang, unit, z))]))
            } else {
                None
            };
            if let Some(warning) = warning {
                texts.push(format!("⚠ B{} · {warning}", index + 1));
            }
        }
    }
    let mut h = 8.0_f32;
    for (i, text) in texts.iter().enumerate() {
        let galley = painter.layout(text.clone(), font.clone(), Color32::WHITE, max_w);
        h += galley.size().y + banner_vpad(free);
        h += if i == 0 { 6.0 } else { 4.0 };
    }
    h
}

/// Where a badge may sit on a narrow canvas: inside it, clear of the panels and the status
/// strip, of the texts and of the badges already placed. Wide canvases keep the exact anchor
/// (`active` is false) unless a text is there.
struct BadgeLayout<'a> {
    free: Rect,
    active: bool,
    obstacles: &'a [Rect],
    texts: &'a [Rect],
    placed: &'a mut Vec<Rect>,
}

impl BadgeLayout<'_> {
    /// The clear place that also satisfies `fits` and is nearest to `rect`, recorded; none
    /// when the canvas is full.
    fn settle(&mut self, rect: Rect, fits: impl Fn(Rect) -> bool) -> Option<Rect> {
        let size = rect.size();
        let (min, max) = (self.free.min, (self.free.max - size).max(self.free.min));
        let at = |at: Pos2| Rect::from_min_size(at, size);
        let clear = |p: &Pos2| !self.obstacles.iter().chain(self.placed.iter()).any(|o| o.intersects(at(*p))) && fits(at(*p));
        let want = rect.min.clamp(min, max);
        let steps = |from: f32, to: f32| (0..=((to - from) / 6.0) as usize).map(move |i| from + 6.0 * i as f32);
        let spot = Some(want).filter(clear).or_else(|| {
            let all = steps(min.y, max.y).flat_map(|y| steps(min.x, max.x).map(move |x| pos2(x, y)));
            all.filter(clear).min_by(|a, b| a.distance_sq(want).total_cmp(&b.distance_sq(want)))
        })?;
        self.placed.push(at(spot));
        Some(at(spot))
    }
}

#[allow(clippy::too_many_arguments)]
fn gap_marker(
    ui: &Ui,
    painter: &Painter,
    at: Pos2,
    badge: &str,
    text: &str,
    colors: (Color32, Color32),
    others: &[Pos2],
    layout: &mut BadgeLayout,
) {
    let (ink, bg) = colors;
    let free = layout.free;
    if !free.contains(at) {
        return;
    }
    // The circle stays on the gap, and it and the line keep off every text, or all goes.
    let texts = layout.texts;
    // The boxes of the markers before this one follow the texts in what is placed.
    let boxes = layout.placed.iter().skip(texts.len());
    if texts.iter().chain(boxes).any(|t| t.expand(5.0).contains(at)) {
        return;
    }
    let off_texts = |rect: Rect| {
        // Nor does the box cover another marker's circle.
        if others.iter().any(|other| rect.expand(5.0).contains(*other)) {
            return false;
        }
        let line = rect.center() - at;
        let steps = (line.length() / 2.0).ceil().max(1.0) as usize;
        !(0..=steps).map(|i| at + line * (i as f32 / steps as f32)).any(|p| texts.iter().any(|t| t.expand(1.0).contains(p)))
    };
    let mut end = pos2((at.x + 18.0).min(free.right() - 12.0), (at.y - 18.0).max(free.top() + 12.0));
    let mut rect = Rect::from_center_size(end, vec2(24.0, 24.0));
    if layout.active || !off_texts(rect) || texts.iter().any(|t| t.intersects(rect)) {
        let Some(at) = layout.settle(rect, off_texts) else { return };
        rect = at;
        end = rect.center();
    }
    painter.line_segment([at, end], Stroke::new(1.0, ink.gamma_multiply(0.65)));
    painter.circle(at, 4.0, bg, Stroke::new(1.5, ink));
    painter.rect_filled(rect, 5.0, bg);
    painter.rect_stroke(rect, 5.0, Stroke::new(1.0, ink), egui::StrokeKind::Inside);
    let galley = painter.layout_no_wrap(badge.to_string(), theme::font_semibold(12.0), ink);
    painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
    let response = ui.interact(rect, ui.unique_id().with(("stay-gap", badge)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
}

fn bend_label(painter: &Painter, at: Pos2, label: &str, ink: Color32, bg: Color32, layout: &mut BadgeLayout) {
    let free = layout.free;
    if !free.contains(at) {
        return;
    }
    let galley = painter.layout_no_wrap(label.to_string(), theme::font_semibold(12.0), ink);
    let size = galley.size() + vec2(10.0, 4.0);
    let right = at.x + 9.0;
    let x = if right + size.x <= free.right() { right } else { at.x - 9.0 - size.x };
    let max = (free.max - size).max(free.min);
    let mut rect = Rect::from_min_size(pos2(x, at.y - size.y / 2.0).clamp(free.min, max), size);
    if layout.active {
        let Some(at) = layout.settle(rect, |_| true) else { return };
        rect = at;
    }
    painter.rect_filled(rect, 5.0, bg);
    painter.galley(rect.min + vec2(5.0, 2.0), galley, ink);
}

/// Banner text metrics: compact on a narrow canvas so the wrapped stack stays
/// short enough to leave the projection room above the status strip.
fn banner_font(free: Rect) -> f32 {
    if free.width() < 480.0 { 12.0 } else { 13.0 }
}
fn banner_vpad(free: Rect) -> f32 {
    if free.width() < 480.0 { 6.0 } else { 8.0 }
}
fn banner_wrap(free: Rect) -> f32 {
    (free.width() - if free.width() < 480.0 { 24.0 } else { 36.0 }).max(1.0)
}

/// The plan's texts: each in the first place that is inside the canvas, clear of the cards
/// over it and of the texts before it, and that breaks no word. With no such place it is left
/// out whole, so the texts to keep come first.
struct Texts<'a> {
    painter: Painter,
    free: Rect,
    covered: &'a [Rect],
    placed: Vec<Rect>,
    bg: Color32,
    /// Find the places without painting.
    dry: bool,
}

impl<'a> Texts<'a> {
    fn new(painter: Painter, free: Rect, covered: &'a [Rect], bg: Color32) -> Self {
        Self { painter, free, covered, placed: Vec::new(), bg, dry: false }
    }

    /// A line of the stack on the left, from `y` down.
    fn banner(&mut self, y: f32, text: &str, ink: Color32) -> Option<Rect> {
        let free = self.free;
        self.place(text, ink, banner_font(free), banner_wrap(free), banner_vpad(free), y, false, false)
    }

    /// A side's name on the right, against the top or the bottom edge.
    fn side(&mut self, text: &str, ink: Color32, bottom: bool) -> Option<Rect> {
        let free = self.free;
        let edge = inset(free.height(), 8.0);
        let y = if bottom { free.bottom() - edge } else { free.top() + edge };
        self.place(text, ink, 12.0, (free.width() * 0.4 - 20.0).max(1.0), 8.0, y, bottom, true)
    }

    #[expect(clippy::too_many_arguments)]
    fn place(&mut self, text: &str, ink: Color32, font: f32, wrap: f32, vpad: f32, y: f32, up: bool, right: bool) -> Option<Rect> {
        // Cards keep a margin; a text keeps its own.
        let taken: Vec<Rect> = self.covered.iter().map(|r| r.expand(3.0)).chain(self.placed.iter().copied()).collect();
        let side = inset(self.free.width(), 12.0);
        let (near, far) = (self.free.left() + side, self.free.right() - side);
        // The same margin on both sides.
        let area = Rect::from_x_y_ranges(near..=far, self.free.y_range());
        // Where a text may start, the nearest to the wanted place first.
        let mut ys: Vec<f32> = taken.iter().map(|r| if up { r.top() - 1.0 } else { r.bottom() + 1.0 }).collect();
        ys.retain(|at| if up { *at < y } else { *at > y });
        ys.push(y);
        ys.sort_by(|a, b| if up { b.total_cmp(a) } else { a.total_cmp(b) });
        let mut xs: Vec<f32> = taken.iter().map(|r| if right { r.left() - 1.0 } else { r.right() + 1.0 }).collect();
        xs.retain(|at| *at > near && *at < far);
        xs.push(if right { far } else { near });
        xs.sort_by(|a, b| if right { b.total_cmp(a) } else { a.total_cmp(b) });
        for &y in &ys {
            for &x in &xs {
                // How far it may reach: the other edge, or short of what is beside it.
                let mut ends: Vec<f32> = taken.iter().map(|r| if right { r.right() + 1.0 } else { r.left() - 1.0 }).collect();
                ends.retain(|at| if right { *at < x && *at > near } else { *at > x && *at < far });
                ends.push(if right { near } else { far });
                ends.sort_by(|a, b| if right { a.total_cmp(b) } else { b.total_cmp(a) });
                for end in ends {
                    let room = (end - x).abs() - 14.0;
                    if room < 24.0 {
                        continue;
                    }
                    for (size, wrap) in [(font, wrap.min(room)), (font, room), (11.0, room)] {
                        let galley = self.painter.layout(text.to_owned(), theme::font_semibold(size), ink, wrap);
                        let size = galley.size() + vec2(14.0, vpad);
                        let min = pos2(if right { x - size.x } else { x }, if up { y - size.y } else { y });
                        let rect = Rect::from_min_size(min, size);
                        if area.expand(0.5).contains_rect(rect) && !taken.iter().any(|r| r.intersects(rect)) && whole_words(&galley) {
                            if !self.dry {
                                self.painter.rect_filled(rect, 5.0, self.bg);
                                self.painter.galley(rect.min + vec2(7.0, vpad / 2.0), galley, ink);
                            }
                            self.placed.push(rect);
                            return Some(rect);
                        }
                    }
                }
            }
        }
        None
    }
}

/// A text's distance from the canvas's edge: next to none across a strip.
fn inset(length: f32, wide: f32) -> f32 {
    if length < 110.0 { 2.0 } else { wide }
}

/// No row ends inside a word; a hyphen is a place to break.
fn whole_words(galley: &egui::Galley) -> bool {
    let inside = |c: char| c != ' ' && c != '-';
    galley.rows.windows(2).all(|pair| {
        let (end, start) = (pair[0].glyphs.last(), pair[1].glyphs.first());
        pair[0].ends_with_newline || end.zip(start).is_none_or(|(a, b)| !inside(a.chr) || b.chr == ' ')
    })
}
