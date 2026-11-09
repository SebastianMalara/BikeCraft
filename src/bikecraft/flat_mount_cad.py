"""Flat Mount dimensions from selected CAD datums."""
from pathlib import Path
from typing import Annotated

from pydantic import BaseModel, ConfigDict, Field, StrictFloat, StringConstraints

from .brake_cad import (
    CADBoreSelector, CADPlaneSelector, CADSlotSelector, measure_bore, measure_plane,
    measure_slot_center, open_brake_cad,
)
from .brake_evidence import (
    FrontFlatThruSlots, front_flat_thru_slots,
    FrontFlatMountBracketDatums, FrontFlatMountBracketRow, front_flat_mount_bracket,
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



class FrontFlatMountCADLateralSelection(BaseModel):
    model_config = ConfigDict(extra='forbid')

    dropout_face: CADPlaneSelector
    upper_bore: CADBoreSelector | None = None
    uncertainty_mm: StrictFloat = Field(ge=0, le=1000)


class FrontFlatMountCADBracketSelection(BaseModel):
    model_config = ConfigDict(extra='forbid')

    axle: CADBoreSelector
    upper_face: CADPlaneSelector
    lower_face: CADPlaneSelector
    lower_bore: CADBoreSelector
    lateral: FrontFlatMountCADLateralSelection | None = None
    uncertainty_mm: StrictFloat = Field(ge=0, le=1000)
    evidence: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=500)]


async def front_flat_mount_bracket_from_cad(path: Path, rotor_pair: FrontFlatMountBracketRow,
                                            selection: FrontFlatMountCADBracketSelection) -> dict:
    if selection.upper_face == selection.lower_face:
        raise ValueError('Select two distinct bracket mating faces')
    if selection.lower_face.body != selection.lower_bore.body:
        raise ValueError('Select the lower bore and lower mating face on the same CAD body')
    if selection.axle == selection.lower_bore:
        raise ValueError('Select distinct axle and lower bore axes')
    lateral = selection.lateral
    upper = lateral.upper_bore if lateral is not None else None
    if upper is not None and (upper.body != selection.upper_face.body or upper in (selection.axle, selection.lower_bore)):
        raise ValueError('Select a distinct upper bore on the same CAD body as the upper mating face')
    if lateral is not None and lateral.dropout_face in (selection.upper_face, selection.lower_face):
        raise ValueError('Select a dropout face distinct from the bracket mating faces')
    async with open_brake_cad(path) as (call, bodies, digest):
        axle = await measure_bore(call, selection.axle, 'axle', bodies)
        lower_bore = await measure_bore(call, selection.lower_bore, 'lower_bore', bodies)
        planes = {role: await measure_plane(call, getattr(selection, role), role, bodies)
                  for role in ('upper_face', 'lower_face')}
        if lateral is not None:
            dropout_face = await measure_plane(call, lateral.dropout_face, 'dropout_face', bodies)
            upper_bore = await measure_bore(call, upper, 'upper_bore', bodies) if upper is not None else None
    datums = {
        'axle': {key: axle[key] for key in ('point_mm', 'direction')},
        'lower_bore': {key: lower_bore[key] for key in ('point_mm', 'direction')},
        **{role: {key: plane[key] for key in ('point_mm', 'outward_normal')}
           for role, plane in planes.items()},
        'uncertainty_mm': selection.uncertainty_mm,
        'evidence': selection.evidence,
    }
    measurement = {'sha256': digest, 'backend': backend_identity(), 'axle': axle,
                   'lower_bore': lower_bore, 'faces': planes}
    if lateral is not None:
        datums['lateral'] = {
            'dropout_face': {key: dropout_face[key] for key in ('point_mm', 'outward_normal')},
            'upper_bore': {key: upper_bore[key] for key in ('point_mm', 'direction')} if upper_bore else None,
            'uncertainty_mm': lateral.uncertainty_mm,
        }
        measurement['lateral'] = {'dropout_face': dropout_face, 'upper_bore': upper_bore}
    report = front_flat_mount_bracket(rotor_pair, FrontFlatMountBracketDatums.model_validate(datums))
    report['cad_measurement'] = measurement
    return report



class FrontFlatThruCADSlotSelection(BaseModel):
    model_config = ConfigDict(extra='forbid')

    upper_slot: CADSlotSelector
    lower_slot: CADSlotSelector
    uncertainty_mm: StrictFloat = Field(ge=0, le=1000)
    evidence: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=500)]


async def front_flat_thru_slots_from_cad(path: Path, selection: FrontFlatThruCADSlotSelection) -> dict:
    upper, lower = selection.upper_slot, selection.lower_slot
    if upper.body == lower.body and set(upper.end_faces) & set(lower.end_faces):
        raise ValueError('Select two distinct slots')
    async with open_brake_cad(path) as (call, bodies, digest):
        measured = {
            role: await measure_slot_center(call, slot, role, bodies, include_dimensions=True)
            for role, slot in (('upper_slot', upper), ('lower_slot', lower))
        }
    datums = FrontFlatThruSlots.model_validate({
        role: {
            key: {'value_mm': slot[key + '_mm'], 'uncertainty_mm': selection.uncertainty_mm,
                  'evidence': selection.evidence}
            for key in ('overall_width', 'minor_dimension')
        }
        for role, slot in measured.items()
    })
    report = front_flat_thru_slots(datums)
    report['cad_measurement'] = {'sha256': digest, 'backend': backend_identity(), 'slots': measured}
    return report
