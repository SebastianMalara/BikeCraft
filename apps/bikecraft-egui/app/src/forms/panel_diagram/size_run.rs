//! Size run inputs and their lettered guides, loaded with the shared diagrams.
use crate::forms::diagram::{self, Slot, Spec};
use egui::{Id, Ui};

use super::{input, json, numeric_field, projects, text, vec2, BikeCraftApp, Editor, Lang, Rect, Value};
use crate::export_job;
use bikecraft_core::size_run::{self, active};
use bikecraft_sheet_pdf::job::Job;
use bikecraft_ui_kit::widgets;

const STEP_FIELDS: [[&str; 3]; 2] = [["down_stack", "down_reach", "down_seat"], ["up_stack", "up_reach", "up_seat"]];

fn parse_step(text: &str) -> Option<f64> {
    crate::forms::parse(crate::settings::Units::Millimetres, crate::forms::Unit::Plain, &text.replace('−', "-"))
}

fn invalid_steps(state: &Editor) -> bool {
    ["smaller", "larger"].iter().zip(&state.manual).any(|(count, row)| {
        state.rules[*count].as_i64().is_some_and(|n| n > 0)
            && row.iter().flatten().any(|text| !text.trim().is_empty() && parse_step(text).is_none())
    })
}

fn setup(state: &mut Editor, ui: &mut Ui, l: Lang, options: &usvg::Options<'_>) {
    let r = &mut state.rules;
    let mut invalid_step = None;
    ui.horizontal_wrapped(|ui| {
        let invalid = state.invalid_label && state.edited_label == 0;
        if text(ui, l.t("run.sizeRun.base"), 0, &mut r["base"], invalid) {
            state.edited_label = 0;
            state.suggested_base = false;
        }
        if state.suggested_base && r["base"] == "M" {
            ui.label(l.t("run.sizeRun.suggested"));
        }
    });
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(l.t("run.sizeRun.catalogue"));
        let current = state.sources.iter().find(|s| r["source"] == s.0).map_or("—", |s| s.1.as_str());
        let combo = egui::ComboBox::from_id_salt("size-source").selected_text(current);
        widgets::drop_down(ui, combo, None, &mut |ui, _| {
            let none = ui.add(egui::Button::selectable(r["source"].is_null(), "—").min_size(vec2(24., 24.)));
            widgets::list_row(&none, r["source"].is_null());
            if none.clicked() {
                r["source"] = Value::Null;
            }
            for (id, name) in &state.sources {
                let row = ui.selectable_label(r["source"] == *id, name);
                widgets::list_row(&row, r["source"] == *id);
                if row.clicked() {
                    r["source"] = json!(id);
                }
            }
        })
        .response
        .labelled_by(label.id);
    });
    let mut steps = r["source"].as_str().and_then(projects::size_steps).map(|s| s.2).unwrap_or_default();
    // L→M uses the upper catalogue step. S→M uses the lower one.
    let base = r["base"].as_str().unwrap_or_default().trim_start_matches('X');
    if base == "L" {
        steps[0] = steps[1]
    } else if base == "S" {
        steps[1] = steps[0]
    }
    let mut fields = Vec::new();
    for (i, (key, count, title)) in
        [("down", "smaller", "run.sizeRun.smaller"), ("up", "larger", "run.sizeRun.larger")].into_iter().enumerate()
    {
        ui.push_id(key, |ui| {
            let draft = &mut state.manual[i];
            if draft.is_none() {
                *draft = serde_json::from_value::<[f64; 3]>(r[key].clone()).ok().map(|steps| steps.map(|n| n.to_string()));
            }
            let has_source = r["source"].is_string();
            let mut n = r[count].as_i64().unwrap_or(2);
            ui.horizontal_wrapped(|ui| {
                let heading = ui.strong(l.t(title));
                let count_label = ui.label(l.t("run.sizeRun.count"));
                let count_field = ui.add(egui::DragValue::new(&mut n).range(0..=12)).labelled_by(heading.id).labelled_by(count_label.id);
                if numeric_field(count_field).changed() {
                    r[count] = json!(n);
                }
                if n == 0 {
                    ui.label(l.t("run.sizeRun.unused"));
                }
                if draft.is_some() {
                    ui.label(l.t("run.sizeRun.manual"));
                    if ui.button(l.t("run.sizeRun.reset")).clicked() {
                        *draft = None;
                        r[key] = Value::Null;
                    }
                } else if has_source {
                    ui.label(l.t("run.sizeRun.inherited"));
                }
            });
            let mut values =
                draft.clone().unwrap_or_else(|| if has_source { steps[i].map(|n| l.number(n, 2)) } else { Default::default() });
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                let names = ["Stack", "Reach", l.t("run.sizeRun.seat")];
                let labels: [_; 3] = std::array::from_fn(|j| format!("{} {}", char::from(b'A' + (i * 3 + j) as u8), names[j]));
                let font = egui::TextStyle::Body.resolve(ui.style());
                let widths = labels.each_ref().map(|label| {
                    let galley = ui.painter().layout_no_wrap(label.clone(), font.clone(), ui.visuals().text_color());
                    galley.size().x.max(72.).min(ui.max_rect().width())
                });
                // The scroll bar must not wrap a row that fits without it: the gaps make up for its width.
                // A step that still does not fit beside the others goes to the next row.
                let gap = ui.spacing().item_spacing.x;
                ui.spacing_mut().item_spacing.x = ((ui.max_rect().width() - widths.iter().sum::<f32>()) / 2.).floor().clamp(2., gap);
                let height = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y + ui.spacing().interact_size.y;
                for (j, ((name, label), field)) in names.into_iter().zip(labels).zip(STEP_FIELDS[i]).enumerate() {
                    let size = vec2(widths[j], height);
                    ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
                        let label = ui.label(label);
                        ui.spacing_mut().item_spacing.x = gap;
                        let input = ui
                            .horizontal(|ui| {
                                let value = &mut values[j];
                                let malformed = |text: &str| !text.trim().is_empty() && parse_step(text).is_none();
                                let invalid = malformed(value);
                                let mut edit = egui::TextEdit::singleline(value).desired_width(40.).hint_text("—");
                                if invalid {
                                    edit = edit.text_color(bikecraft_ui_kit::theme::tokens(ui.ctx()).error);
                                }
                                let edit = ui.add_sized(vec2(44., 24.), edit).labelled_by(label.id);
                                if invalid {
                                    ui.ctx().accesskit_node_builder(edit.id, |node| {
                                        node.set_invalid(egui::accesskit::Invalid::True);
                                        node.set_description(l.t("run.sizeRun.number"));
                                    });
                                }
                                if parse_step(value).is_none() {
                                    invalid_step.get_or_insert(edit.id);
                                }
                                edit.labelled_by(ui.label("mm").id)
                            })
                            .inner;
                        changed |= input.changed();
                        fields.push((field, name, input.id));
                    });
                }
            });
            if changed {
                r[key] = match values.each_ref().map(|text| parse_step(text)) {
                    [Some(stack), Some(reach), Some(seat)] => json!([stack, reach, seat]),
                    _ => Value::Null,
                };
                *draft = Some(values);
            }
        });
    }
    let hint = ui.label(l.t("run.sizeRun.stepHint"));
    for &(_, _, id) in &fields {
        describe(ui, id, hint.id);
    }
    if std::mem::take(&mut state.recover) {
        let target = if r["base"].as_str().is_none_or(|value| value.trim().is_empty()) {
            Some(Id::unique(("size-label", 0_i64)))
        } else {
            invalid_step.or_else(|| fields.first().map(|(_, _, id)| *id))
        };
        if let Some(target) = target {
            if let Some(field) = ui.ctx().read_response(target) {
                field.scroll_to_me(Some(egui::Align::Center));
            }
            ui.data_mut(|d| d.insert_temp(Id::NULL.with("size-run-focus"), Some(target)));
            ui.ctx().request_repaint();
        }
    }
    guide(ui, options, l, "size_run", &fields);
    egui::CollapsingHeader::new(l.t("run.angleLimits")).wrap_mode(egui::TextWrapMode::Wrap).show(ui, |ui| {
        let fields = ui
            .horizontal_wrapped(|ui| {
                [("head_angle_limit", "run.ha", 'A'), ("seat_angle_limit", "run.sa", 'B')].map(|(key, name, letter)| {
                    let name = l.t(name);
                    (key, name, input(ui, l, &format!("{letter} {name}"), &mut r[key], 0.).id)
                })
            })
            .inner;
        guide(ui, options, l, "size_run_angles", &fields);
    });
    egui::CollapsingHeader::new(l.t("run.targets")).wrap_mode(egui::TextWrapMode::Wrap).show(ui, |ui| {
        let fields = ui
            .horizontal_wrapped(|ui| {
                [("height", "run.height", 1756., 'A'), ("height_step", "run.interval", 50., 'B'), ("clearance", "run.room", 50., 'C')].map(
                    |(key, name, initial, letter)| {
                        let name = l.t(name);
                        (key, name, input(ui, l, &format!("{letter} {name}"), &mut r[key], initial).id)
                    },
                )
            })
            .inner;
        guide(ui, options, l, "size_run_targets", &fields);
        ui.horizontal_wrapped(|ui| {
            for (group, name) in [
                (Value::Null, "—"),
                (json!("male"), l.t("riderProfile.prefill.groupMale")),
                (json!("female"), l.t("riderProfile.prefill.groupFemale")),
            ] {
                if ui.add(egui::Button::selectable(r["group"] == group, name).min_size(vec2(24., 24.))).clicked() {
                    r["group"] = group;
                }
            }
        });
    });
}

/// The first rule number outside what the engine takes, named as its box is.
fn rule_sentence(lang: Lang, rules: &Value) -> Option<String> {
    [
        ("height", "run.height", true, " mm"),
        ("height_step", "run.interval", true, " mm"),
        ("clearance", "run.room", false, " mm"),
        ("head_angle_limit", "run.ha", false, "°"),
        ("seat_angle_limit", "run.sa", false, "°"),
    ]
    .into_iter()
    .find(|&(key, _, positive, _)| rules[key].as_f64().is_some_and(|n| n < 0. || positive && n == 0.))
    .map(|(_, name, positive, unit)| {
        let limit = format!("0{unit}");
        let id = if positive { "diagram.refusal.above" } else { "diagram.refusal.atLeast" };
        lang.f(id, &[("field", lang.t(name)), ("limit", &limit), ("min", &limit)])
    })
}

fn describe(ui: &Ui, field: Id, caption: Id) {
    if ui.ctx().has_accesskit_node(field) && ui.ctx().has_accesskit_node(caption) {
        ui.ctx().accesskit_node_builder(field, |n| n.push_described_by(caption.accesskit_id()));
    }
}

#[inline(never)]
pub(crate) fn guide(ui: &mut Ui, options: &usvg::Options<'_>, l: Lang, id: &str, fields: &[(&str, &str, Id)]) {
    if fields.is_empty() {
        return;
    }
    let slots: Vec<_> = fields
        .iter()
        .enumerate()
        .map(|(index, &(key, name, field))| {
            let response = ui.ctx().read_response(field);
            Slot {
                letter: if id == "size_run_contacts" { super::inspectors::contact_letter(key) } else { char::from(b'A' + index as u8) },
                name,
                key,
                field,
                framed: true,
                enabled: ui.is_enabled(),
                focused: false,
                hovered: response.is_some_and(|r| r.contains_pointer()),
            }
        })
        .collect();
    let spec = Spec {
        id,
        height: 164.,
        aspect: 0.53,
        min_height: None,
        room: 280.,
        chips: false,
        badges_below: false,
        frame: false,
        context: None,
        tube_ends: None,
        open: true,
        state: "",
    };
    // Beside the fields there is room for one guide: the one of the field in use, else the first.
    if widgets::drawing_column(ui).is_some() {
        let key = Id::NULL.with("size-run-guide");
        let frame = ui.ctx().cumulative_frame_nr();
        let (mut active, seen) = ui.data(|d| d.get_temp::<(Id, u64)>(key)).unwrap_or((Id::NULL, 0));
        if slots.iter().any(|slot| ui.memory(|m| m.has_focus(slot.field))) || id == "size_run" && seen + 1 < frame {
            active = Id::NULL.with(id);
        }
        if active != Id::NULL.with(id) {
            return;
        }
        ui.data_mut(|d| d.insert_temp(key, (active, frame)));
    }
    let mut shown = None;
    widgets::beside_fields(ui, &mut |ui| shown = Some(diagram::show(ui, options, l, &spec, &slots)));
    let Some(shown) = shown else { return };
    if let Some(i) = shown.clicked {
        // The badge click is also an outside click on the input. Focus after that event.
        ui.data_mut(|data| data.insert_temp(Id::NULL.with("size-run-focus"), Some(slots[i].field)));
        ui.ctx().request_repaint();
        if let Some(response) = ui.ctx().read_response(slots[i].field) {
            response.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
        }
    }
    if let Some(i) = shown.lit {
        describe(ui, slots[i].field, shown.caption);
    }
    if let Some((i, caption)) = shown.focused_caption {
        describe(ui, slots[i].field, caption);
    }
}

#[inline(never)]
pub(crate) fn window(app: &mut BikeCraftApp, body: &mut Ui, ui: &mut Ui, (foot, row, recovery): (Rect, Rect, Option<Rect>), inset: f32) {
    let lang = app.lang();
    let state = app.panel_mut().unwrap().sizes.take();
    if let Some(field) =
        body.data_mut(|data| data.remove_temp::<Option<Id>>(Id::NULL.with("size-run-focus"))).flatten().filter(|_| state.is_some())
    {
        body.memory_mut(|mem| mem.request_focus(field));
    }
    let mut state = state.or_else(|| app.doc_mut().paused_run.take()).unwrap_or_else(|| Box::new(Editor::open(app)));
    if std::mem::take(&mut state.confirm_requested) {
        if state.reply["can_apply"] == true && !state.missing_steps() && !state.invalid_label && !state.selected().is_empty() {
            state.apply = true;
        } else {
            state.recover = true;
        }
    }
    let applying = state.apply;
    let next = state.update(app, body);
    let mut notice_rect = None;
    if invalid_steps(&state) {
        let font = bikecraft_ui_kit::theme::font(bikecraft_ui_kit::theme::size::FONT_SMALL);
        let galley = ui.painter().layout(lang.t("run.sizeRun.number").into(), font, app.tokens.error, foot.width() - 24.);
        let bottom = body.max_rect().bottom();
        let top = bottom - galley.size().y;
        notice_rect = Some(Rect::from_min_max(egui::pos2(foot.left() + 12., top), egui::pos2(foot.right() - 12., bottom)));
        let mut clip = body.clip_rect();
        clip.max.y = top - 4.;
        body.set_clip_rect(clip);
        body.set_max_height(clip.height().max(0.));
    }

    let mut inspect_now = false;
    let opened = app.panel().unwrap().opened;
    let width = crate::form_ui::drawing_width(body);
    let scroll = egui::ScrollArea::vertical()
        .id_salt(("size-run", opened))
        .auto_shrink([false, false])
        .min_scrolled_height(0.0)
        .animated(false)
        .show(body, |ui| {
            ui.set_max_width(width);
            ui.spacing_mut().interact_size = vec2(24., 24.);
            if state.apply {
                ui.disable();
            }
            setup(&mut state, ui, lang, app.engine.svg_options());
            let fresh = state.key == state.request_key(app);
            let bad_step = invalid_steps(&state);
            let error = !state.error.is_empty() || state.invalid_label;
            let rule = rule_sentence(lang, &state.rules);
            let message = if bad_step {
                lang.t("run.sizeRun.number")
            } else if state.missing_steps() || state.rules["base"].as_str().is_none_or(|s| s.trim().is_empty()) {
                lang.t("run.sizeRun.complete")
            } else if state.selected().is_empty() {
                lang.t("run.sizeRun.select")
            } else if !fresh {
                lang.t("run.loading")
            } else if error {
                if state.invalid_label {
                    lang.t("run.invalidLabel")
                } else {
                    rule.as_deref().unwrap_or(&state.error)
                }
            } else if state.reply["can_apply"] == false {
                lang.t("run.sizeRun.failed")
            } else if state.selected().iter().all(|n| {
                let key = if *n < 0 { "down" } else { "up" };
                state.rules[key].as_array().is_some_and(|v| v.iter().all(|x| x.as_f64() == Some(0.)))
            }) {
                lang.t("run.sizeRun.coincident")
            } else {
                ""
            };
            let notice = ui.make_persistent_id("size-run-notice");
            if !ui.data(|d| d.get_temp::<String>(notice)).is_some_and(|previous| previous == message) {
                ui.data_mut(|d| d.insert_temp(notice, message.to_owned()));
                if bad_step || error && fresh {
                    app.announcements.alert(message);
                } else if !message.is_empty() {
                    app.announcements.status(message);
                }
            }
            if !bad_step && !message.is_empty() {
                ui.colored_label(if error && fresh { app.tokens.error } else { app.tokens.text }, message);
            }
            if let Some(document) = state.oversized.as_ref().filter(|_| state.key == state.request_key(app)) {
                let download = ui.button(lang.t("run.download"));
                if applying {
                    download.scroll_to_me(Some(egui::Align::Center));
                }
                if download.clicked() {
                    let job = Job::FamilyRecovery { document: document.clone(), limit: bikecraft_host::project::MAX_PROJECT_BYTES };
                    if let Err(e) = export_job::save(app, export_job::Export::encode("family.zip", job), None) {
                        app.toast(e, true)
                    }
                }
            }
            state.comparison(ui, lang, app.engine.svg_options());
            inspect_now = state.panel_diagram_inspect_action(app, ui);
            if let Some(focused) = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)) {
                let rect = focused.rect;
                let clip = ui.clip_rect();
                if focused.gained_focus()
                    && focused.layer_id == ui.layer_id()
                    && rect.intersects(ui.min_rect())
                    && (rect.top() < clip.top() || rect.bottom() > clip.bottom())
                {
                    focused.scroll_to_me(Some(egui::Align::Center));
                }
            }
        });
    state.pending = !state.excluded.is_empty() || state.rules != state.baseline || invalid_steps(&state);
    let reserved = notice_rect.map_or(0., |r| r.height() + 4.);
    crate::form_ui::remember_height(app, ui.ctx(), scroll.content_size.y + inset + reserved, None);
    let reason = notice_rect.map(|r| {
        ui.put(
            r,
            egui::Label::new(
                egui::RichText::new(lang.t("run.sizeRun.number")).size(bikecraft_ui_kit::theme::size::FONT_SMALL).color(app.tokens.error),
            )
            .wrap(),
        )
        .id
    });
    let mut footer = crate::form_ui::footer_row(ui, row, foot.height() > bikecraft_ui_kit::panels::FOOTER_HEIGHT);
    if widgets::button(&mut footer, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
        app.close_panel();
        return;
    }
    if let Some(next) = next {
        let link = state.destination.take();
        let next = if link.is_some() { size_run::activate(&next, state.inspect) } else { Ok(next) };
        match next {
            Ok(doc) => {
                app.finish_size_run(doc);
                if let Some(link) = link {
                    link.open(app, ui.ctx(), &state.rules["rows"][state.inspect.to_string()]["fit"]);
                }
                return;
            }
            Err(e) => {
                state.apply = false;
                state.apply_revision = None;
                state.key = state.request_key(app);
                let message = app.engine.refused(e);
                state.error = crate::forms::localize_refusal(app, &app.engine.failure(message)).1;
            }
        }
    }

    let fresh = state.key == state.request_key(app);
    if !fresh {
        ui.ctx().request_repaint();
    }
    let count = state.selected().len();
    let enabled = count > 0 && fresh && !state.apply && !state.invalid_label && state.error.is_empty() && state.reply["can_apply"] == true;
    let label = create_label(lang, count);
    if state.create_label != label {
        state.create_label = label;
        ui.ctx().request_repaint();
    }
    if inspect_now {
        if let Some(parked) = state.use_saved_member(app, ui.ctx()) {
            if parked {
                return;
            }
            state.apply = true;
        }
    } else {
        let button = widgets::button(&mut footer, &state.create_label, widgets::Kind::Primary, enabled);
        if let Some(reason) = reason {
            describe(ui, button.id, reason);
        }
        if button.clicked() {
            state.destination = None;
            state.apply = true;
        }
    }
    if state.apply {
        state.apply_revision.get_or_insert_with(|| app.doc().history.revision().to_owned());
        ui.ctx().request_repaint();
    }
    crate::form_ui::pending_stay(app, &mut footer, recovery);
    app.panel_mut().unwrap().sizes = Some(state);
}

fn create_label(l: Lang, count: usize) -> String {
    if count == 1 {
        l.t("run.one").to_owned()
    } else {
        l.f("run.create", &[("n", &count.to_string())])
    }
}

impl Editor {
    fn panel_diagram_inspect_action(&mut self, app: &BikeCraftApp, ui: &mut Ui) -> bool {
        let Some(link) = &self.destination else { return false };
        let l = app.lang();
        let title = link.label(l);
        let doc = &app.doc().document;
        let fresh = self.key == self.request_key(app);
        let (label, allowed) = if let Some(member) = self.saved_member(doc) {
            let name = member["label"].as_str().unwrap_or_default();
            if active(doc).is_some_and(|m| m["id"] != self.inspect) {
                (l.f("run.sizeRun.switch", &[("size", name), ("tool", &title)]), true)
            } else {
                (format!("{} · {name} → {title}", l.t("run.pause")), true)
            }
        } else if self.current_base(doc) {
            let name = self.rules["base"].as_str().unwrap_or_default();
            (format!("{} · {name} → {title}", l.t("run.pause")), true)
        } else {
            let name = self.reply["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|r| r["id"] == self.inspect)
                .and_then(|r| r["label"].as_str())
                .unwrap_or_default();
            let allowed = (self.inspect == 0 || self.selected().contains(&self.inspect))
                && self.reply["can_apply"] == true
                && !self.selected().is_empty()
                && self.error.is_empty()
                && !self.invalid_label;
            if !allowed {
                ui.label(l.t("run.sizeRun.inspectUnavailable"));
            }
            (format!("{} → {name} · {title}", create_label(l, self.selected().len())), allowed)
        };
        let clicked = ui.add_enabled(fresh && allowed, egui::Button::new(label).wrap()).clicked();
        if ui.button(l.t("run.sizeRun.clearLink")).clicked() {
            self.destination = None;
        }
        clicked
    }
}
