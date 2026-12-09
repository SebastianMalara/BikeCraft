//! Interface text in Studio's six languages (it, en, de, es, fr, pt).
//!
//! Two tables, both plain JSON:
//! - `assets/i18n/shell.json`: the egui shell's own keys (`key -> {it, en, de, es, fr, pt}`),
//!   including the command, tab and group labels of the command table (`cmd.*`, `tab.*`,
//!   `group.*`);
//! - `assets/i18n/studio.<lang>.json`: Studio's message tables (`messages*.js`), ported by
//!   `tools/port-messages.mjs` with Studio's keys and `{placeholders}`. U1 uses a few of
//!   them (starter names); the rest are loaded for the phases that bring their panels.
//!
//! The native app embeds all six Studio tables. The web build embeds only Italian and
//! English to keep the download small: [`ensure_loaded`] fetches the other four from
//! `i18n/studio.<code>.json` next to the page when the user picks that language. Until
//! the table arrives, and when the download fails, lookups fall back to English;
//! [`take_failure`] hands a failed load to the app, which shows a toast and switches the
//! interface to English.
//!
//! Each table is parsed on first use of its language. Lookup order: the shell table, then
//! Studio's table, both in the active language, then English, then Italian.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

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

const SHELL: &str = include_str!("../assets/i18n/shell.json");

/// Studio's table per language. Native embeds all six; the web build embeds only
/// Italian and English and fetches the rest on demand (see [`ensure_loaded`]).
#[cfg(not(target_family = "wasm"))]
const STUDIO: [Option<&str>; 6] = [
    Some(include_str!("../assets/i18n/studio.it.json")),
    Some(include_str!("../assets/i18n/studio.en.json")),
    Some(include_str!("../assets/i18n/studio.de.json")),
    Some(include_str!("../assets/i18n/studio.es.json")),
    Some(include_str!("../assets/i18n/studio.fr.json")),
    Some(include_str!("../assets/i18n/studio.pt.json")),
];
#[cfg(target_family = "wasm")]
const STUDIO: [Option<&str>; 6] =
    [Some(include_str!("../assets/i18n/studio.it.json")), Some(include_str!("../assets/i18n/studio.en.json")), None, None, None, None];

type Table = HashMap<&'static str, &'static str>;

/// Parsed Studio tables: embedded tables are parsed on first use, fetched web tables
/// land here when their download finishes.
static STUDIO_TABLES: [OnceLock<Table>; 6] = [const { OnceLock::new() }; 6];

/// Bumped whenever a fetched table arrives or fails, so the app can redraw and relabel
/// with the new text.
static REVISION: AtomicU64 = AtomicU64::new(0);

/// Web loads that failed; the app drains one per frame to toast and to fall back.
static FAILURES: Mutex<Vec<(Lang, String)>> = Mutex::new(Vec::new());

/// Leak parsed strings once: tables live for the whole run and `t` hands out `&'static str`.
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn parse_studio(raw: &str) -> Result<Table, String> {
    let raw: HashMap<String, String> = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    Ok(raw.into_iter().map(|(k, v)| (leak(k), leak(v))).collect())
}

fn shell(lang: Lang) -> &'static Table {
    static TABLES: OnceLock<[Table; 6]> = OnceLock::new();
    &TABLES.get_or_init(|| {
        let raw: HashMap<String, HashMap<String, String>> = serde_json::from_str(SHELL).expect("shell.json");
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

/// The language's Studio table, if this build has it (embedded or already fetched).
fn studio(lang: Lang) -> Option<&'static Table> {
    let cell = &STUDIO_TABLES[lang.index()];
    if let Some(table) = cell.get() {
        return Some(table);
    }
    let raw = STUDIO[lang.index()]?;
    Some(cell.get_or_init(|| parse_studio(raw).expect("studio messages")))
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

    fn lookup_with(self, key: &str, studio_of: impl Fn(Lang) -> Option<&'static Table>) -> Option<&'static str> {
        shell(self).get(key).or_else(|| studio_of(self).and_then(|t| t.get(key))).copied()
    }

    /// The text for `key`, falling back to English, then Italian, then "?".
    pub fn t(self, key: &str) -> &'static str {
        self.t_with(key, studio)
    }

    fn t_with(self, key: &str, studio_of: impl Fn(Lang) -> Option<&'static Table> + Copy) -> &'static str {
        self.lookup_with(key, studio_of)
            .or_else(|| Lang::En.lookup_with(key, studio_of))
            .or_else(|| Lang::It.lookup_with(key, studio_of))
            .unwrap_or("?")
    }

    /// Whether `key` exists in this language's own tables (no fallback).
    pub fn has(self, key: &str) -> bool {
        self.has_with(key, studio)
    }

    fn has_with(self, key: &str, studio_of: impl Fn(Lang) -> Option<&'static Table>) -> bool {
        self.lookup_with(key, studio_of).is_some()
    }

    /// `t(key)` with `{name}` placeholders filled from `values`.
    pub fn f(self, key: &str, values: &[(&str, &str)]) -> String {
        fill(self.t(key), values)
    }
}

/// Fetches the Studio table of a language this build does not embed. Native has all six
/// and does nothing. On the web the download runs in the background; when it finishes,
/// [`revision`] changes and the context is asked to repaint.
pub fn ensure_loaded(lang: Lang, ctx: &egui::Context) {
    #[cfg(target_family = "wasm")]
    load_web(lang, ctx);
    #[cfg(not(target_family = "wasm"))]
    let _ = (lang, ctx);
}

/// Changes whenever a fetched language table has arrived or failed.
pub fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

/// A language whose web table could not be loaded, with the reason; one per call.
pub fn take_failure() -> Option<(Lang, String)> {
    FAILURES.lock().ok().and_then(|mut failures| failures.pop())
}

#[cfg(target_family = "wasm")]
fn load_web(lang: Lang, ctx: &egui::Context) {
    static IN_FLIGHT: [std::sync::atomic::AtomicBool; 6] = [const { std::sync::atomic::AtomicBool::new(false) }; 6];
    if studio(lang).is_some() || IN_FLIGHT[lang.index()].swap(true, Ordering::SeqCst) {
        return;
    }
    let ctx = ctx.clone();
    mark(&format!("bikecraft-i18n-{}-start", lang.code()));
    wasm_bindgen_futures::spawn_local(async move {
        let loaded = fetch_studio(lang).await.and_then(|raw| parse_studio(&raw));
        match loaded {
            Ok(table) => {
                let _ = STUDIO_TABLES[lang.index()].set(table);
            }
            Err(reason) => {
                if let Ok(mut failures) = FAILURES.lock() {
                    failures.push((lang, reason));
                }
            }
        }
        IN_FLIGHT[lang.index()].store(false, Ordering::SeqCst);
        REVISION.fetch_add(1, Ordering::SeqCst);
        mark(&format!("bikecraft-i18n-{}-ready", lang.code()));
        ctx.request_repaint();
    });
}

/// Downloads `i18n/studio.<code>.json`, relative to the page, as the web build script
/// copies it there.
#[cfg(target_family = "wasm")]
async fn fetch_studio(lang: Lang) -> Result<String, String> {
    use wasm_bindgen::JsCast as _;

    let url = format!("i18n/studio.{}.json", lang.code());
    let window = web_sys::window().ok_or_else(|| format!("{url}: no window"))?;
    let response = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str(&url)).await.map_err(|_| format!("{url}: network error"))?;
    let response: web_sys::Response = response.dyn_into().map_err(|_| format!("{url}: not a response"))?;
    if !response.ok() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    let text = wasm_bindgen_futures::JsFuture::from(response.text().map_err(|_| format!("{url}: unreadable"))?)
        .await
        .map_err(|_| format!("{url}: unreadable"))?;
    text.as_string().ok_or_else(|| format!("{url}: not text"))
}

/// A performance mark for the browser measurements (`performance.getEntriesByName`).
#[cfg(target_family = "wasm")]
fn mark(name: &str) {
    if let Some(performance) = web_sys::window().and_then(|w| w.performance()) {
        let _ = performance.mark(name);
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
        let raw: HashMap<String, HashMap<String, String>> = serde_json::from_str(SHELL).unwrap();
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
        let it = studio(Lang::It).expect("Italian embedded");
        assert!(it.len() > 4000, "{} Studio messages", it.len());
        for l in Lang::ALL {
            let table = studio(l).expect("all languages embedded natively");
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

    #[test]
    fn missing_web_table_falls_back_to_english() {
        // The web build embeds only Italian and English. A German table that has not
        // arrived yet, or whose download failed, must leave the interface readable.
        let embedded = |l: Lang| if matches!(l, Lang::It | Lang::En) { studio(l) } else { None };
        assert!(!Lang::De.has_with("preset.road", embedded));
        assert_eq!(Lang::De.t_with("preset.road", embedded), "Road");
        assert_eq!(Lang::De.t_with("preset.road", embedded), Lang::En.t("preset.road"));
        // Shell text is embedded for every language and keeps its language.
        assert_eq!(Lang::De.t_with("home", embedded), "Start");
        // Once the table is there, the language wins over the English fallback.
        assert_eq!(Lang::De.t_with("preset.road", studio), "Rennrad");
    }
}
