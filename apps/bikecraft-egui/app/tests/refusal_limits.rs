//! What a refusal asks for can be entered: the limits it prints are accepted,
//! in millimetres and inches and in every language. Each known case states its
//! field and its limit.
// Tables of cases read better spelled out than behind type names.
#![allow(clippy::type_complexity)]

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::forms::{self, Behaviour, Kind};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Settings, Units};
use std::collections::BTreeSet;

const PROJECTS: [&str; 4] = [
    include_str!("../../../../examples/gravel-mass.json"),
    include_str!("../../../../examples/gravel-seating.json"),
    include_str!("../../../../examples/albarda-custom-assembly.json"),
    include_str!("../../../../examples/gravel-drivetrain.json"),
];
const LANGS: [Lang; 6] = [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt];

/// The range and limit sentences, with whether each printed end is itself allowed.
const SENTENCES: [(&str, &[bool]); 7] = [
    ("geometry.range.closed", &[true, true]),
    ("geometry.range.open", &[false, false]),
    ("diagram.refusal.from", &[true, false]),
    ("diagram.refusal.atLeast", &[true]),
    ("diagram.refusal.after", &[false, true]),
    ("diagram.refusal.below", &[false]),
    ("diagram.refusal.above", &[false]),
];

fn app(lang: Lang, units: Units, project: &str) -> BikeCraftApp {
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang, units, ..Settings::default() }, false);
    assert!(app.load(serde_json::from_str(project).unwrap(), None, "opened", true));
    app
}

/// The numbers a sentence asks for, each with whether it is allowed itself and
/// whether it is a ceiling.
fn limits(lang: Lang, error: &str) -> Vec<(f64, bool)> {
    sided(lang, error).into_iter().map(|(number, allowed, _)| (number, allowed)).collect()
}

/// [`limits`], each with whether it is a ceiling.
fn sided(lang: Lang, error: &str) -> Vec<(f64, bool, bool)> {
    let fits = |key: &str| {
        let mut rest = error;
        lang.t(key)
            .split(['{', '}'])
            .step_by(2)
            .filter(|literal| !literal.trim().is_empty())
            .all(|literal| rest.find(literal).map(|at| rest = &rest[at + literal.len()..]).is_some())
    };
    let Some((key, ends)) = SENTENCES.iter().filter(|(key, _)| lang.has(key) && fits(key)).max_by_key(|(key, _)| lang.t(key).len()) else {
        return Vec::new();
    };
    // The label comes first and may hold digits of its own: the limits are the last ones.
    let numbers: Vec<f64> = error
        .split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '−')))
        .filter_map(|token| token.trim_end_matches(['.', ',']).replace(',', ".").replace('−', "-").parse().ok())
        .collect();
    let from = numbers.len().saturating_sub(ends.len());
    let ceiling = |end: usize| end == 1 || *key == "diagram.refusal.below";
    numbers[from..].iter().zip(*ends).enumerate().map(|(end, (&number, &allowed))| (number, allowed, ceiling(end))).collect()
}

/// Types `text` in field `key` of `cmd` and applies; the refusal, if any.
fn put(app: &mut BikeCraftApp, cmd: &'static str, key: &str, text: &str) -> Option<String> {
    app.close_panel();
    app.open_command(cmd);
    app.reset_draft();
    let panel = app.panel_mut().unwrap_or_else(|| panic!("{cmd}: no panel"));
    let index = panel.draft_keys.iter().position(|k| k == key).unwrap_or_else(|| panic!("{cmd}: no {key} in {:?}", panel.draft_keys));
    panel.draft[index] = text.into();
    if app.apply_panel() {
        return None;
    }
    Some(app.panel().and_then(|p| p.error.clone()).expect("a refusal says why"))
}

/// Every panel's numeric fields, by the first project and choice showing each.
fn targets() -> Vec<(&'static str, &'static str, Option<(String, String)>, usize)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for project in PROJECTS {
        let mut app = app(Lang::It, Units::Millimetres, project);
        let mut commands = forms::commands();
        commands.sort_unstable();
        for cmd in commands {
            app.close_panel();
            app.open_command(cmd);
            let Some(form) = app.form().filter(|_| app.panel().is_some_and(|p| p.cmd == cmd)) else { continue };
            let mut variants = vec![None];
            for field in form.fields.iter().filter(|f| f.behaviour == Behaviour::Selector) {
                if let Kind::Choice(options) | Kind::Chips(options) = &field.kind {
                    variants.extend(options.iter().map(|o| Some((field.key.clone(), o.0.clone()))));
                }
            }
            for variant in variants {
                app.close_panel();
                app.open_command(cmd);
                if let Some((key, value)) = &variant {
                    app.choose_form_selector(key, value.clone());
                }
                let Some(form) = app.form() else { continue };
                for (index, field) in form.fields.iter().enumerate() {
                    if matches!(field.kind, Kind::Number { .. }) && field.enabled && seen.insert((cmd, field.key.clone())) {
                        out.push((project, cmd, variant.clone(), index));
                    }
                }
            }
        }
    }
    out
}

/// Panels where the value a refusal asks for can still meet a different rule,
/// with that rule's words (English, millimetres). Anything else is a failure.
const OTHER_RULES: &[(&str, &str)] = &[
    // Any study panel: an accepted value waits for Calculate.
    ("", "Calculate with the current inputs first."),
    ("bottles", "exceeds the usable tube length"),
    // A deck behind the rear axle and a frame that closes compare several values.
    ("longtail", "The study could not be calculated."),
    // Tolerances need their source too.
    ("tolerances", "Enter a source and all tolerances"),
    ("chainrings", "bolt heads overlap"),
    ("chainrings", "envelopes overlap axially"),
    ("chainrings", "must cover its pitch circle"),
    ("chainstays", "Wall thickness: use a value below"),
    ("chainstays", "These sizes do not match"),
    ("seatstays", "Wall thickness: use a value below"),
    ("rear", "These sizes do not match"),
    ("rear", "cannot be reached with the current mode"),
    ("fork", "These sizes do not match"),
    ("handlebar", "These sizes do not match"),
    ("stem", "These sizes do not match"),
    ("wheels", "These sizes do not match"),
    ("wheels", "no valid radial section"),
    ("wheels", "Rim channel must be narrower"),
    ("fork_travel", "Mount a telescopic fork"),
    ("fork_travel", "From: use a value below"),
    ("mass", "Enter a valid value in the highlighted field."),
    ("posture", "Heel–pedal distance without a shoe"),
    ("profile", "The start, middle and end nodes"),
    ("profile", "closes the bore"),
    ("pump", "beyond the end of the selected tube"),
    ("pump", "Pump compression must fit"),
    ("seatpost", "Dropper travel (G) must leave"),
    ("seatpost", "cannot be less than the minimum insertion"),
    ("seatpost", "cannot exceed travel"),
    ("sections", "Bore diameter: use a value below"),
    // A head bore under the fork's steerer: that box is on another panel.
    ("sections", "Your edits are still in the panel."),
    ("special", "too close to the rear tyre"),
    ("special", "deck must extend behind"),
];

/// The longtail study frame outgrows a stock tube just inside these three ends: the
/// box's label, whether the end is its ceiling, and what must be said instead.
const LONGTAIL_STOCK: [(&str, bool, &str); 3] = [
    ("Reach:", true, "The tube ZONL12750001 (Top tube) is too short. Stock is 750 mm. You need at least 878 mm "),
    ("Stack:", true, "The tube ZONL12750001 (Top tube) is too short. Stock is 750 mm. You need at least 846.4 mm "),
    ("Head angle:", false, "The tube MTQ380B806 (Down tube) is too short. Stock is 780 mm. You need at least 804.3 mm "),
];

#[test]
fn the_value_a_refusal_asks_for_is_accepted() {
    let targets = targets();
    let mut wrong = BTreeSet::new();
    let mut blocked = BTreeSet::new();
    let mut checked = 0;
    for units in [Units::Millimetres, Units::Inches] {
        for lang in LANGS {
            let mut app = app(lang, units, PROJECTS[0]);
            let mut loaded = PROJECTS[0];
            for (project, cmd, variant, index) in &targets {
                for bad in ["9999999", "-9999999"] {
                    let mut type_in = |text: &str| {
                        if loaded != *project {
                            app = self::app(lang, units, project);
                            loaded = project;
                        }
                        app.close_panel();
                        app.open_command(cmd);
                        if let Some((key, value)) = variant {
                            app.choose_form_selector(key, value.clone());
                        }
                        app.reset_draft();
                        *app.panel_mut()?.draft.get_mut(*index)? = text.into();
                        let steps = app.doc().history.steps().len();
                        let accepted = app.apply_panel();
                        if app.doc().history.steps().len() != steps {
                            loaded = "";
                        }
                        (!accepted).then(|| app.panel().and_then(|p| p.error.clone()))?
                    };
                    let Some(said) = type_in(bad) else { continue };
                    for (number, allowed, ceiling) in sided(lang, &said) {
                        // Just inside an end that is not allowed; a count steps by one.
                        let whole = lang.has("diagram.refusal.whole") && said.contains(lang.t("diagram.refusal.whole"));
                        let step = if whole { 1.0 } else { 0.0001 };
                        // Each end on its own side: the other side's answer proves nothing.
                        let tries = if allowed {
                            vec![number]
                        } else {
                            vec![if ceiling { number - step } else { number + step }]
                        };
                        let again: Vec<_> = tries.iter().map(|v| type_in(&format!("{}", (v * 1e4).round() / 1e4))).collect();
                        // And the excluded end itself is refused, where it is printed exactly.
                        if !allowed && units == Units::Millimetres && type_in(&format!("{number}")).is_none() {
                            wrong.insert(format!("{units:?} {lang:?} {cmd}[{index}] excludes {number} and takes it: {said}"));
                        }
                        // The value asked for is taken. Another error is not acceptance,
                        // unless its box is listed with the other rule that objects.
                        let stock =
                            LONGTAIL_STOCK.iter().find(|(label, top, _)| *cmd == "longtail" && *top == ceiling && said.starts_with(label));
                        let other_rule = |e: &String| match stock {
                            // These ends take no other excuse, the general ones included.
                            Some((.., words)) => e.starts_with(words),
                            None => OTHER_RULES.iter().any(|(at, words)| (at.is_empty() || at == cmd) && e.contains(words)),
                        };
                        if again.iter().all(Option::is_some) && !again.iter().flatten().any(other_rule) {
                            if again.iter().all(|e| e.as_ref() == Some(&said)) {
                                wrong.insert(format!("{units:?} {lang:?} {cmd}[{index}] asks for {number}: {said}"));
                            } else if lang == Lang::En && units == Units::Millimetres {
                                blocked.insert(format!("{cmd}[{index}] {number}: {said} THEN {:?}", again));
                            }
                        }
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {:#?}", wrong.len(), wrong.iter().take(20).collect::<Vec<_>>());
    assert!(checked > 2000, "only {checked} limits tried");
    assert!(blocked.is_empty(), "{}: {blocked:#?}", blocked.len());
}

#[test]
fn a_chain_line_has_the_core_s_range_in_both_places_gears_are_edited() {
    for lang in LANGS {
        for (cmd, key) in [("chainline", "chainrings"), ("chainline", "cassette"), ("chainrings", "chainline_mm")] {
            let at = format!("{lang:?} {cmd}.{key}");
            let mut app = app(lang, Units::Millimetres, PROJECTS[3]);
            let before = app.doc().document.clone();
            let said = put(&mut app, cmd, key, "150").unwrap_or_else(|| panic!("{at}: 150 accepted"));
            let expected: Vec<(f64, bool)> = vec![(0.0, true), (150.0, false)];
            assert_eq!(limits(lang, &said), expected, "{at}: {said}");
            assert_eq!(app.doc().document, before, "{at}: refused and yet changed");
            let edge = put(&mut app, cmd, key, "149.999");
            assert!(edge.as_ref() != Some(&said), "{at}: the inside edge is refused: {edge:?}");
            let zero = put(&mut app, cmd, key, "0");
            assert!(zero.as_ref().is_none_or(|e| limits(lang, e).is_empty()), "{at}: 0 is inside the range: {zero:?}");
        }
    }
}

#[test]
fn a_mounted_tyre_outside_its_range_is_told_the_range() {
    for lang in LANGS {
        let mut app = app(lang, Units::Millimetres, PROJECTS[2]);
        let said = put(&mut app, "wheels", "tire_width_mm", "150").expect("150 refused");
        assert_eq!(limits(lang, &said), vec![(10.0, false), (150.0, false)], "{lang:?}: {said}");
    }
}

#[test]
fn an_emptied_optional_number_is_not_asked_for_when_another_rule_refuses() {
    for lang in LANGS {
        // A saved optional diameter is cleared: with a good chain line it is committed,
        // with a bad one the chain line is what is refused.
        for bad in [false, true] {
            let mut app = app(lang, Units::Millimetres, PROJECTS[3]);
            assert_eq!(put(&mut app, "chainrings", "outer_diameter_mm", "200"), None, "{lang:?}: seed");
            let seeded = app.doc().document.clone();
            app.close_panel();
            app.open_command("chainrings");
            app.reset_draft();
            let panel = app.panel_mut().unwrap();
            let typed = [("chainline_mm", "150"), ("outer_diameter_mm", "")];
            for (key, value) in typed.into_iter().skip(usize::from(!bad)) {
                let index = panel.draft_keys.iter().position(|k| k == key).unwrap();
                panel.draft[index] = value.into();
            }
            assert_eq!(app.apply_panel(), !bad, "{lang:?} {bad}: {:?}", app.panel().and_then(|p| p.error.clone()));
            if bad {
                let panel = app.panel().unwrap();
                let said = panel.error.clone().unwrap();
                assert_eq!(panel.error_field.map(|i| panel.draft_keys[i].as_str()), Some("chainline_mm"), "{lang:?}: {said}");
                assert_eq!(limits(lang, &said), vec![(0.0, true), (150.0, false)], "{lang:?}: {said}");
                assert_eq!(app.doc().document, seeded, "{lang:?}: refused and yet changed");
            } else {
                assert_ne!(app.doc().document, seeded, "{lang:?}: the cleared diameter is not saved");
            }
        }
    }
}

/// The review's five examples: the field, what was typed, the limits now said
/// (millimetres, inches) and a word the sentence must hold.
#[test]
fn each_reported_limit_is_said_as_the_core_applies_it() {
    type Case = (&'static str, Option<(&'static str, &'static str)>, &'static str, &'static str, [(f64, bool); 2], [(f64, bool); 2], &'static str);
    const SPACER: ([(f64, bool); 2], [(f64, bool); 2]) = ([(0.0, true), (150.0, false)], [(0.0, true), (5.9055, false)]);
    const PHASE: [(f64, bool); 2] = [(0.0, true), (360.0, false)];
    const SPOKES: [(f64, bool); 2] = [(0.0, true), (5000.0, true)];
    const CADENCE: [(f64, bool); 2] = [(0.0, true), (300.0, true)];
    let cases: [Case; 4] = [
        ("headset", None, "spacer_stack_mm", "150", SPACER.0, SPACER.1, ""),
        ("posture", Some(("vary_pitch", "true")), "phase_a_deg", "360", PHASE, PHASE, "°"),
        ("uci", Some(("profile", "uci-road-mass-2026-10-19")), "front_spoke_count", "12.5", SPOKES, SPOKES, "whole"),
        ("cranks", None, "cadence_rpm", "301", CADENCE, CADENCE, "rpm"),
    ];
    for lang in LANGS {
        for units in [Units::Millimetres, Units::Inches] {
            for (cmd, choice, key, bad, mm, inches, word) in cases {
                let at = format!("{units:?} {lang:?} {cmd}.{key}");
                let mut app = app(lang, units, PROJECTS[3]);
                let mut type_in = |text: &str| {
                    app.close_panel();
                    app.open_command(cmd);
                    if let Some((selector, value)) = choice {
                        app.choose_form_selector(selector, value.into());
                    }
                    app.reset_draft();
                    let panel = app.panel_mut().unwrap_or_else(|| panic!("{at}: no panel"));
                    let index = panel.draft_keys.iter().position(|k| k == key);
                    panel.draft[index.unwrap_or_else(|| panic!("{at}: no field in {:?}", panel.draft_keys))] = text.into();
                    if app.apply_panel() {
                        return None;
                    }
                    let panel = app.panel()?;
                    let marked = panel.error_field.map(|i| panel.draft_keys[i].clone());
                    // "Calculate first" is about no box.
                    let about = (panel.error.as_deref() != Some(lang.t("p4.runInputs"))).then_some(key);
                    assert_eq!(marked.as_deref(), about, "{at}: the marked box");
                    panel.error.clone()
                };
                let said = type_in(bad).unwrap_or_else(|| panic!("{at}: {bad} accepted"));
                let expected = if units == Units::Millimetres { mm } else { inches };
                assert_eq!(limits(lang, &said), expected.to_vec(), "{at}: {said}");
                let word = match word {
                    "whole" => lang.t("diagram.refusal.whole"),
                    "rpm" => match lang {
                        Lang::It => "giri/min",
                        Lang::De => "U/min",
                        Lang::Fr => "tr/min",
                        _ => "rpm",
                    },
                    other => other,
                };
                assert!(said.contains(word), "{at}: {said}");
                for (number, allowed) in expected {
                    let step = if key.ends_with("count") { 1.0 } else { 0.0001 };
                    let inside = if allowed { number } else if number == 0.0 { step } else { number - step };
                    let again = type_in(&format!("{}", (inside * 1e4).round() / 1e4));
                    // The value is taken; the UCI check then asks to be calculated.
                    let after = (cmd == "uci").then(|| lang.t("p4.runInputs").to_owned());
                    assert_eq!(again, after, "{at}: {inside} is inside the limits said: {said}");
                }
            }
        }
    }
}

#[test]
fn an_inch_limit_never_rounds_past_the_millimetre_one() {
    for lang in LANGS {
        let mut app = app(lang, Units::Inches, PROJECTS[3]);
        let said = put(&mut app, "fork", "fork_length", "27.5595").expect("just over 700 mm");
        let top = limits(lang, &said).last().copied().unwrap_or_else(|| panic!("{lang:?}: {said}"));
        assert!(top.0 * 25.4 <= 700.0, "{lang:?}: {said}");
    }
}

/// A section's sizes: above 0 except the corner radius, and the sentence says which.
/// The line at the top of the panel is that same sentence.
#[test]
fn a_tube_section_says_whether_zero_is_allowed() {
    for lang in LANGS {
        for (key, top, zero) in [("s0.width_mm", 200.0, false), ("s0.wall_mm", 100.0, false), ("s0.corner_radius_mm", 100.0, true)] {
            let at = format!("{lang:?} {key}");
            let mut app = app(lang, Units::Millimetres, PROJECTS[0]);
            let said = put(&mut app, "profile", key, "9999999").unwrap_or_else(|| panic!("{at}: accepted"));
            assert_eq!(limits(lang, &said), vec![(0.0, zero), (top, true)], "{at}: {said}");
            let at_zero = put(&mut app, "profile", key, "0");
            assert_eq!(at_zero.as_ref() == Some(&said), !zero, "{at}: 0 answered {at_zero:?}");
            let at_top = put(&mut app, "profile", key, &format!("{top}"));
            assert!(at_top.as_ref() != Some(&said), "{at}: the closed end is refused: {said}");
        }
    }
}

/// A part's name starts the sentence wherever the value is edited.
#[test]
fn a_chain_line_refusal_starts_with_a_capital() {
    for lang in LANGS {
        for (cmd, key) in [("chainline", "chainrings"), ("chainline", "cassette"), ("chainrings", "chainline_mm")] {
            let mut app = app(lang, Units::Millimetres, PROJECTS[3]);
            let said = put(&mut app, cmd, key, "150").expect("150 refused");
            assert!(said.starts_with(char::is_uppercase), "{lang:?} {cmd}.{key}: {said}");
        }
    }
}

#[test]
fn a_posture_phase_just_under_a_turn_is_accepted() {
    for units in [Units::Millimetres, Units::Inches] {
        let mut app = app(Lang::It, units, PROJECTS[3]);
        let mut phase = |text: &str| {
            app.close_panel();
            app.open_command("posture");
            app.choose_form_selector("vary_pitch", "true".into());
            app.reset_draft();
            let panel = app.panel_mut().unwrap();
            let index = panel.draft_keys.iter().position(|k| k == "phase_a_deg").unwrap();
            panel.draft[index] = text.into();
            (!app.apply_panel()).then(|| app.panel().and_then(|p| p.error.clone()))?
        };
        assert!(phase("360").is_some(), "{units:?}: 360 accepted");
        assert_eq!(phase("359.95"), None, "{units:?}");
    }
}

#[test]
fn a_rack_position_and_a_stem_length_are_told_limits_they_can_take() {
    for lang in LANGS {
        for units in [Units::Millimetres, Units::Inches] {
            for (cmd, key) in [("rack", "upper_fraction"), ("stem", "stem_length_mm")] {
                let at = format!("{units:?} {lang:?} {cmd}.{key}");
                let mut app = app(lang, units, PROJECTS[0]);
                let said = put(&mut app, cmd, key, "9999999").unwrap_or_else(|| panic!("{at}: accepted"));
                let ends = limits(lang, &said);
                assert!(!ends.is_empty(), "{at}: no limit: {said}");
                assert!(key != "upper_fraction" || said.contains('%'), "{at}: {said}");
                for (number, allowed) in ends {
                    let tries = if allowed { vec![number] } else { vec![number - 0.0001, number + 0.0001] };
                    let again: Vec<_> = tries.iter().map(|v| put(&mut app, cmd, key, &format!("{}", (v * 1e4).round() / 1e4))).collect();
                    assert!(again.iter().any(|e| e.as_ref() != Some(&said)), "{at}: {number} cannot be reached: {said}");
                }
            }
        }
    }
}

/// Filled in and saved, refused out of range, then saved again with 2.
#[test]
fn a_support_tolerance_refused_in_a_filled_project_is_saved_when_mended() {
    for lang in LANGS {
        let mut app = app(lang, Units::Millimetres, PROJECTS[0]);
        app.open_command("tolerances");
        let fill = |app: &mut BikeCraftApp, key: &str, text: &str| {
            let panel = app.panel_mut().unwrap();
            let index = panel.draft_keys.iter().position(|k| k == key).unwrap();
            panel.draft[index] = text.into();
        };
        for (key, text) in [("front_x", "1"), ("front_z", "1"), ("rear_x", "1"), ("rear_z", "1"), ("front_radius", "1"), ("rear_radius", "1"), ("source", "Jig")] {
            fill(&mut app, key, text);
        }
        assert!(app.apply_panel(), "{lang:?}: {:?}", app.panel().unwrap().error);
        let saved = app.doc().document.clone();
        assert!(put(&mut app, "tolerances", "front_x", "9999999").is_some(), "{lang:?}");
        assert_eq!(app.doc().document, saved, "{lang:?}: refused and yet changed");
        assert_eq!(put(&mut app, "tolerances", "front_x", "2"), None, "{lang:?}");
        assert_eq!(app.doc().document["mass_properties"]["ground_uncertainty"]["front_axle_xz_mm"][0], 2.0, "{lang:?}");
    }
}

#[test]
fn a_uci_bottom_bracket_height_out_of_range_is_refused_in_words() {
    for lang in LANGS {
        let mut app = app(lang, Units::Millimetres, PROJECTS[0]);
        app.open_command("uci");
        let panel = app.panel_mut().unwrap();
        let index = panel.draft_keys.iter().position(|k| k == "bb_height").unwrap();
        panel.draft[index] = "9999999".into();
        app.form_action("run");
        let said = app.panel().and_then(|p| p.error.clone()).unwrap_or_else(|| panic!("{lang:?}: accepted"));
        assert_ne!(said, lang.t("refusal.fallback"), "{lang:?}");
        assert!(!limits(lang, &said).is_empty(), "{lang:?}: no limit: {said}");
    }
}
