//! Interface text in Studio's six languages.
//!
//! The catalogue is Studio's own (`src/bikecraft/studio_assets/messages*.js`),
//! bundled at build time by `build.rs`, so the desktop app uses the same keys
//! and the same words. Strings only the desktop app needs live in
//! `messages-native.json` under the `desktop.` prefix, in the same languages.
//! A missing key or language fails the build, not the user.

use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use serde_json::Value;

/// Language codes in Studio's order, with their own names.
pub const LANGUAGES: [(&str, &str); 6] = [
    ("it", "Italiano"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("fr", "Français"),
    ("pt", "Português"),
];

type Catalogue = HashMap<String, [String; 6]>;

fn catalogue() -> &'static Catalogue {
    static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        let raw: HashMap<String, HashMap<String, String>> =
            serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/messages.json")))
                .expect("the bundled catalogue is checked by build.rs");
        raw.into_iter()
            .map(|(key, texts)| {
                let texts = LANGUAGES.map(|(code, _)| texts.get(code).cloned().unwrap_or_default());
                (key, texts)
            })
            .collect()
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct I18n {
    language: usize,
}

impl I18n {
    pub fn new(code: &str) -> Self {
        Self { language: LANGUAGES.iter().position(|(known, _)| *known == code).unwrap_or(0) }
    }

    /// The first supported language among the system's preferred ones, as
    /// Studio does with the browser's (English when none is supported).
    pub fn detect() -> Self {
        Self::new(&first_supported(&system_languages()))
    }

    pub fn language(&self) -> &'static str {
        LANGUAGES[self.language].0
    }

    pub fn set_language(&mut self, code: &str) -> bool {
        match LANGUAGES.iter().position(|(known, _)| *known == code) {
            Some(index) => {
                self.language = index;
                true
            }
            None => false,
        }
    }

    pub fn has(key: &str) -> bool {
        catalogue().contains_key(key)
    }

    /// The text for `key`. An unknown key shows itself, so it is noticed.
    pub fn t(&self, key: &str) -> String {
        catalogue().get(key).map_or_else(|| key.to_string(), |texts| texts[self.language].clone())
    }

    /// The text for `key` with `{name}` placeholders filled in.
    pub fn f(&self, key: &str, values: &[(&str, &str)]) -> String {
        fill(&self.t(key), values)
    }
}

/// Replace `{name}` with its value; unknown placeholders become empty, as in Studio.
pub fn fill(pattern: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut rest = pattern;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) if after[..end].chars().all(|c| c.is_ascii_alphabetic()) && end > 0 => {
                let name = &after[..end];
                out.push_str(values.iter().find(|(key, _)| *key == name).map_or("", |(_, value)| value));
                rest = &after[end + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn first_supported(tags: &[String]) -> String {
    for tag in tags {
        let code = tag.trim().to_ascii_lowercase();
        let code = code.split(['-', '_', '.']).next().unwrap_or_default();
        if LANGUAGES.iter().any(|(known, _)| *known == code) {
            return code.to_string();
        }
    }
    "en".into()
}

fn system_languages() -> Vec<String> {
    let mut tags = Vec::new();
    #[cfg(target_os = "macos")]
    {
        // An application opened from the Finder has no LANG: ask the system.
        let output = Command::new("defaults")
            .args(["read", "-g", "AppleLanguages"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        if let Ok(output) = output {
            let text = String::from_utf8_lossy(&output.stdout);
            tags.extend(text.split('"').skip(1).step_by(2).map(str::to_string));
        }
    }
    for name in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(value) = std::env::var(name) {
            tags.extend(
                value.split(':').filter(|tag| !tag.is_empty() && *tag != "C" && *tag != "POSIX").map(str::to_string),
            );
        }
    }
    tags
}

/// Every key of the bundled catalogue, for tests and tools.
pub fn keys() -> impl Iterator<Item = &'static str> {
    catalogue().keys().map(String::as_str)
}

/// A JSON value shown as text: numbers without needless decimals.
pub fn number(value: &Value, decimals: usize) -> String {
    value.as_f64().map_or_else(|| value.to_string(), |number| format!("{number:.decimals$}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_holds_studios_keys_in_six_languages() {
        assert!(keys().count() > 4000, "Studio's catalogue was bundled");
        let mut italian = I18n::new("it");
        assert_eq!(italian.t("panel.geometry"), "Geometria telaio");
        assert!(italian.set_language("de"));
        assert_ne!(italian.t("panel.geometry"), "Geometria telaio");
        assert!(!italian.set_language("xx"));
        for (code, _) in LANGUAGES {
            let i18n = I18n::new(code);
            assert_eq!(i18n.language(), code);
            assert!(!i18n.t("desktop.diag.title").is_empty());
            assert!(!i18n.t("common.undo").is_empty());
        }
        assert_eq!(I18n::new("it").t("no.such.key"), "no.such.key");
    }

    #[test]
    fn placeholders_are_filled_like_studio() {
        assert_eq!(fill("Pronto · {url} · processo {pid}", &[("url", "u"), ("pid", "7")]), "Pronto · u · processo 7");
        assert_eq!(fill("{missing} ok", &[]), " ok");
        assert_eq!(fill("braces { stay } and {}", &[]), "braces { stay } and {}");
        let text = I18n::new("en").f("desktop.host.failed", &[("message", "boom")]);
        assert_eq!(text, "Local engine unavailable: boom");
    }

    #[test]
    fn the_language_follows_the_first_supported_preference() {
        let tags = |list: &[&str]| list.iter().map(|tag| tag.to_string()).collect::<Vec<_>>();
        assert_eq!(first_supported(&tags(&["ja-JP", "fr-CA", "it"])), "fr");
        assert_eq!(first_supported(&tags(&["pt_PT.UTF-8"])), "pt");
        assert_eq!(first_supported(&tags(&["ja"])), "en");
        assert_eq!(first_supported(&[]), "en");
    }
}
