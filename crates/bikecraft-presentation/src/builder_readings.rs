//! Optional fabrication readings from the same solved frame and components as the sheet.
use crate::{annotations::Layer, p, project, CoreError, CoreResult, FrameSpec, Language, Style};
use bikecraft_core::ground::GroundPose;
use serde_json::Value;

type Translation = [&'static str; 6];
type Point = [f64; 2];

const READINGS: &[(&str, &str, Translation)] = &[
    (
        "down_tube_cc",
        "side",
        [
            "Obliquo c–c",
            "Down tube c–c",
            "Unterrohr M–M",
            "Tubo diagonal c–c",
            "Tube diagonal c–c",
            "Tubo diagonal c–c",
        ],
    ),
    (
        "head_extension",
        "side",
        [
            "Estensione superiore sterzo",
            "Upper head tube extension",
            "Steuerrohrüberstand oben",
            "Extensión superior de dirección",
            "Dépassement supérieur de direction",
            "Extensão superior da direção",
        ],
    ),
    (
        "seat_extension",
        "side",
        [
            "Estensione piantone c–c",
            "Seat tube extension c–c",
            "Sitzrohrüberstand M–M",
            "Extensión del tubo del sillín c–c",
            "Dépassement du tube de selle c–c",
            "Extensão do tubo do selim c–c",
        ],
    ),
    (
        "standover",
        "side",
        [
            "Altezza al cavallo",
            "Standover height",
            "Überstandshöhe",
            "Altura de entrepierna",
            "Hauteur d’enjambement",
            "Altura de transposição",
        ],
    ),
    (
        "bb_height",
        "side",
        [
            "Altezza movimento",
            "BB height",
            "Tretlagerhöhe",
            "Altura del pedalier",
            "Hauteur du pédalier",
            "Altura do movimento pedaleiro",
        ],
    ),
    (
        "direct_front_center",
        "side",
        [
            "Avancentro diretto",
            "Direct front-centre",
            "Direkte Vorderbaulänge",
            "Distancia directa al eje delantero",
            "Distance directe à l’axe avant",
            "Distância direta ao eixo dianteiro",
        ],
    ),
    (
        "tube_sizes",
        "side",
        [
            "Diametri esterni e spessori",
            "Tube OD and wall thickness",
            "Rohr-Außendurchmesser und Wandstärken",
            "Diámetros exteriores y espesores",
            "Diamètres extérieurs et épaisseurs",
            "Diâmetros externos e espessuras",
        ],
    ),
    (
        "tire_size",
        "side",
        [
            "Misure pneumatici",
            "Tyre sizes",
            "Reifenmaße",
            "Medidas de neumáticos",
            "Dimensions des pneus",
            "Dimensões dos pneus",
        ],
    ),
    (
        "chainstay_tire_gap",
        "top",
        [
            "Luce pneumatico–foderi bassi",
            "Tyre–chainstay clearance",
            "Reifen–Kettenstreben-Abstand",
            "Holgura neumático–vainas",
            "Jeu pneu–bases",
            "Folga pneu–escoras inferiores",
        ],
    ),
    (
        "seatstay_tire_gap",
        "seat_plan",
        [
            "Luce pneumatico–foderi alti",
            "Tyre–seatstay clearance",
            "Reifen–Sitzstreben-Abstand",
            "Holgura neumático–tirantes",
            "Jeu pneu–haubans",
            "Folga pneu–escoras superiores",
        ],
    ),
    (
        "chainring_gap",
        "top",
        [
            "Luce corona–fodero basso",
            "Chainring–chainstay clearance",
            "Kettenblatt–Kettenstreben-Abstand",
            "Holgura plato–vaina",
            "Jeu plateau–base",
            "Folga prato–escora inferior",
        ],
    ),
];

/// Optional reading ids for this sheet view. Each is initially off.
pub fn ids(view: &str) -> impl Iterator<Item = &'static str> + Clone + '_ {
    READINGS
        .iter()
        .filter(move |(_, v, _)| *v == view)
        .map(|(id, ..)| *id)
}

fn localized(language: Language, [it, en, de, es, fr, pt]: Translation) -> &'static str {
    language.choose(it, en, de, es, fr, pt)
}

const UNAVAILABLE: Translation = [
    "non disponibile",
    "unavailable",
    "nicht verfügbar",
    "no disponible",
    "indisponible",
    "indisponível",
];

pub(super) fn title(id: &str, language: Language) -> &'static str {
    READINGS
        .iter()
        .find(|row| row.0 == id)
        .map_or("", |row| localized(language, row.2))
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Selection(u16);

impl Selection {
    pub(crate) fn read(value: Option<&Value>) -> CoreResult<Self> {
        let Some(value) = value else {
            return Ok(Self::default());
        };
        let invalid = || {
            CoreError::new(
                "validation_error",
                "/payload/builder_readings",
                "Expected an array of frame-builder reading IDs",
            )
        };
        let mut keys = 0;
        for id in value.as_array().ok_or_else(invalid)? {
            let index = READINGS
                .iter()
                .position(|row| id == row.0)
                .ok_or_else(invalid)?;
            keys |= 1 << index;
        }
        Ok(Self(keys))
    }

    fn has(self, id: &str) -> bool {
        READINGS
            .iter()
            .position(|row| row.0 == id)
            .is_some_and(|i| self.0 & (1 << i) != 0)
    }
}

fn xy(pt: &Value, side: bool) -> Option<Point> {
    Some([pt[0].as_f64()?, -pt[if side { 2 } else { 1 }].as_f64()?])
}

fn mid(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]
}

fn range(values: impl Iterator<Item = f64>, style: Style) -> Option<String> {
    let mut limits: Option<[f64; 2]> = None;
    for value in values {
        let [lo, hi] = limits.get_or_insert([value, value]);
        *lo = lo.min(value);
        *hi = hi.max(value);
    }
    limits.map(|[lo, hi]| {
        if hi - lo < 0.005 {
            style.length(lo, 2)
        } else {
            format!("{}–{}", style.length(lo, 2), style.length(hi, 2))
        }
    })
}

fn tube_sizes(layer: &mut Layer, spec: &FrameSpec, g: &Value, style: Style) {
    let details = crate::tube_details::details(spec, g);
    let pts = &g["points"];
    let mut stock = |id: &str, name: &str, anchor: Option<Point>| {
        let Some(anchor) = anchor else { return };
        let data = &details[id];
        let custom = g["tubing"][id]["stations"].as_array();
        let diameters = custom.iter().flat_map(|rows| rows.iter()).flat_map(|r| {
            let section = &r["section"];
            [section["width_mm"].as_f64(), section["height_mm"].as_f64()]
                .into_iter()
                .flatten()
        });
        let sizes = range(diameters, style).or_else(|| {
            range(
                data["diameters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_f64),
                style,
            )
        });
        let profile = data["profile"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| row[1].as_f64());
        let custom_walls = custom
            .iter()
            .flat_map(|rows| rows.iter())
            .filter_map(|r| r["section"]["wall_mm"].as_f64());
        let nominal = data["diameters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| Some((d.as_f64()? - data["bore"].as_f64()?) / 2.));
        let walls = range(custom_walls.chain(profile).chain(nominal), style)
            .or_else(|| data["wall"].as_f64().map(|wall| style.length(wall, 2)));
        if let Some(sizes) = sizes {
            let walls = walls.unwrap_or_else(|| localized(style.language, UNAVAILABLE).into());
            let wall = localized(
                style.language,
                ["parete", "wall", "Wand", "pared", "paroi", "parede"],
            );
            layer.builder_note(id, anchor, &format!("{name} · Ø {sizes} · {wall} {walls}"));
        }
    };
    for (id, name, a, b) in [
        (
            "top_tube",
            "TT",
            &g["tubes"]["top_tube"]["start"],
            &g["tubes"]["top_tube"]["end"],
        ),
        (
            "down_tube",
            "DT",
            &g["tubes"]["down_tube"]["start"],
            &g["tubes"]["down_tube"]["end"],
        ),
        ("seat_tube", "ST", &pts["seat_bend"], &pts["seat_top"]),
        ("head_tube", "HT", &pts["head_bottom"], &pts["head_top"]),
        ("bb_shell", "BB", &pts["bb"], &pts["bb"]),
    ] {
        stock(
            id,
            name,
            xy(a, true).zip(xy(b, true)).map(|(a, b)| mid(a, b)),
        );
    }
    for (family, role, name) in [
        ("chain", "left", "CS-L"),
        ("chain", "drive", "CS-D"),
        ("seat", "left", "SS-L"),
        ("seat", "drive", "SS-D"),
        ("chain", "bridge", "CS-B"),
        ("seat", "bridge", "SS-B"),
    ] {
        let key = format!("{family}_{role}");
        let rear = &g["rear_triangle"];
        let anchor = |tube: &Value| {
            let stations = tube["sections"].as_array()?;
            xy(&stations.get(stations.len() / 2)?["origin_mm"], true)
        };
        if role == "bridge" {
            stock(&key, name, anchor(&rear["bridges"][&key]));
        } else {
            let side = if role == "left" { "Left" } else { "Drive" };
            let proxy = &g["study_proxies"]["seatstays"][side];
            let line = g["chainstay_paths"][side]["points"].as_array();
            let anchor = anchor(&rear["stays"][&key]).or_else(|| {
                if family == "chain" {
                    let line = line?;
                    xy(line.get(line.len() / 2)?, true)
                } else {
                    Some(mid(xy(&proxy["start"], true)?, xy(&proxy["end"], true)?))
                }
            });
            stock(&format!("{family}stay_{role}"), name, anchor);
        }
    }
    for tube in g["extra_tubes"].as_array().into_iter().flatten() {
        let Some(name) = tube["id"].as_str() else {
            continue;
        };
        stock(
            &format!("extra_tube_{name}"),
            name,
            xy(&tube["start"], true)
                .zip(xy(&tube["end"], true))
                .map(|(a, b)| mid(a, b)),
        );
    }
}

pub(super) fn side(
    layer: &mut Layer,
    spec: &FrameSpec,
    g: &Value,
    wheels: Option<&Value>,
    style: Style,
) {
    let selected = style.builder_readings;
    if selected.0 == 0 {
        return;
    }
    let pts = &g["points"];
    let ground = g["ground_metrics"]["bb_height_mm"].as_f64();
    let top = &g["tubes"]["top_tube"];
    let down = &g["tubes"]["down_tube"];
    let point = |id: &str| xy(&pts[id], true);
    let mut dimension = |id, a: Option<Point>, b: Option<Point>, offset| {
        if selected.has(id) {
            if let Some((a, b)) = a.zip(b) {
                let value = (a[0] - b[0]).hypot(a[1] - b[1]);
                if value > 1e-6 {
                    let text =
                        format!("{} · {}", title(id, style.language), style.length(value, 2));
                    layer.builder_dimension(id, a, b, offset, &text);
                }
            }
        }
    };
    dimension(
        "down_tube_cc",
        xy(&down["start"], true),
        xy(&down["end"], true),
        50.,
    );
    dimension(
        "head_extension",
        xy(&top["end"], true),
        point("head_top"),
        75.,
    );
    dimension(
        "seat_extension",
        xy(&top["start"], true),
        point("seat_top"),
        -60.,
    );
    dimension(
        "direct_front_center",
        point("bb"),
        point("front_axle"),
        -95.,
    );
    dimension("bb_height", point("bb"), ground.map(|y| [0., y]), 170.);
    let standover = g["ground_metrics"]["standover_mm"].as_f64();
    let custom_top = &g["tubing"]["top_tube"];
    let mid_section = custom_top["path"]["length_mm"].as_f64().and_then(|length| {
        let to_mid = |section: &Value| (crate::n(&section["s_mm"]) - length / 2.).abs();
        custom_top["sections"]
            .as_array()?
            .iter()
            .min_by(|a, b| to_mid(a).total_cmp(&to_mid(b)))
    });
    let stand = mid_section
        .and_then(|m| m["origin_mm"][0].as_f64())
        .or_else(|| {
            xy(&top["start"], true)
                .zip(xy(&top["end"], true))
                .map(|(a, b)| mid(a, b)[0])
        });
    let stand = stand.zip(standover).zip(ground);
    dimension(
        "standover",
        stand.map(|((x, h), y)| [x, y - h]),
        stand.map(|((x, _), y)| [x, y]),
        -90.,
    );
    if selected.has("tube_sizes") {
        tube_sizes(layer, spec, g, style);
    }
    if selected.has("tire_size") {
        for (side, axle, bsd, height, copy) in [
            (
                "front",
                "front_axle",
                spec.front_bsd,
                spec.front_tire_height,
                [
                    "Pneumatico anteriore",
                    "Front tyre",
                    "Vorderreifen",
                    "Neumático delantero",
                    "Pneu avant",
                    "Pneu dianteiro",
                ],
            ),
            (
                "rear",
                "rear_axle",
                spec.rear_bsd,
                spec.rear_tire_height,
                [
                    "Pneumatico posteriore",
                    "Rear tyre",
                    "Hinterreifen",
                    "Neumático trasero",
                    "Pneu arrière",
                    "Pneu traseiro",
                ],
            ),
        ] {
            let params = &wheels.unwrap_or(&Value::Null)[side]["parameters"];
            let bsd = params["tire_bsd_mm"].as_f64().unwrap_or(bsd);
            let width = params["tire_width_mm"]
                .as_f64()
                .or_else(|| (side == "rear").then_some(spec.rear_tire_width).flatten());
            let height = params["tire_height_mm"].as_f64().unwrap_or(height);
            if let Some([x, y]) = point(axle) {
                let size = width.map_or_else(
                    || format!("BSD {}", style.length(bsd, 0)),
                    |width| {
                        let digits =
                            |n| crate::standard_dimensions::number(n, 1, style.language.code());
                        format!("{}–{} mm", digits(width), digits(bsd))
                    },
                );
                let section = localized(
                    style.language,
                    ["altezza", "height", "Höhe", "altura", "hauteur", "altura"],
                );
                let label = format!(
                    "{} · {size} · {section} {}",
                    localized(style.language, copy),
                    style.length(height, 1)
                );
                layer.builder_note(&format!("{side}_tire"), [x, y + bsd / 2. + height], &label);
            }
        }
    }
}

pub(super) fn stay_gap<'a>(g: &'a Value, role: &str, ring: bool) -> Option<&'a Value> {
    let rows = [
        &g["rear_triangle"]["clearance"]["rows"],
        &g["proxy_seat_stays"]["clearance"]["rows"],
    ];

    let candidates = || {
        rows.into_iter()
            .filter_map(Value::as_array)
            .flatten()
            .filter(|r| {
                r["stay_id"] == role
                    && r["lower_mm"].is_number()
                    && r["witness_center_mm"].is_array()
            })
    };
    let outer = |r: &&Value| {
        r["target_kind"] == "sprocket_outer_envelope"
            && r["target_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("chainring_"))
    };
    let use_outer = ring && candidates().any(|r| outer(&r));
    candidates()
        .filter(|r| {
            if !ring {
                r["target_id"] == "rear_tire"
            } else if use_outer {
                outer(r)
            } else {
                r["target_kind"] == "chainring_pitch_proxy"
            }
        })
        .min_by(|a, b| crate::n(&a["lower_mm"]).total_cmp(&crate::n(&b["lower_mm"])))
}

pub(super) fn clearances(
    layer: &mut Layer,
    g: &Value,
    family: &str,
    pose: GroundPose,
    style: Style,
) {
    let tire_id = if family == "chain" {
        "chainstay_tire_gap"
    } else {
        "seatstay_tire_gap"
    };
    let selected = style.builder_readings;
    for side in ["left", "drive"] {
        let role = format!("{family}_{side}");
        for id in [tire_id, "chainring_gap"]
            .into_iter()
            .filter(|id| selected.has(id))
        {
            if id == "chainring_gap" && family != "chain" {
                continue;
            }
            let reading = stay_gap(g, &role, id == "chainring_gap");
            let side_name = if side == "left" { "L" } else { "D" };
            let Some(r) = reading else {
                let axle = &g["points"]["rear_axle"];
                if axle.is_array() {
                    let [x, y, _] = pose.place(p(axle));
                    let unavailable = localized(style.language, UNAVAILABLE);
                    layer.builder_note(
                        &format!("{id}_{side}"),
                        [x, -y],
                        &format!("{} {side_name} · {unavailable}", title(id, style.language)),
                    );
                }
                continue;
            };
            let (x, y) = project(pose.place(p(&r["witness_center_mm"])), false);
            let lower = style.length(crate::n(&r["lower_mm"]), 2);
            let upper = style.length(crate::n(&r["upper_mm"]), 2);
            let basis = if id == "chainring_gap" && r["target_kind"] == "chainring_pitch_proxy" {
                localized(
                    style.language,
                    [
                        " (primitivo)",
                        " (pitch circle)",
                        " (Teilkreis)",
                        " (círculo primitivo)",
                        " (cercle primitif)",
                        " (círculo primitivo)",
                    ],
                )
            } else {
                ""
            };
            layer.builder_note(
                &format!("{id}_{side}"),
                [x, y],
                &format!(
                    "{} {side_name}{basis} · {lower} … {upper}",
                    title(id, style.language)
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn both_stay_planes_report_available_clearance_bounds() {
        let resources = bikecraft_core::Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let mut doc: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/rear_clearance_assumed_29.json"
        ))
        .unwrap();
        doc["wheels"]["rear"]["tire_width_mm"] = json!(50.);
        for (view, id) in [
            ("top", "chainstay_tire_gap"),
            ("seat_plan", "seatstay_tire_gap"),
        ] {
            let readings = if view == "top" {
                json!([id, "chainring_gap"])
            } else {
                json!([id])
            };
            let output =
                crate::technical_preview_with_readings(&doc, view, &resources, "en", &readings)
                    .unwrap();
            let svg = output["svg"].as_str().unwrap();
            for side in ["left", "drive"] {
                assert!(svg.contains(&format!("data-builder-reading=\"{id}_{side}\"")));
            }
            let xml = roxmltree::Document::parse(svg).unwrap();
            let plan = crate::stay_plane::plan(&doc, &resources, view == "top", true).unwrap();
            assert_eq!(plan.gaps.len(), if view == "top" { 4 } else { 2 });
            let mm = |value| format!("{} mm", crate::standard_dimensions::number(value, 2, "en"));
            if view == "top" {
                let sheet = crate::sheet::from_payload(
                    &json!({"document":doc,"view":"top","show_components":true,"settings":{"language":"en"}}),
                    &resources,
                )
                .unwrap();
                let svg = sheet["svg"].as_str().unwrap();
                let key = svg.split_once("data-stay-key").unwrap().1;
                assert!(key.contains("BB 68 mm"));
                for gap in &plan.gaps {
                    assert!(key.contains(&mm(gap.lower)));
                }
            }
            for gap in plan.gaps {
                let key = if gap.ring { "chainring_gap" } else { id };
                let side = if gap.drive { "drive" } else { "left" };
                let reading = format!("{key}_{side}");
                let group = xml
                    .descendants()
                    .find(|n| n.attribute("data-builder-reading") == Some(reading.as_str()))
                    .unwrap();
                let bounds = format!("{} … {}", mm(gap.lower), mm(gap.upper));
                assert!(
                    group
                        .descendants()
                        .any(|n| n.text().is_some_and(|s| s.contains(&bounds))),
                    "{reading}: {bounds}"
                );
            }
            let axle_label = |id| {
                xml.descendants()
                    .find(|n| n.attribute("data-rear-measure") == Some(id))
                    .and_then(|n| n.children().find(|child| child.has_tag_name("text")))
                    .unwrap()
            };
            assert_eq!(axle_label("old").attribute("text-anchor"), Some("end"));
            assert_eq!(
                axle_label("references").attribute("text-anchor"),
                Some("start")
            );
            let y = |id| {
                axle_label(id)
                    .attribute("y")
                    .unwrap()
                    .parse::<f64>()
                    .unwrap()
            };
            assert!(y("old") < 0. && y("references") > 0.);
            assert!(svg.contains(" mm … "));
        }
    }
}
