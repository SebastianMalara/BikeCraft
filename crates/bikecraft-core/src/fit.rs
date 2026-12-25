//! User-defined affine fit schemes and explicit, solver-checked applications.
use crate::{
    assembly, documents, interfaces::vector, models, rider, CoreError, CoreResult, Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const MAX_LENGTH: f64 = 10_000.;

const ANATOMY_AXES: &[(&str, &str)] = &[
    ("thigh_mm", "Anca–ginocchio"),
    ("shank_mm", "Ginocchio–caviglia"),
    ("torso_mm", "Anca–spalla"),
    ("upper_arm_mm", "Spalla–gomito"),
    ("forearm_mm", "Gomito–presa"),
    ("hip_x_mm", "Anca X dalla sella"),
    ("hip_z_mm", "Anca Z dalla sella"),
    ("ankle_from_heel_mm", "Caviglia dal tallone"),
    ("ankle_above_sole_mm", "Caviglia dalla suola"),
    ("nominal_foot_mm", "Lunghezza piede nominale"),
    ("nominal_heel_to_pedal_mm", "Tallone–pedale nominale"),
];

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
enum Target {
    SaddleHeight,
    SaddleXy,
    HandlebarXy,
    HandsXy,
    CrankLength,
    RiderAnatomy,
}

impl Target {
    fn description(self) -> (&'static str, &'static [&'static str], &'static str) {
        match self {
            Self::SaddleHeight => ("Altezza sella dal BB", &["distance"], "Sella e reggisella"),
            Self::SaddleXy => (
                "Riferimento sella dal BB",
                &["x", "z"],
                "Sella e reggisella",
            ),
            Self::HandlebarXy => ("Centro manubrio dal BB", &["x", "z"], "Forcella e cockpit"),
            Self::HandsXy => ("Presa mani dal BB", &["x", "z"], "Forcella e cockpit"),
            Self::CrankLength => ("Lunghezza pedivella", &["length"], "Trasmissione"),
            Self::RiderAnatomy => ("Misure del manichino", &[], ""),
        }
    }

    fn current(self, solved: &Value) -> Option<Vec<f64>> {
        let point = |datum| vector(datum).ok().map(|[x, _, z]| vec![x, z]);
        let saddle = &solved["seating"]["datums"]["extended_saddle_reference"];
        match self {
            Self::SaddleHeight => vector(saddle).ok().map(|[x, _, z]| vec![x.hypot(z)]),
            Self::SaddleXy => point(saddle),
            Self::HandlebarXy => point(&solved["front_end"]["datums"]["handlebar_center"]),
            Self::HandsXy => point(&solved["front_end"]["datums"]["hand_left"]),
            Self::CrankLength => solved["drivetrain"]["parameters"]["crank_length_mm"]
                .as_f64()
                .map(|length| vec![length]),
            Self::RiderAnatomy => None,
        }
    }

    fn candidate(
        self,
        axes: &[&str],
        values: &[f64],
        document: &Value,
        resources: &Resources,
    ) -> CoreResult<Value> {
        let first = values[0];
        let transaction = match self {
            Self::SaddleHeight => json!({"seating_changes":{
                "position_control":{"mode":"height","height_mm":first}
            }}),
            Self::SaddleXy => json!({"seating_changes":{
                "position_control":{"mode":"saddle_xy","x_mm":first,"z_mm":values[1]}
            }}),
            Self::HandlebarXy => json!({"mode":"handlebar_xy","values":{
                "handlebar_x":first,"handlebar_z":values[1]
            }}),
            Self::HandsXy => json!({"mode":"hand_polar","values":{
                "bb_to_hands":first.hypot(values[1]),
                "bb_to_hands_angle":values[1].atan2(first).to_degrees()
            }}),
            Self::CrankLength => json!({"drivetrain_changes":{"crank_length_mm":first}}),
            Self::RiderAnatomy => {
                let mut configuration = anatomy_configuration(document)?;
                for (&axis, &value) in axes.iter().zip(values) {
                    configuration[axis] = json!(value);
                }
                // The avatar now carries values someone entered, not the mannequin example.
                configuration["avatar_basis"] = json!("entered");
                let candidate = assembly::set_rider(document, &configuration)?;
                rider::study(&candidate, None, None, None, resources)?;
                return Ok(candidate);
            }
        };
        let candidate = assembly::apply_geometry(document, &transaction, resources)?;
        let achieved = self.current(&assembly::solve(&candidate, resources)?);
        if !achieved.is_some_and(|actual| {
            actual
                .iter()
                .zip(values)
                .all(|(a, b)| (a - b).abs() <= 1e-6)
        }) {
            return Err(CoreError::geometry(
                "Il progetto non raggiunge la quota indicata.",
            ));
        }
        Ok(candidate)
    }
}

fn anatomy_configuration(document: &Value) -> CoreResult<Value> {
    let settings = document.get("rider").filter(|value| !value.is_null());
    Ok(json!(settings
        .map(rider::Configuration::read)
        .transpose()?
        .unwrap_or_default()))
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Formula {
    #[serde(default)]
    offset_mm: f64,
    terms: BTreeMap<String, f64>,
}

impl Formula {
    fn valid(&self, ids: &BTreeSet<&str>) -> bool {
        bounded(self.offset_mm)
            && self.terms.iter().all(|(id, factor)| {
                ids.contains(id.as_str()) && factor.abs() <= 100. && *factor != 0.
            })
    }

    fn evaluate(&self, available: &BTreeMap<&str, Reading>) -> f64 {
        self.offset_mm
            + self
                .terms
                .iter()
                .map(|(id, factor)| available[id.as_str()].value_mm * factor)
                .sum::<f64>()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Estimate {
    from: String,
    factor: f64,
    #[serde(default)]
    offset_mm: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: String,
    label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    estimate: Option<Estimate>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Scheme {
    version: u8,
    name: String,
    inputs: Vec<Input>,
    targets: BTreeMap<Target, BTreeMap<String, Formula>>,
}

fn bounded(value: f64) -> bool {
    value.abs() <= MAX_LENGTH
}

fn label(value: &str) -> bool {
    !value.trim().is_empty() && value.chars().count() <= 80 && !value.chars().any(char::is_control)
}

fn invalid(field: &str, message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", format!("/payload/{field}"), message)
}

impl Scheme {
    fn read(value: Option<&Value>) -> CoreResult<Self> {
        let scheme: Self = match value {
            Some(value) if value == "rider-direct" => {
                serde_json::from_str(include_str!("fit-rider-direct-v1.json"))
                    .expect("valid bundled rider fit scheme")
            }
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|error| invalid("scheme", format!("Schema fit non valido. {error}")))?,
            None => serde_json::from_str(include_str!("fit-reference-v1.json"))
                .expect("valid bundled fit scheme"),
        };
        if scheme.version != 1
            || !label(&scheme.name)
            || scheme.inputs.len() > 24
            || scheme.targets.is_empty()
        {
            return Err(invalid(
                "scheme",
                "Serve uno schema v1 con nome, fino a 24 misure e almeno una quota.",
            ));
        }
        let mut ids = BTreeSet::new();
        for input in &scheme.inputs {
            if input.id.is_empty()
                || input.id.len() > 40
                || !input
                    .id
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
                || !label(&input.label)
                || !ids.insert(input.id.as_str())
            {
                return Err(invalid(
                    "scheme",
                    "Le misure richiedono ID univoci e un’etichetta.",
                ));
            }
        }
        for input in &scheme.inputs {
            if input.estimate.as_ref().is_some_and(|estimate| {
                estimate.from == input.id
                    || !ids.contains(estimate.from.as_str())
                    || !bounded(estimate.offset_mm)
                    || estimate.factor.abs() > 100.
                    || estimate.factor == 0.
            }) {
                return Err(invalid(
                    "scheme",
                    format!("Stima non valida per {}.", input.label),
                ));
            }
        }
        for (target, formulas) in &scheme.targets {
            let (name, axes, _) = target.description();
            let axes_valid = if *target == Target::RiderAnatomy {
                !formulas.is_empty()
                    && formulas
                        .keys()
                        .all(|key| ANATOMY_AXES.iter().any(|(axis, _)| axis == key))
            } else {
                formulas.len() == axes.len() && axes.iter().all(|axis| formulas.contains_key(*axis))
            };
            if !axes_valid || !formulas.values().all(|formula| formula.valid(&ids)) {
                return Err(invalid(
                    "scheme",
                    format!("Controlla le formule per {name}."),
                ));
            }
        }
        Ok(scheme)
    }
}

#[derive(Serialize)]
struct Reading {
    value_mm: f64,
    basis: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
}

fn read_measurements<'a>(
    scheme: &'a Scheme,
    measurements: Option<&Value>,
) -> CoreResult<BTreeMap<&'a str, Reading>> {
    let mut readings = BTreeMap::new();
    if let Some(measurements) = measurements {
        let values = measurements
            .as_object()
            .ok_or_else(|| invalid("measurements", "Servono misure per ID in millimetri."))?;
        for (id, value) in values {
            let input = scheme
                .inputs
                .iter()
                .find(|input| &input.id == id)
                .ok_or_else(|| invalid("measurements", format!("Misura sconosciuta: {id}.")))?;
            if !value.is_null() {
                let value_mm = value
                    .as_f64()
                    .filter(|value| bounded(*value))
                    .ok_or_else(|| {
                        invalid(
                            "measurements",
                            format!("Valore non valido per {}.", input.label),
                        )
                        .range_of(
                            &format!("measurement:{id}"),
                            -MAX_LENGTH,
                            MAX_LENGTH,
                        )
                    })?;
                readings.insert(
                    input.id.as_str(),
                    Reading {
                        value_mm,
                        basis: "measured",
                        from: None,
                    },
                );
            }
        }
    }
    for input in &scheme.inputs {
        if readings.contains_key(input.id.as_str()) {
            continue;
        }
        let Some(estimate) = &input.estimate else {
            continue;
        };
        if let Some(source) = readings
            .get(estimate.from.as_str())
            .filter(|source| source.basis == "measured")
        {
            let value_mm = source.value_mm * estimate.factor + estimate.offset_mm;
            if !bounded(value_mm) {
                return Err(invalid(
                    "measurements",
                    format!("Stima fuori intervallo per {}.", input.label),
                ));
            }
            readings.insert(
                input.id.as_str(),
                Reading {
                    value_mm,
                    basis: "estimated",
                    from: Some(estimate.from.clone()),
                },
            );
        }
    }
    Ok(readings)
}

pub(crate) fn study(
    document: &Value,
    payload: &Value,
    apply: bool,
    resources: &Resources,
) -> CoreResult<Value> {
    let geometry = if document.get("assembly_version").is_some() {
        assembly::effective_geometry(document)?
    } else {
        documents::load_document(document)?["geometry"].clone()
    };
    let spec = models::frame_spec(&geometry)?;
    if spec
        .topology
        .as_ref()
        .is_some_and(|topology| topology.omit_seat_tube)
    {
        return Err(CoreError::new(
            "validation_error",
            "/payload/document/geometry/topology/omit_seat_tube",
            "Seat-tube-less topology is supported only by frame.connectivity and project.connectivity",
        ));
    }
    let scheme = Scheme::read(payload.get("scheme"))?;
    let readings = read_measurements(&scheme, payload.get("measurements"))?;
    let selected = if apply {
        let target: Target = serde_json::from_value(payload["target"].clone())
            .map_err(|_| invalid("target", "Scegli una quota da applicare."))?;
        if !scheme.targets.contains_key(&target) {
            return Err(invalid("target", "La quota non appartiene allo schema."));
        }
        Some(target)
    } else {
        None
    };
    let solved = if document.get("assembly_version").is_some() {
        assembly::solve(document, resources)?
    } else {
        crate::documents::load_document(document)?;
        Value::Null
    };
    let mut rows = Vec::new();
    for (&target, formulas) in &scheme.targets {
        if selected.is_some_and(|selected| selected != target) {
            continue;
        }
        let (label, fixed_axes, requirement) = target.description();
        let anatomy = target == Target::RiderAnatomy;
        let axes: Vec<_> = if anatomy {
            ANATOMY_AXES
                .iter()
                .filter_map(|&(axis, _)| formulas.contains_key(axis).then_some(axis))
                .collect()
        } else {
            fixed_axes.to_vec()
        };
        let missing: BTreeSet<_> = formulas
            .values()
            .flat_map(|formula| formula.terms.keys())
            .filter(|id| !readings.contains_key(id.as_str()))
            .collect();
        let estimated: BTreeSet<_> = formulas
            .values()
            .flat_map(|formula| formula.terms.keys())
            .filter(|id| {
                readings
                    .get(id.as_str())
                    .is_some_and(|reading| reading.basis == "estimated")
            })
            .collect();
        let current = if anatomy {
            let configuration = anatomy_configuration(document)?;
            Some(
                axes.iter()
                    .map(|axis| {
                        configuration[*axis]
                            .as_f64()
                            .expect("length in rider configuration")
                    })
                    .collect(),
            )
        } else {
            target.current(&solved)
        };
        let values: Vec<_> = axes
            .iter()
            .map(|axis| {
                let formula = &formulas[*axis];
                formula
                    .terms
                    .keys()
                    .all(|id| readings.contains_key(id.as_str()))
                    .then(|| formula.evaluate(&readings))
            })
            .collect();
        let desired: Option<Vec<_>> = values.iter().copied().collect();
        let proposal = match (&desired, &current) {
            (None, _) => Err("Mancano le misure richieste.".into()),
            (Some(values), _) if !values.iter().copied().all(bounded) => {
                Err("La formula produce una quota fuori intervallo.".into())
            }
            (_, None) => Err(format!("Aggiungi {requirement} al progetto.")),
            (Some(values), Some(_)) => target
                .candidate(&axes, values, document, resources)
                .map_err(|error| error.message),
        };
        if apply {
            return proposal
                .map(|document| json!({"document":document,"target":target}))
                .map_err(CoreError::geometry);
        }
        let delta = current
            .as_ref()
            .zip(desired.as_ref())
            .map(|(before, after)| {
                before
                    .iter()
                    .zip(after)
                    .map(|(a, b)| b - a)
                    .collect::<Vec<_>>()
            });
        let mut row = json!({
            "id":target,"label":label,"axes":axes,"current_mm":current,"target_mm":desired,
            "delta_mm":delta,"missing":missing,"estimated":estimated,"can_apply":proposal.is_ok(),
            "reason":proposal.err(),
        });
        if anatomy {
            let before = current.as_ref().expect("baseline rider configuration");
            row["target_mm"] = json!(values);
            row["delta_mm"] = json!(before
                .iter()
                .zip(values)
                .map(|(a, b)| b.map(|b| b - a))
                .collect::<Vec<_>>());
            row["axis_labels"] = json!(ANATOMY_AXES
                .iter()
                .filter(|(axis, _)| formulas.contains_key(*axis))
                .copied()
                .collect::<BTreeMap<_, _>>());
            row["current_basis"] = json!(if document
                .get("rider")
                .is_some_and(|value| !value.is_null())
            {
                "saved_rider"
            } else {
                "example_rider"
            });
        }
        rows.push(row);
    }
    Ok(json!({"scheme":scheme,"readings":readings,"targets":rows,"units":"mm"}))
}

/// Only designer-entered contact targets. Never turn rider medians into
/// positions. The ordinary Assisted fit inspector owns explicit application.
pub(crate) fn size_targets(
    document: &Value,
    solved: &Value,
    inputs: &Value,
    resources: &Resources,
) -> CoreResult<Vec<Value>> {
    let scheme = Scheme::read(None)?;
    let readings = read_measurements(&scheme, Some(inputs))?;
    let mut targets = Vec::new();
    for (&target, formulas) in &scheme.targets {
        if target == Target::CrankLength {
            continue;
        }
        let (_, axes, _) = target.description();
        let current = target.current(solved);
        let keys: Vec<_> = axes
            .iter()
            .map(|axis| formulas[*axis].terms.keys().next().unwrap().as_str())
            .collect();
        let mut row = json!({"id":target,"inputs":keys,"current_mm":current,"status":"unchecked"});
        if keys.iter().any(|k| readings.contains_key(k)) {
            let desired: Option<Vec<_>> = keys
                .iter()
                .map(|k| readings.get(k).map(|v| v.value_mm))
                .collect();
            row["target_mm"] = json!(desired);
            row["status"] = json!("incomplete");
            if let Some(values) = desired {
                row["status"] = json!("unmet");
                if current.is_some() {
                    match target.candidate(axes, &values, document, resources) {
                        Ok(next) => {
                            let front = &next["front_end"];
                            let seat = &next["seating"];
                            row["status"] = json!("proposal");
                            row["suggestion"] = json!({"stem_length_mm":front["stem_length_mm"],"stem_angle_deg":front["stem_angle_deg"],
                                "exposed_length_mm":seat["exposed_length_mm"],"saddle_fore_aft_mm":seat["saddle_fore_aft_mm"],
                                "frame_change":next["frame"]["geometry"]!=document["frame"]["geometry"]});
                        }
                        Err(e) => row["reason"] = json!(e.message),
                    }
                }
            }
        }
        targets.push(row);
    }
    Ok(targets)
}
