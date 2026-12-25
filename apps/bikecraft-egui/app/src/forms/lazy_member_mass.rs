//! On-demand canonical eight-member mass report, split out of the WASM startup
//! module into `parts/bikecraft_parts_bg.<hash>.wasm`.
//! Reach it only through [`super::member_mass_door`].
use bikecraft_core::member_mass;
use serde_json::Value;

use crate::app::BikeCraftApp;
use crate::forms::{Ctx, Form};
use crate::i18n::Lang;

fn material_label(lang: Lang, id: &str) -> String {
    let key = format!("diagram.mass.material.{id}");
    lang.find(&key).map(str::to_owned).unwrap_or_else(|| lang.t(&format!("tube.authored.material.{id}")).to_owned())
}

fn basis_label(lang: Lang, id: &str) -> &str {
    match id {
        "modelled_stock" => lang.t("diagram.mass.basis.modelled_stock"),
        "modelled_with_cuts" => lang.t("diagram.mass.basis.modelled_with_cuts"),
        _ => lang.t("section.missing"),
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

#[inline(never)]
pub(super) fn report(app: &BikeCraftApp) -> Result<Value, String> {
    member_mass::report_for_document(&app.doc().document, app.engine.resources()).map_err(|e| e.message)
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
    let Some(mrow) = find_row(rep, &ctx.app.doc().document, role) else {
        return;
    };
    let lang = ctx.lang;
    let val = match mrow["mass_g"].as_f64() {
        Some(g) => {
            let basis = basis_label(lang, mrow["basis"].as_str().unwrap_or_default());
            format!("{} · {basis}", lang.f("section.mass", &[("mass", &format!("{g:.1}"))]))
        }
        None => reason_label(lang, mrow["unavailable_reason"].as_str().unwrap_or_default()).to_owned(),
    };
    form.info("member.mass", &ctx.t("strip.loads"), val);
    if let Some(note) = conflict_summary(lang, &mrow["conflict"]) {
        form.notes.push(format!("⚠ {note}"));
    }
}

#[inline(never)]
pub(super) fn fill_inspector_mass(
    c: &Ctx,
    role: &str,
    missing: &str,
    rep: &Value,
    estimate: &mut String,
    conflict_note: &mut Option<String>,
) {
    let Some(row) = find_row(rep, &c.app.doc().document, role) else {
        return;
    };
    if let Some(v) = row["mass_g"].as_f64() {
        *estimate = c.lang.f("section.mass", &[("mass", &format!("{v:.0}"))]);
        if let Some(m) = row["material"].as_str() {
            estimate.push_str(&format!(" · {}", material_label(c.lang, m)));
        }
    } else if let Some(reason) = row["unavailable_reason"].as_str() {
        *estimate = format!("{missing} · {}", reason_label(c.lang, reason));
    }
    *conflict_note = conflict_summary(c.lang, &row["conflict"]);
}
