"""Tube axes follow the resolved stock and the scaled sheet option."""
import json
from pathlib import Path
from xml.etree import ElementTree as ET

from bikecraft import native_runtime

EXAMPLES = Path("examples")
MARKER = "data-tube-centerline"


def load(name):
    return json.loads((EXAMPLES / f"{name}.json").read_text())


def axes(svg):
    return [el for el in ET.fromstring(svg).iter() if MARKER in el.attrib]


def test_bent_stays_expose_axes_in_both_planes():
    document = load("albarda-custom-assembly")
    for view in ("side", "top", "seat_plan"):
        lines = axes(native_runtime.preview(document, view)["svg"])
        assert any(len(line.get("points").split()) > 2 for line in lines)
        assert all(line.get("pointer-events") == "none" for line in lines)


def test_extra_member_and_tandem_have_axes():
    side = ET.fromstring(native_runtime.preview(load("braced-diamond-study"))["svg"])
    extra = next(el for el in side.iter() if "data-extra-tube" in el.attrib)
    assert any(MARKER in child.attrib for child in extra)
    legacy = native_runtime.run("project.special_frame.apply", {
        "family": "tandem", "variant": "mixte", "configuration": {"chain_pitch_mm": 12.7},
    })["document"]
    tandem = ET.fromstring(native_runtime.preview(legacy)["svg"])
    members = [el for el in tandem if "data-special-member" in el.attrib]
    assert members
    assert all(any(MARKER in child.attrib for child in member) for member in members)


def test_sheet_axes_reach_the_pdf_without_changing_sheet_geometry():
    document = load("albarda-m")
    payload = {"document": document, "view": "side", "settings": {"scale": 10}}
    # Technical sheets draw centrelines unless the request turns them off.
    default = native_runtime.run("studio.sheet", payload)
    plain = native_runtime.run("studio.sheet", {**payload, "centerlines": False})
    dashed = native_runtime.run("studio.sheet", {**payload, "centerlines": True})
    assert not axes(plain["svg"])
    assert axes(dashed["svg"])
    assert default["svg"] == dashed["svg"]
    assert plain["sheet"] == dashed["sheet"]

    assert native_runtime.drawing_pdf([{**payload, "centerlines": False}])["content_base64"] != native_runtime.drawing_pdf([
        {**payload, "centerlines": True},
    ])["content_base64"]
