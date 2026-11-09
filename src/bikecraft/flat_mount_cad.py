"""Rear Flat Mount height from a selected axle bore and mating faces."""
from pathlib import Path

from .brake_cad import CADBoreSelector, CADPlaneSelector, measure_bore, measure_plane, open_brake_cad
from .brake_evidence import RearFlatMountHeightDatums, RearFlatMountHeightEvidence, rear_flat_mount_height
from .solidcraft import backend_identity


class RearFlatMountCADSelection(RearFlatMountHeightEvidence):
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
