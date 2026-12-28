//! Deferred colour picker for 3D › Aspetto › Colori. The guarded door in
//! `forms/diagram.rs` owns the modal frame; this module owns only its controls.

use bikecraft_ui_kit::{theme, widgets};
use egui::ecolor::HsvaGamma;
use egui::{pos2, vec2, Color32, Id, Key, Modifiers, Rect, RichText, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo};

use crate::app::BikeCraftApp;
use crate::forms::{genera, Form};
use crate::i18n::Lang;

#[derive(Clone)]
struct PickerData {
    channels: Vec<(String, f32, f32)>,
    numeric: String,
    clear: String,
    paints: Vec<(String, String)>,
}

/// The parsed pack, cached per language while the popup is open.
fn picker_data(ui: &Ui, lang: Lang) -> PickerData {
    let id = Id::NULL.with(("color-sc2-data", lang.index()));
    if let Some(data) = ui.data(|d| d.get_temp::<PickerData>(id)) {
        return data;
    }
    let data = parse_picker_data(lang);
    ui.data_mut(|d| d.insert_temp(id, data.clone()));
    data
}

/// Static Rust data stays in the primary module even when functions split. Keep
/// channel and paint data in the deferred text pack and parse only its small key here.
fn parse_picker_data(lang: Lang) -> PickerData {
    let mut sections = lang.t("diagram.color_sc2.data").split('|');
    let channels = sections
        .next()
        .unwrap()
        .split(';')
        .map(|row| {
            let mut fields = row.split(',');
            (fields.next().unwrap().to_owned(), fields.next().unwrap().parse().unwrap(), fields.next().unwrap().parse().unwrap())
        })
        .collect();
    let numeric = sections.next().unwrap().to_owned();
    let clear = sections.next().unwrap().to_owned();
    let paints = sections
        .next()
        .unwrap()
        .split(';')
        .map(|row| {
            let (key, hex) = row.split_once(',').unwrap();
            (key.to_owned(), hex.to_owned())
        })
        .collect();
    PickerData { channels, numeric, clear, paints }
}

fn channels(colour: Color32) -> [f32; 3] {
    let hsv = HsvaGamma::from(colour);
    [hsv.h * 360.0, hsv.s * 100.0, hsv.v * 100.0]
}

fn colour(channels: [f32; 3]) -> Color32 {
    HsvaGamma { h: (channels[0] / 360.0).rem_euclid(1.0), s: channels[1] / 100.0, v: channels[2] / 100.0, a: 1.0 }.into()
}

/// The ready popup and its frame live here so no modal code is linked at startup.
#[inline(never)]
pub(in crate::forms) fn popup(
    app: &BikeCraftApp,
    ui: &mut Ui,
    form: &Form,
    draft: &mut [String],
    opened: u64,
    key: &str,
    focus_id: Id,
) -> bool {
    let screen = ui.ctx().content_rect();
    let well_id = crate::forms::diagram::colour_well_id(key);
    let origin = ui.data(|d| d.get_temp::<Rect>(well_id.with("rect"))).unwrap_or(screen);
    let width = (screen.width() - 16.0).clamp(160.0, 340.0);
    let height = (screen.height() - 16.0).clamp(80.0, 380.0);
    let x = (origin.center().x - width / 2.0).clamp(screen.left() + 8.0, (screen.right() - width - 8.0).max(screen.left() + 8.0));
    let y = if origin.bottom() + 8.0 + height <= screen.bottom() {
        origin.bottom() + 8.0
    } else {
        (origin.top() - 8.0 - height).max(screen.top())
    };
    let y = y.clamp(screen.top() + 8.0, (screen.bottom() - height - 8.0).max(screen.top() + 8.0));
    let mut close = false;
    let popup_id = Id::NULL.with(("color-sc2-popup", opened));
    let content_size = vec2((width - 16.0).max(80.0), (height - 16.0).max(64.0));
    let response = egui::Modal::new(popup_id)
        .backdrop_color(app.tokens.modal_scrim())
        .area(egui::Modal::default_area(popup_id).fixed_pos(pos2(x, y)))
        .show(ui.ctx(), |ui| {
            ui.set_min_size(content_size);
            ui.set_max_size(content_size);
            let heading = ui.label(app.lang().t("cmd.colours"));
            crate::a11y::heading(ui, &heading, app.lang().t("cmd.colours"));
            egui::ScrollArea::vertical().show(ui, |ui| {
                let focus = ui.data(|d| d.get_temp::<bool>(focus_id)).unwrap_or(false);
                if show(app, ui, form, draft, opened, key, focus) {
                    close = true;
                }
            });
        });
    close || response.should_close()
}

/// Draw the ready picker. Returns true when a swatch or Clear closes the popup.
#[inline(never)]
pub(in crate::forms) fn show(
    app: &BikeCraftApp,
    ui: &mut Ui,
    form: &Form,
    draft: &mut [String],
    opened: u64,
    key: &str,
    focus_first: bool,
) -> bool {
    let lang = app.lang();
    let t = app.tokens;
    let data = picker_data(ui, lang);
    let Some(index) = form.fields.iter().position(|f| f.key == key) else { return true };
    let resolved = genera::resolve_colour(app, lang, form, draft, key);
    let part = form.fields[index].label.clone();
    let title = lang.f("diagram.color_sc2.choosePart", &[("part", &part)]);
    let current = draft[index].trim().to_ascii_lowercase();
    let paint = data.paints.iter().find(|(_, hex)| current.eq_ignore_ascii_case(hex)).map(|(key, _)| lang.t(key));
    let selected = paint.map_or_else(|| resolved.hex.clone(), |name| format!("{name} · {}", resolved.hex));
    // While a swatch holds keyboard focus, the heading names that paint and its hex.
    let focus_paint_id = Id::NULL.with(("color-sc2-focus-paint", opened, key));
    let shown = ui
        .data(|d| d.get_temp::<(String, String)>(focus_paint_id))
        .map_or_else(|| selected.clone(), |(name, hex)| format!("{name} · {hex}"));
    ui.label(RichText::new(format!("{title} · {shown}")).strong());

    let state_id = Id::NULL.with(("color-sc2-hsv", opened, key));
    let armed_id = crate::forms::diagram::colour_well_id(key).with("armed");
    let armed = ui.data(|d| d.get_temp::<bool>(armed_id)).unwrap_or(false);
    let mut values = ui.data(|d| d.get_temp::<[f32; 3]>(state_id)).unwrap_or_else(|| channels(resolved.color));
    let mut changed = false;
    let mut first_slider = None;
    for (channel, (label_key, min, max)) in data.channels.iter().enumerate() {
        let label = lang.t(label_key);
        ui.label(label);
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 64.0).max(80.0);
            // The accessible name carries the originating part (post-check MUST 01).
            let name = format!("{label} · {part}");
            let slider = ui
                .push_id(("color-sc2-slider", channel), |ui| {
                    // The rail keeps 3:1 contrast against the popup background in both themes.
                    ui.scope(|ui| {
                        let mut visuals = ui.visuals().clone();
                        visuals.widgets.inactive.bg_fill = t.control_border;
                        ui.set_visuals(visuals);
                        ui.add(egui::Slider::new(&mut values[channel], *min..=*max).fixed_decimals(1).step_by(1.0).show_value(false))
                    })
                    .inner
                })
                .inner;
            slider.widget_info(|| egui::WidgetInfo::slider(true, values[channel] as f64, name.as_str()));
            if channel == 0 {
                first_slider = Some(slider.id);
            }
            let mut keyboard = false;
            if slider.has_focus() {
                let (delta, absolute) = ui.input_mut(|input| {
                    let page_up = input.consume_key(Modifiers::NONE, Key::PageUp);
                    let page_down = input.consume_key(Modifiers::NONE, Key::PageDown);
                    let home = input.consume_key(Modifiers::NONE, Key::Home);
                    let end = input.consume_key(Modifiers::NONE, Key::End);
                    (
                        if page_up {
                            10.0
                        } else if page_down {
                            -10.0
                        } else {
                            0.0
                        },
                        if home {
                            Some(*min)
                        } else if end {
                            Some(*max)
                        } else {
                            None
                        },
                    )
                });
                if let Some(value) = absolute {
                    values[channel] = value;
                    keyboard = true;
                } else if delta != 0.0 {
                    values[channel] = (values[channel] + delta).clamp(*min, *max);
                    keyboard = true;
                }
            }
            let arrow = ui.input(|input| {
                [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown].into_iter().any(|key| input.num_presses(key) > 0)
            });
            let accessed = ui.input(|input| {
                use egui::accesskit::Action;
                input.num_accesskit_action_requests(slider.id, Action::Increment) > 0
                    || input.num_accesskit_action_requests(slider.id, Action::Decrement) > 0
                    || input.accesskit_action_requests(slider.id, Action::SetValue).next().is_some()
            });
            let interacted = armed && (slider.dragged() || slider.clicked() || arrow || accessed || keyboard);
            changed |= (slider.changed() && interacted) || (armed && keyboard);

            let text_id = Id::NULL.with(("color-sc2-number", opened, key, channel));
            let mut buffer = ui.data(|d| d.get_temp::<String>(text_id)).unwrap_or_else(|| lang.number(values[channel].into(), 1));
            if (slider.changed() && interacted) || (armed && keyboard) {
                values[channel] = (values[channel] * 10.0).round() / 10.0;
                buffer = lang.number(values[channel].into(), 1);
            }
            let name = format!("{label} · {} · {part}", lang.t(&data.numeric));
            let text = ui.add(egui::TextEdit::singleline(&mut buffer).id(text_id).desired_width(52.0)).accessible_name(name);
            if armed && text.changed() {
                if let Ok(value) = buffer.trim().replace(',', ".").parse::<f32>() {
                    values[channel] = ((value * 10.0).round() / 10.0).clamp(*min, *max);
                    changed = true;
                }
            }
            if text.lost_focus() {
                buffer = lang.number(values[channel].into(), 1);
            }
            ui.data_mut(|d| d.insert_temp(text_id, buffer));
        });
    }
    if changed {
        draft[index] = theme::hex(colour(values));
    }
    ui.data_mut(|d| d.insert_temp(state_id, values));
    if focus_first {
        if let Some(id) = first_slider {
            if ui.memory(|memory| memory.focused()) == Some(id) {
                let focus_id = crate::forms::diagram::colour_well_id(key).with("focus");
                ui.data_mut(|d| d.insert_temp(focus_id, false));
            } else {
                ui.memory_mut(|memory| memory.request_focus(id));
            }
        }
    }

    let mut close = false;
    let mut any_focused = false;
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        for (key, hex) in &data.paints {
            let name = lang.t(key);
            let selected = current.eq_ignore_ascii_case(hex);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::click());
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, name));
            let response = response.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
            let colour = Color32::from_hex(hex).unwrap_or(Color32::BLACK);
            ui.painter().rect(
                rect,
                egui::CornerRadius::same(4),
                colour,
                Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { t.text } else { t.control_border }),
                StrokeKind::Inside,
            );
            if response.has_focus() {
                any_focused = true;
                ui.data_mut(|d| d.insert_temp(focus_paint_id, (name.to_owned(), hex.to_owned())));
                ui.painter().rect_stroke(rect.expand(2.0), egui::CornerRadius::same(6), Stroke::new(2.0, t.accent), StrokeKind::Inside);
            }
            if armed && response.clicked() {
                draft[index] = hex.clone();
                close = true;
            }
        }
    });
    if !any_focused {
        ui.data_mut(|d| d.remove_temp::<(String, String)>(focus_paint_id));
    }
    if armed && widgets::button(ui, lang.t(&data.clear), widgets::Kind::Quiet, true).clicked() {
        draft[index].clear();
        close = true;
    }
    ui.data_mut(|d| d.insert_temp(armed_id, true));
    close
}

#[cfg(test)]
mod tests {
    use super::{channels, colour, parse_picker_data};
    use crate::i18n::Lang;
    use egui::Color32;

    #[test]
    fn hsv_round_trip_is_within_one_byte_per_channel() {
        let data = parse_picker_data(Lang::En);
        assert_eq!(data.channels.len(), 3);
        assert_eq!(data.paints.len(), 8);
        for (_, hex) in &data.paints {
            let before = Color32::from_hex(hex).unwrap();
            let after = colour(channels(before));
            for (a, b) in before.to_array().into_iter().zip(after.to_array()) {
                assert!((i16::from(a) - i16::from(b)).abs() <= 1, "{hex}: {before:?} -> {after:?}");
            }
        }
    }

    #[test]
    fn every_picker_string_exists_in_all_six_languages() {
        for lang in Lang::ALL {
            for key in [
                "diagram.color_sc2.choosePart",
                "diagram.color_sc2.hue",
                "diagram.color_sc2.saturation",
                "diagram.color_sc2.value",
                "diagram.color_sc2.numeric",
                "diagram.color_sc2.clear",
            ] {
                assert!(lang.has(key), "{} missing {key}", lang.code());
            }
            assert!(!lang.f("diagram.color_sc2.choosePart", &[("part", "Obliquo")]).contains("{part}"));
            let data = parse_picker_data(lang);
            for (key, _) in &data.paints {
                assert!(lang.has(key), "{} missing {key}", lang.code());
            }
            for key in ["blue", "teal", "green", "orange", "violet"] {
                assert!(lang.has(&format!("colorSc2.accent.{key}")), "{} missing accent {key}", lang.code());
            }
        }
    }
}
