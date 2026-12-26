//! Dimensional screening against a pinned UCI road mass-start rule set.
use crate::{assembly, documents, geometry, models, CoreError, CoreResult, Resources};
use serde_json::{json, Value};

const PROFILE: &str = "uci-road-mass-2026-02";
const OCTOBER_PROFILE: &str = "uci-road-mass-2026-10-19";
const OCTOBER_SOURCE: &str = "https://assets.ctfassets.net/761l7gh5x5an/MiBPXV3F9Y4jGKqffTUNr/5d3842a851946a9d416273b67bd50ae5/1-GEN-20261019-E.pdf";
const SOURCE: &str = "https://assets.ctfassets.net/761l7gh5x5an/MiBPXV3F9Y4jGKqffTUNr/5aae17c36c642105a2806a1e3011f93f/1-GEN-20260201-E.pdf";

struct Rule {
    id: &'static str,
    article: &'static str,
    label: &'static str,
    group: &'static str,
    unit: &'static str,
    min: Option<f64>,
    max: Option<f64>,
}

const fn mm(
    id: &'static str,
    article: &'static str,
    label: &'static str,
    group: &'static str,
    min: Option<f64>,
    max: Option<f64>,
) -> Rule {
    Rule {
        id,
        article,
        label,
        group,
        unit: "mm",
        min,
        max,
    }
}

const RULES: &[Rule] = &[
    mm(
        "bb_height",
        "1.3.015",
        "Altezza asse movimento da terra",
        "frame",
        Some(240.),
        Some(300.),
    ),
    mm(
        "front_center",
        "1.3.016",
        "Distanza orizzontale BB–asse anteriore",
        "frame",
        Some(540.),
        Some(650.),
    ),
    mm(
        "rear_center",
        "1.3.016",
        "Distanza orizzontale BB–asse posteriore",
        "frame",
        Some(350.),
        Some(500.),
    ),
    mm(
        "overall_length",
        "1.3.012",
        "Lunghezza totale della bici",
        "frame",
        None,
        Some(1850.),
    ),
    mm(
        "overall_width",
        "1.3.012",
        "Larghezza totale della bici",
        "frame",
        None,
        Some(500.),
    ),
    mm(
        "fork_inside",
        "1.3.017",
        "Massima distanza interna fra gli steli",
        "frame",
        None,
        Some(115.),
    ),
    mm(
        "rear_triangle_inside",
        "1.3.017",
        "Massima distanza interna nel carro",
        "frame",
        None,
        Some(145.),
    ),
    mm(
        "front_diameter",
        "1.3.018",
        "Diametro esterno ruota anteriore con gomma",
        "wheels",
        Some(550.),
        Some(700.),
    ),
    mm(
        "rear_diameter",
        "1.3.018",
        "Diametro esterno ruota posteriore con gomma",
        "wheels",
        Some(550.),
        Some(700.),
    ),
    mm(
        "front_rim_height",
        "1.3.018",
        "Altezza radiale esterna del cerchio anteriore",
        "wheels",
        None,
        Some(65.),
    ),
    mm(
        "rear_rim_height",
        "1.3.018",
        "Altezza radiale esterna del cerchio posteriore",
        "wheels",
        None,
        Some(65.),
    ),
    mm(
        "saddle_tip_x",
        "1.3.013",
        "Punta sella rispetto al BB (+ verso l’anteriore)",
        "fit",
        None,
        Some(0.),
    ),
    Rule {
        id: "saddle_angle",
        article: "1.3.014",
        label: "Inclinazione piano fra i punti alti della sella",
        group: "fit",
        unit: "deg",
        min: Some(-9.),
        max: Some(9.),
    },
    mm(
        "bar_width",
        "1.3.022",
        "Larghezza esterna del manubrio",
        "fit",
        Some(400.),
        None,
    ),
    mm(
        "hood_inner_gap",
        "1.3.022",
        "Distanza interna fra le estremità dei comandi freno",
        "fit",
        Some(280.),
        None,
    ),
    Rule {
        id: "lever_angle",
        article: "1.3.022",
        label: "Massima inclinazione in valore assoluto delle leve",
        group: "fit",
        unit: "deg",
        min: None,
        max: Some(10.),
    },
];

const SPOKE_RULES: &[Rule] = &[
    Rule {
        id: "front_spoke_count",
        article: "1.3.018",
        label: "Numero di raggi anteriori",
        group: "wheels",
        unit: "count",
        min: Some(12.),
        max: None,
    },
    Rule {
        id: "rear_spoke_count",
        article: "1.3.018",
        label: "Numero di raggi posteriori",
        group: "wheels",
        unit: "count",
        min: Some(12.),
        max: None,
    },
    mm(
        "front_spoke_section_max",
        "1.3.018",
        "Dimensione massima della sezione dei raggi anteriori",
        "wheels",
        None,
        Some(10.),
    ),
    mm(
        "rear_spoke_section_max",
        "1.3.018",
        "Dimensione massima della sezione dei raggi posteriori",
        "wheels",
        None,
        Some(10.),
    ),
];

impl Rule {
    fn declared_valid(&self, value: f64) -> bool {
        if self.unit == "count" {
            return (0. ..=5000.).contains(&value) && value.fract() == 0.;
        }
        self.declared_range().contains(&value)
    }

    fn declared_range(&self) -> std::ops::RangeInclusive<f64> {
        match (self.unit, self.id) {
            ("count", _) => 0. ..=5000.,
            ("deg", "saddle_angle") => -90. ..=90.,
            ("deg", _) => 0. ..=90.,
            (_, "saddle_tip_x") => -3000. ..=3000.,
            _ => f64::MIN_POSITIVE..=5000.,
        }
    }

    /// The refused measure's limits, for a UI that words them.
    fn refuse(&self, value: f64, error: CoreError) -> CoreError {
        let (min, max) = self.declared_range().into_inner();
        let error = if min != f64::MIN_POSITIVE {
            error.range(self.id, min, max, true)
        } else if value < min {
            error.limit("above", self.id, 0.)
        } else {
            error.range(self.id, 0., max, true).half_open(false)
        };
        match self.unit {
            "count" => error.count(),
            unit => error.unit(unit),
        }
    }

    fn outside(&self, value: f64) -> bool {
        self.min.is_some_and(|limit| value < limit - 1e-8)
            || self.max.is_some_and(|limit| value > limit + 1e-8)
    }
}

pub fn check(
    document: &Value,
    profile: Option<&Value>,
    declared: Option<&Value>,
    resources: &Resources,
) -> CoreResult<Value> {
    let (profile_id, edition, source, added_rules) = match profile {
        None => (PROFILE, "2026-02-01", SOURCE, &[][..]),
        Some(value) if value == PROFILE => (PROFILE, "2026-02-01", SOURCE, &[][..]),
        Some(value) if value == OCTOBER_PROFILE => {
            (OCTOBER_PROFILE, "2026-10-19", OCTOBER_SOURCE, SPOKE_RULES)
        }
        _ => {
            return Err(CoreError::new(
                "validation_error",
                "/payload/profile",
                "Profilo UCI non supportato.",
            ))
        }
    };
    let rules = || RULES.iter().chain(added_rules);
    let empty = serde_json::Map::new();
    let declared = match declared {
        None => &empty,
        Some(values) => values.as_object().ok_or_else(|| {
            CoreError::new(
                "validation_error",
                "/payload/measurements",
                "Inserisci misure dichiarate in un oggetto JSON.",
            )
        })?,
    };
    for (id, value) in declared {
        if !rules()
            .any(|rule| rule.id == id && value.as_f64().is_some_and(|v| rule.declared_valid(v)))
        {
            let error = CoreError::new(
                "validation_error",
                "/payload/measurements",
                format!("Misura UCI non valida: {id}."),
            );
            return Err(match (rules().find(|rule| rule.id == id), value.as_f64()) {
                (Some(rule), Some(value)) => rule.refuse(value, error),
                _ => error,
            });
        }
    }
    let (ground, front, rear, scope) = if document.get("assembly_version").is_some() {
        let solved = assembly::solve(document, resources)?;
        let diameter = |side: &str| -> f64 {
            let wheel = &solved["wheels"][side]["parameters"];
            wheel["rim_bsd_mm"].as_f64().unwrap() + 2. * wheel["tire_height_mm"].as_f64().unwrap()
        };
        (
            solved["ground"].clone(),
            diameter("front"),
            diameter("rear"),
            "assembly",
        )
    } else {
        let frame = documents::load_document(document)?;
        let spec = models::frame_spec(&frame["geometry"])?;
        let solved = geometry::solve(&spec, resources)?;
        (
            solved["ground_metrics"].clone(),
            spec.front_bsd + 2. * spec.front_tire_height,
            spec.rear_bsd + 2. * spec.rear_tire_height,
            "frame",
        )
    };
    let g = |key: &str| ground[key].as_f64().unwrap();
    let front_center = g("front_center_ground_mm");
    let rear_center = g("rear_center_ground_mm");
    let tire_span = front_center + rear_center + (front + rear) / 2.;
    let mut totals = [0; 3];
    let rows: Vec<_> = rules().map(|rule| {
        let model = match rule.id {
            "bb_height" => Some(g("bb_height_mm")),
            "front_center" => Some(front_center),
            "rear_center" => Some(rear_center),
            "front_diameter" => Some(front),
            "rear_diameter" => Some(rear),
            _ => None,
        };
        let lower_bound = (rule.id == "overall_length").then_some(tire_span);
        let measurement = declared.get(rule.id).and_then(Value::as_f64);
        let (value, basis) = if let Some(value) = measurement {
            (Some(value), "declared")
        } else if model.is_some() {
            (model, "model")
        } else if lower_bound.is_some() {
            (lower_bound, "model_lower_bound")
        } else {
            (None, "missing")
        };
        let status = match value {
            Some(value) if rule.outside(value) => { totals[1] += 1; "outside_limits" }
            Some(_) if basis != "model_lower_bound" => { totals[0] += 1; "within_limits" }
            _ => { totals[2] += 1; "needs_measurement" }
        };
        json!({"id":rule.id,"article":rule.article,"label":rule.label,"group":rule.group,"unit":rule.unit,
            "min":rule.min,"max":rule.max,"value":value,"model_value":model,"model_lower_bound":lower_bound,
            "basis":basis,"status":status})
    }).collect();
    Ok(json!({
        "profile":profile_id,"edition":edition,"event":"road_mass_start","source":source,
        "model_scope":scope,"checks":rows,
        "counts":{"within_limits":totals[0],"outside_limits":totals[1],"needs_measurement":totals[2]},
        "limitations":[
            "Controllo dimensionale parziale per bici singola su strada con partenza in gruppo.",
            "Le quote del modello usano pneumatici nominali su piano orizzontale. Verifica le misure sulla bici montata.",
            "Omologazioni, deroghe, lunghezza sella, dime telaio e cockpit e altri requisiti richiedono verifiche separate."
        ]
    }))
}
