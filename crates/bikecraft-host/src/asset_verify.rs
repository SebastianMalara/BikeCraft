//! Check caller-supplied STEP bytes without importing a model or resolving references.
use regex::bytes::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const MAX_ASSET_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum AssetError {
    InvalidMetadata,
    InvalidAsset(&'static str),
}

impl std::fmt::Display for AssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidMetadata => "Invalid STEP asset metadata",
            Self::InvalidAsset(message) => message,
        })
    }
}

impl std::error::Error for AssetError {}

use AssetError::{InvalidAsset, InvalidMetadata};

fn provenance(metadata: &Value) -> Result<Value, AssetError> {
    let required = [
        "sha256",
        "unit",
        "license_id",
        "rights_source_id",
        "attribution",
        "datum",
    ];
    if !metadata.as_object().is_some_and(|object| {
        object.len() == required.len() && required.iter().all(|key| object.contains_key(*key))
    }) || metadata["unit"] != "mm"
        || !metadata["sha256"].as_str().is_some_and(|hash| {
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        || ["license_id", "rights_source_id", "attribution"]
            .iter()
            .any(|key| {
                metadata[key]
                    .as_str()
                    .is_none_or(|value| value.trim().is_empty())
            })
    {
        return Err(InvalidMetadata);
    }

    datum(&metadata["datum"])
}

/// A right-handed orthonormal datum (`origin_mm` and the three axes), normalised to numbers.
pub fn datum(datum: &Value) -> Result<Value, AssetError> {
    if datum.as_object().is_none_or(|object| object.len() != 4) {
        return Err(InvalidMetadata);
    }
    let vector = |key| -> Result<[f64; 3], AssetError> {
        let values = datum[key].as_array().ok_or(InvalidMetadata)?;
        let [a, b, c] = values.as_slice() else {
            return Err(InvalidMetadata);
        };
        let number = |value: &Value| {
            value
                .as_f64()
                .or_else(|| value.as_bool().map(|flag| f64::from(u8::from(flag))))
                .or_else(|| value.as_str()?.trim().parse::<f64>().ok())
                .filter(|value| value.is_finite())
                .ok_or(InvalidMetadata)
        };
        Ok([number(a)?, number(b)?, number(c)?])
    };
    let origin = vector("origin_mm")?;
    let axes = [vector("x_axis")?, vector("y_axis")?, vector("z_axis")?];
    let dot = |a: [f64; 3], b: [f64; 3]| a.into_iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    if axes.iter().any(|&axis| (dot(axis, axis) - 1.).abs() > 1e-6)
        || [(0, 1), (0, 2), (1, 2)]
            .into_iter()
            .any(|(i, j)| dot(axes[i], axes[j]).abs() > 1e-6)
    {
        return Err(InvalidMetadata);
    }
    let [a, b, c] = axes;
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    if dot(cross, c) < 1. - 1e-6 {
        return Err(InvalidMetadata);
    }
    Ok(json!({"origin_mm":origin,"x_axis":a,"y_axis":b,"z_axis":c}))
}

pub fn validate_metadata(metadata: &Value) -> Result<(), AssetError> {
    provenance(metadata).map(|_| ())
}

fn strip_comments_and_strings(data: &[u8]) -> Result<Vec<u8>, AssetError> {
    let mut out = Vec::with_capacity(data.len());
    let mut remaining = data;
    while let Some((&byte, rest)) = remaining.split_first() {
        if let Some(comment) = remaining.strip_prefix(b"/*") {
            let end = comment
                .windows(2)
                .position(|pair| pair == b"*/")
                .ok_or(InvalidAsset("Unterminated STEP comment"))?;
            out.push(b' ');
            remaining = &comment[end + 2..];
        } else if byte == b'\'' {
            remaining = rest;
            loop {
                let end = remaining
                    .iter()
                    .position(|&b| b == b'\'')
                    .ok_or(InvalidAsset("Unterminated STEP string"))?;
                remaining = &remaining[end + 1..];
                if let Some(escaped) = remaining.strip_prefix(b"'") {
                    remaining = escaped;
                } else {
                    break;
                }
            }
            out.extend_from_slice(b"''");
        } else {
            out.push(byte);
            remaining = rest;
        }
    }
    Ok(out)
}

macro_rules! step_regex {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(concat!("(?-u)", $pattern)).expect("STEP pattern"));
    };
}
macro_rules! unit_ref {
    () => {
        r"#([1-9]\d*)"
    };
}
macro_rules! unit_list {
    () => {
        r"(#[1-9]\d*(?:\s*,\s*#[1-9]\d*)*)"
    };
}
macro_rules! real {
    () => {
        r"[+-]?\d+(?:\.\d*)?(?:E[+-]?\d+)?"
    };
}
macro_rules! component {
    () => {
        r"[A-Z][A-Z0-9_]*\s*\((?:[^()]|\([^()]*\))*\)"
    };
}

step_regex!(
    SECTIONS,
    r"(?s)\A\s*ISO-10303-21;\s*HEADER;(.*?)ENDSEC;\s*DATA;(.*?)ENDSEC;\s*END-ISO-10303-21;\s*\z"
);
step_regex!(SCHEMA, r"\bFILE_SCHEMA\s*\(");
step_regex!(RECORD, r"(?s)\A\s*#(\d+)\s*=\s*(.*?)\s*\z");
step_regex!(
    EXTERNAL,
    r"\b(?:EXTERNAL_SOURCE|EXTERNALLY_DEFINED_\w+|DOCUMENT_FILE|DOCUMENT_REFERENCE)\s*\("
);
step_regex!(LENGTH, r"\bLENGTH_UNIT\s*\(");
step_regex!(
    SI_METRE,
    r"\bSI_UNIT\s*\(\s*(\.MILLI\.|\$)\s*,\s*\.METRE\.\s*\)"
);
step_regex!(SI_UNIT, r"\bSI_UNIT\s*\(");
step_regex!(
    UNIT_TYPE,
    r"\b(?:LENGTH_UNIT|PLANE_ANGLE_UNIT|SOLID_ANGLE_UNIT)\s*\("
);
step_regex!(REFERENCE, r"#\d+");
step_regex!(COMPONENT, component!());
step_regex!(
    CONTEXT_ENTITY,
    concat!(r"\A\(\s*(?:", component!(), r"\s*)+\)\z")
);
step_regex!(
    CONTEXT,
    concat!(
        r"\AGLOBAL_UNIT_ASSIGNED_CONTEXT\s*\(\s*\(\s*",
        unit_list!(),
        r"\s*\)\s*\)\z"
    )
);
step_regex!(
    UV_CONTEXT,
    concat!(
        r"\A\(\s*GEOMETRIC_REPRESENTATION_CONTEXT\s*\(\s*2\s*\)\s*",
        r"PARAMETRIC_REPRESENTATION_CONTEXT\s*\(\s*\)\s*",
        r"REPRESENTATION_CONTEXT\s*\(\s*''\s*,\s*''\s*\)\s*\)\z"
    )
);
step_regex!(
    DEFINITIONAL_REP,
    concat!(
        r"\ADEFINITIONAL_REPRESENTATION\s*\(\s*''\s*,\s*\(\s*",
        unit_list!(),
        r"\s*\)\s*,\s*",
        unit_ref!(),
        r"\s*\)\z"
    )
);
step_regex!(
    DERIVED_ELEMENT,
    concat!(
        r"\ADERIVED_UNIT_ELEMENT\s*\(\s*",
        unit_ref!(),
        r"\s*,\s*",
        real!(),
        r"\s*\)\z"
    )
);
step_regex!(
    DERIVED_UNIT,
    concat!(
        r"\ADERIVED_UNIT\s*\(\s*\(\s*",
        unit_list!(),
        r"\s*\)\s*\)\z"
    )
);
step_regex!(
    MEASURE,
    concat!(
        r"\AMEASURE_REPRESENTATION_ITEM\s*\(\s*''\s*,\s*POSITIVE_RATIO_MEASURE\s*\(\s*",
        real!(),
        r"\s*\)\s*,\s*",
        unit_ref!(),
        r"\s*\)\z"
    )
);

type Entities<'a> = HashMap<&'a [u8], &'a [u8]>;

fn has(data: &[u8], word: &[u8]) -> bool {
    data.windows(word.len()).any(|part| part == word)
}

fn whitespace(byte: &u8) -> bool {
    byte.is_ascii_whitespace() || *byte == b'\x0b'
}

fn refs(definition: &[u8]) -> impl Iterator<Item = &[u8]> {
    REFERENCE
        .find_iter(definition)
        .map(|reference| &reference.as_bytes()[1..])
}

fn validate_contexts(entities: &Entities<'_>) -> bool {
    let mut millimetres = None;
    let mut extra = Vec::new();
    let mut units = HashSet::new();
    for (&id, &definition) in entities {
        if UNIT_TYPE.find_iter(definition).take(2).count() == 1 {
            units.insert(id);
        }
        if LENGTH.is_match(definition) {
            let Some(si) = SI_METRE.captures(definition) else {
                return false;
            };
            if SI_UNIT.find_iter(definition).take(2).count() != 1
                || LENGTH.find_iter(definition).take(2).count() != 1
                || has(definition, b"CONVERSION_BASED_UNIT")
            {
                return false;
            }
            if &si[1] == b".MILLI." {
                if millimetres.replace(id).is_some() {
                    return false;
                }
            } else {
                extra.push(id);
            }
        }
    }
    let Some(mm) = millimetres else { return false };
    let extra: HashSet<_> = extra.into_iter().collect();
    let mut assigned = false;
    let mut parametric = HashSet::new();
    for (&id, &definition) in entities {
        if !has(definition, b"GLOBAL_UNIT_ASSIGNED_CONTEXT")
            && !has(definition, b"GEOMETRIC_REPRESENTATION_CONTEXT")
        {
            continue;
        }
        if !CONTEXT_ENTITY.is_match(definition) {
            return false;
        }
        if UV_CONTEXT.is_match(definition) {
            parametric.insert(id);
            continue;
        }
        let mut assignments = COMPONENT
            .find_iter(definition)
            .map(|part| part.as_bytes())
            .filter(|part| part.starts_with(b"GLOBAL_UNIT_ASSIGNED_CONTEXT"));
        let Some(assignment) = assignments.next() else {
            if COMPONENT.find_iter(definition).any(|part| {
                part.as_bytes()
                    .starts_with(b"GEOMETRIC_REPRESENTATION_CONTEXT")
            }) {
                return false;
            }
            continue;
        };
        let Some(assignment) = CONTEXT.captures(assignment) else {
            return false;
        };
        if assignments.next().is_some() {
            return false;
        }
        let mut seen = HashSet::new();
        if !refs(&assignment[1])
            .all(|id| units.contains(id) && !extra.contains(id) && seen.insert(id))
            || !seen.contains(mm)
        {
            return false;
        }
        assigned = true;
    }

    // Only a definitional representation may reference a unitless surface-parameter context.
    if !parametric.is_empty() {
        for &definition in entities.values() {
            let referenced: HashSet<_> = refs(definition)
                .filter(|id| parametric.contains(id))
                .collect();
            if referenced.is_empty() {
                continue;
            }
            let Some(rep) = DEFINITIONAL_REP.captures(definition) else {
                return false;
            };
            if referenced.len() != 1
                || !referenced.contains(&rep[2])
                || refs(&rep[1]).any(|id| referenced.contains(id))
            {
                return false;
            }
        }
    }
    assigned && (extra.is_empty() || only_derived_measure_units(entities, &extra))
}

fn only_derived_measure_units(entities: &Entities<'_>, extra: &HashSet<&[u8]>) -> bool {
    let mut users = HashMap::<_, HashSet<_>>::new();
    for (&id, &definition) in entities {
        for reference in refs(definition) {
            if reference.starts_with(b"0") {
                return false;
            }
            users.entry(reference).or_default().insert(id);
        }
    }
    let mut checked_groups = HashSet::new();
    for unit in extra {
        let Some(elements) = users.get(unit) else {
            return false;
        };
        for element_id in elements {
            let Some(element) = DERIVED_ELEMENT.captures(entities[element_id]) else {
                return false;
            };
            if &element[1] != *unit {
                return false;
            }
            let Some(groups) = users.get(element_id) else {
                return false;
            };
            for group_id in groups {
                if !checked_groups.insert(*group_id) {
                    continue;
                }
                let Some(group) = DERIVED_UNIT.captures(entities[group_id]) else {
                    return false;
                };
                let Some(measures) = users.get(group_id) else {
                    return false;
                };
                let mut seen = HashSet::new();
                if !refs(&group[1]).all(|id| {
                    seen.insert(id)
                        && entities
                            .get(id)
                            .is_some_and(|def| DERIVED_ELEMENT.is_match(def))
                }) {
                    return false;
                }
                if !measures.iter().all(|id| {
                    MEASURE
                        .captures(entities[id])
                        .is_some_and(|measure| &measure[1] == *group_id)
                }) {
                    return false;
                }
            }
        }
    }
    true
}

/// Check integrity and units in memory. In standalone mode also refuse external model references.
pub fn verify_asset_bytes(
    data: &[u8],
    metadata: &Value,
    standalone: bool,
) -> Result<Value, AssetError> {
    let datum = provenance(metadata)?;
    if data.is_empty() || data.len() > MAX_ASSET_BYTES {
        return Err(InvalidAsset(
            "STEP file must be nonempty and at most 16 MiB",
        ));
    }
    let digest = crate::json::sha256_hex(data);
    if metadata["sha256"] != digest {
        return Err(InvalidAsset(
            "STEP file SHA-256 does not match the declared asset",
        ));
    }

    let uppercase = data.to_ascii_uppercase();
    let start = uppercase
        .iter()
        .position(|byte| !whitespace(byte))
        .unwrap_or(uppercase.len());
    if !uppercase[start..].starts_with(b"ISO-10303-21;")
        || !has(&uppercase, b"FILE_SCHEMA")
        || !has(&uppercase, b"END-ISO-10303-21;")
    {
        return Err(InvalidAsset(
            "Expected a STEP Part 21 file with FILE_SCHEMA",
        ));
    }
    let text = strip_comments_and_strings(&uppercase)?;
    let sections = SECTIONS
        .captures(&text)
        .filter(|capture| SCHEMA.is_match(&capture[1]))
        .ok_or(InvalidAsset(
            "STEP header, schema or DATA section is missing or unsupported",
        ))?;
    let mut entities = HashMap::new();
    for entry in sections
        .get(2)
        .expect("DATA capture")
        .as_bytes()
        .split(|&b| b == b';')
    {
        if entry.iter().all(whitespace) {
            continue;
        }
        let record = RECORD
            .captures(entry)
            .ok_or(InvalidAsset("Unsupported STEP DATA record"))?;
        let id = record.get(1).expect("entity identifier").as_bytes();
        let definition = record
            .get(2)
            .expect("entity definition")
            .as_bytes()
            .trim_ascii();
        if entities.insert(id, definition).is_some() {
            return Err(InvalidAsset("STEP contains duplicate entity identifiers"));
        }
        if standalone && EXTERNAL.is_match(definition) {
            return Err(InvalidAsset("An imported STEP must be self-contained."));
        }
    }
    if !validate_contexts(&entities) {
        return Err(InvalidAsset(
            "STEP length unit is missing, ambiguous or not SI millimetres",
        ));
    }
    Ok(json!({
        "sha256":digest,"bytes":data.len(),"unit":"mm",
        "license_id":metadata["license_id"],"rights_source_id":metadata["rights_source_id"],
        "attribution":metadata["attribution"],"datum":datum,
        "geometry_verified":false,"rights_verified":false,
        "scope":"Byte hash, declared metadata and unambiguous STEP unit only; CAD geometry and rights not independently verified."
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTH: &str = "#1=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));";
    const CONTEXT: &str =
        "#2=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#1)));";
    const AMBIGUOUS_UNIT: AssetError =
        InvalidAsset("STEP length unit is missing, ambiguous or not SI millimetres");

    fn step(records: &str) -> String {
        format!("ISO-10303-21;HEADER;FILE_SCHEMA(('AP242'));ENDSEC;DATA;{records}ENDSEC;END-ISO-10303-21;")
    }

    fn metadata(data: &[u8]) -> Value {
        json!({
            "sha256":crate::json::sha256_hex(data),"unit":"mm","license_id":"CC0-1.0",
            "rights_source_id":"fixture","attribution":"BikeCraft test fixture",
            "datum":{"origin_mm":[0,0,0],"x_axis":[1,0,0],"y_axis":[0,1,0],"z_axis":[0,0,1]}
        })
    }

    fn verify(data: &str) -> Result<Value, AssetError> {
        verify_asset_bytes(data.as_bytes(), &metadata(data.as_bytes()), false)
    }

    #[test]
    fn standalone_verification_refuses_external_references() {
        let data = step(&format!(
            "{LENGTH}{CONTEXT}#3=EXTERNAL_SOURCE('outside.step');"
        ));
        assert!(verify(&data).is_ok());
        assert_eq!(
            verify_asset_bytes(data.as_bytes(), &metadata(data.as_bytes()), true),
            Err(InvalidAsset("An imported STEP must be self-contained."))
        );
    }

    #[test]
    fn lowercase_tokens_and_quoted_or_commented_units() {
        let inch = "#9=(LENGTH_UNIT()CONVERSION_BASED_UNIT('INCH',#1));";
        let data = step(&format!(
            "{LENGTH}/* {inch} */{CONTEXT}#3=DESCRIPTIVE_REPRESENTATION_ITEM('quote '' /*','');"
        ))
        .to_ascii_lowercase();
        let checked = verify(&data).unwrap();
        assert_eq!(checked["bytes"], data.len());
        assert_eq!(checked["unit"], "mm");
        assert_eq!(checked["geometry_verified"], false);
        assert_eq!(
            verify(&step(&format!(
                "/* {LENGTH} */{inch}{}",
                CONTEXT.replace("#1", "#9")
            ))),
            Err(AMBIGUOUS_UNIT)
        );
    }

    #[test]
    fn permits_metres_in_a_derived_density_unit_only() {
        let data = step(&format!(
            "{LENGTH}{CONTEXT}#3=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT($,.METRE.));\
            #4=(MASS_UNIT()NAMED_UNIT(*)SI_UNIT(.KILO.,.GRAM.));\
            #5=DERIVED_UNIT_ELEMENT(#3,-3.);#6=DERIVED_UNIT_ELEMENT(#4,1.);\
            #7=DERIVED_UNIT((#5,#6));\
            #8=MEASURE_REPRESENTATION_ITEM('density measure',POSITIVE_RATIO_MEASURE(7850.),#7);"
        ));
        assert!(verify(&data).is_ok());
        assert_eq!(
            verify(&data.replace("CONTEXT((#1))", "CONTEXT((#1,#3))")),
            Err(AMBIGUOUS_UNIT)
        );
    }

    #[test]
    fn permits_unscaled_parametric_context_only_for_definitional_geometry() {
        let data = step(&format!(
            "{LENGTH}{CONTEXT}\
            #3=(GEOMETRIC_REPRESENTATION_CONTEXT(2)PARAMETRIC_REPRESENTATION_CONTEXT()REPRESENTATION_CONTEXT('2D SPACE',''));\
            #4=DEFINITIONAL_REPRESENTATION('',(#5),#3);#5=CARTESIAN_POINT('',(0.,0.));"
        ));
        assert!(verify(&data).is_ok());
        assert_eq!(
            verify(&data.replace("DEFINITIONAL_REPRESENTATION", "SHAPE_REPRESENTATION")),
            Err(AMBIGUOUS_UNIT)
        );
    }

    #[test]
    fn refuses_left_handed_datum_and_wrong_digest() {
        let data = step(&format!("{LENGTH}{CONTEXT}"));
        let mut asset = metadata(data.as_bytes());
        asset["datum"]["z_axis"] = json!([0, 0, -1]);
        assert_eq!(
            verify_asset_bytes(data.as_bytes(), &asset, false),
            Err(InvalidMetadata)
        );
        let asset = metadata(b"different STEP bytes");
        assert_eq!(
            verify_asset_bytes(data.as_bytes(), &asset, false),
            Err(InvalidAsset(
                "STEP file SHA-256 does not match the declared asset"
            ))
        );
    }
}
