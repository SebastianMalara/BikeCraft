//! Pure SolidCraft command generation. A host runs the commands to create CAD artifacts.
use crate::{
    geometry::{cross, norm, sub, unit},
    interfaces::Vector,
    rear_triangle::Dropouts,
    CoreResult,
};
use serde_json::{json, Value};

pub(crate) fn command(id: &str, params: Value) -> Value {
    json!({"command":id,"params":params})
}

pub(crate) fn revolve_profile(
    name: &str,
    origin: Vector,
    axis: Vector,
    radial: Vector,
    profile: &[[f64; 2]],
) -> [Value; 5] {
    let sketch = format!("{name}_wall_profile");
    let entities: Vec<_> = (1..=profile.len()).map(|i| format!("l{i}")).collect();
    [
        command(
            "sketch.create",
            json!({
                "plane":{"origin":origin,"x_dir":axis,"y_dir":radial},"name":sketch
            }),
        ),
        command(
            "sketch.line",
            json!({"points":profile,"closed":true,"infer":false}),
        ),
        command(
            "sketch.constraint.fix",
            json!({"entities":entities,"fixed":true}),
        ),
        command("sketch.finish", json!({})),
        command(
            "solid.revolve",
            json!({
                "sketch":sketch,"axis":"x","angle":"360 deg","operation":"new",
                "body_name":name,"name":format!("{name}_revolve")
            }),
        ),
    ]
}

pub(crate) fn round_tube(
    name: &str,
    start: Vector,
    end: Vector,
    od: f64,
    wall_profile: &[[f64; 2]],
) -> CoreResult<[Value; 5]> {
    let span = sub(end, start);
    let axis = unit(span)?;
    let normal = if axis[1].abs() < 0.9 {
        [0., 1., 0.]
    } else {
        [0., 0., 1.]
    };
    let radial = unit(cross(axis, normal))?;
    let radius = od / 2.;
    let mut profile = vec![[0., radius], [norm(span), radius]];
    profile.extend(
        wall_profile
            .iter()
            .rev()
            .map(|&[x, wall]| [x, radius - wall]),
    );
    Ok(revolve_profile(name, start, axis, radial, &profile))
}

/// A fixed plate with a through-hole and no hub recess.
pub(crate) fn fixed_dropout(side: &str, rear: Vector, plate: &Dropouts) -> [Value; 6] {
    let name = format!("rear_dropout_{side}");
    let sketch = format!("{name}_profile");
    let (reference, z_dir) = if side == "left" {
        (plate.left_reference_y_mm, -1.)
    } else {
        (plate.drive_reference_y_mm, 1.)
    };
    let length = plate.plate_length_mm / 2.;
    let height = plate.plate_height_mm / 2.;
    let hole = plate.axle_diameter_mm / 2.;
    let outlines = ["outer_0", "outer_1", "outer_2", "outer_3"];
    [
        command(
            "sketch.create",
            json!({
                "plane":{"origin":[rear[0],reference,rear[2]],"x_dir":[1,0,0],"y_dir":[0.,0.,z_dir]},
                "name":sketch
            }),
        ),
        command(
            "sketch.circle.center",
            json!({"center":[0,0],"radius":hole}),
        ),
        command(
            "sketch.line",
            json!({
                "points":[[-length,-height],[length,-height],[length,height],[-length,height]],
                "closed":true,"ids":outlines,"infer":false
            }),
        ),
        command(
            "sketch.constraint.fix",
            json!({
                "entities":["c1",outlines[0],outlines[1],outlines[2],outlines[3]],"fixed":true
            }),
        ),
        command("sketch.finish", json!({})),
        command(
            "solid.extrude",
            json!({
                "sketch":sketch,"profiles":[{"point":[(length+hole)/2.,0.]}],
                "distance":plate.plate_thickness_mm,"direction":"positive","operation":"new",
                "body_name":name,"name":format!("{name}_extrude")
            }),
        ),
    ]
}
