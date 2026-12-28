//! Export identities describe the actual, edited member. Never reuse the
//! project's revision (a change to another size would invalidate this one).
use crate::{
    app::BikeCraftApp,
    engine::frame,
    export_job::{self, Export},
    forms::{esporta, member_mass_door, officina, officina_door},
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
    // The CSV's header is read by programs: it keeps main's words.
    let mut header = columns.clone();
    for (at, key) in [(3, "run.seat"), (4, "run.head")] {
        if let Some(word) = officina::recorded_word(lang, key) {
            header[at] = format!("{word} mm");
        }
    }
    let mut csv = String::new();
    bikecraft_core::write_csv_row(&mut csv, header);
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
        let measures = [
            &metrics["stack_mm"],
            &metrics["reach_mm"],
            &frame(&d)["geometry"]["seat_length"],
            &frame(&d)["geometry"]["head_length"],
            &metrics["standover_mm"],
        ];
        for v in measures {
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
        // The printed table takes the language's decimal mark; the CSV keeps the point.
        for (cell, v) in row[1..].iter_mut().zip(measures) {
            if let Some(v) = v.as_f64() {
                *cell = lang.number(v, 1);
            }
        }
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
    let (lang, document) = (app.lang(), app.doc().history.document());
    let (mut table, csv) = family_table(app, document, None);
    if pdf {
        // What the archive says under the same table: why a size has no measures or no cuts.
        let tubes = crate::forms::telaio::tubes_of(document);
        table.notes = frame(document)["size_family"]["members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| {
                let id = m["id"].as_i64()?;
                let cuts = activate(document, id)
                    .map_err(|e| e.message)
                    .and_then(|d| app.engine.query("frame.workshop", json!({"document":d})))
                    .map(|shop| blocked(lang, &tubes, &shop))
                    .map_err(|e| crate::export_job::reason(lang, &e));
                withheld(lang, document, id, cuts.as_ref().map(|cuts| (cuts.as_slice(), None)))
            })
            .collect();
    }
    if pdf { Ok(Export::encode("family.pdf", Job::Table { table })) } else { Ok(Export::ready("family.csv", csv)) }
}

/// What the archive's `message` lines are written from, by key.
fn words(lang: crate::i18n::Lang) -> Value {
    let keys = bikecraft_sheet_pdf::reasons::keys().chain(["core.exportFailed".to_owned()]);
    Value::Object(keys.filter_map(|key| lang.find(&key).map(|word| (key, word.into()))).collect())
}

/// The cuts of a size that are not made, in the words the window shows.
fn blocked(lang: crate::i18n::Lang, tubes: &bikecraft_core::FamilyTubes, shop: &Value) -> Vec<String> {
    shop["cutlist"]["diagnostics"].as_array().into_iter().flatten().map(|d| officina::cut_diagnostic(lang, tubes, d)).collect()
}

/// The line under the table of `family.pdf` for a size that lacks something:
/// its cuts, its DXF, or the whole of it.
fn withheld(lang: crate::i18n::Lang, document: &Value, id: i64, files: Result<(&[String], Option<&String>), &String>) -> Option<(bool, String)> {
    let why = |e: &str| crate::export_job::reason(lang, e);
    let error = match files {
        Ok((blocked, _)) if !blocked.is_empty() => format!("{} · {}", lang.t("run.withheld"), blocked.join(", ")),
        Ok((_, dxf)) => format!("DXF · {}", why(dxf?)),
        Err(e) => format!("{} · {}", lang.t("run.skip"), why(e)),
    };
    let member = frame(document)["size_family"]["members"].as_array()?.iter().find(|r| r["id"] == id)?;
    Some((false, format!("{} · {error}", member["label"].as_str()?)))
}

fn member_files(
    app: &BikeCraftApp,
    document: &Value,
    family: &bikecraft_core::FamilyTubes,
    options: &sheet::Options,
    id: i64,
    recorded_refusal: &mut Option<String>,
) -> Result<family::Files, String> {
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
    let mut page = sheet::render_recorded(&app.engine, &payload, lang, label.clone(), recorded_refusal)?;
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
    let diagnostics = shop["cutlist"]["diagnostics"].as_array().into_iter().flatten();
    let recorded = diagnostics.map(|d| officina::recorded_diagnostic(lang, d)).collect();
    let said = blocked(lang, family, &shop);
    let (templates, template_names) = officina::scene_joints(lang, &scene, &d).into_iter().map(|j| (j.0, j.1)).unzip();
    let mut labels = officina::tube_labels(lang, family, members);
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
        let report = esporta::named_rows(lang, family, document, &json!({"inventory":inventory}));
        esporta::mass_csv(&report, &esporta::catalog_evidence(&scene, lang))
    });
    let text = |key: &str| shop[key].as_str().unwrap_or_default().to_owned();
    let title = |key: &str| format!("{} · {}", text("project"), lang.t(key));
    let causes = member_mass_door::joint_causes(app, &d).ok_or_else(|| waiting(lang))?;
    let joints = officina_door::joint_table(lang, family, &shop, &causes, &hash).ok_or_else(|| waiting(lang))?;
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
                        if id.starts_with("extra:") {
                            officina::joint_name(lang, family, id)
                        } else if lang.has(&key) {
                            lang.t(&key).to_owned()
                        } else {
                            id.to_owned()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" / ");
                vec![
                    crate::workspace::part_label(lang, family, m["id"].as_str().unwrap_or_default()),
                    m["stock"]["code"].as_str().map_or("—", bikecraft_core::parts::label).into(),
                    officina::number(lang, &m["developed_length_mm"]),
                    officina::number(lang, &m["lengths"]["cut_mm"]),
                    ends,
                ]
            })
            .collect(),
        notes: vec![(false, format!("mm · {}", lang.t("run.review")))],
    };
    let (columns, rows) = officina::fixture_rows(lang, family, &shop);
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
        .map(|id| (id.to_owned(), officina::member_label(lang, family, id)))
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
        template_names,
        blocked: recorded,
        blocked_said: said,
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
    // The sizes share the frame's family: its tubes are named from one list.
    let tubes = crate::forms::telaio::tubes_of(document);
    let members = ids
        .iter()
        .map(|&id| {
            let mut recorded = None;
            let files = member_files(app, document, &tubes, &options, id, &mut recorded);
            family::Member { id, files, recorded }
        })
        .collect::<Vec<_>>();
    let paper = match options.paper.as_str() {
        "a3" | "letter" => options.paper,
        _ => "a4".into(),
    };
    let (mut table, csv) = family_table(app, document, Some(ids));
    // What is withheld, in the words the window shows, under the table of `family.pdf`.
    table.notes = members
        .iter()
        .filter_map(|m| withheld(lang, document, m.id, m.files.as_ref().map(|f| (f.blocked_said.as_slice(), f.model.as_ref().err()))))
        .collect();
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
        reasons: words(lang),
    };
    Ok(Export::encode("sizes.zip", Job::FamilyArchive { package: Box::new(package) }))
}

pub fn menu(app: &mut BikeCraftApp, ui: &mut egui::Ui) {
    let lang = app.lang();
    egui::CollapsingHeader::new(lang.t("run.files")).wrap_mode(egui::TextWrapMode::Wrap).show(ui, |ui| {
        // The words for a withheld file come with the deferred texts: ask for them now.
        let waiting = crate::forms::componenti::deferred::status_for(lang) == crate::forms::componenti::deferred::Status::Loading;
        let mut file = None;
        if ui.button(lang.t("run.copy")).clicked() {
            let d = app.doc().history.document();
            file = Some(Ok(Export::ready(format!("{}.json", prefix(d).unwrap()), bikecraft_host::project::save(&single(d)))));
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.t("run.table"));
            for ext in ["CSV", "PDF"] {
                // The PDF says why something is withheld: it waits for those words.
                if ui.add_enabled(ext == "CSV" || !waiting, egui::Button::new(ext)).clicked() {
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
                let tick = ui.checkbox(&mut selected, m["label"].as_str().unwrap());
                if tick.changed() {
                    doc.sheet.export_notes.1.clear();
                    ids.retain(|n| *n != id);
                    if selected {
                        ids.push(id)
                    }
                    // A click focuses nothing: Tab has to go on from the box.
                    if held.is_some() {
                        tick.request_focus();
                    }
                }
            }
        });
        let mut zip = false;
        if !ids.is_empty() {
            let label = format!("{} · ZIP ({})", lang.t("run.files"), ids.len());
            let ready = !waiting && held.is_none();
            let button = ui.add_enabled(ready, egui::Button::new(label)).on_hover_text(lang.t("run.archive"));
            zip = button.clicked();
            member_mass_door::sizes_wait(&mut app.announcements, ui, lang, &button);
        }
        if zip {
            let archive = archive(app);
            if let Ok(Export::Encode { job: Job::FamilyArchive { package }, .. }) = &archive {
                let notes = package.table.notes.iter().map(|note| note.1.clone()).collect();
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

    /// A file of an archive that stores its files as they are.
    fn stored(zip: &[u8], name: &str) -> Vec<u8> {
        let number = |at: usize, len: usize| zip[at..at + len].iter().rev().fold(0, |n, &b| n << 8 | usize::from(b));
        let header = (0..zip.len() - 30)
            .find(|&at| zip[at..].starts_with(b"PK\x03\x04") && zip[at + 30..].starts_with(name.as_bytes()) && number(at + 26, 2) == name.len())
            .unwrap_or_else(|| panic!("no {name}"));
        let data = header + 30 + name.len() + number(header + 28, 2);
        zip[data..data + number(header + 18, 4)].to_vec()
    }

    /// The text of a PDF on one line, as `pdftotext` reads it.
    fn pdf_text(pdf: &[u8]) -> String {
        let path = std::env::temp_dir().join(format!("bikecraft-family-{}.pdf", std::process::id()));
        std::fs::write(&path, pdf).unwrap();
        let out = std::process::Command::new("pdftotext").arg(&path).arg("-").output().expect("this test needs pdftotext");
        std::fs::remove_file(path).unwrap();
        String::from_utf8(out.stdout).unwrap().split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn bench_frame() -> BikeCraftApp {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Default::default(), false);
        app.new_from_starter("metal_endurance_road_m");
        app
    }

    /// The letters recheck 16 asked about, typed as every name a person can give.
    const TYPED: &str = "Łódź ½ ß Æ ø Š 中";

    /// A project whose size, measured tube and added fork are all called `name`.
    fn named_after(name: &str) -> BikeCraftApp {
        let mut app = bench_frame();
        let parts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/parts/v1");
        let mut document = app.doc().document.clone();
        for (slot, file, keys) in [
            ("top_tube", "tube-datasheet.bcpart.json", &["family"][..]),
            ("fork", "fork-measured.bcpart.json", &["name"][..]),
        ] {
            let mut part: Value = serde_json::from_slice(&std::fs::read(parts.join(file)).unwrap()).unwrap();
            for key in keys {
                part["record"][key] = json!(name);
            }
            let user = bikecraft_core::parts::Origin::User;
            document = bikecraft_core::parts::apply(&document, slot, &part, user, &json!({}), app.engine.resources()).unwrap()["document"]
                .take();
        }
        let run = |p: Value| bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
        let preview = run(json!({"action":"preview","document":document}));
        let mut family = run(json!({"action":"apply","document":document,"expected":preview["expected"]}))["document"].take();
        let frame = if family.get("frame").is_some() { &mut family["frame"] } else { &mut family };
        let active = frame["size_family"]["active"].clone();
        for member in frame["size_family"]["members"].as_array_mut().unwrap() {
            if member["id"] == active {
                member["label"] = json!(name);
            }
        }
        app.commit(family, "size_run", "");
        app.doc_mut().sheet.selected_sizes = vec![active.as_i64().unwrap()];
        app
    }

    /// The three ZIP archives and the loose files, each with what it holds.
    fn written(app: &mut BikeCraftApp) -> Vec<(&'static str, Result<Vec<u8>, String>)> {
        let bytes = |out: Result<Export, String>| out.and_then(Export::into_bytes).map(|(_, bytes)| bytes);
        let named = |out: Result<Export, String>| out.and_then(Export::into_bytes).map(|(name, _)| name.into_bytes());
        let mut out = vec![
            ("family.csv", bytes(table(app, false))),
            ("family.pdf", bytes(table(app, true))),
            ("sizes.zip", bytes(archive(app))),
        ];
        let recovery = Job::FamilyRecovery { document: app.doc().document.clone(), limit: bikecraft_host::project::MAX_PROJECT_BYTES };
        out.push(("family.zip", bytes(Ok(Export::encode("family.zip", recovery)))));
        app.open_command("export_svg");
        for (writer, key) in [
            ("sheets.zip", "download_zip"),
            ("sheet svg", "download_svg"),
            ("sheet pdf", "download_pdf"),
            ("mass csv", "download_bom"),
            ("tube csv", "download_tubes"),
        ] {
            out.push((writer, bytes(esporta::export(app, key))));
        }
        out.push(("sheet file name", named(esporta::export(app, "download_pdf"))));
        app.open_command("cut_list");
        for (writer, view, key) in [
            ("cut list csv", "cutlist", "download"),
            ("stock csv", "stock", "download"),
            ("stock pdf", "stock", "print"),
            ("fixture csv", "fixture", "download"),
            ("tube labels", "cutlist", "labels"),
        ] {
            app.form_select("view", view.into());
            let file = crate::forms::officina::export_bytes(app, key);
            out.push((writer, file.map(|f| f.map_or_else(Vec::new, |f| f.1))));
        }
        out
    }

    /// Recheck 16, not reached: each writer either holds the whole name or, for a
    /// PDF whose face lacks a letter, says which one. None stops or prints "?".
    #[test]
    fn typed_names_keep_their_letters_in_every_file() {
        // These print the size's name (and the ZIPs the parts' names, as text).
        let whole =
            ["family.csv", "sizes.zip", "family.zip", "sheet svg", "cut list csv", "stock csv", "fixture csv"];
        // The PDFs that print it: their letters are compressed, so what shows
        // is that the face has every one of them, or that it says it has not.
        let pdf = ["family.pdf", "sheets.zip", "sheet pdf", "sheet file name", "stock pdf", "tube labels"];
        for name in [TYPED, TYPED.strip_suffix(" 中").unwrap()] {
            let mut app = named_after(name);
            let lacks = name == TYPED;
            for (writer, file) in written(&mut app) {
                let at = format!("{name}: {writer}");
                if lacks && pdf.contains(&writer) {
                    let said = file.expect_err(&at);
                    assert!(said.contains("U+4E2D"), "{at}: {said}");
                    continue;
                }
                let bytes = file.unwrap_or_else(|said| panic!("{at}: {said}"));
                let text = String::from_utf8_lossy(&bytes);
                if whole.contains(&writer) || writer == "sheets.zip" {
                    assert!(text.contains(name), "{at}");
                }
                assert!(!text.contains("?ód") && !text.contains("?odz"), "{at}");
                // A PDF of the sizes that the face cannot print is listed as left out.
                if writer == "sizes.zip" {
                    assert_eq!(text.contains("U+4E2D"), lacks, "{at}");
                }
                // The added fork and the measured tube stay whole where a part is written.
                if writer == "family.zip" {
                    assert!(text.matches(name).count() >= 3, "{at}");
                }
            }
        }
    }

    /// A vent and a cable guide have no name of their own, only an id of plain
    /// letters: these are refused, and nothing stops.
    #[test]
    fn a_vent_or_guide_takes_no_typed_name() {
        let app = bench_frame();
        for fitting in ["vent", "cable"] {
            let mut document = app.doc().document.clone();
            document["cables"] = json!({"guides":[{"id":TYPED,"tube":"top_tube","kind":"port","fitting":fitting,"length_mm":2,
                "width_mm":2,"channels":1,"stand_off_mm":0,
                "placement":{"reference":"start","offset_mm":100,"around":"angle","angle_deg":0}}],"routes":[]});
            assert!(app.engine.normalize(&document).is_err(), "{fitting}");
        }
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

    /// R13-05: the comparison sheet writes the language's mark, the CSV keeps the point.
    #[test]
    fn the_comparison_sheet_takes_the_languages_decimal_mark() {
        use crate::i18n::Lang;
        for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
            let mut app = bench_frame();
            app.settings.lang = lang;
            let run = |p: Value| bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
            let preview = run(json!({"action":"preview","document":app.doc().document}));
            let mut result = run(json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]}));
            app.commit(result["document"].take(), "size_run", "");
            let (table, csv) = family_table(&app, app.doc().history.document(), None);
            let printed: Vec<&String> = table.rows.iter().flat_map(|row| &row[1..6]).collect();
            let mark = if lang == Lang::En { '.' } else { ',' };
            let other = if lang == Lang::En { ',' } else { '.' };
            assert!(printed.iter().any(|cell| cell.contains(mark)), "{}: {printed:?}", lang.code());
            assert!(!printed.iter().any(|cell| cell.contains(other)), "{}: {printed:?}", lang.code());
            assert!(csv.lines().skip(1).all(|line| line.split(',').nth(1).is_some_and(|cell| cell.contains('.'))), "{}: {csv}", lang.code());
        }
    }

    /// S4: the files that say why something is withheld wait for those words;
    /// if they never come, they export with the general sentence.
    #[test]
    fn the_size_files_that_give_reasons_wait_for_their_words() {
        use crate::forms::componenti::deferred::{Status, TEXTS};
        use egui_kittest::kittest::{NodeT as _, Queryable as _};
        let mut app = bench_frame();
        let run = |p: Value| bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
        let preview = run(json!({"action":"preview","document":app.doc().document}));
        let mut result = run(json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]}));
        app.commit(result["document"].take(), "size_run", "");
        app.doc_mut().sheet.selected_sizes = vec![0];
        let (title, zip) = (app.lang().t("run.files"), format!("{} · ZIP (1)", app.lang().t("run.files")));
        let mut fonts = false;
        let mut h = egui_kittest::Harness::new_ui_state(
            move |ui, app: &mut BikeCraftApp| {
                // The first frame only gives this window the app's fonts.
                if std::mem::replace(&mut fonts, true) {
                    menu(app, ui);
                } else {
                    BikeCraftApp::new(ui.ctx(), Default::default(), false);
                }
            },
            app,
        );
        h.run();
        h.get_by_label(title).click();
        h.run();
        for (status, waits) in [(Status::Loading, true), (Status::Ready, false), (Status::Failed, false)] {
            TEXTS.set(status);
            h.run_steps(2);
            let disabled = |label: &str| h.get_by_label(label).accesskit_node().is_disabled();
            // The archive holds tube weights too: it also waits after a failure, with Retry.
            assert_eq!([disabled("PDF"), disabled(&zip), disabled("CSV")], [waits, status != Status::Ready, false]);
        }
        TEXTS.set(Status::Ready);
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

    /// R14-07: `family.pdf` says why something of a size is withheld.
    #[test]
    fn the_family_sheet_of_an_archive_prints_every_withheld_reason() {
        use crate::i18n::Lang;
        for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
            let mut app = bench_frame();
            app.settings.lang = lang;
            let run = |p: Value| bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
            let preview = run(json!({"action":"preview","document":app.doc().document}));
            let mut result = run(json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]}));
            app.commit(result["document"].take(), "size_run", "");
            let mut p = json!({"action":"preview","document":app.doc().document,"selected":[-2,2],"rules":{"rows":{"-2":{"stack":502.}}}});
            p["expected"] = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap()["expected"].take();
            p["action"] = json!("apply");
            let mut result = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
            app.commit(result["document"].take(), "size_run", "");
            app.doc_mut().sheet.selected_sizes = vec![-2, 2];
            let Export::Encode { job: Job::FamilyArchive { package }, .. } = archive(&app).unwrap() else { panic!("expected archive") };
            let blocked = &package.members[0].files.as_ref().unwrap().blocked;
            assert!(!blocked.is_empty());
            assert!(package.table.notes.iter().any(|note| blocked.iter().all(|why| note.1.contains(why))), "{:?}", package.table.notes);
        }
    }

    /// R13: the stand-alone `family.pdf` says what the archive's says: why a
    /// size has no measures, and why its cuts are withheld.
    #[test]
    fn the_stand_alone_family_sheet_prints_every_withheld_reason() {
        use crate::i18n::Lang;
        for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
            let mut app = bench_frame();
            app.settings.lang = lang;
            let run = |p: Value| bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
            let preview = run(json!({"action":"preview","document":app.doc().document}));
            let mut result = run(json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]}));
            app.commit(result["document"].take(), "size_run", "");
            let mut p = json!({"action":"preview","document":app.doc().document,"selected":[-2,2],"rules":{"rows":{"-2":{"stack":502.}}}});
            p["expected"] = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap()["expected"].take();
            p["action"] = json!("apply");
            let mut result = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
            app.commit(result["document"].take(), "size_run", "");
            app.doc_mut().sheet.selected_sizes = vec![-2, 2];
            let Export::Encode { job: Job::FamilyArchive { package }, .. } = archive(&app).unwrap() else { panic!("expected archive") };
            let Export::Encode { job: Job::Table { table: alone }, .. } = table(&app, true).unwrap() else { panic!("expected a sheet") };
            assert!(!package.table.notes.is_empty());
            for note in package.table.notes.iter().filter(|note| !note.1.contains(" · DXF · ")) {
                assert!(alone.notes.contains(note), "{}: {:?} not in {:?}", lang.code(), note, alone.notes);
            }
            // A size that cannot be solved says why, on a line of its own.
            let mut document = app.doc().document.clone();
            let frame = if document.get("frame").is_some() { &mut document["frame"] } else { &mut document };
            let member = frame["size_family"]["members"].as_array_mut().unwrap().iter_mut().find(|m| m["id"] == 2).unwrap();
            let d = &mut member["document"];
            let geometry = if d.get("frame").is_some() { &mut d["frame"]["geometry"] } else { &mut d["geometry"] };
            geometry["head_angle"] = json!(5.);
            let label = member["label"].as_str().unwrap().to_owned();
            app.commit(document, "size_run", "");
            let Export::Encode { job: Job::Table { table: alone }, .. } = table(&app, true).unwrap() else { panic!("expected a sheet") };
            let row = alone.rows.iter().find(|r| r[0] == label).unwrap();
            assert_eq!(row[7], lang.t("run.failed"), "the size is meant to be unsolvable");
            assert!(alone.notes.iter().any(|note| note.1.starts_with(&format!("{label} · "))), "{}: {:?}", lang.code(), alone.notes);
        }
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
            let family = crate::forms::telaio::tubes_of(&app.doc().document);
            member_files(app, &app.doc().document, &family, &sheet::Options::for_app(app), id, &mut None).unwrap().tubes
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

    /// M6: `reason` in the manifest is a machine value, the same in every
    /// language where main's was; `message` says it for people.
    #[test]
    fn the_manifest_keeps_its_reason_and_says_it_in_a_message() {
        let mut app = bench_frame();
        let mut p = json!({"action":"preview","document":app.doc().document,"selected":[-2,2],"rules":{"rows":{"-2":{"stack":502.}}}});
        p["expected"] = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap()["expected"].take();
        p["action"] = json!("apply");
        let mut result = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
        app.commit(result["document"].take(), "size_run", "");
        app.doc_mut().sheet.selected_sizes = vec![-2, 2];
        let skipped = |app: &mut BikeCraftApp, lang: crate::i18n::Lang| {
            app.settings.lang = lang;
            let Export::Encode { job: Job::FamilyArchive { mut package }, .. } = archive(app).unwrap() else { panic!("expected archive") };
            // A writer's refusal, the same for every language of the archive.
            let size = package.members.iter_mut().find(|m| m.id == 2).unwrap();
            size.files = Err("Tube stock is too short for the curved cut".into());
            let report = family::encode(*package, app.engine.resources()).unwrap().manifest;
            report["skipped"].as_array().unwrap().iter().find(|f| f["member_id"] == 2).unwrap().clone()
        };
        let (en, de) = (skipped(&mut app, crate::i18n::Lang::En), skipped(&mut app, crate::i18n::Lang::De));
        assert_eq!(en["reason"], "Tube stock is too short for the curved cut");
        assert_eq!(de["reason"], en["reason"]);
        assert!(de["message"].is_string() && de["message"] != en["message"], "{de} {en}");
    }

    fn add_a_size(app: &mut BikeCraftApp, id: i64) {
        let mut p = json!({"action":"preview","document":app.doc().document,"selected":[id]});
        p["expected"] = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap()["expected"].take();
        p["action"] = json!("apply");
        let mut result = bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
        app.commit(result["document"].take(), "size_run", "");
    }

    /// Long-named ports all on one spot: no number can be nearer its own hole.
    fn crowded_tube() -> BikeCraftApp {
        let mut app = bench_frame();
        let guides: Vec<Value> = (0..24)
            .map(|i| {
                json!({"id":char::from(b'a' + i).to_string().repeat(32),"kind":"port","tube":"head_tube","length_mm":20,"width_mm":8,
                    "channels":1,"stand_off_mm":0,"placement":{"reference":"start","offset_mm":60,"around":"angle","angle_deg":90}})
            })
            .collect();
        let fitted = app.engine.operation("assembly.cables", json!({"document":app.doc().document,"changes":{"guides":guides,"routes":[]}})).unwrap();
        app.commit(fitted, "size_run", "");
        app
    }

    /// M8: a size the paper cannot hold keeps main's sentence in `reason`;
    /// `message` and the summary carry the one that names the sheet.
    #[test]
    fn a_size_the_paper_cannot_hold_keeps_main_s_sentence_in_reason() {
        use crate::i18n::Lang;
        // Main's words (crates/bikecraft-presentation/src/sheet.rs at ead72849).
        const MAIN: [(Lang, &str, &str, &str); 6] = [
            (Lang::It, "Il disegno richiede ", ". Il foglio offre ", ". Scegli un foglio più grande o riduci la scala."),
            (Lang::En, "The drawing needs ", ". The sheet offers ", ". Choose a larger sheet or reduce the scale."),
            (Lang::De, "Die Zeichnung benötigt ", ". Das Blatt bietet ", ". Wähle ein größeres Blatt oder verringere den Maßstab."),
            (Lang::Es, "El dibujo necesita ", ". La hoja ofrece ", ". Elegir una hoja mayor o reducir la escala."),
            (Lang::Fr, "Le dessin nécessite ", ". La feuille offre ", ". Choisir une feuille plus grande ou réduire l’échelle."),
            (Lang::Pt, "O desenho necessita de ", ". A folha disponibiliza ", ". Escolher uma folha maior ou reduzir a escala."),
        ];
        let mut app = bench_frame();
        add_a_size(&mut app, -2);
        app.doc_mut().sheet.selected_sizes = vec![-2];
        let options = sheet::Options { orientation: "portrait".into(), scale: Some(2), ..sheet::Options::for_app(&app) };
        sheet::keep_options(app.doc(), options);
        for (lang, head, middle, tail) in MAIN {
            app.settings.lang = lang;
            let Export::Encode { job: Job::FamilyArchive { package }, .. } = archive(&app).unwrap() else { panic!("expected archive") };
            let written = family::encode(*package, app.engine.resources()).unwrap();
            let skipped = written.manifest["skipped"].as_array().unwrap();
            let entry = skipped.iter().find(|f| f["member_id"] == -2).unwrap();
            let [reason, message] = ["reason", "message"].map(|key| entry[key].as_str().unwrap_or_else(|| panic!("{key}: {entry}")));
            let sizes = reason.strip_prefix(head).and_then(|r| r.strip_suffix(tail)).and_then(|r| r.split_once(middle));
            let (required, available) = sizes.unwrap_or_else(|| panic!("{}: {reason}", lang.code()));
            // Main wrote a point in Italian too; the other four a comma.
            let mark = if matches!(lang, Lang::It | Lang::En) { '.' } else { ',' };
            for size in [required, available] {
                let numbers = size.strip_suffix(" mm").and_then(|s| s.split_once(" × "));
                assert!(numbers.is_some_and(|(w, h)| w.contains(mark) && h.contains(mark)), "{}: {reason}", lang.code());
            }
            assert!(message != reason && message.contains("A4 "), "{}: {message}", lang.code());
            let text = pdf_text(&stored(&written.bytes, "family.pdf"));
            let shown: String = message.chars().take(30).collect();
            assert!(text.contains(&shown) && text.contains("A4 ") && !text.contains(middle.trim_start_matches(". ")), "{}: {text}", lang.code());
        }
    }

    /// M3: a size's template refused for its captions keeps one `reason` in every
    /// language, with the sentence in `message`.
    #[test]
    fn a_refused_template_in_the_archive_keeps_a_stable_reason() {
        let mut app = crowded_tube();
        add_a_size(&mut app, 2);
        // So many ports need a larger sheet for the drawing itself.
        app.open_command("paper");
        let panel = app.panel_mut().unwrap();
        for (key, value) in [("paper", "a3"), ("orientation", "portrait")] {
            let at = panel.draft_keys.iter().position(|k| k == key).unwrap();
            panel.draft[at] = value.into();
        }
        assert!(app.apply_panel(), "{:?}", app.panel().and_then(|p| p.error.clone()));
        app.doc_mut().sheet.selected_sizes = vec![frame(&app.doc().document)["size_family"]["active"].as_i64().unwrap()];
        let refused = |app: &mut BikeCraftApp, lang: crate::i18n::Lang| {
            app.settings.lang = lang;
            let Export::Encode { job: Job::FamilyArchive { package }, .. } = archive(app).unwrap() else { panic!("expected archive") };
            let written = family::encode(*package, app.engine.resources()).unwrap();
            let report = written.manifest;
            let entry = report["skipped"].as_array().unwrap().iter().find(|f| f["joint"] == "drill:head_tube").cloned();
            let entry = entry.unwrap_or_else(|| panic!("{report}"));
            // The summary's own note: the template left out, and why.
            let text = pdf_text(&stored(&written.bytes, "family.pdf"));
            let name = match lang {
                crate::i18n::Lang::De => "Steuerrohr",
                _ => "Head tube",
            };
            let why: String = entry["message"].as_str().unwrap().split_whitespace().collect::<Vec<_>>().join(" ");
            let start: String = why.chars().take(30).collect();
            let note = text.split(&start).next().unwrap();
            assert!(text.contains(&start) && note.rsplit(" · ").nth(1).is_some_and(|named| named.contains(name)), "{name} / {start}: {text}");
            entry
        };
        let (en, de) = (refused(&mut app, crate::i18n::Lang::En), refused(&mut app, crate::i18n::Lang::De));
        assert_eq!(en["reason"], "caption_room", "{en}");
        assert_eq!(de["reason"], en["reason"]);
        assert!(en["file"].as_str().unwrap().ends_with(".pdf") && de["message"] != en["message"], "{de} {en}");
    }

    /// S1: the files a program reads keep main's words.
    #[test]
    fn the_size_files_keep_the_words_a_program_reads() {
        use crate::i18n::Lang;
        let mut app = bench_frame();
        add_a_size(&mut app, -2);
        app.settings.lang = Lang::It;
        let (table, csv) = family_table(&app, &app.doc().document.clone(), None);
        assert!(csv.lines().next().unwrap().contains("Sterzo mm") && !csv.contains("Tubo sterzo"), "{csv}");
        assert_eq!(table.columns[4], "Tubo sterzo mm");
        let clash = |a: &str, b: &str| officina::recorded_diagnostic(Lang::Pt, &json!({"code":"tube_intersection","member":a,"other":b}));
        let said = clash("chain_drive", "steering_column");
        assert!(said.contains("Escora inferior do lado da transmissão") && said.contains("Coluna de direção"), "{said}");
        assert!(clash("seat_left", "stoker-seat").contains("stoker-seat"));
    }

    /// M8: main had no word for these three added tubes, so `reason` keeps their
    /// ids as the report sends them; `message` says the name the person typed.
    #[test]
    fn an_added_tube_main_had_no_word_for_stays_its_id_in_reason() {
        use crate::i18n::Lang;
        const NAMES: [&str; 3] = ["stoker-seat", "longherone-left", "longherone-drive"];
        let mut app = bench_frame();
        let mut document = app.doc().document.clone();
        // Three crossing tubes: each one clashes with another.
        let tubes: Vec<Value> = NAMES
            .iter()
            .zip([(0.2, 0.8), (0.8, 0.2), (0.5, 0.5)])
            .map(|(id, (a, b))| {
                json!({"id":id,"start":{"tube":"seat_tube","fraction":a},"end":{"tube":"down_tube","fraction":b},
                    "diameter_mm":25.0,"wall_mm":1.0})
            })
            .collect();
        document["geometry"]["topology"] = json!({"extra_tubes":tubes});
        app.commit(document, "size_run", "");
        add_a_size(&mut app, -2);
        app.doc_mut().sheet.selected_sizes = vec![-2];
        for (lang, main) in [
            (Lang::It, "Possibile interferenza tra tubi"),
            (Lang::En, "Possible tube intersection"),
            (Lang::De, "Mögliche Rohrüberschneidung"),
            (Lang::Es, "Posible cruce de tubos"),
            (Lang::Fr, "Intersection possible de tubes"),
            (Lang::Pt, "Possível interseção de tubos"),
        ] {
            app.settings.lang = lang;
            let Export::Encode { job: Job::FamilyArchive { package }, .. } = archive(&app).unwrap() else { panic!("expected archive") };
            let report = family::encode(*package, app.engine.resources()).unwrap().manifest;
            let skipped = report["skipped"].as_array().unwrap().iter().find(|f| !f["withheld"].is_null()).unwrap_or_else(|| panic!("{report}"));
            let (reason, message) = (skipped["reason"].as_str().unwrap(), skipped["message"].as_str().unwrap());
            for name in NAMES {
                assert!(reason.contains(&format!("extra_tube_{name}")), "{name}: {reason}");
                assert!(message.contains(name), "{name}: {message}");
            }
            assert!(message.contains(&format!("{main} · ")) && !message.contains("extra_tube_"), "{message}");
            // main's sentence with the ids as sent, and nothing else in their place.
            let mut said = 0;
            for part in reason.split(", ").filter(|p| p.starts_with(main)) {
                let pair = part.strip_prefix(&format!("{main} · ")).unwrap_or_else(|| panic!("{part}"));
                for id in pair.split(" / ").filter(|id| NAMES.iter().any(|n| id.contains(n))) {
                    assert!(NAMES.iter().any(|n| id == format!("extra_tube_{n}")), "{part}");
                    said += 1;
                }
            }
            assert!(said >= 3, "{reason}");
        }
    }

    /// S8: an added tube's end is named, never its id.
    #[test]
    fn an_added_tube_s_end_is_named_on_its_label() {
        let tubes = bikecraft_core::FamilyTubes::of(&json!({"topology":{"extra_tubes":[{"id":"aggiuntivo-1"}]}}), &Value::Null);
        let members = json!([{"id":"extra_tube_aggiuntivo-1","developed_length_mm":100,"cuts":[{"joint":"extra:aggiuntivo-1:start"}]}]);
        for lang in crate::i18n::Lang::ALL {
            let labels = officina::tube_labels(lang, &tubes, &members);
            assert!(!labels[0][1].contains("extra:") && !labels[0][1].is_empty(), "{labels:?}");
        }
    }

    /// S6, F-R19-04: a refused template is worded as an error, and in the
    /// window's language after that changes.
    #[test]
    fn a_refused_template_is_an_error_that_follows_the_language() {
        use crate::i18n::Lang;
        let mut app = crowded_tube();
        app.settings.lang = Lang::En;
        app.open_command("miters");
        app.form_select("joint", "drill:head_tube".into());
        app.form_action("compute");
        let error = |app: &BikeCraftApp| app.form().and_then(|f| f.field("compute")?.error.clone()).expect("a refusal");
        let en = error(&app);
        app.settings.lang = Lang::De;
        let de = error(&app);
        assert!(en != de && de.contains("Rohr"), "{en} / {de}");
    }
}
