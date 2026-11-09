"""Rear Flat Mount dimensions from selected CAD datums."""
from pathlib import Path

from pydantic import BaseModel, ConfigDict

from .brake_cad import CADBoreSelector, CADPlaneSelector, measure_bore, measure_plane, open_brake_cad
from .brake_evidence import (
    RearFlatMountHeightDatums, RearFlatMountPlaneEvidence, RearFlatMountThicknessDatums,
    rear_flat_mount_height, rear_flat_mount_thickness,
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
