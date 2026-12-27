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

    /// Whether `id` is a nominal joint a family placed. A tube of the same id
    /// is the person's own: the two are different records.
    pub fn joint(&self, id: &str) -> bool {
        let of = |prefixes: &[&str]| prefixes.iter().any(|p| id.starts_with(p));
        JOINTS.contains(&id)
            && ((self.longtail && of(&["longtail-"]))
                || (self.cargo
                    && (of(&["deck-", "column-", "beam-", "steering-", "fork-", "rod-"])
                        || matches!(id, "mixte-left" | "mixte-right")))
                || (self.tandem
                    && (of(&["captain-"]) || matches!(id, "mixte-left" | "mixte-drive"))))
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
        (self.longtail && LONGTAIL.contains(&id))
            || (self.cargo && CARGO.contains(&id))
            || (self.tandem && TANDEM.contains(&id))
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

/// What a fitted name is for. The caller knows which record it holds and says
/// so; nothing here guesses the kind from the id's text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Named<'a> {
    /// An accessory mount: the app makes `attacco-<n>`.
    Mount(&'a str),
    /// A cable guide, port or stop: the app makes `guida-<n>`, the venting
    /// proposals `vent-<tube>[-<n>]` and `drain-<tube>[-<n>]`.
    Guide {
        id: &'a str,
        kind: &'a str,
        fitting: &'a str,
        tube: &'a str,
    },
    /// A cable route: the app makes `percorso-<n>`.
    Route(&'a str),
    /// The seat slot's own parts, with ids of the core's.
    SeatSlot(&'a str),
}

/// The `<n>` of a generator: decimal, from 1, with no leading zero.
pub fn generated_number<'a>(id: &'a str, prefix: &str) -> Option<&'a str> {
    id.strip_prefix(prefix).filter(|n| {
        !n.is_empty() && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit())
    })
}

/// How a record reads: a generated id in words, anything else as typed.
pub fn record_name(language: usize, named: Named) -> String {
    // The word for the kind, and the number after it ("" for a part with none).
    let (id, key, n) = match named {
        Named::Mount(id) => (id, "@m3d.body.mount", generated_number(id, "attacco-")),
        Named::Route(id) => (id, "@cables.route.title", generated_number(id, "percorso-")),
        // The app's `guida-<n>` reads as what it is: a vent or a drain, else
        // the kind of fitting, in the routing list's word.
        Named::Guide {
            id,
            kind,
            fitting,
            tube,
        } => match generated_number(id, "guida-") {
            None => {
                return drilled(language, id, fitting, tube).unwrap_or_else(|| id.to_owned())
            }
            n => {
                let key = match (fitting, kind) {
                    ("vent", _) => "@features.type.vent",
                    ("drain", _) => "@features.type.drain",
                    (_, "clip") => "@cables.kind.clip",
                    (_, "port") => "@cables.kind.port",
                    (_, "stop") => "@cables.kind.stop",
                    _ => "@cables.kind.guide",
                };
                (id, key, n)
            }
        },
        Named::SeatSlot(id) => match id {
            "seat_slot" => (id, "@features.type.slot", Some("")),
            "seat_slot_relief" => (id, "@features.type.relief", Some("")),
            "seat_collar" => (id, "@m3d.body.collar", Some("")),
            _ => (id, "@m3d.body.binder", generated_number(id, "seat_binder_")),
        },
    };
    n.map_or_else(|| id.to_owned(), |n| numbered(language, key, n))
}

/// A word and its number; the mount's text key already holds the place for it.
fn numbered(language: usize, key: &str, n: &str) -> String {
    let word = word(key, language);
    let word = word.strip_suffix(" {n}").unwrap_or(word);
    if n.is_empty() {
        word.to_owned()
    } else {
        format!("{word} {n}")
    }
}

/// `venting.rs`'s own ids for a vent or drain fitting: the tube it was
/// proposed for, hyphenated, then `-<n>` from the second one.
fn drilled(language: usize, id: &str, fitting: &str, tube: &str) -> Option<String> {
    let (prefix, key) = match fitting {
        "vent" => ("vent-", "@features.type.vent"),
        "drain" => ("drain-", "@features.type.drain"),
        _ => return None,
    };
    let rest = id.strip_prefix(prefix)?;
    // The id keeps the tube it was proposed for after the record moves, so
    // only its number is read: `told_apart` adds the tube the record is on.
    let n = [tube, "bb_shell"]
        .into_iter()
        .chain(crate::venting::TUBES)
        .filter(|named| !named.is_empty())
        .find_map(|named| {
            let tail = rest.strip_prefix(named.replace('_', "-").as_str())?;
            if tail.is_empty() {
                Some(tail)
            } else {
                generated_number(tail, "-")
            }
        })?;
    Some(numbered(language, key, n))
}

/// The words of a part, by its token in the part's id.
const PARTS: &[(&str, &str)] = &[
    ("right", "@pair.right"),
    ("left", "@pair.left"),
    ("linked", "@features.type.stop"),
    ("boss", "@features.type.boss"),
    ("cage", "@attachment.cage"),
    ("rail", "@m3d.body.rail"),
    ("bottle", "@m3d.body.bottle"),
    ("adapter", "@m3d.body.adapter"),
    ("base", "@run.base"),
    ("clip", "@features.type.clip"),
    ("sleeve", "@m3d.body.sleeve"),
    ("stop", "@features.type.stop"),
];

/// A part of a record, by what follows the record's id in the part's: a
/// mount's `_boss_2`, `_cage_1`, `_right`, `_left_linked_1_stop`, a guide's
/// `_1_clip` or `_base`. `None` when it is none of these.
pub fn part_name(language: usize, named: Named, suffix: &str) -> Option<String> {
    let mut name = record_name(language, named);
    if suffix.is_empty() {
        return Some(name);
    }
    let mut tokens = suffix.strip_prefix('_')?.split('_');
    while let Some(mut token) = tokens.next() {
        // A channel's number comes before its part, a boss's or a cage's after.
        let mut n = "";
        if generated_number(token, "").is_some() {
            (n, token) = (token, tokens.next()?);
        } else if matches!(token, "boss" | "cage") {
            n = tokens.next().filter(|n| generated_number(n, "").is_some())?;
        }
        let key = PARTS.iter().find(|(part, _)| *part == token)?.1;
        name = format!("{name} · {}", numbered(language, key, n));
    }
    Some(name)
}

/// A saved or resolved cable guide record.
pub fn guide_named(language: usize, guide: &Value) -> String {
    let text = |key: &str| guide[key].as_str().unwrap_or_default();
    record_name(
        language,
        Named::Guide {
            id: text("id"),
            kind: text("kind"),
            fitting: text("fitting"),
            tube: text("tube"),
        },
    )
}

/// The names of one list, each row `[name, tube, end of the tube, id]`: a name
/// that repeats says its tube, then the end if that tells them apart, then the
/// id if nothing else does.
pub fn told_apart(rows: &[[&str; 4]]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let like = |n: usize| rows.iter().filter(|other| other[..n] == row[..n]).count();
            let [name, tube, end, id] = *row;
            let mut text = name.to_owned();
            if like(1) < 2 {
                return text;
            }
            if !tube.is_empty() {
                text = format!("{text} · {tube}");
            }
            if like(2) > 1 && like(3) < like(2) && !end.is_empty() {
                text = format!("{text} · {end}");
            }
            if like(3) > 1 {
                text = format!("{text} ({id})");
            }
            text
        })
        .collect()
}

/// The end of the tube a guide is placed from, in words ("" for a joint).
pub fn guide_end(language: usize, guide: &Value) -> &'static str {
    // A saved guide names its reference; a solved one reports it as `{"kind": ..}`.
    let reference = &guide["placement"]["reference"];
    match reference.as_str().or_else(|| reference["kind"].as_str()) {
        Some("start") => word("@features.ref.start", language),
        Some("end") => word("@features.ref.end", language),
        _ => "",
    }
}

/// Each guide of a list by a name no other has: `(id, name)`. With `prefixed`
/// every name starts with its tube, as the tree writes it.
pub fn guide_names(
    language: usize,
    tubes: &FamilyTubes,
    guides: &Value,
    prefixed: bool,
) -> Vec<(String, String)> {
    let guides: Vec<&Value> = guides.as_array().into_iter().flatten().collect();
    let parts: Vec<(String, String)> = guides
        .iter()
        .map(|guide| {
            let tube = guide["tube"].as_str().unwrap_or_default();
            let host = crate::hole_wrap::tube_name(language, tubes, tube);
            let name = guide_named(language, guide);
            if prefixed {
                (format!("{host} · {name}"), String::new())
            } else {
                (name, host)
            }
        })
        .collect();
    let id = |guide: &&Value| guide["id"].as_str().unwrap_or_default().to_owned();
    let ids: Vec<String> = guides.iter().map(id).collect();
    let rows: Vec<[&str; 4]> = parts
        .iter()
        .zip(&guides)
        .zip(&ids)
        .map(|(((name, host), guide), id)| {
            [name.as_str(), host.as_str(), guide_end(language, guide), id.as_str()]
        })
        .collect();
    ids.iter().cloned().zip(told_apart(&rows)).collect()
}

/// The fitting a cable route or a shifter pair points at: one of `guides`, or
/// the stop a mount's `<mount>_<side>_linked` pair brings with it.
pub fn linked_name(language: usize, guides: &Value, id: &str) -> String {
    let records = guides.as_array().into_iter().flatten();
    if let Some(guide) = records.into_iter().find(|g| g["id"] == id) {
        return guide_named(language, guide);
    }
    ["_right_linked", "_left_linked"]
        .into_iter()
        .find_map(|suffix| {
            let mount = id.strip_suffix(suffix)?;
            part_name(language, Named::Mount(mount), suffix)
        })
        .unwrap_or_else(|| id.to_owned())
}

/// A row of the drill list (a boss, a port, the seat slot or a brazing mark),
/// by the record that made it.
pub fn row_name(language: usize, row: &Value) -> String {
    let text = |key: &str| row[key].as_str().unwrap_or_default();
    let id = text("id");
    let owner = row["feature"].as_str().unwrap_or(id);
    let suffix = id.strip_prefix(owner).unwrap_or("");
    match text("kind") {
        "slot" | "relief" => record_name(language, Named::SeatSlot(id)),
        "port" => {
            let tube = row["host"].as_str().or(row["tube"].as_str());
            record_name(
                language,
                Named::Guide {
                    id: owner,
                    kind: "port",
                    fitting: text("fitting"),
                    tube: tube.unwrap_or_default(),
                },
            )
        }
        _ => part_name(language, Named::Mount(owner), suffix).unwrap_or_else(|| id.to_owned()),
    }
}

/// Gives each drill row the end of the tube its guide is placed from, for
/// [`row_names`].
pub fn with_ends(rows: &mut [Value], solved: &Value) {
    let guides = solved["cables"]["guides"].as_array().into_iter().flatten();
    for guide in guides {
        for row in rows.iter_mut().filter(|row| row["feature"] == guide["id"]) {
            row["placement"] = guide["placement"].clone();
        }
    }
}

/// The holes of a drill table or a wrap, each by a name no other record's hole
/// on the same tube has, told apart as the app's lists are.
pub fn row_names(language: usize, rows: &[&Value]) -> Vec<String> {
    let names: Vec<String> = rows.iter().map(|row| row_name(language, row)).collect();
    rows.iter()
        .zip(&names)
        .map(|(row, name)| {
            let feature = |row: &Value| row["feature"].as_str().or(row["id"].as_str()).unwrap_or_default().to_owned();
            // The row itself first, then one row of each other record that reads the same.
            let mut alike: Vec<(String, &Value)> = vec![(feature(row), row)];
            for (other, its) in rows.iter().zip(&names) {
                let id = feature(other);
                if its == name && other["host"] == row["host"] && alike.iter().all(|(seen, _)| *seen != id) {
                    alike.push((id, other));
                }
            }
            let parts: Vec<[&str; 4]> = alike
                .iter()
                .map(|(id, row)| [name.as_str(), "", guide_end(language, row), id.as_str()])
                .collect();
            told_apart(&parts).swap_remove(0)
        })
        .collect()
}

/// `name`, with the id in brackets when another record of the same list or
/// sheet reads the same. `others` are the names of all the records, this one
/// included.
pub fn unique(name: String, id: &str, others: &[String]) -> String {
    if others.iter().filter(|other| **other == name).count() > 1 {
        format!("{name} ({id})")
    } else {
        name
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
    ("@m3d.body.collar", ["Collare sella", "Seat collar", "Sattelklemme", "Abrazadera de sillín", "Collier de selle", "Abraçadeira de selim"]),
    ("@m3d.body.binder", ["Boccola di serraggio", "Binder boss", "Klemmbuchse", "Casquillo de apriete", "Bossage de serrage", "Bucha de aperto"]),
    ("@cables.route.title", ["Percorso cavo", "Cable route", "Zugverlauf", "Recorrido de cable", "Parcours de câble", "Percurso do cabo"]),
    ("@cables.kind.clip", ["Clip aperta", "Open clip", "Offener Clip", "Clip abierto", "Clip ouvert", "Clipe aberto"]),
    ("@cables.kind.guide", ["Guida esterna", "External guide", "Außenliegende Führung", "Guía externa", "Guide externe", "Guia exterior"]),
    ("@cables.kind.port", ["Asola interna", "Internal port", "Öffnung für interne Führung", "Entrada interna", "Entrée interne", "Passagem interna"]),
    ("@cables.kind.stop", ["Fermaguaina", "Housing stop", "Außenhüllenanschlag", "Tope de funda", "Butée de gaine", "Batente da bainha"]),
    ("@features.ref.start", ["Inizio del tubo", "Tube start", "Rohranfang", "Inicio del tubo", "Début du tube", "Início do tubo"]),
    ("@features.ref.end", ["Fine del tubo", "Tube end", "Rohrende", "Final del tubo", "Fin du tube", "Fim do tubo"]),
    ("@features.type.boss", ["Boccola","Boss", "Gewindebuchse", "Inserto roscado", "Insert fileté", "Insert roscado"]),
    ("@features.type.slot", ["Taglio del piantone", "Seat slot", "Sitzrohrschlitz", "Ranura del tubo del sillín", "Fente du tube de selle", "Ranhura do tubo do selim"]),
    ("@features.type.relief", ["Foro di scarico tensioni", "Relief hole", "Entlastungsbohrung", "Agujero de alivio", "Trou de décharge", "Furo de alívio"]),
    ("@features.type.guide", ["Guida cavo", "Cable guide", "Kabelführung", "Guía de cable", "Guide de câble", "Guia de cabo"]),
    ("@features.type.clip", ["Clip", "Clip", "Clip", "Clip", "Clip", "Clip"]),
    ("@attachment.cage", ["Gabbia", "Cage", "Flaschenhalter", "Portabidón", "Porte-bidon", "Suporte de bidão"]),
    ("@m3d.body.rail", ["piastrina", "rail", "Schiene", "raíl", "rail", "calha"]),
    ("@m3d.body.bottle", ["borraccia", "bottle", "Trinkflasche", "bidón", "bidon", "garrafa"]),
    ("@m3d.body.adapter", ["adattatore", "adapter", "Adapter", "adaptador", "adaptateur", "adaptador"]),
    ("@m3d.body.sleeve", ["Manicotto", "Sleeve", "Hülse", "Manguito", "Manchon", "Manga"]),
    ("@run.base", ["Base", "Base", "Basis", "Base", "Base", "Base"]),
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

    #[test]
    fn a_solved_guide_says_its_end_as_the_saved_one_does() {
        for reference in [json!("end"), json!({"kind":"end"})] {
            assert_eq!(super::guide_end(1, &json!({"placement":{"reference":reference}})), "Tube end");
        }
    }

    /// R14-03: two vents on one tube never read the same on a table or a wrap.
    #[test]
    fn two_holes_on_one_tube_are_told_apart() {
        let row = |id: &str, end: &str| {
            json!({"id":id,"feature":id,"kind":"port","fitting":"vent","host":"top_tube","placement":{"reference":{"kind":end}}})
        };
        let (a, b, c) = (row("vent-top-tube", "end"), row("vent-down-tube", "start"), row("vent-head-tube", "start"));
        for language in 0..6 {
            let two = super::row_names(language, &[&a, &b]);
            assert!(two[0] != two[1] && !two.iter().any(|n| n.contains("vent-")), "{two:?}");
            let three = super::row_names(language, &[&a, &b, &c]);
            assert_eq!(three.iter().collect::<std::collections::BTreeSet<_>>().len(), 3, "{three:?}");
        }
    }

    /// R13-03: a vent moved to another tube keeps its id, never that tube's name.
    #[test]
    fn a_moved_vent_never_names_the_tube_it_left() {
        let guides = json!([{"id":"vent-down-tube","kind":"guide","fitting":"vent","tube":"top_tube"}]);
        let tubes = FamilyTubes::default();
        for language in 0..6 {
            let left = crate::hole_wrap::tube_name(language, &tubes, "down_tube");
            for prefixed in [false, true] {
                let (_, name) = guide_names(language, &tubes, &guides, prefixed).remove(0);
                assert!(!name.contains(&left), "{language}: {name}");
            }
        }
    }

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
    fn a_fitting_reads_by_the_kind_its_caller_names() {
        let guide = |id, fitting, tube| Named::Guide {
            id,
            kind: "guide",
            fitting,
            tube,
        };
        let cases = [
            (Named::Mount("attacco-1"), "_boss_1", "Halterung 1 · Gewindebuchse 1"),
            (Named::Mount("attacco-1"), "_right_linked", "Halterung 1 · Rechts · Zuganschlag"),
            (guide("attacco-1", "cable", "top_tube"), "", "attacco-1"),
            (Named::Mount("guida-1"), "", "guida-1"),
            (guide("guida-2", "cable", "top_tube"), "", "Außenliegende Führung 2"),
            (guide("guida-3", "vent", "down_tube"), "", "Entlüftungsbohrung 3"),
            (guide("vent-top-tube-2", "vent", "top_tube"), "", "Entlüftungsbohrung 2"),
            (guide("vent-top-tube-2", "cable", "top_tube"), "", "vent-top-tube-2"),
            (guide("vent-top-tube2", "vent", "top_tube"), "", "vent-top-tube2"),
            (guide("vent-down-tube", "vent", "bb_shell"), "", "Entlüftungsbohrung"),
            (Named::Route("percorso-2"), "", "Zugverlauf 2"),
            (Named::Route("percorso-rear-brake"), "", "percorso-rear-brake"),
            (Named::Mount("my_left"), "_boss_2", "my_left · Gewindebuchse 2"),
            (Named::SeatSlot("seat_slot_relief"), "", "Entlastungsbohrung"),
        ];
        for (named, suffix, expected) in cases {
            assert_eq!(part_name(2, named, suffix).as_deref(), Some(expected), "{named:?}{suffix}");
        }
        assert_eq!(unique("A".into(), "x", &["A".into(), "A".into()]), "A (x)");
    }
}
