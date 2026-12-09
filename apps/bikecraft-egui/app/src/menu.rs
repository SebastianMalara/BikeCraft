//! Native macOS menu bar through `muda` (from the Phase 0 prototype; egui has no
//! menu bar of its own). Items are re-localised in place when the language
//! changes; events reach the UI as `Msg::Action`.

use std::sync::mpsc::Sender;

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

use crate::i18n::Lang;
use crate::io::{Action, Msg};

pub struct NativeMenu {
    _menu: Menu,
    items: Vec<(MenuItem, &'static str)>,
    subs: Vec<(Submenu, &'static str)>,
    it: CheckMenuItem,
    en: CheckMenuItem,
    hide: PredefinedMenuItem,
}

fn acc(mods: Modifiers, code: Code) -> Option<Accelerator> {
    Some(Accelerator::new(mods, code))
}

const ACTIONS: &[(&str, Action)] = &[
    ("about", Action::About),
    ("settings", Action::Settings),
    ("quit", Action::Quit),
    ("home", Action::Home),
    ("new", Action::New),
    ("open", Action::Open),
    ("save", Action::Save),
    ("save_as", Action::SaveAs),
    ("import", Action::ImportBikegeocalc),
    ("undo", Action::Undo),
    ("redo", Action::Redo),
    ("ws0", Action::Workspace(0)),
    ("ws1", Action::Workspace(1)),
    ("ws2", Action::Workspace(2)),
    ("toggle_tree", Action::ToggleTree),
    ("toggle_params", Action::ToggleParams),
    ("fit_view", Action::FitView),
    ("theme_toggle", Action::ToggleTheme),
    ("it", Action::LangIt),
    ("en", Action::LangEn),
];

impl NativeMenu {
    pub fn install(lang: Lang, tx: Sender<Msg>, ctx: egui::Context) -> Self {
        let cmd = Modifiers::META;
        let shift = Modifiers::META | Modifiers::SHIFT;
        let item = |id: &'static str, a: Option<Accelerator>| (MenuItem::with_id(id, "", true, a), id);
        let items = vec![
            item("about", None),
            item("settings", acc(cmd, Code::Comma)),
            item("quit", acc(cmd, Code::KeyQ)),
            item("home", acc(shift, Code::KeyH)),
            item("new", acc(cmd, Code::KeyN)),
            item("open", acc(cmd, Code::KeyO)),
            item("save", acc(cmd, Code::KeyS)),
            item("save_as", acc(shift, Code::KeyS)),
            item("import", acc(cmd, Code::KeyI)),
            item("undo", acc(cmd, Code::KeyZ)),
            item("redo", acc(shift, Code::KeyZ)),
            item("ws0", acc(cmd, Code::Digit1)),
            item("ws1", acc(cmd, Code::Digit2)),
            item("ws2", acc(cmd, Code::Digit3)),
            item("toggle_tree", acc(cmd, Code::KeyB)),
            item("toggle_params", acc(cmd, Code::KeyE)),
            item("fit_view", acc(cmd, Code::Digit0)),
            item("theme_toggle", None),
        ];
        let get = |id: &str| &items.iter().find(|(_, i)| *i == id).expect("menu item").0;
        let app = Submenu::new("BikeCraft", true);
        let file = Submenu::new("", true);
        let edit = Submenu::new("", true);
        let view = Submenu::new("", true);
        let it = CheckMenuItem::with_id("it", "Italiano", true, lang == Lang::It, None);
        let en = CheckMenuItem::with_id("en", "English", true, lang == Lang::En, None);
        let sep = PredefinedMenuItem::separator;
        let hide = PredefinedMenuItem::hide(Some(lang.t("hide")));
        app.append_items(&[get("about"), &sep(), get("settings"), &sep(), &hide, &sep(), get("quit")]).ok();
        file.append_items(&[get("home"), &sep(), get("new"), get("open"), get("import"), &sep(), get("save"), get("save_as")]).ok();
        edit.append_items(&[
            get("undo"),
            get("redo"),
            &sep(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
        ])
        .ok();
        view.append_items(&[
            get("ws0"),
            get("ws1"),
            get("ws2"),
            &sep(),
            get("toggle_tree"),
            get("toggle_params"),
            get("fit_view"),
            &sep(),
            get("theme_toggle"),
            &sep(),
            &it,
            &en,
        ])
        .ok();
        let menu = Menu::new();
        menu.append_items(&[&app, &file, &edit, &view]).ok();
        menu.init_for_nsapp();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some((_, action)) = ACTIONS.iter().find(|(id, _)| *id == e.id.0.as_str()) {
                let _ = tx.send(Msg::Action(*action));
                ctx.request_repaint();
            }
        })));
        let this = Self { _menu: menu, items, subs: vec![(file, "file"), (edit, "edit"), (view, "view")], it, en, hide };
        this.localise(lang);
        this
    }

    pub fn localise(&self, lang: Lang) {
        for (sub, key) in &self.subs {
            sub.set_text(lang.t(key));
        }
        for (item, id) in &self.items {
            let text = match *id {
                "ws0" => lang.t("ws_progetto"),
                "ws1" => lang.t("ws_disegno"),
                "ws2" => lang.t("ws_3d"),
                "home" => lang.t("home"),
                other => lang.t(other),
            };
            item.set_text(text);
        }
        self.hide.set_text(lang.t("hide"));
        self.it.set_checked(lang == Lang::It);
        self.en.set_checked(lang == Lang::En);
    }
}
