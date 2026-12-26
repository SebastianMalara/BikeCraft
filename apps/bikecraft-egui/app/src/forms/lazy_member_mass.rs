//! On-demand canonical eight-member mass report, split out of the WASM startup
//! module into `parts/bikecraft_parts_bg.<hash>.wasm`.
//! Reach it only through [`super::member_mass_door`].
use bikecraft_core::{joining::Cause, member_mass};
use std::collections::BTreeMap;

use bikecraft_ui_kit::widgets;
use serde_json::Value;

use crate::a11y::Announcements;
use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{self, Status};
use crate::forms::member_mass_door::Chosen;
use crate::forms::officina::{array, member_label};
use crate::forms::{Ctx, Form};
use crate::i18n::{Lang, estimate_g};

fn material_label(lang: Lang, id: &str) -> String {
    let key = format!("diagram.mass.material.{id}");
    lang.find(&key).map(str::to_owned).unwrap_or_else(|| lang.t(&format!("tube.authored.material.{id}")).to_owned())
}

/// A joint participant: a member, or the dropout a stay ends in.
fn participant_label(lang: Lang, id: &str) -> String {
    match id {
        "dropout_left" | "dropout_drive" => lang.t(&format!("diagram.mass.member.{id}")).to_owned(),
        _ => crate::forms::officina::member_label(lang, id),
    }
}

fn reason_label(lang: Lang, id: &str) -> &str {
    match id {
        "unknown_material_density" => lang.t("diagram.mass.reason.unknown_material_density"),
        "invalid_head_tube_dimensions" => lang.t("diagram.mass.reason.invalid_head_tube_dimensions"),
        "loft_volume_absent" => lang.t("diagram.mass.reason.loft_volume_absent"),
        "unresolved_stay_dimensions" => lang.t("diagram.mass.reason.unresolved_stay_dimensions"),
        "no_rear_triangle_stays" => lang.t("diagram.mass.reason.no_rear_triangle_stays"),
        "invalid_bridge_inner_axes" => lang.t("diagram.mass.reason.invalid_bridge_inner_axes"),
        "unresolved_bridge_dimensions" => lang.t("diagram.mass.reason.unresolved_bridge_dimensions"),
        "legacy_long_john_cad_proxy_section" => lang.t("diagram.mass.reason.legacy_long_john_cad_proxy_section"),
        "unresolved_steering_column_dimensions" => lang.t("diagram.mass.reason.unresolved_steering_column_dimensions"),
        _ => lang.t("diagram.mass.reason.geometry_unavailable"),
    }
}

/// What a tube weight counts, after the number: the same words whether the
/// alloy was chosen or deduced.
#[inline(never)]
pub(super) fn with_scope(lang: Lang, cuts_off: bool, estimate: &mut String) {
    let key = if cuts_off { "diagram.mass.scope_cut" } else { "diagram.mass.scope" };
    estimate.push_str(&format!(" · {}", lang.t(key)));
}

/// The alloy, and whether the user chose it or it comes from the tube.
fn alloy_label(lang: Lang, row: &Value) -> Option<String> {
    let material = row["material"].as_str()?;
    let key = if row["material_source"] == "chosen" { "diagram.mass.alloy.chosen" } else { "diagram.mass.alloy.inferred" };
    Some(lang.f(key, &[("material", &material_label(lang, material))]))
}

#[inline(never)]
pub(super) fn report(app: &BikeCraftApp, document: &Value) -> Result<Value, String> {
    member_mass::report_for_document(document, app.engine.resources()).map_err(|e| e.message)
}

#[inline(never)]
pub(super) fn joint_causes(app: &BikeCraftApp, document: &Value) -> std::collections::BTreeMap<String, Cause> {
    // A document the core cannot read has no joint rows to word either.
    member_mass::joint_causes(document, app.engine.resources()).unwrap_or_default()
}

#[inline(never)]
pub(super) fn find_row<'a>(report: &'a Value, document: &Value, id: &str) -> Option<&'a Value> {
    let role = member_mass::member_role_id_for_document(document, id);
    report["members"].as_array()?.iter().find(|row| row["member"] == role)
}

#[inline(never)]
pub(super) fn conflict_summary(lang: Lang, conflict: &Value) -> Option<String> {
    let chosen = conflict["chosen"].as_str()?;
    let stock = conflict["stock_alloy"].as_str()?;
    let sku = conflict["stock_code"].as_str().unwrap_or("—");
    Some(
        lang.f(
            "diagram.mass.conflict",
            &[("chosen", &material_label(lang, chosen)), ("stock", &material_label(lang, stock)), ("sku", sku)],
        ),
    )
}

#[inline(never)]
pub(super) fn fill_workshop_mass(ctx: &Ctx, role: &str, rep: &Value, form: &mut Form) {
    let Some(row) = find_row(rep, &ctx.app.doc().document, role) else {
        return;
    };
    let lang = ctx.lang;
    let value = match row["mass_g"].as_f64() {
        Some(g) => {
            let alloy = alloy_label(lang, row).unwrap_or_default();
            let mut value = format!("{} · {alloy}", estimate_g(lang, g, 1));
            with_scope(lang, false, &mut value);
            if row["material"] == "carbon" {
                value = format!("{value} · {}", lang.t("diagram.mass.nominal_carbon"));
            }
            value
        }
        None => reason_label(lang, row["unavailable_reason"].as_str().unwrap_or_default()).to_owned(),
    };
    form.info("member.mass", lang.t("diagram.mass.label"), value);
    if let Some(note) = conflict_summary(lang, &row["conflict"]) {
        form.notes.push(format!("⚠ {note}"));
    }
}

#[inline(never)]
pub(super) fn fill_inspector_mass(c: &Ctx, role: &str, rep: &Value, estimate: &mut String, conflict_note: &mut Option<String>) {
    let Some(row) = find_row(rep, &c.app.doc().document, role) else {
        return;
    };
    if let Some(g) = row["mass_g"].as_f64() {
        *estimate = estimate_g(c.lang, g, 0);
        if let Some(alloy) = alloy_label(c.lang, row) {
            estimate.push_str(&format!(" · {alloy}"));
            with_scope(c.lang, false, estimate);
        }
    } else if let Some(reason) = row["unavailable_reason"].as_str() {
        *estimate = format!("{} · {}", c.lang.t("diagram.mass.unavailable"), reason_label(c.lang, reason));
    }
    *conflict_note = conflict_summary(c.lang, &row["conflict"]);
}

/// Word one joining diagnostic for the joint sheet and its PDF, keeping the
/// core's `code` and `message` untouched for contract parity. `subject` is
/// what the core says the diagnostic is about ([`Cause::subjects`]).
fn joint_diagnostic(lang: Lang, joint: &Value, diag: &Value, subject: &str) -> String {
    let jname = crate::forms::officina::joint_name(lang, joint["id"].as_str().unwrap_or_default());
    match diag["code"].as_str() {
        Some("incompatible_material") => {
            let method_id = joint["method"].as_str().unwrap_or_default();
            let method = lang.find(&format!("joints.method.{method_id}")).unwrap_or(method_id);
            lang.f(
                "diagram.mass.diag.incompatible_material",
                &[("joint", &jname), ("method", method), ("material", &material_label(lang, subject))],
            )
        }
        Some("dissimilar_metals") => {
            let metals: Vec<String> = joint["materials"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|m| *m != "carbon")
                .map(|m| material_label(lang, m))
                .collect();
            lang.f("diagram.mass.diag.dissimilar_metals", &[("joint", &jname), ("materials", &metals.join(", "))])
        }
        Some("filler_mismatch") => {
            let filler = joint["parameters"]["filler_alloy"]["value"].as_str().unwrap_or("—");
            lang.f(
                "diagram.mass.diag.filler_mismatch",
                &[("joint", &jname), ("filler", filler), ("material", &material_label(lang, subject))],
            )
        }
        Some("unknown_material") => {
            lang.f("diagram.mass.diag.unknown_material", &[("joint", &jname), ("member", &participant_label(lang, subject))])
        }
        _ => format!("{jname}: {}", lang.t("joints.materialWarnings")),
    }
}

/// Why a joint's automatic filler was withheld ([`Cause::withheld`]).
#[inline(never)]
pub(super) fn filler_reason(lang: Lang, withheld: &str) -> String {
    lang.t(&format!("diagram.mass.filler.{withheld}")).to_owned()
}

/// Each diagnostic of `joint` as a line, then its stock conflicts when asked.
#[inline(never)]
pub(super) fn joint_warnings(lang: Lang, joint: &Value, causes: &BTreeMap<String, Cause>, conflicts: bool) -> Vec<String> {
    let id = joint["id"].as_str().unwrap_or_default();
    let mut out = Vec::new();
    for (i, d) in array(&joint["diagnostics"]).iter().enumerate() {
        // Every diagnostic gets a line: without its cause, the general one.
        out.push(match causes.get(id).and_then(|c| c.subjects.get(i)) {
            Some(subject) => joint_diagnostic(lang, joint, d, subject),
            None => general(lang, id),
        });
    }
    for conflict in array(&joint["material_conflicts"]).iter().filter(|_| conflicts) {
        if let Some(note) = conflict_summary(lang, conflict) {
            let member = member_label(lang, conflict["member"].as_str().unwrap_or_default());
            out.push(format!("{member}: {note}"));
        }
    }
    out
}

fn general(lang: Lang, joint: &str) -> String {
    format!("{}: {}", crate::forms::officina::joint_name(lang, joint), lang.t("joints.materialWarnings"))
}

/// The alloy, stock and conflict a chosen material puts in a procurement line.
#[inline(never)]
pub(super) fn chosen(lang: Lang, workshop: &Value, document: &Value, id: &str) -> Chosen {
    let row = find_row(&workshop["member_masses"], document, id).filter(|row| row["material_source"] == "chosen");
    let Some(row) = row else { return Chosen::default() };
    let text = |key: &str| row[key].as_str().map(str::to_owned);
    Chosen {
        material: text("material"),
        stock_code: text("stock_code"),
        stock_source: text("stock_source"),
        conflict: conflict_summary(lang, &row["conflict"]),
    }
}

/// The same announcement and keyboard rules as a waiting panel: said once,
/// Retry takes the keyboard after a failure, and `zip` takes it back.
#[inline(never)]
pub(super) fn sizes_wait(
    announcements: &mut Announcements,
    ui: &mut egui::Ui,
    lang: Lang,
    held: Option<(Status, String)>,
    zip: &egui::Response,
) {
    let id = egui::Id::unique("sizes-held");
    let Some((state, line)) = held else {
        if ui.data_mut(|d| d.remove_temp::<bool>(id)).is_some() {
            zip.request_focus();
        }
        return;
    };
    let failed = state == Status::Failed;
    let changed = announcements.deferred(id, failed, &line);
    ui.label(line);
    if failed {
        ui.data_mut(|d| d.insert_temp(id, true));
        let retry = widgets::button(ui, lang.t("parts.retry"), widgets::Kind::Quiet, true);
        if changed {
            retry.request_focus();
        }
        if retry.clicked() {
            deferred::retry_module();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A diagnostic without its cause, or with an unknown code, still gets the
    /// general translated line: never dropped, never the core's sentence.
    #[test]
    fn every_diagnostic_gets_a_translated_line() {
        let joint = serde_json::json!({"id": "top_head", "diagnostics": [
            {"code": "new_code", "message": "raw English"},
            {"code": "incompatible_material", "message": "raw English"},
        ]});
        let cause = Cause { subjects: vec![String::new()], withheld: None };
        let causes = BTreeMap::from([("top_head".to_owned(), cause)]);
        let line = general(Lang::It, "top_head");
        assert_eq!(joint_warnings(Lang::It, &joint, &causes, true), [line.clone(), line]);
    }
}
