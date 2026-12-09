//! The work area: ribbon (built from the command table), floating panels placed by
//! the §3.7 rules, the view of the active workspace with zoom and pan, and the
//! bottom bar. The tree (`tree.rs`), the parameter panel (`form_ui.rs`) and the
//! bottom bar (`bottom.rs`) live in their own files.

use bikecraft_ui_kit::history_bar;
use bikecraft_ui_kit::panels::{self, Edge, Request};
use bikecraft_ui_kit::ribbon::{self, Ribbon};
use bikecraft_ui_kit::theme::{self, size, Tokens};
use bikecraft_ui_kit::{icons, widgets};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, Id, Rect, Sense, Stroke, StrokeKind, Ui};

use crate::app::{mac, BikeCraftApp, Drag, DragTarget, ViewXf, ZOOM_STEP};
use crate::commands::{self, WORKSPACES};
use crate::engine::{Drawing, Engine, Node};
use crate::raster;
use crate::settings::WheelMode;

pub fn show(app: &mut BikeCraftApp, ui: &mut Ui, area: Rect) {
    apply_pending_component(app, ui.ctx());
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
    let open_h = if app.settings.bottom_open { (full_work_h * history_bar::MAX_OPEN_SHARE - history_bar::HEIGHT).max(0.0) } else { 0.0 };
    let bar = Rect::from_min_max(pos2(area.left(), area.bottom() - history_bar::HEIGHT - open_h), area.max);
    let work = Rect::from_min_max(pos2(area.left(), ribbon_rect.bottom()), pos2(area.right(), area.bottom() - history_bar::HEIGHT));
    // Panels stay above the open tables.
    let panel_area = Rect::from_min_max(work.min, pos2(work.right(), bar.top()));

    // Panels (§3.7).
    let prefs = app.prefs();
    // A form that opens as a window (studies, wizard, lab, catalog) takes no side
    // panel: the layout, Fit view and the dimension labels ignore it.
    let (params_content, windowed) = crate::form_ui::panel_content(app);
    let params_open = app.panel().is_some() && !windowed;
    let layout = panels::layout(&Request { work: panel_area, prefs, tree: ws.tree, params_open, params_content });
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
        crate::tree::tree_panel(app, ui, tree, layout.tree_mode, layout.forced_rail);
    }
    if let Some(p) = layout.params {
        crate::form_ui::params_panel(app, ui, p, layout.params_mode);
    } else if windowed {
        // The window places itself on the screen; the rect is not used.
        crate::form_ui::params_panel(app, ui, panel_area, layout.params_mode);
    }

    crate::bottom::bottom_bar(app, ui, bar, open_h);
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
struct Handle {
    node: Node,
    at: egui::Pos2,
    origin: egui::Pos2,
    radius: f32,
}

fn handles(app: &BikeCraftApp, to_screen: &dyn Fn([f32; 2]) -> egui::Pos2, scale: f32) -> Vec<Handle> {
    let drawing = &app.doc().drawing;
    let mut out: Vec<Handle> = Vec::new();
    for node in drawing.nodes.iter().chain(&drawing.component_nodes) {
        if node.component.as_deref() == Some("rider") && !rider_visible(app) {
            continue;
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

type Selectors = Vec<(&'static str, String)>;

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

fn component_name(lang: crate::i18n::Lang, id: &str) -> String {
    // Studio's component-inspector.js `componentName`.
    let (kind, instance) = id.split_once(':').unwrap_or((id, ""));
    let label = match kind {
        "guide" => "cables.guide.title",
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
        "guide" | "route" | "accessory" => format!("{} · {instance}", lang.t(label)),
        _ => lang.t(label).to_owned(),
    }
}

fn component_tooltip(app: &BikeCraftApp, name: &str, id: &str, key: &str) -> String {
    let lang = app.lang();
    let prefix = match id {
        "fork" | "headset" => "geometry.field",
        part if part.starts_with("wheel.") && key.ends_with("_mm") => "wheel",
        part if part.starts_with("wheel.") => "geometry.field",
        part if part.starts_with("chainring:") || part.starts_with("cassette:") => "drive",
        _ => "",
    };
    let label = format!("{prefix}.{key}");
    let rows = &app.doc().drawing.scene["editable_parts"][id]["primary"];
    let value = rows.as_array().and_then(|rows| rows.iter().find(|row| row["key"] == key)).and_then(|row| row["value"].as_f64());
    let Some(value) = value else { return name.to_owned() };
    let field = if lang.has(&label) { lang.t(&label).to_owned() } else { key.replace('_', " ") };
    let value = if key == "teeth" {
        format!("{value:.0}")
    } else if key.ends_with("_deg") {
        format!("{value:.1}°")
    } else {
        let units = app.settings.units;
        format!("{} {}", units.format(value), units.suffix())
    };
    format!("{name} · {field} · {value}")
}

fn pending_component() -> Id {
    Id::NULL.with("drawing-pending-component")
}

fn apply_pending_component(app: &mut BikeCraftApp, ctx: &egui::Context) {
    if app.pending_cmd.is_some() {
        return;
    }
    let pending = ctx.data_mut(|d| d.remove_temp::<(u64, String)>(pending_component()));
    if let Some((doc, id)) = pending {
        if app.doc().id == doc && !app.panel_pending() {
            if let Some((cmd, selectors)) = component_panel(&id) {
                if app.panel().is_some_and(|p| p.cmd == cmd) {
                    set_component_selectors(app, selectors);
                }
            }
        }
    }
}

fn set_component_selectors(app: &mut BikeCraftApp, selectors: Selectors) {
    if !selectors.is_empty() {
        if let Some(panel) = app.panel_mut() {
            panel.sel.extend(selectors.into_iter().map(|(key, value)| (key.to_owned(), value)));
            app.reset_draft();
        }
    }
}

fn open_component(app: &mut BikeCraftApp, ctx: &egui::Context, id: &str) {
    let Some((cmd, selectors)) = component_panel(id) else { return };
    let same = app.panel().is_some_and(|p| p.cmd == cmd && selectors.iter().all(|(k, v)| p.sel.get(*k) == Some(v)));
    if !same && app.panel_pending() {
        app.pending_reading = None;
        app.pending_cmd = Some(cmd);
        ctx.data_mut(|d| d.insert_temp(pending_component(), (app.doc().id, id.to_owned())));
    } else {
        app.open_command(cmd);
        if !same {
            set_component_selectors(app, selectors);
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
        if let Some(pos) = ui.input(|i| i.pointer.latest_pos()) {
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

    let locked = app.doc().drawing.scene["constraints"]["frame_locked"] == true;
    for h in &handles {
        if h.at != h.origin {
            painter.line_segment([h.origin, h.at], Stroke::new(1.0, d.handle.gamma_multiply(0.7)));
        }
        let node = &h.node;
        let component = node.component.as_deref();
        let movable = !locked && !node.drivers.is_empty();
        let hit = Rect::from_center_size(h.at, egui::Vec2::splat((h.radius * 2.0).max(16.0)));
        let available = work.contains(h.at) && !covered.iter().any(|r| r.contains(h.at));
        let dragging = matches!(&app.drag, Some(Drag { target: DragTarget::Node(id), .. }) if *id == node.id);
        let sense = match (component.is_some(), movable) {
            (true, true) => Sense::click_and_drag(),
            (true, false) => Sense::click(),
            (false, true) => Sense::drag(),
            (false, false) => Sense::hover(),
        };
        let response = available.then(|| ui.interact(hit, Id::NULL.with(("node", node.id.as_str())), sense));
        let hovered = response.as_ref().is_some_and(egui::Response::hovered);
        let r = if hovered || dragging { h.radius + 1.5 } else { h.radius };
        if component.is_some() {
            painter.circle(h.at, r + 1.0, d.bg, Stroke::NONE);
            painter.circle(h.at, r, if dragging { d.handle } else { d.bg }, Stroke::new(1.5, d.handle));
        } else {
            painter.circle(h.at, r, d.handle, Stroke::new(1.5, d.bg));
        }
        let Some(resp) = response else { continue };
        let (name, hint, role) = if let Some(id) = component {
            let name = component_name(lang, id);
            let key = node.id.rsplit('/').next().unwrap_or("");
            let title = component_tooltip(app, &name, id, key);
            let hint = if movable { lang.t("vista_component_drag") } else { lang.t("vista_component_open") };
            if resp.clicked() {
                open_component(app, ui.ctx(), id);
            }
            (title, hint, egui::Role::Button)
        } else {
            let names = driver_names(lang, &node.drivers);
            let hint = if movable { lang.t("node_hint") } else { lang.t("drawing.sideLocked") };
            (format!("{} · {names}", lang.t("node_move")), hint, egui::Role::Slider)
        };
        resp.widget_info(|| egui::WidgetInfo::labeled(role, true, &name));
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
        if movable && resp.drag_started() {
            if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
                start_drag(app, DragTarget::Node(node.id.clone()), o, 0.0, node.xy);
            }
        }
    }

    // Follow the pointer: every step solves from the state at the start of the drag.
    if let (Some(pos), false) = (ui.input(|i| i.pointer.latest_pos()), released) {
        drag_to(app, ui.ctx(), pos, scale);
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
fn drag_to(app: &mut BikeCraftApp, ctx: &egui::Context, pos: egui::Pos2, scale: f32) {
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
    let component = matches!(&drag.target, DragTarget::Node(id) if id.starts_with("component/"));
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
            if component {
                ctx.data_mut(|d| d.remove::<String>(Id::NULL.with("component-drag-error")));
            }
            app.doc_mut().document = doc;
            app.redraw();
        }
        Err(error) => {
            drag.limited = true;
            if component {
                ctx.data_mut(|d| d.insert_temp(Id::NULL.with("component-drag-error"), error));
            }
        }
    }
}

/// End the drag: one undo step for the whole gesture, if anything changed.
fn finish_drag(app: &mut BikeCraftApp, ctx: &egui::Context) {
    let Some(drag) = app.drag.take() else { return };
    let lang = app.lang();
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
                let text = format!("{} · {message}", component_name(lang, part));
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
    } else if drag.limited {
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
            let drawing = &app.doc().drawing;
            drawing.nodes.iter().chain(&drawing.component_nodes).find(|n| n.id == *id).map_or_else(String::new, |node| {
                node.component.as_deref().map_or_else(|| driver_names(lang, &node.drivers), |id| component_name(lang, id))
            })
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

pub(crate) fn panel_header(ui: &Ui, t: &Tokens, rect: Rect, icon: &str, title: &str) {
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

/// Drag the inner edge of a panel to change its width (kept within its limits).
/// A short grip on the edge shows where (§3.7 rule 6); it lights up on hover.
pub(crate) fn resize_handle(app: &mut BikeCraftApp, ui: &Ui, rect: Rect, tree: bool) {
    let prefs = app.prefs();
    let params_on_right = prefs.params_edge == Edge::Right;
    let inner_left = if tree { params_on_right } else { !params_on_right };
    let x = if inner_left { rect.right() } else { rect.left() };
    let handle = Rect::from_center_size(pos2(x, rect.center().y), vec2(10.0, rect.height() - 24.0));
    let resp = ui.interact(handle, Id::NULL.with(("panel-resize", tree)), Sense::drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, app.lang().t("resize_panel")));
    let live = resp.hovered() || resp.dragged();
    grip(ui, &app.tokens, x, rect.center().y, live);
    if live {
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

/// The resize grip: a short pill centred on an edge.
fn grip(ui: &Ui, t: &Tokens, x: f32, y: f32, live: bool) {
    let pill = Rect::from_center_size(pos2(x, y), vec2(4.0, 32.0));
    let fill = if live { t.accent } else { t.control_border };
    ui.painter().rect(pill, CornerRadius::same(2), fill, Stroke::new(1.0, t.panel), StrokeKind::Outside);
}

/// The panel a header drag moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Moving {
    Tree,
    Params,
}

/// Move a panel by its header (§3.7 rule 6). The panel follows the pointer,
/// docks to the edge nearer its centre (the tree and the parameter panel always
/// take opposite edges), snaps flush within [`panels::SNAP`] and keeps to the
/// room rule 3 leaves, so it can never end up off-screen. Only the remembered
/// layout changes, never the view (rule 2).
pub(crate) fn header_drag(app: &mut BikeCraftApp, ui: &Ui, head: Rect, rect: Rect, which: Moving) {
    let id = Id::NULL.with(("panel-move", which));
    let resp = ui.interact(head, id, Sense::drag());
    if resp.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.min);
        ui.ctx().data_mut(|d| d.insert_temp(id, origin - rect.min));
    }
    if !resp.dragged() {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        return;
    }
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    let (Some(layout), Some(pointer)) = (app.probe.layout, resp.interact_pointer_pos()) else { return };
    let grab: egui::Vec2 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
    let min = pointer - grab;
    let inner = layout.work.shrink(panels::EDGE_GAP);
    let w = rect.width();
    let edge = panels::dock_edge(layout.work, min.x + w / 2.0);
    let inset = match edge {
        Edge::Left => min.x - inner.left(),
        Edge::Right => inner.right() - (min.x + w),
    };
    let floating = layout.params_mode == panels::ParamsMode::Floating;
    let before = app.prefs();
    let mut p = before;
    match which {
        Moving::Tree => {
            let room = layout.slack - if floating { layout.params_inset } else { 0.0 };
            p.tree_inset = panels::snap(inset.min(room));
            p.params_edge = edge.other();
        }
        Moving::Params => {
            let room = if floating { layout.slack - layout.tree_inset } else { inner.width() - w };
            p.params_inset = panels::snap(inset.min(room));
            p.params_edge = edge;
            if floating {
                p.params_drop = panels::snap((min.y - inner.top()).min(inner.height() - rect.height()));
            }
        }
    }
    if p != before {
        app.set_prefs(p);
    }
}

/// Move a window by its header and resize it by its side edges (§3.7): the
/// width stays within [`panels::WINDOW`], the window on screen. Updates `prefs`
/// (the caller stores them); the new place shows from the next frame.
pub(crate) fn window_moves(ui: &Ui, t: &Tokens, key: &str, head: Rect, rect: Rect, prefs: &mut panels::PanelPrefs) {
    let screen = ui.ctx().content_rect();
    let mut p = *prefs;
    let mv = ui.interact(head, Id::NULL.with(("window-move", key)), Sense::drag());
    if mv.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        let d = mv.drag_delta();
        p.window_offset = [p.window_offset[0] + d.x, p.window_offset[1] + d.y];
    } else if mv.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    for (side, x) in [(-1.0_f32, rect.left()), (1.0, rect.right())] {
        let handle = Rect::from_center_size(pos2(x, rect.center().y), vec2(10.0, rect.height() - 2.0 * panels::HEADER_HEIGHT));
        let resp = ui.interact(handle, Id::NULL.with(("window-resize", key, side as i8)), Sense::drag());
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
