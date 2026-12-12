//! Workshop tube drawings. Compiled into the native encoder and the lazy web worker.
use std::fmt::Write;

use bikecraft_core::{
    assembly, documents, geometry, joining, models::frame_spec, resolved_miter_profile,
    resolved_workshop_members, Resources,
};
use serde_json::Value;

use crate::Sheet;

struct End {
    joint: String,
    /// Depth, height in the end's profile view and angle around its axis.
    profile: Vec<[f64; 3]>,
    long_point: Option<f64>,
}

impl End {
    fn phase(&self) -> Option<f64> {
        if self.profile.is_empty() {
            return None;
        }
        // The second harmonic finds the plane of a saddle, independent of the
        // first harmonic introduced by a sloping cut. Its axis repeats at 180°.
        let mean = self.profile.iter().map(|p| p[0]).sum::<f64>() / self.profile.len() as f64;
        let (x, y) = self
            .profile
            .iter()
            .fold((0., 0.), |(x, y), &[depth, _, angle]| {
                let (sin, cos) = (2. * angle).sin_cos();
                (x + (depth - mean) * cos, y + (depth - mean) * sin)
            });
        (x.hypot(y) > 1e-6).then(|| y.atan2(x).to_degrees() / 2.)
    }

    fn trace(&self, svg: &mut String, x: f64, y: f64, direction: f64, scale: f64) {
        let half = &self.profile[..=self.profile.len() / 2];
        let deepest = self.profile.iter().map(|p| p[0]).fold(0., f64::max);
        let back = x + direction * (deepest + 14.) * scale;
        write!(svg, r##"<path fill="none" stroke="#1c292f" stroke-width=".6" stroke-linejoin="round" data-cope="" d="M {back:.3} {:.3}"##, y - half[0][1] * scale).unwrap();
        for [axial, height, _] in half {
            write!(
                svg,
                " L {:.3} {:.3}",
                x + direction * axial * scale,
                y - height * scale
            )
            .unwrap();
        }
        write!(
            svg,
            " L {back:.3} {:.3}\"/>",
            y - half.last().unwrap()[1] * scale
        )
        .unwrap();
    }
}

fn language_index(language: &str) -> usize {
    ["it", "en", "de", "es", "fr", "pt"]
        .iter()
        .position(|code| *code == language)
        .unwrap_or(1)
}

fn member_label(id: &str, language: usize) -> &str {
    let labels = match id {
        "top_tube" => [
            "Tubo orizzontale",
            "Top tube",
            "Oberrohr",
            "Tubo superior",
            "Tube supérieur",
            "Tubo superior",
        ],
        "down_tube" => [
            "Tubo obliquo",
            "Down tube",
            "Unterrohr",
            "Tubo diagonal",
            "Tube diagonal",
            "Tubo diagonal",
        ],
        "seat_tube" => [
            "Piantone",
            "Seat tube",
            "Sitzrohr",
            "Tubo del sillín",
            "Tube de selle",
            "Tubo do selim",
        ],
        "head_tube" => [
            "Tubo di sterzo",
            "Head tube",
            "Steuerrohr",
            "Tubo de dirección",
            "Douille de direction",
            "Tubo de direção",
        ],
        "bb" | "bb_shell" => [
            "Movimento centrale",
            "Bottom bracket",
            "Tretlager",
            "Pedalier",
            "Boîtier de pédalier",
            "Movimento pedaleiro",
        ],
        "bb_seat" => [
            "Movimento e piantone",
            "Bottom bracket and seat tube",
            "Tretlager und Sitzrohr",
            "Pedalier y tubo del sillín",
            "Boîtier et tube de selle",
            "Movimento e tubo do selim",
        ],
        "chain_left" => [
            "Fodero basso sinistro",
            "Left chainstay",
            "Linke Kettenstrebe",
            "Vaina izquierda",
            "Base gauche",
            "Escora inferior esquerda",
        ],
        "chain_drive" => [
            "Fodero basso destro",
            "Right chainstay",
            "Rechte Kettenstrebe",
            "Vaina derecha",
            "Base droite",
            "Escora inferior direita",
        ],
        "seat_left" => [
            "Fodero alto sinistro",
            "Left seatstay",
            "Linke Sitzstrebe",
            "Tirante izquierdo",
            "Hauban gauche",
            "Escora superior esquerda",
        ],
        "seat_drive" => [
            "Fodero alto destro",
            "Right seatstay",
            "Rechte Sitzstrebe",
            "Tirante derecho",
            "Hauban droit",
            "Escora superior direita",
        ],
        "chain_bridge" => [
            "Ponticello basso",
            "Chainstay bridge",
            "Kettenstrebensteg",
            "Puente de vainas",
            "Pontet de bases",
            "Ponte das escoras inferiores",
        ],
        "seat_bridge" => [
            "Ponticello alto",
            "Seatstay bridge",
            "Sitzstrebensteg",
            "Puente de tirantes",
            "Pontet de haubans",
            "Ponte das escoras superiores",
        ],
        "dropout" => [
            "Forcellino",
            "Dropout",
            "Ausfallende",
            "Puntera",
            "Patte",
            "Ponteira",
        ],
        "steel" => ["Acciaio", "Steel", "Stahl", "Acero", "Acier", "Aço"],
        "aluminium" => [
            "Alluminio",
            "Aluminium",
            "Aluminium",
            "Aluminio",
            "Aluminium",
            "Alumínio",
        ],
        "titanium" => [
            "Titanio", "Titanium", "Titan", "Titanio", "Titane", "Titânio",
        ],
        "carbon" => [
            "Carbonio", "Carbon", "Carbon", "Carbono", "Carbone", "Carbono",
        ],
        _ => return id.strip_prefix("extra_tube_").unwrap_or(id),
    };
    labels[language]
}

fn ends(role: &str, frame: &Value, spec: &bikecraft_core::models::FrameSpec) -> Option<[End; 2]> {
    let rear = &frame["rear_triangle"];
    let profile = |id: &str, name: String| {
        let report = resolved_miter_profile(spec, frame, id).unwrap_or(Value::Null);
        let source = &report["source"];
        let point = |v: &Value| [0, 1, 2].map(|i| v[i].as_f64().unwrap_or(0.));
        let origin = point(&source["origin_mm"]);
        let axis = point(&source["inward_axis"]);
        let seam = point(&source["seam_direction"]);
        let quarter = point(&source["quarter_turn_direction"]);
        let sample = |depth: f64, xyz: [f64; 3]| {
            let radial: [f64; 3] = [0, 1, 2].map(|i| xyz[i] - origin[i] - depth * axis[i]);
            let dot = |other: [f64; 3]| radial.iter().zip(other).map(|(a, b)| a * b).sum::<f64>();
            let height = dot(seam);
            [depth, height, dot(quarter).atan2(height)]
        };
        let profile = if let Some(samples) = report["drawing_outer"].as_array() {
            samples
                .iter()
                .map(|s| sample(s[0].as_f64().unwrap(), point(&s[1])))
                .collect()
        } else {
            // The core's curved bridge study already supplies a closed rim.
            // A circular arc transports the radial section around its centre.
            let radius = rear["bridges"][role]["diameter_mm"].as_f64().unwrap_or(0.) / 2.;
            report["samples"]
                .as_array()
                .and_then(|samples| samples.split_last())
                .into_iter()
                .flat_map(|(_, unique)| unique)
                .step_by(6)
                .filter_map(|s| {
                    let outer = &s["outer"];
                    let depth = outer["axial_mm"].as_f64()?;
                    if let Some(angle) = s["section_parameter_deg"].as_f64().map(f64::to_radians) {
                        Some([depth, radius * angle.cos(), angle])
                    } else {
                        Some(sample(depth, point(&outer["point_mm"])))
                    }
                })
                .collect()
        };
        End {
            joint: name,
            profile,
            long_point: report["outer_depth_range_mm"][0].as_f64(),
        }
    };
    if let Some(id) = role.strip_prefix("extra_tube_") {
        let extra = frame["extra_tubes"]
            .as_array()?
            .iter()
            .find(|t| t["id"] == id && t["material"].is_string())?;
        return Some(["start", "end"].map(|end| {
            let host = extra[format!("{end}_host")].as_str().unwrap_or("—");
            profile(&format!("extra:{id}:{end}"), host.to_owned())
        }));
    }
    let ids = match role {
        "top_tube" if frame["tubes"][role].is_object() => ["top_seat", "top_head"],
        "down_tube" if frame["tubes"][role].is_object() => ["down_bb_seat", "down_head"],
        "seat_tube" => {
            let base = profile("seat_bb", "bb".into());
            if base.profile.is_empty() {
                return None;
            }
            return Some([
                base,
                End {
                    joint: String::new(),
                    profile: Vec::new(),
                    long_point: None,
                },
            ]);
        }
        "chain_left" if rear["stays"][role].is_object() => ["chain_left_bb", "chain_left_dropout"],
        "chain_drive" if rear["stays"][role].is_object() => {
            ["chain_drive_bb", "chain_drive_dropout"]
        }
        "seat_left" if rear["stays"][role].is_object() => ["seat_left_seat", "seat_left_dropout"],
        "seat_drive" if rear["stays"][role].is_object() => {
            ["seat_drive_seat", "seat_drive_dropout"]
        }
        "chain_bridge" => ["chain_bridge_drive", "chain_bridge_left"],
        "seat_bridge" => ["seat_bridge_drive", "seat_bridge_left"],
        _ => return None,
    };
    Some(ids.map(|id| {
        let name = match id {
            "top_seat" | "seat_left_seat" | "seat_drive_seat" => "seat_tube",
            "top_head" | "down_head" => "head_tube",
            "down_bb_seat" => "bb_seat",
            "chain_left_bb" | "chain_drive_bb" => "bb",
            "seat_bridge_left" => "seat_left",
            "seat_bridge_drive" => "seat_drive",
            "chain_bridge_left" => "chain_left",
            "chain_bridge_drive" => "chain_drive",
            _ => "dropout",
        };
        profile(id, name.to_owned())
    }))
}

struct StockSize {
    ends: [[f64; 2]; 2],
    wall: [f64; 2],
}

fn section_spec(
    role: &str,
    frame: &Value,
    spec: &bikecraft_core::models::FrameSpec,
) -> Option<StockSize> {
    let resolved = [
        &frame["tubing"][role],
        &frame["rear_triangle"]["stays"][role],
        &frame["rear_triangle"]["bridges"][role],
    ];
    let wall_range = |walls: &[f64]| {
        walls
            .iter()
            .fold([f64::INFINITY, 0_f64], |[min, max], &wall| {
                [min.min(wall), max.max(wall)]
            })
    };
    if let Some(tube) = resolved.into_iter().find(|tube| tube.is_object()) {
        let sections = tube["sections"].as_array()?;
        let section = |index: usize| &sections[index]["section"];
        let dimensions = |value: &Value| {
            let width = value["width_mm"]
                .as_f64()
                .or_else(|| tube["diameter_mm"].as_f64())?;
            let height = value["height_mm"]
                .as_f64()
                .or_else(|| tube["normal_diameter_mm"].as_f64())
                .unwrap_or(width);
            Some([width, height])
        };
        let walls: Vec<_> = (0..sections.len())
            .filter_map(|i| {
                section(i)["wall_mm"]
                    .as_f64()
                    .or_else(|| tube["wall_mm"].as_f64())
            })
            .collect();
        return Some(StockSize {
            ends: [
                dimensions(section(0))?,
                dimensions(section(sections.len() - 1))?,
            ],
            wall: wall_range(&walls),
        });
    }
    let round = |diameter, wall| StockSize {
        ends: [[diameter; 2]; 2],
        wall,
    };
    if let Some(id) = role.strip_prefix("extra_tube_") {
        let tube = frame["extra_tubes"]
            .as_array()?
            .iter()
            .find(|tube| tube["id"] == id)?;
        return Some(round(
            tube["diameter_mm"].as_f64()?,
            [tube["wall_mm"].as_f64()?; 2],
        ));
    }
    if role == "seat_tube" {
        return Some(round(spec.seat_od, [spec.seat_wall; 2]));
    }
    let tube = &frame["tubes"][role];
    let walls: Vec<_> = tube["profile"]
        .as_array()?
        .iter()
        .filter_map(|p| p[1].as_f64())
        .collect();
    Some(round(tube["stock"]["od"].as_f64()?, wall_range(&walls)))
}

fn decimal(n: f64, lang: usize) -> String {
    let value = format!("{n:.2}");
    if lang == 1 {
        value
    } else {
        value.replace('.', ",")
    }
}

fn text(svg: &mut String, x: f64, y: f64, size: f64, width: f64, value: &str) {
    // Limit a long identifier to the box, using the same fitted font for SVG and PDF.
    let size = size.min(width / (0.72 * value.chars().count().max(1) as f64));
    let value = value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    write!(
        svg,
        r#"<text x="{x}" y="{y}" font-size="{size:.2}">{value}</text>"#
    )
    .unwrap();
}

struct TubeSheet<'a> {
    project: &'a str,
    member: &'a str,
    specification: String,
    row: &'a Value,
    ends: [End; 2],
}

impl TubeSheet<'_> {
    fn page(self, lang: usize, page_mm: [f32; 2]) -> Sheet {
        let [w, h] = page_mm.map(f64::from);
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="white"/><g fill="#1c292f" font-family="DejaVu Sans">"##
        );
        let t = |svg: &mut String, y, size, value: &str| text(svg, 12., y, size, w - 24., value);
        let words = |terms: [&str; 6]| terms[lang].to_owned();
        let unavailable = words([
            "Non disponibile",
            "Unavailable",
            "Nicht verfügbar",
            "No disponible",
            "Indisponible",
            "Indisponível",
        ]);
        t(&mut svg, 17., 4., self.project);
        t(&mut svg, 28., 7., member_label(self.member, lang));
        t(&mut svg, 38., 4., &self.specification);
        let format_length = |value: Option<f64>| {
            value.map_or_else(
                || unavailable.clone(),
                |n| format!("{} mm", decimal(n, lang)),
            )
        };
        let approved = self.row["lengths"]["cut_mm"].as_f64();
        let derived = self.ends[0]
            .long_point
            .zip(self.ends[1].long_point)
            .zip(self.row["developed_length_mm"].as_f64())
            .map(|((start, end), span)| span - start - end)
            .filter(|length| *length > 0.);
        let cut = words([
            "Taglio da punta a punta",
            "Cut length (long point to long point)",
            "Schnittlänge (längste Spitze zu längster Spitze)",
            "Longitud de corte (de punta larga a punta larga)",
            "Longueur de coupe (de pointe longue à pointe longue)",
            "Comprimento de corte (de ponta longa a ponta longa)",
        ]);
        let centre = words([
            "Centro-centro",
            "Centre-to-centre",
            "Mitte zu Mitte",
            "Entre centros",
            "Entraxe",
            "Centro a centro",
        ]);
        let phase = words([
            "Angolo di fase",
            "Phase angle",
            "Phasenwinkel",
            "Ángulo de fase",
            "Angle de phase",
            "Ângulo de fase",
        ]);
        t(
            &mut svg,
            54.,
            4.,
            &format!("{cut} · {}", format_length(approved.or(derived))),
        );
        t(
            &mut svg,
            63.,
            4.,
            &format!(
                "{centre} · {}",
                format_length(self.row["center_to_center_mm"].as_f64())
            ),
        );
        let [a, b] = self.ends.each_ref().map(End::phase);
        let phase_value = a.zip(b).map_or_else(
            || unavailable.clone(),
            |(a, b)| {
                let delta = ((b - a + 90.).rem_euclid(180.) - 90.).abs();
                let number = decimal(delta, lang);
                format!(
                    "{}°",
                    number.trim_end_matches('0').trim_end_matches(['.', ','])
                )
            },
        );
        t(&mut svg, 72., 4., &format!("{phase} · {phase_value}"));
        if approved.is_none() && derived.is_some() {
            t(
                &mut svg,
                80.,
                3.,
                &words([
                    "Lunghezza ricavata dai profili · verifica nella lista di taglio",
                    "Length from the profiles · check the cut list",
                    "Länge aus den Profilen · Zuschnittliste prüfen",
                    "Longitud según los perfiles · consulta la lista de corte",
                    "Longueur d’après les profils · vérifier la liste de coupe",
                    "Comprimento pelos perfis · confirme na lista de corte",
                ]),
            );
        }
        let span = self
            .ends
            .iter()
            .flat_map(|end| &end.profile)
            .fold([0_f64; 2], |[axial, height], p| {
                [axial.max(p[0]), height.max(p[1].abs())]
            });
        let y = (h + 74.) / 2.;
        let room =
            ((w / 2. - 24.) / (span[0] + 14.)).min((y - 112.).min(h - 34. - y) / span[1].max(1.));
        let divisor = (1. / room.max(0.01)).ceil().max(1.);
        let scale = 1. / divisor;
        let note = words([
            "Dettagli delle estremità",
            "End details",
            "Enddetails",
            "Detalles de los extremos",
            "Détails des extrémités",
            "Detalhes das extremidades",
        ]);
        t(&mut svg, 90., 4., &format!("{note} · 1:{divisor:.0}"));

        for (i, end) in self.ends.iter().enumerate() {
            let box_w = w / 2. - 18.;
            let x = 12. + i as f64 * w / 2.;
            let target = member_label(&end.joint, lang);
            if !target.is_empty() {
                text(
                    &mut svg,
                    x,
                    101.,
                    4.,
                    box_w,
                    &format!("{} · {target}", i + 1),
                );
            }
            if end.profile.is_empty() {
                text(&mut svg, x, y, 4., box_w, &unavailable);
            } else {
                let (x, direction) = if i == 0 { (12., 1.) } else { (w - 12., -1.) };
                end.trace(&mut svg, x, y, direction, scale);
            }
        }
        let print = words([
            "Stampa al 100% / Dimensioni effettive",
            "Print at 100% / Actual size",
            "Bei 100 % / in Originalgröße drucken",
            "Imprime al 100 % / Tamaño real",
            "Imprimer à 100 % / Taille réelle",
            "Imprime a 100% / Tamanho real",
        ]);
        t(&mut svg, h - 24., 3.5, &print);
        let ruler = h - 15.;
        write!(svg, r##"<path id="shop-100mm" d="M 12 {ruler} h 100 m -100 -2 v 4 m 100 -4 v 4" fill="none" stroke="#1c292f" stroke-width=".5"/>"##).unwrap();
        t(&mut svg, h - 7., 3., "100 mm");
        svg.push_str("</g></svg>");
        Sheet { svg, page_mm }
    }
}

/// One workshop drawing per coped tube. The combined template export can insert
/// these pages directly after its contents page, using the same physical paper.
pub fn sheets(
    document: &Value,
    resources: &Resources,
    language: &str,
    page_mm: [f32; 2],
    only: Option<&str>,
) -> Result<Vec<Sheet>, String> {
    let input = if document["assembly_version"].is_null() {
        documents::load_document(document).map(|d| d["geometry"].clone())
    } else {
        assembly::effective_geometry(document)
    }
    .map_err(|error| error.message)?;
    let spec = frame_spec(&input).map_err(|error| error.message)?;
    let frame = geometry::solve(&spec, resources).map_err(|error| error.message)?;
    let rows = resolved_workshop_members(&spec, &frame).map_err(|error| error.message)?;
    let lang = language_index(language);
    let mut output = Vec::new();
    for row in rows.as_array().into_iter().flatten() {
        let id = row["id"].as_str().unwrap_or_default();
        if only.is_some_and(|selected| selected != id) {
            continue;
        }
        let role = match id {
            "chainstay_left" => "chain_left",
            "chainstay_drive" => "chain_drive",
            "seatstay_left" => "seat_left",
            "seatstay_drive" => "seat_drive",
            _ => id,
        };
        let Some(ends) = ends(role, &frame, &spec) else {
            continue;
        };
        let Some(StockSize {
            ends: [first, last],
            wall: [thin, thick],
        }) = section_spec(role, &frame, &spec)
        else {
            continue;
        };
        let stock = row["stock"]["code"].as_str();
        let material = joining::material(&spec, role, resources).map_or_else(
            || {
                [
                    "Materiale non specificato",
                    "Material unspecified",
                    "Werkstoff nicht angegeben",
                    "Material sin especificar",
                    "Matériau non précisé",
                    "Material não indicado",
                ][lang]
            },
            |material| member_label(material, lang),
        );
        let size = |[width, height]: [f64; 2]| {
            if (width - height).abs() < 1e-6 {
                format!("Ø {}", decimal(width, lang))
            } else {
                format!("{} × {}", decimal(width, lang), decimal(height, lang))
            }
        };
        let head = size(first);
        let tail = size(last);
        let section = if head == tail {
            head
        } else {
            format!("{head} → {tail}")
        };
        let wall = if (thin - thick).abs() < 1e-6 {
            decimal(thin, lang)
        } else {
            format!("{}–{}", decimal(thin, lang), decimal(thick, lang))
        };
        let mut specification = format!("{section} × {wall} mm · {material}");
        if let Some(stock) = stock.filter(|stock| *stock != "DECLARED" && *stock != material) {
            write!(specification, " · {stock}").unwrap();
        }
        output.push(
            TubeSheet {
                project: &spec.name,
                member: role,
                specification,
                row,
                ends,
            }
            .page(lang, page_mm),
        );
    }
    Ok(output)
}

pub(crate) fn unavailable(language: &str) -> &'static str {
    match language {
        "it" => "Nessuna sagoma disponibile per questi tubi.",
        "de" => "Für diese Rohre sind keine Schnittprofile verfügbar.",
        "es" => "No hay perfiles de corte disponibles para estos tubos.",
        "fr" => "Aucun profil de coupe disponible pour ces tubes.",
        "pt" => "Não há perfis de corte disponíveis para estes tubos.",
        _ => "No cut profiles available for these tubes.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::Job;
    use serde_json::json;

    #[test]
    fn shop_pdf_uses_cut_list_lengths_and_clocks_both_ends() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let mut document: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/dropout_miters.json"
        ))
        .unwrap();
        document["geometry"]["seat_od"] = json!(38.);
        let spec = frame_spec(&documents::load_document(&document).unwrap()["geometry"]).unwrap();
        let frame = geometry::solve(&spec, &resources).unwrap();
        let members = resolved_workshop_members(&spec, &frame).unwrap();
        let top = members
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == "top_tube")
            .unwrap();
        let cut = top["lengths"]["cut_mm"].as_f64().unwrap();
        let chord = top["center_to_center_mm"].as_f64().unwrap();

        let page = sheets(&document, &resources, "en", [297., 210.], Some("top_tube"))
            .unwrap()
            .remove(0);
        assert!(page.svg.contains(&format!(
            "Cut length (long point to long point) · {cut:.2} mm"
        )));
        assert!(page
            .svg
            .contains(&format!("Centre-to-centre · {chord:.2} mm")));
        assert!(page.svg.contains("Phase angle · 0°"));
        assert_eq!(page.svg.matches("data-cope").count(), 2);
        assert!(page.svg.contains("1 · Seat tube"));
        assert!(page.svg.contains("2 · Head tube"));
        assert!(page.svg.contains("h 100 m -100"));
        assert!(page.svg.contains("Steel"));
        assert!(!page.svg.contains("stroke-dasharray"));

        let stay = sheets(
            &document,
            &resources,
            "en",
            [210., 297.],
            Some("seatstay_left"),
        )
        .unwrap()
        .remove(0);
        assert_eq!(stay.svg.matches("data-cope").count(), 2);
        let phase = stay
            .svg
            .split("Phase angle · ")
            .nth(1)
            .unwrap()
            .split('°')
            .next()
            .unwrap();
        assert!(phase.parse::<f64>().unwrap() > 0.05, "{phase}");
        let job = Job::ShopSheets {
            document,
            catalog,
            language: "en".into(),
            preview: None,
        };
        assert!(Job::run_json(&job.to_json()).unwrap().starts_with(b"%PDF-"));
    }
    #[test]
    fn curved_bridge_cuts_still_have_two_profiles() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let mut document: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        document["geometry"]["rear_triangle"]["bridges"]["seat_bridge"]["rise_mm"] = json!(8.);
        let page = sheets(
            &document,
            &resources,
            "en",
            [297., 210.],
            Some("seat_bridge"),
        )
        .unwrap()
        .remove(0);
        assert_eq!(page.svg.matches("data-cope").count(), 2);
    }
}
