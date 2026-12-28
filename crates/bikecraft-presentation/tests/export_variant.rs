//! The exported drawing equals Studio's.
//!
//! `tests/studio_export/fixtures/<example>-<settings>/` holds what
//! `tests/studio_export/capture.cjs` recorded in Studio (headless Chromium,
//! 1650 × 962): the document, the SVG the export dialog saved, the documents
//! its DXF and sheet requests carried, and the screen measurements (the SVG
//! element's size and matrix, label widths and text boxes, which come from the
//! browser's fonts). The port must give the same SVG after normalising number
//! printing, and the same documents for the DXF and the sheet, which the core
//! then accepts unchanged.
//! The Albarda and gravel SVG references use the current two-decimal
//! head-angle labels and their remeasured browser text widths.

use bikecraft_core::Resources;
use bikecraft_presentation::drawing_parts::Profile;
use bikecraft_presentation::export_variant::{export_variant, Options, TextItem};
use bikecraft_presentation::standard_dimensions::{self, Choice, Rect, Screen};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn resources() -> Resources {
    let catalog =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    Resources::from_catalog(&catalog).unwrap()
}

fn fixtures() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/studio_export/fixtures");
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("{}: {e}", root.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("case.json").is_file())
        .collect();
    dirs.sort();
    dirs
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Split a string into text and numbers, so number printing can differ.
fn tokens(text: &str) -> Vec<Result<f64, String>> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let bytes = rest.as_bytes();
        let starts_number = |i: usize| {
            bytes[i].is_ascii_digit()
                || (matches!(bytes[i], b'-' | b'.')
                    && bytes
                        .get(i + 1)
                        .is_some_and(|c| c.is_ascii_digit() || *c == b'.'))
        };
        if starts_number(0) {
            let mut end = 1;
            while end < bytes.len()
                && (bytes[end].is_ascii_digit()
                    || bytes[end] == b'.'
                    || ((bytes[end] == b'e' || bytes[end] == b'E')
                        && bytes
                            .get(end + 1)
                            .is_some_and(|c| c.is_ascii_digit() || *c == b'-' || *c == b'+'))
                    || (matches!(bytes[end], b'-' | b'+') && matches!(bytes[end - 1], b'e' | b'E')))
            {
                end += 1;
            }
            match rest[..end].parse::<f64>() {
                Ok(value) => out.push(Ok(value)),
                Err(_) => out.push(Err(rest[..end].to_string())),
            }
            rest = &rest[end..];
        } else {
            let end = (1..=bytes.len())
                .find(|&i| i == bytes.len() || starts_number(i))
                .unwrap();
            match out.last_mut() {
                Some(Err(previous)) => previous.push_str(&rest[..end]),
                _ => out.push(Err(rest[..end].to_string())),
            }
            rest = &rest[end..];
        }
    }
    out
}

fn same_text(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (a, b) = (tokens(a), tokens(b));
    a.len() == b.len()
        && a.iter().zip(&b).all(|pair| match pair {
            (Ok(x), Ok(y)) => (x - y).abs() <= 1e-6 * x.abs().max(1.),
            (Err(x), Err(y)) => x.split_whitespace().eq(y.split_whitespace()),
            _ => false,
        })
}

fn describe(node: roxmltree::Node) -> String {
    let mut path = Vec::new();
    let mut current = Some(node);
    while let Some(n) = current.filter(|n| n.is_element()) {
        let key = [
            "data-standard-dimension",
            "data-tube",
            "data-component",
            "data-view-part",
            "id",
            "data-drag",
        ]
        .iter()
        .find_map(|k| n.attribute(*k).map(|v| format!("[{k}={v}]")))
        .unwrap_or_default();
        path.push(format!("{}{key}", n.tag_name().name()));
        current = n.parent();
    }
    path.reverse();
    path.join(" > ")
}

/// Compare two SVG trees: names, attributes (any order), texts and children,
/// numbers within 1e-6.
fn compare(a: roxmltree::Node, b: roxmltree::Node, errors: &mut Vec<String>) {
    if errors.len() > 20 {
        return;
    }
    if a.tag_name().name() != b.tag_name().name() {
        errors.push(format!(
            "{}: element {} vs {}",
            describe(a),
            a.tag_name().name(),
            b.tag_name().name()
        ));
        return;
    }
    let attrs = |n: roxmltree::Node| {
        let mut v: Vec<(String, String)> = n
            .attributes()
            .map(|a| {
                let name = match a.namespace() {
                    Some("http://www.w3.org/XML/1998/namespace") => format!("xml:{}", a.name()),
                    _ => a.name().to_string(),
                };
                (name, a.value().to_string())
            })
            .collect();
        v.sort();
        v
    };
    let (aa, ba) = (attrs(a), attrs(b));
    let names = |v: &Vec<(String, String)>| v.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>();
    if names(&aa) != names(&ba) {
        errors.push(format!(
            "{}: attributes {:?} vs {:?}",
            describe(a),
            names(&aa),
            names(&ba)
        ));
    } else {
        for ((key, x), (_, y)) in aa.iter().zip(&ba) {
            if !same_text(x, y) {
                errors.push(format!("{}: {key}=\"{x}\" vs \"{y}\"", describe(a)));
            }
        }
    }
    fn children<'a, 'i>(n: roxmltree::Node<'a, 'i>) -> Vec<roxmltree::Node<'a, 'i>> {
        n.children()
            .filter(|c| {
                c.is_element() || (c.is_text() && !c.text().unwrap_or_default().trim().is_empty())
            })
            .collect()
    }
    let (ac, bc) = (children(a), children(b));
    if ac.len() != bc.len() {
        let list = |v: &[roxmltree::Node]| {
            v.iter()
                .map(|c| {
                    if c.is_element() {
                        describe(*c).rsplit(" > ").next().unwrap().to_string()
                    } else {
                        "#text".into()
                    }
                })
                .collect::<Vec<_>>()
        };
        errors.push(format!(
            "{}: {} children vs {}\n  ours:   {:?}\n  studio: {:?}",
            describe(a),
            ac.len(),
            bc.len(),
            list(&ac),
            list(&bc)
        ));
        return;
    }
    for (x, y) in ac.into_iter().zip(bc) {
        match (x.is_element(), y.is_element()) {
            (true, true) => compare(x, y, errors),
            (false, false) => {
                if !same_text(x.text().unwrap(), y.text().unwrap()) {
                    errors.push(format!(
                        "{}: text {:?} vs {:?}",
                        describe(a),
                        x.text().unwrap(),
                        y.text().unwrap()
                    ));
                }
            }
            _ => errors.push(format!("{}: element vs text", describe(a))),
        }
    }
}

/// `capture.cjs: digestLong`: attribute values of 1024 characters or more
/// become their SHA-256 (the fixtures keep untouched core geometry that way).
fn digest_long(svg: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find("=\"") {
        out.push_str(&rest[..start + 2]);
        rest = &rest[start + 2..];
        let end = rest.find('"').expect("closed attribute");
        let value = &rest[..end];
        if value.len() >= 1024 && !value.contains('<') {
            out.push_str(&format!("#sha256:{:x}", Sha256::digest(value.as_bytes())));
        } else {
            out.push_str(value);
        }
        out.push('"');
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn same_svg(ours: &str, studio: &str) -> Vec<String> {
    let studio = studio.replace("&nbsp;", "\u{a0}");
    let ours = digest_long(ours);
    let a = roxmltree::Document::parse(&ours).expect("our SVG parses");
    let b = roxmltree::Document::parse(&studio).expect("Studio's SVG parses");
    let mut errors = Vec::new();
    compare(a.root_element(), b.root_element(), &mut errors);
    errors
}

/// Two JSON values equal with numbers compared as numbers.
fn same_json(a: &Value, b: &Value, at: &str, errors: &mut Vec<String>) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            if (x - y).abs() > 1e-9 * x.abs().max(1.) {
                errors.push(format!("{at}: {x} vs {y}"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            let (kx, ky): (Vec<_>, Vec<_>) = (x.keys().collect(), y.keys().collect());
            if kx != ky {
                errors.push(format!("{at}: keys {kx:?} vs {ky:?}"));
                return;
            }
            for (key, value) in x {
                same_json(value, &y[key], &format!("{at}/{key}"), errors);
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                same_json(p, q, &format!("{at}/{i}"), errors);
            }
        }
        _ if a == b => {}
        _ => errors.push(format!("{at}: {a} vs {b}")),
    }
}

#[test]
fn exports_equal_studio_for_three_examples_and_three_settings() {
    let resources = resources();
    let cases = fixtures();
    assert!(
        cases.len() >= 10,
        "expected 3 examples × 3 settings and the layout case, found {}",
        cases.len()
    );
    let mut failures = Vec::new();
    for dir in &cases {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let case = read_json(&dir.join("case.json"));
        let document = read_json(&dir.join("document.json"));
        let studio_svg = std::fs::read_to_string(dir.join("studio.svg")).unwrap();
        let scene =
            bikecraft_presentation::preview_switchable(&document, "side", &resources).unwrap();
        let screen = &case["screen"];
        let language = case["language"].as_str().unwrap();
        // The Italian name changed after these Studio fixtures were recorded.
        let studio_svg = if language == "it" {
            studio_svg.replace("BB drop ", "Drop movimento ")
        } else {
            studio_svg
        };
        let mut parts = Profile::reset(case["grid"].as_bool().unwrap());
        for id in case["hidden_parts"].as_array().unwrap() {
            parts.set_visible(id.as_str().unwrap(), false);
        }
        let choice = Choice {
            active: case["readings"].as_bool().unwrap(),
            hidden: case["hiddenReadings"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|id| id.as_str().unwrap().to_string())
                .collect(),
        };
        let widths = screen["widths"].as_object().unwrap().clone();
        let text_width = |label: &str| -> f64 {
            widths
                .get(label)
                .and_then(Value::as_f64)
                .unwrap_or_else(|| panic!("{name}: no measured width for {label:?}"))
        };
        let texts = screen["texts"].as_array().unwrap().clone();
        let text_box = |item: &TextItem| -> Rect {
            let found = texts.iter().find(|t| {
                t["text"] == item.text.as_str()
                    && t["x"].as_str() == item.x.as_deref()
                    && t["y"].as_str() == item.y.as_deref()
            });
            let t =
                found.unwrap_or_else(|| panic!("{name}: no measured box for text {:?}", item.text));
            let n = |k: &str| t[k].as_f64().unwrap();
            Rect {
                left: n("left"),
                top: n("top"),
                right: n("right"),
                bottom: n("bottom"),
            }
        };
        let matrix: Vec<f64> = screen["matrix"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let options = Options {
            view: "side",
            language,
            parts: &parts,
            centerlines: case["centerlines"].as_bool().unwrap(),
            grid: case["grid"].as_bool().unwrap(),
            choice: &choice,
            rear_clear_plan: false,
            component_selection: None,
            screen: Screen {
                width: screen["width"].as_f64().unwrap(),
                height: screen["height"].as_f64().unwrap(),
                scale: matrix[0],
                e: matrix[1],
                f: matrix[2],
            },
            large_text: screen["large_text"].as_bool().unwrap(),
            narrow: screen["narrow"].as_bool().unwrap(),
            text_width: &text_width,
            text_box: &text_box,
        };
        let export = export_variant(&scene, &options).unwrap();
        let standard = case["standard_export"].as_bool().unwrap();
        if export.standard_by_default != standard {
            failures.push(format!(
                "{name}: readings included by default {} vs Studio {standard}",
                export.standard_by_default
            ));
        }
        let ours = if standard {
            &export.standard.svg
        } else {
            &export.plain.svg
        };
        // Studio's Italian head tube is "Sterzo"; the app names it "Tubo sterzo".
        let studio_svg = studio_svg.replace("aria-label=\"Sterzo\"", "aria-label=\"Tubo sterzo\"");
        // Studio says "drive side"; the app says right, the word its side pairs use.
        let studio_svg = [
            ("Fodero basso trasmissione", "Fodero basso destro"),
            ("Drive-side chainstay", "Right chainstay"),
            ("Kettenstrebe auf der Antriebsseite", "Rechte Kettenstrebe"),
            ("Vaina del lado de transmisión", "Vaina derecha"),
            ("Base côté transmission", "Base droite"),
            ("Escora inferior do lado da transmissão", "Escora inferior direita"),
            ("Fodero alto trasmissione", "Fodero alto destro"),
            ("Drive-side seatstay", "Right seatstay"),
            ("Sitzstrebe auf der Antriebsseite", "Rechte Sitzstrebe"),
            ("Tirante del lado de transmisión", "Tirante derecho"),
            ("Hauban côté transmission", "Hauban droit"),
            ("Escora superior do lado da transmissão", "Escora superior direita"),
        ]
        .iter()
        .fold(studio_svg, |svg, (theirs, ours)| svg.replace(&format!("aria-label=\"{theirs}\""), &format!("aria-label=\"{ours}\"")));
        let errors = same_svg(ours, &studio_svg);
        if !errors.is_empty() {
            std::fs::write(std::env::temp_dir().join(format!("c4-{name}.svg")), ours).unwrap();
            failures.push(format!("{name}: SVG differs:\n{}", errors.join("\n")));
        }

        // The documents the DXF and the sheet requests carry.
        let chosen = standard_dimensions::chosen(&scene, "side", &choice);
        let drawn: Vec<&str> = export.drawn.clone();
        let (dxf_standards, _) =
            standard_dimensions::export_standards(&document, &chosen, Some(&drawn));
        let dxf_document = if standard {
            &dxf_standards.document
        } else {
            &document
        };
        let mut errors = Vec::new();
        same_json(dxf_document, &case["dxf_document"], "dxf", &mut errors);
        let (sheet_standards, _) = standard_dimensions::export_standards(&document, &chosen, None);
        let sheet_document = if chosen.active && !sheet_standards.codes.is_empty() {
            &sheet_standards.document
        } else {
            &document
        };
        same_json(
            sheet_document,
            &case["sheet_document"],
            "sheet",
            &mut errors,
        );
        if !errors.is_empty() {
            failures.push(format!("{name}: documents differ:\n{}", errors.join("\n")));
        }
        // The core takes both copies unchanged.
        let sheet = bikecraft_presentation::sheet::from_payload(
            &serde_json::json!({"document": sheet_document, "view": "side", "centerlines": case["sheet_centerlines"], "ui_language": language}),
            &resources,
        )
        .unwrap_or_else(|e| panic!("{name}: sheet refused the document: {e:?}"));
        let source = bikecraft_presentation::dxf_source(
            &serde_json::json!({"document": dxf_document, "view": case["dxf_view"], "language": case["dxf_language"]}),
            &resources,
        )
        .unwrap_or_else(|e| panic!("{name}: DXF refused the document: {e:?}"));
        // The DXF file equals Studio's byte for byte.
        let dxf = bikecraft_sheet_pdf::dxf::encode(
            source["svg"].as_str().unwrap(),
            source["view"].as_str().unwrap(),
            source["revision"].as_str().unwrap(),
        )
        .unwrap();
        let digest = {
            use sha2::{Digest, Sha256};
            format!("{:x}", Sha256::digest(dxf.as_bytes()))
        };
        if digest != case["dxf_sha256"].as_str().unwrap() {
            failures.push(format!(
                "{name}: DXF differs from Studio's ({} vs {} bytes)",
                dxf.len(),
                case["dxf_bytes"]
            ));
        }
        for code in &dxf_standards.codes {
            if standard
                && !source["svg"]
                    .as_str()
                    .unwrap()
                    .contains(&format!(">{code}"))
            {
                failures.push(format!("{name}: the DXF drawing lacks reading {code}"));
            }
        }
        // "Reset layout" gives Studio's document.
        if let Some(reset) = case.get("reset_document").filter(|r| !r.is_null()) {
            assert!(
                !standard_dimensions::layout(&document).is_empty(),
                "{name}: the case has a layout"
            );
            let mut errors = Vec::new();
            same_json(
                &standard_dimensions::reset_layout(&document),
                reset,
                "reset",
                &mut errors,
            );
            if !errors.is_empty() {
                failures.push(format!(
                    "{name}: reset layout differs:\n{}",
                    errors.join("\n")
                ));
            }
        }
        // Tube shades: Studio's CSS colours, and the sRGB the browser paints.
        let shades =
            bikecraft_presentation::tube_shades::shades(scene["svg"].as_str().unwrap(), &document)
                .unwrap();
        let studio_shades = case["shades"].as_array().unwrap();
        if shades.len() != studio_shades.len() {
            failures.push(format!(
                "{name}: {} shades vs Studio {}",
                shades.len(),
                studio_shades.len()
            ));
        }
        for (ours, theirs) in shades.iter().zip(studio_shades) {
            let rgb: Vec<i64> = (0..3)
                .map(|i| i64::from_str_radix(&ours.hex[1 + 2 * i..3 + 2 * i], 16).unwrap())
                .collect();
            let browser: Vec<i64> = theirs["rgb"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            let close = rgb.iter().zip(&browser).all(|(a, b)| (a - b).abs() <= 1);
            if ours.css != theirs["css"].as_str().unwrap()
                || ours.mode.as_str() != theirs["mode"]
                || !close
            {
                failures.push(format!(
                    "{name}: shade {} {} {} vs Studio {}",
                    ours.id, ours.css, ours.hex, theirs
                ));
            }
        }
        if standard
            && sheet["sheet"]["omitted_annotations"]
                .as_array()
                .is_some_and(|o| !o.is_empty())
        {
            // Readings that do not resolve on the sheet are Studio's too; just report.
            eprintln!(
                "{name}: sheet omits {}",
                sheet["sheet"]["omitted_annotations"]
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
