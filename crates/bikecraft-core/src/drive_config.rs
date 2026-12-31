//! The drivetrain configurator's plan: a front stage times a rear stage, the
//! mixes a chain or a belt allows, the manufacturers' published limits, the gear
//! table, short part lists and belt sizing.
//!
//! Everything here is pure: the host passes the catalogue records it shows and
//! gets back findings, filters and numbers. The published limits that the main
//! catalogue does not carry live in `drive_config_v1.json`, with a source per
//! record.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::f64::consts::TAU;
use std::sync::OnceLock;

/// What turns the cranks' motion into the front sprocket's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Front {
    /// One to three chainrings (a single front ring or sprocket included).
    #[default]
    Rings,
    /// A bottom-bracket gearbox (Pinion, Effigear) with one front sprocket.
    Gearbox,
    /// A two-speed drive in the bottom bracket (Schlumpf) with its ring.
    TwoSpeed,
}

/// What the rear wheel carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rear {
    /// One cog (single speed, or behind a gearbox).
    Cog,
    /// A cassette with a rear derailleur.
    #[default]
    Cassette,
    /// An internal gear hub with one sprocket.
    Hub,
    /// A two-speed hub with a cassette (Classified Powershift).
    HubCassette,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Line {
    #[default]
    Chain,
    Belt,
}

/// One configuration as the configurator holds it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub front: Front,
    pub rear: Rear,
    pub line: Line,
    /// Chainring or front sprocket teeth.
    pub rings: Vec<u32>,
    /// Cassette or rear cog teeth.
    pub cogs: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Worth knowing; the system still fits.
    Warn,
    /// The system does not fit as configured.
    Block,
}

/// A rule's outcome: a message key with its values and, when it comes from a
/// published document, the source id.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finding {
    pub level: Level,
    pub key: &'static str,
    pub args: Vec<(&'static str, String)>,
    pub source: Option<String>,
}

impl Finding {
    fn new(level: Level, key: &'static str) -> Self {
        Self {
            level,
            key,
            args: Vec::new(),
            source: None,
        }
    }
    fn arg(mut self, name: &'static str, value: impl ToString) -> Self {
        self.args.push((name, value.to_string()));
        self
    }
    fn source(mut self, id: Option<&str>) -> Self {
        self.source = id.map(str::to_string);
        self
    }
}

static DATA: OnceLock<Value> = OnceLock::new();

/// The limits data (`drive_config_v1.json`), the one way every reader gets it. It is
/// built in, except in the egui web app (`late-drive-data`): there it arrives with the
/// late module ([`set_data`]), and only what waits for that module may ask for it.
pub fn data() -> &'static Value {
    #[cfg(feature = "count-drive-data")]
    READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(all(target_family = "wasm", feature = "late-drive-data")))]
    return DATA.get_or_init(|| {
        serde_json::from_str(include_str!("drive_config_v1.json")).expect("drive config data")
    });
    #[cfg(all(target_family = "wasm", feature = "late-drive-data"))]
    return DATA.get().unwrap_or(&Value::Null);
}

/// The fetched text of `drive_config_v1.json` (the egui web app).
#[cfg(all(target_family = "wasm", feature = "late-drive-data"))]
pub fn set_data(text: &str) -> Result<(), String> {
    let _ = DATA.set(parse_data(text)?);
    Ok(())
}

/// The fetched text, if it is this build's kind of data. The app has already checked the
/// digest the build wrote into it, so the bytes are the file this code was built with: a
/// list of required tables here would only repeat them. The version catches a build
/// whose code and data disagree.
#[cfg(any(test, all(target_family = "wasm", feature = "late-drive-data")))]
fn parse_data(text: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("drive config data: {e}"))?;
    if value["schema_version"] != 1 {
        return Err(format!("drive config data: schema version {}", value["schema_version"]));
    }
    Ok(value)
}

#[cfg(feature = "count-drive-data")]
static READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How often [`data`] was asked for: the app's proof that nothing asks before a panel.
#[cfg(feature = "count-drive-data")]
#[doc(hidden)]
pub fn reads() -> usize {
    READS.load(std::sync::atomic::Ordering::Relaxed)
}

/// A source of the bundled data by id.
pub fn source(id: &str) -> Option<&'static Value> {
    data()["sources"].as_array()?.iter().find(|s| s["id"] == id)
}

/// The published limits that apply to a catalogue product: the first `systems`
/// entry whose `ids` lists the product id or whose `id_prefixes` starts it.
pub fn limits(product: &Value) -> Option<&'static Value> {
    let id = product["id"].as_str()?;
    data()["systems"].as_array()?.iter().find(|s| {
        list(&s["ids"]).any(|v| v == id)
            || list(&s["id_prefixes"]).any(|p| p.as_str().is_some_and(|p| id.starts_with(p)))
    })
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn first_source(entry: &Value) -> Option<&str> {
    list(&entry["source_ids"]).next().and_then(Value::as_str)
}

fn catalog_source(product: &Value, field: &str) -> Option<String> {
    let sources = &product["field_sources"];
    list(&sources[field])
        .chain(list(&sources["drivetrain.fit"]))
        .chain(list(&sources["drivetrain"]))
        .chain(list(&product["source_ids"]))
        .find_map(Value::as_str)
        .map(str::to_string)
}

/// The internal ratios of a hub, gearbox or two-speed drive as output turns per
/// input turn, whatever convention its record uses (the core's own reading).
pub fn internal_ratios(product: &Value) -> Vec<f64> {
    let specs = &product["drivetrain"];
    let invert = specs["ratio_convention"] == "input_over_output";
    let mut out: Vec<f64> = list(&specs["ratios"])
        .filter_map(Value::as_f64)
        .filter(|r| r.is_finite() && *r > 0.0)
        .map(|r| if invert { r.recip() } else { r })
        .collect();
    if out.is_empty() {
        out = stepless_ends(product).map_or_else(|| vec![1.0], |(lo, hi)| vec![lo, hi]);
    }
    out
}

/// The lowest and highest ratio of a stepless hub: the published underdrive
/// and that times the catalogue's ratio range.
pub fn stepless_ends(product: &Value) -> Option<(f64, f64)> {
    if system_type(product) != "cvt_hub" {
        return None;
    }
    let range = product["drivetrain"]["ratio_range_percent"]
        .as_f64()
        .filter(|r| *r > 100.0)?;
    let low = limits(product)?["stepless_underdrive"]
        .as_f64()
        .filter(|u| *u > 0.0)?;
    Some((low, low * range / 100.0))
}

/// The system type of a product record: "hub", "cvt_hub", "gearbox", "bottom_bracket".
pub fn system_type(product: &Value) -> &str {
    product["drivetrain"]["system_type"].as_str().unwrap_or("")
}

/// Which internal-drive records a stage lists.
pub fn stage_product(front: Front, rear: Rear, product: &Value) -> bool {
    if product["kind"] != "internal_drive" {
        return false;
    }
    let classified = is_classified(product);
    match (front, rear) {
        (Front::Gearbox, _) => system_type(product) == "gearbox",
        (Front::TwoSpeed, _) => system_type(product) == "bottom_bracket",
        (_, Rear::Hub) => matches!(system_type(product), "hub" | "cvt_hub") && !classified,
        (_, Rear::HubCassette) => {
            classified && product["drivetrain"]["fit"]["single_sprocket_pair"] != true
        }
        _ => false,
    }
}

/// A Classified Powershift record.
pub fn is_classified(product: &Value) -> bool {
    [
        &product["brand"],
        &product["drivetrain"]["family"],
        &product["interfaces"]["drive_system"],
    ]
    .iter()
    .filter_map(|v| v.as_str())
    .any(|s| {
        s.to_ascii_lowercase().contains("classified")
            || s.to_ascii_lowercase().contains("powershift")
    })
}

// ----- mixes --------------------------------------------------------------------

/// Which rear stages a front stage allows with a drive line, in display order.
pub fn rear_choices(front: Front, line: Line) -> &'static [Rear] {
    match (front, line) {
        (Front::Rings, Line::Chain) => &[Rear::Cog, Rear::Cassette, Rear::Hub, Rear::HubCassette],
        (Front::Rings, Line::Belt) => &[Rear::Cog, Rear::Hub],
        (Front::Gearbox, _) => &[Rear::Cog],
        (Front::TwoSpeed, Line::Chain) => &[Rear::Cog, Rear::Cassette],
        (Front::TwoSpeed, Line::Belt) => &[],
    }
}

/// How many front rings a plan allows: (min, max).
pub fn ring_limits(front: Front, line: Line) -> (usize, usize) {
    match (front, line) {
        (Front::Rings, Line::Chain) => (1, 3),
        _ => (1, 1),
    }
}

/// How many rear cogs a stage takes: (min, max).
pub fn cog_limits(rear: Rear) -> (usize, usize) {
    match rear {
        Rear::Cog | Rear::Hub => (1, 1),
        Rear::Cassette | Rear::HubCassette => (2, 14),
    }
}

/// The structural rules: what a chain or a belt allows, before any product.
pub fn mix(plan: &Plan) -> Vec<Finding> {
    let mut out = Vec::new();
    let belt_two_speed = plan.line == Line::Belt && plan.front == Front::TwoSpeed;
    if belt_two_speed {
        out.push(Finding::new(Level::Block, "driveConfig.mix.beltTwoSpeed"));
    }
    let allowed = rear_choices(plan.front, plan.line).contains(&plan.rear);
    if !(allowed || belt_two_speed) {
        let key = match (plan.line, plan.front) {
            (Line::Belt, _) => "driveConfig.mix.beltRear",
            (_, Front::Gearbox) => "driveConfig.mix.gearboxRear",
            _ => "driveConfig.mix.oneInternalStage",
        };
        out.push(Finding::new(Level::Block, key));
    }
    let (lo, hi) = ring_limits(plan.front, plan.line);
    if !(lo..=hi).contains(&plan.rings.len()) {
        let key = if plan.line == Line::Belt {
            "driveConfig.mix.beltOneRing"
        } else if hi == 1 {
            "driveConfig.mix.oneRing"
        } else {
            "driveConfig.mix.ringCount"
        };
        out.push(Finding::new(Level::Block, key).arg("max", hi));
    }
    let (lo, hi) = cog_limits(plan.rear);
    if !(lo..=hi).contains(&plan.cogs.len()) {
        out.push(
            Finding::new(Level::Block, "driveConfig.mix.cogCount")
                .arg("min", lo)
                .arg("max", hi),
        );
    }
    out
}

/// The published limits of the chosen products for this plan: front derailleur
/// approval, minimum ratio, ring and cog limits, belt approval.
pub fn product_rules(
    plan: &Plan,
    front_product: Option<&Value>,
    rear_product: Option<&Value>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    let needs_front = matches!(plan.front, Front::Gearbox | Front::TwoSpeed);
    let needs_rear = matches!(plan.rear, Rear::Hub | Rear::HubCassette);
    if needs_front && front_product.is_none() || needs_rear && rear_product.is_none() {
        out.push(Finding::new(Level::Block, "driveConfig.rule.chooseProduct"));
    }
    let smallest_ring = plan.rings.iter().copied().min().unwrap_or(0);
    let largest_ring = plan.rings.iter().copied().max().unwrap_or(0);
    let largest_cog = plan.cogs.iter().copied().max().unwrap_or(0);
    let smallest_cog = plan.cogs.iter().copied().min().unwrap_or(0);
    for product in [front_product, rear_product].into_iter().flatten() {
        let fit = &product["drivetrain"]["fit"];
        let name = product_name(product);
        let limits = limits(product);
        if plan.rings.len() > 1 {
            let approval = limits.map_or("unknown", |l| {
                l["front_derailleur"].as_str().unwrap_or("unknown")
            });
            let source = limits.and_then(first_source);
            match approval {
                "not_approved" => out.push(
                    Finding::new(Level::Block, "driveConfig.rule.frontNotApproved")
                        .arg("product", &name)
                        .source(source),
                ),
                "approved_with_tensioner" => out.push(
                    Finding::new(Level::Warn, "driveConfig.rule.frontTensioner")
                        .arg("product", &name)
                        .source(source),
                ),
                "approved" => {}
                _ => out.push(
                    Finding::new(Level::Warn, "driveConfig.rule.frontUnknown")
                        .arg("product", &name)
                        .source(source),
                ),
            }
        }
        if plan.line == Line::Belt {
            let approval = limits.map_or("unknown", |l| l["belt"].as_str().unwrap_or("unknown"));
            let source = limits.and_then(first_source);
            match approval {
                "not_approved" => out.push(
                    Finding::new(Level::Block, "driveConfig.rule.beltNotApproved")
                        .arg("product", &name)
                        .source(source),
                ),
                "approved" => {}
                _ => out.push(
                    Finding::new(Level::Warn, "driveConfig.rule.beltUnknown")
                        .arg("product", &name)
                        .source(source),
                ),
            }
        }
        // Minimum ratio: the catalogue's primary ratio (gearboxes), else the
        // limits file (hubs: chainring over sprocket).
        let (minimum, source, level) = match fit["minimum_primary_ratio"].as_f64() {
            Some(v) => (
                Some(v),
                catalog_source(product, "drivetrain.fit.minimum_primary_ratio"),
                Level::Block,
            ),
            None => (
                limits.and_then(|l| l["min_ratio"].as_f64()),
                limits.and_then(first_source).map(str::to_string),
                // A minimum only a secondary source publishes warns.
                if limits.is_some_and(|l| l["min_ratio_level"] == "warn") {
                    Level::Warn
                } else {
                    Level::Block
                },
            ),
        };
        if let Some(minimum) = minimum.filter(|_| smallest_ring > 0 && largest_cog > 0) {
            let ratio = f64::from(smallest_ring) / f64::from(largest_cog);
            if ratio < minimum - 1e-9 {
                out.push(
                    Finding::new(level, "driveConfig.rule.minRatio")
                        .arg("product", &name)
                        .arg("ratio", format!("{ratio:.2}"))
                        .arg("min", format!("{minimum:.2}"))
                        .source(source.as_deref()),
                );
            }
        }
        if let Some(min) = fit["min_chainring_teeth"]
            .as_u64()
            .filter(|_| smallest_ring > 0)
        {
            if u64::from(smallest_ring) < min {
                out.push(
                    Finding::new(Level::Block, "driveConfig.rule.minRing")
                        .arg("product", &name)
                        .arg("teeth", smallest_ring)
                        .arg("min", min)
                        .source(
                            catalog_source(product, "drivetrain.fit.min_chainring_teeth")
                                .as_deref(),
                        ),
                );
            }
        }
        let max_cog = fit["max_cassette_teeth"]
            .as_u64()
            .or(fit["max_rear_sprocket_teeth"].as_u64());
        if let Some(max) = max_cog.filter(|_| largest_cog > 0) {
            if u64::from(largest_cog) > max {
                out.push(
                    Finding::new(Level::Block, "driveConfig.rule.maxCog")
                        .arg("product", &name)
                        .arg("teeth", largest_cog)
                        .arg("max", max)
                        .source(
                            catalog_source(product, "drivetrain.fit.max_cassette_teeth").as_deref(),
                        ),
                );
            }
        }
        if let Some(min) = limits
            .and_then(|l| l["min_rear_teeth"].as_u64())
            .filter(|_| smallest_cog > 0)
        {
            if u64::from(smallest_cog) < min {
                out.push(
                    Finding::new(Level::Block, "driveConfig.rule.minCog")
                        .arg("product", &name)
                        .arg("teeth", smallest_cog)
                        .arg("min", min)
                        .source(limits.and_then(first_source)),
                );
            }
        }
        let _ = largest_ring;
    }
    out
}

/// A product's display name: brand, family (when the model does not already
/// say it, so "Alfine" or "Speedhub" can be searched), model and variant.
pub fn product_name(r: &Value) -> String {
    let brand = r["brand"].as_str().unwrap_or("");
    let model = r["model"].as_str().or(r["name"].as_str()).unwrap_or("");
    let family = family_words(brand, r["drivetrain"]["family"].as_str().unwrap_or(""));
    let lower = model.to_lowercase();
    let family = (!family.is_empty() && !lower.contains(&family.to_lowercase())).then_some(family);
    let mut parts: Vec<String> = Vec::new();
    for part in [
        Some(brand.to_string()),
        family,
        Some(model.to_string()),
        r["variant"].as_str().map(str::to_string),
    ]
    .into_iter()
    .flatten()
    {
        if !part.is_empty() && !parts.contains(&part) {
            parts.push(part);
        }
    }
    parts.join(" ")
}

/// A family name without the brand in front, and in title case when the
/// catalogue writes it in capitals ("ALFINE INTER-11" → "Alfine Inter-11").
fn family_words(brand: &str, family: &str) -> String {
    let family = family.trim();
    let family = match family.get(..brand.len()) {
        Some(head) if !brand.is_empty() && head.eq_ignore_ascii_case(brand) => {
            family[brand.len()..].trim_start()
        }
        _ => family,
    };
    if family.chars().any(char::is_lowercase) {
        return family.to_string();
    }
    let mut out = String::with_capacity(family.len());
    let mut prev_alpha = false;
    for c in family.chars() {
        out.extend(if prev_alpha {
            c.to_lowercase().collect::<Vec<_>>()
        } else {
            vec![c]
        });
        prev_alpha = c.is_alphabetic();
    }
    out
}

// ----- gear table ---------------------------------------------------------------

/// One gear: the teeth and internal gears that make it, and its overall ratio
/// (rear wheel turns per crank turn).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Gear {
    pub ring: u32,
    pub cog: u32,
    /// The front internal gear (two-speed drive, gearbox), 0-based.
    pub front_gear: Option<usize>,
    /// The rear internal gear (hub), 0-based.
    pub rear_gear: Option<usize>,
    pub ratio: f64,
}

/// One row of the chart: the gears of one chainring (and front internal gear,
/// and the rear hub gear when the rear also has a cassette), lowest first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GearRow {
    pub ring: u32,
    pub front_gear: Option<usize>,
    pub rear_gear: Option<usize>,
    pub gears: Vec<Gear>,
    /// Step to the next gear up, in percent (one fewer than the gears).
    pub steps_pct: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct GearTable {
    pub rows: Vec<GearRow>,
    pub lowest: f64,
    pub highest: f64,
    /// Highest over lowest ratio, in percent.
    pub range_pct: f64,
    /// The rows' mean step (geometric mean per row, averaged), in percent.
    pub mean_step_pct: f64,
}

/// The combined gears of `rings` × `cogs` × the internal ratios of a front and a
/// rear stage (pass `[1.0]` for none). Rows: one per chainring and front gear;
/// when the rear has a cassette and an internal hub, one per rear hub gear too.
pub fn gear_table(rings: &[u32], cogs: &[u32], front: &[f64], rear: &[f64]) -> GearTable {
    let front_gears = front.len() > 1;
    let rear_gears = rear.len() > 1;
    let split_rear = rear_gears && cogs.len() > 1;
    let mut rows = Vec::new();
    for &ring in rings {
        for (fg, &fr) in front.iter().enumerate() {
            let groups: Vec<Option<usize>> = if split_rear {
                (0..rear.len()).map(Some).collect()
            } else {
                vec![None]
            };
            for group in groups {
                let mut gears = Vec::new();
                for &cog in cogs {
                    for (rg, &rr) in rear.iter().enumerate() {
                        if group.is_some_and(|g| g != rg) {
                            continue;
                        }
                        if cog == 0 || ring == 0 {
                            continue;
                        }
                        gears.push(Gear {
                            ring,
                            cog,
                            front_gear: front_gears.then_some(fg),
                            rear_gear: rear_gears.then_some(rg),
                            ratio: f64::from(ring) / f64::from(cog) * fr * rr,
                        });
                    }
                }
                gears.sort_by(|a, b| a.ratio.total_cmp(&b.ratio));
                let steps_pct = gears
                    .windows(2)
                    .map(|w| (w[1].ratio / w[0].ratio - 1.0) * 100.0)
                    .collect();
                rows.push(GearRow {
                    ring,
                    front_gear: front_gears.then_some(fg),
                    rear_gear: group,
                    gears,
                    steps_pct,
                });
            }
        }
    }
    let all = rows.iter().flat_map(|r| r.gears.iter().map(|g| g.ratio));
    let (lowest, highest) = all.fold((f64::INFINITY, 0.0_f64), |(lo, hi), r| {
        (lo.min(r), hi.max(r))
    });
    if rows.iter().all(|r| r.gears.is_empty()) {
        return GearTable {
            rows,
            ..GearTable::default()
        };
    }
    let means: Vec<f64> = rows
        .iter()
        .filter(|r| r.gears.len() > 1)
        .map(|r| {
            let (a, b) = (r.gears[0].ratio, r.gears[r.gears.len() - 1].ratio);
            ((b / a).powf(1.0 / (r.gears.len() - 1) as f64) - 1.0) * 100.0
        })
        .collect();
    let mean_step_pct = if means.is_empty() {
        0.0
    } else {
        means.iter().sum::<f64>() / means.len() as f64
    };
    GearTable {
        rows,
        lowest,
        highest,
        range_pct: highest / lowest * 100.0,
        mean_step_pct,
    }
}

/// What the chart's scale shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scale {
    Ratio,
    GearInches,
    /// Metres per crank turn.
    Development,
    /// km/h at the cadence.
    #[default]
    Speed,
    /// Wheel travel over pedal travel (after Sheldon Brown).
    GainRatio,
}

/// Gain ratio after Sheldon Brown (sheldonbrown.com/gain.html): the distance
/// the bike travels over the distance the pedal travels in one crank turn,
/// that is the wheel radius (tyre included) over the crank length, times the
/// combined gear ratio (chainring over cog times every internal stage).
pub fn gain_ratio(ratio: f64, wheel_radius_mm: f64, crank_mm: f64) -> f64 {
    wheel_radius_mm / crank_mm * ratio
}

/// A ratio on `scale`, for a wheel of outer diameter `wheel_mm` at `cadence`
/// rpm with cranks of `crank_mm`.
pub fn scaled(ratio: f64, scale: Scale, wheel_mm: f64, cadence: f64, crank_mm: f64) -> f64 {
    match scale {
        Scale::Ratio => ratio,
        Scale::GearInches => ratio * wheel_mm / 25.4,
        Scale::Development => ratio * wheel_mm * std::f64::consts::PI / 1000.0,
        Scale::Speed => ratio * wheel_mm * std::f64::consts::PI * cadence * 60.0 / 1e6,
        Scale::GainRatio => gain_ratio(ratio, wheel_mm / 2.0, crank_mm),
    }
}

// ----- short lists --------------------------------------------------------------

fn numbers(v: &Value) -> Vec<u32> {
    match v {
        Value::Number(n) => n.as_u64().map(|n| vec![n as u32]).unwrap_or_default(),
        Value::Array(a) => a
            .iter()
            .filter_map(Value::as_u64)
            .map(|n| n as u32)
            .collect(),
        Value::String(s) => s
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|p| p.parse().ok())
            .collect(),
        _ => Vec::new(),
    }
}

/// Cassette teeth of a record, smallest first.
pub fn cassette_teeth(r: &Value) -> Vec<u32> {
    let mut teeth = numbers(&r["drivetrain"]["cassette_teeth"]);
    if teeth.is_empty() {
        teeth = numbers(&r["interfaces"]["sprocket_teeth"]);
    }
    teeth.sort_unstable();
    teeth
}

/// Chainring teeth of a crankset record, largest first.
pub fn chainring_teeth(r: &Value) -> Vec<u32> {
    let mut teeth: Vec<u32> = numbers(&r["interfaces"]["chainring_combination"])
        .into_iter()
        .filter(|n| *n >= 8)
        .collect();
    teeth.sort_unstable_by(|a, b| b.cmp(a));
    teeth
}

/// The rear speed counts a record works with (empty when it does not say).
pub fn speeds(r: &Value) -> Vec<u32> {
    let d = &r["drivetrain"];
    let mut out = numbers(&d["rear_speeds"]);
    out.extend(numbers(&d["rear_speed_options"]));
    if out.is_empty() {
        out = numbers(&r["interfaces"]["speeds"]);
    }
    if out.is_empty() && r["kind"] == "cassette" {
        let n = cassette_teeth(r).len() as u32;
        if n > 0 {
            out.push(n);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The speed counts the speed selector offers, from the cassettes listed.
pub fn speed_counts<'a>(cassettes: impl Iterator<Item = &'a Value>) -> Vec<u32> {
    let mut out: Vec<u32> = cassettes
        .flat_map(speeds)
        .filter(|n| (2..=14).contains(n))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether a record works at `count` speeds (records that do not say pass).
pub fn fits_speed(r: &Value, count: u32) -> bool {
    let s = speeds(r);
    s.is_empty() || s.contains(&count)
}

/// Why a rear derailleur is left out of the list for this plan, if it is.
pub fn rear_derailleur_reject(r: &Value, plan: &Plan) -> Option<&'static str> {
    if !fits_speed(r, plan.cogs.len() as u32) {
        return Some("speeds");
    }
    rear_derailleur_misfit(r, plan)
}

/// Why a rear derailleur cannot take this plan's cogs and rings, leaving the
/// speed count aside. A derailleur is indexed by the shifter's cable pull times
/// its own ratio, not by the count printed on it, so a different count is a
/// warning to check (a 12-speed derailleur on an 11-speed cassette), not a
/// physical misfit like a cog beyond its largest.
pub fn rear_derailleur_misfit(r: &Value, plan: &Plan) -> Option<&'static str> {
    let d = &r["drivetrain"];
    let (Some(&small), Some(&big)) = (plan.cogs.iter().min(), plan.cogs.iter().max()) else {
        return None;
    };
    if d["largest_cog_max_teeth"]
        .as_u64()
        .is_some_and(|m| u64::from(big) > m)
    {
        return Some("largest_cog");
    }
    if d["smallest_cog_min_teeth"]
        .as_u64()
        .is_some_and(|m| u64::from(small) < m)
    {
        return Some("smallest_cog");
    }
    let ring_span = plan
        .rings
        .iter()
        .max()
        .zip(plan.rings.iter().min())
        .map_or(0, |(a, b)| a - b);
    if d["capacity_teeth"]
        .as_u64()
        .is_some_and(|c| u64::from(ring_span + big - small) > c)
    {
        return Some("capacity");
    }
    if d["max_front_difference_teeth"]
        .as_u64()
        .is_some_and(|c| u64::from(ring_span) > c)
    {
        return Some("front_difference");
    }
    if plan.rings.len() > 1 && numbers(&d["front_speeds"]).first().is_some_and(|&n| n == 1) {
        return Some("front_speeds");
    }
    None
}

/// Why a front derailleur is left out of the list for this plan, if it is.
pub fn front_derailleur_reject(r: &Value, plan: &Plan) -> Option<&'static str> {
    let d = &r["drivetrain"];
    let rings = plan.rings.len() as u64;
    if d["front_speeds"].as_u64().is_some_and(|n| n != rings) {
        return Some("front_speeds");
    }
    if plan.rear == Rear::Cassette && !fits_speed(r, plan.cogs.len() as u32) {
        return Some("speeds");
    }
    let (Some(&small), Some(&big)) = (plan.rings.iter().min(), plan.rings.iter().max()) else {
        return None;
    };
    if d["largest_ring_max_teeth"]
        .as_u64()
        .is_some_and(|m| u64::from(big) > m)
    {
        return Some("largest_ring");
    }
    if d["largest_ring_min_teeth"]
        .as_u64()
        .is_some_and(|m| u64::from(big) < m)
    {
        return Some("largest_ring");
    }
    if d["capacity_teeth"]
        .as_u64()
        .is_some_and(|c| u64::from(big - small) > c)
    {
        return Some("capacity");
    }
    None
}

/// Why a crankset is left out: its ring count or its speeds.
pub fn crankset_reject(
    r: &Value,
    rings: usize,
    speeds_wanted: Option<u32>,
) -> Option<&'static str> {
    if chainring_teeth(r).len() != rings {
        return Some("rings");
    }
    if speeds_wanted.is_some_and(|n| !fits_speed(r, n)) {
        return Some("speeds");
    }
    None
}

/// Case-insensitive match of every word of `filter` in `text`.
pub fn text_matches(text: &str, filter: &str) -> bool {
    let text = text.to_lowercase();
    filter
        .split_whitespace()
        .all(|w| text.contains(&w.to_lowercase()))
}

// ----- freehub bodies -------------------------------------------------------------

/// The freehub bodies the selector offers, in display order: (id, name).
pub fn freehub_bodies() -> Vec<(&'static str, &'static str)> {
    list(&data()["freehub_bodies"])
        .filter_map(|b| Some((b["id"].as_str()?, b["name"].as_str()?)))
        .collect()
}

/// The bodies a cassette record says it needs (more than one when it lists
/// alternatives, as "Classified CD27 / Classified CD33").
pub fn cassette_bodies(r: &Value) -> Vec<&'static str> {
    let text = r["interfaces"]["freehub"]
        .as_str()
        .or(r["interfaces"]["driver_interface"].as_str())
        .or_else(|| {
            list(&r["drivetrain"]["cassette_drivers"])
                .next()
                .and_then(Value::as_str)
        })
        .unwrap_or("");
    body_ids(text)
}

/// Read a catalogue freehub description into body ids.
pub fn body_ids(text: &str) -> Vec<&'static str> {
    let t = text.to_ascii_lowercase();
    if t.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if t.contains("cd27") {
        out.push("classified_cd27");
    }
    if t.contains("cd33") {
        out.push("classified_cd33");
    }
    if !out.is_empty() {
        return out;
    }
    let id = if t.contains("micro spline") || t.contains("microspline") {
        "microspline"
    } else if t.starts_with("sram xd (") || t.contains("xd (xdr") {
        // An XD cassette sold with the spacer that also fits XDR.
        "xd"
    } else if t.contains("xdr") {
        "xdr"
    } else if t.contains("xd") {
        "xd"
    } else if t.contains("n3w") {
        "campagnolo_n3w"
    } else if t.contains("campagnolo") {
        "campagnolo_fw"
    } else if t.contains("rvolver") {
        "rotor_rvolver"
    } else if t.contains("hg l") || t.contains("hg-l") {
        "hg_l2"
    } else if t.contains("11-speed road") || t.contains("splined 11") {
        "hg11_road"
    } else if t.contains("hg") || t.contains("splined") {
        "hg"
    } else {
        return Vec::new();
    };
    vec![id]
}

/// How a cassette that needs `cassette` sits on a `hub` body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyFit {
    Fits,
    /// Fits with the spacer or adapter the data names.
    WithSpacer,
    Mismatch,
    /// The cassette record does not say its body.
    Unknown,
}

/// Whether a cassette needing one of `cassette` fits a `hub` body.
pub fn body_fit(hub: &str, cassette: &[&str]) -> BodyFit {
    if cassette.is_empty() {
        return BodyFit::Unknown;
    }
    let known = |id: &&str| list(&data()["freehub_bodies"]).any(|b| b["id"] == *id);
    if !cassette.iter().any(known) {
        return BodyFit::Unknown;
    }
    let Some(body) = list(&data()["freehub_bodies"]).find(|b| b["id"] == hub) else {
        return BodyFit::Unknown;
    };
    if cassette.contains(&hub)
        || list(&body["accepts"]).any(|v| v.as_str().is_some_and(|id| cassette.contains(&id)))
    {
        return BodyFit::Fits;
    }
    if list(&body["accepts_with_spacer"])
        .any(|v| v.as_str().is_some_and(|id| cassette.contains(&id)))
    {
        return BodyFit::WithSpacer;
    }
    BodyFit::Mismatch
}

/// The bodies a cassette fits (directly or with a spacer): the fix offered on a mismatch.
pub fn bodies_for(cassette: &[&str]) -> Vec<&'static str> {
    freehub_bodies()
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| body_fit(id, cassette) != BodyFit::Mismatch)
        .collect()
}

/// The freehub finding for a cassette on a body. A cassette whose record names
/// no body this table knows gets a warning, whatever the hub, never a silent pass.
pub fn freehub_rule(hub: Option<&str>, cassette: &Value) -> Option<Finding> {
    let needs = cassette_bodies(cassette);
    if !needs
        .iter()
        .any(|id| list(&data()["freehub_bodies"]).any(|b| b["id"] == *id))
    {
        return Some(Finding::new(Level::Warn, "driveConfig.rule.freehubUnknown"));
    }
    let hub = hub?;
    let source = list(&data()["freehub_bodies"])
        .find(|b| b["id"] == hub)
        .and_then(first_source);
    match body_fit(hub, &needs) {
        BodyFit::Fits | BodyFit::Unknown => None,
        BodyFit::WithSpacer => Some(
            Finding::new(Level::Warn, "driveConfig.rule.freehubSpacer")
                .arg("body", body_name(hub))
                .source(source),
        ),
        BodyFit::Mismatch => {
            let fix = bodies_for(&needs)
                .into_iter()
                .map(body_name)
                .collect::<Vec<_>>()
                .join(", ");
            Some(
                Finding::new(Level::Block, "driveConfig.rule.freehubMismatch")
                    .arg("body", body_name(hub))
                    .arg("needs", fix)
                    .source(source),
            )
        }
    }
}

pub fn body_name(id: &str) -> &'static str {
    freehub_bodies()
        .into_iter()
        .find(|(b, _)| *b == id)
        .map_or("?", |(_, name)| name)
}

// ----- belt sizing ----------------------------------------------------------------

/// The Gates belt pitch.
pub const BELT_PITCH_MM: f64 = 11.0;

/// Belt teeth a centre distance needs for sprockets `front` and `rear`
/// (coplanar, 11 mm pitch): the core's sizing model.
pub fn belt_teeth_at(centre: f64, front: u32, rear: u32) -> f64 {
    let teeth = (f64::from(front), f64::from(rear));
    let radii = (teeth.0 * BELT_PITCH_MM / TAU, teeth.1 * BELT_PITCH_MM / TAU);
    crate::drivetrain::belt_pitches(centre, teeth, radii, BELT_PITCH_MM)
}

/// The centre distance at which a belt of `teeth` runs on `front` and `rear`.
pub fn belt_centre(teeth: u32, front: u32, rear: u32) -> Option<f64> {
    let minimum = f64::from(front + rear) * BELT_PITCH_MM / TAU;
    let length = f64::from(teeth) * BELT_PITCH_MM;
    if f64::from(teeth) <= belt_teeth_at(minimum + 1e-6, front, rear) {
        return None;
    }
    let (mut lo, mut hi) = (minimum + 1e-6, length);
    for _ in 0..80 {
        let mid = (lo + hi) / 2.0;
        if belt_teeth_at(mid, front, rear) < f64::from(teeth) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some((lo + hi) / 2.0)
}

/// A catalogue belt at a frame's centre distance.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BeltFit {
    pub id: String,
    pub teeth: u32,
    pub length_mm: f64,
    pub centre_mm: Option<f64>,
    /// Centre distance change from the frame's nominal one.
    pub delta_mm: Option<f64>,
    /// The adjustment range covers 10 mm shorter (to fit the belt) and 2 mm
    /// longer (to tension it) around this belt's centre distance; `None`
    /// without a known range.
    pub fits: Option<bool>,
}

/// How the frame tensions the belt, and the centre-distance range it gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tensioner {
    #[default]
    SlidingDropout,
    RockerDropout,
    EccentricBb,
    Tensioner,
    None,
}

impl Tensioner {
    pub const ALL: [Tensioner; 5] = [
        Tensioner::SlidingDropout,
        Tensioner::RockerDropout,
        Tensioner::EccentricBb,
        Tensioner::Tensioner,
        Tensioner::None,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Tensioner::SlidingDropout => "sliding_dropout",
            Tensioner::RockerDropout => "horizontal_dropout",
            Tensioner::EccentricBb => "eccentric_bb",
            Tensioner::Tensioner => "eccentric_hub",
            Tensioner::None => "none",
        }
    }
}

/// The belts of a line and how each sits at `nominal` mm with the range
/// `nominal - shorter ..= nominal + longer`; sorted by teeth, the ones that
/// cannot run at all (shorter than the sprockets) left out.
pub fn belt_fits(
    belts: &[(String, u32, f64)],
    front: u32,
    rear: u32,
    nominal: f64,
    shorter: f64,
    longer: f64,
) -> Vec<BeltFit> {
    let mut out: Vec<BeltFit> = belts
        .iter()
        .filter_map(|(id, teeth, length)| {
            let centre = belt_centre(*teeth, front, rear)?;
            let (lo, hi) = (nominal - shorter, nominal + longer);
            Some(BeltFit {
                id: id.clone(),
                teeth: *teeth,
                length_mm: *length,
                centre_mm: Some(centre),
                delta_mm: Some(centre - nominal),
                fits: Some(lo <= centre - 10.0 + 1e-7 && hi >= centre + 2.0 - 1e-7),
            })
        })
        .collect();
    out.sort_by_key(|b| b.teeth);
    out
}

/// The belts worth listing: the fitting ones and the nearest one on each side.
pub fn belt_shortlist(fits: &[BeltFit], nominal: f64) -> Vec<BeltFit> {
    if fits.is_empty() {
        return Vec::new();
    }
    let ok: Vec<usize> = fits
        .iter()
        .enumerate()
        .filter(|(_, b)| b.fits == Some(true))
        .map(|(i, _)| i)
        .collect();
    let (from, to) = match (ok.first(), ok.last()) {
        (Some(&a), Some(&b)) => (a.saturating_sub(1), (b + 1).min(fits.len() - 1)),
        _ => {
            let nearest = fits
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    let d =
                        |f: &BeltFit| f.centre_mm.map_or(f64::INFINITY, |c| (c - nominal).abs());
                    d(a.1).total_cmp(&d(b.1))
                })
                .map_or(0, |(i, _)| i);
            (nearest.saturating_sub(1), (nearest + 1).min(fits.len() - 1))
        }
    };
    fits[from..=to].to_vec()
}

/// Gates line rules the configurator checks: minimum rear sprocket teeth.
pub fn belt_line_rules(line: &str, rear: u32) -> Option<Finding> {
    let rules = list(&data()["belt_lines"]).find(|l| l["line"] == line)?;
    let min = rules["min_rear_teeth"].as_u64()?;
    (u64::from(rear) < min).then(|| {
        Finding::new(Level::Block, "driveConfig.rule.beltMinRear")
            .arg("line", line)
            .arg("teeth", rear)
            .arg("min", min)
            .source(first_source(rules))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_this_builds_kind_of_data_is_accepted() {
        assert!(super::parse_data(include_str!("drive_config_v1.json")).is_ok());
        for wrong in ["null", "{}", "[]", r#"{"schema_version":2}"#, "<!doctype html>", r#"{"schema_version":1"#] {
            assert!(super::parse_data(wrong).is_err(), "{wrong}");
        }
    }

    use super::*;
    use serde_json::json;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b}");
    }

    #[test]
    fn product_names_carry_the_family_once() {
        let name = |brand: &str, family: &str, model: &str| {
            product_name(&json!({"brand": brand, "model": model, "drivetrain": {"family": family}}))
        };
        assert_eq!(
            name("Shimano", "ALFINE INTER-11", "SG-S7001-11"),
            "Shimano Alfine Inter-11 SG-S7001-11"
        );
        assert_eq!(
            name("Shimano", "NEXUS INTER-5E", "SG-C7000-5C"),
            "Shimano Nexus Inter-5E SG-C7000-5C"
        );
        assert_eq!(
            name("Rohloff", "SPEEDHUB", "500/14"),
            "Rohloff Speedhub 500/14"
        );
        assert_eq!(
            name("Schlumpf", "Schlumpf Speed Drive", "Speed Drive"),
            "Schlumpf Speed Drive"
        );
        assert_eq!(name("Kindernay", "VII", "VII"), "Kindernay VII");
        assert!(text_matches(
            &name("Shimano", "ALFINE INTER-11", "SG-S7001-11"),
            "alfine 11"
        ));
    }

    #[test]
    fn stepless_hub_runs_from_the_published_underdrive_over_its_range() {
        let city = json!({"id": "enviolo-city-135-2025", "kind": "internal_drive",
            "drivetrain": {"system_type": "cvt_hub", "ratio_range_percent": 310}});
        let r = internal_ratios(&city);
        assert_eq!(r.len(), 2);
        close(r[0], 0.541, 1e-12);
        close(r[1], 0.541 * 3.1, 1e-12);
        // Without a published underdrive it stays one ratio.
        let other = json!({"id": "other-cvt", "drivetrain": {"system_type": "cvt_hub", "ratio_range_percent": 380}});
        assert_eq!(internal_ratios(&other), vec![1.0]);
    }

    #[test]
    fn gear_table_multiplies_rings_cogs_and_internal_ratios() {
        // 2x road: 50/34 with 11-34, no internal gears.
        let cogs = [11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30, 34];
        let t = gear_table(&[50, 34], &cogs, &[1.0], &[1.0]);
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[0].gears.len(), 12);
        close(t.lowest, 1.0, 1e-12);
        close(t.highest, 50.0 / 11.0, 1e-12);
        close(t.range_pct, 454.545, 1e-3);
        // The rows run low to high and the first step is 34/30.
        close(t.rows[0].steps_pct[0], (34.0 / 30.0 - 1.0) * 100.0, 1e-9);
        // Alfine 11 behind 50/24: one row of 11 gears, the hub's 409 % range.
        let alfine = [
            0.527, 0.681, 0.77, 0.878, 0.995, 1.134, 1.292, 1.462, 1.667, 1.888, 2.153,
        ];
        let t = gear_table(&[50], &[24], &[1.0], &alfine);
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.rows[0].gears.len(), 11);
        assert_eq!(t.rows[0].gears[6].rear_gear, Some(6));
        close(t.rows[0].gears[6].ratio, 50.0 / 24.0 * 1.292, 1e-12);
        close(t.range_pct, 2.153 / 0.527 * 100.0, 1e-9);
        close(
            t.mean_step_pct,
            ((2.153_f64 / 0.527).powf(0.1) - 1.0) * 100.0,
            1e-9,
        );
        // Hub with a 2x front: one row per ring.
        let t = gear_table(&[46, 34], &[20], &[1.0], &alfine);
        assert_eq!(t.rows.len(), 2);
        assert!(t.rows.iter().all(|r| r.gears.len() == 11));
        // Two-speed hub with a cassette: a row per hub gear.
        let t = gear_table(&[44], &[11, 13, 15], &[1.0], &[1.0, 0.686]);
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[1].rear_gear, Some(1));
        close(t.rows[1].gears[2].ratio, 44.0 / 11.0 * 0.686, 1e-12);
        // Two-speed BB drive: a row per front gear.
        let t = gear_table(&[34], &[11, 28], &[1.0, 2.5], &[1.0]);
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[1].front_gear, Some(1));
        close(t.highest, 34.0 / 11.0 * 2.5, 1e-12);
    }

    #[test]
    fn scales_follow_wheel_and_cadence() {
        // 700x28C: outer diameter 678 mm.
        close(scaled(1.0, Scale::Ratio, 678.0, 90.0, 170.0), 1.0, 1e-12);
        close(
            scaled(2.0, Scale::GearInches, 678.0, 90.0, 170.0),
            2.0 * 678.0 / 25.4,
            1e-9,
        );
        close(
            scaled(1.0, Scale::Development, 678.0, 90.0, 170.0),
            2.12999,
            1e-4,
        );
        close(
            scaled(50.0 / 11.0, Scale::Speed, 678.0, 90.0, 170.0),
            52.28,
            0.01,
        );
    }

    #[test]
    fn gain_ratio_follows_sheldon_brown() {
        // 700x25: 622 mm bead seat + 2 x 25 mm tyre = 672 mm, radius 336 mm.
        // 170 mm cranks and 50x25 give about 3.95.
        close(gain_ratio(50.0 / 25.0, 336.0, 170.0), 3.953, 1e-3);
        close(
            scaled(50.0 / 25.0, Scale::GainRatio, 672.0, 90.0, 170.0),
            3.953,
            1e-3,
        );
        // A longer crank lowers the gain ratio for the same gears.
        let by_crank: Vec<f64> = [165.0, 170.0, 172.5, 175.0]
            .iter()
            .map(|&crank| scaled(2.0, Scale::GainRatio, 672.0, 90.0, crank))
            .collect();
        assert!(by_crank.windows(2).all(|w| w[1] < w[0]), "{by_crank:?}");
        // Combined stages: a two-speed BB drive (x2.5) in front of a hub gear
        // (x1.292) multiply in, like the chainring over the cog.
        let t = gear_table(&[34], &[17], &[1.0, 2.5], &[1.0, 1.292]);
        let top = t.highest;
        close(top, 34.0 / 17.0 * 2.5 * 1.292, 1e-12);
        close(
            scaled(top, Scale::GainRatio, 672.0, 90.0, 170.0),
            336.0 / 170.0 * 34.0 / 17.0 * 2.5 * 1.292,
            1e-9,
        );
    }

    #[test]
    fn internal_ratios_read_the_convention() {
        let pinion =
            json!({"drivetrain":{"ratios":[1.82, 0.3],"ratio_convention":"input_over_output"}});
        let r = internal_ratios(&pinion);
        close(r[0], 1.0 / 1.82, 1e-12);
        close(r[1], 1.0 / 0.3, 1e-12);
        assert_eq!(internal_ratios(&json!({})), vec![1.0]);
    }

    #[test]
    fn chain_mixes_allow_hubs_with_a_front_derailleur_belts_do_not() {
        let plan = |front, rear, line, rings: &[u32], cogs: &[u32]| Plan {
            front,
            rear,
            line,
            rings: rings.to_vec(),
            cogs: cogs.to_vec(),
        };
        let blocks = |p: &Plan| {
            mix(p)
                .into_iter()
                .filter(|f| f.level == Level::Block)
                .map(|f| f.key)
                .collect::<Vec<_>>()
        };
        // Chain: hub + 2x, Classified + cassette, two-speed BB + cassette.
        assert!(blocks(&plan(
            Front::Rings,
            Rear::Hub,
            Line::Chain,
            &[46, 34],
            &[20]
        ))
        .is_empty());
        assert!(blocks(&plan(
            Front::Rings,
            Rear::HubCassette,
            Line::Chain,
            &[44],
            &[11, 13, 15]
        ))
        .is_empty());
        assert!(blocks(&plan(
            Front::TwoSpeed,
            Rear::Cassette,
            Line::Chain,
            &[34],
            &[11, 34]
        ))
        .is_empty());
        // Belt: one ring with a cog, hub or gearbox only.
        assert!(blocks(&plan(Front::Rings, Rear::Hub, Line::Belt, &[50], &[24])).is_empty());
        assert!(blocks(&plan(Front::Gearbox, Rear::Cog, Line::Belt, &[32], &[28])).is_empty());
        assert_eq!(
            blocks(&plan(Front::Rings, Rear::Hub, Line::Belt, &[46, 34], &[24])),
            ["driveConfig.mix.beltOneRing"]
        );
        assert_eq!(
            blocks(&plan(
                Front::Rings,
                Rear::Cassette,
                Line::Belt,
                &[50],
                &[11, 34]
            )),
            ["driveConfig.mix.beltRear"]
        );
        assert!(
            blocks(&plan(Front::TwoSpeed, Rear::Cog, Line::Belt, &[34], &[20]))
                .contains(&"driveConfig.mix.beltTwoSpeed")
        );
        // A gearbox takes one sprocket pair; one internal stage at a time.
        assert_eq!(
            blocks(&plan(
                Front::Gearbox,
                Rear::Cassette,
                Line::Chain,
                &[32],
                &[11, 34]
            )),
            ["driveConfig.mix.gearboxRear"]
        );
        assert_eq!(
            blocks(&plan(Front::TwoSpeed, Rear::Hub, Line::Chain, &[34], &[20])),
            ["driveConfig.mix.oneInternalStage"]
        );
        assert_eq!(
            rear_choices(Front::Rings, Line::Belt),
            [Rear::Cog, Rear::Hub]
        );
    }

    fn component(id: &str) -> Value {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        catalog["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("{id}"))
    }

    #[test]
    fn published_limits_warn_or_block_with_their_source() {
        let alfine = component("shimano-sg-s7001-11");
        let classified = component("classified-powershift-hub-142-cd27");
        let plan = |rear, rings: &[u32], cogs: &[u32]| Plan {
            front: Front::Rings,
            rear,
            line: Line::Chain,
            rings: rings.to_vec(),
            cogs: cogs.to_vec(),
        };
        // Every hub with a published entry carries a source.
        let alfine_rules = product_rules(&plan(Rear::Hub, &[46, 34], &[20]), None, Some(&alfine));
        assert!(!alfine_rules.is_empty());
        for f in &alfine_rules {
            let id = f.source.as_deref().expect("source");
            assert!(source(id).is_some() || id.contains('-'), "{id}");
        }
        // Alfine 11's 1.9 minimum comes from a secondary source: it warns.
        let low = product_rules(&plan(Rear::Hub, &[34], &[22]), None, Some(&alfine));
        let min_ratio = low
            .iter()
            .find(|f| f.key == "driveConfig.rule.minRatio")
            .expect("min ratio");
        assert_eq!(min_ratio.level, Level::Warn);
        assert_eq!(min_ratio.source.as_deref(), Some("hoogstrate-alfine11"));
        // Rohloff's published 1.9 blocks; a hub with 2x warns that the front
        // derailleur is not documented, with the hub's source.
        let rohloff = component("rohloff-speedhub-142-a12-oem2");
        let rules = product_rules(&plan(Rear::Hub, &[42, 30], &[17]), None, Some(&rohloff));
        assert!(
            rules
                .iter()
                .any(|f| f.key == "driveConfig.rule.minRatio" && f.level == Level::Block),
            "{rules:?}"
        );
        assert!(
            rules
                .iter()
                .any(|f| f.key == "driveConfig.rule.frontUnknown" && f.source.is_some()),
            "{rules:?}"
        );
        // Classified: 44 T minimum chainring and 40 T largest cog, from the catalogue.
        let keys = |v: Vec<Finding>| v.into_iter().map(|f| f.key).collect::<Vec<_>>();
        assert!(keys(product_rules(
            &plan(Rear::HubCassette, &[40], &[11, 42]),
            None,
            Some(&classified)
        ))
        .starts_with(&["driveConfig.rule.minRing", "driveConfig.rule.maxCog"]));
        assert!(product_rules(
            &plan(Rear::HubCassette, &[44], &[11, 40]),
            None,
            Some(&classified)
        )
        .iter()
        .all(|f| f.level != Level::Block));
        // A hub or gearbox must be chosen.
        assert_eq!(
            keys(product_rules(&plan(Rear::Hub, &[46], &[20]), None, None)),
            ["driveConfig.rule.chooseProduct"]
        );
    }

    #[test]
    fn speed_count_shortens_the_lists() {
        let cassette = component("sram-xg-1251");
        assert_eq!(speeds(&cassette), [12]);
        assert!(fits_speed(&cassette, 12));
        assert!(!fits_speed(&cassette, 11));
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let all: Vec<&Value> = catalog["components"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == "cassette")
            .collect();
        let counts = speed_counts(all.iter().copied());
        assert!(
            counts.contains(&8) && counts.contains(&12) && counts.contains(&13),
            "{counts:?}"
        );
        let twelve = all.iter().filter(|r| fits_speed(r, 12)).count();
        assert!(twelve < all.len() / 2, "{twelve} of {}", all.len());
        // Rear derailleurs: speed, largest cog and capacity.
        let plan = Plan {
            front: Front::Rings,
            rear: Rear::Cassette,
            line: Line::Chain,
            rings: vec![50, 34],
            cogs: vec![11, 13, 15, 17, 19, 21, 24, 28, 32, 36, 40, 44],
        };
        let rds: Vec<&Value> = catalog["components"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == "rear_derailleur")
            .collect();
        let kept = rds
            .iter()
            .filter(|r| rear_derailleur_reject(r, &plan).is_none())
            .count();
        assert!(kept < rds.len() / 4, "{kept}");
        // R9250: 37 T capacity takes 50/34 with 11-30, not with 11-34.
        let road = Plan {
            cogs: vec![11, 12, 13, 14, 15, 16, 17, 19, 21, 24, 27, 30],
            ..plan
        };
        assert!(rear_derailleur_reject(&component("shimano-rd-r9250"), &road).is_none());
        let wide = Plan {
            cogs: vec![11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30, 34],
            ..road.clone()
        };
        assert_eq!(
            rear_derailleur_reject(&component("shimano-rd-r9250"), &wide),
            Some("capacity")
        );
        assert_eq!(
            rear_derailleur_reject(
                &component("shimano-rd-r9250"),
                &Plan {
                    cogs: road.cogs[..11].to_vec(),
                    ..road.clone()
                }
            ),
            Some("speeds")
        );
        assert!(rear_derailleur_misfit(
            &component("shimano-rd-r9250"),
            &Plan {
                cogs: road.cogs[..11].to_vec(),
                ..road.clone()
            }
        )
        .is_none());
    }

    #[test]
    fn a_12_speed_derailleur_on_an_11_speed_cassette_differs_only_in_speeds() {
        // A rider's GRX RD-RX822-SGS with an 11-speed 11-51 cassette, 1x.
        let plan = Plan {
            front: Front::Rings,
            rear: Rear::Cassette,
            line: Line::Chain,
            rings: vec![40],
            cogs: vec![11, 13, 15, 18, 21, 24, 28, 33, 39, 45, 51],
        };
        let rx822 = component("shimano-rd-rx822-sgs");
        assert_eq!(rear_derailleur_reject(&rx822, &plan), Some("speeds"));
        assert_eq!(rear_derailleur_misfit(&rx822, &plan), None);
        let beyond = Plan {
            cogs: vec![11, 13, 15, 18, 21, 24, 28, 33, 39, 45, 52],
            ..plan
        };
        assert_eq!(rear_derailleur_misfit(&rx822, &beyond), Some("largest_cog"));
    }

    #[test]
    fn freehub_bodies_read_the_catalogue_and_offer_a_fix() {
        assert_eq!(body_ids("SRAM XDR"), ["xdr"]);
        assert_eq!(body_ids("SRAM XD (XDR with 1.8 mm spacer)"), ["xd"]);
        assert_eq!(body_ids("Shimano Micro Spline"), ["microspline"]);
        assert_eq!(
            body_ids("HG 11-speed road (SRAM: Splined 11)"),
            ["hg11_road"]
        );
        assert_eq!(body_ids("Shimano HG L2 (road 12-speed)"), ["hg_l2"]);
        assert_eq!(body_ids("Campagnolo N3W"), ["campagnolo_n3w"]);
        assert_eq!(body_ids("Campagnolo classic"), ["campagnolo_fw"]);
        assert_eq!(
            body_ids("Classified CD27 / Classified CD33"),
            ["classified_cd27", "classified_cd33"]
        );
        assert_eq!(body_ids("Shimano HG M (8–10-speed, MTB 11-speed)"), ["hg"]);
        assert_eq!(body_fit("xdr", &["xdr"]), BodyFit::Fits);
        assert_eq!(body_fit("xdr", &["xd"]), BodyFit::WithSpacer);
        assert_eq!(body_fit("xd", &["xdr"]), BodyFit::Mismatch);
        assert_eq!(body_fit("hg11_road", &["hg"]), BodyFit::WithSpacer);
        assert_eq!(body_fit("microspline", &["hg"]), BodyFit::Mismatch);
        assert_eq!(body_fit("hg11_road", &["hg_l2"]), BodyFit::Fits);
        assert_eq!(body_fit("hg", &["rotor_rvolver"]), BodyFit::Unknown);
        let xdr = component("sram-xg-1251");
        let f = freehub_rule(Some("hg"), &xdr).expect("mismatch");
        assert_eq!(f.level, Level::Block);
        assert!(
            f.args
                .iter()
                .any(|(k, v)| *k == "needs" && v.contains("XDR")),
            "{f:?}"
        );
        assert!(f.source.is_some());
        assert!(freehub_rule(Some("xdr"), &xdr).is_none());
        // A cassette whose body the record does not name warns, with or without a hub.
        let unknown = json!({"kind": "cassette", "interfaces": {"speeds": "11"}});
        for hub in [Some("hg"), None] {
            let f = freehub_rule(hub, &unknown).expect("unknown body warns");
            assert_eq!(
                (f.level, f.key),
                (Level::Warn, "driveConfig.rule.freehubUnknown")
            );
        }
        let rvolver = json!({"interfaces": {"freehub": "ROTOR Rvolver (13-speed hubs/wheels from ROTOR only)"}});
        assert_eq!(
            freehub_rule(Some("xd"), &rvolver).map(|f| f.key),
            Some("driveConfig.rule.freehubUnknown")
        );
        assert!(freehub_rule(None, &xdr).is_none());
        // Every body has a name and a source.
        for b in data()["freehub_bodies"].as_array().unwrap() {
            assert!(
                b["name"].is_string() && source(first_source(b).unwrap()).is_some(),
                "{b}"
            );
        }
    }

    #[test]
    fn belt_sizing_turns_a_centre_distance_into_belts_that_fit() {
        // 50/24 at 430 mm: about 115.6 teeth.
        let need = belt_teeth_at(430.0, 50, 24);
        close(need, 115.66, 0.05);
        let c115 = belt_centre(115, 50, 24).unwrap();
        close(belt_teeth_at(c115, 50, 24), 115.0, 1e-6);
        assert!(c115 < 430.0 && c115 > 420.0, "{c115}");
        // A belt shorter than the wrap around both sprockets cannot run.
        assert!(belt_centre(30, 50, 24).is_none());
        let belts: Vec<(String, u32, f64)> = [113, 115, 118, 120]
            .iter()
            .map(|&n| (format!("cdx-{n}"), n, f64::from(n) * 11.0))
            .collect();
        // A sliding dropout with 15 mm short and 5 mm long of travel takes the 115 T belt only.
        let fits = belt_fits(&belts, 50, 24, 430.0, 15.0, 5.0);
        let ok: Vec<u32> = fits
            .iter()
            .filter(|b| b.fits == Some(true))
            .map(|b| b.teeth)
            .collect();
        assert_eq!(ok, [115]);
        let b = fits.iter().find(|b| b.teeth == 115).unwrap();
        close(b.delta_mm.unwrap(), c115 - 430.0, 1e-9);
        // No travel at all: nothing fits.
        assert!(belt_fits(&belts, 50, 24, 430.0, 0.0, 0.0)
            .iter()
            .all(|b| b.fits == Some(false)));
        let short = belt_shortlist(&fits, 430.0);
        assert_eq!(
            short.iter().map(|b| b.teeth).collect::<Vec<_>>(),
            [113, 115, 118]
        );
    }

    #[test]
    fn belt_sizing_matches_the_core_sizing_model() {
        // The same pitch-count model as drive_sizing: 2·tangent/p + (z1+z2)/2 + (z1-z2)·angle/π.
        let (z1, z2, c) = (50.0_f64, 24.0_f64, 430.0_f64);
        let (r1, r2) = (z1 * 11.0 / TAU, z2 * 11.0 / TAU);
        let d = r1 - r2;
        let expected = 2.0 * (c * c - d * d).sqrt() / 11.0
            + (z1 + z2) / 2.0
            + (z1 - z2) * (d / c).asin() / std::f64::consts::PI;
        close(belt_teeth_at(c, 50, 24), expected, 1e-9);
    }

    #[test]
    fn one_chainring_limit_uses_singular_key() {
        let plan = Plan {
            front: Front::TwoSpeed,
            line: Line::Chain,
            rings: vec![34, 46],
            ..Plan::default()
        };
        let keys: Vec<&str> = mix(&plan).into_iter().map(|f| f.key).collect();
        assert!(keys.contains(&"driveConfig.mix.oneRing"), "{keys:?}");
        assert!(!keys.contains(&"driveConfig.mix.ringCount"), "{keys:?}");
    }
}
