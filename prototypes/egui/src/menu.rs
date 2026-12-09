//! Native macOS menu bar through `muda` (the menu crate maintained by the
//! Tauri team; egui has no menu bar of its own). Items are localised in place
//! when the language changes; events are forwarded to the UI as `Msg::Action`.

use std::sync::mpsc::Sender;

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

use crate::io::{Action, Msg};
use crate::Lang;

pub struct NativeMenu {
    _menu: Menu,
    app: Submenu,
    file: Submenu,
    view: Submenu,
    quit: MenuItem,
    open: MenuItem,
    save: MenuItem,
    theme: MenuItem,
    it: CheckMenuItem,
    en: CheckMenuItem,
}

fn cmd(code: Code) -> Option<Accelerator> {
    Some(Accelerator::new(Modifiers::META, code))
}

impl NativeMenu {
    pub fn install(lang: Lang, tx: Sender<Msg>, ctx: egui::Context) -> Self {
        let menu = Menu::new();
        let app = Submenu::new("BikeCraft", true);
        let file = Submenu::new("File", true);
        let view = Submenu::new("View", true);
        let quit = MenuItem::with_id("quit", "", true, cmd(Code::KeyQ));
        let open = MenuItem::with_id("open", "", true, cmd(Code::KeyO));
        let save = MenuItem::with_id("save", "", true, cmd(Code::KeyS));
        let theme = MenuItem::with_id("theme", "", true, None);
        let it = CheckMenuItem::with_id("it", "Italiano", true, lang == Lang::It, None);
        let en = CheckMenuItem::with_id("en", "English", true, lang == Lang::En, None);
        app.append(&quit).ok();
        file.append_items(&[&open, &save]).ok();
        view.append_items(&[&theme, &PredefinedMenuItem::separator(), &it, &en]).ok();
        menu.append_items(&[&app, &file, &view]).ok();
        menu.init_for_nsapp();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let action = match e.id.0.as_str() {
                "quit" => Action::Quit,
                "open" => Action::Open,
                "save" => Action::Save,
                "theme" => Action::ToggleTheme,
                "it" => Action::LangIt,
                "en" => Action::LangEn,
                _ => return,
            };
            let _ = tx.send(Msg::Action(action));
            ctx.request_repaint();
        })));
        let this = Self { _menu: menu, app, file, view, quit, open, save, theme, it, en };
        this.localise(lang);
        this
    }

    pub fn localise(&self, lang: Lang) {
        self.app.set_text("BikeCraft");
        self.file.set_text("File");
        self.view.set_text(lang.t("view"));
        self.quit.set_text(lang.t("quit"));
        self.open.set_text(lang.t("open"));
        self.save.set_text(lang.t("save"));
        self.theme.set_text(lang.t("theme"));
        self.it.set_checked(lang == Lang::It);
        self.en.set_checked(lang == Lang::En);
    }
}
