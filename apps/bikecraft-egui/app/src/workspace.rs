//! The work area: ribbon (built from the command table), floating panels placed by
//! the §3.7 rules, the view of the active workspace with zoom and pan, and the
//! bottom bar. The tree (`tree.rs`), the parameter panel (`form_ui.rs`) and the
//! bottom bar (`bottom.rs`) live in their own files.

use bikecraft_ui_kit::history_bar;
use bikecraft_ui_kit::panels::{self, Edge, Request};
use bikecraft_ui_kit::ribbon::{self, Ribbon};
use bikecraft_ui_kit::theme::{self, Tokens, size};
use bikecraft_ui_kit::{icons, widgets};
use egui::{Align2, Color32, CornerRadius, CursorIcon, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::{BikeCraftApp, Drag, DragTarget, ViewXf, ZOOM_STEP, mac};
use crate::commands::{self, WORKSPACES};
use crate::engine::{Drawing, Engine, Node};
use crate::forms::componenti::deferred;
use crate::raster;
use crate::settings::WheelMode;
use bikecraft_presentation::standard_dimensions as sd;

pub(crate) mod card;
pub(crate) mod chainstay_plan;
pub(crate) mod plan_door;
pub(crate) use plan_door::clear_nudges as clear_plan_nudges;

pub fn show(app: &mut BikeCraftApp, ui: &mut Ui, area: Rect, previous_readings: &[(&str, Rect)]) {
    apply_pending_component(app, ui.ctx());
    let t = app.tokens;
    let lang = app.lang();
    let ws = &WORKSPACES[app.workspace];

    // Panels (§3.7).
    let prefs = app.prefs();
    let content = crate::form_ui::panel_content(app);
    // Another workspace's panel (kept for its typed values) stays hidden here.
    let shown = app.panel_shown();
    let params_open = shown && !content.modal;
    let list = app.rail_list_open();
    // Focus goes back where it was before the list, now that it is drawn again.
    if let Some(id) = app.focus_back.take() {
        ui.memory_mut(|m| m.request_focus(id));
    }
    // On a phone on its side an open panel takes the toolbar's height too, and so does a check
    // with its drawing open on a small phone: a whole result must show under the drawing.
    // A list in the panel's place needs that height too.
    let short = if list {
        crate::form_ui::short_screen(ui.ctx())
    } else {
        params_open
            && !(prefs.params_collapsed && !content.wide)
            && (crate::form_ui::short_screen(ui.ctx()) || crate::form_ui::crowded_check(app, ui.ctx()))
    };

    // Ribbon (two levels), from the command table.
    let ribbon_rect = Rect::from_min_size(area.min, vec2(area.width(), if short { 0.0 } else { ribbon::height() }));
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
                .filter(|c| c.shown())
                .map(|c| {
                    let label = c.ribbon_label(lang).to_string();
                    let mut tooltip = c.label(lang).to_string();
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
        // A group whose commands are all hidden shows no empty label.
        .filter(|g| !g.buttons.is_empty())
        .collect();
    let r = Ribbon {
        workspaces: &workspaces,
        active_workspace: app.workspace,
        tabs: &tabs,
        active_tab: tab_index,
        groups: &groups,
        more_label: lang.t("more"),
    };
    let actions = if short { Vec::new() } else { ribbon::show(ui, &r, ribbon_rect) };
    for action in actions {
        match action {
            ribbon::Action::Workspace(i) => app.set_workspace(i),
            ribbon::Action::Tab(i) => app.tabs[app.workspace] = i,
            ribbon::Action::Command(id) => {
                if let Some(opener) = ui.memory(|m| m.focused()) {
                    app.dialog_opener(opener);
                }
                app.run_command(id, ui.ctx());
            }
        }
    }

    // A closed Compatibility/Configura panel asks for focus on its ribbon opener.
    // Persist across frames: DialogFocus::begin can reclaim focus when the modal
    // layer changes, so re-request until the opener has rendered and focus sticks.
    let ribbon_focus = ui.data_mut(|d| d.remove_temp::<Option<(String, u8)>>(egui::Id::NULL.with("focus-ribbon-command"))).flatten();
    if let Some((cmd, frames)) = ribbon_focus {
        ribbon::focus_command(ui, &r, &cmd);
        if frames > 1 {
            ui.data_mut(|d| d.insert_temp(egui::Id::NULL.with("focus-ribbon-command"), Some((cmd, frames - 1))));
        }
        ui.ctx().request_repaint();
    }

    // The canvas fills the whole work area, between the ribbon and the status bar
    // (§3.7 rule 0). The bottom tables, when open, lie over it like the panels.
    // The toolbar's height counts even when a panel takes it: that room is the panel's, not the tables'.
    let full_work_h = area.height() - ribbon::height() - history_bar::HEIGHT;
    let open_h = if app.settings.bottom_open { (full_work_h * history_bar::MAX_OPEN_SHARE - history_bar::HEIGHT).max(0.0) } else { 0.0 };
    let bar = Rect::from_min_max(pos2(area.left(), area.bottom() - history_bar::HEIGHT - open_h), area.max);
    let work = Rect::from_min_max(pos2(area.left(), ribbon_rect.bottom()), pos2(area.right(), area.bottom() - history_bar::HEIGHT));
    // Panels stay above the open tables.
    let panel_area = Rect::from_min_max(work.min, pos2(work.right(), bar.top()));

    let plan = crate::forms::tubi::plan::active(app);
    let special_dirty = app.panel().is_some_and(|p| p.cmd == "special" && app.panel_pending());
    // When the stay plan is active, cap the expanded sheet at the collapsed share so the
    // narrow canvas below keeps enough height for the projection, its banners and badges.
    let mut layout = panels::layout(&Request {
        work: panel_area,
        prefs,
        tree: ws.tree,
        params_open,
        params_wide: content.wide,
        params_content: if special_dirty && panel_area.width() < 500.0 { content.height.max(panel_area.height() * 0.7) } else { content.height },
        params_drawing: content.drawing,
        params_tall: content.tall,
        // The material rows are read with their picker and drawing: on a phone their
        // sheet takes most of the height.
        params_expanded_sheet: special_dirty || app.panel().is_some_and(|p| p.cmd == "material") || crate::form_ui::drawing_expanded(app) && !plan,
        params_check: app.panel().is_some_and(|p| crate::form_ui::is_check_cmd(p.cmd)),
        params_short: short,
        params_beside: content.beside,
        rail_list: list,
        rail_icons: crate::tree::rail_items(app).iter().filter(|i| i.2).count(),
    });
    // The list ends when the window has room for both, or with its project or workspace.
    if !(list && layout.forced_rail) {
        app.drop_rail_list();
    }
    app.forget_stale_opener();
    app.probe.canvas = Some(work);

    // Where Fit view puts the frame: the area the panels leave uncovered, above
    // the view bar. Used only when the view is (re)fitted, never to follow panels.
    let mut fit_area = layout.drawing_area();
    fit_area.max.y -= 34.0;
    // On a low canvas the view bar goes to a corner and the frame is fitted beside it.
    let low = fit_area.height() < 60.0;
    let x = if low { layout.free.right() - 83.0 } else { layout.free.center().x };
    let view_bar = Rect::from_center_size(pos2(x, panel_area.bottom() - 8.0 - 17.0), vec2(150.0, 34.0));
    // A canvas with no room for it has no view bar, nor its keyboard stops.
    let bar_shown = ws.id == "progetto" && layout.free.expand(0.5).contains_rect(view_bar);
    if low && bar_shown {
        fit_area = layout.free.shrink(8.0);
        fit_area.max.x = view_bar.left() - 8.0;
    }
    let session_id = card_session_id(app);
    let opened = app.panel().filter(|_| shown).map_or(0, |p| p.opened);
    let ctx = ui.ctx().clone();
    let (previous, mut fallback, opener) = ctx.data(|d| d.get_temp::<CardSession>(session_id)).unwrap_or_default();
    if opened != previous {
        let focused = app.panel_opener(&ctx).filter(|id| ctx.read_response(*id).is_some_and(|r| r.layer_id.id != card_id(app))).or(opener);
        if opened == 0 {
            if let Some(opener) = opener {
                ctx.memory_mut(|m| m.request_focus(opener));
            }
        }
        fallback = layout.params.zip(layout.default_params).is_some_and(|(card, dock)| {
            card != dock && edited_bounds(app, work, fit_area, previous_readings).is_some_and(|bounds| card.intersects(bounds))
        });
        ctx.data_mut(|d| d.insert_temp(session_id, (opened, fallback, focused)));
    }
    if fallback {
        layout.params = layout.default_params;
    }
    app.probe.layout = Some(layout);
    let asked = ui.data_mut(|d| d.remove_temp::<usize>(Id::NULL.with(TAP_FOCUS)));
    if let (Some(index), Some(panel)) = (asked, app.panel_mut()) {
        panel.focus = Some(index);
        // A tap asks again in full: this is not the form's own second look at the row.
        crate::form_ui::forget_recheck(ui.ctx(), panel.opened);
    }
    // For `panel_header`: the right edge of a parameter card whose header has fewer
    // buttons than usual, and the room they take. A sheet has its close button; a closed
    // card without the move button also has its arrow.
    let header = layout.params.and_then(|r| match layout.params_mode {
        panels::ParamsMode::Sheet => Some((r.right(), 40.0_f32)),
        panels::ParamsMode::Collapsed if layout.forced_sheet || r.width() < card::MOVE_BUTTON_WIDTH => Some((r.right(), 66.0_f32)),
        _ => None,
    });
    ui.data_mut(|d| d.insert_temp(Id::NULL.with("header-room"), header.unwrap_or((f32::NAN, 0.0))));
    // What lies over the canvas: the wheel and drags there belong to it, not to the view.
    let mut covered = layout.panels();
    covered.push(bar);
    // In plan view the bar is the Fit button alone.
    let view_bar = if plan { Rect::from_center_size(view_bar.center(), vec2(48.0, view_bar.height())) } else { view_bar };
    if bar_shown {
        covered.push(view_bar);
    }
    if !plan && matches!(&app.drag, Some(Drag { target: DragTarget::PlanBend { .. }, .. })) {
        app.cancel_drag();
    }
    match (ws.id, app.view3d) {
        ("progetto", false) if plan => plan_door::show(app, ui, work, fit_area, layout.free, &covered),
        ("progetto", false) => drawing_view(app, ui, work, fit_area, layout.free, &covered),
        // The U4 canvases: the 3D view (also Progetto's 2D/3D switch, Q92) and the sheet.
        ("progetto", true) | ("3d", _) => crate::model3d::show(app, ui, work, fit_area, &covered),
        _ => crate::sheet::show(app, ui, work, fit_area, &covered),
    }
    if bar_shown {
        view_bar_ui(app, ui, view_bar, plan);
        app.probe.view_bar = Some(view_bar);
    }

    if let Some(tree) = layout.tree {
        crate::tree::tree_panel(app, ui, tree, layout.tree_mode, layout.forced_rail);
    }
    if let Some(p) = layout.params {
        let hit = if layout.forced_sheet { p } else { p.expand(16.0).intersect(work) };
        let id = card_id(app);
        egui::Area::new(id).order(egui::Order::Middle).fixed_pos(hit.min).default_size(hit.size()).constrain(false).fade_in(false).show(
            ui.ctx(),
            |ui| {
                ui.allocate_exact_size(hit.size(), Sense::hover());
                crate::form_ui::params_panel(app, ui, p, layout.params_mode);
            },
        );
    } else if content.modal && shown {
        crate::form_ui::params_panel(app, ui, panel_area, layout.params_mode);
    }

    let return_focus = session_id.with("add-tube-return-focus");
    if let Some(closed_at) = ctx.data(|d| d.get_temp::<u64>(return_focus)) {
        // A sheet may disappear in a discarded pass, including after keyboard confirmation.
        if ctx.cumulative_frame_nr() == closed_at || ctx.will_discard() || ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            ctx.request_repaint();
        } else {
            ctx.data_mut(|d| d.remove_temp::<u64>(return_focus));
            if app.panel().is_none() {
                ribbon::focus_command(ui, &r, "add_tube");
            }
        }
    }
    crate::bottom::bottom_bar(app, ui, bar, open_h);
    app.probe.bottom_bar = Some(bar);
}

type CardSession = (u64, bool, Option<Id>);

fn card_session_id(app: &BikeCraftApp) -> Id {
    Id::NULL.with(("card-session", app.doc().id))
}

/// Ask for ribbon focus once the pointer release and any card layout pass have finished.
pub(crate) fn close_add_tube(app: &mut BikeCraftApp, ctx: &egui::Context) {
    let return_focus = card_session_id(app).with("add-tube-return-focus");
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(return_focus, frame));
    app.close_panel();
    ctx.request_repaint();
}

fn card_id(app: &BikeCraftApp) -> Id {
    Id::NULL.with(("floating-card", app.doc().id))
}

fn edited_bounds(app: &BikeCraftApp, work: Rect, fit: Rect, readings: &[(&str, Rect)]) -> Option<Rect> {
    let doc = app.doc();
    if let Some((_, rect)) = readings.iter().find(|(id, _)| app.panel().and_then(|p| p.target) == Some(*id)) {
        return Some(*rect);
    }
    let selected = doc.selected.as_deref()?;
    let drawing = &doc.drawing;
    let vb = drawing.view_box;
    let view = doc.views[0].unwrap_or_else(|| ViewXf::fit(vb, fit, work));
    let origin = view.to_screen(work, vb).min;
    let screen = |p: [f32; 2]| origin + vec2(p[0] - vb[0], p[1] - vb[1]) * view.scale;
    if let Some(part) = drawing.parts.iter().find(|part| part.id == selected && !part.points.is_empty()) {
        let bounds = part.points.iter().fold(Rect::NOTHING, |bounds, p| bounds.union(Rect::from_pos(screen(*p))));
        return Some(bounds.expand((part.diameter * view.scale / 2.0).max(4.0)));
    }
    drawing
        .nodes
        .iter()
        .chain(&drawing.component_nodes)
        .find(|node| node.id == selected)
        .map(|node| Rect::from_center_size(screen(node.xy), vec2(24.0, 24.0)))
}

pub(crate) fn paint_gradient(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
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
/// `view` is the document view to move: 0 Project, 1 Drawing, 2 Chainstay plan. Over `covered`
/// (panels, view bar, bottom bar) and over any window, menu or popup above the
/// canvas the wheel and drags are left to them.
pub(crate) fn navigate(app: &mut BikeCraftApp, ui: &Ui, work: Rect, covered: &[Rect], view: usize) -> egui::Response {
    let resp = ui.interact(work, Id::NULL.with("canvas"), Sense::click_and_drag());
    let typing = ui.ctx().text_edit_focused();
    let space = !typing && ui.input(|i| i.key_down(egui::Key::Space));
    let wheel_zooms = app.settings.wheel == WheelMode::Zoom;
    // Two fingers move the view while they zoom it, on every drawing.
    let touch = ui.input(|i| i.multi_touch());
    let hover = touch.map(|m| m.center_pos).or_else(|| ui.input(|i| i.pointer.hover_pos()));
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
            if let Some(touch) = touch {
                pan += touch.translation_delta;
            }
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
    let plan_middle = view == 2 && from_canvas && ui.input(|i| i.pointer.button_down(egui::PointerButton::Middle));
    if grabbing || plan_middle {
        pan += if plan_middle { ui.input(|i| i.pointer.delta()) } else { resp.drag_delta() };
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if space && free {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if (zoom - 1.0).abs() < 1e-4 && pan == egui::Vec2::ZERO {
        return resp;
    }
    let doc = app.doc_mut();
    let camera = if view == 2 { &mut doc.plan_view } else { &mut doc.views[view] };
    if let Some(v) = camera.as_mut() {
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
pub(crate) fn paint_raster(app: &mut BikeCraftApp, ui: &Ui, clip: Rect, target: Rect, vb: [f32; 4]) {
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
    let show_rider = rider_visible(app);
    let rider_key = Id::NULL.with("raster-show-rider");
    let rider_changed = ui.ctx().data_mut(|data| {
        let last = data.get_temp::<bool>(rider_key);
        data.insert_temp(rider_key, show_rider);
        last != Some(show_rider)
    });
    if app.raster.key != key || rider_changed {
        let doc = app.doc();
        let filtered;
        let prepared = if !show_rider && doc.drawing.scene["rider_drawing"]["status"] == "ready" {
            filtered = drawing_without_rider(&doc.drawing);
            filtered.as_slice()
        } else {
            doc.prepared.as_slice()
        };
        if let Some(pm) = raster::render(prepared, shown, px_w as u32, px_h as u32, ppp, &app.tokens.drawing, hide_legacy) {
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

fn rider_visible(app: &BikeCraftApp) -> bool {
    app.settings.flags.get("show_rider").copied().unwrap_or_default()
}

fn drawing_without_rider(drawing: &Drawing) -> Vec<raster::Prepared> {
    // The engine marks the paths of presentation's `draw_rider` groups.
    let mut drawing = drawing.clone();
    drawing.prims.retain(|p| !p.rider);
    raster::prepare(&drawing)
}

/// A drawing node on screen. As in Studio's drawing-handles.js `mount`, nodes
/// that would coincide move around the anchor and keep a leader to it.
/// Shared with the deferred motor envelopes, whose markers stay clear of these.
pub(crate) struct Handle {
    node: Node,
    pub(crate) at: egui::Pos2,
    origin: egui::Pos2,
    pub(crate) radius: f32,
}

pub(crate) fn handles(app: &BikeCraftApp, to_screen: &dyn Fn([f32; 2]) -> egui::Pos2, scale: f32) -> Vec<Handle> {
    let drawing = &app.doc().drawing;
    let mut out: Vec<Handle> = Vec::new();
    for node in drawing.nodes.iter().chain(&drawing.component_nodes) {
        if node.component.as_deref() == Some("rider") && !rider_visible(app) {
            continue;
        }
        // The pair already has two feature markers. A generic accessory
        // handle here would intercept the click and open Bottles.
        if let Some(id) = node.component.as_deref().and_then(|c| c.strip_prefix("accessory:")) {
            if drawing.scene["accessories"]["mounts"].as_array().into_iter().flatten().any(|m| m["id"] == id && m["trunnions"].is_object())
            {
                continue;
            }
        }
        let origin = to_screen(node.xy);
        let mut at = origin;
        let component = node.component.is_some();
        let spacing = (10.0 * scale).max(if component { 22.0 } else { 11.0 });
        let mut k = 0;
        while out.iter().any(|h| h.at.distance(at) < spacing) {
            let angle = k as f32 * std::f32::consts::PI / 3.0;
            let distance = (20.0 * scale).max(spacing) * (1.0 + (k / 6) as f32);
            at = origin + vec2(distance * angle.cos(), distance * angle.sin());
            k += 1;
        }
        let radius = if component {
            4.5
        } else {
            let nominal = if node.id.contains("joint") || node.id.contains(':') { 6.0 } else { 10.0 };
            (nominal * scale).max(4.5)
        };
        out.push(Handle { node: node.clone(), at, origin, radius });
    }
    out
}

fn distance_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() < 1e-6 { 0.0 } else { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) };
    p.distance(a + ab * t)
}

/// The reading a tube's own dimension is shown by, if any.
pub(crate) fn part_reading(part: &str) -> Option<&'static str> {
    match part {
        "top_tube" => Some("top_tube"),
        "seat_tube" => Some("seat_length"),
        "head_tube" => Some("head_length"),
        "chainstay_left" | "chainstay_drive" => Some("chainstay"),
        _ => None,
    }
}

/// A part's name in the interface language (Studio's workshop member labels).
pub fn part_label(lang: crate::i18n::Lang, tubes: &bikecraft_core::FamilyTubes, id: &str) -> String {
    // An added tube, with or without its prefix: the document says whose it is.
    let extra = id.strip_prefix("extra_tube_").or_else(|| tubes.added(id).then_some(id));
    if let Some(extra) = extra {
        return crate::forms::telaio::extra_tube_label(lang, tubes, extra);
    }
    // The Long John column, as the workshop files call it.
    let key = format!("shop.memberLabels.{}", if id == "steering_column" { "steering-column" } else { id });
    if [lang, crate::i18n::Lang::En, crate::i18n::Lang::It].into_iter().any(|l| l.has(&key)) {
        lang.t(&key).to_string()
    } else {
        id.replace('_', " ")
    }
}

/// A node's dimensions in words, for its tooltip ("Reach / Stack").
pub fn node_name(lang: crate::i18n::Lang, tubes: &bikecraft_core::FamilyTubes, node: &Node) -> String {
    if let Some((id, end)) = node.id.strip_prefix("extra:").and_then(|id| id.rsplit_once(':')) {
        let tube = crate::forms::telaio::extra_tube_label(lang, tubes, id);
        let position = lang.t(if end == "start" { "topology.startPosition" } else { "topology.endPosition" });
        return format!("{tube} · {position}");
    }
    node.drivers
        .iter()
        .map(|d| driver_label(lang, tubes, &node.id, d).unwrap_or_else(|| d.replace('_', " ")))
        .collect::<Vec<_>>()
        .join(" / ")
}

pub use crate::forms::telaio::extra_tube_label as extra_tube_name;

/// One dimension behind a drawing node, in words. `None` when no label exists.
pub fn driver_label(lang: crate::i18n::Lang, tubes: &bikecraft_core::FamilyTubes, node: &str, driver: &str) -> Option<String> {
    let short = |m: &str| lang.has(m).then(|| lang.t(m).split(" (").next().unwrap_or_default().to_string());
    let axis = |n: &str| ["X", "Y", "Z"].get(n.parse::<usize>().ok()?).copied();
    let of = |part: String, what: String| Some(format!("{part} · {what}"));
    let joint = || extra_tube_name(lang, tubes, node);
    let path: Vec<&str> = driver.strip_prefix("v/").unwrap_or(driver).split('/').collect();
    match path[..] {
        [field] => short(&format!("geometry.field.{field}")),
        ["longtail", field] => short(&format!("longtail.field.{field}")),
        ["topology", "step_through", "head_offset_mm"] => short("stepThrough.head"),
        ["topology", "step_through", "seat_offset_mm"] => short("stepThrough.seat"),
        ["topology", "joints", _, "host", "fraction"] => of(joint(), short("tube.sectionPosition")?),
        ["topology", "joints", _, "position_mm", n] => of(joint(), axis(n)?.to_string()),
        ["rear_triangle", "dropouts", field] => short(match field {
            "slider_position_mm" => "rear.slider.position",
            "left_reference_y_mm" => "rear.field.leftY",
            "drive_reference_y_mm" => "rear.field.driveY",
            _ => return None,
        }),
        ["rear_triangle", "stays", stay, ref rest @ ..] => {
            let what = match rest {
                ["start_host", "fraction"] => short("tube.sectionPosition")?,
                ["start_offset_mm", n] => format!("{} {}", short("rear.stay.front")?, axis(n)?),
                ["end_offset_mm", n] => format!("{} {}", short("rear.stay.rear")?, axis(n)?),
                ["bends", _, "fraction"] => short("rear.field.bendPosition")?,
                ["bends", _, "offset_y_mm"] => short("rear.field.bendY")?,
                ["bends", _, "offset_z_mm"] => short("rear.field.bendZ")?,
                _ => return None,
            };
            of(short(&format!("rear.part.{stay}"))?, what)
        }
        ["rear_triangle", "bridges", bridge, field] => {
            let what = match field {
                "drive_offset_mm" => "rear.field.driveCorrection",
                "from_dropout_mm" => "rear.field.along",
                "axle_to_center_xz_mm" => "rear.field.axleCenter",
                "axle_to_hole_face_xz_mm" => "rear.field.axleFace",
                "rise_mm" => "rear.field.rise",
                _ => return None,
            };
            of(short(&format!("rear.part.{bridge}"))?, short(what)?)
        }
        ["tube_overrides", tube, "bends", _, "fraction"] => of(part_label(lang, tubes, tube), short("rear.field.bendPosition")?),
        ["tube_overrides", tube, "bends", _, "offset_mm"] => of(part_label(lang, tubes, tube), short("tube.offset")?),
        _ => None,
    }
}

type Selectors = Vec<(&'static str, String)>;

/// Where the number behind a handle is edited.
enum Tap {
    /// A component and the value its handle shows.
    Component(String, String),
    Reading(&'static str),
    /// A panel, the selectors that show the value and its field.
    Field(&'static str, Vec<(String, String)>, String),
    /// No panel has a field for it: the panel of the tube it belongs to, for a finger.
    Tube(String),
}

/// What a tap on a node opens: its component, or the first of its dimensions that
/// an existing panel has a field for. `None` when no panel holds any of them.
fn node_tap(node: &Node) -> Option<Tap> {
    if let Some(id) = &node.component {
        return Some(Tap::Component(id.clone(), node.id.rsplit('/').next().unwrap_or_default().to_owned()));
    }
    let field = node.drivers.iter().find_map(|driver| {
        let key = driver.strip_prefix("v/").unwrap_or(driver);
        if let Some(label) = sd::LABELS.iter().find(|l| l.0 == key) {
            return Some(Tap::Reading(label.0));
        }
        let member = |id: &str| vec![("member".to_owned(), id.to_owned())];
        let (cmd, selectors, field) = match key.split('/').collect::<Vec<_>>()[..] {
            ["seat_stay_drop"] => ("seatstays", Vec::new(), key.to_owned()),
            ["longtail", field] => ("longtail", Vec::new(), field.to_owned()),
            ["rear_triangle", "dropouts", field] => ("rear_triangle", Vec::new(), field.to_owned()),
            ["topology", "step_through", "head_offset_mm"] => ("topology", Vec::new(), "st.head".to_owned()),
            ["topology", "step_through", "seat_offset_mm"] => ("topology", Vec::new(), "st.seat".to_owned()),
            // An extra tube's end node is "extra:<tube>:<end>".
            ["topology", "extra_tubes", _, end, "fraction"] => ("add_tube", member(node.id.split(':').nth(1)?), format!("{end}_fraction")),
            ["tube_overrides", tube, "bends", i, leaf] => ("profile", member(tube), format!("b{i}.{leaf}")),
            ["rear_triangle", "stays", role, "bends", i, leaf] => {
                let (family, side) = role.split_once('_')?;
                let cmd = if family == "chain" { "chainstays" } else { "seatstays" };
                (cmd, vec![("side".to_owned(), side.to_owned())], format!("bend:{i}:{leaf}"))
            }
            _ => return None,
        };
        Some(Tap::Field(cmd, selectors, field))
    });
    field.or_else(|| {
        let tube = match node.id.split(':').collect::<Vec<_>>()[..] {
            ["top_head_joint" | "top_seat_joint"] => "top_tube",
            ["down_head_joint"] => "down_tube",
            ["bend", tube, _] => tube,
            _ => return None,
        };
        Some(Tap::Tube(tube.to_owned()))
    })
}

/// Whether a tap opens a panel with no field for the handle: only a tube's fallback for a finger.
fn no_number(tap: &Tap) -> bool {
    matches!(tap, Tap::Tube(_))
}

fn open_tap(app: &mut BikeCraftApp, ctx: &egui::Context, tap: Tap) {
    // The command a number goes to when the pending-changes question comes first.
    let (cmd, key) = match tap {
        // It keeps its own place in the queue.
        Tap::Component(id, key) => {
            open_component(app, ctx, &id, &key);
            (None, String::new())
        }
        // No field to focus.
        Tap::Tube(member) => return app.open_tube(&member),
        Tap::Reading(id) => {
            app.open_reading(id);
            (app.pending_cmd, String::new())
        }
        Tap::Field(cmd, selectors, field) => {
            app.open_panel_selection(cmd, selectors);
            if app.pending_cmd.is_none() && app.panel().is_some_and(|p| p.cmd == cmd) {
                focus_field(app, &field);
            }
            (Some(cmd), field)
        }
    };
    if app.pending_cmd.is_some() {
        // The open panel stays as it is: the number waits for the answer.
        if let Some(cmd) = cmd {
            wait_for(app, ctx, None, cmd, Vec::new(), key);
        }
        return;
    }
    keep_focus(app, ctx);
    // The second module's rows and drawing still come: wait for them, as a component's number does.
    if module_loading(app) && ctx.data(|d| d.get_temp::<Waiting>(waiting_id()).is_none()) {
        if let Some((opened, cmd)) = app.panel().map(|p| (p.opened, p.cmd)) {
            wait_for(app, ctx, Some(opened), cmd, Vec::new(), String::new());
        }
    }
}

const TAP_FOCUS: &str = "canvas-tap-focus";

/// A tap on the drawing is also a click outside the field that had the focus,
/// and egui takes the focus back at the end of that frame: ask again on the next.
pub(crate) fn keep_focus(app: &BikeCraftApp, ctx: &egui::Context) {
    // A dimension panel has one field, and asks for no focus when it is open already.
    let Some(index) = app.panel().and_then(|p| p.focus.or((p.cmd == "dimension").then_some(0))) else { return };
    ctx.data_mut(|d| d.insert_temp(Id::NULL.with(TAP_FOCUS), index));
    ctx.request_repaint();
}

/// Focus the open panel's field `key`.
pub(crate) fn focus_field(app: &mut BikeCraftApp, key: &str) {
    let Some(index) = app.form().and_then(|f| f.fields.iter().position(|field| field.key == key)) else { return };
    if let Some(panel) = app.panel_mut() {
        panel.focus = Some(index);
    }
}

/// Whether the pointer in use is a finger: a touch says so, a mouse takes it back.
pub(crate) fn finger(ui: &Ui) -> bool {
    let seen = ui.input(|i| {
        if i.any_touches() || i.events.iter().any(|e| matches!(e, egui::Event::Touch { .. })) {
            return Some(true);
        }
        i.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. })).then_some(false)
    });
    let id = Id::NULL.with("canvas-finger");
    ui.data_mut(|d| {
        if let Some(finger) = seen {
            d.insert_temp(id, finger);
        }
        d.get_temp(id).unwrap_or(false)
    })
}

/// A finger dragging empty canvas moves the view.
pub(crate) fn finger_pan(app: &mut BikeCraftApp, ui: &Ui, canvas: &egui::Response, view: usize) {
    let delta = canvas.drag_delta();
    if delta == egui::Vec2::ZERO || !canvas.dragged_by(egui::PointerButton::Primary) || ui.input(|i| i.multi_touch().is_some()) {
        return;
    }
    let doc = app.doc_mut();
    let camera = if view == 2 { &mut doc.plan_view } else { &mut doc.views[view] };
    if let Some(v) = camera.as_mut() {
        v.pan(delta);
    }
    ui.ctx().request_repaint();
}

/// How far from a target's centre a finger still means it.
const REACH: f32 = 12.0;

/// What a finger can mean.
#[derive(Clone, Copy)]
enum Aim {
    Node(usize),
    Reading(usize),
}

/// The nearest handle or label within reach of `p`: at least [`REACH`] from its
/// centre in every direction where nothing nearer exists. Only the area that
/// answers grows; nothing is drawn differently. `handles` are (index, centre,
/// drawn radius, idle): an idle handle answers only where nothing else is in reach.
fn aim(p: egui::Pos2, handles: &[(usize, egui::Pos2, f32, bool)], labels: &[Rect]) -> Option<Aim> {
    let nodes = handles.iter().filter_map(|&(i, at, radius, idle)| {
        let reach = radius.max(REACH);
        let d = p - at;
        (d.x.abs() <= reach && d.y.abs() <= reach).then(|| (idle, (d.length() - radius).max(0.0), d.length(), Aim::Node(i)))
    });
    let readings = labels.iter().enumerate().filter_map(|(i, r)| {
        let area = Rect::from_center_size(r.center(), r.size().max(egui::Vec2::splat(2.0 * REACH)));
        area.contains(p).then(|| (false, r.distance_to_pos(p), r.center().distance(p), Aim::Reading(i)))
    });
    nodes.chain(readings).min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2))).map(|(.., aim)| aim)
}

/// The selector keys match the Componenti and drivetrain tree rows.
fn component_panel(id: &str) -> Option<(&'static str, Selectors)> {
    let (kind, instance) = id.split_once(':').unwrap_or((id, ""));
    let (cmd, selectors): (_, &[(&str, &str)]) = match kind {
        "fork" => ("fork", &[]),
        "headset" => ("headset", &[]),
        "stem" => ("stem", &[]),
        "handlebar" => ("handlebar", &[]),
        "saddle" => ("saddle", &[]),
        "post" => ("seatpost", &[]),
        "wheel.front" => ("wheels", &[("side", "front")]),
        "wheel.rear" => ("wheels", &[("side", "rear")]),
        "brake" => ("brakes", &[("side", instance)]),
        "fender" => ("fenders", &[("side", instance)]),
        "accessory" => ("bottles", &[("mount", instance)]),
        "rack" => ("rack", &[]),
        "pump" => ("pump", &[]),
        "frame_bag" | "rack_load" | "pannier_left" | "pannier_right" => ("bags", &[("cargo", kind)]),
        "guide" | "route" => {
            let item = if kind == "guide" { format!("g:{instance}") } else { format!("r:{instance}") };
            return Some(("routing", vec![("view", "lines".into()), ("item", item)]));
        }
        "bucket" => ("long_john", &[]),
        "crankset" => ("cranks", &[]),
        "chain" => ("chain", &[]),
        "pedals" => ("pedals", &[]),
        "chainring" => ("chainrings", &[("part", "chainrings"), ("row", instance)]),
        "cassette" => ("chainrings", &[("part", "cassette"), ("row", instance)]),
        "front-derailleur" => ("derailleurs", &[("side", "front_derailleur")]),
        "rear-derailleur" => ("derailleurs", &[("side", "rear_derailleur")]),
        "rider" => ("posture", &[]),
        "shoe_left" => ("shoes", &[("side", "left")]),
        "shoe_right" => ("shoes", &[("side", "right")]),
        _ => return None,
    };
    Some((cmd, selectors.iter().map(|(key, value)| (*key, (*value).to_owned())).collect()))
}

pub(crate) fn component_name(lang: crate::i18n::Lang, tubes: &bikecraft_core::FamilyTubes, document: &serde_json::Value, id: &str) -> String {
    // Studio's component-inspector.js `componentName`.
    let (kind, instance) = id.split_once(':').unwrap_or((id, ""));
    let label = match kind {
        // A stop, clip or port is called what the pickers call it.
        "guide" => return crate::forms::record_names::guide(lang, tubes, document, instance),
        "route" => "cables.route.title",
        "accessory" => "attachment.title",
        "chainring" => "drive.ring",
        "cassette" => "drive.cog",
        "frame_bag" => "cargo.bag.title",
        "rack_load" => "cargo.load.title",
        "pannier_left" => "cargo.pannier.left",
        "pannier_right" => "cargo.pannier.right",
        "rider" => "rider.title",
        "bucket" => "vista_cargoBox",
        "shoe_left" => "drive.leftShoe",
        "shoe_right" => "drive.rightShoe",
        "wheel.front" => "drawingLayers.part.front-wheel",
        "wheel.rear" => "drawingLayers.part.rear-wheel",
        "post" => "drawingLayers.part.seatpost",
        "brake" | "fender" => return lang.t(&format!("drawingLayers.part.{instance}-{kind}")).to_owned(),
        _ => {
            let key = format!("drawingLayers.part.{id}");
            return if lang.has(&key) { lang.t(&key).to_owned() } else { id.to_owned() };
        }
    };
    match kind {
        "chainring" | "cassette" => format!("{} {}", lang.t(label), instance.parse::<usize>().unwrap_or_default() + 1),
        "route" | "accessory" => {
            use crate::forms::record_names::Of;
            let of = if kind == "route" { Of::Route } else { Of::Mount };
            crate::forms::record_names::titled(lang, document, label, of, instance)
        }
        _ => lang.t(label).to_owned(),
    }
}

/// A component's field as its own panel names it. `None` when no label exists.
pub fn component_field_label(lang: crate::i18n::Lang, id: &str, key: &str) -> Option<String> {
    use crate::forms::{componenti, trasmissione};

    let part = id.split(':').next().unwrap_or(id);
    let prefix = match part {
        "headset" if key.ends_with("_mm") => "front",
        "fork" | "headset" => "geometry.field",
        "stem" | "handlebar" => "front",
        "saddle" | "post" => "seat",
        "chainring" | "cassette" | "crankset" | "chain" | "pedals" => "drive",
        "wheel.front" | "wheel.rear" if key.ends_with("_mm") => "wheel",
        _ => "geometry.field",
    };
    let labels = match part {
        "fender" => componenti::FENDER,
        "rack" => componenti::RACK,
        "pump" => componenti::PUMP,
        "accessory" => componenti::BOTTLE,
        "frame_bag" => &[("width_mm", "cargo.field.width"), ("offset_x_mm", "cargo.field.forward"), ("offset_z_mm", "cargo.bag.up")],
        "rack_load" | "pannier_left" | "pannier_right" => {
            &[("width_mm", "cargo.field.width"), ("length_mm", "cargo.field.length"), ("height_mm", "cargo.field.height")]
        }
        "brake" => &[
            ("mount_radius_mm", "brake.mountRadius"),
            ("pad_drop_mm", "brake.padDrop"),
            ("rotor_diameter_mm", "brake.rotorDiameter"),
            ("rotor_thickness_mm", "brake.rotorThickness"),
            ("caliper_angle_deg", "brake.caliperAngle"),
        ],
        "guide" => {
            &[("distance_mm", "cables.guide.distance"), ("length_mm", "cables.guide.length"), ("stand_off_mm", "cables.guide.standoff")]
        }
        "route" => &[("diameter_mm", "cables.route.diameter"), ("bend_radius_mm", "cables.route.radius")],
        "rider" => &[("torso_deg", "rider.torso"), ("torso_mm", "riderProfile.field.torso_mm"), ("hip_z_mm", "body.hip_height")],
        "shoe_left" | "shoe_right" => &[("length_mm", "shoe.length"), ("width_mm", "shoe.width"), ("fore_aft_mm", "p4.shoeDistance")],
        _ => &[],
    };
    let shift = match part {
        "front-derailleur" => trasmissione::FRONT,
        "rear-derailleur" => trasmissione::REAR,
        _ => &[],
    };
    let label = format!("{prefix}.{key}");
    let library = format!("library.field.{key}");
    // A Long John's fork, front wheel and box: the names its panel uses.
    let long_john = format!("special.bakfiets.{key}");
    let message = labels
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, label)| *label)
        .or_else(|| shift.iter().find(|(k, ..)| *k == key).map(|(_, label, ..)| *label))
        .into_iter()
        .chain([label.as_str(), library.as_str(), long_john.as_str()])
        .find(|label| lang.has(label));
    message.map(|label| crate::forms::clean(lang.t(label)))
}

fn component_tooltip(app: &BikeCraftApp, name: &str, id: &str, key: &str) -> String {
    let lang = app.lang();
    let rows = &app.doc().drawing.scene["editable_parts"][id]["primary"];
    let value = rows.as_array().and_then(|rows| rows.iter().find(|row| row["key"] == key)).and_then(|row| row["value"].as_f64());
    let Some(value) = value else { return name.to_owned() };
    let value = if key == "teeth" {
        lang.number(value, 0)
    } else if key.ends_with("_deg") {
        format!("{}°", lang.number(value, 2))
    } else {
        let units = app.settings.units;
        let digits = if key == "chain_pitch_mm" { 2 } else { units.decimals() };
        format!("{} {}", lang.number(units.show(value), digits), units.suffix())
    };
    // Without a name (none, or its language still loading), no raw key.
    match component_field_label(lang, id, key) {
        Some(field) => format!("{name} · {field} · {value}"),
        None => format!("{name} · {value}"),
    }
}

/// A tapped number that cannot be shown yet.
#[derive(Clone)]
struct Waiting {
    doc: u64,
    /// The panel it was opened in (its opening number); `None` while the
    /// pending-changes question still stands before the panel.
    panel: Option<u64>,
    cmd: &'static str,
    selectors: Selectors,
    /// Empty when the panel already knows its field.
    key: String,
}

fn waiting_id() -> Id {
    Id::NULL.with("drawing-pending-component")
}

fn wait_for(app: &BikeCraftApp, ctx: &egui::Context, panel: Option<u64>, cmd: &'static str, selectors: Selectors, key: String) {
    let waiting = Waiting { doc: app.doc().id, panel, cmd, selectors, key };
    ctx.data_mut(|d| d.insert_temp(waiting_id(), waiting));
}

/// The pending-changes question was cancelled: what was asked for is not wanted any more.
pub(crate) fn drop_waiting(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Waiting>(waiting_id()));
}

/// The web draws some rows of a panel only once the second module is here.
fn module_loading(app: &BikeCraftApp) -> bool {
    deferred::status_for(app.lang()) == deferred::Status::Loading
}

fn apply_pending_component(app: &mut BikeCraftApp, ctx: &egui::Context) {
    // Asking for the module's state starts its download: only while a number waits.
    let Some(waiting) = ctx.data(|d| d.get_temp::<Waiting>(waiting_id())) else { return };
    // Whoever went on in the opened panel stays where they are.
    if waiting.panel.is_some() && ctx.input(|i| i.events.iter().any(acts)) {
        return drop_waiting(ctx);
    }
    if app.pending_cmd.is_some() || waiting.panel.is_some() && module_loading(app) {
        return;
    }
    drop_waiting(ctx);
    // Another project or another panel is left as it is.
    let Some(opened) = app.panel().filter(|p| app.doc().id == waiting.doc && p.cmd == waiting.cmd).map(|p| p.opened) else { return };
    match waiting.panel {
        Some(panel) if panel != opened => return,
        Some(_) => {
            // What just arrived pushes the number that was asked for: bring it back.
            bikecraft_ui_kit::widgets::content_moves(ctx);
            // Rows that just arrived are not in the draft yet, and would read as typed values.
            app.refresh_on_arrival();
        }
        None => {}
    }
    if app.panel_pending() {
        return;
    }
    set_component_selectors(app, waiting.selectors.clone());
    if !waiting.selectors.is_empty() && !shows_selectors(app, &waiting.selectors) {
        if let Some(p) = app.panel_mut() {
            for (k, _) in &waiting.selectors {
                p.sel.remove(*k);
            }
        }
        app.reset_draft();
        return;
    }
    if !waiting.key.is_empty() {
        focus_field(app, &waiting.key);
    }
    // The question has just been answered: the new panel takes the focus, and its rows may still come.
    if waiting.panel.is_none() {
        keep_focus(app, ctx);
        if module_loading(app) {
            wait_for(app, ctx, Some(opened), waiting.cmd, waiting.selectors, waiting.key);
        }
    }
}

/// A press, a key, typed text or a scroll.
fn acts(event: &egui::Event) -> bool {
    use egui::Event::*;
    matches!(event, Key { pressed: true, .. } | PointerButton { pressed: true, .. } | Text(_) | Paste(_) | Ime(_) | MouseWheel { .. })
}

fn set_component_selectors(app: &mut BikeCraftApp, selectors: Selectors) {
    if !selectors.is_empty() {
        if let Some(panel) = app.panel_mut() {
            panel.sel.extend(selectors.into_iter().map(|(key, value)| (key.to_owned(), value)));
            app.reset_draft();
        }
    }
}

fn shows_selectors(app: &BikeCraftApp, selectors: &[(&'static str, String)]) -> bool {
    app.panel().is_some_and(|p| {
        selectors.iter().all(|(k, v)| {
            p.draft_keys.iter().position(|d| d == *k).and_then(|i| p.draft_base.get(i)).or_else(|| p.sel.get(*k)) == Some(v)
        })
    })
}

/// Open the panel of the component `id`, on the field `key` when it has one.
// Kept out of line on wasm: saved 213 B when measured at 7ef3603d5.
#[cfg_attr(target_family = "wasm", inline(never))]
fn open_component(app: &mut BikeCraftApp, ctx: &egui::Context, id: &str, key: &str) {
    let Some((mut cmd, mut selectors)) = component_panel(id) else { return };
    let mut field = key;
    match (cmd, key) {
        ("saddle", "exposed_length_mm") => cmd = "seatpost",
        ("stem", "spacer_stack_mm") => cmd = "headset",
        ("routing", "distance_mm") => field = "g.distance_mm",
        ("routing", "diameter_mm") => field = "r.diameter_mm",
        _ if (id == "fork" || id == "wheel.front") && app.doc().document["special_frame"]["family"] == "long_john" => {
            cmd = "long_john";
            selectors.clear();
        }
        _ => {}
    }
    let same = app.panel().is_some_and(|p| p.cmd == cmd) && shows_selectors(app, &selectors);
    if !same && app.panel_holds() {
        app.pending_reading = None;
        app.pending_cmd = Some(cmd);
        wait_for(app, ctx, None, cmd, selectors, field.to_owned());
    } else {
        app.open_command(cmd);
        if !same {
            set_component_selectors(app, selectors.clone());
        }
        if let Some(opened) = app.panel().filter(|p| p.cmd == cmd).map(|p| p.opened) {
            focus_field(app, field);
            // Its row may not be in the panel yet: ask again once the module is here.
            if module_loading(app) {
                wait_for(app, ctx, Some(opened), cmd, selectors, field.to_owned());
            }
        }
    }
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
    let mut covered = covered.to_vec();
    // A view the user has not moved follows the window's width: a phone that turns gets the whole
    // bicycle again. A keyboard that opens changes only the height.
    let id = Id::NULL.with(("fitted-view", app.doc().id));
    let fitted = ui.data(|d| d.get_temp::<(f32, ViewXf)>(id));
    if fitted.is_some_and(|(width, view)| width != work.width() && app.doc().views[0] == Some(view)) {
        app.doc_mut().views[0] = None;
    }
    let new = app.doc().views[0].is_none();
    let xf = *app.doc_mut().views[0].get_or_insert_with(|| ViewXf::fit(vb, fit_area, work));
    if new {
        ui.data_mut(|d| d.insert_temp(id, (work.width(), xf)));
    }
    let sheet = xf.to_screen(work, vb);
    paint_raster(app, ui, work, work, xf.visible(work));
    app.probe.sheet = Some(sheet);
    let scale = xf.scale;
    let origin = sheet.min;
    let to_screen = move |p: [f32; 2]| origin + vec2((p[0] - vb[0]) * scale, (p[1] - vb[1]) * scale);
    let painter = ui.painter().with_clip_rect(work);
    if let Some(([a, b], diameter)) = crate::forms::diagram::tube_preview(app, ui.ctx()) {
        let (a, b) = (to_screen(a), to_screen(b));
        painter.line_segment([a, b], Stroke::new((diameter * scale).max(3.0), d.selection.gamma_multiply(0.7)));
        for point in [a, b] {
            painter.circle_filled(point, 3.0, d.selection);
        }
    }

    // A drag the system cancels, or a second finger (which moves the view), puts
    // the old value back, as in the chainstay plan.
    let finger = finger(ui);
    let multi = ui.input(|i| i.multi_touch().is_some());
    if multi || ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Touch { phase: egui::TouchPhase::Cancel, .. }))) {
        app.cancel_drag();
    }

    // A drag ends when the button is released, also if its reading found no room
    // on this frame (the labels are placed again as the value changes).
    let released = ui.input(|i| !i.pointer.primary_down());
    if released && app.drag.is_some() {
        // The touch pointer is gone by this point, but its release still has a position.
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            drag_to(app, ui.ctx(), pos, scale);
        }
        finish_drag(app, ui.ctx());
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

    // Use the same feature keys and surface points as the drawing and 3D.
    use crate::forms::features;
    let project = |p: [f32; 3]| to_screen([p[0], -p[2]]);
    let markers = features::markers(app);
    features::paint(app, &painter, &markers, project);
    covered.extend(crate::forms::diagram::power_unit_canvas(app, ui, &painter, uncovered, &to_screen));

    let handles = handles(app, &to_screen, scale);
    // Debug builds only: which node each drawn handle is, for the tests.
    if cfg!(debug_assertions) {
        let ids: Vec<(String, egui::Pos2)> = handles.iter().map(|h| (h.node.id.clone(), h.at)).collect();
        ui.ctx().data_mut(|data| data.insert_temp(Id::NULL.with("canvas-handle-ids"), ids));
    }
    // What the canvas, the labels and the handles report: where a click or a tap
    // landed, and whether a drag or a long press began.
    let (mut tapped, mut grabbed, mut held) = (None, false, false);
    let mut note = |r: &egui::Response| {
        if r.clicked_by(egui::PointerButton::Primary) {
            tapped = r.interact_pointer_pos();
        }
        grabbed |= r.drag_started_by(egui::PointerButton::Primary);
        held |= r.long_touched();
    };
    note(&canvas_resp);
    let own_click = |r: &egui::Response| r.clicked() && !(finger && r.clicked_by(egui::PointerButton::Primary));
    let mut tapped_canvas = canvas_resp.clicked().then(|| canvas_resp.interact_pointer_pos()).flatten().filter(|_| !finger);

    // Standard readings, placed on the uncovered canvas clear of tubes, nodes and
    // the overlays, then the node handles on top.
    let mut placed = Vec::new();
    let mut unplaced = Vec::new();
    if app.settings.readings {
        // Studio's live set (`refresh`): the chosen readings with the document's
        // pinned steps, minus those an added dimension already draws.
        let choice = sd::Choice { active: true, hidden: app.settings.hidden_readings.iter().cloned().collect() };
        let steps = sd::layout(&app.doc().document);
        let phone_compact = app.phone_compact_readings(work.width());
        let rows: Vec<sd::Reading> = sd::on_screen(&app.doc().drawing.scene, "side", &choice, true, phone_compact)
            .into_iter()
            .map(|mut r| {
                r.step = steps.get(r.id).and_then(serde_json::Value::as_i64);
                r
            })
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
        let font = theme::font_semibold(READING_FONT);
        let width = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), d.dimension).size().x as f64;
        // The presentation places in a screen of its own (origin at the canvas corner).
        let screen = sd::Screen {
            width: canvas.width() as f64,
            height: canvas.height() as f64,
            scale: scale as f64,
            e: (origin.x - vb[0] * scale - canvas.min.x) as f64,
            f: (origin.y - vb[1] * scale - canvas.min.y) as f64,
        };
        let lane = match &app.drag {
            Some(Drag { target: DragTarget::Lane { id, .. }, last: Some([step, _]), .. }) => Some((*id, *step as i64)),
            _ => None,
        };
        let placement = sd::Placement {
            screen,
            blockers: blockers.iter().map(|r| to_sd(r.translate(-canvas.min.to_vec2()))).collect(),
            text_width: &width,
            narrow: canvas.width() < 600.0,
            large_text: false,
            language: lang.code(),
            drag: lane,
        };
        placed = sd::place(&rows, &placement)
            .into_iter()
            .map(|p| Reading {
                rect: from_sd(&p.rect).translate(canvas.min.to_vec2()),
                lines: path_lines(&p.path, canvas.min),
                grip: path_lines(&p.grip, canvas.min).concat(),
                p,
            })
            .collect();
        unplaced = rows.iter().filter(|r| !placed.iter().any(|p| p.p.id == r.id)).map(|r| r.id).collect();
    }
    app.probe.readings = placed.iter().map(|p| (p.p.id, p.rect)).collect();
    app.probe.grips = placed.iter().map(|p| (p.p.id, p.grip.clone())).collect();
    app.probe.unplaced = unplaced;
    app.probe.handles = handles.iter().map(|h| Rect::from_center_size(h.at, egui::Vec2::splat(h.radius * 2.0))).collect();

    let active = match &app.drag {
        Some(Drag { target: DragTarget::Reading(id) | DragTarget::Lane { id, .. }, .. }) => Some(*id),
        _ => None,
    };
    // The dimension line under the pointer (Studio's grip): dragging it moves the
    // reading to another lane, a document edit (`dimension_layout`).
    let hover = ui.input(|i| i.pointer.hover_pos()).filter(|p| work.contains(*p) && !covered.iter().any(|r| r.contains(*p)));
    let grip_radius = if finger { REACH } else { GRIP_RADIUS };
    let near_grip = |p: egui::Pos2| {
        placed
            .iter()
            .map(|r| (r, r.grip.windows(2).map(|w| distance_to_segment(p, w[0], w[1])).fold(f32::INFINITY, f32::min)))
            .filter(|(_, d)| *d <= grip_radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(r, _)| r)
    };
    // Handles and labels come before the lines under them.
    let taken =
        |p: egui::Pos2| placed.iter().any(|r| r.rect.contains(p)) || (finger && handles.iter().any(|h| (h.at - p).length() <= REACH));
    let grip_hover = hover.filter(|p| !taken(*p)).and_then(near_grip).map(|r| r.p.id);
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    if canvas_resp.drag_started_by(egui::PointerButton::Primary) && !space && !multi && app.drag.is_none() {
        let press = ui.input(|i| i.pointer.press_origin());
        if let Some(r) = press.filter(|p| !taken(*p)).and_then(near_grip) {
            let (id, axis, spacing, min, max) = (r.p.id, r.p.axis, r.p.spacing, r.p.min, r.p.max);
            start_drag(app, DragTarget::Lane { id, axis, spacing, min, max }, press.unwrap_or_default(), r.p.step as f64, [0.0; 2]);
        }
    }
    if grip_hover.is_some() || matches!(&app.drag, Some(Drag { target: DragTarget::Lane { .. }, .. })) {
        ui.ctx().set_cursor_icon(CursorIcon::Move);
    }
    let editing = app.panel().and_then(|p| p.target);
    let mut interactions = Vec::new();
    for r in &placed {
        let id = r.p.id;
        let resp = ui.interact(r.rect, Id::NULL.with(("reading", id)), Sense::click_and_drag());
        note(&resp);
        let pointed = !finger && (resp.hovered() || resp.dragged());
        let emphasized = pointed || active == Some(id) || editing == Some(id) || grip_hover == Some(id);
        let line = Stroke::new(if emphasized { 1.5 } else { 1.0 }, d.dimension.gamma_multiply(if emphasized { 1.0 } else { 0.8 }));
        for l in &r.lines {
            painter.add(egui::Shape::line(l.clone(), line));
        }
        interactions.push((r.clone(), resp, emphasized));
    }
    for (r, resp, emphasized) in interactions {
        let p = &r.p;
        let editable = Engine::editable(&app.doc().drawing.scene, &app.doc().document, p.id);
        let (fill, ink, border) = if active == Some(p.id) { (d.handle, d.handle_ink, d.handle) } else { (d.bg, d.dimension, d.guide) };
        painter.rect(r.rect, CornerRadius::same(4), fill, Stroke::new(if emphasized { 1.5 } else { 0.65 }, border), StrokeKind::Inside);
        painter.text(r.rect.center(), Align2::CENTER_CENTER, &p.label, theme::font_semibold(READING_FONT), ink);
        let name = lang.t(sd::message(p.id));
        let unit = if sd::is_angle(p.id) { "°".to_string() } else { format!(" {}", app.settings.units.suffix()) };
        let value = format!("{}{unit}", app.value_text(p.id, p.value));
        // A computed reading opens its details, but cannot be scrubbed.
        let role = if editable { egui::Role::Slider } else { egui::Role::Button };
        resp.widget_info(|| egui::WidgetInfo::labeled(role, true, format!("{name} {value}")));
        if editable {
            ui.ctx().accesskit_node_builder(resp.id, |n| {
                // Reachable range for a horizontal drag from the label (see drag_to).
                let units = app.settings.units;
                let (now, step) =
                    if sd::is_angle(p.id) { (p.value, 0.05) } else { (units.show(p.value), units.show(1.0 / scale.max(1e-3) as f64)) };
                let x = r.rect.center().x;
                n.set_value(value.as_str());
                n.set_numeric_value(now);
                n.set_min_numeric_value(now - f64::from(x - work.left()).max(0.0) * step);
                n.set_max_numeric_value(now + f64::from(work.right() - x).max(0.0) * step);
            });
        }
        let hint = if editable { lang.t("reading_hint") } else { lang.t("reading_result") };
        let resp = resp.on_hover_text(format!("{name} {value}\n{hint}\n{}", lang.t("reading_line_hint")));
        if editable && (resp.hovered() || resp.dragged()) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if own_click(&resp) {
            open_tap(app, ui.ctx(), Tap::Reading(p.id));
        }
        // egui resolves a long touch as a context click and drops the pending drag.
        // Keep the reading grabbed so a slow swipe can still scrub its value.
        if !finger && editable && (resp.drag_started() || resp.long_touched()) {
            if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
                start_drag(app, DragTarget::Reading(p.id), o, p.value, [0.0; 2]);
            }
        }
    }

    let locked = app.doc().drawing.scene["constraints"]["frame_locked"] == true;
    for h in &handles {
        if h.at != h.origin {
            painter.line_segment([h.origin, h.at], Stroke::new(1.0, d.handle.gamma_multiply(0.7)));
        }
        let node = &h.node;
        let component = node.component.as_deref();
        let movable = !locked && !node.drivers.is_empty();
        let tap = node_tap(node);
        // A tube's panel is a fallback for a finger: a mouse only drags such a handle.
        let opens = tap.as_ref().is_some_and(|t| finger || !matches!(t, Tap::Tube(_)));
        let mut hit = Rect::from_center_size(h.at, egui::Vec2::splat((h.radius * 2.0).max(16.0)));
        // The rail wins the tap: a handle centred under it is no target and no keyboard stop, and
        // one beside it gives up the part of its hit box that lies over the rail.
        let rail = app.probe.layout.filter(|l| l.tree_mode == panels::TreeMode::Rail).and_then(|l| l.tree);
        if let Some(r) = rail.filter(|r| r.intersects(hit) && !r.contains(h.at)) {
            if h.at.x > r.right() {
                hit.min.x = hit.min.x.max(r.right() + 0.5);
            } else if h.at.x < r.left() {
                hit.max.x = hit.max.x.min(r.left() - 0.5);
            } else if h.at.y < r.top() {
                hit.max.y = hit.max.y.min(r.top() - 0.5);
            } else {
                hit.min.y = hit.min.y.max(r.bottom() + 0.5);
            }
        }
        let available = work.contains(h.at) && !covered.iter().any(|r| r.contains(h.at)) && !rail.is_some_and(|r| r.contains(h.at));
        let dragging = matches!(&app.drag, Some(Drag { target: DragTarget::Node(id), .. }) if *id == node.id);
        // A finger's tap on a handle that opens nothing still has to be reported,
        // so that it can go to a neighbour. A tube's handle senses clicks for a mouse
        // too: at the first touch of a session the finger is not known yet.
        let sense = match (finger || tap.is_some(), movable) {
            (true, true) => Sense::click_and_drag(),
            (true, false) => Sense::click(),
            (false, true) => Sense::drag(),
            (false, false) => Sense::hover(),
        };
        let response = available.then(|| ui.interact(hit, Id::NULL.with(("node", node.id.as_str())), sense));
        if let Some(resp) = &response {
            note(resp);
        }
        let hovered = !finger && response.as_ref().is_some_and(egui::Response::hovered);
        // For a finger, a handle with no number of its own is a smaller dot; its hit box is the same.
        let small = finger && !dragging && tap.as_ref().is_some_and(no_number);
        let r = if small {
            h.radius * 0.6
        } else if hovered || dragging {
            h.radius + 1.5
        } else {
            h.radius
        };
        if component.is_some() {
            painter.circle(h.at, r + 1.0, d.bg, Stroke::NONE);
            painter.circle(h.at, r, if dragging { d.handle } else { d.bg }, Stroke::new(1.5, d.handle));
        } else {
            painter.circle(h.at, r, d.handle, Stroke::new(1.5, d.bg));
        }
        let Some(resp) = response else { continue };
        let (name, hint, role) = if let Some(id) = component {
            let name = component_name(lang, &app.tubes(), &app.doc().document, id);
            let key = node.id.rsplit('/').next().unwrap_or("");
            let title = component_tooltip(app, &name, id, key);
            let hint = if movable { lang.t("vista_component_drag") } else { lang.t("vista_component_open") }.to_string();
            (title, hint, egui::Role::Button)
        } else {
            let names = node_name(lang, &app.tubes(), node);
            let mut hint = lang.t(if movable { "node_hint" } else { "drawing.sideLocked" }).to_string();
            if opens {
                hint = format!("{hint}\n{}", lang.t(if finger { "node_tap_hint" } else { "node_click_hint" }));
            }
            (format!("{} · {names}", lang.t("node_move")), hint, egui::Role::Slider)
        };
        // A mouse only drags a tube's handle. It senses clicks for the sake of a first tap,
        // which assistive tools are not to be told about.
        let drag_only = !finger && matches!(tap, Some(Tap::Tube(_)));
        // A finger's tap is aimed below; a mouse, a key or a screen reader means this widget.
        if let Some(tap) = tap.filter(|t| !matches!(t, Tap::Tube(_)) && own_click(&resp)) {
            open_tap(app, ui.ctx(), tap);
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(role, true, &name));
        if drag_only {
            ui.ctx().accesskit_node_builder(resp.id, |node| node.remove_action(egui::accesskit::Action::Click));
        }
        let resp = resp.on_hover_text(format!("{name}\n{hint}"));
        if hovered || dragging {
            ui.ctx().set_cursor_icon(if dragging {
                CursorIcon::Grabbing
            } else if movable {
                CursorIcon::Grab
            } else {
                CursorIcon::PointingHand
            });
        }
        if !finger && movable && resp.drag_started() {
            if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
                start_drag(app, DragTarget::Node(node.id.clone()), o, 0.0, node.xy);
            }
        }
    }

    let on_canvas = |p: egui::Pos2| work.contains(p) && !covered.iter().any(|r| r.contains(p));
    // A finger means the nearest handle or label, whichever widget egui handed it to.
    // For a tap, a handle that opens nothing gives way to one that does; a drag
    // takes the nearest of any kind.
    let aimed = |p: egui::Pos2, tap: bool| {
        if !finger || !on_canvas(p) {
            return None;
        }
        let nodes: Vec<(usize, egui::Pos2, f32, bool)> = handles
            .iter()
            .enumerate()
            .filter(|(_, h)| on_canvas(h.at))
            .map(|(i, h)| (i, h.at, h.radius, tap && node_tap(&h.node).is_none()))
            .collect();
        let labels: Vec<Rect> = placed.iter().map(|r| r.rect).collect();
        aim(p, &nodes, &labels)
    };
    let press = ui.input(|i| i.pointer.press_origin());
    if finger {
        let aim = press.and_then(|p| aimed(p, false));
        if (grabbed || held) && app.drag.is_none() && !multi {
            match (aim, press) {
                (Some(Aim::Reading(i)), Some(o)) => {
                    let p = &placed[i].p;
                    if Engine::editable(&app.doc().drawing.scene, &app.doc().document, p.id) {
                        start_drag(app, DragTarget::Reading(p.id), o, p.value, [0.0; 2]);
                    }
                }
                (Some(Aim::Node(i)), Some(o)) if grabbed => {
                    let node = &handles[i].node;
                    if !locked && !node.drivers.is_empty() {
                        start_drag(app, DragTarget::Node(node.id.clone()), o, 0.0, node.xy);
                    }
                }
                _ => {}
            }
        }
        match tapped.filter(|p| on_canvas(*p)).map(|p| (p, aimed(p, true))) {
            Some((_, Some(Aim::Reading(i)))) => open_tap(app, ui.ctx(), Tap::Reading(placed[i].p.id)),
            Some((_, Some(Aim::Node(i)))) => {
                if let Some(tap) = node_tap(&handles[i].node) {
                    open_tap(app, ui.ctx(), tap);
                }
            }
            Some((p, None)) => tapped_canvas = Some(p),
            None => {}
        }
    }

    // Clicking a tube selects it (and opens its dimension); the empty canvas clears.
    if let Some(p) = tapped_canvas {
        if let Some(key) = features::hit(&markers, p, project) {
            features::open(app, &key);
        } else {
            let hit = parts
                .iter()
                .filter_map(|(id, pts, half)| {
                    let dist = pts.windows(2).map(|w| distance_to_segment(p, w[0], w[1])).fold(f32::INFINITY, f32::min);
                    (dist <= half.max(5.0) + 2.0).then_some((dist, id.clone()))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id)| id);
            if let Some(id) = hit {
                app.open_tube(&id);
            } else if !app.doc().selected.as_deref().is_some_and(|id| app.tube_panel_open(id)) {
                // Empty canvas clears the highlight, unless the open panel is that tube's own.
                app.doc_mut().selected = None;
            }
        }
    }

    // A finger's drag belongs to what it pressed; on empty canvas it moves the view.
    let panning = Id::NULL.with("canvas-panning");
    if canvas_resp.drag_started_by(egui::PointerButton::Primary) {
        let empty = finger && !space && app.drag.is_none() && press.is_some_and(|o| aimed(o, false).is_none() && near_grip(o).is_none());
        ui.data_mut(|d| d.insert_temp(panning, empty));
    }
    if ui.data(|d| d.get_temp(panning)).unwrap_or(false) {
        finger_pan(app, ui, &canvas_resp, 0);
    }

    // Follow the pointer: every step solves from the state at the start of the drag.
    if let (Some(pos), false) = (ui.input(|i| i.pointer.latest_pos()), released) {
        drag_to(app, ui.ctx(), pos, scale);
    }
}

/// Reading labels: Studio's 12 px semibold.
const READING_FONT: f32 = 12.0;
/// How close to a dimension line the pointer must be to grab it, in points.
const GRIP_RADIUS: f32 = 5.0;

/// A placed standard reading with its lines in screen points.
#[derive(Clone)]
struct Reading {
    p: sd::Placed,
    /// The label box.
    rect: Rect,
    /// Witness and dimension lines, ticks, the arc and the leader.
    lines: Vec<Vec<egui::Pos2>>,
    /// The dimension line or arc the user can drag (Studio's grip).
    grip: Vec<egui::Pos2>,
}

fn to_sd(r: Rect) -> sd::Rect {
    sd::Rect { left: r.left() as f64, top: r.top() as f64, right: r.right() as f64, bottom: r.bottom() as f64 }
}

fn from_sd(r: &sd::Rect) -> Rect {
    Rect::from_min_max(pos2(r.left as f32, r.top as f32), pos2(r.right as f32, r.bottom as f32))
}

/// The polylines of the SVG paths the presentation writes for readings (`M`, `L`
/// and circular `A` commands, absolute), moved by `origin`.
fn path_lines(d: &str, origin: egui::Pos2) -> Vec<Vec<egui::Pos2>> {
    let mut out: Vec<Vec<egui::Pos2>> = Vec::new();
    let mut tokens = d.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).peekable();
    let num = |t: &mut std::iter::Peekable<_>| -> Option<f32> { t.next().and_then(|s: &str| s.parse().ok()) };
    let mut at = egui::Pos2::ZERO;
    while let Some(cmd) = tokens.next() {
        match cmd {
            "M" => {
                let (Some(x), Some(y)) = (num(&mut tokens), num(&mut tokens)) else { break };
                at = pos2(x, y);
                out.push(vec![at + origin.to_vec2()]);
            }
            "L" => {
                let (Some(x), Some(y)) = (num(&mut tokens), num(&mut tokens)) else { break };
                at = pos2(x, y);
                if let Some(line) = out.last_mut() {
                    line.push(at + origin.to_vec2());
                }
            }
            "A" => {
                let v: Vec<f32> = (0..7).filter_map(|_| num(&mut tokens)).collect();
                let [r, _, _, large, sweep, x, y] = v[..] else { break };
                let end = pos2(x, y);
                for p in arc(at, end, r, large != 0.0, sweep != 0.0).into_iter().skip(1) {
                    if let Some(line) = out.last_mut() {
                        line.push(p + origin.to_vec2());
                    }
                }
                at = end;
            }
            _ => break,
        }
    }
    out
}

/// A circular SVG arc from `a` to `b` (radius `r`, flags as in SVG) as points.
fn arc(a: egui::Pos2, b: egui::Pos2, r: f32, large: bool, sweep: bool) -> Vec<egui::Pos2> {
    let chord = b - a;
    let half = chord.length() / 2.0;
    if half < 1e-4 || r <= 0.0 {
        return vec![a, b];
    }
    let r = r.max(half);
    let mid = a + chord / 2.0;
    let h = (r * r - half * half).max(0.0).sqrt();
    let n = vec2(-chord.y, chord.x) / chord.length();
    let tau = std::f32::consts::TAU;
    // Of the two centres, the one whose sweep (positive angles when `sweep`) is
    // short for a small arc and long for a large one.
    let swept = |c: egui::Pos2| {
        let from = (a.y - c.y).atan2(a.x - c.x);
        let to = (b.y - c.y).atan2(b.x - c.x);
        let delta = if sweep { (to - from).rem_euclid(tau) } else { -(from - to).rem_euclid(tau) };
        (from, delta)
    };
    let (centre, (from, delta)) = [mid + n * h, mid - n * h]
        .into_iter()
        .map(|c| (c, swept(c)))
        .find(|(_, (_, d))| (d.abs() > std::f32::consts::PI) == large)
        .unwrap_or_else(|| (mid + n * h, swept(mid + n * h)));
    let steps = 24;
    (0..=steps)
        .map(|i| {
            let t = from + delta * i as f32 / steps as f32;
            pos2(centre.x + r * t.cos(), centre.y + r * t.sin())
        })
        .collect()
}

fn handle_size(ui: &Ui) -> f32 {
    if ui.input(|i| i.has_touch_screen() || i.content_rect().width() < 720.0) { 44.0 } else { 24.0 }
}

fn start_drag(app: &mut BikeCraftApp, target: DragTarget, start: egui::Pos2, value: f64, xy: [f32; 2]) {
    let plan_bend = matches!(&target, DragTarget::PlanBend { .. });
    if !plan_bend && app.panel_pending() {
        let message = app.lang().t("plan.pending").to_string();
        app.announcements.retry();
        if let Some(panel) = app.panel_mut() {
            panel.error = Some(message);
        }
        return;
    }
    if !plan_bend {
        crate::workspace::plan_door::end_stay(app);
    }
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
        rejection: None,
    });
}

/// Move the drag to pointer `pos`: a reading scrubs by 0.5 mm per drawing
/// millimetre of travel (Studio's dimension scrub) or 0.1° per 2 points; a node
/// follows the pointer in drawing units.
fn drag_to(app: &mut BikeCraftApp, ctx: &egui::Context, pos: egui::Pos2, scale: f32) {
    let Some(drag) = app.drag.as_ref() else { return };
    let delta = pos - drag.start;
    let next = match &drag.target {
        DragTarget::Reading(id) => {
            let step = if sd::is_angle(id) {
                (delta.x as f64 * 0.05 * 10.0).round() / 10.0
            } else {
                ((delta.x / scale.max(1e-3)) as f64 * 2.0).round() / 2.0
            };
            [drag.start_value + step, 0.0]
        }
        // Studio's lane drag: whole grid steps along the reading's axis, within its
        // reachable steps; nothing is solved until the drag ends.
        DragTarget::Lane { axis, spacing, min, max, .. } => {
            let travel = delta.x as f64 * axis[0] + delta.y as f64 * axis[1];
            let moved = (travel / spacing.max(1e-6)).round() as i64;
            let start = drag.start_value as i64;
            let step = if moved == 0 { start } else { (start + moved).clamp(*min, (*max).max(*min)) };
            let drag = app.drag.as_mut().expect("drag");
            if drag.last != Some([step as f64, 0.0]) {
                drag.last = Some([step as f64, 0.0]);
                ctx.request_repaint();
            }
            return;
        }
        DragTarget::PlanBend { scale, .. } => {
            let step = if ctx.input(|i| i.modifiers.shift) { 0.1 } else { 0.5 };
            let travel = -f64::from(delta.y) / f64::from(*scale);
            [drag.start_value + (travel / step).round() * step, 0.0]
        }
        DragTarget::Node(_) => {
            [(drag.start_xy[0] + delta.x / scale.max(1e-3)) as f64, (drag.start_xy[1] + delta.y / scale.max(1e-3)) as f64]
        }
    };
    if drag.last == Some(next) || (drag.last.is_none() && delta.length() < 1.0) {
        return;
    }
    let component = matches!(&drag.target, DragTarget::Node(id) if id.starts_with("component/"));
    let result = match &drag.target {
        DragTarget::Reading(id) => app.engine.set_reading(&drag.base, &drag.scene, id, next[0]),
        DragTarget::Node(id) => app.engine.move_node(&drag.base, &drag.scene, id, next),
        DragTarget::PlanBend { id, .. } => {
            if next[0] == drag.start_value {
                Ok(drag.base.clone())
            } else {
                app.engine.move_plan_bend(&drag.base, &drag.scene, id, next[0])
            }
        }
        DragTarget::Lane { .. } => return,
    };
    let drag = app.drag.as_mut().expect("drag");
    drag.last = Some(next);
    let plan = matches!(&drag.target, DragTarget::PlanBend { .. });
    match result {
        // A value the solver cannot reach keeps the last valid drawing; the user
        // hears about it once, when the drag ends.
        Ok(doc) => {
            drag.rejection = None;
            if component {
                ctx.data_mut(|d| d.remove::<String>(Id::NULL.with("component-drag-error")));
            }
            if app.doc().document != doc {
                app.doc_mut().document = doc;
                app.redraw();
            }
        }
        Err(error) => {
            drag.limited = true;
            if plan {
                drag.rejection = Some(error);
            } else if component {
                ctx.data_mut(|d| d.insert_temp(Id::NULL.with("component-drag-error"), error));
            }
        }
    }
    if plan {
        ctx.request_repaint();
    }
}

/// End the drag: one undo step for the whole gesture, if anything changed.
fn finish_drag(app: &mut BikeCraftApp, ctx: &egui::Context) {
    let Some(drag) = app.drag.take() else { return };
    let lang = app.lang();
    if let DragTarget::Lane { id, .. } = &drag.target {
        // One undo step for a reading moved to another lane (`with_step`).
        let step = drag.last.map_or(drag.start_value, |l| l[0]) as i64;
        if step != drag.start_value as i64 {
            let doc = sd::with_step(&app.doc().document, id, step);
            app.commit(doc, "dimension_layout", sd::code(id));
        }
        return;
    }
    if let DragTarget::Node(id) = &drag.target {
        if let Some((part, _)) = id.strip_prefix("component/").and_then(|path| path.rsplit_once('/')) {
            if let Some(error) = ctx.data_mut(|d| d.remove_temp::<String>(Id::NULL.with("component-drag-error"))) {
                let key = match error.as_str() {
                    "Node is fixed in this projection by its attachment" => "vista_fixedProjection",
                    "Motion is perpendicular to the active driving dimension" => "vista_perpendicular",
                    "Rear axle must remain behind the bottom bracket" => "vista_rearBehind",
                    msg if msg.starts_with("Locked geometry fields cannot change: ") => "vista_lockedDimensions",
                    _ => "",
                };
                let message = if key.is_empty() { error } else { lang.t(key).to_owned() };
                let text = format!("{} · {message}", component_name(lang, &app.tubes(), &app.doc().document, part));
                if let Some((cmd, _)) = component_panel(part) {
                    if let Some(panel) = app.panel_mut().filter(|p| p.cmd == cmd) {
                        panel.error = Some(text.clone());
                    }
                }
                app.toast(text, true);
            }
        } else if drag.limited {
            app.toast(lang.t("dim_limited"), false);
        }
    } else if drag.limited && !matches!(drag.target, DragTarget::PlanBend { .. }) {
        app.toast(lang.t("dim_limited"), false);
    }
    let doc = app.doc().document.clone();
    if doc == drag.base {
        return;
    }
    let detail = match &drag.target {
        DragTarget::Reading(id) => {
            let v = app.reading_value(id).unwrap_or(drag.start_value);
            format!("{} {}", sd::code(id), app.value_text(id, v))
        }
        DragTarget::Lane { id, .. } => sd::code(id).to_string(),
        DragTarget::PlanBend { id, .. } => {
            return plan_door::commit(app, doc, id, drag.start_value);
        }
        DragTarget::Node(id) => {
            let drawing = &app.doc().drawing;
            drawing.nodes.iter().chain(&drawing.component_nodes).find(|n| n.id == *id).map_or_else(String::new, |node| {
                node.component.as_deref().map_or_else(
                    || node_name(lang, &app.tubes(), node),
                    |id| component_name(lang, &app.tubes(), &app.doc().document, id),
                )
            })
        }
    };
    let kind = if matches!(drag.target, DragTarget::Node(_)) { "node" } else { "dimension" };
    app.commit(doc, kind, &detail);
}

fn view_bar_ui(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, plan: bool) {
    let t = app.tokens;
    widgets::paint_card(ui, rect, &t);
    let mut child = ui
        .new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(6.0, 1.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let lang = app.lang();
    child.spacing_mut().item_spacing.x = 4.0;
    // Q92: glance at the frame in 3D without leaving Progetto (placeholder until U4).
    if !plan {
        widgets::segmented(
            &mut child,
            Id::NULL.with("view-2d3d"),
            &mut app.view3d,
            &[(false, lang.t("view_2d").into()), (true, lang.t("view_3d").into())],
        );
        child.ctx().accesskit_node_builder(child.unique_id(), |n| {
            n.set_bounds(crate::a11y::bounds(child.min_rect()));
            n.set_role(egui::Role::RadioGroup);
            n.set_label(lang.t("view"));
        });
    }
    // Fit view: the only control that moves the view (§3.7 rule 2).
    let fit = Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), vec2(28.0, 28.0));
    let tip = format!("{} (⌘0)", lang.t("fit_view"));
    let resp = widgets::icon_button_at(ui, fit, "scan", &tip, t.icon, t.hover);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang.t("fit_view")));
    if resp.clicked() {
        app.run(crate::io::Action::FitView, ui.ctx());
    }
}

// ----- tree --------------------------------------------------------------------------

pub(crate) fn panel_header(ui: &Ui, t: &Tokens, rect: Rect, icon: &str, title: &str) {
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), panels::HEADER_HEIGHT));
    let heading = ui.interact(head, ui.unique_id().with(("heading", title)), Sense::hover()).on_hover_text(title);
    crate::a11y::heading(ui, &heading, title);
    icons::paint(ui, Rect::from_center_size(pos2(head.left() + 20.0, head.center().y), vec2(16.0, 16.0)), icon, t.accent);
    // A phone sheet has only its close button; buttons beside the title (a short
    // screen) end left of the sheet's edge and keep the usual room.
    let fewer = ui.data(|d| d.get_temp::<(f32, f32)>(Id::NULL.with("header-room"))).filter(|(x, _)| (x - rect.right()).abs() < 1.0);
    let reserved = if let Some((_, room)) = fewer {
        room
    } else if ui.layer_id().order == egui::Order::Middle {
        100.0
    } else {
        64.0
    };
    let clip = Rect::from_min_max(head.min, pos2(head.right() - reserved, head.bottom()));
    let left = head.left() + 36.0;
    // The hover text and the accessibility heading keep the full name.
    // One point spare: a galley rounds to whole pixels and can end past the width it was given.
    let galley = header_title(ui.painter(), title, (clip.right() - left - 1.0).max(1.0), t.text);
    if cfg!(debug_assertions) {
        let rows: Vec<String> = galley.rows.iter().map(|r| r.text()).collect();
        let size = galley.job.sections[0].format.font_id.size;
        ui.ctx().data_mut(|d| {
            d.get_temp_mut_or_default::<std::collections::BTreeMap<String, (Vec<String>, bool, f32)>>(Id::NULL.with("panel-titles"))
                .insert(title.to_owned(), (rows, galley.elided, size));
        });
    }
    ui.painter().with_clip_rect(clip).galley(pos2(left, head.center().y - galley.size().y / 2.0), galley, t.text);
    ui.painter().hline(head.left() + 1.0..=head.right() - 1.0, head.bottom(), Stroke::new(1.0, t.border));
}

/// The smallest heading a long title shrinks to.
const TITLE_MIN: f32 = 12.0;

/// A header title in `max_w`: one row; else two rows broken at spaces; else a
/// smaller heading on two rows; only then an ellipsis.
fn header_title(painter: &egui::Painter, title: &str, max_w: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    let wrapped = |size: f32, rows: usize| {
        let mut job = egui::text::LayoutJob::simple(title.to_owned(), theme::font_semibold(size), color, max_w);
        job.wrap.max_rows = rows;
        job.wrap.break_anywhere = rows == 1;
        painter.layout_job(job)
    };
    // A word wider than a row would be broken inside: shrink before that.
    let word_fits = |size: f32| {
        title.split_whitespace().all(|w| painter.layout_no_wrap(w.to_owned(), theme::font_semibold(size), color).size().x <= max_w)
    };
    [size::FONT_HEADING, 13.0, TITLE_MIN]
        .into_iter()
        .filter(|size| word_fits(*size))
        .map(|size| wrapped(size, 2))
        .find(|galley| !galley.elided)
        // A word wider than the header even at the small size: one cut row.
        .unwrap_or_else(|| wrapped(TITLE_MIN, if word_fits(TITLE_MIN) { 2 } else { 1 }))
}

/// Drag the inner edge of a panel to change its width (kept within its limits).
/// A short grip on the edge shows where (§3.7 rule 6); it lights up on hover.
pub(crate) fn resize_tree(app: &mut BikeCraftApp, ui: &Ui, rect: Rect) {
    let mut prefs = app.prefs();
    let left = prefs.tree_edge() == Edge::Left;
    let x = if left { rect.right() } else { rect.left() };
    let handle = Rect::from_center_size(pos2(x, rect.center().y), vec2(10.0, rect.height() - 24.0));
    let resp = ui.interact(handle, Id::NULL.with("tree-resize"), Sense::drag());
    let live = resp.hovered() || resp.dragged();
    grip(ui, &app.tokens, x, rect.center().y, live);
    if live {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        ui.painter().vline(x, handle.y_range(), Stroke::new(2.0, app.tokens.accent.gamma_multiply(0.6)));
    }
    if resp.dragged() {
        let dx = resp.drag_delta().x * if left { 1.0 } else { -1.0 };
        prefs.tree_width = panels::TREE.clamp(prefs.tree_width + dx);
        app.set_prefs(prefs);
    }
}

/// The resize grip: a short pill centred on an edge.
fn grip(ui: &Ui, t: &Tokens, x: f32, y: f32, live: bool) {
    let pill = Rect::from_center_size(pos2(x, y), vec2(4.0, 32.0));
    let fill = if live { t.accent } else { t.control_border };
    ui.painter().rect(pill, CornerRadius::same(2), fill, Stroke::new(1.0, t.panel), StrokeKind::Outside);
}

/// The tree follows only its own header gesture and keeps its edge snap.
pub(crate) fn move_tree(app: &mut BikeCraftApp, ui: &Ui, head: Rect, rect: Rect) {
    let id = Id::NULL.with("tree-move");
    let resp = ui.interact(head, id, Sense::DRAG);
    if resp.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.min);
        ui.data_mut(|d| d.insert_temp(id, origin - rect.min));
    }
    if !resp.dragged() {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        return;
    }
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    let (Some(layout), Some(pointer)) = (app.probe.layout, resp.interact_pointer_pos()) else { return };
    let grab: egui::Vec2 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let min = pointer - grab;
    let inner = layout.work.shrink(panels::EDGE_GAP);
    let edge = panels::dock_edge(layout.work, min.x + rect.width() / 2.0);
    let inset = match edge {
        Edge::Left => min.x - inner.left(),
        Edge::Right => inner.right() - (min.x + rect.width()),
    };
    let mut prefs = app.prefs();
    prefs.tree_edge = Some(edge);
    prefs.tree_inset = panels::snap(inset.min(layout.slack));
    if prefs != app.prefs() {
        app.set_prefs(prefs);
    }
}

/// Move a window by its header and resize it by its side edges (§3.7): the
/// width stays within [`panels::WINDOW`], the window on screen. Updates `prefs`
/// (the caller stores them); the new place shows from the next frame.
pub(crate) fn window_moves(ui: &Ui, t: &Tokens, key: &str, head: Rect, rect: Rect, prefs: &mut panels::PanelPrefs) {
    let screen = ui.ctx().content_rect();
    let mut p = *prefs;
    // Pointer-only handles: Tab goes straight to the window's content.
    let mv = ui.interact(head, Id::NULL.with(("window-move", key)), Sense::DRAG);
    if mv.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        let d = mv.drag_delta();
        p.window_offset = [p.window_offset[0] + d.x, p.window_offset[1] + d.y];
    } else if mv.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    for (side, x) in [(-1.0_f32, rect.left()), (1.0, rect.right())] {
        let handle = Rect::from_center_size(pos2(x, rect.center().y), vec2(10.0, rect.height() - 2.0 * panels::HEADER_HEIGHT));
        let resp = ui.interact(handle, Id::NULL.with(("window-resize", key, side as i8)), Sense::DRAG);
        let live = resp.hovered() || resp.dragged();
        grip(ui, t, x, rect.center().y, live);
        if live {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if resp.dragged() {
            // The other edge stays where it is.
            let width = panels::WINDOW.clamp(rect.width() + side * resp.drag_delta().x);
            let grown = width - rect.width();
            p.window_width = width;
            p.window_offset[0] += side * grown / 2.0;
        }
    }
    if p != *prefs {
        let placed = panels::window_rect(screen, &p, rect.height());
        p.window_width = panels::WINDOW.clamp(p.window_width);
        p.window_offset = (placed.center() - screen.center()).into();
        *prefs = p;
    }
}

// ----- parameter panel -------------------------------------------------------------------

#[cfg(test)]
mod late_module_tests {
    use super::*;
    use crate::forms::componenti::deferred::{self, Status};

    /// On the web the headset and wheel panels get some of their rows only when the
    /// second module and its texts are here. A first tap still ends on the number it
    /// asked for, whichever of the two is late; if the load fails, the request ends
    /// there and a later retry does not pull the focus to it.
    #[test]
    fn a_tap_before_the_module_is_here_still_focuses_its_number() {
        let open = |size| {
            let mut h = egui_kittest::Harness::builder().with_size(size).build_ui_state(
                |ui, app: &mut Option<BikeCraftApp>| {
                    app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), crate::settings::Settings::default(), false)).ui(ui)
                },
                None,
            );
            h.step();
            h.state_mut().as_mut().unwrap().open_sample();
            for _ in 0..4 {
                h.step();
            }
            h
        };
        let key = |node: &Node| match node_tap(node)? {
            Tap::Component(id, key) => {
                component_panel(&id).map(|_| key).filter(|k| !matches!(&**k, "exposed_length_mm" | "spacer_stack_mm"))
            }
            Tap::Field(_, _, field) => Some(field),
            Tap::Reading(_) | Tap::Tube(_) => None,
        };
        for size in [vec2(390.0, 844.0), vec2(1440.0, 900.0), vec2(378.7, 213.3)] {
            let sample = open(size);
            let drawing = &sample.state().as_ref().unwrap().doc().drawing;
            let mut nodes: Vec<Node> = drawing.nodes.iter().chain(&drawing.component_nodes).cloned().collect();
            nodes.retain(|n| key(n).is_some());
            assert!(nodes.len() > 3, "no handles with a form field");
            let set = |module, texts| {
                deferred::MODULE.set(module);
                deferred::TEXTS.set(texts);
            };
            let steps = |h: &mut egui_kittest::Harness<'static, Option<BikeCraftApp>>| {
                for _ in 0..8 {
                    h.step();
                }
            };
            let (loading, ready, failed) = (Status::Loading, Status::Ready, Status::Failed);
            for node in nodes {
                let field = Id::NULL.with(("form-field", key(&node).unwrap()));
                // Only a component's rows wait for the module: the frame's numbers need one case.
                let component = match node_tap(&node) {
                    Some(Tap::Component(id, _)) => component_panel(&id).map(|(cmd, _)| cmd),
                    _ => None,
                };
                let late = [(loading, loading), (loading, ready), (ready, loading)];
                for &(module, texts) in &late[..if component.is_some() { 3 } else { 1 }] {
                    for arrives in [true, false] {
                        if !arrives && component.is_none() {
                            continue;
                        }
                        let what = format!("{size}: {} module {module:?} texts {texts:?} arrives {arrives}", node.id);
                        set(module, texts);
                        let mut h = open(size);
                        let ctx = h.ctx.clone();
                        open_tap(h.state_mut().as_mut().unwrap(), &ctx, node_tap(&node).unwrap());
                        steps(&mut h);
                        if arrives {
                            set(ready, ready);
                            steps(&mut h);
                            assert_eq!(h.ctx.memory(|m| m.focused()), Some(field), "{what}");
                            // In view, not scrolled under the header or footer: whole, or filling the
                            // 25 points the lowest window has for the panel's rows.
                            let r = h.ctx.read_response(field).expect("field drawn");
                            let least = r.rect.height().min(25.0);
                            assert!(r.interact_rect.height() + 0.5 >= least, "{what}: {:?} of {:?}", r.interact_rect, r.rect);
                            continue;
                        }
                        let gone = |late| if late == loading { failed } else { late };
                        set(gone(module), gone(texts));
                        steps(&mut h);
                        assert_eq!(h.state().as_ref().unwrap().panel().map(|p| p.cmd), component, "{what}");
                        // A number the panel has without the module keeps the focus.
                        if h.ctx.read_response(field).is_some() {
                            assert_eq!(h.ctx.memory(|m| m.focused()), Some(field), "{what}");
                        }
                        h.ctx.memory_mut(|m| {
                            if let Some(id) = m.focused() {
                                m.surrender_focus(id);
                            }
                        });
                        steps(&mut h);
                        set(ready, ready);
                        steps(&mut h);
                        assert_ne!(h.ctx.memory(|m| m.focused()), Some(field), "{what}: an old tap pulled the focus");
                    }
                }
            }
        }
        deferred::MODULE.set(Status::Ready);
        deferred::TEXTS.set(Status::Ready);
    }

    /// A number still waiting for the module belongs to the project and the panel it was
    /// tapped in: after a Cancel, a project switch or a panel change it touches nothing.
    #[test]
    fn a_waiting_number_leaves_another_panel_alone() {
        type State = Option<BikeCraftApp>;
        type H = egui_kittest::Harness<'static, State>;
        let steps = |h: &mut H| {
            for _ in 0..8 {
                h.step();
            }
        };
        fn app(h: &mut H) -> &mut BikeCraftApp {
            h.state_mut().as_mut().unwrap()
        }
        let click = |h: &mut H, id: &str| {
            let label = app(h).probe.readings.iter().find(|(i, _)| *i == id).map(|(_, r)| r.center());
            let handles = h.ctx.data(|d| d.get_temp::<Vec<(String, egui::Pos2)>>(Id::NULL.with("canvas-handle-ids"))).unwrap();
            let pos = label.or_else(|| handles.iter().find(|(i, _)| i == id).map(|(_, p)| *p)).unwrap_or_else(|| panic!("no {id}"));
            h.event(egui::Event::PointerMoved(pos));
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
                h.step();
            }
        };
        let set = |status| {
            deferred::MODULE.set(status);
            deferred::TEXTS.set(status);
        };
        // A component's number waits under its own name; a label's waits for the rows.
        for target in ["component/headset/lower_headset_stack", "head_length"] {
            for case in ["cancel", "project", "panel", "home"] {
                let what = format!("{target} {case}");
                set(Status::Ready);
                let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
                    |ui, app: &mut State| {
                        app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), crate::settings::Settings::default(), false)).ui(ui)
                    },
                    None,
                );
                h.step();
                app(&mut h).open_sample();
                steps(&mut h);
                set(Status::Loading);
                if case == "cancel" {
                    // Typed values: the tap asks first.
                    app(&mut h).open_command("primary");
                    steps(&mut h);
                    app(&mut h).panel_mut().unwrap().draft[0] = "401".into();
                    steps(&mut h);
                    click(&mut h, target);
                    steps(&mut h);
                    assert!(app(&mut h).pending_cmd.is_some(), "{what}: no question asked");
                    app(&mut h).answer_pending(None);
                } else if case == "home" {
                    // Home and another project while the module is on its way: nothing
                    // opens there, and nothing changes when it arrives.
                    click(&mut h, target);
                    steps(&mut h);
                    app(&mut h).screen = crate::app::Screen::Home;
                    steps(&mut h);
                    app(&mut h).open_sample();
                    steps(&mut h);
                    let state = |h: &mut H| (app(h).panel().map(|p| p.cmd), app(h).doc().document.to_string(), app(h).pending_cmd);
                    let before = state(&mut h);
                    assert_eq!(before.0, None, "{what}: a panel opened in the new project");
                    set(Status::Ready);
                    steps(&mut h);
                    assert!(state(&mut h) == before, "{what}: {:?} {:?}", state(&mut h).0, state(&mut h).2);
                    continue;
                } else {
                    click(&mut h, target);
                    steps(&mut h);
                    assert!(app(&mut h).panel().is_some(), "{what}: the tap opened nothing");
                    if case == "project" {
                        let before = app(&mut h).doc().id;
                        app(&mut h).open_sample();
                        steps(&mut h);
                        assert_ne!(app(&mut h).doc().id, before, "{what}");
                    }
                    app(&mut h).close_panel();
                    app(&mut h).open_command("primary");
                }
                steps(&mut h);
                app(&mut h).panel_mut().unwrap().error = Some("kept".into());
                steps(&mut h);
                let before = app(&mut h).panel().map(|p| (p.cmd, p.opened, p.draft.clone(), p.focus, p.error.clone()));
                set(Status::Ready);
                steps(&mut h);
                let after = app(&mut h).panel().map(|p| (p.cmd, p.opened, p.draft.clone(), p.focus, p.error.clone()));
                assert_eq!(after, before, "{what}: the number reached another panel");
            }
        }
        set(Status::Ready);
    }

    /// A value refused while a tapped number still waits for the module: what arrives keeps
    /// the typed text, adds no refusal of another field and moves no focus.
    #[test]
    fn what_a_waiting_number_brings_keeps_what_was_typed() {
        type State = Option<BikeCraftApp>;
        type H = egui_kittest::Harness<'static, State>;
        fn app(h: &mut H) -> &mut BikeCraftApp {
            h.state_mut().as_mut().unwrap()
        }
        fn steps(h: &mut H) {
            for _ in 0..8 {
                h.step();
            }
        }
        // The module adds rows above the field: find it by its key every time.
        fn typed(h: &mut H) -> (u64, String, Option<String>) {
            let p = app(h).panel().expect("panel");
            let i = p.draft_keys.iter().position(|k| k == "lower_headset_stack").expect("field");
            let focused = p.focus.and_then(|f| p.draft_keys.get(f).cloned());
            (p.opened, p.draft[i].clone(), focused)
        }
        for size in [vec2(1440.0, 900.0), vec2(390.0, 844.0)] {
            deferred::MODULE.set(Status::Ready);
            deferred::TEXTS.set(Status::Ready);
            let mut h: H = egui_kittest::Harness::builder().with_size(size).build_ui_state(
                |ui, app: &mut State| {
                    app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), crate::settings::Settings::default(), false)).ui(ui)
                },
                None,
            );
            h.step();
            app(&mut h).open_sample();
            steps(&mut h);
            deferred::MODULE.set(Status::Loading);
            deferred::TEXTS.set(Status::Loading);
            let ctx = h.ctx.clone();
            open_component(app(&mut h), &ctx, "headset", "lower_headset_stack");
            steps(&mut h);
            assert!(ctx.data(|d| d.get_temp::<Waiting>(waiting_id())).is_some(), "{size:?}: no number waits");
            let panel = app(&mut h).panel_mut().expect("panel");
            let i = panel.draft_keys.iter().position(|k| k == "lower_headset_stack").expect("field");
            panel.draft[i] = "abc".into();
            assert!(!app(&mut h).apply_panel(), "{size:?}: accepted");
            steps(&mut h);
            let before = typed(&mut h);
            deferred::MODULE.set(Status::Ready);
            deferred::TEXTS.set(Status::Ready);
            steps(&mut h);
            assert!(ctx.data(|d| d.get_temp::<Waiting>(waiting_id())).is_none(), "{size:?}: still waiting");
            assert_eq!(typed(&mut h), before, "{size:?}");
        }
    }

    /// A refused field keeps its outline when the module adds rows above it, and a refusal
    /// that still waits for its wording stays the panel's.
    #[test]
    fn a_marked_field_stays_marked_when_rows_arrive_above_it() {
        type State = Option<BikeCraftApp>;
        type H = egui_kittest::Harness<'static, State>;
        fn app(h: &mut H) -> &mut BikeCraftApp {
            h.state_mut().as_mut().unwrap()
        }
        fn steps(h: &mut H) {
            for _ in 0..8 {
                h.step();
            }
        }
        let set = |status| {
            deferred::MODULE.set(status);
            deferred::TEXTS.set(status);
        };
        set(Status::Ready);
        let mut h: H = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut State| {
                app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), crate::settings::Settings::default(), false)).ui(ui)
            },
            None,
        );
        h.step();
        app(&mut h).open_sample();
        steps(&mut h);
        set(Status::Loading);
        app(&mut h).open_command("headset");
        steps(&mut h);
        let row = |h: &mut H| app(h).panel().and_then(|p| p.draft_keys.iter().position(|k| k == "lower_headset_stack")).expect("field");
        let before = row(&mut h);
        let panel = app(&mut h).panel_mut().expect("panel");
        panel.draft[before] = "abc".into();
        panel.error = Some("refused".into());
        panel.error_field = Some(before);
        panel.failed = Some(Box::new(crate::engine::Fail { text: "message".into(), core: Some(Some(Box::default())), ..Default::default() }));
        set(Status::Ready);
        app(&mut h).applied_i18n = u64::MAX;
        app(&mut h).refresh_late();
        let after = row(&mut h);
        assert_ne!(after, before, "no row arrived above the field");
        let p = app(&mut h).panel().expect("panel");
        assert_eq!((p.draft[after].as_str(), p.error.as_deref(), p.error_field), ("abc", Some("refused"), Some(after)));
        assert!(p.wording_due(), "the waiting wording is dropped");
    }

    /// The second module changes nothing the user did meanwhile: typed text, applied and
    /// refused or still being typed, the error and its field, the focus, the caret.
    #[test]
    fn the_late_module_changes_nothing_the_user_did() {
        type State = Option<BikeCraftApp>;
        type H = egui_kittest::Harness<'static, State>;
        fn app(h: &mut H) -> &mut BikeCraftApp {
            h.state_mut().as_mut().unwrap()
        }
        let steps = |h: &mut H| {
            for _ in 0..8 {
                h.step();
            }
        };
        let set = |status| {
            deferred::MODULE.set(status);
            deferred::TEXTS.set(status);
        };
        let open = |size| {
            set(Status::Ready);
            let mut h = egui_kittest::Harness::builder().with_size(size).build_ui_state(
                |ui, app: &mut State| {
                    app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), crate::settings::Settings::default(), false)).ui(ui)
                },
                None,
            );
            h.step();
            app(&mut h).open_sample();
            for _ in 0..4 {
                h.step();
            }
            h
        };
        let key = |h: &H, key, modifiers| {
            for pressed in [true, false] {
                h.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
            }
        };
        let state = |h: &mut H| {
            let focused = h.ctx.memory(|m| m.focused());
            let caret = focused.and_then(|id| egui::TextEdit::load_state(&h.ctx, id)).and_then(|s| s.cursor.char_range());
            let p = app(h).panel().expect("panel");
            let at = p.focus.and_then(|i| p.draft_keys.get(i).cloned());
            let keys = p.draft_keys.iter().cloned().chain((p.draft_keys.len()..p.draft.len()).map(|i| i.to_string()));
            let typed: Vec<(String, String)> = keys.zip(p.draft.iter().cloned()).collect();
            (p.cmd, typed, p.error.clone(), at, focused, caret.map(|c| (c.primary.index, c.secondary.index)))
        };
        // The outlined field, by key: rows move.
        let outline = |h: &mut H| {
            let p = app(h).panel().expect("panel");
            p.error_field.map(|i| p.draft_keys.get(i).cloned().unwrap_or_else(|| i.to_string()))
        };
        let sample = open(vec2(1440.0, 900.0));
        let drawing = &sample.state().as_ref().unwrap().doc().drawing;
        let components: Vec<Node> = (drawing.nodes.iter().chain(&drawing.component_nodes))
            .filter(|n| matches!(node_tap(n), Some(Tap::Component(..))))
            .cloned()
            .collect();
        let (mut tried, mut refused, mut failed) = (std::collections::BTreeSet::new(), 0, Vec::new());
        // Every component number on the drawing, then panels opened from the menu.
        let menu = [
            "headset",
            "wheels",
            "chainrings",
            "chain",
            "cranks",
            "derailleurs",
            "stem",
            "seatpost",
            "saddle",
            "handlebar",
            "brakes",
            "chainline",
            "gear_table",
            "primary",
        ];
        let readings = sd::LABELS.iter().map(|l| Err((l.0, true)));
        let ways: Vec<Result<&Node, (&'static str, bool)>> =
            components.iter().map(Ok).chain(menu.map(|cmd| Err((cmd, false)))).chain(readings).collect();
        for size in [vec2(390.0, 844.0), vec2(844.0, 390.0), vec2(1440.0, 900.0)] {
            for way in &ways {
                let name = way.map_or_else(|(id, label)| format!("{id} label {label}"), |node| node.id.clone());
                for apply in [false, true] {
                    let mut h = open(size);
                    set(Status::Loading);
                    let ctx = h.ctx.clone();
                    match way {
                        Ok(node) => open_tap(app(&mut h), &ctx, node_tap(node).unwrap()),
                        Err((id, true)) => open_tap(app(&mut h), &ctx, Tap::Reading(id)),
                        Err((cmd, false)) => {
                            // The sample has no drivetrain.
                            let geared = include_str!("../../../../examples/gravel-drivetrain.json");
                            assert!(app(&mut h).load(serde_json::from_str(geared).unwrap(), None, "opened", true));
                            steps(&mut h);
                            app(&mut h).open_command(cmd);
                        }
                    }
                    steps(&mut h);
                    if app(&mut h).panel().is_none() {
                        println!("no panel: {size} {name}");
                        continue;
                    }
                    let typed_into = |h: &H, id| h.ctx.memory(|m| m.has_focus(id)) && h.ctx.read_response(id).is_some();
                    // A tap leaves the focus on its field; a menu leaves it on any control.
                    if way.err().is_some_and(|w| !w.1) || !h.ctx.memory(|m| m.focused()).is_some_and(|id| typed_into(&h, id)) {
                        // Else the first number the panel already has.
                        let p = app(&mut h).panel().expect("panel");
                        let keys = p.draft_keys.clone();
                        let form = app(&mut h).form();
                        let number = |k: &String| {
                            form.as_ref().and_then(|f| f.field(k)).is_some_and(|f| matches!(f.kind, crate::forms::Kind::Number { .. }))
                        };
                        let numbers = keys.iter().filter(|k| number(k));
                        let ids: Vec<Id> = numbers.map(|k| Id::NULL.with(("form-field", k.as_str()))).collect();
                        let Some(id) = ids.into_iter().find(|id| h.ctx.read_response(*id).is_some()) else {
                            println!("no number: {size} {name}");
                            continue;
                        };
                        h.ctx.memory_mut(|m| m.request_focus(id));
                        steps(&mut h);
                        if !typed_into(&h, id) {
                            println!("no focus: {size} {name}");
                            continue;
                        }
                    }
                    key(&h, egui::Key::A, egui::Modifiers::COMMAND);
                    h.event(egui::Event::Text("9999".into()));
                    steps(&mut h);
                    if apply {
                        key(&h, egui::Key::Enter, Default::default());
                        steps(&mut h);
                    }
                    if app(&mut h).panel().is_none() {
                        println!("closed: {size} {name}");
                        continue;
                    }
                    let before = state(&mut h);
                    let outlined = outline(&mut h);
                    if before.1.iter().any(|row| row.1 == "9999") {
                        println!("typed {}", before.0);
                    }
                    refused += usize::from(before.2.is_some());
                    tried.insert(before.0);
                    set(Status::Ready);
                    // On the web the module's texts arrive with it.
                    app(&mut h).applied_i18n = u64::MAX;
                    steps(&mut h);
                    let after = state(&mut h);
                    // Rows and a caret that only the module brought are not the user's.
                    let mut kept = after.clone();
                    kept.1.retain(|row| before.1.iter().any(|b| b.0 == row.0));
                    if before.5.is_none() {
                        kept.5 = None;
                    }
                    let still_outlined = outline(&mut h);
                    // A general sentence may give way to the rule's own: the one the same
                    // Apply gives now that the module is here, for the same field.
                    if after.2 != before.2 && before.2.as_deref() == Some(app(&mut h).lang().t("refusal.fallback")) {
                        app(&mut h).apply_panel();
                        steps(&mut h);
                        let own = app(&mut h).panel().and_then(|p| p.error.clone());
                        if own.is_some() && own == after.2 && outline(&mut h) == outlined {
                            kept.2 = before.2.clone();
                        }
                    }
                    if kept != before || still_outlined != outlined {
                        failed.push(format!("{size} {name} apply {apply}:\n  {outlined:?} {before:?}\n  {still_outlined:?} {after:?}"));
                    }
                }
            }
        }
        set(Status::Ready);
        println!("{tried:?} refused {refused}");
        assert!(tried.len() > 1 && refused > 0, "{tried:?}, {refused} refused");
        assert!(failed.is_empty(), "{}:\n{}", failed.len(), failed.join("\n"));
    }

    /// Nor an open list, the panel's scroll or the field's own undo.
    #[test]
    fn the_late_module_keeps_list_scroll_and_undo() {
        use egui_kittest::kittest::Queryable;
        type State = Option<BikeCraftApp>;
        type H = egui_kittest::Harness<'static, State>;
        fn app(h: &mut H) -> &mut BikeCraftApp {
            h.state_mut().as_mut().unwrap()
        }
        let steps = |h: &mut H| {
            for _ in 0..8 {
                h.step();
            }
        };
        let set = |status| {
            deferred::MODULE.set(status);
            deferred::TEXTS.set(status);
        };
        let key = |h: &H, key, modifiers| {
            for pressed in [true, false] {
                h.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
            }
        };
        let open = || {
            set(Status::Ready);
            let mut h = egui_kittest::Harness::builder().with_size(vec2(844.0, 390.0)).build_ui_state(
                |ui, app: &mut State| {
                    app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), crate::settings::Settings::default(), false)).ui(ui)
                },
                None,
            );
            h.step();
            app(&mut h).open_sample();
            steps(&mut h);
            set(Status::Loading);
            let ctx = h.ctx.clone();
            let drawing = &app(&mut h).doc().drawing;
            let mut nodes = drawing.nodes.iter().chain(&drawing.component_nodes);
            let tap = node_tap(nodes.find(|n| n.id == "component/fork/fork_length").expect("fork handle")).unwrap();
            open_tap(app(&mut h), &ctx, tap);
            steps(&mut h);
            h
        };
        let arrive = |h: &mut H| {
            set(Status::Ready);
            app(h).applied_i18n = u64::MAX;
            steps(h);
        };
        let field = Id::NULL.with(("form-field", "fork_length"));
        let text = |h: &mut H| app(h).panel().map(|p| p.draft.clone()).unwrap();

        // The field's undo still takes the typing back.
        let mut h = open();
        let before = text(&mut h);
        key(&h, egui::Key::A, egui::Modifiers::COMMAND);
        h.event(egui::Event::Text("9999".into()));
        steps(&mut h);
        arrive(&mut h);
        key(&h, egui::Key::Z, egui::Modifiers::COMMAND);
        steps(&mut h);
        assert_eq!(text(&mut h), before, "undo");

        // A panel scrolled away from the tapped field stays there.
        let mut h = open();
        let at = |h: &mut H| h.ctx.read_response(field).map(|r| r.rect.top()).expect("field");
        let start = at(&mut h);
        h.event(egui::Event::PointerMoved(h.ctx.read_response(field).unwrap().rect.center()));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -80.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        });
        steps(&mut h);
        let scrolled = at(&mut h);
        assert_ne!(scrolled, start, "the panel did not scroll");
        arrive(&mut h);
        assert_eq!(at(&mut h), scrolled, "scroll");

        // An open list stays open.
        let mut h = open();
        h.get_by_role(egui::accesskit::Role::ComboBox).click();
        steps(&mut h);
        assert!(egui::Popup::is_any_open(&h.ctx), "the list did not open");
        arrive(&mut h);
        assert!(egui::Popup::is_any_open(&h.ctx), "list");
        set(Status::Ready);
    }
}

#[cfg(test)]
mod title_tests {
    use super::*;

    fn layout(title: &str, max_w: f32) -> std::sync::Arc<egui::Galley> {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx, None);
        let mut out = None;
        let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
            out = Some(header_title(ui.painter(), title, max_w, Color32::WHITE));
        });
        full.textures_delta.clear();
        out.expect("galley")
    }

    fn rows(g: &egui::Galley) -> Vec<String> {
        g.rows.iter().map(|r| r.text().trim().to_owned()).collect()
    }

    #[test]
    fn a_title_that_fits_stays_one_full_size_row() {
        let g = layout("Reach", 204.0);
        assert_eq!(rows(&g), ["Reach"]);
        assert_eq!(g.job.sections[0].format.font_id.size, size::FONT_HEADING);
    }

    #[test]
    fn two_words_take_two_rows_broken_at_the_space() {
        let g = layout("Cinematica della sospensione", 170.0);
        assert!(g.rows.len() == 2 && !g.elided, "{:?}", rows(&g));
        assert_eq!(rows(&g).join(" "), "Cinematica della sospensione");
        assert!(g.size().y <= panels::HEADER_HEIGHT, "{:?}", g.size());
    }

    #[test]
    fn a_long_word_shrinks_instead_of_breaking() {
        let full = layout("Zeichnungseinstellungen", 1000.0).size().x;
        let g = layout("Zeichnungseinstellungen", full - 4.0);
        assert_eq!(rows(&g), ["Zeichnungseinstellungen"]);
        assert!(g.job.sections[0].format.font_id.size < size::FONT_HEADING);
    }

    #[test]
    fn an_overlong_title_ends_in_an_ellipsis_at_the_small_size() {
        let g = layout("Schablone Rahmentasche mit verlängertem Zuschnitt und Zusatz", 120.0);
        assert!(g.rows.len() <= 2 && g.elided);
        assert_eq!(g.job.sections[0].format.font_id.size, TITLE_MIN);
        assert!(g.size().y <= panels::HEADER_HEIGHT, "{:?}", g.size());
    }
}

#[cfg(test)]
mod tap_tests {
    use super::*;

    /// Every routed component handle has a field; only a tube's fallback is drawn small.
    #[test]
    fn only_handles_without_a_number_are_drawn_small() {
        let part = |id: &str, key: &str| no_number(&Tap::Component(id.into(), key.into()));
        assert!(no_number(&Tap::Tube("top_tube".into())));
        assert!(!part("saddle", "exposed_length_mm") && !part("stem", "spacer_stack_mm"));
        assert!(!part("post", "exposed_length_mm") && !part("headset", "spacer_stack_mm"));
        assert!(!part("saddle", "saddle_fore_aft_mm") && !no_number(&Tap::Reading("top_tube")));
    }
}
