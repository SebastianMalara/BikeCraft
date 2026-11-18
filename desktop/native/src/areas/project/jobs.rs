//! Area 5 job model and host operations. Persist identities, never download capabilities.
use crate::service::{Client, ExportKind, Exported};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const QUICK: Duration = Duration::from_secs(15);
pub const CAD_LIMIT: Duration = Duration::from_secs(315);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    SolidCraft,
    Fcstd,
    FreecadStep,
    Step,
}
impl Format {
    pub const ALL: [Self; 4] = [Self::SolidCraft, Self::Fcstd, Self::FreecadStep, Self::Step];
    pub fn label(self) -> &'static str {
        match self {
            Self::SolidCraft => "build.dialog.solidcraftAction",
            Self::Fcstd => "build.dialog.fcstdAction",
            Self::FreecadStep => "desktop.project.freecadStep",
            Self::Step => "build.dialog.stepAction",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::SolidCraft => "solidcraft",
            Self::Fcstd => "FCStd",
            _ => "step",
        }
    }
    pub fn kind(self) -> ExportKind {
        match self {
            Self::SolidCraft => ExportKind::SolidCraft,
            Self::Step => ExportKind::StepDirect,
            _ => ExportKind::FreeCad,
        }
    }
}
impl From<ExportKind> for Format {
    fn from(kind: ExportKind) -> Self {
        match kind {
            ExportKind::SolidCraft => Self::SolidCraft,
            ExportKind::FreeCad => Self::Fcstd,
            ExportKind::StepDirect => Self::Step,
        }
    }
}

pub fn cad_request(format: Format, document: &Value, core: Value) -> (&'static str, Value) {
    let mut body = json!({"document":document,"core":core});
    if format == Format::Step {
        ("/api/step-build", body)
    } else {
        body["format"] = json!(if format == Format::FreecadStep { "step" } else { "fcstd" });
        ("/api/freecad-build", body)
    }
}

pub fn export_cad(client: &Client, format: Format, document: &Value, path: &Path) -> Result<(Exported, Value), String> {
    let (token, core) = client.session()?;
    let (route, body) = cad_request(format, document, core);
    let record = client.json("POST", route, Some(&token), Some(&body), CAD_LIMIT)?;
    client.download(&record["download"], path)?;
    Ok((
        Exported {
            kind: format.kind(),
            files: vec![path.into()],
            count: record["solid_count"].as_u64(),
            version: record[if format == Format::Step { "ocp_version" } else { "freecad_version" }]
                .as_str()
                .map(str::to_string),
        },
        record,
    ))
}

pub fn valid_job_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}
pub fn status(client: &Client, id: &str) -> Result<Value, String> {
    if !valid_job_id(id) {
        return Err("Invalid build job id".into());
    }
    let (token, _) = client.session()?;
    client.json("GET", &format!("/api/build/status?id={id}"), Some(&token), None, QUICK)
}
pub fn command(client: &Client, action: &str, body: &Value) -> Result<Value, String> {
    let (token, core) = client.session()?;
    let mut body = body.clone();
    if action == "start" {
        body["core"] = core;
    }
    client.json("POST", &format!("/api/build/{action}"), Some(&token), Some(&body), QUICK)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub id: Option<String>,
    pub document: Value,
    pub origin: Value,
    pub name: String,
    pub payload: Value,
    #[serde(skip)]
    pub record: Value,
    #[serde(skip)]
    pub generation: Option<u64>,
}
impl Job {
    pub fn active(&self) -> bool {
        matches!(self.record["status"].as_str(), Some("queued" | "running" | "cancelling"))
    }
    pub fn stale(&self, document: &Value) -> bool {
        &self.document != document
    }
    pub fn can_update(&self, document: &Value, generation: u64) -> bool {
        self.record["update_eligible"] == true
            && self.stale(document)
            && self.generation == Some(generation)
            && self.record["status"] == "complete"
            && self.id.is_some()
    }
    pub fn accept(&mut self, record: Value) -> Result<(), String> {
        let id = record["job_id"].as_str().filter(|id| valid_job_id(id)).ok_or("Invalid build response")?;
        if self.id.as_deref().is_some_and(|expected| expected != id) {
            return Err("Build response belongs to another job".into());
        }
        if !matches!(
            record["status"].as_str(),
            Some("queued" | "running" | "cancelling" | "complete" | "failed" | "cancelled" | "interrupted")
        ) {
            return Err("Invalid build status".into());
        }
        self.id = Some(id.into());
        self.record = record;
        Ok(())
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub current: Option<Job>,
    pub completed: Option<Job>,
}
impl Saved {
    pub fn read(path: &Path, document: &Value, generation: u64) -> Result<Self, String> {
        let bytes = super::files::read_limited(path, 4_000_000).map_err(str::to_string)?;
        let mut saved: Self = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        for job in [&mut saved.current, &mut saved.completed].into_iter().flatten() {
            if job.id.as_deref().is_some_and(|id| !valid_job_id(id)) {
                return Err("Invalid saved job id".into());
            }
            if job.document == *document || job.origin == *document {
                job.generation = Some(generation);
            }
        }
        Ok(saved)
    }
}

/// Studio's canonical order; down_bb and down_bb_seat are mutually exclusive.
pub const JOINTS: [&str; 17] = [
    "top_seat",
    "top_head",
    "down_head",
    "down_bb",
    "down_bb_seat",
    "seat_left_seat",
    "seat_drive_seat",
    "chain_left_bb",
    "chain_drive_bb",
    "seat_left_dropout",
    "seat_drive_dropout",
    "chain_left_dropout",
    "chain_drive_dropout",
    "seat_bridge_drive",
    "seat_bridge_left",
    "chain_bridge_drive",
    "chain_bridge_left",
];
pub fn select_joint(selected: &mut Vec<String>, joint: &str, include: bool) {
    selected.retain(|value| {
        value != joint
            && !(include
                && ((joint == "down_bb" && value == "down_bb_seat") || (joint == "down_bb_seat" && value == "down_bb")))
    });
    if include && JOINTS.contains(&joint) {
        selected.push(joint.into());
    }
    selected.sort_by_key(|value| JOINTS.iter().position(|joint| joint == value).unwrap_or(usize::MAX));
}
pub fn joint_available(preview: &Value, joint: &str) -> bool {
    let geometry = &preview["effective_geometry"];
    if joint.starts_with("top_") {
        return geometry["topology"]["omit_top_tube"] != true;
    }
    if joint.starts_with("down_") {
        return geometry["topology"]["omit_down_tube"] != true;
    }
    let rear = &preview["rear_triangle"];
    if let Some(role) = joint.strip_suffix("_dropout") {
        return rear["stays"][role]["dropout_flange"]["wall_mm"].is_number();
    }
    if joint.contains("bridge") {
        let role = joint.rsplit_once('_').unwrap().0;
        return rear["bridges"][role]["segments"].as_array().is_some_and(|segments| !segments.is_empty());
    }
    rear.is_object()
}

#[derive(Clone, Copy)]
pub struct Artifact {
    pub kind: &'static str,
    pub key: &'static str,
    pub filename: &'static str,
    pub source: bool,
}
pub const ARTIFACTS: [Artifact; 10] = [
    Artifact { kind: "native", key: "build.native", filename: "frame.solidcraft", source: false },
    Artifact { kind: "step", key: "build.step", filename: "frame.step", source: false },
    Artifact { kind: "validation", key: "build.report.validation", filename: "validation.json", source: false },
    Artifact { kind: "manifest", key: "build.report.manifest", filename: "manifest.json", source: false },
    Artifact { kind: "mass_report", key: "build.report.mass", filename: "mass-report.json", source: false },
    Artifact { kind: "bom", key: "build.report.bom", filename: "BOM.csv", source: false },
    Artifact { kind: "update_report", key: "build.report.update", filename: "update-report.json", source: false },
    Artifact { kind: "source_native", key: "build.source.native", filename: "source.solidcraft", source: true },
    Artifact { kind: "source_step", key: "build.source.step", filename: "source.step", source: true },
    Artifact { kind: "source_manifest", key: "build.source.manifest", filename: "source-manifest.json", source: true },
];
pub fn artifacts(record: &Value, source: bool) -> impl Iterator<Item = Artifact> + '_ {
    ARTIFACTS
        .into_iter()
        .filter(move |artifact| artifact.source == source && record["download"][artifact.kind].is_string())
}
pub fn save_artifact(client: &Client, record: &Value, kind: &str, path: &Path) -> Result<PathBuf, String> {
    if !ARTIFACTS.iter().any(|artifact| artifact.kind == kind) {
        return Err("Unknown build artifact".into());
    }
    client.download(&record["download"][kind], path)?;
    Ok(path.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_build_option_and_artifact_uses_the_six_language_catalogue() {
        for (code, _) in crate::i18n::LANGUAGES {
            let tr = crate::i18n::I18n::new(code);
            for key in Format::ALL.map(Format::label).into_iter().chain(ARTIFACTS.map(|artifact| artifact.key)) {
                assert!(crate::i18n::I18n::has(key));
                assert_ne!(tr.t(key), key);
            }
            for joint in JOINTS {
                assert!(crate::i18n::I18n::has(&format!("miter.joint.{joint}")));
            }
        }
    }
    #[test]
    fn formats_choose_distinct_routes_and_payloads() {
        for (format, route, output) in [
            (Format::Fcstd, "/api/freecad-build", Some("fcstd")),
            (Format::FreecadStep, "/api/freecad-build", Some("step")),
            (Format::Step, "/api/step-build", None),
        ] {
            let (path, body) = cad_request(format, &json!({"geometry":{}}), json!({"contract_version":1}));
            assert_eq!(path, route);
            assert_eq!(body["format"].as_str(), output);
            assert_eq!(body["core"]["contract_version"], 1);
        }
    }
    #[test]
    fn miter_selection_is_canonical_exclusive_and_respects_materialized_members() {
        let mut selected = Vec::new();
        select_joint(&mut selected, "down_bb", true);
        select_joint(&mut selected, "top_head", true);
        select_joint(&mut selected, "down_bb_seat", true);
        assert_eq!(selected, vec!["top_head", "down_bb_seat"]);
        select_joint(&mut selected, "top_head", false);
        select_joint(&mut selected, "bogus", true);
        assert_eq!(selected, vec!["down_bb_seat"]);
        assert!(!joint_available(&json!({"effective_geometry":{"topology":{"omit_top_tube":true}}}), "top_head"));
        assert!(!joint_available(&json!({}), "seat_left_dropout"));
        assert!(joint_available(
            &json!({"rear_triangle":{"stays":{"seat_left":{"dropout_flange":{"wall_mm":2.0}}}}}),
            "seat_left_dropout"
        ));
    }
    #[test]
    fn results_offer_only_verified_links_and_keep_source_files_separate() {
        let record =
            json!({"download":{"native":"/n","manifest":"/m","source_native":"/s","bom":null,"untrusted":"/bad"}});
        assert_eq!(artifacts(&record, false).map(|a| a.kind).collect::<Vec<_>>(), vec!["native", "manifest"]);
        assert_eq!(artifacts(&record, true).map(|a| a.kind).collect::<Vec<_>>(), vec!["source_native"]);
    }
    #[test]
    fn saved_builds_omit_links_and_only_restore_update_for_matching_project() {
        let root = std::env::temp_dir().join(format!("bikecraft-area5-job-{}.json", std::process::id()));
        let job = Job {
            id: Some("0123456789abcdef0123456789abcdef".into()),
            document: json!({"geometry":{"reach":385}}),
            origin: json!({"geometry":{"reach":380}}),
            name: "Road".into(),
            payload: json!({}),
            record: json!({"status":"complete","download":{"native":"/secret"},"update_eligible":true}),
            generation: Some(1),
        };
        let saved = Saved { current: Some(job.clone()), completed: Some(job.clone()) };
        super::super::files::write_json(&root, &serde_json::to_value(saved).unwrap()).unwrap();
        assert!(!std::fs::read_to_string(&root).unwrap().contains("secret"));
        let mut reopened = Saved::read(&root, &job.origin, 7).unwrap().completed.unwrap();
        reopened
            .accept(
                job.record
                    .clone()
                    .as_object()
                    .map(|r| {
                        let mut r = r.clone();
                        r.insert("job_id".into(), json!(job.id));
                        Value::Object(r)
                    })
                    .unwrap(),
            )
            .unwrap();
        assert!(reopened.can_update(&json!({"changed":true}), 7));
        assert!(Saved::read(&root, &json!({"unrelated":true}), 9).unwrap().completed.unwrap().generation.is_none());
        assert!(reopened.accept(json!({"job_id":"bad","status":"complete"})).is_err());
        std::fs::remove_file(root).unwrap();
    }
}
