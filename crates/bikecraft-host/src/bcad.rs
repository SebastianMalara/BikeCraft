//! BikeCAD `.bcad` import: a Java properties XML file read as data, its supported
//! frame controls applied over a BikeCraft preset. Port of `src/bikecraft/bcad.py`
//! and `static_demo/host-imports.js` (`importBcad`), with the same checks, the same
//! Italian messages (Studio maps them to its `import.error.*` and
//! `import.warning.*` texts) and the same document and report.

use std::collections::{BTreeSet, HashMap};

use bikecraft_core::Resources;
use serde_json::{json, Map, Value};

use crate::{json::sha256_hex, run, HostError};

/// Largest `.bcad` text accepted (UTF-8 bytes).
pub const MAX_BYTES: usize = 500_000;
const FRONT_STYLE: &str = "Top tube front center measure style";
const JAVA_DTD_URL: &str = "http://java.sun.com/dtd/properties.dtd";
const HEAD_TUBE: &str = "Head tube length textfield";
const STACK_WARNING: &str = "Lo stack non si può ricavare da questo file: si usa quello del preset, controllalo.";
const FRONT_CENTRE_WARNING: &str = "L’avancentro del file è misurato in linea retta e qui non si può convertire in orizzontale: controlla Reach e avancentro.";
const FRONT_PAIR_WARNING: &str = "La coppia di quote anteriori è incompleta o non supportata. Si usano reach e stack del preset.";
const SAG_WARNING: &str = "Forcella ammortizzata: lunghezza presa dal file, senza togliere il sag.";
const FORK_WARNING: &str = "Forcella, serie sterzo o tubo sterzo del file non sono stati letti del tutto. Si usano i valori del preset: controllali.";

/// Studio's message key for each import error and warning text.
pub const MESSAGE_KEYS: &[(&str, &str)] = &[
    ("Il file BCAD supera 500 kB.", "import.error.bcadSize"),
    ("Il file BCAD deve essere codificato in UTF-8.", "import.error.encoding"),
    ("File BCAD XML non valido.", "import.error.xml"),
    ("Seleziona un file BCAD di testo.", "import.error.select"),
    ("Il file BCAD deve avere una dimensione fra 1 byte e 500 kB.", "import.error.bounds"),
    ("Dichiarazione XML BCAD non supportata.", "import.error.declaration"),
    ("Il file BCAD deve contenere proprietà Java XML.", "import.error.properties"),
    ("Proprietà XML BCAD non valida.", "import.error.property"),
    ("Il file BCAD contiene proprietà vuote o duplicate.", "import.error.duplicates"),
    ("Il file BCAD non contiene quote telaio riconosciute.", "import.error.noGeometry"),
    ("La modalità del carro nel file non è convertita. Si usa la lunghezza del preset.", "import.warning.rear"),
    (
        "La quota del piantone indica la sommità fisica. Il risalto sopra il giunto viene dal preset BikeCraft.",
        "import.warning.joint",
    ),
    ("La quota del piantone nel file non è centro–sommità. Si usa la lunghezza del preset.", "import.warning.seatLength"),
    (
        "L’angolo del piantone resta quello del preset. Il file può riferirlo al reggisella anziché alla corda.",
        "import.warning.seatAngle",
    ),
    ("Il diametro esterno delle ruote viene dal file. Il diametro del cerchio viene dal preset.", "import.warning.wheels"),
    (FRONT_PAIR_WARNING, "import.warning.front"),
    ("La modalità del movimento centrale nel file non è convertita. Si usa il BB drop del preset.", "import.warning.bb"),
    ("Tubi sagomati, componenti e dettagli grafici del file restano fuori da questa importazione.", "import.warning.outside"),
    ("Alcune quote vengono ricalcolate dalle modalità importate usando il preset.", "import.warning.derived"),
    (SAG_WARNING, "import.warning.sag"),
    (FORK_WARNING, "import.warning.fork"),
    (FRONT_CENTRE_WARNING, "import.warning.frontCenter"),
    (STACK_WARNING, "import.warning.stack"),
];

/// Studio's message key for a host text, if it has one.
pub fn message_key(text: &str) -> Option<&'static str> {
    MESSAGE_KEYS
        .iter()
        .find(|(t, _)| *t == text)
        .map(|(_, k)| *k)
}

fn fail(message: &str) -> HostError {
    HostError::new(
        message_key(message).unwrap_or("import.unknownError"),
        message,
    )
}

/// Decode the bytes of a `.bcad` file as Studio does (UTF-8, fatal, the byte-order
/// mark kept so the digest covers the whole file).
pub fn decode(bytes: &[u8]) -> Result<String, HostError> {
    if bytes.len() > MAX_BYTES {
        return Err(fail("Il file BCAD supera 500 kB."));
    }
    String::from_utf8(bytes.to_vec())
        .map_err(|_| fail("Il file BCAD deve essere codificato in UTF-8."))
}

/// The properties of a `.bcad` text (in file order) and the SHA-256 of its UTF-8 bytes.
pub fn read_properties(text: &str) -> Result<(Vec<(String, String)>, String), HostError> {
    if text.is_empty() || text.len() > MAX_BYTES {
        return Err(fail(
            "Il file BCAD deve avere una dimensione fra 1 byte e 500 kB.",
        ));
    }
    let digest = sha256_hex(text.as_bytes());
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if let Some(encoding) = xml_declared_encoding(text) {
        if !matches!(encoding.to_ascii_lowercase().as_str(), "utf-8" | "utf8") {
            return Err(fail("Il file BCAD deve essere codificato in UTF-8."));
        }
    }
    let without_dtd = remove_java_dtd(text);
    if forbidden_declaration(&without_dtd) || text.contains('\0') {
        return Err(fail("Dichiarazione XML BCAD non supportata."));
    }
    let doc =
        roxmltree::Document::parse(&without_dtd).map_err(|_| fail("File BCAD XML non valido."))?;
    let root = doc.root_element();
    let plain = |n: &roxmltree::Node, name: &str| {
        n.tag_name().name() == name && n.tag_name().namespace().is_none()
    };
    let own_text = |n: &roxmltree::Node| -> String {
        n.children()
            .filter(|c| c.is_text())
            .filter_map(|c| c.text())
            .collect::<String>()
    };
    if !plain(&root, "properties")
        || root
            .attributes()
            .any(|a| a.name() != "version" || a.namespace().is_some())
    {
        return Err(fail("Il file BCAD deve contenere proprietà Java XML."));
    }
    // ElementTree's `root.text`: the text before the first child element.
    let lead: String = root
        .children()
        .take_while(|c| !c.is_element())
        .filter(|c| c.is_text())
        .filter_map(|c| c.text())
        .collect();
    if !lead.trim().is_empty() {
        return Err(fail("Il file BCAD deve contenere proprietà Java XML."));
    }
    let mut properties: Vec<(String, String)> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut comment = false;
    let elements: Vec<roxmltree::Node> = root.children().filter(|c| c.is_element()).collect();
    for child in elements {
        // ElementTree's `child.tail`: text up to the next element.
        let tail: String = std::iter::successors(child.next_sibling(), |n| n.next_sibling())
            .take_while(|n| !n.is_element())
            .filter(|n| n.is_text())
            .filter_map(|n| n.text())
            .collect();
        if child.children().any(|c| c.is_element()) || !tail.trim().is_empty() {
            return Err(fail("Proprietà XML BCAD non valida."));
        }
        if plain(&child, "comment")
            && child.attributes().len() == 0
            && !comment
            && properties.is_empty()
        {
            comment = true;
            continue;
        }
        let attrs: Vec<roxmltree::Attribute> = child.attributes().collect();
        if !plain(&child, "entry")
            || attrs.len() != 1
            || attrs[0].name() != "key"
            || attrs[0].namespace().is_some()
        {
            return Err(fail("Proprietà XML BCAD non valida."));
        }
        let key = attrs[0].value().to_string();
        if key.is_empty() || seen.contains(&key) {
            return Err(fail("Il file BCAD contiene proprietà vuote o duplicate."));
        }
        seen.insert(key.clone());
        properties.push((key, own_text(&child).trim().to_string()));
    }
    Ok((properties, digest))
}

/// `encoding="…"` of a leading XML declaration.
fn xml_declared_encoding(text: &str) -> Option<String> {
    let rest = text.strip_prefix("<?xml")?;
    if !rest.starts_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let decl = &rest[..rest.find("?>").unwrap_or(rest.len())];
    let at = decl.to_ascii_lowercase().find("encoding")?;
    let after = decl[at + "encoding".len()..]
        .trim_start()
        .strip_prefix('=')?
        .trim_start();
    let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let value = &after[1..];
    Some(value[..value.find(quote)?].to_string())
}

/// Remove the first `<!DOCTYPE properties SYSTEM "http://java.sun.com/dtd/properties.dtd">`.
fn remove_java_dtd(text: &str) -> String {
    let mut from = 0;
    while let Some(i) = text[from..].find("<!DOCTYPE") {
        let start = from + i;
        if let Some(len) = java_dtd_at(&text[start..]) {
            return format!("{}{}", &text[..start], &text[start + len..]);
        }
        from = start + 1;
    }
    text.to_string()
}

/// Length of the Java DTD declaration at the start of `s`, if it is one.
fn java_dtd_at(s: &str) -> Option<usize> {
    let ws = |s: &str| s.len() - s.trim_start().len();
    let mut i = "<!DOCTYPE".len();
    for word in ["properties", "SYSTEM"] {
        let n = ws(&s[i..]);
        if n == 0 || !s[i + n..].starts_with(word) {
            return None;
        }
        i += n + word.len();
    }
    let n = ws(&s[i..]);
    if n == 0 {
        return None;
    }
    i += n;
    let quote = s[i..].chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let url = s[i + 1..].strip_prefix(JAVA_DTD_URL)?;
    url.strip_prefix(quote)?;
    i += 1 + JAVA_DTD_URL.len() + 1;
    i += ws(&s[i..]);
    s[i..].starts_with('>').then_some(i + 1)
}

/// `<!` then optional whitespace then DOCTYPE or ENTITY, any case.
fn forbidden_declaration(text: &str) -> bool {
    text.match_indices("<!").any(|(i, _)| {
        let rest = text[i + 2..].trim_start();
        let word: String = rest
            .chars()
            .take(7)
            .collect::<String>()
            .to_ascii_uppercase();
        let boundary = |n: usize| {
            rest[n..]
                .chars()
                .next()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
        };
        (word.starts_with("DOCTYPE") && boundary(7)) || (word.starts_with("ENTITY") && boundary(6))
    })
}

/// Python's `NUMBER` pattern, at most 50 characters, finite.
fn numeric(properties: &HashMap<&str, &str>, key: &str) -> Result<f64, HostError> {
    let text = properties[key];
    let bad = || {
        HostError::new(
            "import.error.number",
            format!("Valore numerico BCAD non valido per «{key}»."),
        )
    };
    if text.chars().count() > 50 || !number_syntax(text) {
        return Err(bad());
    }
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(bad)
}

fn number_syntax(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    let digits = |i: &mut usize| {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - start
    };
    let int = digits(&mut i);
    let mut frac = 0;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        frac = digits(&mut i);
    }
    if int == 0 && frac == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

fn version_syntax(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    !v.is_empty()
        && parts.len() <= 3
        && parts.iter().enumerate().all(|(i, p)| {
            let max = if i == 0 { 3 } else { 4 };
            !p.is_empty() && p.len() <= max && p.bytes().all(|c| c.is_ascii_digit())
        })
}

/// A front-end control of a BikeCAD measure style: property, field, unit.
type FrontField = (&'static str, &'static str, &'static str);

/// The result of an import: the document (not yet normalised by a preview) and the
/// report Studio shows before the user accepts it.
#[derive(Clone, Debug)]
pub struct Import {
    pub document: Value,
    /// `source_version`, `bcad_sha256`, `preset`, `mapped_fields`, `file_values`,
    /// `assumed_fields`, `ignored_count`, `warnings`, as `importBcad` returns them.
    /// `file_values` is a sparse map from property key to the file's original numeric
    /// value for converted measures (`FORK{t}L`, mode-1 `FCD textfield`), omitted for
    /// unconverted properties.
    pub report: Value,
}

/// Import a `.bcad` text over `preset` (the preset gives every dimension the file
/// lacks). `name`: the project name, default "Progetto BCAD".
pub fn import(
    text: &str,
    preset: &str,
    name: Option<&str>,
    resources: &Resources,
) -> Result<Import, HostError> {
    let (list, digest) = read_properties(text)?;
    let properties: HashMap<&str, &str> =
        list.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let has = |k: &str| properties.contains_key(k);
    let base = run(
        "project.new",
        json!({"preset": preset, "name": name.unwrap_or("Progetto BCAD")}),
        resources,
    )?["document"]
        .clone();
    let geometry = base["geometry"].as_object().cloned().unwrap_or_default();
    let mut changes = Map::new();
    let mut values = Map::new();
    let mut mapped: Vec<Value> = Vec::new();
    let mut warnings: Vec<&str> = Vec::new();
    let mut evidence = base["evidence"].as_object().cloned().unwrap_or_default();
    let mut file_values = Map::new();
    let reference = format!("bcad-sha256:{digest}");

    enum Dest {
        Changes,
        Values,
    }
    struct Take<'a> {
        key: &'a str,
        field: &'a str,
        unit: &'a str,
        dest: Dest,
        selector: Option<String>,
        /// Subtract this bead-seat diameter and halve (outer diameter -> tyre height).
        bsd: Option<f64>,
        label: Option<String>,
        /// A value worked out from the file, listed in place of the property's own.
        computed: Option<f64>,
    }
    let mut take = |t: Take,
                    changes: &mut Map<String, Value>,
                    values: &mut Map<String, Value>|
     -> Result<(), HostError> {
        if !has(t.key) {
            return Ok(());
        }
        let source_value = match t.computed {
            Some(value) => {
                file_values.insert(t.key.into(), json!(numeric(&properties, t.key)?));
                value
            }
            None => numeric(&properties, t.key)?,
        };
        mapped.push(json!({"key": t.key, "field": t.label.as_deref().unwrap_or(t.field), "value": source_value, "unit": t.unit}));
        let value = t.bsd.map_or(source_value, |bsd| (source_value - bsd) / 2.0);
        match t.dest {
            Dest::Changes => changes.insert(t.field.into(), json!(value)),
            Dest::Values => values.insert(t.field.into(), json!(value)),
        };
        if geometry.contains_key(t.field) {
            let mut source = format!("{reference};property={}", t.key);
            if let Some(s) = &t.selector {
                source.push_str(";selector=");
                source.push_str(s);
            }
            let assumed = t.bsd.is_some();
            evidence.insert(
                t.field.into(),
                json!({
                    "basis": if assumed { "assumed" } else { "imported" },
                    "reference": source,
                    "note": if assumed { "Calculated from source outer diameter and assumed preset bead-seat diameter." } else { "" },
                }),
            );
        }
        Ok(())
    };
    let simple = |key: &'static str,
                  field: &'static str,
                  unit: &'static str,
                  dest: Dest,
                  selector: Option<&str>| Take {
        key,
        field,
        unit,
        dest,
        selector: selector.map(String::from),
        bsd: None,
        label: None,
        computed: None,
    };

    take(
        simple("Head angle", "head_angle", "deg", Dest::Changes, None),
        &mut changes,
        &mut values,
    )?;
    if properties.get("CS measure style") == Some(&"0") {
        take(
            simple(
                "CS textfield",
                "chainstay",
                "mm",
                Dest::Changes,
                Some("CS measure style=0"),
            ),
            &mut changes,
            &mut values,
        )?;
    } else if has("CS textfield") {
        warnings.push(
            "La modalità del carro nel file non è convertita. Si usa la lunghezza del preset.",
        );
    }
    if properties.get("ST measure style") == Some(&"1") {
        take(
            simple(
                "Seat tube length",
                "seat_length",
                "mm",
                Dest::Changes,
                Some("ST measure style=1"),
            ),
            &mut changes,
            &mut values,
        )?;
        if has("Seat tube length") {
            warnings.push("La quota del piantone indica la sommità fisica. Il risalto sopra il giunto viene dal preset BikeCraft.");
        }
    } else if has("Seat tube length") {
        warnings.push(
            "La quota del piantone nel file non è centro–sommità. Si usa la lunghezza del preset.",
        );
    }
    if has("Seat angle") {
        warnings.push("L’angolo del piantone resta quello del preset. Il file può riferirlo al reggisella anziché alla corda.");
    }
    for side in ["front", "rear"] {
        let key = format!("Wheel diameter {side}");
        if has(&key) {
            let bsd = geometry
                .get(&format!("{side}_bsd"))
                .and_then(Value::as_f64)
                .unwrap_or(f64::NAN);
            let field = format!("{side}_tire_height");
            take(
                Take {
                    key: &key,
                    field: &field,
                    unit: "mm",
                    dest: Dest::Changes,
                    selector: None,
                    bsd: Some(bsd),
                    label: Some(format!("{side}_outer_diameter")),
                    computed: None,
                },
                &mut changes,
                &mut values,
            )?;
        }
    }
    take(
        simple(
            "Wheel width rear",
            "rear_tire_width",
            "mm",
            Dest::Changes,
            None,
        ),
        &mut changes,
        &mut values,
    )?;
    if has("Wheel diameter front") || has("Wheel diameter rear") {
        warnings.push("Il diametro esterno delle ruote viene dal file. Il diametro del cerchio viene dal preset.");
    }

    // The parts that set the front axle. What the file does not give, or gives
    // outside the solver's limits, stays the preset's.
    let optional = |key: &str| has(key).then(|| numeric(&properties, key).ok()).flatten();
    let preset_value = |key: &str| geometry.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let mode_value = properties.get(FRONT_STYLE).copied().unwrap_or("");
    let front_centre = mode_value == "1" && has("FCD textfield") && has(HEAD_TUBE);
    // Front centre mode already reads the head tube, and refuses one that is no number.
    let head = if front_centre {
        Some(numeric(&properties, HEAD_TUBE)?)
    } else {
        optional(HEAD_TUBE)
    }
    .filter(|v| {
        *v > 30.0 && *v < 400.0 && *v > preset_value("top_joint_inset") + preset_value("down_joint_inset")
    });
    if head.is_some() && !front_centre {
        take(simple(HEAD_TUBE, "head_length", "mm", Dest::Changes, None), &mut changes, &mut values)?;
    }
    let lower = optional("Lower stack height").filter(|v| (0.0..50.0).contains(v));
    if lower.is_some() {
        take(simple("Lower stack height", "lower_headset_stack", "mm", Dest::Changes, None), &mut changes, &mut values)?;
    }
    // BikeCAD keeps one pair per fork type: L along the steerer, R the rake.
    let mut fork: Option<(f64, f64)> = None;
    let fork_type = properties.get("Fork type").copied().unwrap_or("");
    let measure = format!("ForkLengthMeasurement{fork_type}");
    if matches!(fork_type, "0" | "1" | "2") && properties.get(measure.as_str()) == Some(&"1") {
        let (along_key, rake_key) = (format!("FORK{fork_type}L"), format!("FORK{fork_type}R"));
        if let (Some(along), Some(rake)) = (optional(&along_key), optional(&rake_key)) {
            let length = (along * along + rake * rake).sqrt();
            if along > 0.0 && length > 200.0 && length < 700.0 && (0.0..100.0).contains(&rake) && rake < length {
                fork = Some((along, rake));
                let selector = format!("Fork type={fork_type}");
                for (key, field, computed) in [(&along_key, "fork_length", Some(length)), (&rake_key, "fork_offset", None)] {
                    take(
                        Take {
                            key,
                            field,
                            unit: "mm",
                            dest: Dest::Changes,
                            selector: Some(selector.clone()),
                            bsd: None,
                            label: None,
                            computed,
                        },
                        &mut changes,
                        &mut values,
                    )?;
                }
            }
        }
    }

    let front: Option<(&str, [FrontField; 2])> = match mode_value {
        "0" => Some((
            "effective_top_tube_angle",
            [
                ("FCD textfield", "effective_top_tube", "mm"),
                ("Top tube angle textfield", "top_tube_angle", "deg"),
            ],
        )),
        "1" => Some((
            "front_center_head_length",
            [
                ("FCD textfield", "front_center", "mm"),
                ("Head tube length textfield", "head_length", "mm"),
            ],
        )),
        "3" => Some((
            "reach_stack",
            [("FCD textfield", "reach", "mm"), ("Stack", "stack", "mm")],
        )),
        _ => None,
    };
    let mut mode = "reach_stack";
    match front {
        Some((m, fields)) if fields.iter().all(|(k, _, _)| has(k)) => {
            mode = m;
            let selector = format!("{FRONT_STYLE}={mode_value}");
            for (key, field, unit) in fields {
                if key == HEAD_TUBE && head.is_none() {
                    values.insert(field.into(), geometry.get(field).cloned().unwrap_or(Value::Null));
                    continue;
                }
                take(
                    simple(key, field, unit, Dest::Values, Some(&selector)),
                    &mut changes,
                    &mut values,
                )?;
            }
        }
        _ => {
            values.insert(
                "reach".into(),
                geometry.get("reach").cloned().unwrap_or(Value::Null),
            );
            values.insert(
                "stack".into(),
                geometry.get("stack").cloned().unwrap_or(Value::Null),
            );
            if has(FRONT_STYLE) || has("FCD textfield") {
                warnings.push(FRONT_PAIR_WARNING);
            }
        }
    }
    match properties.get("BB measure style").copied() {
        Some("0") => take(simple("BB textfield", "bb_drop", "mm", Dest::Values, Some("BB measure style=0")), &mut changes, &mut values)?,
        Some("1") => take(simple("BB textfield", "bb_height", "mm", Dest::Values, Some("BB measure style=1")), &mut changes, &mut values)?,
        _ if has("BB textfield") => {
            warnings.push("La modalità del movimento centrale nel file non è convertita. Si usa il BB drop del preset.")
        }
        _ => {}
    }

    if mapped.is_empty() {
        return Err(fail("Il file BCAD non contiene quote telaio riconosciute."));
    }
    // Front centre mode names no stack: with the file's own parts, equal wheels and a
    // known drop, the stack that keeps the bike level follows from them.
    let parts_read = head.is_some() && lower.is_some() && fork.is_some();
    let mut stack_computed = false;
    if mode == "front_center_head_length" {
        let number = |map: &Map<String, Value>, key: &str| map.get(key).and_then(Value::as_f64);
        let radius = |side: &str| {
            let tire = format!("{side}_tire_height");
            preset_value(&format!("{side}_bsd")) / 2.0
                + number(&changes, &tire).unwrap_or_else(|| preset_value(&tire))
        };
        let drop = number(&values, "bb_drop")
            .or_else(|| number(&values, "bb_height").map(|height| radius("rear") - height))
            .filter(|_| (radius("front") - radius("rear")).abs() < 1e-6);
        // BikeCAD's front centre is the straight line to the front hub (it names
        // the horizontal one apart); BikeCraft holds the horizontal one.
        let straight = number(&values, "front_center").unwrap_or(f64::NAN);
        // Nothing further is derived from a front centre that is not converted.
        let drop = drop.filter(|drop| straight > drop.abs());
        match drop {
            Some(drop) => {
                let level = json!((straight * straight - drop * drop).sqrt());
                file_values.insert("FCD textfield".into(), json!(straight));
                if let Some(row) = mapped.iter_mut().find(|row| row["field"] == "front_center") {
                    row["value"] = level.clone();
                }
                values.insert("front_center".into(), level);
            }
            None => {
                warnings.push(FRONT_CENTRE_WARNING);
                if let Some(row) = mapped.iter_mut().find(|row| row["field"] == "front_center") {
                    row["field"] = json!("front_center_straight");
                }
            }
        }
        if let (Some(drop), Some(head), Some(lower), Some((along, rake))) = (drop, head, lower, fork) {
            let angle = number(&changes, "head_angle")
                .unwrap_or_else(|| preset_value("head_angle"))
                .to_radians();
            let stack = drop + (head + lower + along) * angle.sin() - rake * angle.cos();
            if stack > 200.0 && stack < 1000.0 {
                changes.insert("stack".into(), json!(stack));
                stack_computed = true;
            }
        }
    }
    if fork.is_some() && fork_type == "1" {
        warnings.push(SAG_WARNING);
    }
    if !parts_read {
        warnings.push(FORK_WARNING);
    }
    if mode == "front_center_head_length" && !stack_computed {
        warnings.push(STACK_WARNING);
    }
    let mut document = run(
        "project.geometry",
        json!({"document": base, "changes": changes, "mode": mode, "values": values}),
        resources,
    )?["document"]
        .clone();
    document["origin_format"] = json!("bikecad_bcad");
    document["geometry"]["source_id"] = json!("user-bcad");
    if !document["evidence"].is_object() {
        document["evidence"] = json!({});
    }
    let doc_evidence = document["evidence"]
        .as_object_mut()
        .expect("evidence object");
    for (k, v) in evidence {
        doc_evidence.insert(k, v);
    }
    doc_evidence.insert(
        "source_id".into(),
        json!({"basis": "imported", "reference": reference, "note": ""}),
    );
    let version = properties
        .get("Version")
        .copied()
        .filter(|v| version_syntax(v));
    let mut derived: Vec<&str> = match mode {
        "effective_top_tube_angle" => vec!["reach", "stack"],
        "front_center_head_length" => vec!["reach"],
        _ => vec![],
    };
    if stack_computed {
        derived.push("stack");
    }
    if values.contains_key("bb_height") {
        derived.push("bb_drop");
    }
    for field in &derived {
        doc_evidence.insert(
            (*field).into(),
            json!({"basis": "assumed", "reference": reference, "note": "Solved from source controls and preset assumptions."}),
        );
    }
    warnings.push("Tubi sagomati, componenti e dettagli grafici del file restano fuori da questa importazione.");
    if !derived.is_empty() {
        warnings
            .push("Alcune quote vengono ricalcolate dalle modalità importate usando il preset.");
    }
    let mut assumed: Vec<&String> = doc_evidence
        .iter()
        .filter(|(_, v)| v["basis"] == "assumed")
        .map(|(k, _)| k)
        .collect();
    assumed.sort();
    let mapped_keys: BTreeSet<&str> = mapped.iter().filter_map(|m| m["key"].as_str()).collect();
    let report = json!({
        "source_version": version,
        "bcad_sha256": digest,
        "preset": preset,
        "mapped_fields": mapped,
        "file_values": file_values,
        "assumed_fields": assumed,
        "ignored_count": list.len() - mapped_keys.len(),
        "warnings": warnings,
    });
    Ok(Import { document, report })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syntax_checks() {
        for ok in ["1", "+1.5", "-.5", "5.", "1e3", "1.5E-2"] {
            assert!(number_syntax(ok), "{ok}");
        }
        for bad in ["", ".", "e3", "1e", "1.5.2", "NaN", "inf", " 1", "0x10"] {
            assert!(!number_syntax(bad), "{bad}");
        }
        assert!(
            version_syntax("15.0")
                && version_syntax("4.12.3")
                && !version_syntax("1.2.3.4")
                && !version_syntax("v15")
        );
    }

    #[test]
    fn declarations() {
        let dtd = "<!DOCTYPE properties SYSTEM \"http://java.sun.com/dtd/properties.dtd\">";
        assert_eq!(
            remove_java_dtd(&format!("<?xml version=\"1.0\"?>\n{dtd}\n<properties/>")),
            "<?xml version=\"1.0\"?>\n\n<properties/>"
        );
        assert!(forbidden_declaration("<!DOCTYPE x>") && forbidden_declaration("<! entity x>"));
        assert!(!forbidden_declaration("<!-- c --><properties/>"));
        assert_eq!(
            xml_declared_encoding("<?xml version='1.0' encoding = 'ISO-8859-1'?>").as_deref(),
            Some("ISO-8859-1")
        );
    }
}
