"""Tests for #172 Classified Powershift catalog, gearing, fit checks, and parity."""
import json
import sqlite3
from pathlib import Path
import pytest

from bikecraft.assembly import add_drivetrain, load_project, resolve_assembly
from bikecraft._reference_assembly import resolve_assembly as py_resolve_assembly
from bikecraft.catalog import load_catalog, search
from bikecraft.native_runtime import NativeCoreError
from bikecraft.project_edits import apply_project_changes
from bikecraft.server import catalog_search


def sample():
    return load_project(json.loads(Path("examples/albarda-custom-assembly.json").read_text()))


def _powershift_doc(
    *,
    hub_id="classified-powershift-hub-142-cd27",
    cassette_id="classified-cassette-12s-10-40",
    gear_index=0,
    ring_teeth=48,
    cog_teeth=(10, 12, 14, 16, 18, 20, 22, 25, 28, 32, 36, 40),
    rear_old=142.0,
    rear_axle_d=12.0,
    rear_brake=None,
    frame_fit=None,
):
    doc = add_drivetrain(sample())
    rings = [{"teeth": ring_teeth, "chainline_mm": 47.5, "thickness_mm": 3.0}]
    cogs = [
        {"teeth": t, "chainline_mm": 54.0 - 3.0 * i, "thickness_mm": 2.0}
        for i, t in enumerate(cog_teeth)
    ]
    catalog = {"internal_drive": {"id": hub_id, "gear_index": gear_index}}
    if cassette_id is not None:
        catalog["cassette_id"] = cassette_id
    if frame_fit is not None:
        catalog["frame_fit"] = frame_fit
    brake_changes = {"rear": rear_brake} if rear_brake is not None else None
    return apply_project_changes(
        doc,
        {"rear_old": rear_old},
        {"rear": {"hub_old_mm": rear_old, "axle_diameter_mm": rear_axle_d}},
        drivetrain_changes={
            "chainrings": rings,
            "cassette": cogs,
            "selected_chainring": 0,
            "selected_cog": 0,
            "catalog": catalog,
        },
        brake_changes=brake_changes,
    )


def test_classified_catalog_provenance_and_gaps():
    cat = load_catalog()
    sources = {s["id"]: s for s in cat["sources"]}
    assert "classified-powershift-manual-q3-2025" in sources
    assert sources["classified-powershift-manual-q3-2025"]["sha256"] == (
        "ff253350dd1d0544603a345223b36bc0a52afb2e170f54b63c76389f526d4a32"
    )
    hubs = [c for c in cat["components"] if c["brand"] == "Classified" and c["kind"] == "internal_drive"]
    cassettes = [c for c in cat["components"] if c["brand"] == "Classified" and c["kind"] == "cassette"]
    assert len(hubs) == 6
    assert len(cassettes) == 11
    for hub in hubs:
        assert hub["drivetrain"]["family"] == "Classified Powershift"
        assert hub["drivetrain"]["system_type"] == "hub"
        assert hub["drivetrain"]["ratios"] == [1.0, 0.686]
        assert "drivetrain" in hub["field_sources"]
        # Gap: flange PCD and offsets are unpublished
        assert "flange_pcd" not in hub.get("dimensions_mm", {})
    hub_142 = next(h for h in hubs if h["id"] == "classified-powershift-hub-142-cd27")
    hub_148 = next(h for h in hubs if h["id"] == "classified-powershift-hub-148-cd27")
    hub_148_cd33 = next(h for h in hubs if h["id"] == "classified-powershift-hub-148-cd33")
    # Documented gaps: 142 mm bare mass blank in table; 148 CD33 SKU sourced from Classified spares list
    assert "mass_g" not in hub_142
    assert hub_148["mass_g"] == 489
    assert hub_148_cd33["sku"] == "HUB-C148-A00-A-00"


def test_classified_mcp_and_sqlite_exposure():
    found_hubs = catalog_search(query="Classified Powershift", kind="internal_drive")
    assert len(found_hubs["records"]) == 6
    found_cassettes = catalog_search(query="Classified Powershift", kind="cassette")
    assert len(found_cassettes["records"]) == 11
    assert sum(r["id"].endswith("-cd27") for r in search(query="CD27", kind="internal_drive")) == 2

    db_path = Path("data/components-v0.2.sqlite")
    with sqlite3.connect(db_path) as db:
        rows = db.execute(
            "SELECT id, kind FROM components WHERE id LIKE 'classified-%'"
        ).fetchall()
    assert len(rows) == 17


def test_powershift_ratios_range_and_parity():
    fit = {"rear_dropout": "closed_thru", "rear_axle": "thru_bolt", "ebike": False, "rear_torque_reaction": "classified_flat_mount"}
    doc_direct = _powershift_doc(gear_index=0, rear_brake={"mount_family": "flat_mount"}, frame_fit=fit)
    doc_under = _powershift_doc(gear_index=1, rear_brake={"mount_family": "flat_mount"}, frame_fit=fit)

    # Round-trip serialization
    assert load_project(doc_under.model_dump(mode="json")) == doc_under

    res_direct = resolve_assembly(doc_direct)["drivetrain"]
    res_under = resolve_assembly(doc_under)["drivetrain"]
    py_under = py_resolve_assembly(doc_under)["drivetrain"]

    # 1 ring x 12 cogs x 2 internal gears = 24 combinations
    assert len(res_direct["metrics"]["combinations"]) == 24
    assert res_direct["metrics"]["selected"]["internal_gear_index"] == 0
    assert res_direct["metrics"]["selected"]["internal_ratio"] == pytest.approx(1.0)
    assert res_direct["metrics"]["selected"]["ratio"] == pytest.approx(48 / 10)

    assert res_under["metrics"]["selected"]["internal_gear_index"] == 1
    assert res_under["metrics"]["selected"]["internal_ratio"] == pytest.approx(0.686)
    assert res_under["metrics"]["selected"]["ratio"] == pytest.approx((48 / 10) * 0.686)

    # Total gear range matches Classified's published 583% (40/10 / 0.686 = 583.09%)
    cat_out = res_under["catalog"]["internal_drive"]
    assert cat_out["id"] == "classified-powershift-hub-142-cd27"
    assert cat_out["gearing_status"] == "published"
    assert cat_out["calculated_range_percent"] == pytest.approx(583.09, abs=0.02)
    assert cat_out["status"] == "compatible"
    assert all(c["status"] == "compatible" for c in cat_out["checks"].values())

    # Exact Rust/Python parity on catalog & selected metrics
    assert res_under["catalog"] == py_under["catalog"]
    assert res_under["metrics"]["selected"] == pytest.approx(py_under["metrics"]["selected"])
    assert len(res_under["metrics"]["combinations"]) == len(py_under["metrics"]["combinations"])


def test_powershift_148_boost_and_9spline_compatible():
    boost_doc = _powershift_doc(
        hub_id="classified-powershift-hub-148-cd27",
        cassette_id="classified-cassette-12s-11-40",
        ring_teeth=32,
        cog_teeth=(11, 12, 13, 14, 15, 17, 19, 22, 25, 29, 34, 40),
        rear_old=148.0,
        rear_brake={"mount_family": "post_mount"},
        frame_fit={"rear_dropout": "closed_thru", "rear_axle": "thru_bolt", "ebike": False, "rear_torque_reaction": "classified_post_mount"},
    )
    boost_out = resolve_assembly(boost_doc)["drivetrain"]["catalog"]["internal_drive"]
    assert boost_out["status"] == "compatible"
    assert boost_out["calculated_range_percent"] == pytest.approx(530.08, abs=0.02)

    spline_doc = _powershift_doc(
        hub_id="classified-powershift-hub-142-9spline",
        cassette_id=None,
        ring_teeth=46,
        cog_teeth=(22,),
        rear_old=142.0,
        rear_brake={"mount_family": "flat_mount"},
        frame_fit={"rear_dropout": "closed_thru", "rear_axle": "thru_bolt", "ebike": False, "rear_torque_reaction": "classified_flat_mount", "rear_sprocket_interface": "9_spline"},
    )
    spline_out = resolve_assembly(spline_doc)["drivetrain"]["catalog"]["internal_drive"]
    assert spline_out["status"] == "compatible"
    assert spline_out["checks"]["cassette_pairing"]["status"] == "compatible"


def test_powershift_incompatibilities_and_unknowns():
    base_fit = {"rear_dropout": "closed_thru", "rear_axle": "thru_bolt", "ebike": False, "rear_torque_reaction": "classified_flat_mount"}

    # 1. Rear O.L.D. mismatch (142 hub on 148 rear wheel)
    bad_old = _powershift_doc(rear_old=148.0, rear_brake={"mount_family": "flat_mount"}, frame_fit=base_fit)
    out = resolve_assembly(bad_old)["drivetrain"]["catalog"]["internal_drive"]
    assert out["status"] == "incompatible"
    assert out["checks"]["rear_old"]["status"] == "incompatible"

    # 2. Legacy CD33 hub with 10T CD27-only cassette
    bad_cd33 = _powershift_doc(
        hub_id="classified-powershift-hub-142-cd33",
        cassette_id="classified-cassette-12s-10-40",
        rear_brake={"mount_family": "flat_mount"},
        frame_fit=base_fit,
    )
    out = resolve_assembly(bad_cd33)["drivetrain"]["catalog"]["internal_drive"]
    assert out["status"] == "incompatible"
    assert out["checks"]["cassette_pairing"]["status"] == "incompatible"

    # 3. Non-Classified standard HG cassette on Powershift hub
    bad_hg = _powershift_doc(
        cassette_id="shimano-cs-hg710-12",
        rear_brake={"mount_family": "flat_mount"},
        frame_fit=base_fit,
    )
    out = resolve_assembly(bad_hg)["drivetrain"]["catalog"]["internal_drive"]
    assert out["status"] == "incompatible"
    assert out["checks"]["cassette_pairing"]["status"] == "incompatible"

    # 4. Multi-speed cassette on 9-spline hub
    bad_spline = _powershift_doc(
        hub_id="classified-powershift-hub-142-9spline",
        cassette_id="classified-cassette-12s-11-34",
        rear_brake={"mount_family": "flat_mount"},
        frame_fit=base_fit,
    )
    out = resolve_assembly(bad_spline)["drivetrain"]["catalog"]["internal_drive"]
    assert out["status"] == "incompatible"
    assert out["checks"]["cassette_pairing"]["status"] == "incompatible"

    # 5. Chainring below 44T minimum on 142 mm hub
    bad_ring = _powershift_doc(ring_teeth=40, rear_brake={"mount_family": "flat_mount"}, frame_fit=base_fit)
    out = resolve_assembly(bad_ring)["drivetrain"]["catalog"]["internal_drive"]
    assert out["status"] == "incompatible"
    assert out["checks"]["front_chainring_min"]["status"] == "incompatible"

    # 6. E-bike on 148 mm hub (not approved) and e-bike 40T cog on 142 mm hub (max 34T)
    bad_ebike_148 = _powershift_doc(
        hub_id="classified-powershift-hub-148-cd27",
        rear_old=148.0,
        rear_brake={"mount_family": "post_mount"},
        frame_fit={**base_fit, "ebike": True},
    )
    assert resolve_assembly(bad_ebike_148)["drivetrain"]["catalog"]["internal_drive"]["checks"]["cassette_range_and_ebike"]["status"] == "incompatible"

    bad_ebike_142 = _powershift_doc(
        rear_brake={"mount_family": "flat_mount"},
        frame_fit={**base_fit, "ebike": True},
    )
    assert resolve_assembly(bad_ebike_142)["drivetrain"]["catalog"]["internal_drive"]["checks"]["cassette_range_and_ebike"]["status"] == "incompatible"

    # 7. Rim brake frame is incompatible
    bad_rim = _powershift_doc(
        rear_brake={"kind": "rim", "mount_family": "central"},
        frame_fit=base_fit,
    )
    assert resolve_assembly(bad_rim)["drivetrain"]["catalog"]["internal_drive"]["checks"]["brake_and_torque_support"]["status"] == "incompatible"

    # 8. Unknown interface data is NEVER silently treated as compatible
    unknown_doc = _powershift_doc(cassette_id=None, rear_brake=None, frame_fit=None)
    u_out = resolve_assembly(unknown_doc)["drivetrain"]["catalog"]["internal_drive"]
    assert u_out["status"] == "unknown"
    assert u_out["checks"]["axle_interface"]["status"] == "unknown"
    assert u_out["checks"]["cassette_pairing"]["status"] == "unknown"
    assert u_out["checks"]["cassette_range_and_ebike"]["status"] == "unknown"
    assert u_out["checks"]["brake_and_torque_support"]["status"] == "unknown"
    assert u_out == py_resolve_assembly(unknown_doc)["drivetrain"]["catalog"]["internal_drive"]


def test_powershift_validation_errors():
    with pytest.raises((NativeCoreError, ValueError), match="Unknown internal_drive"):
        doc = _powershift_doc(hub_id="classified-nonexistent")
        resolve_assembly(doc)
    with pytest.raises((NativeCoreError, ValueError), match="Unknown cassette"):
        doc = _powershift_doc(cassette_id="cassette-nonexistent")
        resolve_assembly(doc)
    with pytest.raises((NativeCoreError, ValueError), match="out of range"):
        doc = _powershift_doc(gear_index=2)
        resolve_assembly(doc)


def test_axle_diameter_and_dropout_are_checked_independently():
    fit = {"rear_dropout": "closed_thru", "rear_axle": "thru_bolt",
           "rear_torque_reaction": "classified_flat_mount", "ebike": False}
    for overrides, diameter in (
        ({"rear_dropout": "open"}, 12),
        ({}, 10),
        ({"rear_axle_diameter_mm": 12}, 10),
    ):
        doc = _powershift_doc(frame_fit={**fit, **overrides}, rear_axle_d=diameter,
                              rear_brake={"mount_family": "flat_mount"})
        result = resolve_assembly(doc)["drivetrain"]["catalog"]["internal_drive"]
        assert result["checks"]["axle_interface"]["status"] == "incompatible"
        assert result == py_resolve_assembly(doc)["drivetrain"]["catalog"]["internal_drive"]


def test_t_type_12_speed_is_a_separately_sourced_variant():
    records = {row["id"]: row for row in load_catalog()["components"]}
    standard = records["classified-cassette-12s-10-40"]
    t_type = records["classified-cassette-12s-10-40-t-type"]
    assert t_type["drivetrain"]["cassette_teeth"] == standard["drivetrain"]["cassette_teeth"]
    assert t_type["mass_g"] == 288 and standard["mass_g"] == 275
    assert t_type["field_sources"]["variant"] == ["classified-cassette-features"]
