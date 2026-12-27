use bikecraft_core::kinematics::{Attachment, Body, Drive, Idler, Layout, Point, Study, TangentSide};
use egui::{ComboBox, DragValue, Grid, Ui};

use bikecraft_ui_kit::widgets;

use super::{presets::point, Lang, Text};

pub(super) fn show(ui: &mut Ui, study: &mut Study, lang: Lang, tr: &Text) -> bool {
    // Ids of its own: the travel slider and the apply error above it come and go with the
    // typed value, and must not take the focus and the text with them.
    ui.scope_builder(egui::UiBuilder::new().scope_id(egui::Id::unique("study-editor")), |ui| fields(ui, study, lang, tr)).inner
}

fn fields(ui: &mut Ui, study: &mut Study, lang: Lang, tr: &Text) -> bool {
    ui.strong(tr("kinematics.dimensions"));
    let was_four_bar = matches!(study.layout, Layout::FourBar { .. });
    let mut four_bar = was_four_bar;
    ui.horizontal_wrapped(|ui| {
        let layout = ui.label(tr("kinematics.layout"));
        let options = [(false, tr("kinematics.single_pivot")), (true, tr("kinematics.four_bar"))];
        list(ui, "study-layout", &mut four_bar, &options).labelled_by(layout.id);
    });
    let mut changed = four_bar != was_four_bar;
    if changed {
        change_layout(study, four_bar);
    }

    ui.small(tr("kinematics.datum"));
    // The letters say it alone where the two numbers need the room.
    let title =
        ui.painter().layout_no_wrap(tr("kinematics.pivot").into(), egui::TextStyle::Body.resolve(ui.style()), ui.visuals().text_color());
    let narrow = title.size().x + 188.0 > ui.clip_rect().width();
    Grid::new("study-pivots").show(ui, |ui| {
        ui.label(if narrow { "" } else { tr("kinematics.pivot") });
        ui.label("X (mm)");
        ui.label("Z (mm)");
        ui.end_row();
        match &mut study.layout {
            Layout::SinglePivot { a } => changed |= pivot(ui, lang, "A", a),
            Layout::FourBar { a, b, c, d } => {
                for (id, value) in [("A", a), ("B", b), ("C", c), ("D", d)] {
                    changed |= pivot(ui, lang, id, value);
                }
            }
        }
    });
    changed |= ui
        .horizontal_wrapped(|ui| {
            let label = ui.label(tr("kinematics.end_angle"));
            number(ui, lang, &mut study.end_angle_deg, 0.1, " °").labelled_by(label.id).changed()
        })
        .inner;
    changed |= section(ui, "kinematics.attachments", tr, |ui| {
        let mut edited = false;
        for (id, key, attachment, is_axle) in
            [("axle", "kinematics.axle", &mut study.axle, true), ("eye1", "kinematics.eye1", &mut study.shock_eyes[0], false)]
        {
            edited |= edit_attachment(ui, (id, tr(key)), attachment, four_bar, is_axle, lang, tr);
        }
        edited |= edit_attachment(ui, ("eye2", tr("kinematics.eye2")), &mut study.shock_eyes[1], four_bar, false, lang, tr);
        let mut has_limit = study.stroke_limit_mm.is_some();
        if ui.checkbox(&mut has_limit, tr("kinematics.stroke_limit")).changed() {
            study.stroke_limit_mm = has_limit.then_some(60.0);
            edited = true;
        }
        if let Some(limit) = &mut study.stroke_limit_mm {
            let label = ui.label(tr("kinematics.stroke"));
            edited |= number(ui, lang, limit, 0.2, " mm").labelled_by(label.id).changed();
        }
        edited
    });
    changed |= section(ui, "kinematics.drive", tr, |ui| edit_drive(ui, &mut study.drive, four_bar, lang, tr));
    changed |= section(ui, "kinematics.provenance", tr, |ui| {
        let mut text = study.provenance.clone().unwrap_or_default();
        let response = ui.text_edit_multiline(&mut text).on_hover_text(tr("kinematics.provenance"));
        if response.changed() {
            study.provenance = (!text.trim().is_empty()).then_some(text);
            true
        } else {
            false
        }
    });
    changed
}

fn change_layout(study: &mut Study, four_bar: bool) {
    study.layout = match study.layout {
        Layout::SinglePivot { a } if four_bar => {
            Layout::FourBar { a, b: a + point(-355.0, -9.0), c: a + point(-105.0, 233.0), d: a + point(-28.0, 200.0) }
        }
        Layout::FourBar { a, .. } if !four_bar => {
            for attachment in std::iter::once(&mut study.axle)
                .chain(study.shock_eyes.iter_mut())
                .chain(study.drive.as_mut().and_then(|drive| drive.idler.as_mut()).map(|idler| &mut idler.centre))
            {
                if matches!(attachment.body, Body::Coupler | Body::Rocker) {
                    attachment.body = Body::Driver;
                }
            }
            Layout::SinglePivot { a }
        }
        layout => layout,
    };
}

fn section(ui: &mut Ui, key: &str, tr: &Text, add: impl FnOnce(&mut Ui) -> bool) -> bool {
    egui::CollapsingHeader::new(tr(key)).id_salt(key).wrap_mode(egui::TextWrapMode::Wrap).show(ui, add).body_returned.unwrap_or(false)
}

fn number(ui: &mut Ui, lang: Lang, value: &mut f64, speed: f64, suffix: &str) -> egui::Response {
    // Not in a scope of its own, which would not go to the next row of a wrapping line.
    let width = 78.0f32.min((ui.clip_rect().width() - 48.0) / 2.0);
    let before = std::mem::replace(&mut ui.spacing_mut().interact_size.x, width);
    let field = ui.add(
        DragValue::new(value)
            .speed(speed)
            .custom_formatter(move |v, digits| lang.number(v, *digits.end()))
            .custom_parser(|s| crate::forms::parse(crate::settings::Units::Millimetres, crate::forms::Unit::Plain, &s.replace('−', "-")))
            .suffix(suffix),
    );
    ui.spacing_mut().interact_size.x = before;
    field
}

fn pivot(ui: &mut Ui, lang: Lang, name: &str, value: &mut Point) -> bool {
    ui.label(name);
    let x_label = format!("{name} · X");
    let z_label = format!("{name} · Z");
    let x = number(ui, lang, &mut value.x, 0.5, "").accessible_name(&x_label).on_hover_text(x_label);
    let z = number(ui, lang, &mut value.z, 0.5, "").accessible_name(&z_label).on_hover_text(z_label);
    ui.end_row();
    x.changed() || z.changed()
}

fn edit_attachment(
    ui: &mut Ui,
    (id, name): (&str, &str),
    point: &mut Attachment,
    four_bar: bool,
    is_axle: bool,
    lang: Lang,
    tr: &Text,
) -> bool {
    ui.push_id(id, |ui| {
        let original = point.body;
        let label = ui.label(name);
        let options: Vec<_> = [Body::Frame, Body::Driver, Body::Coupler, Body::Rocker]
            .into_iter()
            .filter(|&body| (body != Body::Frame || !is_axle) && (four_bar || !matches!(body, Body::Coupler | Body::Rocker)))
            .map(|body| (body, tr(body_key(body))))
            .collect();
        list(ui, "body", &mut point.body, &options).labelled_by(label.id);
        let coordinates = ui.horizontal_wrapped(|ui| {
            let x = ui.label("X");
            let x_changed = number(ui, lang, &mut point.top_out.x, 0.5, " mm").labelled_by(label.id).labelled_by(x.id).changed();
            let z = ui.label("Z");
            let z_changed = number(ui, lang, &mut point.top_out.z, 0.5, " mm").labelled_by(label.id).labelled_by(z.id).changed();
            x_changed || z_changed
        });
        original != point.body || coordinates.inner
    })
    .inner
}

fn body_key(body: Body) -> &'static str {
    match body {
        Body::Frame => "kinematics.body.frame",
        Body::Driver => "kinematics.body.driver",
        Body::Coupler => "kinematics.body.coupler",
        Body::Rocker => "kinematics.body.rocker",
    }
}

fn edit_drive(ui: &mut Ui, drive: &mut Option<Drive>, four_bar: bool, lang: Lang, tr: &Text) -> bool {
    let mut enabled = drive.is_some();
    let mut changed = ui.checkbox(&mut enabled, tr("kinematics.enable_drive")).changed();
    if changed {
        *drive = enabled.then_some(Drive {
            ring_radius_mm: 64.0,
            cog_radius_mm: 32.0,
            ring_side: TangentSide::Right,
            cog_side: TangentSide::Right,
            idler: None,
        });
    }
    let Some(drive) = drive else { return changed };
    for (key, radius, side) in [
        ("kinematics.drive_ring", &mut drive.ring_radius_mm, &mut drive.ring_side),
        ("kinematics.drive_cog", &mut drive.cog_radius_mm, &mut drive.cog_side),
    ] {
        changed |= pitch_circle(ui, key, radius, side, lang, tr);
    }
    let mut use_idler = drive.idler.is_some();
    if ui.checkbox(&mut use_idler, tr("kinematics.use_idler")).changed() {
        drive.idler = use_idler.then_some(Idler {
            centre: Attachment { body: Body::Frame, top_out: point(-65.0, 153.0) },
            radius_mm: 26.0,
            side: TangentSide::Right,
        });
        changed = true;
    }
    if let Some(idler) = &mut drive.idler {
        changed |= edit_attachment(ui, ("idler", tr("kinematics.idler")), &mut idler.centre, four_bar, false, lang, tr);
        changed |= pitch_circle(ui, "kinematics.idler", &mut idler.radius_mm, &mut idler.side, lang, tr);
    }
    changed
}

fn pitch_circle(ui: &mut Ui, key: &str, radius: &mut f64, side: &mut TangentSide, lang: Lang, tr: &Text) -> bool {
    let label = ui.label(tr(key));
    let mut right = matches!(side, TangentSide::Right);
    let old = right;
    let changed = ui
        .horizontal_wrapped(|ui| {
            let changed =
                number(ui, lang, radius, 0.25, " mm").labelled_by(label.id).on_hover_text(tr("kinematics.pitch_radius")).changed();
            let options = [(false, tr("kinematics.side.left")), (true, tr("kinematics.side.right"))];
            list(ui, key, &mut right, &options).labelled_by(label.id).on_hover_text(tr("kinematics.tangent_side"));
            changed
        })
        .inner;
    if old != right {
        *side = if right { TangentSide::Right } else { TangentSide::Left };
    }
    changed || old != right
}

/// A short list of named options.
fn list<T: PartialEq + Copy>(ui: &mut Ui, key: &str, value: &mut T, options: &[(T, &str)]) -> egui::Response {
    let shown = options.iter().find(|(option, _)| option == value).map_or("", |(_, name)| name);
    let combo = ComboBox::from_id_salt(key).selected_text(shown);
    widgets::drop_down(ui, combo, None, &mut |ui, _| {
        for (option, name) in options {
            let row = ui.selectable_value(value, *option, *name);
            widgets::list_row(&row, value == option);
        }
    })
    .response
}
