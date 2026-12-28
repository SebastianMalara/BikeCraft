//! Every command in one static table (SolidCraft's pattern, not its code): id, label
//! key, icon, environment (app-wide or a workspace), ribbon tab and group, shortcut,
//! enabled state and what it runs. The ribbon, the command search, the keyboard
//! shortcuts, the macOS menu and Settings → Shortcuts are all built from [`COMMANDS`];
//! tab and group order follow the table. Labels are message keys (`cmd.<id>` for
//! ribbon commands; tabs `tab.<id>`, groups `group.<id>`) in `assets/i18n/shell.json`.
//!
//! In U1 only `primary` (primary dimensions) is a real panel; the other ribbon
//! commands open a stub panel naming the plan phase that brings them.

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::i18n::Lang;
use crate::io::Action;
use crate::settings::Page;

/// Where a command lives: the whole app (app bar, menus, search) or one workspace's ribbon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Env {
    App,
    Progetto,
    Disegno,
    Model,
}

/// When a command can run; the app evaluates it ([`crate::app::BikeCraftApp::enabled`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Always,
    /// A project is open.
    Document,
    CanUndo,
    CanRedo,
    /// More than one project is open.
    SeveralDocuments,
    /// A project is open and the app runs natively: the command needs the file
    /// system or a local program (STEP, SolidCraft, FreeCAD, a second window).
    /// Hidden on Online Studio; disabled with a tooltip on packaged Self-hosted
    /// Studio (which provides STEP through its host panel).
    Native,
}

/// The app runs in a browser (Online Studio or packaged Self-hosted Studio).
pub const WEB: bool = cfg!(target_family = "wasm");

/// The static Online edition (WASM without the packaged Self-hosted host script).
pub fn online_edition() -> bool {
    #[cfg(target_family = "wasm")]
    {
        !crate::selfhost::active()
    }
    #[cfg(not(target_family = "wasm"))]
    {
        false
    }
}

/// What a command does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Action(Action),
    /// Opens the parameter panel; `phase` names the plan phase that brings its
    /// interface ("" = live now).
    Panel {
        phase: &'static str,
    },
}

/// A key with command (⌘ / Ctrl), shift or control (⌃ on macOS) held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub command: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub key: Key,
}

impl Shortcut {
    pub fn egui(self) -> KeyboardShortcut {
        let mut m = Modifiers::NONE;
        if self.command {
            m |= Modifiers::COMMAND;
        }
        if self.shift {
            m |= Modifiers::SHIFT;
        }
        if self.ctrl {
            m |= Modifiers::CTRL;
        }
        KeyboardShortcut::new(m, self.key)
    }

    /// "⇧⌘S" on macOS, "Ctrl+Shift+S" elsewhere.
    pub fn text(self, mac: bool) -> String {
        let names = if mac { egui::ModifierNames::SYMBOLS } else { egui::ModifierNames::NAMES };
        let key = match self.key {
            Key::Equals | Key::Plus => "+",
            Key::Minus => "−",
            Key::Comma => ",",
            k => k.symbol_or_name(),
        };
        let mut m = Modifiers::NONE;
        if self.ctrl {
            m |= Modifiers::CTRL;
        }
        if self.shift {
            m |= Modifiers::SHIFT;
        }
        if self.command {
            m |= if mac { Modifiers::MAC_CMD } else { Modifiers::CTRL };
        }
        let mods = names.format(&m, mac);
        if mods.is_empty() {
            key.to_string()
        } else if mac {
            format!("{mods}{key}")
        } else {
            format!("{mods}+{key}")
        }
    }
}

pub struct Command {
    pub id: &'static str,
    /// Message key of the label.
    pub label: &'static str,
    pub icon: &'static str,
    pub env: Env,
    /// Ribbon tab and group ids ("" for app commands, which are not on the ribbon).
    pub tab: &'static str,
    pub group: &'static str,
    pub shortcut: Option<Shortcut>,
    pub when: When,
    pub run: Run,
}

const fn sc(command: bool, shift: bool, ctrl: bool, key: Key) -> Option<Shortcut> {
    Some(Shortcut { command, shift, ctrl, key })
}
const fn cmd(key: Key) -> Option<Shortcut> {
    sc(true, false, false, key)
}
const fn cmd_shift(key: Key) -> Option<Shortcut> {
    sc(true, true, false, key)
}

macro_rules! app {
    ($id:literal, $label:literal, $icon:literal, $shortcut:expr, $when:ident, $action:expr) => {
        Command {
            id: $id,
            label: $label,
            icon: $icon,
            env: Env::App,
            tab: "",
            group: "",
            shortcut: $shortcut,
            when: When::$when,
            run: Run::Action($action),
        }
    };
}

macro_rules! rib {
    ($id:literal, $icon:literal, $env:ident, $tab:literal, $group:literal, $phase:literal) => {
        Command {
            id: $id,
            label: concat!("cmd.", $id),
            icon: $icon,
            env: Env::$env,
            tab: $tab,
            group: $group,
            shortcut: None,
            when: When::Document,
            run: Run::Panel { phase: $phase },
        }
    };
    ($id:literal, $icon:literal, $env:ident, $tab:literal, $group:literal, $phase:literal, $when:ident) => {
        Command { when: When::$when, ..rib!($id, $icon, $env, $tab, $group, $phase) }
    };
}

pub const COMMANDS: &[Command] = &[
    // App-wide: app bar, menus, keyboard, search.
    app!("home", "home", "house", cmd_shift(Key::H), Always, Action::Home),
    app!("new", "new", "file-plus", cmd(Key::N), Always, Action::New),
    app!("open", "open", "folder-open", cmd(Key::O), Always, Action::Open),
    app!("import", "import", "file-input", cmd(Key::I), Always, Action::ImportBikegeocalc),
    app!("import_bcad", "import_bcad", "file-input", None, Always, Action::ImportBcad),
    app!("import_csv", "import_csv", "file-input", None, Always, Action::ImportCsv),
    app!("save", "save", "save", cmd(Key::S), Document, Action::Save),
    app!("save_as", "save_as", "save", cmd_shift(Key::S), Document, Action::SaveAs),
    app!("archive", "inspector.archive", "history", None, Always, Action::Archive),
    app!("share", "share.entry", "lock", None, Always, Action::Share),
    app!("templates", "template.title", "layout-template", None, Always, Action::Templates),
    app!("close_tab", "close_tab", "x", cmd(Key::W), Document, Action::CloseTab),
    app!("next_tab", "next_tab", "chevron-right", sc(false, false, true, Key::Tab), SeveralDocuments, Action::NextTab),
    app!("prev_tab", "prev_tab", "chevron-left", sc(false, true, true, Key::Tab), SeveralDocuments, Action::PrevTab),
    app!("undo", "undo", "undo-2", cmd(Key::Z), CanUndo, Action::Undo),
    app!("redo", "redo", "redo-2", cmd_shift(Key::Z), CanRedo, Action::Redo),
    app!("ws0", "ws_progetto", "bc-frame", cmd(Key::Num1), Document, Action::Workspace(0)),
    app!("ws1", "ws_disegno", "bc-drawing-sheet", cmd(Key::Num2), Document, Action::Workspace(1)),
    app!("ws2", "ws_3d", "bc-view-3d", cmd(Key::Num3), Document, Action::Workspace(2)),
    app!("toggle_tree", "toggle_tree", "panel-left", cmd(Key::B), Document, Action::ToggleTree),
    app!("toggle_params", "toggle_params", "panel-right", cmd(Key::E), Document, Action::ToggleParams),
    app!("fit_view", "fit_view", "scan", cmd(Key::Num0), Document, Action::FitView),
    app!("zoom_in", "zoom_in", "zoom-in", cmd(Key::Equals), Document, Action::ZoomIn),
    app!("zoom_out", "zoom_out", "zoom-out", cmd(Key::Minus), Document, Action::ZoomOut),
    app!("theme_toggle", "theme_toggle", "moon", None, Always, Action::ToggleTheme),
    app!("settings", "settings", "settings", cmd(Key::Comma), Always, Action::Settings),
    app!("about", "about", "info", None, Always, Action::About),
    app!("quit", "quit", "log-out", cmd(Key::Q), Always, Action::Quit),
    // Progetto (UI plan §3.1).
    rib!("primary", "bc-stack", Progetto, "telaio", "geometria", ""),
    rib!("size_run", "layers", Progetto, "telaio", "geometria", ""),
    rib!("rear", "bc-rear-frame", Progetto, "telaio", "geometria", "U2"),
    rib!("references", "bc-reference-axes", Progetto, "telaio", "geometria", "U2"),
    rib!("topology", "bc-frame", Progetto, "telaio", "forma", "U2"),
    rib!("special", "bc-step-through", Progetto, "telaio", "forma", "U3"),
    rib!("add_tube", "bc-add-member", Progetto, "telaio", "forma", "U2"),
    rib!("features", "bc-down-tube", Progetto, "telaio", "forma", "U3"),
    rib!("vents", "circle-dot", Progetto, "telaio", "forma", "U3"),
    rib!("lock", "bc-frame-lock", Progetto, "telaio", "vincoli", "U2"),
    rib!("solve_modes", "sliders-horizontal", Progetto, "telaio", "vincoli", "U2"),
    rib!("import_geometry", "file-input", Progetto, "telaio", "dati", "U2"),
    rib!("sources", "info", Progetto, "telaio", "dati", "U2"),
    rib!("tube_catalog", "bc-catalog", Progetto, "tubi", "tubi", "U2"),
    rib!("profile", "bc-tube-profile", Progetto, "tubi", "tubi", "U2"),
    rib!("sections", "bc-section-view", Progetto, "tubi", "tubi", "U2"),
    rib!("sleeves", "bc-tube-sleeve", Progetto, "tubi", "tubi", "U2"),
    rib!("seatstays", "bc-seatstay", Progetto, "tubi", "carro", "U2"),
    rib!("chainstays", "bc-chainstay", Progetto, "tubi", "carro", "U2"),
    rib!("rear_triangle", "bc-dropout", Progetto, "tubi", "carro", "U2"),
    rib!("material", "bc-down-tube", Progetto, "tubi", "materiale", "U3"),
    rib!("miters", "bc-miter", Progetto, "tubi", "officina", "U4"),
    rib!("joints", "wrench", Progetto, "tubi", "officina", "U4"),
    rib!("routing", "bc-cable-route", Progetto, "tubi", "officina", "U3"),
    rib!("fork", "bc-fork", Progetto, "componenti", "avantreno", "U3"),
    rib!("headset", "bc-headset", Progetto, "componenti", "avantreno", "U3"),
    rib!("stem", "bc-stem", Progetto, "componenti", "avantreno", "U3"),
    rib!("handlebar", "bc-handlebar", Progetto, "componenti", "avantreno", "U3"),
    rib!("saddle", "bc-saddle", Progetto, "componenti", "seduta", "U3"),
    rib!("seatpost", "bc-seatpost", Progetto, "componenti", "seduta", "U3"),
    rib!("wheels", "bc-wheel", Progetto, "componenti", "ruote_freni", "U3"),
    rib!("brakes", "bc-brake-caliper", Progetto, "componenti", "ruote_freni", "U3"),
    rib!("bottles", "bc-bottle", Progetto, "componenti", "accessori", "U3"),
    rib!("fenders", "bc-tyre", Progetto, "componenti", "accessori", "U3"),
    rib!("pump", "bc-pump", Progetto, "componenti", "accessori", "U3"),
    rib!("rack", "bc-rack", Progetto, "componenti", "accessori", "U3"),
    rib!("bags", "bc-pannier", Progetto, "componenti", "accessori", "U3"),
    rib!("from_catalog", "book-open", Progetto, "componenti", "catalogo", "U3"),
    // Keep the legacy entry searchable and on the Componenti tab.
    rib!("parts_library", "layers", Progetto, "componenti", "", ""),
    rib!("drive_wizard", "sparkles", Progetto, "trasmissione", "impianto", "U3"),
    rib!("power_unit", "cog", Progetto, "trasmissione", "impianto", "U3"),
    rib!("chainrings", "bc-chainring", Progetto, "trasmissione", "impianto", "U3"),
    rib!("cranks", "bc-crank", Progetto, "trasmissione", "impianto", "U3"),
    rib!("chain", "bc-chain", Progetto, "trasmissione", "trasmissione", "U3"),
    rib!("chainline", "bc-bottom-bracket", Progetto, "trasmissione", "trasmissione", "U3"),
    rib!("derailleurs", "bc-rear-derailleur", Progetto, "trasmissione", "trasmissione", "U3"),
    rib!("pedals", "bc-pedal", Progetto, "trasmissione", "trasmissione", "U3"),
    // Hidden while `forms::trasmissione::DRIVE_LAB` is off; its group then has no buttons and no label.
    rib!("drive_lab", "flask-conical", Progetto, "trasmissione", "laboratorio", "U3"),
    rib!("gear_table", "bc-cassette", Progetto, "trasmissione", "verifica", "U3"),
    rib!("drive_compat", "bc-compatibility-check", Progetto, "trasmissione", "verifica", "U3"),
    rib!("rider_profile", "user", Progetto, "ciclista", "ciclista", "U3"),
    rib!("posture", "bc-rider-fit", Progetto, "ciclista", "ciclista", "U3"),
    rib!("shoes", "bc-cleat", Progetto, "ciclista", "ciclista", "U3"),
    rib!("assisted_fit", "bc-reach", Progetto, "ciclista", "fit", "U3"),
    rib!("show_rider", "eye", Progetto, "ciclista", "fit", "U3"),
    rib!("mass", "gauge", Progetto, "verifiche", "carichi", "U3"),
    rib!("tolerances", "ruler", Progetto, "verifiche", "carichi", "U3"),
    rib!("steering", "bc-trail", Progetto, "verifiche", "guida", "U3"),
    rib!("lean", "triangle", Progetto, "verifiche", "guida", "U3"),
    rib!("fork_travel", "bc-fork-travel", Progetto, "verifiche", "guida", "U3"),
    rib!("uci", "shield-check", Progetto, "verifiche", "regole", "U3"),
    rib!("project_checks", "check", Progetto, "verifiche", "regole", "U3"),
    rib!("connections", "list-tree", Progetto, "verifiche", "regole", "U3"),
    rib!("inspection", "ruler", Progetto, "verifiche", "collaudo", ""),
    rib!("long_john", "bc-long-john", Progetto, "studi", "cargo", "U3"),
    rib!("longtail", "bc-wheelbase", Progetto, "studi", "cargo", "U3"),
    rib!("tandem", "bc-tandem", Progetto, "studi", "altri", "U3"),
    rib!("beam", "bc-top-tube", Progetto, "studi", "altri", "U3"),
    // K1: the suspension kinematics study window (`docs/planning/k1-plan.md`).
    rib!("kinematics", "spline", Progetto, "studi", "altri", ""),
    // Disegno (§3.2).
    rib!("paper", "bc-drawing-sheet", Disegno, "tavola", "tavola", "U4"),
    rib!("title_block", "bc-title-block", Disegno, "tavola", "tavola", "U4"),
    rib!("multi_sheet", "bc-multi-sheet", Disegno, "tavola", "tavola", "U4"),
    rib!("view_side", "bc-view-side", Disegno, "viste", "viste", "U4"),
    rib!("view_chainstay", "bc-view-chainstay", Disegno, "viste", "viste", "U4"),
    rib!("view_seatstay", "bc-view-seatstay", Disegno, "viste", "viste", "U4"),
    rib!("view_cockpit", "bc-view-cockpit", Disegno, "viste", "viste", "U4"),
    rib!("separate_window", "bc-separate-window", Disegno, "viste", "viste", "U4", Native),
    rib!("standard_dims", "bc-standard-dims", Disegno, "quote", "quote", "U4"),
    rib!("add_dim", "bc-dimension", Disegno, "quote", "quote", "U4"),
    rib!("reset_dims", "bc-reset-dims", Disegno, "quote", "quote", "U4"),
    rib!("add_note", "bc-drawing-note", Disegno, "quote", "note", "U4"),
    rib!("visible_parts", "bc-drawing-parts", Disegno, "quote", "note", "U4"),
    rib!("drawing_settings", "bc-drawing-settings", Disegno, "quote", "note", "U4"),
    rib!("vs_revision", "bc-compare-revision", Disegno, "confronta", "confronta", "U4"),
    rib!("vs_photo", "bc-compare-photo", Disegno, "confronta", "confronta", "U4"),
    rib!("deltas", "bc-drawing-deltas", Disegno, "confronta", "confronta", "U4"),
    rib!("cut_list", "bc-cut-list", Disegno, "officina", "officina", "U4"),
    rib!("tube_stock", "layers", Disegno, "officina", "officina", "U4"),
    rib!("miter_templates", "bc-miter", Disegno, "officina", "officina", "U4"),
    rib!("cnc", "bc-cnc-toolpath", Disegno, "officina", "officina", "U4"),
    rib!("frame_bag", "bc-frame-bag", Disegno, "officina", "officina", "U4"),
    rib!("export_svg", "bc-export-svg", Disegno, "esporta", "disegno", "U4"),
    rib!("export_dxf", "bc-export-dxf", Disegno, "esporta", "disegno", "U4"),
    rib!("export_png", "bc-export-raster", Disegno, "esporta", "disegno", "U4"),
    rib!("export_pdf", "bc-export-pdf", Disegno, "esporta", "disegno", "U4"),
    // #294: every miter template in one PDF, next to the drawing exports.
    rib!("export_miter_pack", "bc-miter", Disegno, "esporta", "disegno", "U4"),
    rib!("export_csv", "bc-export-csv", Disegno, "esporta", "dati", "U4"),
    rib!("export_components", "bc-export-components", Disegno, "esporta", "dati", "U4"),
    rib!("export_bom", "bc-export-bom", Disegno, "esporta", "dati", "U4"),
    // 3D (§3.3).
    rib!("generate_step", "bc-generate-model", Model, "genera", "genera", "U4", Native),
    rib!("open_solidcraft", "bc-open-model", Model, "genera", "genera", "U4", Native),
    rib!("open_freecad", "bc-open-cad", Model, "genera", "genera", "U4", Native),
    rib!("orbit", "bc-view-3d", Model, "vista3d", "vista", "U4"),
    rib!("section", "bc-section-view", Model, "vista3d", "vista", "U4"),
    rib!("measure3d", "bc-measure-space", Model, "vista3d", "vista", "U4"),
    rib!("export_step", "bc-export-step", Model, "esporta3d", "esporta", "U4", Native),
    rib!("export_bodies", "bc-export-bodies", Model, "esporta3d", "esporta", "U4"),
    rib!("export_mesh", "bc-export-mesh", Model, "esporta3d", "esporta", "U4"),
    rib!("export_reports", "bc-export-report", Model, "esporta3d", "esporta", "U4"),
    rib!("colours", "bc-frame-colours", Model, "aspetto", "aspetto", "U4"),
    rib!("decals", "bc-frame-decal", Model, "aspetto", "aspetto", "U4"),
];

pub struct WorkspaceDef {
    pub id: &'static str,
    pub icon: &'static str,
    pub env: Env,
    /// The workspace shows a tree panel (project, sheets or bodies).
    pub tree: bool,
}

pub const WORKSPACES: &[WorkspaceDef] = &[
    WorkspaceDef { id: "progetto", icon: "bc-frame", env: Env::Progetto, tree: true },
    WorkspaceDef { id: "disegno", icon: "bc-drawing-sheet", env: Env::Disegno, tree: true },
    WorkspaceDef { id: "3d", icon: "bc-view-3d", env: Env::Model, tree: true },
];

pub fn find(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// The workspace index of an environment (None for app commands).
pub fn workspace_of(env: Env) -> Option<usize> {
    WORKSPACES.iter().position(|w| w.env == env)
}

/// The ribbon tabs of a workspace, in table order, omitting tabs whose commands
/// are all hidden in this edition.
pub fn tabs(env: Env) -> Vec<&'static str> {
    tabs_for(env, online_edition(), WEB)
}

pub(crate) fn tabs_for(env: Env, online: bool, web: bool) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for c in COMMANDS.iter().filter(|c| c.env == env && !c.tab.is_empty() && c.shown_for(online, web)) {
        if !out.contains(&c.tab) {
            out.push(c.tab);
        }
    }
    out
}

/// The groups of one ribbon tab with their commands, in table order.
pub fn groups(env: Env, tab: &str) -> Vec<(&'static str, Vec<&'static Command>)> {
    let mut out: Vec<(&'static str, Vec<&'static Command>)> = Vec::new();
    for c in COMMANDS.iter().filter(|c| c.env == env && c.tab == tab && !c.group.is_empty()) {
        match out.iter_mut().find(|(g, _)| *g == c.group) {
            Some((_, cmds)) => cmds.push(c),
            None => out.push((c.group, vec![c])),
        }
    }
    out
}

impl Command {
    /// Whether the ribbon and the command search offer the command: hidden on
    /// Online Studio when native-only; shown on packaged Self-hosted Studio;
    /// natively, Open in shows only for an installed program.
    pub fn shown(&self) -> bool {
        self.shown_for(online_edition(), WEB)
    }

    pub(crate) fn shown_for(&self, online: bool, web: bool) -> bool {
        if online && self.when == When::Native {
            return false;
        }
        use crate::forms::genera::Program;
        let program = match self.id {
            "open_solidcraft" => Some(Program::SolidCraft),
            "open_freecad" => Some(Program::FreeCad),
            "drive_lab" => return crate::forms::trasmissione::DRIVE_LAB,
            _ => None,
        };
        web || program.is_none_or(|p| p.locate().is_some())
    }

    pub fn label(&self, lang: Lang) -> &'static str {
        lang.t(self.label)
    }

    /// Short ribbon label when the full command name would truncate at the
    /// ribbon button's maximum width; tooltips and search keep [`Self::label`].
    pub fn ribbon_label(&self, lang: Lang) -> &'static str {
        let full = self.label(lang);
        // A command whose name says what it does keeps a short caption.
        let short = format!("cmdShort.{}", self.id);
        if lang.has(&short) {
            return lang.t(&short);
        }
        let key = match self.id {
            "export_miter_pack" => "diagram.exp.miter",
            "export_csv" => "diagram.exp.csv",
            "export_bom" => "diagram.exp.bom",
            _ => return full,
        };
        crate::forms::esporta::deferred_text(lang, key, full)
    }

    /// The plan phase of a stub panel ("" when the command is live: it has a
    /// panel in [`crate::forms::REGISTRY`], or it is the primary dimensions).
    pub fn phase(&self) -> &'static str {
        match self.run {
            Run::Panel { .. } if crate::forms::has_form(self.id) => "",
            Run::Panel { phase } => phase,
            Run::Action(_) => "",
        }
    }
}

/// One command-search result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Command(&'static Command),
    /// A ribbon tab: workspace index and tab index.
    Tab(usize, usize),
    Setting(Page),
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id)
    }
}

impl PartialEq for Command {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

fn fold(s: &str) -> String {
    // Lowercase and drop the accents of the six languages, so "eta" finds "età".
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ß' => 's',
            c => c,
        })
        .collect()
}

/// Rank of `label` for `q`: 0 starts with it, 1 a word starts with it, 2 contains it.
fn rank(label: &str, q: &str) -> Option<u8> {
    let l = fold(label);
    if l.starts_with(q) {
        Some(0)
    } else if l.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(q)) {
        Some(1)
    } else if l.contains(q) {
        Some(2)
    } else {
        None
    }
}

/// Whether `q` is a renamed command's old name: every word of it starts a word of
/// the name or of the old words kept for search, at least one of the old ones.
fn was(label: &str, old: &str, q: &str) -> bool {
    let words = |s: &str| fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let (label, old) = (words(label), words(old));
    let starts = |of: &[String], w: &String| of.iter().any(|x| x.starts_with(w.as_str()));
    let q = words(q);
    q.iter().any(|w| starts(&old, w)) && q.iter().all(|w| starts(&old, w) || starts(&label, w))
}

/// Command search (S): commands, ribbon tabs and Settings pages whose label (in the
/// active language or in English) or id matches `query`, best first, at most `limit`.
pub fn search(query: &str, lang: Lang, limit: usize) -> Vec<Hit> {
    search_for(query, lang, limit, online_edition(), WEB)
}

pub(crate) fn search_for(query: &str, lang: Lang, limit: usize, online: bool, web: bool) -> Vec<Hit> {
    let q = fold(query.trim());
    if q.is_empty() {
        return Vec::new();
    }
    let best = |key: &str, id: &str| {
        [rank(lang.t(key), &q), rank(Lang::En.t(key), &q).map(|r| r + 3), rank(id, &q).map(|r| r + 6)].into_iter().flatten().min()
    };
    let mut hits: Vec<(u8, usize, Hit)> = Vec::new();
    for (i, c) in COMMANDS.iter().enumerate().filter(|(_, c)| c.shown_for(online, web)) {
        // A renamed command's old words count one step lower than its name.
        let old = format!("cmdOld.{}", c.id);
        let renamed = [(lang, 1), (Lang::En, 4)].into_iter().find_map(|(l, r)| (l.has(&old) && was(l.t(c.label), l.t(&old), &q)).then_some(r));
        if let Some(r) = best(c.label, c.id).into_iter().chain(renamed).min() {
            hits.push((r, i, Hit::Command(c)));
        }
    }
    for (wi, ws) in WORKSPACES.iter().enumerate() {
        for (ti, tab) in tabs_for(ws.env, online, web).into_iter().enumerate() {
            if let Some(r) = best(&format!("tab.{tab}"), tab) {
                hits.push((r, 1000 + wi * 100 + ti, Hit::Tab(wi, ti)));
            }
        }
    }
    for (i, page) in Page::ALL.iter().enumerate().filter(|(_, p)| p.available()) {
        // A page is found by its title or, one step lower, by one of its rows.
        let rows = page.rows().iter().filter_map(|k| best(k, k).map(|r| r + 1));
        if let Some(r) = best(page.key(), page.key()).into_iter().chain(rows).min() {
            hits.push((r, 2000 + i, Hit::Setting(*page)));
        }
    }
    hits.sort_by_key(|(r, i, _)| (*r, *i));
    hits.into_iter().take(limit).map(|(_, _, h)| h).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_only_commands() {
        let native: Vec<&str> = COMMANDS.iter().filter(|c| c.when == When::Native).map(|c| c.id).collect();
        assert_eq!(native, ["separate_window", "generate_step", "open_solidcraft", "open_freecad", "export_step"]);
    }

    #[test]
    fn ids_are_unique_and_icons_labels_exist() {
        let mut seen = std::collections::HashSet::new();
        for c in COMMANDS {
            assert!(seen.insert(c.id), "duplicate {}", c.id);
            assert!(bikecraft_ui_kit::icons::NAMES.contains(&c.icon), "{} icon {}", c.id, c.icon);
            for l in Lang::ALL {
                assert!(l.has(c.label), "{} has no {} label", c.id, l.code());
            }
            assert_eq!(c.env == Env::App, c.tab.is_empty(), "{}: app commands have no tab", c.id);
            if c.env != Env::App {
                for l in Lang::ALL {
                    assert!(l.has(&format!("tab.{}", c.tab)), "tab.{} in {}", c.tab, l.code());
                    assert!(c.group.is_empty() || l.has(&format!("group.{}", c.group)), "group.{} in {}", c.group, l.code());
                }
            }
        }
        // Shortcuts are unique.
        let mut keys = std::collections::HashSet::new();
        for c in COMMANDS.iter().filter_map(|c| c.shortcut) {
            assert!(keys.insert(format!("{c:?}")), "shortcut {c:?} twice");
        }
    }

    #[test]
    fn ribbon_layout_follows_the_table() {
        assert_eq!(tabs(Env::Progetto), ["telaio", "tubi", "componenti", "trasmissione", "ciclista", "verifiche", "studi"]);
        assert_eq!(tabs(Env::Disegno).len(), 6);
        assert_eq!(tabs(Env::Model).len(), 4);
        let g = groups(Env::Progetto, "telaio");
        assert_eq!(g.iter().map(|(id, _)| *id).collect::<Vec<_>>(), ["geometria", "forma", "vincoli", "dati"]);
        assert_eq!(g[0].1[0].id, "primary");
        let drivetrain = groups(Env::Progetto, "trasmissione");
        assert_eq!(drivetrain[0].0, "impianto");
        assert_eq!(
            drivetrain[0].1.iter().map(|command| command.id).collect::<Vec<_>>(),
            ["drive_wizard", "power_unit", "chainrings", "cranks"]
        );
        assert!(groups(Env::Progetto, "studi").iter().flat_map(|(_, commands)| commands).all(|command| command.id != "power_unit"));
        assert_eq!(find("primary").unwrap().phase(), "");
        assert_eq!(find("rear").unwrap().phase(), "", "a registered panel is live");
        assert_eq!(find("special").unwrap().phase(), "", "P1 made the special frames live");
        assert_eq!(find("miters").unwrap().phase(), "", "U4 P3 made the miters live");
        // With U4 P2 every ribbon command has its panel: none shows a phase.
        let waiting: Vec<&str> = COMMANDS.iter().filter(|c| !c.phase().is_empty()).map(|c| c.id).collect();
        assert!(waiting.is_empty(), "still waiting for their package: {waiting:?}");
    }

    #[test]
    fn search_finds_commands_tabs_and_settings_in_any_language() {
        let ids = |q: &str, l: Lang| {
            search(q, l, 20)
                .into_iter()
                .map(|h| match h {
                    Hit::Command(c) => c.id.to_string(),
                    Hit::Tab(w, t) => format!("tab:{}", tabs(WORKSPACES[w].env)[t]),
                    Hit::Setting(p) => format!("page:{}", p.key()),
                })
                .collect::<Vec<_>>()
        };
        assert!(ids("sterzo", Lang::It).contains(&"steering".to_string()));
        // The plane commands carry the tree's names, and their old words still find them.
        for (command, view, old) in
            [("view_chainstay", crate::sheet::View::Chainstay, "orizzontali"), ("view_seatstay", crate::sheet::View::Seatstay, "verticali")]
        {
            let name = view.label(Lang::It);
            assert_eq!(Lang::It.t(find(command).unwrap().label), name);
            for query in [name, old, &format!("piano foderi {old}")] {
                assert!(ids(query, Lang::It).contains(&command.to_string()), "{query}");
            }
        }
        for query in ["motore", "batteria"] {
            assert_eq!(ids(query, Lang::It).iter().filter(|id| id.as_str() == "power_unit").count(), 1);
        }
        assert!(ids("salva", Lang::It).iter().take(2).any(|i| i == "save"));
        assert!(ids("save", Lang::It).contains(&"save".to_string()), "English labels match in Italian too");
        assert!(ids("tubi", Lang::It).contains(&"tab:tubi".to_string()));
        assert!(ids("lingua", Lang::It).is_empty() || !ids("aspetto", Lang::It).is_empty());
        assert!(ids("appearance", Lang::En).contains(&"page:appearance".to_string()));
        assert!(!ids("zoom", Lang::En).is_empty());
    }

    #[test]
    fn shortcut_text() {
        let s = find("save_as").unwrap().shortcut.unwrap();
        assert_eq!(s.text(true), "⇧⌘S");
        assert_eq!(s.text(false), "Ctrl+Shift+S");
        assert_eq!(find("zoom_in").unwrap().shortcut.unwrap().text(true), "⌘+");
    }

    #[test]
    fn online_edition_hides_native_commands_and_opens_3d_on_vista() {
        // Online Studio: native-only commands and the empty Generate tab are hidden.
        assert_eq!(tabs_for(Env::Model, true, true), ["vista3d", "esporta3d", "aspetto"]);
        assert_eq!(tabs_for(Env::Disegno, true, true), tabs_for(Env::Disegno, false, true));
        assert_eq!(tabs_for(Env::Progetto, true, true), tabs_for(Env::Progetto, false, true));
        for id in ["separate_window", "generate_step", "open_solidcraft", "open_freecad", "export_step"] {
            assert!(!find(id).unwrap().shown_for(true, true), "Online hides {id}");
            assert!(find(id).unwrap().shown_for(false, true), "Self-hosted keeps {id}");
        }
        for id in [
            "orbit",
            "section",
            "measure3d",
            "export_bodies",
            "export_mesh",
            "export_reports",
            "colours",
            "decals",
            "view_side",
            "view_chainstay",
            "view_seatstay",
            "view_cockpit",
        ] {
            assert!(find(id).unwrap().shown_for(true, true), "Online keeps {id}");
        }
        // Packaged Self-hosted Studio and the native executable keep the four 3D tabs.
        assert_eq!(tabs_for(Env::Model, false, true), ["genera", "vista3d", "esporta3d", "aspetto"]);
        assert_eq!(tabs_for(Env::Model, false, false), ["genera", "vista3d", "esporta3d", "aspetto"]);

        // Online command search hides native commands and the Genera tab, and indexes remaining tabs consistently.
        for lang in Lang::ALL {
            for query in ["genera", "generate", "step", "freecad", "solidcraft", "separate_window"] {
                for hit in search_for(query, lang, 50, true, true) {
                    match hit {
                        Hit::Command(c) => assert_ne!(c.when, When::Native, "Online search({query}, {}) returned {}", lang.code(), c.id),
                        Hit::Tab(wi, ti) => {
                            let tab = tabs_for(WORKSPACES[wi].env, true, true)[ti];
                            assert_ne!(tab, "genera", "Online search({query}, {}) returned empty Genera tab", lang.code());
                        }
                        Hit::Setting(_) => {}
                    }
                }
            }
            let hits = search_for("esporta3d", lang, 20, true, true);
            assert!(hits.contains(&Hit::Tab(2, 1)), "Online search indexes Esporta at filtered index 1 ({})", lang.code());
            let hits = search_for("aspetto", lang, 20, true, true);
            assert!(hits.contains(&Hit::Tab(2, 2)), "Online search indexes Aspetto at filtered index 2 ({})", lang.code());
        }
    }
}
