//! Technical accessory views. Their artwork and captions travel with the diagram bundle.

use super::{hidden_caption, text, text_key, Slot, Spec};
use crate::i18n::{fill, Lang};
use std::borrow::Cow;

use crate::forms::{Field, Form, Kind};
use egui::{ComboBox, Ui};

#[inline(never)]
pub(in crate::forms) fn select_view(ui: &mut Ui, lang: Lang, opened: u64, fields: &[Field], mut selected: usize) -> usize {
    let groups = fields.iter().enumerate().filter_map(|(i, field)| match field.kind {
        Kind::PanelDiagram(view) => Some((i, view)),
        _ => None,
    });
    let Kind::PanelDiagram(view) = fields[selected].kind else { return selected };
    if groups.clone().count() < 2 {
        return selected;
    }
    let label = |index: usize, id: &str| {
        let title = match (id, fields[index].value.as_str()) {
            ("wheels", "front") => lang.t("drawingLayers.part.front-wheel"),
            ("wheels", "rear") => lang.t("drawingLayers.part.rear-wheel"),
            _ => text(lang, id, "view"),
        };
        if !fields[index].label.is_empty() {
            Cow::Owned(format!("{} · {title}", fields[index].label))
        } else if id == "acc_vertex" {
            let vertex = fields[..index].iter().filter(|f| matches!(f.kind, Kind::PanelDiagram("acc_vertex"))).count() + 1;
            Cow::Owned(format!("{title} {vertex}"))
        } else {
            Cow::Borrowed(title)
        }
    };
    let name = text(lang, "acc", "picker");
    let caption = hidden_caption(ui, ui.cursor().min, name);
    let combo = ComboBox::from_id_salt(("accessory-view", opened))
        .selected_text(label(selected, view).as_ref())
        .width(ui.available_width() - 2.0)
        .wrap();
    let mut groups = Some(groups);
    let combo = bikecraft_ui_kit::widgets::drop_down(ui, combo, None, &mut |ui, _| {
        for (index, id) in groups.take().into_iter().flatten() {
            let item = ui.selectable_value(&mut selected, index, label(index, id).as_ref());
            crate::a11y::option(&item, selected == index);
        }
    });
    crate::a11y::choice(combo, caption);
    selected
}

#[inline(never)]
pub(in crate::forms) fn draft_state(form: &Form, draft: &[String]) -> String {
    [
        "reference",
        "tube",
        "equipment",
        "count",
        "head_at_anchor",
        "with_stays",
        "lower_reference",
        "mount_family",
        "bore_kind",
        "kind",
        "side",
        "auto_angle",
    ]
    .map(|key| form.fields.iter().position(|f| f.key == key).and_then(|index| draft.get(index)).map_or("", String::as_str))
    .join(":")
}

struct DraftView<'a> {
    reference: &'a str,
    tube: &'a str,
    equipment: &'a str,
    count: &'a str,
    pump_head: &'a str,
    stays: &'a str,
    lower: &'a str,
    mount: &'a str,
    bore: &'a str,
    brake: &'a str,
    side: &'a str,
    automatic: bool,
}

impl<'a> DraftView<'a> {
    fn new(spec: &Spec<'a>) -> Self {
        let mut state = spec.state.split(':');
        let mut next = || state.next().unwrap_or("");
        Self {
            reference: next(),
            tube: next(),
            equipment: next(),
            count: next(),
            pump_head: next(),
            stays: next(),
            lower: next(),
            mount: next(),
            bore: next(),
            brake: next(),
            side: next(),
            automatic: next() == "true",
        }
    }

    fn ends(&self, lang: Lang) -> (&'static str, &'static str) {
        let start = lang.t("attachment.start");
        let end = lang.t("attachment.end");
        if self.reference == "end" {
            (end, start)
        } else {
            (start, end)
        }
    }

    fn inactive(&self, id: &str, key: &str) -> bool {
        match id {
            "acc_bottle" => key == "spacing_mm" && self.count == "1",
            "acc_bottle_body" => !matches!(self.equipment, "" | "bottle"),
            "acc_fender_stay" => self.stays == "false",
            "acc_caliper" => key == "caliper_angle_deg" && self.automatic,
            "acc_rim" => key == "boss_spacing_mm" && self.mount != "cantilever",
            "acc_brake_bore" => self.bore.is_empty(),
            "acc_brake_nut" => key == "nut_bore_depth_mm" && self.bore != "blind",
            _ => false,
        }
    }
}

fn label(lang: Lang, key: &str) -> &'static str {
    text(lang, "acc", key)
}

pub(super) fn caption(lang: Lang, spec: &Spec, slot: Option<&Slot>) -> Cow<'static, str> {
    let draft = DraftView::new(spec);
    let caption = datum(lang, spec, slot, &draft);
    if ["acc_disc", "acc_caliper", "acc_rim", "acc_fender", "acc_brake_"].iter().any(|prefix| spec.id.starts_with(prefix)) {
        let side = match draft.side {
            "front" => Some(lang.t("componenti.front")),
            "rear" => Some(lang.t("componenti.rear")),
            _ => None,
        };
        if let Some(side) = side {
            return Cow::Owned(format!("{side} · {caption}"));
        }
    }
    caption
}

fn datum(lang: Lang, spec: &Spec, slot: Option<&Slot>, draft: &DraftView<'_>) -> Cow<'static, str> {
    if let Some(slot) = slot {
        let datum = lang.find(&text_key(lang, spec.id, slot.key)).unwrap_or(slot.name);
        if slot.key == "distance_mm" && !draft.tube.is_empty() {
            let ends = match draft.tube {
                "down_tube" => Some(("bb", "down_head_joint")),
                "seat_tube" => Some(("bb", "seat_top")),
                "top_tube" => Some(("top_seat_joint", "top_head_joint")),
                "head_tube" => Some(("head_bottom", "head_top")),
                "fork_left" | "fork_right" => Some(("fork_crown", "front_axle")),
                _ => None,
            };
            let (origin, destination) = draft.ends(lang);
            if let Some((start, end)) = ends {
                let (from, to) = if draft.reference == "end" { (end, start) } else { (start, end) };
                let joint = |point| lang.t(&format!("annotation.datum.{point}"));
                return Cow::Owned(format!("{origin} → {destination} · {} → {}", joint(from), joint(to)));
            }
            return Cow::Owned(format!("{origin} → {destination} · {datum}"));
        }
        let qualifier = if draft.automatic && slot.key == "caliper_angle_deg" {
            Some(label(lang, "automatic"))
        } else if draft.inactive(spec.id, slot.key) {
            Some(label(lang, "inactive"))
        } else {
            None
        };
        return Cow::Owned(qualifier.map_or_else(|| datum.to_owned(), |message| format!("{datum} · {message}")));
    }

    let mounted_kind = match spec.id {
        "acc_disc" | "acc_caliper" => "disc",
        "acc_rim" | "acc_rim_mount" | "acc_brake_stud" | "acc_brake_nut" | "acc_brake_bore" => "rim",
        _ => "",
    };
    let idle = if !mounted_kind.is_empty() && !draft.brake.is_empty() && draft.brake != mounted_kind {
        label(lang, "pending")
    } else {
        text(lang, spec.id, "view")
    };
    Cow::Borrowed(idle)
}

pub(super) fn svg(lang: Lang, spec: &Spec, slots: &[Slot], lit: Option<&str>) -> String {
    let draft = DraftView::new(spec);
    let angle = |label_key: &str| label(lang, label_key);
    let (origin, destination) = draft.ends(lang);
    let disc_mount = match draft.mount {
        "flat_mount" => Some("componenti.flatMount"),
        "flat_thru" => Some("componenti.flatThru"),
        "post_mount" => Some("componenti.postMount"),
        "is_mount" => Some("componenti.isMount"),
        _ => None,
    };
    let view = fill(
        text(lang, spec.id, "svg"),
        &[
            ("side", angle("side")),
            ("section", angle("section")),
            ("top", angle("top")),
            ("front", angle("front")),
            ("left", angle("left")),
            ("axle", angle("axle")),
            ("start", origin),
            ("end", destination),
            ("reference", angle(if draft.lower == "axle" { "axle" } else { "dropout" })),
            ("head", angle(if draft.pump_head == "false" { "pump_foot" } else { "pump_head" })),
            ("foot", angle(if draft.pump_head == "false" { "pump_head" } else { "pump_foot" })),
            (
                "arm",
                if draft.mount == "cantilever" { "M257 52L269 99M321 52L309 99" } else { "M289 39Q254 38 257 98M289 39Q324 38 321 98" },
            ),
            ("mount", disc_mount.map_or_else(|| angle(if draft.side == "rear" { "rear_mount" } else { "front_mount" }), |key| lang.t(key))),
        ],
    );
    dimension_guides(&view, slots, lit, |key| draft.inactive(spec.id, key))
}

/// Each SVG element owns its optional visibility and dash pattern. Adjacent elements
/// can share a line in the asset bundle.
fn dimension_guides(view: &str, slots: &[Slot], lit: Option<&str>, inactive: impl Fn(&str) -> bool) -> String {
    let mut svg = String::with_capacity(view.len());
    for element in view.split_inclusive('>') {
        let Some((_, tail)) = element.split_once(r#"data-d=""#) else {
            svg.push_str(element);
            continue;
        };
        let Some((key, _)) = tail.split_once('"') else {
            svg.push_str(element);
            continue;
        };
        let slot = slots.iter().find(|slot| slot.key == key);
        if element.contains(r#"data-optional="1""#) && slot.is_none() {
            continue;
        }
        if lit != Some(key) && (inactive(key) || slot.is_some_and(|s| !s.enabled)) {
            let tag = format!(r#"data-d="{key}""#);
            svg.push_str(&element.replace(&tag, &format!(r#"{tag} stroke-dasharray="4 3""#)));
        } else {
            svg.push_str(element);
        }
    }
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Id;

    #[test]
    fn separate_elements_on_one_line_keep_their_own_states() {
        let slot =
            |key, enabled| Slot { letter: 'A', name: key, key, field: Id::NULL, framed: false, enabled, focused: false, hovered: false };
        let svg = r#"<svg><path data-d="inactive"/><path data-d="disabled"/><path data-optional="1" data-d="missing"/><path data-d="lit"/></svg>"#;
        let result = dimension_guides(svg, &[slot("inactive", true), slot("disabled", false), slot("lit", false)], Some("lit"), |key| {
            key == "inactive"
        });
        assert!(result.contains(r#"data-d="inactive" stroke-dasharray"#));
        assert!(result.contains(r#"data-d="disabled" stroke-dasharray"#));
        assert!(!result.contains("missing"));
        assert!(result.contains(r#"data-d="lit"/>"#));
    }
}
