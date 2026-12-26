//! An engine refusal in words, built from its rule's data. It loads with the panel
//! drawings, with its texts (`shell-diagram-refusal.json`); `forms::localize_refusal`
//! is the startup half. `None` shows the neutral fallback.

use bikecraft_core::Refusal;

use crate::app::BikeCraftApp;
use crate::forms::{Unit, format, with_unit};

#[inline(never)]
pub(crate) fn localize(app: &BikeCraftApp, refusal: &Refusal) -> Option<(Option<String>, String)> {
    let lang = app.lang();
    let [first, second] = refusal.names;
    let [a, b] = refusal.nums;
    let word = |i: usize| refusal.words.as_ref().map(|words| words[i].replace('_', " "));
    // Lengths, angles or bare counts, told by the datum's name.
    let measure = |datum: &str, number: Option<f64>| {
        number.map_or_else(String::new, |number| {
            let unit = if datum.ends_with("_deg") || datum.ends_with("_angle") {
                Unit::Deg
            } else if datum.ends_with("_pct") {
                Unit::Percent
            } else if datum == "extra_pairs" || datum.starts_with("teeth") || datum.ends_with("_teeth") || datum.ends_with("_count") {
                Unit::Plain
            } else {
                Unit::Mm
            };
            with_unit(app.settings.units, unit, format(lang, app.settings.units, unit, number))
        })
    };
    Some(match refusal.rule {
        "mismatch" => {
            let name = |key: &str| lang.t(&format!("diagram.refusal.part.{key}")).to_owned();
            let (a, b) = (word(0).unwrap_or_else(|| measure(first, a)), word(1).unwrap_or_else(|| measure(second, b)));
            let (one, other) = (name(first), name(second));
            let args = [("first", one.as_str()), ("a", &a), ("second", &other), ("b", &b)];
            (None, lang.f("diagram.refusal.mismatch", &args))
        }
        "disc_first" => (None, lang.t("diagram.refusal.discFirst").to_owned()),
        // The value comes from the fitted wheel: say where it is edited.
        "mounted" => {
            let place = format!("{} → {}", lang.t("tab.componenti"), lang.t("cmd.wheels"));
            let message = match a {
                Some(_) => lang.f("diagram.refusal.mountedTyre", &[("width", &measure(first, a)), ("place", &place)]),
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
            let field = refusal.words.as_ref().map_or(first, |words| words[0].as_str());
            let form = app.form();
            let label = match form.as_ref().and_then(|form| form.field(field)) {
                Some(f) => f.label.clone(),
                None => lang
                    .t(&[format!("geometry.field.{field}"), format!("diagram.refusal.part.{field}")]
                        .into_iter()
                        .find(|key| lang.has(key))?)
                    .to_owned(),
            };
            let key = match rule {
                "open" => "geometry.range.open",
                "closed" => "geometry.range.closed",
                "below" => "diagram.refusal.below",
                "above" => "diagram.refusal.above",
                "unreachable" => "diagram.refusal.unreachable",
                _ => return None,
            };
            let (min, max) = (measure(field, a), measure(field, b));
            let text = lang.f(key, &[("field", &label), ("min", &min), ("max", &max), ("limit", &min)]);
            (Some(field.to_owned()), text)
        }
    })
}
