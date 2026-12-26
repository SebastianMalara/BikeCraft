//! The names of the tubes the frame families add, for the printed templates and
//! shop sheets. The words are the app's (`shop.memberLabels`), in the order
//! it, en, de, es, fr, pt. An id that no family made was typed by the user.
//!
//! The app's web startup module already has these words in its language file, so
//! its build of the core asks the app instead of holding a second copy.

/// The tubes the frame families made in one document. A family name is shown
/// only for these: the same id on any other frame is the person's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FamilyTubes {
    longtail: bool,
    cargo: bool,
    tandem: bool,
    /// The spelling of the mixte preset's pair that is on the frame.
    mixte: Option<usize>,
    branched: bool,
    bridge: bool,
    ids: Vec<String>,
}

impl FamilyTubes {
    /// From a frame's `geometry` (saved or solved by the app) and its legacy
    /// `special_frame` marker. Files without a marker are told by the
    /// family's own topology.
    pub fn of(geometry: &Value, marker: &Value) -> Self {
        let topology = &geometry["topology"];
        let family = marker["family"].as_str();
        let ids = topology["extra_tubes"].as_array().into_iter().flatten();
        Self::read(
            ids.filter_map(|t| t["id"].as_str().map(str::to_owned)).collect(),
            [
                geometry["longtail"].is_object(),
                geometry["front_cargo"].is_object()
                    || matches!(family, Some("long_john" | "wheel_deck")),
                geometry["tandem_variant"].is_string() || family == Some("tandem"),
            ],
            [
                topology["omit_top_tube"] == true,
                topology["omit_down_tube"] == true,
                topology["step_through"].is_object(),
            ],
        )
    }

    /// The same for a parsed frame, read field by field: serializing the whole
    /// frame for this would grow the web startup module.
    pub fn of_spec(spec: &crate::models::FrameSpec) -> Self {
        let topology = spec.topology.as_ref();
        let ids = topology.map(|t| t.extra_tubes.iter().map(|tube| tube.id.clone()).collect());
        Self::read(
            ids.unwrap_or_default(),
            [
                spec.longtail.is_some(),
                spec.front_cargo.is_some(),
                spec.tandem_variant.is_some(),
            ],
            [
                topology.is_some_and(|t| t.omit_top_tube),
                topology.is_some_and(|t| t.omit_down_tube),
                topology.is_some_and(|t| t.step_through.is_some()),
            ],
        )
    }

    fn read(
        ids: Vec<String>,
        [longtail, cargo, tandem]: [bool; 3],
        [open_top, open_down, bridge]: [bool; 3],
    ) -> Self {
        let has = |id: &str| ids.iter().any(|own| own == id);
        Self {
            longtail,
            cargo,
            tandem,
            mixte: MIXTE
                .iter()
                .position(|pair| open_top && pair.iter().all(|id| has(id))),
            branched: open_top && open_down && BRANCHED.iter().all(|id| has(id)),
            bridge,
            ids,
        }
    }

    /// Whether the frame has an added tube of this id.
    pub fn added(&self, id: &str) -> bool {
        self.ids.iter().any(|own| own == id)
    }

    /// Whether `id` is a joint a family made.
    pub fn joint(&self, id: &str) -> bool {
        JOINTS.contains(&id) && self.made(id)
    }

    /// The tube's label, from `name`. Where another tube of the frame would
    /// read the same, the id is added in brackets.
    pub fn distinct(&self, id: &str, name: impl Fn(&str) -> String) -> String {
        let id = id.strip_prefix("extra_tube_").unwrap_or(id);
        let own = name(id);
        if self.ids.iter().any(|other| other != id && name(other) == own) {
            format!("{own} ({id})")
        } else {
            own
        }
    }

    /// Whether a family made the tube `id` (bare or `extra_tube_<id>`).
    pub fn made(&self, id: &str) -> bool {
        let id = id.strip_prefix("extra_tube_").unwrap_or(id);
        let joint = |prefix: &[&str]| JOINTS.contains(&id) && prefix.iter().any(|p| id.starts_with(p));
        (self.longtail && (LONGTAIL.contains(&id) || joint(&["longtail-"])))
            || (self.cargo
                && (CARGO.contains(&id)
                    || joint(&["deck-", "column-", "beam-", "steering-", "fork-", "rod-"])
                    || matches!(id, "mixte-left" | "mixte-right")))
            || (self.tandem
                && (TANDEM.contains(&id)
                    || joint(&["captain-"])
                    || matches!(id, "mixte-left" | "mixte-drive")))
            || self.mixte.is_some_and(|pair| MIXTE[pair].contains(&id))
            || (self.branched && BRANCHED.contains(&id))
            || (self.bridge && id == "step-through-bridge")
    }
}

/// The nominal joints the families place.
const JOINTS: &[&str] = &[
    "captain-bb-left",
    "captain-bb-drive",
    "captain-seat-top",
    "longtail-front-left",
    "longtail-front-drive",
    "longtail-back-left",
    "longtail-back-drive",
    "mixte-left",
    "mixte-drive",
    "mixte-right",
    "deck-back-left",
    "deck-back-right",
    "deck-nose-left",
    "deck-nose-right",
    "column-base",
    "column-top",
    "beam-back",
    "beam-nose",
    "steering-output",
    "fork-arm-mount",
    "fork-lever-pin",
    "rod-bend",
];
const MIXTE: [[&str; 2]; 2] = [
    ["longherone-destro", "longherone-sinistro"],
    ["longherone-drive", "longherone-left"],
];
const BRANCHED: [&str; 2] = ["montante-ramo", "trave-principale"];
const LONGTAIL: &[&str] = &[
    "longtail-rail-left",
    "longtail-rail-drive",
    "longtail-cross-front",
    "longtail-cross-back",
    "longtail-brace-left",
    "longtail-brace-drive",
];
const CARGO: &[&str] = &[
    "steering-column",
    "rider-lower",
    "rider-upper",
    "rider-beam",
    "beam-brace",
    "mixte-left-rear",
    "mixte-left-front",
    "mixte-right-rear",
    "mixte-right-front",
    "cross-back",
    "cross-nose",
    "deck-rail-left",
    "deck-rail-right",
    "cargo-spine",
    "rack-back-support",
    "rack-diagonal",
    "rack-stay-left",
    "rack-stay-right",
    "heel",
    "head-riser",
    "bolster-back",
    "bolster-nose",
    "output-arm",
    "fork-arm",
    "steering-rod",
    "rod-tip",
];
const TANDEM: &[&str] = &[
    "captain-bb",
    "captain-seat",
    "stoker-seat",
    "timing-boom",
    "stoker-upper",
    "stoker-diagonal",
    "captain-beam",
    "captain-brace",
    "captain-down",
    "captain-low",
    "captain-top",
    "mixte-left-rear",
    "mixte-left-front",
    "mixte-drive-rear",
    "mixte-drive-front",
    // The older tandem variants' own topology.
    "longherone-destro",
    "longherone-sinistro",
    "traverso-basso",
    "montante-ramo",
    "trave-principale",
];

/// How the app answers for a family tube: its id and the language index.
pub type NameLookup = fn(&str, usize) -> Option<&'static str>;

use serde_json::Value;

#[cfg(all(
    target_family = "wasm",
    feature = "defer-template-files",
    not(feature = "shop-sheet-data")
))]
static HOST: std::sync::OnceLock<NameLookup> = std::sync::OnceLock::new();

/// Gives the web startup module its names. The other builds keep their table.
pub fn name_families_with(lookup: NameLookup) {
    #[cfg(all(
        target_family = "wasm",
        feature = "defer-template-files",
        not(feature = "shop-sheet-data")
    ))]
    let _ = HOST.set(lookup);
    let _ = lookup;
}

/// The ids of the table.
#[cfg(not(all(
    target_family = "wasm",
    feature = "defer-template-files",
    not(feature = "shop-sheet-data")
)))]
pub fn family_ids() -> impl Iterator<Item = &'static str> {
    NAMES.iter().map(|(id, _)| *id)
}

/// The mount or fitting `id` belongs to: the longest of `owners` it is, or
/// starts with. A part's id is `<owner>_<part>`.
pub fn fitting_owner<'a>(owners: impl IntoIterator<Item = &'a str>, id: &'a str) -> &'a str {
    owners
        .into_iter()
        .filter(|o| {
            id.strip_prefix(o)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
        })
        .max_by_key(|o| o.len())
        .unwrap_or(id)
}

/// How a fitted feature reads: the app's `attacco-<n>`, `guida-<n>` and vent
/// ids in words, a name the person typed as typed, and the part of it `id`
/// names (side, boss number, linked stop). `owner` is the saved record's id and
/// `tube` its host.
pub fn fitting_name(language: usize, owner: &str, tube: &str, id: &str) -> String {
    let numbered = |prefix: &str| {
        owner
            .strip_prefix(prefix)
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    // The vent and drain ids `venting.rs` makes, wherever the hole is drilled:
    // (kind, number, the tube the id names).
    let drilled = ["vent", "drain"].into_iter().find_map(|kind| {
        let rest = owner.strip_prefix(kind)?.strip_prefix('-')?;
        [tube, "bb_shell"]
            .into_iter()
            .chain(crate::venting::TUBES)
            .filter(|named| !named.is_empty())
            .find_map(|named| {
                let n = rest.strip_prefix(named.replace('_', "-").as_str())?;
                let n = n.strip_prefix('-').unwrap_or(n);
                n.bytes()
                    .all(|b| b.is_ascii_digit())
                    .then_some((kind, n, named))
            })
    });
    let mut name = if let Some(n) = numbered("attacco-") {
        word("@m3d.body.mount", language).replace("{n}", n)
    } else if let Some(n) = numbered("guida-") {
        format!("{} {n}", word("@features.type.guide", language))
    } else if let Some((kind, n, named)) = drilled {
        let key = if kind == "vent" {
            "@features.type.vent"
        } else {
            "@features.type.drain"
        };
        let mut name = format!("{} {n}", word(key, language))
            .trim_end()
            .to_owned();
        // Drilled away from the tube the id names: say which one it serves.
        if !tube.is_empty() && named != tube {
            let served = crate::hole_wrap::tube_name(language, &Default::default(), named);
            name = format!("{name} · {served}");
        }
        name
    } else {
        owner.to_owned()
    };
    let mut rest = id.strip_prefix(owner).unwrap_or("").trim_start_matches('_');
    for (side, key) in [("left", "@pair.left"), ("right", "@pair.right")] {
        if let Some(tail) = rest.strip_prefix(side) {
            name = format!("{name} · {}", word(key, language));
            rest = tail.trim_start_matches('_');
        }
    }
    if rest == "linked" {
        format!("{name} · {}", word("@features.type.stop", language))
    } else if let Some(n) = rest.strip_prefix("boss_") {
        let boss = word("@m3d.body.boss", language).replace("{n}", n);
        format!("{name} · {boss}")
    } else if rest.is_empty() {
        name
    } else {
        format!("{name} · {rest}")
    }
}

/// One of the app's words for a fitting, by its text key after `@`.
fn word(key: &str, language: usize) -> &'static str {
#[cfg(all(
    target_family = "wasm",
    feature = "defer-template-files",
    not(feature = "shop-sheet-data")
))]
    return HOST
        .get()
        .and_then(|lookup| lookup(key, language))
        .unwrap_or("");
#[cfg(not(all(
    target_family = "wasm",
    feature = "defer-template-files",
    not(feature = "shop-sheet-data")
)))]
    FITTING_WORDS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, words)| words[language])
}

/// The ids of the table above, for the test that compares it with the app's.
#[cfg(not(all(
    target_family = "wasm",
    feature = "defer-template-files",
    not(feature = "shop-sheet-data")
)))]
pub fn fitting_words() -> impl Iterator<Item = (&'static str, [&'static str; 6])> {
    FITTING_WORDS.iter().copied()
}

#[cfg(not(all(
    target_family = "wasm",
    feature = "defer-template-files",
    not(feature = "shop-sheet-data")
)))]
const FITTING_WORDS: &[(&str, [&str; 6])] = &[
    ("@m3d.body.mount", ["Attacco {n}", "Mount {n}", "Halterung {n}", "Anclaje {n}", "Fixation {n}", "Fixação {n}"]),
    ("@m3d.body.boss", ["boss {n}", "boss {n}", "Gewindeöse {n}", "casquillo {n}", "insert {n}", "inserto {n}"]),
    ("@features.type.guide", ["Guida cavo", "Cable guide", "Kabelführung", "Guía de cable", "Guide de câble", "Guia de cabo"]),
    ("@features.type.stop", ["Fermaguaina", "Cable stop", "Zuganschlag", "Tope de funda", "Arrêt de gaine", "Batente de bainha"]),
    ("@features.type.vent", ["Foro di sfiato", "Vent hole", "Entlüftungsbohrung", "Orificio de ventilación", "Trou d’évent", "Furo de ventilação"]),
    ("@features.type.drain", ["Foro di scarico", "Drain hole", "Ablaufbohrung", "Orificio de drenaje", "Trou de drainage", "Furo de drenagem"]),
    ("@pair.left", ["Sinistra", "Left", "Links", "Izquierda", "Gauche", "Esquerda"]),
    ("@pair.right", ["Destra", "Right", "Rechts", "Derecha", "Droite", "Direita"]),
];

/// The name of the family tube `id` in the language at `language`.
pub fn family_name(id: &str, language: usize) -> Option<&'static str> {
    let id = id.strip_prefix("extra_tube_").unwrap_or(id);
    #[cfg(all(
        target_family = "wasm",
        feature = "defer-template-files",
        not(feature = "shop-sheet-data")
    ))]
    return HOST.get().and_then(|lookup| lookup(id, language));
    #[cfg(not(all(
        target_family = "wasm",
        feature = "defer-template-files",
        not(feature = "shop-sheet-data")
    )))]
    NAMES
        .iter()
        .find(|(key, _)| *key == id)
        .map(|(_, names)| names[language])
}

/// The name of a tube the user added and did not name (`aggiuntivo-<n>`), as the
/// app's panels word it (`extraTube.name`).
pub fn numbered_name(id: &str, language: usize) -> Option<String> {
    let id = id.strip_prefix("extra_tube_").unwrap_or(id);
    let n = id
        .strip_prefix("aggiuntivo-")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))?;
    let words = [
        "Tubo aggiuntivo",
        "Extra tube",
        "Zusatzrohr",
        "Tubo adicional",
        "Tube supplémentaire",
        "Tubo adicional",
    ];
    Some(format!("{} {n}", words[language]))
}

#[cfg(not(all(
    target_family = "wasm",
    feature = "defer-template-files",
    not(feature = "shop-sheet-data")
)))]
const NAMES: &[(&str, [&str; 6])] = &[
    (
        "beam-brace",
        [
            "Puntone trave",
            "Beam brace",
            "Trägerstrebe",
            "Puntal de la viga",
            "Renfort de poutre",
            "Escora da viga",
        ],
    ),
    (
        "bolster-back",
        [
            "Rialzo posteriore pianale",
            "Rear deck bolster",
            "Hintere Ladeflächen-Stütze",
            "Apoyo trasero de plataforma",
            "Montant arrière du plateau",
            "Apoio traseiro da plataforma",
        ],
    ),
    (
        "bolster-nose",
        [
            "Rialzo anteriore pianale",
            "Front deck bolster",
            "Vordere Ladeflächen-Stütze",
            "Apoyo delantero de plataforma",
            "Montant avant du plateau",
            "Apoio dianteiro da plataforma",
        ],
    ),
    (
        "captain-bb",
        [
            "Movimento anteriore",
            "Captain BB",
            "Vorderes Tretlager",
            "Pedalier delantero",
            "Pédalier avant",
            "Movimento dianteiro",
        ],
    ),
    (
        "captain-beam",
        [
            "Trave anteriore",
            "Captain beam",
            "Kapitän-Träger",
            "Viga delantera",
            "Poutre avant",
            "Viga dianteira",
        ],
    ),
    (
        "captain-brace",
        [
            "Puntone anteriore",
            "Captain brace",
            "Vordere Strebe",
            "Puntal delantero",
            "Renfort avant",
            "Escora dianteira",
        ],
    ),
    (
        "captain-down",
        [
            "Obliquo anteriore",
            "Captain down tube",
            "Kapitän-Unterrohr",
            "Tubo diagonal delantero",
            "Tube diagonal avant",
            "Tubo diagonal dianteiro",
        ],
    ),
    (
        "captain-low",
        [
            "Traverso basso anteriore",
            "Captain low stay",
            "Vordere tiefe Strebe",
            "Travesaño bajo delantero",
            "Traverse basse avant",
            "Travessa baixa dianteira",
        ],
    ),
    (
        "captain-seat",
        [
            "Piantone anteriore",
            "Captain seat tube",
            "Kapitän-Sitzrohr",
            "Tubo de sillín delantero",
            "Tube de selle avant",
            "Tubo do selim dianteiro",
        ],
    ),
    (
        "captain-top",
        [
            "Orizzontale anteriore",
            "Captain top tube",
            "Kapitän-Oberrohr",
            "Tubo superior delantero",
            "Tube supérieur avant",
            "Tubo superior dianteiro",
        ],
    ),
    (
        "cargo-spine",
        [
            "Trave di carico",
            "Cargo spine",
            "Lastenträger",
            "Viga de carga",
            "Poutre de charge",
            "Viga de carga",
        ],
    ),
    (
        "cross-back",
        [
            "Traverso posteriore pianale",
            "Rear deck crossbar",
            "Hinterer Ladeflächen-Querträger",
            "Travesaño trasero de plataforma",
            "Traverse arrière du plateau",
            "Travessa traseira da plataforma",
        ],
    ),
    (
        "cross-nose",
        [
            "Traverso anteriore pianale",
            "Front deck crossbar",
            "Vorderer Ladeflächen-Querträger",
            "Travesaño delantero de plataforma",
            "Traverse avant du plateau",
            "Travessa dianteira da plataforma",
        ],
    ),
    (
        "deck-rail-left",
        [
            "Longherone sinistro pianale",
            "Left deck rail",
            "Linker Ladeflächen-Längsträger",
            "Larguero izquierdo de plataforma",
            "Longeron gauche du plateau",
            "Longarina esquerda da plataforma",
        ],
    ),
    (
        "deck-rail-right",
        [
            "Longherone destro pianale",
            "Right deck rail",
            "Rechter Ladeflächen-Längsträger",
            "Larguero derecho de plataforma",
            "Longeron droit du plateau",
            "Longarina direita da plataforma",
        ],
    ),
    (
        "fork-arm",
        [
            "Braccio forcella",
            "Fork steering arm",
            "Gabel-Lenkhebel",
            "Brazo de horquilla",
            "Bras de fourche",
            "Braço da forqueta",
        ],
    ),
    (
        "head-riser",
        [
            "Montante sterzo anteriore",
            "Front head riser",
            "Vordere Steuerrohr-Stütze",
            "Montante de dirección delantero",
            "Montant de direction avant",
            "Montante de direção dianteiro",
        ],
    ),
    (
        "heel",
        [
            "Raccordo inferiore trave",
            "Beam heel",
            "Trägerfuß",
            "Base de la viga",
            "Talon de poutre",
            "Base da viga",
        ],
    ),
    (
        "longherone-destro",
        [
            "Longherone destro",
            "Right mixte stay",
            "Rechte Mixte-Strebe",
            "Larguero derecho",
            "Hauban mixte droit",
            "Longarina direita",
        ],
    ),
    (
        "longherone-drive",
        [
            "Longherone destro",
            "Right mixte stay",
            "Rechte Mixte-Strebe",
            "Larguero derecho",
            "Hauban mixte droit",
            "Longarina direita",
        ],
    ),
    (
        "longherone-left",
        [
            "Longherone sinistro",
            "Left mixte stay",
            "Linke Mixte-Strebe",
            "Larguero izquierdo",
            "Hauban mixte gauche",
            "Longarina esquerda",
        ],
    ),
    (
        "longherone-sinistro",
        [
            "Longherone sinistro",
            "Left mixte stay",
            "Linke Mixte-Strebe",
            "Larguero izquierdo",
            "Hauban mixte gauche",
            "Longarina esquerda",
        ],
    ),
    (
        "longtail-brace-drive",
        [
            "Puntone destro coda",
            "Right tail brace",
            "Rechte Heckstrebe",
            "Puntal derecho de cola",
            "Renfort droit de queue",
            "Escora direita da cauda",
        ],
    ),
    (
        "longtail-brace-left",
        [
            "Puntone sinistro coda",
            "Left tail brace",
            "Linke Heckstrebe",
            "Puntal izquierdo de cola",
            "Renfort gauche de queue",
            "Escora esquerda da cauda",
        ],
    ),
    (
        "longtail-cross-back",
        [
            "Traverso posteriore coda",
            "Rear tail crossbar",
            "Hinterer Heck-Querträger",
            "Travesaño trasero de cola",
            "Traverse arrière de queue",
            "Travessa traseira da cauda",
        ],
    ),
    (
        "longtail-cross-front",
        [
            "Traverso anteriore coda",
            "Front tail crossbar",
            "Vorderer Heck-Querträger",
            "Travesaño delantero de cola",
            "Traverse avant de queue",
            "Travessa dianteira da cauda",
        ],
    ),
    (
        "longtail-rail-drive",
        [
            "Longherone destro coda",
            "Right tail rail",
            "Rechter Heck-Längsträger",
            "Larguero derecho de cola",
            "Longeron droit de queue",
            "Longarina direita da cauda",
        ],
    ),
    (
        "longtail-rail-left",
        [
            "Longherone sinistro coda",
            "Left tail rail",
            "Linker Heck-Längsträger",
            "Larguero izquierdo de cola",
            "Longeron gauche de queue",
            "Longarina esquerda da cauda",
        ],
    ),
    (
        "mixte-drive-front",
        [
            "Longherone destro anteriore",
            "Right front mixte stay",
            "Rechte vordere Mixte-Strebe",
            "Larguero derecho delantero",
            "Hauban mixte droit avant",
            "Longarina direita dianteira",
        ],
    ),
    (
        "mixte-drive-rear",
        [
            "Longherone destro posteriore",
            "Right rear mixte stay",
            "Rechte hintere Mixte-Strebe",
            "Larguero derecho trasero",
            "Hauban mixte droit arrière",
            "Longarina direita traseira",
        ],
    ),
    (
        "mixte-left-front",
        [
            "Longherone sinistro anteriore",
            "Left front mixte stay",
            "Linke vordere Mixte-Strebe",
            "Larguero izquierdo delantero",
            "Hauban mixte gauche avant",
            "Longarina esquerda dianteira",
        ],
    ),
    (
        "mixte-left-rear",
        [
            "Longherone sinistro posteriore",
            "Left rear mixte stay",
            "Linke hintere Mixte-Strebe",
            "Larguero izquierdo trasero",
            "Hauban mixte gauche arrière",
            "Longarina esquerda traseira",
        ],
    ),
    (
        "mixte-right-front",
        [
            "Longherone destro anteriore",
            "Right front mixte stay",
            "Rechte vordere Mixte-Strebe",
            "Larguero derecho delantero",
            "Hauban mixte droit avant",
            "Longarina direita dianteira",
        ],
    ),
    (
        "mixte-right-rear",
        [
            "Longherone destro posteriore",
            "Right rear mixte stay",
            "Rechte hintere Mixte-Strebe",
            "Larguero derecho trasero",
            "Hauban mixte droit arrière",
            "Longarina direita traseira",
        ],
    ),
    (
        "montante-ramo",
        [
            "Montante ramo",
            "Branch strut",
            "Zweigstrebe",
            "Montante de rama",
            "Montant de branche",
            "Montante do ramo",
        ],
    ),
    (
        "output-arm",
        [
            "Braccio di sterzo",
            "Steering arm",
            "Lenkhebel",
            "Brazo de dirección",
            "Bras de direction",
            "Braço de direção",
        ],
    ),
    (
        "rack-back-support",
        [
            "Supporto posteriore pianale",
            "Rear rack support",
            "Hintere Trägerstütze",
            "Soporte trasero de plataforma",
            "Support arrière du plateau",
            "Suporte traseiro da plataforma",
        ],
    ),
    (
        "rack-diagonal",
        [
            "Diagonale pianale",
            "Rack diagonal",
            "Trägerdiagonale",
            "Diagonal de plataforma",
            "Diagonale du plateau",
            "Diagonal da plataforma",
        ],
    ),
    (
        "rack-stay-left",
        [
            "Tirante sinistro pianale",
            "Left rack stay",
            "Linke Trägerstrebe",
            "Tirante izquierdo de plataforma",
            "Hauban gauche du plateau",
            "Escora esquerda da plataforma",
        ],
    ),
    (
        "rack-stay-right",
        [
            "Tirante destro pianale",
            "Right rack stay",
            "Rechte Trägerstrebe",
            "Tirante derecho de plataforma",
            "Hauban droit du plateau",
            "Escora direita da plataforma",
        ],
    ),
    (
        "rider-beam",
        [
            "Trave posteriore",
            "Rider beam",
            "Hinterbau-Träger",
            "Viga trasera",
            "Poutre arrière",
            "Viga traseira",
        ],
    ),
    (
        "rider-lower",
        [
            "Obliquo posteriore",
            "Rider down tube",
            "Hinterbau-Unterrohr",
            "Tubo diagonal trasero",
            "Tube diagonal arrière",
            "Tubo diagonal traseiro",
        ],
    ),
    (
        "rider-upper",
        [
            "Orizzontale posteriore",
            "Rider top tube",
            "Hinterbau-Oberrohr",
            "Tubo superior trasero",
            "Tube supérieur arrière",
            "Tubo superior traseiro",
        ],
    ),
    (
        "rod-tip",
        [
            "Terminale asta di sterzo",
            "Steering rod tip",
            "Lenkstangen-Endstück",
            "Extremo de barra de dirección",
            "Embout de biellette de direction",
            "Ponta da barra de direção",
        ],
    ),
    (
        "steering-column",
        [
            "Colonna sterzo",
            "Steering column",
            "Lenksäule",
            "Columna de dirección",
            "Colonne de direction",
            "Coluna de direção",
        ],
    ),
    (
        "steering-rod",
        [
            "Asta di sterzo",
            "Steering rod",
            "Lenkstange",
            "Barra de dirección",
            "Biellette de direction",
            "Barra de direção",
        ],
    ),
    (
        "step-through-bridge",
        [
            "Ponticello step-through",
            "Step-through bridge",
            "Tiefeinstieg-Steg",
            "Puente de cuadro abierto",
            "Pontet de cadre ouvert",
            "Ponte de quadro aberto",
        ],
    ),
    (
        "stoker-diagonal",
        [
            "Diagonale interna",
            "Rear diagonal tube",
            "Diagonalrohr",
            "Tubo diagonal interior",
            "Tube diagonal intérieur",
            "Tubo diagonal interior",
        ],
    ),
    (
        "stoker-seat",
        [
            "Piantone posteriore",
            "Stoker seat tube",
            "Stoker-Sitzrohr",
            "Tubo de sillín trasero",
            "Tube de selle arrière",
            "Tubo do selim traseiro",
        ],
    ),
    (
        "stoker-upper",
        [
            "Orizzontale posteriore",
            "Stoker top tube",
            "Stoker-Oberrohr",
            "Tubo superior trasero",
            "Tube supérieur arrière",
            "Tubo superior traseiro",
        ],
    ),
    (
        "timing-boom",
        [
            "Tubo di sincronizzazione",
            "Timing boom",
            "Synchronrohr",
            "Tubo de sincronización",
            "Tube de synchronisation",
            "Tubo de sincronização",
        ],
    ),
    (
        "trave-principale",
        [
            "Trave principale",
            "Main beam",
            "Hauptträger",
            "Viga principal",
            "Poutre principale",
            "Viga principal",
        ],
    ),
    (
        "traverso-basso",
        [
            "Traverso basso",
            "Low crossbar",
            "Tiefe Querstrebe",
            "Travesaño bajo",
            "Traverse basse",
            "Travessa baixa",
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn frame(topology: Value) -> Value {
        json!({ "topology": topology })
    }

    #[test]
    fn a_family_name_is_only_for_a_tube_the_family_made() {
        let tubes = |ids: &[&str]| ids.iter().map(|id| json!({"id":id})).collect::<Vec<_>>();
        let own = frame(json!({"extra_tubes": tubes(&["longtail-rail-left", "captain-seat"])}));
        let none = FamilyTubes::of(&own, &Value::Null);
        assert!(!none.made("longtail-rail-left") && !none.made("extra_tube_captain-seat"));
        let mut tail = own.clone();
        tail["longtail"] = json!({});
        let tail = FamilyTubes::of(&tail, &Value::Null);
        assert!(tail.made("extra_tube_longtail-rail-left") && !tail.made("captain-seat"));
        let tandem = FamilyTubes::of(&own, &json!({"family":"tandem"}));
        assert!(tandem.made("captain-seat") && !tandem.made("longtail-rail-left"));
        // A file without a marker: the mixte preset's own pair, and only it.
        let mixte = FamilyTubes::of(
            &frame(json!({"omit_top_tube":true,"extra_tubes":
                tubes(&["longherone-destro", "longherone-sinistro", "longherone-left"])})),
            &Value::Null,
        );
        assert!(mixte.made("longherone-sinistro") && !mixte.made("longherone-left"));
    }

    #[test]
    fn two_tubes_with_one_name_both_carry_their_id() {
        let both = frame(json!({"extra_tubes":[{"id":"a-1"},{"id":"a-2"},{"id":"b"}]}));
        let tubes = FamilyTubes::of(&both, &Value::Null);
        let name = |id: &str| if id.starts_with('a') { "Stay".to_owned() } else { id.to_owned() };
        assert_eq!(tubes.distinct("extra_tube_a-1", name), "Stay (a-1)");
        assert_eq!(tubes.distinct("a-2", name), "Stay (a-2)");
        assert_eq!(tubes.distinct("b", name), "b");
    }

    #[test]
    fn a_fitting_reads_by_its_mount_and_part() {
        let cases = [
            (("attacco-1", "seat_tube", "attacco-1_boss_1"), "Halterung 1 · Gewindeöse 1"),
            (("attacco-1", "down_tube", "attacco-1_right"), "Halterung 1 · Rechts"),
            (("attacco-1", "down_tube", "attacco-1_right_linked"), "Halterung 1 · Rechts · Zuganschlag"),
            (("guida-2", "top_tube", "guida-2"), "Kabelführung 2"),
            (("vent-top-tube-2", "top_tube", "vent-top-tube-2"), "Entlüftungsbohrung 2"),
            (
                ("vent-down-tube", "bb_shell", "vent-down-tube"),
                "Entlüftungsbohrung · Unterrohr",
            ),
            (("drain-bb-shell", "bb_shell", "drain-bb-shell"), "Ablaufbohrung"),
            // Typed by the person: as typed, its parts still in words.
            (("my_left", "top_tube", "my_left_boss_2"), "my_left · Gewindeöse 2"),
            (("vent-hole", "top_tube", "vent-hole"), "vent-hole"),
        ];
        for ((owner, tube, id), expected) in cases {
            assert_eq!(fitting_name(2, owner, tube, id), expected, "{id}");
        }
        assert_eq!(fitting_owner(["my", "my_left"], "my_left_boss_1"), "my_left");
        assert_eq!(fitting_owner(["my"], "mystery"), "mystery");
    }
}
