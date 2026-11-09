"""Rear Flat Mount dimensions from selected CAD datums."""
from pathlib import Path

from pydantic import BaseModel, ConfigDict

from .brake_cad import (
    CADBoreSelector, CADPlaneSelector, CADSlotSelector, measure_bore, measure_plane,
    measure_slot_center, open_brake_cad,
)
from .brake_evidence import (
    RearFlatMountHeightDatums, RearFlatMountPlaneEvidence, RearFlatMountThicknessDatums,
    RearFlatMountHubSpacing, RearFlatMountLateralDatums, rear_flat_mount_height,
    rear_flat_mount_lateral, rear_flat_mount_thickness,
)
from .solidcraft import backend_identity


class RearFlatMountCADSelection(RearFlatMountPlaneEvidence):
    axle: CADBoreSelector
    forward_face: CADPlaneSelector
    rear_face: CADPlaneSelector


async def rear_flat_mount_height_from_cad(path: Path, rotor_diameter_mm: int,
                                         selection: RearFlatMountCADSelection) -> dict:
    if selection.forward_face == selection.rear_face:
        raise ValueError('Select two distinct caliper mating faces')
    async with open_brake_cad(path) as (call, bodies, digest):
        axle = await measure_bore(call, selection.axle, 'axle', bodies)
        planes = {role: await measure_plane(call, getattr(selection, role), role, bodies)
                  for role in ('forward_face', 'rear_face')}
    datums = RearFlatMountHeightDatums.model_validate({
        'axle': {key: axle[key] for key in ('point_mm', 'direction')},
        **{role: {key: plane[key] for key in ('point_mm', 'outward_normal')}
           for role, plane in planes.items()},
        'uncertainty_mm': selection.uncertainty_mm,
        'evidence': selection.evidence,
    })
    report = rear_flat_mount_height(rotor_diameter_mm, datums)
    report['cad_measurement'] = {'sha256': digest, 'backend': backend_identity(),
                                 'axle': axle, 'faces': planes}
    return report


class RearFlatMountCADBoss(RearFlatMountPlaneEvidence):
    caliper_face: CADPlaneSelector
    washer_seat: CADPlaneSelector


class RearFlatMountCADThicknessSelection(BaseModel):
    model_config = ConfigDict(extra='forbid')

    forward_boss: RearFlatMountCADBoss | None = None
    rear_boss: RearFlatMountCADBoss | None = None


async def rear_flat_mount_thickness_from_cad(path: Path, nominal_thickness_mm: int,
                                            selection: RearFlatMountCADThicknessSelection) -> dict:
    requested = [(role, getattr(selection, role)) for role in ('forward_boss', 'rear_boss')
                 if getattr(selection, role) is not None]
    identities = set()
    if not requested:
        raise ValueError('Select at least one CAD boss')
    for role, boss in requested:
        if boss.caliper_face.body != boss.washer_seat.body or boss.caliper_face.face == boss.washer_seat.face:
            raise ValueError(f'{role}: select two distinct faces on the same frame body')
        key = (boss.caliper_face.body, frozenset((boss.caliper_face.face, boss.washer_seat.face)))
        if key in identities:
            raise ValueError('Select a distinct face pair for each boss')
        identities.add(key)

    measured = {}
    datums = {}
    async with open_brake_cad(path) as (call, bodies, digest):
        for role, boss in requested:
            planes = {name: await measure_plane(call, getattr(boss, name), f'{role}.{name}', bodies)
                      for name in ('caliper_face', 'washer_seat')}
            measured[role] = planes
            datums[role] = {
                **{name: {key: plane[key] for key in ('point_mm', 'outward_normal')}
                   for name, plane in planes.items()},
                'uncertainty_mm': boss.uncertainty_mm,
                'evidence': boss.evidence,
            }
    report = rear_flat_mount_thickness(nominal_thickness_mm, RearFlatMountThicknessDatums.model_validate(datums))
    report['cad_measurement'] = {'sha256': digest, 'backend': backend_identity(), 'bosses': measured}
    return report


class RearFlatMountCADLateralSelection(RearFlatMountPlaneEvidence):
    dropout_face: CADPlaneSelector
    forward_slot: CADSlotSelector | None = None
    rear_slot: CADSlotSelector | None = None


async def rear_flat_mount_lateral_from_cad(path: Path, hub_spacing_mm: RearFlatMountHubSpacing,
                                          selection: RearFlatMountCADLateralSelection) -> dict:
    slots = {role: getattr(selection, role) for role in ('forward_slot', 'rear_slot')
             if getattr(selection, role) is not None}
    if not slots:
        raise ValueError('Select at least one slot')
    if len(slots) == 2:
        forward, rear = slots.values()
        if forward.body == rear.body and set(forward.end_faces) & set(rear.end_faces):
            raise ValueError('Select distinct cylindrical end surfaces for each slot')
    async with open_brake_cad(path) as (call, bodies, digest):
        dropout = await measure_plane(call, selection.dropout_face, 'dropout_face', bodies)
        measured = {role: await measure_slot_center(call, slot, role, bodies) for role, slot in slots.items()}
    datums = RearFlatMountLateralDatums.model_validate({
        'dropout_face': {key: dropout[key] for key in ('point_mm', 'outward_normal')},
        **{role: {key: slot[key] for key in ('point_mm', 'direction')} for role, slot in measured.items()},
        'uncertainty_mm': selection.uncertainty_mm,
        'evidence': selection.evidence,
    })
    report = rear_flat_mount_lateral(hub_spacing_mm, datums)
    report['cad_measurement'] = {'sha256': digest, 'backend': backend_identity(),
                                 'dropout_face': dropout, 'slots': measured}
    return report
