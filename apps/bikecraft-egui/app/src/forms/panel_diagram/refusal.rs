//! An engine refusal in words, built from its rule's data. It loads with the panel
//! drawings, with its texts (`shell-diagram-refusal.json`); `forms::localize_refusal`
//! is the startup half. `None` shows the neutral fallback.

use bikecraft_core::Refusal;

use crate::app::BikeCraftApp;
use crate::forms::{Unit, format, limit_text, with_unit};

#[inline(never)]
pub(crate) fn localize(app: &BikeCraftApp, refusal: &Refusal) -> Option<(Option<String>, String)> {
    let lang = app.lang();
    let [first, second] = refusal.names;
    let [a, b] = refusal.nums;
    let word = |i: usize| refusal.words.as_ref().map(|words| words[i].replace('_', " "));
    // What the numbers count comes with the rule.
    let unit = match refusal.unit {
        "mm" => Unit::Mm,
        "deg" => Unit::Deg,
        "pct" => Unit::Percent,
        "fraction" => Unit::Pct,
        _ => Unit::Plain,
    };
    let suffix = |text: String| if refusal.unit == "rpm" { format!("{text} rpm") } else { text };
    let measure = |number: Option<f64>| {
        number.map_or_else(String::new, |number| suffix(with_unit(app.settings.units, unit, format(lang, app.settings.units, unit, number))))
    };
    let limit = |number: Option<f64>, upper: bool| {
        number.map_or_else(String::new, |number| suffix(limit_text(lang, app.settings.units, unit, number, upper)))
    };
    Some(match refusal.rule {
        "mismatch" => {
            let name = |key: &str| lang.t(&format!("diagram.refusal.part.{key}")).to_owned();
            let (a, b) = (word(0).unwrap_or_else(|| measure(a)), word(1).unwrap_or_else(|| measure(b)));
            let (one, other) = (name(first), name(second));
            let args = [("first", one.as_str()), ("a", &a), ("second", &other), ("b", &b)];
            (None, lang.f("diagram.refusal.mismatch", &args))
        }
        "disc_first" => (None, lang.t("diagram.refusal.discFirst").to_owned()),
        // The value comes from the fitted wheel: say where it is edited.
        "mounted" => {
            let place = format!("{} → {}", lang.t("tab.componenti"), lang.t("cmd.wheels"));
            let message = match a {
                Some(_) => lang.f("diagram.refusal.mountedTyre", &[("width", &measure(a)), ("place", &place)]),
                None => lang.f("diagram.refusal.mountedWheel", &[("place", &place)]),
            };
            (Some(first.to_owned()), message)
        }
        // Too many positions to compute: no one value is wrong, the step is what helps.
        "grid" => (Some(first.to_owned()), lang.t("diagram.refusal.grid").to_owned()),
        // A material named for a tube the frame has not got: no form field holds it.
        "no_tube" => {
            let key = [format!("shop.memberLabels.{first}"), format!("diagram.refusal.part.{first}")].into_iter().find(|k| lang.has(k))?;
            (None, lang.f("diagram.refusal.noTube", &[("part", lang.t(&key))]))
        }
        rule => {
            let mut field = refusal.words.as_ref().map_or(first, |words| words[0].as_str());
            let form = app.form();
            // The chain line panel has one box per part, not one per rule: the
            // sprocket the core refused picks it.
            if let (Some((cassette, _)), Some(form)) = (refusal.sprocket, &form) {
                let part = if cassette { "cassette" } else { "chainrings" };
                if form.field(field).is_none() && form.field(part).is_some() {
                    field = part;
                }
            }
            let label = match form.as_ref().and_then(|form| form.field(field)) {
                Some(f) => f.label.clone(),
                None => lang
                    .t(&[format!("geometry.field.{field}"), format!("diagram.refusal.part.{field}")]
                        .into_iter()
                        .find(|key| lang.has(key))?)
                    .to_owned(),
            };
            // A part's name is written for the middle of a sentence; here it starts one.
            let mut rest = label.chars();
            let label: String = rest.next().map(|first| first.to_uppercase().chain(rest).collect()).unwrap_or_default();
            let key = match rule {
                "open" => "geometry.range.open",
                "closed" => "geometry.range.closed",
                "from" => "diagram.refusal.from",
                "after" => "diagram.refusal.after",
                "below" => "diagram.refusal.below",
                // The core refuses only a drop below zero.
                "above" if field == "seat_stay_drop" => "diagram.refusal.atLeast",
                "above" => "diagram.refusal.above",
                "unreachable" => "diagram.refusal.unreachable",
                _ => return None,
            };
            // A lone limit is the first number: "below" is the only one that is a ceiling.
            let (min, max) = (limit(a, rule == "below"), limit(b, true));
            let mut text = lang.f(key, &[("field", &label), ("min", &min), ("max", &max), ("limit", &min)]);
            if refusal.whole {
                text = format!("{text} {}", lang.t("diagram.refusal.whole"));
            }
            (Some(field.to_owned()), text)
        }
    })
}
