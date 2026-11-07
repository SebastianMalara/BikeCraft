//! Persistent side-view annotations. Points and offsets are in frame mm.
use crate::{assembly, documents, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Datum {
    Bb,
    HeadTop,
    HeadBottom,
    SeatTop,
    SeatBend,
    RearAxle,
    FrontAxle,
    ForkCrown,
    TopHeadJoint,
    DownHeadJoint,
    TopSeatJoint,
    HandlebarCenter,
    SaddleReference,
}

impl Datum {
    pub const ALL: [Self; 13] = [
        Self::Bb,
        Self::HeadTop,
        Self::HeadBottom,
        Self::SeatTop,
        Self::SeatBend,
        Self::RearAxle,
        Self::FrontAxle,
        Self::ForkCrown,
        Self::TopHeadJoint,
        Self::DownHeadJoint,
        Self::TopSeatJoint,
        Self::HandlebarCenter,
        Self::SaddleReference,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Bb => "bb",
            Self::HeadTop => "head_top",
            Self::HeadBottom => "head_bottom",
            Self::SeatTop => "seat_top",
            Self::SeatBend => "seat_bend",
            Self::RearAxle => "rear_axle",
            Self::FrontAxle => "front_axle",
            Self::ForkCrown => "fork_crown",
            Self::TopHeadJoint => "top_head_joint",
            Self::DownHeadJoint => "down_head_joint",
            Self::TopSeatJoint => "top_seat_joint",
            Self::HandlebarCenter => "handlebar_center",
            Self::SaddleReference => "saddle_reference",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Anchor {
    Datum { datum: Datum },
    Point { x_mm: f64, z_mm: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Aligned,
    Horizontal,
    Vertical,
    Angle,
    Inclination,
    Note,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Annotation {
    pub id: String,
    pub kind: Kind,
    pub label: String,
    pub anchors: Vec<Anchor>,
    pub offset_mm: f64,
}

fn invalid(message: &str) -> CoreError {
    CoreError::new("validation_error", "/annotations", message)
}

pub fn read(value: &Value) -> CoreResult<Vec<Annotation>> {
    let rows: Vec<Annotation> = serde_json::from_value(value.clone())
        .map_err(|_| invalid("Invalid drawing annotation or anchor"))?;
    if rows.len() > 40 {
        return Err(invalid("A drawing supports at most 40 annotations"));
    }
    let mut ids = HashSet::new();
    for row in &rows {
        if row.id.is_empty()
            || row.id.len() > 40
            || !row
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || !ids.insert(&row.id)
        {
            return Err(invalid(
                "Annotation IDs must be unique, with 1–40 letters, digits, dashes or underscores",
            ));
        }
        if row.label.chars().count() > 80
            || row.label.chars().any(char::is_control)
            || (row.kind == Kind::Note && row.label.trim().is_empty())
        {
            return Err(invalid(
                "Annotation labels must be single-line, up to 80 characters, with text for notes",
            ));
        }
        let count = match row.kind {
            Kind::Note => 1,
            Kind::Angle => 3,
            _ => 2,
        };
        let angular = matches!(row.kind, Kind::Angle | Kind::Inclination);
        if row.anchors.len() != count
            || !row.offset_mm.is_finite()
            || (angular && !(15. ..=500.).contains(&row.offset_mm))
            || row.offset_mm.abs() > 2000.
        {
            return Err(invalid("Invalid anchor count or annotation offset"));
        }
        for (i, anchor) in row.anchors.iter().enumerate() {
            if row.anchors[..i].contains(anchor) {
                return Err(invalid("Choose distinct annotation anchors"));
            }
            if let Anchor::Point { x_mm, z_mm } = anchor {
                if !x_mm.is_finite()
                    || !z_mm.is_finite()
                    || x_mm.abs() > 3000.
                    || z_mm.abs() > 3000.
                {
                    return Err(invalid("Drawing coordinates must be within ±3000 mm"));
                }
            }
        }
    }
    Ok(rows)
}

pub fn apply(document: &Value, annotations: &Value) -> CoreResult<Value> {
    let rows = read(annotations)?;
    let is_assembly = document.get("assembly_version").is_some();
    let mut doc = if is_assembly {
        assembly::normalize(document)?
    } else {
        documents::load_document(document)?
    };
    let frame = if is_assembly {
        &mut doc["frame"]
    } else {
        &mut doc
    };
    let fields = frame.as_object_mut().expect("normalized frame document");
    if rows.is_empty() {
        fields.remove("drawing_annotations");
    } else {
        fields.insert("drawing_annotations".into(), json!(rows));
    }
    Ok(json!({"document":doc}))
}
