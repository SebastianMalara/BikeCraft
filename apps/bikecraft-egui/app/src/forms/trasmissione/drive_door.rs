//! Guard the drivetrain configurator and the gear table until the shared web module is ready.
use super::configurator::{self, DriveConfig};
use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{self, Status};
use crate::forms::{Ctx, Form};

#[inline(never)]
pub(crate) fn open(app: &BikeCraftApp) -> DriveConfig {
    debug_assert!(deferred::module_here());
    DriveConfig::open(app)
}

#[inline(never)]
pub(crate) fn apply(app: &mut BikeCraftApp, ctx: &egui::Context) -> bool {
    deferred::module_here() && configurator::apply(app, ctx)
}

#[inline(never)]
pub(crate) fn pending(config: &DriveConfig) -> bool {
    deferred::module_here() && config.has_edits()
}

#[inline(never)]
pub(crate) fn window(app: &mut BikeCraftApp, ui: &mut egui::Ui, title: &str, icon: &str) {
    let status = deferred::module_status();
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
    use crate::{i18n::Lang, settings::Settings};
    use egui::accesskit::Role;
    use egui::{Event, Id, Modifiers, Pos2, Rect, Vec2};
    use egui_kittest::kittest::Queryable as _;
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
        if h.query_all_by_label(close).any(|n| n.rect().top() > rect.top()) {
            rect.max.y -= 54.0;
        }
        rect.max.y -= 6.0;
        rect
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
        }
    }

    /// Opened from the end of the short table, the drawing comes into view; a letter leads to
    /// its field, which is in view and lit.
    #[test]
    fn a_letter_leads_to_its_field_on_a_phone_on_its_side() {
        for (cmd, fields) in [
            ("gear_table", &[('A', "cadence_rpm"), ('B', "ratio"), ('C', "rollout"), ('D', "speed")][..]),
            ("chain", &[('A', "chain_pitch_mm"), ('B', "extra_pairs")][..]),
        ] {
            for ((letter, key), texts) in fields.iter().flat_map(|f| [Status::Loading, Status::Ready].map(|t| (f, t))) {
                let mut h = harness(Vec2::new(844.0, 390.0), Lang::It);
                open(&mut h, cmd);
                let show = app(&mut h).lang().t("diagram.show").to_string();
                h.get_by_label(&show).scroll_to_me();
                h.run_steps(8);
                // The first drawing of a session waits for its texts; later ones are there at once.
                deferred::TEXTS.set(texts);
                h.get_by_label(&show).click();
                h.run_steps(4);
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
                if cmd == "gear_table" {
                    let body = body(&mut h);
                    assert!(body.contains_rect(at), "{cmd} {letter}: the opened drawing shows, {at:?} in {body:?}");
                }
                h.run_steps(10);
                assert!(h.ctx.memory(|m| m.has_focus(field(key))), "{cmd} {letter}");
                assert!(seen(&h, field(key)).1, "{cmd} {letter}: {:?}", seen(&h, field(key)));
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
}
