"""Schlumpf catalog variants and the assembly's persisted internal gearing."""
import json
from pathlib import Path
import sqlite3

import pytest

from bikecraft._reference_assembly import resolve_assembly as reference_resolve
from bikecraft.assembly import add_drivetrain, load_project, resolve_assembly
from bikecraft.catalog import load_catalog
from bikecraft.project_edits import apply_project_changes
from bikecraft.server import catalog_search


FRAME_FIT = dict(bb_shell_standard="bsa", bb_mount_mode="toothed_cone",
                 bb_shell_id_mm=33.9, bb_shell_chamfered=True, bb_shell_chamfer_od_mm=39.2,
                 chainring_bcd_mm=130, installed_chainline_mm=48)


def project(id, gear, observations, width=68, teeth=34):
    doc = add_drivetrain(load_project(json.loads(Path("examples/albarda-custom-assembly.json").read_text())))
    return apply_project_changes(doc, {"bb_width": width}, {}, drivetrain_changes={
        "chainrings": [{"teeth": teeth, "chainline_mm": 48, "thickness_mm": 3}],
        "selected_chainring": 0,
        "catalog": {"internal_drive": {"id": id, "gear_index": gear}, "frame_fit": observations},
    })


@pytest.mark.parametrize("id, multiplier", [
    ("schlumpf-speed-drive-130", 1.65),
    ("schlumpf-mountain-drive-130", 0.4),
    ("schlumpf-high-speed-drive-34t", 2.5),
])
@pytest.mark.parametrize("gear", [0, 1])
def test_gearing_and_reopen(id, multiplier, gear):
    doc = project(id, gear, FRAME_FIT)
    reopened = load_project(doc.model_dump(mode="json"))
    assert reopened == doc
    result = resolve_assembly(reopened)["drivetrain"]
    selected = result["metrics"]["selected"]
    assert selected["internal_gear_index"] == gear
    assert selected["internal_ratio"] == pytest.approx(multiplier if gear else 1)
    assert selected["ratio"] == pytest.approx(34 / doc.drivetrain.cassette[doc.drivetrain.selected_cog].teeth * selected["internal_ratio"])
    assert result["catalog"]["internal_drive"]["status"] == "compatible"
    assert result["catalog"] == reference_resolve(reopened)["drivetrain"]["catalog"]


@pytest.mark.parametrize("id, observed, width, teeth, check, status", [
    ("speed-drive-130", FRAME_FIT, 73, 34, "shell_width", "incompatible"),
    ("speed-drive-130", {**FRAME_FIT, "bb_shell_id_mm": 35}, 68, 34, "shell_bore", "incompatible"),
    ("speed-drive-130", {**FRAME_FIT, "bb_shell_chamfer_od_mm": 38}, 68, 34, "chamfer_diameter", "incompatible"),
    ("speed-drive-130", {}, 68, 34, "shell_bore", "unknown"),
    ("speed-drive-130", {**FRAME_FIT, "installed_chainline_mm": 47}, 68, 34, "chainline", "incompatible"),
    ("high-speed-drive-34t", FRAME_FIT, 68, 30, "chainring_interface", "incompatible"),
    ("mountain-drive-arm-130", {**FRAME_FIT, "bb_mount_mode": "torque_arm", "bb_shell_chamfered": False,
                                "bb_torque_arm_attached": True}, 68, 34, "torque_reaction", "compatible"),
    ("mountain-drive-arm-130", {**FRAME_FIT, "bb_mount_mode": "torque_arm", "bb_torque_arm_attached": False},
     68, 34, "torque_reaction", "incompatible"),
])
def test_fit(id, observed, width, teeth, check, status):
    doc = project("schlumpf-" + id, 1, observed, width, teeth)
    result = resolve_assembly(doc)["drivetrain"]["catalog"]["internal_drive"]
    assert result["checks"][check]["status"] == status
    assert result["status"] == status
    assert result == reference_resolve(doc)["drivetrain"]["catalog"]["internal_drive"]


def test_catalog_paths_and_provenance():
    records = catalog_search(query="Schlumpf", kind="internal_drive")["records"]
    assert len(records) == 11
    sources = {r["id"]: r for r in load_catalog()["sources"]}
    with sqlite3.connect("data/components-v0.2.sqlite") as db:
        for record in records:
            assert json.loads(db.execute("SELECT data FROM components WHERE id = ?", (record["id"],)).fetchone()[0]) == record
            for source in record["source_ids"]:
                assert sources[source]["url"]
                assert sources[source]["page_numbering"]
