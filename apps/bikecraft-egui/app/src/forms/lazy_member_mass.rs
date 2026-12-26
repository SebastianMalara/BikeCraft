//! On-demand canonical eight-member mass report, split out of the WASM startup
//! module into `parts/bikecraft_parts_bg.<hash>.wasm`.
//! Reach it only through [`super::member_mass_door`].
use bikecraft_core::{joining::Cause, member_mass};
use serde_json::Value;

use crate::app::BikeCraftApp;
use crate::forms::{Ctx, Form};
use crate::i18n::Lang;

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

/// The estimate with its number: a positive weight under a gram never reads 0 g.
fn weight(lang: Lang, grams: f64, decimals: usize) -> String {
    if grams > 0.0 && grams < 1.0 {
        lang.t("diagram.mass.under_gram").to_owned()
    } else {
        lang.f("section.mass", &[("mass", &lang.number(grams, decimals))])
    }
}

/// What a tube weight counts, after the number: the same words whether the
/// alloy was chosen or deduced.
#[inline(never)]
pub(super) fn with_scope(lang: Lang, estimate: &mut String) {
    estimate.push_str(&format!(" · {}", lang.t("diagram.mass.scope")));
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
            let mut value = format!("{} · {alloy}", weight(lang, g, 1));
            with_scope(lang, &mut value);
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
        *estimate = weight(c.lang, g, 0);
        if let Some(alloy) = alloy_label(c.lang, row) {
            estimate.push_str(&format!(" · {alloy}"));
            with_scope(c.lang, estimate);
        }
    } else if let Some(reason) = row["unavailable_reason"].as_str() {
        *estimate = format!("{} · {}", c.lang.t("diagram.mass.unavailable"), reason_label(c.lang, reason));
    }
    *conflict_note = conflict_summary(c.lang, &row["conflict"]);
}

/// Word one joining diagnostic for the joint sheet and its PDF, keeping the
/// core's `code` and `message` untouched for contract parity. `subject` is
/// what the core says the diagnostic is about ([`Cause::subjects`]).
#[inline(never)]
pub(super) fn joint_diagnostic(lang: Lang, joint: &Value, diag: &Value, subject: &str) -> String {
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
        _ => diag["message"].as_str().unwrap_or_default().to_owned(),
    }
}

/// Why a joint's automatic filler was withheld ([`Cause::withheld`]).
#[inline(never)]
pub(super) fn filler_reason(lang: Lang, withheld: &str) -> String {
    lang.t(&format!("diagram.mass.filler.{withheld}")).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weight_under_a_gram_never_reads_zero() {
        assert_eq!(weight(Lang::It, 0.4, 0), "< 1 g (stima)");
        assert_eq!(weight(Lang::It, 0.04, 1), "< 1 g (stima)");
        assert_eq!(weight(Lang::It, 1.2, 0), "≈ 1 g (stima)");
    }
}
