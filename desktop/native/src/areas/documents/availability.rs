//! Drawing availability follows Studio's applied-family scope, not the preset name.
use crate::project::View;
use serde_json::Value;

pub fn ordinary(document: &Value) -> bool {
    !document["special_frame"].is_object()
}

pub fn view_enabled(document: &Value, view: View) -> bool {
    (ordinary(document) || view == View::Side) && (view != View::Cockpit || document["front_end"].is_object())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;
    use serde_json::json;

    #[test]
    fn applied_families_keep_side_svg_and_longtail_keeps_ordinary_tools() {
        let mut project = road();
        project.edit("assembly.front_end", json!({}), None).unwrap();
        assert!(view_enabled(project.document(), View::Cockpit));
        project.undo().unwrap();
        for family in ["tandem", "long_john", "longtail"] {
            for variant in ["diamond", "step-through", "mixte", "branched"] {
                let result = project
                    .query(
                        "project.special_frame.apply",
                        json!({
                            "document":project.document(),"family":family,"variant":variant
                        }),
                    )
                    .unwrap();
                let document = &result["document"];
                super::super::testing::fixture(&format!("{family}-{variant}"), document);
                let ordinary = family == "longtail";
                assert_eq!(super::ordinary(document), ordinary);
                assert!(view_enabled(document, View::Side));
                assert_eq!(view_enabled(document, View::Top), ordinary);
                assert!(!view_enabled(document, View::Cockpit));
                let drawing = project.engine().preview(document, "side", "en").unwrap();
                assert!(drawing["svg"].as_str().unwrap().contains("<svg"));
            }
        }
    }
}
