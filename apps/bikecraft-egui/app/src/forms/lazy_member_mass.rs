//! On-demand canonical eight-member mass report, split out of the WASM startup
//! module into `parts/bikecraft_parts_bg.<hash>.wasm`.
//! Reach it only through [`super::member_mass_door`].
use bikecraft_core::member_mass;
use serde_json::Value;

use crate::app::BikeCraftApp;
use crate::forms::{Ctx, Form};

#[inline(never)]
pub(super) fn report(app: &BikeCraftApp) -> Result<Value, String> {
    member_mass::report_for_document(&app.doc().document, app.engine.resources()).map_err(|e| e.message)
}

#[inline(never)]
pub(super) fn find_row<'a>(report: &'a Value, id: &str) -> Option<&'a Value> {
    let role = member_mass::member_role_id(id);
    report["members"].as_array()?.iter().find(|row| row["member"] == role)
}

#[inline(never)]
pub(super) fn conflict_summary(conflict: &Value) -> Option<String> {
    let chosen = conflict["chosen"].as_str()?;
    let stock = conflict["stock_alloy"].as_str()?;
    let sku = conflict["stock_code"].as_str().unwrap_or("—");
    Some(format!("choice {chosen} vs stock {stock} (SKU {sku})"))
}

#[inline(never)]
pub(super) fn fill_workshop_mass(ctx: &Ctx, role: &str, rep: &Value, form: &mut Form) {
    let Some(mrow) = find_row(rep, role) else {
        return;
    };
    let lang = ctx.lang;
    let val = match mrow["mass_g"].as_f64() {
        Some(g) => format!("{} · {}", lang.f("section.mass", &[("mass", &format!("{g:.1}"))]), mrow["basis"].as_str().unwrap_or_default()),
        None => format!("{} · {}", lang.t("section.materialUnknown"), mrow["unavailable_reason"].as_str().unwrap_or_default()),
    };
    form.info("member.mass", &ctx.t("strip.loads"), val);
    if let Some(note) = conflict_summary(&mrow["conflict"]) {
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
    let Some(row) = find_row(rep, role) else {
        return;
    };
    if let Some(v) = row["mass_g"].as_f64() {
        *estimate = c.lang.f("section.mass", &[("mass", &format!("{v:.0}"))]);
        if let Some(m) = row["material"].as_str() {
            estimate.push_str(&format!(" · {}", c.t(&format!("tube.authored.material.{m}"))));
        }
    } else if let Some(reason) = row["unavailable_reason"].as_str() {
        *estimate = format!("{missing} · {reason}");
    }
    *conflict_note = conflict_summary(&row["conflict"]);
}
