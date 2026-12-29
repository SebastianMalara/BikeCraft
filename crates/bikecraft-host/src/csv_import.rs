//! CSV geometry import with a mapping preset: every column names its frame field
//! and its unit explicitly (`mm`, `cm`, `m`, `in`; `deg`, `rad`), nothing is
//! guessed, and the result is always a v1 document in millimetres and degrees.
//! Port of `src/bikecraft/presets.py` (`import_with_preset`, batch rows included)
//! and the previous Online Studio (`importCsv`), with the same checks, the
//! same English messages, the same preset id (SHA-256 of the canonical preset
//! JSON) and the same evidence references. See `docs/IMPORT_PRESETS.md`.

use std::collections::{BTreeSet, HashMap};

use bikecraft_core::Resources;
use serde_json::{json, Map, Value};

use crate::{json::sha256_hex, run, HostError};

/// Largest CSV text accepted (UTF-8 bytes).
pub const MAX_BYTES: usize = 1_000_000;
/// Most rows one import converts.
pub const MAX_ROWS: usize = 100;
const FIELD_LIMIT: usize = 131_072;

const REQUIRED: [&str; 8] = [
    "reach",
    "stack",
    "head_angle",
    "head_length",
    "seat_angle",
    "seat_length",
    "chainstay",
    "bb_drop",
];
const ANGLE_FIELDS: [&str; 2] = ["head_angle", "seat_angle"];
const LENGTH_FIELDS: &[&str] = &[
    "reach",
    "stack",
    "head_length",
    "seat_length",
    "chainstay",
    "bb_drop",
    "rear_old",
    "bb_width",
    "bb_od",
    "bb_bore",
    "head_od",
    "head_upper_od",
    "head_id",
    "seat_od",
    "seat_wall",
    "seat_bend_height",
    "seat_bend_offset",
    "seat_joint_inset",
    "seat_stay_drop",
    "top_joint_inset",
    "down_joint_inset",
    "fork_length",
    "fork_offset",
    "lower_headset_stack",
    "front_bsd",
    "front_tire_height",
    "rear_bsd",
    "rear_tire_height",
    "rear_tire_width",
];
/// The length units a binding may use.
pub const LENGTH_UNITS: [&str; 4] = ["mm", "cm", "m", "in"];
/// The angle units a binding may use.
pub const ANGLE_UNITS: [&str; 2] = ["deg", "rad"];
const PRESET_KEYS: [&str; 12] = [
    "schema_version",
    "name",
    "delimiter",
    "decimal_mark",
    "seat_angle_reference",
    "columns",
    "name_column",
    "layout",
    "label_column",
    "value_column",
    "unit_column",
    "category_column",
];
const VERTICAL_KEYS: [&str; 5] = [
    "layout",
    "label_column",
    "value_column",
    "unit_column",
    "category_column",
];

/// The presets the app offers without a file: the repository's synthetic
/// geometry table (`examples/import-presets/geometry-table-v1.json`) and the
/// Italian single-model vertical export (`vertical-export-it.json`).
pub const BUILTIN: &[(&str, &str)] = &[
    (
        "geometry-table-v1",
        include_str!("../presets/geometry-table-v1.json"),
    ),
    (
        "vertical-export-it",
        include_str!("../presets/vertical-export-it.json"),
    ),
];

fn fail(message: impl Into<String>) -> HostError {
    HostError::new("import.csvError", message)
}

fn factor(unit: &str) -> f64 {
    match unit {
        "cm" => 10.,
        "m" => 1000.,
        "in" => 25.4,
        "rad" => 180. / std::f64::consts::PI,
        _ => 1.,
    }
}

fn is_angle(field: &str) -> bool {
    ANGLE_FIELDS.contains(&field)
}

/// Python's `str.strip()` whitespace (JavaScript's `trim` differs on U+FEFF).
fn strip(text: &str) -> &str {
    let space = |c: char| {
        matches!(
            c,
            '\t' | '\n' | '\x0b' | '\x0c' | '\r' | ' ' | '\x1c'
                ..='\x1f' | '\u{85}' | '\u{a0}' | '\u{1680}'
        ) || ('\u{2000}'..='\u{200a}').contains(&c)
            || matches!(
                c,
                '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
            )
    };
    text.trim_matches(space)
}

/// Python's `repr` of a cell, as the evidence note quotes it.
fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        let code = c as u32;
        match c {
            _ if c == quote || c == '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ if (0x20..0x7f).contains(&code) => out.push(c),
            _ if code < 0xa1 || c.is_control() => out.push_str(&format!("\\x{code:02x}")),
            _ => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python's `repr` of a sorted list of strings or numbers.
fn list_repr<T: AsRef<str>>(values: &[T]) -> String {
    format!(
        "[{}]",
        values
            .iter()
            .map(|v| repr(v.as_ref()))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn sorted(values: impl IntoIterator<Item = String>) -> Vec<String> {
    values
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// A bare decimal number in the preset's decimal mark: sign and exponent allowed,
/// no unit suffix, no thousands separator.
pub fn parse_number(raw: &str, decimal_mark: char) -> Result<f64, String> {
    let text = strip(raw);
    let bare =
        "Expected a bare decimal number; unit suffixes and thousands separators are unsupported";
    let b = text.as_bytes();
    let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    let digits = |i: &mut usize| {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - start
    };
    let whole = digits(&mut i);
    if i < b.len() && b[i] == decimal_mark as u8 {
        i += 1;
        if digits(&mut i) == 0 && whole == 0 {
            return Err(bare.into());
        }
    } else if whole == 0 {
        return Err(bare.into());
    }
    if i < b.len() && matches!(b[i], b'e' | b'E') {
        i += 1;
        if i < b.len() && matches!(b[i], b'+' | b'-') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return Err(bare.into());
        }
    }
    if i != b.len() {
        return Err(bare.into());
    }
    let number: f64 = text
        .replacen(decimal_mark, ".", 1)
        .parse()
        .map_err(|_| bare.to_string())?;
    if !number.is_finite() {
        return Err("Value must be finite".into());
    }
    Ok(number)
}

// ----- CSV reader with the semantics of Python's csv module (strict) -------------------------

#[derive(Clone, Copy, PartialEq)]
enum State {
    StartRecord,
    StartField,
    InField,
    InQuoted,
    QuoteInQuoted,
    EatCrnl,
}

/// One record at a time, lazily: like the reference host, a malformed line after
/// the selected rows is never read.
pub struct Records<'a> {
    lines: std::str::SplitInclusive<'a, char>,
    delimiter: char,
    done: bool,
}

impl<'a> Records<'a> {
    pub fn new(text: &'a str, delimiter: char) -> Self {
        Self {
            lines: text.split_inclusive('\n'),
            delimiter,
            done: false,
        }
    }
}

impl Iterator for Records<'_> {
    type Item = Result<Vec<String>, String>;

    fn next(&mut self) -> Option<Self::Item> {
        fn add_char(field: &mut String, length: &mut usize, ch: char) -> Result<(), String> {
            if *length >= FIELD_LIMIT {
                return Err(format!("field larger than field limit ({FIELD_LIMIT})"));
            }
            *length += 1;
            field.push(ch);
            Ok(())
        }

        fn push_field(record: &mut Vec<String>, field: &mut String, length: &mut usize) {
            record.push(std::mem::take(field));
            *length = 0;
        }

        if self.done {
            return None;
        }
        let mut state = State::StartRecord;
        let mut record = Vec::new();
        let mut field = String::new();
        let mut length = 0usize;
        for line in self.lines.by_ref() {
            for c in line.chars().map(Some).chain([None]) {
                let newline = matches!(c, Some('\n' | '\r'));
                let end = c.is_none();
                if state == State::StartRecord {
                    if end {
                        break;
                    }
                    if newline {
                        state = State::EatCrnl;
                        continue;
                    }
                    state = State::StartField;
                }
                let r: Result<(), String> = (|| {
                    match state {
                        State::StartField => {
                            if newline || end {
                                push_field(&mut record, &mut field, &mut length);
                                state = if end {
                                    State::StartRecord
                                } else {
                                    State::EatCrnl
                                };
                            } else if c == Some('"') {
                                state = State::InQuoted;
                            } else if c == Some(self.delimiter) {
                                push_field(&mut record, &mut field, &mut length);
                            } else {
                                add_char(&mut field, &mut length, c.unwrap())?;
                                state = State::InField;
                            }
                        }
                        State::InField => {
                            if newline || end {
                                push_field(&mut record, &mut field, &mut length);
                                state = if end {
                                    State::StartRecord
                                } else {
                                    State::EatCrnl
                                };
                            } else if c == Some(self.delimiter) {
                                push_field(&mut record, &mut field, &mut length);
                                state = State::StartField;
                            } else {
                                add_char(&mut field, &mut length, c.unwrap())?;
                            }
                        }
                        State::InQuoted => {
                            if let Some(ch) = c {
                                if ch == '"' {
                                    state = State::QuoteInQuoted;
                                } else {
                                    add_char(&mut field, &mut length, ch)?;
                                }
                            }
                        }
                        State::QuoteInQuoted => {
                            if c == Some('"') {
                                add_char(&mut field, &mut length, '"')?;
                                state = State::InQuoted;
                            } else if c == Some(self.delimiter) {
                                push_field(&mut record, &mut field, &mut length);
                                state = State::StartField;
                            } else if newline || end {
                                push_field(&mut record, &mut field, &mut length);
                                state = if end {
                                    State::StartRecord
                                } else {
                                    State::EatCrnl
                                };
                            } else {
                                return Err(format!("'{}' expected after '\"'", self.delimiter));
                            }
                        }
                        State::EatCrnl => {
                            if end {
                                state = State::StartRecord;
                            } else if !newline {
                                return Err("new-line character seen in unquoted field - do you need to open the file with newline=''?".into());
                            }
                        }
                        State::StartRecord => {}
                    }
                    Ok(())
                })();
                if let Err(e) = r {
                    self.done = true;
                    return Some(Err(e));
                }
            }
            if state == State::StartRecord {
                return Some(Ok(record));
            }
        }
        self.done = true;
        if !field.is_empty() || state == State::InQuoted {
            return Some(Err("unexpected end of data".into()));
        }
        None
    }
}

fn malformed(e: String) -> HostError {
    fail(format!("Malformed CSV: {e}"))
}

// ----- presets ---------------------------------------------------------------------------------

fn optional_text(raw: &Map<String, Value>, key: &str) -> Result<Value, HostError> {
    match raw.get(key) {
        None | Some(Value::Null) => Ok(Value::Null),
        Some(Value::String(s)) => Ok(json!(s)),
        Some(_) => Err(fail(format!("Invalid CSV preset: {key} must be a string"))),
    }
}

/// Check a preset and return it with every default filled in (the shape the
/// Python host's `CSVImportPreset.model_dump()` gives).
pub fn validate_preset(raw: &Value) -> Result<Value, HostError> {
    let raw = raw
        .as_object()
        .ok_or_else(|| fail("Invalid CSV preset: expected a JSON object"))?;
    if let Some(key) = raw.keys().find(|k| !PRESET_KEYS.contains(&k.as_str())) {
        return Err(fail(format!("Invalid CSV preset: unexpected field {key}")));
    }
    if raw.get("schema_version").and_then(Value::as_u64) != Some(1) {
        return Err(fail("Preset schema_version must be integer 1"));
    }
    let name = raw.get("name").and_then(Value::as_str).unwrap_or_default();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(fail(
            "Invalid CSV preset: name must contain 1 to 120 characters",
        ));
    }
    let delimiter = raw.get("delimiter").map_or(Some(","), Value::as_str);
    if !matches!(delimiter, Some("," | ";" | "\t")) {
        return Err(fail(
            "Invalid CSV preset: delimiter must be comma, semicolon or tab",
        ));
    }
    let decimal = raw.get("decimal_mark").map_or(Some("."), Value::as_str);
    if !matches!(decimal, Some("." | ",")) {
        return Err(fail("Invalid CSV preset: decimal_mark must be . or ,"));
    }
    if raw.get("seat_angle_reference").and_then(Value::as_str) != Some("bb_to_seat_top_chord") {
        return Err(fail(
            "Invalid CSV preset: seat_angle_reference must be bb_to_seat_top_chord",
        ));
    }
    let raw_columns = raw
        .get("columns")
        .and_then(Value::as_object)
        .ok_or_else(|| fail("Invalid CSV preset: columns must be an object"))?;
    let mut columns = Map::new();
    for (column, binding) in raw_columns {
        let binding = binding.as_object().ok_or_else(|| {
            fail(format!(
                "Invalid CSV preset: binding for {column} must be an object"
            ))
        })?;
        if binding
            .keys()
            .any(|k| !matches!(k.as_str(), "field" | "unit" | "category"))
        {
            let key = binding
                .keys()
                .find(|k| !matches!(k.as_str(), "field" | "unit" | "category"))
                .unwrap();
            return Err(fail(format!(
                "Invalid CSV preset: unexpected binding field {key}"
            )));
        }
        let field = binding
            .get("field")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                fail(format!(
                    "Invalid CSV preset: binding for {column} needs a field"
                ))
            })?;
        let unit = binding
            .get("unit")
            .and_then(Value::as_str)
            .filter(|u| LENGTH_UNITS.contains(u) || ANGLE_UNITS.contains(u))
            .ok_or_else(|| {
                fail(format!(
                    "Invalid CSV preset: binding for {column} needs a supported unit"
                ))
            })?;
        let category = optional_text(binding, "category")?;
        let allowed: &[&str] = if is_angle(field) {
            &ANGLE_UNITS
        } else if LENGTH_FIELDS.contains(&field) {
            &LENGTH_UNITS
        } else {
            return Err(fail(format!("Unsupported numeric geometry field: {field}")));
        };
        if !allowed.contains(&unit) {
            return Err(fail(format!("Unit {unit} is not valid for {field}")));
        }
        columns.insert(
            column.clone(),
            json!({"field": field, "unit": unit, "category": category}),
        );
    }
    let layout = raw.get("layout").map_or(Some("tabular"), Value::as_str);
    let preset = json!({
        "schema_version": 1, "name": name, "delimiter": delimiter, "decimal_mark": decimal,
        "seat_angle_reference": "bb_to_seat_top_chord", "columns": columns,
        "name_column": optional_text(raw, "name_column")?, "layout": layout,
        "label_column": optional_text(raw, "label_column")?, "value_column": optional_text(raw, "value_column")?,
        "unit_column": optional_text(raw, "unit_column")?, "category_column": optional_text(raw, "category_column")?,
    });
    if !matches!(layout, Some("tabular" | "vertical")) {
        return Err(fail(
            "Invalid CSV preset: layout must be tabular or vertical",
        ));
    }
    if strip(name).is_empty() {
        return Err(fail("Preset name must not be blank"));
    }
    let text = |key: &str| preset[key].as_str().map(str::to_owned);
    if layout == Some("vertical") {
        let mut used = vec![text("label_column"), text("value_column")];
        for key in ["unit_column", "category_column"] {
            if !preset[key].is_null() {
                used.push(text(key));
            }
        }
        let distinct: BTreeSet<_> = used.iter().collect();
        if used
            .iter()
            .any(|c| c.as_deref().is_none_or(|c| strip(c).is_empty()))
            || distinct.len() != used.len()
        {
            return Err(fail("Vertical layout requires distinct label and value columns; unit column is optional"));
        }
        if !preset["name_column"].is_null() {
            return Err(fail("Vertical layout does not support a name column"));
        }
    } else if VERTICAL_KEYS[1..].iter().any(|k| !preset[*k].is_null()) {
        return Err(fail("Vertical columns require vertical layout"));
    }
    let bindings: Vec<&Value> = columns_of(&preset).values().collect();
    if bindings.iter().any(|b| !b["category"].is_null())
        && (layout != Some("vertical") || preset["category_column"].is_null())
    {
        return Err(fail(
            "Binding categories require a vertical category column",
        ));
    }
    if columns_of(&preset).keys().any(|c| strip(c).is_empty()) {
        return Err(fail("Column names must not be blank"));
    }
    let targets: Vec<&str> = bindings
        .iter()
        .filter_map(|b| b["field"].as_str())
        .collect();
    if targets.iter().collect::<BTreeSet<_>>().len() != targets.len() {
        return Err(fail("Multiple input columns target the same field"));
    }
    let missing: Vec<String> = REQUIRED
        .iter()
        .filter(|f| !targets.contains(*f))
        .map(|f| f.to_string())
        .collect();
    if !missing.is_empty() {
        return Err(fail(format!(
            "Missing core geometry mappings: {}",
            list_repr(&sorted(missing))
        )));
    }
    if let Some(name_column) = preset["name_column"].as_str() {
        if strip(name_column).is_empty() || columns_of(&preset).contains_key(name_column) {
            return Err(fail(
                "name_column must name a separate, nonblank text column",
            ));
        }
    }
    Ok(preset)
}

fn columns_of(preset: &Value) -> &Map<String, Value> {
    preset["columns"].as_object().expect("validated preset")
}

/// The preset's identity: SHA-256 of the canonical JSON the Python host writes
/// (bindings without a category drop it; a table drops the vertical keys).
pub fn preset_id(preset: &Value) -> String {
    sha256_hex(preset_json(preset).as_bytes())
}

/// Canonical on-disk encoding of a validated import preset.
pub fn preset_json(preset: &Value) -> String {
    let mut data = preset.clone();
    for binding in data["columns"]
        .as_object_mut()
        .into_iter()
        .flat_map(|c| c.values_mut())
    {
        if binding["category"].is_null() {
            binding.as_object_mut().unwrap().remove("category");
        }
    }
    if data["layout"] == "tabular" {
        for key in VERTICAL_KEYS {
            data.as_object_mut().unwrap().remove(key);
        }
    }
    crate::json::canonical(&data)
}

/// The same preset with every length binding in `length` and every angle binding
/// in `angle` (`None` keeps the preset's own unit). The units stay explicit: the
/// user picks them, the file is never inspected to guess one.
pub fn with_units(preset: &Value, length: Option<&str>, angle: Option<&str>) -> Value {
    let mut out = preset.clone();
    for binding in out["columns"]
        .as_object_mut()
        .into_iter()
        .flat_map(|c| c.values_mut())
    {
        let field = binding["field"].as_str().unwrap_or_default();
        let unit = if is_angle(field) { angle } else { length };
        if let Some(unit) = unit {
            binding["unit"] = json!(unit);
        }
    }
    out
}

/// The single unit every length (or angle) binding uses, if they agree.
pub fn uniform_unit(preset: &Value, angle: bool) -> Option<String> {
    let units: BTreeSet<&str> = columns_of(preset)
        .values()
        .filter(|b| is_angle(b["field"].as_str().unwrap_or_default()) == angle)
        .filter_map(|b| b["unit"].as_str())
        .collect();
    (units.len() == 1).then(|| units.into_iter().next().unwrap().to_owned())
}

// ----- import ----------------------------------------------------------------------------------

fn evidence(reference: String, note: &str) -> Value {
    json!({"basis": "imported", "reference": reference, "note": note})
}

fn document(
    row: usize,
    values: Map<String, Value>,
    source_values: Map<String, Value>,
    evidence: Map<String, Value>,
    resources: &Resources,
) -> Result<Value, HostError> {
    let normalized = run(
        "document.normalize",
        json!({"document": {
            "schema_version": 1,
            "units": {"length": "mm", "angle": "deg"},
            "conventions": {"coordinates": "bb_origin_x_forward_y_left_z_up", "seat_angle_reference": "bb_to_seat_top_chord"},
            "geometry": values, "evidence": evidence, "origin_format": "tabular_csv",
        }}),
        resources,
    )
    .map_err(|e| fail(format!("Row {row}: invalid frame geometry: {}", e.message)))?;
    Ok(
        json!({"row": row, "document": normalized["document"], "source_values": source_values, "assumed_fields": normalized["assumed_fields"]}),
    )
}

pub const MAPPED_ROW_MISSING: &str = "Selected CSV row does not exist";
const MAPPED_NUMBER: &str =
    "A mapped CSV column must contain a bare number in mm/degrees with a decimal point";

/// Import one row of the original explicit mm/degree CSV format.
pub fn import_mapped_row(
    text: &str,
    columns: &Map<String, Value>,
    row: i64,
    delimiter: &str,
    resources: &Resources,
) -> Result<Value, HostError> {
    let bad_input = |message: &str| HostError::new("import.csv_input", message);
    if text.chars().count() > MAX_BYTES {
        return Err(bad_input("CSV exceeds the 1,000,000-character limit"));
    }
    let delimiter = match delimiter {
        "," => ',',
        ";" => ';',
        "\t" => '\t',
        _ => return Err(bad_input("Use comma, semicolon or tab delimiter")),
    };
    let row = usize::try_from(row).map_err(|_| bad_input("row must be nonnegative"))?;
    let mut reader = Records::new(text, delimiter);
    let headers = reader.next().transpose().map_err(fail)?.unwrap_or_default();
    if headers.iter().collect::<BTreeSet<_>>().len() != headers.len() {
        return Err(bad_input("Duplicate CSV column names"));
    }
    let targets: BTreeSet<_> = columns.values().filter_map(Value::as_str).collect();
    if !columns.keys().all(|column| headers.contains(column)) {
        return Err(bad_input("Mapped columns absent from CSV"));
    }
    if targets.len() != columns.len() {
        return Err(bad_input("Two columns map to the same field"));
    }
    let fields = bikecraft_core::documents::FIELDS;
    if targets.iter().any(|field| {
        !fields.contains(field)
            || matches!(
                *field,
                "name"
                    | "source_id"
                    | "top_tube"
                    | "down_tube"
                    | "seat_sleeve"
                    | "seat_sleeve_lower"
                    | "seat_slot"
                    | "gussets"
            )
    }) {
        return Err(bad_input("Map only numeric FrameSpec fields"));
    }
    let missing: BTreeSet<_> = REQUIRED
        .into_iter()
        .filter(|field| !targets.contains(field))
        .collect();
    if !missing.is_empty() {
        return Err(bad_input(&format!(
            "Missing core geometry mappings: {}",
            list_repr(&missing.into_iter().collect::<Vec<_>>())
        )));
    }
    let mut selected = None;
    for (index, record) in reader
        .filter(|record| !matches!(record, Ok(cells) if cells.is_empty()))
        .enumerate()
    {
        let cells = record.map_err(|error| {
            if error == "unexpected end of data" {
                bad_input(MAPPED_NUMBER)
            } else {
                fail(error)
            }
        })?;
        if index == row {
            selected = Some(cells);
            break;
        }
    }
    let selected = selected.ok_or_else(|| bad_input(MAPPED_ROW_MISSING))?;
    if selected.len() > headers.len() {
        return Err(bad_input("CSV row has more cells than headers"));
    }
    let digest = sha256_hex(text.as_bytes());
    let mut values = Map::new();
    let mut proof = Map::new();
    for (column, field) in columns {
        let field = field.as_str().expect("checked target");
        let index = headers
            .iter()
            .position(|name| name == column)
            .expect("checked header");
        let cell = selected
            .get(index)
            .map(|value| strip(value))
            .filter(|value| !value.is_empty())
            .ok_or_else(|| bad_input("A mapped CSV column is missing a numeric value"))?;
        // Python accepts underscores between digits in a bare number.
        let bytes = cell.as_bytes();
        if bytes.iter().enumerate().any(|(i, byte)| {
            *byte == b'_'
                && (i == 0
                    || !bytes[i - 1].is_ascii_digit()
                    || !bytes.get(i + 1).is_some_and(u8::is_ascii_digit))
        }) {
            return Err(bad_input(MAPPED_NUMBER));
        }
        let number = cell
            .replace('_', "")
            .parse::<f64>()
            .map_err(|_| bad_input(MAPPED_NUMBER))?;
        if !number.is_finite() {
            return Err(fail("Mapped CSV numbers must be finite"));
        }
        values.insert(field.to_owned(), json!(number));
        proof.insert(
            field.to_owned(),
            evidence(
                format!("csv-sha256:{digest};row={row};column={column}"),
                "CSV row is zero-based after the header; numeric values require mm/degrees.",
            ),
        );
    }
    values.insert("name".into(), json!("Imported CSV geometry"));
    values.insert("source_id".into(), json!("user-csv"));
    let imported = document(row, values, Map::new(), proof, resources)?;
    let spec = &imported["document"]["geometry"];
    let defaulted_fields: BTreeSet<_> = fields
        .iter()
        .copied()
        // These sparse maps are not geometry evidence fields or CSV inputs.
        // The compatibility report still counts their defaults.
        .chain(["parts_used", "member_materials"])
        .filter(|field| !targets.contains(field) && !matches!(*field, "name" | "source_id"))
        .collect();
    Ok(json!({
        "document": imported["document"],
        "spec": spec,
        "imported_fields": targets,
        "defaulted_fields": defaulted_fields,
        "ignored_columns": sorted(headers.into_iter().filter(|name| !columns.contains_key(name))),
        "units": "mm / degrees, explicitly required; no conversion",
        "warning": "Defaults for tubing, bend and interfaces are demonstration choices. Review before building. This imports tabular geometry only, not a complete .bcad file. seat_angle must be the BB-to-seat-top chord, not the upper tangent.",
    }))
}

fn note(raw: &str, unit: &str, field: &str) -> String {
    format!(
        "Input {} in {unit}; normalized to {}.",
        repr(raw),
        if is_angle(field) { "deg" } else { "mm" }
    )
}

/// Import rows of a CSV text with a validated preset (see [`validate_preset`]).
/// `rows` are zero-based data rows after the header, in the order wanted; `None`
/// imports every row (at most [`MAX_ROWS`]). An error in any selected row fails
/// the whole call. The result has the Python host's shape: `preset_id`,
/// `csv_sha256`, `results` (`row`, `document`, `assumed_fields`),
/// `ignored_columns`, `units`, `warnings` and `imported_fields`.
pub fn import(
    csv_text: &str,
    preset: &Value,
    rows: Option<&[usize]>,
    resources: &Resources,
) -> Result<Value, HostError> {
    if csv_text.len() > MAX_BYTES {
        return Err(fail("CSV exceeds the 1,000,000-byte limit"));
    }
    if let Some(rows) = rows {
        if rows.is_empty() || rows.len() > MAX_ROWS {
            return Err(fail("Select between 1 and 100 rows"));
        }
        if rows.iter().collect::<BTreeSet<_>>().len() != rows.len() {
            return Err(fail("Duplicate row selections are not supported"));
        }
    }
    let mut out = if preset["layout"] == "vertical" {
        vertical(csv_text, preset, rows, resources)?
    } else {
        tabular(csv_text, preset, rows, resources)?
    };
    out["imported_fields"] = json!(sorted(
        columns_of(preset)
            .values()
            .filter_map(|b| b["field"].as_str().map(str::to_owned))
    ));
    Ok(out)
}

fn delimiter(preset: &Value) -> char {
    preset["delimiter"]
        .as_str()
        .and_then(|d| d.chars().next())
        .unwrap_or(',')
}

fn decimal(preset: &Value) -> char {
    preset["decimal_mark"]
        .as_str()
        .and_then(|d| d.chars().next())
        .unwrap_or('.')
}

fn tabular(
    csv_text: &str,
    preset: &Value,
    rows: Option<&[usize]>,
    resources: &Resources,
) -> Result<Value, HostError> {
    let text = csv_text.strip_prefix('\u{feff}').unwrap_or(csv_text);
    let mut reader = Records::new(text, delimiter(preset));
    let columns = columns_of(preset);
    let name_column = preset["name_column"].as_str();
    let mut required: BTreeSet<String> = columns.keys().cloned().collect();
    if let Some(n) = name_column {
        required.insert(n.to_owned());
    }
    let headers = reader
        .next()
        .transpose()
        .map_err(malformed)?
        .unwrap_or_default();
    if headers.iter().collect::<BTreeSet<_>>().len() != headers.len() {
        return Err(fail("Duplicate CSV column names"));
    }
    let missing: Vec<String> = required
        .iter()
        .filter(|c| !headers.contains(*c))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Err(fail(format!(
            "Mapped columns absent from CSV: {}",
            list_repr(&missing)
        )));
    }
    let requested: Option<BTreeSet<usize>> = rows.map(|r| r.iter().copied().collect());
    let mut selected: HashMap<usize, HashMap<String, String>> = HashMap::new();
    let mut order = Vec::new();
    let mut index = 0usize;
    for cells in reader {
        let cells = cells.map_err(malformed)?;
        // DictReader skips blank lines without counting them.
        if cells.is_empty() {
            continue;
        }
        let row = index;
        index += 1;
        if requested.as_ref().is_some_and(|r| !r.contains(&row)) {
            continue;
        }
        if selected.len() >= MAX_ROWS {
            return Err(fail("More than 100 rows; select a smaller batch"));
        }
        if cells.len() != headers.len() {
            return Err(fail(format!("Row {row}: cell count does not match header")));
        }
        selected.insert(row, headers.iter().cloned().zip(cells).collect());
        order.push(row);
        if requested
            .as_ref()
            .is_some_and(|r| r.len() == selected.len())
        {
            break;
        }
    }
    if let Some(requested) = &requested {
        let absent: Vec<usize> = requested
            .iter()
            .filter(|r| !selected.contains_key(r))
            .copied()
            .collect();
        if !absent.is_empty() {
            let list: Vec<String> = absent.iter().map(usize::to_string).collect();
            return Err(fail(format!(
                "Selected rows do not exist: [{}]",
                list.join(", ")
            )));
        }
    }
    if selected.is_empty() {
        return Err(fail("CSV contains no selected data rows"));
    }
    let digest = sha256_hex(csv_text.as_bytes());
    let identifier = preset_id(preset);
    let mark = decimal(preset);
    let mut results = Vec::new();
    for row in rows.map_or(order, <[usize]>::to_vec) {
        let record = &selected[&row];
        let mut values = Map::new();
        let mut source_values = Map::new();
        let mut proof = Map::new();
        for (column, binding) in columns {
            let (field, unit) = (
                binding["field"].as_str().unwrap(),
                binding["unit"].as_str().unwrap(),
            );
            let number = parse_number(&record[column], mark)
                .map_err(|e| fail(format!("Row {row}, column {column}: {e}")))?;
            let normalized_value = json!(number * factor(unit));
            values.insert(field.into(), normalized_value.clone());
            source_values.insert(field.into(), normalized_value);
            proof.insert(
                field.into(),
                evidence(
                    format!(
                        "csv-sha256:{digest};row={row};column={column};preset-sha256:{identifier}"
                    ),
                    &note(&record[column], unit, field),
                ),
            );
        }
        values.insert("source_id".into(), json!("user-csv"));
        let name = name_column.map_or_else(
            || format!("Imported CSV geometry — row {row}"),
            |n| strip(&record[n]).to_owned(),
        );
        if name.is_empty() {
            return Err(fail(format!("Row {row}: name is empty")));
        }
        values.insert("name".into(), json!(name));
        if let Some(n) = name_column {
            proof.insert(
                "name".into(),
                evidence(
                    format!("csv-sha256:{digest};row={row};column={n};preset-sha256:{identifier}"),
                    "",
                ),
            );
        }
        results.push(document(row, values, source_values, proof, resources)?);
    }
    Ok(json!({
        "preset_id": identifier, "csv_sha256": digest, "results": results,
        "ignored_columns": sorted(headers.into_iter().filter(|h| !required.contains(h))),
        "units": {"length": "mm", "angle": "deg"},
        "warnings": [
            "Tabular import only; this is not a .bcad parser.",
            "Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent.",
            "Assumed fields remain demonstration defaults and require review.",
        ],
    }))
}

fn vertical(
    csv_text: &str,
    preset: &Value,
    rows: Option<&[usize]>,
    resources: &Resources,
) -> Result<Value, HostError> {
    if rows.is_some_and(|r| r != [0]) {
        return Err(fail("Vertical CSV contains only model row 0"));
    }
    let text = csv_text.strip_prefix('\u{feff}').unwrap_or(csv_text);
    let mut reader = Records::new(text, delimiter(preset));
    let columns = columns_of(preset);
    let column = |key: &str| preset[key].as_str().map(str::to_owned);
    let mut required: BTreeSet<String> = [column("label_column"), column("value_column")]
        .into_iter()
        .flatten()
        .collect();
    required.extend(column("unit_column"));
    required.extend(column("category_column"));
    let headers: Vec<String> = reader
        .next()
        .transpose()
        .map_err(malformed)?
        .unwrap_or_default()
        .iter()
        .map(|h| strip(h).to_owned())
        .collect();
    if headers.iter().collect::<BTreeSet<_>>().len() != headers.len() {
        return Err(fail("Duplicate CSV column names"));
    }
    let missing: Vec<String> = required
        .iter()
        .filter(|c| !headers.contains(*c))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Err(fail(format!(
            "Mapped columns absent from CSV: {}",
            list_repr(&missing)
        )));
    }
    let position = |key: &str| column(key).and_then(|c| headers.iter().position(|h| *h == c));
    let (label_index, value_index) = (
        position("label_column").unwrap(),
        position("value_column").unwrap(),
    );
    let (unit_index, category_index) = (position("unit_column"), position("category_column"));
    let mark = decimal(preset);
    // label -> (value, unit, source rows), in first-seen order.
    let mut found: Vec<(String, String, Option<String>, Vec<usize>)> = Vec::new();
    for (row, cells) in reader.enumerate() {
        let cells = cells.map_err(malformed)?;
        if cells.is_empty() || cells.len() <= label_index {
            continue;
        }
        let label = strip(&cells[label_index]).to_owned();
        let Some(binding) = columns.get(&label) else {
            continue;
        };
        if let Some(category) = binding["category"].as_str() {
            let actual = category_index.and_then(|i| cells.get(i)).map(|c| strip(c));
            if actual != Some(category) {
                continue;
            }
        }
        if cells.len() != headers.len() {
            return Err(fail(format!("Row {row}: cell count does not match header")));
        }
        let value = strip(&cells[value_index]).to_owned();
        let unit = unit_index.map(|i| strip(&cells[i]).to_owned());
        let expected = binding["unit"].as_str().unwrap();
        if let Some(unit) = &unit {
            if unit != if expected == "deg" { "°" } else { expected } {
                return Err(fail(format!(
                    "Row {row}, label {label}: unit does not match preset {expected}"
                )));
            }
        }
        if let Some(earlier) = found.iter_mut().find(|f| f.0 == label) {
            let same = parse_number(&value, mark)
                .and_then(|a| parse_number(&earlier.1, mark).map(|b| a == b))
                .map_err(|e| fail(format!("Row {row}, label {label}: {e}")))?;
            if !same || unit != earlier.2 {
                return Err(fail(format!("Conflicting duplicate label: {label}")));
            }
            earlier.3.push(row);
            continue;
        }
        found.push((label, value, unit, vec![row]));
    }
    let absent: Vec<String> = columns
        .keys()
        .filter(|l| !found.iter().any(|f| &f.0 == *l))
        .cloned()
        .collect();
    if !absent.is_empty() {
        return Err(fail(format!(
            "Mapped labels absent from CSV: {}",
            list_repr(&sorted(absent))
        )));
    }
    let digest = sha256_hex(csv_text.as_bytes());
    let identifier = preset_id(preset);
    let mut values = Map::new();
    let mut source_values = Map::new();
    let mut proof = Map::new();
    for (label, binding) in columns {
        let (_, raw, _, source_rows) = found.iter().find(|f| &f.0 == label).unwrap();
        let (field, unit) = (
            binding["field"].as_str().unwrap(),
            binding["unit"].as_str().unwrap(),
        );
        let number = parse_number(raw, mark)
            .map_err(|e| fail(format!("Row {}, label {label}: {e}", source_rows[0])))?;
        let normalized_value = json!(number * factor(unit));
        values.insert(field.into(), normalized_value.clone());
        source_values.insert(field.into(), normalized_value);
        let list: Vec<String> = source_rows.iter().map(usize::to_string).collect();
        proof.insert(
            field.into(),
            evidence(
                format!(
                    "csv-sha256:{digest};rows={};label={label};preset-sha256:{identifier}",
                    list.join(",")
                ),
                &note(raw, unit, field),
            ),
        );
    }
    values.insert("source_id".into(), json!("user-csv"));
    values.insert("name".into(), json!("Imported CSV geometry — row 0"));
    let result = document(0, values, source_values, proof, resources)?;
    let duplicates = sorted(found.iter().filter(|f| f.3.len() > 1).map(|f| f.0.clone()));
    let mut warnings = Vec::new();
    if !duplicates.is_empty() {
        warnings.push(format!(
            "Identical duplicate labels retained: {}",
            list_repr(&duplicates)
        ));
    }
    warnings.extend(
        [
            "Vertical CSV import only; this is not a .bcad parser.",
            "Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent.",
            "Assumed fields remain demonstration defaults and require review.",
        ]
        .map(String::from),
    );
    Ok(json!({
        "preset_id": identifier, "csv_sha256": digest, "results": [result],
        "ignored_columns": sorted(headers.into_iter().filter(|h| !required.contains(h))),
        "units": {"length": "mm", "angle": "deg"}, "warnings": warnings,
    }))
}

/// Decode a CSV file's bytes as UTF-8 text (a leading BOM stays; [`import`]
/// skips it and hashes the text as read).
pub fn decode(bytes: &[u8]) -> Result<String, HostError> {
    if bytes.len() > MAX_BYTES {
        return Err(fail("CSV exceeds the 1,000,000-byte limit"));
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| fail("CSV must be UTF-8 text"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

    fn read(path: &str) -> String {
        std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()
    }

    fn resources() -> Resources {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    fn builtin(id: &str) -> Value {
        validate_preset(
            &serde_json::from_str(BUILTIN.iter().find(|b| b.0 == id).unwrap().1).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn builtin_presets_match_the_repository_examples() {
        for (id, text) in BUILTIN {
            let example: Value =
                serde_json::from_str(&read(&format!("examples/import-presets/{id}.json"))).unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(text).unwrap(),
                example,
                "{id}"
            );
        }
    }

    #[test]
    fn preset_ids_match_the_python_host() {
        // `bikecraft.presets.preset_id` of the two example presets.
        assert_eq!(
            preset_id(&builtin("geometry-table-v1")),
            "4a94e5e35dead4f0c11499aeb54b1e9691f9d71d20c51d7ca0c9ee71470431be"
        );
        assert_eq!(
            preset_id(&builtin("vertical-export-it")),
            "d71408873f36271e3cb6ecd275f4a8ddd1e33494d1b9cd73f61efc617c680e06"
        );
    }

    #[test]
    fn batch_import_keeps_order_hashes_and_evidence() {
        let resources = resources();
        let preset = builtin("geometry-table-v1");
        let csv = read("examples/geometry-table-multi.csv");
        let all = import(&csv, &preset, None, &resources).unwrap();
        assert_eq!(
            all["csv_sha256"],
            "aa7225f465d26d7fb9a2d62eec8c6ea71c9c7f8da5b2353374bbcf27f5c8e495"
        );
        let rows: Vec<_> = all["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["row"].as_u64().unwrap())
            .collect();
        assert_eq!(rows, [0, 1]);
        assert_eq!(all["results"][1]["document"]["geometry"]["reach"], 402.0);
        assert_eq!(
            all["results"][0]["document"]["evidence"]["reach"],
            json!({"basis": "imported", "note": "Input '382' in mm; normalized to mm.",
                "reference": "csv-sha256:aa7225f465d26d7fb9a2d62eec8c6ea71c9c7f8da5b2353374bbcf27f5c8e495;row=0;column=Reach;preset-sha256:4a94e5e35dead4f0c11499aeb54b1e9691f9d71d20c51d7ca0c9ee71470431be"})
        );
        assert_eq!(
            all["results"][0]["assumed_fields"]
                .as_array()
                .unwrap()
                .len(),
            24
        );
        let reversed = import(&csv, &preset, Some(&[1, 0]), &resources).unwrap();
        assert_eq!(reversed["results"][0]["row"], 1);
        let missing = import(&csv, &preset, Some(&[3]), &resources).unwrap_err();
        assert_eq!(missing.message, "Selected rows do not exist: [3]");
    }

    #[test]
    fn inch_and_centimetre_units_convert_to_millimetres() {
        let resources = resources();
        let preset = with_units(&builtin("geometry-table-v1"), Some("in"), None);
        let csv = "Reach,Stack,HA,HT,SA,ST,CS,Drop\n15.04,23.62,69.5,6.1,74,19.69,16.54,3.35\n";
        let out = import(csv, &preset, None, &resources).unwrap();
        let g = &out["results"][0]["document"]["geometry"];
        assert!((g["reach"].as_f64().unwrap() - 382.016).abs() < 1e-9);
        assert_eq!(g["head_angle"], 69.5);
        assert_eq!(
            out["results"][0]["document"]["evidence"]["reach"]["note"],
            "Input '15.04' in in; normalized to mm."
        );
        assert_ne!(
            out["preset_id"],
            json!(preset_id(&builtin("geometry-table-v1")))
        );
        assert_eq!(uniform_unit(&preset, false).as_deref(), Some("in"));
        let cm = with_units(&builtin("geometry-table-v1"), Some("cm"), Some("rad"));
        assert_eq!(uniform_unit(&cm, true).as_deref(), Some("rad"));
        // A table in millimetres read as inches is out of range for the core.
        let wrong = import(
            &read("examples/geometry-table.csv"),
            &preset,
            None,
            &resources,
        )
        .unwrap_err();
        assert!(
            wrong.message.starts_with("Row 0: invalid frame geometry"),
            "{}",
            wrong.message
        );
    }

    #[test]
    fn vertical_export_imports_one_model() {
        let resources = resources();
        let out = import(
            &read("examples/import-presets/vertical-export-it-numeric.csv"),
            &builtin("vertical-export-it"),
            None,
            &resources,
        )
        .unwrap();
        assert_eq!(
            out["results"][0]["document"]["geometry"]["fork_length"],
            378.0
        );
        assert_eq!(
            out["ignored_columns"],
            json!(["Determinante /Determinato", "Note"])
        );
        assert_eq!(
            out["warnings"][0],
            "Identical duplicate labels retained: ['Angolo tubo sterzo']"
        );
    }

    #[test]
    fn length_fields_match_the_python_host() {
        let python = read("src/bikecraft/presets.py");
        let line = python
            .lines()
            .find_map(|l| l.strip_prefix("LENGTH_FIELDS=set('"))
            .unwrap();
        let mut expected: Vec<&str> = line
            .split('\'')
            .next()
            .unwrap()
            .split_whitespace()
            .collect();
        let mut ours = LENGTH_FIELDS.to_vec();
        expected.sort_unstable();
        ours.sort_unstable();
        assert_eq!(ours, expected);
    }

    #[test]
    fn malformed_and_ambiguous_input_is_refused() {
        let resources = resources();
        let preset = builtin("geometry-table-v1");
        let head = "Reach,Stack,HA,HT,SA,ST,CS,Drop\n";
        for (cells, message) in [
            (
                "382mm,600,69.5,155,74,500,420,85",
                "Row 0, column Reach: Expected a bare decimal number",
            ),
            (
                "382,600,69.5,155,74,500,420",
                "Row 0: cell count does not match header",
            ),
            (
                "\"382\"x,600,69.5,155,74,500,420,85",
                "Malformed CSV: ',' expected after '\"'",
            ),
        ] {
            let error = import(&format!("{head}{cells}\n"), &preset, None, &resources).unwrap_err();
            assert!(
                error.message.starts_with(message),
                "{} vs {message}",
                error.message
            );
        }
        assert_eq!(
            import("Reach,Stack\n1,2\n", &preset, None, &resources)
                .unwrap_err()
                .message,
            "Mapped columns absent from CSV: ['CS', 'Drop', 'HA', 'HT', 'SA', 'ST']"
        );
        assert_eq!(parse_number(" 1,5e2 ", ','), Ok(150.));
        assert!(parse_number("1.000,5", ',').is_err());
        assert!(parse_number(".", '.').is_err());
        let mut bad = builtin("geometry-table-v1");
        bad["columns"]["HA"]["unit"] = json!("mm");
        assert_eq!(
            validate_preset(&bad).unwrap_err().message,
            "Unit mm is not valid for head_angle"
        );
    }

    #[test]
    fn field_limit_applies_per_logical_field() {
        // Three 50,000-character fields on one row exceed FIELD_LIMIT (131,072)
        // combined, but each logical field fits.
        let wide = "a".repeat(50_000);
        let row = format!("{wide},{wide},{wide}\n");
        let parsed = Records::new(&row, ',').collect::<Vec<_>>();
        assert_eq!(parsed, vec![Ok(vec![wide.clone(), wide.clone(), wide])]);

        // A single quoted field spread across physical lines must still fail
        // once its total character count exceeds FIELD_LIMIT.
        let line = "b".repeat(20_000);
        let multiline = format!("\"{}\"\n", vec![line; 10].join("\n"));
        let err = Records::new(&multiline, ',').next().unwrap().unwrap_err();
        assert_eq!(
            err,
            format!("field larger than field limit ({FIELD_LIMIT})")
        );
    }
}
