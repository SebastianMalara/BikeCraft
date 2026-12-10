use bikecraft_core::kinematics::{Attachment, Body, Drive, Idler, Layout, Point, Study, TangentSide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Direct,
    RockerDriven,
    Horst,
    TwinLink,
    HighPivot,
}

impl Preset {
    pub const ALL: [Self; 5] = [Self::Direct, Self::RockerDriven, Self::Horst, Self::TwinLink, Self::HighPivot];

    pub fn label(self) -> &'static str {
        match self {
            Self::Direct => "kinematics.preset.direct",
            Self::RockerDriven => "kinematics.preset.rocker",
            Self::Horst => "kinematics.preset.horst",
            Self::TwinLink => "kinematics.preset.twin",
            Self::HighPivot => "kinematics.preset.high",
        }
    }

    pub fn study(self) -> Study {
        let direct = Study {
            version: 1,
            layout: Layout::SinglePivot { a: point(-24.0, 76.0) },
            axle: attachment(Body::Driver, -445.0, 35.0),
            shock_eyes: [attachment(Body::Frame, 50.0, 255.0), attachment(Body::Driver, -154.0, 129.0)],
            end_angle_deg: -19.0,
            stroke_limit_mm: None,
            drive: None,
            provenance: None,
        };
        match self {
            Self::Direct => direct,
            Self::RockerDriven => Study {
                layout: Layout::FourBar { a: point(-30.0, 70.0), b: point(-388.0, 61.0), c: point(-138.0, 303.0), d: point(-61.0, 270.0) },
                shock_eyes: [attachment(Body::Frame, 115.0, 182.0), attachment(Body::Rocker, -62.0, 335.0)],
                end_angle_deg: -18.0,
                ..direct
            },
            Self::Horst => Study {
                layout: Layout::FourBar { a: point(-30.0, 70.0), b: point(-403.0, 60.0), c: point(-193.0, 366.0), d: point(-102.0, 355.0) },
                axle: attachment(Body::Coupler, -431.0, 70.0),
                shock_eyes: [attachment(Body::Frame, 85.0, 285.0), attachment(Body::Rocker, -117.0, 403.0)],
                end_angle_deg: -15.0,
                ..direct
            },
            Self::TwinLink => Study {
                layout: Layout::FourBar { a: point(10.0, 85.0), b: point(-53.0, 66.0), c: point(-88.0, 224.0), d: point(-30.0, 215.0) },
                axle: attachment(Body::Coupler, -438.0, 39.0),
                shock_eyes: [attachment(Body::Frame, 131.0, 135.0), attachment(Body::Rocker, -69.0, 286.0)],
                end_angle_deg: -38.0,
                ..direct
            },
            // A yoke rises 180 mm from the high main pivot and drives a 230 × 57.5
            // shock anchored low in the front triangle: about 162 mm of travel,
            // leverage 2.95 falling to 2.71, 57 mm of stroke used.
            Self::HighPivot => Study {
                layout: Layout::SinglePivot { a: point(-37.0, 163.0) },
                shock_eyes: [attachment(Body::Frame, 140.0, 195.0), attachment(Body::Driver, -37.0, 343.0)],
                end_angle_deg: -22.0,
                stroke_limit_mm: Some(57.5),
                drive: Some(Drive {
                    ring_radius_mm: 64.0,
                    cog_radius_mm: 32.0,
                    ring_side: TangentSide::Right,
                    cog_side: TangentSide::Right,
                    idler: Some(Idler { centre: attachment(Body::Frame, -65.0, 153.0), radius_mm: 26.0, side: TangentSide::Right }),
                }),
                ..direct
            },
        }
    }
}

pub(super) fn point(x: f64, z: f64) -> Point {
    Point { x, z }
}

fn attachment(body: Body, x: f64, z: f64) -> Attachment {
    Attachment { body, top_out: point(x, z) }
}
