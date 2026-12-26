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
        "mismatch" if first == "joining" => {
            let [message, _] = refusal.words.as_deref()?;
            joining(app, message)?
        }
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
                "from" => "diagram.refusal.from",
                "after" => "diagram.refusal.after",
                "below" => "diagram.refusal.below",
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

/// A refused joining edit, from the core's sentence "<joint>: …". The material
/// rules are worded as the panel's own notes are.
#[inline(never)]
fn joining(app: &BikeCraftApp, message: &str) -> Option<(Option<String>, String)> {
    let lang = app.lang();
    let (at, rest) = message.split_once(": ")?;
    let joint = match at {
        "default" => lang.t("joints.default").to_owned(),
        _ => crate::forms::officina::joint_name(lang, at),
    };
    let method = |id: &str| lang.t(&format!("joints.method.{}", id.to_lowercase())).to_owned();
    let material = |id: &str| {
        let key = format!("diagram.mass.material.{id}");
        lang.find(&key).unwrap_or_else(|| lang.t(&format!("tube.authored.material.{id}"))).to_owned()
    };
    let words: Vec<&str> = rest.split(' ').collect();
    let said = |key: &str, args: &[(&str, &str)]| Some((None, lang.f(key, args)));
    match words[..] {
        [id, "cannot", "join", tubes, "tubes"] => said("diagram.refusal.joining", &[("method", &method(id)), ("material", lang.t(&format!("tube.authored.material.{tubes}")))]),
        ["TIG", "cannot", "fuse", one, "and", other, ..] => said(
            "diagram.mass.diag.dissimilar_metals",
            &[("joint", &joint), ("materials", &format!("{}, {}", material(one), material(other)))],
        ),
        ["filler", filler, "does", "not", "match", tubes, "tubes"] => {
            said("diagram.mass.diag.filler_mismatch", &[("joint", &joint), ("filler", filler), ("material", &material(tubes))])
        }
        ["filler", "alloy", filler, "is", "not", "available", "for", id] => {
            said("diagram.refusal.jointFiller", &[("joint", &joint), ("filler", filler), ("method", &method(id))])
        }
        ["choose", "a", "method", "before", ..] => said("diagram.refusal.jointMethod", &[("joint", &joint)]),
        [key, "must", "be", range, "mm", "for", id] => {
            let (low, high) = range.split_once('–')?;
            let limit = |text: &str, upper| Some(limit_text(lang, app.settings.units, Unit::Mm, text.parse().ok()?, upper));
            let (low, high) = (limit(low, false)?, limit(high, true)?);
            let args = [("joint", joint.as_str()), ("setting", &setting(lang, id, key)), ("method", &method(id)), ("min", &low), ("max", &high)];
            let field = format!("{}.{key}", if at == "default" { "d" } else { "j" });
            Some((Some(field), lang.f("diagram.refusal.jointRange", &args)))
        }
        [.., "does", "not", "apply", "to", id] => {
            let key = match words[..] {
                ["socket", "cut", ..] => "socket_cut",
                ["lug", "material", ..] => "lug_material",
                _ => words[0],
            };
            said("diagram.refusal.jointSetting", &[("joint", &joint), ("setting", &setting(lang, id, key)), ("method", &method(id))])
        }
        _ => None,
    }
}

/// The label the Joints panel gives a setting.
fn setting(lang: crate::i18n::Lang, method: &str, key: &str) -> String {
    match (method, key) {
        ("tig", "fillet_radius_mm") => lang.t("joints.weld").to_owned(),
        _ => lang.t(&format!("joints.{key}")).to_owned(),
    }
}
