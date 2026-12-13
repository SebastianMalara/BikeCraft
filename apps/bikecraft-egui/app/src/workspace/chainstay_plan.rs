//! Project's overhead view uses the same stay projection as the drawing sheet.
use super::{drag_to, finish_drag, handle_size, navigate, start_drag};
use crate::app::{BikeCraftApp, Drag, DragTarget, ViewXf};
use crate::forms::tubi::plan;
use bikecraft_presentation::stay_plane::{self, Plan};
use bikecraft_ui_kit::theme;
use egui::{pos2, vec2, Align2, Color32, CursorIcon, Id, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Stroke, Ui};
use serde_json::Value;
use std::sync::Arc;

type CachedPlan = ((u64, u64, bool), Option<Arc<CanvasPlan>>);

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

pub(super) fn show(app: &mut BikeCraftApp, ui: &Ui, work: Rect, fit_area: Rect, free: Rect, covered: &[Rect]) {
    let side = plan::selected_side(app);
    let role = format!("chain_{side}");
    let lang = app.lang();
    let title = lang.t("plan.overhead");
    let ink = app.tokens.drawing.frame;
    let touch_navigation = ui.input(|i| {
        i.multi_touch().is_some() || i.events.iter().any(|e| matches!(e, egui::Event::Touch { phase: egui::TouchPhase::Cancel, .. }))
    });
    let (pos, down, space) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.key_down(Key::Space)));
    let bend_drag = matches!(&app.drag, Some(Drag { target: DragTarget::PlanBend { .. }, .. }));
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

    let Some(plan) = projection(app, ui, side == "drive") else {
        let painter = ui.painter().with_clip_rect(free);
        let title = banner(&painter, free, free.top() + 8.0, title, ink, app.tokens.drawing.bg);
        let scene = &app.doc().drawing.scene;
        let unavailable = if scene["effective_geometry"]["chainstay_layout"] == "legacy_yoke" { "plan.yoke" } else { "plan.na" };
        banner(&painter, free, title.bottom() + 5.0, lang.t(unavailable), ink, app.tokens.drawing.bg);
        return;
    };
    let projection = &plan.projection;
    let half = projection.half_width as f32 + 22.0;
    let start = projection.axle_x as f32 - 40.0;
    let content = [start, -half, projection.end_x as f32 + 36.0 - start, 2.0 * half];
    if !bend_drag || touch_navigation {
        navigate(app, ui, work, covered, 2);
    }
    let xf = *app.doc_mut().plan_view.get_or_insert_with(|| ViewXf::fit(content, fit_area.shrink2(vec2(12.0, 28.0)), work));
    let to_screen = |[x, y]: [f32; 2]| work.center() + vec2((x - xf.center[0]) * xf.scale, (y - xf.center[1]) * xf.scale);
    ui.painter().rect_filled(work, 0.0, app.tokens.drawing.bg);
    if let Some(image) = &plan.image {
        image.paint(app, ui, work, xf);
    }
    // Top-down projection uses -Y as drawing Y, keeping the rear axle on the left.
    let painter = ui.painter().with_clip_rect(free);
    let mut banner_y = banner(&painter, free, free.top() + 8.0, title, ink, app.tokens.drawing.bg).bottom() + 5.0;
    let side_label = |side: &str| lang.t(if side == "drive" { "plan.driveR" } else { "plan.leftL" });
    let mode = if plan::independent(app) { "plan.independent" } else { "plan.linked" };
    let text = format!("{} · {}", side_label(side), lang.t(mode));
    banner_y = banner(&painter, free, banner_y, &text, ink, app.tokens.drawing.bg).bottom() + 5.0;
    for (y, side) in [(-half, "left"), (half, "drive")] {
        let at = to_screen([projection.axle_x as f32, y]);
        painter.text(
            at,
            Align2::LEFT_CENTER,
            side_label(side),
            theme::font_semibold(12.0),
            if side == plan::selected_side(app) { app.tokens.accent } else { ink },
        );
    }

    let scene = &app.doc().drawing.scene;
    let config = &scene["effective_geometry"]["rear_triangle"]["stays"][&role];
    let bends = config["bends"].as_array().cloned().unwrap_or_default();
    let active = matches!(&app.drag, Some(Drag { target: DragTarget::PlanBend { .. }, .. }));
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
    let warning = app.tokens.warning;
    let bg = app.tokens.drawing.bg;
    if let Some(notice) = notice {
        banner(&painter, free, banner_y, &notice, warning, bg);
        return;
    }
    let unit = app.settings.units;
    let mut notices = Vec::new();
    for (index, bend) in bends.iter().enumerate() {
        let y = bend["offset_y_mm"].as_f64().unwrap_or(0.0);
        let z = bend["offset_z_mm"].as_f64().unwrap_or(0.0);
        let warning = if y == 0.0 || projection.bend_vertices.get(index).is_none_or(Option::is_none) {
            Some(lang.t("plan.sideOnly").to_owned())
        } else if z != 0.0 {
            Some(lang.f("plan.compound", &[("value", &length(unit, z))]))
        } else {
            None
        };
        if let Some(warning) = warning {
            notices.push(format!("B{} · {warning}", index + 1));
        }
    }
    for text in notices {
        banner_y = banner(&painter, free, banner_y, &text, warning, bg).bottom() + 4.0;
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
        let id = format!("bend:chainstay_{side}:{index}");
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
        painter.text(at + vec2(9.0, 0.0), Align2::LEFT_CENTER, format!("B{}", index + 1), theme::font_semibold(12.0), accent);

        if dragging {
            let live = app.doc().drawing.scene["effective_geometry"]["rear_triangle"]["stays"][&role]["bends"][index]["offset_y_mm"]
                .as_f64()
                .unwrap_or(offset);
            hud(app, &painter, free, pos.unwrap_or(at), live, rejection, &role);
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
                    Ok(next) => commit(app, next, &id, offset),
                    Err(error) => app.toast(limit(lang, &error), true),
                }
                break;
            }
        }
    }
}

fn projection(app: &BikeCraftApp, ui: &Ui, drive: bool) -> Option<Arc<CanvasPlan>> {
    let key = (app.doc().id, app.generation, drive);
    let id = Id::NULL.with("chainstay-plan");
    if let Some((cached_key, plan)) = ui.ctx().data(|d| d.get_temp::<CachedPlan>(id)) {
        if cached_key == key {
            return plan;
        }
    }
    let result = stay_plane::plan(&app.doc().document, app.engine.resources(), true, drive).ok().map(|projection| {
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

fn length(units: crate::settings::Units, mm: f64) -> String {
    let precision = if units == crate::settings::Units::Inches { 3 } else { 1 };
    format!("{:.*} {}", precision, units.show(mm), units.suffix())
}

pub(super) fn commit(app: &mut BikeCraftApp, document: Value, id: &str, from: f64) {
    let (side, index) = id.trim_start_matches("bend:chainstay_").split_once(':').expect("chainstay bend ID");
    let index: usize = index.parse().expect("bend index");
    let next = crate::engine::geometry(&document)["rear_triangle"]["stays"][format!("chain_{side}")]["bends"][index]["offset_y_mm"]
        .as_f64()
        .unwrap_or(from);
    let lang = app.lang();
    let units = app.settings.units;
    let side =
        if plan::independent(app) { lang.t(if side == "drive" { "plan.driveR" } else { "plan.leftL" }) } else { lang.t("plan.linked") };
    app.commit(document, "node", &format!("{side} B{} · {} → {}", index + 1, length(units, from), length(units, next)));
}

fn limit(lang: crate::i18n::Lang, error: &str) -> String {
    let key = match error {
        "Stay bends overlap or leave no tangent length" => "rear.error.bendOverlap",
        "Stay bend radius is too small for its section" => "rear.error.bendRadius",
        "Stay bend has no definable angle" => "rear.error.bendAngle",
        "Node no longer exists" => "plan.sideOnly",
        msg if msg.starts_with("Locked geometry fields cannot change: ") => "plan.locked",
        _ => "rear.error.bendDimensions",
    };
    format!("{} · {}", lang.t("plan.limit"), lang.t(key))
}

fn hud(app: &BikeCraftApp, painter: &Painter, free: Rect, pointer: Pos2, offset: f64, rejection: Option<&str>, role: &str) {
    let units = app.settings.units;
    let lang = app.lang();
    let drag = app.drag.as_ref().expect("bend drag");
    let shift = units.show(offset - drag.start_value);
    let precision = if units == crate::settings::Units::Inches { 3 } else { 2 };
    let offset = format!("{} {} ({shift:+.precision$})", lang.t("plan.lateral"), length(units, offset));
    let gaps = plan::clearance_labels(lang, units, &app.doc().drawing.scene, role);
    let mut text = format!("{offset}\n{}\n{}", gaps[0].0, gaps[1].0);
    if let Some(error) = rejection {
        text.push('\n');
        text.push_str(&format!("⚠ {}", limit(lang, error)));
    }
    let tokens = app.tokens;
    let ink = if rejection.is_some() || gaps.iter().any(|(_, warning)| *warning) { tokens.warning } else { tokens.drawing.frame };
    let galley = painter.layout(text, theme::font_semibold(12.0), ink, (free.width() - 24.0).max(1.0));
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

fn banner(painter: &Painter, free: Rect, y: f32, text: &str, ink: Color32, bg: Color32) -> Rect {
    let galley = painter.layout(text.to_owned(), theme::font_semibold(13.0), ink, (free.width() - 36.0).max(1.0));
    let rect = Rect::from_min_size(pos2(free.left() + 12.0, y), galley.size() + vec2(14.0, 8.0));
    painter.rect_filled(rect, 5.0, bg);
    painter.galley(rect.min + vec2(7.0, 4.0), galley, ink);
    rect
}
