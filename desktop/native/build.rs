//! Bundles Studio's interface text, so the desktop app shows the same words
//! in the same six languages, plus the few strings only the app needs.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value};

const LANGUAGES: [&str; 6] = ["it", "en", "de", "es", "fr", "pt"];
const STUDIO: &str = "../../src/bikecraft/studio_assets";
const TRANSLATIONS: [(&str, &str); 4] =
    [("de", "messages-de.js"), ("es", "messages-es.js"), ("fr", "messages-fr.js"), ("pt", "messages-pt.js")];

/// Studio keeps one entry per line: `"key": {"it": "…", "en": "…"},` in
/// messages.js and `"key": "…",` in the other files. A few entries write the
/// language keys without quotes.
fn entries(path: &Path) -> Vec<(String, Value)> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut out = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if !line.starts_with('"') {
            continue;
        }
        let line = line.strip_suffix(',').unwrap_or(line).replace("{it:", "{\"it\":").replace(", en:", ", \"en\":");
        let entry: Value = serde_json::from_str(&format!("{{{line}}}"))
            .unwrap_or_else(|error| panic!("{}:{}: {error}", path.display(), number + 1));
        let (key, value) = entry.as_object().and_then(|object| object.iter().next()).expect("one entry per line");
        out.push((key.clone(), value.clone()));
    }
    out
}

fn main() {
    let studio = Path::new(STUDIO);
    let mut catalogue: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for (key, value) in entries(&studio.join("messages.js")) {
        let object = value.as_object().unwrap_or_else(|| panic!("messages.js: {key} is not an object")).clone();
        catalogue.insert(key, object);
    }
    for (language, file) in TRANSLATIONS {
        for (key, value) in entries(&studio.join(file)) {
            let entry = catalogue.get_mut(&key).unwrap_or_else(|| panic!("{file}: unknown key {key}"));
            entry.insert(language.into(), value);
        }
    }
    let native: Map<String, Value> =
        serde_json::from_str(&std::fs::read_to_string("messages-native.json").expect("messages-native.json"))
            .expect("messages-native.json is JSON");
    for (key, value) in native {
        assert!(key.starts_with("desktop."), "native keys start with desktop.: {key}");
        let object = value.as_object().unwrap_or_else(|| panic!("{key} is not an object")).clone();
        assert!(catalogue.insert(key.clone(), object).is_none(), "duplicate key {key}");
    }
    for (key, entry) in &catalogue {
        for language in LANGUAGES {
            assert!(entry.get(language).is_some_and(Value::is_string), "{key} has no {language} text");
        }
    }
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("messages.json");
    std::fs::write(out, serde_json::to_string(&catalogue).unwrap()).unwrap();
    println!("cargo:rerun-if-changed=messages-native.json");
    println!("cargo:rerun-if-changed={STUDIO}/messages.js");
    for (_, file) in TRANSLATIONS {
        println!("cargo:rerun-if-changed={STUDIO}/{file}");
    }
}
