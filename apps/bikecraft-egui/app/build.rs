//! Writes the web build's copies of the shell text tables (`assets/i18n/shell*.json`)
//! with Italian and English only into `OUT_DIR/i18n/`. The wasm app embeds those copies
//! and fetches the other languages from the full files next to the page (`src/i18n.rs`).

use std::fs;
use std::path::Path;

const EMBEDDED: [&str; 2] = ["it", "en"];

fn main() {
    let source = Path::new("assets/i18n");
    println!("cargo:rerun-if-changed={}", source.display());
    let out = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("i18n");
    fs::create_dir_all(&out).expect("create OUT_DIR/i18n");
    for entry in fs::read_dir(source).expect("assets/i18n") {
        let path = entry.expect("entry").path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
        if !(name.starts_with("shell") && name.ends_with(".json")) {
            continue;
        }
        println!("cargo:rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path).expect("read shell table");
        let table: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let kept: serde_json::Map<String, serde_json::Value> = table
            .into_iter()
            .map(|(key, texts)| {
                let texts = texts.as_object().unwrap_or_else(|| panic!("{name}: {key} is not a language map"));
                let only: serde_json::Map<String, serde_json::Value> =
                    texts.iter().filter(|(code, _)| EMBEDDED.contains(&code.as_str())).map(|(c, v)| (c.clone(), v.clone())).collect();
                (key, serde_json::Value::Object(only))
            })
            .collect();
        fs::write(out.join(&name), serde_json::to_string(&kept).expect("serialise")).expect("write web shell table");
    }
}
