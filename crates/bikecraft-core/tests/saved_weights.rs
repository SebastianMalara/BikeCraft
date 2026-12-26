//! A project saved by `62d6dc7f` with a chosen material: its measured weights
//! still describe the frame and fork.
use bikecraft_core::{assembly, Resources};
use serde_json::{json, Value};

fn status<'a>(solved: &'a Value, id: &str) -> &'a str {
    let inventory = solved["mass_properties"]["inventory"].as_array().unwrap();
    inventory.iter().find(|c| c["id"] == id).unwrap()["status"]
        .as_str()
        .unwrap()
}

#[test]
fn weights_recorded_by_the_storage_revision_stay_current() {
    let catalog =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    let resources = Resources::from_catalog(&catalog).unwrap();
    let saved: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/weights_saved_by_62d6dc7f.json"
    ))
    .unwrap();
    let edited = assembly::apply_geometry(
        &saved,
        &json!({"member_materials": {"head_tube": "titanium"}}),
        &resources,
    )
    .unwrap();
    for (document, what) in [(&saved, "as saved"), (&edited, "after a material edit")] {
        let solved = assembly::solve(document, &resources).unwrap();
        assert_eq!(
            solved["mass_properties"]["groups"]["bike"]["known_mass_g"].as_f64(),
            Some(2270.0),
            "{what}"
        );
        for id in ["frame", "fork"] {
            assert_eq!(status(&solved, id), "current", "{id} {what}");
        }
    }
}

#[test]
fn subtotal_counts_the_known_tube_and_the_missing_ones() {
    let catalog =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    let resources = Resources::from_catalog(&catalog).unwrap();
    let mut document: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/core_contract/v1/road.json"
    ))
    .unwrap();
    document["geometry"]["member_materials"] = json!({"head_tube": "carbon"});
    let report = bikecraft_core::member_mass::report_for_document(&document, &resources).unwrap();
    // A road frame with no rear triangle block: one weighed tube, four stays without data.
    let head = report["members"][0]["mass_g"].as_f64().unwrap();
    assert!((head - 130.891316).abs() < 1e-6, "{head}");
    assert_eq!(report["subtotal_mass_g"].as_f64(), Some(head));
    assert_eq!(report["missing_count"].as_u64(), Some(4));
    let rows: Vec<_> = report["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["member"].as_str().unwrap(),
                m["material"].as_str(),
                m["unavailable_reason"].as_str(),
            )
        })
        .collect();
    let stay = |name| (name, None, Some("no_rear_triangle_stays"));
    assert_eq!(
        rows,
        [
            ("head_tube", Some("carbon"), None),
            stay("seat_left"),
            stay("seat_drive"),
            stay("chain_left"),
            stay("chain_drive"),
        ]
    );
}
