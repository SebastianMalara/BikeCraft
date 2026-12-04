"""Shared atomic project edits for frame and assembly documents.

Transport-independent orchestration of existing Python domain operations.
"""
import math
from .assembly import AssemblyDocument, WheelPair, effective_frame
from .projects import apply_geometry_transaction


WHEEL_DRIVEN_FIELDS = {"front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "rear_tire_width"}


def apply_project_changes(document, changes, wheel_changes, *, mode=None, values=None, constraints=None, front_end_changes=None, seating_changes=None, drivetrain_changes=None, mass_properties_changes=None, brake_changes=None):
    brake_changes = {} if brake_changes is None else brake_changes
    if not isinstance(brake_changes, dict):
        raise ValueError("Brake changes must be an object")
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
        if wheel_changes or front_end_changes or seating_changes or drivetrain_changes or mass_properties_changes or brake_changes:
            raise ValueError("Component edits require an assembly")
        return apply_geometry_transaction(document, changes=changes, mode=mode, values=values, constraints=constraints)
    if WHEEL_DRIVEN_FIELDS.intersection(changes):
        raise ValueError("Edit the mounted wheel to change tire dimensions")
    front_end = document.front_end
    if front_end_changes:
        if front_end is None:
            raise ValueError("Aggiungi prima forcella e cockpit.")
        from .frontend import FrontEndSpec
        front_end = FrontEndSpec.model_validate({**front_end.model_dump(mode="json"), **front_end_changes})
    front_ends = (document.front_end, front_end) if front_end is not None else None
    drivetrain = document.drivetrain
    if drivetrain_changes:
        if drivetrain is None:
            raise ValueError("Add drivetrain before editing it")
        from .drivetrain import DrivetrainSpec
        drivetrain = DrivetrainSpec.model_validate({**drivetrain.model_dump(mode="json"), **drivetrain_changes})
    crank = drivetrain.crank_length_mm if drivetrain is not None else None
    crank_lengths = (document.drivetrain.crank_length_mm, crank) if crank is not None else None
    seating = document.seating
    if seating_changes:
        if seating is None: raise ValueError('Add seating before editing it')
        from .seating import SeatingSpec
        pending={**seating.model_dump(mode='json'), **seating_changes}
        # While a target drives exposure, validate the other fields against a
        # provisional collar clearance; the solved value is validated below.
        travel=pending.get('dropper_travel_mm',0)
        exposure=pending.get('exposed_length_mm',220)
        provisional=(pending.get('position_control') is not None and 'exposed_length_mm' not in seating_changes
                     and isinstance(travel,(int,float)) and not isinstance(travel,bool)
                     and isinstance(exposure,(int,float)) and not isinstance(exposure,bool)
                     and math.isfinite(travel) and travel+10>exposure and travel+10<1000)
        if provisional: pending['exposed_length_mm']=travel+10
        seating=SeatingSpec.model_validate(pending)
        if provisional: seating=seating.model_copy(update={'exposed_length_mm':exposure})
    if seating is not None and seating.position_control is not None:
        if 'exposed_length_mm' in seating_changes:
            raise ValueError('Cannot edit exposed length while saddle position control is active')
        if seating.position_control.mode != 'height' and 'seat_angle' in changes:
            raise ValueError('Cannot edit seat angle while saddle XY control is active')
    wheels = document.wheels.model_dump(mode="json")
    for position, edits in wheel_changes.items():
        previous = wheels[position]
        wheel = {**previous, **edits}
        if any(previous[key] != wheel[key] for key in ("tire_bsd_mm", "tire_height_mm", "tire_width_mm")):
            wheel.update(tire_basis="assumed", measurement_reference=None)
        wheels[position] = wheel
    pair = WheelPair.model_validate(wheels)
    effective_before = effective_frame(document, posed=False)
    effective_after = effective_frame(document.model_copy(update={"wheels": pair}), posed=False)
    mounted_changes = {key: getattr(effective_after, key) for key in WHEEL_DRIVEN_FIELDS
                       if getattr(effective_after, key) != getattr(effective_before, key)}
    original = document.frame.model_copy(update={"geometry": effective_before})
    saddle_references = None
    next_mode = mode or ((constraints or {}).get('mode', original.constraints.mode)
                         if isinstance(constraints, (dict, type(None))) else original.constraints.mode)
    if next_mode == 'handlebar_distances' and seating is not None and front_end is not None:
        from .geometry import FrameSpec
        from .seating import extended_saddle_reference, solve_position_control, SeatingSpec
        seat_fields = {'seat_angle', 'seat_length', 'seat_bend_height', 'seat_bend_offset', 'tube_overrides'}
        seat_frame = FrameSpec.model_validate({**effective_before.model_dump(mode='json'),
                                              **{key: changes[key] for key in seat_fields & changes.keys()}})
        angle, exposure = solve_position_control(seating, seat_frame)
        seat_frame = seat_frame.model_copy(update={'seat_angle': angle})
        seating = SeatingSpec.model_validate({**seating.model_dump(mode='json'), 'exposed_length_mm': exposure})
        changes = {**changes, 'seat_angle': angle}
        saddle_references = (extended_saddle_reference(document.seating, effective_before),
                             extended_saddle_reference(seating, seat_frame))
    updated = apply_geometry_transaction(original, changes={**changes, **mounted_changes},
                                         mode=mode, values=values, constraints=constraints,
                                         crank_lengths=crank_lengths, front_ends=front_ends,
                                         saddle_references=saddle_references)
    if saddle_references is None and seating is not None and seating.position_control is not None:
        from .seating import solve_position_control, SeatingSpec
        from .projects import geometry_controls
        angle, exposure = solve_position_control(seating, updated.geometry)
        if not math.isclose(angle, updated.geometry.seat_angle, abs_tol=1e-9, rel_tol=0):
            controls=geometry_controls(updated, crank)
            selected=updated.constraints.mode
            keys={'reach_stack':('reach','stack'), 'effective_top_tube_stack':('effective_top_tube','stack'),
                  'effective_top_tube_angle':('effective_top_tube','top_tube_angle'),
                  'front_center_head_length':('front_center','head_length'),
                  'handlebar_xy':('handlebar_x','handlebar_z'),
                  'hand_polar':('bb_to_hands','bb_to_hands_angle')}[selected]
            if selected == 'handlebar_xy':
                from .frontend import handlebar_center
                x, _, z = handlebar_center(front_end, updated.geometry)
                controls.update(handlebar_x=x, handlebar_z=z)
            elif selected == 'hand_polar':
                from .frontend import hand_offset, hand_polar, handlebar_center
                from .geometry import add
                length, hand_angle = hand_polar(add(handlebar_center(front_end, updated.geometry), hand_offset(front_end)))
                controls.update(bb_to_hands=length, bb_to_hands_angle=hand_angle)
            selected_values={key:controls[key] for key in keys}
            rear=updated.constraints.rear_mode; bb=updated.constraints.bb_mode
            selected_values[rear]=controls[rear]
            selected_values[bb]=controls[bb]
            if selected_values[rear] is None: raise ValueError('Saddle position has no unique valid solution')
            final_constraints=updated.constraints
            original_locks=final_constraints.model_copy(update={'frame_locked':document.frame.constraints.frame_locked,
                                                                  'locked_fields':document.frame.constraints.locked_fields})
            updated=apply_geometry_transaction(updated.model_copy(update={'constraints':original_locks}),
                                               changes={'seat_angle':angle},mode=selected,values=selected_values,
                                               crank_lengths=(crank, crank) if crank is not None else None,
                                               front_ends=(front_end, front_end) if front_end is not None else None)
            updated=updated.model_copy(update={'constraints':final_constraints})
        seating=SeatingSpec.model_validate({**seating.model_dump(mode='json'),'exposed_length_mm':exposure})
    # Mounted wheels own tire dimensions; retain the standalone frame's stored values.
    data = updated.model_dump(mode="json")
    for key in WHEEL_DRIVEN_FIELDS:
        data["geometry"][key] = getattr(document.frame.geometry, key)
        data["evidence"][key] = document.frame.evidence[key].model_dump(mode="json")
    from .brakes import apply_brake_changes
    brakes = apply_brake_changes(document.brakes, brake_changes) if brake_changes else document.brakes
    updated = AssemblyDocument(frame=data, wheels=pair, front_end=front_end, seating=seating, drivetrain=drivetrain,
                               brakes=brakes, accessories=document.accessories, fenders=document.fenders, pump=document.pump, rack=document.rack, cables=document.cables, cargo=document.cargo,
                               mass_properties=document.mass_properties, component_presets=document.component_presets,
                               previous_drivetrain=document.previous_drivetrain)
    if mass_properties_changes:
        from .mass_properties import apply_changes
        updated = updated.model_copy(update={'mass_properties':apply_changes(updated,mass_properties_changes)})
    if updated.accessories or updated.fenders or updated.pump or updated.rack or updated.cables or updated.cargo:
        from .assembly import resolve_assembly
        resolve_assembly(updated)
    return updated

