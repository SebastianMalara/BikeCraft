//! Native macOS menu bar through `muda` (egui has no menu bar of its own). Items,
//! titles and key equivalents come from the command table ([`crate::commands`]);
//! items are re-localised in place when the language changes and enabled from each
//! command's `When`. Events reach the UI as `Msg::Command` / `Msg::Action`.

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

use crate::commands::{self, Shortcut, When};
use crate::i18n::Lang;
use crate::io::{Action, Msg};

pub struct NativeMenu {
    _menu: Menu,
    items: Vec<(MenuItem, &'static str)>,
    subs: Vec<(Submenu, &'static str)>,
    langs: Vec<(CheckMenuItem, Lang)>,
    hide: PredefinedMenuItem,
    enabled: std::cell::RefCell<HashMap<&'static str, bool>>,
}

fn code(key: egui::Key) -> Option<Code> {
    use egui::Key as K;
    Some(match key {
        K::A => Code::KeyA,
        K::B => Code::KeyB,
        K::E => Code::KeyE,
        K::H => Code::KeyH,
        K::I => Code::KeyI,
        K::N => Code::KeyN,
        K::O => Code::KeyO,
        K::Q => Code::KeyQ,
        K::S => Code::KeyS,
        K::W => Code::KeyW,
        K::Z => Code::KeyZ,
        K::Num0 => Code::Digit0,
        K::Num1 => Code::Digit1,
        K::Num2 => Code::Digit2,
        K::Num3 => Code::Digit3,
        K::Comma => Code::Comma,
        K::Equals | K::Plus => Code::Equal,
        K::Minus => Code::Minus,
        K::Tab => Code::Tab,
        _ => return None,
    })
}

fn accelerator(s: Shortcut) -> Option<Accelerator> {
    let mut m = Modifiers::empty();
    if s.command {
        m |= Modifiers::META;
    }
    if s.shift {
        m |= Modifiers::SHIFT;
    }
    if s.ctrl {
        m |= Modifiers::CONTROL;
    }
    Some(Accelerator::new(m, code(s.key)?))
}

/// The menus and the commands in them, in order ("-" is a separator).
const LAYOUT: &[(&str, &[&str])] = &[
    ("", &["about", "-", "settings", "-", "hide", "-", "quit"]),
    ("file", &["home", "-", "new", "open", "import", "import_bcad", "import_csv", "-", "save", "save_as", "-", "close_tab"]),
    ("edit", &["undo", "redo", "-", "cut", "copy", "paste", "select_all"]),
    ("view", &["ws0", "ws1", "ws2", "-", "toggle_tree", "toggle_params", "-", "zoom_in", "zoom_out", "fit_view", "-", "theme_toggle"]),
    ("window", &["next_tab", "prev_tab", "-", "minimize"]),
];

impl NativeMenu {
    pub fn install(lang: Lang, tx: Sender<Msg>, ctx: egui::Context) -> Self {
        let mut items = Vec::new();
        let mut subs = Vec::new();
        let hide = PredefinedMenuItem::hide(Some(lang.t("hide")));
        let menu = Menu::new();
        let mut langs = Vec::new();
        for (title, ids) in LAYOUT {
            let sub = Submenu::new(if title.is_empty() { "BikeCraft" } else { "" }, true);
            for id in *ids {
                match *id {
                    "-" => drop(sub.append(&PredefinedMenuItem::separator())),
                    "hide" => drop(sub.append(&hide)),
                    "cut" => drop(sub.append(&PredefinedMenuItem::cut(None))),
                    "copy" => drop(sub.append(&PredefinedMenuItem::copy(None))),
                    "paste" => drop(sub.append(&PredefinedMenuItem::paste(None))),
                    "select_all" => drop(sub.append(&PredefinedMenuItem::select_all(None))),
                    "minimize" => drop(sub.append(&PredefinedMenuItem::minimize(None))),
                    id => {
                        let c = commands::find(id).expect("menu command in the table");
                        let item = MenuItem::with_id(c.id, "", true, c.shortcut.and_then(accelerator));
                        sub.append(&item).ok();
                        items.push((item, c.id));
                    }
                }
            }
            if *title == "view" {
                sub.append(&PredefinedMenuItem::separator()).ok();
                let lang_menu = Submenu::new("", true);
                for l in Lang::ALL {
                    let item = CheckMenuItem::with_id(format!("lang-{}", l.code()), l.native_name(), true, l == lang, None);
                    lang_menu.append(&item).ok();
                    langs.push((item, l));
                }
                sub.append(&lang_menu).ok();
                subs.push((lang_menu, "language"));
            }
            menu.append(&sub).ok();
            if !title.is_empty() {
                subs.push((sub, title));
            }
        }
        menu.init_for_nsapp();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let id = e.id.0.as_str();
            let msg = match id.strip_prefix("lang-").and_then(Lang::from_code) {
                Some(l) => Msg::Action(Action::SetLang(l)),
                None => Msg::Command(id.to_string()),
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        })));
        let this = Self { _menu: menu, items, subs, langs, hide, enabled: Default::default() };
        this.localise(lang);
        this
    }

    /// The menu has `id` with a key equivalent (the app then leaves that shortcut to it).
    pub fn has(&self, id: &str) -> bool {
        self.items.iter().any(|(_, i)| *i == id) && commands::find(id).is_some_and(|c| c.shortcut.is_some())
    }

    pub fn localise(&self, lang: Lang) {
        for (sub, key) in &self.subs {
            sub.set_text(lang.t(key));
        }
        for (item, id) in &self.items {
            if let Some(c) = commands::find(id) {
                item.set_text(c.label(lang));
            }
        }
        self.hide.set_text(lang.t("hide"));
        for (item, l) in &self.langs {
            item.set_checked(*l == lang);
        }
    }

    /// Grey out commands that cannot run now (only touching items whose state changed).
    pub fn update_enabled(&self, enabled: impl Fn(When) -> bool) {
        let mut cache = self.enabled.borrow_mut();
        for (item, id) in &self.items {
            let Some(c) = commands::find(id) else { continue };
            let on = enabled(c.when);
            if cache.get(id) != Some(&on) {
                item.set_enabled(on);
                cache.insert(id, on);
            }
        }
    }
}
