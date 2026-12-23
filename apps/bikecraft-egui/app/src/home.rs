//! The Start page (Q84, UI plan §3.5): blue rail on the left, then "New" tiles,
//! recent projects, starter projects and examples. On phones (Q91) the rail
//! keeps only its icons and the cards stack in one column.

use bikecraft_ui_kit::start_page as sp;
use bikecraft_ui_kit::theme::{self, size};
use egui::{pos2, vec2, Rect, Ui};

use crate::app::{date, BikeCraftApp, Screen};
use crate::io::Action;

/// Below this width (phones) the rail shows compact icon+caption tiles with an expandable drawer.
pub const PHONE_WIDTH: f32 = 640.0;
const PHONE_RAIL: f32 = 60.0;
const PHONE_DRAWER: f32 = 220.0;
const PHONE_ITEM_HEIGHT: f32 = 48.0;
/// Below this content width the cards stack in one column.
const ONE_COLUMN: f32 = 520.0;
/// Starter cards hold a name, a description and the approximate size line.
const STARTER_HEIGHT: f32 = 92.0;

struct RailEntry {
    icon: &'static str,
    short: String,
    full: String,
    shortcut: String,
    selected: bool,
    action: RailAction,
}

#[derive(Clone, Copy)]
enum RailAction {
    Back,
    Start,
    NewBlank,
    App(Action),
}

fn build_rail_entries(app: &BikeCraftApp, ui: &Ui) -> Vec<Option<RailEntry>> {
    let lang = app.lang();
    let mac = crate::app::mac(ui.ctx());
    let sc = |id: &str| crate::commands::find(id).and_then(|c| c.shortcut).map(|s| s.text(mac)).unwrap_or_default();
    let mut entries: Vec<Option<RailEntry>> = Vec::new();
    if app.has_doc() {
        let back = format!("{} {}", lang.t("back_to"), app.doc_name());
        entries.push(Some(RailEntry {
            icon: "arrow-left",
            short: lang.t("home.rail.back").to_owned(),
            full: back,
            shortcut: "Esc".to_owned(),
            selected: false,
            action: RailAction::Back,
        }));
        entries.push(None);
    }
    let clean = |s: &str| s.trim_end_matches('…').to_owned();
    entries.push(Some(RailEntry {
        icon: "house",
        short: clean(lang.t("start")),
        full: lang.t("start").to_owned(),
        shortcut: String::new(),
        selected: true,
        action: RailAction::Start,
    }));
    entries.push(Some(RailEntry {
        icon: "file-plus",
        short: clean(lang.t("new")),
        full: lang.t("new").to_owned(),
        shortcut: sc("new"),
        selected: false,
        action: RailAction::NewBlank,
    }));
    entries.push(Some(RailEntry {
        icon: "folder-open",
        short: clean(lang.t("open")),
        full: lang.t("open").to_owned(),
        shortcut: sc("open"),
        selected: false,
        action: RailAction::App(Action::Open),
    }));
    entries.push(Some(RailEntry {
        icon: "file-input",
        short: clean(lang.t("import")),
        full: lang.t("import").to_owned(),
        shortcut: sc("import"),
        selected: false,
        action: RailAction::App(Action::ImportBikegeocalc),
    }));
    entries.push(Some(RailEntry {
        icon: "layout-template",
        short: lang.t("home.rail.templates").to_owned(),
        full: lang.t("template.title").to_owned(),
        shortcut: sc("templates"),
        selected: false,
        action: RailAction::App(Action::Templates),
    }));
    entries.push(None);
    if app.has_doc() {
        entries.push(Some(RailEntry {
            icon: "save",
            short: lang.t("home.rail.save").to_owned(),
            full: lang.t("save").to_owned(),
            shortcut: sc("save"),
            selected: false,
            action: RailAction::App(Action::Save),
        }));
        entries.push(Some(RailEntry {
            icon: "file-down",
            short: lang.t("home.rail.save_as").to_owned(),
            full: lang.t("save_as").to_owned(),
            shortcut: sc("save_as"),
            selected: false,
            action: RailAction::App(Action::SaveAs),
        }));
    }
    entries.push(Some(RailEntry {
        icon: "history",
        short: clean(lang.t("revisions")),
        full: lang.t("revisions").to_owned(),
        shortcut: sc("archive"),
        selected: false,
        action: RailAction::App(Action::Archive),
    }));
    entries.push(Some(RailEntry {
        icon: "lock",
        short: lang.t("home.rail.share").to_owned(),
        full: lang.t("share.entry").to_owned(),
        shortcut: sc("share"),
        selected: false,
        action: RailAction::App(Action::Share),
    }));
    entries.push(None);
    entries.push(Some(RailEntry {
        icon: "settings",
        short: lang.t("home.rail.settings").to_owned(),
        full: lang.t("settings").to_owned(),
        shortcut: sc("settings"),
        selected: false,
        action: RailAction::App(Action::Settings),
    }));
    entries.push(Some(RailEntry {
        icon: "info",
        short: lang.t("home.rail.about").to_owned(),
        full: lang.t("about").to_owned(),
        shortcut: sc("about"),
        selected: false,
        action: RailAction::App(Action::About),
    }));
    entries
}

fn dispatch_rail(app: &mut BikeCraftApp, action: RailAction) {
    match action {
        RailAction::Back => app.screen = Screen::Work,
        RailAction::Start => {}
        RailAction::NewBlank => app.new_from_starter("blank"),
        RailAction::App(a) => app.send(a),
    }
}

pub fn show(app: &mut BikeCraftApp, ui: &mut Ui, area: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    ui.painter().rect_filled(area, 0.0, t.file_background);

    // The rail; narrower on tablets so the content keeps room, compact icon+caption with
    // expandable full-label drawer on phones.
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
    let entries = build_rail_entries(app, ui);
    let drawer_id = egui::Id::NULL.with("home-rail-drawer");
    let toggle_id = egui::Id::NULL.with("home-rail-toggle");
    let mut drawer_open = icons_only && ui.data(|d| d.get_temp::<bool>(drawer_id)).unwrap_or(false);
    let mut clicked_action = None;

    if icons_only {
        let toggle_rect = Rect::from_min_size(pos2(rail.left() + 3.0, rail.top() + 6.0), vec2(rail.width() - 6.0, 32.0));
        if !drawer_open {
            let toggle = bikecraft_ui_kit::widgets::icon_button_id(
                ui,
                toggle_id,
                toggle_rect,
                "chevrons-right",
                lang.t("home.rail.expand"),
                t.file_rail_ink,
                t.file_rail_hover,
            );
            ui.ctx().accesskit_node_builder(toggle.id, |n| n.set_expanded(false));
            if toggle.clicked() {
                drawer_open = true;
                ui.data_mut(|d| d.insert_temp(drawer_id, true));
            }
            sp::rail_separator(ui, toggle_rect.bottom() + 4.0, rail.left(), rail.right());
            let list_rect = Rect::from_min_max(pos2(rail.left(), toggle_rect.bottom() + 8.0), rail.max);
            let mut rchild = ui.new_child(egui::UiBuilder::new().max_rect(list_rect).layout(egui::Layout::top_down(egui::Align::Min)));
            egui::ScrollArea::vertical().id_salt("home-rail-scroll").auto_shrink([false, false]).show(&mut rchild, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for entry in &entries {
                    match entry {
                        Some(e) => {
                            let (rect, _) = ui.allocate_exact_size(vec2(rail.width() - 6.0, PHONE_ITEM_HEIGHT), egui::Sense::hover());
                            let r = Rect::from_min_size(pos2(rail.left() + 3.0, rect.top()), vec2(rail.width() - 6.0, PHONE_ITEM_HEIGHT));
                            if sp::rail_icon(ui, r, e.icon, &e.short, &e.full, e.selected).clicked() {
                                clicked_action = Some(e.action);
                            }
                        }
                        None => {
                            let (sep, _) = ui.allocate_exact_size(vec2(rail.width(), 8.0), egui::Sense::hover());
                            sp::rail_separator(ui, sep.center().y, rail.left(), rail.right());
                        }
                    }
                }
            });
        }
    } else {
        let mut y = rail.top() + 10.0;
        let item = |y: f32| Rect::from_min_size(pos2(rail.left() + 8.0, y), vec2(rail.width() - 16.0, size::FILE_NAV_HEIGHT));
        for entry in &entries {
            match entry {
                Some(e) => {
                    let shown = if e.full.chars().count() > 26 {
                        format!("{}…", e.full.chars().take(25).collect::<String>())
                    } else {
                        e.full.clone()
                    };
                    if sp::rail_item(ui, item(y), e.icon, &shown, &e.shortcut, e.selected).clicked() {
                        clicked_action = Some(e.action);
                    }
                    y += size::FILE_NAV_HEIGHT;
                }
                None => {
                    y += 8.0;
                    sp::rail_separator(ui, y - 4.0, rail.left(), rail.right());
                }
            }
        }
    }
    if let Some(action) = clicked_action {
        dispatch_rail(app, action);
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
                        ui.set_min_width((ui.ctx().content_rect().width() - 32.0).min(260.0));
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

        // Recent: phones keep one row by default, with the complete local list one tap away.
        let recent_all: Vec<_> = app.recent_projects().cloned().collect();
        let recent_expanded_id = egui::Id::NULL.with("home-recent-expanded");
        let mut recent_expanded = icons_only && ui.data(|d| d.get_temp::<bool>(recent_expanded_id)).unwrap_or(false);
        sp::section_title(ui, pos2(left, y), lang.t("recent"));
        if icons_only && !recent_all.is_empty() {
            let count = recent_all.len().to_string();
            let label = lang.f(if recent_expanded { "home.sc2.recentLess" } else { "home.sc2.recentAll" }, &[("count", &count)]);
            let text_w = ui.painter().layout_no_wrap(label.clone(), theme::font_medium(size::FONT_BUTTON), t.text).size().x;
            let toggle_w = (text_w + 24.0).max(64.0);
            let toggle_rect = Rect::from_min_size(pos2(left + width - toggle_w, y - 2.0), vec2(toggle_w, size::CONTROL_HEIGHT));
            let mut toggle_ui =
                ui.new_child(egui::UiBuilder::new().max_rect(toggle_rect).layout(egui::Layout::top_down(egui::Align::Center)));
            let toggle = bikecraft_ui_kit::widgets::button(&mut toggle_ui, &label, bikecraft_ui_kit::widgets::Kind::Quiet, true);
            ui.ctx().accesskit_node_builder(toggle.id, |node| {
                node.set_label(format!("{} · {label}", lang.t("recent")));
                node.set_expanded(recent_expanded);
            });
            if toggle.clicked() {
                recent_expanded = !recent_expanded;
                ui.data_mut(|d| d.insert_temp(recent_expanded_id, recent_expanded));
            }
        }
        y += 30.0;
        let take = if icons_only {
            if recent_expanded {
                recent_all.len()
            } else {
                1
            }
        } else {
            5
        };
        let recent: Vec<_> = recent_all.into_iter().take(take).collect();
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
        let guide = ui.painter().layout(lang.t("startWizard.card.note").to_owned(), theme::font(size::FONT_SMALL), t.text, width);
        let gh = guide.size().y;
        ui.painter().galley(pos2(left, y), guide, t.text);
        y += gh + 2.0;
        let find_text = lang.t("startWizard.card.find");
        let find_w = ui.painter().layout_no_wrap(find_text.into(), theme::font(size::FONT_SMALL), t.accent).size().x + 6.0;
        let find = ui
            .put(
                Rect::from_min_size(pos2(left, y), vec2(find_w.min(width).max(24.0), 24.0)),
                egui::Link::new(egui::RichText::new(find_text).size(size::FONT_SMALL).color(t.file_primary_ink).underline()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if find.has_focus() {
            ui.painter().rect_stroke(
                find.rect.expand(2.0),
                egui::CornerRadius::same(4),
                egui::Stroke::new(2.0, t.accent),
                egui::StrokeKind::Inside,
            );
        }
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
        let cargo = app.examples.iter().find(|(name, _)| name.starts_with("Longtail")).map(|(name, doc)| (*name, doc.clone()));
        let cargo_count = usize::from(cargo.is_some());
        let starter_count = starters.len() + cargo_count;
        let card_h = STARTER_HEIGHT;
        for i in 0..starter_count {
            let (id, label, desc, document) = if i < cargo_count {
                let (name, doc) = cargo.as_ref().expect("cargo card");
                ("", *name, lang.t("home.sc2.longtailHelp"), Some(doc.clone()))
            } else {
                let (id, label, desc) = &starters[i - cargo_count];
                (id.as_str(), label.as_str(), desc.as_str(), None)
            };
            let r =
                Rect::from_min_size(pos2(left + (i % cols) as f32 * (cw + gap), y + (i / cols) as f32 * (card_h + gap)), vec2(cw, card_h));
            let sub = if document.is_some() {
                desc.to_owned()
            } else {
                match crate::sizing::card_line(lang, app.settings.units, app.engine.resources(), id) {
                    Some(line) => format!("{desc}\n{line}"),
                    None => desc.to_owned(),
                }
            };
            if sp::tile(ui, r, "bike", label, &sub, false).clicked() {
                if let Some(doc) = document {
                    app.load(doc, None, "example", true);
                } else {
                    app.new_from_starter(id);
                }
            }
        }
        y += starter_count.div_ceil(cols) as f32 * (card_h + gap) + 14.0;

        // Examples
        sp::section_title(ui, pos2(left, y), lang.t("examples"));
        y += 30.0;
        let examples: Vec<(&str, serde_json::Value)> =
            app.examples.iter().filter(|(name, _)| !name.starts_with("Longtail")).cloned().collect();
        for (i, (name, doc)) in examples.iter().enumerate() {
            let r = Rect::from_min_size(pos2(left + (i % cols) as f32 * (cw + gap), y + (i / cols) as f32 * (72.0 + gap)), vec2(cw, 72.0));
            if sp::tile(ui, r, "book-open", name, lang.t("example"), false).clicked() {
                app.load(doc.clone(), None, "example", true);
            }
        }
        y += examples.len().div_ceil(cols) as f32 * (72.0 + gap) + 24.0;
        ui.allocate_rect(Rect::from_min_max(pos2(left, top), pos2(left + width, y)), egui::Sense::hover());
    });

    // Expanded phone rail overlay drawer showing full unabbreviated labels.
    if drawer_open {
        let mut close_drawer = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let drawer_w = PHONE_DRAWER.min((area.width() - 32.0).max(180.0));
        let drawer_rect = Rect::from_min_size(area.min, vec2(drawer_w, area.height()));
        let scrim_rect = Rect::from_min_max(pos2(drawer_rect.right(), area.top()), area.max);
        egui::Area::new(egui::Id::NULL.with("home-rail-drawer-area")).order(egui::Order::Foreground).fixed_pos(area.min).show(
            ui.ctx(),
            |ui| {
                let scrim = ui.interact(scrim_rect, egui::Id::NULL.with("home-rail-scrim"), egui::Sense::click());
                ui.painter().rect_filled(scrim_rect, 0.0, t.modal_scrim());
                if scrim.clicked() {
                    close_drawer = true;
                }
                ui.painter().rect_filled(drawer_rect, 0.0, t.file_rail);
                let close_rect = Rect::from_min_size(pos2(drawer_rect.right() - 40.0, drawer_rect.top() + 6.0), vec2(32.0, 32.0));
                if bikecraft_ui_kit::widgets::icon_button_at(
                    ui,
                    close_rect,
                    "chevrons-left",
                    lang.t("home.rail.collapse"),
                    t.file_rail_ink,
                    t.file_rail_hover,
                )
                .clicked()
                {
                    close_drawer = true;
                }
                sp::rail_separator(ui, close_rect.bottom() + 4.0, drawer_rect.left(), drawer_rect.right());
                let list_rect = Rect::from_min_max(pos2(drawer_rect.left(), close_rect.bottom() + 8.0), drawer_rect.max);
                let mut dchild = ui.new_child(egui::UiBuilder::new().max_rect(list_rect).layout(egui::Layout::top_down(egui::Align::Min)));
                egui::ScrollArea::vertical().id_salt("home-drawer-scroll").auto_shrink([false, false]).show(&mut dchild, |ui| {
                    for entry in &entries {
                        match entry {
                            Some(e) => {
                                let (row, _) = ui.allocate_exact_size(vec2(drawer_w - 16.0, size::FILE_NAV_HEIGHT), egui::Sense::hover());
                                let r = Rect::from_min_size(
                                    pos2(drawer_rect.left() + 8.0, row.top()),
                                    vec2(drawer_w - 16.0, size::FILE_NAV_HEIGHT),
                                );
                                if sp::rail_item(ui, r, e.icon, &e.full, "", e.selected).clicked() {
                                    dispatch_rail(app, e.action);
                                    close_drawer = true;
                                }
                            }
                            None => {
                                let (sep, _) = ui.allocate_exact_size(vec2(drawer_w, 8.0), egui::Sense::hover());
                                sp::rail_separator(ui, sep.center().y, drawer_rect.left(), drawer_rect.right());
                            }
                        }
                    }
                    bikecraft_ui_kit::widgets::reveal_focus(ui);
                });
            },
        );
        app.probe.overlays.push(drawer_rect);
        if close_drawer {
            ui.data_mut(|d| d.insert_temp(drawer_id, false));
            ui.memory_mut(|m| m.request_focus(toggle_id));
        }
    }
}

/// Close the expanded phone Home rail drawer on Escape and return focus to its toggle.
pub fn close_drawer_if_open(ctx: &egui::Context) -> bool {
    let drawer_id = egui::Id::NULL.with("home-rail-drawer");
    let open = ctx.data(|d| d.get_temp::<bool>(drawer_id)).unwrap_or(false);
    if open {
        ctx.data_mut(|d| d.insert_temp(drawer_id, false));
        ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with("home-rail-toggle")));
        ctx.request_repaint();
    }
    open
}
