//! Disegno's sheet panels and view commands. Paper and title block follow the
//! controls in Studio's drawing-sheet.js, with session settings per project tab.

use super::{no_action, no_instant, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::app::BikeCraftApp;
use crate::sheet::{self, Options, View, MAX_PAGES, VIEWS};

pub const PANELS: &[Panel] = &[
    Panel { cmd: "paper", frame_lock: false, build: paper, apply: apply_settings, instant: no_instant, action: no_action },
    Panel { cmd: "title_block", frame_lock: false, build: title, apply: apply_settings, instant: no_instant, action: no_action },
    Panel { cmd: "multi_sheet", frame_lock: false, build: collection, apply: no_apply, instant: no_instant, action: collection_action },
    command("view_side"),
    command("view_chainstay"),
    command("view_seatstay"),
    command("view_cockpit"),
    command("separate_window"),
];

const fn command(cmd: &'static str) -> Panel {
    Panel { cmd, frame_lock: false, build: canvas_command, apply: no_apply, instant: no_instant, action: no_action }
}

fn canvas_command(c: &Ctx) -> Form {
    // The canvas consumes the command as soon as it is active. The window flag
    // keeps the transient command from reserving space during the first Fit.
    Form { window: true, notes: vec![c.t("sheet.help")], ..Form::default() }
}

fn no_apply(_: &Draft) -> Outcome {
    Ok(None)
}

fn choices(c: &Ctx, values: &[(&str, &str)]) -> Vec<(String, String)> {
    values.iter().map(|(value, key)| (value.to_string(), c.t(key))).collect()
}

fn paper(c: &Ctx) -> Form {
    let options = Options::for_app(c.app);
    let mut f = Form { transient_draft: true, ..Form::default() };
    f.push(c.choice(
        "paper",
        "common.format",
        [("a4", "A4"), ("a3", "A3"), ("letter", "Letter")].into_iter().map(|(key, label)| (key.into(), label.into())).collect(),
        &options.paper,
    ));
    f.push(c.choice(
        "orientation",
        "preferences.orientation",
        choices(c, &[("landscape", "preferences.landscape"), ("portrait", "preferences.portrait")]),
        &options.orientation,
    ));
    f.push(
        Field::new(
            "scale",
            c.t("sheet.scale"),
            Kind::Number { unit: Unit::Plain, min: None, max: None },
            options.scale.map(|scale| scale.to_string()).unwrap_or_default(),
        )
        .hint(c.t("sheet.autoHelp")),
    );
    f.push(c.choice(
        "units",
        "preferences.units",
        choices(c, &[("mm", "preferences.millimetres"), ("in", "preferences.inches")]),
        &options.units,
    ));
    f
}

fn title(c: &Ctx) -> Form {
    let options = Options::for_app(c.app);
    let mut f = Form { transient_draft: true, ..Form::default() };
    f.push(Field::new("title", c.t("sheet.title"), Kind::Text, options.title));
    f.push(Field::new("subtitle", c.t("sheet.subtitle"), Kind::Text, options.subtitle));
    let languages = [
        crate::i18n::Lang::It,
        crate::i18n::Lang::En,
        crate::i18n::Lang::De,
        crate::i18n::Lang::Es,
        crate::i18n::Lang::Fr,
        crate::i18n::Lang::Pt,
    ];
    f.push(c.choice(
        "language",
        "preferences.sheetLanguage",
        languages.into_iter().map(|lang| (lang.code().into(), lang.native_name().into())).collect(),
        &options.language,
    ));
    f.push(c.choice(
        "font",
        "preferences.font",
        vec![("sans".into(), "Sans serif".into()), ("mono".into(), c.t("preferences.mono"))],
        &options.font,
    ));
    f.push(c.check("grid", "sheet.grid", options.grid));
    f
}

fn apply_settings(d: &Draft) -> Outcome {
    let mut options = Options::for_app(d.app);
    for (field, value) in &d.edits {
        let text = || value.as_str().unwrap_or_default().to_owned();
        match field.key.as_str() {
            "paper" => options.paper = text(),
            "orientation" => options.orientation = text(),
            "units" => options.units = text(),
            "title" => options.title = text(),
            "subtitle" => options.subtitle = text(),
            "language" => options.language = text(),
            "font" => options.font = text(),
            "grid" => options.grid = value.as_bool().unwrap_or(false),
            "scale" => {
                options.scale = if value.is_null() {
                    None
                } else {
                    let scale = value.as_f64().filter(|n| n.fract() == 0.0 && (1.0..=200.0).contains(n));
                    Some(scale.ok_or_else(|| d.field_error("scale", d.app.lang().t("sheet.invalidScale").into()))? as u16)
                };
            }
            _ => {}
        }
    }
    sheet::apply_options(d.app, options)?;
    d.app.doc().sheet.refresh_draft.set(true);
    Ok(None)
}

const ADD_FILE: &str = "tavola.add_file";

fn button(c: &Ctx, key: &str, label: &str, enabled: bool) -> Field {
    Field::new(key, c.t(label), Kind::Button, "").enabled(enabled)
}

fn view_choices(c: &Ctx) -> Vec<(String, String)> {
    VIEWS.into_iter().map(|view| (view.id().into(), view.label(c.lang).into())).collect()
}

fn collection(c: &Ctx) -> Form {
    let state = &c.app.doc().sheet;
    let mut f = Form { window: true, ..Form::default() };
    let view = c.sel("view", state.view.id());
    f.push(c.choice("view", "sheet.importView", view_choices(c), &view).behaviour(Behaviour::Selector));
    f.push(button(c, ADD_FILE, "sheet.addFiles", state.imported().len() + 1 < MAX_PAGES));
    let project = c.app.doc_name();
    let options = Options::for_app(c.app);
    let current_summary = [
        project,
        state.view.label(c.lang).into(),
        options.paper_label().into(),
        options.scale.map_or_else(|| c.t("sheet.auto"), |scale| format!("1:{scale}")),
    ];
    let rows = std::iter::once(current_summary.to_vec())
        .chain(state.imported().iter().map(|page| {
            let view = VIEWS.into_iter().find(|view| page.metadata["view"] == view.id()).unwrap_or_default();
            vec![
                page.label.clone(),
                view.label(c.lang).into(),
                page.metadata["paper"].as_str().unwrap_or_default().into(),
                format!("1:{}", page.metadata["scale"]),
            ]
        }))
        .collect();
    f.push(Field::new(
        "pages",
        c.t("sheet.batch"),
        Kind::Table { columns: vec![c.t("tavola.project"), c.t("tab.viste"), c.t("common.format"), c.t("sheet.scale")], rows },
        "",
    ));
    if !state.imported().is_empty() {
        let entries = state.imported().iter().enumerate().map(|(i, page)| (i.to_string(), format!("{}. {}", i + 2, page.label))).collect();
        let index = c.sel("page", "0").parse::<usize>().unwrap_or(0).min(state.imported().len() - 1);
        f.push(c.choice("page", "tavola.importedPage", entries, &index.to_string()).behaviour(Behaviour::Selector));
        f.push(button(c, "move_up", "sheet.moveUp", index > 0));
        f.push(button(c, "move_down", "sheet.moveDown", index + 1 < state.imported().len()));
        f.push(button(c, "remove", "sheet.remove", true));
    }
    f
}

pub fn import(app: &mut BikeCraftApp, name: String, bytes: &[u8], view: View) -> Result<(), String> {
    let lang = app.lang();
    if app.doc().sheet.imported().len() + 1 >= MAX_PAGES {
        return Err(lang.f("sheet.pageLimit", &[("count", &MAX_PAGES.to_string())]));
    }
    // Studio's importFiles sends the parsed document straight to studio.sheet.
    let doc = bikecraft_host::project::parse(bytes).map_err(|error| {
        let text = if error.key == "project.tooLarge" { lang.t("project.tooLarge") } else { lang.t("sheet.unreadable") };
        format!("{name} · {text}")
    })?;
    let options = Options { show_components: true, ..Options::for_app(app) };
    let page = sheet::render_project(&app.engine, &doc, &options, view, lang, app.doc().sheet.centerlines, name.clone())
        .map_err(|error| format!("{name} · {error}"))?;
    app.doc_mut().sheet.push_import(page);
    Ok(())
}

fn collection_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == ADD_FILE {
        if let Some((name, bytes)) = app.take_panel_file() {
            let view = app
                .panel()
                .and_then(|panel| panel.sel.get("view"))
                .and_then(|id| VIEWS.into_iter().find(|view| view.id() == id))
                .unwrap_or(app.doc().sheet.view);
            import(app, name, &bytes, view)?;
            app.reset_draft();
        } else if app.doc().sheet.imported().len() + 1 < MAX_PAGES {
            app.pick_panel_file(ADD_FILE);
        }
        return Ok(None);
    }
    let count = app.doc().sheet.imported().len();
    let Some(last) = count.checked_sub(1) else { return Ok(None) };
    let index = app.panel().and_then(|panel| panel.sel.get("page")).and_then(|index| index.parse::<usize>().ok()).unwrap_or(0).min(last);
    let state = &mut app.doc_mut().sheet;
    let next = match key {
        "move_up" if index > 0 => {
            state.move_import(index, -1);
            index - 1
        }
        "move_down" if index < last => {
            state.move_import(index, 1);
            index + 1
        }
        "remove" => {
            state.remove_import(index);
            index.min(last.saturating_sub(1))
        }
        _ => return Ok(None),
    };
    app.form_select("page", next.to_string());
    Ok(None)
}

pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    let lang = app.lang();
    let state = &app.doc().sheet;
    let options = Options::for_app(app);
    let row = |label: String, value: String, cmd| TreeRow { label, value, cmd, sel: Vec::new(), eye: None };
    let mut rows = vec![row(lang.t("cmd.paper").into(), options.paper_label().into(), "paper")];
    rows.extend(VIEWS.into_iter().map(|view| {
        let value = if view == state.view { lang.t("tavola.active").into() } else { String::new() };
        row(view.label(lang).into(), value, view.command())
    }));
    let mut shop = row(lang.t("shop.tubeSheets").into(), String::new(), "cut_list");
    shop.sel.push(("view".into(), "tube_sheets".into()));
    rows.push(shop);
    rows.push(row(lang.t("cmd.title_block").into(), String::new(), "title_block"));
    rows.push(row(lang.t("cmd.multi_sheet").into(), (state.imported().len() + 1).to_string(), "multi_sheet"));
    vec![TreeGroup { icon: "bc-drawing-sheet", label: lang.t("sheets").into(), rows }]
}
