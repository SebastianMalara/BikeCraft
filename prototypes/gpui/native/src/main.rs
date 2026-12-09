//! Phase 0 (a): BikeCraft side drawing in a native GPUI window.
//!
//! One code path for macOS, Linux, Windows and (Phase 0 (b)) the browser:
//! the engine solves the frame, the adapter turns the Studio SVG into paths,
//! GPUI paints them. A draggable top-tube length dimension uses the same
//! engine call as Studio's dimension scrub; a number field edits the reach;
//! File > Open/Save use the system dialogs; Italian and English; light and
//! dark theme. The layout follows Studio: dark project bar, parameter card
//! next to the drawing, status line.
#![cfg_attr(target_family = "wasm", no_main)]

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    actions, canvas, div, hsla, point, prelude::*, px, quad, rgb, size, AnyElement, App, Bounds,
    Context, Entity, FocusHandle, Global, Hsla, KeyBinding, LineCap, LineJoin, Menu, MenuItem,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, PathPromptOptions,
    PathStyle, Pixels, Point, SharedString, StrokeOptions, WeakEntity, Window, WindowBounds,
    WindowOptions,
};
use gpui_component::button::{Button, ButtonGroup, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme, Root, Selectable, Sizable, Theme, ThemeMode};
use proto_adapter::{Cap, Dimension, Drawing, Engine, Prim, Rgba, Seg};
use serde_json::Value;

actions!(bikecraft_proto, [Quit, OpenProject, SaveProject, LangIt, LangEn, ToggleTheme]);

#[derive(Clone, Copy, PartialEq)]
enum Lang {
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
    fn t(self, key: &str) -> &'static str {
        let it = self == Lang::It;
        match key {
            "file" => "File",
            "open" => if it { "Apri…" } else { "Open…" },
            "save" => if it { "Salva…" } else { "Save…" },
            "quit" => if it { "Esci da BikeCraft" } else { "Quit BikeCraft" },
            "language" => if it { "Lingua" } else { "Language" },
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
            "saved" => if it { "Salvato" } else { "Saved" },
            "opened" => if it { "Aperto" } else { "Opened" },
            "prototype" => if it { "Prototipo nativo · GPUI" } else { "Native prototype · GPUI" },
            _ => "?",
        }
    }
}

/// How the drawing's view box maps into the canvas, in pixels.
#[derive(Clone, Copy, Default, PartialEq)]
struct Fit {
    origin: [f32; 2],
    scale: f32,
    vb: [f32; 2],
}

impl Fit {
    fn to_px(&self, p: [f32; 2]) -> Point<Pixels> {
        point(
            px(self.origin[0] + (p[0] - self.vb[0]) * self.scale),
            px(self.origin[1] + (p[1] - self.vb[1]) * self.scale),
        )
    }
}

struct Drag {
    start_x: f32,
    start_value: f64,
    base: Value,
    dimension: Dimension,
}

struct ProtoApp {
    engine: Rc<Engine>,
    document: Value,
    drawing: Drawing,
    lang: Lang,
    reach_input: Entity<InputState>,
    fit: Rc<Cell<Fit>>,
    stage_origin: Rc<Cell<Point<Pixels>>>,
    paint_micros: Rc<Cell<u128>>,
    drag: Option<Drag>,
    status: SharedString,
    error: bool,
    path: Option<PathBuf>,
    focus: FocusHandle,
}

struct AppView(WeakEntity<ProtoApp>);
impl Global for AppView {}

const ACCENT: u32 = 0x2855d9; // Studio --accent
const SHELL: u32 = 0x111b2b; // Studio --shell
const SHELL_LINE: u32 = 0x263650;
const SHELL_TEXT: u32 = 0xe6ecf6;

impl ProtoApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let engine = Rc::new(Engine::new().expect("engine"));
        let document = Engine::sample_document();
        let drawing = engine.side(&document, "it").expect("sample drawing");
        let reach = format!("{:.1}", drawing.reach);
        let reach_input = cx.new(|cx| InputState::new(window, cx).default_value(reach));
        cx.subscribe_in(&reach_input, window, |this, state, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                let text = state.read(cx).value().to_string();
                this.commit_reach(&text, window, cx);
            }
        })
        .detach();
        Self {
            engine,
            document,
            drawing,
            lang: Lang::It,
            reach_input,
            fit: Rc::new(Cell::new(Fit::default())),
            stage_origin: Rc::new(Cell::new(point(px(0.), px(0.)))),
            paint_micros: Rc::new(Cell::new(0)),
            drag: None,
            status: "".into(),
            error: false,
            path: None,
            focus: cx.focus_handle(),
        }
    }

    fn message(&mut self, text: impl Into<SharedString>, error: bool) {
        self.status = text.into();
        self.error = error;
    }

    fn redraw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.engine.side(&self.document, self.lang.code()) {
            Ok(d) => {
                let reach = format!("{:.1}", d.reach);
                self.drawing = d;
                self.reach_input.update(cx, |s, cx| s.set_value(reach, window, cx));
            }
            Err(e) => self.message(e, true),
        }
        cx.notify();
    }

    fn commit_reach(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(value) = text.trim().replace(',', ".").parse::<f64>() else {
            self.message(format!("Reach: «{text}» ?"), true);
            cx.notify();
            return;
        };
        if (value - self.drawing.reach).abs() < 1e-6 {
            return;
        }
        match self.engine.set_reach(&self.document, value) {
            Ok(next) => {
                self.document = next;
                self.message("", false);
                self.redraw(window, cx);
            }
            Err(e) => {
                self.message(e, true);
                cx.notify();
            }
        }
    }

    fn set_lang(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<Self>) {
        self.lang = lang;
        set_menus(lang, cx);
        self.redraw(window, cx);
    }

    fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = if cx.theme().is_dark() { ThemeMode::Light } else { ThemeMode::Dark };
        Theme::change(mode, Some(window), cx);
        apply_accent(cx);
        cx.notify();
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let paths = match rx.await {
                Ok(Ok(Some(paths))) => paths,
                Ok(Err(e)) => {
                    let text = e.to_string();
                    this.update(cx, |this, cx| {
                        this.message(text, true);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                _ => return,
            };
            let Some(path) = paths.into_iter().next() else { return };
            let loaded = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|s| serde_json::from_str::<Value>(&s).map_err(|e| e.to_string()));
            this.update_in(cx, |this, window, cx| match loaded {
                Ok(doc) => {
                    this.document = doc;
                    let text = format!("{}: {}", this.lang.t("opened"), path.display());
                    this.message(text, false);
                    this.path = Some(path);
                    this.redraw(window, cx);
                }
                Err(e) => {
                    this.message(e, true);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self
            .path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .or_else(dirs_home)
            .unwrap_or_else(|| PathBuf::from("."));
        let rx = cx.prompt_for_new_path(&dir, Some("frame.json"));
        let text = serde_json::to_string_pretty(&self.document).unwrap_or_default();
        cx.spawn_in(window, async move |this, cx| {
            let path = match rx.await {
                Ok(Ok(Some(path))) => path,
                Ok(Err(e)) => {
                    let text = e.to_string();
                    this.update(cx, |this, cx| {
                        this.message(text, true);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                _ => return,
            };
            let result = std::fs::write(&path, text);
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        let text = format!("{}: {}", this.lang.t("saved"), path.display());
                        this.message(text, false)
                    }
                    Err(e) => this.message(e.to_string(), true),
                }
                this.path = Some(path);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The dimension pill, in window coordinates.
    fn pill_bounds(&self) -> Option<Bounds<Pixels>> {
        let dim = self.drawing.dimension.as_ref()?;
        let fit = self.fit.get();
        if fit.scale == 0.0 {
            return None;
        }
        let c = fit.to_px(dim.anchor);
        Some(Bounds::new(point(c.x - px(100.), c.y - px(15.)), size(px(200.), px(30.))))
    }

    fn mouse_down(&mut self, e: &MouseDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        let (Some(b), Some(dim)) = (self.pill_bounds(), self.drawing.dimension.clone()) else { return };
        if b.contains(&e.position) {
            self.drag = Some(Drag {
                start_x: f32::from(e.position.x),
                start_value: dim.value,
                base: self.document.clone(),
                dimension: dim,
            });
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn mouse_move(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        let scale = self.fit.get().scale.max(1e-3);
        // Pointer travel in drawing millimetres, rounded to 0.5 mm like Studio's scrub.
        let delta = ((f32::from(e.position.x) - drag.start_x) / scale * 2.0).round() / 2.0;
        let value = drag.start_value + delta as f64;
        if self.drawing.dimension.as_ref().is_some_and(|d| (d.value - value).abs() < 1e-6) {
            return;
        }
        match self.engine.set_dimension(&drag.base, &drag.dimension, value) {
            Ok(next) => {
                self.document = next;
                self.message("", false);
                self.redraw(window, cx);
            }
            Err(e) => {
                self.message(e, true);
                cx.notify();
            }
        }
    }

    fn mouse_up(&mut self, _e: &MouseUpEvent, _w: &mut Window, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    fn project_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang;
        let dark = cx.theme().is_dark();
        let name = if self.drawing.name.is_empty() { "—".to_string() } else { self.drawing.name.clone() };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(px(48.))
            .px_4()
            .bg(rgb(SHELL))
            .border_b_1()
            .border_color(rgb(SHELL_LINE))
            .text_color(rgb(SHELL_TEXT))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size(px(10.)).rounded_full().bg(rgb(0x8fb0ff)))
                    .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child("BikeCraft")),
            )
            .child(div().h(px(18.)).w(px(1.)).bg(rgb(SHELL_LINE)))
            .child(div().text_sm().child(name))
            .child(
                div()
                    .text_xs()
                    .px_2()
                    .py(px(2.))
                    .rounded(px(4.))
                    .bg(rgb(SHELL_LINE))
                    .text_color(rgb(0xb8c6dc))
                    .child(lang.t("prototype")),
            )
            .child(div().flex_1())
            .child(
                Button::new("open")
                    .label(lang.t("open"))
                    .ghost()
                    .small()
                    .text_color(rgb(SHELL_TEXT))
                    .on_click(cx.listener(|this, _, window, cx| this.open(window, cx))),
            )
            .child(
                Button::new("save")
                    .label(lang.t("save"))
                    .ghost()
                    .small()
                    .text_color(rgb(SHELL_TEXT))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            )
            .child(div().h(px(18.)).w(px(1.)).bg(rgb(SHELL_LINE)))
            .child(
                ButtonGroup::new("lang")
                    .small()
                    .child(Button::new("it").label("IT").selected(lang == Lang::It))
                    .child(Button::new("en").label("EN").selected(lang == Lang::En))
                    .on_click(cx.listener(|this, selected: &Vec<usize>, window, cx| {
                        let lang = if selected.first() == Some(&1) { Lang::En } else { Lang::It };
                        this.set_lang(lang, window, cx);
                    })),
            )
            .child(
                Button::new("theme")
                    .label(if dark { lang.t("light") } else { lang.t("dark") })
                    .small()
                    .outline()
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(window, cx))),
            )
    }

    fn side_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang;
        let theme = cx.theme();
        let (fg, muted, border, card) = (theme.foreground, theme.muted_foreground, theme.border, theme.background);
        let top_tube = self
            .drawing
            .dimension
            .as_ref()
            .map(|d| format!("{:.1} mm", d.value))
            .unwrap_or_default();
        let row = |label: &'static str, value: String| -> AnyElement {
            div()
                .flex()
                .justify_between()
                .py(px(5.))
                .text_sm()
                .child(div().text_color(muted).child(label))
                .child(div().text_color(fg).child(value))
                .into_any_element()
        };
        let figures: Vec<AnyElement> = self
            .drawing
            .metrics
            .iter()
            .map(|(k, v)| {
                let unit = if k.ends_with("_deg") { "°" } else { " mm" };
                row(lang.t(k), format!("{v:.1}{unit}"))
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(300.))
            .gap_3()
            .p_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(border)
                    .bg(card)
                    .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(lang.t("geometry")))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .items_center()
                                    .child(div().text_sm().child(lang.t("reach")))
                                    .child(div().w(px(128.)).child(Input::new(&self.reach_input).small().suffix("mm"))),
                            )
                            .child(div().text_xs().text_color(muted).child(lang.t("enter_hint"))),
                    )
                    .child(div().h(px(1.)).bg(border))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_sm()
                                    .child(div().child(lang.t("top_tube")))
                                    .child(div().text_color(rgb(ACCENT)).child(top_tube)),
                            )
                            .child(div().text_xs().text_color(muted).child(lang.t("drag_hint"))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .p_4()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(border)
                    .bg(card)
                    .child(div().pb_1().font_weight(gpui::FontWeight::SEMIBOLD).child(lang.t("figures")))
                    .children(figures),
            )
    }
}

/// Default folder for Open/Save: `BIKECRAFT_PROTO_DIR`, else the home folder.
fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("BIKECRAFT_PROTO_DIR")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

fn apply_accent(cx: &mut App) {
    let accent: Hsla = rgb(ACCENT).into();
    let theme = Theme::global_mut(cx);
    theme.primary = accent;
    theme.ring = accent;
}

fn rgba(c: Rgba) -> Hsla {
    gpui::Rgba { r: c.r, g: c.g, b: c.b, a: c.a }.into()
}

fn build(prim: &Prim, fit: &Fit, stroke: bool) -> Option<gpui::Path> {
    let mut b = if stroke {
        let s = prim.stroke.as_ref()?;
        let w = (s.width * fit.scale).max(0.6);
        let mut b = PathBuilder::stroke(px(w)).with_style(PathStyle::Stroke(StrokeOptions {
            line_width: w,
            line_cap: match s.cap {
                Cap::Butt => LineCap::Butt,
                Cap::Round => LineCap::Round,
                Cap::Square => LineCap::Square,
            },
            line_join: if s.round_join { LineJoin::Round } else { LineJoin::Miter },
            miter_limit: 4.0,
        }));
        if !s.dash.is_empty() {
            let dash: Vec<Pixels> = s.dash.iter().map(|d| px(d * fit.scale)).collect();
            b = b.dash_array(&dash);
        }
        b
    } else {
        let mut b = PathBuilder::fill();
        if !prim.even_odd {
            b = b.with_style(PathStyle::Fill(gpui::FillOptions { fill_rule: gpui::FillRule::NonZero }));
        }
        b
    };
    for seg in &prim.segs {
        match *seg {
            Seg::Move(p) => b.move_to(fit.to_px(p)),
            Seg::Line(p) => b.line_to(fit.to_px(p)),
            Seg::Quad(c, p) => b.curve_to(fit.to_px(p), fit.to_px(c)),
            Seg::Cubic(c1, c2, p) => b.cubic_bezier_to(fit.to_px(p), fit.to_px(c1), fit.to_px(c2)),
            Seg::Close => b.close(),
        }
    }
    b.build().ok()
}

impl Render for ProtoApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.lang;
        let theme = cx.theme();
        let dark = theme.is_dark();
        let (bg, fg, muted, border) = (theme.background, theme.foreground, theme.muted_foreground, theme.border);
        let workspace: Hsla = if dark { rgb(0x0b1220).into() } else { rgb(0xeef1f6).into() };
        let drawing = self.drawing.clone();
        let fit_cell = self.fit.clone();
        let origin_cell = self.stage_origin.clone();
        let paint_cell = self.paint_micros.clone();
        let dim_label = self.drawing.dimension.as_ref().map(|d| format!("{} {:.1}", lang.t("top_tube"), d.value));
        let pill = self.pill_bounds().map(|b| {
            let o = self.stage_origin.get();
            Bounds::new(point(b.origin.x - o.x, b.origin.y - o.y), b.size)
        });
        let dragging = self.drag.is_some();
        let timing = format!(
            "{} {:.1} ms · SVG → path {:.1} ms · {} {:.1} ms · {} path",
            lang.t("solve"),
            drawing.solve_micros as f64 / 1000.0,
            drawing.convert_micros as f64 / 1000.0,
            lang.t("paint"),
            self.paint_micros.get() as f64 / 1000.0,
            drawing.prims.len()
        );

        let drawing_canvas = canvas(
            move |bounds, window, _| {
                let [x, y, w, h] = drawing.view_box;
                let bw = f32::from(bounds.size.width);
                let bh = f32::from(bounds.size.height);
                let scale = (bw / w).min(bh / h) * 0.97;
                let fit = Fit {
                    origin: [
                        f32::from(bounds.origin.x) + (bw - w * scale) / 2.0,
                        f32::from(bounds.origin.y) + (bh - h * scale) / 2.0,
                    ],
                    scale,
                    vb: [x, y],
                };
                if fit_cell.get() != fit || origin_cell.get() != bounds.origin {
                    fit_cell.set(fit);
                    origin_cell.set(bounds.origin);
                    window.refresh();
                }
                (fit, drawing)
            },
            move |bounds, (fit, drawing), window, _| {
                let t = start();
                // The sheet keeps Studio's drawing colours in both themes, like paper.
                let [x, y, w, h] = drawing.view_box;
                let sheet = Bounds::new(fit.to_px([x, y]), size(px(w * fit.scale), px(h * fit.scale)));
                window.paint_quad(quad(
                    sheet,
                    px(6.),
                    gpui::Background::from(rgb(0xf7faf6)),
                    px(0.),
                    gpui::transparent_black(),
                    Default::default(),
                ));
                // The SVG grid pattern, as 25 mm lines.
                let grid = gpui::Rgba { r: 0.863, g: 0.902, b: 0.863, a: 1.0 };
                let mut builder = PathBuilder::stroke(px(1.0));
                let mut gx = (x / 25.0).ceil() * 25.0;
                while gx < x + w {
                    builder.move_to(fit.to_px([gx, y]));
                    builder.line_to(fit.to_px([gx, y + h]));
                    gx += 25.0;
                }
                let mut gy = (y / 25.0).ceil() * 25.0;
                while gy < y + h {
                    builder.move_to(fit.to_px([x, gy]));
                    builder.line_to(fit.to_px([x + w, gy]));
                    gy += 25.0;
                }
                if let Ok(p) = builder.build() {
                    window.paint_path(p, grid);
                }
                for prim in drawing.prims.iter() {
                    if let Some(fill) = prim.fill {
                        if !is_background(prim, &drawing) {
                            if let Some(p) = build(prim, &fit, false) {
                                window.paint_path(p, rgba(fill));
                            }
                        }
                    }
                    if let Some(s) = &prim.stroke {
                        if let Some(p) = build(prim, &fit, true) {
                            window.paint_path(p, rgba(s.color));
                        }
                    }
                }
                let _ = bounds;
                paint_cell.set(elapsed(t));
            },
        )
        .size_full();

        let mut stage = div()
            .id("stage")
            .relative()
            .size_full()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .child(drawing_canvas);
        if let (Some(b), Some(label)) = (pill, dim_label) {
            stage = stage.child(
                div()
                    .id("top-tube-dimension")
                    .absolute()
                    .left(b.origin.x)
                    .top(b.origin.y)
                    .w(b.size.width)
                    .h(b.size.height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .rounded(px(15.))
                    .border_1()
                    .border_color(rgb(ACCENT))
                    .shadow_sm()
                    .bg(if dragging { rgb(ACCENT) } else { rgb(0xffffff) })
                    .text_color(if dragging { rgb(0xffffff) } else { rgb(0x1d41b0) })
                    .text_sm()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .cursor_ew_resize()
                    .child("↔")
                    .child(label)
                    .child(div().text_xs().opacity(0.8).child("mm")),
            );
        }

        let error = self.error;
        div()
            .id("root")
            .track_focus(&self.focus)
            .key_context("BikeCraftProto")
            .size_full()
            .flex()
            .flex_col()
            .bg(workspace)
            .text_color(fg)
            .child(self.project_bar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.side_panel(cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .p_3()
                            .pl_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h_0()
                                    .rounded(px(8.))
                                    .border_1()
                                    .border_color(border)
                                    .bg(bg)
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .h(px(36.))
                                            .px_3()
                                            .border_b_1()
                                            .border_color(border)
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .child(lang.t("side")),
                                    )
                                    .child(div().flex_1().min_h_0().p_2().child(stage)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_3()
                    .h(px(28.))
                    .px_4()
                    .border_t_1()
                    .border_color(border)
                    .bg(bg)
                    .text_xs()
                    .text_color(muted)
                    .child(timing)
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_color(if error { hsla(0.01, 0.72, 0.45, 1.0) } else { muted })
                            .child(self.status.clone()),
                    ),
            )
    }
}

fn is_background(prim: &Prim, drawing: &Drawing) -> bool {
    // The full-view background rectangle is painted as the sheet itself.
    let [x, y, w, h] = drawing.view_box;
    let mut min = [f32::MAX; 2];
    let mut max = [f32::MIN; 2];
    for s in &prim.segs {
        if let Seg::Move(p) | Seg::Line(p) = s {
            for i in 0..2 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        }
    }
    (min[0] - x).abs() < 0.5 && (min[1] - y).abs() < 0.5 && (max[0] - x - w).abs() < 0.5 && (max[1] - y - h).abs() < 0.5
}

#[cfg(not(target_family = "wasm"))]
fn start() -> std::time::Instant {
    std::time::Instant::now()
}
#[cfg(not(target_family = "wasm"))]
fn elapsed(t: std::time::Instant) -> u128 {
    t.elapsed().as_micros()
}
#[cfg(target_family = "wasm")]
fn start() -> f64 {
    js_sys::Date::now()
}
#[cfg(target_family = "wasm")]
fn elapsed(t: f64) -> u128 {
    ((js_sys::Date::now() - t) * 1000.0) as u128
}

fn set_menus(lang: Lang, cx: &mut App) {
    cx.set_menus([
        Menu::new("BikeCraft").items([MenuItem::action(lang.t("quit"), Quit)]),
        Menu::new(lang.t("file")).items([
            MenuItem::action(lang.t("open"), OpenProject),
            MenuItem::action(lang.t("save"), SaveProject),
        ]),
        Menu::new(lang.t("view")).items([
            MenuItem::action(lang.t("theme"), ToggleTheme),
            MenuItem::separator(),
            MenuItem::action("Italiano", LangIt).checked(lang == Lang::It),
            MenuItem::action("English", LangEn).checked(lang == Lang::En),
        ]),
    ]);
}

fn with_view(cx: &mut App, f: impl FnOnce(&mut ProtoApp, &mut Window, &mut Context<ProtoApp>) + 'static) {
    let Some(view) = cx.try_global::<AppView>().and_then(|v| v.0.upgrade()) else {
        eprintln!("menu action: no view");
        return;
    };
    let Some(window) = cx.active_window().or_else(|| cx.windows().into_iter().next()) else {
        eprintln!("menu action: no window");
        return;
    };
    eprintln!("menu action: dispatch to window");
    window
        .update(cx, |_, window, cx| view.update(cx, |this, cx| f(this, window, cx)))
        .ok();
}

fn app() -> gpui::Application {
    // The browser build runs single-threaded: no SharedArrayBuffer, so no
    // nightly toolchain and no cross-origin isolation headers are needed.
    #[cfg(target_family = "wasm")]
    return gpui_platform::single_threaded_web();
    #[cfg(not(target_family = "wasm"))]
    return gpui_platform::application();
}

fn run() {
    app().run(|cx: &mut App| {
        gpui_component::init(cx);
        if std::env::var("BIKECRAFT_PROTO_THEME").as_deref() == Ok("dark") {
            Theme::change(ThemeMode::Dark, None, cx);
        }
        apply_accent(cx);
        cx.activate(true);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &OpenProject, cx| with_view(cx, |this, w, cx| this.open(w, cx)));
        cx.on_action(|_: &SaveProject, cx| with_view(cx, |this, w, cx| this.save(w, cx)));
        cx.on_action(|_: &ToggleTheme, cx| with_view(cx, |this, w, cx| this.toggle_theme(w, cx)));
        cx.on_action(|_: &LangIt, cx| with_view(cx, |this, w, cx| this.set_lang(Lang::It, w, cx)));
        cx.on_action(|_: &LangEn, cx| with_view(cx, |this, w, cx| this.set_lang(Lang::En, w, cx)));
        cx.bind_keys([
            KeyBinding::new("cmd-o", OpenProject, None),
            KeyBinding::new("cmd-s", SaveProject, None),
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("ctrl-o", OpenProject, None),
            KeyBinding::new("ctrl-s", SaveProject, None),
        ]);
        set_menus(Lang::It, cx);
        let bounds = Bounds::centered(None, size(px(1650.), px(962.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| ProtoApp::new(window, cx));
                cx.set_global(AppView(view.downgrade()));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .detach();
    });
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    run();
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start_web() {
    gpui_platform::web_init();
    run();
}
