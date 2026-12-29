//! Size run inputs and their lettered guides, loaded with the shared diagrams.
use crate::forms::diagram::{self, Slot, Spec};
use egui::{Id, Ui};

use super::{fixed_row, input, json, measure, numeric_field, projects, say, text, unsaid, vec2, BikeCraftApp, Editor, Lang, Rect, Value};
use crate::export_job;
use bikecraft_core::size_run::{self, active};
use bikecraft_sheet_pdf::job::Job;
use bikecraft_ui_kit::widgets;

/// What a count box holds once emptied: a missing value, never a number.
const EMPTIED: f64 = -1e300;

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
    // One reason at a time: the window's refusal is said first, a step's once there is none.
    let unrefused = state.refused.is_none();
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
    state.boxes.push(("label/0".into(), Id::unique(("size-label", 0_i64))));
    say(ui, &state.under, &mut state.said_at, &state.boxes[state.boxes.len() - 1..]);
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(l.t("run.sizeRun.catalogue"));
        let name_of = |s: &(String, String)| crate::app::family_label(l, &s.0, &s.1);
        let current = state.sources.iter().find(|s| r["source"] == s.0).map_or_else(|| "—".to_owned(), name_of);
        let combo = egui::ComboBox::from_id_salt("size-source").selected_text(current);
        widgets::drop_down(ui, combo, None, &mut |ui, _| {
            let none = ui.add(egui::Button::selectable(r["source"].is_null(), "—").min_size(vec2(24., 24.)));
            widgets::list_row(&none, r["source"].is_null());
            if none.clicked() {
                r["source"] = Value::Null;
            }
            for source in &state.sources {
                let id = &source.0;
                let row = ui.selectable_label(r["source"] == *id, name_of(source));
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
            let mut n = match r.get(count) {
                Some(Value::Null) => EMPTIED,
                value => value.and_then(Value::as_f64).unwrap_or(2.),
            };
            let from = state.boxes.len();
            fixed_row(ui, Id::unique(("size-count", count)), |ui| {
                let heading = ui.strong(l.t(title));
                let count_label = ui.label(l.t("run.sizeRun.count"));
                let number = measure(l, &mut n)
                    .custom_formatter(move |v, digits| if v == EMPTIED { String::new() } else { l.number(v, *digits.end()) })
                    .custom_parser(|s| if s.trim().is_empty() { Some(EMPTIED) } else { parse_step(s) });
                let count_field = numeric_field(ui.add(number).labelled_by(heading.id).labelled_by(count_label.id));
                state.boxes.push((count.into(), count_field.id));
                if count_field.changed() {
                    // Dragging an emptied box starts from none.
                    if count_field.dragged() {
                        n = if n < EMPTIED / 2. { 0. } else { n.round() };
                    }
                    r[count] = if n < EMPTIED / 2. {
                        Value::Null
                    } else if n.fract() == 0. && n.abs() < 1e9 {
                        json!(n as i64)
                    } else {
                        json!(n)
                    };
                }
                if n == EMPTIED {
                    ui.ctx().accesskit_node_builder(count_field.id, |node| {
                        node.clear_numeric_value();
                        node.set_value("");
                    });
                }
                if n == 0. {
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
            say(ui, &state.under, &mut state.said_at, &state.boxes[from..]);
            let mut values =
                draft.clone().unwrap_or_else(|| if has_source { steps[i].map(|n| l.number(n, 2)) } else { Default::default() });
            let mut changed = false;
            fixed_row(ui, Id::unique(("size-steps", key)), |ui| {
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
                                if invalid && unrefused {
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
                        state.boxes.push((field.into(), input.id));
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
        let from = state.boxes.len();
        let fields = fixed_row(ui, Id::unique("size-angles"), |ui| {
            [("head_angle_limit", "run.ha", 'A'), ("seat_angle_limit", "run.sa", 'B')].map(|(key, name, letter)| {
                let name = l.t(name);
                let id = input(ui, l, &format!("{letter} {name}"), &mut r[key], 0.).id;
                state.boxes.push((key.into(), id));
                (key, name, id)
            })
        });
        say(ui, &state.under, &mut state.said_at, &state.boxes[from..]);
        guide(ui, options, l, "size_run_angles", &fields);
    });
    egui::CollapsingHeader::new(l.t("run.targets")).wrap_mode(egui::TextWrapMode::Wrap).show(ui, |ui| {
        let from = state.boxes.len();
        let fields = fixed_row(ui, Id::unique("size-targets"), |ui| {
            [("height", "run.height", 1756., 'A'), ("height_step", "run.interval", 50., 'B'), ("clearance", "run.room", 50., 'C')].map(
                |(key, name, initial, letter)| {
                    let name = l.t(name);
                    let id = input(ui, l, &format!("{letter} {name}"), &mut r[key], initial).id;
                    state.boxes.push((key.into(), id));
                    (key, name, id)
                },
            )
        });
        say(ui, &state.under, &mut state.said_at, &state.boxes[from..]);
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

/// Keeps the box being typed in where it is on screen, whatever the live preview puts in or
/// takes out above it: the scroll follows, and true says so. While the box has the focus the
/// content does not get shorter either, or the end of the scroll would push it down.
fn hold(state: &mut Editor, ui: &mut Ui) -> bool {
    let focused = ui.memory(|m| m.focused()).filter(|id| state.boxes.iter().any(|(_, b)| b == id));
    let Some((id, field)) = focused.and_then(|id| Some((id, ui.ctx().read_response(id)?))) else {
        state.held = None;
        return false;
    };
    let y = field.rect.top() - ui.min_rect().top();
    let mut moved = 0.;
    if let Some((_, was, height)) = state.held.filter(|held| held.0 == id) {
        moved = y - was;
        let short = height + moved - ui.min_rect().height();
        if short > 0. {
            ui.add_space(short);
        }
    }
    state.held = Some((id, y, ui.min_rect().height()));
    let follow = moved.abs() >= 0.5;
    if follow {
        ui.scroll_with_delta_animation(egui::vec2(0., -moved), egui::style::ScrollAnimation::none());
    }
    follow
}

/// The number typed in the size window that the rules or the engine refuse, as (its box's
/// rule name, the sentence). `judged` are the rows of the preview of these very rules, or
/// nothing before it has answered. Before it, only what stops the whole preview is judged:
/// the counts, the run's own numbers, the rider's measures of every row and the base's
/// contacts. What one size cannot take is the engine's to say, on that size's row.
pub(super) fn refusal(lang: Lang, rules: &Value, judged: &Value) -> Option<(String, String)> {
    let said = |id: &str, field: &str, lo: String, hi: String| lang.f(id, &[("field", field), ("min", &lo), ("max", &hi)]);
    let closed = "geometry.range.closed";
    let counts = [("smaller", "run.sizeRun.smaller"), ("larger", "run.sizeRun.larger")];
    for (key, name) in counts {
        if rules.get(key).is_some_and(Value::is_null) {
            return Some((key.into(), lang.f("field_invalid", &[("field", lang.t(name)), ("text", "")])));
        }
        let Some(n) = rules[key].as_f64() else { continue };
        if !(0. ..=12.).contains(&n) {
            return Some((key.into(), said(closed, lang.t(name), "0".into(), "12".into())));
        }
        if n.fract() != 0. {
            return Some((key.into(), format!("{}: {}", lang.t(name), lang.t("diagram.refusal.whole"))));
        }
    }
    for (key, name, positive, unit) in [
        ("height", "run.height", true, " mm"),
        ("height_step", "run.interval", true, " mm"),
        ("clearance", "run.room", false, " mm"),
        ("head_angle_limit", "run.ha", false, "°"),
        ("seat_angle_limit", "run.sa", false, "°"),
    ] {
        if rules[key].as_f64().is_some_and(|n| n < 0. || positive && n == 0.) {
            let limit = format!("0{unit}");
            let id = if positive { "diagram.refusal.above" } else { "diagram.refusal.atLeast" };
            return Some((key.into(), lang.f(id, &[("field", lang.t(name)), ("limit", &limit), ("min", &limit)])));
        }
    }
    // A size's sentence: its name as typed, or the engine's for its place in the run.
    let base = rules["base"].as_str().unwrap_or_default();
    let refused = |number: i64, key: &str, how: &str, name: &str, lo: f64, hi: f64, unit: &str| {
        let typed = rules["rows"][number.to_string()]["label"].as_str().filter(|_| number != 0);
        let size = typed.map_or_else(|| bikecraft_core::size_run::label(base, number as i32), str::to_owned);
        let mut sentence = said(how, &format!("{size} · {name}"), format!("{lo}{unit}"), format!("{hi}{unit}"));
        // A size the count no longer reaches has no row: say how to get to it.
        let (count, count_name) = counts[usize::from(number > 0)];
        if rules[count].as_i64().is_some_and(|n| number.abs() > n) {
            let how = [("field", lang.t(count_name)), ("n", &number.abs().to_string())];
            sentence = format!("{sentence} {}", lang.f("diagram.refusal.beyond", &how));
        }
        Some((format!("rows/{number}/{key}"), sentence))
    };
    for (id, row) in rules["rows"].as_object()? {
        let number: i64 = id.parse().unwrap_or_default();
        for (key, name, lo, hi) in [
            ("inseam", "riderProfile.field.inseam_mm", 450., 1100.),
            ("arm", "riderProfile.field.arm_mm", 450., 950.),
            ("torso", "riderProfile.field.torso_mm", 350., 850.),
            ("foot", "riderProfile.field.foot_mm", 150., 350.),
            ("lower", "run.lower", 900., 2300.),
            ("upper", "run.upper", 900., 2300.),
        ] {
            if row[key].as_f64().is_some_and(|n| !(lo..=hi).contains(&n)) {
                return refused(number, key, closed, lang.t(name), lo, hi, " mm");
            }
        }
        for (key, value) in row["fit"].as_object().into_iter().flatten().filter(|_| number == 0) {
            if value.as_f64().is_some_and(|n| n.abs() > 10_000.) {
                let name = lang.t(&format!("fit.input.{key}"));
                return refused(number, &format!("fit/{key}"), closed, name, -10_000., 10_000., " mm");
            }
        }
    }
    // A size being made that failed: its box is named when the engine's reason is a range.
    for row in judged.as_array().into_iter().flatten().filter(|row| row["selected"] == true) {
        let why = &row["refused"];
        let (Some(rule), Some(field), Some(lo), Some(hi)) = (why[0].as_str(), why[1].as_str(), why[2].as_f64(), why[3].as_f64()) else {
            continue;
        };
        let (key, name) = match field {
            "stack" => (field.to_owned(), "Stack"),
            "reach" => (field.to_owned(), "Reach"),
            "seat_length" => (field.to_owned(), lang.t("run.seat")),
            "head_angle" => (field.to_owned(), lang.t("run.ha")),
            "seat_angle" => (field.to_owned(), lang.t("run.sa")),
            "front_bsd" | "rear_bsd" => ("wheel_bsd".to_owned(), "BSD"),
            "front_tire_height" => (field.to_owned(), lang.t("geometry.field.front_tire_height")),
            "rear_tire_height" => (field.to_owned(), lang.t("geometry.field.rear_tire_height")),
            _ => match field.strip_prefix("measurement:") {
                Some(contact) => (format!("fit/{contact}"), lang.t(&format!("fit.input.{contact}"))),
                None => continue,
            },
        };
        let how = if rule == "open" { "geometry.range.open" } else { closed };
        let unit = if why[4] == "deg" { "°" } else { " mm" };
        return refused(row["id"].as_i64()?, &key, how, name, lo, hi, unit);
    }
    None
}

/// Why one size could not be made, named, with what to change; never the engine's words.
pub(super) fn row_sentence(lang: Lang, row: &Value) -> Option<String> {
    let message = row["error"]["message"].as_str()?;
    let locked = ["Cannot satisfy ground", "Locked", "Review Solve", "Unmet ground", "Conflicting"];
    let id = if locked.iter().any(|part| message.contains(part)) {
        "run.sizeRun.rowGround"
    } else if message.contains("Invalid frame specification") {
        "run.sizeRun.rowFrame"
    } else {
        "run.sizeRun.rowOther"
    };
    Some(lang.f(id, &[("size", row["label"].as_str().unwrap_or_default())]))
}

/// Marks the refused box as the other panels do, and gives it focus back once for each
/// sentence, when the person leaves it.
fn mark(state: &mut Editor, ui: &Ui, error: egui::Color32, caption: Id, hidden: bool) {
    let Some((key, said)) = &state.refused else {
        state.focused = None;
        return;
    };
    let Some(&(_, id)) = state.boxes.iter().find(|(k, _)| k == key) else { return };
    let Some(field) = ui.ctx().read_response(id) else { return };
    ui.painter().rect_stroke(field.rect, 4., egui::Stroke::new(1.5, error), egui::StrokeKind::Outside);
    if ui.ctx().has_accesskit_node(id) {
        ui.ctx().accesskit_node_builder(id, |node| node.set_invalid(egui::accesskit::Invalid::True));
        if !hidden {
            describe(ui, id, caption);
        }
    }
    if state.focused.as_ref() != Some(said) && field.lost_focus() {
        state.focused = Some(said.clone());
        field.scroll_to_me(Some(egui::Align::Center));
        ui.ctx().data_mut(|d| d.insert_temp(Id::NULL.with("size-run-focus"), Some(id)));
        ui.ctx().request_repaint();
    }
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
        tube_hosts: [""; 2],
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
        if state.reply["can_apply"] == true && state.error.is_empty() && !state.missing_steps() && !state.invalid_label && !state.selected().is_empty() {
            state.apply = true;
        } else {
            state.recover = true;
        }
    }
    let applying = state.apply;
    let next = state.update(app, body);
    let mut notice_rect = None;
    // By the create button: why it is grey, when that is not on screen elsewhere.
    // One reason at a time, chosen here for the strip, the line, the live region and the
    // description: the window's refusal, else a step that is no number.
    let step_only = invalid_steps(&state) && state.refused.is_none();
    let footnote = if step_only {
        Some(lang.t("run.sizeRun.number").to_owned())
    } else {
        state.refused.as_ref().filter(|_| state.unseen).map(|(_, said)| said.clone())
    };
    if let Some(text) = &footnote {
        let font = bikecraft_ui_kit::theme::font(bikecraft_ui_kit::theme::size::FONT_SMALL);
        // Its strip is cut off the foot of the fields: as wide as they are, so that a drawing
        // standing beside them is not under it, and not there when no field would be left.
        let room = body.max_rect();
        let galley = ui.painter().layout(text.clone(), font, app.tokens.error, room.width());
        let bottom = room.bottom();
        let top = bottom - galley.size().y;
        notice_rect = (top - 4. - room.top() >= 24.).then(|| Rect::from_min_max(egui::pos2(room.left(), top), egui::pos2(room.right(), bottom)));
    }
    if let Some(top) = notice_rect.map(|r| r.top()) {
        let mut clip = body.clip_rect();
        clip.max.y = top - 4.;
        body.set_clip_rect(clip);
        body.set_max_height(clip.height().max(0.));
    }
    body.data_mut(|d| d.insert_temp(Id::NULL.with("size-run-unseen"), notice_rect.is_some()));

    let mut inspect_now = false;
    let mut follow = false;
    // Where this frame put the refusal's sentence.
    let mut sentence = None;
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
            // A sentence goes under its box when that box is on screen; else by the comparison.
            state.under = state
                .refused
                .clone()
                .or_else(|| state.invalid_label.then(|| (format!("label/{}", state.edited_label), lang.t("run.invalidLabel").into())))
                .filter(|(key, _)| state.boxes.iter().any(|(k, _)| k == key));
            if state.under.is_none() {
                ui.data_mut(|d| d.remove_temp::<String>(Id::NULL.with("size-run-said")));
            }
            state.said_at = None;
            state.boxes.clear();
            setup(&mut state, ui, lang, app.engine.svg_options());
            let fresh = state.key == state.request_key(app);
            let step_only = invalid_steps(&state) && state.refused.is_none();
            let error = !state.error.is_empty() || state.invalid_label;
            let message = if step_only {
                lang.t("run.sizeRun.number")
            } else if let Some((_, said)) = state.refused.as_ref().filter(|_| fresh) {
                said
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
                    // A sentence's name, worded as it is drawn.
                    lang.t(&state.error)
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
                if step_only || error && fresh {
                    app.announcements.alert(message);
                } else if !message.is_empty() {
                    app.announcements.status(message);
                }
            }
            let message = message.to_owned();
            let below = state.under.as_ref().is_some_and(|(_, said)| *said == message);
            let caption = (!step_only && !below && !message.is_empty()).then(|| {
                if notice_rect.is_some() {
                    unsaid(ui, &message).id
                } else {
                    ui.colored_label(if error && fresh { app.tokens.error } else { app.tokens.text }, message).id
                }
            });
            // The boxes below keep their ids, and the focus, whether or not a message shows.
            if caption.is_none() {
                ui.skip_ahead_auto_ids(1);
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
            let geometry = crate::engine::geometry(&app.doc().document);
            let family_note = if geometry["tandem_variant"].is_string() {
                Some("run.sizeRun.special.tandem")
            } else if geometry["front_cargo"].is_object() {
                Some("run.sizeRun.special.frontCargo")
            } else if geometry["longtail"].is_object() {
                Some("run.sizeRun.special.longtail")
            } else {
                None
            };
            if let Some(key) = family_note {
                ui.label(lang.t(key));
            }
            state.comparison(ui, lang, &app.tubes(), app.engine.svg_options());
            inspect_now = state.panel_diagram_inspect_action(app, ui);
            sentence = state.said_at.or(caption);
            if let Some(caption) = sentence.filter(|_| fresh) {
                mark(&mut state, ui, app.tokens.error, caption, notice_rect.is_some());
            }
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
            follow = hold(&mut state, ui);
        });
    // Drawn again before it is shown, with the scroll moved.
    if follow {
        body.ctx().request_discard("the box being typed in stays where it is");
    }
    if state.refused.is_some() && state.key == state.request_key(app) {
        let seen = sentence.and_then(|id| body.ctx().read_response(id)).is_some_and(|r| {
            r.rect.top() >= scroll.inner_rect.top() - 1. && r.rect.bottom() <= scroll.inner_rect.bottom() + 1.
        });
        if state.unseen == seen {
            state.unseen = !seen;
            // The other place is drawn before anything is shown: a frame has one copy,
            // never two or none (`app.rs` allows this window the pass it takes).
            body.ctx().request_discard("the reason moves");
            body.ctx().request_repaint();
        }
    } else if state.refused.is_none() {
        state.unseen = false;
    }
    state.pending = !state.excluded.is_empty() || state.rules != state.baseline || invalid_steps(&state);
    let reserved = notice_rect.map_or(0., |r| r.height() + 4.);
    crate::form_ui::remember_height(app, ui.ctx(), scroll.content_size.y + inset + reserved, None);
    let reason = notice_rect.map(|r| {
        ui.put(
            r,
            egui::Label::new(
                egui::RichText::new(footnote.as_deref().unwrap_or_default())
                    .size(bikecraft_ui_kit::theme::size::FONT_SMALL)
                    .color(app.tokens.error),
            )
            .wrap(),
        )
        .id
    });
    if let (Some(reason), Some((key, _))) = (reason, &state.refused) {
        if let Some(&(_, id)) = state.boxes.iter().find(|(k, _)| k == key) {
            describe(ui, id, reason);
        }
    }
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
            Err(_) => {
                state.apply = false;
                state.apply_revision = None;
                state.key = state.request_key(app);
                state.error = "refusal.fallback".into();
            }
        }
    }

    let fresh = state.key == state.request_key(app);
    if !fresh {
        ui.ctx().request_repaint();
    }
    let count = state.selected().len();
    let enabled = count > 0 && fresh && !state.apply && !state.invalid_label && state.error.is_empty() && state.reply["can_apply"] == true;
    let label = state.create_label(lang, count);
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

impl Editor {
    fn create_label(&self, l: Lang, count: usize) -> String {
        // A refused count makes no number of sizes: the button names none.
        if matches!(&self.refused, Some((key, _)) if key == "smaller" || key == "larger") {
            l.t("cmd.size_run").trim_end_matches('…').to_owned()
        } else if count == 1 {
            l.t("run.one").to_owned()
        } else {
            l.f("run.create", &[("n", &count.to_string())])
        }
    }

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
            (format!("{} → {name} · {title}", self.create_label(l, self.selected().len())), allowed)
        };
        let clicked = ui.add_enabled(fresh && allowed, egui::Button::new(label).wrap()).clicked();
        if ui.button(l.t("run.sizeRun.clearLink")).clicked() {
            self.destination = None;
        }
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeSet;

    /// The frames the window meets, as the app makes them.
    fn frames() -> Vec<(&'static str, Value)> {
        let engine = crate::engine::Engine::new().unwrap();
        let special = |family: &str, variant: &str| {
            let mut payload = json!({"family":family});
            if !variant.is_empty() {
                payload["variant"] = json!(variant);
            }
            engine.operation("project.special_frame.apply", payload).unwrap()
        };
        vec![
            ("standard", engine.new_project("road", "en").unwrap()),
            ("tandem diamond", special("tandem", "diamond")),
            ("tandem step-through", special("tandem", "step-through")),
            ("tandem mixte", special("tandem", "mixte")),
            ("long john", special("long_john", "")),
            ("wheel deck", special("wheel_deck", "")),
        ]
    }

    fn rules() -> Value {
        json!({"base":"L","smaller":1,"larger":1,"down":[10,5,10],"up":[10,5,10],"rows":{}})
    }

    /// The sizes -1 and 1 these rules ask for, minus `excluded`.
    fn made(rules: &Value, excluded: &[i64]) -> Vec<i64> {
        let count = |key: &str| rules[key].as_i64().unwrap_or(0);
        [-1, 1].into_iter().filter(|n| (-count("smaller")..=count("larger")).contains(n) && !excluded.contains(n)).collect()
    }

    /// The window's refusal for these rules: before the preview, else after its reply.
    fn window(doc: &Value, rules: &Value, excluded: &[i64]) -> Option<(String, String)> {
        refusal(Lang::En, rules, &Value::Null).or_else(|| refusal(Lang::En, rules, &preview(doc, rules, excluded).ok()?["rows"]))
    }

    /// The preview as the window gets it, from its worker's job.
    fn preview(doc: &Value, rules: &Value, excluded: &[i64]) -> Result<Value, String> {
        let request = json!({"document":doc,"rules":rules,"action":"preview","selected":made(rules, excluded)});
        let bytes = bikecraft_sheet_pdf::job::Job::SizeRun { request }.run()?;
        Ok(serde_json::from_slice(&bytes).unwrap())
    }

    fn row(reply: &Value, id: i64) -> &Value {
        reply["rows"].as_array().unwrap().iter().find(|row| row["id"] == id).unwrap()
    }

    #[test]
    fn a_frame_box_is_named_only_for_the_range_the_engine_refused() {
        let mut wrong = Vec::new();
        let mut named = BTreeSet::new();
        for (frame_name, doc) in frames() {
            // Every limit each box has on some frame.
            for (key, limits) in [
                ("stack", &[200., 1000.][..]),
                ("reach", &[100., 700., 2400.]),
                ("seat_length", &[200., 800.]),
                ("head_angle", &[45., 90.]),
                ("seat_angle", &[45., 90.]),
                ("wheel_bsd", &[100., 900.]),
                ("front_tire_height", &[10., 150.]),
                ("rear_tire_height", &[10., 150.]),
            ] {
                for &limit in limits {
                    for value in [limit - 0.5, limit, limit + 0.5] {
                        let mut r = rules();
                        r["rows"]["-1"][key] = json!(value);
                        let reply = preview(&doc, &r, &[]).unwrap();
                        let Some((at, said)) = window(&doc, &r, &[]) else { continue };
                        let engine = &row(&reply, -1)["refused"];
                        let [lo, hi] = [2, 3].map(|i| engine[i].as_f64().unwrap_or(f64::NAN));
                        // Named: the size failed, for that range, and the typed number is
                        // outside it.
                        if !row(&reply, -1)["error"].is_object() || at != format!("rows/-1/{key}") || (lo < value && value < hi) {
                            wrong.push(format!("{frame_name} {key}={value}: {at} \"{said}\", engine {engine}"));
                        }
                        named.insert(key);
                        // And a number inside it is not refused for it again.
                        r["rows"]["-1"][key] = json!((value.clamp(lo, hi) + (lo + hi) / 2.) / 2.);
                        if window(&doc, &r, &[]).is_some_and(|(_, again)| again == said) {
                            wrong.push(format!("{frame_name} {key}={value}: \"{said}\" again from inside"));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong.join("\n"));
        eprintln!("boxes the engine names: {named:?}");
        // The other four are targets measured from the ground: the engine says they cannot be
        // reached, never which range they are outside of.
        assert_eq!(named, BTreeSet::from(["front_tire_height", "rear_tire_height", "seat_length", "wheel_bsd"]));
    }

    #[test]
    fn every_rules_box_is_judged_as_the_preview_judges_it() {
        let (_, doc) = frames().remove(0);
        let mut wrong = Vec::new();
        let mut probe = |name: String, r: Value| {
            let reply = preview(&doc, &r, &[]);
            let core = match &reply {
                Err(_) => true,
                Ok(reply) => reply["rows"].as_array().unwrap().iter().any(|row| row["error"].is_object() && r["rows"]["-1"]["fit"].is_object()),
            };
            let shown = window(&doc, &r, &[]).is_some();
            if core != shown {
                let why = reply.map(|reply| reply["rows"].clone().as_array().unwrap().iter().map(|row| row["error"]["message"].clone()).collect::<Vec<_>>());
                wrong.push(format!("{name}: window {shown}, preview {why:?}"));
            }
        };
        for (key, values) in [
            ("smaller", &[-1.0_f64, 0., 0.5, 12., 13.][..]),
            ("larger", &[-1., 0., 0.5, 12., 13.][..]),
            ("height", &[-0.5, 0., 0.5][..]),
            ("height_step", &[-0.5, 0., 0.5][..]),
            ("clearance", &[-0.5, 0., 0.5][..]),
            ("head_angle_limit", &[-0.5, 0., 0.5][..]),
            ("seat_angle_limit", &[-0.5, 0., 0.5][..]),
        ] {
            for &value in values {
                let mut r = rules();
                r[key] = if value.fract() == 0. { json!(value as i64) } else { json!(value) };
                probe(format!("{key}={value}"), r);
            }
        }
        for (key, lo, hi) in [("inseam", 450., 1100.), ("arm", 450., 950.), ("torso", 350., 850.), ("foot", 150., 350.), ("lower", 900., 2300.), ("upper", 900., 2300.)] {
            for value in [lo - 0.5, lo, lo + 0.5, hi - 0.5, hi, hi + 0.5] {
                let mut r = rules();
                r["rows"]["-1"][key] = json!(value);
                probe(format!("{key}={value}"), r);
            }
        }
        for key in ["saddle_height", "saddle_x", "saddle_z", "bar_x", "bar_z", "hands_x", "hands_z"] {
            for value in [-10_000.5, -10_000., 10_000., 10_000.5] {
                let mut r = rules();
                r["rows"]["-1"]["fit"][key] = json!(value);
                probe(format!("fit/{key}={value}"), r);
            }
        }
        assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn a_size_that_is_not_made_blocks_only_what_the_preview_blocks() {
        let (_, doc) = frames().remove(0);
        let mut wrong = Vec::new();
        // (what, row, excluded sizes, smaller count, field, value)
        for (row, excluded, smaller, field, value) in [
            ("0", &[][..], 1, "fit/saddle_x", 20_000.),
            ("-1", &[][..], 1, "fit/saddle_x", 20_000.),
            ("-1", &[-1][..], 1, "fit/saddle_x", 20_000.),
            ("-2", &[][..], 1, "fit/saddle_x", 20_000.),
            ("-1", &[-1][..], 1, "stack", 1500.),
            ("-2", &[][..], 1, "stack", 1500.),
            ("-1", &[-1][..], 1, "inseam", 100.),
            ("-2", &[][..], 1, "inseam", 100.),
            ("-1", &[-1][..], 1, "lower", 100.),
            ("-2", &[][..], 1, "lower", 100.),
        ] {
            let mut r = rules();
            r["smaller"] = json!(smaller);
            match field.split_once('/') {
                Some((group, key)) => r["rows"][row][group][key] = json!(value),
                None => r["rows"][row][field] = json!(value),
            }
            let blocks = match preview(&doc, &r, excluded) {
                Err(_) => true,
                Ok(reply) => reply["can_apply"] == false,
            };
            let shown = window(&doc, &r, excluded).is_some();
            if blocks != shown {
                wrong.push(format!("row {row} {field}={value} excluded {excluded:?}: window {shown}, preview blocks {blocks}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
