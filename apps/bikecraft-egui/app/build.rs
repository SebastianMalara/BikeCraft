//! Text tables for the web build (`src/i18n.rs`), written into `OUT_DIR`:
//! - `i18n/shell*.json`: copies of the shell tables (`assets/i18n/shell*.json`) with
//!   Italian only, which the wasm app embeds;
//! - `web-i18n/lang.<code>.json` for every language but Italian: one file per language,
//!   `{"shell": {key: text}, "studio": {key: text}}`, with every shell table merged (a
//!   key in two shell files fails the build) and Studio's table, which the wasm app
//!   embeds only in Italian. `build-web.sh` copies them next to the page; the page
//!   fetches the active language's file at start, and picking another language fetches
//!   its one file;
//! - `web-i18n/parts.<code>.json` for every language: My parts' own table
//!   (`shell-mine.json`) and the panel diagrams' (`shell-diagram*.json`), `{key: text}`, which neither the embedded copy nor the
//!   language files hold: it arrives with the My parts module (`forms/componenti/deferred.rs`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

const EMBEDDED: [&str; 1] = ["it"];
const FETCHED: [&str; 5] = ["en", "de", "es", "fr", "pt"];
/// The shell table that loads with the My parts module, in every language.
const DEFERRED: &str = "shell-mine.json";
/// So do the shell tables whose names start so: the panel diagrams' drawings and datum texts
/// (`forms/diagram.rs`).
const DIAGRAMS: &str = "shell-diagram";

fn read(path: &Path) -> Map<String, Value> {
    println!("cargo:rerun-if-changed={}", path.display());
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Windows (MinGW, packaging/windows/build.sh): compiles packaging/icon/bikecraft.ico into
/// the `bikecraft` executable, so Explorer, Start and the taskbar show the app icon.
/// `WINDRES` overrides the resource compiler.
fn windows_icon(out_dir: &Path) {
    let target = |key: &str| std::env::var(key).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") != "windows" || target("CARGO_CFG_TARGET_ENV") != "gnu" {
        return;
    }
    let ico = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("../packaging/icon/bikecraft.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    println!("cargo:rerun-if-env-changed=WINDRES");
    let rc = out_dir.join("bikecraft-icon.rc");
    let obj = out_dir.join("bikecraft-icon.o");
    fs::write(&rc, format!("1 ICON \"{}\"\n", ico.display().to_string().replace('\\', "/"))).expect("write icon resource script");
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let status = std::process::Command::new(&windres)
        .arg(&rc)
        .args(["--output-format=coff", "-o"])
        .arg(&obj)
        .status()
        .unwrap_or_else(|e| panic!("{windres}: {e}"));
    assert!(status.success(), "{windres} failed on {}", rc.display());
    println!("cargo:rustc-link-arg-bin=bikecraft={}", obj.display());
}

fn main() {
    let source = Path::new("assets/i18n");
    println!("cargo:rerun-if-changed={}", source.display());
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR");
    windows_icon(Path::new(&out_dir));
    let embedded = Path::new(&out_dir).join("i18n");
    let fetched = Path::new(&out_dir).join("web-i18n");
    fs::create_dir_all(&embedded).expect("create OUT_DIR/i18n");
    fs::create_dir_all(&fetched).expect("create OUT_DIR/web-i18n");

    let mut names: Vec<String> = fs::read_dir(source)
        .expect("assets/i18n")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("shell") && n.ends_with(".json"))
        .collect();
    names.sort();

    // Shell text per fetched language, merged over every file: language -> key -> text.
    let mut columns: BTreeMap<&str, Map<String, Value>> = FETCHED.iter().map(|c| (*c, Map::new())).collect();
    let mut owner: BTreeMap<String, String> = BTreeMap::new();
    let mut deferred: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for name in &names {
        let table = read(&source.join(name));
        let mut kept = Map::new();
        for (key, texts) in table {
            if let Some(first) = owner.insert(key.clone(), name.clone()) {
                panic!("{name}: key {key} is already in {first}");
            }
            let texts = texts.as_object().unwrap_or_else(|| panic!("{name}: {key} is not a language map"));
            if name == DEFERRED || name.starts_with(DIAGRAMS) {
                for (code, text) in texts.iter().filter(|(_, v)| v.as_str().is_some_and(|s| !s.is_empty())) {
                    // A text under "*" is the same in every language (a drawing).
                    let codes =
                        if code == "*" { EMBEDDED.iter().chain(&FETCHED).map(|c| c.to_string()).collect() } else { vec![code.clone()] };
                    for code in codes {
                        deferred.entry(code).or_default().insert(key.clone(), text.clone());
                    }
                }
                continue;
            }
            let only: Map<String, Value> =
                texts.iter().filter(|(code, _)| EMBEDDED.contains(&code.as_str())).map(|(c, v)| (c.clone(), v.clone())).collect();
            kept.insert(key.clone(), Value::Object(only));
            for (code, column) in &mut columns {
                if let Some(text) = texts.get(*code).filter(|v| v.as_str().is_some_and(|s| !s.is_empty())) {
                    column.insert(key.clone(), text.clone());
                }
            }
        }
        // The shop pack falls back to English even when the browser has
        // fetched only the active language. Keep its index with the shell.
        if name == "shell-officina.json" {
            for (key, text) in read(&source.join("studio.en.json")) {
                if ["miter.", "shop.memberLabels.", "cables.guide.", "file.miterPackName"].iter().any(|prefix| key.starts_with(prefix)) {
                    kept.entry(key).or_insert_with(|| serde_json::json!({"en": text}));
                }
            }
        }
        fs::write(embedded.join(name), serde_json::to_string(&kept).expect("serialise")).expect("write embedded shell table");
    }

    for code in EMBEDDED.iter().chain(&FETCHED) {
        let table = deferred.remove(*code).unwrap_or_default();
        fs::write(fetched.join(format!("parts.{code}.json")), serde_json::to_string(&Value::Object(table)).expect("serialise"))
            .expect("write My parts language file");
    }

    for (code, shell) in columns {
        let studio = read(&source.join(format!("studio.{code}.json")));
        let mut file = Map::new();
        file.insert("shell".into(), Value::Object(shell));
        file.insert("studio".into(), Value::Object(studio));
        fs::write(fetched.join(format!("lang.{code}.json")), serde_json::to_string(&Value::Object(file)).expect("serialise"))
            .expect("write web language file");
    }
}
