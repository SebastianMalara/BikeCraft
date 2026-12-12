//! Export identities describe the actual, edited member. Never reuse the
//! project's revision (a change to another size would invalidate this one).
use crate::{
    app::BikeCraftApp,
    engine::frame,
    export_job::{self, Export},
    io, sheet,
};
use bikecraft_core::{
    json::revision,
    size_run::{activate, active, single},
};
use bikecraft_sheet_pdf::{batch, job::Job, table::Table};
use serde_json::{json, Value};

fn prefix(doc: &Value) -> Option<String> {
    let member = active(doc)?;
    let part = |s: &str| io::file_name_for(s).trim_end_matches(".json").chars().take(14).collect::<String>();
    let project = part(frame(doc)["geometry"]["name"].as_str().unwrap_or("BikeCraft"));
    let label = part(member["label"].as_str()?);
    let id = member["id"].as_i64()?;
    let hash = revision(&single(doc));
    Some(format!("{project}_{label}_{id}_r{}", &hash[..12]))
}

pub fn identify(doc: &Value, mut export: Export) -> Export {
    if let Some(prefix) = prefix(doc) {
        match &mut export {
            Export::Ready { name, .. } | Export::Encode { name, .. } => *name = format!("{prefix}_{name}"),
        }
        let hash = revision(&single(doc));
        let label = active(doc).unwrap()["label"].as_str().unwrap_or_default();
        let mark = format!("{label} · {}", &hash[..12]);
        if let Export::Encode { job, .. } = &mut export {
            match job {
                Job::Labels { labels, .. } => {
                    for row in labels {
                        row[0] = format!("{mark} · {}", row[0]);
                    }
                }
                Job::Dxf { revision, .. } => *revision = hash,
                _ => (),
            }
        }
    }
    export
}

fn table(app: &BikeCraftApp, pdf: bool) -> Result<Export, String> {
    let doc = &app.doc().document;
    let lang = app.lang();
    let mut rows = Vec::new();
    for m in frame(doc)["size_family"]["members"].as_array().unwrap() {
        let d = if m["id"] == frame(doc)["size_family"]["active"] { single(doc) } else { m["document"].clone() };
        let mut row = vec![m["label"].as_str().unwrap().to_string()];
        let hash = revision(&d);
        let assembly = d.get("assembly_version").is_some();
        let op = if assembly { "assembly.solve" } else { "frame.solve" };
        let solved = app.engine.query(op, json!({"document":d,"space":"ground"})).map_err(|e| format!("{} · {e}", row[0]))?;
        let metrics = &solved.get("geometry").unwrap_or(&solved)["ground_metrics"];
        for v in [
            &metrics["stack_mm"],
            &metrics["reach_mm"],
            &frame(&d)["geometry"]["seat_length"],
            &frame(&d)["geometry"]["head_length"],
            &metrics["standover_mm"],
        ] {
            row.push(v.as_f64().map_or_else(|| "—".into(), |v| format!("{v:.1}")));
        }
        row.push(hash[..12].into());
        row.push(if m["revision"] == hash {
            m["checks"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
        } else {
            lang.t("run.unchecked").into()
        });
        rows.push(row);
    }
    let mut columns = [
        lang.t("run.size"),
        "Stack mm",
        "Reach mm",
        lang.t("run.seat"),
        lang.t("run.head"),
        lang.t("run.stand"),
        "Rev.",
        lang.t("run.checks"),
    ]
    .map(str::to_string)
    .to_vec();
    for title in &mut columns[3..6] {
        title.push_str(" mm");
    }
    if pdf {
        let table = Table {
            title: format!("{} · mm", lang.t("run.table")),
            columns,
            widths: vec![16., 17., 17., 18., 18., 20., 28., 46.],
            rows,
            notes: vec![],
        };
        Ok(Export::encode("family.pdf", Job::Table { table }))
    } else {
        let mut csv = String::new();
        for row in std::iter::once(columns).chain(rows) {
            bikecraft_core::write_csv_row(&mut csv, row);
        }
        Ok(Export::ready("family.csv", csv))
    }
}

fn archive(app: &BikeCraftApp) -> Result<Export, String> {
    let mut options = sheet::Options::for_app(app);
    options.title.clear();
    options.subtitle = app.lang().t("run.review").to_owned();
    let doc = app.doc();
    let mut entries = Vec::new();
    for &id in &doc.sheet.selected_sizes {
        let d = activate(&doc.document, id).map_err(|e| e.message)?;
        let label = prefix(&d).ok_or_else(|| app.lang().t("run.failed").to_string())?;
        let mut page = sheet::render_project(&app.engine, &d, &options, doc.sheet.view, app.lang(), doc.sheet.centerlines, label.clone())
            .map_err(|e| format!("{label} · {e}"))?;
        page.metadata["member_id"] = json!(id);
        page.metadata["size"] = active(&d).unwrap()["label"].clone();
        page.metadata["status"] = json!("review");
        entries.push(batch::Entry { label, svg: page.svg, sheet: page.metadata });
    }
    Ok(Export::encode("sizes.zip", Job::Archive { entries, format: batch::Format::Pdf }))
}

pub fn menu(app: &mut BikeCraftApp, ui: &mut egui::Ui) {
    let lang = app.lang();
    ui.collapsing(lang.t("run.files"), |ui| {
        let mut file = None;
        if ui.button(lang.t("run.copy")).clicked() {
            let d = &app.doc().document;
            file = Some(Ok(Export::ready(format!("{}.json", prefix(d).unwrap()), bikecraft_host::project::save(&single(d)))));
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.t("run.table"));
            for ext in ["CSV", "PDF"] {
                if ui.button(ext).clicked() {
                    file = Some(table(app, ext == "PDF"))
                }
            }
        });
        let doc = app.doc_mut();
        let members = frame(&doc.document)["size_family"]["members"].as_array().unwrap();
        let ids = &mut doc.sheet.selected_sizes;
        ids.retain(|id| members.iter().any(|m| m["id"] == *id));
        ui.horizontal_wrapped(|ui| {
            for m in members {
                let id = m["id"].as_i64().unwrap();
                let mut selected = ids.contains(&id);
                if ui.checkbox(&mut selected, m["label"].as_str().unwrap()).changed() {
                    ids.retain(|n| *n != id);
                    if selected {
                        ids.push(id)
                    }
                }
            }
        });
        if !ids.is_empty() && ui.button(format!("PDF · ZIP ({})", ids.len())).clicked() {
            file = Some(archive(app))
        }
        if let Some(Err(e)) = file.map(|r| r.and_then(|out| export_job::save(app, out, None))) {
            app.toast(e, true)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn member_names_survive_sibling_edits_and_reject_path_separators() {
        let mut doc =
            json!({"geometry":{"name":"A/B"},"size_family":{"active":-1,"members":[{"id":-1,"label":"../S"},{"id":1,"label":"L"}]}});
        let stem = prefix(&doc).unwrap();
        assert!(!stem.contains(['/', '.']));
        doc["size_family"]["members"][1]["label"] = json!("Large");
        assert_eq!(prefix(&doc).unwrap(), stem);
        doc["geometry"]["reach"] = json!(399.);
        assert_ne!(prefix(&doc).unwrap(), stem);
    }

    #[test]
    fn selected_drawings_use_their_own_geometry_and_revision() {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Default::default(), false);
        app.new_from_starter("metal_endurance_road_m");
        let run = |p: Value| bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
        let preview = run(json!({"action":"preview","document":app.doc().document}));
        let mut result = run(json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]}));
        app.commit(result["document"].take(), "size_run", "");
        app.doc_mut().sheet.selected_sizes = vec![-2, 2];
        let Export::Encode { job: Job::Archive { entries, format }, .. } = archive(&app).unwrap() else { panic!("expected archive") };
        assert_eq!(entries.len(), 2);
        for (page, id, label) in [(&entries[0], -2, "XS"), (&entries[1], 2, "XL")] {
            let member = activate(&app.doc().document, id).unwrap();
            let hash = revision(&single(&member));
            assert_eq!(page.sheet["revision"], hash);
            assert_eq!(page.sheet["size"], label);
            assert!(page.label.contains(&hash[..12]));
            assert!(page.svg.contains(&format!("<title>{label} · ")));
        }
        let manifest = batch::encode(entries, format).unwrap().manifest;
        assert_ne!(manifest["files"][0]["file"], manifest["files"][1]["file"]);
        let (_, csv) = table(&app, false).unwrap().into_bytes().unwrap();
        let csv = String::from_utf8(csv).unwrap().replace('"', "");
        for row in ["XS,529.0,357.0", "M,581.0,385.0", "XL,635.0,413.0"] {
            assert!(csv.contains(row), "{csv}");
        }
        let (_, pdf) = table(&app, true).unwrap().into_bytes().unwrap();
        assert!(pdf.starts_with(b"%PDF"));
    }
}
