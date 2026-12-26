//! The names of the tubes the frame families add, for the printed templates and
//! shop sheets. The words are the app's (`shop.memberLabels`), in the order
//! it, en, de, es, fr, pt. An id that is not here was typed by the user.
//!
//! The app's web startup module already has these words in its language file, so
//! its build of the core asks the app instead of holding a second copy.

/// How the app answers for a family tube: its id and the language index.
pub type NameLookup = fn(&str, usize) -> Option<&'static str>;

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
