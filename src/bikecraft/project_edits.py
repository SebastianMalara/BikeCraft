"""Shared atomic project edits for frame and assembly documents.

Transport-independent orchestration of existing Python domain operations.
"""
from .assembly import AssemblyDocument, WheelPair, effective_frame
from .projects import apply_geometry_transaction


WHEEL_DRIVEN_FIELDS = {"front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "rear_tire_width"}


def apply_project_changes(document, changes, wheel_changes, *, mode=None, values=None, constraints=None, front_end_changes=None, seating_changes=None, drivetrain_changes=None, mass_properties_changes=None):
    mass_properties_changes = {} if mass_properties_changes is None else mass_properties_changes
    if not isinstance(mass_properties_changes, dict):
        raise ValueError("Mass properties changes must be an object")
    drivetrain_changes = {} if drivetrain_changes is None else drivetrain_changes
    if not isinstance(drivetrain_changes, dict):
        raise ValueError("Drivetrain changes must be an object")
    seating_changes = {} if seating_changes is None else seating_changes
    if not isinstance(seating_changes, dict):
        raise ValueError("Seating changes must be an object")
    front_end_changes = {} if front_end_changes is None else front_end_changes
    if not isinstance(front_end_changes, dict):
        raise ValueError("Modifiche ai componenti anteriori non valide.")
    if not isinstance(document, AssemblyDocument):
        if wheel_changes or front_end_changes or seating_changes or drivetrain_changes or mass_properties_changes:
            raise ValueError("Component edits require an assembly")
        return apply_geometry_transaction(document, changes=changes, mode=mode, values=values, constraints=constraints)
    if WHEEL_DRIVEN_FIELDS.intersection(changes):
        raise ValueError("Edit the mounted wheel to change tire dimensions")
    wheels = document.wheels.model_dump(mode="json")
    for position, edits in wheel_changes.items():
        previous = wheels[position]
        wheel = {**previous, **edits}
        if any(previous[key] != wheel[key] for key in ("tire_bsd_mm", "tire_height_mm", "tire_width_mm")):
            wheel.update(tire_basis="assumed", measurement_reference=None)
        wheels[position] = wheel
    pair = WheelPair.model_validate(wheels)
    effective_before = effective_frame(document)
    effective_after = effective_frame(document.model_copy(update={"wheels": pair}))
    mounted_changes = {key: getattr(effective_after, key) for key in WHEEL_DRIVEN_FIELDS
                       if getattr(effective_after, key) != getattr(effective_before, key)}
    original = document.frame.model_copy(update={"geometry": effective_before})
    updated = apply_geometry_transaction(original, changes={**changes, **mounted_changes},
                                         mode=mode, values=values, constraints=constraints)
    # Mounted wheels own tire dimensions; retain the standalone frame's stored values.
    data = updated.model_dump(mode="json")
    for key in WHEEL_DRIVEN_FIELDS:
        data["geometry"][key] = getattr(document.frame.geometry, key)
        data["evidence"][key] = document.frame.evidence[key].model_dump(mode="json")
    front_end = document.front_end
    if front_end_changes:
        if front_end is None:
            raise ValueError("Aggiungi prima forcella e cockpit.")
        front_end = {**front_end.model_dump(mode="json"), **front_end_changes}
    seating = document.seating
    if seating_changes:
        if seating is None:
            raise ValueError("Add seating before editing it")
        seating = {**seating.model_dump(mode="json"), **seating_changes}
    drivetrain = document.drivetrain
    if drivetrain_changes:
        if drivetrain is None:
            raise ValueError("Add drivetrain before editing it")
        drivetrain = {**drivetrain.model_dump(mode="json"), **drivetrain_changes}
    updated = AssemblyDocument(frame=data, wheels=pair, front_end=front_end, seating=seating, drivetrain=drivetrain,
                               mass_properties=document.mass_properties, component_presets=document.component_presets)
    if mass_properties_changes:
        from .mass_properties import apply_changes
        updated = updated.model_copy(update={'mass_properties':apply_changes(updated,mass_properties_changes)})
    return updated

