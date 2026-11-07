//! User-defined affine fit schemes and explicit, solver-checked applications.
use crate::{assembly, interfaces::vector, CoreError, CoreResult, Resources};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const MAX_LENGTH: f64 = 10_000.;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
enum Target {
    SaddleHeight,
    SaddleXy,
    HandlebarXy,
    HandsXy,
    CrankLength,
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
        }
    }

    fn transaction(self, values: &[f64]) -> Value {
        let first = values[0];
        match self {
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
        }
    }

    fn candidate(
        self,
        values: &[f64],
        document: &Value,
        resources: &Resources,
    ) -> CoreResult<Value> {
        let candidate = assembly::apply_geometry(document, &self.transaction(values), resources)?;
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
            if formulas.len() != axes.len()
                || !axes.iter().all(|axis| {
                    formulas
                        .get(*axis)
                        .is_some_and(|formula| formula.valid(&ids))
                })
            {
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
        let (label, axes, requirement) = target.description();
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
        let current = target.current(&solved);
        let desired = missing.is_empty().then(|| {
            axes.iter()
                .map(|axis| formulas[*axis].evaluate(&readings))
                .collect::<Vec<_>>()
        });
        let proposal = match (&desired, &current) {
            (None, _) => Err("Mancano le misure richieste.".into()),
            (Some(values), _) if !values.iter().copied().all(bounded) => {
                Err("La formula produce una quota fuori intervallo.".into())
            }
            (_, None) => Err(format!("Aggiungi {requirement} al progetto.")),
            (Some(values), Some(_)) => target
                .candidate(values, document, resources)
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
        rows.push(json!({
            "id":target,"label":label,"axes":axes,"current_mm":current,"target_mm":desired,
            "delta_mm":delta,"missing":missing,"estimated":estimated,"can_apply":proposal.is_ok(),
            "reason":proposal.err(),
        }));
    }
    Ok(json!({"scheme":scheme,"readings":readings,"targets":rows,"units":"mm"}))
}
