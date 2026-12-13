//! One validator for parts, with three profiles (study §1.3, §3.5).
//!
//! Every issue has a stable `code`, a JSON pointer `path`, an English
//! `message` and a `fix`. Codes and paths are the contract; the app
//! translates the message.
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};

use super::kinds::{self, CATALOG_KINDS};
use super::{digest, BUNDLE_FORMAT, FORMAT_VERSION, PART_FORMAT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// Half-filled parts and agent drafts: JSON types and units only. Every
    /// readiness problem is a warning, so nothing blocks saving.
    Draft,
    /// Parts that can be used in projects (`status: ready`).
    Local,
    /// Public records for the Community catalog: `Local` plus §3.5.
    Contribution,
}

impl Profile {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "draft" => Some(Self::Draft),
            "local" => Some(Self::Local),
            "contribution" => Some(Self::Contribution),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Local => "local",
            Self::Contribution => "contribution",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub path: String,
    pub message: String,
    /// Always filled: the specific advice, else the default of the code.
    pub fix: String,
}

/// The advice of an issue that has no more specific one.
fn default_fix(code: &str) -> &'static str {
    match code {
        "invalid_type" => "Use the type the format gives this field.",
        "invalid_value" => "Use a value the format allows here.",
        "not_positive" => "Enter a value above zero.",
        "missing_field" => "Fill it in before marking the part ready.",
        "unknown_source" => "Add the source to sources, or cite one that is listed.",
        "duplicate_source" => "Keep one of the two.",
        "unknown_path" => "Use the dotted field name, for example thickness.1.",
        "unknown_kind" => "Use one of the part kinds.",
        "wrong_format" => "Open a BikeCraft part or parts bundle.",
        "impossible_value" => "Check the value and its datum.",
        _ => "Correct this value, then validate again.",
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub valid: bool,
    pub profile: &'static str,
    /// `sha256:<hex>` of the canonical record and sources, when both parse.
    pub digest: Option<String>,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

struct Check {
    profile: Profile,
    errors: Vec<Issue>,
    warnings: Vec<Issue>,
}

impl Check {
    fn push(&mut self, error: bool, code: &'static str, path: &str, message: String, fix: &str) {
        let issue = Issue {
            code,
            path: path.into(),
            message,
            fix: if fix.is_empty() {
                default_fix(code)
            } else {
                fix
            }
            .into(),
        };
        if error {
            self.errors.push(issue);
        } else {
            self.warnings.push(issue);
        }
    }
    /// Wrong JSON types, unknown fields, unsupported formats: every profile.
    fn error(&mut self, code: &'static str, path: &str, message: impl Into<String>, fix: &str) {
        self.push(true, code, path, message.into(), fix);
    }
    /// Needed for a ready part; a warning in a draft.
    fn ready(&mut self, code: &'static str, path: &str, message: impl Into<String>, fix: &str) {
        let error = self.profile != Profile::Draft;
        self.push(error, code, path, message.into(), fix);
    }
    /// Needed for a contribution only.
    fn public(&mut self, code: &'static str, path: &str, message: impl Into<String>, fix: &str) {
        if self.profile == Profile::Contribution {
            self.push(true, code, path, message.into(), fix);
        }
    }
    fn warn(&mut self, code: &'static str, path: &str, message: impl Into<String>, fix: &str) {
        self.push(false, code, path, message.into(), fix);
    }
    fn public_text(&self) -> bool {
        self.profile == Profile::Contribution
    }
}

fn pointer(base: &str, key: &str) -> String {
    format!("{base}/{}", key.replace('~', "~0").replace('/', "~1"))
}

/// `group.name` or `array.index` to a JSON pointer under `/record`.
fn field_pointer(field: &str) -> String {
    format!("/record/{}", field.replace('.', "/"))
}

fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && (1..=12).contains(&text[5..7].parse::<u8>().unwrap_or(0))
        && (1..=31).contains(&text[8..10].parse::<u8>().unwrap_or(0))
}

/// Lowercase letters, digits and single hyphens, as user and Community ids.
/// The longest user or Community id: `user:<id>` fits the 80-byte stock reference.
pub const SLUG_MAX: usize = 75;

/// Lowercase letters, digits and single hyphens, at most [`SLUG_MAX`] bytes.
pub fn is_slug(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= SLUG_MAX
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn unknown_fields(c: &mut Check, object: &Map<String, Value>, allowed: &[&str], base: &str) {
    for key in object.keys().filter(|k| !allowed.contains(&k.as_str())) {
        c.error(
            "unknown_field",
            &pointer(base, key),
            format!("{key} is not a field of this record."),
            "Remove it or check the spelling.",
        );
    }
}

fn optional_string(c: &mut Check, object: &Map<String, Value>, key: &str, base: &str) {
    if let Some(value) = object.get(key).filter(|v| !v.is_null()) {
        if !value.is_string() {
            c.error(
                "invalid_type",
                &pointer(base, key),
                format!("{key} must be text."),
                "",
            );
        }
    }
}

fn nonempty<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    object
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
}

fn required_text(c: &mut Check, object: &Map<String, Value>, key: &str, base: &str, what: &str) {
    optional_string(c, object, key, base);
    if object
        .get(key)
        .is_some_and(|v| !v.is_string() && !v.is_null())
    {
        return;
    }
    if nonempty(object, key).is_none() {
        c.ready(
            "missing_field",
            &pointer(base, key),
            format!("{what} is missing."),
            "Fill it in before marking the part ready.",
        );
    }
}

fn check_date(c: &mut Check, object: &Map<String, Value>, key: &str, base: &str, required: bool) {
    match object.get(key).filter(|v| !v.is_null()) {
        Some(Value::String(text)) if is_date(text) => {}
        Some(_) => c.error(
            "invalid_value",
            &pointer(base, key),
            format!("{key} must be a date written YYYY-MM-DD."),
            "For example 2026-12-13.",
        ),
        None if required => c.ready(
            "missing_field",
            &pointer(base, key),
            format!("{key} is missing."),
            "Add the date as YYYY-MM-DD.",
        ),
        None => {}
    }
}

const SOURCE_FIELDS: &[&str] = &[
    "id",
    "kind",
    "title",
    "reviewed_on",
    "url",
    "sha256",
    "filename",
    "page_numbering",
    "redistribution",
    "tube_supplier",
    "catalog_year",
    "catalog_status",
    "official",
    "publisher",
    "published_on",
    "edition",
    "measurement",
];
const MEASUREMENT_FIELDS: &[&str] = &[
    "instrument",
    "method",
    "resolution_mm",
    "uncertainty_mm",
    "datum",
    "covers",
];

/// The kind of each well-formed source, by id.
fn check_sources<'a>(c: &mut Check, sources: &'a Value) -> BTreeMap<&'a str, &'a str> {
    let mut kinds = BTreeMap::new();
    let Some(list) = sources.as_array() else {
        if sources.is_null() {
            c.ready(
                "missing_field",
                "/sources",
                "The part has no sources.",
                "Add a document, measurement or design source.",
            );
        } else {
            c.error("invalid_type", "/sources", "sources must be a list.", "");
        }
        return kinds;
    };
    for (index, source) in list.iter().enumerate() {
        let base = format!("/sources/{index}");
        let Some(s) = source.as_object() else {
            c.error("invalid_type", &base, "A source must be an object.", "");
            continue;
        };
        unknown_fields(c, s, SOURCE_FIELDS, &base);
        let kind = match s.get("kind") {
            None => "document",
            Some(Value::String(k))
                if matches!(k.as_str(), "document" | "measurement" | "design") =>
            {
                k.as_str()
            }
            Some(_) => {
                c.error(
                    "invalid_value",
                    &format!("{base}/kind"),
                    "A source kind is document, measurement or design.",
                    "",
                );
                "document"
            }
        };
        match nonempty(s, "id") {
            Some(id) if kinds.insert(id, kind).is_some() => c.error(
                "duplicate_source",
                &format!("{base}/id"),
                format!("Source id {id} is used twice."),
                "Give each source its own id.",
            ),
            Some(_) => {}
            None => c.error(
                "missing_field",
                &format!("{base}/id"),
                "A source needs an id.",
                "",
            ),
        }
        for key in [
            "url",
            "filename",
            "page_numbering",
            "redistribution",
            "tube_supplier",
            "publisher",
            "edition",
        ] {
            optional_string(c, s, key, &base);
        }
        // Parts travel into projects and bundles; a local folder must not.
        if s.get("filename")
            .and_then(Value::as_str)
            .is_some_and(|f| f.contains(['/', '\\']))
        {
            c.error(
                "invalid_value",
                &format!("{base}/filename"),
                "filename is the file name only, without its folder.",
                "Keep the last part, for example acme-2025.pdf.",
            );
        }
        required_text(c, s, "title", &base, "The source title");
        check_date(c, s, "reviewed_on", &base, true);
        check_date(c, s, "published_on", &base, false);
        if let Some(hash) = s.get("sha256").filter(|v| !v.is_null()) {
            if !hash.as_str().is_some_and(|h| {
                h.len() == 64
                    && h.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            }) {
                c.error(
                    "invalid_value",
                    &format!("{base}/sha256"),
                    "sha256 must be 64 lowercase hex digits.",
                    "",
                );
            }
        }
        if s.get("catalog_year")
            .filter(|v| !v.is_null())
            .is_some_and(|y| y.as_i64().is_none_or(|y| y < 1900))
        {
            c.error(
                "invalid_value",
                &format!("{base}/catalog_year"),
                "catalog_year must be a year from 1900.",
                "",
            );
        }
        if s.get("catalog_status")
            .filter(|v| !v.is_null())
            .is_some_and(|v| v != "current" && v != "archived")
        {
            c.error(
                "invalid_value",
                &format!("{base}/catalog_status"),
                "catalog_status is current or archived.",
                "",
            );
        }
        let official = s.get("official").filter(|v| !v.is_null());
        if official.is_some_and(|v| !v.is_boolean()) {
            c.error(
                "invalid_type",
                &format!("{base}/official"),
                "official must be true or false.",
                "",
            );
        }
        let url = nonempty(s, "url");
        if let Some(url) = url {
            check_url(c, url, &format!("{base}/url"));
        }
        let measurement = s.get("measurement").filter(|v| !v.is_null());
        if measurement.is_some() && kind != "measurement" {
            c.error(
                "invalid_value",
                &format!("{base}/measurement"),
                "Only a measurement source has measurement details.",
                "Set kind to measurement or remove the details.",
            );
        }
        match kind {
            "measurement" => {
                check_measurement(c, measurement, &format!("{base}/measurement"));
                if official.is_some_and(|v| v != false) {
                    c.public(
                        "invalid_value",
                        &format!("{base}/official"),
                        "A measurement is not an official document.",
                        "Set official to false.",
                    );
                }
            }
            "design" => c.public(
                "design_source",
                &base,
                "My design values stay local and cannot be shared.",
                "Replace the value with a document or a measurement.",
            ),
            _ => {
                if url.is_none()
                    && nonempty(s, "page_numbering").is_none()
                    && nonempty(s, "filename").is_none()
                {
                    c.warn(
                        "source_locator_missing",
                        &base,
                        "The document has no link, page or file name.",
                        "Add where the value can be read again.",
                    );
                }
                if !url.is_some_and(|u| u.starts_with("https://"))
                    || nonempty(s, "page_numbering").is_none()
                {
                    c.public(
                        "source_locator_missing",
                        &base,
                        "A shared document needs an https link and a page or section.",
                        "Add the URL and the page or section.",
                    );
                }
                if official == Some(&Value::Bool(false)) && nonempty(s, "publisher").is_none() {
                    c.public(
                        "missing_field",
                        &format!("{base}/publisher"),
                        "A third-party document needs its publisher.",
                        "",
                    );
                }
            }
        }
        if official.is_none() {
            c.public(
                "official_unset",
                &format!("{base}/official"),
                "Say whether the source is official.",
                "Set official to true for the maker's own document, false otherwise.",
            );
        }
        if c.public_text() {
            // Hashes, ids and dates can contain long digit runs.
            if let Some(id) = s.get("id").and_then(Value::as_str) {
                check_contact(c, id, &pointer(&base, "id"), false);
            }
            for (key, value) in s {
                let free = !matches!(
                    key.as_str(),
                    "url" | "sha256" | "id" | "reviewed_on" | "published_on"
                );
                if let Some(text) = value.as_str().filter(|_| free) {
                    check_text(c, text, &pointer(&base, key));
                }
            }
        }
    }
    kinds
}

fn check_measurement(c: &mut Check, measurement: Option<&Value>, base: &str) {
    let Some(m) = measurement.and_then(Value::as_object) else {
        if measurement.is_some() {
            c.error(
                "invalid_type",
                base,
                "Measurement details must be an object.",
                "",
            );
        } else {
            c.ready(
                "missing_field",
                base,
                "A measurement source needs its instrument and method.",
                "Add the instrument, method, resolution and uncertainty.",
            );
        }
        return;
    };
    unknown_fields(c, m, MEASUREMENT_FIELDS, base);
    required_text(c, m, "instrument", base, "The instrument");
    required_text(c, m, "method", base, "The method");
    if m.get("datum").is_some_and(|v| !v.is_string()) {
        c.error(
            "invalid_type",
            &pointer(base, "datum"),
            "datum must be text.",
            "",
        );
    }
    if c.public_text() {
        for key in ["instrument", "method", "datum"] {
            if let Some(text) = m.get(key).and_then(Value::as_str) {
                check_text(c, text, &pointer(base, key));
            }
        }
        let covers = m.get("covers").and_then(Value::as_array);
        for (index, field) in covers.into_iter().flatten().enumerate() {
            if let Some(text) = field.as_str() {
                check_text(c, text, &format!("{base}/covers/{index}"));
            }
        }
    }
    // The record values the reading covers, as dotted fields (thickness.1).
    if m.get("covers").is_some_and(|v| {
        !v.as_array()
            .is_some_and(|l| l.iter().all(|f| f.as_str().is_some_and(|f| !f.is_empty())))
    }) {
        c.error(
            "invalid_type",
            &pointer(base, "covers"),
            "covers lists the dotted fields the reading covers.",
            "For example [\"thickness.1\", \"lengths.2\"].",
        );
    }
    for key in ["resolution_mm", "uncertainty_mm"] {
        match m.get(key) {
            Some(v) if v.as_f64().is_some_and(|x| x.is_finite() && x > 0.) => {}
            Some(_) => c.error(
                "invalid_value",
                &pointer(base, key),
                format!("{key} must be a positive number of millimetres."),
                "",
            ),
            None => {
                let message = if key == "uncertainty_mm" {
                    "The uncertainty is missing. Resolution alone does not establish it."
                } else {
                    "The instrument resolution is missing."
                };
                c.warn(
                    "uncertainty_missing",
                    &pointer(base, key),
                    message,
                    "Estimate it in mm.",
                );
                c.public(
                    "uncertainty_missing",
                    &pointer(base, key),
                    message,
                    "A shared measurement states resolution and uncertainty.",
                );
            }
        }
    }
}

/// A source link, every profile: a web address without credentials. Local
/// paths (`file:`, `C:\…`) would travel into projects and bundles. A shared
/// link also uses https.
fn check_url(c: &mut Check, url: &str, path: &str) {
    // Same pattern as the JSON Schema: `^https?://`.
    let lower = url.to_ascii_lowercase();
    let Some(rest) = ["https://", "http://"]
        .iter()
        .find_map(|p| url.starts_with(p).then(|| &lower[p.len()..]))
    else {
        c.error(
            "invalid_value",
            path,
            "url is a web address starting with https://.",
            "For a file on this device, put its name only in filename.",
        );
        return;
    };
    if !url.starts_with("https://") {
        c.public(
            "insecure_url",
            path,
            "Shared links use https.",
            "Use the https address of the document.",
        );
    }
    // `user:password@host` before the host, or a token in the query or the
    // fragment (`#access_token=…`).
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let params = rest.split_once(['?', '#']).map_or("", |(_, q)| q);
    if authority.contains('@')
        || params.split(['&', '?', '#']).any(|pair| {
            let key = pair.split('=').next().unwrap_or("");
            matches!(
                key,
                "token"
                    | "access_token"
                    | "api_key"
                    | "auth"
                    | "key"
                    | "signature"
                    | "sig"
                    | "x-amz-signature"
                    | "x-amz-credential"
                    | "x-goog-signature"
                    | "expires"
            )
        })
    {
        c.error(
            "url_token",
            path,
            "The link carries a user name, password, access token or signature.",
            "Use the public address without credentials.",
        );
    }
}

/// Public text: no markup, e-mail addresses or phone numbers (§3.5).
fn check_text(c: &mut Check, text: &str, path: &str) {
    if text.len() > 500 {
        c.error(
            "text_too_long",
            path,
            "The text is longer than 500 characters.",
            "Shorten it.",
        );
    }
    if text.contains('<') && text.contains('>') {
        c.error(
            "html_in_text",
            path,
            "Shared text cannot contain markup.",
            "Write plain text.",
        );
    }
    if text.to_ascii_lowercase().starts_with("data:") {
        c.error(
            "embedded_file",
            path,
            "Shared records cannot embed files.",
            "Link the document instead.",
        );
    }
    check_contact(c, text, path, true);
}

fn check_contact(c: &mut Check, text: &str, path: &str, check_phone: bool) {
    let email = text.split_whitespace().any(|word| {
        word.split_once('@')
            .is_some_and(|(user, host)| !user.is_empty() && host.contains('.'))
    });
    let mut digits = 0;
    let phone = check_phone
        && text.chars().any(|ch| {
            if ch.is_ascii_digit() {
                digits += 1;
            } else if !matches!(ch, ' ' | '-' | '(' | ')' | '+') {
                digits = 0;
            }
            digits >= 9
        });
    if email || phone {
        c.error(
            "personal_data",
            path,
            "Shared text cannot contain e-mail addresses or phone numbers.",
            "Remove them; credit goes on the commit.",
        );
    }
}

fn check_nested_contact(c: &mut Check, value: &Value, path: &str) {
    match value {
        Value::String(text) => check_contact(c, text, path, false),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                check_nested_contact(c, item, &format!("{path}/{index}"));
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                check_nested_contact(c, item, &pointer(path, key));
            }
        }
        _ => {}
    }
}

/// Each reading's `covers` names a value of this record, like a citation.
fn check_covers(c: &mut Check, sources: &Value, known: &dyn Fn(&str) -> bool) {
    for (index, source) in sources.as_array().into_iter().flatten().enumerate() {
        let covers = source["measurement"]["covers"].as_array();
        for (entry, field) in covers.into_iter().flatten().enumerate() {
            // A non-text entry is reported by check_measurement.
            if let Some(field) = field.as_str().filter(|f| !known(f)) {
                c.ready(
                    "unknown_path",
                    &format!("/sources/{index}/measurement/covers/{entry}"),
                    format!("covers names {field}, which is not a value of this record."),
                    "Use the dotted field name, for example thickness.1.",
                );
            }
        }
    }
}

/// Citations: `field → [source ids]`, each id among `allowed`.
fn check_citations(
    c: &mut Check,
    record: &Map<String, Value>,
    key: &str,
    allowed: &BTreeMap<&str, &str>,
    known_field: &dyn Fn(&str) -> bool,
) {
    let Some(value) = record.get(key) else {
        return;
    };
    let base = pointer("/record", key);
    let Some(map) = value.as_object() else {
        c.error(
            "invalid_type",
            &base,
            format!("{key} must be an object."),
            "",
        );
        return;
    };
    for (field, refs) in map {
        let path = pointer(&base, field);
        if !known_field(field) {
            c.ready(
                "unknown_path",
                &path,
                format!("{field} does not name a value of this record."),
                "Use the dotted field name, for example dimensions_mm.offset or thickness.1.",
            );
        }
        let Some(list) = refs.as_array().filter(|l| !l.is_empty()) else {
            c.error(
                "invalid_type",
                &path,
                format!("The citation of {field} must be a list of source ids."),
                "",
            );
            continue;
        };
        let mut seen = BTreeSet::new();
        for id in list {
            match id.as_str() {
                Some(id) if !allowed.contains_key(id) => c.ready(
                    "unknown_source",
                    &path,
                    format!("{field} cites source {id}, which this part does not list."),
                    "Add the source or cite one that exists.",
                ),
                Some(id) if !seen.insert(id) => c.error(
                    "duplicate_source",
                    &path,
                    format!("{field} cites {id} twice."),
                    "",
                ),
                Some(_) => {}
                None => c.error("invalid_type", &path, "Source ids are text.", ""),
            }
        }
    }
}

fn check_printed(c: &mut Check, record: &Map<String, Value>, known: &dyn Fn(&str) -> bool) {
    let Some(value) = record.get("printed") else {
        return;
    };
    let Some(map) = value.as_object() else {
        c.error(
            "invalid_type",
            "/record/printed",
            "printed must be an object.",
            "",
        );
        return;
    };
    for (field, text) in map {
        let path = pointer("/record/printed", field);
        let Some(text) = text
            .as_str()
            .filter(|t| !t.trim().is_empty() && t.len() <= 80)
        else {
            c.error(
                "invalid_value",
                &path,
                "Printed text is the value as written, up to 80 characters.",
                "",
            );
            continue;
        };
        if !known(field) {
            c.ready(
                "unknown_path",
                &path,
                format!("{field} does not name a value of this record."),
                "",
            );
            continue;
        }
        // A span converted from an axial reading was printed as that reading:
        // compare the text with it, not with the span computed from it.
        let derived = record.get("derived").and_then(|d| d.get(field.as_str()));
        let axial = derived
            .filter(|d| d["formula"] == "direct_from_axial")
            .and_then(|d| d["inputs"]["axial_mm"].as_f64());
        let stored = axial.or_else(|| super::field_value(record, field).and_then(Value::as_f64));
        if let (Some(stored), Ok(read)) = (stored, super::parse_length(text)) {
            if (stored - read).abs() > 0.05_f64.max(stored.abs() * 1e-3) {
                c.warn(
                    "printed_differs",
                    &field_pointer(field),
                    format!("The value {stored} mm differs from the printed {text} ({read} mm)."),
                    "Check the transcription.",
                );
            }
        }
        if c.public_text() {
            check_text(c, text, &path);
        }
    }
}

const TUBE_FIELDS: &[&str] = &[
    "code",
    "family",
    "od",
    "length",
    "thickness",
    "lengths",
    "source_id",
    "source_page",
    "transition_model",
    "maker",
    "label",
    "material",
    "mass_g",
    "end_a",
    "field_sources",
    "printed",
    "notes",
    "sku",
];

fn tube_field(field: &str) -> bool {
    match field.split_once('.') {
        Some(("thickness", i)) => matches!(i, "0" | "1" | "2"),
        Some(("lengths", i)) => matches!(i, "0" | "1" | "2" | "3" | "4"),
        Some(_) => false,
        None => matches!(
            field,
            "od" | "length"
                | "thickness"
                | "lengths"
                | "maker"
                | "family"
                | "material"
                | "mass_g"
                | "end_a"
                | "label"
        ),
    }
}

/// Sources cited for one tube value: the index entry, else the array entry,
/// else the record's `source_id` (legacy tubes inherit it).
pub fn tube_citations<'a>(record: &'a Value, field: &str) -> Vec<&'a str> {
    let sources = &record["field_sources"];
    let array = field.split_once('.').map_or(field, |(a, _)| a);
    let list = sources
        .get(field)
        .or_else(|| sources.get(array))
        .and_then(Value::as_array);
    match list {
        Some(list) => list.iter().filter_map(Value::as_str).collect(),
        None => record["source_id"].as_str().into_iter().collect(),
    }
}

fn number_array(
    c: &mut Check,
    record: &Map<String, Value>,
    key: &str,
    len: usize,
) -> Option<Vec<Option<f64>>> {
    let base = pointer("/record", key);
    let Some(value) = record.get(key).filter(|v| !v.is_null()) else {
        c.ready("missing_field", &base, format!("{key} is missing."), "");
        return None;
    };
    let Some(items) = value.as_array().filter(|a| a.len() == len) else {
        c.error(
            "invalid_type",
            &base,
            format!("{key} must list {len} values in mm (null while unknown)."),
            "",
        );
        return None;
    };
    let mut out = Vec::with_capacity(len);
    for (index, item) in items.iter().enumerate() {
        match item {
            Value::Null => out.push(None),
            v if v.as_f64().is_some_and(f64::is_finite) => out.push(v.as_f64()),
            _ => {
                c.error(
                    "invalid_type",
                    &format!("{base}/{index}"),
                    "Write a number in mm, or null while unknown.",
                    "",
                );
                out.push(None);
            }
        }
    }
    Some(out)
}

fn number(c: &mut Check, record: &Map<String, Value>, key: &str, base: &str) -> Option<f64> {
    match record.get(key).filter(|v| !v.is_null()) {
        None => None,
        Some(v) => match v.as_f64().filter(|x| x.is_finite()) {
            Some(x) => Some(x),
            None => {
                c.error(
                    "invalid_type",
                    &pointer(base, key),
                    format!("{key} must be a number."),
                    "",
                );
                None
            }
        },
    }
}

fn plausible(c: &mut Check, kind: Option<&kinds::Kind>, path: &str, value: f64) {
    let field = path.trim_start_matches("/record/").replace('/', ".");
    let Some(field) = kind.and_then(|k| k.fields.iter().find(|f| f.path == field)) else {
        return;
    };
    if let Some((low, high)) = field.range.filter(|(l, h)| value < *l || value > *h) {
        c.warn(
            "unusual_value",
            path,
            format!("{value} is outside the usual {low}–{high} range for this value."),
            "Check the datum and the unit.",
        );
    }
}

fn check_tube(c: &mut Check, record: &Value, sources: &BTreeMap<&str, &str>, source_list: &Value) {
    let Some(r) = record.as_object() else {
        c.error(
            "invalid_type",
            "/record",
            "The tube record must be an object.",
            "",
        );
        return;
    };
    unknown_fields(c, r, TUBE_FIELDS, "/record");
    check_id(c, r, "code");
    required_text(c, r, "family", "/record", "The series");
    required_text(c, r, "end_a", "/record", "The mark of end A (zone 1)");
    optional_string(c, r, "label", "/record");
    optional_string(c, r, "material", "/record");
    optional_string(c, r, "sku", "/record");
    optional_string(c, r, "maker", "/record");
    optional_string(c, r, "source_id", "/record");
    let source_id = nonempty(r, "source_id");
    match source_id {
        Some(id) if !sources.contains_key(id) => c.ready(
            "unknown_source",
            "/record/source_id",
            format!("The main source {id} is not listed in sources."),
            "",
        ),
        Some(_) => {}
        None => c.ready(
            "missing_field",
            "/record/source_id",
            "The tube needs a main source.",
            "Name the source that covers values without their own citation.",
        ),
    }
    let supplier = source_list.as_array().into_iter().flatten().find_map(|s| {
        (s["id"].as_str() == source_id)
            .then(|| s["tube_supplier"].as_str())
            .flatten()
    });
    if nonempty(r, "maker").is_none() && supplier.is_none_or(|s| s.trim().is_empty()) {
        c.ready(
            "missing_field",
            "/record/maker",
            "The maker is missing.",
            "Type the maker as printed, or give the source a tube_supplier.",
        );
    }
    if r.get("source_page")
        .filter(|v| !v.is_null())
        .is_some_and(|v| v.as_u64().is_none_or(|p| p < 1))
    {
        c.error(
            "invalid_value",
            "/record/source_page",
            "source_page is a page number from 1.",
            "",
        );
    }
    if r.get("transition_model")
        .is_some_and(|v| v != "linear_assumption")
    {
        c.error(
            "invalid_value",
            "/record/transition_model",
            "Only linear_assumption transitions are supported.",
            "",
        );
    }
    let od = number(c, r, "od", "/record");
    let length = number(c, r, "length", "/record");
    for (key, value) in [("od", od), ("length", length)] {
        match value {
            None if r.get(key).is_none_or(Value::is_null) => c.ready(
                "missing_field",
                &pointer("/record", key),
                format!("{key} is missing."),
                "",
            ),
            Some(x) if x <= 0. => c.ready(
                "not_positive",
                &pointer("/record", key),
                format!("{key} must be above zero."),
                "",
            ),
            Some(x) => plausible(c, kinds::kind("tube"), &pointer("/record", key), x),
            None => {}
        }
    }
    if let Some(mass) = number(c, r, "mass_g", "/record").filter(|m| *m <= 0.) {
        c.ready(
            "not_positive",
            "/record/mass_g",
            format!("Mass {mass} g must be above zero."),
            "",
        );
    }
    let walls = number_array(c, r, "thickness", 3);
    let zones = number_array(c, r, "lengths", 5);
    if let Some(walls) = &walls {
        for (index, wall) in walls.iter().enumerate() {
            let path = format!("/record/thickness/{index}");
            match wall {
                None => c.ready(
                    "unknown_wall",
                    &path,
                    format!("The wall of zone {} is unknown.", index + 1),
                    "Measure it, cite a document, or set an explicit design value.",
                ),
                Some(t) if *t <= 0. => {
                    c.ready("not_positive", &path, "A wall must be above zero.", "")
                }
                Some(t) if od.is_some_and(|od| 2. * t >= od) => c.ready(
                    "wall_too_thick",
                    &path,
                    format!("A {t} mm wall does not fit a {} mm tube.", od.unwrap()),
                    "The wall must be below the radius. Check the unit and the reading.",
                ),
                Some(t) => plausible(c, kinds::kind("tube"), "/record/thickness", *t),
            }
        }
    }
    if let Some(zones) = &zones {
        for (index, zone) in zones.iter().enumerate() {
            let path = format!("/record/lengths/{index}");
            match zone {
                None => c.ready(
                    "unknown_zone",
                    &path,
                    format!("The length of zone {} is unknown.", index + 1),
                    "Unknown butting stays unknown until a drawing or survey gives it.",
                ),
                Some(l) if *l < 0. => c.ready(
                    "not_positive",
                    &path,
                    "A zone length cannot be negative.",
                    "",
                ),
                _ => {}
            }
        }
        // A wall changes along a taper: a 0 mm transition between two walls
        // is a step no drawn tube has (equal walls stay a plain tube).
        for (zone, before, after) in [(1, 0, 1), (3, 1, 2)] {
            let wall = |i: usize| walls.as_ref().and_then(|w| w[i]);
            if zones[zone] == Some(0.) && wall(before).zip(wall(after)).is_some_and(|(a, b)| a != b)
            {
                c.ready(
                    "zero_transition",
                    &format!("/record/lengths/{zone}"),
                    format!("Zone {} changes the wall over 0 mm.", zone + 1),
                    "Enter the taper length from the drawing or the survey.",
                );
            }
        }
        if let (Some(length), Some(sum)) = (length, zones.iter().copied().sum::<Option<f64>>()) {
            if (sum - length).abs() > 0.01 {
                let (sum, length) = (super::trim(sum), super::trim(length));
                c.ready(
                    "zones_sum",
                    "/record/lengths",
                    format!("Zone lengths add up to {sum} mm but the tube is {length} mm long."),
                    "Change one zone or the length.",
                );
            }
        }
    }
    let known = |field: &str| tube_field(field) && super::field_value(r, field).is_some();
    check_citations(c, r, "field_sources", sources, &known);
    check_printed(c, r, &known);
    check_covers(c, source_list, &known);
    check_text_fields(c, r);
    // §2.4, §3.3: the centre wall cannot be inferred from the ends.
    let butted = walls
        .as_ref()
        .is_some_and(|w| w.windows(2).any(|p| p[0] != p[1]))
        || zones
            .as_ref()
            .is_some_and(|z| [0, 1, 3, 4].iter().any(|&i| z[i].is_some_and(|l| l > 0.)));
    let mut fields = vec!["thickness.1"];
    if butted {
        fields.extend(["lengths.1", "lengths.2", "lengths.3"]);
    }
    let index_cited = |field: &str| r.get("field_sources").and_then(|f| f.get(field)).is_some();
    // A reading supports a zone only when its `covers` names that field: an
    // end face or the overall length says nothing of the interior.
    let covers = |id: &str, field: &str| {
        source_list.as_array().into_iter().flatten().any(|s| {
            s["id"] == id
                && s["measurement"]["covers"]
                    .as_array()
                    .is_some_and(|l| l.iter().any(|f| f.as_str() == Some(field)))
        })
    };
    for field in fields {
        let cited = tube_citations(record, field);
        let kinds: Vec<&str> = cited
            .iter()
            .filter_map(|id| sources.get(id).copied())
            .collect();
        let design = kinds.contains(&"design");
        if design && field == "thickness.1" {
            c.warn(
                "wall_profile_unverified",
                "/record/thickness/1",
                "The centre wall is a design value, not a reading. Mass and cuts are estimates.",
                "Replace it with a document or a thickness survey when you have one.",
            );
        }
        let supported = kinds.contains(&"document")
            || (index_cited(field)
                && !cited.is_empty()
                && cited
                    .iter()
                    .all(|id| sources.get(id) == Some(&"measurement") && covers(id, field)));
        if design || !supported {
            c.public(
                "assumed_internal_wall",
                &field_pointer(field),
                format!("{field} is not backed by evidence for that zone. End readings support only the ends."),
                "Cite a document for the wall profile, or cite a thickness survey of that zone under its own index.",
            );
        }
    }
}

const COMPONENT_FIELDS: &[&str] = &[
    "id",
    "kind",
    "brand",
    "name",
    "model",
    "variant",
    "source_ids",
    "geometry_status",
    "geometry_quality",
    "field_sources",
    "unofficial_values",
    "envelope_mm",
    "dimensions_mm",
    "angles_deg",
    "interfaces",
    "drivetrain",
    "material",
    "mass_g",
    "mass_conditions",
    "sku",
    "conflicts",
    "clearance_claims",
    "compatibility_conditions",
    "notes",
    "printed",
    "datums",
    "derived",
];

fn check_id(c: &mut Check, r: &Map<String, Value>, key: &str) {
    let path = pointer("/record", key);
    match r.get(key) {
        Some(Value::String(id)) if is_slug(id) => {}
        Some(Value::String(id)) if id.contains(':') => c.error(
            "invalid_id",
            &path,
            format!("{id} contains ':', which is reserved for user: and catalog: references."),
            "Use lowercase letters, digits and hyphens.",
        ),
        Some(Value::String(id)) => c.ready(
            "invalid_id",
            &path,
            format!("{id} is not a part id."),
            "Use up to 75 lowercase letters, digits and hyphens, for example own-steel-fork-395-k7q2.",
        ),
        Some(v) if !v.is_null() => c.error("invalid_type", &path, "The id must be text.", ""),
        _ => c.ready("missing_field", &path, "The part has no id.", ""),
    }
}

/// Free text of a record: names, labels and notes (public text rules).
fn check_text_fields(c: &mut Check, r: &Map<String, Value>) {
    if c.public_text() {
        // SKUs may be long barcodes.
        if let Some(sku) = r.get("sku").and_then(Value::as_str) {
            check_contact(c, sku, "/record/sku", false);
        }
        for key in [
            "family",
            "maker",
            "label",
            "material",
            "end_a",
            "brand",
            "name",
            "model",
            "variant",
            "mass_conditions",
        ] {
            if let Some(text) = r.get(key).and_then(Value::as_str) {
                check_text(c, text, &pointer("/record", key));
            }
        }
        // Text nested in these maps and lists is shared too; numbers in them
        // are values, so only e-mail addresses are looked for.
        for key in ["interfaces", "conflicts", "unofficial_values"] {
            if let Some(value) = r.get(key) {
                check_nested_contact(c, value, &pointer("/record", key));
            }
        }
    }
    for key in ["notes", "clearance_claims", "compatibility_conditions"] {
        let Some(value) = r.get(key) else {
            continue;
        };
        let base = pointer("/record", key);
        let Some(items) = value.as_array() else {
            c.error(
                "invalid_type",
                &base,
                format!("{key} must be a list of text."),
                "",
            );
            continue;
        };
        for (index, item) in items.iter().enumerate() {
            match item.as_str() {
                Some(text) if c.public_text() => check_text(c, text, &format!("{base}/{index}")),
                Some(_) => {}
                None => c.error(
                    "invalid_type",
                    &format!("{base}/{index}"),
                    "Write text.",
                    "",
                ),
            }
        }
    }
}

fn number_map(c: &mut Check, r: &Map<String, Value>, key: &str, kind: Option<&kinds::Kind>) {
    let Some(value) = r.get(key) else {
        return;
    };
    let base = pointer("/record", key);
    let Some(map) = value.as_object() else {
        c.error(
            "invalid_type",
            &base,
            format!("{key} must be an object of numbers."),
            "",
        );
        return;
    };
    for (name, v) in map {
        let path = pointer(&base, name);
        match v {
            Value::Null => c.ready(
                "missing_field",
                &path,
                format!("{name} is unknown."),
                "Fill it in or remove it before marking the part ready.",
            ),
            v if v.as_f64().is_some_and(f64::is_finite) => {
                let x = v.as_f64().unwrap();
                // Sizes are positive; an offset may be zero. Angles keep their sign.
                let bad = key == "dimensions_mm" && if name == "offset" { x < 0. } else { x <= 0. };
                if bad {
                    c.ready(
                        "not_positive",
                        &path,
                        format!("{name} must be above zero."),
                        "",
                    );
                }
                plausible(c, kind, &path, x);
            }
            _ => c.error(
                "invalid_type",
                &path,
                format!("{name} must be a number."),
                "",
            ),
        }
    }
}

fn check_component(
    c: &mut Check,
    record: &Value,
    sources: &BTreeMap<&str, &str>,
    source_list: &Value,
) {
    let Some(r) = record.as_object() else {
        c.error(
            "invalid_type",
            "/record",
            "The component record must be an object.",
            "",
        );
        return;
    };
    unknown_fields(c, r, COMPONENT_FIELDS, "/record");
    check_id(c, r, "id");
    let kind = match r.get("kind") {
        Some(Value::String(k)) if CATALOG_KINDS.contains(&k.as_str()) => Some(k.as_str()),
        Some(Value::String(k)) => {
            c.error(
                "unknown_kind",
                "/record/kind",
                format!("{k} is not a part kind."),
                "",
            );
            None
        }
        Some(_) => {
            c.error("invalid_type", "/record/kind", "The kind must be text.", "");
            None
        }
        None => {
            c.ready("missing_field", "/record/kind", "The kind is missing.", "");
            None
        }
    };
    // Structure the JSON Schema fixes, checked in every profile.
    let envelope = r.get("envelope_mm").filter(|v| !v.is_null());
    if envelope.is_some_and(|v| {
        !v.as_array().is_some_and(|a| {
            a.len() == 3 && a.iter().all(|x| x.as_f64().is_some_and(f64::is_finite))
        })
    }) {
        c.error(
            "invalid_type",
            "/record/envelope_mm",
            "envelope_mm lists three sizes in mm.",
            "Write it like [120, 40, 30], or leave it out.",
        );
    }
    for (key, object) in [
        ("unofficial_values", true),
        ("drivetrain", true),
        ("conflicts", false),
    ] {
        // Only drivetrain may be null in the schema.
        let value = r.get(key).filter(|v| !v.is_null() || key != "drivetrain");
        if value.is_some_and(|v| {
            if object {
                !v.is_object()
            } else {
                !v.is_array()
            }
        }) {
            let what = if object { "an object" } else { "a list" };
            c.error(
                "invalid_type",
                &pointer("/record", key),
                format!("{key} must be {what}."),
                "",
            );
        }
    }
    let entry = kind.and_then(kinds::kind);
    if let Some(k) = kind.filter(|_| entry.is_none_or(|e| !e.authoring)) {
        let phase = entry.map_or(String::new(), |e| {
            format!(" It arrives in phase {} of the parts library.", e.phase)
        });
        c.ready(
            "kind_not_supported",
            "/record/kind",
            format!("Parts of kind {k} cannot be used in projects yet.{phase}"),
            "Keep it as a draft for now.",
        );
    }
    required_text(c, r, "brand", "/record", "The brand");
    required_text(c, r, "name", "/record", "The name");
    for key in ["model", "variant", "sku", "material", "mass_conditions"] {
        optional_string(c, r, key, "/record");
    }
    for (key, allowed) in [
        (
            "geometry_status",
            &[
                "metadata_only",
                "published_dimensions_only",
                "published_geometry_only",
            ][..],
        ),
        (
            "geometry_quality",
            &["metadata", "envelope", "dimensioned"][..],
        ),
    ] {
        if r.get(key)
            .filter(|v| !v.is_null())
            .is_some_and(|v| !v.as_str().is_some_and(|s| allowed.contains(&s)))
        {
            c.error(
                "invalid_value",
                &pointer("/record", key),
                format!("{key} is one of {}.", allowed.join(", ")),
                "",
            );
        }
    }
    // source_ids: the sources this record uses, all listed in the envelope.
    let mut cited = BTreeMap::new();
    match r.get("source_ids").filter(|v| !v.is_null()) {
        Some(Value::Array(ids)) if !ids.is_empty() => {
            for (index, id) in ids.iter().enumerate() {
                let path = format!("/record/source_ids/{index}");
                match id.as_str() {
                    Some(id) if !sources.contains_key(id) => c.ready(
                        "unknown_source",
                        &path,
                        format!("Source {id} is not listed in sources."),
                        "",
                    ),
                    Some(id) => {
                        if cited.insert(id, sources[id]).is_some() {
                            c.error(
                                "duplicate_source",
                                &path,
                                format!("{id} is listed twice."),
                                "",
                            );
                        }
                    }
                    None => c.error("invalid_type", &path, "Source ids are text.", ""),
                }
            }
        }
        Some(Value::Array(_)) | None => c.ready(
            "missing_field",
            "/record/source_ids",
            "The record names no sources.",
            "List the ids of the sources it uses.",
        ),
        Some(_) => c.error(
            "invalid_type",
            "/record/source_ids",
            "source_ids must be a list.",
            "",
        ),
    }
    number_map(c, r, "dimensions_mm", entry);
    number_map(c, r, "angles_deg", entry);
    if let Some(mass) = number(c, r, "mass_g", "/record") {
        if mass <= 0. {
            c.ready(
                "not_positive",
                "/record/mass_g",
                "Mass must be above zero.",
                "",
            );
        } else {
            plausible(c, entry, "/record/mass_g", mass);
        }
    }
    if let Some(interfaces) = r.get("interfaces") {
        if !interfaces
            .as_object()
            .is_some_and(|m| m.values().all(Value::is_string))
        {
            c.error(
                "invalid_type",
                "/record/interfaces",
                "interfaces maps names to text.",
                "",
            );
        }
    }
    let known = |field: &str| super::field_value(r, field).is_some();
    check_citations(c, r, "field_sources", &cited, &known);
    check_printed(c, r, &known);
    check_covers(c, source_list, &known);
    check_text_fields(c, r);
    for key in ["unofficial_values", "conflicts"] {
        // Only their source references are checked here; the curated catalog
        // validator checks the full structure for shipped records.
        let refs = r.get(key).map(collect_source_ids).unwrap_or_default();
        for id in refs
            .into_iter()
            .filter(|id| !cited.contains_key(id.as_str()))
        {
            c.ready(
                "unknown_source",
                &pointer("/record", key),
                format!("{key} cites {id}, which source_ids does not list."),
                "",
            );
        }
    }
    // Every declared dimension has a citation; required ones are present.
    for group in ["dimensions_mm", "angles_deg"] {
        for name in r
            .get(group)
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|m| m.keys())
        {
            let field = format!("{group}.{name}");
            if r.get("field_sources").and_then(|f| f.get(&field)).is_none() {
                c.ready(
                    "missing_citation",
                    &field_pointer(&field),
                    format!("{field} has no source."),
                    "Pick the document, measurement or design value it comes from.",
                );
            }
        }
    }
    if let Some(entry) = entry.filter(|e| e.authoring) {
        for field in entry
            .fields
            .iter()
            .filter(|f| f.required && f.unit != "text")
        {
            if super::field_value(r, field.path).is_none() {
                c.ready(
                    "missing_field",
                    &field_pointer(field.path),
                    format!("{} is missing.", field.path),
                    field.datum,
                );
            }
        }
    }
    check_fork(c, r, kind);
    if c.public_text() && cited.values().any(|k| *k == "design") {
        c.public(
            "design_source",
            "/record/source_ids",
            "The record uses a design value, which stays local.",
            "Replace it with a document or a measurement.",
        );
    }
}

fn collect_source_ids(value: &Value) -> Vec<String> {
    let mut out = Vec::new();
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                match (key.as_str(), v) {
                    ("source_id", Value::String(id)) => out.push(id.clone()),
                    _ => out.extend(collect_source_ids(v)),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| out.extend(collect_source_ids(v))),
        _ => {}
    }
    out
}

/// Fork datums: the direct span, its axial projection and explicit conversions.
fn check_fork(c: &mut Check, r: &Map<String, Value>, kind: Option<&str>) {
    let mm = r.get("dimensions_mm");
    let span = mm.and_then(|m| m["axle_to_crown"].as_f64());
    let offset = mm.and_then(|m| m["offset"].as_f64());
    if let Some(datums) = r.get("datums") {
        let Some(map) = datums.as_object() else {
            c.error(
                "invalid_type",
                "/record/datums",
                "datums must be an object.",
                "",
            );
            return;
        };
        for (field, datum) in map {
            let path = pointer("/record/datums", field);
            match (kind, field.as_str(), datum.as_str()) {
                (Some("fork"), "dimensions_mm.axle_to_crown", Some("direct")) => {}
                (Some("fork"), "dimensions_mm.axle_to_crown", Some("axial")) => {
                    let fix = match (span, offset) {
                        (Some(axial), Some(offset)) if axial > 0. => format!(
                            "Convert it explicitly: with {} mm offset the direct span is {:.2} mm. The conversion keeps {} mm axial as its input.",
                            super::trim(offset),
                            kinds::fork_direct_from_axial(axial, offset),
                            super::trim(axial)
                        ),
                        _ => "Enter the offset, then convert the axial length to the direct span.".into(),
                    };
                    c.ready(
                        "axial_span",
                        "/record/dimensions_mm/axle_to_crown",
                        "Axle-to-crown was read along the steerer axis. Projects use the direct span from the axle to the crown race seat.",
                        &fix,
                    );
                }
                _ => c.error(
                    "invalid_value",
                    &path,
                    format!("{field} has no datum {datum}."),
                    "Forks take direct or axial for dimensions_mm.axle_to_crown.",
                ),
            }
        }
    }
    if let Some(derived) = r.get("derived") {
        let Some(map) = derived.as_object() else {
            c.error(
                "invalid_type",
                "/record/derived",
                "derived must be an object.",
                "",
            );
            return;
        };
        for (field, entry) in map {
            let path = pointer("/record/derived", field);
            let inputs = &entry["inputs"];
            let well_formed = entry.as_object().is_some_and(|e| {
                e.keys().all(|k| k == "formula" || k == "inputs")
                    && e.get("formula").is_some_and(Value::is_string)
                    && inputs
                        .as_object()
                        .is_some_and(|i| i.values().all(Value::is_number))
            });
            if !well_formed {
                c.error(
                    "invalid_type",
                    &path,
                    "A derivation is {formula, inputs} with numeric inputs.",
                    "",
                );
                continue;
            }
            if entry["formula"] != "direct_from_axial" {
                c.error(
                    "invalid_value",
                    &pointer(&path, "formula"),
                    "The only formula is direct_from_axial.",
                    "",
                );
                continue;
            }
            let ok = kind == Some("fork")
                && field == "dimensions_mm.axle_to_crown"
                && match (
                    inputs["axial_mm"].as_f64(),
                    inputs["offset_mm"].as_f64(),
                    span,
                    offset,
                ) {
                    // An axial reading is a positive length: hypot would turn
                    // -395 into a valid-looking +397.56.
                    (Some(axial), Some(input_offset), Some(span), Some(offset)) => {
                        axial > 0.
                            && (input_offset - offset).abs() < 1e-9
                            && (kinds::fork_direct_from_axial(axial, offset) - span).abs() < 0.005
                    }
                    _ => false,
                };
            if !ok {
                c.ready(
                    "derived_mismatch",
                    &path,
                    format!("The derivation of {field} does not reproduce the stored value."),
                    "Convert again from the original reading.",
                );
            }
        }
    }
    if kind == Some("fork") {
        if let (Some(span), Some(offset)) = (span, offset) {
            if offset >= span {
                c.ready(
                    "impossible_value",
                    "/record/dimensions_mm/offset",
                    format!("A {offset} mm offset cannot fit a {span} mm axle-to-crown span."),
                    "Check both datums.",
                );
            }
        }
    }
}

fn check_object<'a>(
    c: &mut Check,
    value: &'a Value,
    path: &str,
    keys: &[&str],
) -> Option<&'a Map<String, Value>> {
    let object = value.as_object();
    match object {
        Some(o) => unknown_fields(c, o, keys, path),
        None => c.error("invalid_type", path, "Expected an object.", ""),
    }
    object
}

/// The contributor declaration of a part or bundle, when present: true if
/// there is one.
fn check_declaration(c: &mut Check, object: &Map<String, Value>) -> bool {
    let Some(d) = object.get("declaration").filter(|v| !v.is_null()) else {
        return false;
    };
    if let Some(o) = check_object(c, d, "/declaration", &["text_version", "accepted_on"]) {
        required_text(
            c,
            o,
            "text_version",
            "/declaration",
            "The declaration text version",
        );
        check_date(c, o, "accepted_on", "/declaration", true);
    }
    true
}

const PART_FIELDS: &[&str] = &[
    "format",
    "format_version",
    "type",
    "status",
    "revision",
    "updated_on",
    "licence",
    "derived_from",
    "upstream",
    "declaration",
    "record",
    "sources",
    "private_notes",
    "draft_input",
];

/// True when the format version is newer than this build reads.
fn version(c: &mut Check, object: &Map<String, Value>, path: &str) -> bool {
    match object.get("format_version").and_then(Value::as_u64) {
        Some(FORMAT_VERSION) => false,
        Some(v) if v > FORMAT_VERSION => {
            c.error(
                "newer_format",
                &format!("{path}/format_version"),
                format!("This file was made by a newer BikeCraft (format version {v})."),
                "Update BikeCraft to open it.",
            );
            true
        }
        _ => {
            c.error(
                "invalid_value",
                &format!("{path}/format_version"),
                "format_version must be the integer 1.",
                "",
            );
            false
        }
    }
}

fn check_part(c: &mut Check, part: &Value) {
    let Some(p) = part.as_object() else {
        c.error("invalid_type", "", "A part must be a JSON object.", "");
        return;
    };
    if p.get("format").and_then(Value::as_str) != Some(PART_FORMAT) {
        c.error(
            "wrong_format",
            "/format",
            format!("This is not a {PART_FORMAT} file."),
            "",
        );
        return;
    }
    if version(c, p, "") {
        return;
    }
    unknown_fields(c, p, PART_FIELDS, "");
    let kind = p.get("type").and_then(Value::as_str);
    if !matches!(kind, Some("tube" | "component")) {
        c.error("invalid_value", "/type", "type is tube or component.", "");
    }
    if !matches!(
        p.get("status").and_then(Value::as_str),
        Some("draft" | "ready")
    ) {
        c.error("invalid_value", "/status", "status is draft or ready.", "");
    }
    if p.get("revision")
        .and_then(Value::as_u64)
        .is_none_or(|r| r < 1)
    {
        c.error(
            "invalid_value",
            "/revision",
            "revision is a whole number from 1.",
            "",
        );
    }
    check_date(c, p, "updated_on", "", true);
    match p.get("licence").map(Value::as_str) {
        None | Some(Some("private")) => c.public(
            "licence",
            "/licence",
            "A shared part is released under CC0 1.0.",
            "Accept the declaration, which sets the licence to CC0-1.0.",
        ),
        Some(Some("CC0-1.0")) => {}
        Some(_) => c.error(
            "invalid_value",
            "/licence",
            "licence is private or CC0-1.0.",
            "",
        ),
    }
    if let Some(from) = p.get("derived_from").filter(|v| !v.is_null()) {
        if let Some(o) = check_object(c, from, "/derived_from", &["catalog_id", "catalog_digest"]) {
            for key in ["catalog_id", "catalog_digest"] {
                required_text(c, o, key, "/derived_from", key);
            }
        }
    }
    if let Some(up) = p.get("upstream").filter(|v| !v.is_null()) {
        if let Some(o) = check_object(c, up, "/upstream", &["catalog_id", "release"]) {
            for key in ["catalog_id", "release"] {
                required_text(c, o, key, "/upstream", key);
            }
        }
    }
    if !check_declaration(c, p) {
        c.public(
            "declaration_missing",
            "/declaration",
            "A shared part needs the contributor declaration.",
            "Review the four statements and accept them.",
        );
    }
    optional_string(c, p, "private_notes", "");
    if nonempty(p, "private_notes").is_some() {
        c.public(
            "private_data",
            "/private_notes",
            "Private notes never leave this device in a contribution.",
            "Export the contribution copy, which leaves them out.",
        );
    }
    if let Some(input) = p.get("draft_input").filter(|v| !v.is_null()) {
        if !input
            .as_object()
            .is_some_and(|m| m.values().all(Value::is_string))
        {
            c.error(
                "invalid_type",
                "/draft_input",
                "draft_input maps field names to the typed text.",
                "",
            );
        }
        c.public(
            "private_data",
            "/draft_input",
            "Unfinished input stays in the draft.",
            "Leave it out of the contribution.",
        );
    }
    let sources = p.get("sources").unwrap_or(&Value::Null);
    let by_id = check_sources(c, sources);
    match (kind, p.get("record").filter(|v| !v.is_null())) {
        (_, None) => c.ready("missing_field", "/record", "The part has no record.", ""),
        (Some("tube"), Some(record)) => check_tube(c, record, &by_id, sources),
        (Some("component"), Some(record)) => check_component(c, record, &by_id, sources),
        _ => {}
    }
    if p.get("status").and_then(Value::as_str) == Some("draft") && c.profile != Profile::Draft {
        c.ready(
            "not_ready",
            "/status",
            "The part is a draft.",
            "Review every value, then mark it ready.",
        );
    }
    if c.public_text() && crate::json::canonical(part).len() > 32 * 1024 {
        c.error(
            "too_large",
            "",
            "A shared part is at most 32 KB.",
            "Leave out long notes.",
        );
    }
}

/// Validate one `bikecraft.part` envelope under `profile`.
pub fn validate(part: &Value, profile: Profile) -> Report {
    let mut c = Check {
        profile,
        errors: Vec::new(),
        warnings: Vec::new(),
    };
    check_part(&mut c, part);
    Report {
        valid: c.errors.is_empty(),
        profile: profile.as_str(),
        digest: digest(part),
        errors: c.errors,
        warnings: c.warnings,
    }
}

/// Validate a `bikecraft.parts-bundle`. A contribution bundle validates each
/// part under the contribution profile whatever `profile` says.
pub fn validate_bundle(bundle: &Value, profile: Profile) -> Value {
    let mut c = Check {
        profile,
        errors: Vec::new(),
        warnings: Vec::new(),
    };
    let mut reports = Vec::new();
    let mut valid = true;
    'bundle: {
        let Some(b) = bundle.as_object() else {
            c.error("invalid_type", "", "A bundle must be a JSON object.", "");
            break 'bundle;
        };
        if b.get("format").and_then(Value::as_str) != Some(BUNDLE_FORMAT) {
            c.error(
                "wrong_format",
                "/format",
                format!("This is not a {BUNDLE_FORMAT} file."),
                "",
            );
            break 'bundle;
        }
        if version(&mut c, b, "") {
            break 'bundle;
        }
        unknown_fields(
            &mut c,
            b,
            &[
                "format",
                "format_version",
                "purpose",
                "bikecraft_version",
                "catalog_digest",
                "declaration",
                "parts",
            ],
            "",
        );
        let purpose = b.get("purpose").and_then(Value::as_str);
        if !matches!(purpose, Some("backup" | "share" | "contribution")) {
            c.error(
                "invalid_value",
                "/purpose",
                "purpose is backup, share or contribution.",
                "",
            );
        }
        for key in ["bikecraft_version", "catalog_digest"] {
            optional_string(&mut c, b, key, "");
        }
        check_declaration(&mut c, b);
        if purpose == Some("contribution") {
            c.profile = Profile::Contribution;
        }
        let profile = c.profile;
        let Some(parts) = b.get("parts").and_then(Value::as_array) else {
            c.error("invalid_type", "/parts", "parts must be a list.", "");
            break 'bundle;
        };
        if profile == Profile::Contribution && parts.len() > 20 {
            c.error(
                "too_many_parts",
                "/parts",
                format!(
                    "A contribution holds at most 20 parts, not {}.",
                    parts.len()
                ),
                "Split it into several contributions.",
            );
        }
        // Tubes and components share one namespace: both become `user:<id>`.
        let mut ids: BTreeMap<&str, Option<String>> = BTreeMap::new();
        for (index, part) in parts.iter().enumerate() {
            let report = validate(part, profile);
            valid &= report.valid;
            if let Some(id) = super::part_id(part) {
                match ids.insert(id, report.digest.clone()) {
                    Some(previous) if previous == report.digest => c.warn(
                        "duplicate_part",
                        &format!("/parts/{index}"),
                        format!("{id} appears twice."),
                        "",
                    ),
                    Some(_) => c.error(
                        "duplicate_id",
                        &format!("/parts/{index}/record"),
                        format!("Two different parts use the id {id}."),
                        "Keep one, or import the other as a copy with a new id.",
                    ),
                    None => {}
                }
            }
            reports.push(serde_json::to_value(report).expect("serializable report"));
        }
    }
    serde_json::json!({
        "valid": valid && c.errors.is_empty(),
        "profile": c.profile.as_str(),
        "errors": c.errors,
        "warnings": c.warnings,
        "parts": reports,
    })
}
