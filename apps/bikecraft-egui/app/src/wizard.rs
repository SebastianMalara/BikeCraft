//! The bike wizard of the Start page (#188, UI plan §3.5) and the beginner size
//! guide (#196).
//!
//! One centred window that never opens clipped: intended use, frame type,
//! optional rider measurements and the size, with a live summary and one
//! primary action. Create builds the matching metal starter with the core
//! (`project.new`), applies the frame type with the Topology panel's operation
//! (`project.special_frame.apply`) and saves the measurements as the Rider
//! profile does (`assembly.rider`), so Rider → Profile and Assisted fit start
//! from them. Nothing changes until Create.
//!
//! The size suggestion comes from [`crate::sizing`] (#196).

use bikecraft_core::{projects, Resources};
use bikecraft_ui_kit::panels;
use bikecraft_ui_kit::theme::{self, size, Tokens};
use bikecraft_ui_kit::widgets;
use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, RichText, Sense, Stroke, Ui};
use serde_json::{json, Map, Value};

use crate::app::BikeCraftApp;
// The Rider profile's body measurements (key, lowest, highest mm): height, inseam, torso, arm, foot.
use crate::forms::ciclista::{assisted, BODY};
use crate::i18n::Lang;
use crate::settings::Units;
use crate::sizing::{family_standovers, guide, length, standover, starter_id, Fit, Guide, SIZES};

/// Intended uses and the metal starter family each one starts from.
pub const USES: [(&str, &str); 6] = [
    ("road", "endurance_road"),
    ("gravel", "aluminium_gravel"),
    ("bikepacking", "steel_bikepacking"),
    ("trail", "trail_hardtail"),
    ("city", "city_diamond"),
    ("touring", "loaded_touring"),
];
/// Frame types: the Topology panel's presets and their message keys.
pub const FRAMES: [(&str, &str); 3] = [("diamond", "diamond"), ("step-through", "stepThrough"), ("mixte", "mixte")];
/// Placeholder examples for the body fields, mm.
const EXAMPLES: [f64; 5] = [1750.0, 820.0, 560.0, 620.0, 270.0];

const LABEL_W: f32 = 112.0;
const TWO_COLUMNS: f32 = 600.0;

/// A typed measurement that is not a number in the Rider profile's range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invalid;

/// The wizard's draft: nothing reaches a project before Create.
#[derive(Clone, Debug, Default)]
pub struct Wizard {
    pub(crate) opened: u64,
    /// Index in [`USES`].
    pub use_index: usize,
    /// Index in [`FRAMES`].
    pub frame: usize,
    /// The body measurements as typed, in the display unit, in [`BODY`] order
    /// (height and inseam first).
    pub body: [String; 5],
    pub assisted: assisted::Texts,
    /// A loaded rider profile: its file name and the core's rider object.
    pub profile: Option<(String, Value)>,
    /// The field texts the loaded profile filled in: a field still showing its
    /// text keeps the profile's exact value and estimate flag.
    pub loaded: [String; 5],
    /// The optional measurements are shown.
    pub more: bool,
    /// The size the user picked; otherwise the guide's suggestion, else M.
    pub size: Option<usize>,
    pub error: Option<String>,
}

impl Wizard {
    pub fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self { opened: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), use_index: 1, ..Self::default() }
    }

    pub fn family(&self) -> &'static str {
        USES[self.use_index.min(USES.len() - 1)].1
    }

    pub fn frame_id(&self) -> &'static str {
        FRAMES[self.frame.min(FRAMES.len() - 1)].0
    }

    /// Body measurement `i` in mm: `Ok(None)` when empty, `Err` when not a number in range.
    pub fn value(&self, i: usize, units: Units) -> Result<Option<f64>, Invalid> {
        if let Some((_, rider)) = &self.profile {
            if self.loaded[i] == self.body[i] {
                return Ok(rider["body_measurements"][BODY[i].0].as_f64());
            }
        }
        let text = self.body[i].trim().replace(',', ".");
        if text.is_empty() {
            return Ok(None);
        }
        let mm = text.parse::<f64>().map(|v| units.parse(v)).map_err(|_| Invalid)?;
        let (_, lo, hi) = BODY[i];
        if mm.is_finite() && (lo..=hi).contains(&mm) {
            Ok(Some(mm))
        } else {
            Err(Invalid)
        }
    }

    pub fn height_mm(&self, units: Units) -> Result<Option<f64>, Invalid> {
        self.value(0, units)
    }

    pub fn inseam_mm(&self, units: Units) -> Result<Option<f64>, Invalid> {
        self.value(1, units)
    }

    /// Every typed measurement is a number in range (or empty).
    pub fn valid(&self, units: Units) -> bool {
        let before = self.profile.as_ref().map_or(&Value::Null, |(_, rider)| &rider["body_measurements"]);
        (0..BODY.len()).all(|i| self.value(i, units).is_ok()) && assisted::valid(&self.assisted, before, units)
    }

    /// Any body measurement typed.
    pub fn measured(&self, units: Units) -> bool {
        self.assisted[..6].iter().any(|v| !v.is_empty()) || (0..BODY.len()).any(|i| matches!(self.value(i, units), Ok(Some(_))))
    }

    /// Fill the fields from a loaded rider profile (the core's rider object).
    pub fn load_profile(&mut self, name: String, rider: Value, units: Units, lang: Lang) {
        let body = &rider["body_measurements"];
        for (i, (key, _, _)) in BODY.iter().enumerate() {
            self.body[i] = body[key].as_f64().map(|mm| typed(lang, units, mm)).unwrap_or_default();
        }
        self.more = (2..BODY.len()).any(|i| !self.body[i].is_empty());
        self.loaded = self.body.clone();
        self.assisted = assisted::load(body, units, lang);
        self.profile = Some((name, rider));
        self.size = None;
        self.error = None;
    }

    /// The size guide for this draft, when a measurement allows one.
    pub fn guide(&self, resources: &Resources, units: Units) -> Option<Guide> {
        let standovers = family_standovers(resources, self.family())?;
        guide(standovers, self.height_mm(units).ok().flatten(), self.inseam_mm(units).ok().flatten())
    }

    /// The size Create uses: the user's pick, else the suggestion, else M.
    pub fn chosen_size(&self, guide: Option<&Guide>) -> usize {
        self.size.or(guide.map(|g| g.suggested)).unwrap_or(1).min(SIZES.len() - 1)
    }

    pub fn starter_id(&self, guide: Option<&Guide>) -> String {
        starter_id(self.family(), self.chosen_size(guide))
    }
}

/// A measurement as the field shows it: whole millimetres or inches to a hundredth.
fn typed(lang: Lang, units: Units, mm: f64) -> String {
    match units {
        Units::Millimetres => lang.number(mm, 0),
        Units::Inches => lang.number(units.show(mm), 2),
    }
}

/// The project Create makes from the draft.
pub fn document(app: &BikeCraftApp, w: &Wizard) -> Result<Value, String> {
    let lang = app.lang();
    let units = app.settings.units;
    if !w.valid(units) {
        return Err(lang.t("startWizard.invalid").into());
    }
    let guide = w.guide(app.engine.resources(), units);
    let mut doc = app.starter_document(&w.starter_id(guide.as_ref()))?;
    if w.frame_id() != "diamond" {
        doc = app.engine.operation(
            "project.special_frame.apply",
            json!({"document": doc, "family": "ordinary", "variant": w.frame_id(), "change_type": true}),
        )?;
    }
    if let Some(configuration) = rider(w, units) {
        doc = app.engine.operation("assembly.rider", json!({"document": doc, "configuration": configuration}))?;
    }
    Ok(doc)
}

/// The rider the new project gets: the loaded profile (avatar, posture, shoes kept)
/// with the measurements as typed, through the Rider profile's own rules
/// ([`crate::forms::ciclista::with_profile`]). `None` without profile or measurements.
pub fn rider(w: &Wizard, units: Units) -> Option<Value> {
    let base = w.profile.as_ref().map_or(Value::Null, |(_, r)| r.clone());
    let before = &base["body_measurements"];
    let mut body: Map<String, Value> = before.as_object().cloned().unwrap_or_default();
    let mut estimated: Vec<Value> = before["estimated_fields"].as_array().cloned().unwrap_or_default();
    for (i, (key, _, _)) in BODY.iter().enumerate() {
        if w.profile.is_some() && w.body[i] == w.loaded[i] {
            // Untouched: the shown text is rounded, the profile keeps its own value.
            continue;
        }
        let typed = w.value(i, units).ok().flatten();
        if typed != before[key].as_f64() {
            // Typed by hand: no longer an estimate.
            estimated.retain(|f| f != key);
        }
        match typed {
            Some(mm) => body.insert((*key).into(), json!(mm)),
            None => body.remove(*key),
        };
    }
    assisted::write(&w.assisted, before, units, Lang::En, &mut body).ok()?;
    if !body.contains_key("height_mm") {
        estimated.clear();
    }
    let any =
        BODY.iter().any(|(key, _, _)| body.contains_key(*key)) || body.contains_key("thigh_mm") || body.contains_key("shoulder_width_mm");
    if !any && base.is_null() {
        return None;
    }
    let body = if any {
        body.entry("protocol").or_insert_with(|| json!("bikecraft-body-v1"));
        body.entry("provenance").or_insert_with(|| json!("self_measured"));
        if estimated.is_empty() {
            body.remove("estimated_fields");
            body.remove("prefill_method");
        } else {
            body.insert("estimated_fields".into(), json!(estimated));
        }
        Value::Object(body)
    } else {
        Value::Null
    };
    Some(crate::forms::ciclista::with_profile(&base, body, base["posture_preference"].clone(), false))
}

/// Create the project and close the wizard; on a refusal keep the draft with the error.
pub fn create(app: &mut BikeCraftApp) {
    let Some(w) = app.wizard.clone() else { return };
    match document(app, &w) {
        Ok(doc) => {
            // A refused load keeps the draft (load shows why).
            if app.load(doc, None, "new", true) {
                app.wizard = None;
                let name = app.doc_name();
                app.toast(format!("{}: {name}", app.lang().t("created")), false);
                // The rider is in the project: show it in Rider → Profile.
                if app.doc().document["rider"].is_object() {
                    app.open_command("rider_profile");
                }
            }
        }
        Err(e) => {
            if let Some(w) = app.wizard.as_mut() {
                w.error = Some(e);
            }
        }
    }
}

/// The window's place: centred, at most 760 pt wide and always inside the screen.
/// One column on phones, so it may take more of the height there.
pub fn window_rect(screen: Rect) -> Rect {
    let w = 760.0_f32.min(screen.width() * 0.94).max(0.0);
    let tallest: f32 = if w < TWO_COLUMNS { 900.0 } else { 640.0 };
    let h = tallest.min(screen.height() * 0.9).max(0.0);
    Rect::from_center_size(screen.center(), vec2(w, h))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    None,
    Create,
    Cancel,
    LoadRider,
}

/// Draw the open wizard (from [`crate::chrome::dialogs`]).
pub fn show(app: &mut BikeCraftApp, ui: &Ui) {
    let Some(mut w) = app.wizard.take() else { return };
    let ctx = ui.ctx().clone();
    let id = Id::unique("bike-wizard");
    let screen = ctx.content_rect();
    let placed = window_rect(screen);
    let area = egui::Modal::default_area(id).fade_in(false).anchor(Align2::CENTER_CENTER, placed.center() - screen.center());
    let t = app.tokens;
    let lang = app.lang();
    let units = app.settings.units;
    let resources = app.engine.resources();
    let mut outcome = Outcome::None;
    let mut shown = None;
    egui::Modal::new(id).area(area).frame(egui::Frame::NONE).show(&ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(placed.size(), Sense::hover());
        shown = Some(rect);
        widgets::paint_card(ui, rect, &t);
        ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::same(size::RADIUS_LG - 1), t.panel);
        crate::workspace::panel_header(ui, &t, rect, "sparkles", lang.t("wizard_title"));
        let close = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
        if widgets::icon_button_at(ui, close, "x", lang.t("close"), t.icon, t.hover).clicked() {
            outcome = Outcome::Cancel;
        }
        let mut actions = [(lang.t("wizard.confirm"), widgets::Kind::Primary, true), (lang.t("cancel"), widgets::Kind::Quiet, true)];
        let (height, stacked) = widgets::actions_height(ui, rect.width() - 28.0, &actions);
        let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - height - 20.0), rect.max);
        ui.painter().hline(foot.left() + 1.0..=foot.right() - 1.0, foot.top(), Stroke::new(1.0, t.border));
        let body = Rect::from_min_max(
            pos2(rect.left() + 14.0, rect.top() + panels::HEADER_HEIGHT + 8.0),
            pos2(rect.right() - 14.0, foot.top() - 6.0),
        );
        let guide = w.guide(resources, units);
        if body.width() >= TWO_COLUMNS {
            let gap = 18.0;
            let left = Rect::from_min_max(body.min, pos2(body.left() + body.width() * 0.56, body.bottom()));
            let right = Rect::from_min_max(pos2(left.right() + gap, body.top()), body.max);
            ui.painter().vline(left.right() + gap / 2.0, body.y_range(), Stroke::new(1.0, t.border));
            column(ui, left, "bike-wizard-left", |ui| {
                if choices(ui, app, &mut w, guide.as_ref()) {
                    outcome = Outcome::LoadRider;
                }
            });
            let guide = w.guide(resources, units);
            column(ui, right, "bike-wizard-right", |ui| summary(ui, &t, lang, units, resources, &w, guide.as_ref()));
        } else {
            column(ui, body, "bike-wizard-one", |ui| {
                if let Some(error) = w.error.as_ref().filter(|_| stacked) {
                    ui.colored_label(t.error, error);
                }
                if choices(ui, app, &mut w, guide.as_ref()) {
                    outcome = Outcome::LoadRider;
                }
                ui.add_space(8.0);
                ui.separator();
                let guide = w.guide(resources, units);
                summary(ui, &t, lang, units, resources, &w, guide.as_ref());
            });
        }
        actions[0].2 = w.valid(units);
        let mut footer = ui.new_child(
            egui::UiBuilder::new().max_rect(foot.shrink2(vec2(14.0, 10.0))).layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        match widgets::dialog_actions(&mut footer, stacked, &actions, None) {
            Some(0) => outcome = Outcome::Create,
            Some(_) => outcome = Outcome::Cancel,
            None => {}
        }
        if let Some(error) = w.error.as_ref().filter(|_| !stacked) {
            footer.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.label(RichText::new(error).size(size::FONT_SMALL).color(t.error));
            });
        }
    });
    if shown.is_some() {
        app.probe.window = shown;
    }
    if app.wizard.is_none() {
        app.wizard = Some(w);
    }
    match outcome {
        Outcome::Create => create(app),
        Outcome::Cancel => app.wizard = None,
        Outcome::LoadRider => app.pick_rider_file(),
        Outcome::None => {}
    }
}

fn column(ui: &mut Ui, rect: Rect, salt: &str, add: impl FnOnce(&mut Ui)) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(rect.expand2(vec2(4.0, 0.0)));
    egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(&mut child, |ui| {
        ui.set_width(rect.width() - 10.0);
        add(ui);
    });
}

fn heading(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).font(theme::font_semibold(size::FONT_LABEL)).color(t.text));
    ui.add_space(2.0);
}

fn note(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.label(RichText::new(text).size(size::FONT_SMALL).color(t.text_dim));
}

/// Options that wrap; returns the clicked one.
fn chips(ui: &mut Ui, t: &Tokens, chosen: usize, options: &[String], badge: Option<usize>, badge_text: &str) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (i, text) in options.iter().enumerate() {
            let on = i == chosen;
            let shown = if badge == Some(i) { format!("{text} · {badge_text}") } else { text.clone() };
            let ink = if on { t.accent } else { t.text };
            if ui.selectable_label(on, RichText::new(shown).size(size::FONT_LABEL).color(ink)).clicked() && !on {
                clicked = Some(i);
            }
        }
    });
    clicked
}

fn measure_row(ui: &mut Ui, t: &Tokens, label: &str, text: &mut String, units: Units, example_mm: f64, invalid: bool) {
    // On a narrow window the box goes under its name.
    ui.horizontal_wrapped(|ui| {
        ui.set_min_height(size::ROW_HEIGHT);
        let (r, title) = ui.allocate_exact_size(vec2(LABEL_W, size::ROW_HEIGHT), Sense::hover());
        title.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
        let shown = widgets::elide(ui, label, theme::font(size::FONT_LABEL), LABEL_W - 6.0);
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, shown, theme::font(size::FONT_LABEL), t.text);
        let hint = format!("{:.0}", units.show(example_mm));
        let edit = egui::TextEdit::singleline(text).desired_width(90.0).hint_text(hint).text_color(if invalid { t.error } else { t.text });
        ui.add(edit).labelled_by(title.id);
        ui.label(RichText::new(units.suffix()).size(size::FONT_LABEL).color(t.text_dim));
    });
}

/// The left column: the rider first (Q128), then use, frame type and size.
/// Returns true when Load rider profile was clicked.
fn choices(ui: &mut Ui, app: &BikeCraftApp, w: &mut Wizard, guide: Option<&Guide>) -> bool {
    let (t, lang, units) = (&app.tokens, app.lang(), app.settings.units);
    let before = w.clone();
    heading(ui, t, lang.t("startWizard.rider"));
    note(ui, t, lang.t("startWizard.riderHelp"));
    let mut load = false;
    ui.horizontal_wrapped(|ui| {
        load = widgets::fitted_button(ui, lang.t("riderFile.load"), widgets::Kind::Secondary, true).clicked();
        if let Some((name, _)) = &w.profile {
            ui.label(RichText::new(lang.f("riderFile.loaded", &[("name", name)])).size(size::FONT_SMALL).color(t.text_dim));
        }
    });
    let shown = if w.more { BODY.len() } else { 2 };
    for (i, (key, _, _)) in BODY.iter().enumerate().take(shown) {
        let bad = w.value(i, units).is_err();
        let label = lang.t(&format!("riderProfile.field.{key}"));
        measure_row(ui, t, label, &mut w.body[i], units, EXAMPLES[i], bad);
        if bad {
            let (_, lo, hi) = BODY[i];
            ui.colored_label(t.error, assisted::range(lang, label, units, lo, hi));
        }
        if i == 4 {
            note(ui, t, lang.t("body.foot"));
        }
        if i < 2 {
            note(ui, t, lang.t(&format!("riderProfile.method.{key}")));
        }
    }
    if !w.more && ui.link(lang.t("startWizard.more")).clicked() {
        w.more = true;
    }
    let rider = w.profile.as_ref().map_or(&Value::Null, |(_, rider)| rider);
    let body = &rider["body_measurements"];
    let inputs = assisted::Inputs {
        rider,
        front: &Value::Null,
        measurements: bikecraft_core::anthropometry::BodyInputs {
            height_mm: w.height_mm(units).ok().flatten(),
            inseam_mm: w.inseam_mm(units).ok().flatten(),
            torso_mm: w.value(2, units).ok().flatten(),
            arm_mm: w.value(3, units).ok().flatten(),
            foot_mm: w.value(4, units).ok().flatten(),
            reference_group: serde_json::from_value(body["reference_group"].clone()).ok(),
        },
        estimated: w.loaded[1] == w.body[1]
            && body["estimated_fields"].as_array().is_some_and(|keys| keys.iter().any(|k| k == "inseam_mm")),
    };
    assisted::show(ui, app, &mut w.assisted, inputs);
    ui.add_space(6.0);

    heading(ui, t, lang.t("bikeWizard.useLegend"));
    let uses: Vec<String> = USES.iter().map(|(u, _)| lang.t(&format!("startWizard.use.{u}")).to_owned()).collect();
    if let Some(i) = chips(ui, t, w.use_index, &uses, None, "") {
        w.use_index = i;
    }
    note(ui, t, lang.t(&format!("metalStarter.{}Help", w.family())));
    ui.add_space(6.0);

    heading(ui, t, lang.t("startWizard.frame"));
    let frames: Vec<String> = FRAMES.iter().map(|(_, k)| lang.t(&format!("topology.preset.{k}.label")).to_owned()).collect();
    if let Some(i) = chips(ui, t, w.frame, &frames, None, "") {
        w.frame = i;
    }
    note(ui, t, lang.t(&format!("topology.preset.{}.description", FRAMES[w.frame].1)));
    ui.add_space(6.0);

    heading(ui, t, lang.t("startWizard.size"));
    let sizes: Vec<String> = SIZES.iter().map(|s| (*s).to_owned()).collect();
    if let Some(i) = chips(ui, t, w.chosen_size(guide), &sizes, guide.map(|g| g.suggested), lang.t("startWizard.suggested")) {
        w.size = Some(i);
    }
    if w.size.is_some_and(|s| Some(s) != guide.map(|g| g.suggested))
        && guide.is_some()
        && ui.link(lang.t("startWizard.useSuggested")).clicked()
    {
        w.size = None;
    }
    // A new use or new measurements bring the suggestion back.
    if w.use_index != before.use_index || w.body[..2] != before.body[..2] {
        w.size = None;
        w.error = None;
    }
    load
}

fn summary(ui: &mut Ui, t: &Tokens, lang: Lang, units: Units, resources: &Resources, w: &Wizard, guide: Option<&Guide>) {
    let size_index = w.chosen_size(guide);
    let id = starter_id(w.family(), size_index);
    heading(ui, t, lang.t("startWizard.summary"));
    let name = lang.f(&format!("metalStarter.{}", w.family()), &[("size", SIZES[size_index])]);
    let frame = lang.t(&format!("topology.preset.{}.label", FRAMES[w.frame].1));
    ui.label(RichText::new(format!("{name} · {frame}")).size(size::FONT_BODY).color(t.text));
    if let Ok(doc) = projects::new(&id, None, resources) {
        let g = &doc["geometry"];
        let mm = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{} {}", units.format(v, lang), units.suffix()));
        egui::Grid::new("bike-wizard-dims").num_columns(2).spacing(vec2(12.0, 2.0)).show(ui, |ui| {
            for (key, value) in [
                ("stack", g["stack"].as_f64()),
                ("reach", g["reach"].as_f64()),
                ("seat", g["seat_length"].as_f64()),
                ("standover", standover(resources, &id)),
            ] {
                ui.label(RichText::new(lang.t(&format!("startWizard.dim.{key}"))).size(size::FONT_SMALL).color(t.text_dim));
                ui.label(RichText::new(mm(value)).size(size::FONT_SMALL).color(t.text));
                ui.end_row();
            }
        });
    }
    ui.add_space(8.0);
    heading(ui, t, lang.t("startWizard.guide.title"));
    match guide {
        None => note(ui, t, lang.t("startWizard.guide.none")),
        Some(g) => {
            let room = length(lang, units, g.clearance_mm[g.suggested].max(0.0));
            ui.label(
                RichText::new(lang.f("startWizard.guide.suggest", &[("size", SIZES[g.suggested]), ("clearance", &room)]))
                    .size(size::FONT_BODY)
                    .color(t.text),
            );
            if g.estimated {
                note(ui, t, &lang.f("startWizard.guide.estimated", &[("inseam", &length(lang, units, g.inseam_mm))]));
            }
            match g.fit {
                Fit::BelowSmallest => note(ui, t, lang.t("startWizard.guide.small")),
                Fit::AboveLargest => note(ui, t, lang.t("startWizard.guide.large")),
                Fit::Within => {}
            }
            if w.frame_id() != "diamond" {
                note(ui, t, lang.t("startWizard.guide.frame"));
            }
        }
    }
    note(ui, t, lang.t("startWizard.guide.caveat"));
    ui.add_space(8.0);
    let measured = w.measured(units) || w.profile.is_some();
    note(ui, t, lang.t(if measured { "startWizard.after.rider" } else { "startWizard.after.frame" }));
}
