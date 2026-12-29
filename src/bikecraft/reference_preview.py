"""Python preview used by the reference tests and benchmarks."""
from .assembly import AssemblyDocument, effective_frame, resolve_assembly
from .drawing import draw_assembly, draw_frame
from .geometry import solve
from .projects import geometry_controls


def reference_preview(document, view="side"):
    """Frozen Python path for regression comparison, never a production fallback."""
    resolved = resolve_assembly(document) if isinstance(document, AssemblyDocument) else None
    spec = effective_frame(document) if resolved else document.geometry
    geometry = resolved["geometry"] if resolved else solve(spec)
    suspension = resolved and (resolved.get("front_end") or {}).get("suspension")
    control_spec = effective_frame(document, posed=False) if suspension else spec
    controls = geometry_controls(
        document.frame.model_copy(update={"geometry": control_spec}) if resolved else document,
        document.drivetrain.crank_length_mm if resolved and document.drivetrain else None)
    if resolved and resolved.get("front_end"):
        center = resolved["front_end"]["datums"]["handlebar_center"]
        from .frontend import hand_polar
        length, angle = hand_polar(resolved["front_end"]["datums"]["hand_left"])
        controls.update(handlebar_x=center[0], handlebar_z=center[2], bb_to_hands=length, bb_to_hands_angle=angle)
        if resolved.get("seating"):
            from .frontend import handlebar_distances
            saddle = resolved["seating"]["datums"]["extended_saddle_reference"]
            bb_distance, saddle_distance = handlebar_distances(center, saddle)
            controls.update(bb_to_handlebar=bb_distance, saddle_to_handlebar=saddle_distance)
    import math
    from ._reference_geometry import ground_scene
    setup = None
    if resolved and resolved.get("seating"):
        datums = resolved["seating"]["datums"]
        setup = {key:datums[key] for key in ("extended_saddle_reference","extended_clamp","seat_axis_origin","seat_axis")}
    local_front = geometry["points"]["front_axle"][0]
    local_geometry, local_assembly = geometry, resolved
    geometry, resolved = ground_scene(geometry, resolved)
    drawing_geometry = local_geometry if view in ("top", "seat_plan") else geometry
    drawing_assembly = local_assembly if view in ("top", "seat_plan") else resolved
    m = geometry["ground_metrics"]
    a = geometry["points"]["top_head_joint"]
    b = geometry["tubes"]["top_tube"]["start"] if spec.has_top_tube else geometry["points"]["top_seat_joint"]
    grounded = {"head_angle":m["effective_head_angle_deg"],"seat_angle":m["effective_seat_angle_deg"],
                "reach":m["reach_mm"],"stack":m["stack_mm"],"bb_drop":m["bb_drop_mm"],"bb_height":m["bb_height_mm"],
                "front_center":m["front_center_ground_mm"],"rear_horizontal":m["rear_center_ground_mm"],
                "effective_top_tube":m["reach_mm"]+m["stack_mm"]/math.tan(math.radians(m["effective_seat_angle_deg"])),
                "top_tube_angle":math.degrees(math.atan2(a[2]-b[2],a[0]-b[0]))}
    if resolved and resolved.get("front_end"):
        datums = resolved["front_end"]["datums"]
        grounded.update(handlebar_x=datums["handlebar_center"][0], handlebar_z=datums["handlebar_center"][2],
                        bb_to_hands_angle=hand_polar(datums["hand_left"])[1])
    if resolved and "pedal_axle_height_mm" in resolved["ground"]:
        grounded["pedal_axle_height"] = resolved["ground"]["pedal_axle_height_mm"]
    if setup:
        for prefix, key in (("saddle","extended_saddle_reference"), ("clamp","extended_clamp")):
            x, _, z = resolved["seating"]["datums"][key]
            grounded.update({prefix+"_x":x,prefix+"_z":z})
    from .annotations import preview_datums
    return {
        **({"seating_setup_datums":setup} if setup else {}),
        "drawing": {"datums":preview_datums(geometry, resolved),"annotations":[]} if view == "side" else None,
        "document": document.model_dump(mode="json"),
        "controls": controls,
        "ground_controls": grounded, "ground_points":geometry["points"],
        "constraints": (document.frame if resolved else document).constraints.model_dump(mode="json"),
        "effective_geometry": spec.model_dump(mode="json"),
        "svg": draw_assembly(document, view, resolved=drawing_assembly) if resolved else draw_frame(spec, view, geometry=drawing_geometry),
        "ground": resolved["ground"] if resolved else None,
        "front_end": resolved.get("front_end") if resolved else None,
        "front_hub_fit": resolved.get("front_hub_fit") if resolved else "not_evaluated",
        "seating": resolved.get("seating") if resolved else None,
        "drivetrain": resolved.get("drivetrain") if resolved else None,
        "brakes": resolved.get("brakes") if resolved else None,
        "accessories": resolved.get("accessories") if resolved else None,
        "fenders": resolved.get("fenders") if resolved else None,
        "pump": resolved.get("pump") if resolved else None,
        "rack": resolved.get("rack") if resolved else None,
        "cables": resolved.get("cables") if resolved else None,
        "cargo": resolved.get("cargo") if resolved else None,
        "tubing": geometry.get("tubing"),
        "rear_triangle": geometry.get("rear_triangle"),
        **{key: geometry[key] for key in ("seat_sleeve", "seat_sleeve_lower") if key in geometry},
        "mass_properties": resolved.get("mass_properties") if resolved else None,
        "metrics": {
            **geometry["ground_metrics"],
            **({"front_center_frame_mm": local_front} if suspension else {}),
            "wheelbase": m["wheelbase_mm"],
            "pitch": geometry["ground_pitch_deg"],
            "seat_id": None if "seat_tube" in geometry.get("tubing", {}) else spec.seat_od - 2 * spec.seat_wall,
        },
    }
