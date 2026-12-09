//! Suspension studies using the shared core contract.
use crate::{run, HostError};
use bikecraft_core::Resources;
use serde_json::{json, Value};

/// Resolve a sweep, including top-out and the end of the configured travel.
pub fn solve(
    study: &Value,
    sample_count: Option<usize>,
    resources: &Resources,
) -> Result<Value, HostError> {
    let mut payload = json!({"study": study});
    if let Some(count) = sample_count {
        payload["sample_count"] = json!(count);
    }
    run("kinematics.solve", payload, resources)
}

/// Resolve the diagram and geometric readings at a fraction of the configured sweep.
pub fn pose(study: &Value, fraction: f64, resources: &Resources) -> Result<Value, HostError> {
    run(
        "kinematics.pose",
        json!({"study": study, "fraction": fraction}),
        resources,
    )
}

/// Return a project document with the validated study attached.
/// JSON null removes an attached study.
pub fn apply(document: &Value, study: &Value, resources: &Resources) -> Result<Value, HostError> {
    run(
        "project.kinematics.apply",
        json!({"document": document, "study": study}),
        resources,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{project, run};

    #[test]
    fn study_survives_edits_and_project_save_and_reopen() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let fixture: Value = serde_json::from_str(include_str!(
            "../../bikecraft-core/src/kinematics/fixtures/twin_short_link.json"
        ))
        .unwrap();
        let document = run("project.new", json!({"preset": "gravel"}), &resources).unwrap()
            ["document"]
            .clone();
        let attached = apply(&document, &fixture, &resources).unwrap()["document"].clone();
        let study = &attached["suspension_kinematics"];
        let samples = solve(study, Some(3), &resources).unwrap();
        assert_eq!(
            samples["poses"][1],
            pose(&fixture, 0.5, &resources).unwrap()
        );
        assert_eq!(
            solve(study, None, &resources).unwrap()["poses"]
                .as_array()
                .unwrap()
                .len(),
            101
        );

        let edited = run(
            "project.geometry",
            json!({
                "document": attached,
                "changes": {"name": "Kinematics round trip"},
            }),
            &resources,
        )
        .unwrap();
        let reopened = project::open(&project::save(&edited["document"]), &resources).unwrap();
        assert_eq!(reopened["suspension_kinematics"], *study);
        assert_eq!(
            reopened["frame"]["geometry"]["name"],
            "Kinematics round trip"
        );

        let assembly_without_study = apply(&reopened, &Value::Null, &resources).unwrap();
        assert!(assembly_without_study["document"]
            .get("suspension_kinematics")
            .is_none());
        let mut future = reopened.clone();
        future["suspension_kinematics"]["version"] = json!(2);
        assert!(project::open(&project::save(&future), &resources).is_err());
    }
}
