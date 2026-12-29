//! Attached sections of an assembly in the CAD plan: `seating`, `drivetrain`,
//! `brakes`, `fenders`, `pump`, `rack` and `cargo`. A section listed in
//! [super::MODELLED_SECTIONS] becomes bodies named `<section>_<primitive id>`, as
//! Python's `compile_assembly` names them, each with its own paint and its
//! limitation text. The other sections are refused or left out by the callers of
//! [super::unmodelled]. One lane per family adds its name to the modelled set.

use super::{array, features, text, Body};
use crate::CoreResult;
use serde_json::Value;

/// Add the bodies and limitations of every modelled section the solved assembly populates.
pub(super) fn add(
    bodies: &mut Vec<Body>,
    solved: &Value,
    limitations: &mut Vec<String>,
) -> CoreResult<()> {
    add_families(super::modelled(), bodies, solved, limitations)
}

fn add_families(
    families: &[&str],
    bodies: &mut Vec<Body>,
    solved: &Value,
    limitations: &mut Vec<String>,
) -> CoreResult<()> {
    let mut hardware = None;
    for family in families {
        let section = &solved[family];
        if !super::present(section) {
            continue;
        }
        for primitive in array(section, "primitives")? {
            let mut body = Body::new(
                format!("{family}_{}", text(primitive, "id")?),
                features::primitive(primitive)?,
            );
            body.color = Some(colour(family, text(primitive, "kind")?).into());
            bodies.push(body);
        }
        limitations.extend(limits(family, section).into_iter().map(str::to_owned));
        if family == &"brakes"
            && array(section, "primitives")?
                .iter()
                .any(|part| part["id"] == "rear_rim_stud")
        {
            // Python adds it after every section's own lines.
            hardware = Some("Rear brake hardware uses nominal smooth solids. Stud and nut can overlap where the real threads interleave.");
        }
    }
    limitations.extend(hardware.map(str::to_owned));
    Ok(())
}

/// The paint of Python's `compile_assembly`.
fn colour(family: &str, kind: &str) -> &'static str {
    match (family, kind) {
        ("seating", "saddle_shell") => "#333b37",
        ("seating", _) => "#718b7b",
        ("brakes", _) => "#805d46",
        ("fenders", _) => "#916b4d",
        ("pump", _) => "#a88961",
        ("rack", _) => "#8e7350",
        ("cargo", _) => "#b28055",
        _ => "#63766a",
    }
}

/// The limitation texts Python adds for a populated section.
fn limits(family: &str, section: &Value) -> Vec<&'static str> {
    let has = |key: &str| super::present(&section[key]);
    let mut texts = Vec::new();
    match family {
        "seating" => texts.push("Saddle shell is a loft through the resolved generic profile sections; end caps are flat. Bounds are checked against those sections within 0.5 mm; this does not verify the entire loft surface. Saddle, rails and seatpost are generic study proxies, not vendor geometry or fit or strength certification."),
        "drivetrain" => {
            texts.push("Chainrings and cogs are hollow pitch-radius study annuli, not tooth or clearance envelopes; tooth shape, mounting holes, splines, freehub and bearings are not modeled. Crank and pedal bodies are generic boxes, not vendor parts.");
            if has("chainring_bolt_sweeps") {
                texts.push("Declared chainring bolt heads are separate cylinders at the selected crank phase. Threads, mounting surfaces and fastener fit are outside the model.");
            }
            if super::present(&section["pedal_fit"]["feet"]) {
                texts.push("Shoes and cleats are parametric study envelopes. The sole profile and height are generic; shoe-to-pedal retention and steering interference are not evaluated.");
            }
            if has("rear_derailleur") {
                texts.push("The rear derailleur uses generic pulley and cage solids. The derailleur body, hanger interface and chain route are not CAD solids.");
            }
            if has("front_derailleur") {
                texts.push("The front derailleur uses cage and seat-tube mounting study solids. Fasteners, clamp splits, actuator and the interface to the cage are not modeled.");
            }
        }
        "brakes" => {
            let sides = section["sides"].as_object().into_iter().flatten().map(|(_, side)| &side["kind"]);
            let (mut disc, mut rim) = (false, false);
            for kind in sides {
                if kind == "rim" { rim = true } else { disc = true }
            }
            if disc {
                texts.push("Disc brake track, caliper, mount and adapter are study envelopes. Mount spacing is nominal. Brake fit, threads and load capacity are not evaluated.");
            }
            if rim {
                texts.push("Rim brake pads, arms and mounts are study envelopes. The rim band is a geometric proxy. Crown and bridge holes, cable routing and actual fit are not evaluated.");
            }
        }
        "fenders" => texts.push("Fender shells and optional stays use generic geometry. Clearance compares shell and tire only. Eyelets are nominal; mounting hardware, frame fit and dynamic clearance are not evaluated."),
        "pump" => texts.push("The frame pump uses generic cylinders at the installed compression. The clearance report covers the selected tube envelope only. End supports and attachment hardware are not modeled."),
        "rack" => texts.push("The rear rack is a generic platform with four solid rod envelopes. Eyelets, fasteners, cargo rating and interference beyond tire and fender shell are not evaluated."),
        "cargo" => texts.push("Cargo uses rigid study envelopes. Fabric, straps, loaded shape, and structural capacity are not modeled."),
        _ => {}
    }
    texts
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_listed_section_becomes_named_painted_bodies_with_its_limitation() {
        let solved = json!({
            "pump": {"primitives": [
                {"id": "barrel", "kind": "cylinder", "start_mm": [0, 0, 0], "end_mm": [0, 0, 100], "diameter_mm": 20},
                {"id": "head", "kind": "cylinder", "start_mm": [0, 0, 100], "end_mm": [0, 0, 110], "diameter_mm": 24},
            ]},
            "rack": {},
        });
        let (mut bodies, mut limitations) = (Vec::new(), Vec::new());
        add_families(&["pump", "rack", "cargo"], &mut bodies, &solved, &mut limitations).unwrap();
        let named: Vec<_> = bodies.iter().map(|b| (b.name.as_str(), b.color.as_deref())).collect();
        assert_eq!(named, [("pump_barrel", Some("#a88961")), ("pump_head", Some("#a88961"))]);
        assert_eq!(limitations.len(), 1);
        assert!(limitations[0].starts_with("The frame pump"));
        // `add` draws the modelled sections the document populates: the same two pump
        // bodies, with no cargo in this document.
        let (mut bodies, mut limitations) = (Vec::new(), Vec::new());
        add(&mut bodies, &solved, &mut limitations).unwrap();
        let named: Vec<_> = bodies.iter().map(|b| (b.name.as_str(), b.color.as_deref())).collect();
        assert_eq!(named, [("pump_barrel", Some("#a88961")), ("pump_head", Some("#a88961"))]);
        assert_eq!(limitations.len(), 1);
    }

    #[test]
    fn brake_limitations_follow_the_side_kinds() {
        let section = json!({"sides": {"front": {"kind": "rim"}, "rear": {"kind": "disc"}}});
        let texts = limits("brakes", &section);
        assert_eq!(texts.len(), 2);
        assert!(texts[0].starts_with("Disc brake") && texts[1].starts_with("Rim brake"));
    }

    #[test]
    fn the_rear_stud_line_comes_after_every_section_as_in_python() {
        let cylinder = |id: &str| json!({"id": id, "kind": "cylinder", "start_mm": [0, 0, 0], "end_mm": [0, 0, 10], "diameter_mm": 5});
        let solved = json!({
            "brakes": {"sides": {"rear": {"kind": "rim"}}, "primitives": [cylinder("rear_rim_stud")]},
            "pump": {"primitives": [cylinder("barrel")]},
        });
        let (mut bodies, mut limitations) = (Vec::new(), Vec::new());
        add_families(&["brakes", "pump"], &mut bodies, &solved, &mut limitations).unwrap();
        let names: Vec<_> = bodies.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["brakes_rear_rim_stud", "pump_barrel"]);
        assert_eq!(limitations.len(), 3);
        assert!(limitations[0].starts_with("Rim brake") && limitations[1].starts_with("The frame pump"));
        assert!(limitations[2].starts_with("Rear brake hardware"));
    }
}
