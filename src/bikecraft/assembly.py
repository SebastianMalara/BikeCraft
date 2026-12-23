"""Versioned wheel assemblies and shared axial/radial profiles for CAD and SVG."""
import math
from typing import Annotated, Literal

from pydantic import Field, model_validator, with_config
from typing_extensions import NotRequired, TypedDict

from .fenders import Fenders
from .frontend import FrontEndSpec
from .seating import SeatingSpec
from .drivetrain import DrivetrainSpec
from .accessories import AccessoryMount, validate_mounts
from .brakes import Brakes, DiscBrake
from .cables import CableLayout
from .cargo import Cargo
from .mass_properties import MassProperties
from .models import StrictModel
from .pump import FramePump
from .rack import RearRack
from .rider import RiderConfiguration
from .specifications import ClosedStudy, SavedNumber, SavedRange, SpecDocument, load_document


class WheelSpec(StrictModel):
    tire_label: str = Field(min_length=1, max_length=80)
    tire_bsd_mm: float = Field(gt=100, lt=900)
    tire_height_mm: float = Field(gt=10, lt=150)
    tire_width_mm: float = Field(gt=10, lt=150)
    tire_basis: Literal["assumed", "measured"] = "assumed"
    measurement_reference: str | None = None
    rim_bsd_mm: float = Field(gt=100, lt=900)
    rim_internal_width_mm: float = Field(gt=0)
    rim_width_mm: float = Field(gt=0)
    rim_depth_mm: float = Field(gt=0)
    hub_old_mm: float = Field(gt=0)
    hub_diameter_mm: float = Field(gt=0)
    axle_diameter_mm: float = Field(gt=0)

    @model_validator(mode="after")
    def check_wheel(self):
        if self.tire_bsd_mm != self.rim_bsd_mm:
            raise ValueError(f"Tire BSD {self.tire_bsd_mm:g} differs from rim BSD {self.rim_bsd_mm:g} mm")
        if not self.rim_internal_width_mm < min(self.rim_width_mm, self.tire_width_mm):
            raise ValueError("Rim internal width must fit within the rim and tire widths")
        if not self.axle_diameter_mm < self.hub_diameter_mm < self.rim_bsd_mm - 2 * self.rim_depth_mm:
            raise ValueError("Hub, axle and rim dimensions leave no valid radial section")
        if self.tire_basis == "measured" and not (self.measurement_reference or "").strip():
            raise ValueError("Measured tire dimensions require a measurement reference")
        return self


class WheelPair(StrictModel):
    front: WheelSpec
    rear: WheelSpec


class PreviousDrivetrain(StrictModel):
    drivetrain: DrivetrainSpec
    component_presets: dict[str, dict] = Field(default_factory=dict, exclude_if=lambda value: not value)


class DrivetrainLabDocument(StrictModel):
    # The Rust core owns numerical and equipment validation.
    format: Literal["bikecraft-drivetrain-lab-v1"]
    evidence_version: Literal[1]
    baseline: dict | None = Field(default=None, exclude_if=lambda value: value is None)
    hub: str
    shifter: str
    drum: str
    plate: str | None = None
    lever_revision: str | None = None
    personal_margin_percent: float
    overrides: dict


KinematicsCoordinate = Annotated[SavedNumber, SavedRange(-1_000_000, 1_000_000)]
KinematicsLength = Annotated[SavedNumber, SavedRange(1e-8, 1_000_000)]
KinematicsAngle = (
    Annotated[SavedNumber, SavedRange(-360, -1e-6)]
    | Annotated[SavedNumber, SavedRange(1e-6, 360)]
)
KinematicsBody = Literal['frame', 'driver', 'coupler', 'rocker']
KinematicsSide = Literal['left', 'right']


@with_config(ClosedStudy)
class KinematicsPoint(TypedDict):
    x: KinematicsCoordinate
    z: KinematicsCoordinate


@with_config(ClosedStudy)
class KinematicsAttachment(TypedDict):
    body: KinematicsBody
    top_out: KinematicsPoint


@with_config(ClosedStudy)
class KinematicsSinglePivot(TypedDict):
    kind: Literal['single_pivot']
    a: KinematicsPoint


@with_config(ClosedStudy)
class KinematicsFourBar(TypedDict):
    kind: Literal['four_bar']
    a: KinematicsPoint
    b: KinematicsPoint
    c: KinematicsPoint
    d: KinematicsPoint


@with_config(ClosedStudy)
class KinematicsIdler(TypedDict):
    centre: KinematicsAttachment
    radius_mm: KinematicsLength
    side: KinematicsSide


@with_config(ClosedStudy)
class KinematicsDrive(TypedDict):
    ring_radius_mm: KinematicsLength
    cog_radius_mm: KinematicsLength
    ring_side: KinematicsSide
    cog_side: KinematicsSide
    idler: NotRequired[KinematicsIdler | None]


@with_config(ClosedStudy)
class SuspensionKinematics(TypedDict):
    # The native core also validates the linkage, body attachments and closure.
    version: Annotated[int, Field(strict=True, ge=1, le=1)]
    layout: KinematicsSinglePivot | KinematicsFourBar
    axle: KinematicsAttachment
    shock_eyes: Annotated[list[KinematicsAttachment], Field(min_length=2, max_length=2)]
    end_angle_deg: KinematicsAngle
    stroke_limit_mm: NotRequired[KinematicsLength | None]
    drive: NotRequired[KinematicsDrive | None]
    provenance: NotRequired[str | None]


class AssemblyDocument(StrictModel):
    assembly_version: Literal[1] = 1
    frame: SpecDocument
    wheels: WheelPair
    front_end: FrontEndSpec | None = None
    seating: SeatingSpec | None = None
    drivetrain: DrivetrainSpec | None = None
    rider: RiderConfiguration | None = Field(default=None, exclude_if=lambda value: value is None)
    brakes: Brakes | None = Field(default=None, exclude_if=lambda value: value is None)
    mass_properties: MassProperties | None = None
    cargo: Cargo | None = Field(default=None, exclude_if=lambda value: value is None)
    cables: CableLayout | None = Field(default=None, exclude_if=lambda value: value is None)
    rack: RearRack | None = Field(default=None, exclude_if=lambda value: value is None)
    pump: FramePump | None = Field(default=None, exclude_if=lambda value: value is None)
    fenders: Fenders | None = Field(default=None, exclude_if=lambda value: value is None)
    accessories: list[AccessoryMount] = Field(default_factory=list, exclude_if=lambda value: not value)
    component_presets: dict[str, dict] = Field(default_factory=dict, exclude_if=lambda value: not value)
    previous_drivetrain: PreviousDrivetrain | None = Field(default=None, exclude_if=lambda value: value is None)
    drivetrain_lab: DrivetrainLabDocument | None = Field(default=None, exclude_if=lambda value: value is None)
    suspension_kinematics: SuspensionKinematics | None = Field(default=None, exclude_if=lambda value: value is None)

    @model_validator(mode="after")
    def check_rear_spacing(self):
        if self.frame.special_frame is not None:
            raise ValueError("Applied special frames cannot use ordinary assembly components")
        validate_mounts(self.accessories)
        if self.cargo and self.cargo.requires_rack() and not self.rack:
            raise ValueError("Rack cargo requires a configured rear rack.")
        if self.frame.constraints.mode == 'handlebar_distances' and (self.front_end is None or self.seating is None):
            raise ValueError('Handlebar distances require a mounted cockpit and saddle')
        if self.frame.constraints.mode in ('handlebar_xy', 'hand_polar') and self.front_end is None:
            raise ValueError('Handlebar coordinates require a mounted cockpit')
        if self.frame.constraints.bb_mode == 'pedal_axle_height' and self.drivetrain is None:
            raise ValueError('Pedal axle height requires a mounted drivetrain')
        if self.brakes:
            for side in ("front", "rear"):
                brake = getattr(self.brakes, side)
                half_old = getattr(self.wheels, side).hub_old_mm / 2
                if isinstance(brake, DiscBrake) and max(brake.rotor_inset_mm + brake.rotor_thickness_mm/2, brake.mount_inset_mm) >= half_old:
                    raise ValueError("Brake rotor and mount must remain left of the wheel center")
        if self.wheels.rear.hub_old_mm != self.frame.geometry.rear_old:
            raise ValueError("Rear hub OLD differs from the frame rear OLD")
        if self.front_end is not None and self.front_end.steerer_diameter_mm >= self.frame.geometry.head_id:
            raise ValueError("Steerer diameter must be less than frame head bore")
        if self.front_end and self.front_end.suspension:
            self.front_end.suspension.mounted_length(self.frame.geometry)
        if self.front_end is not None and not math.isclose(self.front_end.fork_hub_old_mm, self.wheels.front.hub_old_mm, rel_tol=0, abs_tol=1e-6):
            raise ValueError("Front hub OLD differs from fork hub OLD")
        if (self.front_end is not None and self.front_end.fork_axle_diameter_mm is not None
                and not math.isclose(self.front_end.fork_axle_diameter_mm, self.wheels.front.axle_diameter_mm, rel_tol=0, abs_tol=1e-6)):
            raise ValueError("Front axle diameter differs from fork axle diameter")
        return self


def assumed_wheel(bsd, height, width, old):
    inner = min(19, width * .6)
    return WheelSpec(tire_label='Generic assumed tire', tire_bsd_mm=bsd,
        tire_height_mm=height, tire_width_mm=width, rim_bsd_mm=bsd,
        rim_internal_width_mm=inner, rim_width_mm=inner+4, rim_depth_mm=10,
        hub_old_mm=old, hub_diameter_mm=25, axle_diameter_mm=10)


def promote_assembly(document):
    """Promote a frame using explicit generic wheel assumptions."""
    if isinstance(document, SpecDocument):
        frame = document.geometry
        width = frame.rear_tire_width or 35
        wheels = WheelPair(front=assumed_wheel(frame.front_bsd, frame.front_tire_height, width, 100),
                           rear=assumed_wheel(frame.rear_bsd, frame.rear_tire_height, width, frame.rear_old))
        document = AssemblyDocument(frame=document, wheels=wheels)
    if not isinstance(document, AssemblyDocument):
        raise ValueError('Expected a frame or assembly document')
    return document


def add_mass_properties(document):
    document = promote_assembly(document)
    if document.mass_properties is not None:
        return document
    return document.model_copy(update={'mass_properties':MassProperties()})


def add_drivetrain(document):
    document = promote_assembly(document)
    if document.drivetrain is not None:
        return document
    data = document.model_dump(mode='json')
    data['drivetrain'] = DrivetrainSpec().model_dump(mode='json')
    return AssemblyDocument.model_validate(data)


def add_seating(document):
    document = promote_assembly(document)
    if document.seating is not None:
        return document
    data = document.model_dump(mode='json')
    data['seating'] = SeatingSpec().model_dump(mode='json')
    return AssemblyDocument.model_validate(data)


def add_front_end(document):
    """Add generic parametric front-end proxies, promoting a frame if needed."""
    document = promote_assembly(document)
    if document.front_end is not None:
        return document
    data = document.model_dump(mode='json')
    data['front_end'] = FrontEndSpec(fork_hub_old_mm=document.wheels.front.hub_old_mm).model_dump(mode='json')
    return AssemblyDocument.model_validate(data)


def load_project(payload):
    if isinstance(payload, dict) and "assembly_version" in payload:
        return AssemblyDocument.model_validate(payload)
    return load_document(payload)


def effective_frame(document, *, posed=True):
    """Resolve mounted dimensions while preserving the stored frame."""
    front, rear = document.wheels.front, document.wheels.rear
    spec = document.frame.geometry
    suspension = document.front_end.suspension if document.front_end else None
    return type(document.frame.geometry).model_validate({
        **spec.model_dump(),
        "fork_length": suspension.mounted_length(spec) if posed and suspension else spec.fork_length,
        "front_bsd": front.tire_bsd_mm,
        "rear_bsd": rear.tire_bsd_mm,
        "front_tire_height": front.tire_height_mm,
        "rear_tire_height": rear.tire_height_mm,
        "rear_tire_width": rear.tire_width_mm,
    })


def rectangle(half_width, inner, outer):
    return [(-half_width, inner), (-half_width, outer), (half_width, outer), (half_width, inner)]


def wheel_profiles(wheel):
    bead = wheel.rim_bsd_mm / 2
    seat = wheel.rim_internal_width_mm / 2
    width = wheel.tire_width_mm / 2
    height = wheel.tire_height_mm
    return {
        "tire": [(-seat, bead), (-width, bead + height * .5), (-width * .6, bead + height),
                 (width * .6, bead + height), (width, bead + height * .5), (seat, bead)],
        "rim": rectangle(wheel.rim_width_mm / 2, bead - wheel.rim_depth_mm, bead),
        "hub": rectangle(wheel.hub_old_mm / 2, wheel.axle_diameter_mm / 2, wheel.hub_diameter_mm / 2),
    }


def resolve_assembly(document, *, geometry=None):
    """Solve the assembly with the explicit Python reference implementation."""
    from ._reference_assembly import resolve_assembly as resolve_reference

    return resolve_reference(document, geometry=geometry)
