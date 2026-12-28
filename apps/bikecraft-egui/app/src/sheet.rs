//! Disegno's paper canvas. Sheet settings, imported pages and the camera belong
//! to the tab, while the sheet itself is rendered by the same core as Studio.

use std::{
    cell::{Cell, RefCell},
    sync::Arc,
};

use bikecraft_sheet_pdf::raster::{self, Size};
use bikecraft_ui_kit::theme::{self, size};
use egui::{pos2, vec2, Align2, CornerRadius, Painter, Pos2, Rect, TextureHandle, Ui};
use serde::Serialize;
use serde_json::{json, Value};

use crate::app::{BikeCraftApp, Doc, Pick, ViewXf};
use crate::engine::Engine;
use crate::forms::quote::Look;
use crate::i18n::Lang;
use crate::workspace::{navigate, paint_gradient};

pub const COMPONENTS_FLAG: &str = "sheet.show_components";

pub const MAX_PAGES: usize = 20;
pub const VIEWS: [View; 4] = [View::Side, View::Chainstay, View::Seatstay, View::Cockpit];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Side,
    Chainstay,
    Seatstay,
    Cockpit,
}

impl View {
    pub fn id(self) -> &'static str {
        match self {
            Self::Side => "side",
            Self::Chainstay => "top",
            Self::Seatstay => "seat_plan",
            Self::Cockpit => "cockpit",
        }
    }

    pub fn command(self) -> &'static str {
        match self {
            Self::Side => "view_side",
            Self::Chainstay => "view_chainstay",
            Self::Seatstay => "view_seatstay",
            Self::Cockpit => "view_cockpit",
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        lang.t(match self {
            Self::Side => "common.side",
            Self::Chainstay => "common.rearPlan",
            Self::Seatstay => "common.seatPlan",
            Self::Cockpit => "common.cockpitPlan",
        })
    }
}

/// Studio's drawing-sheet.js settings, independent of the project document.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Options {
    pub paper: String,
    pub orientation: String,
    pub scale: Option<u16>,
    pub units: String,
    pub title: String,
    pub subtitle: String,
    pub grid: bool,
    pub font: String,
    pub language: String,
    #[serde(skip)]
    pub show_components: bool,
    #[serde(skip)]
    pub builder_readings: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            paper: "a4".into(),
            orientation: "landscape".into(),
            scale: None,
            units: "mm".into(),
            title: String::new(),
            subtitle: String::new(),
            grid: false,
            font: "sans".into(),
            language: "it".into(),
            show_components: true,
            builder_readings: Vec::new(),
        }
    }
}

impl Options {
    pub fn for_app(app: &BikeCraftApp) -> Self {
        Self::for_doc(&app.settings, app.doc())
    }

    fn for_doc(settings: &crate::settings::Settings, doc: &Doc) -> Self {
        let mut options = doc.sheet.options.borrow().clone().unwrap_or_else(|| Self {
            units: settings.units.suffix().into(),
            language: settings.lang.code().into(),
            ..Self::default()
        });
        options.show_components = settings.flags.get(COMPONENTS_FLAG) != Some(&false);
        options.builder_readings = builder_readings(settings, doc.sheet.view).map(str::to_owned).collect();
        options
    }

    pub fn paper_label(&self) -> &str {
        match self.paper.as_str() {
            "a4" => "A4",
            "a3" => "A3",
            "letter" => "Letter",
            other => other,
        }
    }

    fn page_label(&self, project_name: String) -> String {
        let title = self.title.trim();
        if title.is_empty() {
            project_name
        } else {
            title.into()
        }
    }
}

#[derive(Clone, Debug)]
pub struct Page {
    pub label: String,
    pub svg: String,
    pub page_mm: [f32; 2],
    /// The complete `sheet` metadata returned by Studio, also used by the ZIP encoder.
    pub metadata: Value,
}

impl Page {
    pub fn pdf(&self) -> bikecraft_sheet_pdf::Sheet {
        bikecraft_sheet_pdf::Sheet { svg: self.svg.clone(), page_mm: self.page_mm }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CacheKey {
    revision: String,
    options: Options,
    view: View,
    lang: Lang,
    centerlines: bool,
    /// The standard readings and visible parts the sheet carries (U4 P2).
    look: Look,
}

#[derive(Clone, Debug)]
struct Rendered {
    key: CacheKey,
    page: Result<Arc<Page>, String>,
}

#[derive(Clone)]
struct Raster {
    page: Arc<Page>,
    resolution: u32,
    texture: Result<TextureHandle, String>,
    tokens: theme::Tokens,
}

pub type Overlay = fn(&BikeCraftApp, &Painter, PaperTransform);

/// View state only. The registry's Apply callback takes a shared draft, so
/// validated sheet options and their rendered result use a RefCell.
#[derive(Clone)]
pub struct State {
    options: RefCell<Option<Options>>,
    pub(crate) refresh_draft: Cell<bool>,
    rendered: RefCell<Option<Rendered>>,
    plain: RefCell<Option<Rendered>>,
    raster: Option<Raster>,
    pub view: View,
    pub centerlines: bool,
    pub overlay: Option<Overlay>,
    pub(crate) selected_sizes: Vec<i64>,
    pub(crate) export_notes: (String, Vec<String>),
    imported: Vec<Arc<Page>>,
    #[cfg(not(target_family = "wasm"))]
    detached: Option<Arc<std::sync::atomic::AtomicBool>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            options: RefCell::default(),
            refresh_draft: Cell::default(),
            rendered: RefCell::default(),
            plain: RefCell::default(),
            raster: None,
            view: View::default(),
            centerlines: true,
            overlay: None,
            selected_sizes: Vec::new(),
            export_notes: Default::default(),
            imported: Vec::new(),
            #[cfg(not(target_family = "wasm"))]
            detached: None,
        }
    }
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("State").field("view", &self.view).field("imported_pages", &self.imported.len()).finish_non_exhaustive()
    }
}

impl State {
    pub fn imported(&self) -> &[Arc<Page>] {
        &self.imported
    }

    pub fn push_import(&mut self, page: Page) -> bool {
        if self.imported.len() + 1 >= MAX_PAGES {
            return false;
        }
        self.imported.push(Arc::new(page));
        true
    }

    pub fn remove_import(&mut self, index: usize) {
        if index < self.imported.len() {
            self.imported.remove(index);
        }
    }

    pub fn move_import(&mut self, index: usize, delta: isize) {
        if let Some(other) = index.checked_add_signed(delta) {
            if index < self.imported.len() && other < self.imported.len() {
                self.imported.swap(index, other);
            }
        }
    }
}

pub fn builder_readings(settings: &crate::settings::Settings, view: View) -> impl Iterator<Item = &'static str> + '_ {
    bikecraft_presentation::builder_readings::ids(view.id())
        .filter(move |id| settings.readings && settings.flags.get(&format!("sheet.reading.{id}")) == Some(&true))
}

/// The component panels that give the cockpit plan its front end.
const COCKPIT_PARTS: [&str; 3] = ["fork", "stem", "handlebar"];

/// Check whether `view` can render on `doc`, without building a full sheet.
fn check_unavailable(engine: &Engine, doc: &Doc, view: View, lang: Lang) -> Option<String> {
    if view == View::Side || bikecraft_presentation::preview_switchable(&doc.document, view.id(), engine.resources()).is_ok() {
        None
    } else if view == View::Cockpit {
        // Name what the plan draws; the canvas offers the panels that add it.
        Some(lang.t("tavola.cockpitNeeds").to_owned())
    } else {
        Some(lang.f("tavola.viewUnavailable", &[("view", view.label(lang))]))
    }
}

/// Cheap cached check of whether the active sheet view can render, without
/// building a full sheet page. Returns `None` when the view is available, or
/// the specific localised reason when it cannot render.
pub fn view_unavailable_reason(app: &BikeCraftApp) -> Option<String> {
    let doc = app.doc();
    let view = doc.sheet.view;
    if view == View::Side {
        return None;
    }
    let lang = app.lang();
    if let Some(r) = doc.sheet.rendered.borrow().as_ref() {
        if r.key.view == view && r.key.lang == lang && r.key.revision == doc.history.revision() {
            return r.page.as_ref().err().cloned();
        }
    }
    check_unavailable(&app.engine, doc, view, lang)
}

/// Adjust dark-theme sheet drawing tokens so plan-view dimension lines and
/// labels (`data-view-part="dimensions"`) match the crisp contrast of side
/// annotations while staying visually subordinate to frame outlines.
#[inline]
pub fn dark_sheet_tokens(mut tokens: theme::Tokens) -> theme::Tokens {
    if tokens.dark {
        tokens.drawing.dimension = egui::Color32::from_rgb(178, 186, 200);
    }
    tokens
}

/// Same payload as studio.js's bindDrawingSheet render callback after
/// core-worker.js has added the view. Components are optional.
pub fn payload(document: &Value, options: &Options, view: View, lang: Lang, centerlines: bool) -> Value {
    let mut payload = json!({
        "document": document, "view": view.id(), "settings": options,
        "ui_language": lang.code(), "centerlines": centerlines,
    });
    if !options.show_components {
        payload["show_components"] = json!(false);
    }
    if !options.builder_readings.is_empty() {
        payload["builder_readings"] = json!(options.builder_readings);
    }
    payload
}

pub fn render_project(
    engine: &Engine,
    document: &Value,
    options: &Options,
    view: View,
    lang: Lang,
    centerlines: bool,
    label: String,
) -> Result<Page, String> {
    render(engine, &payload(document, options, view, lang, centerlines), lang, label)
}

pub(crate) fn render(engine: &Engine, payload: &Value, lang: Lang, label: String) -> Result<Page, String> {
    render_recorded(engine, payload, lang, label, &mut None)
}

/// [`render`], giving the size archive what `manifest.json` records for a
/// refusal when that is not the sentence the person reads.
pub(crate) fn render_recorded(
    engine: &Engine,
    payload: &Value,
    lang: Lang,
    label: String,
    recorded: &mut Option<String>,
) -> Result<Page, String> {
    let result = bikecraft_presentation::sheet::from_payload(payload, engine.resources()).map_err(|error| {
        *recorded = error.refusal.filter(|r| r.rule == "sheet_does_not_fit").and_then(|r| r.words).map(|words| words[0].clone());
        error.message
    })?;
    let metadata = &result["sheet"];
    let missing = || lang.t("tavola.renderError").to_owned();
    let page_mm =
        [metadata["page_mm"][0].as_f64().ok_or_else(missing)? as f32, metadata["page_mm"][1].as_f64().ok_or_else(missing)? as f32];
    Ok(Page { label, svg: result["svg"].as_str().ok_or_else(missing)?.into(), page_mm, metadata: metadata.clone() })
}

fn cached_page(engine: &Engine, doc: &Doc, key: CacheKey, label: String, cache: &RefCell<Option<Rendered>>) -> Result<Arc<Page>, String> {
    let mut rendered = cache.borrow_mut();
    if let Some(cached) = rendered.as_ref().filter(|cached| cached.key == key) {
        return cached.page.clone();
    }
    let page = match check_unavailable(engine, doc, key.view, key.lang) {
        None => render_with_look(engine, doc, &key, key.options.page_label(label)).map(Arc::new),
        Some(reason) => Err(reason),
    };
    *rendered = Some(Rendered { key, page: page.clone() });
    page
}

/// The tab's sheet with the P2 look: the chosen standard readings travel as
/// annotations of a document copy (drawing-sheet.js), the hidden parts leave
/// the page.
fn render_with_look(engine: &Engine, doc: &Doc, key: &CacheKey, label: String) -> Result<Page, String> {
    let (document, owned) = key.look.document(doc);
    let mut payload = payload(&document, &key.options, key.view, key.lang, key.centerlines);
    // The copy carries the readings; the title block names the project's revision (#256).
    payload["revision"] = if bikecraft_core::size_run::active(&doc.document).is_some() {
        json!(bikecraft_core::json::revision(&bikecraft_core::size_run::single(&doc.document)))
    } else {
        json!(doc.history.revision())
    };
    let mut page = render(engine, &payload, key.lang, label)?;
    key.look.finish(&mut page.svg, owned);
    Ok(page)
}

fn cache_key(doc: &Doc, options: Options, lang: Lang, look: Look) -> CacheKey {
    CacheKey { revision: doc.history.revision().into(), options, view: doc.sheet.view, lang, centerlines: doc.sheet.centerlines, look }
}

pub fn current_page(app: &BikeCraftApp) -> Result<Arc<Page>, String> {
    let key = cache_key(app.doc(), Options::for_app(app), app.lang(), Look::for_doc(&app.settings, app.doc()));
    cached_page(&app.engine, app.doc(), key, app.doc_name(), &app.doc().sheet.rendered)
}

/// The current sheet without the standard readings, for exports that leave
/// them out (the visible parts still apply).
pub fn plain_page(app: &BikeCraftApp) -> Result<Arc<Page>, String> {
    let look = Look::for_doc(&app.settings, app.doc());
    let mut options = Options::for_app(app);
    if !look.has_readings() && options.builder_readings.is_empty() {
        return current_page(app);
    }
    options.builder_readings.clear();
    let key = cache_key(app.doc(), options, app.lang(), look.without_readings());
    // Keep the export preview available for the download without evicting
    // the dimensioned drawing on the canvas.
    cached_page(&app.engine, app.doc(), key, app.doc_name(), &app.doc().sheet.plain)
}

/// The current sheet is first. Imported sheets keep their paper and view,
/// and use the same component switch as the current sheet.
pub fn batch_pages(app: &BikeCraftApp) -> Result<Vec<Arc<Page>>, String> {
    let mut pages = vec![current_page(app)?];
    let show_components = Options::for_app(app).show_components;
    for page in app.doc().sheet.imported() {
        pages.push(if show_components {
            page.clone()
        } else {
            let mut page = (**page).clone();
            page.svg = bikecraft_presentation::drawing_parts::without_components(&page.svg).map_err(|error| error.message)?;
            Arc::new(page)
        });
    }
    Ok(pages)
}

/// A tab's sheet settings as a test wants them, the active size not asked.
#[cfg(test)]
pub(crate) fn keep_options(doc: &Doc, options: Options) {
    *doc.sheet.options.borrow_mut() = Some(options);
}

/// Validate with Studio's renderer before publishing any change to the canvas.
pub fn apply_options(app: &BikeCraftApp, mut options: Options) -> Result<(), String> {
    let doc = app.doc();
    let current = Options::for_app(app);
    options.show_components = current.show_components;
    options.builder_readings = current.builder_readings;
    let key = cache_key(doc, options, app.lang(), Look::for_doc(&app.settings, doc));
    let label = key.options.page_label(app.doc_name());
    let page = render_with_look(&app.engine, doc, &key, label)?;
    *doc.sheet.options.borrow_mut() = Some(key.options.clone());
    *doc.sheet.rendered.borrow_mut() = Some(Rendered { key, page: Ok(Arc::new(page)) });
    Ok(())
}

/// Studio routes its view selector through preview_switchable. Keep the chosen
/// view even when unavailable, so the canvas can explain what is missing.
pub fn select_view(app: &mut BikeCraftApp, view: View) {
    if app.doc().sheet.view == view {
        return;
    }
    app.doc_mut().sheet.view = view;
    if app.panel().is_some_and(|p| p.cmd.starts_with("export_")) {
        app.refresh_draft();
    }
}

/// Map paper millimetres (origin at the top left, y down) to the canvas.
/// Overlay painters are clipped to the paper and the canvas.
#[derive(Clone, Copy, Debug)]
pub struct PaperTransform {
    pub rect: Rect,
    pub page_mm: [f32; 2],
}

impl PaperTransform {
    pub fn to_screen(self, [x, y]: [f32; 2]) -> Pos2 {
        self.rect.min + vec2(x * self.rect.width() / self.page_mm[0], y * self.rect.height() / self.page_mm[1])
    }

    pub fn to_paper(self, point: Pos2) -> [f32; 2] {
        let local = point - self.rect.min;
        [local.x * self.page_mm[0] / self.rect.width(), local.y * self.page_mm[1] / self.rect.height()]
    }
}

/// Where the nested drawing's viewBox (model x, -z) lands on the paper: the
/// viewBox and the paper point of its origin and the scale (preserveAspectRatio
/// meet, centred, as the sheet SVG renders it).
#[derive(Clone, Copy, Debug)]
struct DrawingFrame {
    frame: Rect,
    view_box: [f32; 4],
    origin: Pos2,
    scale: f32,
}

impl DrawingFrame {
    fn of(page: &Page) -> Option<Self> {
        let svg = usvg::roxmltree::Document::parse(&page.svg).ok()?;
        let drawing = svg.root_element().children().find(|node| node.has_tag_name("svg"))?;
        let number = |name| drawing.attribute(name)?.parse::<f32>().ok();
        let frame = Rect::from_min_size(pos2(number("x")?, number("y")?), vec2(number("width")?, number("height")?));
        let view_box: Vec<f32> = drawing.attribute("viewBox")?.split_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?;
        let &[x, y, w, h] = view_box.as_slice() else { return None };
        let scale = (frame.width() / w).min(frame.height() / h);
        let origin = frame.center() - vec2(w, h) * (scale / 2.0);
        Some(Self { frame, view_box: [x, y, w, h], origin, scale })
    }

    /// A drawing point (x, svg y) on the paper, in millimetres.
    fn to_paper(self, [dx, dy]: [f32; 2]) -> [f32; 2] {
        [self.origin.x + (dx - self.view_box[0]) * self.scale, self.origin.y + (dy - self.view_box[1]) * self.scale]
    }

    /// The viewBox's rectangle on the canvas.
    fn screen_rect(self, transform: PaperTransform) -> Rect {
        let [x, y, w, h] = self.view_box;
        Rect::from_two_pos(transform.to_screen(self.to_paper([x, y])), transform.to_screen(self.to_paper([x + w, y + h])))
    }
}

/// Where a drawing point (model x, svg y = -z, in millimetres) lands on the
/// paper of `page`, in paper millimetres; `None` when the page has no nested
/// drawing. Overlays (U4 P2) map it with [`PaperTransform::to_screen`].
pub fn drawing_to_paper(page: &Page, xy: [f32; 2]) -> Option<[f32; 2]> {
    DrawingFrame::of(page).map(|drawing| drawing.to_paper(xy))
}

/// Answer the canvas side of the P0 pick hook. The nested SVG's viewBox
/// describes the model axes. Studio's annotations.js pickView flips y to z
/// and snaps within 16 screen points. Datums come from the side preview.
pub fn pick_point(app: &BikeCraftApp, position: Pos2, nearest_datum: bool) -> Option<Value> {
    if app.workspace != 1 {
        return None;
    }
    let page = current_page(app).ok()?;
    let rect = app.probe.sheet?;
    let work = app.probe.canvas?;
    if !work.contains(position)
        || app.probe.window.is_some_and(|r| r.contains(position))
        || app.probe.layout.is_some_and(|layout| !layout.work.contains(position) || layout.panels().iter().any(|r| r.contains(position)))
    {
        return None;
    }
    let transform = PaperTransform { rect, page_mm: page.page_mm };
    let drawing = DrawingFrame::of(&page)?;
    let [px, py] = transform.to_paper(position);
    if !drawing.frame.contains(pos2(px, py)) {
        return None;
    }
    let [x, y, _, _] = drawing.view_box;
    let (origin, scale) = (drawing.origin, drawing.scale);
    if nearest_datum {
        if app.doc().sheet.view != View::Side {
            return None;
        }
        let datums = app.doc().drawing.scene["drawing"]["datums"].as_object()?;
        return datums
            .iter()
            .filter_map(|(id, coordinates)| {
                let dx = coordinates[0].as_f64()? as f32;
                let dz = coordinates[1].as_f64()? as f32;
                let screen = transform.to_screen(drawing.to_paper([dx, -dz]));
                let distance = screen.distance(position);
                (distance < 16.0).then_some((id, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| json!({"kind":"datum", "datum":id}));
    }
    let round = |value: f32| (f64::from(value) * 100.0).round() / 100.0;
    Some(json!({
        "kind":"point", "x_mm":round(x + (px - origin.x) / scale), "z_mm":round(-y - (py - origin.y) / scale),
    }))
}

/// Nodes closer than this on screen are picked when no Studio datum is near.
const NODE_RADIUS: f32 = 10.0;

/// Step 0.2's pick on the real sheet: a panel asked for a point
/// ([`BikeCraftApp::request_pick`]), so the canvas shows a banner and a
/// crosshair; a click answers with the nearest datum (`pick_point`, Studio's
/// `pickView`), else the nearest frame or component node, else the point in
/// model millimetres, z up. Esc cancels (the shell's Esc handling).
fn answer_pick(app: &mut BikeCraftApp, ui: &Ui, canvas: &egui::Response, transform: PaperTransform, drawing: DrawingFrame) {
    let t = app.tokens;
    let painter = ui.painter();
    let banner = painter.layout_no_wrap(app.lang().t("pick_point").to_string(), theme::font_medium(size::FONT_SMALL), t.on_accent);
    let pill = Rect::from_center_size(pos2(transform.rect.center().x, transform.rect.top() + 14.0), banner.size() + vec2(20.0, 8.0));
    painter.rect_filled(pill, CornerRadius::same(size::RADIUS_LG), t.accent);
    painter.galley(pill.center() - banner.size() / 2.0, banner, t.on_accent);
    if canvas.hover_pos().is_some_and(|p| transform.rect.contains(p)) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    if !canvas.clicked() {
        return;
    }
    let Some(at) = canvas.interact_pointer_pos().filter(|p| transform.rect.contains(*p)) else { return };
    let datum = pick_point(app, at, true).and_then(|v| v["datum"].as_str().map(str::to_owned));
    let to_screen = |xy: [f32; 2]| transform.to_screen(drawing.to_paper(xy));
    let node = || {
        let d = &app.doc().drawing;
        d.nodes
            .iter()
            .chain(&d.component_nodes)
            .map(|n| (n.id.clone(), to_screen(n.xy).distance(at)))
            .filter(|(_, distance)| *distance <= NODE_RADIUS)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    };
    let side = app.doc().sheet.view == View::Side;
    let answer = match datum.or_else(|| node().filter(|_| side)) {
        Some(id) => Some(Pick::Datum(id)),
        // Model millimetres, z up, as `pick_point` gives them.
        None => pick_point(app, at, false).and_then(|v| Some(Pick::Point([v["x_mm"].as_f64()?, v["z_mm"].as_f64()?]))),
    };
    if let Some(answer) = answer {
        app.answer_pick(answer);
    }
}

fn page_box([w, h]: [f32; 2]) -> [f32; 4] {
    [-w / 2.0, -h / 2.0, w, h]
}

fn texture(ctx: &egui::Context, page: &Page, resolution: u32, tokens: theme::Tokens) -> Result<TextureHandle, String> {
    let [w, h] = page.page_mm;
    let px_per_mm = resolution as f32 / w.max(h);
    // Use the paper renderer directly so the on-screen sheet follows the theme
    // without pulling the PNG encoder into the main web build.
    let sheet_tokens = dark_sheet_tokens(tokens);
    let svg = crate::preview::themed_svg(&page.svg, &sheet_tokens, false, false)?;
    let size = Size::Viewport { width_px: (w * px_per_mm).round() as u32, height_px: (h * px_per_mm).round() as u32 };
    let image = raster::render_with_background(&svg, size, Some(tokens.drawing.bg.to_array()))?;
    let image = egui::ColorImage::from_rgba_premultiplied([image.width as usize, image.height as usize], &image.bytes);
    Ok(ctx.load_texture("sheet", image, egui::TextureOptions::LINEAR))
}

const UV: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

/// Draw the Disegno canvas over `work`. Fit view uses the uncovered area.
pub fn show(app: &mut BikeCraftApp, ui: &mut Ui, work: Rect, fit_area: Rect, covered: &[Rect]) {
    let tokens = app.tokens;
    paint_gradient(ui, work, tokens.viewport_top, tokens.viewport_bottom);
    if let Some(cmd) = app.panel().map(|panel| panel.cmd) {
        if let Some(view) = VIEWS.into_iter().find(|view| view.command() == cmd) {
            select_view(app, view);
            app.close_panel();
        } else if cmd == "separate_window" {
            #[cfg(not(target_family = "wasm"))]
            {
                let doc = app.doc_mut();
                if doc.sheet.detached.is_some() {
                    ui.ctx().send_viewport_cmd_to(detached_id(doc), egui::ViewportCommand::Focus);
                } else {
                    doc.sheet.detached = Some(Default::default());
                }
            }
            app.close_panel();
        }
    }

    if app.doc().sheet.refresh_draft.take() && app.panel().is_some_and(|panel| matches!(panel.cmd, "paper" | "title_block")) {
        app.reset_draft();
    }
    let fit = Rect::from_center_size(pos2(fit_area.center().x, fit_area.bottom() + 17.0), vec2(30.0, 30.0));
    let fit_label = app.lang().t("fit_view");
    let tip = format!("{fit_label} (⌘0)");
    let mut show_components = Options::for_app(app).show_components;
    let label = app.lang().t("components");
    let width = ui.painter().layout_no_wrap(label.into(), theme::font(size::FONT_LABEL), tokens.text).size().x + 42.0;
    let components = Rect::from_min_size(pos2(fit.right() + 6.0, fit.top()), vec2(width, fit.height()));
    let mut blocked = covered.to_vec();
    blocked.extend([fit, components]);

    let page = current_page(app);
    let painter = ui.painter().with_clip_rect(work);
    match page {
        Ok(page) => {
            let bounds = page_box(page.page_mm);
            app.doc_mut().views[1].get_or_insert_with(|| ViewXf::fit(bounds, fit_area, work));
            let canvas = navigate(app, ui, work, &blocked, 1);
            let paper = app.doc().views[1].expect("sheet view").to_screen(work, bounds);
            app.probe.sheet = Some(paper);
            let transform = PaperTransform { rect: paper, page_mm: page.page_mm };
            let drawing = DrawingFrame::of(&page);
            app.probe.sheet_view = drawing.map(|drawing| drawing.screen_rect(transform));
            painter.add(theme::card_shadow(&tokens).as_shape(paper, CornerRadius::same(2)));
            painter.rect_filled(paper, 0, tokens.drawing.bg);
            if paper.intersects(work) {
                let pixels = (paper.width().max(paper.height()) * ui.pixels_per_point()).ceil() as u32;
                let limit = ui.input(|input| input.max_texture_side).clamp(1, 4096) as u32;
                let resolution = pixels.clamp(512, 4096).next_power_of_two().min(limit);
                // The web build fetches the DejaVu faces on first use (U5); until then
                // the page stays blank and nothing is cached.
                let fonts = crate::export_job::fonts_ready(ui.ctx());
                let stored = &mut app.doc_mut().sheet.raster;
                if fonts
                    && stored.as_ref().is_none_or(|raster| {
                        !Arc::ptr_eq(&raster.page, &page) || raster.resolution != resolution || raster.tokens != tokens
                    })
                {
                    *stored =
                        Some(Raster { page: page.clone(), resolution, texture: texture(ui.ctx(), &page, resolution, tokens), tokens });
                }
                if let Some(Ok(texture)) = stored.as_ref().map(|raster| &raster.texture) {
                    painter.image(texture.id(), paper, UV, theme::TEXTURE_TINT);
                } else {
                    // The web build fetches the drawing faces on first use (U5).
                    let (key, color) = if fonts { ("tavola.renderError", tokens.error) } else { ("tavola.fontsLoading", tokens.text_dim) };
                    painter.text(paper.center(), Align2::CENTER_CENTER, app.lang().t(key), theme::font(14.0), color);
                }
                if let Some(overlay) = app.doc().sheet.overlay {
                    overlay(app, &painter.with_clip_rect(paper), transform);
                }
            }
            if let Some(drawing) = drawing.filter(|_| app.pick_request().is_some()) {
                answer_pick(app, ui, &canvas, transform, drawing);
            } else if let Some(drawing) = drawing.filter(|_| app.doc().sheet.view == View::Side) {
                // Frame feature markers (#226) on the side view: a click opens the feature.
                let markers = crate::forms::features::markers(app);
                let project = |p: [f32; 3]| transform.to_screen(drawing.to_paper([p[0], -p[2]]));
                crate::forms::features::paint(app, &painter.with_clip_rect(paper), &markers, project);
                let at = canvas.clicked().then(|| canvas.interact_pointer_pos()).flatten();
                if let Some(key) = at.and_then(|at| crate::forms::features::hit(&markers, at, project)) {
                    crate::forms::features::open(app, &key);
                }
            }
        }
        Err(error) => {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(fit_area).layout(egui::Layout::top_down(egui::Align::Center)));
            child.add_space(fit_area.height() * 0.4);
            child.label(error);
            if app.doc().sheet.view == View::Cockpit {
                // The front-end panels the cockpit plan needs, one click away.
                child.add_space(8.0);
                let mut chosen = None;
                let labels = COCKPIT_PARTS.map(|id| crate::commands::find(id).map_or(id, |c| c.label(app.lang())));
                child.horizontal(|ui| {
                    // Centre the row: text widths plus each button's padding and the gaps.
                    let pad = 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x + 8.0;
                    let width: f32 = labels
                        .iter()
                        .map(|l| ui.painter().layout_no_wrap((*l).into(), theme::font(size::FONT_LABEL), tokens.text).size().x + pad)
                        .sum();
                    ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                    for (id, label) in COCKPIT_PARTS.into_iter().zip(labels) {
                        if bikecraft_ui_kit::widgets::button(ui, label, bikecraft_ui_kit::widgets::Kind::Secondary, true).clicked() {
                            chosen = Some(id);
                        }
                    }
                });
                if let Some(id) = chosen {
                    app.run_command(id, ui.ctx());
                }
            }
        }
    }
    bikecraft_ui_kit::widgets::paint_card(ui, components, &tokens);
    let label = egui::RichText::new(label).color(if show_components { tokens.accent } else { tokens.text });
    if ui.put(components.shrink2(vec2(7.0, 0.0)), egui::Checkbox::new(&mut show_components, label)).changed() {
        app.settings.flags.insert(COMPONENTS_FLAG.into(), show_components);
        ui.ctx().request_repaint();
    }
    bikecraft_ui_kit::widgets::paint_card(ui, fit, &tokens);
    let response = bikecraft_ui_kit::widgets::icon_button_at(ui, fit, "scan", &tip, tokens.icon, tokens.hover);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, fit_label));
    if response.clicked() {
        app.doc_mut().views[1] = None;
    }
    #[cfg(not(target_family = "wasm"))]
    show_detached(app, ui.ctx());
}

#[cfg(not(target_family = "wasm"))]
fn detached_id(doc: &Doc) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("bikecraft-sheet", doc.id))
}

#[cfg(not(target_family = "wasm"))]
fn detached_paper(ui: &mut Ui, work: Rect, page: &Page, viewport: egui::ViewportId) -> Rect {
    let area = work.shrink(16.0);
    let bounds = page_box(page.page_mm);
    let id = ui.scope_id().with((viewport, "camera"));
    let canvas = ui.interact(work, id, egui::Sense::click_and_drag());
    let saved = ui.data_mut(|data| data.get_temp::<ViewXf>(id));
    let fit = ui.input(|input| input.modifiers.command && input.key_pressed(egui::Key::Num0));
    let mut camera = saved.filter(|_| !fit).unwrap_or_else(|| ViewXf::fit(bounds, area, work));
    if let Some(at) = canvas.hover_pos() {
        let factor = ui.input(|input| input.zoom_delta() * (input.smooth_scroll_delta.y / 180.0).exp());
        if (factor - 1.0).abs() > 0.0001 {
            camera.zoom_at(work, at, factor);
        }
    }
    if canvas.dragged() {
        camera.pan(canvas.drag_delta());
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    ui.data_mut(|data| data.insert_temp(id, camera));
    camera.to_screen(work, bounds)
}

/// Register from the root frame when the sheet canvas is not shown, too, so a
/// native window remains live while editing in another workspace.
#[cfg(not(target_family = "wasm"))]
pub fn show_detached(app: &mut BikeCraftApp, ctx: &egui::Context) {
    use std::sync::atomic::Ordering;

    let lang = app.lang();
    let t = app.tokens;
    for doc in &mut app.docs {
        let Some(closed) = doc.sheet.detached.clone() else { continue };
        if closed.load(Ordering::Relaxed) {
            doc.sheet.detached = None;
            continue;
        }
        let title = format!("{} · {}", doc.name(lang), lang.t("detached.title"));
        let options = Options::for_doc(&app.settings, doc);
        let look = Look::for_doc(&app.settings, doc);
        let page = cached_page(&app.engine, doc, cache_key(doc, options, lang, look), doc.name(lang), &doc.sheet.rendered);
        let id = detached_id(doc);
        ctx.show_viewport_deferred(id, egui::ViewportBuilder::default().with_title(title).with_inner_size([900.0, 650.0]), move |ui, _| {
            if ui.input(|input| input.viewport().close_requested()) {
                closed.store(true, Ordering::Relaxed);
                ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                return;
            }
            let work = ui.available_rect_before_wrap();
            paint_gradient(ui, work, t.viewport_top, t.viewport_bottom);
            match &page {
                Ok(page) => {
                    let r = detached_paper(ui, work, page, id);
                    let id = ui.scope_id().with((id, "sheet-texture"));
                    let cached = ui.data_mut(|data| data.get_temp::<Raster>(id));
                    let resolution = 2048.min(ui.input(|i| i.max_texture_side) as u32);
                    let raster = cached
                        .filter(|cached| Arc::ptr_eq(&cached.page, page) && cached.tokens == t && cached.resolution == resolution)
                        .unwrap_or_else(|| {
                            let raster =
                                Raster { page: page.clone(), resolution, texture: texture(ui.ctx(), page, resolution, t), tokens: t };
                            ui.data_mut(|data| data.insert_temp(id, raster.clone()));
                            raster
                        });
                    if let Ok(texture) = raster.texture {
                        ui.painter().with_clip_rect(work).image(texture.id(), r, UV, theme::TEXTURE_TINT);
                    } else {
                        ui.painter().text(work.center(), Align2::CENTER_CENTER, lang.t("tavola.renderError"), theme::font(14.0), t.text);
                    }
                }
                Err(error) => {
                    ui.painter().text(work.center(), Align2::CENTER_CENTER, error, theme::font(14.0), t.text);
                }
            }
            ui.allocate_space(work.size());
        });
        ctx.request_repaint_of(id);
    }
}
