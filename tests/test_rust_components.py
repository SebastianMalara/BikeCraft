"""Exercise native assembly and placement agreement beyond the baseline fixtures."""
import math
import random

import pytest

from test_core_contract import fixture, request
from test_rust_core import equivalent, native  # native supplies the session fixture


@pytest.mark.parametrize("name", ["assembly_flat", "assembly_drop"])
def test_varied_wheel_and_cockpit_parity(native, name):
    rng = random.Random(20261106)
    for i in range(40):
        document = fixture(name)
        document["assembly_version"] = [1, 1.0, True][i % 3]
        front, rear = (document["wheels"][position] for position in ("front", "rear"))
        front["tire_height_mm"] = rng.uniform(25, 70)
        rear.update(tire_height_mm=rng.uniform(25, 70), tire_basis="measured",
                    measurement_reference="test measurement")
        document["front_end"].update(
            stem_length_mm=str(rng.uniform(20, 160)),
            stem_angle_deg=rng.uniform(-30, 30),
            spacer_stack_mm=rng.choice([False, 10, 20]),
            drop_flare_deg=rng.uniform(0, 25),
        )
        assert equivalent(native, "assembly.solve", {"document": document})["ok"]
        edited = equivalent(native, "project.geometry", {
            "document": document,
            "wheel_changes": {"rear": {"tire_width_mm": rng.uniform(30, 55)}},
            "front_end_changes": {
                "handlebar_kind": rng.choice(["drop", "flat"]),
                "spacer_stack_mm": "0",
            },
        })
        assert edited["ok"], edited
        assert edited["result"]["document"]["assembly_version"] == 1
        assert edited["result"]["document"]["wheels"]["rear"]["tire_basis"] == "assumed"

        if i % 5 == 0:
            promoted = equivalent(native, "assembly.front_end", {
                "document": fixture("road"),
                "changes": {"stem_angle_deg": "6.5", "handlebar_kind": "drop"},
            })
            assert promoted["ok"], promoted


@pytest.mark.parametrize("facing", ["same", "opposed"])
def test_placement_parity_across_rotated_datums(native, facing):
    rng = random.Random(20261106)
    for _ in range(30):
        a, b = (rng.uniform(-math.pi, math.pi) for _ in range(2))
        source = {
            "name": "source",
            "origin_mm": [str(rng.uniform(-800, 800)) for _ in range(3)],
            "basis": "derived",
            "x_axis": [math.cos(a), math.sin(a), False],
        }
        target = {
            "name": "target",
            "origin_mm": [rng.uniform(-800, 800) for _ in range(3)],
            "basis": "measured",
            "source_ids": ["test datum"],
            "x_axis": [math.cos(b), 0, -math.sin(b)],
            "z_axis": [math.sin(b), 0, math.cos(b)],
        }
        result = equivalent(native, "component.place", {"request": {
            "source": source,
            "target": target,
            "roll_deg": rng.uniform(-360, 360),
            "offset_mm": rng.uniform(-100, 100),
            "facing": facing,
        }})
        assert result["ok"], result


@pytest.mark.parametrize(("group", "field", "value"), [
    ("rear", "hub_old_mm", 135),
    ("front", "hub_old_mm", 115),
    ("front_end", "stem_bar_clamp_diameter_mm", 25.4),
    ("front_end", "stem_steerer_clamp_diameter_mm", 31.8),
    ("front_end", "stem_length_mm", "NaN"),
])
def test_invalid_assembly_recovers(native, group, field, value):
    document = fixture("assembly_flat")
    part = document["front_end"] if group == "front_end" else document["wheels"][group]
    part[field] = value
    assert not equivalent(native, "assembly.solve", {"document": document})["ok"]
    assert native(request("assembly.solve", {"document": fixture("assembly_flat")}))["ok"]


def test_native_host_recovers_from_nonfinite_and_overflowed_placement(native):
    placement = {
        "source": {"name": "source", "origin_mm": [float("nan"), 0, 0], "basis": "proxy"},
        "target": {"name": "target", "origin_mm": [0, 0, 0], "basis": "proxy"},
        "roll_deg": 45,
    }
    payload = {"request": placement}
    result = native(request("component.place", payload))
    assert not result["ok"] and "result" not in result
    assert result["errors"][0]["code"] == "invalid_request"

    placement["source"]["origin_mm"] = [1.7e308, 1.7e308, 0]
    assert not equivalent(native, "component.place", payload)["ok"]
    placement["source"]["origin_mm"] = [10, 20, 30]
    assert equivalent(native, "component.place", payload)["ok"]


def test_catalog_stem_keeps_unpublished_values_and_persists(native):
    document = fixture('assembly_flat')
    snapshot = {'catalog_version': 1, 'id': 'test-stem', 'brand': 'Test', 'model': 'Stem',
                'variant': '95 mm', 'parameters': {'stem_length_mm': 95.0}}
    applied = native(request('component.catalog_apply', {
        'document': document, 'slot': 'stem', 'snapshot': snapshot,
    }))
    assert applied['ok'], applied
    updated = applied['result']['document']
    assert updated['front_end']['stem_length_mm'] == 95
    assert updated['front_end']['stem_clamp_height_mm'] == document['front_end']['stem_clamp_height_mm']
    assert updated['component_presets']['stem'] == snapshot
    reopened = equivalent(native, 'document.normalize', {'document': updated})
    assert reopened['result']['document']['component_presets']['stem'] == snapshot


def test_catalog_stem_refuses_incompatible_clamp(native):
    document = fixture('assembly_flat')
    snapshot = {'catalog_version': 1, 'id': 'test-stem', 'brand': 'Test', 'model': 'Stem',
                'variant': '31.7 mm', 'parameters': {'stem_bar_clamp_diameter_mm': 31.7}}
    result = native(request('component.catalog_apply', {
        'document': document, 'slot': 'stem', 'snapshot': snapshot,
    }))
    assert not result['ok']
    assert result['errors'][0]['message'] == 'Stem bar clamp diameter must match handlebar clamp diameter'
