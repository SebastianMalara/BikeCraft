//! A single ZIP with independent outputs for each solved member. Render and
//! write one file at a time, keeping failures in the index next to its size.
use super::{batch::Archive, table::Table, Sheet};
use bikecraft_core::{json::revision, size_run};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
};
use zip::{write::SimpleFileOptions, ZipWriter};

#[derive(Serialize, Deserialize)]
pub struct Member {
    pub id: i64,
    pub files: Result<Files, String>,
    /// What `manifest.json` records as `reason` when `files` failed and that is
    /// not the failure's own sentence, which then is its `message`.
    #[serde(default)]
    pub recorded: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Files {
    pub drawing: super::batch::Entry,
    pub model: Result<String, String>,
    pub tubes: String,
    pub inventory: Option<String>,
    pub joints: Table,
    pub fixture_sheet: Table,
    pub cut_sheet: Table,
    pub fixture: String,
    pub inspection: Table,
    pub stock: Value,
    pub names: BTreeMap<String, String>,
    pub project: String,
    pub drilling: String,
    pub cuts: String,
    pub labels: Vec<[String; 4]>,
    pub templates: Vec<String>,
    /// The joints' names as the window shows them, in the same order.
    #[serde(default)]
    pub template_names: Vec<String>,
    /// Why the cuts are withheld, as `manifest.json` records it.
    pub blocked: Vec<String>,
    /// The same in the names the window shows.
    #[serde(default)]
    pub blocked_said: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Package {
    pub document: Value,
    pub members: Vec<Member>,
    pub lang: String,
    pub seam: String,
    pub paper: String,
    pub table: Table,
    pub csv: String,
    pub plan_columns: Vec<String>,
    pub plan_title: String,
    pub kerf_label: String,
    /// The words for [`super::reasons::say`], by key: the `message` beside each
    /// `reason` of `manifest.json`.
    #[serde(default)]
    pub reasons: Value,
}

struct Index {
    zip: ZipWriter<Cursor<Vec<u8>>>,
    files: Vec<Value>,
    skipped: Vec<Value>,
}

impl Index {
    fn new() -> Self {
        Self {
            zip: ZipWriter::new(Cursor::new(Vec::new())),
            files: vec![],
            skipped: vec![],
        }
    }

    fn write(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        self.zip
            .start_file(name, options)
            .map_err(|e| e.to_string())?;
        self.zip.write_all(bytes).map_err(|e| e.to_string())?;
        Ok(())
    }
    fn add(
        &mut self,
        member: &Value,
        name: &str,
        result: Result<Vec<u8>, String>,
    ) -> Result<(), String> {
        let mut entry = member.clone();
        entry["file"] = json!(name);
        match result {
            Ok(bytes) if !bytes.is_empty() => {
                self.write(name, &bytes)?;
                self.files.push(entry);
            }
            result => {
                entry["reason"] = json!(result.err().unwrap_or_else(|| "No data".into()));
                self.skipped.push(entry);
            }
        }
        Ok(())
    }
}

/// Preserve the complete rules and member metadata, replacing embedded
/// documents with paths. The active size lives inline, including any edits.
pub fn recovery(mut document: Value, limit: usize) -> Result<Vec<u8>, String> {
    let frame = if document.get("frame").is_some() {
        &mut document["frame"]
    } else {
        &mut document
    };
    let mut family = frame
        .as_object_mut()
        .and_then(|f| f.remove("size_family"))
        .ok_or("Missing size family")?;
    let active = family["active"].as_i64().ok_or("Missing active size")?;
    let mut index = Index::new();
    for member in family["members"].as_array_mut().ok_or("Missing sizes")? {
        let id = member["id"].as_i64().ok_or("Missing size ID")?;
        let project = if id == active {
            &document
        } else {
            &member["document"]
        };
        let bytes = bikecraft_core::json::canonical(project);
        if !project.is_object() || bytes.len() > limit {
            return Err(format!("{}: project too large or missing", member["label"]));
        }
        let name = format!("size_{id}.json");
        index.write(&name, bytes.as_bytes())?;
        member.as_object_mut().unwrap().remove("document");
        member["file"] = json!(name);
    }
    index.write(
        "manifest.json",
        bikecraft_core::json::pretty(&family).as_bytes(),
    )?;
    Ok(index.zip.finish().map_err(|e| e.to_string())?.into_inner())
}

fn table(t: &Table) -> Result<Vec<u8>, String> {
    super::encode(&super::table::pages(t)?)
}

pub fn encode(package: Package, res: &bikecraft_core::Resources) -> Result<Archive, String> {
    let Package {
        document,
        members,
        lang,
        seam,
        paper,
        table: mut summary,
        csv,
        plan_columns,
        plan_title,
        kerf_label,
        reasons,
    } = package;
    let mut index = Index::new();
    let family = json!({"status":"review","revision":revision(&document)});
    index.add(&family, "family.csv", Ok(csv.into_bytes()))?;
    let count = members.len();
    let mut total = 0;
    let mut omitted = Vec::new();
    let tube_names: std::collections::BTreeMap<String, String> =
        members.iter().filter_map(|m| m.files.as_ref().ok()).flat_map(|files| files.names.clone()).collect();
    for (i, Member { id, files, recorded }) in members.into_iter().enumerate() {
        let doc = size_run::activate(&document, id).map_err(|e| e.message)?;
        let hash = revision(&size_run::single(&doc));
        let size = &size_run::active(&doc).unwrap()["label"];
        let mut identity = json!({"member_id":id,"size":size,"revision":hash,"status":"review"});
        let files = match files {
            Ok(files) => files,
            Err(e) => {
                if let Some(recorded) = recorded {
                    identity["reason"] = json!(recorded);
                    identity["message"] = json!(e);
                } else {
                    identity["reason"] = json!(e);
                }
                index.skipped.push(identity);
                continue;
            }
        };
        let super::batch::Entry { svg, sheet, label } = files.drawing;
        total += svg.len() + files.model.as_ref().map_or(0, String::len);
        if total > super::MAX_EXPORT_INPUT_BYTES {
            return Err("Size run exceeds the export limit. Select fewer sizes.".into());
        }
        if sheet["revision"] != hash || sheet["member_id"] != id || sheet["size"] != *size {
            return Err("The member changed. Export the selection again.".into());
        }
        let stem = format!(
            "{:02}-{}-r{}",
            i + 1,
            super::batch::slug(label.trim_end_matches(&format!("_r{}", &hash[..12]))),
            &hash[..12]
        );
        let name = |suffix: &str| format!("{stem}_{suffix}");
        if !files.blocked.is_empty() {
            identity["status"] = json!("cutting_withheld");
        }
        let mut drawing = identity.clone();
        drawing["sheet"] = sheet;
        let view = drawing["sheet"]["view"].as_str().unwrap_or_default();
        let page_mm = serde_json::from_value(drawing["sheet"]["page_mm"].clone())
            .map_err(|e| e.to_string())?;
        index.add(
            &drawing,
            &name("drawing.pdf"),
            super::encode(&[Sheet { svg, page_mm }]),
        )?;
        index.add(
            &identity,
            &name("model.dxf"),
            files
                .model
                .and_then(|svg| super::dxf::encode(&svg, view, &hash).map(String::into_bytes)),
        )?;
        index.add(
            &identity,
            &name("tube-bom.csv"),
            Ok(files.tubes.into_bytes()),
        )?;
        if let Some(csv) = files.inventory {
            index.add(&identity, &name("component-bom.csv"), Ok(csv.into_bytes()))?;
        }
        index.add(
            &identity,
            &name("fixture.csv"),
            Ok(files.fixture.into_bytes()),
        )?;
        index.add(&identity, &name("fixture.pdf"), table(&files.fixture_sheet))?;
        index.add(&identity, &name("joints.pdf"), table(&files.joints))?;
        index.add(&identity, &name("inspection.pdf"), table(&files.inspection))?;
        if !files.blocked.is_empty() {
            identity["withheld"] = json!(["cut-list", "drilling", "templates", "labels", "stock"]);
            identity["reason"] = json!(files.blocked.join(", "));
            identity["message"] = json!(files.blocked_said.join(", "));
            index.skipped.push(identity);
            continue;
        }
        index.add(&identity, &name("cut-list.pdf"), table(&files.cut_sheet))?;
        index.add(
            &identity,
            &name("cut-list.csv"),
            Ok(files.cuts.into_bytes()),
        )?;
        index.add(
            &identity,
            &name("drilling.csv"),
            Ok(files.drilling.into_bytes()),
        )?;
        let stock = bikecraft_stock::plan(&files.project, &files.stock, &Value::Null);
        let printed = stock.as_ref().map_err(Clone::clone).and_then(|(plan, _)| {
            let number = |v: &Value| {
                let text = format!("{:.2}", v.as_f64().unwrap_or_default());
                if lang == "en" {
                    text
                } else {
                    text.replace('.', ",")
                }
            };
            let label = |id: &str| files.names.get(id).cloned().unwrap_or_else(|| id.into());
            let rows = super::workshop::plan_rows(plan, number, label, label);
            super::encode(&super::workshop::cut_plan_sheets(
                &format!("{} · {plan_title}", files.project),
                &format!("{kerf_label} {} mm", number(&plan["kerf_mm"])),
                &plan_columns,
                &rows,
            ))
        });
        index.add(&identity, &name("stock.pdf"), printed)?;
        index.add(
            &identity,
            &name("stock.csv"),
            stock.map(|s| s.1.into_bytes()),
        )?;
        if !files.labels.is_empty() {
            let sheets = super::workshop::label_sheets(&paper, &seam, &files.labels);
            index.add(&identity, &name("labels.pdf"), super::encode(&sheets))?;
        }
        for (n, joint) in files.templates.iter().enumerate() {
            let path = name(&format!("{:02}-{}.pdf", n + 1, super::batch::slug(joint)));
            identity["joint"] = json!(joint);
            let template = size_run::template(&doc, &hash, joint, &lang, &paper, res);
            let said = template.as_ref().err().map(|e| e.message.clone());
            // A caption refusal records its stable value, and says why beside it.
            let subcode = template.as_ref().err().and_then(|e| e.subcode());
            match subcode {
                Some(rule) => {
                    let mut entry = identity.clone();
                    entry["file"] = json!(path);
                    entry["reason"] = json!(rule);
                    entry["message"] = json!(said);
                    index.skipped.push(entry);
                }
                None => index.add(&identity, &path, template.map_err(|e| e.message))?,
            }
            if index.skipped.last().is_some_and(|e| e["file"] == path.as_str()) {
                let named = files.template_names.get(n).unwrap_or(joint);
                let why = said.filter(|_| subcode.is_some());
                let size = size.as_str().unwrap_or_default();
                omitted.push((size.to_owned(), named.clone(), why));
            }
        }
    }
    let word = |key: &str| reasons[key].as_str().map(str::to_owned);
    // The summary names every template left out, so it is written last.
    for (size, joint, why) in omitted {
        let why = why.or_else(|| word("core.exportFailed")).unwrap_or_default();
        summary.notes.push((false, format!("{size} · {joint} · {why}")));
    }
    index.add(&family, "family.pdf", table(&summary))?;
    let member = |id: &str| tube_names.get(id).cloned().unwrap_or_else(|| id.into());
    for entry in &mut index.skipped {
        if entry["message"].is_null() {
            let said = entry["reason"].as_str().and_then(|why| super::reasons::say(why, &word, &member));
            if let Some(said) = said.or_else(|| word("core.exportFailed")) {
                entry["message"] = said.into();
            }
        }
    }
    let manifest =
        json!({"version":2,"selected":count,"files":index.files,"skipped":index.skipped});
    index.write(
        "manifest.json",
        &serde_json::to_vec_pretty(&manifest).unwrap(),
    )?;
    Ok(Archive {
        bytes: index.zip.finish().map_err(|e| e.to_string())?.into_inner(),
        manifest,
    })
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    #[test]
    fn recovery_keeps_the_active_assembly_and_rules_without_nested_families() {
        let base = json!({"geometry":{"name":"M"}});
        let doc = json!({"assembly_version":1,"frame":{"geometry":{"name":"Hand edit"},
            "size_family":{"version":1,"base":0,"active":1,"rules":{"base":"M"},
                "members":[{"id":0,"label":"M","document":base},{"id":1,"label":"../L"}]}}});
        assert!(recovery(doc.clone(), 10).is_err());
        let bytes = recovery(doc.clone(), 512_000).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert_eq!(zip.len(), 3);
        let mut read =
            |file: &str| serde_json::from_reader::<_, Value>(zip.by_name(file).unwrap()).unwrap();
        let manifest = read("manifest.json");
        assert_eq!(manifest["rules"]["base"], "M");
        assert_eq!(manifest["active"], 1);
        for (i, expected) in [base, size_run::single(&doc)].iter().enumerate() {
            let member = &manifest["members"][i];
            assert!(member.get("document").is_none());
            assert_eq!(member["file"], format!("size_{i}.json"));
            assert_eq!(&read(member["file"].as_str().unwrap()), expected);
        }
    }
}
