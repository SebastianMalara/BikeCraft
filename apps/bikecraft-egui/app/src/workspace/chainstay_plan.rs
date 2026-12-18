//! Project's overhead view uses the same stay projection as the drawing sheet.
//! Online it loads on first use: only `plan_door.rs` may call in here.
use super::{drag_to, finish_drag, handle_size, navigate, start_drag};
use crate::app::{BikeCraftApp, Drag, DragTarget, ViewXf};
use crate::forms::tubi::plan;
use bikecraft_presentation::stay_plane::{self, Plan};
use bikecraft_ui_kit::theme;
use egui::{pos2, vec2, Color32, CursorIcon, Id, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Stroke, Ui};
use serde_json::Value;
use std::sync::Arc;

type CachedPlan = ((u64, u64, bool, bool), Option<Arc<CanvasPlan>>);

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
        let painter = ui.painter().with_clip_rect(free);
        let title = banner(&painter, free, free.top() + 8.0, title, ink, app.tokens.drawing.bg);
        let scene = &app.doc().drawing.scene;
        let unavailable = if scene["effective_geometry"]["chainstay_layout"] == "legacy_yoke" { "plan.yoke" } else { "plan.na" };
        let mut y = title.bottom() + 5.0;
        for text in plan::clearances(lang, app.settings.units, scene, &role) {
            y = banner(&painter, free, y, &text, ink, app.tokens.drawing.bg).bottom() + 4.0;
        }
        warning_banner(app, &painter, free, y, lang.t(unavailable));
        return;
    };
    let projection = &plan.projection;
    let half = projection.half_width as f32 + 22.0;
    let start = projection.axle_x as f32 - 40.0;
    let content = [start, -half, projection.end_x as f32 + 36.0 - start, 2.0 * half];
    if !bend_drag || touch_navigation {
        navigate(app, ui, work, covered, 2);
    }
    let mut fit_area = fit_area;
    if !chain && fit_area.width() < 380.0 {
        // Leave room for the narrow canvas's wrapped clearance and side labels.
        fit_area.min.y += 85.0_f32.min(fit_area.height() * 0.3);
    }
    let xf = *app.doc_mut().plan_view.get_or_insert_with(|| ViewXf::fit(content, fit_area.shrink2(vec2(12.0, 28.0)), work));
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
    let top_side = edge_label(&painter, free, side_label("left"), ink, bg, false);
    edge_label(&painter, free, side_label("drive"), ink, bg, true);
    let mut header = free;
    header.max.x = top_side.left() - 6.0;
    let heading = banner(&painter, header, free.top() + 8.0, title, ink, bg);
    let label = ui.interact(heading, ui.unique_id().with("stay-plan-title"), Sense::hover());
    crate::a11y::heading(ui, &label, title);
    let mut banner_y = heading.bottom() + 5.0;
    let mode = if plan::independent(app, family) { "plan.independent" } else { "plan.linked" };
    let text = format!("{} · {}", side_label(side), lang.t(mode));
    banner_y = banner(&painter, free, banner_y.max(top_side.bottom()), &text, ink, bg).bottom() + 4.0;
    for (text, warn) in plan::clearance_labels(lang, unit, projection, side == "drive", chain) {
        banner_y = banner(&painter, free, banner_y, &text, if warn { warning } else { ink }, bg).bottom() + 2.0;
    }

    let scene = &app.doc().drawing.scene;
    let config = &scene["effective_geometry"]["rear_triangle"]["stays"][&role];
    let bends = config["bends"].as_array().cloned().unwrap_or_default();
    let active = app.plan_bend_dragging();
    let pending = !active && app.panel_pending();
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
    if let Some(notice) = notice {
        warning_banner(app, &painter, free, banner_y, &notice);
        return;
    }
    let mut notices = Vec::new();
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
            notices.push(format!("B{} · {warning}", index + 1));
        }
    }
    for text in notices {
        banner_y = warning_banner(app, &painter, free, banner_y, &text).bottom() + 4.0;
    }

    if touch_navigation {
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
        bend_label(&painter, free, at, index + 1, ink, bg);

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
                        let previous = app.doc().history.current();
                        let changed = record_bend(app, next, &id, start, group.is_some());
                        if changed && app.doc().history.current() >= previous && app.doc().history.can_undo() {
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
    record_bend(app, document, id, from, false);
}

fn record_bend(app: &mut BikeCraftApp, document: Value, id: &str, from: f64, replace: bool) -> bool {
    let (member, index) = id.trim_start_matches("bend:").split_once(':').expect("stay bend ID");
    let (family, side) = member.split_once("stay_").expect("stay member ID");
    let index: usize = index.parse().expect("bend index");
    let lang = app.lang();
    let side_label = if plan::independent(app, family) {
        lang.t(if side == "drive" { "plan.driveR" } else { "plan.leftL" })
    } else {
        lang.t("plan.linked")
    };
    if family == "seat" {
        let detail = format!("{side_label} B{} · {}", index + 1, lang.t("plan.lateral"));
        return app.commit_form_session(document, "seatstays", &detail);
    }

    let next = crate::engine::geometry(&document)["rear_triangle"]["stays"][format!("{family}_{side}")]["bends"][index]["offset_y_mm"]
        .as_f64()
        .unwrap_or(from);
    let units = app.settings.units;
    app.record_step(
        document,
        "node",
        &format!("{side_label} B{} · {} → {}", index + 1, length(lang, units, from), length(lang, units, next)),
        replace,
    )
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

fn bend_label(painter: &Painter, free: Rect, at: Pos2, number: usize, ink: Color32, bg: Color32) {
    if !free.contains(at) {
        return;
    }
    let galley = painter.layout_no_wrap(format!("B{number}"), theme::font_semibold(12.0), ink);
    let size = galley.size() + vec2(10.0, 4.0);
    let right = at.x + 9.0;
    let x = if right + size.x <= free.right() { right } else { at.x - 9.0 - size.x };
    let max = (free.max - size).max(free.min);
    let at = pos2(x, at.y - size.y / 2.0).clamp(free.min, max);
    let rect = Rect::from_min_size(at, size);
    painter.rect_filled(rect, 5.0, bg);
    painter.galley(rect.min + vec2(5.0, 2.0), galley, ink);
}

fn edge_label(painter: &Painter, free: Rect, text: &str, ink: Color32, bg: Color32, bottom: bool) -> Rect {
    let galley = painter.layout(text.to_owned(), theme::font_semibold(12.0), ink, (free.width() * 0.4 - 20.0).max(1.0));
    let size = galley.size() + vec2(14.0, 8.0);
    let y = if bottom { free.bottom() - size.y - 8.0 } else { free.top() + 8.0 };
    let rect = Rect::from_min_size(pos2(free.right() - size.x - 12.0, y), size);
    painter.rect_filled(rect, 5.0, bg);
    painter.galley(rect.min + vec2(7.0, 4.0), galley, ink);
    rect
}

fn warning_banner(app: &BikeCraftApp, painter: &Painter, free: Rect, y: f32, text: &str) -> Rect {
    banner(painter, free, y, &format!("⚠ {text}"), app.tokens.warning, app.tokens.drawing.bg)
}

fn banner(painter: &Painter, free: Rect, y: f32, text: &str, ink: Color32, bg: Color32) -> Rect {
    let galley = painter.layout(text.to_owned(), theme::font_semibold(13.0), ink, (free.width() - 36.0).max(1.0));
    let rect = Rect::from_min_size(pos2(free.left() + 12.0, y), galley.size() + vec2(14.0, 8.0));
    painter.rect_filled(rect, 5.0, bg);
    painter.galley(rect.min + vec2(7.0, 4.0), galley, ink);
    rect
}
