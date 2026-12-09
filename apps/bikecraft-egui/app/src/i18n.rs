//! Interface text in Studio's six languages (it, en, de, es, fr, pt).
//!
//! Two tables, both plain JSON embedded in the binary:
//! - `assets/i18n/shell.json`: the egui shell's own keys (`key -> {it, en, de, es, fr, pt}`),
//!   including the command, tab and group labels of the command table (`cmd.*`, `tab.*`,
//!   `group.*`), plus one `shell-<group>.json` per U3 package ([`SHELL`]), same shape, so
//!   packages add keys without touching each other's files (a key lives in one file only);
//! - `assets/i18n/studio.<lang>.json`: Studio's message tables (`messages*.js`), ported by
//!   `tools/port-messages.mjs` with Studio's keys and `{placeholders}`. U1 uses a few of
//!   them (starter names); the rest are loaded for the phases that bring their panels.
//!
//! Each table is parsed on first use of its language. Lookup order: the shell table, then
//! Studio's table, both in the active language, then English, then Italian.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    It,
    En,
    De,
    Es,
    Fr,
    Pt,
}

/// The shell tables: (file, text). One per U3 package besides the shared one.
pub const SHELL: &[(&str, &str)] = &[
    ("shell.json", include_str!("../assets/i18n/shell.json")),
    ("shell-telaio.json", include_str!("../assets/i18n/shell-telaio.json")),
    ("shell-componenti.json", include_str!("../assets/i18n/shell-componenti.json")),
    ("shell-trasmissione.json", include_str!("../assets/i18n/shell-trasmissione.json")),
    ("shell-ciclista.json", include_str!("../assets/i18n/shell-ciclista.json")),
    ("shell-studi.json", include_str!("../assets/i18n/shell-studi.json")),
    ("shell-vista.json", include_str!("../assets/i18n/shell-vista.json")),
];

type Raw = HashMap<String, HashMap<String, String>>;

/// Every shell table merged; panics (in tests, first use) when a key is in two files.
fn shell_raw() -> Raw {
    let mut all = Raw::new();
    for (file, text) in SHELL {
        let part: Raw = serde_json::from_str(text).unwrap_or_else(|e| panic!("{file}: {e}"));
        for (k, v) in part {
            assert!(all.insert(k.clone(), v).is_none(), "{file}: key {k} is already in another shell table");
        }
    }
    all
}
const STUDIO: [&str; 6] = [
    include_str!("../assets/i18n/studio.it.json"),
    include_str!("../assets/i18n/studio.en.json"),
    include_str!("../assets/i18n/studio.de.json"),
    include_str!("../assets/i18n/studio.es.json"),
    include_str!("../assets/i18n/studio.fr.json"),
    include_str!("../assets/i18n/studio.pt.json"),
];

type Table = HashMap<&'static str, &'static str>;

/// Leak parsed strings once: tables live for the whole run and `t` hands out `&'static str`.
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn shell(lang: Lang) -> &'static Table {
    static TABLES: OnceLock<[Table; 6]> = OnceLock::new();
    &TABLES.get_or_init(|| {
        let raw = shell_raw();
        let mut out: [Table; 6] = Default::default();
        for (key, texts) in raw {
            let key = leak(key);
            for l in Lang::ALL {
                if let Some(v) = texts.get(l.code()).filter(|v| !v.is_empty()) {
                    out[l.index()].insert(key, leak(v.clone()));
                }
            }
        }
        out
    })[lang.index()]
}

fn studio(lang: Lang) -> &'static Table {
    static TABLES: [OnceLock<Table>; 6] = [const { OnceLock::new() }; 6];
    TABLES[lang.index()].get_or_init(|| {
        let raw: HashMap<String, String> = serde_json::from_str(STUDIO[lang.index()]).expect("studio messages");
        raw.into_iter().map(|(k, v)| (leak(k), leak(v))).collect()
    })
}

impl Lang {
    pub const ALL: [Lang; 6] = [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt];

    pub fn index(self) -> usize {
        self as usize
    }

    /// The code the core and Studio use ("it", "en", ...).
    pub fn code(self) -> &'static str {
        ["it", "en", "de", "es", "fr", "pt"][self.index()]
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code))
    }

    /// The language's own name, as language pickers show it.
    pub fn native_name(self) -> &'static str {
        ["Italiano", "English", "Deutsch", "Español", "Français", "Português"][self.index()]
    }

    fn lookup(self, key: &str) -> Option<&'static str> {
        shell(self).get(key).or_else(|| studio(self).get(key)).copied()
    }

    /// The text for `key`, falling back to English, then Italian, then "?".
    pub fn t(self, key: &str) -> &'static str {
        self.lookup(key).or_else(|| Lang::En.lookup(key)).or_else(|| Lang::It.lookup(key)).unwrap_or("?")
    }

    /// Whether `key` exists in this language's own tables (no fallback).
    pub fn has(self, key: &str) -> bool {
        self.lookup(key).is_some()
    }

    /// `t(key)` with `{name}` placeholders filled from `values`.
    pub fn f(self, key: &str, values: &[(&str, &str)]) -> String {
        fill(self.t(key), values)
    }
}

/// Replace `{name}` placeholders (Studio's syntax); unknown names become empty, as in Studio.
pub fn fill(pattern: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut rest = pattern;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) if after[..end].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && end > 0 => {
                let name = &after[..end];
                out.push_str(values.iter().find(|(k, _)| *k == name).map_or("", |(_, v)| v));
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

/// Names inside `{...}` in a pattern, sorted (for placeholder checks).
pub fn placeholders(pattern: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = pattern;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) if end > 0 && after[..end].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
                out.push(after[..end].to_string());
                rest = &after[end + 1..];
            }
            _ => rest = after,
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_shell_key_with_its_placeholders() {
        let raw = shell_raw();
        for (key, texts) in &raw {
            let want = placeholders(&texts["it"]);
            assert_eq!(placeholders(&texts["en"]), want, "{key}: en placeholders");
            for l in Lang::ALL {
                let v = texts.get(l.code()).unwrap_or_else(|| panic!("{key}: no {}", l.code()));
                assert!(!v.is_empty(), "{key}: empty {}", l.code());
                assert_eq!(placeholders(v), want, "{key}: {} placeholders", l.code());
            }
        }
    }

    #[test]
    fn studio_tables_are_complete_in_every_language() {
        let it = studio(Lang::It);
        assert!(it.len() > 4000, "{} Studio messages", it.len());
        for l in Lang::ALL {
            let table = studio(l);
            assert_eq!(table.len(), it.len(), "{} has {} messages", l.code(), table.len());
            for (key, pattern) in it {
                let other = table.get(key).unwrap_or_else(|| panic!("{} misses {key}", l.code()));
                assert_eq!(placeholders(other), placeholders(pattern), "{key} in {}", l.code());
            }
        }
    }

    #[test]
    fn lookup_falls_back_and_fills() {
        assert_eq!(Lang::De.t("preset.road"), "Rennrad");
        assert_eq!(Lang::En.t("home"), "Start");
        assert_eq!(Lang::Fr.t("no.such.key"), "?");
        assert_eq!(fill("{a} · {b} {", &[("a", "1"), ("b", "2")]), "1 · 2 {");
        assert_eq!(Lang::En.f("close_title", &[("name", "Gravel")]), "Save the changes to “Gravel”?");
        assert_eq!(Lang::from_code("PT"), Some(Lang::Pt));
    }
}
