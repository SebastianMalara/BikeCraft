"""Branded belt candidates, frame checks and preservation of generic sizing."""
import json
from pathlib import Path
import sqlite3

import pytest

from bikecraft._reference_assembly import resolve_assembly as reference_resolve
from bikecraft.assembly import add_drivetrain, load_project, resolve_assembly
from bikecraft.catalog import load_catalog
from bikecraft.project_edits import apply_project_changes
from bikecraft.server import catalog_search


PRODUCTS = [
    ("CDX", "11M-115T-12CTS BLUE", "CT11465AA", "CT1122SMN"),
    ("CDN", "11M-115T-12CT CDN BLACK", "CT11465CN", "NA1122XUSE"),
    ("CDC", "11M-115T-12CT CDC BLACK", "CF11465AT-D", "CT1122SVN"),
    ("ST", "11M-115T-12 SIDETRACK BLACK", "FC S050 JIS 170BM 46T", "ST1122SSE"),
    ("CDX:BLACK", "11M-115T-12CTS BLUE", "CT11465AA", "CT1122RSSBS"),
    ("CDX:EXP", "11M-115T-12CTS BLUE", "CT1146MBA-5.8", "CT1122SMN"),
]
DEFAULT_GATES = {
    "product_line": "CDX", "belt_part_number": "11M-115T-12CTS BLUE",
    "front_sprocket_part_number": "CT11465AA", "rear_sprocket_part_number": "CT1122SMN",
    "front_mount": "5_bolt_130_bcd", "rear_mount": "9_spline",
    "application": "urban", "frame_opening": "splittable_stay",
    "tensioner_kind": "eccentric_bb", "adjustment_shorter_mm": 15, "adjustment_longer_mm": 12,
}


def project(gates, offset=0, center=445):
    doc = add_drivetrain(load_project(json.loads(Path("examples/albarda-custom-assembly.json").read_text())))
    return apply_project_changes(doc, {"chainstay": center}, {}, drivetrain_changes={
        "chainrings": [{"teeth": 46, "chainline_mm": 50 + offset, "thickness_mm": 3}],
        "cassette": [{"teeth": 22, "chainline_mm": 50, "thickness_mm": 3}],
        "selected_chainring": 0, "selected_cog": 0,
        "sizing": {"mode": "belt", **({"gates": gates} if gates is not None else {})},
    })


def _tested_sizing(doc):
    doc = load_project(doc.model_dump(mode="json"))
    result = resolve_assembly(doc)["drivetrain"]["metrics"]["sizing"]
    reference = reference_resolve(doc)["drivetrain"]["metrics"]["sizing"]
    assert result["status"] == reference["status"]
    assert result.get("gates") == reference.get("gates")
    for a, b in zip(result["candidates"], reference["candidates"], strict=True):
        assert a["center_distance_mm"] == pytest.approx(b["center_distance_mm"])
        assert [(k, v) for k, v in sorted(a.items()) if not isinstance(v, float)] == [
            (k, v) for k, v in sorted(b.items()) if not isinstance(v, float)]
    return result


@pytest.mark.parametrize("line, belt, front, rear", PRODUCTS)
def test_verified_products(line, belt, front, rear):
    front_mount = {"ST": "jis_square_taper", "CDX:EXP": "gates_s550"}.get(line, "5_bolt_130_bcd")
    rear_mount = {"CDX:BLACK": "rohloff_splined", "CDN": "shimano_surefit_3_lobe"}.get(line, "9_spline")
    doc = project({**DEFAULT_GATES, "product_line": line, "belt_part_number": belt,
                   "front_sprocket_part_number": front, "rear_sprocket_part_number": rear,
                   "front_mount": front_mount, "rear_mount": rear_mount})
    assert load_project(doc.model_dump(mode="json")) == doc
    result = _tested_sizing(doc)
    assert result["status"] == "verified"
    assert result["candidate_basis"] == "gates_catalog"
    assert len(result["candidates"]) == 1
    assert result["candidates"][0]["part_number"] == belt
    assert result["candidates"][0]["length_mm"] == 1265
    assert result["candidates"][0]["tensioning_range_ok"]


@pytest.mark.parametrize("overrides, offset, center, check, status", [
    ({"frame_opening": "none"}, 0, 445, "frame_opening", "incompatible"),
    ({"frame_opening": None}, 0, 445, "frame_opening", "unknown"),
    ({}, 1, 445, "beltline", "incompatible"),
    ({}, 0, 410, "center_distance_and_travel", "incompatible"),
    ({"adjustment_shorter_mm": 2}, 0, 445, "center_distance_and_travel", "incompatible"),
    ({"tensioner_kind": "none"}, 0, 445, "tensioner", "incompatible"),
    ({"tensioner_kind": "unknown"}, 0, 445, "tensioner", "unknown"),
    ({"rear_sprocket_part_number": "ST1122SSE"}, 0, 445, "rear_sprocket", "incompatible"),
    ({"rear_sprocket_part_number": "CT1124SMN"}, 0, 445, "rear_sprocket", "incompatible"),
    ({"rear_mount": "pinion"}, 0, 445, "rear_sprocket", "incompatible"),
    ({"front_sprocket_part_number": "CT11465CN", "application": "mtb"}, 0, 445, "application", "incompatible"),
    ({"belt_part_number": "11M-115T-12CT CDN BLACK"}, 0, 445, "belt", "incompatible"),
    ({"product_line": "CDC", "belt_part_number": "11M-115T-12CT CDC BLACK",
      "front_sprocket_part_number": "CF11465AT-D", "rear_sprocket_part_number": "CT1122SVN",
      "application": "mid_motor_ebike", "motor_torque_nm": 76}, 0, 445, "application", "incompatible"),
])
def test_fit_feedback(overrides, offset, center, check, status):
    result = _tested_sizing(project({**DEFAULT_GATES, **overrides}, offset, center))
    assert result["status"] == status
    assert result["gates"]["checks"][check]["status"] == status


def test_catalog_witness_and_generic_sizing():
    rows = catalog_search(query="Gates Carbon Drive", kind="belt")["records"]
    with sqlite3.connect("data/components-v0.2.sqlite") as db:
        for record in rows:
            assert json.loads(db.execute("SELECT data FROM components WHERE id = ?", (record["id"],)).fetchone()[0]) == record
    sources = {row["id"]: row for row in load_catalog()["sources"]}
    assert all(sources[id]["catalog_year"] and sources[id]["page_numbering"]
               for row in rows for id in row["source_ids"])
    result = _tested_sizing(project({**DEFAULT_GATES, "belt_part_number": None}))
    assert {row["part_number"] for row in result["candidates"]} == {
        row["sku"] for row in rows if row["drivetrain"]["product_line"] == "CDX"}
    assert _tested_sizing(project(None))["candidate_basis"] == "theoretical"
