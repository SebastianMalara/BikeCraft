//! Two views of the same slider draft. The receiver detail magnifies travel.
//! The whole bike below uses the solved chainstay and wheelbase instead.
use super::{caption_height, form_svg, lit_svg, text, theme, Id, Lang, Rect, Shown, Slot, Spec, Ui};
use crate::form_ui::badge_with_size;
use egui::{vec2, Sense};

const HIT: f32 = 32.;
const STEP: f32 = HIT + 3.;
const WIDTH: f32 = 320.;
const HEIGHT: f32 = 240.;

struct Sketch {
    svg: String,
    marks: &'static [(char, f32, f32)],
    axle: Option<f32>,
}

impl Sketch {
    fn mark(&self, letter: char, rect: Rect) -> Option<egui::Pos2> {
        let &(_, x, y) = self.marks.iter().find(|m| m.0 == letter)?;
        let x = if letter == 'A' { self.axle.unwrap_or(x) } else { x };
        Some(rect.min + vec2(rect.width() * x / WIDTH, rect.height() * y / HEIGHT))
    }
}

const ROOT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240" viewBox="0 0 320 240" fill="none" stroke="#657568" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"##;

fn sketch(id: &str, state: &str) -> Sketch {
    // All coordinates are raw metric numbers, independent of display units and locale.
    let mut fields = state.split(':');
    let [a, b, c, stay, base] = std::array::from_fn(|_| fields.next().and_then(|v| v.parse::<f32>().ok()).filter(|n| n.is_finite()));
    let qr = fields.next() == Some("qr");
    let drop = fields.next().and_then(|v| v.parse::<f32>().ok()).filter(|n| n.is_finite()).unwrap_or_default();
    if id == "slider_shell" {
        return shell(qr);
    }
    let position = |value| match (value, b, c) {
        (Some(a), Some(b), Some(c)) if c > b && a >= b && a <= c => Some(244. - 168. * ((a - b) / (c - b))),
        _ => None,
    };
    let axle = position(a);
    let slot = if let Some(x) = axle {
        let origin = position(Some(0.)).map(|zero| format!(r#"<path d="M{zero} 33V72" stroke-dasharray="3 4"/>"#)).unwrap_or_default();
        format!(
            r##"
<rect x="54" y="34" width="212" height="36" rx="14" fill="#edf3ef" stroke="black" stroke-width="2.6"/>
<rect x="65" y="41" width="190" height="22" rx="11" fill="white"/>
<path data-d="slider_min_mm" d="M244 31V73M244 52H300"/>
<path data-d="slider_max_mm" d="M76 31V73M76 52H20"/>
<path data-d="slider_travel_mm" d="M76 76V96M244 76V96M76 89H244m-7 -4 7 4-7 4M83 85l-7 4 7 4"/>
{origin}
<g transform="translate({x} 52)">
<rect x="-15" y="-16" width="30" height="32" rx="6" fill="white" stroke="black" stroke-width="2.7"/>
<circle r="8" fill="#d3ff78" stroke="black"/>
<path data-d="slider_position_mm" d="M0 -34V-9M-4 0H4M0 -4V4"/>
</g>"##
        )
    } else {
        // No stops or dimension line for a reference with unknown travel.
        r##"<rect x="54" y="34" width="212" height="36" rx="14" stroke-dasharray="5 5"/>"##.into()
    };
    let bike = match (stay, base) {
        (Some(stay), Some(base)) if base > stay && stay > drop.abs() => {
            let scale = 190. / base;
            let x = 65. + (stay * stay - drop * drop).sqrt() * scale;
            let y = 154. + drop * scale;
            format!(
                r##"
<g stroke="#54735e">
<circle cx="65" cy="154" r="37"/><circle cx="255" cy="154" r="37"/>
<path d="M65 154L121 110L{x} {y}L214 116L121 110M214 116l8 13 33 25M121 110l-3 -8m-8 0h17M214 116l-3 -8h13l4 4" stroke-width="3"/>
</g>
<path data-d="chainstay" d="M65 154L{x} {y}M65 154v23M{x} {y}v23M65 177L{x} {}"/>
<circle cx="{x}" cy="{y}" r="6" fill="white" stroke="black"/>
<path d="M65 154V210M255 154V210" stroke-dasharray="4 4"/>
<path data-d="wheelbase" d="M65 208v18M255 208v18M65 217H255m-7 -4 7 4-7 4M72 213l-7 4 7 4"/>
<circle cx="65" cy="154" r="4" fill="black"/><circle cx="255" cy="154" r="4" fill="black"/>"##,
                y + 23.
            )
        }
        _ => String::new(),
    };
    Sketch {
        svg: format!("{ROOT}{slot}{bike}</svg>"),
        marks: &[('A', 160., 18.), ('B', 299., 52.), ('C', 21., 52.), ('D', 160., 89.), ('E', 108., 185.), ('F', 200., 217.)],
        axle,
    }
}

fn shell(qr: bool) -> Sketch {
    // The upper plate is a schematic envelope, the lower drawing is the rear section.
    // The hub faces sit on their own witness lines, independent of the two frame planes.
    let seat = if qr {
        r#"<path d="M108 103V71a14 14 0 0 1 28 0v32" fill="white" stroke="black" stroke-width="3"/>"#
    } else {
        r#"<circle cx="122" cy="71" r="14" fill="white" stroke="black" stroke-width="3"/>"#
    };
    Sketch {
        svg: format!(
            r##"{ROOT}
<path data-d="plate_length_mm" d="M53 15V44M191 15V44M53 22H191M60 18l-7 4 7 4M184 18l7 4-7 4"/>
<path data-d="plate_height_mm" d="M15 44H53M15 98H53M22 44V98M18 51l4-7 4 7M18 91l4 7 4-7"/>
<rect x="53" y="44" width="138" height="54" rx="8" stroke="black" fill="#edf3ef"/>
<rect x="67" y="63" width="110" height="16" rx="8" stroke-dasharray="5 4"/>
<rect x="98" y="48" width="48" height="46" rx="7" stroke="black" fill="white"/>
{seat}
<path data-d="axle_diameter_mm" d="M108 71H213M112 68l-4 3 4 3M132 68l4 3-4 3"/>
<path d="M256 44h20v54h-20zM256 56l12-12M256 69l20-20M256 82l20-20M256 95l20-20M266 98l10-10" stroke="black"/>
<path data-d="plate_thickness_mm" d="M256 35V44M276 35V44M239 35H293M251 31l5 4-5 4M281 31l-5 4 5 4"/>
<path d="M160 111V203" stroke-dasharray="6 4"/>
<path d="M49 156h13v42H49zM258 156h13v42h-13zM62 172h196v10H62z" stroke="black"/>
<path d="M78 164h11v-7h13v9h116v-9h13v7h11v26h-11v7h-13v-9H102v9H89v-7H78z" stroke="black" fill="#edf3ef"/>
<path data-d="left_reference_y_mm" d="M62 123V156M62 134H160M69 130l-7 4 7 4M153 130l7 4-7 4"/>
<path data-d="drive_reference_y_mm" d="M258 123V156M258 134H160M251 130l7 4-7 4M167 130l-7 4 7 4"/>
<path data-d="hub_old_mm" d="M78 192V225M242 192V225M78 217H242M85 213l-7 4 7 4M235 213l7 4-7 4"/>
</svg>"##
        ),
        marks: &[
            ('G', 122., 22.),
            ('H', 22., 71.),
            ('I', 266., 19.),
            ('J', 210., 71.),
            ('K', 160., 217.),
            ('L', 108., 134.),
            ('M', 212., 134.),
        ],
        axle: None,
    }
}

/// A folded drawing keeps all its chips and their datum. A badge can describe
/// a read-only result as well as an input, including the seventh shell badge.
pub(super) fn show(ui: &mut Ui, options: &usvg::Options<'_>, lang: Lang, spec: &Spec, slots: &[Slot]) -> Shown {
    let state = Id::NULL.with(("diagram", spec.id));
    let focused = ui.memory(|m| slots.iter().position(|s| s.focused || m.has_focus(s.field) || m.has_focus(state.with(s.letter))));
    let hovered = slots.iter().position(|s| s.hovered || ui.ctx().read_response(state.with(s.letter)).is_some_and(|r| r.hovered()));
    // A pointer passing over an unrelated dimension must not change the
    // accessible description of the field the keyboard user is editing.
    let lit = focused.or(hovered);
    let width = ui.available_width();
    let caption_h = caption_height(ui, lang, spec, slots);
    let fold = spec.chips || spec.room < caption_h + 184.;
    let toggled = if fold {
        let toggle = super::super::diagram::toggle(ui, lang.t(if spec.open { "diagram.hide" } else { "diagram.show" }), spec.open);
        toggle.clicked().then_some(!spec.open)
    } else {
        None
    };
    let mut sketch = sketch(spec.id, spec.state);
    let rect = if !fold || spec.open {
        let height = (width * HEIGHT / WIDTH).min(spec.height).min(if fold { 171. } else { spec.room - caption_h - 12. });
        if let Some(i) = lit {
            sketch.svg = lit_svg(&sketch.svg, slots[i].key, 3.8);
        }
        form_svg(ui, options, "", &sketch.svg, height, false)
    } else {
        None
    };
    // Small rendered images cannot carry the disjoint 32 pt buttons. Use
    // the same wrapped row as the collapsed strip in that case.
    let image = rect.filter(|r| r.width() >= 208. && r.height() >= 156.);
    let columns = ((width / STEP) as usize).max(1);
    let bounds =
        image.unwrap_or_else(|| ui.allocate_exact_size(vec2(width, slots.len().div_ceil(columns) as f32 * STEP), Sense::hover()).0);
    let mut clicked = None;
    // Form order groups live results beside A. Tab and chip order are alphabetical.
    for (order, &(letter, _, _)) in sketch.marks.iter().enumerate() {
        let Some((i, s)) = slots.iter().enumerate().find(|(_, s)| s.letter == letter) else { continue };
        let position = image
            .and_then(|r| sketch.mark(s.letter, r))
            .unwrap_or_else(|| bounds.min + vec2((order % columns) as f32 + 0.5, (order / columns) as f32 + 0.5) * STEP);
        let button = badge_with_size(
            ui,
            state.with(s.letter),
            bounds,
            position,
            (&s.letter.to_string(), s.name, true),
            lit == Some(i),
            false,
            true,
            HIT,
        );
        if button.clicked() {
            clicked = Some(i);
        }
    }
    let datum = lit.map_or_else(|| lang.t("letter_hint"), |i| text(lang, spec.id, slots[i].key));
    let (box_rect, _) = ui.allocate_exact_size(vec2(width, caption_h), Sense::hover());
    let label = egui::Label::new(egui::RichText::new(datum).size(theme::size::FONT_SMALL).color(theme::tokens(ui.ctx()).text)).wrap();
    let caption = ui.new_child(egui::UiBuilder::new().max_rect(box_rect)).add(label).id;
    if let Some(i) = lit {
        let id = state.with(slots[i].letter);
        if ui.ctx().has_accesskit_node(id) && ui.ctx().has_accesskit_node(caption) {
            ui.ctx().accesskit_node_builder(id, |n| n.push_described_by(caption.accesskit_id()));
        }
    }
    Shown { lit, clicked, caption, focused_caption: None, toggled, stand_in: false }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bikecraft_ui_kit::theme::{Accent, Tokens};
    use egui::pos2;

    const SHELL: [&str; 7] = [
        "plate_length_mm",
        "plate_height_mm",
        "plate_thickness_mm",
        "axle_diameter_mm",
        "hub_old_mm",
        "left_reference_y_mm",
        "drive_reference_y_mm",
    ];

    #[test]
    fn both_slider_views_cover_every_datum_with_disjoint_touch_targets() {
        let fit = ["slider_position_mm", "slider_min_mm", "slider_max_mm", "slider_travel_mm", "chainstay", "wheelbase"];
        for (id, fields, start) in [("slider_fit", fit.as_slice(), 'A'), ("slider_shell", SHELL.as_slice(), 'G')] {
            for state in ["-10.16:-10.16:10.16:415:1020:qr:65", "0:-10.16:10.16:425:1030:ta:65", "10.16:-10.16:10.16:435:1040:ta:65"] {
                let sketch = sketch(id, state);
                let mut bounds = Vec::new();
                let rect = Rect::from_min_size(pos2(0., 0.), vec2(208., 156.));
                for (key, letter) in fields.iter().zip(start..='M') {
                    let center = sketch.mark(letter, rect).unwrap();
                    let margin = vec2(HIT, HIT) / 2.;
                    let button = Rect::from_center_size(center.clamp(rect.min + margin, rect.max - margin), margin * 2.);
                    assert!(bounds.iter().all(|other| !button.intersects(*other)), "{id} {letter} {state}");
                    bounds.push(button);
                    let lit = lit_svg(&sketch.svg, key, 3.8);
                    let xml = usvg::roxmltree::Document::parse(&lit).unwrap();
                    assert!(xml.descendants().any(|n| n.attribute("data-d") == Some(*key) && n.has_attribute("data-drawing-annotations")));
                    for dark in [false, true] {
                        crate::preview::themed_svg(&lit, &Tokens::new(dark, Accent::Blue), false, false).unwrap();
                    }
                    for lang in Lang::ALL {
                        assert!(lang.has(&format!("diagram.{id}.{key}")));
                    }
                }
            }
        }
        let unknown = sketch("slider_fit", ":::425:1020:qr:65");
        assert!(unknown.axle.is_none() && !unknown.svg.contains("slider_travel_mm"));
    }

    #[test]
    fn keyboard_reaches_seventh_badge_and_hover_keeps_description() {
        use egui_kittest::{
            kittest::{NodeT, Queryable},
            Harness,
        };
        for phone in [false, true] {
            let mut h = Harness::builder()
                .with_size(vec2(if phone { 390. } else { 248. }, 844.))
                .with_context_setup(|ctx| theme::install_fonts(ctx, None))
                .build_ui(move |ui| {
                    let slots: Vec<_> = ('G'..='M')
                        .zip(SHELL)
                        .map(|(letter, key)| Slot {
                            letter,
                            name: key,
                            key,
                            field: Id::NULL.with(key),
                            framed: false,
                            enabled: true,
                            focused: false,
                            hovered: false,
                        })
                        .collect();
                    let spec = Spec {
                        id: "slider_shell",
                        height: 240.,
                        aspect: 0.75,
                        min_height: None,
                        chips: phone,
                        badges_below: false,
                        room: 520.,
                        frame: false,
                        context: None,
                        tube_ends: None,
                        tube_hosts: [""; 2],
                        open: false,
                        state: "0:-10:10:425:1020:qr:65",
                    };
                    show(ui, &usvg::Options::default(), Lang::En, &spec, &slots);
                });
            h.run();
            let id = Id::NULL.with(("diagram", "slider_shell"));
            h.ctx.memory_mut(|m| m.request_focus(id.with('G')));
            h.run();
            for letter in 'H'..='M' {
                h.key_press(egui::Key::Tab);
                h.run();
                assert!(h.ctx.memory(|m| m.has_focus(id.with(letter))), "{letter} phone={phone}");
            }
            h.get_by_role_and_label(egui::Role::Button, "G — plate_length_mm").hover();
            h.run();
            let node = h.get_by_role_and_label(egui::Role::Button, "M — drive_reference_y_mm");
            let datum = h.get_by_label(text(Lang::En, "slider_shell", "drive_reference_y_mm"));
            assert!(node.rect().width() >= HIT && node.rect().height() >= HIT);
            assert_eq!(node.accesskit_node().data().described_by(), &[datum.accesskit_node().locate().0]);
        }
    }

    #[test]
    fn slider_strokes_contrast_with_sheet_in_every_theme() {
        let luminance = |c: egui::Color32| {
            let c = egui::Rgba::from(c);
            0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
        };
        for dark in [false, true] {
            for accent in Accent::ALL {
                let t = Tokens::new(dark, accent);
                let bg = luminance(t.drawing.bg);
                for ink in [t.drawing.frame, t.drawing.frame_muted, t.drawing.dimension, t.accent] {
                    let fg = luminance(ink);
                    assert!((bg.max(fg) + 0.05) / (bg.min(fg) + 0.05) >= 3.);
                }
            }
        }
    }
}
