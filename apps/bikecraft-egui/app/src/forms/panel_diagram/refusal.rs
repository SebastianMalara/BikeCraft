//! An engine refusal in words, built from its rule's data. It loads with the panel
//! drawings, with its texts (`shell-diagram-refusal.json`); `forms::localize_refusal`
//! is the startup half. `None` shows the neutral fallback.

use bikecraft_core::Refusal;

use crate::app::{BikeCraftApp, PRIMARY};
use crate::forms::{Form, Unit, format, limit_text, with_unit};

#[inline(never)]
pub(crate) fn localize(app: &BikeCraftApp, refusal: &Refusal, field: Option<&str>, form: Option<&Form>) -> Option<String> {
    let lang = app.lang();
    let [first, second, _] = refusal.names;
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
    let suffix = |text: String| if refusal.unit == "rpm" { format!("{text} {}", lang.t("driveConfig.cadenceUnit")) } else { text };
    let measure = |number: Option<f64>| {
        number.map_or_else(String::new, |number| suffix(with_unit(lang, app.settings.units, unit, format(lang, app.settings.units, unit, number))))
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
            lang.f("diagram.refusal.mismatch", &args)
        }
        "disc_first" => lang.t("diagram.refusal.discFirst").to_owned(),
        "caption_room" => lang.t("diagram.refusal.captionRoom").to_owned(),
        // The value comes from the fitted wheel: say where it is edited.
        "mounted" => {
            let place = format!("{} → {}", lang.t("tab.componenti"), lang.t("cmd.wheels"));
            match a {
                Some(_) => lang.f("diagram.refusal.mountedTyre", &[("width", &measure(a)), ("place", &place)]),
                None => lang.f("diagram.refusal.mountedWheel", &[("place", &place)]),
            }
        }
        // Too many positions to compute: no one value is wrong, the step is what helps.
        "grid" => lang.t("diagram.refusal.grid").to_owned(),
        // A Long-tail deck its tyre touches: the sentence says what gap is asked.
        "deck_tyre" => lang.f("diagram.refusal.deckTyre", &[("clearance", &limit(a, false))]),
        "frame_locked" => lang.t("extraTube.locked").to_owned(),
        "field_locked" => lang.t("fit.locked").to_owned(),
        // A material named for a tube the frame has not got: no form field holds it.
        "no_tube" => {
            let key = [format!("shop.memberLabels.{first}"), format!("diagram.refusal.part.{first}")].into_iter().find(|k| lang.has(k))?;
            lang.f("diagram.refusal.noTube", &[("part", lang.t(&key))])
        }
        rule => {
            let field = field?;
            let form = form.cloned().or_else(|| app.form());
            // The main dimensions have no form: their boxes are named by their own list.
            let primary = app.panel().filter(|p| p.cmd == "primary").and_then(|_| PRIMARY.iter().find(|f| f.key == field));
            let label = match form.as_ref().and_then(|form| form.field(field)) {
                Some(f) => f.label.clone(),
                // The box shows the horizontal chainstay; the limit is the direct one's.
                None if field == "chainstay" && primary.is_some() => {
                    format!("{} ({})", primary?.label(lang), lang.t("geometry.field.chainstay"))
                }
                None => lang
                    .t(&[format!("geometry.field.{field}"), format!("diagram.refusal.part.{field}")]
                        .into_iter()
                        .find(|key| lang.has(key))?)
                    .to_owned(),
            };
            // The joints panel has the same boxes twice: say which group this one is in.
            let group = match field.split_once('.') {
                Some(("d", _)) => Some("frame_heading"),
                Some(("j", _)) => Some("joint_heading"),
                _ => None,
            };
            let group = group.filter(|_| app.panel().is_some_and(|p| p.cmd == "joints"));
            let label = match group.and_then(|key| form.as_ref()?.field(key)) {
                Some(heading) => format!("{} · {label}", heading.label),
                None => label,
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
                "zero_or" => "diagram.refusal.zeroOr",
                // The GIF delay, the one stepped box: its step is the encoder's.
                "step" => "diagram.refusal.step",
                _ => return None,
            };
            // A lone limit is the first number: "below" is the only one that is a ceiling.
            let (min, max) = (limit(a, rule == "below"), limit(b, true));
            let step = bikecraft_sheet_pdf::animation::DELAY_STEP_MS.to_string();
            // The other input the limit reads, by its box's label.
            let other = form.as_ref().and_then(|form| form.field(second)).map_or("", |f| f.label.as_str());
            let mut text = lang.f(key, &[("field", &label), ("min", &min), ("max", &max), ("limit", &min), ("other", other), ("step", &step)]);
            if refusal.whole {
                text = format!("{text} {}", lang.t("diagram.refusal.whole"));
            }
            text
        }
    })
}

/// A refused joining edit, from the core's sentence "<joint>: …". The material
/// rules are worded as the panel's own notes are. A measure out of its limits
/// never comes here: the core gives it the range rule every form has.
#[inline(never)]
fn joining(app: &BikeCraftApp, message: &str) -> Option<String> {
    let lang = app.lang();
    let (at, rest) = message.split_once(": ")?;
    let joint = match at {
        "default" => lang.t("joints.default").to_owned(),
        _ => crate::forms::officina::joint_name(lang, &app.tubes(), at),
    };
    let method = |id: &str| lang.t(&format!("joints.method.{}", id.to_lowercase())).to_owned();
    let material = |id: &str| {
        let key = format!("diagram.mass.material.{id}");
        lang.find(&key).unwrap_or_else(|| lang.t(&format!("tube.authored.material.{id}"))).to_owned()
    };
    let words: Vec<&str> = rest.split(' ').collect();
    let said = |key: &str, args: &[(&str, &str)]| Some(lang.f(key, args));
    match words[..] {
        // In the warning's own words, so both name the joint.
        [id, "cannot", "join", tubes, "tubes"] => {
            said("diagram.mass.diag.incompatible_material", &[("joint", &joint), ("method", &method(id)), ("material", &material(tubes))])
        }
        ["TIG", "cannot", "fuse", one, "and", other, ..] => said(
            "diagram.mass.diag.dissimilar_metals",
            &[("joint", &joint), ("materials", &format!("{}, {}", material(one), material(other)))],
        ),
        ["filler", filler, "does", "not", "match", tubes, "tubes"] => {
            let filler = crate::forms::officina::filler_name(filler);
            said("diagram.mass.diag.filler_mismatch", &[("joint", &joint), ("filler", filler), ("material", &material(tubes))])
        }
        ["filler", "alloy", filler, "is", "not", "available", "for", id] => {
            let filler = crate::forms::officina::filler_name(filler);
            said("diagram.refusal.jointFiller", &[("joint", &joint), ("filler", filler), ("method", &method(id))])
        }
        ["choose", "a", "method", "before", ..] => said("diagram.refusal.jointMethod", &[("joint", &joint)]),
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
