//! Guard the drivetrain configurator and the gear table until the shared web module is ready.
use super::configurator::{self, DriveConfig};
use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{self, Status};
use crate::forms::{Ctx, Form};
use crate::i18n::Lang;

#[inline(never)]
pub(crate) fn open(app: &BikeCraftApp) -> DriveConfig {
    debug_assert!(deferred::drive_here());
    DriveConfig::open(app)
}

#[inline(never)]
pub(crate) fn apply(app: &mut BikeCraftApp, ctx: &egui::Context) -> bool {
    deferred::drive_here() && configurator::apply(app, ctx)
}

#[inline(never)]
pub(crate) fn pending(config: &DriveConfig) -> bool {
    deferred::drive_here() && config.has_edits()
}

#[inline(never)]
pub(crate) fn window(app: &mut BikeCraftApp, ui: &mut egui::Ui, title: &str, icon: &str) {
    let status = deferred::drive_status();
    if status == Status::Ready {
        let focus = app.panel_mut().is_some_and(|p| std::mem::take(&mut p.drive_waited));
        if app.panel().is_some_and(|p| p.drive.is_none()) {
            app.reset_draft();
        }
        configurator::window(app, ui, title, icon, focus);
        return;
    }
    if let Some(panel) = app.panel_mut() {
        panel.drive_waited = true;
    }
    let form = app.form();
    crate::form_ui::window(app, ui, title, icon, form.as_ref());
}

/// A catalogue derailleur's data line, once the module is here: the derailleur
/// kinds read only the catalogue record, so this waits for no drivetrain data.
#[inline(never)]
pub(super) fn key_data(lang: Lang, record: &serde_json::Value) -> Option<String> {
    (deferred::module_status() == Status::Ready).then(|| configurator::key_data(lang, record))
}

/// Why the configurator did not open: Retry, or a release that took the file away.
pub(super) fn failed_words(c: &Ctx) -> String {
    c.t(if deferred::data_gone() { "driveConfig.dataGone" } else { "driveConfig.loadFailed" })
}

/// The gear table comes with its drawing, from the same module.
#[inline(never)]
pub(super) fn gear_table(c: &Ctx, form: &mut Form) {
    let status = deferred::module_status();
    if status == Status::Ready {
        super::lazy_drive_table::build(c, form);
    } else {
        let name = c.t("cmd.gear_table");
        let failed = [name.as_str(), &c.t("unavailable")].join(" · ");
        deferred::waiting_form(form, status, name, failed, c.t("parts.retry"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use egui::accesskit::Role;
    use egui::{Event, Id, Modifiers, Pos2, Rect, Vec2};
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    #[test]
    fn missing_data_stops_the_configurator_and_nothing_else() {
        for status in [Status::Loading, Status::Failed] {
            deferred::DATA.set(status);
            assert_eq!(deferred::drive_status(), status);
            assert!(!deferred::drive_here());
            assert_eq!(deferred::module_status(), Status::Ready);
            assert_eq!(deferred::status_for(Lang::En), Status::Ready, "My parts and the diagrams");
        }
        deferred::DATA.set(Status::Ready);
    }

    #[test]
    fn data_gone_from_the_server_says_to_save_and_reload() {
        for lang in Lang::ALL {
            deferred::DATA.set(Status::Failed);
            deferred::GONE.set(true);
            let mut h = harness(Vec2::new(1440.0, 900.0), lang);
            open(&mut h, "drive_wizard");
            assert_eq!(app(&mut h).form().unwrap().deferred, Some((true, lang.t("driveConfig.dataGone").to_string())), "{lang:?}");
            assert_ne!(lang.t("driveConfig.dataGone"), "driveConfig.dataGone");
        }
        deferred::GONE.set(false);
        deferred::DATA.set(Status::Ready);
    }

    /// The Derailleurs model summary reads only the catalogue record: a failed
    /// drivetrain data leaves it shown, with no waiting form or Retry, and a record
    /// of another kind bound to the slot is not presented as the slot's model.
    #[test]
    fn the_derailleurs_summary_needs_the_module_only() {
        const RX822: &str = "shimano-rd-rx822-sgs";
        deferred::DATA.set(Status::Failed);
        let mut h = harness(Vec2::new(1440.0, 900.0), Lang::En);
        let mut next = app(&mut h).doc().document.clone();
        next["drivetrain"]["catalog"]["rear_derailleur_id"] = json!(RX822);
        // The preset fallback of bound_model, with a record of the wrong kind.
        next["component_presets"]["front_derailleur"] = json!({"id": RX822});
        app(&mut h).commit(next, "derailleurs", "");
        open(&mut h, "derailleurs");
        app(&mut h).form_select("side", "rear_derailleur".into());
        h.run_steps(2);
        let form = app(&mut h).form().unwrap();
        assert!(form.notes.iter().any(|n| n.contains("RD-RX822") && !n.contains('…')), "{:?}", form.notes);
        assert_eq!(form.deferred, None, "the summary waits for no data");
        assert!(form.field("parts.retry").is_none(), "no Retry beside the summary");
        // The same record bound to the other slot is of the wrong kind: the help, not its data.
        app(&mut h).form_select("side", "front_derailleur".into());
        h.run_steps(2);
        let lang = app(&mut h).lang();
        let help = lang.f("driveParts.modelHelp", &[("place", lang.t("cmd.drive_wizard"))]);
        let form = app(&mut h).form().unwrap();
        assert!(form.notes.iter().any(|n| n == &help), "{:?}", form.notes);
        assert!(!form.notes.iter().any(|n| n.contains("RD-RX822")), "{:?}", form.notes);
        deferred::DATA.set(Status::Ready);
    }

    /// A programmatic side outside the two derailleur slots is refused even with a
    /// saved binding of that kind: the cassette branch of the summary line reads the
    /// fetched data, so this panel must never reach it.
    #[test]
    fn the_derailleurs_summary_refuses_a_side_outside_the_two_slots() {
        deferred::DATA.set(Status::Failed);
        let mut h = harness(Vec2::new(1440.0, 900.0), Lang::En);
        let mut next = app(&mut h).doc().document.clone();
        next["drivetrain"]["catalog"]["cassette_id"] = json!("shimano-cs-hg710-12");
        app(&mut h).commit(next, "derailleurs", "");
        open(&mut h, "derailleurs");
        app(&mut h).form_select("side", "cassette".into());
        h.run_steps(2);
        let lang = app(&mut h).lang();
        let help = lang.f("driveParts.modelHelp", &[("place", lang.t("cmd.drive_wizard"))]);
        let form = app(&mut h).form().unwrap();
        assert!(form.notes.iter().any(|n| n == &help), "{:?}", form.notes);
        assert!(!form.notes.iter().any(|n| n.contains("CS-HG710")), "{:?}", form.notes);
        deferred::DATA.set(Status::Ready);
    }

    /// The configurator does not wait for the deferred texts, and only the web
    /// build has any: a key of theirs would show as "?" there.
    #[test]
    fn the_configurator_reads_no_deferred_text() {
        let source = include_str!("configurator.rs");
        assert!(!source.contains("\"mine.") && !source.contains("\"parts.review."));
        let table: serde_json::Value = serde_json::from_str(include_str!("../../../assets/i18n/shell-trasmissione.json")).unwrap();
        assert!(table["driveConfig.cadenceUnit"]["de"].is_string());
    }
    use serde_json::json;

    type State = Option<BikeCraftApp>;
    const PHONES: [Vec2; 3] = [Vec2::new(390.0, 844.0), Vec2::new(360.0, 740.0), Vec2::new(844.0, 390.0)];

    fn harness(size: Vec2, lang: Lang) -> egui_kittest::Harness<'static, State> {
        let mut h = egui_kittest::Harness::builder().with_size(size).build_ui_state(
            move |ui, app: &mut State| {
                app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang, ..Settings::default() }, false)).ui(ui)
            },
            None,
        );
        h.step();
        let project = include_str!("../../../../../../examples/gravel-drivetrain.json");
        assert!(app(&mut h).load(serde_json::from_str(project).unwrap(), None, "opened", true));
        h
    }

    fn app<'a>(h: &'a mut egui_kittest::Harness<'static, State>) -> &'a mut BikeCraftApp {
        h.state_mut().as_mut().unwrap()
    }

    fn open(h: &mut egui_kittest::Harness<'static, State>, cmd: &'static str) {
        app(h).open_command(cmd);
        h.run_steps(4);
    }

    fn set(h: &mut egui_kittest::Harness<'static, State>, key: &str, text: &str) {
        let p = app(h).panel_mut().unwrap();
        let i = p.draft_keys.iter().position(|k| k == key).unwrap();
        p.draft[i] = text.into();
    }

    fn field(key: &str) -> Id {
        Id::NULL.with(("form-field", key))
    }

    /// The part of a field on screen, and whether that is all of it.
    fn seen(h: &egui_kittest::Harness<'static, State>, id: Id) -> (Rect, bool) {
        let r = h.ctx.read_response(id).expect("drawn");
        (r.rect, r.interact_rect.expand(0.6).contains_rect(r.rect))
    }

    fn label(h: &egui_kittest::Harness<'static, State>, text: &str) -> Rect {
        h.query_all_by(|n| n.label().is_some_and(|l| l.contains(text)) || n.value().is_some_and(|v| v.contains(text)))
            .next()
            .unwrap_or_else(|| panic!("no {text}"))
            .rect()
    }

    fn whole(h: &egui_kittest::Harness<'static, State>, text: &str, rect: Rect) -> bool {
        let font = bikecraft_ui_kit::theme::font(bikecraft_ui_kit::theme::size::FONT_SMALL);
        let size = h.ctx.fonts_mut(|f| f.layout(text.into(), font, egui::Color32::WHITE, rect.width() + 0.5)).size();
        rect.height() + 0.6 >= size.y
    }

    /// Where a panel shows its fields.
    fn body(h: &mut egui_kittest::Harness<'static, State>) -> Rect {
        let mut rect = app(h).probe.layout.as_ref().unwrap().params.unwrap();
        rect.min.y += 40.0;
        let close = app(h).lang().t("common.close");
        // The Close row sits in the panel's bottom band; a Close further down only scrolls into it.
        if h.query_all_by_label(close).any(|n| n.rect().top() > rect.max.y - 60.0 && n.rect().bottom() <= rect.max.y) {
            rect.max.y -= 54.0;
        }
        rect.max.y -= 6.0;
        rect
    }

    /// Configura: the refused input is marked, the reason is announced and has a
    /// line of its own, clear of Cancel and Apply.
    #[test]
    fn a_refused_crank_length_in_configure_is_marked_said_and_clear_of_the_buttons() {
        for (size, lang) in PHONES.into_iter().flat_map(|s| Lang::ALL.map(|l| (s, l))) {
            let context = format!("{size} {lang:?}");
            let mut h = harness(size, lang);
            open(&mut h, "drive_wizard");
            let crank = Id::NULL.with(0usize);
            h.ctx.memory_mut(|m| m.request_focus(crank));
            h.run_steps(3);
            h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
            h.event(Event::Text("999".into()));
            h.run_steps(2);
            h.key_press(egui::Key::Tab);
            h.run_steps(2);
            assert!(!app(&mut h).apply_drive(), "{context}");
            h.run_steps(8);
            let error = app(&mut h).panel().unwrap().drive.as_ref().unwrap().error.clone().expect("refused");
            let reason = label(&h, &error);
            for button in [lang.t("apply"), lang.t("cancel")] {
                let button = h.get_by_role_and_label(Role::Button, button).rect();
                assert!(!reason.intersects(button), "{context}: {reason:?} over {button:?}");
            }
            assert_eq!(h.query_all_by(|n| n.role() == Role::Alert && n.label().as_deref() == Some(error.as_str())).count(), 1, "{context}");
            assert_eq!(h.query_all_by(|n| n.data().invalid().is_some()).count(), 1, "{context}: marked");
        }
    }

    /// A screen reader reads each of Configura's boxes by the words beside it.
    #[test]
    fn every_box_in_configure_has_the_name_beside_it() {
        use egui_kittest::kittest::NodeT as _;
        for lang in Lang::ALL {
            let mut h = harness(Vec2::new(1440.0, 900.0), lang);
            open(&mut h, "drive_wizard");
            let names: Vec<_> = h.query_all_by(|n| n.role() == Role::TextInput).map(|n| n.accesskit_node().label()).collect();
            assert!(names.len() >= 4, "{lang:?}: {names:?}");
            for key in ["driveConfig.ringTeeth", "driveConfig.crankLength", "driveConfig.cogTeeth", "driveConfig.cadence"] {
                assert!(names.iter().any(|n| n.as_deref() == Some(lang.t(key))), "{lang:?} {key}: {names:?}");
            }
            assert!(names.iter().all(|n| n.as_deref().is_some_and(|n| !n.is_empty())), "{lang:?}: {names:?}");
        }
    }

    /// The waiting window's bottom button had the focus: the wizard that takes its place
    /// keeps it on its bottom button, not on the Close at the top.
    #[test]
    fn the_wizard_keeps_its_bottom_button_focused_when_the_module_arrives() {
        use egui_kittest::kittest::NodeT as _;
        for size in [Vec2::new(390.0, 844.0), Vec2::new(1440.0, 900.0)] {
            deferred::MODULE.set(Status::Loading);
            let mut h = harness(size, Lang::En);
            app(&mut h).open_sample();
            h.run_steps(4);
            open(&mut h, crate::app::DRIVE_CONFIG);
            let (close, cancel) = (app(&mut h).lang().t("common.close"), app(&mut h).lang().t("cancel"));
            h.query_all_by_label(close).max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect("close").focus();
            h.run_steps(4);
            deferred::MODULE.set(Status::Ready);
            h.run_steps(8);
            assert!(h.query_all_by_label(cancel).any(|n| n.accesskit_node().is_focused()), "{size:?}: Cancel is not focused");
        }
    }

    /// Try again in the waiting window, then the arrival: the keyboard still ends on the
    /// wizard's bottom button.
    #[test]
    fn a_retried_wizard_arrives_with_its_bottom_button_focused() {
        use egui_kittest::kittest::NodeT as _;
        for size in [Vec2::new(390.0, 844.0), Vec2::new(1440.0, 900.0)] {
            for drawn_while_loading in [true, false] {
                deferred::MODULE.set(Status::Failed);
                let mut h = harness(size, Lang::En);
                app(&mut h).open_sample();
                h.run_steps(4);
                open(&mut h, crate::app::DRIVE_CONFIG);
                let (retry, cancel) = (app(&mut h).lang().t("parts.retry"), app(&mut h).lang().t("cancel"));
                h.get_by_role_and_label(Role::Button, retry).click();
                h.run_steps(2);
                if drawn_while_loading {
                    deferred::MODULE.set(Status::Loading);
                    h.run_steps(4);
                }
                deferred::MODULE.set(Status::Ready);
                h.run_steps(8);
                let focused = h.query_all_by_label(cancel).any(|n| n.accesskit_node().is_focused());
                assert!(focused, "{size:?} {drawn_while_loading}: Cancel is not focused");
            }
        }
    }

    #[test]
    fn a_refusal_is_read_whole_beside_its_field_on_a_phone() {
        for (size, lang) in PHONES.into_iter().flat_map(|s| Lang::ALL.map(|l| (s, l))) {
            let context = format!("{size} {lang:?}");
            for (mode, key, text) in [
                ("derailleur", "chain_pitch_mm", "abc"),
                ("belt", "chain_pitch_mm", "99"),
                ("derailleur", "extra_pairs", "abc"),
                ("derailleur", "extra_pairs", "99"),
                ("belt", "belt_pitch_mm", "abc"),
                ("belt", "belt_pitch_mm", "99"),
                ("belt", "belt_teeth", "118, 118"),
            ] {
                let context = format!("{context} {key} {text}");
                let mut h = harness(size, lang);
                open(&mut h, "chain");
                set(&mut h, "mode", mode);
                h.run_steps(2);
                set(&mut h, key, text);
                h.run_steps(2);
                assert!(!app(&mut h).apply_panel(), "{context}");
                h.run_steps(12);
                let error = app(&mut h).panel().unwrap().error.clone().unwrap();
                let message = label(&h, &error);
                let (input, all) = seen(&h, field(key));
                assert!(all, "{context}: the field is in view, {input:?}");
                assert!(whole(&h, &error, message), "{context}: {message:?}");
                assert!(body(&mut h).contains_rect(message), "{context}: {message:?}");
                assert!(!message.intersects(input), "{context}: {message:?} over {input:?}");
            }
        }
    }

    #[test]
    fn a_wrong_cadence_says_why_while_it_is_typed_on_a_phone() {
        for (size, lang) in PHONES.into_iter().flat_map(|s| Lang::ALL.map(|l| (s, l))) {
            // From the first view, and with the field at the edge of the scrolled one.
            for scrolled in [false, true] {
                let context = format!("{size} {lang:?} scrolled {scrolled}");
                let mut h = harness(size, lang);
                open(&mut h, "gear_table");
                let id = field("cadence_rpm");
                h.ctx.memory_mut(|m| m.request_focus(id));
                h.run_steps(3);
                if scrolled {
                    let center = body(&mut h).center();
                    h.event(Event::PointerMoved(center));
                    let delta = body(&mut h).top() + 8.0 - seen(&h, id).0.bottom();
                    h.event(Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0.0, delta),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: Modifiers::NONE,
                    });
                    h.run_steps(12);
                }
                h.event(Event::Text("999".into()));
                h.run_steps(12);
                let error = app(&mut h).form().unwrap().field("cadence_rpm").unwrap().error.clone().expect("refused");
                let message = label(&h, &error);
                assert!(seen(&h, id).1, "{context}: the field is in view");
                assert!(body(&mut h).expand(0.6).contains_rect(message), "{context}: {message:?} in {:?}", body(&mut h));
                assert!(whole(&h, &error, message), "{context}: {message:?}");
            }
        }
    }

    #[test]
    fn a_phone_on_its_side_shows_the_cadence_and_the_first_gears() {
        for lang in Lang::ALL {
            let mut h = harness(Vec2::new(844.0, 390.0), lang);
            open(&mut h, "gear_table");
            assert!(seen(&h, field("cadence_rpm")).1, "{lang:?}");
            let body = body(&mut h);
            for ratio in ["3.64", "3.08"].map(|r| lang.number(r.parse().unwrap(), 2)) {
                let cell = label(&h, &format!("{ratio} · "));
                assert!(body.contains_rect(cell), "{lang:?}: {ratio} at {cell:?} in {body:?}");
                assert!(cell.height() > 24.0, "with its speed, {cell:?}");
            }
            // One row for each cog: at least three are whole, with the drawing beside them.
            let mut rows: Vec<i32> = h
                .query_all_by(|n| n.label().or_else(|| n.value()).is_some_and(|l| l.contains("km/h") && l.contains(" · ")))
                .map(|n| n.rect())
                .filter(|r| body.contains_rect(*r))
                .map(|r| r.top().round() as i32)
                .collect();
            rows.sort_unstable();
            rows.dedup();
            assert!(rows.len() >= 3, "{lang:?}: {} whole rows in {body:?}", rows.len());
            let drawing = h.query_all_by_role(Role::Image).any(|n| n.rect().intersect(body).height() > 90.0);
            assert!(drawing, "{lang:?}: no drawing in view");
        }
    }

    /// The drawing stands open beside the fields; a letter leads to its field, which is in view
    /// and lit, and the drawing stays.
    #[test]
    fn a_letter_leads_to_its_field_on_a_phone_on_its_side() {
        for (cmd, fields) in [
            ("gear_table", &[('A', "cadence_rpm"), ('B', "ratio"), ('C', "rollout"), ('D', "speed")][..]),
            ("chain", &[('A', "chain_pitch_mm"), ('B', "extra_pairs")][..]),
        ] {
            for ((letter, key), texts) in fields.iter().flat_map(|f| [Status::Loading, Status::Ready].map(|t| (f, t))) {
                let mut h = harness(Vec2::new(844.0, 390.0), Lang::It);
                // The first drawing of a session waits for its texts; later ones are there at once.
                deferred::TEXTS.set(texts);
                open(&mut h, cmd);
                deferred::TEXTS.set(Status::Ready);
                h.run_steps(10);
                let prefix = format!("{letter} — ");
                // The drawing's letter, not the value row that carries the same name.
                let badge = h
                    .query_all_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with(&prefix)))
                    .find(|n| n.rect().width() < 40.0)
                    .unwrap();
                let at = badge.rect();
                badge.click();
                let body = body(&mut h);
                assert!(body.contains_rect(at), "{cmd} {letter}: the opened drawing shows, {at:?} in {body:?}");
                h.run_steps(10);
                assert!(h.ctx.memory(|m| m.has_focus(field(key))), "{cmd} {letter}");
                let (input, whole) = seen(&h, field(key));
                assert!(whole, "{cmd} {letter}: {input:?}");
                let drawings = h.query_all_by_role(Role::Image).map(|n| n.rect().intersect(body));
                let drawing = drawings.max_by(|a, b| a.area().total_cmp(&b.area())).unwrap();
                assert!(drawing.height() > 90.0 && !drawing.intersects(input), "{cmd} {letter}: {drawing:?}, {input:?} in {body:?}");
            }
        }
    }

    #[test]
    fn opening_a_drive_drawing_opens_no_other() {
        const PANELS: [&str; 6] = ["gear_table", "chain", "chainrings", "cranks", "pedals", "derailleurs"];
        for opened in PANELS {
            let mut h = harness(PHONES[0], Lang::It);
            let (show, hide) = (app(&mut h).lang().t("diagram.show").to_string(), app(&mut h).lang().t("diagram.hide").to_string());
            open(&mut h, opened);
            h.get_by_label(&show).click();
            h.run_steps(4);
            assert!(h.query_by_label(&hide).is_some(), "{opened} opens");
            for other in PANELS {
                app(&mut h).close_panel();
                open(&mut h, other);
                assert_eq!(h.query_by_label(&hide).is_some(), other == opened, "{other} after {opened}");
            }
        }
    }

    #[test]
    fn a_gear_table_that_did_not_load_says_so_by_name() {
        for lang in Lang::ALL {
            deferred::MODULE.set(Status::Failed);
            let mut h = harness(Vec2::new(844.0, 390.0), lang);
            open(&mut h, "gear_table");
            let form = app(&mut h).form().unwrap();
            let (failed, message) = form.deferred.clone().unwrap();
            assert!(failed && message.contains(lang.t("cmd.gear_table")) && message.contains(lang.t("unavailable")), "{message}");
            assert!(body(&mut h).contains_rect(label(&h, &message)));
            assert!(h.query_by_label(lang.t("parts.retry")).is_some());
            deferred::MODULE.set(Status::Loading);
            h.run_steps(3);
            let (_, message) = app(&mut h).form().unwrap().deferred.unwrap();
            assert!(message.contains(lang.t("cmd.gear_table")), "{message}");
            deferred::MODULE.set(Status::Ready);
        }
    }

    /// A press counts when what is around the control is rebuilt before the release.
    #[test]
    fn a_press_survives_the_panel_being_rebuilt_under_it() {
        type Change = fn(&mut BikeCraftApp);
        let changes: [(&str, Change); 5] = [
            ("nothing", |_| ()),
            ("a refusal comes", |a| a.panel_mut().unwrap().error = Some("Refused".into())),
            ("the drawing opens or folds", |a| {
                let open = a.settings.flags.get("diagram_open_chain").copied().unwrap_or_default();
                a.settings.flags.insert("diagram_open_chain".into(), !open);
            }),
            ("a mode is chosen", |a| {
                let p = a.panel_mut().unwrap();
                let i = p.draft_keys.iter().position(|k| k == "mode").unwrap();
                p.draft[i] = "belt".into();
            }),
            ("a commit comes", |a| {
                let mut next = a.doc().document.clone();
                next["drivetrain"]["sizing"] = json!({"mode":"belt","extra_pairs":null,"belt_pitch_mm":11,"belt_teeth":[118]});
                a.commit(next, "chain", "");
            }),
        ];
        for size in [Vec2::new(1440.0, 900.0), PHONES[0], PHONES[2]] {
            for (name, change) in changes {
                for target in ["mode", "done"] {
                    let context = format!("{size}, {target}, {name}");
                    let mut h = harness(size, Lang::It);
                    open(&mut h, "chain");
                    let combo = app(&mut h).form().unwrap().field("mode").unwrap().label.clone();
                    let done = app(&mut h).lang().t("done").to_string();
                    let at = |h: &egui_kittest::Harness<'static, State>| {
                        let node = if target == "mode" {
                            h.query_all_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some(combo.as_str())).next()
                        } else {
                            h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(done.as_str())).next()
                        };
                        node.unwrap().rect().center()
                    };
                    if target == "mode" {
                        let body = body(&mut h);
                        h.event(Event::PointerMoved(body.center()));
                        h.event(Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: Vec2::new(0.0, (body.center().y - at(&h).y).min(0.0)),
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Wheel,
                            modifiers: Modifiers::NONE,
                        });
                        h.run_steps(8);
                        assert!(body.contains(at(&h)), "{context}");
                    }
                    let pos = at(&h);
                    let press = |pressed, pos: Pos2| Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    };
                    h.event(Event::PointerMoved(pos));
                    h.step();
                    h.event(press(true, pos));
                    h.step();
                    change(app(&mut h));
                    h.step();
                    h.event(press(false, pos));
                    h.run_steps(2);
                    let took = if target == "mode" {
                        let single = app(&mut h).lang().t("sizing.single").to_string();
                        h.query_all_by_label(&single).count() > 0
                    } else {
                        app(&mut h).panel().is_none() || app(&mut h).panel().unwrap().error.as_deref().is_some_and(|e| e != "Refused")
                    };
                    assert!(took, "{context}: the press was lost");
                }
            }
        }
    }

    fn tab(h: &mut egui_kittest::Harness<'static, State>, shift: bool) {
        let modifiers = if shift { Modifiers::SHIFT } else { Modifiers::NONE };
        h.key_press_modifiers(modifiers, egui::Key::Tab);
        h.run_steps(8);
    }

    #[test]
    fn tab_reaches_a_close_button_in_the_gear_table_on_a_phone_on_its_side() {
        let sizes = [Vec2::new(844.0, 390.0), Vec2::new(667.0, 375.0), Vec2::new(667.0, 340.0)];
        for (size, lang) in sizes.into_iter().flat_map(|s| Lang::ALL.map(|l| (s, l))) {
            let mut h = harness(size, lang);
            let opener = lang.t("cmd.gear_table");
            let close = lang.t("common.close");
            app(&mut h).tabs[0] = 3;
            h.run_steps(3);
            h.get_all_by_label(opener).next().unwrap().click();
            h.run_steps(6);
            assert!(app(&mut h).panel().is_some_and(|p| p.cmd == "gear_table"), "{lang:?}");
            let focused =
                |h: &egui_kittest::Harness<'static, State>| h.query_all_by_label(close).find(|n| n.is_focused()).map(|n| n.rect());
            let mut found = None;
            for _ in 0..12 {
                tab(&mut h, false);
                found = focused(&h);
                if found.is_some() {
                    break;
                }
            }
            let at = found.unwrap_or_else(|| panic!("{lang:?}: no Close by Tab"));
            assert_eq!(h.query_all_by_label(close).count(), 1, "{lang:?}: one Close");
            // Whole, in the panel's header row.
            let panel = app(&mut h).probe.layout.as_ref().unwrap().params.unwrap();
            let header = Rect::from_min_size(panel.min, Vec2::new(panel.width(), 40.0));
            assert!(header.expand(0.6).contains_rect(at), "{lang:?}: {at:?} in {header:?}");
            tab(&mut h, true);
            assert!(focused(&h).is_none() && app(&mut h).panel().is_some(), "{lang:?}: Shift+Tab goes back");
            tab(&mut h, false);
            h.key_press(egui::Key::Enter);
            h.run_steps(4);
            assert!(app(&mut h).panel().is_none(), "{lang:?}: Enter on Close");
            assert!(h.get_all_by_label(opener).any(|n| n.is_focused()), "{lang:?}: focus back on the opener");
            for way in ["Space", "a tap"] {
                h.get_all_by_label(opener).next().unwrap().click();
                h.run_steps(6);
                if way == "Space" {
                    for _ in 0..40 {
                        tab(&mut h, false);
                        if focused(&h).is_some() {
                            break;
                        }
                    }
                    h.key_press(egui::Key::Space);
                } else {
                    h.get_by_label(close).click();
                }
                h.run_steps(4);
                assert!(app(&mut h).panel().is_none(), "{lang:?}: {way} on Close");
                assert!(h.get_all_by_label(opener).any(|n| n.is_focused()), "{lang:?}: focus back on the opener");
            }
            h.get_all_by_label(opener).next().unwrap().click();
            h.run_steps(6);
            h.key_press(egui::Key::Escape);
            h.run_steps(4);
            assert!(app(&mut h).panel().is_none(), "{lang:?}: Escape");
            assert!(h.get_all_by_label(opener).any(|n| n.is_focused()), "{lang:?}: focus back on the opener");
        }
    }

    /// Label, field and reason of a refused value; a label with no room left is left out whole.
    #[test]
    fn a_refused_value_never_shows_half_a_label_on_a_phone() {
        let mut bad = Vec::new();
        // The last one is shorter still: there the label and the field may not both fit.
        let short = [Vec2::new(844.0, 360.0), Vec2::new(667.0, 375.0), Vec2::new(667.0, 340.0)];
        let sizes = PHONES.into_iter().chain(short);
        for (size, lang) in sizes.flat_map(|s| Lang::ALL.map(|l| (s, l))) {
            for (mode, key, text) in [
                ("derailleur", "chain_pitch_mm", "abc"),
                ("belt", "chain_pitch_mm", "99"),
                ("derailleur", "extra_pairs", "abc"),
                ("derailleur", "extra_pairs", "99"),
                ("belt", "belt_pitch_mm", "abc"),
                ("belt", "belt_pitch_mm", "99"),
                ("belt", "belt_teeth", "118, 118"),
                ("belt", "belt_teeth", "abc"),
            ] {
                // Scrolled to the top and to the end before Apply.
                for wheel in [0.0, 2000.0, -2000.0] {
                    let context = format!("{size} {lang:?} {key} {text} wheel {wheel}");
                    let mut h = harness(size, lang);
                    open(&mut h, "chain");
                    set(&mut h, "mode", mode);
                    h.run_steps(2);
                    set(&mut h, key, text);
                    h.run_steps(2);
                    let center = body(&mut h).center();
                    h.event(Event::PointerMoved(center));
                    h.event(Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0.0, wheel),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: Modifiers::NONE,
                    });
                    h.run_steps(12);
                    assert!(!app(&mut h).apply_panel(), "{context}");
                    h.run_steps(20);
                    let error = app(&mut h).panel().unwrap().error.clone().unwrap();
                    let message = label(&h, &error);
                    let (input, all) = seen(&h, field(key));
                    let name = h.ctx.read_response(field(key).with("label")).expect("label");
                    let half = name.interact_rect.is_positive() && !name.interact_rect.expand(0.6).contains_rect(name.rect);
                    if !all || half || !whole(&h, &error, message) || !body(&mut h).contains_rect(message) {
                        bad.push(format!(
                            "{context}: field {all} {input:?}, label {:?} shows {:?}, reason {message:?}",
                            name.rect, name.interact_rect
                        ));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} cases\n{}", bad.len(), bad.join("\n"));
    }

    /// A drawing opened where nothing scrolls to it leaves nothing behind for later.
    #[test]
    fn an_opened_drawing_leaves_no_scroll_request_behind() {
        for (size, cmd) in [(PHONES[0], "gear_table"), (PHONES[0], "chain"), (PHONES[2], "chain"), (PHONES[2], "gear_table")] {
            let mut h = harness(size, Lang::It);
            open(&mut h, cmd);
            let show = app(&mut h).lang().t("diagram.show");
            if size == PHONES[2] {
                // On its side the drawing already stands beside the fields.
                assert!(h.query_by_label(show).is_none(), "{size} {cmd}");
            } else {
                h.get_by_label(show).scroll_to_me();
                h.run_steps(8);
                h.get_by_label(show).click();
                h.run_steps(10);
            }
            let flag = Id::NULL.with(("unfolded", app(&mut h).panel().unwrap().opened));
            assert!(h.ctx.data(|d| d.get_temp::<bool>(flag)).is_none(), "{size} {cmd}");
        }
    }

    /// A phone keyboard takes the window under 480 points and gives it back, mid-typing.
    #[test]
    fn typing_goes_on_when_the_window_crosses_the_short_height() {
        let mut bad = Vec::new();
        for (cmd, key, typed) in [("gear_table", "cadence_rpm", "75"), ("chain", "belt_teeth", "118, 120")] {
            for tall in [PHONES[0], PHONES[1], Vec2::new(1440.0, 900.0)] {
                let context = format!("{cmd} {tall}");
                let mut h = harness(tall, Lang::It);
                open(&mut h, cmd);
                if cmd == "chain" {
                    set(&mut h, "mode", "belt");
                    h.run_steps(2);
                }
                let id = field(key);
                h.ctx.memory_mut(|m| m.request_focus(id));
                h.run_steps(6);
                let select = |h: &egui_kittest::Harness<'static, State>| {
                    egui::TextEdit::load_state(&h.ctx, id).and_then(|s| s.cursor.char_range()).expect("caret")
                };
                h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
                h.run_steps(2);
                h.event(Event::Text(typed.into()));
                h.run_steps(2);
                h.key_press(egui::Key::ArrowLeft);
                h.run_steps(2);
                let caret = select(&h);
                let value = |h: &mut egui_kittest::Harness<'static, State>| {
                    let p = app(h).panel().unwrap();
                    p.draft[p.draft_keys.iter().position(|k| k == key).unwrap()].clone()
                };
                assert_eq!(value(&mut h), typed, "{context}");
                for height in [420.0, 320.0, tall.y, 400.0, tall.y] {
                    let context = format!("{context} at {height}");
                    h.set_size(Vec2::new(tall.x, height));
                    h.run_steps(20);
                    let focus = h.ctx.memory(|m| m.has_focus(id));

                    let now = egui::TextEdit::load_state(&h.ctx, id).and_then(|s| s.cursor.char_range());
                    let (rect, all) = seen(&h, id);
                    // Header, buttons and gaps take 110 points (the short gear table has no buttons:
                    // 50). A portrait sheet under 480 can leave the chain panel less than a field's
                    // height beyond that (shared layout).
                    let taken = if cmd == "gear_table" && height < 480.0 { 50.0 } else { 110.0 };
                    let room = app(&mut h).probe.layout.as_ref().unwrap().params.unwrap().height() - taken;
                    assert!(room >= rect.height() || cmd == "chain" && height < 480.0, "{context}: {room}");
                    if value(&mut h) != typed || !focus || now != Some(caret) || !all && room >= rect.height() {
                        bad.push(format!(
                            "{context}: value {}, focus {focus}, caret {}, in view {all} {rect:?}",
                            value(&mut h),
                            now == Some(caret)
                        ));
                    }
                }
                h.event(Event::Text("0".into()));
                h.run_steps(2);
                if value(&mut h).len() != typed.len() + 1 {
                    bad.push(format!("{context}: typing does not go on"));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn repeated_teeth_are_refused_and_one_ring_is_singular() {
        use super::super::configurator::DriveConfig;
        use bikecraft_core::drive_config::{Front, Line, Rear};
        for lang in Lang::ALL {
            let mut h = harness(Vec2::new(1440.0, 900.0), lang);
            app(&mut h).open_sample();
            h.run_steps(4);
            let mut cfg = DriveConfig::open(app(&mut h));
            cfg.state.plan.rear = Rear::Cassette;
            assert!(!cfg.set_teeth(false, "11 / 11 / 13"), "{lang:?}: adjacent duplicate cogs");
            assert!(!cfg.set_teeth(false, "11 / 13 / 11"), "{lang:?}: non-adjacent duplicate cogs");
            assert!(!cfg.set_teeth(true, "50 / 50"), "{lang:?}: duplicate rings");
            let cog_msg = cfg.teeth_refusal(lang, 5, "11 / 11 / 13");
            let ring_msg = cfg.teeth_refusal(lang, 4, "50 / 50");
            assert!(cog_msg.contains(lang.t("driveConfig.cogTeeth")), "{lang:?}: {cog_msg:?}");
            assert!(ring_msg.contains(lang.t("driveConfig.ringTeeth")), "{lang:?}: {ring_msg:?}");
            cfg.state.plan.front = Front::TwoSpeed;
            cfg.state.plan.line = Line::Chain;
            let msg = cfg.teeth_refusal(lang, 4, "34 / 46");
            assert_eq!(msg, lang.f("driveConfig.mix.oneRing", &[("max", "1")]), "{lang:?}: {msg:?}");
            assert!(!msg.contains("1 chainrings"), "{lang:?}: {msg:?}");
        }
    }

    /// The name in the sentence is the name on the box, for one sprocket and for many.
    #[test]
    fn a_repeated_count_names_the_box_as_it_is_named() {
        use bikecraft_core::drive_config::{Front, Rear};
        for lang in Lang::ALL {
            for (front, rear, typed) in [
                (Front::Rings, Rear::Cog, "18 / 18"),
                (Front::Rings, Rear::Cassette, "11 / 13 / 11"),
                (Front::Gearbox, Rear::Cog, "18 / 18"),
                (Front::Gearbox, Rear::Cog, "front 30 / 30"),
                (Front::Rings, Rear::Cassette, "front 50 / 50"),
            ] {
                let (rings, typed) = typed.strip_prefix("front ").map_or((false, typed), |t| (true, t));
                let at = format!("{lang:?} {front:?} {rear:?} {typed}");
                let mut h = harness(Vec2::new(1440.0, 900.0), lang);
                app(&mut h).open_sample();
                h.run_steps(4);
                open(&mut h, crate::app::DRIVE_CONFIG);
                let drive = app(&mut h).panel_mut().unwrap().drive.as_mut().unwrap();
                drive.set_front(front);
                drive.set_rear(rear);
                // A catalogue part fixes its own counts: these are typed by hand.
                drive.state.crankset.clear();
                drive.state.cassette.clear();
                h.run_steps(6);
                let drive = app(&mut h).panel().unwrap().drive.as_ref().unwrap();
                let shown = drive.teeth_shown(rings);
                let node = h
                    .query_all_by(|n| n.role() == Role::TextInput && n.value().as_deref() == Some(shown.as_str()))
                    .next()
                    .unwrap_or_else(|| panic!("{at}: no box holding {shown}"));
                let name = node.accesskit_node().label().unwrap_or_default();
                node.focus();
                h.run_steps(2);
                h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
                h.event(Event::Text(typed.into()));
                h.run_steps(2);
                let ctx = h.ctx.clone();
                assert!(!super::super::configurator::apply(app(&mut h), &ctx), "{at}: applied");
                let said = app(&mut h).panel().unwrap().drive.as_ref().unwrap().error.clone().unwrap_or_default();
                assert_eq!(said, lang.f("driveConfig.mix.duplicateTeeth", &[("field", &name)]), "{at}");
            }
        }
    }

    /// A choice that refills or changes the draft takes the refusal away, whether or
    /// not the refusal names a box.
    #[test]
    fn a_choice_takes_a_configura_refusal_away() {
        use super::super::configurator::DriveConfig;
        let hg = bikecraft_core::drive_config::freehub_bodies().into_iter().find(|(_, name)| name.contains("HG")).unwrap().0;
        type Choose<'a> = &'a dyn Fn(&mut DriveConfig);
        let choices: [(&str, Choose); 3] = [
            ("freehub", &|d| d.pick("freehub", hg)),
            ("speeds", &|d| d.set_speeds(if d.state.speeds == 11 { 12 } else { 11 })),
            ("line", &|d| d.set_line(bikecraft_core::drive_config::Line::Belt)),
        ];
        for (at, choose) in choices {
            let mut h = harness(Vec2::new(1440.0, 900.0), Lang::It);
            open(&mut h, crate::app::DRIVE_CONFIG);
            h.run_steps(4);
            let held = app(&mut h).panel().unwrap().drive.as_ref().unwrap().teeth_shown(true);
            h.query_all_by(|n| n.role() == Role::TextInput && n.value().as_deref() == Some(held.as_str())).next().expect("rings").focus();
            h.run_steps(2);
            h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
            h.event(Event::Text("50 / 50".into()));
            h.run_steps(2);
            assert!(!app(&mut h).apply_drive(), "{at}");
            h.run_steps(8);
            let drive = app(&mut h).panel_mut().unwrap().drive.as_mut().unwrap();
            assert!(drive.error.is_some(), "{at}");
            let before = drive.state.clone();
            choose(drive);
            assert_ne!(drive.state, before, "{at}: nothing chosen");
            h.run_steps(8);
            assert_eq!(app(&mut h).panel().unwrap().drive.as_ref().unwrap().error, None, "{at}");
            assert_eq!(app(&mut h).announcements.heard(), "", "{at}: still said");
        }
    }

    /// Configura gives no green verdict while a typed value is refused, and an alert
    /// that a valid Apply answered is not left behind.
    #[test]
    fn a_refused_count_has_no_green_verdict_and_its_alert_goes_when_answered() {
        let lang = Lang::It;
        let mut h = harness(Vec2::new(1440.0, 900.0), lang);
        open(&mut h, crate::app::DRIVE_CONFIG);
        h.run_steps(4);
        let verdict = lang.t("driveConfig.fitsVerdict");
        let shown = |h: &egui_kittest::Harness<'static, State>| h.query_all_by(|n| n.value().as_deref() == Some(verdict)).count();
        assert_eq!(shown(&h), 1, "no verdict to start with");
        let held = app(&mut h).panel().unwrap().drive.as_ref().unwrap().teeth_shown(true);
        let type_rings = |h: &mut egui_kittest::Harness<'static, State>, held: &str, text: &str| {
            h.query_all_by(|n| n.role() == Role::TextInput && n.value().as_deref() == Some(held)).next().expect("rings").focus();
            h.run_steps(2);
            h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
            h.event(Event::Text(text.into()));
            h.run_steps(2);
        };
        type_rings(&mut h, &held, "50 / 50");
        assert!(!app(&mut h).apply_drive());
        h.run_steps(8);
        assert_eq!(shown(&h), 0, "green verdict beside the refusal");
        assert!(!app(&mut h).announcements.heard().is_empty(), "not said");
        type_rings(&mut h, "50 / 50", &held);
        assert!(app(&mut h).apply_drive(), "{:?}", app(&mut h).panel().unwrap().drive.as_ref().unwrap().error);
        h.run_steps(8);
        assert_eq!(app(&mut h).announcements.heard(), "");
    }
}
