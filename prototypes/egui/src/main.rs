//! Phase 0 (a'): the GPUI prototype's twin, built with egui/eframe.
//!
//! The engine solves the frame, `proto-adapter` turns the Studio SVG into
//! paths, `raster` paints them into a texture (tiny-skia) and egui lays out
//! the Studio-like chrome: dark project bar, geometry and metric cards, side
//! view with a draggable top-tube dimension, status line. Native macOS menu
//! bar through `muda`; Open/Save through `rfd`; Italian/English; light/dark.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod io;
#[cfg(target_os = "macos")]
mod menu;
mod raster;
mod theme;

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Layout, Margin, Panel, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};
use io::{Action, Msg};
use proto_adapter::{Dimension, Drawing, Engine};
use serde_json::Value;
use theme::Palette;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    It,
    En,
}

impl Lang {
    fn code(self) -> &'static str {
        match self {
            Lang::It => "it",
            Lang::En => "en",
        }
    }
    pub fn t(self, key: &str) -> &'static str {
        let it = self == Lang::It;
        match key {
            "open" => if it { "Apri…" } else { "Open…" },
            "save" => if it { "Salva…" } else { "Save…" },
            "quit" => if it { "Esci da BikeCraft" } else { "Quit BikeCraft" },
            "view" => if it { "Vista" } else { "View" },
            "theme" => if it { "Tema chiaro / scuro" } else { "Light / dark theme" },
            "dark" => if it { "Scuro" } else { "Dark" },
            "light" => if it { "Chiaro" } else { "Light" },
            "geometry" => if it { "Geometria" } else { "Geometry" },
            "reach" => "Reach",
            "top_tube" => if it { "Tubo orizzontale" } else { "Top tube" },
            "drag_hint" => if it { "Trascina la quota sul disegno" } else { "Drag the dimension on the drawing" },
            "enter_hint" => if it { "Invio per applicare · 100–700 mm" } else { "Enter to apply · 100–700 mm" },
            "figures" => if it { "Valori risultanti" } else { "Resulting values" },
            "stack_mm" => "Stack",
            "wheelbase_mm" => if it { "Passo" } else { "Wheelbase" },
            "effective_head_angle_deg" => if it { "Angolo sterzo" } else { "Head angle" },
            "trail_mm" => "Trail",
            "standover_mm" => "Standover",
            "bb_height_mm" => if it { "Altezza movimento" } else { "BB height" },
            "side" => if it { "Vista laterale" } else { "Side view" },
            "solve" => if it { "motore" } else { "engine" },
            "paint" => if it { "disegno" } else { "paint" },
            "step" => if it { "passo" } else { "step" },
            "saved" => if it { "Salvato" } else { "Saved" },
            "opened" => if it { "Aperto" } else { "Opened" },
            "prototype" => if it { "Prototipo nativo · egui" } else { "Native prototype · egui" },
            _ => "?",
        }
    }
}

/// Milliseconds on a monotonic clock, on native and in the browser.
fn now_ms() -> f64 {
    #[cfg(not(target_family = "wasm"))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
    }
    #[cfg(target_family = "wasm")]
    web_sys::window().and_then(|w| w.performance()).map_or(0.0, |p| p.now())
}

struct Drag {
    start_x: f32,
    start_value: f64,
    base: Value,
    dimension: Dimension,
}

struct Raster {
    texture: Option<egui::TextureHandle>,
    key: (u64, u32, u32, u32),
    ms: f64,
}

/// Scripted drag used to measure per-step latency without a human (`BIKECRAFT_PROTO_BENCH=<steps>`).
struct Bench {
    steps: usize,
    done: usize,
    pending: bool,
    samples: Vec<[f64; 4]>, // engine, convert, raster, total
    cpu: Vec<f64>,
    base: Option<(Value, Dimension)>,
}

struct App {
    engine: Engine,
    document: Value,
    drawing: Drawing,
    prepared: Vec<raster::Prepared>,
    generation: u64,
    lang: Lang,
    pal: Palette,
    reach_text: String,
    drag: Option<Drag>,
    status: String,
    error: bool,
    path: Option<PathBuf>,
    raster: Raster,
    step_started: Option<f64>,
    step_ms: f64,
    pre_ms: f64,
    log: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    bench: Option<Bench>,
    #[cfg(target_os = "macos")]
    menu: Option<menu::NativeMenu>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let dark = env("BIKECRAFT_PROTO_THEME").as_deref() == Some("dark");
        let lang = if env("BIKECRAFT_PROTO_LANG").as_deref() == Some("en") { Lang::En } else { Lang::It };
        let pal = Palette::new(dark);
        theme::apply(&cc.egui_ctx, &pal);
        let engine = Engine::new().expect("engine");
        let document = Engine::sample_document();
        let drawing = engine.side(&document, lang.code()).expect("sample drawing");
        let (tx, rx) = channel();
        let bench = env("BIKECRAFT_PROTO_BENCH")
            .and_then(|s| s.parse().ok())
            .map(|steps| Bench { steps, done: 0, pending: false, samples: vec![], cpu: vec![], base: None });
        #[cfg(target_os = "macos")]
        let menu = Some(menu::NativeMenu::install(lang, tx.clone(), cc.egui_ctx.clone()));
        let mut app = Self {
            engine,
            document,
            prepared: raster::prepare(&drawing),
            reach_text: format!("{:.1}", drawing.reach),
            drawing,
            generation: 0,
            lang,
            pal,
            drag: None,
            status: String::new(),
            error: false,
            path: None,
            raster: Raster { texture: None, key: (u64::MAX, 0, 0, 0), ms: 0.0 },
            step_started: None,
            step_ms: 0.0,
            pre_ms: 0.0,
            log: env("BIKECRAFT_PROTO_LOG").is_some(),
            tx,
            rx,
            bench,
            #[cfg(target_os = "macos")]
            menu,
        };
        app.status.clear();
        app
    }

    fn message(&mut self, text: impl Into<String>, error: bool) {
        self.status = text.into();
        self.error = error;
    }

    fn set_drawing(&mut self, d: Drawing) {
        self.prepared = raster::prepare(&d);
        self.generation += 1;
        self.drawing = d;
    }

    fn redraw(&mut self) {
        let t = now_ms();
        match self.engine.side(&self.document, self.lang.code()) {
            Ok(d) => {
                // The adapter has no clock on wasm: time the whole call here instead.
                #[cfg(target_family = "wasm")]
                let d = Drawing {
                    solve_micros: ((now_ms() - t) * 1000.0) as u128,
                    ..d
                };
                #[cfg(not(target_family = "wasm"))]
                let _ = t;
                self.set_drawing(d)
            }
            Err(e) => self.message(e, true),
        }
    }

    fn commit_reach(&mut self) {
        let text = self.reach_text.clone();
        let Ok(value) = text.trim().replace(',', ".").parse::<f64>() else {
            self.message(format!("Reach: «{text}» ?"), true);
            return;
        };
        if (value - self.drawing.reach).abs() < 1e-6 {
            return;
        }
        match self.engine.set_reach(&self.document, value) {
            Ok(next) => {
                self.document = next;
                self.message("", false);
                self.redraw();
            }
            Err(e) => self.message(e, true),
        }
    }

    /// One scrub step of the top-tube dimension (same engine call as Studio).
    fn scrub_to(&mut self, base: &Value, dim: &Dimension, value: f64) -> Option<[f64; 2]> {
        if self.drawing.dimension.as_ref().is_some_and(|d| (d.value - value).abs() < 1e-6) {
            return None;
        }
        self.step_started = Some(now_ms());
        match self.engine.set_dimension(base, dim, value) {
            Ok(next) => {
                self.document = next;
                self.message("", false);
                self.redraw();
                Some([self.drawing.solve_micros as f64 / 1000.0, self.drawing.convert_micros as f64 / 1000.0])
            }
            Err(e) => {
                // Keep the last valid drawing, show the engine's message.
                self.message(e, true);
                self.step_started = None;
                None
            }
        }
    }

    fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        #[cfg(target_os = "macos")]
        if let Some(m) = &self.menu {
            m.localise(lang);
        }
        self.redraw();
    }

    fn run(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Open => io::pick_open(self.tx.clone(), ctx.clone(), self.path.clone()),
            Action::Save => {
                let bytes = serde_json::to_vec_pretty(&self.document).unwrap_or_default();
                io::pick_save(self.tx.clone(), ctx.clone(), self.path.clone(), bytes);
            }
            Action::ToggleTheme => {
                self.pal = Palette::new(!self.pal.dark);
                theme::apply(ctx, &self.pal);
            }
            Action::LangIt => self.set_lang(Lang::It),
            Action::LangEn => self.set_lang(Lang::En),
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    fn pump(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Action(a) => self.run(a, ctx),
                Msg::Opened { label, path, bytes } => match serde_json::from_slice::<Value>(&bytes) {
                    Ok(doc) => {
                        self.document = doc;
                        let shown = path.as_ref().map_or(label, |p| p.display().to_string());
                        self.message(format!("{}: {shown}", self.lang.t("opened")), false);
                        self.path = path;
                        self.redraw();
                    }
                    Err(e) => self.message(e.to_string(), true),
                },
                Msg::Saved { label, path } => {
                    let shown = path.as_ref().map_or(label, |p| p.display().to_string());
                    self.message(format!("{}: {shown}", self.lang.t("saved")), false);
                    if path.is_some() {
                        self.path = path;
                    }
                }
                Msg::Failed(e) => self.message(e, true),
            }
        }
    }

    // ----- chrome ---------------------------------------------------------------

    fn project_bar(&mut self, ui: &mut Ui) {
        let (lang, p) = (self.lang, self.pal);
        let name = if self.drawing.name.is_empty() { "—".to_string() } else { self.drawing.name.clone() };
        ui.horizontal_centered(|ui| {
            ui.add_space(6.0);
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 5.0, Color32::from_rgb(0x8f, 0xb0, 0xff));
            ui.label(RichText::new("BikeCraft").font(FontId::new(15.0, theme::semibold())).color(p.bar_text));
            vline(ui, &p);
            ui.label(RichText::new(name).color(p.bar_text));
            chip(ui, &p, lang.t("prototype"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                let theme_label = if self.pal.dark { lang.t("light") } else { lang.t("dark") };
                if bar_button(ui, &p, theme_label, false, true).clicked() {
                    self.run_later(Action::ToggleTheme);
                }
                ui.add_space(4.0);
                // IT | EN segmented toggle (laid out right to left: EN first).
                let (rect, _) = ui.allocate_exact_size(Vec2::new(72.0, 28.0), Sense::hover());
                ui.painter().rect(rect, CornerRadius::same(6), Color32::from_white_alpha(10), Stroke::new(1.0, p.bar_line), StrokeKind::Inside);
                for (i, (text, l)) in [("IT", Lang::It), ("EN", Lang::En)].into_iter().enumerate() {
                    let seg = Rect::from_min_size(rect.min + Vec2::new(i as f32 * 36.0, 0.0), Vec2::new(36.0, 28.0)).shrink(2.0);
                    let r = ui.interact(seg, Id::NULL.with(("lang", text)), Sense::click());
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lang == l, text));
                    let selected = lang == l;
                    let hover = r.hovered() && !selected;
                    if selected {
                        ui.painter().rect_filled(seg, CornerRadius::same(4), p.bar_text);
                    } else if hover {
                        ui.painter().rect_filled(seg, CornerRadius::same(4), Color32::from_white_alpha(18));
                    }
                    let col = if selected { p.bar } else { p.bar_muted };
                    ui.painter().text(seg.center(), Align2::CENTER_CENTER, text, FontId::new(12.5, theme::semibold()), col);
                    if r.clicked() {
                        self.run_later(if l == Lang::It { Action::LangIt } else { Action::LangEn });
                    }
                }
                ui.add_space(4.0);
                vline(ui, &p);
                ui.add_space(4.0);
                if bar_button(ui, &p, lang.t("save"), false, false).clicked() {
                    self.run_later(Action::Save);
                }
                if bar_button(ui, &p, lang.t("open"), false, false).clicked() {
                    self.run_later(Action::Open);
                }
            });
        });
    }

    fn run_later(&mut self, action: Action) {
        let _ = self.tx.send(Msg::Action(action));
    }

    fn side_panel(&mut self, ui: &mut Ui) {
        let (lang, p) = (self.lang, self.pal);
        let top_tube = self.drawing.dimension.as_ref().map(|d| format!("{:.1} mm", d.value)).unwrap_or_default();
        ui.spacing_mut().item_spacing.y = 12.0;
        card(ui, &p, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(lang.t("geometry")).font(FontId::new(14.0, theme::semibold())));
            ui.horizontal(|ui| {
                let label = ui.label(lang.t("reach"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let id = Id::NULL.with("reach-field");
                    let focused = ui.memory(|m| m.has_focus(id));
                    let stroke = Stroke::new(if focused { 1.5 } else { 1.0 }, if focused { p.accent } else { p.border });
                    let mut commit = false;
                    Frame::new()
                        .fill(p.field)
                        .stroke(stroke)
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.set_width(112.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.label(RichText::new("mm").color(p.muted));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let edit = egui::TextEdit::singleline(&mut self.reach_text)
                                        .id(id)
                                        .frame(Frame::NONE)
                                        .align(Align2::RIGHT_CENTER)
                                        .desired_width(f32::INFINITY);
                                    let r = ui.add(edit).labelled_by(label.id);
                                    // Enter (which ends editing) or leaving the field applies the value.
                                    commit = r.lost_focus();
                                });
                            });
                        });
                    if commit {
                        self.commit_reach();
                    }
                    if !ui.memory(|m| m.has_focus(id)) {
                        self.reach_text = format!("{:.1}", self.drawing.reach);
                    }
                });
            });
            hint(ui, &p, lang.t("enter_hint"));
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(lang.t("top_tube"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(top_tube).font(FontId::new(13.0, theme::medium())).color(p.accent));
                });
            });
            hint(ui, &p, lang.t("drag_hint"));
        });
        card(ui, &p, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new(lang.t("figures")).font(FontId::new(14.0, theme::semibold())));
            ui.add_space(2.0);
            for (k, v) in &self.drawing.metrics {
                let unit = if k.ends_with("_deg") { "°" } else { " mm" };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(lang.t(k)).color(p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{v:.1}{unit}")).font(FontId::new(13.0, theme::medium())));
                    });
                });
            }
        });
    }

    fn stage_panel(&mut self, ui: &mut Ui) {
        let p = self.pal;
        Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.border)).corner_radius(8).show(ui, |ui| {
            let full = ui.available_size();
            ui.set_min_size(full);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (head, _) = ui.allocate_exact_size(Vec2::new(full.x, 36.0), Sense::hover());
            ui.painter().text(
                head.left_center() + Vec2::new(12.0, 0.0),
                Align2::LEFT_CENTER,
                self.lang.t("side"),
                FontId::new(13.0, theme::medium()),
                p.text,
            );
            ui.painter().hline(head.x_range(), head.bottom(), Stroke::new(1.0, p.border));
            let body = ui.allocate_space(Vec2::new(full.x, full.y - 36.0)).1;
            self.paint_drawing(ui, body.shrink(8.0));
        });
    }

    fn paint_drawing(&mut self, ui: &mut Ui, area: Rect) {
        let p = self.pal;
        let [vx, vy, vw, vh] = self.drawing.view_box;
        let ppp = ui.pixels_per_point();
        let max_side = ui.ctx().input(|i| i.max_texture_side) as f32;
        let fit = (area.width() / vw).min(area.height() / vh) * 0.97;
        let px_w = (vw * fit * ppp).round().clamp(1.0, max_side);
        let px_h = (vh * fit * ppp).round().clamp(1.0, max_side);
        let size = Vec2::new(px_w / ppp, px_h / ppp);
        let min = area.center() - size / 2.0;
        let min = egui::pos2((min.x * ppp).round() / ppp, (min.y * ppp).round() / ppp);
        let sheet = Rect::from_min_size(min, size);
        let scale = sheet.width() / vw; // points per millimetre

        let key = (self.generation, px_w as u32, px_h as u32, ppp.to_bits());
        if self.raster.key != key {
            let t = now_ms();
            if let Some(pm) = raster::render(&self.prepared, self.drawing.view_box, px_w as u32, px_h as u32, ppp) {
                let img = egui::ColorImage::from_rgba_premultiplied([px_w as usize, px_h as usize], pm.data());
                match &mut self.raster.texture {
                    Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                    None => {
                        self.raster.texture = Some(ui.ctx().load_texture("drawing", img, egui::TextureOptions::LINEAR));
                    }
                }
            }
            self.raster.ms = now_ms() - t;
            self.raster.key = key;
            self.pre_ms = self.step_started.map_or(0.0, |t0| t - t0);
            if let Some(t0) = self.step_started.take() {
                self.step_ms = now_ms() - t0;
                if self.log {
                    eprintln!(
                        "step engine {:.2} ms convert {:.2} ms pre-raster {:.2} ms raster {:.2} ms total {:.2} ms ({}x{} px)",
                        self.drawing.solve_micros as f64 / 1000.0,
                        self.drawing.convert_micros as f64 / 1000.0,
                        self.pre_ms,
                        self.raster.ms,
                        self.step_ms,
                        px_w,
                        px_h
                    );
                }
            }
        }
        if let Some(tex) = &self.raster.texture {
            egui::Image::new((tex.id(), size)).corner_radius(6).paint_at(ui, sheet);
        }

        // The draggable dimension pill above the top tube.
        let Some(dim) = self.drawing.dimension.clone() else { return };
        let dragging = self.drag.is_some();
        let anchor = sheet.min + Vec2::new((dim.anchor[0] - vx) * scale, (dim.anchor[1] - vy) * scale);
        let label = format!("↔ {} {:.1}", self.lang.t("top_tube"), dim.value);
        let font = FontId::new(13.0, theme::medium());
        let (fg, fill) = if dragging { (Color32::WHITE, p.accent) } else { (p.accent, Color32::WHITE) };
        let g1 = ui.painter().layout_no_wrap(label, font, fg);
        let g2 = ui.painter().layout_no_wrap("mm".into(), FontId::new(11.5, FontId::proportional(1.0).family), fg.gamma_multiply(0.8));
        let width = 14.0 + g1.size().x + 5.0 + g2.size().x + 14.0;
        let pill = Rect::from_center_size(anchor, Vec2::new(width, 30.0));
        let resp = ui.interact(pill, Id::NULL.with("top-tube-dimension"), Sense::drag());
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{} {:.1} mm", self.lang.t("top_tube"), dim.value))
        });
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let painter = ui.painter();
        painter.add(egui::Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(36) }.as_shape(pill, CornerRadius::same(15)));
        painter.rect(pill, CornerRadius::same(15), fill, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        let x0 = pill.min.x + 14.0;
        let cy = pill.center().y;
        let w1 = g1.size().x;
        painter.galley(egui::pos2(x0, cy - g1.size().y / 2.0), g1, fg);
        painter.galley(egui::pos2(x0 + w1 + 5.0, cy - g2.size().y / 2.0 + 0.5), g2, fg);

        #[cfg(target_family = "wasm")]
        publish_stats(pill, self.drawing.reach, dim.value, self.step_ms, self.raster.ms, &self.drawing);

        if resp.drag_started() {
            if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
                self.drag = Some(Drag { start_x: o.x, start_value: dim.value, base: self.document.clone(), dimension: dim.clone() });
            }
        }
        if resp.dragged() {
            if let (Some(pos), Some(drag)) = (ui.input(|i| i.pointer.latest_pos()), self.drag.as_ref()) {
                // Pointer travel in drawing millimetres, rounded to 0.5 mm like Studio's scrub.
                let delta = ((pos.x - drag.start_x) / scale.max(1e-3) * 2.0).round() / 2.0;
                let (base, dimension, value) = (drag.base.clone(), drag.dimension.clone(), drag.start_value + delta as f64);
                self.scrub_to(&base, &dimension, value);
                ui.ctx().request_repaint();
            }
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
    }

    fn status_bar(&self, ui: &mut Ui) {
        let (lang, p) = (self.lang, self.pal);
        let d = &self.drawing;
        let timing = format!(
            "{} {:.1} ms · SVG → path {:.1} ms · {} {:.1} ms · {} {:.1} ms · {} path",
            lang.t("solve"),
            d.solve_micros as f64 / 1000.0,
            d.convert_micros as f64 / 1000.0,
            lang.t("paint"),
            self.raster.ms,
            lang.t("step"),
            self.step_ms,
            d.prims.len()
        );
        ui.horizontal_centered(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new(timing).size(11.5).color(p.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                let color = if self.error { Color32::from_rgb(0xc8, 0x3a, 0x32) } else { p.muted };
                ui.label(RichText::new(&self.status).size(11.5).color(color));
            });
        });
    }

    /// Scripted scrub for `BIKECRAFT_PROTO_BENCH`: sweeps the top tube +-20 mm in 0.5 mm steps.
    fn bench_step(&mut self, ctx: &egui::Context, cpu: Option<f32>) {
        let Some(mut b) = self.bench.take() else { return };
        if b.base.is_none() {
            if let Some(dim) = self.drawing.dimension.clone() {
                b.base = Some((self.document.clone(), dim));
            }
        }
        // The previous step's raster ran in the last frame: record it.
        if b.pending && self.step_started.is_none() {
            if let Some(last) = b.samples.last_mut() {
                last[2] = self.raster.ms;
                last[3] = self.step_ms;
            }
            if let Some(c) = cpu {
                b.cpu.push(c as f64 * 1000.0);
            }
            b.pending = false;
        }
        if b.done >= b.steps && !b.pending {
            let n = b.samples.len() as f64;
            let avg = |i: usize| b.samples.iter().map(|s| s[i]).sum::<f64>() / n;
            let max = |i: usize| b.samples.iter().map(|s| s[i]).fold(0.0, f64::max);
            let frame = if b.cpu.is_empty() { f64::NAN } else { b.cpu.iter().sum::<f64>() / b.cpu.len() as f64 };
            println!(
                "bench steps={} engine avg {:.2} max {:.2} | convert avg {:.2} max {:.2} | raster avg {:.2} max {:.2} | step total avg {:.2} max {:.2} | frame cpu avg {:.2} ms",
                b.samples.len(), avg(0), max(0), avg(1), max(1), avg(2), max(2), avg(3), max(3), frame
            );
            std::process::exit(0);
        }
        if !b.pending && b.done < b.steps {
            if let Some((base, dim)) = b.base.clone() {
                let k = b.done % 80;
                let offset = if k < 40 { (k + 1) as f64 } else { (79 - k) as f64 } * 0.5;
                if let Some(t) = self.scrub_to(&base, &dim, dim.value + offset) {
                    b.samples.push([t[0], t[1], 0.0, 0.0]);
                    b.done += 1;
                    b.pending = true;
                }
            }
        }
        self.bench = Some(b);
        ctx.request_repaint();
    }
}

fn env(name: &str) -> Option<String> {
    #[cfg(not(target_family = "wasm"))]
    return std::env::var(name).ok();
    #[cfg(target_family = "wasm")]
    {
        // `?theme=dark&lang=en` in the page address stands in for the environment.
        let key = name.trim_start_matches("BIKECRAFT_PROTO_").to_lowercase();
        let search = web_sys::window()?.location().search().ok()?;
        search.trim_start_matches('?').split('&').find_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k == key).then(|| v.to_string())
        })
    }
}

fn vline(ui: &mut Ui, p: &Palette) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, 18.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, p.bar_line);
}

fn chip(ui: &mut Ui, p: &Palette, text: &str) {
    let g = ui.painter().layout_no_wrap(text.to_owned(), FontId::new(11.5, egui::FontFamily::Proportional), p.bar_muted);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 16.0, 20.0), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    ui.painter().rect_filled(r, CornerRadius::same(4), p.bar_line);
    ui.painter().galley(r.center() - g.size() / 2.0, g, p.bar_muted);
}

/// Ghost button for the dark project bar; `outlined` adds the theme button's border.
fn bar_button(ui: &mut Ui, p: &Palette, text: &str, _selected: bool, outlined: bool) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.to_owned(), FontId::new(13.0, theme::medium()), p.bar_text);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 22.0, 28.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if resp.is_pointer_button_down_on() {
        Color32::from_white_alpha(34)
    } else if resp.hovered() {
        Color32::from_white_alpha(20)
    } else {
        Color32::TRANSPARENT
    };
    let pt = ui.painter();
    pt.rect_filled(rect, CornerRadius::same(6), fill);
    if outlined {
        pt.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, Color32::from_rgb(0x3a, 0x4d, 0x6e)), StrokeKind::Inside);
    }
    pt.galley(rect.center() - g.size() / 2.0, g, p.bar_text);
    resp
}

fn hint(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(p.muted));
}

fn card<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(8)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(target_family = "wasm")]
        mark_first_frame();
        self.pump(&ctx);
        // Ctrl/Cmd-O and -S for platforms without a native menu (the browser).
        #[cfg(not(target_os = "macos"))]
        {
            use egui::{Key, KeyboardShortcut, Modifiers};
            if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::O))) {
                self.run(Action::Open, &ctx);
            }
            if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::S))) {
                self.run(Action::Save, &ctx);
            }
        }
        self.bench_step(&ctx, frame.info().cpu_usage);
        let p = self.pal;

        Panel::top("bar")
            .exact_size(48.0)
            .frame(Frame::new().fill(p.bar).stroke(Stroke::new(1.0, p.bar_line)))
            .show(ui, |ui| self.project_bar(ui));
        Panel::bottom("status")
            .exact_size(28.0)
            .frame(Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.border)))
            .show(ui, |ui| self.status_bar(ui));
        Panel::left("side")
            .exact_size(300.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.workspace).inner_margin(Margin::same(12)))
            .show(ui, |ui| self.side_panel(ui));
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.workspace).inner_margin(Margin { left: 0, right: 12, top: 12, bottom: 12 }))
            .show(ui, |ui| self.stage_panel(ui));
    }
}

/// Test hook for the browser harness: the pill's position and the latest timings.
#[cfg(target_family = "wasm")]
fn publish_stats(pill: Rect, reach: f64, top_tube: f64, step_ms: f64, raster_ms: f64, d: &Drawing) {
    let Some(w) = web_sys::window() else { return };
    let o = js_sys::Object::new();
    let set = |k: &str, v: f64| {
        let _ = js_sys::Reflect::set(&o, &k.into(), &v.into());
    };
    set("pillX", pill.center().x as f64);
    set("pillY", pill.center().y as f64);
    set("reach", reach);
    set("topTube", top_tube);
    set("stepMs", step_ms);
    set("rasterMs", raster_ms);
    set("solveMs", d.solve_micros as f64 / 1000.0);
    set("convertMs", d.convert_micros as f64 / 1000.0);
    if !js_sys::Reflect::has(&w, &"__bikecraftDrawn".into()).unwrap_or(false) {
        let t = w.performance().map_or(0.0, |p| p.now());
        let _ = js_sys::Reflect::set(&w, &"__bikecraftDrawn".into(), &t.into());
    }
    let _ = js_sys::Reflect::set(&w, &"__bikecraft".into(), &o);
}

#[cfg(target_family = "wasm")]
fn mark_first_frame() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    if !DONE.swap(true, Ordering::Relaxed) {
        if let Some(w) = web_sys::window() {
            let t = w.performance().map_or(0.0, |p| p.now());
            let _ = js_sys::Reflect::set(&w, &"__bikecraftFirstFrame".into(), &t.into());
        }
    }
}

#[cfg(not(target_family = "wasm"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1650.0, 962.0])
            .with_min_inner_size([900.0, 560.0])
            .with_title("BikeCraft"),
        ..Default::default()
    };
    eframe::run_native("BikeCraft egui prototype", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[cfg(target_family = "wasm")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("bikecraft_canvas"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("canvas #bikecraft_canvas");
        let result = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(App::new(cc)))))
            .await;
        if let Err(e) = result {
            web_sys::console::error_1(&e);
        }
    });
}
