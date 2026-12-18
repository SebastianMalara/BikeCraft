//! The beginner size guide (#196): which starter size to begin from, from the
//! rider's height and inseam. Shown on the metal starter cards of Start and in
//! the bike wizard.
//!
//! It adds no geometry: it compares the inseam with the standover height the
//! core solves for each starter size, aiming for [`CLEARANCE_MM`] of room, and
//! estimates a missing inseam from height with the core's ANSUR II model. It is
//! approximate, says so, and depends on frame type and fit goals.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use bikecraft_core::{anthropometry, geometry, models, projects, Resources};

use crate::i18n::Lang;
use crate::settings::Units;

/// The metal starter families (archetypes), each with S, M and L.
pub const FAMILIES: [&str; 6] =
    ["endurance_road", "aluminium_gravel", "steel_bikepacking", "trail_hardtail", "city_diamond", "loaded_touring"];
/// Starter sizes, smallest first.
pub const SIZES: [&str; 3] = ["S", "M", "L"];
/// Standover room the guide aims for between the top tube and the inseam, mm.
pub const CLEARANCE_MM: f64 = 50.0;

pub fn starter_id(family: &str, size: usize) -> String {
    format!("metal_{family}_{}", SIZES[size].to_ascii_lowercase())
}

/// Where a rider's inseam falls among the sizes of one family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Within,
    /// Even the smallest size leaves less than half the aimed room.
    BelowSmallest,
    /// Beyond the largest size by more than one size step.
    AboveLargest,
}

/// The approximate size suggestion (#196).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    /// Index in [`SIZES`].
    pub suggested: usize,
    pub inseam_mm: f64,
    /// The inseam was estimated from height (ANSUR II, no reference group).
    pub estimated: bool,
    /// Inseam minus standover per size, mm (negative: the top tube is higher).
    pub clearance_mm: [f64; 3],
    pub fit: Fit,
}

/// The inseam the core's ANSUR II height model gives for `height_mm` (no
/// reference group), inside the sample's stature range.
pub fn estimated_inseam(height_mm: f64) -> Option<f64> {
    let group = anthropometry::group_data(None);
    if !(group.stature_min_mm..=group.stature_max_mm).contains(&height_mm) {
        return None;
    }
    let model = group.from_height.get("inseam_mm")?;
    Some(anthropometry::round_mm(model.intercept_mm + model.slope * height_mm))
}

/// Suggest the size whose standover is closest to the inseam less [`CLEARANCE_MM`].
/// A measured inseam wins; otherwise it is estimated from height.
pub fn guide(standovers: [f64; 3], height_mm: Option<f64>, inseam_mm: Option<f64>) -> Option<Guide> {
    let (inseam, estimated) = match (inseam_mm, height_mm.and_then(estimated_inseam)) {
        (Some(measured), _) => (measured, false),
        (None, Some(estimate)) => (estimate, true),
        (None, None) => return None,
    };
    let target = inseam - CLEARANCE_MM;
    let suggested =
        (0..SIZES.len()).min_by(|&a, &b| (standovers[a] - target).abs().total_cmp(&(standovers[b] - target).abs())).unwrap_or(1);
    let clearance_mm = standovers.map(|s| inseam - s);
    let step = standovers[2] - standovers[1];
    let fit = if clearance_mm[0] < CLEARANCE_MM / 2.0 {
        Fit::BelowSmallest
    } else if target - standovers[2] > step {
        Fit::AboveLargest
    } else {
        Fit::Within
    };
    Some(Guide { suggested, inseam_mm: inseam, estimated, clearance_mm, fit })
}

/// The approximate inseam range each size of a family suits: from halfway to the
/// smaller size to halfway to the larger one, plus [`CLEARANCE_MM`]. The ends are open.
pub fn inseam_ranges(standovers: [f64; 3]) -> [(Option<f64>, Option<f64>); 3] {
    let mid = |a: usize, b: usize| (standovers[a] + standovers[b]) / 2.0 + CLEARANCE_MM;
    [(None, Some(mid(0, 1))), (Some(mid(0, 1)), Some(mid(1, 2))), (Some(mid(1, 2)), None)]
}

/// The standover height the core solves for a starter, mm (cached: starters do not change).
pub fn standover(resources: &Resources, preset: &str) -> Option<f64> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<f64>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(v) = cache.lock().ok().and_then(|c| c.get(preset).copied()) {
        return v;
    }
    let value = projects::new(preset, None, resources)
        .ok()
        .and_then(|d| models::frame_spec(&d["geometry"]).ok())
        .and_then(|spec| geometry::solve(&spec, resources).ok())
        .and_then(|g| g["ground_metrics"]["standover_mm"].as_f64());
    if let Ok(mut c) = cache.lock() {
        c.insert(preset.to_owned(), value);
    }
    value
}

/// The S, M and L standovers of a metal starter family.
pub fn family_standovers(resources: &Resources, family: &str) -> Option<[f64; 3]> {
    Some([
        standover(resources, &starter_id(family, 0))?,
        standover(resources, &starter_id(family, 1))?,
        standover(resources, &starter_id(family, 2))?,
    ])
}

/// A metal starter's family and size index, from its id.
pub fn metal_size(id: &str) -> Option<(&'static str, usize)> {
    FAMILIES.iter().find_map(|family| (0..SIZES.len()).find(|&s| starter_id(family, s) == id).map(|s| (*family, s)))
}

/// A length as the guide shows it: to 10 mm, or to half an inch.
pub fn length(lang: Lang, units: Units, mm: f64) -> String {
    format!("{} {}", number(lang, units, mm), units.suffix())
}

/// The number alone, rounded as [`length`] rounds it.
fn number(lang: Lang, units: Units, mm: f64) -> String {
    match units {
        Units::Millimetres => lang.number((mm / 10.0).round() * 10.0, 0),
        Units::Inches => lang.number((units.show(mm) * 2.0).round() / 2.0, 2),
    }
}

/// The line a metal starter card shows under its description (#196).
pub fn card_line(lang: Lang, units: Units, resources: &Resources, id: &str) -> Option<String> {
    let (family, size) = metal_size(id)?;
    let range = inseam_ranges(family_standovers(resources, family)?)[size];
    Some(match range {
        (None, Some(to)) => lang.f("startWizard.card.upTo", &[("value", &length(lang, units, to))]),
        (Some(from), None) => lang.f("startWizard.card.from", &[("value", &length(lang, units, from))]),
        (Some(from), Some(to)) => {
            lang.f("startWizard.card.range", &[("from", &number(lang, units, from)), ("to", &length(lang, units, to))])
        }
        (None, None) => return None,
    })
}
