//! The work area: ribbon (built from the command table), floating panels placed by
//! the §3.7 rules, the view of the active workspace with zoom and pan, and the
//! bottom bar.

use bikecraft_ui_kit::history_bar::{self, Chip};
use bikecraft_ui_kit::panels::{self, Edge, ParamsMode, Request, TreeMode};
use bikecraft_ui_kit::ribbon::{self, Ribbon};
use bikecraft_ui_kit::theme::{self, size, Tokens};
use bikecraft_ui_kit::{icons, widgets};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, Id, Rect, Sense, Stroke, StrokeKind, Ui};

use crate::app::{mac, BikeCraftApp, Drag, DragTarget, ViewXf, PRIMARY, ZOOM_STEP};
use crate::commands::{self, WORKSPACES};
use crate::engine::Engine;
use crate::forms::{Behaviour, Kind};
use crate::raster;
use crate::settings::WheelMode;

/// Panel body heights used to size the parameter panel before drawing it.
const SCHEMATIC_HEIGHT: f32 = 120.0;
const ROW_STEP: f32 = 34.0;
/// The reference caption and its ground/frame switch on top of Dimensioni principali.
const REFERENCE_HEIGHT: f32 = 18.0 + size::CONTROL_HEIGHT + 8.0;

pub fn show(app: &mut BikeCraftApp, ui: &mut Ui, area: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    let ws = &WORKSPACES[app.workspace];

    // Ribbon (two levels), from the command table.
    let ribbon_rect = Rect::from_min_size(area.min, vec2(area.width(), ribbon::height()));
    let mac = mac(ui.ctx());
    let workspaces: Vec<ribbon::Workspace> = WORKSPACES
        .iter()
        .enumerate()
        .map(|(i, w)| ribbon::Workspace {
            id: w.id,
            label: lang.t(&format!("ws_{}", w.id)).to_string(),
            icon: w.icon,
            accent: [t.ws_project, t.ws_drawing, t.ws_model][i],
            shortcut: commands::find(&format!("ws{i}")).and_then(|c| c.shortcut).map(|s| s.text(mac)).unwrap_or_default(),
        })
        .collect();
    let tab_ids = commands::tabs(ws.env);
    let tab_index = app.tabs[app.workspace].min(tab_ids.len().saturating_sub(1));
    let tabs: Vec<ribbon::Tab> = tab_ids.iter().map(|id| ribbon::Tab { id, label: lang.t(&format!("tab.{id}")).to_string() }).collect();
    let groups: Vec<ribbon::Group> = commands::groups(ws.env, tab_ids.get(tab_index).copied().unwrap_or(""))
        .into_iter()
        .map(|(gid, cmds)| ribbon::Group {
            label: lang.t(&format!("group.{gid}")).to_string(),
            buttons: cmds
                .into_iter()
                .map(|c| {
                    let label = c.label(lang).to_string();
                    let mut tooltip = label.clone();
                    if let Some(s) = c.shortcut {
                        tooltip = format!("{tooltip} ({})", s.text(mac));
                    }
                    if !c.phase().is_empty() {
                        tooltip = format!("{tooltip} · {} {}", lang.t("phase"), c.phase());
                    }
                    ribbon::Button { id: c.id, label, icon: c.icon, enabled: app.enabled(c.when), tooltip }
                })
                .collect(),
        })
        .collect();
    let r = Ribbon {
        workspaces: &workspaces,
        active_workspace: app.workspace,
        tabs: &tabs,
        active_tab: tab_index,
        groups: &groups,
        more_label: lang.t("more"),
    };
    for action in ribbon::show(ui, &r, ribbon_rect) {
        match action {
            ribbon::Action::Workspace(i) => app.workspace = i,
            ribbon::Action::Tab(i) => app.tabs[app.workspace] = i,
            ribbon::Action::Command(id) => app.run_command(id, &ui.ctx().clone()),
        }
    }

    // The canvas fills the whole work area, between the ribbon and the status bar
    // (§3.7 rule 0). The bottom tables, when open, lie over it like the panels.
    let full_work_h = area.height() - ribbon::height() - history_bar::HEIGHT;
    let open_h = if app.settings.bottom_open { (full_work_h * history_bar::MAX_OPEN_SHARE).min(260.0) } else { 0.0 };
    let bar = Rect::from_min_max(pos2(area.left(), area.bottom() - history_bar::HEIGHT - open_h), area.max);
    let work = Rect::from_min_max(pos2(area.left(), ribbon_rect.bottom()), pos2(area.right(), area.bottom() - history_bar::HEIGHT));
    // Panels stay above the open tables.
    let panel_area = Rect::from_min_max(work.min, pos2(work.right(), bar.top()));

    // Panels (§3.7).
    let prefs = app.prefs();
    let params_content = match app.panel() {
        Some(p) if p.cmd == "primary" => {
            panels::HEADER_HEIGHT
                + 12.0
                + SCHEMATIC_HEIGHT
                + 10.0
                + REFERENCE_HEIGHT
                + PRIMARY.len() as f32 * ROW_STEP
                + 34.0
                + 4.0 * 22.0
                + 20.0
                + panels::FOOTER_HEIGHT
        }
        Some(p) if p.cmd == "dimension" => panels::HEADER_HEIGHT + 10.0 + ROW_STEP + 56.0 + panels::FOOTER_HEIGHT,
        Some(_) => match app.form() {
            Some(form) => panels::HEADER_HEIGHT + 10.0 + form_height(&form) + 12.0 + panels::FOOTER_HEIGHT,
            None => panels::HEADER_HEIGHT + 190.0 + panels::FOOTER_HEIGHT,
        },
        None => 0.0,
    };
    let layout = panels::layout(&Request { work: panel_area, prefs, tree: ws.tree, params_open: app.panel().is_some(), params_content });
    app.probe.layout = Some(layout);
    app.probe.canvas = Some(work);

    // Where Fit view puts the frame: the area the panels leave uncovered, above
    // the view bar. Used only when the view is (re)fitted, never to follow panels.
    let mut fit_area = layout.drawing_area();
    fit_area.max.y -= 34.0;
    let view_bar = Rect::from_center_size(pos2(layout.free.center().x, panel_area.bottom() - 8.0 - 17.0), vec2(150.0, 34.0));
    // What lies over the canvas: the wheel and drags there belong to it, not to the view.
    let mut covered = layout.panels();
    covered.push(bar);
    if ws.id == "progetto" {
        covered.push(view_bar);
    }
    match (ws.id, app.view3d) {
        ("progetto", false) => drawing_view(app, ui, work, fit_area, layout.free, &covered),
        ("progetto", true) | ("3d", _) => {
            paint_gradient(ui, work, t.viewport_top, t.viewport_bottom);
            app.probe.sheet = Some(placeholder(ui, &t, fit_area, "box", lang.t("preview_3d"), lang.t("preview_3d_body")))
        }
        _ => sheet_view(app, ui, work, fit_area, &covered),
    }
    if ws.id == "progetto" {
        view_bar_ui(app, ui, view_bar);
        app.probe.view_bar = Some(view_bar);
    }

    if let Some(tree) = layout.tree {
        tree_panel(app, ui, tree, layout.tree_mode, layout.forced_rail);
    }
    if let Some(p) = layout.params {
        params_panel(app, ui, p, layout.params_mode, layout.params_edge, panel_area);
    }

    bottom_bar(app, ui, bar, open_h);
}

fn paint_gradient(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

fn placeholder(ui: &Ui, t: &Tokens, area: Rect, icon: &str, title: &str, body: &str) -> Rect {
    let card = Rect::from_center_size(area.center(), vec2(area.width().min(420.0), 150.0));
    widgets::paint_card(ui, card, t);
    icons::paint(ui, Rect::from_center_size(pos2(card.center().x, card.top() + 34.0), vec2(30.0, 30.0)), icon, t.accent);
    ui.painter().text(
        pos2(card.center().x, card.top() + 66.0),
        Align2::CENTER_CENTER,
        title,
        theme::font_semibold(size::FONT_SUBTITLE),
        t.text,
    );
    let g = ui.painter().layout(body.to_owned(), theme::font(size::FONT_BODY), t.text_dim, card.width() - 40.0);
    ui.painter().galley(pos2(card.center().x - g.size().x / 2.0, card.top() + 84.0), g, t.text_dim);
    card
}

/// Disegno placeholder: an A3 sheet with a title block and the side view in it, on
/// the desk. The paper keeps its place when panels open (§3.7); Fit view re-centres it.
fn sheet_view(app: &mut BikeCraftApp, ui: &mut Ui, work: Rect, fit_area: Rect, covered: &[Rect]) {
    let t = app.tokens;
    paint_gradient(ui, work, t.viewport_top, t.viewport_bottom);
    const A3: [f32; 4] = [0.0, 0.0, 420.0, 297.0];
    let _ = navigate(app, ui, work, covered, 1);
    let xf = *app.doc_mut().views[1].get_or_insert_with(|| ViewXf::fit(A3, fit_area, work));
    let paper = xf.to_screen(work, A3);
    let d = t.drawing;
    let painter = ui.painter().with_clip_rect(work);
    painter.add(theme::card_shadow(&t).as_shape(paper, CornerRadius::same(2)));
    painter.rect(paper, CornerRadius::same(2), d.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let s = paper.width() / 420.0;
    let frame = paper.shrink(10.0 * s);
    painter.rect_stroke(frame, CornerRadius::ZERO, Stroke::new(1.0, d.frame_muted), StrokeKind::Inside);
    let block = Rect::from_min_max(pos2(frame.right() - 180.0 * s, frame.bottom() - 36.0 * s), frame.max);
    painter.rect_stroke(block, CornerRadius::ZERO, Stroke::new(1.0, d.frame_muted), StrokeKind::Inside);
    painter.text(
        block.left_center() + vec2(6.0 * s, 0.0),
        Align2::LEFT_CENTER,
        app.doc_name(),
        theme::font_semibold((9.0 * s).max(8.0)),
        d.frame,
    );
    let view = Rect::from_min_max(frame.min + vec2(12.0 * s, 12.0 * s), pos2(frame.right() - 12.0 * s, block.top() - 6.0 * s));
    let vb = app.doc().drawing.view_box;
    let sheet = panels::fit_drawing(view, vb[2], vb[3]);
    paint_raster(app, ui, sheet.intersect(work), sheet, vb);
    let note = Rect::from_min_size(pos2(paper.left(), paper.bottom() + 8.0), vec2(paper.width(), 18.0));
    painter.text(note.center_top(), Align2::CENTER_TOP, app.lang().t("sheet_body"), theme::font(size::FONT_CAPTION), t.text_dim);
    app.probe.sheet = Some(paper);
}

/// Does this wheel event come from a mouse wheel (zoom) rather than a trackpad (pan)?
/// macOS reports the source; elsewhere line-based deltas are wheels, and in the browser
/// (always pixels) whole, vertical-only steps of 50 points or more are taken as notches.
fn is_wheel(unit: egui::MouseWheelUnit, delta: egui::Vec2, source: egui::MouseWheelSource) -> bool {
    use egui::{MouseWheelSource as S, MouseWheelUnit as U};
    match source {
        S::Wheel => true,
        S::Trackpad | S::Momentum => false,
        S::Unknown => {
            unit != U::Point || (cfg!(target_family = "wasm") && delta.x == 0.0 && delta.y.abs() >= 50.0 && delta.y.fract() == 0.0)
        }
    }
}

/// Canvas navigation (the view no longer follows the panels, so the user moves it):
/// mouse wheel or pinch zoom around the pointer (⌘/Ctrl + wheel too), two-finger
/// scroll pans, and so does dragging with the middle button or with Space held.
/// `view` is the document view to move: 0 Progetto, 1 Disegno. Over `covered`
/// (panels, view bar, bottom bar) and over any window, menu or popup above the
/// canvas the wheel and drags are left to them.
fn navigate(app: &mut BikeCraftApp, ui: &Ui, work: Rect, covered: &[Rect], view: usize) -> egui::Response {
    let resp = ui.interact(work, Id::NULL.with("canvas"), Sense::click_and_drag());
    let typing = ui.ctx().egui_wants_keyboard_input();
    let space = !typing && ui.input(|i| i.key_down(egui::Key::Space));
    let wheel_zooms = app.settings.wheel == WheelMode::Zoom;
    let hover = ui.input(|i| i.pointer.hover_pos());
    let pointer = hover.unwrap_or(work.center());
    let on_canvas = |p: egui::Pos2| {
        work.contains(p) && !covered.iter().any(|r| r.contains(p)) && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id())
    };
    let free = hover.is_some_and(on_canvas);
    // A drag pans only when it started on the free canvas.
    let from_canvas = ui.input(|i| i.pointer.press_origin()).is_some_and(on_canvas);
    let mut zoom = 1.0f32;
    let mut pan = egui::Vec2::ZERO;
    if free {
        ui.input(|i| {
            // Pinch, and ⌘/Ctrl + wheel (egui folds both into the zoom delta).
            zoom *= i.zoom_delta();
            for e in &i.events {
                let egui::Event::MouseWheel { unit, delta, source, modifiers, .. } = e else { continue };
                if modifiers.command || modifiers.ctrl || modifiers.mac_cmd {
                    continue;
                }
                if wheel_zooms && is_wheel(*unit, *delta, *source) {
                    let notches = match unit {
                        egui::MouseWheelUnit::Line => delta.y,
                        egui::MouseWheelUnit::Page => delta.y * 3.0,
                        egui::MouseWheelUnit::Point => delta.y / 100.0,
                    };
                    zoom *= ZOOM_STEP.powf(notches.clamp(-4.0, 4.0));
                } else {
                    pan += match unit {
                        egui::MouseWheelUnit::Point => *delta,
                        egui::MouseWheelUnit::Line => *delta * 40.0,
                        egui::MouseWheelUnit::Page => *delta * work.height(),
                    };
                }
            }
        });
    }
    let grabbing =
        from_canvas && (resp.dragged_by(egui::PointerButton::Middle) || (space && resp.dragged_by(egui::PointerButton::Primary)));
    if grabbing {
        pan += resp.drag_delta();
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if space && free {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if (zoom - 1.0).abs() < 1e-4 && pan == egui::Vec2::ZERO {
        return resp;
    }
    if let Some(v) = app.doc_mut().views[view].as_mut() {
        if (zoom - 1.0).abs() >= 1e-4 {
            v.zoom_at(work, pointer, zoom);
        }
        if pan != egui::Vec2::ZERO {
            v.pan(pan);
        }
    }
    ui.ctx().request_repaint();
    resp
}

/// Rasterise the drawing so that the drawing box `vb` lands on `target`, painting
/// only the part inside `clip` (a texture of the clipped size, in device pixels).
fn paint_raster(app: &mut BikeCraftApp, ui: &Ui, clip: Rect, target: Rect, vb: [f32; 4]) {
    if clip.width() < 1.0 || clip.height() < 1.0 {
        return;
    }
    let ppp = ui.pixels_per_point();
    let max_side = ui.ctx().input(|i| i.max_texture_side) as f32;
    let px_w = (clip.width() * ppp).round().clamp(1.0, max_side);
    let px_h = (clip.height() * ppp).round().clamp(1.0, max_side);
    // The drawing box of the clipped part.
    let sx = vb[2] / target.width();
    let sy = vb[3] / target.height();
    let shown =
        [vb[0] + (clip.left() - target.left()) * sx, vb[1] + (clip.top() - target.top()) * sy, clip.width() * sx, clip.height() * sy];
    // The core's BB-drop dimension gives way to the standard readings (Studio).
    let hide_legacy = app.settings.readings;
    let key = (app.generation, px_w as u32, px_h as u32, ppp.to_bits(), shown.map(f32::to_bits), hide_legacy);
    if app.raster.key != key {
        if let Some(pm) = raster::render(&app.doc().prepared, shown, px_w as u32, px_h as u32, ppp, &app.tokens.drawing, hide_legacy) {
            let img = egui::ColorImage::from_rgba_premultiplied([px_w as usize, px_h as usize], pm.data());
            match &mut app.raster.texture {
                Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                None => app.raster.texture = Some(ui.ctx().load_texture("drawing", img, egui::TextureOptions::LINEAR)),
            }
        }
        app.raster.key = key;
    }
    if let Some(tex) = &app.raster.texture {
        egui::Image::new((tex.id(), clip.size())).paint_at(ui, clip);
    }
}

/// A drawing node on screen: where its handle is drawn (spread apart from
/// coincident nodes, as Studio does), its true position and radii.
struct Handle {
    id: String,
    at: egui::Pos2,
    origin: egui::Pos2,
    radius: f32,
    drivers: Vec<String>,
}

/// Studio's handle layout (`drawing-handles.js` `mount`): nominal radius 10 mm for
/// datums and 6 mm for joints and member stations, never under 3.5 px; a node
/// that would land on an earlier one moves round it with a leader.
fn handles(app: &BikeCraftApp, to_screen: &dyn Fn([f32; 2]) -> egui::Pos2, scale: f32) -> Vec<Handle> {
    let spacing = (10.0 * scale).max(11.0);
    let mut placed: Vec<egui::Pos2> = Vec::new();
    let mut out = Vec::new();
    for n in &app.doc().drawing.nodes {
        let origin = to_screen(n.xy);
        let mut at = origin;
        let mut k = 0;
        while placed.iter().any(|p| p.distance(at) < spacing) && k < 36 {
            let angle = k as f32 * std::f32::consts::PI / 3.0;
            let distance = (20.0 * scale).max(spacing) * (1.0 + (k / 6) as f32);
            at = origin + vec2(distance * angle.cos(), distance * angle.sin());
            k += 1;
        }
        placed.push(at);
        let nominal = if n.id.contains("joint") || n.id.contains(':') { 6.0 } else { 10.0 };
        out.push(Handle { id: n.id.clone(), at, origin, radius: (nominal * scale).max(4.5), drivers: n.drivers.clone() });
    }
    out
}

fn distance_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() < 1e-6 { 0.0 } else { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) };
    p.distance(a + ab * t)
}

/// The reading a tube's own dimension is shown by, if any.
fn part_reading(part: &str) -> Option<&'static str> {
    match part {
        "top_tube" => Some("top_tube"),
        "seat_tube" => Some("seat_length"),
        "head_tube" => Some("head_length"),
        "chainstay_left" | "chainstay_drive" => Some("chainstay"),
        _ => None,
    }
}

/// A part's name in the interface language (Studio's workshop member labels).
pub fn part_label(lang: crate::i18n::Lang, id: &str) -> String {
    let key = format!("shop.memberLabels.{id}");
    if lang.has(&key) || crate::i18n::Lang::En.has(&key) {
        lang.t(&key).to_string()
    } else {
        id.replace('_', " ")
    }
}

/// A node's dimensions in words, for its tooltip ("Reach / Stack").
fn driver_names(lang: crate::i18n::Lang, drivers: &[String]) -> String {
    drivers
        .iter()
        .map(|d| {
            let key = d.strip_prefix("v/").unwrap_or(d);
            let message = format!("geometry.field.{key}");
            if lang.has(&message) {
                lang.t(&message).to_string()
            } else {
                key.replace('_', " ")
            }
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Progetto: the side drawing on a canvas that fills the work area (grid edge to
/// edge, running on under the panels), with Studio's standard readings, the
/// draggable nodes and the selected tube. The view is fitted into `fit_area` only
/// when it has none yet (§3.7 rule 2). `uncovered`: the part of the canvas no
/// panel covers; the readings are placed there, so a panel never hides one.
fn drawing_view(app: &mut BikeCraftApp, ui: &mut Ui, work: Rect, fit_area: Rect, uncovered: Rect, covered: &[Rect]) {
    let t = app.tokens;
    let d = t.drawing;
    let lang = app.lang();
    let vb = app.doc().drawing.view_box;
    let canvas_resp = navigate(app, ui, work, covered, 0);
    let xf = *app.doc_mut().views[0].get_or_insert_with(|| ViewXf::fit(vb, fit_area, work));
    let sheet = xf.to_screen(work, vb);
    paint_raster(app, ui, work, work, xf.visible(work));
    app.probe.sheet = Some(sheet);
    let scale = xf.scale;
    let origin = sheet.min;
    let to_screen = move |p: [f32; 2]| origin + vec2((p[0] - vb[0]) * scale, (p[1] - vb[1]) * scale);
    let painter = ui.painter().with_clip_rect(work);

    // A drag ends when the button is released, also if its reading found no room
    // on this frame (the labels are placed again as the value changes).
    let released = ui.input(|i| !i.pointer.primary_down());
    if released && app.drag.is_some() {
        finish_drag(app);
    }

    // Tubes on screen, for selection and to keep readings off them.
    let parts: Vec<(String, Vec<egui::Pos2>, f32)> = app
        .doc()
        .drawing
        .parts
        .iter()
        .map(|p| (p.id.clone(), p.points.iter().map(|q| to_screen(*q)).collect(), (p.diameter * scale / 2.0).max(1.0)))
        .collect();
    if let Some(sel) = app.doc().selected.clone() {
        for (_, pts, half) in parts.iter().filter(|(id, _, _)| *id == sel) {
            painter.add(egui::Shape::line(pts.clone(), Stroke::new(half * 2.0 + 4.0, d.selection.gamma_multiply(0.55))));
        }
    }
    app.probe.parts = parts.iter().map(|(id, pts, _)| (id.clone(), pts.clone())).collect();

    // Clicking a tube selects it (and opens its dimension); the empty canvas clears.
    let handles = handles(app, &to_screen, scale);
    if canvas_resp.clicked() {
        if let Some(p) = canvas_resp.interact_pointer_pos() {
            let hit = parts
                .iter()
                .filter_map(|(id, pts, half)| {
                    let dist = pts.windows(2).map(|w| distance_to_segment(p, w[0], w[1])).fold(f32::INFINITY, f32::min);
                    (dist <= half.max(5.0) + 2.0).then_some((dist, id.clone()))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id)| id);
            app.doc_mut().selected = hit.clone();
            if let Some(reading) = hit.as_deref().and_then(part_reading) {
                app.open_reading(reading);
            }
        }
    }

    // Standard readings, placed on the uncovered canvas clear of tubes, nodes and
    // the overlays, then the node handles on top.
    let mut placed = Vec::new();
    let mut unplaced = Vec::new();
    if app.settings.readings {
        let rows: Vec<_> = crate::dims::readings(&app.doc().drawing.scene)
            .into_iter()
            .filter(|r| !app.settings.hidden_readings.iter().any(|h| h == r.id))
            .collect();
        let mut blockers: Vec<Rect> = parts
            .iter()
            .map(|(_, pts, half)| {
                let r = Rect::from_points(pts);
                r.expand(half + 3.0)
            })
            .collect();
        blockers.extend(handles.iter().map(|h| Rect::from_center_size(h.at, egui::Vec2::splat(h.radius * 2.0)).expand(3.0)));
        blockers.extend(covered.iter().copied());
        let canvas = uncovered.intersect(work);
        let font = theme::font_semibold(crate::dims::FONT);
        let width = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), d.dimension).size().x;
        placed = crate::dims::place(&rows, to_screen, canvas, blockers, width, canvas.width() < 600.0);
        unplaced = rows.iter().filter(|r| !placed.iter().any(|p| p.id == r.id)).map(|r| r.id).collect();
    }
    app.probe.readings = placed.iter().map(|p| (p.id, p.rect)).collect();
    app.probe.unplaced = unplaced;
    app.probe.handles = handles.iter().map(|h| Rect::from_center_size(h.at, egui::Vec2::splat(h.radius * 2.0))).collect();

    let active = match &app.drag {
        Some(Drag { target: DragTarget::Reading(id), .. }) => Some(*id),
        _ => None,
    };
    let editing = app.panel().and_then(|p| p.target);
    let mut interactions = Vec::new();
    for p in &placed {
        let resp = ui.interact(p.rect, Id::NULL.with(("reading", p.id)), Sense::click_and_drag());
        let emphasized = resp.hovered() || resp.dragged() || active == Some(p.id) || editing == Some(p.id);
        let line = Stroke::new(if emphasized { 1.5 } else { 1.0 }, d.dimension.gamma_multiply(if emphasized { 1.0 } else { 0.8 }));
        for l in &p.lines {
            painter.add(egui::Shape::line(l.clone(), line));
        }
        interactions.push((p.clone(), resp, emphasized));
    }
    for (p, resp, emphasized) in interactions {
        let editable = Engine::editable(&app.doc().drawing.scene, &app.doc().document, p.id);
        let (fill, ink, border) = if active == Some(p.id) { (d.handle, d.handle_ink, d.handle) } else { (d.bg, d.dimension, d.guide) };
        painter.rect(p.rect, CornerRadius::same(4), fill, Stroke::new(if emphasized { 1.5 } else { 0.65 }, border), StrokeKind::Inside);
        painter.text(p.rect.center(), Align2::CENTER_CENTER, &p.label, theme::font_semibold(crate::dims::FONT), ink);
        let name = lang.t(crate::dims::message(p.id));
        let unit = if crate::dims::is_angle(p.id) { "°".to_string() } else { format!(" {}", app.settings.units.suffix()) };
        let value = format!("{}{unit}", app.value_text(p.id, p.value));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{name} {value}")));
        let hint = if editable { lang.t("reading_hint") } else { lang.t("reading_result") };
        let resp = resp.on_hover_text(format!("{name} {value}\n{hint}"));
        if editable && (resp.hovered() || resp.dragged()) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if resp.clicked() {
            app.open_reading(p.id);
        }
        if editable && resp.drag_started() {
            if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
                start_drag(app, DragTarget::Reading(p.id), o, p.value, [0.0; 2]);
            }
        }
    }

    for h in &handles {
        if h.at != h.origin {
            painter.line_segment([h.origin, h.at], Stroke::new(1.0, d.handle.gamma_multiply(0.7)));
        }
        let hit = Rect::from_center_size(h.at, egui::Vec2::splat((h.radius * 2.0).max(18.0)));
        let resp = ui.interact(hit, Id::NULL.with(("node", h.id.as_str())), Sense::drag());
        let dragging = matches!(&app.drag, Some(Drag { target: DragTarget::Node(id), .. }) if *id == h.id);
        let r = if resp.hovered() || dragging { h.radius + 1.5 } else { h.radius };
        painter.circle(h.at, r, d.handle, Stroke::new(1.5, d.bg));
        let names = driver_names(lang, &h.drivers);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{} · {names}", lang.t("node_move"))));
        let resp = resp.on_hover_text(format!("{names}\n{}", lang.t("node_hint")));
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(if resp.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab });
        }
        if resp.drag_started() {
            if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
                let xy = app.doc().drawing.nodes.iter().find(|n| n.id == h.id).map_or([0.0; 2], |n| n.xy);
                start_drag(app, DragTarget::Node(h.id.clone()), o, 0.0, xy);
            }
        }
    }

    // Follow the pointer: every step solves from the state at the start of the drag.
    if let (Some(pos), false) = (ui.input(|i| i.pointer.latest_pos()), released) {
        drag_to(app, pos, scale);
    }
}

fn start_drag(app: &mut BikeCraftApp, target: DragTarget, start: egui::Pos2, value: f64, xy: [f32; 2]) {
    let d = app.doc();
    app.drag = Some(Drag {
        target,
        start,
        start_value: value,
        start_xy: xy,
        base: d.document.clone(),
        scene: d.drawing.scene.clone(),
        last: None,
        limited: false,
    });
}

/// Move the drag to pointer `pos`: a reading scrubs by 0.5 mm per drawing
/// millimetre of travel (Studio's dimension scrub) or 0.1° per 2 points; a node
/// follows the pointer in drawing units.
fn drag_to(app: &mut BikeCraftApp, pos: egui::Pos2, scale: f32) {
    let Some(drag) = app.drag.as_ref() else { return };
    let delta = pos - drag.start;
    let next = match &drag.target {
        DragTarget::Reading(id) => {
            let step = if crate::dims::is_angle(id) {
                (delta.x as f64 * 0.05 * 10.0).round() / 10.0
            } else {
                ((delta.x / scale.max(1e-3)) as f64 * 2.0).round() / 2.0
            };
            [drag.start_value + step, 0.0]
        }
        DragTarget::Node(_) => {
            [(drag.start_xy[0] + delta.x / scale.max(1e-3)) as f64, (drag.start_xy[1] + delta.y / scale.max(1e-3)) as f64]
        }
    };
    if drag.last == Some(next) || (drag.last.is_none() && delta.length() < 1.0) {
        return;
    }
    let result = match &drag.target {
        DragTarget::Reading(id) => app.engine.set_reading(&drag.base, &drag.scene, id, next[0]),
        DragTarget::Node(id) => app.engine.move_node(&drag.base, &drag.scene, id, next),
    };
    let drag = app.drag.as_mut().expect("drag");
    drag.last = Some(next);
    match result {
        // A value the solver cannot reach keeps the last valid drawing; the user
        // hears about it once, when the drag ends.
        Ok(doc) => {
            app.doc_mut().document = doc;
            app.redraw();
        }
        Err(_) => drag.limited = true,
    }
}

/// End the drag: one undo step for the whole gesture, if anything changed.
fn finish_drag(app: &mut BikeCraftApp) {
    let Some(drag) = app.drag.take() else { return };
    let lang = app.lang();
    if drag.limited {
        app.toast(lang.t("dim_limited"), false);
    }
    let doc = app.doc().document.clone();
    if doc == drag.base {
        return;
    }
    let detail = match &drag.target {
        DragTarget::Reading(id) => {
            let v = app.reading_value(id).unwrap_or(drag.start_value);
            format!("{} {}", crate::dims::code(id), app.value_text(id, v))
        }
        DragTarget::Node(id) => {
            let drivers = app.doc().drawing.nodes.iter().find(|n| n.id == *id).map(|n| n.drivers.clone()).unwrap_or_default();
            driver_names(lang, &drivers)
        }
    };
    let kind = if matches!(drag.target, DragTarget::Node(_)) { "node" } else { "dimension" };
    app.commit(doc, kind, &detail);
}

fn view_bar_ui(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect) {
    let t = app.tokens;
    widgets::paint_card(ui, rect, &t);
    let mut child = ui
        .new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(6.0, 1.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let lang = app.lang();
    child.spacing_mut().item_spacing.x = 4.0;
    // Q92: glance at the frame in 3D without leaving Progetto (placeholder until U4).
    widgets::segmented(
        &mut child,
        Id::NULL.with("view-2d3d"),
        &mut app.view3d,
        &[(false, lang.t("view_2d").into()), (true, lang.t("view_3d").into())],
    );
    // Fit view: the only control that moves the view (§3.7 rule 2).
    let fit = Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), vec2(28.0, 28.0));
    let tip = format!("{} (⌘0)", lang.t("fit_view"));
    let resp = widgets::icon_button_at(ui, fit, "scan", &tip, t.icon, t.hover);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang.t("fit_view")));
    if resp.clicked() {
        app.doc_mut().views = [None; 2];
    }
}

// ----- tree --------------------------------------------------------------------------

fn panel_header(ui: &Ui, t: &Tokens, rect: Rect, icon: &str, title: &str) {
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), panels::HEADER_HEIGHT));
    icons::paint(ui, Rect::from_center_size(pos2(head.left() + 20.0, head.center().y), vec2(16.0, 16.0)), icon, t.accent);
    let clip = Rect::from_min_max(head.min, pos2(head.right() - 64.0, head.bottom()));
    ui.painter().with_clip_rect(clip).text(
        pos2(head.left() + 36.0, head.center().y),
        Align2::LEFT_CENTER,
        title,
        theme::font_semibold(size::FONT_HEADING),
        t.text,
    );
    ui.painter().hline(head.left() + 1.0..=head.right() - 1.0, head.bottom(), Stroke::new(1.0, t.border));
}

fn tree_panel(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, mode: TreeMode, forced: bool) {
    let t = app.tokens;
    let lang = app.lang();
    widgets::paint_card(ui, rect, &t);
    let ws = WORKSPACES[app.workspace].id;
    if mode == TreeMode::Rail {
        let expand = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(32.0, 32.0));
        if widgets::icon_button_at(ui, expand, "chevrons-right", &format!("{} (⌘B)", lang.t("expand")), t.icon, t.hover).clicked() {
            let mut p = app.prefs();
            p.tree_collapsed = false;
            if forced {
                // No room for both: the parameter panel steps back to its header.
                p.params_collapsed = true;
            }
            app.set_prefs(p);
        }
        let items: &[(&str, &str)] = &[("ruler", "geometry"), ("layers", "tubes"), ("cog", "components"), ("pencil-ruler", "dimensions")];
        for (i, (icon, key)) in items.iter().enumerate() {
            let r = Rect::from_min_size(rect.min + vec2(8.0, 52.0 + i as f32 * 38.0), vec2(32.0, 32.0));
            if widgets::icon_button_at(ui, r, icon, lang.t(key), t.icon, t.hover).clicked() && *key == "geometry" && ws == "progetto" {
                app.open_command("primary");
            }
        }
        return;
    }
    let (icon, title) = match ws {
        "progetto" => ("list-tree", lang.t("tree")),
        "disegno" => ("layout-template", lang.t("sheets")),
        _ => ("box", lang.t("bodies")),
    };
    panel_header(ui, &t, rect, icon, title);
    let collapse = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
    if widgets::icon_button_at(ui, collapse, "chevrons-left", &format!("{} (⌘B)", lang.t("collapse")), t.icon, t.hover).clicked() {
        let mut p = app.prefs();
        p.tree_collapsed = true;
        app.set_prefs(p);
    }
    resize_handle(app, ui, rect, true);
    let body = Rect::from_min_max(
        pos2(rect.left() + 6.0, rect.top() + panels::HEADER_HEIGHT + 6.0),
        pos2(rect.right() - 6.0, rect.bottom() - 6.0),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(body);
    egui::ScrollArea::vertical().id_salt("tree-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        match ws {
            "progetto" => project_tree(app, ui, &t),
            "disegno" => {
                tree_group(ui, &t, "layout-template", lang.t("sheet1"), true);
                tree_row(ui, &t, None, lang.t("side_view"), "1:5", false);
                tree_row(ui, &t, None, lang.t("title_block"), "", false);
            }
            _ => {
                tree_group(ui, &t, "box", lang.t("bodies"), true);
                for name in [lang.t("frame"), lang.t("fork"), lang.t("wheels")] {
                    tree_row(ui, &t, None, name, "U4", false);
                }
            }
        }
    });
}

/// The project tree (§3.1): geometry (A–F), the standard readings with their
/// eye toggles, the frame's tubes and the components (U3). Clicking a row opens
/// its panel; clicking a tube selects it on the drawing.
fn project_tree(app: &mut BikeCraftApp, ui: &mut Ui, t: &Tokens) {
    let lang = app.lang();
    let units = app.settings.units;
    tree_group(ui, t, "ruler", lang.t("geometry"), true);
    for (i, f) in PRIMARY.iter().enumerate() {
        let unit = if f.angle { "°".to_string() } else { format!(" {}", units.suffix()) };
        let value = format!("{}{unit}", app.field_text(f));
        if tree_row(ui, t, Some(f.letter), f.label(lang), &value, false).clicked() {
            app.open_command("primary");
            if let Some(p) = app.panel_mut() {
                p.focus = Some(i);
            }
        }
    }

    // Dimensions: one eye for all (Studio's preset toggle), one per reading.
    let on = app.settings.readings;
    let header = tree_group(ui, t, "pencil-ruler", lang.t("dimensions"), true);
    let eye = Rect::from_center_size(pos2(header.right() - 16.0, header.center().y), vec2(24.0, 24.0));
    let tip = lang.t(if on { "readings_hide" } else { "readings_show" });
    if widgets::icon_button_at(ui, eye, if on { "eye" } else { "eye-off" }, tip, t.icon, t.hover).clicked() {
        app.settings.readings = !on;
    }
    let editing = app.panel().and_then(|p| p.target);
    let placed: Vec<&str> = app.probe.readings.iter().map(|(id, _)| *id).collect();
    for row in crate::dims::readings(&app.doc().drawing.scene) {
        let hidden = app.settings.hidden_readings.iter().any(|h| h == row.id);
        let unit = if crate::dims::is_angle(row.id) { "°".to_string() } else { format!(" {}", units.suffix()) };
        let value = format!("{}{unit}", app.value_text(row.id, row.value));
        let resp = tree_row(ui, t, Some(crate::dims::code(row.id)), lang.t(crate::dims::message(row.id)), &value, editing == Some(row.id));
        let eye = Rect::from_center_size(pos2(resp.rect.left() + 12.0, resp.rect.center().y), vec2(20.0, 20.0));
        let shown = on && !hidden;
        let tip = if !shown {
            lang.t("reading_hidden")
        } else if placed.contains(&row.id) {
            lang.t("reading_show")
        } else {
            lang.t("reading_unplaced")
        };
        let toggled = widgets::icon_button_id(
            ui,
            Id::NULL.with(("reading-eye", row.id)),
            eye,
            if shown { "eye" } else { "eye-off" },
            tip,
            t.icon,
            t.hover,
        )
        .clicked();
        if toggled {
            app.toggle_reading(row.id);
        } else if resp.clicked() {
            app.open_reading(row.id);
        }
    }

    tree_group(ui, t, "layers", lang.t("tubes"), true);
    let selected = app.doc().selected.clone();
    let tubes: Vec<(String, Option<f64>)> = app.doc().drawing.parts.iter().map(|p| (p.id.clone(), p.length)).collect();
    for (id, length) in tubes {
        let value = length.map_or(String::new(), |l| format!("{} {}", units.format(l), units.suffix()));
        if tree_row(ui, t, None, &part_label(lang, &id), &value, selected.as_deref() == Some(id.as_str())).clicked() {
            let again = selected.as_deref() == Some(id.as_str());
            app.doc_mut().selected = (!again).then(|| id.clone());
            if let (false, Some(reading)) = (again, part_reading(&id)) {
                app.open_reading(reading);
            }
        }
    }
    tree_group(ui, t, "cog", lang.t("components"), false);
    let phase = format!("{} U3", lang.t("phase"));
    let r = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover()).0;
    ui.painter().text(pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, phase, theme::font(size::FONT_SMALL), t.text_dim);
}

fn tree_group(ui: &mut Ui, t: &Tokens, icon: &str, label: &str, open: bool) -> Rect {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(pos2(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, if open { "▾" } else { "▸" }, theme::font(10.0), t.text_dim);
    icons::paint(ui, Rect::from_center_size(pos2(r.left() + 24.0, r.center().y), vec2(14.0, 14.0)), icon, t.icon);
    ui.painter().text(pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, label, theme::font_semibold(size::FONT_LABEL), t.text);
    r
}

fn tree_row(ui: &mut Ui, t: &Tokens, letter: Option<&str>, label: &str, value: &str, selected: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{label} {value}")));
    if selected {
        ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_SM), t.accent_soft);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_SM), t.hover);
    }
    let mut x = r.left() + 26.0;
    if let Some(l) = letter {
        let w = ui.painter().layout_no_wrap(l.to_owned(), theme::font_semibold(size::FONT_SMALL), t.accent).size().x;
        ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, l, theme::font_semibold(size::FONT_SMALL), t.accent);
        x += w.max(8.0) + 6.0;
    }
    let value_w = ui.painter().layout_no_wrap(value.to_owned(), theme::font_medium(size::FONT_BODY), t.text).size().x;
    let clip = Rect::from_min_max(pos2(x, r.top()), pos2(r.right() - value_w - 12.0, r.bottom()));
    ui.painter().with_clip_rect(clip).text(pos2(x, r.center().y), Align2::LEFT_CENTER, label, theme::font(size::FONT_BODY), t.text);
    ui.painter().text(pos2(r.right() - 6.0, r.center().y), Align2::RIGHT_CENTER, value, theme::font_medium(size::FONT_BODY), t.text_dim);
    resp
}

/// Drag the inner edge of a panel to change its width (kept within its limits).
fn resize_handle(app: &mut BikeCraftApp, ui: &Ui, rect: Rect, tree: bool) {
    let prefs = app.prefs();
    let params_on_right = prefs.params_edge == Edge::Right;
    let inner_left = if tree { params_on_right } else { !params_on_right };
    let x = if inner_left { rect.right() } else { rect.left() };
    let handle = Rect::from_center_size(pos2(x, rect.center().y), vec2(8.0, rect.height() - 24.0));
    let resp = ui.interact(handle, Id::NULL.with(("panel-resize", tree)), Sense::drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        ui.painter().vline(x, handle.y_range(), Stroke::new(2.0, app.tokens.accent.gamma_multiply(0.6)));
    }
    if resp.dragged() {
        let dx = resp.drag_delta().x * if inner_left { 1.0 } else { -1.0 };
        let mut p = prefs;
        if tree {
            p.tree_width = panels::TREE.clamp(p.tree_width + dx);
        } else {
            p.params_width = panels::PARAMS.clamp(p.params_width + dx);
        }
        app.set_prefs(p);
    }
}

// ----- parameter panel -------------------------------------------------------------------

fn params_panel(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, mode: ParamsMode, edge: Edge, work: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    let Some((cmd_id, target)) = app.panel().map(|p| (p.cmd, p.target)) else { return };
    let cmd = commands::find(cmd_id);
    let (title, icon) = match target {
        Some(id) => (lang.t(crate::dims::message(id)), "pencil-ruler"),
        None => (cmd.map_or(cmd_id, |c| c.label(lang)), cmd.map_or("sliders-horizontal", |c| c.icon)),
    };
    widgets::paint_card(ui, rect, &t);
    panel_header(ui, &t, rect, icon, title);

    // Header: drag to dock on the other edge (rule 6), collapse, close.
    let head = Rect::from_min_max(rect.min, pos2(rect.right() - 68.0, rect.top() + panels::HEADER_HEIGHT));
    let drag = ui.interact(head, Id::NULL.with("params-header"), Sense::drag());
    if mode == ParamsMode::Floating || mode == ParamsMode::Collapsed {
        if drag.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if drag.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                let target = panels::dock_edge(work, p.x);
                let ghost_x =
                    if target == Edge::Left { work.left() + panels::EDGE_GAP } else { work.right() - panels::EDGE_GAP - rect.width() };
                let ghost = Rect::from_min_size(pos2(ghost_x, rect.top()), rect.size());
                ui.painter().rect_stroke(ghost, CornerRadius::same(size::RADIUS_LG), Stroke::new(2.0, t.accent), StrokeKind::Inside);
            }
        }
        if drag.drag_stopped() {
            if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                let target = panels::dock_edge(work, p.x);
                if target != edge {
                    let mut prefs = app.prefs();
                    prefs.params_edge = target;
                    app.set_prefs(prefs);
                }
            }
        }
    }
    let collapsed = mode == ParamsMode::Collapsed;
    let cb = Rect::from_min_size(pos2(rect.right() - 66.0, rect.top() + 6.0), vec2(28.0, 28.0));
    if mode != ParamsMode::Sheet
        && widgets::icon_button_at(
            ui,
            cb,
            if collapsed { "chevron-down" } else { "chevron-left" },
            &format!("{} (⌘E)", lang.t(if collapsed { "expand" } else { "collapse" })),
            t.icon,
            t.hover,
        )
        .clicked()
    {
        let mut p = app.prefs();
        p.params_collapsed = !collapsed;
        app.set_prefs(p);
    }
    let xb = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
    if widgets::icon_button_at(ui, xb, "x", lang.t("close"), t.icon, t.hover).clicked() {
        app.close_panel();
        return;
    }
    if collapsed {
        return;
    }
    if mode == ParamsMode::Floating {
        resize_handle(app, ui, rect, false);
    }

    // Footer, always visible.
    let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - panels::FOOTER_HEIGHT), rect.max);
    ui.painter().hline(foot.left() + 1.0..=foot.right() - 1.0, foot.top(), Stroke::new(1.0, t.border));
    let body = Rect::from_min_max(
        pos2(rect.left() + 12.0, rect.top() + panels::HEADER_HEIGHT + 10.0),
        pos2(rect.right() - 12.0, foot.top() - 6.0),
    );
    let is_primary = cmd_id == "primary";
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(body.expand2(vec2(4.0, 0.0)));
    egui::ScrollArea::vertical().id_salt("params-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        if is_primary {
            primary_form(app, ui, mode == ParamsMode::Sheet, body.height());
        } else if let Some(id) = target {
            reading_form(app, ui, id, mode == ParamsMode::Sheet);
        } else if crate::forms::has_form(cmd_id) {
            form_panel(app, ui, mode == ParamsMode::Sheet, body.height());
        } else {
            let phase = cmd.map_or("", |c| c.phase());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} {phase}", lang.t("phase")))
                        .font(theme::font_semibold(size::FONT_SMALL))
                        .color(t.accent)
                        .background_color(t.accent_soft),
                );
            });
            ui.add_space(6.0);
            ui.label(egui::RichText::new(lang.t("stub_body")).size(size::FONT_BODY).color(t.text_dim));
        }
    });
    let mut f = ui.new_child(
        egui::UiBuilder::new().max_rect(foot.shrink2(vec2(12.0, 10.0))).layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    f.spacing_mut().item_spacing.x = 6.0;
    let pending = app.panel_pending();
    if widgets::button(&mut f, lang.t("done"), widgets::Kind::Primary, true).clicked() && app.apply_panel() {
        app.close_panel();
        return;
    }
    if widgets::button(&mut f, lang.t("apply"), widgets::Kind::Secondary, pending).clicked() {
        app.apply_panel();
    }
    if widgets::button(&mut f, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
        app.close_panel();
    }
}

fn primary_form(app: &mut BikeCraftApp, ui: &mut Ui, wide: bool, body_h: f32) {
    let t = app.tokens;
    let lang = app.lang();
    // Studio's reference select: the ground (default) or the frame axes.
    let mut frame = app.reference_frame;
    ui.label(egui::RichText::new(lang.t("geometry.reference.entry")).size(size::FONT_SMALL).color(t.text_dim));
    let options = [(false, lang.t("geometry.reference.ground").to_string()), (true, lang.t("geometry.reference.frame").to_string())];
    widgets::segmented(ui, Id::NULL.with("primary-reference"), &mut frame, &options);
    if frame != app.reference_frame {
        app.set_reference(frame);
    }
    ui.add_space(6.0);
    let body_h = body_h - REFERENCE_HEIGHT;
    // Lettered schematic: clicking a letter focuses its field. When the panel is too
    // short for the schematic and every field, the fields win (the letters stay on them).
    let sch_w = ui.available_width();
    let sch_h = SCHEMATIC_HEIGHT.min(sch_w * 0.55).max(96.0);
    if body_h >= sch_h + 20.0 + PRIMARY.len() as f32 * ROW_STEP {
        let (sch, _) = ui.allocate_exact_size(vec2(sch_w, sch_h), Sense::hover());
        if let Some(i) = schematic(ui, &t, sch) {
            if let Some(p) = app.panel_mut() {
                p.focus = Some(i);
            }
        }
        ui.label(egui::RichText::new(lang.t("letter_hint")).size(size::FONT_SMALL).color(t.text_dim));
        ui.add_space(4.0);
    }
    let focus = app.panel_mut().and_then(|p| p.focus.take());
    let label_w = if wide { 150.0 } else { 120.0f32.min(ui.available_width() * 0.45).max(96.0) };
    let units = app.settings.units;
    let mut commit = false;
    let mut draft = app.panel().map(|p| p.draft.clone()).unwrap_or_default();
    for (i, f) in PRIMARY.iter().enumerate() {
        let id = Id::NULL.with(("primary-field", f.key));
        if focus == Some(i) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let Some(text) = draft.get_mut(i) else { continue };
        let unit = if f.angle { "°" } else { units.suffix() };
        let row = widgets::Row { letter: Some(f.letter), label: f.label(lang), unit, label_width: label_w, invalid: false };
        let out = widgets::number_row(ui, id, row, text);
        if out.committed && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            commit = true;
        }
        ui.add_space(ROW_STEP - size::ROW_HEIGHT);
    }
    if let Some(p) = app.panel_mut() {
        p.draft = draft;
    }
    if commit {
        app.apply_panel();
    }
    if let Some(err) = app.panel().and_then(|p| p.error.clone()) {
        ui.label(egui::RichText::new(err).size(size::FONT_SMALL).color(t.error));
    }
    widgets::section(ui, lang.t("results"));
    let drawing = &app.doc().drawing;
    let m = |k: &str| drawing.metrics.iter().find(|(key, _)| *key == k).map(|(_, v)| *v);
    let len = |v: Option<f64>| v.map_or("—".to_string(), |v| format!("{} {}", units.format(v), units.suffix()));
    let tt = drawing.parts.iter().find(|p| p.id == "top_tube").and_then(|p| p.length);
    widgets::value_row(ui, lang.t("top_tube"), &len(tt), 140.0);
    widgets::value_row(ui, lang.t("wheelbase"), &len(m("wheelbase_mm")), 140.0);
    widgets::value_row(ui, lang.t("trail"), &len(m("trail_mm")), 140.0);
    widgets::value_row(ui, lang.t("bb_height"), &len(m("bb_height_mm")), 140.0);
}

/// The one-field panel a reading opens (clicking it on the drawing or in the tree).
fn reading_form(app: &mut BikeCraftApp, ui: &mut Ui, id: &'static str, wide: bool) {
    let t = app.tokens;
    let lang = app.lang();
    let units = app.settings.units;
    let editable = Engine::editable(&app.doc().drawing.scene, &app.doc().document, id);
    let label_w = if wide { 150.0 } else { 120.0f32.min(ui.available_width() * 0.45).max(96.0) };
    let unit = if crate::dims::is_angle(id) { "°" } else { units.suffix() };
    let field = Id::NULL.with(("reading-field", id));
    if app.panel_mut().and_then(|p| p.focus.take()).is_some() {
        ui.memory_mut(|m| m.request_focus(field));
    }
    let mut draft = app.panel().and_then(|p| p.draft.first().cloned()).unwrap_or_default();
    let row = widgets::Row { letter: None, label: lang.t(crate::dims::message(id)), unit, label_width: label_w, invalid: false };
    let mut commit = false;
    if editable {
        let out = widgets::number_row(ui, field, row, &mut draft);
        commit = out.committed && ui.input(|i| i.key_pressed(egui::Key::Enter));
    } else {
        widgets::value_row(ui, row.label, &format!("{draft} {unit}"), label_w);
    }
    if let Some(p) = app.panel_mut() {
        if let Some(d) = p.draft.first_mut() {
            *d = draft;
        }
    }
    if commit {
        app.apply_panel();
    }
    if let Some(err) = app.panel().and_then(|p| p.error.clone()) {
        ui.label(egui::RichText::new(err).size(size::FONT_SMALL).color(t.error));
    }
    ui.add_space(6.0);
    let hint = if editable { lang.t("reading_hint") } else { lang.t("reading_result") };
    ui.label(egui::RichText::new(hint).size(size::FONT_SMALL).color(t.text_dim));
}

/// What a form row asks for once the frame is drawn (the app is borrowed while drawing).
enum FormEvent {
    Select(String, String),
    Instant(String, String),
    Action(String),
    Apply,
}

/// The body of a [`crate::forms`] panel: the lettered schematic of the real frame
/// (when the form has one), its rows, notes and error.
fn form_panel(app: &mut BikeCraftApp, ui: &mut Ui, wide: bool, body_h: f32) {
    let t = app.tokens;
    let Some(form) = app.form() else { return };
    let mut draft = app.panel().map(|p| p.draft.clone()).unwrap_or_default();
    if draft.len() != form.fields.len() {
        app.reset_draft();
        draft = app.panel().map(|p| p.draft.clone()).unwrap_or_default();
        if draft.len() != form.fields.len() {
            return;
        }
    }
    let units = app.settings.units;
    let label_w = if wide { 150.0 } else { 120.0f32.min(ui.available_width() * 0.45).max(96.0) };
    let mut focus = app.panel_mut().and_then(|p| p.focus.take());
    if form.schematic && body_h > 300.0 {
        let w = ui.available_width();
        let h = SCHEMATIC_HEIGHT.min(w * 0.5).max(96.0);
        let (sch, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        if let Some(i) = form_schematic(ui, &t, sch, &app.doc().drawing.scene, &form) {
            focus = Some(i);
        }
        ui.add_space(4.0);
    }
    // Rows without a letter keep their controls in line with the lettered ones.
    let lettered = form.fields.iter().any(|f| f.letter.is_some());
    let mut events = Vec::new();
    for (i, (f, text)) in form.fields.iter().zip(draft.iter_mut()).enumerate() {
        let label_w = if lettered && f.letter.is_none() { label_w + 24.0 } else { label_w };
        let id = Id::NULL.with(("form-field", &f.key));
        if focus == Some(i) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let letter = f.letter.map(|l| l.to_string());
        ui.add_enabled_ui(f.enabled, |ui| match &f.kind {
            Kind::Heading => widgets::section(ui, &f.label),
            Kind::Info => {
                // A read-only row: the label takes all the room its value leaves.
                let value_w = ui.painter().layout_no_wrap(f.value.clone(), theme::font_medium(size::FONT_LABEL), t.text).size().x;
                let room = (ui.available_width() - value_w - 10.0).max(label_w);
                let label = widgets::elide(ui, &f.label, theme::font(size::FONT_BODY), room);
                widgets::value_row(ui, &label, &f.value, room);
            }
            Kind::Number { unit, .. } => {
                let invalid = !text.trim().is_empty() && crate::forms::parse(units, *unit, text).is_none();
                let row = widgets::Row {
                    letter: letter.as_deref(),
                    label: &f.label,
                    unit: crate::forms::unit_text(units, *unit),
                    label_width: label_w,
                    invalid,
                };
                let out = widgets::number_row(ui, id, row, text);
                if out.committed && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    events.push(FormEvent::Apply);
                }
                ui.add_space(ROW_STEP - size::ROW_HEIGHT);
            }
            Kind::Choice(options) => {
                let mut chosen = text.clone();
                form_row(ui, id, label_w, letter.as_deref(), &f.label, |ui| {
                    let full = options.iter().find(|(v, _)| *v == chosen).map_or(chosen.clone(), |(_, l)| l.clone());
                    // The chosen text is shortened so the box never runs past the panel.
                    let sp = ui.spacing();
                    let room = ui.available_width() - sp.icon_width - sp.icon_spacing - 2.0 * sp.button_padding.x - 2.0;
                    let shown = widgets::elide(ui, &full, egui::TextStyle::Button.resolve(ui.style()), room);
                    let combo = egui::ComboBox::from_id_salt(id).selected_text(shown.clone()).width(ui.available_width() - 2.0);
                    let out = combo.show_ui(ui, |ui| {
                        for (v, l) in options {
                            ui.selectable_value(&mut chosen, v.clone(), l);
                        }
                    });
                    if shown != full {
                        out.response.on_hover_text(full);
                    }
                });
                if chosen != *text {
                    match f.behaviour {
                        Behaviour::Selector => events.push(FormEvent::Select(f.key.clone(), chosen)),
                        Behaviour::Instant => events.push(FormEvent::Instant(f.key.clone(), chosen)),
                        Behaviour::Draft => *text = chosen,
                    }
                }
            }
            Kind::Check => {
                let mut on = text == "true";
                let before = on;
                form_row(ui, id, label_w, letter.as_deref(), &f.label, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.checkbox(&mut on, "");
                    });
                });
                if on != before {
                    let v = on.to_string();
                    match f.behaviour {
                        Behaviour::Draft => *text = v,
                        _ => events.push(FormEvent::Instant(f.key.clone(), v)),
                    }
                }
            }
            Kind::Text => {
                form_row(ui, id, label_w, letter.as_deref(), &f.label, |ui| {
                    ui.add(egui::TextEdit::singleline(text).id(id).desired_width(ui.available_width()));
                });
            }
            Kind::Button => {
                ui.add_space(4.0);
                if widgets::button(ui, &f.label, widgets::Kind::Secondary, f.enabled).clicked() {
                    events.push(FormEvent::Action(f.key.clone()));
                }
                ui.add_space(4.0);
            }
        });
        if let Some(h) = &f.hint {
            ui.label(egui::RichText::new(h).size(size::FONT_SMALL).color(t.text_dim));
            ui.add_space(4.0);
        }
    }
    if let Some(p) = app.panel_mut() {
        p.draft = draft;
    }
    if let Some(err) = app.panel().and_then(|p| p.error.clone()) {
        ui.label(egui::RichText::new(err).size(size::FONT_SMALL).color(t.error));
    }
    for note in &form.notes {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(note).size(size::FONT_SMALL).color(t.text_dim));
    }
    for e in events {
        match e {
            FormEvent::Select(k, v) => app.form_select(&k, v),
            FormEvent::Instant(k, v) => app.form_instant(&k, &v),
            FormEvent::Action(k) => app.form_action(&k),
            FormEvent::Apply => {
                app.apply_panel();
            }
        }
    }
}

/// The height a form panel's body asks for (the panel scrolls past what fits).
fn form_height(form: &crate::forms::Form) -> f32 {
    let mut h = if form.schematic { SCHEMATIC_HEIGHT + 4.0 } else { 0.0 };
    for f in &form.fields {
        h += match f.kind {
            Kind::Heading => 30.0,
            Kind::Info => 22.0,
            Kind::Button => size::CONTROL_HEIGHT + 8.0,
            _ => ROW_STEP,
        };
        if f.hint.is_some() {
            h += 36.0;
        }
    }
    h + form.notes.len() as f32 * 44.0
}

/// A label–control row of the form panels: optional letter, label column, control.
fn form_row(ui: &mut Ui, id: Id, label_w: f32, letter: Option<&str>, label: &str, add: impl FnOnce(&mut Ui)) {
    let t = theme::tokens(ui.ctx());
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW_HEIGHT), Sense::hover());
    let mut x = row.left();
    if let Some(l) = letter {
        let badge = Rect::from_center_size(pos2(x + 9.0, row.center().y), vec2(18.0, 18.0));
        ui.painter().rect_filled(badge, CornerRadius::same(9), t.accent_soft);
        ui.painter().text(badge.center(), Align2::CENTER_CENTER, l, theme::font_semibold(size::FONT_SMALL), t.accent);
        x += 24.0;
    }
    let control_left = (x + label_w + 6.0).min(row.right() - 96.0);
    let label_rect = Rect::from_min_max(pos2(x, row.top()), pos2(control_left - 6.0, row.bottom()));
    let shown = widgets::elide(ui, label, theme::font(size::FONT_LABEL), label_rect.width());
    let resp = ui.interact(label_rect, id.with("label"), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
    if shown != label {
        resp.on_hover_text(label);
    }
    ui.painter().text(label_rect.left_center(), Align2::LEFT_CENTER, shown, theme::font(size::FONT_LABEL), t.text);
    let control = Rect::from_min_max(pos2(control_left, row.top() + 1.0), pos2(row.right(), row.bottom() - 1.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(control).layout(egui::Layout::left_to_right(egui::Align::Center)));
    add(&mut child);
    ui.add_space(ROW_STEP - size::ROW_HEIGHT);
}

/// The panel's schematic of the real frame: ground points of the solved frame,
/// the form's members in the accent and its letters; returns the clicked field.
fn form_schematic(ui: &Ui, t: &Tokens, rect: Rect, scene: &serde_json::Value, form: &crate::forms::Form) -> Option<usize> {
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(size::RADIUS_MD), t.drawing.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let gp = &scene["ground_points"];
    let pt = |k: &str| -> Option<[f32; 2]> { Some([gp[k][0].as_f64()? as f32, gp[k][2].as_f64()? as f32]) };
    let (Some(rear), Some(bb)) = (pt("rear_axle"), pt("bb")) else { return None };
    let front = pt("front_axle");
    let height =
        scene["ground_controls"]["bb_height"].as_f64().or_else(|| scene["metrics"]["bb_height_mm"].as_f64()).unwrap_or(270.0) as f32;
    let radius = (rear[1] + height).clamp(150.0, 450.0);
    // Bounds of the wheels and the frame, fitted with a margin; y up in the model.
    let mut lo = [rear[0] - radius, -height];
    let mut hi = [front.map_or(bb[0], |f| f[0]) + radius, rear[1] + radius];
    for k in ["head_top", "seat_top", "head_bottom"] {
        if let Some(q) = pt(k) {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
    }
    let inner = rect.shrink(10.0);
    let s = (inner.width() / (hi[0] - lo[0])).min(inner.height() / (hi[1] - lo[1]));
    let o = inner.center() - vec2((lo[0] + hi[0]) * 0.5 * s, -(lo[1] + hi[1]) * 0.5 * s);
    let at = |q: [f32; 2]| pos2(o.x + q[0] * s, o.y - q[1] * s);
    let ground = Stroke::new(1.0, t.drawing.dimension);
    p.line_segment([at([lo[0], -height]), at([hi[0], -height])], ground);
    for c in [Some(rear), front].into_iter().flatten() {
        p.circle_stroke(at(c), radius * s, Stroke::new(1.2, t.drawing.wheel));
    }
    let topo = &scene["effective_geometry"]["topology"];
    let mut members = vec![
        ("rear_axle", "bb"),
        ("bb", "seat_top"),
        ("head_top", "head_bottom"),
        ("rear_axle", "seat_stay_joint"),
        ("head_bottom", "fork_crown"),
        ("fork_crown", "front_axle"),
    ];
    if topo["omit_top_tube"] != true {
        members.push(("seat_top", "head_top"));
    }
    if topo["omit_down_tube"] != true {
        members.push(("bb", "head_bottom"));
    }
    for (a, b) in &members {
        if let (Some(qa), Some(qb)) = (pt(a), pt(b)) {
            p.line_segment([at(qa), at(qb)], Stroke::new(2.0, t.drawing.frame));
        }
    }
    for (a, b) in &form.highlight {
        if let (Some(qa), Some(qb)) = (pt(a), pt(b)) {
            p.line_segment([at(qa), at(qb)], Stroke::new(3.2, t.accent));
        }
    }
    let mut placed: Vec<egui::Pos2> = Vec::new();
    let mut clicked = None;
    for (i, f) in form.fields.iter().enumerate() {
        let (Some(letter), Some(anchor)) = (f.letter, f.anchor) else { continue };
        let c = match anchor {
            crate::forms::Anchor::Point(k) => pt(k).map(at),
            crate::forms::Anchor::Between(a, b) => pt(a).zip(pt(b)).map(|(qa, qb)| at([(qa[0] + qb[0]) * 0.5, (qa[1] + qb[1]) * 0.5])),
        };
        let Some(mut c) = c else { continue };
        c.y -= 12.0;
        while placed.iter().any(|q| q.distance(c) < 18.0) {
            c.x += 18.0;
        }
        c = c.clamp(rect.min + vec2(9.0, 9.0), rect.max - vec2(9.0, 9.0));
        placed.push(c);
        let r = Rect::from_center_size(c, vec2(16.0, 16.0));
        let label = letter.to_string();
        let resp = ui.interact(r, Id::NULL.with(("form-letter", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        p.circle_filled(c, 8.0, if resp.hovered() { t.drawing.handle } else { t.accent_soft });
        p.text(
            c,
            Align2::CENTER_CENTER,
            &label,
            theme::font_semibold(10.5),
            if resp.hovered() { t.drawing.handle_ink } else { t.drawing.handle },
        );
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A small lettered side schematic (wheels, frame, A–F); returns the clicked letter's index.
fn schematic(ui: &Ui, t: &Tokens, rect: Rect) -> Option<usize> {
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(size::RADIUS_MD), t.drawing.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);
    // Unit drawing coordinates: 0..100 x 0..55, y down.
    let s = (rect.width() / 100.0).min(rect.height() / 55.0);
    let o = rect.center() - vec2(50.0 * s, 27.5 * s);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    let ink = t.drawing.frame;
    let dim = t.drawing.wheel;
    let w = 1.4;
    let rear = at(18.0, 38.0);
    let front = at(82.0, 38.0);
    let bb = at(42.0, 41.0);
    let seat_top = at(36.0, 14.0);
    let head_top = at(64.0, 13.0);
    let head_bottom = at(66.5, 22.0);
    for c in [rear, front] {
        p.circle_stroke(c, 15.0 * s, Stroke::new(w, dim));
    }
    for (a, b) in [
        (rear, bb),
        (bb, seat_top),
        (seat_top, head_top),
        (head_top, head_bottom),
        (head_bottom, bb),
        (rear, seat_top),
        (head_bottom, front),
    ] {
        p.line_segment([a, b], Stroke::new(w * 1.4, ink));
    }
    // Dimension guides.
    let guide = Stroke::new(1.0, t.drawing.dimension);
    p.line_segment([at(42.0, 8.0), at(64.0, 8.0)], guide); // A reach
    p.line_segment([at(70.0, 13.0), at(70.0, 41.0)], guide); // B stack
    p.line_segment([at(18.0, 47.0), at(42.0, 47.0)], guide); // E chainstay
    p.line_segment([at(46.0, 38.0), at(46.0, 41.0)], guide); // F drop
    let letters = [
        ("A", at(53.0, 5.0)),
        ("B", at(74.0, 27.0)),
        ("C", at(60.0, 21.0)),
        ("D", at(33.0, 25.0)),
        ("E", at(30.0, 51.0)),
        ("F", at(50.0, 39.5)),
    ];
    let mut clicked = None;
    for (i, (l, c)) in letters.iter().enumerate() {
        let r = Rect::from_center_size(*c, vec2(16.0, 16.0));
        let resp = ui.interact(r, Id::NULL.with(("schematic-letter", *l)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *l));
        p.circle_filled(*c, 8.0, if resp.hovered() { t.drawing.handle } else { t.accent_soft });
        p.text(
            *c,
            Align2::CENTER_CENTER,
            *l,
            theme::font_semibold(10.5),
            if resp.hovered() { t.drawing.handle_ink } else { t.drawing.handle },
        );
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

// ----- bottom bar --------------------------------------------------------------------------

fn bottom_bar(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, open_h: f32) {
    let t = app.tokens;
    let lang = app.lang();
    let units = app.settings.units;
    let doc = app.doc();
    let chips: Vec<Chip> = doc
        .history
        .steps()
        .iter()
        .map(|h| {
            let (label, icon) = crate::app::step_label(lang, h);
            Chip { label, icon }
        })
        .collect();
    let m = |k: &str| doc.drawing.metrics.iter().find(|(key, _)| *key == k).map(|(_, v)| *v);
    let mut measures = Vec::new();
    for (k, label) in [("wheelbase_mm", "wheelbase_short"), ("trail_mm", "trail"), ("bb_height_mm", "bb_height_short")] {
        if let Some(v) = m(k) {
            measures.push((lang.t(label).to_string(), format!("{} {}", units.format(v), units.suffix())));
        }
    }
    let (current, warnings) = (doc.history.current(), doc.drawing.warnings.len());
    let bar_rect = Rect::from_min_max(pos2(rect.left(), rect.bottom() - history_bar::HEIGHT), rect.max);
    let bar = history_bar::Bar {
        history_label: lang.t("history"),
        chips: &chips,
        current,
        measures: &measures,
        warnings,
        warnings_label: lang.t("warnings"),
        open: app.settings.bottom_open,
        open_label: lang.t("measures_open"),
    };
    for a in history_bar::show(ui, &bar, bar_rect) {
        match a {
            history_bar::Action::GoTo(i) => app.go_to(i),
            history_bar::Action::ToggleOpen => app.settings.bottom_open = !app.settings.bottom_open,
        }
    }
    if open_h > 0.0 {
        // The measurement tables, over the canvas above the bar (the view does not move).
        let table = Rect::from_min_max(rect.min, pos2(rect.right(), bar_rect.top()));
        ui.painter().add(theme::card_shadow(&t).as_shape(table, CornerRadius::ZERO));
        ui.painter().rect_filled(table, 0.0, t.floating);
        ui.painter().hline(table.x_range(), table.top() + 0.5, Stroke::new(1.0, t.border));
        let mut child = ui.new_child(
            egui::UiBuilder::new().max_rect(table.shrink2(vec2(16.0, 10.0))).layout(egui::Layout::left_to_right(egui::Align::Min)),
        );
        let col_w = (child.available_width() / 2.0 - 12.0).min(420.0);
        child.vertical(|ui| {
            ui.set_width(col_w);
            widgets::section(ui, lang.t("results"));
            for (k, v) in &app.doc().drawing.metrics {
                let angle = k.ends_with("_deg");
                let value = if angle { format!("{v:.1}°") } else { format!("{} {}", units.format(*v), units.suffix()) };
                widgets::value_row(ui, &metric_label(k, lang), &value, col_w * 0.6);
            }
        });
        child.add_space(24.0);
        child.vertical(|ui| {
            ui.set_width(col_w);
            widgets::section(ui, lang.t("warnings"));
            if app.doc().drawing.warnings.is_empty() {
                ui.label(egui::RichText::new(lang.t("no_warnings")).size(size::FONT_BODY).color(t.text_dim));
            }
            for w in &app.doc().drawing.warnings {
                ui.label(egui::RichText::new(format!("• {w}")).size(size::FONT_BODY));
            }
        });
    }
}

fn metric_label(key: &str, lang: crate::i18n::Lang) -> String {
    let k = match key {
        "wheelbase_mm" => "wheelbase",
        "trail_mm" => "trail",
        "bb_height_mm" => "bb_height",
        "stack_mm" => "eff_stack",
        "reach_mm" => "eff_reach",
        "standover_mm" => "standover",
        "effective_head_angle_deg" => "eff_head_angle",
        "effective_seat_angle_deg" => "eff_seat_angle",
        other => return other.to_string(),
    };
    lang.t(k).to_string()
}
