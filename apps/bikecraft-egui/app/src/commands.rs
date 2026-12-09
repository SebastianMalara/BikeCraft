//! Commands as static data (SolidCraft's pattern, not its code): every command has
//! an id, labels, an icon and the plan phase that brings its interface. The ribbon
//! layout is plain data per workspace and tab (UI plan §3.1–§3.3). In U0 only
//! `primary` (primary dimensions) is a real panel; the others open a stub panel
//! that names the phase.

use crate::i18n::Lang;

pub struct Cmd {
    pub id: &'static str,
    pub it: &'static str,
    pub en: &'static str,
    pub icon: &'static str,
    /// The plan phase that brings this command's interface ("" = live in U0).
    pub phase: &'static str,
}

pub struct GroupDef {
    pub it: &'static str,
    pub en: &'static str,
    pub cmds: &'static [Cmd],
}

pub struct TabDef {
    pub id: &'static str,
    pub it: &'static str,
    pub en: &'static str,
    pub groups: &'static [GroupDef],
}

pub struct WorkspaceDef {
    pub id: &'static str,
    pub icon: &'static str,
    pub tabs: &'static [TabDef],
    /// The workspace shows a tree panel (project, sheets or bodies).
    pub tree: bool,
}

macro_rules! cmd {
    ($id:literal, $it:literal, $en:literal, $icon:literal, $phase:literal) => {
        Cmd { id: $id, it: $it, en: $en, icon: $icon, phase: $phase }
    };
}

const fn g(it: &'static str, en: &'static str, cmds: &'static [Cmd]) -> GroupDef {
    GroupDef { it, en, cmds }
}

pub const PROGETTO: &[TabDef] = &[
    TabDef {
        id: "telaio",
        it: "Telaio",
        en: "Frame",
        groups: &[
            g(
                "Geometria",
                "Geometry",
                &[
                    cmd!("primary", "Dimensioni principali", "Primary dimensions", "ruler", ""),
                    cmd!("rear", "Carro posteriore", "Rear end", "triangle", "U2"),
                    cmd!("references", "Riferimenti", "References", "pencil-ruler", "U2"),
                ],
            ),
            g(
                "Forma",
                "Shape",
                &[
                    cmd!("topology", "Topologie", "Topologies", "spline", "U2"),
                    cmd!("special", "Telai speciali", "Special frames", "bike", "U3"),
                    cmd!("add_tube", "Aggiungi tubo", "Add tube", "plus", "U2"),
                ],
            ),
            g(
                "Vincoli",
                "Constraints",
                &[
                    cmd!("lock", "Blocca telaio", "Lock frame", "lock", "U2"),
                    cmd!("solve_modes", "Modi di calcolo", "Solve modes", "sliders-horizontal", "U2"),
                ],
            ),
            g(
                "Dati",
                "Data",
                &[
                    cmd!("import_geometry", "Importa geometria", "Import geometry", "file-input", "U2"),
                    cmd!("sources", "Fonti delle quote", "Dimension sources", "info", "U2"),
                ],
            ),
        ],
    },
    TabDef {
        id: "tubi",
        it: "Tubi",
        en: "Tubes",
        groups: &[
            g(
                "Tubi",
                "Tubes",
                &[
                    cmd!("tube_catalog", "Catalogo tubi", "Tube catalog", "layers", "U2"),
                    cmd!("profile", "Profilo e curve", "Profile and bends", "spline", "U2"),
                    cmd!("sections", "Sezioni", "Sections", "circle-dot", "U2"),
                    cmd!("sleeves", "Manicotti", "Sleeves", "layers", "U2"),
                ],
            ),
            g(
                "Carro",
                "Rear",
                &[
                    cmd!("seatstays", "Foderi verticali", "Seatstays", "spline", "U2"),
                    cmd!("chainstays", "Foderi orizzontali", "Chainstays", "spline", "U2"),
                    cmd!("rear_triangle", "Triangolo posteriore", "Rear triangle", "triangle", "U2"),
                ],
            ),
            g("Materiale", "Material", &[cmd!("material", "Materiale per tubo", "Tube material", "layers", "U2")]),
            g(
                "Officina",
                "Workshop",
                &[
                    cmd!("miters", "Intestature", "Miters", "scissors", "U4"),
                    cmd!("routing", "Passaggio cavi", "Cable routing", "spline", "U3"),
                ],
            ),
        ],
    },
    TabDef {
        id: "componenti",
        it: "Componenti",
        en: "Components",
        groups: &[
            g(
                "Avantreno",
                "Front end",
                &[
                    cmd!("fork", "Forcella", "Fork", "spline", "U3"),
                    cmd!("headset", "Serie sterzo", "Headset", "circle-dot", "U3"),
                    cmd!("stem", "Attacco", "Stem", "ruler", "U3"),
                    cmd!("handlebar", "Manubrio", "Handlebar", "spline", "U3"),
                ],
            ),
            g(
                "Seduta",
                "Seating",
                &[cmd!("saddle", "Sella", "Saddle", "user", "U3"), cmd!("seatpost", "Reggisella", "Seatpost", "ruler", "U3")],
            ),
            g(
                "Ruote e freni",
                "Wheels and brakes",
                &[cmd!("wheels", "Ruote", "Wheels", "circle-dot", "U3"), cmd!("brakes", "Freni", "Brakes", "circle-dot", "U3")],
            ),
            g(
                "Accessori",
                "Accessories",
                &[
                    cmd!("bottles", "Borracce", "Bottles", "box", "U3"),
                    cmd!("fenders", "Parafanghi", "Fenders", "spline", "U3"),
                    cmd!("rack", "Portapacchi", "Rack", "table", "U3"),
                    cmd!("bags", "Borse e carichi", "Bags and loads", "box", "U3"),
                ],
            ),
            g(
                "Catalogo",
                "Catalog",
                &[
                    cmd!("from_catalog", "Dal catalogo", "From catalog", "book-open", "U3"),
                    cmd!("parts_library", "Libreria parti", "Parts library", "layers", "U3"),
                ],
            ),
        ],
    },
    TabDef {
        id: "trasmissione",
        it: "Trasmissione",
        en: "Drivetrain",
        groups: &[
            g(
                "Impianto",
                "Setup",
                &[
                    cmd!("drive_wizard", "Configura", "Configure", "sparkles", "U3"),
                    cmd!("chainrings", "Corone e pignoni", "Chainrings and cogs", "cog", "U3"),
                    cmd!("cranks", "Pedivelle", "Cranks", "cog", "U3"),
                ],
            ),
            g(
                "Trasmissione",
                "Drivetrain",
                &[
                    cmd!("chain", "Catena o cinghia", "Chain or belt", "spline", "U3"),
                    cmd!("chainline", "Linea catena", "Chainline", "move-horizontal", "U3"),
                    cmd!("derailleurs", "Deragliatori", "Derailleurs", "cog", "U3"),
                ],
            ),
            g(
                "Laboratorio",
                "Lab",
                &[
                    cmd!("drive_lab", "Laboratorio", "Lab", "flask-conical", "U3"),
                    cmd!("gear_table", "Tabella rapporti", "Gear table", "table", "U3"),
                ],
            ),
            g("Verifica", "Check", &[cmd!("drive_compat", "Compatibilità", "Compatibility", "shield-check", "U3")]),
        ],
    },
    TabDef {
        id: "ciclista",
        it: "Ciclista",
        en: "Rider",
        groups: &[
            g(
                "Ciclista",
                "Rider",
                &[
                    cmd!("rider_profile", "Profilo", "Profile", "user", "U3"),
                    cmd!("posture", "Postura e pedalata", "Posture and pedalling", "user", "U3"),
                    cmd!("shoes", "Scarpe e tacchette", "Shoes and cleats", "user", "U3"),
                ],
            ),
            g(
                "Fit",
                "Fit",
                &[
                    cmd!("assisted_fit", "Fit assistito", "Assisted fit", "sparkles", "U3"),
                    cmd!("show_rider", "Mostra ciclista", "Show rider", "eye", "U3"),
                ],
            ),
        ],
    },
    TabDef {
        id: "verifiche",
        it: "Verifiche",
        en: "Checks",
        groups: &[
            g(
                "Carichi",
                "Loads",
                &[
                    cmd!("mass", "Massa e carichi", "Mass and loads", "gauge", "U3"),
                    cmd!("tolerances", "Tolleranze appoggi", "Support tolerances", "ruler", "U3"),
                ],
            ),
            g(
                "Guida",
                "Handling",
                &[
                    cmd!("steering", "Sterzo", "Steering", "rotate-3d", "U3"),
                    cmd!("lean", "Luce in piega", "Lean clearance", "triangle", "U3"),
                    cmd!("fork_travel", "Escursione forcella", "Fork travel", "move-horizontal", "U3"),
                ],
            ),
            g(
                "Regole",
                "Rules",
                &[
                    cmd!("uci", "UCI", "UCI", "shield-check", "U3"),
                    cmd!("project_checks", "Verifiche progetto", "Project checks", "shield-check", "U3"),
                    cmd!("connections", "Report connessioni", "Connections report", "list-tree", "U3"),
                ],
            ),
        ],
    },
    TabDef {
        id: "studi",
        it: "Studi",
        en: "Studies",
        groups: &[
            g(
                "Cargo",
                "Cargo",
                &[cmd!("long_john", "Long John", "Long John", "bike", "U3"), cmd!("longtail", "Longtail", "Longtail", "bike", "U3")],
            ),
            g(
                "Altri",
                "Other",
                &[
                    cmd!("tandem", "Tandem", "Tandem", "bike", "U3"),
                    cmd!("power_unit", "Motore e cambio", "Power unit and gearbox", "cog", "U3"),
                    cmd!("beam", "Trave", "Beam", "ruler", "U3"),
                ],
            ),
        ],
    },
];

pub const DISEGNO: &[TabDef] = &[
    TabDef {
        id: "tavola",
        it: "Tavola",
        en: "Sheet",
        groups: &[g(
            "Tavola",
            "Sheet",
            &[
                cmd!("paper", "Carta e scala", "Paper and scale", "layout-template", "U4"),
                cmd!("title_block", "Cartiglio", "Title block", "table", "U4"),
                cmd!("multi_sheet", "Più progetti", "Multi-project sheets", "layers", "U4"),
            ],
        )],
    },
    TabDef {
        id: "viste",
        it: "Viste",
        en: "Views",
        groups: &[g(
            "Viste",
            "Views",
            &[
                cmd!("view_side", "Laterale", "Side", "bike", "U4"),
                cmd!("view_chainstay", "Piano foderi orizz.", "Chainstay plane", "spline", "U4"),
                cmd!("view_seatstay", "Piano foderi vert.", "Seatstay plane", "spline", "U4"),
                cmd!("view_cockpit", "Pianta cockpit", "Cockpit plan", "layout-template", "U4"),
                cmd!("separate_window", "Finestra separata", "Separate window", "panel-right", "U4"),
            ],
        )],
    },
    TabDef {
        id: "quote",
        it: "Quote e note",
        en: "Dimensions and notes",
        groups: &[
            g(
                "Quote",
                "Dimensions",
                &[
                    cmd!("standard_dims", "Quote standard", "Standard dimensions", "ruler", "U4"),
                    cmd!("add_dim", "Aggiungi quota", "Add dimension", "plus", "U4"),
                    cmd!("reset_dims", "Ripristina layout", "Reset layout", "undo-2", "U4"),
                ],
            ),
            g(
                "Note",
                "Notes",
                &[
                    cmd!("add_note", "Aggiungi nota", "Add note", "file-plus", "U4"),
                    cmd!("visible_parts", "Parti visibili", "Visible parts", "eye", "U4"),
                    cmd!("drawing_settings", "Impostazioni disegno", "Drawing settings", "settings", "U4"),
                ],
            ),
        ],
    },
    TabDef {
        id: "confronta",
        it: "Confronta",
        en: "Compare",
        groups: &[g(
            "Confronta",
            "Compare",
            &[
                cmd!("vs_revision", "Con una revisione", "Against a revision", "git-compare-arrows", "U4"),
                cmd!("vs_photo", "Con una foto", "Against a photo", "image", "U4"),
                cmd!("deltas", "Differenze", "Deltas", "table", "U4"),
            ],
        )],
    },
    TabDef {
        id: "officina",
        it: "Officina",
        en: "Workshop",
        groups: &[g(
            "Officina",
            "Workshop",
            &[
                cmd!("cut_list", "Distinta di taglio", "Cut list", "scissors", "U4"),
                cmd!("miter_templates", "Dime intestature", "Miter templates", "scissors", "U4"),
                cmd!("cnc", "CNC", "CNC", "wrench", "U4"),
                cmd!("frame_bag", "Dima borsa telaio", "Frame-bag template", "layout-template", "U4"),
            ],
        )],
    },
    TabDef {
        id: "esporta",
        it: "Esporta",
        en: "Export",
        groups: &[
            g(
                "Disegno",
                "Drawing",
                &[
                    cmd!("export_svg", "SVG", "SVG", "file-down", "U4"),
                    cmd!("export_dxf", "DXF", "DXF", "file-down", "U4"),
                    cmd!("export_png", "PNG/JPG", "PNG/JPG", "image", "U4"),
                    cmd!("export_pdf", "PDF", "PDF", "file-down", "U4"),
                ],
            ),
            g(
                "Dati",
                "Data",
                &[
                    cmd!("export_csv", "Tabella CSV", "Construction table", "table", "U4"),
                    cmd!("export_components", "Solo componenti", "Components only", "box", "U4"),
                    cmd!("export_bom", "Distinta base", "Bill of materials", "list-tree", "U4"),
                ],
            ),
        ],
    },
];

pub const MODEL: &[TabDef] = &[
    TabDef {
        id: "genera",
        it: "Genera",
        en: "Generate",
        groups: &[g(
            "Genera",
            "Generate",
            &[
                cmd!("generate_step", "Genera STEP", "Generate STEP", "box", "U4"),
                cmd!("open_solidcraft", "Apri in CAD esterno", "Open in external CAD", "file-up", "U4"),
                cmd!("open_freecad", "FreeCAD", "FreeCAD", "file-up", "U4"),
            ],
        )],
    },
    TabDef {
        id: "vista3d",
        it: "Vista",
        en: "View",
        groups: &[g(
            "Vista",
            "View",
            &[
                cmd!("orbit", "Orbita", "Orbit", "rotate-3d", "U4"),
                cmd!("section", "Sezione", "Section", "scissors", "U4"),
                cmd!("measure3d", "Misura", "Measure", "ruler", "U4"),
            ],
        )],
    },
    TabDef {
        id: "esporta3d",
        it: "Esporta",
        en: "Export",
        groups: &[g(
            "Esporta",
            "Export",
            &[
                cmd!("export_step", "STEP", "STEP", "file-down", "U4"),
                cmd!("export_bodies", "Corpi singoli", "Individual bodies", "box", "U4"),
                cmd!("export_mesh", "Mesh anteprima", "Preview mesh", "file-down", "U4"),
                cmd!("export_reports", "Report", "Reports", "file-json", "U4"),
            ],
        )],
    },
    TabDef {
        id: "aspetto",
        it: "Aspetto",
        en: "Appearance",
        groups: &[g(
            "Aspetto",
            "Appearance",
            &[cmd!("colours", "Colori", "Colours", "sun", "U4"), cmd!("decals", "Decalcomanie", "Decals", "image", "U4")],
        )],
    },
];

pub const WORKSPACES: &[WorkspaceDef] = &[
    WorkspaceDef { id: "progetto", icon: "bike", tabs: PROGETTO, tree: true },
    WorkspaceDef { id: "disegno", icon: "layout-template", tabs: DISEGNO, tree: true },
    WorkspaceDef { id: "3d", icon: "box", tabs: MODEL, tree: true },
];

pub fn find(id: &str) -> Option<(usize, usize, &'static Cmd)> {
    for (wi, ws) in WORKSPACES.iter().enumerate() {
        for (ti, tab) in ws.tabs.iter().enumerate() {
            for group in tab.groups {
                if let Some(c) = group.cmds.iter().find(|c| c.id == id) {
                    return Some((wi, ti, c));
                }
            }
        }
    }
    None
}

impl Cmd {
    pub fn label(&self, lang: Lang) -> &'static str {
        lang.pick(self.it, self.en)
    }
}

/// Commands whose label matches `query` (command search), at most `limit`.
pub fn search(query: &str, lang: Lang, limit: usize) -> Vec<(usize, usize, &'static Cmd)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (wi, ws) in WORKSPACES.iter().enumerate() {
        for (ti, tab) in ws.tabs.iter().enumerate() {
            for group in tab.groups {
                for c in group.cmds {
                    if c.label(lang).to_lowercase().contains(&q) || c.id.contains(&q) {
                        out.push((wi, ti, c));
                    }
                }
            }
        }
    }
    out.truncate(limit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_icons_exist() {
        let mut seen = std::collections::HashSet::new();
        for ws in WORKSPACES {
            for tab in ws.tabs {
                for group in tab.groups {
                    assert!(!group.cmds.is_empty());
                    for c in group.cmds {
                        assert!(seen.insert(c.id), "duplicate {}", c.id);
                        assert!(bikecraft_ui_kit::icons::NAMES.contains(&c.icon), "{} icon {}", c.id, c.icon);
                    }
                }
            }
        }
        assert!(find("primary").is_some_and(|(w, t, c)| w == 0 && t == 0 && c.phase.is_empty()));
        assert_eq!(search("sterzo", Lang::It, 10).len(), 2);
    }
}
