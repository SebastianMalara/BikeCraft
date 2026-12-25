//! Exercise the real Studio surface through AccessKit, including its web input path.
use bikecraft_egui::{i18n::Lang, settings::Settings, store::Memory, templates, BikeCraftApp};
use egui::accesskit::{Invalid, Live, Role};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};

type Studio = Harness<'static, Option<BikeCraftApp>>;

fn studio(lang: Lang) -> Studio {
    let mut h = Harness::builder().with_size(egui::vec2(1650., 962.)).build_ui_state(
        move |ui, app: &mut Option<BikeCraftApp>| {
            let app = app.get_or_insert_with(|| {
                let mut app = BikeCraftApp::new(ui.ctx(), Settings { lang, ..Default::default() }, false);
                app.store = Box::new(Memory::default());
                app.open_sample();
                app
            });
            app.ui(ui);
        },
        None,
    );
    settle(&mut h);
    h
}

fn app(h: &mut Studio) -> &mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn settle(h: &mut Studio) {
    for _ in 0..4 {
        h.step();
    }
}

fn named_controls(h: &Studio) {
    let nodes: Vec<_> = h.root().children_recursive().map(|n| n.accesskit_node()).collect();
    for n in &nodes {
        if matches!(n.role(), Role::Button | Role::TextInput | Role::ComboBox | Role::CheckBox | Role::Tab | Role::RadioButton) {
            assert!(n.label().is_some_and(|s| !s.trim().is_empty()), "unnamed {:?} at {:?}", n.role(), n.data().bounds());
        }
        if n.role() == Role::Heading {
            assert!(n.bounding_box().is_some(), "unpositioned heading {:?}", n.label());
        }
        for id in n.data().labelled_by().iter().chain(n.data().described_by()) {
            assert!(nodes.iter().any(|other| other.locate().0 == *id), "missing reference {id:?}");
        }
    }
}

#[test]
fn templates_and_notifications() {
    for lang in [Lang::En, Lang::It] {
        let mut h = studio(lang);
        let polite = h.get_by_role(Role::Status).accesskit_node();
        assert_eq!(polite.live(), Live::Polite);
        let status_id = polite.id();
        assert_eq!(h.get_by_role(Role::Alert).accesskit_node().live(), Live::Assertive);
        app(&mut h).open_templates();
        settle(&mut h);
        named_controls(&h);
        assert!(h.get_by_role_and_label(Role::Dialog, lang.t("template.title")).accesskit_node().is_modal());
        let kind = h.get_by_role_and_label(Role::ComboBox, lang.t("template.kind"));
        assert_eq!(kind.accesskit_node().data().is_expanded(), Some(false));
        kind.click_accesskit();
        settle(&mut h);
        h.get_by_role_and_label(Role::ListBoxOption, lang.t("template.kind.geometry")).click_accesskit();
        settle(&mut h);
        let kind = h.get_by_role_and_label(Role::ComboBox, lang.t("template.kind"));
        assert_eq!(kind.accesskit_node().data().is_expanded(), Some(false));
        assert!(kind.is_focused());
        assert!(h.get_by_role_and_label(Role::Button, lang.t("template.apply")).accesskit_node().is_disabled());
        app(&mut h).template_file("bad.json".into(), vec![]);
        settle(&mut h);
        let first = h.get_by_role(Role::Alert).accesskit_node().label().unwrap();
        assert!(first.contains("bad.json"));
        app(&mut h).template_file("bad.json".into(), vec![]);
        settle(&mut h);
        assert_ne!(h.get_by_role(Role::Alert).accesskit_node().label().unwrap(), first);
        let a = app(&mut h);
        let source = a.engine.set_geometry(&a.doc().document, &[("reach", 411.)]).unwrap();
        let data = templates::extract(&a.engine, &source, "geometry").unwrap();
        a.template_file("geometry.json".into(), templates::file_bytes(&data));
        settle(&mut h);
        let loaded = lang.f("template_loaded", &[("file", "geometry.json")]);
        assert_eq!(h.get_by_role(Role::Status).accesskit_node().label().as_deref(), Some(loaded.as_str()));
        let apply = h.get_by_role_and_label(Role::Button, lang.t("template.apply"));
        assert!(!apply.accesskit_node().is_disabled());
        apply.click_accesskit();
        settle(&mut h);
        let status = h.get_by_role(Role::Status).accesskit_node();
        assert_eq!(status.id(), status_id);
        let shortcut = if bikecraft_egui::app::mac(&h.ctx) { "Command+Z" } else { "Ctrl+Z" };
        assert!(status.label().unwrap().contains(shortcut));
        h.get_by_role_and_label(Role::Button, lang.t("undo")).focus();
        settle(&mut h);
        let start = app(&mut h).toasts.last().unwrap().at;
        assert!(h.get_by_role_and_label(Role::Button, lang.t("undo")).is_focused());
        h.get_by_role_and_label(Role::TextInput, lang.t("search")).focus();
        settle(&mut h);
        assert!(app(&mut h).toasts.last().unwrap().at > start, "focus paused the timer");
        let start = app(&mut h).toasts.last().unwrap().at;
        h.get_by_role_and_label(Role::Button, lang.t("undo")).hover();
        settle(&mut h);
        h.event(egui::Event::PointerGone);
        settle(&mut h);
        assert!(app(&mut h).toasts.last().unwrap().at > start, "hover paused the timer");
        let close = h.query_all_by_role_and_label(Role::Button, lang.t("common.close")).next().unwrap();
        close.click_accesskit();
        settle(&mut h);
        assert!(app(&mut h).toasts.is_empty());
    }
}

#[test]
fn export_controls_and_validation() {
    for lang in [Lang::En, Lang::It] {
        let mut h = studio(lang);
        for cmd in ["export_pdf", "export_svg", "export_dxf", "export_png"] {
            app(&mut h).open_command(cmd);
            settle(&mut h);
            named_controls(&h);
            let check = h.get_by_role_and_label(Role::CheckBox, lang.t("export.standardInclude"));
            assert!(check.accesskit_node().toggled().is_some());
            if cmd == "export_pdf" {
                h.get_by_role_and_label(Role::Button, lang.t("sheet.downloadPdf"));
            }
        }
        h.get_by_role_and_label(Role::ComboBox, lang.t("export.scope"));
        let i = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "dpi").unwrap();
        app(&mut h).panel_mut().unwrap().draft[i] = "bad".into();
        settle(&mut h);
        let input = h.get_by_role_and_label(Role::TextInput, lang.t("sheet.dpi")).accesskit_node();
        assert_eq!(input.data().invalid(), Some(Invalid::True));
        assert!(input.description().is_some());
        h.get_by_role_and_label(Role::Button, lang.t("export.downloadImage")).click_accesskit();
        settle(&mut h);
        assert_eq!(h.get_by_role(Role::Alert).accesskit_node().label().as_deref(), Some(lang.t("sheet.dpiLimit")));
    }
}

#[test]
fn workshop_progress_and_cancel() {
    for lang in [Lang::En, Lang::It] {
        let mut h = studio(lang);
        app(&mut h).open_command("export_miter_pack");
        settle(&mut h);
        named_controls(&h);
        let download = lang.t("miter.pack.download");
        h.get_by_role_and_label(Role::Button, download).click_accesskit();
        h.step();
        h.step();
        assert!(h.query_all_by_role(Role::Group).any(|n| n.accesskit_node().is_busy()));
        assert!(!h.get_by_role(Role::Status).accesskit_node().label().unwrap().is_empty());
        h.get_by_role_and_label(Role::Button, &format!("{} — {download}", lang.t("miter.pack.cancel"))).click_accesskit();
        settle(&mut h);
        assert_eq!(h.get_by_role(Role::Status).accesskit_node().label().as_deref(), Some(lang.t("miter.pack.cancelled")));
        assert!(!h.query_all_by_role(Role::Group).any(|n| n.accesskit_node().is_busy()));
    }
}

#[test]
fn project_fields_and_workshop_table() {
    for lang in [Lang::En, Lang::It] {
        let mut h = studio(lang);
        app(&mut h).open_share(None);
        settle(&mut h);
        named_controls(&h);
        h.get_by_role_and_label(Role::TextInput, lang.t("share.importKey"));
        app(&mut h).close_share();
        app(&mut h).open_archive();
        settle(&mut h);
        named_controls(&h);
        for key in ["archive.note", "archive.searchLabel"] {
            h.get_by_role_and_label(Role::TextInput, lang.t(key));
        }
        app(&mut h).archive = None;
        app(&mut h).open_command("cut_list");
        settle(&mut h);
        for role in [Role::Table, Role::Row, Role::ColumnHeader, Role::Cell] {
            assert!(h.query_all_by_role(role).next().is_some(), "{role:?}");
        }
    }
}

#[test]
fn dimensions_focus_values_and_feedback() {
    for lang in [Lang::En, Lang::It] {
        let mut h = studio(lang);
        let geometry = h.get_by_role_and_label(Role::DisclosureTriangle, lang.t("geometry"));
        assert_eq!(geometry.accesskit_node().data().is_expanded(), Some(true));
        app(&mut h).open_command("primary");
        settle(&mut h);
        assert!(h.get_by_role_and_label(Role::Region, lang.t("cmd.primary")).is_focused());
        assert!(!h.ctx.text_edit_focused());
        for key in ["view", "geometry.reference.entry"] {
            h.get_by_role_and_label(Role::RadioGroup, lang.t(key));
        }
        let reach = lang.t("field.reach");
        assert!(!h.get_by_role_and_label(Role::TextInput, reach).is_focused());
        for text in ["abc", "", "NaN"] {
            app(&mut h).panel_mut().unwrap().draft[0] = text.into();
            settle(&mut h);
            let input = h.get_by_role_and_label(Role::TextInput, reach).accesskit_node();
            assert_eq!(input.data().invalid(), Some(Invalid::True));
            // Once Apply has refused, the reason on screen describes the field.
            if text == "abc" {
                assert_eq!(input.description().unwrap(), lang.f("field_invalid", &[("field", reach), ("text", text)]));
            } else {
                assert_eq!(input.description(), None);
                assert!(!input.data().described_by().is_empty());
            }
            assert!(!app(&mut h).apply_panel());
        }
        app(&mut h).panel_mut().unwrap().draft[0] = "411,5".into();
        assert!(app(&mut h).apply_panel());
        settle(&mut h);
        assert!(h.get_by_role_and_label(Role::TextInput, reach).accesskit_node().data().invalid().is_none());
        assert_eq!(h.get_by_role(Role::Status).accesskit_node().label().as_deref(), Some(lang.t("primary_applied")));
    }
}

#[test]
fn text_undo_starts_at_the_committed_value_and_then_reaches_document_history() {
    use egui::{Event, Key, Modifiers};

    let mut h = studio(Lang::En);
    app(&mut h).open_command("primary");
    settle(&mut h);
    let focus = |h: &mut Studio, key| {
        h.get_by_role_and_label(Role::TextInput, Lang::En.t(key)).focus();
        settle(h);
    };
    let type_value = |h: &mut Studio, value: &str| {
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.event(Event::Text(value.into()));
        settle(h);
    };
    focus(&mut h, "field.reach");
    type_value(&mut h, "411");
    h.key_press(Key::Enter);
    settle(&mut h);
    let committed = app(&mut h).reading_value("reach");

    focus(&mut h, "field.reach");
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text("430".into()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().draft[0].parse::<f64>().unwrap(), 411.);
    assert_eq!(app(&mut h).reading_value("reach"), committed);

    type_value(&mut h, "425");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().draft[0].parse::<f64>().unwrap(), 411.);
    assert_eq!(app(&mut h).reading_value("reach"), committed);

    app(&mut h).settings_open = true;
    settle(&mut h);
    focus(&mut h, "settings.search");
    app(&mut h).tx.send(bikecraft_egui::io::Msg::Command("undo".into())).unwrap();
    settle(&mut h);
    assert_eq!(app(&mut h).reading_value("reach"), committed);

    app(&mut h).settings_open = false;
    settle(&mut h);
    focus(&mut h, "field.stack");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().draft[0], "375.3");
}
