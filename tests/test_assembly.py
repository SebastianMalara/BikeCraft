import json
import math
from pathlib import Path
from xml.etree import ElementTree

import pytest
from pydantic import ValidationError
from stay_plane_expectations import chainstay_pitch, rotate_in_xz

from bikecraft.assembly import AssemblyDocument, effective_frame, load_project, resolve_assembly
from bikecraft.drawing import draw_assembly
from bikecraft.project_edits import apply_project_changes


@pytest.fixture
def assembly():
    return AssemblyDocument.model_validate_json(Path("examples/albarda-custom-assembly.json").read_text())


def test_assembly_survives_save_and_mounted_tire_drives_view(assembly):
    revised = apply_project_changes(assembly, {}, {"rear": {"tire_height_mm": 48}})
    reopened = load_project(json.loads(revised.model_dump_json()))
    assert reopened == revised
    assert effective_frame(reopened).rear_tire_height == 48
    assert reopened.frame == assembly.frame
    drawing = ElementTree.fromstring(draw_assembly(reopened))
    tire = drawing.find('.//*[@data-wheel="wheel.rear"]/*[@data-wheel-part="tire"]')
    assert float(tire[0].attrib["r"]) == pytest.approx(359)
    assert float(tire[1].attrib["r"]) == pytest.approx(311)
    ground = resolve_assembly(reopened)["ground"]
    front, rear = ground["contacts_xz_mm"].values()
    assert front[1] == pytest.approx(rear[1], abs=1e-8)
    assert ground["bb_height_mm"] != pytest.approx(resolve_assembly(assembly)["ground"]["bb_height_mm"])


def test_different_radii_ground_wheelbase(assembly):
    revised = apply_project_changes(assembly, {}, {"rear": {"tire_height_mm": 48}})
    resolved = resolve_assembly(revised)
    points = resolved["geometry"]["points"]
    axle_distance = math.dist(points["front_axle"], points["rear_axle"])
    assert resolved["ground"]["wheelbase_mm"] == pytest.approx(math.sqrt(axle_distance**2 - 7.88**2))


def test_top_view_tire_outline_hides_inner_bead(assembly):
    drawing = ElementTree.fromstring(draw_assembly(assembly, "top"))
    tire = drawing.find('.//*[@data-wheel="wheel.rear"]/*[@data-wheel-part="tire"]')
    points = [tuple(map(float, point.split(","))) for point in tire[0].attrib["points"].split()]
    geometry = resolve_assembly(assembly)["geometry"]
    axle = rotate_in_xz(geometry["points"]["rear_axle"], chainstay_pitch(geometry))
    rear = assembly.wheels.rear
    tread_front = axle[0] + rear.tire_bsd_mm / 2 + rear.tire_height_mm
    for station in (-12.5, 12.5):
        assert max(x for x, y in points if y == station) == pytest.approx(tread_front, abs=0.001)


@pytest.mark.parametrize(("edits", "error"), [
    ({"rear": {"rim_bsd_mm": 584}}, "Tire BSD"),
    ({"rear": {"hub_old_mm": 135}}, "Rear hub OLD"),
    ({"front": {"tire_basis": "measured"}}, "measurement reference"),
])
def test_invalid_wheel_combinations(assembly, edits, error):
    with pytest.raises(ValidationError, match=error):
        apply_project_changes(assembly, {}, edits)


def test_edit_invalidates_previous_measurement(assembly):
    measured = apply_project_changes(
        assembly, {}, {"rear": {"tire_basis": "measured", "measurement_reference": "fixture"}}
    )
    edited = apply_project_changes(measured, {}, {"rear": {"tire_width_mm": 54}})
    assert edited.wheels.rear.tire_basis == "assumed"
    assert edited.wheels.rear.measurement_reference is None
