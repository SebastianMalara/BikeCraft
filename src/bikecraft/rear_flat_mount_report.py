"""Summarize independent rear Flat Mount dimensions on shared declared datums."""
from decimal import Decimal
import math
from typing import Annotated

from pydantic import BaseModel, ConfigDict, Field, StrictFloat, StringConstraints

from .brake_evidence import (
    BrakeDatumPlane, ForkDatumAxis, REAR_FLAT_MOUNT_HEIGHT_MM, REAR_FLAT_MOUNT_HEIGHT_SOURCE,
    REAR_FLAT_MOUNT_LATERAL_MM, REAR_FLAT_MOUNT_LATERAL_SOURCE, RearFlatMountBossThickness, RearFlatMountHeightDatums,
    RearFlatMountHubSpacing, RearFlatMountLateralDatums, RearFlatMountRotor,
    RearFlatMountThickness, RearFlatMountThicknessDatums, rear_flat_mount_height,
    rear_flat_mount_lateral, rear_flat_mount_thickness,
)
from .geometry import cross, sub, unit

_Uncertainty = Annotated[StrictFloat, Field(ge=0, le=1000)]
_EPS = 1e-8  # Numerical datum alignment guard, not a drawing tolerance.


class RearFlatMountReportInput(BaseModel):
    model_config = ConfigDict(extra='forbid')

    rotor_diameter_mm: RearFlatMountRotor
    hub_spacing_mm: RearFlatMountHubSpacing
    nominal_thickness_mm: RearFlatMountThickness
    evidence: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=500)]
    axle: ForkDatumAxis | None = None
    dropout_face: BrakeDatumPlane | None = None
    forward_face: BrakeDatumPlane | None = None
    rear_face: BrakeDatumPlane | None = None
    forward_slot: ForkDatumAxis | None = None
    rear_slot: ForkDatumAxis | None = None
    forward_washer_seat: BrakeDatumPlane | None = None
    rear_washer_seat: BrakeDatumPlane | None = None
    height_uncertainty_mm: _Uncertainty | None = None
    lateral_uncertainty_mm: _Uncertainty | None = None
    spacing_uncertainty_mm: _Uncertainty | None = None
    forward_thickness_uncertainty_mm: _Uncertainty | None = None
    rear_thickness_uncertainty_mm: _Uncertainty | None = None


def _dot(first, second):
    return math.fsum(a * b for a, b in zip(first, second))


def _parallel(first, second):
    return math.hypot(*cross(unit(first), unit(second))) <= _EPS


def _slot_spacing(request, missing):
    nominal = Decimal(34)
    result = {
        'source': {**REAR_FLAT_MOUNT_HEIGHT_SOURCE, 'dimension': 'Slot spacing (boxed basic dimension)'},
        'nominal_spacing_mm': float(nominal), 'published_tolerance_mm': None,
        'spacing_mm': None, 'deviation_mm': None, 'interval_mm': None, 'status': 'unknown',
    }
    if missing:
        return result
    axle = unit(request.axle.direction)
    forward = unit(request.forward_face.outward_normal)
    rear = unit(request.rear_face.outward_normal)
    if (math.dist(forward, rear) > _EPS or abs(_dot(axle, forward)) > _EPS
            or not _parallel(request.forward_slot.direction, forward)
            or not _parallel(request.rear_slot.direction, rear)):
        result['reason'] = 'inconsistent_axle_face_or_slot_directions'
        return result

    # The drawing gives longitudinal separation in plan. Independent
    # transverse slot offsets (C) do not change the longitudinal pitch.
    longitudinal = unit(cross(axle, forward))
    delta = sub(request.forward_slot.point_mm, request.rear_slot.point_mm)
    spacing = Decimal(str(round(abs(_dot(delta, longitudinal)), 9)))
    uncertainty = Decimal(str(request.spacing_uncertainty_mm))
    result.update(spacing_mm=float(spacing), deviation_mm=float(spacing - nominal),
                  interval_mm=[float(max(Decimal(0), spacing - uncertainty)), float(spacing + uncertainty)],
                  status='measured')
    return result


def rear_flat_mount_interface_report(request: RearFlatMountReportInput) -> dict:
    """Compare A, C, pitch and boss thickness without assigning interface fit."""
    def missing(*fields):
        return [field for field in fields if getattr(request, field) is None]

    missing_height = missing('axle', 'forward_face', 'rear_face', 'height_uncertainty_mm')
    height = {
        'source': REAR_FLAT_MOUNT_HEIGHT_SOURCE.copy(),
        'nominal_height_mm': REAR_FLAT_MOUNT_HEIGHT_MM[request.rotor_diameter_mm],
        'published_tolerance_mm': None, 'status': 'unknown',
    }
    if not missing_height:
        height = rear_flat_mount_height(request.rotor_diameter_mm, RearFlatMountHeightDatums(
            axle=request.axle, forward_face=request.forward_face, rear_face=request.rear_face,
            uncertainty_mm=request.height_uncertainty_mm, evidence=request.evidence,
        ))
        height.pop('datums')
    height['missing_inputs'] = missing_height

    missing_lateral = missing('dropout_face', 'forward_slot', 'rear_slot', 'lateral_uncertainty_mm')
    lateral = {
        'source': REAR_FLAT_MOUNT_LATERAL_SOURCE.copy(),
        'nominal_offset_mm': float(REAR_FLAT_MOUNT_LATERAL_MM[request.hub_spacing_mm]),
        'published_tolerance_mm': None, 'status': 'unknown',
    }
    if request.dropout_face is not None and request.axle is not None and not _parallel(
        request.dropout_face.outward_normal, request.axle.direction,
    ):
        lateral['reason'] = 'dropout_normal_not_parallel_to_axle'
    elif request.dropout_face is not None and request.lateral_uncertainty_mm is not None:
        lateral = rear_flat_mount_lateral(request.hub_spacing_mm, RearFlatMountLateralDatums(
            dropout_face=request.dropout_face, forward_slot=request.forward_slot, rear_slot=request.rear_slot,
            uncertainty_mm=request.lateral_uncertainty_mm, evidence=request.evidence,
        ))
        lateral.pop('datums')
    lateral['missing_inputs'] = missing_lateral

    missing_spacing = missing('axle', 'forward_face', 'rear_face', 'forward_slot', 'rear_slot',
                              'spacing_uncertainty_mm')
    spacing = _slot_spacing(request, missing_spacing)
    spacing['missing_inputs'] = missing_spacing

    bosses, missing_bosses = {}, {}
    for side in ('forward', 'rear'):
        role = f'{side}_boss'
        face, seat, uncertainty = f'{side}_face', f'{side}_washer_seat', f'{side}_thickness_uncertainty_mm'
        missing_bosses[role] = missing(face, seat, uncertainty)
        if not missing_bosses[role]:
            bosses[role] = RearFlatMountBossThickness(
                caliper_face=getattr(request, face), washer_seat=getattr(request, seat),
                uncertainty_mm=getattr(request, uncertainty), evidence=request.evidence,
            )
    thickness = rear_flat_mount_thickness(request.nominal_thickness_mm, RearFlatMountThicknessDatums(**bosses))
    thickness.pop('datums')
    thickness['missing_inputs'] = missing_bosses

    return {
        'check': 'sram_rear_flat_mount_interface_report',
        'input': request.model_dump(mode='json'),
        'nominal_only': {'height_a': height, 'lateral_c': lateral, 'slot_spacing': spacing},
        'toleranced': {'boss_thickness': thickness},
        'not_evaluated': {
            'rotor_plane': 'Requires hub-specific rotor seat and installed rotor data.',
            'slot_position_and_form': 'Requires dimension B, the full slot and drawing GD&T datums.',
            'washer_support': 'Requires the washer and actual bearing surface geometry.',
            'bolt_engagement': 'Requires the installed hardware stack and usable thread data.',
            'real_compatibility': 'Requires identified rotor, caliper and hardware plus clearance and installation checks.',
        },
    }
