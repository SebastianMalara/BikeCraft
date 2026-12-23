"""Compare the persisted core fields with the Python and Rust typed documents."""

import json
from pathlib import Path
import re
from typing import Annotated

from pydantic import TypeAdapter, ValidationError
import pytest

from bikecraft.assembly import AssemblyDocument
from bikecraft.inspection import Reading
from bikecraft.rear_triangle import HangerArea, KickstandPlate, PlateFittings
from bikecraft.specifications import SavedNumber, SavedRange


ROOT = Path(__file__).resolve().parents[1]
CORE = ROOT / "crates/bikecraft-core/src"
REGISTRY = ROOT / "crates/bikecraft-cli/src/tools.json"

# This extra inventory checks declared names for older and sparse branches.
# It cannot see Serde wire renames or keys emitted outside the listed source snippets.
SAVED_STRUCTS = {
    "assembly": "Assembly:AssemblyDocument Wheel:WheelSpec WheelPair PreviousDrivetrain",
    "models": "FrameSpec TubeAssignment FrontCargo",
    "appearance": "Appearance Mark",
    "annotations": "Annotation:DrawingAnnotation",
    "topology": "FrameTopology Attachment ExtraTube NominalJoint StepThrough",
    "tubing": "TubeOverride Station:TubeStation CentrelineStation:TubeCentrelineStation Bend:TubeBend",
    "seat_sleeve": "SeatSleeve",
    "kickstand_plate": "Spec:KickstandPlate",
    "rear_triangle": "RearTriangle Dropouts DropoutHood DropoutFlange Stay StayHost Bend Bridge BridgeNutRecess",
    "dropout_plate": "PlateFittings HangerArea FittingHole",
    "catalog_stay": "CatalogBend CatalogTube PairAxis PairBend PairLayout",
    "stay_deformation": "Deformation",
    "stay_section": "StaySection SectionStation",
    "longtail": "Configuration:LongtailConfiguration",
    "frontend": "FrontEnd:FrontEndSpec SuspensionFork",
    "seating": "Seating:SeatingSpec IndependentFitDatum",
    "drivetrain": "Drivetrain:DrivetrainSpec CatalogSelection:DrivetrainCatalogSelection "
                  "Sprocket:SprocketSpec ChainringBoltHeads InternalDrive",
    "drive_sizing": "DriveSizing GatesBeltConfig",
    "drivetrain_catalog": "FrameFit",
    "drivetrain_lab": "Study:DrivetrainLabDocument",
    "front_derailleur": "FrontDerailleur:FrontDerailleurSpec",
    "rear_derailleur": "RearDerailleur:RearDerailleurSpec",
    "pedal_fit": "PedalFit Shoe:ShoeSpec",
    "rider": "Configuration:RiderConfiguration BodyMeasurements FootMotion",
    "brakes": "Brakes DiscBrake CaliperEnvelope",
    "rim_brakes": "RimSpec:RimBrake",
    "caliper_bridge": "BridgeMount Hardware:CaliperHardware NutShape",
    "mass_support": "Uncertainty:GroundUncertainty",
    "mass_properties": "MassProperties Record:MassRecord Load Material",
    "cargo": "Cargo FrameBag RackLoad",
    "cargo/pannier": "Pannier",
    "cables": "CableLayout Guide:CableGuide Route:CableRoute InternalSpan GuidePoint PortTool",
    "rack": "RearRack",
    "pump": "FramePump",
    "fenders": "Fenders Fender Stay:FenderStay",
    "accessories/trunnions": "Pair:ShifterPair",
    "accessories": "Mount:AccessoryMount",
    "placement": "Placement:FeaturePlacement",
    "power_unit": "Configuration:PowerUnitConfiguration MountPair:PowerMountPair",
    "kinematics": "Study:SuspensionKinematics Point:KinematicsPoint Attachment:KinematicsAttachment",
    "kinematics/drive": "Idler:KinematicsIdler Drive:KinematicsDrive",
}

def core_fields(source, name):
    text = (CORE / f"{source}.rs").read_text(encoding="utf-8")
    fields = re.search(rf"\bstruct {name} \{{\n(.*?)^\}}", text, re.MULTILINE | re.DOTALL)[1]
    return set(re.findall(r"^    (?:pub(?:\([^)]*\))? )?(\w+):", fields, re.MULTILINE))


def quoted_keys(source, pattern):
    text = (CORE / f"{source}.rs").read_text(encoding="utf-8")
    return set(re.findall(r'"(\w+)"', re.search(pattern, text, re.DOTALL)[1]))


def test_core_saved_keys_are_advertised_by_both_typed_document_schemas():
    rust = json.loads(REGISTRY.read_text(encoding="utf-8"))["definitions"]
    assembly = AssemblyDocument.model_json_schema()
    python = {**assembly["$defs"], "AssemblyDocument": assembly}
    fields = {}
    for module, types in SAVED_STRUCTS.items():
        for pair in types.split():
            core, _, schema = pair.partition(":")
            fields[schema or core] = core_fields(module, core)

    fields.update({
        "SpecDocument": quoted_keys("documents", r"let native =.*?only\(\s*p,\s*&\[(.*?)\]"),
        "Units": {"length", "angle"},
        "Conventions": {"coordinates", "seat_angle_reference"},
        "AppliedSpecialFrame": {"family", "variant", "configuration"},
        "GeometryConstraints": quoted_keys("documents", r"CONSTRAINT_FIELDS[^=]*= &\[(.*?)\]"),
        "FieldEvidence": quoted_keys("documents", r"only\(m, &\[(.*?)\]\)"),
        "SavedStudies": quoted_keys("documents", r"only\(studies, &\[(.*?)\]"),
        "SavedLongJohn": quoted_keys("documents", r"inputs\(cargo, &\[(.*?)\]"),
        "SavedTandem": quoted_keys("documents", r"inputs\(tandem, &\[(.*?)\]"),
        "SavedLongtailInputs": quoted_keys("documents", r"inputs\(row, &\[(.*?)\]"),
        "SavedLongtailPreset": quoted_keys("documents", r"only\(object\(longtail, bad\)\?, &\[(.*?)\]"),
        "SavedPowerUnit": quoted_keys("power_unit", r"fn validate_saved.*?value\[(\"\w+\")\]"),
        "HeadsetStandard": quoted_keys("documents", r"!matches!\(key.as_str\(\), (.*?)\)"),
        "Record": quoted_keys("inspection", r"\|k\| !\[(.*?)\].contains"),
        "Reading": quoted_keys("inspection", r"for reading in readings \{(.*?)\n        \}"),
        "Inspection": quoted_keys("inspection", r'root.keys\(\).any\(\|k\| k != ("\w+")'),
    })
    fields["SavedLongtailProject"] = fields["SavedLongtailPreset"]
    # Enum variants use struct-like fields and add a Serde tag.
    for module, tag, variant, schema in (
        ("kinematics", "kind", "SinglePivot", "KinematicsSinglePivot"),
        ("kinematics", "kind", "FourBar", "KinematicsFourBar"),
        ("appearance", "kind", "Text", "TextArt"),
        ("appearance", "kind", "Vector", "VectorArt"),
        ("annotations", "kind", "Datum", "DatumAnchor"),
        ("annotations", "kind", "Point", "PointAnchor"),
        ("seating", "mode", "Height", "HeightControl"),
        ("seating", "mode", "SaddleXy", "XYControl"),
        ("seating", "mode", "ClampXy", "XYControl"),
    ):
        source = (CORE / f"{module}.rs").read_text(encoding="utf-8")
        body = re.search(rf"^    {variant} \{{(.*?)\}}", source, re.MULTILINE | re.DOTALL)[1]
        fields.setdefault(schema, {tag}).update(re.findall(r"\b(\w+):", body))

    layout_keys = quoted_keys("documents", r"only\(\s*layout,\s*&\[(.*?)\]")
    for definitions in (rust, python):
        frame = definitions["SpecDocument"]["properties"]
        assert layout_keys == set(frame["dimension_layout"]["propertyNames"]["enum"])
        # These are core-validated maps. The MCP schemas must keep them open.
        assert frame["size_family"]["anyOf"][0]["additionalProperties"] is True
        assert definitions["AppliedSpecialFrame"]["properties"]["configuration"]["additionalProperties"] is True
        drivetrain_lab = definitions["DrivetrainLabDocument"]["properties"]
        assert drivetrain_lab["baseline"]["anyOf"][0]["additionalProperties"] is True
        assert drivetrain_lab["overrides"]["additionalProperties"] is True

    for name, keys in fields.items():
        assert keys <= rust[name]["properties"].keys(), (name, keys - rust[name]["properties"].keys())
        assert keys <= python[name]["properties"].keys(), (name, keys - python[name]["properties"].keys())

    # Pin both published power-unit enums to the Serde variants that core accepts.
    source = (CORE / "power_unit.rs").read_text(encoding="utf-8")
    for field, enum in (("kind", "DriveKind"), ("battery_mount", "BatteryMount")):
        body = re.search(rf'enum {enum} \{{(.*?)\}}', source, re.DOTALL)[1]
        variants = [re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower() for name in re.findall(r"\b(\w+),", body)]
        for definitions in (rust, python):
            assert definitions["PowerUnitConfiguration"]["properties"][field]["enum"] == variants


def test_older_documents_still_omit_saved_metadata():
    fixture = ROOT / "tests/fixtures/core_contract/v1/assembly_drop.json"
    written = AssemblyDocument.model_validate_json(fixture.read_bytes()).model_dump()
    frame = written["frame"]
    assert "suspension_kinematics" not in written
    assert not {"studies", "headset_standard"} & frame.keys()
    assert "parts_used" not in frame["geometry"]
    assert "parts_used" not in frame["evidence"]
    for slot in ("top_tube", "down_tube"):
        assert "revision" not in frame["geometry"][slot]


@pytest.mark.parametrize("value", [True, float("nan"), float("inf"), -float("inf")])
def test_saved_number_rejects_non_json_numbers(value):
    for model in (SavedNumber, Annotated[SavedNumber, SavedRange(-100, 100)]):
        with pytest.raises(ValidationError):
            TypeAdapter(model).validate_python(value)


def test_pass_through_models_preserve_numbers_and_optional_fields():
    cases = (
        (Reading, {"id": "reach", "unit": "mm", "design": 395, "measured": 400.0, "tolerance": 2}),
        (HangerArea, {"x_mm": -6, "z_mm": -30.0, "length_mm": 16, "height_mm": 18}),
        (HangerArea, {"x_mm": -6, "z_mm": -30.0, "length_mm": 16, "height_mm": 18, "hole_diameter_mm": 0}),
        (PlateFittings, {"eyelets": [], "hanger": None}),
        (KickstandPlate, {"front_edge_mm": 8, "hole_spacing_mm": 18.0, "hole_diameter_mm": 5, "thickness_mm": 4}),
        (KickstandPlate, {"front_edge_mm": 8, "hole_spacing_mm": 18, "hole_diameter_mm": 5,
                          "thickness_mm": 4, "length_mm": None}),
    )
    for model, original in cases:
        saved = model.model_validate(original).model_dump(mode="json")
        assert json.dumps(saved, sort_keys=True) == json.dumps(original, sort_keys=True)
