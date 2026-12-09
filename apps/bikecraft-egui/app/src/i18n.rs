//! Interface strings, Italian and English (U1 ports Studio's six-language tables).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    It,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::It => "it",
            Lang::En => "en",
        }
    }

    /// Pick the Italian or English text.
    pub fn pick(self, it: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::It => it,
            Lang::En => en,
        }
    }

    pub fn t(self, key: &str) -> &'static str {
        let (it, en) = match key {
            // App bar and menus
            "home" => ("Inizio", "Start"),
            "new" => ("Nuovo", "New"),
            "open" => ("Apri…", "Open…"),
            "save" => ("Salva", "Save"),
            "save_as" => ("Salva con nome…", "Save as…"),
            "import" => ("Importa…", "Import…"),
            "undo" => ("Annulla", "Undo"),
            "redo" => ("Ripeti", "Redo"),
            "settings" => ("Impostazioni", "Settings"),
            "search" => ("Cerca comandi (S)", "Search commands (S)"),
            "quit" => ("Esci da BikeCraft", "Quit BikeCraft"),
            "about" => ("Informazioni su BikeCraft", "About BikeCraft"),
            "file" => ("File", "File"),
            "edit" => ("Composizione", "Edit"),
            "view" => ("Vista", "View"),
            "theme_toggle" => ("Tema chiaro / scuro", "Light / dark theme"),
            "toggle_tree" => ("Albero del progetto", "Project tree"),
            "toggle_params" => ("Pannello parametri", "Parameter panel"),
            "hide" => ("Nascondi BikeCraft", "Hide BikeCraft"),
            "more" => ("Altri comandi", "More commands"),
            "untitled" => ("Senza titolo", "Untitled"),
            "unsaved" => ("Modifiche non salvate", "Unsaved changes"),
            // Workspaces
            "ws_progetto" => ("Progetto", "Project"),
            "ws_disegno" => ("Disegno", "Drawing"),
            "ws_3d" => ("3D", "3D"),
            // Home
            "back_to" => ("Torna a", "Back to"),
            "start" => ("Inizio", "Start"),
            "new_section" => ("Nuovo", "New"),
            "recent" => ("Recenti", "Recent"),
            "starters" => ("Progetti di partenza", "Starter projects"),
            "examples" => ("Esempi", "Examples"),
            "no_recent" => (
                "Nessun progetto recente. Apri o crea un progetto: comparirà qui.",
                "No recent projects yet. Open or create one and it will show here.",
            ),
            "blank_title" => ("Progetto vuoto", "Blank project"),
            "blank_sub" => ("Un telaio neutro da personalizzare", "A neutral frame to customise"),
            "open_sub" => ("Un progetto BikeCraft (.json)", "A BikeCraft project (.json)"),
            "import_sub" => ("bikegeocalc (file o link), BikeCAD .bcad", "bikegeocalc (file or link), BikeCAD .bcad"),
            "wizard_title" => ("Con la procedura guidata", "With the wizard"),
            "wizard_sub" => ("Domande sul tipo di bici (arriva in U3)", "Questions about the bike (comes in U3)"),
            "import_bgc_file" => ("bikegeocalc: file…", "bikegeocalc: file…"),
            "import_bgc_link" => ("bikegeocalc: link di condivisione…", "bikegeocalc: share link…"),
            "import_bcad" => ("BikeCAD (.bcad)…", "BikeCAD (.bcad)…"),
            "bcad_later" => (
                "L'import .bcad è ancora dell'adattatore Python: arriva in Rust con U2.",
                "The .bcad import still lives in the Python adapter: it comes to Rust with U2.",
            ),
            "paste_link" => ("Incolla il link di bikegeocalc", "Paste the bikegeocalc link"),
            "import_action" => ("Importa", "Import"),
            "shortcuts" => ("Scorciatoie", "Shortcuts"),
            "example" => ("Esempio", "Example"),
            "starter" => ("Partenza", "Starter"),
            "project" => ("Progetto", "Project"),
            // Panels
            "tree" => ("Progetto", "Project"),
            "geometry" => ("Geometria", "Geometry"),
            "tubes" => ("Tubi", "Tubes"),
            "components" => ("Componenti", "Components"),
            "dimensions" => ("Quote", "Dimensions"),
            "results" => ("Valori risultanti", "Resulting values"),
            "collapse" => ("Comprimi", "Collapse"),
            "expand" => ("Espandi", "Expand"),
            "close" => ("Chiudi (Esc)", "Close (Esc)"),
            "cancel" => ("Annulla", "Cancel"),
            "apply" => ("Applica", "Apply"),
            "done" => ("Fatto", "Done"),
            "discard" => ("Scarta", "Discard"),
            "pending_title" => ("Modifiche in sospeso", "Pending changes"),
            "pending_body" => (
                "Il pannello ha modifiche non applicate. Applicarle prima di aprire l'altro comando?",
                "The panel has changes that are not applied. Apply them before opening the other command?",
            ),
            "stub_body" => (
                "Questo comando è uno scheletro: la sua interfaccia arriva nella fase indicata.",
                "This command is a skeleton: its interface comes in the phase shown.",
            ),
            "phase" => ("Fase", "Phase"),
            "drag_dim" => ("Trascina la quota sul disegno", "Drag the dimension on the drawing"),
            "letter_hint" => ("Clicca una lettera per andare al suo campo", "Click a letter to go to its field"),
            "view_2d" => ("2D", "2D"),
            "view_3d" => ("3D", "3D"),
            "fit_view" => ("Adatta la vista", "Fit view"),
            "preview_3d" => ("Anteprima 3D", "3D preview"),
            "preview_3d_body" => (
                "L'anteprima 3D (mesh e STEP con cadrum) arriva in U4. Qui resterà il passaggio rapido 2D/3D.",
                "The 3D preview (mesh and STEP with cadrum) comes in U4. The quick 2D/3D switch will stay here.",
            ),
            "sheet_body" => (
                "Editor della tavola (carta, cartiglio, viste, quote): arriva in U4.",
                "Sheet editor (paper, title block, views, dimensions): comes in U4.",
            ),
            "bodies" => ("Corpi", "Bodies"),
            "sheets" => ("Tavole", "Sheets"),
            // Bottom bar
            "history" => ("Cronologia", "History"),
            "warnings" => ("avvisi", "warnings"),
            "measures_open" => ("Misure e risultati", "Measurements and results"),
            "opened_step" => ("Aperto", "Opened"),
            "new_step" => ("Nuovo", "New"),
            "no_warnings" => ("Nessun avviso dalla revisione del progetto.", "No warnings from the project review."),
            // Settings
            "general" => ("Generale", "General"),
            "appearance" => ("Aspetto", "Appearance"),
            "layout" => ("Layout", "Layout"),
            "units" => ("Unità", "Units"),
            "language" => ("Lingua", "Language"),
            "language_hint" => ("Le altre quattro lingue di Studio arrivano in U1", "Studio's other four languages come in U1"),
            "theme" => ("Tema", "Theme"),
            "light" => ("Chiaro", "Light"),
            "dark" => ("Scuro", "Dark"),
            "system" => ("Come il sistema", "Follow system"),
            "accent" => ("Colore di accento", "Accent colour"),
            "ui_scale" => ("Scala dell'interfaccia", "Interface scale"),
            "ui_scale_hint" => ("Ingrandisce testi, pannelli e comandi", "Enlarges text, panels and controls"),
            "length_unit" => ("Lunghezze", "Lengths"),
            "length_hint" => ("Nei campi, nelle misure e nella barra in basso", "In fields, measurements and the bottom bar"),
            "reset_layout" => ("Ripristina il layout", "Reset layout"),
            "reset_layout_hint" => (
                "Larghezze, lato e pannelli compressi tornano ai valori iniziali in tutti gli ambienti",
                "Widths, docking side and collapsed panels go back to the defaults in every workspace",
            ),
            "layout_now" => ("Ora", "Now"),
            "ok" => ("OK", "OK"),
            "restore_defaults" => ("Ripristina predefiniti", "Restore defaults"),
            // Messages
            "saved" => ("Salvato", "Saved"),
            "opened" => ("Aperto", "Opened"),
            "imported" => ("Importato", "Imported"),
            "created" => ("Creato", "Created"),
            "dim_change" => ("Quota", "Dimension"),
            "dim_limited" => (
                "Alcuni valori non sono raggiungibili con i vincoli attivi: resta l'ultimo valido",
                "Some values cannot be reached with the active constraints: the last valid one stays",
            ),
            "params_change" => ("Dimensioni principali", "Primary dimensions"),
            _ => ("?", "?"),
        };
        self.pick(it, en)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_used_by_the_app_exist() {
        for key in ["home", "open", "save", "ws_progetto", "results", "pending_body", "reset_layout", "measures_open"] {
            assert_ne!(Lang::It.t(key), "?", "{key}");
            assert_ne!(Lang::En.t(key), "?", "{key}");
        }
    }
}
