//! The drivetrain configurator: one window with the system as a front stage
//! times a rear stage, parts from short prefiltered lists, Gates belt sizing,
//! the live gear chart and speed table, and a single Apply that writes the
//! project once (Cancel discards).
//!
//! The rules, the gear maths, the filters and the belt sizing are in
//! [`bikecraft_core::drive_config`]; this module holds the window's state, draws
//! it and turns it into one document edit.


use bikecraft_core::drive_config::{self as dc, BeltFit, Finding, Front, Level, Line, Plan, Rear, Scale, Tensioner};
use bikecraft_ui_kit::panels;
use bikecraft_ui_kit::theme::{self, size, Tokens};
use bikecraft_ui_kit::widgets;
use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui};
use serde_json::{json, Value};

use super::{
    array, catalog_rows, drive_edit, drive_snapshot, part_number, record, records, replace_bindings, snapshot, snapshot_id, snapshots,
    COGS, RINGS,
};
use crate::app::BikeCraftApp;
use crate::i18n::Lang;

/// The command that opens the configurator.
pub const CMD: &str = "drive_wizard";

/// Everything Apply writes. The chart scale is a view setting and is not part of it.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub plan: Plan,
    pub crank_length: f64,
    /// Catalogue snapshot ids (`id|variant`), empty for teeth typed by hand.
    pub crankset: String,
    pub cassette: String,
    /// The speed count that shortens the cassette, derailleur and chain lists.
    pub speeds: u32,
    /// The rear hub's freehub body (a [`dc::freehub_bodies`] id), empty for any.
    pub freehub: String,
    /// The gearbox or two-speed drive (front) and the hub (rear), catalogue ids.
    pub front_product: String,
    pub rear_product: String,
    pub rear_derailleur: String,
    pub front_derailleur: String,
    pub chain: String,
    pub belt_line: String,
    /// Gates catalogue record ids.
    pub belt_front: String,
    pub belt_rear: String,
    pub belt: String,
    pub tensioner: Tensioner,
    pub shorter_mm: f64,
    pub longer_mm: f64,
    /// The frame has a belt split (or a splittable stay).
    pub split: bool,
    pub cadence: f64,
}

/// The open configurator: what it shows and what it was opened with.
pub struct DriveConfig {
    pub state: State,
    initial: State,
    pub scale: Scale,
    pub error: Option<String>,
    /// The box an engine refusal is about, if it names one, and the choices it judged.
    refused: Option<(Option<usize>, State)>,
    /// The frame's nominal centre distance (bottom bracket to rear axle), mm.
    pub centre_mm: f64,
    /// The rear wheel's outer diameter, mm.
    pub wheel_mm: f64,
    ring_text: String,
    cog_text: String,
    numbers: [Option<String>; 4],
    pending_text: bool,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn kind_records(kind: &'static str) -> impl Iterator<Item = &'static Value> {
    records().iter().filter(move |r| r["kind"] == kind)
}

/// Whether a parsed tooth list contains any repeated tooth count.
fn has_duplicate_teeth(list: &[u32]) -> bool {
    let mut seen = list.to_vec();
    seen.sort_unstable();
    seen.windows(2).any(|w| w[0] == w[1])
}

fn teeth_text(list: &[u32]) -> String {
    list.iter().map(u32::to_string).collect::<Vec<_>>().join(" / ")
}

/// Counts separated by `/`, `,`, a space, or a dash between two of them ("50-34",
/// "50 - 34"). Any other dash is a sign, and no count is negative.
fn parse_teeth(text: &str) -> Option<Vec<u32>> {
    // A tab, a line end or a narrow space separates as a space does.
    let text = text.replace(char::is_whitespace, " ");
    let signed = text.match_indices('-').any(|(at, _)| {
        let before = &text[..at];
        !before.trim_end().ends_with(|c: char| c.is_ascii_digit()) || before.ends_with(' ') && text[at + 1..].starts_with(|c: char| c.is_ascii_digit())
    });
    if signed {
        return None;
    }
    let v: Option<Vec<u32>> = text.split(['/', ',', ' ', '-']).filter(|p| !p.trim().is_empty()).map(|p| p.trim().parse().ok()).collect();
    v.filter(|v| !v.is_empty() && v.iter().all(|n| (8..=100).contains(n)))
}

/// A Gates sprocket or belt record's teeth.
fn gates_teeth(r: &Value) -> u32 {
    r["drivetrain"]["teeth"].as_u64().unwrap_or(0) as u32
}

fn belt_line_of(r: &Value) -> String {
    let line = r["drivetrain"]["product_line"].as_str().unwrap_or("");
    if line.starts_with("CDX") {
        "CDX".into()
    } else {
        line.into()
    }
}

/// The belt lines the configurator offers.
pub const BELT_LINES: [&str; 3] = ["CDX", "CDN", "CDC"];

/// The line's sprockets for one end; rear ones below the line's published
/// minimum are left out.
fn sprockets(line: &str, position: &str) -> Vec<&'static Value> {
    let mut out: Vec<_> = kind_records("belt_sprocket")
        .filter(|r| {
            belt_line_of(r) == line
                && gates_teeth(r) > 0
                && matches!(r["interfaces"]["position"].as_str(), Some(p) if p == position || p == "both")
                && (position != "rear" || dc::belt_line_rules(line, gates_teeth(r)).is_none())
        })
        .collect();
    out.sort_by_key(|r| (gates_teeth(r), r["id"].as_str().unwrap_or("").to_string()));
    out
}

fn belts(line: &str) -> Vec<&'static Value> {
    let mut out: Vec<_> = kind_records("belt").filter(|r| belt_line_of(r) == line && gates_teeth(r) > 0).collect();
    out.sort_by_key(|r| gates_teeth(r));
    out
}

/// The line's belts as the sizing takes them: id, teeth, pitch length.
fn belt_list(line: &str) -> Vec<(String, u32, f64)> {
    belts(line)
        .into_iter()
        .map(|r| {
            let teeth = gates_teeth(r);
            (s(&r["id"]), teeth, r["dimensions_mm"]["pitch_length"].as_f64().unwrap_or(f64::from(teeth) * dc::BELT_PITCH_MM))
        })
        .collect()
}

fn default_travel(t: Tensioner) -> (f64, f64) {
    match t {
        Tensioner::SlidingDropout | Tensioner::RockerDropout => (15.0, 5.0),
        Tensioner::EccentricBb => (12.0, 6.0),
        Tensioner::Tensioner => (20.0, 20.0),
        Tensioner::None => (0.0, 0.0),
    }
}

impl DriveConfig {
    /// The configurator for the project as it stands.
    #[inline(never)]
    pub fn open(app: &BikeCraftApp) -> Self {
        let doc = &app.doc().document;
        let scene = &app.doc().drawing.scene;
        let geometry = crate::engine::geometry(doc);
        let drive = if doc["drivetrain"].is_object() { doc["drivetrain"].clone() } else { scene["drivetrain"]["parameters"].clone() };
        let sizing = &scene["drivetrain"]["metrics"]["sizing"];
        let centre_mm = sizing["center_distance_mm"].as_f64().or(geometry["chainstay"].as_f64()).unwrap_or(430.0);
        let wheel_mm = geometry["rear_bsd"].as_f64().zip(geometry["rear_tire_height"].as_f64()).map_or(678.0, |(b, h)| b + 2.0 * h);
        let rings: Vec<u32> = array(&drive["chainrings"]).iter().filter_map(|r| r["teeth"].as_u64()).map(|n| n as u32).collect();
        let cogs: Vec<u32> = array(&drive["cassette"]).iter().filter_map(|r| r["teeth"].as_u64()).map(|n| n as u32).collect();
        let catalog = &drive["catalog"];
        let product = record(catalog["internal_drive"]["id"].as_str().unwrap_or(""));
        let gates = &drive["sizing"]["gates"];
        let line = if drive["sizing"]["mode"] == "belt" { Line::Belt } else { Line::Chain };
        let (front, rear) = match dc::system_type(product) {
            "gearbox" => (Front::Gearbox, Rear::Cog),
            "bottom_bracket" => (Front::TwoSpeed, if cogs.len() > 1 { Rear::Cassette } else { Rear::Cog }),
            "hub" | "cvt_hub" if dc::is_classified(product) => (Front::Rings, Rear::HubCassette),
            "hub" | "cvt_hub" => (Front::Rings, Rear::Hub),
            _ if cogs.len() > 1 => (Front::Rings, Rear::Cassette),
            _ => (Front::Rings, Rear::Cog),
        };
        let product_id = s(&product["id"]);
        let (front_product, rear_product) = match front {
            Front::Gearbox | Front::TwoSpeed => (product_id, String::new()),
            Front::Rings => (String::new(), product_id),
        };
        let presets = &doc["component_presets"];
        let find_gates = |kind: &'static str, field: &str| {
            let wanted = &gates[field];
            kind_records(kind).find(|r| !wanted.is_null() && part_number(r) == wanted).map(|r| s(&r["id"])).unwrap_or_default()
        };
        let tensioner = match gates["tensioner_kind"].as_str() {
            Some("horizontal_dropout") => Tensioner::RockerDropout,
            Some("eccentric_bb") => Tensioner::EccentricBb,
            Some("eccentric_hub") => Tensioner::Tensioner,
            Some("none") => Tensioner::None,
            _ => Tensioner::SlidingDropout,
        };
        let travel = &sizing["travel"];
        let modeled = (travel["kind"] == "slider")
            .then(|| travel["min_mm"].as_f64().zip(travel["max_mm"].as_f64()))
            .flatten()
            .map(|(lo, hi)| ((centre_mm - lo).max(0.0), (hi - centre_mm).max(0.0)));
        let (shorter_mm, longer_mm) = gates["adjustment_shorter_mm"]
            .as_f64()
            .zip(gates["adjustment_longer_mm"].as_f64())
            .or(modeled)
            .unwrap_or_else(|| default_travel(tensioner));
        let cassette = snapshot_id(&presets["cassette"]);
        let freehub = catalog["frame_fit"]["rear_sprocket_interface"]
            .as_str()
            .filter(|b| dc::freehub_bodies().iter().any(|(id, _)| id == b))
            .map(str::to_string)
            .or_else(|| {
                let id = presets["cassette"]["id"].as_str()?;
                dc::cassette_bodies(record(id)).first().map(|b| b.to_string())
            })
            .unwrap_or_default();
        let state = State {
            plan: Plan { front, rear, line, rings: rings.clone(), cogs: cogs.clone() },
            crank_length: drive["crank_length_mm"].as_f64().unwrap_or(170.0),
            crankset: snapshot_id(&presets["crankset"]),
            cassette,
            speeds: cogs.len().max(1) as u32,
            freehub,
            front_product,
            rear_product,
            rear_derailleur: catalog["rear_derailleur_id"].as_str().map_or_else(|| s(&presets["rear_derailleur"]["id"]), str::to_string),
            front_derailleur: catalog["front_derailleur_id"].as_str().map_or_else(|| s(&presets["front_derailleur"]["id"]), str::to_string),
            chain: s(&catalog["chain_id"]),
            belt_line: gates["product_line"].as_str().map_or("CDX".into(), |l| if l.starts_with("CDX") { "CDX".into() } else { l.into() }),
            belt_front: find_gates("belt_sprocket", "front_sprocket_part_number"),
            belt_rear: find_gates("belt_sprocket", "rear_sprocket_part_number"),
            belt: find_gates("belt", "belt_part_number"),
            tensioner,
            shorter_mm,
            longer_mm,
            split: matches!(gates["frame_opening"].as_str(), Some("frame_split" | "splittable_stay")),
            cadence: drive["cadence_rpm"].as_f64().filter(|c| *c > 0.0).unwrap_or(90.0),
        };
        let mut config = Self {
            ring_text: teeth_text(&rings),
            cog_text: teeth_text(&cogs),
            numbers: Default::default(),
            pending_text: false,
            initial: state.clone(),
            state,
            scale: Scale::Speed,
            error: None,
            refused: None,
            centre_mm,
            wheel_mm,
        };
        config.sync();
        // Opening normalises the saved choices; that alone is no edit.
        config.initial = config.state.clone();
        config
    }

    /// The user changed something that Apply would write.
    #[inline(never)]
    pub fn has_edits(&self) -> bool {
        self.pending_text || self.state != self.initial
    }

    /// What a teeth box holds, for a test that looks for it on screen.
    #[cfg(test)]
    pub(super) fn teeth_shown(&self, rings: bool) -> String {
        if rings { self.ring_text.clone() } else { self.cog_text.clone() }
    }

    fn rejected_input(&self) -> Option<(usize, &str)> {
        for (index, text) in self.numbers.iter().enumerate() {
            if let Some(text) = text {
                return Some((index, text));
            }
        }
        if parse_teeth(&self.ring_text).as_deref() != Some(self.state.plan.rings.as_slice()) {
            return Some((RINGS_INPUT, &self.ring_text));
        }
        if parse_teeth(&self.cog_text).as_deref() != Some(self.state.plan.cogs.as_slice()) {
            return Some((COGS_INPUT, &self.cog_text));
        }
        None
    }

    /// What is typed counts, whether or not its box has lost the focus: an assistive
    /// tool writes without it. What cannot be taken stays typed, for Apply to say why.
    fn take_typed(&mut self) {
        // Read both lists first: taking one rewrites the text of the other.
        let lists = [(true, self.ring_text.clone()), (false, self.cog_text.clone())];
        let plan = &self.state.plan;
        let edited = lists.map(|(rings, text)| {
            let applied = if rings { &plan.rings } else { &plan.cogs };
            (parse_teeth(&text).as_deref() != Some(applied.as_slice())).then_some((rings, text))
        });
        let mut refused = Vec::new();
        for (rings, text) in edited.into_iter().flatten() {
            if !self.set_teeth(rings, &text) {
                refused.push((rings, text));
            }
        }
        let travel = (self.state.shorter_mm, self.state.longer_mm);
        for key in 0..self.numbers.len() {
            let Some((lo, hi)) = input_range(key) else { continue };
            let typed = self.numbers[key].as_ref().and_then(|text| text.trim().replace(',', ".").parse::<f64>().ok());
            let Some(value) = typed.filter(|value| (lo..=hi).contains(value)) else { continue };
            match key {
                CRANK => self.state.crank_length = value,
                SHORTER => self.state.shorter_mm = value,
                LONGER => self.state.longer_mm = value,
                _ => self.state.cadence = value,
            }
            self.numbers[key] = None;
        }
        // As leaving the box does: another belt may be the one that fits now.
        if travel != (self.state.shorter_mm, self.state.longer_mm) {
            self.sync();
        }
        for (rings, text) in refused {
            *(if rings { &mut self.ring_text } else { &mut self.cog_text }) = text;
        }
    }

    fn rings(&self) -> &[u32] {
        &self.state.plan.rings
    }

    /// The products the plan's stages use.
    pub fn front_record(&self) -> Option<&'static Value> {
        matches!(self.state.plan.front, Front::Gearbox | Front::TwoSpeed)
            .then(|| record(&self.state.front_product))
            .filter(|r| !r.is_null())
    }
    pub fn rear_record(&self) -> Option<&'static Value> {
        matches!(self.state.plan.rear, Rear::Hub | Rear::HubCassette).then(|| record(&self.state.rear_product)).filter(|r| !r.is_null())
    }

    /// The freehub body the cassette list follows: the chosen one, or the
    /// Classified hub's own driver.
    pub fn body(&self) -> Option<String> {
        if self.state.plan.rear == Rear::HubCassette {
            let hub = self.rear_record()?;
            let text = hub["drivetrain"]["fit"]["driver_interface"].as_str().or(hub["interfaces"]["driver_interface"].as_str())?;
            return dc::body_ids(text).first().map(|b| b.to_string());
        }
        (!self.state.freehub.is_empty()).then(|| self.state.freehub.clone())
    }

    // ----- short lists ------------------------------------------------------------

    /// Cassettes for the plan: the speed count, the freehub body, Classified
    /// cassettes behind a Classified hub.
    pub fn cassettes(&self) -> Vec<Value> {
        let classified = self.state.plan.rear == Rear::HubCassette;
        let body = self.body();
        let mut out: Vec<Value> = kind_records("cassette")
            .filter(|r| dc::is_classified(r) == classified)
            .filter(|r| dc::fits_speed(r, self.state.speeds))
            .filter(|r| {
                body.as_deref().is_none_or(|b| {
                    let needs = dc::cassette_bodies(r);
                    needs.is_empty() || dc::body_fit(b, &needs) != dc::BodyFit::Mismatch
                })
            })
            .flat_map(snapshots)
            .collect();
        out.sort_by_cached_key(super::name);
        out
    }

    /// The speed counts on offer for the plan's rear.
    pub fn speed_counts(&self) -> Vec<u32> {
        let classified = self.state.plan.rear == Rear::HubCassette;
        dc::speed_counts(kind_records("cassette").filter(|r| dc::is_classified(r) == classified))
    }

    pub fn cranksets(&self) -> Vec<Value> {
        let speeds = (self.state.plan.rear == Rear::Cassette).then_some(self.state.speeds);
        let mut out: Vec<Value> =
            kind_records("crankset").filter(|r| dc::crankset_reject(r, self.rings().len(), speeds).is_none()).flat_map(snapshots).collect();
        out.sort_by_cached_key(super::name);
        out
    }

    /// Rear derailleurs for the plan's speeds and cogs, plus the chosen one when
    /// only its speed count differs (it stays, with a warning: the Derailleurs
    /// panel can pick any model).
    pub fn rear_derailleurs(&self) -> Vec<&'static Value> {
        let plan = &self.state.plan;
        let mut out: Vec<_> = kind_records("rear_derailleur")
            .filter(|r| {
                dc::rear_derailleur_reject(r, plan).is_none()
                    || r["id"] == self.state.rear_derailleur.as_str() && dc::rear_derailleur_misfit(r, plan).is_none()
            })
            .collect();
        out.sort_by_cached_key(|r| dc::product_name(r));
        out
    }

    pub fn front_derailleurs(&self) -> Vec<&'static Value> {
        let mut out: Vec<_> =
            kind_records("front_derailleur").filter(|r| dc::front_derailleur_reject(r, &self.state.plan).is_none()).collect();
        out.sort_by_cached_key(|r| dc::product_name(r));
        out
    }

    pub fn chains(&self) -> Vec<&'static Value> {
        kind_records("chain").filter(|r| self.state.plan.rear != Rear::Cassette || dc::fits_speed(r, self.state.speeds)).collect()
    }

    pub fn products(&self, front: bool) -> Vec<&'static Value> {
        let plan = &self.state.plan;
        let mut out: Vec<_> = kind_records("internal_drive")
            .filter(|r| {
                if front {
                    matches!(plan.front, Front::Gearbox | Front::TwoSpeed) && dc::stage_product(plan.front, Rear::Cog, r)
                } else {
                    dc::stage_product(Front::Rings, plan.rear, r)
                }
            })
            .collect();
        out.sort_by_cached_key(|r| dc::product_name(r));
        out
    }

    // ----- keeping the choices consistent -------------------------------------------

    /// Bring every choice in line with the stages after a change: stages a drive
    /// line does not allow, ring and cog counts, products and parts that no
    /// longer fit, belt parts.
    pub fn sync(&mut self) {
        let st = &mut self.state;
        if st.plan.line == Line::Belt && st.plan.front == Front::TwoSpeed {
            st.plan.front = Front::Rings;
        }
        let choices = dc::rear_choices(st.plan.front, st.plan.line);
        if !choices.contains(&st.plan.rear) {
            st.plan.rear = choices.first().copied().unwrap_or(Rear::Cog);
        }
        let (_, max_rings) = dc::ring_limits(st.plan.front, st.plan.line);
        if st.plan.rings.is_empty() {
            st.plan.rings = vec![40];
        }
        st.plan.rings.sort_unstable_by(|a, b| b.cmp(a));
        st.plan.rings.truncate(max_rings);
        let (min_cogs, max_cogs) = dc::cog_limits(st.plan.rear);
        if st.plan.cogs.is_empty() {
            st.plan.cogs = vec![18];
        }
        st.plan.cogs.sort_unstable();
        if max_cogs == 1 && st.plan.cogs.len() > 1 {
            // A single cog: keep a middle one of the old cassette.
            st.plan.cogs = vec![st.plan.cogs[st.plan.cogs.len() / 2]];
        }
        // Products that belong to another stage.
        if !matches!(st.plan.front, Front::Gearbox | Front::TwoSpeed)
            || !dc::stage_product(st.plan.front, Rear::Cog, record(&st.front_product))
        {
            st.front_product.clear();
        }
        if !matches!(st.plan.rear, Rear::Hub | Rear::HubCassette)
            || !dc::stage_product(Front::Rings, st.plan.rear, record(&st.rear_product))
        {
            st.rear_product.clear();
        }
        // An integrated two-speed ring sets the ring's teeth.
        if st.plan.front == Front::TwoSpeed {
            if let Some(n) = record(&st.front_product)["drivetrain"]["fit"]["chainring_teeth"].as_u64() {
                st.plan.rings = vec![n as u32];
            }
        }
        if st.plan.line == Line::Belt {
            self.sync_belt();
        } else {
            let st = &mut self.state;
            st.belt_front.clear();
            st.belt_rear.clear();
            st.belt.clear();
        }
        // Cassettes: the speed count follows a chosen cassette; a count that no
        // cassette of the list has picks the first that does. A list typed by hand
        // (no cassette named, a cog for each speed) is kept, however many it has.
        let multi = min_cogs > 1;
        if multi {
            let cogs = self.state.plan.cogs.len();
            let typed = self.state.cassette.is_empty() && cogs >= min_cogs && cogs as u32 == self.state.speeds;
            let counts = self.speed_counts();
            if !typed && !counts.contains(&self.state.speeds) {
                self.state.speeds = counts.iter().copied().min_by_key(|n| n.abs_diff(self.state.plan.cogs.len() as u32)).unwrap_or(11);
            }
            let list = self.cassettes();
            let chosen = list.iter().find(|c| snapshot_id(c) == self.state.cassette).cloned();
            match chosen {
                Some(c) => self.state.plan.cogs = cassette_teeth_of(&c),
                None => {
                    self.state.cassette.clear();
                    if self.state.plan.cogs.len() as u32 != self.state.speeds || self.state.plan.cogs.len() < 2 {
                        if let Some(first) = list.first() {
                            self.state.cassette = snapshot_id(first);
                            self.state.plan.cogs = cassette_teeth_of(first);
                        }
                    }
                }
            }
            let _ = max_cogs;
        } else {
            self.state.cassette.clear();
        }
        // A chosen crankset sets the rings; one that no longer fits is dropped.
        if self.state.plan.front == Front::Rings && self.state.plan.line == Line::Chain {
            let list = self.cranksets();
            match list.iter().find(|c| snapshot_id(c) == self.state.crankset) {
                Some(c) => {
                    let teeth: Vec<u32> =
                        array(&c["parameters"]["chainring_teeth"]).iter().filter_map(Value::as_u64).map(|n| n as u32).collect();
                    if !teeth.is_empty() {
                        self.state.plan.rings = teeth;
                        self.state.plan.rings.sort_unstable_by(|a, b| b.cmp(a));
                    }
                    if let Some(length) = c["parameters"]["crank_length_mm"].as_f64() {
                        self.state.crank_length = length;
                    }
                }
                None => self.state.crankset.clear(),
            }
        } else {
            self.state.crankset.clear();
        }
        // Derailleurs and chain only where they are used, and only while they fit.
        let plan = self.state.plan.clone();
        if plan.rear != Rear::Cassette || !self.rear_derailleurs().iter().any(|r| r["id"] == self.state.rear_derailleur.as_str()) {
            self.state.rear_derailleur.clear();
        }
        if plan.rings.len() < 2 || !self.front_derailleurs().iter().any(|r| r["id"] == self.state.front_derailleur.as_str()) {
            self.state.front_derailleur.clear();
        }
        if plan.line == Line::Belt || !self.chains().iter().any(|r| r["id"] == self.state.chain.as_str()) {
            self.state.chain.clear();
        }
        if plan.rear != Rear::Cassette {
            self.state.freehub.clear();
        }
        self.ring_text = teeth_text(&self.state.plan.rings);
        self.cog_text = teeth_text(&self.state.plan.cogs);
    }

    fn sync_belt(&mut self) {
        let centre = self.centre_mm;
        let st = &mut self.state;
        let (shorter, longer) = (st.shorter_mm, st.longer_mm);
        if !BELT_LINES.contains(&st.belt_line.as_str()) {
            st.belt_line = "CDX".into();
        }
        let line = st.belt_line.clone();
        let wanted_rear = st.plan.cogs[0];
        let front_list = sprockets(&line, "front");
        if !front_list.iter().any(|r| r["id"] == st.belt_front.as_str()) {
            let wanted = st.plan.rings[0];
            st.belt_front = front_list.iter().min_by_key(|r| gates_teeth(r).abs_diff(wanted)).map(|r| s(&r["id"])).unwrap_or_default();
        }
        let rear_list = sprockets(&line, "rear");
        if !rear_list.iter().any(|r| r["id"] == st.belt_rear.as_str()) {
            // A new pair: the rear sprocket nearest the old ratio for which a
            // belt of the line fits this frame, else the nearest one.
            let front = gates_teeth(record(&st.belt_front));
            let mut order = rear_list.clone();
            order.sort_by_key(|r| gates_teeth(r).abs_diff(wanted_rear));
            let fitting = |r: &&Value| {
                let list = belt_list(&line);
                dc::belt_fits(&list, front, gates_teeth(r), centre, shorter, longer).iter().any(|b| b.fits == Some(true))
            };
            st.belt_rear = order.iter().copied().find(fitting).or(order.first().copied()).map(|r| s(&r["id"])).unwrap_or_default();
        }
        let front = gates_teeth(record(&st.belt_front));
        let rear = gates_teeth(record(&st.belt_rear));
        if front > 0 {
            st.plan.rings = vec![front];
        }
        if rear > 0 {
            st.plan.cogs = vec![rear];
        }
        let fits = self.belt_fits();
        if !fits.iter().any(|b| b.id == self.state.belt && b.fits != Some(false)) {
            let best = fits
                .iter()
                .filter(|b| b.fits == Some(true))
                .min_by(|a, b| a.delta_mm.unwrap_or(f64::MAX).abs().total_cmp(&b.delta_mm.unwrap_or(f64::MAX).abs()))
                .or_else(|| {
                    fits.iter().min_by(|a, b| a.delta_mm.unwrap_or(f64::MAX).abs().total_cmp(&b.delta_mm.unwrap_or(f64::MAX).abs()))
                });
            self.state.belt = best.map(|b| b.id.clone()).unwrap_or_default();
        }
    }

    /// Every belt of the line at the frame's centre distance.
    pub fn belt_fits(&self) -> Vec<BeltFit> {
        let st = &self.state;
        let (front, rear) = (st.plan.rings.first().copied().unwrap_or(0), st.plan.cogs.first().copied().unwrap_or(0));
        if front == 0 || rear == 0 {
            return Vec::new();
        }
        dc::belt_fits(&belt_list(&st.belt_line), front, rear, self.centre_mm, st.shorter_mm, st.longer_mm)
    }

    // ----- verdict and gears ------------------------------------------------------

    /// Every rule's outcome for the current choices, blocks first.
    pub fn findings(&self) -> Vec<Finding> {
        let st = &self.state;
        let plan = &st.plan;
        let mut out = dc::mix(plan);
        out.extend(dc::product_rules(plan, self.front_record(), self.rear_record()));
        if matches!(plan.rear, Rear::Cassette | Rear::HubCassette) {
            let cassette = snapshot(&st.cassette);
            if !cassette.is_null() {
                if let Some(f) = dc::freehub_rule(self.body().as_deref(), record(cassette["id"].as_str().unwrap_or(""))) {
                    out.push(f);
                }
            }
        }
        let rear = record(&st.rear_derailleur);
        if !rear.is_null() && dc::rear_derailleur_misfit(rear, plan).is_none() && !dc::fits_speed(rear, plan.cogs.len() as u32) {
            let speeds = dc::speeds(rear).iter().map(u32::to_string).collect::<Vec<_>>().join("/");
            out.push(Finding {
                level: Level::Warn,
                key: "driveConfig.rule.rearSpeeds",
                args: vec![("speeds", speeds), ("count", plan.cogs.len().to_string())],
                source: None,
            });
        }
        for (id, reject, key) in [
            (
                &st.rear_derailleur,
                dc::rear_derailleur_misfit as fn(&Value, &Plan) -> Option<&'static str>,
                "driveConfig.rule.rearDerailleur",
            ),
            (&st.front_derailleur, dc::front_derailleur_reject, "driveConfig.rule.frontDerailleur"),
        ] {
            let r = record(id);
            if let Some(reason) = (!r.is_null()).then(|| reject(r, plan)).flatten() {
                out.push(Finding { level: Level::Block, key, args: vec![("reason", reason.to_string())], source: None });
            }
        }
        if plan.line == Line::Belt {
            if let Some(f) = dc::belt_line_rules(&st.belt_line, plan.cogs.first().copied().unwrap_or(0)) {
                out.push(f);
            }
            if !st.split {
                out.push(Finding { level: Level::Warn, key: "driveConfig.rule.beltSplit", args: Vec::new(), source: None });
            }
            let fits = self.belt_fits();
            match fits.iter().find(|b| b.id == st.belt) {
                Some(b) if b.fits == Some(true) => {}
                Some(b) => out.push(Finding {
                    level: Level::Block,
                    key: "driveConfig.rule.beltNoFit",
                    args: vec![("teeth", b.teeth.to_string())],
                    source: None,
                }),
                None => out.push(Finding { level: Level::Block, key: "driveConfig.rule.beltNone", args: Vec::new(), source: None }),
            }
        }
        out.sort_by_key(|f| std::cmp::Reverse(f.level));
        out
    }

    /// Whether the system fits as configured (no blocking finding).
    pub fn fits(&self) -> bool {
        self.findings().iter().all(|f| f.level != Level::Block)
    }

    /// Whether the rear hub is stepless (its two gears are the range ends).
    pub fn stepless(&self) -> bool {
        self.rear_record().is_some_and(|r| dc::stepless_ends(r).is_some())
    }

    /// A ratio on `scale` with the draft's wheel, cadence and crank length.
    pub fn value(&self, ratio: f64, scale: Scale) -> f64 {
        dc::scaled(ratio, scale, self.wheel_mm, self.state.cadence, self.state.crank_length)
    }

    /// The combined gears.
    pub fn table(&self) -> dc::GearTable {
        let plan = &self.state.plan;
        let front = self.front_record().map_or_else(|| vec![1.0], dc::internal_ratios);
        let rear = self.rear_record().map_or_else(|| vec![1.0], dc::internal_ratios);
        dc::gear_table(&plan.rings, &plan.cogs, &front, &rear)
    }

    // ----- edits ------------------------------------------------------------------

    pub fn set_front(&mut self, front: Front) {
        self.state.plan.front = front;
        if front != Front::Rings {
            self.state.plan.rings.truncate(1);
        }
        self.sync();
    }
    pub fn set_rear(&mut self, rear: Rear) {
        self.state.plan.rear = rear;
        if matches!(rear, Rear::Cassette | Rear::HubCassette) && self.state.plan.cogs.len() < 2 {
            self.state.plan.cogs.clear();
            self.state.cassette.clear();
        }
        self.sync();
    }
    pub fn set_line(&mut self, line: Line) {
        self.state.plan.line = line;
        if line == Line::Belt {
            self.state.plan.rings.truncate(1);
        }
        self.sync();
    }
    pub fn set_ring_count(&mut self, n: usize) {
        let rings = &mut self.state.plan.rings;
        const DEFAULTS: [&[u32]; 3] = [&[40], &[46, 30], &[48, 36, 26]];
        if rings.len() != n {
            *rings = DEFAULTS[n.clamp(1, 3) - 1].to_vec();
            self.state.crankset.clear();
        }
        self.sync();
    }
    pub fn set_speeds(&mut self, n: u32) {
        if self.state.speeds != n {
            self.state.speeds = n;
            self.state.cassette.clear();
            self.state.plan.cogs.clear();
        }
        self.sync();
    }
    /// Pick a list entry by key ("crankset", "cassette", "front_product", …).
    pub fn pick(&mut self, key: &str, id: &str) {
        let st = &mut self.state;
        let field = match key {
            "crankset" => &mut st.crankset,
            "cassette" => &mut st.cassette,
            "front_product" => &mut st.front_product,
            "rear_product" => &mut st.rear_product,
            "rear_derailleur" => &mut st.rear_derailleur,
            "front_derailleur" => &mut st.front_derailleur,
            "chain" => &mut st.chain,
            "freehub" => &mut st.freehub,
            "belt_front" => &mut st.belt_front,
            "belt_rear" => &mut st.belt_rear,
            "belt" => &mut st.belt,
            "belt_line" => &mut st.belt_line,
            _ => return,
        };
        *field = id.to_string();
        if key == "cassette" {
            let c = snapshot(id);
            if let Some(n) = dc::speeds(record(c["id"].as_str().unwrap_or(""))).first() {
                self.state.speeds = *n;
            }
        }
        self.sync();
    }
    /// How many chainrings or cogs the stage takes: (min, max).
    fn teeth_room(&self, rings: bool) -> (usize, usize) {
        let plan = &self.state.plan;
        if rings { dc::ring_limits(plan.front, plan.line) } else { dc::cog_limits(plan.rear) }
    }

    /// The name on a teeth box, for the box and for a sentence about it.
    fn teeth_label(&self, rings: bool) -> &'static str {
        let plan = &self.state.plan;
        match () {
            _ if rings && plan.front == Front::Rings => "driveConfig.ringTeeth",
            _ if rings => "driveConfig.frontTeeth",
            // A cassette is a list even before its counts are typed.
            _ if plan.cogs.len() > 1 || matches!(plan.rear, Rear::Cassette | Rear::HubCassette) => "driveConfig.cogTeeth",
            _ => "driveConfig.cog",
        }
    }

    /// Why a typed list is not taken: repeated teeth, too few or too many sprockets,
    /// or a text that is not a list of whole teeth counts in the core's range.
    pub(super) fn teeth_refusal(&self, lang: Lang, key: usize, text: &str) -> String {
        let rings = key == RINGS_INPUT;
        let name = lang.t(self.teeth_label(rings));
        let (min, max) = self.teeth_room(rings);
        if let Some(list) = parse_teeth(text) {
            if has_duplicate_teeth(&list) {
                return lang.f("driveConfig.mix.duplicateTeeth", &[("field", name)]);
            }
            if !(min..=max).contains(&list.len()) {
                let count = match (rings, self.state.plan.line) {
                    (false, _) if min == max => "driveConfig.mix.oneCog",
                    (false, _) => "driveConfig.mix.cogCount",
                    (true, Line::Belt) => "driveConfig.mix.beltOneRing",
                    (true, _) if max == 1 => "driveConfig.mix.oneRing",
                    (true, _) => "driveConfig.mix.ringCount",
                };
                return lang.f(count, &[("min", &min.to_string()), ("max", &max.to_string())]);
            }
        }
        let range = lang.f("geometry.range.closed", &[("field", name), ("min", "8"), ("max", "100")]);
        format!("{range} {}", lang.t("diagram.refusal.whole"))
    }

    /// Teeth typed by hand: rings or cogs, "50 / 34".
    pub fn set_teeth(&mut self, rings: bool, text: &str) -> bool {
        let Some(list) = parse_teeth(text) else { return false };
        if has_duplicate_teeth(&list) {
            return false;
        }
        // A count the stage cannot take is refused, not cut short or replaced.
        let (min, max) = self.teeth_room(rings);
        if !(min..=max).contains(&list.len()) {
            return false;
        }
        if rings {
            self.state.plan.rings = list;
            self.state.crankset.clear();
        } else {
            self.state.speeds = list.len() as u32;
            self.state.plan.cogs = list;
            self.state.cassette.clear();
        }
        self.sync();
        true
    }
    pub fn set_tensioner(&mut self, t: Tensioner) {
        if self.state.tensioner != t {
            self.state.tensioner = t;
            (self.state.shorter_mm, self.state.longer_mm) = default_travel(t);
        }
        self.sync();
    }
}

/// A catalogue snapshot's list key (`id|variant`), as [`DriveConfig::pick`] takes it.
pub fn snapshot_key(snapshot: &Value) -> String {
    snapshot_id(snapshot)
}

/// The freehub body a cassette snapshot's catalogue record names.
pub fn cassette_freehub(snapshot: &Value) -> String {
    s(&record(snapshot["id"].as_str().unwrap_or(""))["interfaces"]["freehub"])
}

fn cassette_teeth_of(snapshot: &Value) -> Vec<u32> {
    let mut teeth: Vec<u32> = array(&snapshot["parameters"]["cassette_teeth"]).iter().filter_map(Value::as_u64).map(|n| n as u32).collect();
    teeth.sort_unstable();
    teeth
}

// ----- Apply -----------------------------------------------------------------------

/// The project with the configuration applied: one candidate document, never
/// committed here. Mirrors what the old wizard's review installed, for the
/// stage mixes the configurator allows.
#[inline(never)]
pub(crate) fn apply(app: &mut BikeCraftApp, ctx: &egui::Context) -> bool {
    if let Some(drive) = app.panel_mut().and_then(|p| p.drive.as_mut()) {
        drive.take_typed();
    }
    let Some(config) = app.panel().and_then(|p| p.drive.as_deref()) else { return false };
    // Nothing changed: close without writing (no empty undo step). On a
    // project with no drivetrain the proposal itself is the edit.
    if !config.has_edits() && app.doc().document["drivetrain"].is_object() {
        return true;
    }
    match result(app, config, ctx) {
        Ok(next) => {
            // An unchanged document is no edit (no empty undo step).
            if next != app.doc().document {
                app.commit(next, CMD, "");
            }
            true
        }
        Err(e) => {
            // The engine's refusal in the window's language, as every panel words it.
            let (field, e) = crate::forms::localize_refusal(app, &app.engine.failure(e));
            let key = match field.as_deref() {
                Some("crank_length_mm") => Some(CRANK),
                Some("cadence_rpm") => Some(CADENCE),
                _ => None,
            };
            if let Some(drive) = app.panel_mut().and_then(|p| p.drive.as_mut()) {
                drive.refused = Some((key, drive.state.clone()));
                drive.error = Some(e);
            }
            false
        }
    }
}

#[inline(never)]
pub fn result(app: &BikeCraftApp, config: &DriveConfig, ctx: &egui::Context) -> Result<Value, String> {
    let lang = app.lang();
    if let Some((key, text)) = config.rejected_input() {
        ctx.data_mut(|d| d.insert_temp(Id::NULL.with("drive-rejected-focus"), Id::NULL.with(key)));
        let label = lang.t(INPUT_LABELS[key]);
        let trimmed = text.trim();
        if key == RINGS_INPUT || key == COGS_INPUT {
            return Err(config.teeth_refusal(lang, key, trimmed));
        }
        if trimmed.is_empty() && input_range(key).is_some() {
            return Err(lang.f("refusal.empty", &[("field", label)]));
        }
        // A number outside its range gets the range, not «not a number».
        if let Some((lo, hi)) = input_range(key).filter(|_| trimmed.replace(',', ".").parse::<f64>().is_ok()) {
            let unit = if key == CADENCE { lang.t("driveConfig.cadenceUnit") } else { "mm" };
            let fmt = |v: f64| format!("{} {unit}", lang.number(v, 0));
            let (lo_str, hi_str) = (fmt(lo), fmt(hi));
            return Err(lang.f("driveConfig.rangeError", &[("field", label), ("min", &lo_str), ("max", &hi_str)]));
        }
        return Err(lang.f("field_invalid", &[("field", label), ("text", trimmed)]));
    }
    if let Some(block) = config.findings().into_iter().find(|f| f.level == Level::Block) {
        return Err(lang.f("driveConfig.applyBlocked", &[("reason", message(lang, &block).as_str())]));
    }
    let st = &config.state;
    let plan = &st.plan;
    let source = &app.doc().document;
    let installed = source["drivetrain"].is_object();
    let mut doc =
        if installed { source.clone() } else { app.engine.query("assembly.drivetrain", json!({"document":source}))?["document"].clone() };
    let drive = doc["drivetrain"].clone();
    let mut changes = json!({"crank_length_mm":st.crank_length, "cadence_rpm":st.cadence});
    let rings: Vec<u64> = plan.rings.iter().map(|&n| u64::from(n)).collect();
    let cogs: Vec<u64> = plan.cogs.iter().map(|&n| u64::from(n)).collect();
    for (part, counts) in [(RINGS, &rings), (COGS, &cogs)] {
        let current: Vec<u64> = array(&drive[part.key]).iter().filter_map(|r| r["teeth"].as_u64()).collect();
        if &current != counts {
            let preset = part.preset(app, &drive, counts, false)?;
            changes.as_object_mut().unwrap().extend(preset.as_object().unwrap().clone());
        }
    }
    // A new single-speed slider needs a coplanar sprocket for fixed-chain sizing.
    // Preserve the measured chainline of an existing single-speed setup.
    let new_single = source["component_presets"]["rear_dropout"]["interfaces"]["motion"] == "horizontal"
        && plan.rings.len() == 1
        && plan.cogs.len() == 1
        && (!installed || drive["sizing"]["mode"] != "single_speed");
    if plan.line == Line::Belt || new_single {
        let front = changes.get(RINGS.key).unwrap_or(&drive[RINGS.key])[0].clone();
        let mut rear = changes.get(COGS.key).unwrap_or(&drive[COGS.key])[0].clone();
        rear["chainline_mm"] = front["chainline_mm"].clone();
        changes[COGS.key] = json!([rear]);
        changes[RINGS.key] = json!([front]);
        changes[RINGS.selection] = json!(0);
        changes[COGS.selection] = json!(0);
    }
    // Sizing: belt, a single pair, or a derailleur chain.
    let mode = match (plan.line, plan.rings.len() == 1 && plan.cogs.len() == 1) {
        (Line::Belt, _) => "belt",
        (_, true) => "single_speed",
        _ => "derailleur",
    };
    let mut sizing = drive["sizing"].as_object().cloned().map(Value::Object).unwrap_or_else(|| json!({}));
    if mode == "derailleur" && !drive["sizing"].is_object() {
        changes["sizing"] = Value::Null;
    } else {
        sizing["mode"] = json!(mode);
        sizing["belt_pitch_mm"] = json!(dc::BELT_PITCH_MM);
        if let Some(o) = sizing.as_object_mut() {
            o.remove("gates");
            if mode != "belt" {
                o.remove("belt_teeth");
            }
        }
        if plan.line == Line::Belt {
            let mut gates = json!({"product_line":st.belt_line});
            for (field, id) in [
                ("front_sprocket_part_number", &st.belt_front),
                ("rear_sprocket_part_number", &st.belt_rear),
                ("belt_part_number", &st.belt),
            ] {
                let r = record(id);
                if !r.is_null() {
                    gates[field] = part_number(r).clone();
                }
            }
            gates["tensioner_kind"] = json!(st.tensioner.id());
            gates["frame_opening"] = json!(if st.split { "frame_split" } else { "unknown" });
            if st.tensioner != Tensioner::None {
                gates["adjustment_shorter_mm"] = json!(st.shorter_mm.clamp(0.0, 200.0));
                gates["adjustment_longer_mm"] = json!(st.longer_mm.clamp(0.0, 200.0));
            }
            for (field, id) in [("front_mount", &st.belt_front), ("rear_mount", &st.belt_rear)] {
                if let Some(mount) = record(id)["interfaces"]["mount"].as_str() {
                    gates[field] = json!(mount);
                }
            }
            sizing["gates"] = gates;
        }
        changes["sizing"] = sizing;
    }
    // Catalogue bindings: the internal stage, the freehub body, the derailleurs.
    let mut catalog = drive["catalog"].as_object().cloned().unwrap_or_default();
    for key in [
        "internal_drive",
        "cassette_id",
        "chain_id",
        "front_derailleur_id",
        "rear_derailleur_id",
        "front_derailleur_mount",
        "rear_derailleur_mount",
    ] {
        catalog.remove(key);
    }
    let mut fit = catalog.remove("frame_fit").and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let internal = config.front_record().or(config.rear_record());
    if let Some(product) = internal {
        let mut binding = json!({"id":product["id"]});
        if !array(&product["drivetrain"]["ratios"]).is_empty() {
            let keep = drive["catalog"]["internal_drive"]["gear_index"]
                .as_u64()
                .filter(|_| drive["catalog"]["internal_drive"]["id"] == product["id"]);
            let count = array(&product["drivetrain"]["ratios"]).len() as u64;
            binding["gear_index"] = json!(keep.filter(|g| *g < count).unwrap_or(0));
        }
        catalog.insert("internal_drive".into(), binding);
        fit.insert("drive_line".into(), json!(if plan.line == Line::Belt { "belt" } else { "chain" }));
        if plan.rear == Rear::HubCassette {
            let cassette = snapshot(&st.cassette);
            if cassette.is_null() {
                return Err(lang.t("driveConfig.rule.chooseCassette").into());
            }
            catalog.insert("cassette_id".into(), cassette["id"].clone());
        }
    } else {
        fit.remove("drive_line");
    }
    // The freehub body is the rear sprocket interface of a derailleur hub.
    let body_ids: Vec<&str> = dc::freehub_bodies().into_iter().map(|(id, _)| id).collect();
    if fit.get("rear_sprocket_interface").and_then(Value::as_str).is_some_and(|v| body_ids.contains(&v)) {
        fit.remove("rear_sprocket_interface");
    }
    if plan.rear == Rear::Cassette && !st.freehub.is_empty() {
        fit.insert("rear_sprocket_interface".into(), json!(st.freehub));
    }
    if !fit.is_empty() {
        catalog.insert("frame_fit".into(), Value::Object(fit));
    }
    for (key, id) in [("rear_derailleur_id", &st.rear_derailleur), ("front_derailleur_id", &st.front_derailleur), ("chain_id", &st.chain)] {
        if !id.is_empty() {
            catalog.insert(key.into(), json!(id));
        }
    }
    changes["catalog"] = if catalog.is_empty() { Value::Null } else { Value::Object(catalog) };
    if plan.rear != Rear::Cassette && !drive["rear_derailleur"].is_null() {
        changes["rear_derailleur"] = Value::Null;
    }
    if plan.rings.len() < 2 && !drive["front_derailleur"].is_null() {
        changes["front_derailleur"] = Value::Null;
    }
    // Bindings that the new plan no longer uses go before the edit.
    let mut kept = doc["component_presets"].clone();
    if let Some(presets) = kept.as_object_mut() {
        if st.crankset.is_empty() {
            presets.remove("crankset");
        }
        if st.cassette.is_empty() || plan.rear != Rear::Cassette {
            presets.remove("cassette");
        }
        if st.rear_derailleur.is_empty() {
            presets.remove("rear_derailleur");
        }
        if st.front_derailleur.is_empty() {
            presets.remove("front_derailleur");
        }
        let bindings: serde_json::Map<String, Value> =
            presets.iter().filter(|(k, _)| super::BINDINGS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        replace_bindings(&mut doc, &Value::Object(bindings));
    }
    doc = drive_edit(app, &doc, changes)?;
    for (slot, wanted) in [
        ("crankset", &st.crankset),
        ("cassette", &st.cassette),
        ("rear_derailleur", &st.rear_derailleur),
        ("front_derailleur", &st.front_derailleur),
    ] {
        if wanted.is_empty() || slot == "cassette" && plan.rear != Rear::Cassette {
            continue;
        }
        let previous = &source["component_presets"][slot];
        let derailleur = slot.ends_with("_derailleur");
        let same = if derailleur { previous["id"] == wanted.as_str() } else { snapshot_id(previous) == *wanted };
        if same {
            continue;
        }
        let chosen = if derailleur { json!({"id":wanted}) } else { snapshot(wanted) };
        let mut payload = json!({"document":doc,"slot":slot,"snapshot":chosen});
        if !derailleur {
            let part = if slot == "crankset" { RINGS } else { COGS };
            if let Some(rows) = catalog_rows(app, &doc["drivetrain"], part, &chosen["parameters"])? {
                payload["gear_rows"] = json!(rows);
            }
        }
        doc = app.engine.operation("component.catalog_apply", payload)?;
    }
    let previous = drive_snapshot(source);
    if installed && drive_snapshot(&doc) != previous {
        doc["previous_drivetrain"] = previous;
    }
    Ok(doc)
}

/// A finding as the window shows it.
pub fn message(lang: Lang, f: &Finding) -> String {
    let mut args: Vec<(&str, String)> = f.args.iter().map(|(k, v)| (*k, v.clone())).collect();
    for (k, v) in &mut args {
        if *k == "reason" {
            *v = lang.t(&format!("driveConfig.reason.{v}")).to_string();
        }
    }
    let pairs: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
    lang.f(f.key, &pairs)
}

fn source_line(lang: Lang, f: &Finding) -> Option<String> {
    let id = f.source.as_deref()?;
    let title = dc::source(id)
        .and_then(|s| s["title"].as_str().map(str::to_string))
        .or_else(|| {
            crate::engine::catalog_records().sources.iter().find(|s| s["id"] == id).and_then(|s| s["title"].as_str().map(str::to_string))
        })
        .unwrap_or_else(|| id.to_string());
    Some(lang.f("driveConfig.source", &[("title", title.as_str())]))
}

// ----- key data shown under a pick -----------------------------------------------

fn teeth_label(lang: Lang, count: &str) -> String {
    lang.f("drive.gearTeeth", &[("count", count)])
}

/// How a sprocket mounts, in words; a value the tables do not know stays as words.
pub fn mount_label(lang: Lang, mount: &str) -> String {
    let key = format!("driveParts.mount.{mount}");
    if lang.has(&key) { lang.t(&key).to_owned() } else { mount.replace('_', " ") }
}

pub(super) fn key_data(lang: Lang, r: &Value) -> String {
    let d = &r["drivetrain"];
    let mut parts = Vec::new();
    let n = |key: &str, v: String| lang.f(key, &[("n", v.as_str())]);
    match r["kind"].as_str() {
        Some("cassette") => {
            let teeth = dc::cassette_teeth(r);
            if let (Some(a), Some(b)) = (teeth.first(), teeth.last()) {
                parts.push(n("driveConfig.data.speeds", teeth.len().to_string()));
                parts.push(teeth_label(lang, &format!("{a}–{b}")));
                parts.push(format!("{:.0}%", f64::from(*b) / f64::from(*a) * 100.0));
            }
            if let Some(body) = dc::cassette_bodies(r).first() {
                parts.push(dc::body_name(body).to_string());
            }
        }
        Some("crankset") => {
            let teeth = dc::chainring_teeth(r);
            parts.push(teeth_label(lang, &teeth.iter().map(u32::to_string).collect::<Vec<_>>().join("/")));
            if let Some(s) = dc::speeds(r).last() {
                parts.push(n("driveConfig.data.speeds", s.to_string()));
            }
        }
        Some("rear_derailleur") => {
            if let Some(s) = dc::speeds(r).last() {
                parts.push(n("driveConfig.data.speeds", s.to_string()));
            }
            if let Some(m) = d["largest_cog_max_teeth"].as_u64() {
                parts.push(n("driveConfig.data.maxCog", m.to_string()));
            }
            if let Some(c) = d["capacity_teeth"].as_u64() {
                parts.push(n("driveConfig.data.capacity", c.to_string()));
            }
        }
        Some("front_derailleur") => {
            if let Some(m) = d["largest_ring_max_teeth"].as_u64() {
                parts.push(n("driveConfig.data.maxRing", m.to_string()));
            }
            if let Some(c) = d["capacity_teeth"].as_u64() {
                parts.push(n("driveConfig.data.capacity", c.to_string()));
            }
        }
        Some("chain") => {
            if let Some(s) = dc::speeds(r).last() {
                parts.push(n("driveConfig.data.speeds", s.to_string()));
            }
        }
        Some("internal_drive") if dc::system_type(r) == "cvt_hub" => {
            parts.push(lang.t("driveConfig.data.stepless").to_string());
            if let Some(p) = d["ratio_range_percent"].as_f64() {
                parts.push(format!("{p:.0}%"));
            }
            if let Some(m) = dc::limits(r).and_then(|l| l["min_ratio"].as_f64()) {
                parts.push(n("driveConfig.data.minRatio", lang.number(m, 2)));
            }
        }
        Some("internal_drive") => {
            let ratios = dc::internal_ratios(r);
            parts.push(n("driveConfig.data.speeds", ratios.len().to_string()));
            if ratios.len() > 1 {
                let (lo, hi) = ratios.iter().fold((f64::MAX, 0.0_f64), |(a, b), &x| (a.min(x), b.max(x)));
                parts.push(format!("{:.0}%", hi / lo * 100.0));
            }
            if let Some(m) = d["fit"]["minimum_primary_ratio"].as_f64().or(dc::limits(r).and_then(|l| l["min_ratio"].as_f64())) {
                parts.push(n("driveConfig.data.minRatio", lang.number(m, 2)));
            }
            if let Some(m) = d["fit"]["min_chainring_teeth"].as_u64() {
                parts.push(n("driveConfig.data.minRing", m.to_string()));
            }
        }
        Some("belt_sprocket") => {
            // The teeth are in the name already.
            if let Some(mount) = r["interfaces"]["mount"].as_str() {
                parts.push(mount_label(lang, mount));
            }
        }
        _ => {}
    }
    if let Some(g) = r["mass_g"].as_f64() {
        parts.push(format!("{g:.0} g"));
    }
    parts.join(" · ")
}

// ----- drawing ----------------------------------------------------------------------

const LEFT_W: f32 = 372.0;
const LABEL_W: f32 = 108.0;
const GAP: f32 = 16.0;

/// The window's size and place on `screen`: the widest window the shared
/// rules allow (two columns), at most 85% of the screen each way and centred,
/// so it never opens cut off; the columns scroll inside it. A phone on its side gives it the
/// whole screen.
pub fn window_rect(screen: Rect) -> Rect {
    if screen.height() < panels::SHORT_WINDOW {
        return Rect::from_center_size(screen.center(), (screen.size() - egui::Vec2::splat(16.0)).min(vec2(panels::WINDOW.max, 700.0)));
    }
    let w = if screen.width() < 520.0 {
        (screen.width() - 24.0).clamp(240.0, panels::WINDOW.max).min(screen.width())
    } else {
        panels::WINDOW.max.min(panels::WINDOW_MAX_SHARE * screen.width()).max(0.0)
    };
    let h = if screen.width() < 520.0 {
        (screen.height() - 48.0).clamp(240.0, 700.0).min(screen.height())
    } else {
        700.0_f32.min(panels::WINDOW_MAX_SHARE * screen.height()).max(0.0)
    };
    Rect::from_center_size(screen.center(), vec2(w, h))
}

/// What the footer asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    None,
    Apply,
    Cancel,
    Dismiss,
}

/// Draw the window: header, two columns, footer with Cancel and the one Apply.
#[inline(never)]
pub fn window(app: &mut BikeCraftApp, ui: &Ui, title: &str, icon: &str, focus_cancel: bool) {
    let ctx = ui.ctx().clone();
    let id = Id::unique(("form-window", app.doc().id, Some(CMD)));
    let area = egui::Modal::default_area(id).fade_in(false);
    let screen = ctx.content_rect();
    let placed = window_rect(screen);
    let area = area.anchor(Align2::CENTER_CENTER, placed.center() - screen.center());
    let t = app.tokens;
    let lang = app.lang();
    let Some(mut config) = app.panel_mut().and_then(|p| p.drive.take()) else { return };
    let mut outcome = Outcome::None;
    egui::Modal::new(id).area(area).frame(egui::Frame::NONE).show(&ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(placed.size(), Sense::hover());
        app.probe.window = Some(rect);
        widgets::paint_card(ui, rect, &t);
        ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::same(size::RADIUS_LG - 1), t.panel);
        let apply = lang.t("apply");
        let clean = lang.t(if app.doc().document["drivetrain"].is_object() { "done" } else { "componenti.add" });
        let label = if config.has_edits() { apply } else { clean };
        let (foot, row, recovery) = crate::form_ui::footer_rows(app, ui, rect, (14., 14.), &[label, lang.t("cancel")]);
        crate::form_ui::header_beside(ui, &t, rect, row, icon, title);
        let close = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
        let close_button = widgets::icon_button_at(ui, close, "x", lang.t("close"), t.icon, t.hover);
        if close_button.clicked() {
            outcome = Outcome::Dismiss;
        }
        let mut body = Rect::from_min_max(
            pos2(rect.left() + 14.0, rect.top() + panels::HEADER_HEIGHT + 8.0),
            pos2(rect.right() - 14.0, foot.top() - 6.0),
        );
        // The refusal has its own line, never over the buttons.
        if let Some(error) = &config.error {
            crate::form_ui::status_strip(ui, &t, &mut body, error, t.error);
        }
        if body.width() < 640.0 {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(body.expand2(vec2(4.0, 0.0)));
            let scroll = egui::ScrollArea::vertical().id_salt("drive-config-single").auto_shrink([false, false]);
            widgets::scroll_body(&mut child, scroll, &mut |ui| {
                let col_w = (body.width() - 12.0).max(160.0);
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                choices(ui, &t, lang, &mut config);
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
                gears(ui, &t, lang, &mut config);
            });
        } else {
            let left_w = LEFT_W.min(body.width() * 0.45);
            let left = Rect::from_min_max(body.min, pos2(body.left() + left_w, body.bottom()));
            let right = Rect::from_min_max(pos2(left.right() + GAP, body.top()), body.max);
            ui.painter().vline(left.right() + GAP / 2.0, body.y_range(), Stroke::new(1.0, t.border));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(left).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(left.expand2(vec2(4.0, 0.0)));
            let scroll = egui::ScrollArea::vertical().id_salt("drive-config-left").auto_shrink([false, false]);
            widgets::scroll_body(&mut child, scroll, &mut |ui| {
                ui.set_width(left.width() - 10.0);
                choices(ui, &t, lang, &mut config);
            });
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(right.expand2(vec2(4.0, 0.0)));
            let scroll = egui::ScrollArea::vertical().id_salt("drive-config-right").auto_shrink([false, false]);
            widgets::scroll_body(&mut child, scroll, &mut |ui| {
                ui.set_width(right.width() - 10.0);
                gears(ui, &t, lang, &mut config);
            });
        }
        // A choice changed since the engine refused: what it said may be untrue now.
        if config.refused.as_ref().is_some_and(|(_, state)| *state != config.state) {
            (config.refused, config.error) = (None, None);
        }
        // Mark the refused input, as the other panels do.
        let rejected = config.rejected_input().map(|(key, _)| key).or(config.refused.as_ref().and_then(|(key, _)| *key));
        if let Some(field) = config.error.as_ref().and(rejected).and_then(|key| ui.ctx().read_response(Id::NULL.with(key))) {
            ui.painter().with_clip_rect(body.expand(2.0)).rect_stroke(
                field.rect.expand(3.0),
                CornerRadius::same(size::RADIUS_SM),
                Stroke::new(1.0, t.error),
                egui::StrokeKind::Outside,
            );
            crate::form_ui::mark_refused(ui, field.id);
        }
        let mut footer = crate::form_ui::footer_row(ui, row, foot.height() > panels::FOOTER_HEIGHT);
        config.pending_text = config.rejected_input().is_some();
        let edited = config.has_edits();
        let label = if edited { apply } else { clean };
        if widgets::button(&mut footer, label, widgets::Kind::Primary, edited || config.fits()).clicked() {
            outcome = Outcome::Apply;
        }
        let cancel = widgets::button(&mut footer, lang.t("cancel"), widgets::Kind::Quiet, true);
        // It took the place of the waiting window, whose focused button was down here.
        if focus_cancel {
            cancel.request_focus();
        }
        if cancel.clicked() {
            outcome = Outcome::Cancel;
        }
        crate::form_ui::pending_stay(app, &mut footer, recovery);
    });
    if let Some(p) = app.panel_mut().filter(|p| p.cmd == CMD && p.drive.is_none()) {
        p.drive = Some(config);
    }
    match outcome {
        Outcome::Apply => {
            // Through the one door every Apply takes: it starts the attempt.
            app.apply_panel();
        }
        Outcome::Cancel => app.close_panel(),
        Outcome::Dismiss => app.dismiss_panel(),
        Outcome::None => {}
    }
}

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let t = theme::tokens(ui.ctx());
    if ui.available_width() < 340.0 {
        ui.vertical(|ui| {
            ui.label(RichText::new(label).size(size::FONT_LABEL).color(t.text));
            ui.horizontal_wrapped(|ui| {
                add(ui);
            });
        });
        return;
    }
    ui.horizontal(|ui| {
        ui.set_min_height(size::ROW_HEIGHT);
        let (r, _) = ui.allocate_exact_size(vec2(LABEL_W, size::ROW_HEIGHT), Sense::hover());
        let shown = widgets::elide(ui, label, theme::font(size::FONT_LABEL), LABEL_W - 6.0);
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, shown, theme::font(size::FONT_LABEL), t.text);
        add(ui);
    });
}

/// A choice with long labels: the label column, then options that wrap.
fn chips<T: PartialEq + Copy>(ui: &mut Ui, label: &str, value: &mut T, options: &[(T, String)]) -> bool {
    let mut changed = false;
    let t = theme::tokens(ui.ctx());
    let draw_options = |ui: &mut Ui, value: &mut T, changed: &mut bool| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (option, text) in options {
                let chosen = *option == *value;
                let rt = if chosen {
                    RichText::new(text).font(theme::font_semibold(size::FONT_LABEL)).color(t.text)
                } else {
                    RichText::new(text).size(size::FONT_LABEL).color(t.text)
                };
                let resp = ui.selectable_label(chosen, rt);
                if resp.clicked() && !chosen {
                    *value = *option;
                    *changed = true;
                }
            }
        });
    };
    if ui.available_width() < 340.0 {
        ui.vertical(|ui| {
            ui.label(RichText::new(label).size(size::FONT_LABEL).color(t.text));
            draw_options(ui, value, &mut changed);
        });
        return changed;
    }
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(LABEL_W, size::ROW_HEIGHT), Sense::hover());
        let shown = widgets::elide(ui, label, theme::font(size::FONT_LABEL), LABEL_W - 6.0);
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, shown, theme::font(size::FONT_LABEL), t.text);
        ui.vertical(|ui| {
            ui.add_space(4.0);
            draw_options(ui, value, &mut changed);
        });
    });
    changed
}

fn note(ui: &mut Ui, text: &str, color: egui::Color32) {
    ui.label(RichText::new(text).size(size::FONT_SMALL).color(color));
}

/// A short list with a quick filter when it is long; returns the picked id.
fn picker(
    ui: &mut Ui,
    lang: Lang,
    key: &'static str,
    items: &[(String, String, String)],
    current: &str,
    empty: Option<&str>,
) -> Option<String> {
    let t = theme::tokens(ui.ctx());
    let id = Id::unique(("drive-pick", key));
    let shown = items
        .iter()
        .find(|(i, _, _)| i == current)
        .map_or_else(|| empty.map_or_else(|| lang.t("driveConfig.choose").to_string(), str::to_string), |(_, n, _)| n.clone());
    let mut picked = None;
    let width = ui.available_width() - 2.0;
    ui.vertical(|ui| {
        let combo = egui::ComboBox::from_id_salt(id).selected_text(shown).width(width).wrap();
        let hint = (items.len() > 12).then(|| lang.t("driveConfig.filter"));
        widgets::drop_down(ui, combo, hint, &mut |ui, filter| {
            let mut row = |ui: &mut Ui, item: &str, label: &str| {
                let option = ui.selectable_label(item == current, label);
                widgets::list_row(&option, item == current);
                if option.clicked() {
                    picked = Some(item.to_owned());
                }
            };
            if let Some(empty) = empty {
                row(ui, "", empty);
            }
            let mut count = 0;
            for (item, name, data) in items {
                if !filter.is_empty() && !dc::text_matches(&format!("{name} {data}"), filter) {
                    continue;
                }
                count += 1;
                row(ui, item, &if data.is_empty() { name.clone() } else { format!("{name}  ·  {data}") });
            }
            if count == 0 {
                ui.label(RichText::new(lang.t("driveConfig.noMatch")).color(t.text_dim));
            }
        });
        if let Some((_, _, data)) = items.iter().find(|(i, _, _)| i == current).filter(|(_, _, d)| !d.is_empty()) {
            note(ui, data, t.text_dim);
        } else if items.is_empty() {
            note(ui, lang.t("driveConfig.noneFit"), t.warning);
        } else {
            note(ui, &lang.f("driveConfig.count", &[("n", items.len().to_string().as_str())]), t.text_dim);
        }
    });
    picked
}

fn snapshot_items(lang: Lang, list: &[Value]) -> Vec<(String, String, String)> {
    list.iter().map(|s| (snapshot_id(s), super::name(s), key_data(lang, record(s["id"].as_str().unwrap_or(""))))).collect()
}

fn record_items(lang: Lang, list: &[&Value]) -> Vec<(String, String, String)> {
    list.iter().map(|r| (s(&r["id"]), dc::product_name(r), key_data(lang, r))).collect()
}

const CRANK: usize = 0;
const SHORTER: usize = 1;
const LONGER: usize = 2;
const CADENCE: usize = 3;
const RINGS_INPUT: usize = 4;
const COGS_INPUT: usize = 5;
const INPUT_LABELS: [&str; 6] = [
    "driveConfig.crankLength",
    "driveConfig.shorter",
    "driveConfig.longer",
    "driveConfig.cadence",
    "driveConfig.ringTeeth",
    "driveConfig.cogTeeth",
];

/// The accepted range of each numeric input, as passed to `number_field`.
fn input_range(key: usize) -> Option<(f64, f64)> {
    match key {
        CRANK => Some((100.0, 220.0)),
        SHORTER | LONGER => Some((0.0, 200.0)),
        CADENCE => Some((20.0, 200.0)),
        _ => None,
    }
}

/// The words beside a box are also its name for a screen reader.
fn name_box(ui: &Ui, response: &egui::Response, name: &str) {
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(name));
}

/// Teeth typed by hand: the draft lives in the configurator; it applies when the
/// field loses focus (Enter or Tab).
fn teeth_field(ui: &mut Ui, name: &str, id: usize, text: &mut String, enabled: bool) -> Option<String> {
    let id = Id::NULL.with(id);
    let resp = ui.add_enabled(enabled, egui::TextEdit::singleline(text).id(id).desired_width(ui.available_width() - 2.0));
    name_box(ui, &resp, name);
    reveal_rejected(ui, &resp);
    resp.lost_focus().then(|| text.clone())
}

/// A number field whose typed text survives frames while it has focus; the
/// value applies when it loses focus and is inside `range`.
#[inline(never)]
fn number_field(
    ui: &mut Ui,
    lang: Lang,
    draft: &mut Option<String>,
    key: usize,
    value: f64,
    (digits, width): (usize, f32),
    range: std::ops::RangeInclusive<f64>,
) -> Option<f64> {
    let shown = lang.number(value, digits);
    let id = Id::NULL.with(key);
    let mut text = draft.take().unwrap_or_else(|| shown.clone());
    let resp = ui.add(egui::TextEdit::singleline(&mut text).id(id).desired_width(width));
    name_box(ui, &resp, lang.t(INPUT_LABELS[key]));
    reveal_rejected(ui, &resp);
    let parse = |text: &str| text.trim().replace(',', ".").parse::<f64>().ok();
    let typed = parse(&text);
    if typed == parse(&shown) {
        return None;
    }
    if resp.lost_focus() && typed.is_some_and(|value| range.contains(&value)) {
        return typed;
    }
    *draft = Some(text);
    None
}

fn reveal_rejected(ui: &Ui, response: &egui::Response) {
    let pending = Id::NULL.with("drive-rejected-focus");
    if ui.data(|d| d.get_temp::<Id>(pending)) == Some(response.id) {
        response.scroll_to_me(Some(egui::Align::Center));
        if ui.clip_rect().contains(response.rect.center()) {
            response.request_focus();
            ui.data_mut(|d| d.remove::<Id>(pending));
        }
        ui.ctx().request_repaint();
    }
}

/// The left column: system, parts, belt, verdict.
fn choices(ui: &mut Ui, t: &Tokens, lang: Lang, c: &mut DriveConfig) {
    let tr = |k: &str| lang.t(k).to_string();
    widgets::section(ui, &tr("driveConfig.system"));
    // Drive line first: it decides which stages exist.
    let mut line = c.state.plan.line;
    row(ui, &tr("driveConfig.line"), |ui| {
        if widgets::segmented(
            ui,
            Id::unique("drive-line"),
            &mut line,
            &[(Line::Chain, tr("driveConfig.line.chain")), (Line::Belt, tr("driveConfig.line.belt"))],
        ) {
            c.set_line(line);
        }
    });
    let mut front = c.state.plan.front;
    let mut fronts = vec![(Front::Rings, tr("driveConfig.front.rings")), (Front::Gearbox, tr("driveConfig.front.gearbox"))];
    if c.state.plan.line == Line::Chain {
        fronts.push((Front::TwoSpeed, tr("driveConfig.front.twoSpeed")));
    }
    if chips(ui, &tr("driveConfig.front"), &mut front, &fronts) {
        c.set_front(front);
    }
    let mut rear = c.state.plan.rear;
    let rears: Vec<(Rear, String)> = dc::rear_choices(c.state.plan.front, c.state.plan.line)
        .iter()
        .map(|r| (*r, tr(&format!("driveConfig.rear.{}", rear_key(*r)))))
        .collect();
    if chips(ui, &tr("driveConfig.rear"), &mut rear, &rears) {
        c.set_rear(rear);
    }
    if c.state.plan.line == Line::Belt {
        note(ui, &tr("driveConfig.beltOnly"), t.text_dim);
    }
    let (_, max_rings) = dc::ring_limits(c.state.plan.front, c.state.plan.line);
    if max_rings > 1 {
        let mut n = c.state.plan.rings.len();
        row(ui, &tr("driveConfig.ringCount"), |ui| {
            if widgets::segmented(ui, Id::unique("drive-rings"), &mut n, &[(1, "1×".into()), (2, "2×".into()), (3, "3×".into())]) {
                c.set_ring_count(n);
            }
        });
    }

    // ----- parts
    widgets::section(ui, &tr("driveConfig.parts"));
    let plan = c.state.plan.clone();
    match plan.front {
        Front::Gearbox | Front::TwoSpeed => {
            let label = if plan.front == Front::Gearbox { "driveConfig.gearbox" } else { "driveConfig.twoSpeed" };
            let items = record_items(lang, &c.products(true));
            let current = c.state.front_product.clone();
            row(ui, &tr(label), |ui| {
                if let Some(id) = picker(ui, lang, "front_product", &items, &current, None) {
                    c.pick("front_product", &id);
                }
            });
        }
        Front::Rings => {}
    }
    if plan.line == Line::Chain {
        if plan.front == Front::Rings {
            let items = snapshot_items(lang, &c.cranksets());
            let current = c.state.crankset.clone();
            let manual = tr("driveConfig.manual");
            row(ui, &tr("driveConfig.crankset"), |ui| {
                if let Some(id) = picker(ui, lang, "crankset", &items, &current, Some(&manual)) {
                    c.pick("crankset", &id);
                }
            });
        }
        let label = c.teeth_label(true);
        let fixed = !c.state.crankset.is_empty()
            || plan.front == Front::TwoSpeed && record(&c.state.front_product)["drivetrain"]["fit"]["chainring_teeth"].is_number();
        let mut text = c.ring_text.clone();
        let mut typed = None;
        row(ui, &tr(label), |ui| typed = teeth_field(ui, &tr(label), RINGS_INPUT, &mut text, !fixed));
        c.ring_text = text;
        if let Some(v) = typed {
            c.set_teeth(true, &v);
        }
    }
    row(ui, &tr("driveConfig.crankLength"), |ui| {
        if let Some(v) = number_field(ui, lang, &mut c.numbers[CRANK], CRANK, c.state.crank_length, (1, 80.0), 100.0..=220.0) {
            c.state.crank_length = v;
        }
        ui.label(RichText::new("mm").size(size::FONT_SMALL).color(t.text_dim));
    });
    if matches!(plan.rear, Rear::Hub | Rear::HubCassette) {
        let items = record_items(lang, &c.products(false));
        let current = c.state.rear_product.clone();
        let label = if plan.rear == Rear::Hub { "driveConfig.hub" } else { "driveConfig.twoSpeedHub" };
        row(ui, &tr(label), |ui| {
            if let Some(id) = picker(ui, lang, "rear_product", &items, &current, None) {
                c.pick("rear_product", &id);
            }
        });
    }
    if matches!(plan.rear, Rear::Cassette | Rear::HubCassette) {
        let counts = c.speed_counts();
        let mut n = c.state.speeds;
        let options: Vec<(u32, String)> = counts.iter().map(|n| (*n, n.to_string())).collect();
        row(ui, &tr("driveConfig.speeds"), |ui| {
            if widgets::segmented(ui, Id::unique("drive-speeds"), &mut n, &options) {
                c.set_speeds(n);
            }
        });
        if plan.rear == Rear::Cassette {
            let mut items: Vec<(String, String, String)> =
                dc::freehub_bodies().into_iter().map(|(id, name)| (id.to_string(), name.to_string(), String::new())).collect();
            items.retain(|(id, _, _)| !id.starts_with("classified"));
            let current = c.state.freehub.clone();
            let any = tr("driveConfig.anyBody");
            row(ui, &tr("driveConfig.freehub"), |ui| {
                if let Some(id) = picker(ui, lang, "freehub", &items, &current, Some(&any)) {
                    c.pick("freehub", &id);
                }
            });
        }
        let items = snapshot_items(lang, &c.cassettes());
        let current = c.state.cassette.clone();
        let manual = tr("driveConfig.manual");
        row(ui, &tr("driveConfig.cassette"), |ui| {
            if let Some(id) = picker(ui, lang, "cassette", &items, &current, Some(&manual)) {
                c.pick("cassette", &id);
            }
        });
    }
    if plan.line == Line::Chain {
        let label = c.teeth_label(false);
        let mut text = c.cog_text.clone();
        let fixed = !c.state.cassette.is_empty();
        let mut typed = None;
        row(ui, &tr(label), |ui| typed = teeth_field(ui, &tr(label), COGS_INPUT, &mut text, !fixed));
        c.cog_text = text;
        if let Some(v) = typed {
            c.set_teeth(false, &v);
        }
    }
    if plan.rear == Rear::Cassette {
        let items = record_items(lang, &c.rear_derailleurs());
        let current = c.state.rear_derailleur.clone();
        let none = tr("driveConfig.notChosen");
        row(ui, &tr("driveConfig.rearDerailleur"), |ui| {
            if let Some(id) = picker(ui, lang, "rear_derailleur", &items, &current, Some(&none)) {
                c.pick("rear_derailleur", &id);
            }
        });
    }
    if plan.rings.len() > 1 {
        let items = record_items(lang, &c.front_derailleurs());
        let current = c.state.front_derailleur.clone();
        let none = tr("driveConfig.notChosen");
        row(ui, &tr("driveConfig.frontDerailleur"), |ui| {
            if let Some(id) = picker(ui, lang, "front_derailleur", &items, &current, Some(&none)) {
                c.pick("front_derailleur", &id);
            }
        });
    }
    if plan.line == Line::Chain && plan.rear == Rear::Cassette {
        let items = record_items(lang, &c.chains());
        let current = c.state.chain.clone();
        let none = tr("driveConfig.notChosen");
        row(ui, &tr("driveConfig.chain"), |ui| {
            if let Some(id) = picker(ui, lang, "chain", &items, &current, Some(&none)) {
                c.pick("chain", &id);
            }
        });
    }
    if plan.line == Line::Belt {
        belt_section(ui, t, lang, c);
    }

    // ----- verdict
    widgets::section(ui, &tr("driveConfig.verdict"));
    let findings = c.findings();
    let (mark, text, color) = if findings.iter().any(|f| f.level == Level::Block) {
        ("✕", tr("driveConfig.fails"), t.error)
    } else if findings.iter().any(|f| f.level == Level::Warn) {
        ("!", tr("driveCompat.toVerify"), t.warning)
    } else {
        ("✓", tr("driveConfig.fitsVerdict"), t.success)
    };
    // No green verdict beside a refusal, or over a typed value that Apply would refuse.
    if mark != "✓" || c.error.is_none() && c.rejected_input().is_none() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(mark).font(theme::font_semibold(size::FONT_LABEL)).color(color));
            ui.label(RichText::new(text).font(theme::font_semibold(size::FONT_LABEL)).color(color));
        });
    }
    for f in &findings {
        let color = if f.level == Level::Block { t.error } else { t.warning };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(if f.level == Level::Block { "•" } else { "!" }).size(size::FONT_SMALL).color(color));
            let r = ui.label(RichText::new(message(lang, f)).size(size::FONT_SMALL).color(color));
            if let Some(src) = source_line(lang, f) {
                r.on_hover_text(src);
            }
        });
        if let Some(src) = source_line(lang, f) {
            note(ui, &src, t.text_dim);
        }
    }
    ui.add_space(8.0);
}

fn rear_key(r: Rear) -> &'static str {
    match r {
        Rear::Cog => "cog",
        Rear::Cassette => "cassette",
        Rear::Hub => "hub",
        Rear::HubCassette => "hubCassette",
    }
}

fn tensioner_key(t: Tensioner) -> &'static str {
    match t {
        Tensioner::SlidingDropout => "sliding",
        Tensioner::RockerDropout => "rocker",
        Tensioner::EccentricBb => "eccentric",
        Tensioner::Tensioner => "tensioner",
        Tensioner::None => "none",
    }
}

fn belt_section(ui: &mut Ui, t: &Tokens, lang: Lang, c: &mut DriveConfig) {
    let tr = |k: &str| lang.t(k).to_string();
    widgets::section(ui, &tr("driveConfig.belt"));
    let mut line = c.state.belt_line.clone();
    row(ui, &tr("driveConfig.beltLine"), |ui| {
        let options: Vec<(&str, String)> = BELT_LINES.iter().map(|l| (*l, l.to_string())).collect();
        let mut sel = line.as_str();
        if widgets::segmented(ui, Id::unique("drive-belt-line"), &mut sel, &options) {
            line = sel.to_string();
        }
    });
    if line != c.state.belt_line {
        c.pick("belt_line", &line);
    }
    for (key, position, label) in [("belt_front", "front", "driveConfig.beltFront"), ("belt_rear", "rear", "driveConfig.beltRear")] {
        let list = sprockets(&c.state.belt_line, position);
        let items: Vec<(String, String, String)> = list
            .iter()
            .map(|r| (s(&r["id"]), format!("{} · {}", teeth_label(lang, &gates_teeth(r).to_string()), s(&r["sku"])), key_data(lang, r)))
            .collect();
        let current = if key == "belt_front" { c.state.belt_front.clone() } else { c.state.belt_rear.clone() };
        row(ui, &tr(label), |ui| {
            if let Some(id) = picker(ui, lang, key, &items, &current, None) {
                c.pick(key, &id);
            }
        });
    }
    let mut tension = c.state.tensioner;
    row(ui, &tr("driveConfig.tension"), |ui| {
        let current = tr(&format!("driveConfig.tension.{}", tensioner_key(tension)));
        let combo = egui::ComboBox::from_id_salt("drive-tension").selected_text(current).width(ui.available_width() - 2.0);
        widgets::drop_down(ui, combo, None, &mut |ui, _| {
            for option in Tensioner::ALL {
                let row = ui.selectable_value(&mut tension, option, tr(&format!("driveConfig.tension.{}", tensioner_key(option))));
                widgets::list_row(&row, tension == option);
            }
        });
    });
    if tension != c.state.tensioner {
        c.set_tensioner(tension);
    }
    if c.state.tensioner != Tensioner::None {
        row(ui, &tr("driveConfig.travel"), |ui| {
            ui.label(RichText::new("−").color(t.text_dim)).on_hover_text(tr("driveConfig.shorter"));
            if let Some(v) = number_field(ui, lang, &mut c.numbers[SHORTER], SHORTER, c.state.shorter_mm, (0, 48.0), 0.0..=200.0) {
                c.state.shorter_mm = v;
                c.sync();
            }
            ui.label(RichText::new("+").color(t.text_dim)).on_hover_text(tr("driveConfig.longer"));
            if let Some(v) = number_field(ui, lang, &mut c.numbers[LONGER], LONGER, c.state.longer_mm, (0, 48.0), 0.0..=200.0) {
                c.state.longer_mm = v;
                c.sync();
            }
            ui.label(RichText::new("mm").size(size::FONT_SMALL).color(t.text_dim));
        });
    }
    let mut split = c.state.split;
    if ui.checkbox(&mut split, tr("driveConfig.split")).changed() {
        c.state.split = split;
    }
    note(ui, &lang.f("driveConfig.centre", &[("mm", lang.number(c.centre_mm, 1).as_str())]), t.text_dim);
    // The belts around the frame's centre distance: the ones that fit and their neighbours.
    let fits = c.belt_fits();
    let shortlist = dc::belt_shortlist(&fits, c.centre_mm);
    egui::ScrollArea::horizontal().id_salt("drive-belts-hscroll").show(ui, |ui| {
        egui::Grid::new("drive-belts").num_columns(4).spacing(vec2(10.0, 3.0)).striped(true).show(ui, |ui| {
            for h in ["driveConfig.beltCol", "driveConfig.centreCol", "driveConfig.adjustCol", ""] {
                ui.label(RichText::new(if h.is_empty() { String::new() } else { tr(h) }).size(size::FONT_SMALL).color(t.text_dim));
            }
            ui.end_row();
            for b in &shortlist {
                let chosen = b.id == c.state.belt;
                let ink = if b.fits == Some(true) { t.text } else { t.text_dim };
                let label =
                    format!("{} {} · {} mm", c.state.belt_line, teeth_label(lang, &b.teeth.to_string()), lang.number(b.length_mm, 0));
                let resp = ui.selectable_label(chosen, RichText::new(label).size(size::FONT_SMALL).color(ink));
                if resp.clicked() {
                    c.pick("belt", &b.id.clone());
                }
                ui.label(RichText::new(b.centre_mm.map_or("—".into(), |v| lang.number(v, 1))).size(size::FONT_SMALL).color(ink));
                ui.label(RichText::new(b.delta_mm.map_or("—".into(), |v| lang.signed_number(v, 1))).size(size::FONT_SMALL).color(ink));
                let (mark, color) = match b.fits {
                    Some(true) => ("✓", t.success),
                    Some(false) => ("✕", t.error),
                    None => ("?", t.text_dim),
                };
                ui.label(RichText::new(mark).size(size::FONT_SMALL).color(color));
                ui.end_row();
            }
        });
    });
}

/// The right column: the gear chart, the totals and the speed table.
fn gears(ui: &mut Ui, t: &Tokens, lang: Lang, c: &mut DriveConfig) {
    let tr = |k: &str| lang.t(k).to_string();
    widgets::section(ui, &tr("driveConfig.gears"));
    let narrow = ui.available_width() < 380.0;
    ui.horizontal_wrapped(|ui| {
        let mut scale = c.scale;
        let options = [
            (Scale::Ratio, tr("driveConfig.scale.ratio")),
            (Scale::GearInches, tr("driveConfig.scale.inches")),
            (Scale::Development, tr("driveConfig.scale.development")),
            (Scale::Speed, tr("driveConfig.scale.speed")),
            (Scale::GainRatio, tr("driveConfig.scale.gain")),
        ];
        if narrow {
            for (opt, label) in &options {
                let chosen = *opt == scale;
                let rt = if chosen {
                    RichText::new(label).font(theme::font_semibold(size::FONT_SMALL)).color(t.text)
                } else {
                    RichText::new(label).size(size::FONT_SMALL).color(t.text)
                };
                if ui.selectable_label(chosen, rt).clicked() && !chosen {
                    c.scale = *opt;
                }
            }
        } else if widgets::segmented(ui, Id::unique("drive-scale"), &mut scale, &options) {
            c.scale = scale;
        }
        let width = |label: String, size| ui.painter().layout_no_wrap(label, theme::font(size), t.text).size().x;
        let cadence_width = width(tr("driveConfig.cadence"), size::FONT_LABEL)
            + width(tr("driveConfig.cadenceUnit"), size::FONT_SMALL)
            + 52.0
            + 2.0 * ui.spacing().item_spacing.x;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width().max(cadence_width).min(ui.available_width().max(180.0)), size::CONTROL_HEIGHT),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                // The row ends where the scroll bar floats: a unit as wide as "U/min" keeps clear of it.
                ui.add_space(4.0);
                ui.label(RichText::new(tr("driveConfig.cadenceUnit")).size(size::FONT_SMALL).color(t.text_dim));
                if let Some(v) = number_field(ui, lang, &mut c.numbers[CADENCE], CADENCE, c.state.cadence, (0, 40.0), 20.0..=200.0) {
                    c.state.cadence = v;
                }
                ui.label(RichText::new(tr("driveConfig.cadence")).size(size::FONT_LABEL).color(t.text));
            },
        );
    });
    ui.add_space(4.0);
    let table = c.table();
    chart(ui, t, lang, c, &table);
    let circ = c.wheel_mm * std::f64::consts::PI;
    note(ui, &lang.f("driveConfig.wheel", &[("d", lang.number(c.wheel_mm, 0).as_str()), ("c", lang.number(circ, 0).as_str())]), t.text_dim);
    if c.scale == Scale::GainRatio {
        let radius = lang.number(c.wheel_mm / 2.0, 0);
        let crank = lang.number(c.state.crank_length, 1);
        ui.label(
            RichText::new(lang.f("driveConfig.gainBasis", &[("r", radius.as_str()), ("crank", crank.as_str())]))
                .size(size::FONT_SMALL)
                .color(t.text_dim),
        )
        .on_hover_text(lang.t("driveConfig.gainHelp"));
    }
    ui.add_space(6.0);
    let speed = |r: f64| c.value(r, Scale::Speed);
    let stats = [
        (tr("driveConfig.range"), format!("{:.0}%", table.range_pct)),
        (
            tr("driveConfig.step"),
            if c.stepless() { tr("driveConfig.data.stepless") } else { format!("{}%", lang.number(table.mean_step_pct, 1)) },
        ),
        (
            lang.f("driveConfig.speedAt", &[("rpm", format!("{:.0}", c.state.cadence).as_str())]),
            format!("{}–{} km/h", lang.number(speed(table.lowest), 1), lang.number(speed(table.highest), 1)),
        ),
    ];
    let paint_stat = |ui: &mut Ui, w: f32, label: &str, value: &str| {
        let (r, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
        ui.painter().rect(r, CornerRadius::same(size::RADIUS_MD), t.panel_header, Stroke::new(1.0, t.border), StrokeKind::Inside);
        ui.painter().text(r.left_top() + vec2(8.0, 6.0), Align2::LEFT_TOP, label, theme::font(size::FONT_SMALL), t.text_dim);
        ui.painter().text(r.left_bottom() + vec2(8.0, -6.0), Align2::LEFT_BOTTOM, value, theme::font_semibold(size::FONT_SUBTITLE), t.text);
    };
    if narrow {
        let w = ui.available_width();
        for (label, value) in &stats {
            paint_stat(ui, w, label, value);
        }
    } else {
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 16.0) / 3.0;
            for (label, value) in &stats {
                paint_stat(ui, w, label, value);
            }
        });
    }
    ui.add_space(8.0);
    speed_table(ui, t, lang, c, &table);
}

fn row_label(lang: Lang, c: &DriveConfig, r: &dc::GearRow) -> String {
    let mut label = teeth_label(lang, &r.ring.to_string());
    if let Some(g) = r.front_gear {
        let ratios = c.front_record().map_or_else(|| vec![1.0], dc::internal_ratios);
        label = format!("{label} ×{}", lang.number(ratios.get(g).copied().unwrap_or(1.0), 2));
    }
    if let Some(g) = r.rear_gear {
        let ratios = c.rear_record().map_or_else(|| vec![1.0], dc::internal_ratios);
        label = format!("{label} ×{}", lang.number(ratios.get(g).copied().unwrap_or(1.0), 2));
    }
    let _ = lang;
    label
}

fn nice_step(span: f64) -> f64 {
    let raw = span / 6.0;
    let mag = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag)
}

fn unit(scale: Scale) -> &'static str {
    match scale {
        Scale::Ratio => "",
        Scale::GearInches => "in",
        Scale::Development => "m",
        Scale::Speed => "km/h",
        Scale::GainRatio => "",
    }
}

fn format_value(lang: Lang, scale: Scale, v: f64) -> String {
    lang.number(v, if matches!(scale, Scale::GearInches | Scale::Speed) { 1 } else { 2 })
}

/// Each gear a mark on one horizontal scale, one row per chainring (and
/// internal gear), so overlaps and steps show.
fn chart(ui: &mut Ui, t: &Tokens, lang: Lang, c: &DriveConfig, table: &dc::GearTable) {
    let rows = &table.rows;
    let row_h = 30.0;
    let label_w = 86.0;
    let height = 12.0 + row_h * rows.len().max(1) as f32 + 26.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(size::RADIUS_MD), t.field, Stroke::new(1.0, t.border), StrokeKind::Inside);
    if rows.iter().all(|r| r.gears.is_empty()) {
        p.text(rect.center(), Align2::CENTER_CENTER, lang.t("driveConfig.noGears"), theme::font(size::FONT_BODY), t.text_dim);
        return;
    }
    let value = |r: f64| c.value(r, c.scale);
    let (mut lo, mut hi) = (value(table.lowest), value(table.highest));
    // A single gear (or a very narrow range) still gets a readable axis.
    let pad = ((hi.abs() * 0.25) - (hi - lo)).max(0.0) / 2.0;
    (lo, hi) = (lo - pad, hi + pad);
    let step = nice_step((hi - lo).max(1e-6));
    let start = (lo / step).floor() * step;
    let end = (hi / step).ceil() * step;
    let plot = Rect::from_min_max(pos2(rect.left() + label_w, rect.top() + 10.0), pos2(rect.right() - 14.0, rect.bottom() - 24.0));
    let x = |v: f64| plot.left() + ((v - start) / (end - start).max(1e-9)) as f32 * plot.width();
    let mut tick = start;
    while tick <= end + step * 0.01 {
        let px = x(tick);
        p.vline(px, plot.y_range(), Stroke::new(1.0, t.border));
        p.text(
            pos2(px, plot.bottom() + 4.0),
            Align2::CENTER_TOP,
            format_value(lang, c.scale, tick),
            theme::font(size::FONT_SMALL),
            t.text_dim,
        );
        tick += step;
    }
    p.text(pos2(rect.left() + 10.0, plot.bottom() + 4.0), Align2::LEFT_TOP, unit(c.scale), theme::font(size::FONT_SMALL), t.text_dim);
    let hover = resp.hover_pos();
    let mut hovered: Option<(dc::Gear, f32, f32)> = None;
    for (i, r) in rows.iter().enumerate() {
        let y = plot.top() + row_h * (i as f32 + 0.5);
        p.text(pos2(rect.left() + 10.0, y), Align2::LEFT_CENTER, row_label(lang, c, r), theme::font_semibold(size::FONT_BODY), t.text);
        if let (Some(a), Some(b)) = (r.gears.first(), r.gears.last()) {
            p.hline(x(value(a.ratio))..=x(value(b.ratio)), y, Stroke::new(2.0, t.control_border));
        }
        for g in &r.gears {
            let px = x(value(g.ratio));
            if hover.is_some_and(|h| (h.x - px).abs() <= 4.0 && (h.y - y).abs() <= row_h / 2.0) {
                hovered = Some((*g, px, y));
            }
            p.rect_filled(Rect::from_center_size(pos2(px, y), vec2(3.0, 18.0)), CornerRadius::same(1), t.text);
        }
    }
    if let Some((g, px, y)) = hovered {
        p.rect_filled(Rect::from_center_size(pos2(px, y), vec2(5.0, 22.0)), CornerRadius::same(2), t.accent);
        let mut text = format!("{}×{}", g.ring, g.cog);
        if let Some(n) = g.front_gear.or(g.rear_gear) {
            text = lang.f("driveConfig.gearN", &[("teeth", text.as_str()), ("n", (n + 1).to_string().as_str())]);
        }
        let speed = c.value(g.ratio, Scale::Speed);
        let dev = c.value(g.ratio, Scale::Development);
        let gain = lang.f("driveConfig.gainValue", &[("g", lang.number(c.value(g.ratio, Scale::GainRatio), 2).as_str())]);
        resp.on_hover_text_at_pointer(format!(
            "{text} · {} · {} m · {} km/h · {gain}",
            lang.number(g.ratio, 2),
            lang.number(dev, 2),
            lang.number(speed, 1)
        ));
    } else if c.scale == Scale::GainRatio {
        resp.on_hover_text(lang.t("driveConfig.gainHelp"));
    }
}

/// Speed and gain ratio per gear at the cadence: a matrix (cogs × chainrings)
/// for a plain derailleur drive, one line per gear otherwise.
fn speed_table(ui: &mut Ui, t: &Tokens, lang: Lang, c: &DriveConfig, table: &dc::GearTable) {
    let tr = |k: &str| lang.t(k).to_string();
    let speed = |r: f64| c.value(r, Scale::Speed);
    let gain = |r: f64| lang.number(c.value(r, Scale::GainRatio), 2);
    let small = |s: String, ink| RichText::new(s).size(size::FONT_SMALL).color(ink);
    let plain = c.state.plan.rear == Rear::Cassette && c.state.plan.front == Front::Rings;
    if plain {
        // Each ring gets a speed and a gain ratio column.
        ui.label(small(tr("driveConfig.matrixLegend"), t.text_dim)).on_hover_text(tr("driveConfig.gainHelp"));
    }
    egui::ScrollArea::horizontal().id_salt("drive-speed-hscroll").show(ui, |ui| {
        egui::Grid::new("drive-speed-table").striped(true).spacing(vec2(14.0, 2.0)).show(ui, |ui| {
            if plain {
                ui.label(small(tr("driveConfig.col.cog"), t.text_dim));
                for r in &table.rows {
                    ui.label(small(teeth_label(lang, &r.ring.to_string()), t.text_dim));
                    ui.label(small(tr("driveConfig.col.gain"), t.text_dim)).on_hover_text(tr("driveConfig.gainHelp"));
                }
                ui.end_row();
                for &cog in &c.state.plan.cogs {
                    ui.label(small(teeth_label(lang, &cog.to_string()), t.text_dim));
                    for r in &table.rows {
                        let g = r.gears.iter().find(|g| g.cog == cog);
                        ui.label(small(g.map_or("—".into(), |g| lang.number(speed(g.ratio), 1)), t.text));
                        ui.label(small(g.map_or("—".into(), |g| gain(g.ratio)), t.text_dim));
                    }
                    ui.end_row();
                }
            } else {
                for h in [
                    "driveConfig.col.group",
                    "driveConfig.col.gear",
                    "driveConfig.col.ratio",
                    "driveConfig.col.development",
                    "driveConfig.col.speed",
                    "driveConfig.col.gain",
                    "driveConfig.col.step",
                ] {
                    let head = ui.label(small(tr(h), t.text_dim));
                    if h == "driveConfig.col.gain" {
                        head.on_hover_text(tr("driveConfig.gainHelp"));
                    }
                }
                ui.end_row();
                for r in &table.rows {
                    let label = row_label(lang, c, r);
                    for (i, g) in r.gears.iter().enumerate() {
                        ui.label(small(if i == 0 { label.clone() } else { String::new() }, t.text_dim));
                        let gear = match (g.front_gear, g.rear_gear, r.rear_gear) {
                            (_, Some(n), None) if c.stepless() => tr(if n == 0 { "driveConfig.lowEnd" } else { "driveConfig.highEnd" }),
                            (_, Some(n), None) => (n + 1).to_string(),
                            (Some(n), _, _) if r.gears.len() == 1 => (n + 1).to_string(),
                            _ => format!("{}×{}", g.ring, g.cog),
                        };
                        ui.label(small(gear, t.text));
                        ui.label(small(lang.number(g.ratio, 2), t.text));
                        ui.label(small(format!("{} m", lang.number(c.value(g.ratio, Scale::Development), 2)), t.text));
                        ui.label(small(lang.number(speed(g.ratio), 1), t.text));
                        ui.label(small(gain(g.ratio), t.text));
                        let step = if i == 0 || c.stepless() { String::new() } else { format!("{:.0}%", r.steps_pct[i - 1]) };
                        ui.label(small(step, t.text_dim));
                        ui.end_row();
                    }
                }
            }
        });
    });
}

#[cfg(test)]
mod teeth_tests {
    use super::parse_teeth;

    #[test]
    fn any_white_space_before_a_sign_is_a_space() {
        for space in [" ", "\t", "\n", "\r\n", "\u{a0}", "\u{2009}", "\u{202f}", "\u{3000}"] {
            for before in ["50", "50 /", "50,"] {
                assert_eq!(parse_teeth(&format!("{before}{space}-34")), None, "{before:?} {space:?}");
            }
            assert_eq!(parse_teeth(&format!("50{space}-{space}34")), Some(vec![50, 34]), "{space:?}");
            assert_eq!(parse_teeth(&format!("50{space}34")), Some(vec![50, 34]), "{space:?}");
        }
        assert_eq!(parse_teeth("50-34"), Some(vec![50, 34]));
    }
}

#[cfg(test)]
mod travel_tests {
    use super::*;

    /// R4-08: Apply right after typing a travel ends as leaving its box first.
    #[test]
    fn a_travel_typed_and_applied_at_once_settles_the_belt() {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Default::default(), false);
        app.new_from_starter("metal_endurance_road_l");
        let mut left = DriveConfig::open(&app);
        left.state.plan.line = Line::Belt;
        left.state.tensioner = Tensioner::SlidingDropout;
        (left.state.shorter_mm, left.state.longer_mm) = (150., 150.);
        left.sync();
        // The longest belt that fits needs the longer side of the travel.
        let longest = left.belt_fits().into_iter().filter(|b| b.fits == Some(true)).max_by_key(|b| b.teeth).unwrap();
        left.state.belt = longest.id.clone();
        left.sync();
        assert_eq!(left.state.belt, longest.id);
        let mut at_once = DriveConfig::open(&app);
        at_once.state = left.state.clone();
        at_once.numbers[LONGER] = Some("0".into());
        at_once.ring_text = "50 / oops".into();
        left.state.longer_mm = 0.;
        left.sync();
        assert_ne!(left.state.belt, longest.id, "the travel does not decide the belt");
        at_once.take_typed();
        assert_eq!((at_once.state.longer_mm, at_once.state.belt.clone()), (0., left.state.belt.clone()));
        assert_eq!(at_once.ring_text, "50 / oops", "the other pending text stays");
    }
}
