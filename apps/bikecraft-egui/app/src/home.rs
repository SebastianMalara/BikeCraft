//! The Start page (Q84, UI plan §3.5): blue rail on the left, then "New" tiles,
//! recent projects, starter projects and examples. On phones (Q91) the rail
//! keeps only its icons and the cards stack in one column.

use bikecraft_ui_kit::start_page as sp;
use bikecraft_ui_kit::theme::{self, size};
use egui::{pos2, vec2, Rect, Ui};

use crate::app::{date, BikeCraftApp, Screen};
use crate::io::Action;

/// Below this width (phones) the rail keeps only its icons.
pub const PHONE_WIDTH: f32 = 640.0;
const PHONE_RAIL: f32 = 52.0;
/// Below this content width the cards stack in one column.
const ONE_COLUMN: f32 = 520.0;
/// Starter cards hold a name, a description and the approximate size line.
const STARTER_HEIGHT: f32 = 92.0;

pub fn show(app: &mut BikeCraftApp, ui: &mut Ui, area: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    ui.painter().rect_filled(area, 0.0, t.file_background);

    // The rail; narrower on tablets so the content keeps room, icons only on phones.
    let icons_only = area.width() < PHONE_WIDTH;
    let rail_w = if icons_only {
        PHONE_RAIL
    } else if area.width() < 1100.0 {
        208.0
    } else {
        size::FILE_NAV_WIDTH
    };
    let rail = Rect::from_min_size(area.min, vec2(rail_w, area.height()));
    ui.painter().rect_filled(rail, 0.0, t.file_rail);
    let mut y = rail.top() + 10.0;
    let item = |y: f32| Rect::from_min_size(pos2(rail.left() + 8.0, y), vec2(rail.width() - 16.0, size::FILE_NAV_HEIGHT));
    let rail_item = |ui: &Ui, rect: Rect, icon: &str, label: &str, shortcut: &str, selected: bool| {
        if icons_only {
            sp::rail_icon(ui, rect, icon, label, selected)
        } else {
            sp::rail_item(ui, rect, icon, label, shortcut, selected)
        }
    };
    if app.has_doc() {
        let back = format!("{} {}", lang.t("back_to"), app.doc_name());
        let back_label: String =
            if back.chars().count() > 26 && !icons_only { format!("{}…", back.chars().take(25).collect::<String>()) } else { back };
        if rail_item(ui, item(y), "arrow-left", &back_label, "Esc", false).clicked() {
            app.screen = Screen::Work;
        }
        y += size::FILE_NAV_HEIGHT + 8.0;
        sp::rail_separator(ui, y - 4.0, rail.left(), rail.right());
    }
    let mac = crate::app::mac(ui.ctx());
    let sc = |id: &str| crate::commands::find(id).and_then(|c| c.shortcut).map(|s| s.text(mac)).unwrap_or_default();
    let entries: [(&str, &str, &str, Option<Action>); 4] = [
        ("house", "start", "", None),
        ("file-plus", "new", "new", None),
        ("folder-open", "open", "open", Some(Action::Open)),
        ("file-input", "import", "import", Some(Action::ImportBikegeocalc)),
    ];
    for (icon, key, cmd, action) in entries {
        if rail_item(ui, item(y), icon, lang.t(key), &sc(cmd), key == "start").clicked() {
            match (key, action) {
                ("new", _) => app.new_from_starter("blank"),
                (_, Some(a)) => app.send(a),
                _ => {}
            }
        }
        y += size::FILE_NAV_HEIGHT;
    }
    // Reusable project templates: start a project from one, or save one.
    if rail_item(ui, item(y), "layout-template", lang.t("template.title"), &sc("templates"), false).clicked() {
        app.send(Action::Templates);
    }
    y += size::FILE_NAV_HEIGHT;
    y += 8.0;
    sp::rail_separator(ui, y - 4.0, rail.left(), rail.right());
    let mac = crate::app::mac(ui.ctx());
    let sc = |id: &str| crate::commands::find(id).and_then(|c| c.shortcut).map(|s| s.text(mac)).unwrap_or_default();
    if app.has_doc() {
        for (icon, key, action) in [("save", "save", Action::Save), ("save", "save_as", Action::SaveAs)] {
            if rail_item(ui, item(y), icon, lang.t(key), &sc(key), false).clicked() {
                app.send(action);
            }
            y += size::FILE_NAV_HEIGHT;
        }
    }
    // The revision archive opens with or without a project (UI plan §3.5 "Revisions").
    if rail_item(ui, item(y), "history", lang.t("revisions"), &sc("archive"), false).clicked() {
        app.send(Action::Archive);
    }
    y += size::FILE_NAV_HEIGHT;
    if rail_item(ui, item(y), "lock", lang.t("share.entry"), &sc("share"), false).clicked() {
        app.send(Action::Share);
    }
    y += size::FILE_NAV_HEIGHT;
    y += 8.0;
    sp::rail_separator(ui, y - 4.0, rail.left(), rail.right());
    for (icon, key, action) in [("settings", "settings", Action::Settings), ("info", "about", Action::About)] {
        if rail_item(ui, item(y), icon, lang.t(key), &sc(key), false).clicked() {
            app.send(action);
        }
        y += size::FILE_NAV_HEIGHT;
    }

    // The content, scrolling.
    let content = Rect::from_min_max(pos2(rail.right(), area.top()), area.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)));
    egui::ScrollArea::vertical().id_salt("home-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        let inset_x = if content.width() < PHONE_WIDTH {
            14.0
        } else if content.width() < 900.0 {
            24.0
        } else {
            40.0
        };
        let width = (content.width() - 2.0 * inset_x).min(1100.0);
        let left = content.left() + inset_x;
        let top = ui.min_rect().top() + 28.0;
        let mut y = top;
        let title = ui.painter().layout_no_wrap(lang.t("start").into(), theme::font_semibold(size::FONT_START_TITLE), t.text);
        let th = title.size().y;
        let heading = ui.interact(Rect::from_min_size(pos2(left, y), title.size()), ui.unique_id().with("start"), egui::Sense::hover());
        heading.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, lang.t("start")));
        ui.ctx().accesskit_node_builder(heading.id, |n| n.set_level(1));
        ui.painter().galley(pos2(left, y), title, t.text);
        y += th + 22.0;

        // New
        sp::section_title(ui, pos2(left, y), lang.t("new_section"));
        y += 30.0;
        let cols = if width > 900.0 {
            4
        } else if width > ONE_COLUMN {
            2
        } else {
            1
        };
        let gap = 14.0;
        let tw = (width - gap * (cols as f32 - 1.0)) / cols as f32;
        let tiles: [(&str, &str, &str, bool); 4] = [
            ("file-plus", "blank_title", "blank_sub", true),
            ("sparkles", "wizard_title", "wizard_sub", false),
            ("folder-open", "open", "open_sub", false),
            ("file-input", "import", "import_sub", false),
        ];
        for (i, (icon, title, sub, primary)) in tiles.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(left + (i % cols) as f32 * (tw + gap), y + (i / cols) as f32 * (size::FILE_TILE_HEIGHT + gap)),
                vec2(tw, size::FILE_TILE_HEIGHT),
            );
            let resp = sp::tile(ui, r, icon, lang.t(title).trim_end_matches('…'), lang.t(sub), *primary);
            match *title {
                "blank_title" if resp.clicked() => app.new_from_starter("blank"),
                "wizard_title" if resp.clicked() => app.wizard = Some(crate::wizard::Wizard::new()),
                "open" if resp.clicked() => app.send(Action::Open),
                "import" => {
                    egui::Popup::menu(&resp).show(|ui| {
                        ui.set_min_width(260.0);
                        if ui.button(lang.t("import_bgc_file")).clicked() {
                            app.send(Action::ImportBikegeocalc);
                        }
                        if ui.button(lang.t("import_bgc_link")).clicked() {
                            app.link_dialog = Some(String::new());
                        }
                        if ui.button(lang.t("import_bcad")).clicked() {
                            app.send(Action::ImportBcad);
                        }
                        if ui.button(lang.t("import_csv")).clicked() {
                            app.send(Action::ImportCsv);
                        }
                    });
                }
                _ => {}
            }
        }
        y += (tiles.len().div_ceil(cols)) as f32 * (size::FILE_TILE_HEIGHT + gap) + 14.0;

        // Recent
        sp::section_title(ui, pos2(left, y), lang.t("recent"));
        y += 30.0;
        let recent: Vec<_> = app.recent_projects().take(5).cloned().collect();
        if recent.is_empty() {
            // Wrapped to the content width (two lines on a phone).
            let note = ui.painter().layout(lang.t("no_recent").to_owned(), theme::font(size::FONT_BODY), t.text_dim, width);
            let nh = note.size().y;
            ui.painter().galley(pos2(left, y + 4.0), note, t.text_dim);
            y += nh + 18.0;
        } else {
            for r in &recent {
                let row = Rect::from_min_size(pos2(left, y), vec2(width, size::FILE_RECENT_HEIGHT));
                if sp::recent_row(ui, row, &r.name, &r.path, &date(r.when), lang.t("project")).clicked() {
                    app.open_recent(&r.path);
                }
                y += size::FILE_RECENT_HEIGHT + 2.0;
            }
            y += 12.0;
        }

        // Starters, with the approximate size guide (#196): what S, M and L mean,
        // the inseam each metal size suits, and the wizard's suggestion from your measurements.
        sp::section_title(ui, pos2(left, y), lang.t("starters"));
        y += 30.0;
        let guide = ui.painter().layout(lang.t("startWizard.card.note").to_owned(), theme::font(size::FONT_SMALL), t.text_dim, width);
        let gh = guide.size().y;
        ui.painter().galley(pos2(left, y), guide, t.text_dim);
        y += gh + 2.0;
        let find_text = lang.t("startWizard.card.find");
        let find_w = ui.painter().layout_no_wrap(find_text.into(), theme::font(size::FONT_SMALL), t.accent).size().x + 6.0;
        let find = ui.put(
            Rect::from_min_size(pos2(left, y), vec2(find_w.min(width), 20.0)),
            egui::Link::new(egui::RichText::new(find_text).size(size::FONT_SMALL)),
        );
        if find.clicked() {
            app.wizard = Some(crate::wizard::Wizard::new());
        }
        y += 28.0;
        let cols = if width > 900.0 {
            3
        } else if width > ONE_COLUMN {
            2
        } else {
            1
        };
        let cw = (width - gap * (cols as f32 - 1.0)) / cols as f32;
        let starters = app.starters.clone();
        let card_h = STARTER_HEIGHT;
        for (i, (id, label, desc)) in starters.iter().enumerate() {
            let r =
                Rect::from_min_size(pos2(left + (i % cols) as f32 * (cw + gap), y + (i / cols) as f32 * (card_h + gap)), vec2(cw, card_h));
            let sub = match crate::sizing::card_line(lang, app.settings.units, app.engine.resources(), id) {
                Some(line) => format!("{desc}\n{line}"),
                None => desc.clone(),
            };
            if sp::tile(ui, r, "bike", label, &sub, false).clicked() {
                app.new_from_starter(id);
            }
        }
        y += starters.len().div_ceil(cols) as f32 * (card_h + gap) + 14.0;

        // Examples
        sp::section_title(ui, pos2(left, y), lang.t("examples"));
        y += 30.0;
        let examples: Vec<(&str, serde_json::Value)> = app.examples.clone();
        for (i, (name, doc)) in examples.iter().enumerate() {
            let r = Rect::from_min_size(pos2(left + (i % cols) as f32 * (cw + gap), y + (i / cols) as f32 * (72.0 + gap)), vec2(cw, 72.0));
            if sp::tile(ui, r, "book-open", name, lang.t("example"), false).clicked() {
                app.load(doc.clone(), None, "example", true);
            }
        }
        y += examples.len().div_ceil(cols) as f32 * (72.0 + gap) + 24.0;
        ui.allocate_rect(Rect::from_min_max(pos2(left, top), pos2(left + width, y)), egui::Sense::hover());
    });
}
