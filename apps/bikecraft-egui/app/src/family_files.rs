//! Export identities describe the actual, edited member. Never reuse the
//! project's revision (a change to another size would invalidate this one).
use crate::{
    app::BikeCraftApp,
    engine::frame,
    export_job::{self, Export},
    forms::{componenti::deferred::Status, esporta, member_mass_door, officina, officina_door},
    i18n::Lang,
    io, sheet,
};
use bikecraft_core::{
    json::revision,
    size_run::{activate, active, single},
};
use bikecraft_sheet_pdf::{batch, family, job::Job, table::Table};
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

fn check_label(lang: crate::i18n::Lang, code: &str) -> &'static str {
    let name = match code {
        "toe_overlap" => "hit",
        "toe_indeterminate" => "unknown",
        "height_out_of_range" => "range",
        "standover_shortfall" => "short",
        name => name,
    };
    let key = format!("run.{name}");
    if lang.has(&key) {
        lang.t(&key)
    } else {
        lang.t("run.review")
    }
}

fn family_table(app: &BikeCraftApp, doc: &Value, selection: Option<&[i64]>) -> (Table, String) {
    let lang = app.lang();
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
    let mut csv = String::new();
    bikecraft_core::write_csv_row(&mut csv, columns.iter().cloned());
    let mut rows = Vec::new();
    for m in frame(doc)["size_family"]["members"].as_array().unwrap() {
        if selection.is_some_and(|ids| !ids.contains(&m["id"].as_i64().unwrap())) {
            continue;
        }
        let d = if m["id"] == frame(doc)["size_family"]["active"] { single(doc) } else { m["document"].clone() };
        let mut row = vec![m["label"].as_str().unwrap().to_string()];
        let hash = revision(&d);
        let assembly = d.get("assembly_version").is_some();
        let op = if assembly { "assembly.solve" } else { "frame.solve" };
        let Ok(solved) = app.engine.query(op, json!({"document":d,"space":"ground"})) else {
            row.resize(6, "—".into());
            row.extend([hash[..12].into(), lang.t("run.failed").into()]);
            bikecraft_core::write_csv_row(&mut csv, row.iter().cloned());
            rows.push(row);
            continue;
        };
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
        let checks = m["checks"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>();
        let (codes, status) = if m["revision"] != hash {
            let text = lang.t("run.unchecked").to_owned();
            (text.clone(), text)
        } else if checks.is_empty() {
            let text = lang.t("run.review").to_owned();
            (text.clone(), text)
        } else {
            (checks.join(", "), checks.iter().map(|code| check_label(lang, code)).collect::<Vec<_>>().join("\n"))
        };
        bikecraft_core::write_csv_row(&mut csv, row.iter().cloned().chain([codes]));
        row.push(status);
        rows.push(row);
    }
    (
        Table {
            title: format!("{} · mm", lang.t("run.table")),
            columns,
            widths: vec![16., 17., 17., 18., 18., 20., 28., 46.],
            rows,
            notes: vec![],
        },
        csv,
    )
}

fn table(app: &BikeCraftApp, pdf: bool) -> Result<Export, String> {
    let (table, csv) = family_table(app, app.doc().history.document(), None);
    if pdf {
        Ok(Export::encode("family.pdf", Job::Table { table }))
    } else {
        Ok(Export::ready("family.csv", csv))
    }
}

fn member_files(app: &BikeCraftApp, document: &Value, options: &sheet::Options, id: i64) -> Result<family::Files, String> {
    let lang = app.lang();
    let doc = app.doc();
    let mut d = activate(document, id).map_err(|e| e.message)?;
    let size = active(&d).unwrap()["label"].as_str().unwrap().to_string();
    let hash = revision(&single(&d));
    let label = prefix(&d).ok_or_else(|| lang.t("run.failed").to_owned())?;
    let view = doc.sheet.view;
    let mut shop = app.engine.query("frame.workshop", json!({"document":d}))?;
    // The web build's workshop report has no tube weights: ask the deferred
    // module for this size's, as the procurement CSV does for the open one.
    if member_mass_door::has_member_materials(&d) && shop.get("member_masses").is_none() {
        shop["member_masses"] = member_mass_door::report_of(app, &d).ok_or_else(|| waiting(lang))??;
    }
    // The procurement CSV names the joints without a filler, as the standalone
    // one does. Only those: the size file never listed filler amounts.
    #[cfg(not(target_family = "wasm"))]
    let tube_shop = &{
        let mut with = shop.clone();
        let mut fillers = app.engine.query("frame.workshop", json!({"document":d,"fillers":true}))?["fillers"].take();
        if let Some(joints) = fillers["joints"].as_array_mut() {
            joints.retain(|joint| joint["filler_unavailable_reason"].is_string());
        }
        with["fillers"] = fillers;
        with
    };
    #[cfg(target_family = "wasm")]
    let tube_shop = &shop;
    // Private references and free notes stay in the document. Stamp the
    // drawing with the revision of the actual member, before redaction.
    d.as_object_mut().unwrap().remove("rider");
    let f = if d.get("frame").is_some() { &mut d["frame"] } else { &mut d };
    if let Some(items) = f.get_mut("drawing_annotations").and_then(Value::as_array_mut) {
        items.retain(|a| a["kind"] != "note");
    }
    let mut payload = sheet::payload(&d, options, view, lang, doc.sheet.centerlines);
    payload["revision"] = json!(hash);
    let mut page = sheet::render(&app.engine, &payload, lang, label.clone())?;
    page.metadata["member_id"] = json!(id);
    page.metadata["size"] = json!(size);
    page.metadata["status"] = json!("review");
    let drawing = batch::Entry { label, svg: page.svg, sheet: page.metadata };
    let model = bikecraft_presentation::technical_dxf_source(
        &json!({"document":d,"view":view.id(),"language":lang.code(),"revision":hash,"builder_readings":options.builder_readings}),
        app.engine.resources(),
        doc.sheet.centerlines,
    )
    .map_err(|e| e.message)
    .and_then(|v| v["svg"].as_str().map(str::to_owned).ok_or_else(|| lang.t("run.failed").into()));
    let scene = app.engine.side(&d, lang.code())?.scene;
    let members = &shop["cutlist"]["members"];
    let blocked = shop["cutlist"]["diagnostics"].as_array().into_iter().flatten().map(|d| officina::cut_diagnostic(lang, d)).collect();
    let templates = officina::scene_joints(lang, &scene, &d).into_iter().map(|j| j.0).collect();
    let mut labels = officina::tube_labels(lang, members);
    for row in &mut labels {
        row[2] = format!("{size} ({id}) · r{} · {}", &hash[..12], row[2]);
    }
    let tubes = esporta::tube_purchase_csv(tube_shop, &scene["tube_details"], &d, esporta::DEFAULT_ALLOWANCE_MM, lang);
    // Keep component inventory and its sources. Never include rider loads,
    // free-form inspection records or the saved rider profile in shop files.
    let inventory = scene["mass_properties"]["inventory"].as_array().filter(|a| !a.is_empty()).map(|items| {
        let mut inventory = items.clone();
        for r in &mut inventory {
            r["record"] = Value::Null;
        }
        esporta::mass_csv(&json!({"inventory":inventory}), &esporta::catalog_evidence(&scene, lang))
    });
    let text = |key: &str| shop[key].as_str().unwrap_or_default().to_owned();
    let title = |key: &str| format!("{} · {}", text("project"), lang.t(key));
    let causes = member_mass_door::joint_causes(app, &d).ok_or_else(|| waiting(lang))?;
    let joints = officina_door::joint_table(lang, &shop, &causes, &hash).ok_or_else(|| waiting(lang))?;
    let cut_sheet = Table {
        title: title("shop.cutlist"),
        columns: vec![
            lang.t("shop.member").into(),
            lang.t("shop.stock").into(),
            lang.t("shop.developed").into(),
            lang.t("shop.cutLength").into(),
            lang.t("joints.joint").into(),
        ],
        widths: vec![36., 34., 25., 27., 58.],
        rows: members
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| {
                let ends = m["cuts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c["joint"].as_str())
                    .map(|id| {
                        let key = format!("shop.jointLabels.{id}");
                        if lang.has(&key) {
                            lang.t(&key)
                        } else {
                            id
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" / ");
                vec![
                    crate::workspace::part_label(lang, m["id"].as_str().unwrap_or_default()),
                    m["stock"]["code"].as_str().map_or("—", bikecraft_core::parts::label).into(),
                    officina::number(lang, &m["developed_length_mm"]),
                    officina::number(lang, &m["lengths"]["cut_mm"]),
                    ends,
                ]
            })
            .collect(),
        notes: vec![(false, format!("mm · {}", lang.t("run.review")))],
    };
    let (columns, rows) = officina::fixture_rows(lang, &shop);
    let fixture_sheet = Table {
        title: title("shop.fixture"),
        columns,
        widths: vec![78., 34., 34., 34.],
        rows,
        notes: vec![(false, lang.t("shop.coordinates").into())],
    };
    // Give the bench the current targets and blank spaces for actual
    // measurements. Never copy a customer's inspection history into a run.
    let inspection = Table {
        title: title("group.collaudo"),
        columns: ["p4.measure", "inspection.design", "inspection.measured", "inspection.deviation", "inspection.tolerance"]
            .map(|k| lang.t(k).to_owned())
            .to_vec(),
        widths: vec![56., 33., 31., 30., 30.],
        rows: shop["inspection"]["design"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                let label = lang.t(&format!("inspection.reading.{}", r["id"].as_str().unwrap_or_default()));
                let unit = if r["unit"] == "deg" { "°" } else { " mm" };
                vec![label.into(), format!("{}{unit}", officina::number(lang, &r["value"])), String::new(), String::new(), String::new()]
            })
            .collect(),
        notes: vec![(false, lang.t("inspection.datum").into())],
    };
    let names = members
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str())
        .map(|id| (id.to_owned(), officina::member_label(lang, id)))
        .chain(["buy", "no_stock", "special_order"].map(|s| (s.to_owned(), lang.t(&format!("shop.source.{s}")).into())))
        .collect();
    Ok(family::Files {
        names,
        inspection,
        drawing,
        model,
        tubes,
        inventory,
        joints,
        fixture_sheet,
        cut_sheet,
        fixture: text("fixture_csv"),
        drilling: text("drilling_csv"),
        cuts: text("cutlist_csv"),
        labels,
        templates,
        blocked,
        stock: members.clone(),
        project: text("project"),
    })
}

/// The line about tube weights that holds the archive back.
fn waiting(lang: Lang) -> String {
    member_mass_door::hold(lang).map(|(_, line)| line).unwrap_or_default()
}

fn archive(app: &BikeCraftApp) -> Result<Export, String> {
    // Every size's joint sheet takes the deferred texts: the same rule as its PDF.
    if member_mass_door::hold(app.lang()).is_some() {
        return Err(waiting(app.lang()));
    }
    let mut options = sheet::Options::for_app(app);
    let lang = app.lang();
    options.title.clear();
    options.subtitle = lang.t("run.review").into();
    let doc = app.doc();
    let document = doc.history.document();
    let ids = &doc.sheet.selected_sizes;
    let members = ids.iter().map(|&id| family::Member { id, files: member_files(app, document, &options, id) }).collect();
    let paper = match options.paper.as_str() {
        "a3" | "letter" => options.paper,
        _ => "a4".into(),
    };
    let (table, csv) = family_table(app, document, Some(ids));
    let package = family::Package {
        document: document.clone(),
        members,
        lang: lang.code().into(),
        seam: format!("0° {}", lang.t("shop.labelSeam")),
        paper,
        table,
        csv,
        plan_columns: officina::plan_columns(lang),
        plan_title: lang.t("shop.plan").into(),
        kerf_label: lang.t("shop.kerf").into(),
    };
    Ok(Export::encode("sizes.zip", Job::FamilyArchive { package: Box::new(package) }))
}

pub fn menu(app: &mut BikeCraftApp, ui: &mut egui::Ui) {
    let lang = app.lang();
    egui::CollapsingHeader::new(lang.t("run.files")).wrap_mode(egui::TextWrapMode::Wrap).show(ui, |ui| {
        let mut file = None;
        if ui.button(lang.t("run.copy")).clicked() {
            let d = app.doc().history.document();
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
        let held = member_mass_door::hold(lang);
        let doc = app.doc_mut();
        let members = frame(doc.history.document())["size_family"]["members"].as_array().unwrap();
        let ids = &mut doc.sheet.selected_sizes;
        ids.retain(|id| members.iter().any(|m| m["id"] == *id));
        ui.horizontal_wrapped(|ui| {
            for m in members {
                let id = m["id"].as_i64().unwrap();
                let mut selected = ids.contains(&id);
                if ui.checkbox(&mut selected, m["label"].as_str().unwrap()).changed() {
                    doc.sheet.export_notes.1.clear();
                    ids.retain(|n| *n != id);
                    if selected {
                        ids.push(id)
                    }
                }
            }
        });
        let mut zip = false;
        if !ids.is_empty() {
            let label = format!("{} · ZIP ({})", lang.t("run.files"), ids.len());
            let button = ui.add_enabled(held.is_none(), egui::Button::new(label)).on_hover_text(lang.t("run.archive"));
            zip = button.clicked();
            if !member_mass_door::sizes_wait(&mut app.announcements, ui, lang, &button) {
                if let Some((state, line)) = &held {
                    // As `sizes_wait`, which takes over once the module is here.
                    let id = egui::Id::unique("sizes-held");
                    let failed = *state == Status::Failed;
                    let changed = app.announcements.deferred(id, failed, line);
                    ui.label(line);
                    if failed {
                        ui.data_mut(|d| d.insert_temp(id, true));
                        let retry = bikecraft_ui_kit::widgets::button(ui, lang.t("parts.retry"), bikecraft_ui_kit::widgets::Kind::Quiet, true);
                        if changed {
                            retry.request_focus();
                        }
                        if retry.clicked() {
                            member_mass_door::retry();
                        }
                    }
                }
            }
        }
        if zip {
            let archive = archive(app);
            if let Ok(Export::Encode { job: Job::FamilyArchive { package }, .. }) = &archive {
                let mut notes = Vec::new();
                for m in &package.members {
                    let error = match &m.files {
                        Ok(f) if !f.blocked.is_empty() => format!("{} · {}", lang.t("run.withheld"), f.blocked.join(", ")),
                        Ok(f) => match &f.model {
                            Err(e) => format!("DXF · {e}"),
                            Ok(_) => continue,
                        },
                        Err(e) => format!("{} · {e}", lang.t("run.skip")),
                    };
                    let member =
                        frame(&package.document)["size_family"]["members"].as_array().unwrap().iter().find(|r| r["id"] == m.id).unwrap();
                    notes.push(format!("{} · {error}", member["label"].as_str().unwrap()));
                }
                app.doc_mut().sheet.export_notes = (app.doc().history.revision().to_owned(), notes);
            }
            file = Some(archive)
        }
        let doc = app.doc();
        if doc.sheet.export_notes.0 == doc.history.revision() {
            for note in &doc.sheet.export_notes.1 {
                ui.label(note);
            }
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

    fn bench_frame() -> BikeCraftApp {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Default::default(), false);
        app.new_from_starter("metal_endurance_road_m");
        app
    }

    #[test]
    fn archive_uses_the_committed_active_size_during_a_preview() {
        let mut app = bench_frame();
        let preview =
            bikecraft_core::size_run::run(&json!({"action":"preview","document":app.doc().document}), app.engine.resources()).unwrap();
        let mut result = bikecraft_core::size_run::run(
            &json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]}),
            app.engine.resources(),
        )
        .unwrap();
        app.commit(result["document"].take(), "size_run", "");
        let baseline = app.doc().document.clone();
        let id = active(&baseline).unwrap()["id"].as_i64().unwrap();
        let hash = revision(&single(&baseline));
        app.doc_mut().sheet.selected_sizes = vec![id];
        app.open_command("lock");
        let (next, detail) = crate::forms::instant(&mut app, "lock", "frame_locked", "true").unwrap().unwrap();
        app.stage_panel_document(next, &detail).unwrap();
        assert_ne!(revision(&single(&app.doc().document)), hash);
        let Export::Encode { job: Job::FamilyArchive { package }, .. } = archive(&app).unwrap() else { panic!("expected archive") };
        assert_eq!(package.document, baseline);
        let drawing = &package.members[0].files.as_ref().unwrap().drawing;
        assert_eq!(drawing.sheet["revision"], hash);
        assert!(app.staged_panel());
    }

    #[test]
    fn family_sheet_breaks_between_translated_checks_and_csv_keeps_codes() {
        let mut app = bench_frame();
        let doc = app.doc().document.clone();
        let preview = bikecraft_core::size_run::run(&json!({"action":"preview","document":doc}), app.engine.resources()).unwrap();
        let mut family =
            bikecraft_core::size_run::run(&json!({"action":"apply","document":doc,"expected":preview["expected"]}), app.engine.resources())
                .unwrap()["document"]
                .take();
        let frame = if family.get("frame").is_some() { &mut family["frame"] } else { &mut family };
        let members = frame["size_family"]["members"].as_array_mut().unwrap();
        let member = members.iter_mut().find(|m| m["id"] == 0).unwrap();
        member["checks"] = json!(["post_bore_unchecked", "sockets_overlap"]);
        app.commit(family, "size_run", "");
        let (table, csv) = family_table(&app, app.doc().history.document(), Some(&[0]));
        let lang = app.lang();
        assert_eq!(table.rows[0][7], format!("{}\n{}", lang.t("run.post_bore_unchecked"), lang.t("run.sockets_overlap")));
        assert!(csv.lines().nth(1).unwrap().ends_with(",\"post_bore_unchecked, sockets_overlap\""));
    }

    #[test]
    fn selected_drawings_use_their_own_geometry_and_revision() {
        let mut app = bench_frame();
        let run = |p: Value| bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
        let preview = run(json!({"action":"preview","document":app.doc().document}));
        let mut result = run(json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]}));
        app.commit(result["document"].take(), "size_run", "");
        app.doc_mut().sheet.selected_sizes = vec![-2, 2];
        let Export::Encode { job: Job::FamilyArchive { package }, .. } = archive(&app).unwrap() else { panic!("expected archive") };
        assert_eq!(package.members.len(), 2);
        assert!(package.csv.contains("toe_unchecked"));
        assert!(package.table.rows[0][7].contains(app.lang().t("run.toe_unchecked")));
        assert!(!package.table.rows[0][7].contains('_'));
        for (entry, id, label) in [(&package.members[0], -2, "XS"), (&package.members[1], 2, "XL")] {
            let page = &entry.files.as_ref().unwrap().drawing;
            let member = activate(&app.doc().document, id).unwrap();
            let hash = revision(&single(&member));
            assert_eq!(page.sheet["revision"], hash);
            assert_eq!(page.sheet["size"], label);
            assert!(page.label.contains(&hash[..12]));
            assert!(page.svg.contains(&format!("<title>{label} · ")));
        }
        let manifest = family::encode(*package, app.engine.resources()).unwrap().manifest;
        assert_eq!(manifest["selected"], 2);
        for id in [-2, 2] {
            let doc = activate(&app.doc().document, id).unwrap();
            let hash = revision(&single(&doc));
            let files: Vec<_> = manifest["files"].as_array().unwrap().iter().filter(|f| f["member_id"] == id).collect();
            for suffix in [
                "drawing.pdf",
                "model.dxf",
                "tube-bom.csv",
                "fixture.csv",
                "fixture.pdf",
                "inspection.pdf",
                "stock.pdf",
                "joints.pdf",
                "cut-list.csv",
                "cut-list.pdf",
                "labels.pdf",
                "top-head.pdf",
                "top-seat.pdf",
                "down-head.pdf",
                "down-bb.pdf",
                "down-bb-seat.pdf",
                "drilling.csv",
                "stock.csv",
            ] {
                assert!(
                    files.iter().any(|f| f["file"].as_str().unwrap().ends_with(suffix)),
                    "missing {suffix} for {id} · {}",
                    manifest["skipped"]
                );
            }
            assert!(files.iter().all(|f| f["revision"] == hash && f["file"].as_str().unwrap().contains(&hash[..12])));
        }
        let (_, csv) = table(&app, false).unwrap().into_bytes().unwrap();
        let csv = String::from_utf8(csv).unwrap().replace('"', "");
        for row in ["XS,529.0,357.0", "M,581.0,385.0", "XL,635.0,413.0"] {
            assert!(csv.contains(row), "{csv}");
        }
        let (_, pdf) = table(&app, true).unwrap().into_bytes().unwrap();
        assert!(pdf.starts_with(b"%PDF"));
    }

    /// The archive holds back on its own, whatever the joint sheet's PDF does.
    #[test]
    fn archive_waits_for_the_weight_texts() {
        use crate::forms::componenti::deferred::{MODULE, Status, TEXTS};
        let app = bench_frame();
        MODULE.set(Status::Ready);
        for (state, key) in [(Status::Loading, "mass.loading"), (Status::Failed, "mass.failed")] {
            TEXTS.set(state);
            assert_eq!(archive(&app).err().as_deref(), Some(app.lang().t(key)));
        }
        TEXTS.set(Status::Ready);
    }

    /// A size's procurement file names the joints left without filler, as the
    /// standalone one does; a file with none stays as it was.
    #[test]
    fn a_size_procurement_file_names_the_joints_without_a_filler() {
        let mut app = bench_frame();
        let preview =
            bikecraft_core::size_run::run(&json!({"action":"preview","document":app.doc().document}), app.engine.resources()).unwrap();
        let mut result = bikecraft_core::size_run::run(
            &json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]}),
            app.engine.resources(),
        )
        .unwrap();
        app.commit(result["document"].take(), "size_run", "");
        let tubes = |app: &BikeCraftApp| {
            let id = active(&app.doc().document).unwrap()["id"].as_i64().unwrap();
            member_files(app, &app.doc().document, &sheet::Options::for_app(app), id).unwrap().tubes
        };
        let plain = tubes(&app);
        assert!(!plain.contains("\"filler:"), "{plain}");
        let mut doc = app.doc().document.clone();
        let at = if doc.get("frame").is_some() { "/frame/geometry" } else { "/geometry" };
        let geometry = doc.pointer_mut(at).unwrap();
        geometry["joining"] = json!({"default": {"method": "tig", "fillet_radius_mm": 4.0}});
        geometry["member_materials"] = json!({"head_tube": "carbon"});
        app.commit(doc, "joining", "");
        let csv = tubes(&app);
        let rows: Vec<_> = csv.lines().filter(|l| l.starts_with("\"filler:")).collect();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].starts_with("\"filler:top_head+down_head\""), "{rows:?}");
    }

    #[test]
    fn one_blocked_member_does_not_cancel_its_neighbour_or_publish_its_cuts() {
        let mut app = bench_frame();
        let mut p = json!({"action":"preview","document":app.doc().document,"selected":[-2,2],"rules":{"rows":{"-2":{"stack":502.}}}});
        p["expected"] = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap()["expected"].take();
        p["action"] = json!("apply");
        let mut result = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
        app.commit(result["document"].take(), "size_run", "");
        app.doc_mut().sheet.selected_sizes = vec![-2, 2];
        let Export::Encode { job: Job::FamilyArchive { package }, .. } = archive(&app).unwrap() else { panic!("expected archive") };
        let report = family::encode(*package, app.engine.resources()).unwrap().manifest;
        assert!(
            report["skipped"].as_array().unwrap().iter().any(|f| f["member_id"] == -2 && f["withheld"].is_array()),
            "{:?}",
            report["skipped"]
        );
        let files = report["files"].as_array().unwrap();
        let has = |id: i64, suffix: &str| files.iter().any(|f| f["member_id"] == id && f["file"].as_str().unwrap().ends_with(suffix));
        assert!(has(-2, "drawing.pdf"));
        for suffix in ["labels.pdf", "cut-list.csv", "cut-list.pdf", "top-head.pdf", "drilling.csv", "stock.csv", "stock.pdf"] {
            assert!(!has(-2, suffix));
            assert!(has(2, suffix));
        }
        let blocked = bikecraft_core::size_run::activate(&app.doc().document, -2).unwrap();
        app.commit(blocked, "size_run", "");
        for cmd in ["cut_list", "tube_stock"] {
            app.open_command(cmd);
            assert!(officina::export(&mut app, "tube_sheets").is_err());
        }
        app.open_command("export_miter_pack");
        let previous = app.lang().t("miter.pack.exported").to_string();
        app.panel_mut().unwrap().sel.insert("pack_status".into(), previous.clone());
        app.form_action("pack");
        assert!(app.panel().unwrap().error.is_some());
        assert!(officina::pack_progress(&app).is_none());
        app.form_select("paper", "letter".into());
        assert!(!app.form().unwrap().notes.contains(&previous));
    }
}
