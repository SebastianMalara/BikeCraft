"""Versioned wheel assemblies and shared axial/radial profiles for CAD and SVG."""
import math
from typing import Literal

from pydantic import Field, model_validator

from .geometry import solve
from .models import StrictModel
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

    @model_validator(mode="after")
    def check_rear_spacing(self):
        if self.wheels.rear.hub_old_mm != self.frame.geometry.rear_old:
            raise ValueError("Rear hub OLD differs from the frame rear OLD")
        return self


def load_project(payload):
    if isinstance(payload, dict) and "assembly_version" in payload:
        return AssemblyDocument.model_validate(payload)
    return load_document(payload)


def effective_frame(document):
    """A mounted wheel owns its tire dimensions. Preserve the original frame document."""
    front, rear = document.wheels.front, document.wheels.rear
    return type(document.frame.geometry).model_validate({
        **document.frame.geometry.model_dump(),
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
    return {
        "geometry": geometry,
        "wheels": wheels,
        "ground": {
            "pitch_deg": geometry["ground_pitch_deg"],
            "bb_height_mm": -ground_z,
            "wheelbase_mm": contacts["front"][0] - contacts["rear"][0],
            "contacts_xz_mm": {name: [x, z - ground_z] for name, (x, z) in contacts.items()},
        },
        "front_hub_fit": "not_evaluated",
    }
