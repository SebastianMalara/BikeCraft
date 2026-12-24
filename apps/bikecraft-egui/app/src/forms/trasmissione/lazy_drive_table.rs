//! The gear table, built with its drawing in the deferred module ([`super::drive_door`]).
use super::*;

/// The gear table's cadence: the text shown and its value within the core's bounds.
/// It starts from the saved one; what is typed instead stays with this project's tab
/// (egui's memory, never the document).
fn table_cadence(c: &Ctx, saved: Option<f64>) -> (String, Option<f64>) {
    let start = c.lang.number(saved.unwrap_or(90.0), 3);
    let id = egui::Id::NULL.with(("gear-cadence", c.app.doc().id));
    let mut text = c.app.ctx.data(|d| d.get_temp::<String>(id));
    // An untouched field follows the project after Undo or an edit from elsewhere.
    if let Some((draft, _)) = typed(c, "gear_table", "cadence_rpm").filter(|(draft, base)| draft != base || text.is_some()) {
        text = Some(draft.to_owned());
        c.app.ctx.data_mut(|d| d.insert_temp(id, draft.to_owned()));
    }
    let text = text.unwrap_or(start);
    let rpm = crate::forms::parse(c.units, Unit::Plain, &text).filter(in_cadence_range);
    (text, rpm)
}

fn in_cadence_range(rpm: &f64) -> bool {
    (0.0..=300.0).contains(rpm)
}

#[inline(never)]
pub(super) fn build(c: &Ctx, f: &mut Form) {
    let drivetrain = drive(c);
    let metrics = &c.scene()["drivetrain"]["metrics"];
    let selected = &metrics["selected"];
    let gear = &selected["internal_gear_index"];
    let saved = drivetrain["cadence_rpm"].as_f64().filter(in_cadence_range);
    let (text, cadence) = table_cadence(c, saved);
    let rpm = cadence.map_or("—".into(), |n| c.lang.number(n, 3));
    let speed_at = c.lang.f("drive.speedAt", &[("cadence", &rpm)]);
    // Ratio, metres per crank turn and km/h; a value the core does not give is a dash.
    let results = |e: &Value| {
        let rollout = e["rollout_mm"].as_f64();
        let speed = if cadence == saved { e["speed_kph"].as_f64() } else { rollout.zip(cadence).map(|(mm, rpm)| mm * rpm * 60.0 / 1e6) };
        let shown = |v: Option<f64>, digits, unit: &str| v.map_or("—".into(), |v| format!("{}\u{a0}{unit}", c.lang.number(v, digits)));
        [
            decimal(c.lang, &e["ratio"], 2),
            shown(rollout.map(|mm| mm / 1000.0), 2, "m"),
            shown(speed.filter(|_| cadence.is_some()), 1, "km/h"),
        ]
    };
    f.diagram = Some("guide_gears");
    let mut field = Field::new("cadence_rpm", c.t("drive.cadence_rpm"), Kind::Number { unit: Unit::Plain, min: None, max: None }, text);
    if cadence.is_none() {
        field.error = Some(c.lang.f("geometry.range.closed", &[("field", &field.label), ("min", "0"), ("max", "300")]));
    }
    // Instant: the table follows the typing and nothing waits for Apply.
    f.push(field.behaviour(Behaviour::Instant).letter('A'));
    let labels = [("ratio", c.t("drive.ratio")), ("rollout", c.t("drive.rollout")), ("speed", speed_at.clone())];
    let numbers = ('B'..='D')
        .zip(labels)
        .zip(results(selected))
        .map(|((letter, (key, label)), value)| Field::new(key, label, Kind::Info, value).letter(letter));
    let mut columns = vec![c.t("drive.cog")];
    let rings = array(&drivetrain["chainrings"]);
    columns.extend(rings.iter().map(|r| c.lang.f("drive.gearTeeth", &[("count", &value(&r["teeth"]))])));
    let result = array(&metrics["combinations"]);
    let rows = array(&drivetrain["cassette"])
        .iter()
        .enumerate()
        .map(|(i, cog)| {
            let mut row = vec![c.lang.f("drive.gearTeeth", &[("count", &value(&cog["teeth"]))])];
            row.extend((0..rings.len()).map(|r| {
                let entry = result.iter().find(|e| &e["internal_gear_index"] == gear && e["cog_index"] == i && e["chainring_index"] == r);
                entry.map_or_else(
                    || "—".into(),
                    |e| {
                        let active = if selected["cog_index"] == i && selected["chainring_index"] == r { "● " } else { "" };
                        let evidence = if e["internal_ratio_provenance"] == "third_party" {
                            format!(" · {}", c.t("catalogEvidence.unofficial"))
                        } else {
                            String::new()
                        };
                        let [ratio, rollout, speed] = results(e);
                        format!("{active}{ratio} · {rollout}\n{speed}{evidence}")
                    },
                )
            }));
            row
        })
        .collect();
    let gear = gear.as_u64().map(|gear| format!("{} {}", c.t("driveWizard.gear"), gear + 1));
    let table = Field::new("ratios", "", Kind::Table { columns, rows }, "");
    if crate::form_ui::short_screen(&c.app.ctx) {
        // The gears come first, right under the cadence; their units say what they are.
        f.fields[0].hint = gear;
        f.push(table);
        f.fields.extend(numbers);
    } else {
        f.fields.extend(numbers);
        f.heading(&[Some(c.t("drive.tableCaption")), Some(speed_at), gear].into_iter().flatten().collect::<Vec<_>>().join(" · "));
        f.push(table);
    }
}
