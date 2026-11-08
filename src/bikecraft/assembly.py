"""Versioned wheel assemblies and shared axial/radial profiles for CAD and SVG."""
import math
from typing import Literal

from pydantic import Field, model_validator

from .geometry import solve
from .fenders import Fenders, resolve_fenders
from .frontend import FrontEndSpec, resolve_front_end
from .seating import SeatingSpec, resolve_seating
from .drivetrain import DrivetrainSpec, resolve_drivetrain
from .accessories import AccessoryMount, resolve_accessories, validate_mounts
from .brakes import Brakes, DiscBrake, resolve_brakes
from .cables import CableLayout, resolve_cables
from .cargo import Cargo, resolve_cargo
from .mass_properties import MassProperties, resolve_mass_properties
from .models import StrictModel
from .pump import FramePump, resolve_pump
from .rack import RearRack, resolve_rack
from .rider import RiderConfiguration
from .specifications import SpecDocument, load_document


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

    @model_validator(mode="after")
    def check_rear_spacing(self):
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


def promote_assembly(document):
    """Promote a frame using explicit generic wheel assumptions."""
    if isinstance(document, SpecDocument):
        frame = document.geometry
        def wheel(bsd, height, width, old):
            inner = min(19, width * .6)
            return WheelSpec(tire_label='Generic assumed tire', tire_bsd_mm=bsd,
                tire_height_mm=height, tire_width_mm=width, rim_bsd_mm=bsd,
                rim_internal_width_mm=inner, rim_width_mm=inner+4, rim_depth_mm=10,
                hub_old_mm=old, hub_diameter_mm=25, axle_diameter_mm=10)
        width = frame.rear_tire_width or 35
        wheels = WheelPair(front=wheel(frame.front_bsd, frame.front_tire_height, width, 100),
                           rear=wheel(frame.rear_bsd, frame.rear_tire_height, width, frame.rear_old))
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
    spec = effective_frame(document)
    geometry = solve(spec) if geometry is None else geometry
    wheels = {}
    for position in ("front", "rear"):
        wheel = getattr(document.wheels, position)
        wheels[position] = {
            "id": f"wheel.{position}",
            "center_mm": geometry["points"][f"{position}_axle"],
            "axis": [0, 1, 0],
            "parameters": wheel.model_dump(mode="json"),
            "profiles": wheel_profiles(wheel),
        }
    pitch = math.radians(geometry["ground_pitch_deg"])
    contacts = {}
    for position, wheel in wheels.items():
        x, _, z = wheel["center_mm"]
        radius = max(radial for _, radial in wheel["profiles"]["tire"])
        contacts[position] = [x * math.cos(pitch) - z * math.sin(pitch),
                              x * math.sin(pitch) + z * math.cos(pitch) - radius]
    ground_z = contacts["rear"][1]
    front_end = resolve_front_end(document.front_end, geometry) if document.front_end is not None else None
    if front_end is not None:
        front_end['warnings'].append('Generic promoted wheels use assumed tire, rim, hub and axle dimensions; verify wheel dimensions before use.')
    drivetrain=resolve_drivetrain(document.drivetrain, geometry, spec) if document.drivetrain is not None else None
    if 'rear_triangle' in geometry:
        from .rear_clearance import analyze
        from .rear_triangle import interface_check
        geometry['rear_triangle']['clearance']=analyze(geometry['rear_triangle'],wheels['rear'],drivetrain)
        d=geometry['rear_triangle']['dropouts']
        d['interface_check']=interface_check(d['axle_diameter_mm'],document.wheels.rear.axle_diameter_mm)
    fenders = resolve_fenders(document.fenders, wheels) if document.fenders else None
    accessories = resolve_accessories(document.accessories, geometry, spec, front_end) if document.accessories else None
    rack = resolve_rack(document.rack, geometry, wheels["rear"], fenders) if document.rack else None
    return {
        **({"cargo": resolve_cargo(document.cargo, geometry, spec, accessories, rack, wheels["rear"], fenders, drivetrain)}
           if document.cargo else {}),
        **({"cables": resolve_cables(document.cables, geometry, spec)} if document.cables else {}),
        **({"rack": rack} if rack is not None else {}),
        **({"pump": resolve_pump(document.pump, geometry, spec)} if document.pump else {}),
        **({"fenders": fenders} if fenders is not None else {}),
        **({"accessories": accessories} if accessories is not None else {}),
        "front_end": front_end,
        "seating": resolve_seating(document.seating, geometry, spec) if document.seating is not None else None,
        "drivetrain": drivetrain,
        "brakes": resolve_brakes(document.brakes, geometry, document.wheels),
        "mass_properties": resolve_mass_properties(document, geometry),
        "geometry": geometry,
        "wheels": wheels,
        "ground": {
            **geometry["ground_metrics"],
            "pitch_deg": geometry["ground_pitch_deg"],
            "bb_height_mm": -ground_z,
            **({"pedal_axle_height_mm": -ground_z-document.drivetrain.crank_length_mm}
               if document.drivetrain is not None else {}),
            "wheelbase_mm": contacts["front"][0] - contacts["rear"][0],
            "contacts_xz_mm": {name: [x, z - ground_z] for name, (x, z) in contacts.items()},
        },
        "front_hub_fit": ("not_evaluated" if document.front_end is None else
                          "matched_old_only" if document.front_end.fork_axle_diameter_mm is None else "matched_old_and_axle"),
    }
