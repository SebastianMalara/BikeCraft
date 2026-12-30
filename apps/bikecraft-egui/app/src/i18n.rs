//! Interface text in Studio's six languages (it, en, de, es, fr, pt).
//!
//! Two kinds of table, both plain JSON:
//! - `assets/i18n/shell.json`: the egui shell's own keys (`key -> {it, en, de, es, fr, pt}`),
//!   including the command, tab and group labels of the command table (`cmd.*`, `tab.*`,
//!   `group.*`), plus one `shell-<group>.json` per U3 package ([`SHELL_FILES`]), same shape,
//!   so packages add keys without touching each other's files (a key lives in one file only);
//! - `assets/i18n/studio.<lang>.json`: tables first ported from Studio (`messages*.js`), with
//!   Studio's keys and `{placeholders}`, now edited by hand.
//!
//! The native app embeds every table in all six languages. The web build keeps the
//! startup module small: it embeds only the Italian tables. `build.rs` writes one file per other language with its merged
//! shell table and Studio's table (`i18n/lang.<code>.json` next to the page). index.html
//! fetches the active language's file while the module downloads and `main.rs` hands it
//! to [`install`] before the first frame; [`ensure_loaded`] fetches another language's
//! file when the user picks it. Until the text arrives, and when the download fails, lookups
//! fall back to English when loaded, otherwise Italian; [`take_failure`] hands a failed load to the app, which shows a
//! toast and switches to English, or to Italian if English failed.
//!
//! My parts' keys (`shell-mine.json`) are not in the web build's startup module or language
//! files: they arrive in every language with the My parts module, as `i18n/parts.<code>.json`
//! ([`install_parts`], `forms/componenti/deferred.rs`).
//!
//! Each table is parsed on first use of its language. Lookup order: the shell table, My
//! parts' table, Studio's table, all in the active language, then English, then Italian.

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

/// The languages this build embeds; the web build fetches the others.
const EMBEDDED: [bool; 6] = if cfg!(target_family = "wasm") { [true, false, false, false, false, false] } else { [true; 6] };

macro_rules! shell_files {
    ($($file:literal),* $(,)?) => {
        /// The shell tables' file names: the shared one and one per U3 package. `build.rs`
        /// writes the web build's Italian copies of every `shell*.json`.
        pub const SHELL_FILES: &[&str] = &[$($file),*];
        /// The embedded shell tables: (file, text).
        #[cfg(not(target_family = "wasm"))]
        pub const SHELL: &[(&str, &str)] = &[$(($file, include_str!(concat!("../assets/i18n/", $file)))),*];
        /// The embedded shell tables: (file, text), Italian only.
        #[cfg(target_family = "wasm")]
        pub const SHELL: &[(&str, &str)] = &[$(($file, include_str!(concat!(env!("OUT_DIR"), "/i18n/", $file)))),*];
    };
}
shell_files!(
    "shell.json",
    "shell-telaio.json",
    "shell-componenti.json",
    "shell-trasmissione.json",
    "shell-ciclista.json",
    "shell-studi.json",
    "shell-vista.json",
    // U4 (docs/u4-split-plan.md), one per package.
    "shell-tavola.json",
    "shell-quote.json",
    "shell-officina.json",
    "shell-esporta.json",
    "shell-modello.json",
    "shell-genera.json",
    "shell-color-sc2.json",
    // K1 suspension kinematics: the study window of the `kinematics` command.
    "shell-kinematics.json",
    // Wave 2 group H: CSV import, Settings navigation and search, tube procurement BOM.
    "shell-import.json",
    // SC2-18 copy residuals.
    "shell-sc2-italian.json",
    // The bike wizard and size guide of the Start page (#188, #196).
    "shell-wizard.json",
    "shell-sizes.json",
    // SC2-17 Home copy; its Compatibility diagram table below stays deferred.
    "shell-sc2-home.json",
    // Project archive, encrypted sharing and templates (Start page, File commands).
    "shell-archivio.json",
    // Joining methods per joint (#232).
    "shell-joints.json",
    // Frame features: bosses, mounts, ports and cable fittings on the shared placement (#226).
    "shell-features.json",
    // Finished-frame inspection (#242).
    "shell-ispezione.json",
    // Workshop stock: facing allowance (#245), cut plan (#240), tube labels (#241).
    "shell-stock.json",
    "shell-sections.json",
    // My parts (#311). The web build leaves it out of the startup module and the language
    // files: `build.rs` writes `i18n/parts.<code>.json`, fetched with the My parts module.
    "shell-mine.json",
    // The panel diagrams (`forms/diagram.rs`): drawings and datum texts. They load with My
    // parts' module, so the web build leaves them out of the startup module and the
    // language files too: `build.rs` puts them in `i18n/parts.<code>.json`.
    "shell-diagrams.json",
    "shell-diagram-rear.json",
    "shell-diagram-refusal.json",
    "shell-diagram-front.json",
    "shell-diagram-cockpit-sc2.json",
    "shell-diagrams-tubes.json",
    "shell-diagram-motor.json",
    "shell-diagram-power-unit-sc2.json",
    "shell-diagram-studies.json",
    "shell-diagram-references.json",
    "shell-diagram-solve-modes.json",
    "shell-diagram-special.json",
    "shell-diagram-frame.json",
    "shell-diagram-add-tube.json",
    "shell-diagram-seating.json",
    "shell-diagram-wheels.json",
    "shell-diagram-beam.json",
    "shell-diagram-drivetrain.json",
    "shell-diagram-tube-profile.json",
    "shell-diagram-rider.json",
    "shell-diagram-slider.json",
    "shell-diagram-slide-fields.json",
    "shell-diagram-import.json",
    "shell-diagram-checks.json",
    "shell-diagram-accessories.json",
    "shell-diagram-tubes-sc2.json",
    "shell-diagram-esporta-sheet.json",
    "shell-diagram-fit.json",
    "shell-diagram-parts.json",
    "shell-diagram-size-run.json",
    "shell-diagram-color-sc2.json",
    "shell-diagram-sc2-home.json",
    "shell-diagram-stays-sc2.json",
    // Why a file was withheld or a record refused, and the add-tube panel's own texts.
    "shell-diagram-reasons.json",
    "shell-diagram-member-mass.json",
);

type Raw = HashMap<String, HashMap<String, String>>;

/// Shell tables merged; fails when a key is in two files.
fn merge_shell<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Raw, String> {
    let mut all = Raw::new();
    for (file, text) in files {
        let part: Raw = serde_json::from_str(text).map_err(|e| format!("{file}: {e}"))?;
        for (k, v) in part {
            if all.contains_key(&k) {
                return Err(format!("{file}: key {k} is already in another shell table"));
            }
            all.insert(k, v);
        }
    }
    Ok(all)
}

/// Every embedded shell table merged; panics (in tests, first use) on a duplicate key.
fn shell_raw() -> Raw {
    merge_shell(SHELL.iter().copied()).unwrap_or_else(|e| panic!("{e}"))
}

/// Studio's table per language. Native embeds all six; the web build embeds Italian and
/// fetches the active language at start, the others on demand (see [`install`]).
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
const STUDIO: [Option<&str>; 6] = [Some(include_str!("../assets/i18n/studio.it.json")), None, None, None, None, None];

type Table = HashMap<&'static str, &'static str>;

/// Parsed tables per language: embedded ones are parsed on first use, fetched web tables
/// land here when their download finishes.
static SHELL_TABLES: [OnceLock<Table>; 6] = [const { OnceLock::new() }; 6];
static STUDIO_TABLES: [OnceLock<Table>; 6] = [const { OnceLock::new() }; 6];
/// My parts' table per language on the web, fetched with its module ([`install_parts`]).
/// Native finds those keys in the shell tables.
static PARTS_TABLES: [OnceLock<Table>; 6] = [const { OnceLock::new() }; 6];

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

/// One language's column of the merged shell tables.
fn shell_column(raw: &Raw, lang: Lang) -> Table {
    raw.iter()
        .filter_map(|(key, texts)| {
            // "*" is a text that is the same in every language (a drawing).
            texts.get(lang.code()).or_else(|| texts.get("*")).filter(|v| !v.is_empty()).map(|v| (leak(key.clone()), leak(v.clone())))
        })
        .collect()
}

/// The language's shell table, if this build has it (embedded or already fetched).
fn shell(lang: Lang) -> Option<&'static Table> {
    static RAW: OnceLock<Raw> = OnceLock::new();
    let cell = &SHELL_TABLES[lang.index()];
    if let Some(table) = cell.get() {
        return Some(table);
    }
    EMBEDDED[lang.index()].then(|| cell.get_or_init(|| shell_column(RAW.get_or_init(shell_raw), lang)))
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

/// The language's tables this build has now: (shell, Studio).
type Tables = (Option<&'static Table>, Option<&'static Table>);

fn tables(lang: Lang) -> Tables {
    (shell(lang), studio(lang))
}

/// Tests stand in for the web's cold start: until `deferred::TEXTS` is ready,
/// the tables that arrive with the second module are not there.
#[cfg(test)]
fn held(lang: Lang, key: &str) -> bool {
    use crate::forms::componenti::deferred::{Status, BASE_LATE, KEPT, TEXTS};
    static LATE: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    let late = LATE.get_or_init(|| {
        let late = SHELL.iter().filter(|(file, _)| *file == "shell-mine.json" || file.starts_with("shell-diagram"));
        late.flat_map(|(_, text)| serde_json::from_str::<HashMap<String, serde_json::Value>>(text).unwrap().into_keys()).collect()
    });
    if late.contains(key) {
        KEPT.get() != Some(lang) && TEXTS.get() != Status::Ready
    } else {
        BASE_LATE.get() == Some(lang)
    }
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

    fn lookup_with(self, key: &str, tables_of: impl Fn(Lang) -> Tables) -> Option<&'static str> {
        #[cfg(test)]
        if held(self, key) {
            return None;
        }
        let (shell, studio) = tables_of(self);
        let parts = PARTS_TABLES[self.index()].get();
        shell.and_then(|t| t.get(key)).or_else(|| parts.and_then(|t| t.get(key))).or_else(|| studio.and_then(|t| t.get(key))).copied()
    }

    /// The text for `key`, falling back to English, then Italian, then "?".
    ///
    /// Native builds hold every text, so a key without one is a bug: debug and test builds
    /// stop there. Italian is checked by itself, because the web build embeds only Italian
    /// and the fallback would hide a text it lacks. A caller whose key may be unknown uses
    /// [`Lang::find`].
    #[cfg_attr(target_family = "wasm", inline(never))]
    pub fn t(self, key: &str) -> &'static str {
        #[cfg(test)]
        if held(self, key) {
            return "?";
        }
        #[cfg(not(target_family = "wasm"))]
        debug_assert!(self.complete_with(key, tables), "no interface text for \"{key}\" in {} or in Italian", self.code());
        self.t_with(key, tables)
    }

    /// The text for a key that may be unknown (built from an id in a document or a library),
    /// with the fallback of [`Lang::t`].
    pub fn find(self, key: &str) -> Option<&'static str> {
        self.find_with(key, tables)
    }

    fn t_with(self, key: &str, tables_of: impl Fn(Lang) -> Tables + Copy) -> &'static str {
        self.find_with(key, tables_of).unwrap_or("?")
    }

    fn find_with(self, key: &str, tables_of: impl Fn(Lang) -> Tables + Copy) -> Option<&'static str> {
        self.lookup_with(key, tables_of).or_else(|| Lang::En.lookup_with(key, tables_of)).or_else(|| Lang::It.lookup_with(key, tables_of))
    }

    /// Whether both this language and Italian hold `key`, with no fallback between them.
    #[cfg(not(target_family = "wasm"))]
    fn complete_with(self, key: &str, tables_of: impl Fn(Lang) -> Tables + Copy) -> bool {
        [self, Lang::It].into_iter().all(|l| l.lookup_with(key, tables_of).is_some())
    }

    /// Whether `key` exists in this language's own tables (no fallback).
    pub fn has(self, key: &str) -> bool {
        self.lookup_with(key, tables).is_some()
    }

    /// Format a change with a plus sign when its displayed value is positive.
    pub fn signed_number(self, value: f64, decimals: usize) -> String {
        let formatted = self.number(value, decimals);
        if value > 0.0 && value.is_finite() && formatted != "0" {
            format!("+{formatted}")
        } else {
            formatted
        }
    }

    /// Format a number for display in this language.
    pub fn number(self, value: f64, decimals: usize) -> String {
        bikecraft_presentation::standard_dimensions::number(value, decimals, self.code())
    }

    /// `t(key)` with `{name}` placeholders filled from `values`.
    pub fn f(self, key: &str, values: &[(&str, &str)]) -> String {
        // Nothing to quote back: an empty box, or one of spaces only, asks for a number.
        let blank = key == "field_invalid" && values.iter().any(|(name, value)| *name == "text" && value.trim().is_empty());
        fill(self.t(if blank { "refusal.empty" } else { key }), values)
    }
}

/// Fetches the tables of a language this build does not embed. Native has all six and
/// does nothing. On the web the download runs in the background; when it finishes,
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
    if (shell(lang).is_some() && studio(lang).is_some()) || IN_FLIGHT[lang.index()].swap(true, Ordering::SeqCst) {
        return;
    }
    let ctx = ctx.clone();
    mark(&format!("bikecraft-i18n-{}-start", lang.code()));
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(reason) = fetch_language(lang).await {
            if let Ok(mut failures) = FAILURES.lock() {
                failures.push((lang, reason));
            }
        }
        IN_FLIGHT[lang.index()].store(false, Ordering::SeqCst);
        REVISION.fetch_add(1, Ordering::SeqCst);
        mark(&format!("bikecraft-i18n-{}-ready", lang.code()));
        ctx.request_repaint();
    });
}

/// The language's one web file, `i18n/lang.<code>.json` next to the page: its merged
/// shell table and Studio's table (`build.rs` writes it, `build-web.sh` copies it).
#[cfg(target_family = "wasm")]
async fn fetch_language(lang: Lang) -> Result<(), String> {
    let url = format!("i18n/lang.{}.json", lang.code());
    let text = fetch_text(&url).await?;
    mark(&format!("bikecraft-i18n-{}-fetched", lang.code()));
    install(lang, &text).map_err(|e| format!("{url}: {e}"))
}

/// Install a language's web file (the text of `i18n/lang.<code>.json`): `main.rs`
/// does it for the active language before the first frame.
pub fn install(lang: Lang, text: &str) -> Result<(), String> {
    #[derive(Deserialize)]
    struct LangFile {
        shell: HashMap<String, String>,
        studio: HashMap<String, String>,
    }
    let leaked = |m: HashMap<String, String>| -> Table { m.into_iter().map(|(k, v)| (leak(k), leak(v))).collect() };
    let file: LangFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let _ = SHELL_TABLES[lang.index()].set(leaked(file.shell));
    let _ = STUDIO_TABLES[lang.index()].set(leaked(file.studio));
    REVISION.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

/// Whether My parts' text is here in `lang`: always natively, on the web once
/// [`install_parts`] has its file.
pub fn parts_loaded(lang: Lang) -> bool {
    !cfg!(target_family = "wasm") || PARTS_TABLES[lang.index()].get().is_some()
}

/// The deferred texts of `lang` whose key starts with `prefix`, keyed by the rest.
/// Empty on the web until [`install_parts`] has its file.
pub fn deferred_texts(lang: Lang, prefix: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    #[cfg(target_family = "wasm")]
    let table = PARTS_TABLES[lang.index()].get();
    #[cfg(not(target_family = "wasm"))]
    let table = shell(lang);
    table.into_iter().flatten().filter_map(move |(key, text)| Some((key.strip_prefix(prefix)?, *text)))
}

/// Install My parts' table of a language (the text of `i18n/parts.<code>.json`).
pub fn install_parts(lang: Lang, text: &str) -> Result<(), String> {
    let raw: HashMap<String, String> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let _ = PARTS_TABLES[lang.index()].set(raw.into_iter().map(|(k, v)| (leak(k), leak(v))).collect());
    REVISION.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

/// Downloads and installs My parts' table of a language, `i18n/parts.<code>.json`.
#[cfg(target_family = "wasm")]
pub async fn fetch_parts(lang: Lang) -> Result<(), String> {
    let url = format!("i18n/parts.{}.json", lang.code());
    let text = fetch_text(&url).await?;
    install_parts(lang, &text).map_err(|e| format!("{url}: {e}"))?;
    mark(&format!("bikecraft-parts-{}-ready", lang.code()));
    Ok(())
}

/// Downloads a text file relative to the page.
#[cfg(target_family = "wasm")]
pub(crate) async fn fetch_text(url: &str) -> Result<String, String> {
    use wasm_bindgen::JsCast as _;

    let window = web_sys::window().ok_or_else(|| format!("{url}: no window"))?;
    // A download that never answers is a failed one, so the retry can be offered.
    let deadline = js_sys::Promise::new(&mut |_, reject| {
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&reject, 45_000);
    });
    let in_time = |promise: js_sys::Promise| wasm_bindgen_futures::JsFuture::from(js_sys::Promise::race(&js_sys::Array::of2(&promise, &deadline)));
    let response = in_time(window.fetch_with_str(url)).await.map_err(|_| format!("{url}: network error"))?;
    let response: web_sys::Response = response.dyn_into().map_err(|_| format!("{url}: not a response"))?;
    if !response.ok() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    let text = in_time(response.text().map_err(|_| format!("{url}: unreadable"))?)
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

/// A tube estimate with its number: a positive weight under a gram never reads 0 g.
#[inline(never)]
pub(crate) fn estimate_g(lang: Lang, grams: f64, decimals: usize) -> String {
    let under = grams > 0.0 && grams < 1.0;
    let mass = lang.number(if under { 1.0 } else { grams }, if under { 0 } else { decimals });
    let text = lang.f("section.mass", &[("mass", &mass)]);
    if under { text.replacen('≈', "<", 1) } else { text }
}

#[cfg(test)]
mod estimate_tests {
    use super::*;

    #[test]
    fn a_weight_under_a_gram_never_reads_zero() {
        assert_eq!(estimate_g(Lang::It, 0.4, 0), "< 1 g (stima)");
        assert_eq!(estimate_g(Lang::It, 0.04, 1), "< 1 g (stima)");
        assert_eq!(estimate_g(Lang::It, 1.2, 0), "≈ 1 g (stima)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_shell_key_with_its_placeholders() {
        let raw = shell_raw();
        for (key, texts) in &raw {
            if texts.contains_key("*") {
                continue; // The same text in every language.
            }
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
        assert!(it.len() > 3000, "{} Studio messages", it.len());
        for l in Lang::ALL {
            let table = studio(l).expect("all languages embedded natively");
            assert_eq!(table.len(), it.len(), "{} has {} messages", l.code(), table.len());
            for (key, pattern) in it {
                let other = table.get(key).unwrap_or_else(|| panic!("{} misses {key}", l.code()));
                assert_eq!(placeholders(other), placeholders(pattern), "{key} in {}", l.code());
            }
        }
    }

    /// Studio's tables hold only the messages the app can ask for, so a message named in the
    /// sources must be there: a missing one would show as "?".
    #[test]
    fn every_message_named_in_the_sources_exists() {
        let mut dirs = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        let (mut named, mut missing) = (0, Vec::new());
        while let Some(dir) = dirs.pop() {
            for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let source = std::fs::read_to_string(&path).unwrap_or_default();
                for call in [".t(\"", ".f(\""] {
                    for key in source.split(call).skip(1).filter_map(|rest| rest.split('"').next()) {
                        named += 1;
                        if key != "no.such.key" && !Lang::It.has(key) {
                            missing.push(format!("{}: {key}", path.display()));
                        }
                    }
                }
            }
        }
        assert!(named > 1000, "{named} messages found in the sources");
        assert!(missing.is_empty(), "{missing:#?}");
    }

    #[test]
    fn lookup_falls_back_and_fills() {
        assert_eq!(Lang::De.t("preset.road"), "Rennrad");
        assert_eq!(Lang::En.t("home"), "Start");
        assert_eq!(Lang::Fr.find("no.such.key"), None);
        assert_eq!(Lang::Fr.t_with("no.such.key", tables), "?");
        assert_eq!(fill("{a} · {b} {", &[("a", "1"), ("b", "2")]), "1 · 2 {");
        assert_eq!(Lang::En.f("close_title", &[("name", "Gravel")]), "Save the changes to “Gravel”?");
        assert_eq!(Lang::from_code("PT"), Some(Lang::Pt));
    }

    /// The guard of [`Lang::t`]: it names the key, and only where debug assertions are on.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "no.such.key")]
    fn an_unknown_key_stops_a_debug_build() {
        Lang::En.t("no.such.key");
    }

    /// English must not hide a text Italian lacks, nor Italian one the active language lacks.
    #[test]
    fn the_guard_sees_through_the_fallback() {
        for missing in Lang::ALL {
            let without = |l: Lang| if l == missing { (None, None) } else { tables(l) };
            for (lang, key) in Lang::ALL.into_iter().flat_map(|l| [(l, "preset.road"), (l, "language_menu")]) {
                assert_ne!(lang.t_with(key, without), "?", "{key} in {} without {}", lang.code(), missing.code());
                assert_eq!(lang.complete_with(key, without), lang != missing && missing != Lang::It, "{key} in {}", lang.code());
            }
        }
    }

    #[test]
    fn a_blank_box_asks_for_a_number_in_every_language() {
        for lang in Lang::ALL {
            for text in ["", "   "] {
                let said = lang.f("field_invalid", &[("field", "X"), ("text", text)]);
                assert_eq!(said, lang.f("refusal.empty", &[("field", "X")]), "{} {text:?}", lang.code());
            }
            assert!(lang.f("field_invalid", &[("field", "X"), ("text", "abc")]).contains("abc"));
        }
    }

    /// Errors, findings and states choose their text at run time: ask for each one the crate
    /// can name (the guard in [`Lang::t`] stops on a missing text).
    #[test]
    fn every_error_and_state_has_its_text() {
        use crate::{archive, share, templates};
        use serde_json::json;

        let mut keys: Vec<&str> = bikecraft_host::bcad::MESSAGE_KEYS.iter().map(|(_, key)| *key).collect();
        keys.extend(crate::commands::COMMANDS.iter().map(|c| c.label));
        keys.extend(crate::settings::Page::ALL.map(|p| p.key()));
        keys.extend(bikecraft_presentation::standard_dimensions::LABELS.map(|(_, _, key)| key));
        keys.extend(
            ["heat_treatment", "back_purge", "torch_access", "thin_wall"].map(|code| -> &str { format!("joints.note.{code}").leak() }),
        );
        {
            use archive::Error::*;
            keys.extend(
                [Unavailable, Unreadable, Full, Storage, DocumentSize, DocumentName, Note, Query, Missing, Altered]
                    .map(archive::Error::key),
            );
        }
        {
            use share::Error::*;
            keys.extend([TooLarge, Random, Format, Key, Authentication, Project].map(share::Error::key));
        }
        keys.extend(
            [
                "Choose distinct annotation anchors",
                "Invalid anchor count or annotation offset",
                "Annotation labels must",
                "Drawing coordinates must",
            ]
            .into_iter()
            .chain(["at most 40 annotations", ""])
            .map(crate::forms::quote::error_key),
        );
        for l in Lang::ALL {
            for key in &keys {
                assert!(!l.t(key).is_empty(), "{key} in {}", l.code());
            }
            use templates::Error::*;
            for error in [TooLarge, MissingField("frame".into()), Json, Invalid, DrawingOnly] {
                assert!(!error.message(l).is_empty());
            }
            use crate::rider_file::{error_text, LoadError};
            for error in [LoadError::NotRider, LoadError::Version(2), LoadError::Invalid("x".into())] {
                assert!(!error_text(l, &error).is_empty());
            }
            for (kind, subjects) in [
                ("negative_bb_drop", &[""][..]),
                ("unusual_trail", &[""]),
                ("toe_overlap", &[""]),
                ("fork_axle_diameter_missing", &[""]),
                ("fender_tire_overlap", &["front", "rear"]),
                ("rack_overlap", &[""]),
                ("cargo_overlap", &["frame_bag", "rack_load", "pannier_left", "pannier_right"]),
                ("cage_boss_count", &["1"]),
                ("cage_boss_misalignment", &["1"]),
                ("rear_member_tire_overlap", &["chain_left", "chain_drive", "seat_left", "seat_drive"]),
                ("stay_drivetrain_overlap", &["chain_left", "chain_drive", "seat_left", "seat_drive"]),
                ("rear_wheel_side_overlap", &["bb_shell", "seat_tube"]),
            ] {
                for (subject, cause) in subjects.iter().flat_map(|s| [(s, "profile"), (s, "crown")]) {
                    let finding = json!({"kind": kind, "subject": subject, "cause": cause});
                    let text = crate::bottom::finding_text(l, crate::settings::Units::Millimetres, &finding);
                    assert!(!text.is_empty() && text != kind, "{kind} in {}", l.code());
                }
            }
        }
    }

    #[test]
    fn missing_web_table_falls_back_to_loaded_english_or_embedded_italian() {
        // Until English loads, both groups fall back to embedded Italian.
        let embedded = |l: Lang| match l {
            Lang::It => tables(l),
            _ => (None, None),
        };
        assert!(Lang::De.lookup_with("preset.road", embedded).is_none());
        // Studio's text falls back to Italian until English arrives too, never to "?".
        assert_eq!(Lang::De.t_with("preset.road", embedded), "Strada");
        let with_english = |l: Lang| if l == Lang::En { tables(l) } else { embedded(l) };
        assert_eq!(Lang::De.t_with("preset.road", with_english), Lang::En.t("preset.road"));
        // Shell text (every package's file) falls back the same way.
        assert_eq!(Lang::De.t_with("language_menu", embedded), Lang::It.t("language_menu"));
        assert_eq!(Lang::De.t_with("language_menu", with_english), "Interface language");
        assert_eq!(Lang::De.t_with("drivetrainLab.fileError", with_english), Lang::En.t("drivetrainLab.fileError"));
        // Once the tables are there, the language wins over the English fallback.
        assert_eq!(Lang::De.t_with("preset.road", tables), "Rennrad");
        assert_ne!(Lang::De.t_with("language_menu", tables), "Interface language");
    }

    /// The web build's language files (`build.rs`) hold exactly what native has for that
    /// language: its column of the merged shell tables, less My parts' and the panel diagrams'
    /// keys, which are in the parts file, and Studio's table.
    #[test]
    fn web_language_files_match_the_native_tables() {
        let parts_file = |l: Lang| {
            let path = format!("{}/web-i18n/parts.{}.json", env!("OUT_DIR"), l.code());
            let text = std::fs::read_to_string(&path).unwrap();
            assert_eq!(install_parts(l, &text), Ok(()), "{path}");
            serde_json::from_str::<HashMap<String, String>>(&text).unwrap()
        };
        let it = parts_file(Lang::It);
        // The add-tube panel's own texts too: its door waits for this file.
        let deferred_prefixes = ["mine.", "diagram.", "slide.", "parts.review.", "run.sizeRun.", "plan.sc2.", "extraTube."];
        assert!(
            it.len() > 100 && it.keys().all(|k| deferred_prefixes.iter().any(|prefix| k.starts_with(prefix))),
            "{} deferred shell keys",
            it.len()
        );
        assert!(it.contains_key("slide.fit") && it.contains_key("diagram.slider_fit.slider_position_mm"));
        assert!(it.contains_key("diagram.primary.svg"), "the panel diagrams are in the same file");
        assert!(it.contains_key("parts.review.assumedWheels"), "Parts review assumptions load with the Parts module");
        assert!(it.contains_key("run.sizeRun.base") && it.contains_key("diagram.size_run.svg"));
        assert!(it.contains_key("plan.sc2.nominalTyre"), "stay clearance text loads with the deferred plan module");
        #[derive(Deserialize)]
        struct LangFile {
            shell: HashMap<String, String>,
            studio: HashMap<String, String>,
        }
        // Every language but Italian has one: the web build embeds only Italian's Studio table.
        for l in Lang::ALL.into_iter().filter(|l| *l != Lang::It) {
            let path = format!("{}/web-i18n/lang.{}.json", env!("OUT_DIR"), l.code());
            let text = std::fs::read_to_string(&path).unwrap();
            let file: LangFile = serde_json::from_str(&text).unwrap();
            assert!(file.shell.keys().all(|key| !key.starts_with("run.sizeRun.")), "{path}: Size Run text must load on demand");
            assert!(file.shell.keys().all(|key| !key.starts_with("plan.sc2.")), "{path}: stay text must load on demand");
            let own = |t: &Table| t.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>();
            let mut web = file.shell.clone();
            let parts = parts_file(l);
            assert_eq!(parts.len(), it.len(), "{}: deferred shell keys", l.code());
            web.extend(parts);
            assert_eq!(web, own(shell(l).unwrap()), "{path}: shell");
            assert_eq!(file.studio, own(studio(l).unwrap()), "{path}: studio");
            assert_eq!(install(l, &text), Ok(()), "{path}");
        }
        assert!(install(Lang::De, "{}").is_err());
    }

    /// On the web a text of a deferred table is "?" until it arrives with the second
    /// module, and these tests load every table together. So startup code that names
    /// such a key must, a few lines away, ask whether the module's texts are here
    /// (`READY`) or ask for that key (`ASKS`), or be listed in `REVIEWED` with the
    /// reason it cannot be shown too early. `Lang::find` does not count: it may answer
    /// in another language that is already loaded.
    ///
    /// A scan of the source, not a proof: it sees only keys written as a literal (or a
    /// literal head before `{`), takes a `READY` call nearby as covering this text,
    /// and trusts the files it leaves out and the lines of `REVIEWED`.
    #[test]
    fn startup_code_looks_before_it_asks_for_a_deferred_text() {
        /// Calls that ask whether the module's texts are here.
        const READY: &[&str] = &["status_for(", "Status::Ready", " ready("];
        /// Calls that ask for one key in the language on screen.
        const ASKS: &[&str] = &[".has(", "study_text(", "deferred_text("];
        /// `(file, keys, why)`; a key with `{` is one built at run time.
        const REVIEWED: &[(&str, &[&str], &str)] = &[
            ("app.rs", &["diagram.shoes.pending_side", "diagram.derailleurs.pending_side"], "`has` below the match"),
            ("commands.rs", &["diagram.exp.miter", "diagram.exp.csv", "diagram.exp.bom"], "`deferred_text` below the match"),
            ("form_ui.rs", &["diagram.frame_wrap.height", "diagram.chain.pending"], "written only on a drawing, shown when ready"),
            (
                "forms/verifiche.rs",
                &["diagram.refusal.massCenter", "diagram.refusal.massVolume", "diagram.refusal.massValue"],
                "`has` where the chosen one is said",
            ),
            ("form_ui.rs", &["slide.rearward", "slide.forward"], "the slider's rows are built by the module, once ready"),
            (
                "forms/ciclista.rs",
                &[
                    "diagram.posture.err_config",
                    "diagram.posture.err_foot_motion",
                    "diagram.posture.err_ankle_shoe",
                    "diagram.posture.err_phase",
                    "diagram.shoes.err_bounds",
                    "diagram.shoes.err_reference",
                    "diagram.posture.gap_row_both",
                    "diagram.posture.gap_row_bar",
                    "diagram.posture.gap_row_pedal_right",
                    "diagram.posture.gap_row_pedal_left",
                    "diagram.posture.gap_row_pedal",
                ],
                "a list of keys, `has` where it is used",
            ),
            (
                "forms/componenti.rs",
                &[
                    "diagram.seating.err_min_insertion",
                    "diagram.seating.err_dropper_compression",
                    "diagram.seating.err_dropper_collar",
                    "diagram.seating.err_no_solution",
                    "diagram.wheels.bounds",
                    "diagram.wheels.mismatch",
                    "diagram.wheels.channel",
                    "diagram.wheels.radial",
                    "diagram.wheels.reference",
                ],
                "a list of keys, `has` where it is used",
            ),
            ("forms/componenti/deferred.rs", &["mine.route", "mine.slot", "mine.start", "mine.edit"], "selector names, not texts"),
            (
                "export_job.rs",
                &["diagram.reason.{message}", "diagram.reason.overlap", "diagram.reason.attachmentEnd", "diagram.reason.glyph"],
                "`has` above them",
            ),
            ("forms/esporta.rs", &["diagram.mass.filler.line"], "desktop only, where every text is in the binary"),
            ("forms/officina.rs", &["run.{code}"], "a startup `run.` key"),
            ("forms/telaio.rs", &["mine.joint.{id}"], "`has` inside the loop over the two keys"),
            ("forms/tubi.rs", &["diagram.refusal.freeWaypoints", "diagram.refusal.mountTubeLength"], "`has` below the list"),
            ("forms/quote.rs", &["parts.{view}"], "a document path, not a text"),
            (
                "forms/studi.rs",
                &["diagram.studies.saved", "diagram.studies.unchanged", "diagram.studies.kept", "diagram.studies.keptBroken"],
                "read through `study_text`",
            ),
            (
                "forms/trasmissione.rs",
                &[
                    "diagram.derailleurs.state_absent_row",
                    "diagram.derailleurs.state_direct_only",
                    "diagram.derailleurs.state_cage_hidden",
                    "diagram.derailleurs.state_single_ring",
                ],
                "a list of keys, `has` where it is used",
            ),
            ("forms/tubi.rs", &["mine.noTubes"], "`mine` is only there once ready"),
            (
                "forms/tubi/plan.rs",
                &["plan.sc2.ring", "plan.sc2.nominalTyre", "plan.sc2.fittedTyre", "plan.sc2.unavailable"],
                "the canvas labels, drawn by the plan view behind `plan_door`",
            ),
            ("forms/tubi/plates.rs", &["plan.{side}"], "a document path, not a text"),
            ("forms/verifiche.rs", &["diagram.check_steering.no_drive_cta", "diagram.check_steering.no_shoes_cta"], "`has` below the match"),
            (
                "size_run.rs",
                &["run.sizeRun.deltaFrom"],
                "drawn only from the Size Run window, behind `diagram::size_run_window`",
            ),
        ];
        fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    sources(&path, out);
                } else {
                    out.push(path);
                }
            }
        }
        let deferred: HashMap<String, serde_json::Value> = SHELL
            .iter()
            .filter(|(name, _)| *name == "shell-mine.json" || name.starts_with("shell-diagram"))
            .flat_map(|(_, text)| serde_json::from_str::<HashMap<String, serde_json::Value>>(text).unwrap())
            .collect();
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
        let mut files = Vec::new();
        sources(root, &mut files);
        files.sort();
        let mut found = Vec::new();
        for path in files {
            let file = path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
            // The deferred code itself (its doors wait for the texts), this file and tests.
            if ["panel_diagram", "my_parts", "lazy_parts_shapes", "lazy_member_mass", "i18n.rs", "_tests.rs"].iter().any(|s| file.contains(s)) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]\nmod ").next().unwrap();
            let lines: Vec<&str> = code.lines().collect();
            for (n, line) in lines.iter().enumerate() {
                let near = &lines[n.saturating_sub(8)..lines.len().min(n + 4)];
                if near.iter().any(|l| READY.iter().any(|call| l.contains(call))) {
                    continue;
                }
                // The name a line gives its key, for a later `has(&name)`.
                let name = line.trim_start().strip_prefix("let ").and_then(|l| l.split([' ', ':', '=']).next());
                for key in line.split('"').skip(1).step_by(2) {
                    let built = key.split_once('{').is_some_and(|(head, _)| head.contains('.') && deferred.keys().any(|k| k.starts_with(head)));
                    let asked = near.iter().filter(|l| ASKS.iter().any(|call| l.contains(call))).any(|l| {
                        l.contains(&format!("\"{key}\"")) || name.is_some_and(|n| l.contains(&format!("({n})")) || l.contains(&format!("(&{n})")))
                    });
                    if (deferred.contains_key(key) || built) && !asked && !REVIEWED.iter().any(|(f, keys, _)| *f == file && keys.contains(&key)) {
                        found.push(format!("{file}:{} {key}", n + 1));
                    }
                }
            }
        }
        assert!(found.is_empty(), "startup code asks for a deferred text without looking: {found:#?}");
    }

    /// `build.rs` writes the web copies of every `shell*.json` in the folder, and the
    /// app embeds the files in [`SHELL_FILES`]: the two lists must agree.
    #[test]
    fn every_shell_file_is_listed() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/i18n");
        let mut on_disk: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.starts_with("shell") && n.ends_with(".json"))
            .collect();
        on_disk.sort();
        let mut listed: Vec<String> = SHELL_FILES.iter().map(|s| s.to_string()).collect();
        listed.sort();
        assert_eq!(listed, on_disk);
    }
}
