"""Compare responses from the live Python FastMCP and Rust stdio servers."""

import asyncio
import base64
import hashlib
from copy import deepcopy
from dataclasses import dataclass
import json
from inspect import cleandoc
from math import dist
import os
from pathlib import Path
import subprocess
import sys
from contextlib import AsyncExitStack, asynccontextmanager
from datetime import datetime, timedelta

from jsonschema import Draft202012Validator, ValidationError
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.models import FrameSpec
from bikecraft.rear_triangle import defaults
from bikecraft.solidcraft import decode_result
from test_rust_core import assert_parity


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "tests" / "fixtures"
PARITY = FIXTURES / "mcp_parity"
BRAKE_TARGET = "brake_mount_check"
CAD_TARGET = "cad_build"
CAD_JOBS = "cad_jobs"
CAD_TASKS = "cad_tasks"
MOUNT_TASKS = {
    "project_task_mount_supplied_yoke", "project_task_mount_supplied_accessory",
    "project_task_mount_catalog_reference",
}
CATALOG = ROOT / "src" / "bikecraft" / "data" / "catalog.json"

RUST_PARTS_TOOLS = {
    "parts_kinds", "parts_list", "parts_get", "parts_validate",
    "parts_draft_create", "parts_draft_update", "parts_export",
    "parts_import_preview", "parts_import", "part_apply",
}


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def core_fixture(name):
    return load(FIXTURES / "core_contract" / "v1" / f"{name}.json")


def example(name):
    return load(ROOT / "examples" / f"{name}.json")


def serialized(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)


async def core_call(client, operation, **payload):
    result = await client.call_tool("core_execute", {"request": {
        "contract_version": 1, "operation": operation, "payload": payload,
    }})
    envelope = decode_result(result)
    assert envelope["ok"], (operation, envelope["errors"])
    return envelope["result"]


async def assert_document_stable(clients, document):
    for client in clients:
        result = await client.call_tool("project_geometry", {"document": document})
        assert serialized(decode_result(result)["document"]) == serialized(document)




@pytest.fixture(scope="module")
def binaries():
    if os.environ.get("BIKECRAFT_RUST_INTEGRATION") != "1":
        pytest.skip("Set BIKECRAFT_RUST_INTEGRATION=1 after building both Rust binaries")
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    extension = ".exe" if os.name == "nt" else ""
    paths = tuple(target / "release" / (name + extension) for name in ("bikecraft-cli", "bikecraft-core-cli"))
    assert all(path.is_file() for path in paths), (
        "Run cargo build --release --locked -p bikecraft-cli -p bikecraft-core-cli"
    )
    return paths


def python_env(binaries):
    return {**os.environ, "PYTHONPATH": str(ROOT / "src"), "BIKECRAFT_CORE_BINARY": str(binaries[1])}


@asynccontextmanager
async def session(command, args, env=None, cwd=ROOT):
    parameters = StdioServerParameters(command=str(command), args=args, env=env, cwd=cwd)
    async with stdio_client(parameters) as streams:
        async with ClientSession(*streams, read_timeout_seconds=timedelta(seconds=30)) as client:
            await client.initialize()
            yield client


async def golden_cases(python):
    async def value(tool, **args):
        return decode_result(await python.call_tool(tool, args))

    road = core_fixture("road")
    gravel = core_fixture("gravel")
    assembly = core_fixture("assembly_drop")
    seated = example("gravel-seating")
    frame = {"document": road}
    bike = {"document": assembly}
    fork = await value("assembly_front_end", **bike, changes={
        "suspension": {"travel_mm": 60, "compression_mm": 15},
    })
    equipped = await value("assembly_drivetrain", document=seated)
    cargo = await value("assembly_cargo", **bike, changes={"frame_bag": {}})
    wired = await value("assembly_cables", **bike, changes={"routes": [
        {"id": "front", "waypoints": [[400, 0, 620], [380, -30, 400]]},
    ]})
    template = (await value("project_template_extract", **frame, kind="geometry"))["template"]
    library = await value("component_library")
    extracted = await value("component_preset_extract", **bike, slot="stem", id="parity-stem", name="Test stem")
    preset = extracted["preset"]
    lab = (await value("drivetrain_lab_analyze"))["study"]
    datums = (await value("frame_interfaces", spec=road["geometry"]))["datums"]
    catalog = load(CATALOG)
    tube_code = catalog["tubes"][0]["code"]
    svg_pages = [{"document": road, "view": "top", "settings": {"language": "en"}}]
    bag = {"document": cargo["document"]}
    request = {"contract_version": 1, "request_id": "mcp-parity", "operation": "frame.solve", "payload": frame}

    cases = {
        "core_execute": {"request": request},
        "drivetrain_lab_analyze": {},
        "drivetrain_lab_export": {"study": lab, "format": "csv"},
        "drivetrain_lab_save": {**bike, "study": lab},
        "project_presets": {},
        "catalog_coverage": {},
        "component_library": {},
        "assembly_rack": {**bike, "changes": {}},
        "assembly_pump": {**bike, "changes": {}},
        "assembly_fenders": {**bike, "changes": {"front": {}}},
        "frame_bag_template": bag,
        "frame_bag_template_pdf": {**bag, "paper": "a4"},
        "assembly_cargo": {**bike, "changes": {"frame_bag": {}}},
        "assembly_cables": {**bike, "changes": None},
        "assembly_accessories": {**bike, "mounts": [{"id": "test", "tube": "seat_tube"}, {
            "id": "shifters", "equipment": "bosses", "trunnions": {"routing": "stops"},
            "placement": {"reference": "joint", "joint": "down_head_joint", "offset_mm": -120, "angle_deg": 90}}]},
        "project_rider": {"document": equipped["document"], "phase_deg": 15, "include_frames": True},
        "assembly_rider": {**bike, "configuration": {"avatar_basis": "example", "body_measurements": {
            "protocol": "bikecraft-body-v2", "provenance": "assisted", "inseam_mm": 840,
            "thigh_mm": 460, "shank_mm": 402, "shoulder_width_mm": 390}}},
        "project_fit": {**bike, "measurements": {"saddle_height": 720}},
        "project_fit_apply": {"document": seated, "target": "saddle_height", "measurements": {"saddle_height": 720}},
        "project_uci": {**frame, "profile": "uci-road-mass-2026-10-19"},
        "project_lean": {"document": equipped["document"], "side": "left", "angle_deg": 15},
        "project_template_extract": {**frame, "kind": "geometry"},
        "project_template_apply": {"document": gravel, "template": template},
        "project_appearance": {**frame, "appearance": {}},
        "project_evidence": {**frame, "changes": {"reach": {"basis": "measured", "reference": "Parity fixture"}}},
        "project_power_unit": frame,
        "project_tandem": {"document": example("tandem-reference-frame"),
                           "configuration": example("tandem-two-station-study")},
        "project_bakfiets": {"document": example("step-through-study"), "handlebar_deg": 32,
                            "configuration": example("bakfiets-long-john-study")},
        "project_longtail": {"document": example("longtail-559-406-frame"),
                             "configuration": example("longtail-559-406-study")},
        "project_boss_access": {**bike, "configuration": {"tool_radius_mm": 4, "approach_length_mm": 25}},
        "project_cable_steering": {"document": wired["document"], "configuration": {
            "moving_waypoints": {"front": [1]}, "from_deg": -10, "to_deg": 10, "step_deg": 10,
        }},
        "project_steering": {**bike, "angle_deg": 18, "analysis": "front"},
        "project_fork_steering_envelope": {"document": fork["document"], "max_step_mm": 20},
        "project_fork_travel": {"document": fork["document"], "max_step_mm": 12},
        "project_rear_triangle": frame,
        "component_preset_validate": {"preset": preset},
        "component_library_validate": {"library": {"library_version": library["library_version"], "presets": [preset]}},
        "component_preset_extract": {**bike, "slot": "stem", "id": "parity-stem", "name": "Test stem"},
        "component_preset_apply": {**bike, "slot": "stem", "preset": preset},
        "component_presets_inspect": bike,
        "front_stack_check": {**bike, "measurements": {
            "lower_headset_stack_mm": 12, "upper_headset_stack_mm": 15, "available_steerer_mm": 190,
        }},
        "assembly_front_end": {**bike, "changes": {"stem_length_mm": 100}},
        "assembly_seating": {**bike, "changes": {"post_setback_mm": 16}},
        "assembly_drivetrain": bike,
        "assembly_brakes": bike,
        "assembly_mass_properties": {**bike, "changes": {}},
        "project_size_run": {**frame, "action": "preview", "rules": {"base": "L", "source": "endurance_road"}},
        "project_use_variant": {**bike, "target": "touring", "rear_rack": True},
        "project_new": {"preset": "gravel", "name": "Parity"},
        "project_geometry": {**frame, "mode": "reach_stack", "values": {"reach": 400, "stack": 585}},
        "catalog_search": {"kind": "tube", "dimensions": [{"name": "od", "unit": "mm", "minimum": 35, "maximum": 36}]},
        "catalog_sources": {},
        "catalog_manifest": {},
        "tube_cut": {"code": tube_code, "length": 100, "trim_start": 20, "reverse": True},
        "frame_workshop": {**frame, "tilt_deg": 5, "output": "fixture_csv"},
        "frame_miter_cnc": {**frame, "joint": "top_head",
                            "machine": load(ROOT / "apps/bikecraft-egui/app/assets/cnc/miter-cnc-example.json")},
        "frame_miter": {**frame, "joint": "top_head", "output": "profile"},
        "frame_solve": {"spec": {"reach": 402}},
        "project_annotations": {**frame, "annotations": [{
            "id": "reach", "kind": "horizontal", "label": "Reach", "offset_mm": 55,
            "anchors": [{"kind": "datum", "datum": "bb"}, {"kind": "datum", "datum": "head_top"}],
        }, {
            "id": "note", "kind": "note", "label": "Reference", "offset_mm": 0,
            "anchors": [{"kind": "point", "x_mm": 385, "z_mm": 555}],
        }]},
        "drawing_sheet": {**frame, "paper": "a3", "scale": 10, "language": "en"},
        "drawing_dxf": {**frame, "view": "top"},
        "component_bom": {**bike, "components": ["stem"]},
        "drawing_pdf": {"pages": svg_pages},
        "drawing_batch": {"pages": svg_pages},
        "construction_fields": {},
        "construction_table": {"documents": [road, gravel]},
        "drawing_compare": {"current": road, "reference": gravel, "anchor": "rear_axle"},
        "photo_calibration": {"image_size_px": [1000, 500],
                              "source_points_px": [[0, 0], [500, 0]],
                              "target_points_mm": [[0, 0], [1000, 0]]},
        "morph_gif": {"start": road, "end": road, "frame_count": 2, "width_px": 160},
        "steering_gif": {**bike, "from_deg": -10, "to_deg": 10, "frame_count": 2, "width_px": 160},
        "rider_gif": {"document": equipped["document"], "phase_deg": 90, "frame_count": 4, "width_px": 240},
        "drawing_image": {**frame, "format": "bmp", "width_px": 200},
        "project_review": bike,
        "project_drawing": {**bike, "view": "top"},
        "frame_draw": {"spec": {"chainstay_layout": "tubular"}, "view": "top"},
        "assembly_solve": bike,
        "assembly_draw": {**bike, "view": "cockpit"},
        "geometry_import_bikegeocalc": {"source": (FIXTURES / "bikegeocalc" / "road.json").read_text(), "kind": "file"},
        "frame_connectivity": frame,
        "project_connectivity": {**frame, "kind": "frame"},
        "frame_interfaces": {"spec": {}},
        "component_place": {"request": {
            "source": {"name": "asset", "origin_mm": [0, 0, 0], "basis": "proxy"},
            "target": datums["head_bottom"],
        }},
        "spec_normalize": {"payload": {"reach": 402}},
        "spec_compare": {"before": road, "after": gravel},
    }
    extra = [
        ("catalog_search", {"query": "SHIMANO", "geometry_quality": "dimensioned"}),
        ("drawing_image", {**frame, "width_px": 120.0}),
        ("photo_calibration", {"image_size_px": [1000.0, 500.0],
                               "source_points_px": [[0, 0], [500, 0]],
                               "target_points_mm": [[0, 0], [1000, 0]]}),
        ("assembly_rack", {**bike, "changes": None}),
        ("assembly_rider", {**bike, "configuration": None}),
        ("project_appearance", {**frame, "appearance": example("appearance-study")}),
        ("project_rider", {"document": equipped["document"], "configuration": cases["assembly_rider"]["configuration"]}),
        ("frame_workshop", frame),
        ("frame_workshop", {**frame, "head_allowance_mm": [1, 2.5],
                            "bb_allowance_mm": [0.5, 1.5], "output": "cutlist_csv"}),
        ("frame_workshop", {**frame, "stock": {"kerf_mm": 1, "pieces": []},
                            "output": "stock_csv"}),
        ("frame_miter", {**frame, "joint": "top_head", "output": "pdf", "paper": "a3"}),
        ("frame_miter", {**frame, "joint": "seat_bb", "output": "pdf", "paper": "a4"}),
        ("frame_bag_template_pdf", bag),
        ("project_connectivity", {"document": example("general-graph-study")}),
        ("geometry_import_bikegeocalc", {
            "source": (FIXTURES / "bikegeocalc" / "touring.url").read_text(), "kind": "link",
        }),
        ("core_execute", {"request": {**request, "operation": "unknown"}}),
    ]
    return cases, extra


def resolve_arguments(value):
    if isinstance(value, dict):
        if value.keys() == {"$json_string"}:
            return json.dumps(resolve_arguments(value["$json_string"]))
        if value.keys() == {"$base64_file"}:
            return base64.b64encode((ROOT / value["$base64_file"]).read_bytes()).decode("ascii")
        if value.keys() == {"$text_file"}:
            return (ROOT / value["$text_file"]).read_text(encoding="utf-8")
        if value.keys() in ({"$file"}, {"$file", "$path"}):
            selected = load(ROOT / value["$file"])
            for key in value.get("$path", []):
                selected = selected[key]
            return selected
        return {key: resolve_arguments(item) for key, item in value.items()}
    if isinstance(value, list):
        return [resolve_arguments(item) for item in value]
    return value


def assert_shape(actual, expected, path=()):
    if type(expected) in (float, int):
        assert type(actual) in (float, int), path
    else:
        assert type(actual) is type(expected), path
    if isinstance(expected, dict):
        assert actual.keys() == expected.keys(), path
        for key in expected:
            assert_shape(actual[key], expected[key], (*path, key))
    elif isinstance(expected, list):
        assert len(actual) == len(expected), path
        for index, value in enumerate(expected):
            assert_shape(actual[index], value, (*path, index))


def assert_bbox(actual, expected, path):
    for box in (actual, expected):
        assert isinstance(box, list) and len(box) == 2, path
        assert all(isinstance(corner, list) and len(corner) == 3 for corner in box), path
        assert all(type(value) in (float, int) for corner in box for value in corner), path
        assert all(high >= low for low, high in zip(*box)), path
    expected_extents = [high - low for low, high in zip(*expected)]
    actual_extents = [high - low for low, high in zip(*actual)]
    assert actual_extents == pytest.approx(expected_extents, rel=0.001, abs=0), path
    corner_tolerance = 0.001 * dist(*expected)
    assert all(dist(first, second) <= corner_tolerance
               for first, second in zip(actual, expected)), path


def assert_cad_metric(actual, expected, path):
    if path and path[-1] in {"bbox", "bbox_mm"}:
        assert_bbox(actual, expected, path)
    elif isinstance(expected, dict):
        assert expected, path
        for key in expected:
            assert_cad_metric(actual[key], expected[key], (*path, key))
    elif isinstance(expected, list):
        assert expected, path
        for index, value in enumerate(expected):
            assert_cad_metric(actual[index], value, (*path, index))
    else:
        assert type(expected) in (float, int), path
        assert actual == pytest.approx(expected, rel=0.001, abs=0), path


def assert_fixture_parity(actual, expected, fixture):
    mode = fixture["mode"]
    assert mode in {"exact", "tolerance", "contract", "distinct_error"}, f"Unknown parity mode {mode!r}"
    if mode == "distinct_error":
        assert fixture["error"] is True
        assert fixture["rust_error"] != fixture["python_error"]
        assert actual == fixture["rust_error"]
        assert expected == fixture["python_error"]
        return
    assert_shape(actual, expected)
    if mode == "exact":
        assert_parity(actual, expected)
    elif mode == "tolerance":
        metrics = fixture["metrics"]
        assert metrics, "Tolerance fixtures must select at least one CAD metric"
        for path in metrics:
            actual_metric, expected_metric = actual, expected
            for key in path:
                actual_metric, expected_metric = actual_metric[key], expected_metric[key]
            assert_cad_metric(actual_metric, expected_metric, tuple(path))


@pytest.mark.parametrize("mode,actual,expected,passes", [
    ("exact", {"value": 2.0}, {"value": 2}, True),
    ("exact", {"value": 2}, {"value": 3}, False),
    ("contract", {"value": [7, "rust"]}, {"value": [2, "python"]}, True),
    ("contract", {"value": [1]}, {"value": [True]}, False),
    ("tolerance", {"value": {"bbox": [[0, 0, 0.0000001], [12.01, 8, 1]], "volume": 1000.9}},
     {"value": {"bbox": [[0, 0, 0], [12, 8, 1]], "volume": 1000}}, True),
    ("tolerance", {"value": {"bbox": [[0, 0, 0], [12, 8, 1.002]], "volume": 1000}},
     {"value": {"bbox": [[0, 0, 0], [12, 8, 1]], "volume": 1000}}, False),
    ("tolerance", {"value": {"bbox": [[0.02, 0, 0], [12.02, 8, 1]], "volume": 1000}},
     {"value": {"bbox": [[0, 0, 0], [12, 8, 1]], "volume": 1000}}, False),
    ("tolerance", {"value": {"bbox": [[0, 0, 0], [12, 8, 1]], "volume": 1001.1}},
     {"value": {"bbox": [[0, 0, 0], [12, 8, 1]], "volume": 1000}}, False),
])
def test_fixture_comparison_modes(mode, actual, expected, passes):
    fixture = {"mode": mode, "metrics": [["value", "bbox"], ["value", "volume"]]}
    if passes:
        assert_fixture_parity(actual, expected, fixture)
    else:
        with pytest.raises(AssertionError):
            assert_fixture_parity(actual, expected, fixture)


def python_session(binaries, preset_dir=None):
    env = python_env(binaries)
    if preset_dir is not None:
        env["BIKECRAFT_PRESET_DIR"] = str(preset_dir)
        env["BIKECRAFT_OUTPUT_DIR"] = str(preset_dir)
    return session(sys.executable, ["-c", "from bikecraft.server import mcp; mcp.run()"], env)


def rust_session(binaries, preset_dir=None):
    args = ["--catalog-file", str(CATALOG), "mcp"]
    env = None
    if preset_dir is not None:
        args += ["--allow-path", str(preset_dir)]
        env = {**os.environ, "BIKECRAFT_PRESET_DIR": str(preset_dir),
               "BIKECRAFT_DATA_DIR": str(preset_dir)}
    return session(binaries[0], args, env)


def preset_save_result(result):
    saved = fixture_result(result, False)
    path = Path(saved.pop("path"))
    assert path.is_absolute()
    assert path.name == f"{saved['id']}.json"
    return saved


@pytest.mark.asyncio
async def test_port_ledger_matches_live_tools(binaries):
    async with python_session(binaries) as python, rust_session(binaries) as rust:
        python_names = {tool.name for tool in (await python.list_tools()).tools}
        rust_names = {tool.name for tool in (await rust.list_tools()).tools}

    assert_port_ledger(load(PARITY / "ledger.json"), python_names, rust_names, PARITY)


@pytest.mark.asyncio
async def test_rust_only_tools_have_parity_goldens(binaries):
    async with python_session(binaries) as python, rust_session(binaries) as rust:
        python_names = {tool.name for tool in (await python.list_tools()).tools}
        rust_names = {tool.name for tool in (await rust.list_tools()).tools}
    golden = load(ROOT / "crates" / "bikecraft-cli" / "tests" / "core_tools" / "golden.json")
    ledger = load(PARITY / "ledger.json")
    merged = {entry["target"] for entry in ledger.values()
              if entry["decision"] == "merge" and entry["status"] == "done"}
    cad = cad_tools()
    assert rust_names - python_names - RUST_PARTS_TOOLS == golden.keys() | merged | (cad - python_names)


def cad_tools(*targets):
    """Rust tools verified against SolidCraft fixtures instead of live Python calls."""
    return {load(path)["rust_tool"] for target in targets or (CAD_TARGET, CAD_JOBS, CAD_TASKS)
            for path in (PARITY / target).glob("*.json")}


def fixture_pairs(root):
    pairs = set()
    for path in root.glob("*/*.json"):
        if path.parent.name == "inputs":
            continue
        fixture = load(path)
        directory = path.parent.name
        pairs.add((fixture.get("python_tool", directory), fixture.get("rust_tool", directory)))
    return pairs


def assert_port_ledger(ledger, python_names, rust_names, parity_dir):
    missing = python_names - rust_names - ledger.keys()
    assert not missing, f"Python-only tools missing from the port ledger: {sorted(missing)}"
    removed = {name for name, entry in ledger.items() if entry.get("python_removed")}
    unknown = ledger.keys() - python_names - removed
    assert not unknown, f"Unknown Python tools in the port ledger: {sorted(unknown)}"
    assert not removed & python_names, f"Retired tools remain registered in Python: {sorted(removed & python_names)}"
    pairs = fixture_pairs(parity_dir)
    for name, entry in ledger.items():
        assert entry["decision"] in {"port", "merge", "retire"}, name
        assert entry["status"] in {"pending", "done"}, name
        assert entry["lane"] in {f"L{lane}" for lane in range(2, 15)}, name
        if name in removed:
            assert (entry["decision"], entry["status"]) == ("retire", "done"), name
        if entry["decision"] == "retire":
            assert entry["target"] is None, name
            if entry["status"] == "done":
                assert name not in rust_names, f"Retired tool is registered in Rust: {name}"
        else:
            assert isinstance(entry["target"], str) and entry["target"], name
            if entry["status"] == "done":
                target = entry["target"]
                assert target in rust_names, f"{name} has no Rust target: {target}"
                assert (name, target) in pairs, f"{name} needs a parity fixture for {target}"
                if entry["decision"] == "merge":
                    assert name not in rust_names, f"Merged tool remains registered in Rust: {name}"


@pytest.mark.parametrize("decision,target", [("port", "legacy"), ("merge", "replacement")])
def test_done_ledger_entry_requires_matching_fixture(tmp_path, decision, target):
    ledger = {"legacy": {"decision": decision, "lane": "L2", "status": "done", "target": target}}
    with pytest.raises(AssertionError, match="legacy needs a parity fixture"):
        assert_port_ledger(ledger, {"legacy"}, {target}, tmp_path)
    fixtures = tmp_path / "legacy"
    fixtures.mkdir()
    fixture = fixtures / "case.json"
    fixture.write_text('{"rust_tool": "unrelated"}', encoding="utf-8")
    with pytest.raises(AssertionError, match="legacy needs a parity fixture"):
        assert_port_ledger(ledger, {"legacy"}, {target}, tmp_path)
    fixture.write_text(json.dumps({"rust_tool": target}), encoding="utf-8")
    assert_port_ledger(ledger, {"legacy"}, {target}, tmp_path)


def test_port_ledger_rejects_unknown_python_tool(tmp_path):
    ledger = {"typo": {"decision": "port", "lane": "L2", "status": "pending", "target": "typo"}}
    with pytest.raises(AssertionError, match="Unknown Python tools.*typo"):
        assert_port_ledger(ledger, set(), set(), tmp_path)


def test_port_ledger_checks_removed_tools_stay_retired(tmp_path):
    ledger = {"legacy": {"decision": "retire", "lane": "L7", "status": "done",
                         "target": None, "python_removed": True}}
    assert_port_ledger(ledger, set(), set(), tmp_path)
    with pytest.raises(AssertionError, match="remain registered in Python.*legacy"):
        assert_port_ledger(ledger, {"legacy"}, set(), tmp_path)
    with pytest.raises(AssertionError, match="registered in Rust.*legacy"):
        assert_port_ledger(ledger, set(), {"legacy"}, tmp_path)


def test_rust_catalog_schema_matches_python_validation_keywords():
    from bikecraft.catalog_schema import Catalog

    def validation_keywords(schema):
        if not isinstance(schema, dict):
            return schema
        result = {}
        for keyword, value in schema.items():
            if keyword in {"title", "default", "description"}:
                continue
            if keyword in {"$defs", "properties", "patternProperties", "dependentSchemas"}:
                # These keys name subschemas. Keep field names such as Source.title.
                value = {name: validation_keywords(item) for name, item in value.items()}
            elif keyword in {"allOf", "anyOf", "oneOf", "prefixItems"}:
                value = [validation_keywords(item) for item in value]
            elif keyword in {"additionalProperties", "contains", "else", "if", "items", "not",
                             "propertyNames", "then"}:
                value = validation_keywords(value)
            result[keyword] = value
        return result

    schema = load(ROOT / "crates" / "bikecraft-cli" / "src" / "catalog.schema.json")
    assert schema == validation_keywords(Catalog.model_json_schema())


def assert_shared_schema(tool, reference, *, cad_build=False, cad_job=False, cad_task=False):
    schema = tool.model_dump(exclude={"description"})
    expected = reference.model_dump(exclude={"description"})
    # Allow the portable parts fields only when an older Python schema does
    # not advertise them. Current shared schemas must match their declarations.
    definitions = schema["inputSchema"].get("$defs", {})
    python_definitions = expected["inputSchema"].get("$defs", {})
    if "FrameSpec" in definitions and "parts_used" not in python_definitions.get("FrameSpec", {}).get("properties", {}):
        assert definitions["FrameSpec"]["properties"].pop("parts_used")["type"] == "object"
    if "TubeAssignment" in definitions and "revision" not in python_definitions.get("TubeAssignment", {}).get("properties", {}):
        revision = definitions["TubeAssignment"]["properties"].pop("revision")
        assert revision["type"] == ["integer", "null"]
    if cad_build:
        properties = expected["inputSchema"]["properties"]
        properties["output_dir"] = {"type": "string", "title": "Output Dir", "minLength": 1}
        if tool.name in {"frame_build", "document_build", "assembly_build"}:
            properties["cope_tube_ends"] = {"type": "boolean", "title": "Cope Tube Ends"}
            properties["miter_joints"]["anyOf"].append({"type": "boolean"})
        if tool.name == "document_build":
            properties["document"] = {
                "anyOf": [properties["document"], {"type": "object", "required": ["assembly_version"]}]
            }
    if cad_task and tool.name in MOUNT_TASKS:
        expected["inputSchema"]["properties"]["output_dir"] = {
            "type": "string", "title": "Output Dir", "minLength": 1}
    if cad_job and tool.name == "build_job_start":
        properties = expected["inputSchema"]["properties"]
        properties["cope_tube_ends"] = {"type": "boolean", "title": "Cope Tube Ends"}
        properties["miter_joints"]["anyOf"].append({"type": "boolean"})
    assert schema == expected, tool.name
    if not (cad_build or cad_job or cad_task):
        assert cleandoc(tool.description) == cleandoc(reference.description), tool.name


def fixture_result(result, expected_error):
    assert bool(result.isError) is expected_error, result.content[0].text
    if expected_error:
        return "\n".join(item.text for item in result.content if item.type == "text")
    return decode_result(result)


def assert_cad_bodies(bodies, reference, mode):
    # Python builds the attached sections the Rust plan lists in `omitted`.
    expected = {name: body for name, body in reference["bodies"].items()
                if name not in reference.get("python_only", [])}
    names = reference["names"]
    mapped = [names.get(body["name"], body["name"]) for body in bodies]
    assert len(mapped) == len(expected)
    assert set(mapped) == expected.keys()
    if mode == "tolerance":
        for body, name in zip(bodies, mapped):
            actual = {"volume_mm3": body["reopened_volume_mm3"], "bbox": body["reopened_bounds_mm"]}
            assert_fixture_parity(actual, expected[name], {"mode": mode, "metrics": [["volume_mm3"], ["bbox"]]})
    else:
        assert mode == "contract"
        assert all(isinstance(body["kind"], str) for body in bodies)


# The start of each limitation Python adds for a section.
SECTION_LIMITATIONS = {
    "seating": ("Saddle shell is a loft",),
    "drivetrain": ("Chainrings and cogs are hollow", "Declared chainring bolt heads", "Shoes and cleats",
                   "The rear derailleur uses", "The front derailleur uses"),
    "brakes": ("Disc brake track", "Rim brake pads", "Rear brake hardware"),
    "fenders": ("Fender shells and optional stays",),
    "pump": ("The frame pump uses",),
    "rack": ("The rear rack is",),
    "cargo": ("Cargo uses rigid study",),
}


def assert_python_limitations(result, python):
    """Python's limitations, in its words and order, without the lines of the sections Rust left out;
    Rust then names those sections."""
    ours, omitted = result["limitations"], result["omitted"]
    common = len(ours) - bool(omitted)
    left_out = tuple(start for section in omitted for start in SECTION_LIMITATIONS[section])
    assert ours[:common] == [line for line in python if not line.startswith(left_out)]
    assert common > 0
    if omitted:
        assert ours[common] == f"Attached sections the CAD plan does not model are left out: {', '.join(omitted)}."


def assert_python_build_response(result, report, reference):
    """The Rust build reports what Python's report does, under Python's body names."""
    assert not reference["names"], "the two builds name their bodies alike"
    response = reference["response"]
    assert result["body_count"] + len(reference["python_only"]) == response["body_count"]
    assert result["warnings"] == response["warnings"]
    assert_python_limitations(result, response["limitations"])
    assert result.get("miter_joints") == response.get("miter_joints")
    # Every body Python builds and Rust leaves out is a body of an omitted section.
    by_section = reference["python_only_by_section"]
    assert list(by_section) == result["omitted"]
    assert sorted(name for names in by_section.values() for name in names) == reference["python_only"]
    assert all(names and all(name.startswith(section + "_") for name in names)
               for section, names in by_section.items())
    # Each solved power-unit box was checked against its solid, as Python's `power_unit_checks`.
    checks = reference.get("power_unit_checks", [])
    assert result.get("power_unit_checks", []) == report.get("power_unit_checks", [])
    assert [row["body"] for row in result.get("power_unit_checks", [])] == [row["body"] for row in checks]
    for ours, theirs in zip(result.get("power_unit_checks", []), checks):
        assert ours["passed"] and theirs["passed"]
        assert ours["expected_volume_mm3"] == pytest.approx(theirs["expected_volume_mm3"], rel=1e-9)
        for edge in ("min", "max"):
            assert ours["expected_bbox_mm"][edge] == pytest.approx(theirs["expected_bbox_mm"][edge], abs=1e-6)


def read_cad_bundle(result, output):
    folder = Path(result["directory"])
    assert result["status"] == "complete"
    assert folder.parent == output.resolve(strict=True)
    assert Path(result["step"]) == folder / "frame.step"
    manifest = load(folder / "manifest.json")
    artifacts = manifest["artifacts"]
    expected = {"document.json", "plan.json", "frame.step", "validation.json"}
    assert {path.name for path in folder.iterdir()} == expected | {"manifest.json"}
    assert artifacts.keys() == expected
    assert manifest["kind"] == result["kind"]
    assert manifest["document_sha256"] == artifacts["document.json"]["sha256"]
    for name in expected:
        data = (folder / name).read_bytes()
        assert artifacts[name] == {"sha256": hashlib.sha256(data).hexdigest(), "bytes": len(data)}
    assert (folder / "frame.step").read_bytes().startswith(b"ISO-10303-21;")
    return load(folder / "validation.json")


@pytest.mark.asyncio
async def test_packaged_cad_tools_match_python_solidcraft_fixtures(tmp_path):
    binary = os.environ.get("BIKECRAFT_CAD_CLI")
    if not binary:
        pytest.skip("Set BIKECRAFT_CAD_CLI to the packaged native STEP-enabled CLI")
    binary = Path(binary).resolve(strict=True)
    home = tmp_path / "home"
    output = tmp_path / "output"
    home.mkdir()
    output.mkdir()
    env = {**os.environ, "HOME": str(home), "USERPROFILE": str(home), "BIKECRAFT_OUTPUT_DIR": str(output)}
    fixtures = {path.stem: load(path) for path in (PARITY / CAD_TARGET).glob("*.json")}
    frame = resolve_arguments(fixtures["frame_build"]["arguments"])
    async with session(binary, ["mcp"], env, cwd=home) as denied:
        result = await denied.call_tool("frame_build", frame)
        assert "--allow-path" in fixture_result(result, True)
        assert not list(output.iterdir())
    async with session(binary, ["mcp", "--allow-path", str(output)], env, cwd=home) as rust:
        installed = {tool.name for tool in (await rust.list_tools()).tools}
        assert {item["rust_tool"] for item in fixtures.values()} <= installed
        assert not {"frame_plan", "freecad_build", "freecad_step"} & installed
        outside = tmp_path / "outside"
        refused = await rust.call_tool("frame_build", frame | {"output_dir": str(outside)})
        assert "outside the allowed directories" in fixture_result(refused, True)
        assert not outside.exists()
        refused = await rust.call_tool("frame_build", frame | {"miter_joints": ["top_head"]})
        assert "Partial or unsupported miter selection" in fixture_result(refused, True)
        assert not list(output.iterdir())

        for fixture in (fixtures[key] for key in sorted(fixtures)):
            name = fixture["rust_tool"]
            arguments = resolve_arguments(fixture["arguments"])
            reference = load(ROOT / fixture["reference"])
            result = fixture_result(await rust.call_tool(name, arguments), False)
            if name == "project_cad_plan":
                assert result["profile"] == "frame"
                assert_cad_bodies(result["bodies"], reference, fixture["mode"])
                continue
            if name == "project_cad_step":
                assert result["step"].startswith("ISO-10303-21;")
                report = result["report"]
                single = fixture_result(await rust.call_tool(name, arguments | {"body_name": "top_tube"}), False)
                assert [body["name"] for body in single["report"]["bodies"]] == ["top_tube"]
            else:
                report = read_cad_bundle(result, output)
                assert result["bodies"] == [body["name"] for body in report["bodies"]]
                assert result["body_count"] == report["solid_count"]
                assert result["omitted"] == report.get("omitted", []) == reference.get("omitted", [])
            assert report["units"] == "mm"
            assert_cad_bodies(report["bodies"], reference, fixture["mode"])
            if name in {"power_unit_build", "assembly_build"}:
                assert_python_build_response(result, report, reference)
        assert len(list(output.iterdir())) == sum(
            item["rust_tool"] not in {"project_cad_plan", "project_cad_step"} for item in fixtures.values())


# What the Rust response adds to Python's, per tool (docs/MCP.md, "Python's reports").
RUST_RESPONSE_EXTRAS = {"kind", "bodies", "profile", "omitted", "total_reopened_volume_mm3"}
# The messages a failed Rust build tool gives, in place of Python's exception text; an input
# its schema rejects gets Python's own "tool failed" text.
REJECTIONS = {
    "BikeCraft tool failed. Check the inputs or local server log and retry.",
    "The native core rejected the request. Check the input document and tool parameters.",
    "The geometry could not be resolved. Check the dimensions and component choices.",
    "Could not publish a validated CAD build. Check the output directory and try again.",
}


@pytest.mark.asyncio
async def test_packaged_build_tools_match_python_responses_and_errors(tmp_path):
    binary = os.environ.get("BIKECRAFT_CAD_CLI")
    if not binary:
        pytest.skip("Set BIKECRAFT_CAD_CLI to the packaged native STEP-enabled CLI")
    binary = Path(binary).resolve(strict=True)
    home = tmp_path / "home"
    outputs = {"rust": tmp_path / "rust", "python": tmp_path / "python"}
    home.mkdir()
    for folder in outputs.values():
        folder.mkdir()
    rust_env = {**os.environ, "HOME": str(home), "USERPROFILE": str(home),
                "BIKECRAFT_OUTPUT_DIR": str(outputs["rust"])}
    python_env = {**os.environ, "PYTHONPATH": str(ROOT / "src"),
                  "BIKECRAFT_OUTPUT_DIR": str(outputs["python"]),
                  "BIKECRAFT_PRESET_DIR": str(outputs["python"] / "presets")}
    fixtures = {path.stem: load(path) for path in (PARITY / CAD_TARGET).glob("*.json")}
    power_unit = resolve_arguments(fixtures["power_unit_build"]["arguments"])
    assembly = {"document": load(ROOT / "examples" / "albarda-custom-assembly.json")}
    massed = {"document": load(ROOT / "examples" / "gravel-mass.json")}
    cut = assembly | {"miter_joints": ["top_seat", "top_head", "down_head", "down_bb_seat"]}
    async with session(sys.executable, ["-c", "from bikecraft.server import mcp; mcp.run()"], python_env) as python:
        async with session(binary, ["mcp", "--allow-path", str(outputs["rust"])], rust_env, cwd=home) as rust:
            for tool, arguments in (("power_unit_build", power_unit), ("assembly_build", assembly),
                                    ("assembly_build", massed)):
                theirs = fixture_result(await python.call_tool(tool, arguments), False)
                ours = fixture_result(await rust.call_tool(tool, arguments), False)
                label = f"{tool} {sorted(arguments)}"
                assert ours["status"] == theirs["status"] == "complete", label
                extras = RUST_RESPONSE_EXTRAS | ({"power_unit_checks"} if tool == "power_unit_build" else set())
                assert set(ours) - set(theirs) == extras, label
                # Python writes the mass report and bill of materials of an assembly with mass
                # properties; the Rust tools leave them to `assembly_mass_properties` and `component_bom`.
                mass = {"mass_report", "bom"} & set(theirs)
                assert mass in (set(), {"mass_report", "bom"}) and (tool == "assembly_build" or not mass), label
                assert set(theirs) - set(ours) == {"native"} | mass, label
                assert ours["warnings"] == theirs["warnings"], label
                assert ours.get("miter_joints") == theirs.get("miter_joints"), label
                assert_python_limitations(ours, theirs["limitations"])
                omitted_bodies = ours["omitted"]
                if not omitted_bodies:
                    assert ours["body_count"] == theirs["body_count"], label
                else:
                    assert ours["body_count"] < theirs["body_count"], label
                assert ours["bodies"] == [body["name"] for body in load(Path(ours["directory"]) / "validation.json")["bodies"]]
                assert set(ours["bodies"]) <= set(
                    body["name"] for body in load(Path(theirs["directory"]) / "measurements.json")["bodies"]), label

            # Python refuses a selection with a joint it cannot cut completely (this frame has
            # no complete `top_seat` template); Rust cuts the other three, names the plain end
            # in `limitations` and lists only the joints it cut.
            assert fixture_result(await python.call_tool("assembly_build", cut), True)
            coped = fixture_result(await rust.call_tool("assembly_build", cut), False)
            assert coped["miter_joints"] == ["top_head", "down_head", "down_bb_seat"]
            assert any(text.startswith("top_seat: no complete miter template") for text in coped["limitations"])

            # Both servers refuse the same invalid inputs; Rust names no detail of the refusal.
            bad_battery = power_unit | {"configuration": power_unit["configuration"] | {"battery_mount": "rear_rack"}}
            bad_assembly = {"document": {"assembly_version": 1}}
            for tool, arguments in (("power_unit_build", bad_battery), ("assembly_build", bad_assembly),
                                    ("assembly_build", {"document": assembly["document"] | {"wheels": {}}})):
                refused_theirs = fixture_result(await python.call_tool(tool, arguments), True)
                refused_ours = fixture_result(await rust.call_tool(tool, arguments), True)
                assert refused_theirs, (tool, arguments)
                assert refused_ours in REJECTIONS, refused_ours
            # Python builds a partial selection; the Rust tools cut all four ends or none.
            partial = fixture_result(await rust.call_tool(
                "assembly_build", assembly | {"miter_joints": ["top_head"]}), True)
            assert "Partial or unsupported miter selection" in partial
            assert len(list(outputs["rust"].iterdir())) == 4, "a refused build writes no folder"


async def finished_job(server, job_id):
    for _ in range(18000):
        job = fixture_result(await server.call_tool("build_job_status", {"job_id": job_id}), False)
        if job["status"] in {"complete", "failed", "cancelled", "interrupted"}:
            return job
        await asyncio.sleep(0.05)
    raise AssertionError(f"Job {job_id} did not finish")


def read_job_bundle(job, output):
    folder = Path(job["result"]["directory"])
    assert job["status"] == "complete", job
    assert folder == output.resolve(strict=True) / "jobs" / job["job_id"] / f"attempt-{job['attempt']:04d}"
    manifest = folder / "manifest.json"
    assert job["manifest_sha256"] == hashlib.sha256(manifest.read_bytes()).hexdigest()
    request = folder.parent / "request.json"
    assert job["input_sha256"] == hashlib.sha256(request.read_bytes()).hexdigest()
    bound = load(manifest)
    assert {key: bound[key] for key in ("job_id", "attempt", "input_sha256", "identity", "kind")} == {
        key: job[key] for key in ("job_id", "attempt", "input_sha256", "identity", "kind")}
    return read_cad_bundle(job["result"], folder.parent)


@pytest.mark.asyncio
async def test_packaged_cad_jobs_match_python_solidcraft_fixtures(tmp_path):
    binary = os.environ.get("BIKECRAFT_CAD_CLI")
    if not binary:
        pytest.skip("Set BIKECRAFT_CAD_CLI to the packaged native STEP-enabled CLI")
    binary = Path(binary).resolve(strict=True)
    home = tmp_path / "home"
    output = tmp_path / "output"
    home.mkdir()
    output.mkdir()
    env = {**os.environ, "HOME": str(home), "USERPROFILE": str(home), "BIKECRAFT_OUTPUT_DIR": str(output)}
    env.pop("BIKECRAFT_BUILD_TIMEOUT_SECONDS", None)
    fixtures = {path.stem: load(path) for path in (PARITY / CAD_JOBS).glob("*.json")}
    async with session(binary, ["mcp", "--allow-path", str(output)], env, cwd=home) as rust:
        installed = {tool.name for tool in (await rust.list_tools()).tools}
        assert {fixture["rust_tool"] for fixture in fixtures.values()} <= installed
        retired = await rust.call_tool("build_job_start", resolve_arguments(
            fixtures["build_job_start"]["arguments"]) | {"source_job_id": "0" * 32})
        assert "source_job_id is retired" in fixture_result(retired, True)
        started = {}
        for name, fixture in sorted(fixtures.items()):
            if "job" not in fixture:
                result = await rust.call_tool(fixture["rust_tool"], resolve_arguments(fixture["arguments"]))
                started[name] = fixture_result(result, False)["job_id"]
        jobs = {}
        for name, job_id in started.items():
            fixture = fixtures[name]
            jobs[name] = job = await finished_job(rust, job_id)
            report = read_job_bundle(job, output)
            assert job["result"]["bodies"] == [body["name"] for body in report["bodies"]]
            if "reference" in fixture:
                assert_cad_bodies(report["bodies"], load(ROOT / fixture["reference"]), fixture["mode"])
            else:
                assert report["bodies"] and all(body["reopened_volume_mm3"] > 0 for body in report["bodies"])
        assert jobs["build_job_start"]["job_id"] == hashlib.sha256(b"parity-frame").hexdigest()[:32]

        for name, fixture in sorted(fixtures.items()):
            if "job" not in fixture:
                continue
            job = jobs[fixture["job"]]
            arguments = resolve_arguments(fixture["arguments"]) | {"job_id": job["job_id"]}
            result = fixture_result(await rust.call_tool(fixture["rust_tool"], arguments), False)
            if name == "build_job_bodies":
                assert result == {"result": job["result"]["bodies"]}
            elif name == "build_job_body_step":
                assert result["filename"] == f"{arguments['body']}.step"
                step = base64.b64decode(result["content_base64"])
                assert step.startswith(b"ISO-10303-21;") and b"SI_UNIT(.MILLI.,.METRE.)" in step.upper()
            else:
                # A complete job stays as it is: status, cancel and retry return it.
                assert result == job | {"updated_at": result["updated_at"]}
        assert {path.name for path in (output / "jobs").iterdir() if not path.name.startswith(".")} == {
            job["job_id"] for job in jobs.values()}


def near(actual, expected, rel=1e-3, absolute=1e-6):
    if isinstance(expected, list):
        assert len(actual) == len(expected), (actual, expected)
        for left, right in zip(actual, expected):
            near(left, right, rel, absolute)
    else:
        assert actual == pytest.approx(expected, rel=rel, abs=absolute), (actual, expected)


def assert_measurement(actual, expected):
    for key in ("status", "closed_body_count"):
        assert actual[key] == expected[key], key
    for key in ("volume_mm3", "size_mm", "max_size_error_mm"):
        near(actual[key], expected[key], absolute=1e-3)
    for corner in ("min", "max"):
        near(actual["bbox_mm"][corner], expected["bbox_mm"][corner], absolute=1e-3)
    assert actual["asset_verification"] == expected["asset_verification"]


def assert_clearance(actual, expected, label):
    assert actual["status"] == expected["status"], label
    for field in ("distance_mm", "overlap_volume_mm3"):
        assert (field in actual) == (field in expected), (label, field)
        if field in expected:
            near(actual[field], expected[field], absolute=1e-3)


def assert_clearances(actual, expected):
    clearances = {key for key in expected if key.endswith("_clearance")}
    assert clearances and {key for key in actual if key.endswith("_clearance")} == clearances
    for key in clearances:
        if "status" in expected[key]:
            assert_clearance(actual[key], expected[key], key)
        else:
            # The fastener report has no overall status: its two poses carry them.
            for pose in ("seated", "insertion_sweep"):
                assert_clearance(actual[key][pose], expected[key][pose], (key, pose))


def drivetrain_reports(evidence):
    """Each classified drivetrain clearance of a yoke study, by where it sits in the report."""
    reports = {"chainring_envelope": evidence["chainring_envelope"]}
    for side in ("left", "right"):
        for key in ("crank_arm_clearance", "crank_sweep_clearance"):
            reports[f"{key}.{side}"] = evidence[key]["sides"][side]
        for stay in ("rear_chain_left", "rear_chain_drive"):
            reports[f"chainstay_crank_sweep_clearance.{side}.{stay}"] = (
                evidence["chainstay_crank_sweep_clearance"]["sides"][side][stay])
    return reports


def read_study(result, output, files):
    folder = Path(result["directory"])
    assert result["status"] == "complete"
    assert folder.parent == output.resolve(strict=True)
    assert {path.name for path in folder.iterdir()} == set(files)
    report = load(folder / "reference-report.json")
    assert report == result
    for name, entry in result["artifacts"].items():
        data = (folder / name).read_bytes()
        assert entry == {"sha256": hashlib.sha256(data).hexdigest(), "bytes": len(data)}
    assert Path(result["step"]) == folder / "reference.step"
    assert (folder / "reference.step").read_bytes().startswith(b"ISO-10303-21;")
    # The Rust study is STEP only: no native SolidCraft file or reopen flag.
    assert not {"native", "native_reopened"} & (result.keys() | result["evidence"].keys())
    return folder


@pytest.mark.asyncio
async def test_packaged_cad_tasks_match_python_solidcraft_fixtures(tmp_path):
    binary = os.environ.get("BIKECRAFT_CAD_CLI")
    if not binary:
        pytest.skip("Set BIKECRAFT_CAD_CLI to the packaged native STEP-enabled CLI")
    binary = Path(binary).resolve(strict=True)
    home, output, data = tmp_path / "home", tmp_path / "output", tmp_path / "data"
    for folder in (home, output, data):
        folder.mkdir()
    env = {**os.environ, "HOME": str(home), "USERPROFILE": str(home), "BIKECRAFT_OUTPUT_DIR": str(output),
           "BIKECRAFT_DATA_DIR": str(data)}
    fixtures = {path.stem: load(path) for path in (PARITY / CAD_TASKS).glob("*.json")}
    assert fixtures.keys() == {
        "project_task_import_yoke", *MOUNT_TASKS, "tube_interior_check", "tube_interior_check_stations"}
    recorded = {name: load(ROOT / fixture["reference"])["cases"][fixture["case"]]["python"]
                for name, fixture in fixtures.items()}
    arguments = {name: resolve_arguments(fixture["arguments"]) for name, fixture in fixtures.items()}

    async with session(binary, ["mcp"], env, cwd=home) as denied:
        # Without --allow-path nothing is written, archived or read.
        for name, extra in (("project_task_mount_supplied_yoke", {}),
                            ("tube_interior_check", {"bundle": str(output)})):
            result = await denied.call_tool(name, arguments[name] | extra)
            assert "--allow-path" in fixture_result(result, True)
        archived = await denied.call_tool("project_task_import_yoke", arguments["project_task_import_yoke"] | {"archive": True})
        assert "--allow-path" in fixture_result(archived, True)
        assert not list(output.iterdir()) and not list(data.iterdir())

    async with session(binary, ["mcp", "--allow-path", str(output), "--allow-path", str(data)], env, cwd=home) as rust:
        installed = {tool.name for tool in (await rust.list_tools()).tools}
        assert fixtures.keys() <= installed

        # Yoke import: a report, or with archive=true the report and STEP in the task archive.
        name = "project_task_import_yoke"
        report = fixture_result(await rust.call_tool(name, arguments[name]), False)["report"]
        assert report["task"] == "import_yoke" and report["document_changed"] is False
        assert_measurement(report["evidence"], recorded[name]["evidence"])
        step = base64.b64decode(arguments[name]["step_base64"])
        assert report["step_sha256"] == hashlib.sha256(step).hexdigest()
        saved = fixture_result(await rust.call_tool(name, arguments[name] | {"archive": True}), False)
        assert saved["created"] is True and saved["report"] == report
        again = fixture_result(await rust.call_tool(name, arguments[name] | {"archive": True}), False)
        assert again["created"] is False and again["revision"] == saved["revision"]
        loaded = fixture_result(await rust.call_tool(
            "project_task_get", {"revision": saved["revision"], "include_step": True}), False)
        assert base64.b64decode(loaded["step_base64"]) == step and loaded["report"] == report
        assert "step_base64" not in fixture_result(await rust.call_tool(
            "project_task_get", {"revision": saved["revision"]}), False)

        # Mounts: a new folder per study, the clearance statuses and distances of Python's.
        name = "project_task_mount_supplied_yoke"
        before = len(list(output.iterdir()))
        # Python's own refusals: this project has no drivetrain to read an envelope or arms from.
        refused = await rust.call_tool(name, arguments[name] | {"chainring_id": "chainring.main"})
        assert fixture_result(refused, True) == "The requested chainring has no declared outer envelope."
        refused = await rust.call_tool(name, arguments[name] | {"check_crank_sweep": True})
        assert fixture_result(refused, True) == "A crank arm clearance check requires an installed drivetrain."
        assert len(list(output.iterdir())) == before
        # A project with a drivetrain: the chainring, crank arms and their sweeps, as Python reports them.
        cases = load(ROOT / fixtures[name]["reference"])["cases"]
        for case in ("yoke_drivetrain_overlap", "yoke_drivetrain_separated"):
            inputs = cases[case]["inputs"]
            call = {"document": inputs["document_json"], "parameters": inputs["parameters"],
                    "target": inputs["target"], "step_base64": arguments[name]["step_base64"],
                    **{key: inputs[key] for key in
                       ("chainring_id", "check_crank_arms", "check_crank_sweep", "check_chainstay_crank_sweep")}}
            result = fixture_result(await rust.call_tool(name, call), False)
            read_study(result, output, {"reference.step", "reference-report.json"})
            ours, theirs = (drivetrain_reports(item) for item in (result["evidence"], cases[case]["python"]["evidence"]))
            assert ours.keys() == theirs.keys()
            for label in ours:
                assert_clearance(ours[label], theirs[label], (case, label))
            # The crank arms are the drivetrain bodies of the study; the envelope names are fixed.
            for side in ("left", "right"):
                assert result["evidence"]["crank_arm_clearance"]["sides"][side]["envelope_body"] == f"drivetrain_crank_{side}"
        before = len(list(output.iterdir()))
        result = fixture_result(await rust.call_tool(name, arguments[name]), False)
        read_study(result, output, {"reference.step", "reference-report.json"})
        near(result["matrix_row_major_3x4"], recorded[name]["matrix_row_major_3x4"], absolute=1e-6)
        assert_measurement(result["measurement"], recorded[name]["measurement"])
        for key in ("original_bodies", "reference_bodies", "step_reopened"):
            assert result["evidence"][key] == recorded[name]["evidence"][key], key
        assert_clearances(result["evidence"], recorded[name]["evidence"])
        tire = result["evidence"]["rear_tire_clearance"]
        # Python's external names: the tire body, and the body named in the study STEP.
        assert (tire["envelope_body"], tire["reference_body"]) == ("wheel_rear_tire", "Supplied_yoke_reference")
        assert b"Supplied_yoke_reference" in (Path(result["step"])).read_bytes()

        name = "project_task_mount_supplied_accessory"
        result = fixture_result(await rust.call_tool(name, arguments[name]), False)
        folder = read_study(result, output, {"reference.step", "reference-report.json", "source.step"})
        assert (folder / "source.step").read_bytes() == base64.b64decode(arguments[name]["step_base64"])
        near(result["matrix_row_major_3x4"], recorded[name]["matrix_row_major_3x4"], absolute=1e-6)
        assert_measurement(result["measurement"], recorded[name]["measurement"])
        assert_clearances(result["evidence"], recorded[name]["evidence"])
        assert result["evidence"]["boss_cylinder_clearance"]["reference_body"] == "Supplied_cage_reference"
        refused = await rust.call_tool(name, arguments[name] | {"capsule_check": arguments[name]["corridor_check"]})
        assert "either the cylindrical or capsule" in fixture_result(refused, True)

        name = "project_task_mount_catalog_reference"
        result = fixture_result(await rust.call_tool(name, arguments[name]), False)
        read_study(result, output, {"reference.step", "reference-report.json", "LICENSE.txt"})
        near(result["matrix_row_major_3x4"], recorded[name]["matrix_row_major_3x4"], absolute=1e-6)
        near(result["target_point_mm"], recorded[name]["target_point_mm"], absolute=1e-6)
        for key in ("original_bodies", "reference_bodies", "step_reopened"):
            assert result["evidence"][key] == recorded[name]["evidence"][key], key
        assert result["target"] == "rear_axle_left"
        refused = await rust.call_tool(name, arguments[name] | {"component_id": "unknown"})
        assert "Unknown bundled asset" in fixture_result(refused, True)
        # Each study went to its own folder; the failures left nothing behind.
        assert len(list(output.iterdir())) == before + 3

        # Sections read a build folder of the native build tools, inside an allowed directory.
        spec = resolve_arguments(fixtures["tube_interior_check"]["bundle_spec"])
        built = fixture_result(await rust.call_tool("frame_build", {"spec": spec}), False)
        bundle = built["directory"]
        witnesses = recorded["tube_interior_check"]["witnesses"]
        one = fixture_result(await rust.call_tool(
            "tube_interior_check", arguments["tube_interior_check"] | {"bundle": bundle}), False)
        expected = next(w for w in witnesses if w["fraction"] == 0.25)
        assert (one["body"], one["fraction"]) == (expected["body"], expected["fraction"])
        near(one["station_mm"], expected["station_mm"], absolute=1e-6)
        near(one["center_mm"], expected["center_mm"], absolute=1e-6)
        assert one["step"]["passed"] is True and "native" not in one
        for half in ("left", "right"):
            near(one["step"][half]["wall_mm"], expected["step"][half]["wall_mm"], absolute=1e-6)
            near(one["step"][half]["analytic_section_area_mm2"],
                 expected["step"][half]["analytic_section_area_mm2"], absolute=1e-6)
        many = fixture_result(await rust.call_tool(
            "tube_interior_check_stations", arguments["tube_interior_check_stations"] | {"bundle": bundle}), False)
        assert many["body"] == "top_tube"
        assert [row["status"] for row in many["stations"]] == ["verified"] * 3
        for row, expected in zip(many["stations"], witnesses):
            near(row["witness"]["station_mm"], expected["station_mm"], absolute=1e-6)
        # A tapered seat tube, whose wall also changes along its length, reads like Python's.
        seat = load(ROOT / fixtures["tube_interior_check"]["reference"])["cases"]["tube_interior_seat"]
        built = fixture_result(await rust.call_tool("frame_build", {"spec": seat["inputs"]["spec"]}), False)
        result = fixture_result(await rust.call_tool(
            "tube_interior_check", {"bundle": built["directory"], "role": "seat_tube", "fraction": 0.5}), False)
        expected = next(w for w in seat["python"]["witnesses"] if w["fraction"] == 0.5)
        assert result["body"] == expected["body"] == "seat_tube_CUSTOM"
        near(result["station_mm"], expected["station_mm"], absolute=1e-6)
        for half in ("left", "right"):
            near(result["step"][half]["wall_mm"], expected["step"][half]["wall_mm"], absolute=1e-6)
        # A bundle outside the allowed directories or not written by the native tools is refused.
        outside = tmp_path / "outside"
        outside.mkdir()
        refused = await rust.call_tool("tube_interior_check", {"bundle": str(outside), "role": "top_tube"})
        assert "outside the allowed directories" in fixture_result(refused, True)
        refused = await rust.call_tool("tube_interior_check", {"bundle": str(output), "role": "top_tube"})
        assert "Invalid or incompatible CAD bundle" in fixture_result(refused, True)


@pytest.mark.asyncio
async def test_python_and_rust_stdio_match_parity_fixtures(binaries, tmp_path):
    paths = sorted(path for path in PARITY.glob("*/*.json")
                   if path.parent.name not in {"inputs", BRAKE_TARGET, CAD_TARGET, CAD_JOBS, CAD_TASKS})
    cad, jobs, tasks = cad_tools(CAD_TARGET), cad_tools(CAD_JOBS), cad_tools(CAD_TASKS)
    failures = []
    python_presets, rust_presets = tmp_path / "python", tmp_path / "rust"
    python_presets.mkdir()
    rust_presets.mkdir()
    async with python_session(binaries, python_presets) as python, rust_session(binaries, rust_presets) as rust:
        preset = load(ROOT / "examples/import-presets/geometry-table-v1.json")
        seeded = [preset_save_result(await server.call_tool("import_preset_save", {"preset": preset}))
                  for server in (python, rust)]
        assert seeded[0] == seeded[1]
        assert seeded[0]["created"] is True
        expected = {tool.name: tool for tool in (await python.list_tools()).tools}
        actual = {tool.name: tool for tool in (await rust.list_tools()).tools}
        assert RUST_PARTS_TOOLS <= actual.keys(), "Missing Rust parts tools"
        ledger = load(PARITY / "ledger.json")
        excluded = {
            name for name, entry in ledger.items()
            if (entry["decision"], entry["status"], entry["target"]) != ("port", "done", name)
        }
        shared = (expected.keys() & actual.keys()) - excluded
        assert shared - cad - jobs - tasks <= {path.parent.name for path in paths}, "Missing shared-tool fixtures"
        for name in sorted(shared):
            assert_shared_schema(actual[name], expected[name], cad_build=name in cad, cad_job=name in jobs,
                                 cad_task=name in tasks)

        for path in paths:
            fixture = load(path)
            name = path.parent.name
            if fixture["mode"] == "distinct_error":
                assert ledger[name]["refusal_parity"] == fixture["mode"]
            arguments = resolve_arguments(fixture["arguments"])
            rust_name = fixture.get("rust_tool", name)
            rust_arguments = (
                resolve_arguments(fixture["rust_arguments"])
                if "rust_arguments" in fixture else arguments
            )
            py_result = await python.call_tool(name, arguments)
            rs_result = await rust.call_tool(rust_name, rust_arguments)
            try:
                expected_error = fixture.get("error", False)
                # Each live server uses an isolated store. Compare the filename
                # and the response fields while allowing different store paths.
                decode = preset_save_result if name == "import_preset_save" and not expected_error else (
                    lambda result: fixture_result(result, expected_error)
                )
                assert_fixture_parity(decode(rs_result), decode(py_result), fixture)
            except AssertionError as error:
                failures.append(f"{path.relative_to(PARITY)}: {str(error)[:800]}")
    assert not failures, "\n".join(failures)


@pytest.mark.asyncio
async def test_brake_mount_check_matches_live_tools_and_frozen_fixtures(binaries):
    paths = sorted((PARITY / BRAKE_TARGET).glob("*.json"))
    cases = [(path.name, load(path)) for path in paths]
    checks = {fixture["python_tool"] for _, fixture in cases}
    decoded = {label for label, fixture in cases if fixture.get("fastmcp_decodes")}
    assert decoded

    async with python_session(binaries) as python, rust_session(binaries) as rust:
        tools = {tool.name: tool for tool in (await rust.list_tools()).tools}
        assert not checks & tools.keys()
        schema = tools[BRAKE_TARGET].inputSchema
        assert set(schema["properties"]) == set(schema["required"]) == {"check", "inputs"}
        assert set(schema["properties"]["check"]["enum"]) == checks
        assert schema["properties"]["inputs"]["type"] == "object"
        for args in ({"check": "unknown", "inputs": {}}, {"check": min(checks)},
                     {"check": min(checks), "inputs": []}):
            assert (await rust.call_tool(BRAKE_TARGET, args)).isError

        wrapped = load(PARITY / BRAKE_TARGET / "brake_bolt_projection_check__bolt_json_string_object_decoded.json")
        raw = await rust.call_tool(BRAKE_TARGET, {
            "check": wrapped["python_tool"], "inputs": json.dumps(wrapped["arguments"]),
        })
        assert fixture_result(raw, False) == wrapped["expected"]

        for label, fixture in cases:
            name, args = fixture["python_tool"], fixture["arguments"]
            error = "expected_error" in fixture
            expected = fixture["expected_error"] if error else fixture["expected"]
            # Send the raw MCP arguments, including the JSON strings in flagged
            # fixtures. Both servers must decode these at their transport layer.
            result = await rust.call_tool(BRAKE_TARGET, {"check": name, "inputs": args})
            actual = fixture_result(result, error)
            assert_shape(actual, expected)
            assert actual == expected, label
            if fixture.get("requires_python") == "3.12" and sys.version_info < (3, 12):
                continue
            reference = fixture_result(await python.call_tool(name, args), error)
            assert_shape(reference, expected)
            assert reference == expected, label


@pytest.mark.asyncio
async def test_csv_row_requires_a_json_integer(binaries):
    fixture = load(PARITY / "geometry_import_csv" / "select-second-row.json")
    arguments = resolve_arguments(fixture["arguments"])
    arguments["row"] = "0"
    async with rust_session(binaries) as rust:
        refused = await rust.call_tool("geometry_import_csv", arguments)
        assert fixture_result(refused, True) == "BikeCraft tool failed. Check the inputs or local server log and retry."


@pytest.mark.asyncio
async def test_archive_workflow_matches_python_contract_and_payloads(binaries, tmp_path):
    roots = [tmp_path / "python", tmp_path / "rust"]
    for root in roots:
        root.mkdir()
    async with AsyncExitStack() as stack:
        python = await stack.enter_async_context(python_session(binaries, roots[0]))
        rust = await stack.enter_async_context(rust_session(binaries, roots[1]))
        frame = load(FIXTURES / "core_contract" / "v1" / "road.json")
        assembly = load(PARITY / "inputs" / "task-cage-assembly.json")
        results = []
        for server in (python, rust):
            async def call(tool, **args):
                return fixture_result(await server.call_tool(tool, args), False)

            first = await call("project_archive_save", document=frame, note=" First revision ")
            assert first["created"] is True
            assert await call("project_archive_save", document=frame, note="Ignored") == {
                "entry": first["entry"], "created": False,
            }
            second_doc = json.loads(json.dumps(frame))
            second_doc["geometry"]["reach"] += 1
            second = await call("project_archive_save", document=second_doc)
            assert second["created"] is True
            page = await call("project_archive_list", query=first["entry"]["name"].upper(), limit=1)
            assert page["entries"] == [second["entry"]]
            assert page["next_before"] == 2
            older = await call("project_archive_list", before=page["next_before"])
            assert older == {"entries": [first["entry"]], "next_before": None}
            opened = await call("project_archive_get", revision=first["entry"]["revision"])
            assert opened["entry"] == first["entry"]
            assert first["entry"]["changes"] is None
            assert second["entry"]["changes"]["against"] == first["entry"]["revision"]

            for item in (first["entry"], second["entry"]):
                assert len(item["revision"]) == 64 and len(bytes.fromhex(item["revision"])) == 32
                assert datetime.fromisoformat(item["archived_at"]).utcoffset() == timedelta(0)
            for item in (first["entry"], second["entry"]):
                item.pop("revision")
                item.pop("archived_at")
            second["entry"]["changes"].pop("against")

            args = dict(document=assembly, parameters={"mount_id": "cage"}, context={"decisions": [" Check alignment "]})
            report = (await call("project_task_check_cage", **args))["report"]
            saved = await call("project_task_check_cage", **args, archive=True)
            assert saved["created"] is True and saved["report"] == report
            assert (await call("project_task_check_cage", **args, archive=True))["created"] is False
            loaded = await call("project_task_get", revision=saved["revision"], include_step=True)
            assert loaded == {"revision": saved["revision"], "report": report}
            assert len(saved["revision"]) == 64 and len(bytes.fromhex(saved["revision"])) == 32
            assert report["evidence"]["status"] == "passed"
            results.append((first, second, opened["document"], report))
        for py, rs in zip(*results):
            assert_shape(rs, py)
            assert_parity(rs, py)
        # A retired multi-user database makes a neighbouring single-user archive misleading.
        for server, root in zip((python, rust), roots, strict=True):
            marker = root / "studio-multiuser.sqlite"
            marker.touch()
            existing = {path.name for path in root.iterdir()}
            for name, arguments in (
                ("project_archive_list", {}),
                ("project_archive_get", {"revision": "0" * 64}),
                ("project_archive_save", {"document": frame}),
            ):
                refused = await server.call_tool(name, arguments)
                assert marker.name in fixture_result(refused, True), name
            assert {path.name for path in root.iterdir()} == existing


@pytest.mark.asyncio
async def test_offline_shares_open_across_both_servers(binaries, tmp_path):
    export = "project_share_export"
    open_share = "project_share_open"
    fixture = load(PARITY / export / "road.json")
    arguments = resolve_arguments(fixture["arguments"])
    rust = session(binaries[0], ["mcp"], {**os.environ, "BIKECRAFT_DATA_DIR": str(tmp_path)})
    async with python_session(binaries, tmp_path) as python, rust as rust_server:
        # Rust uses its default read-only mode for both share calls.
        opened = []
        keys = set()
        for sender, receiver in ((python, rust_server), (rust_server, python)):
            sealed = fixture_result(await sender.call_tool(export, arguments), False)
            repeated = fixture_result(await sender.call_tool(export, arguments), False)
            assert set(sealed) == {"file_base64", "key"}
            keys.update((sealed["key"], repeated["key"]))
            raw = base64.b64decode(sealed["file_base64"], validate=True)
            assert raw.startswith(b"BikeCraft share v1\n")
            assert len(sealed["key"]) == 43
            opened.append(fixture_result(await receiver.call_tool(open_share, sealed), False))
            tampered = raw[:-1] + bytes([raw[-1] ^ 1])
            for modified in ({"key": repeated["key"]},
                             {"file_base64": base64.b64encode(tampered).decode("ascii")}):
                error = await receiver.call_tool(open_share, sealed | modified)
                assert fixture_result(error, True) == "Chiave errata o file di condivisione alterato."
    assert len(keys) == 4
    assert_shape(*opened)
    assert_parity(*opened)
    for result in opened:
        assert result["document"]["geometry"]["reach"] == arguments["document"]["geometry"]["reach"]
    assert not list(tmp_path.iterdir()), "The share calls wrote local files"


@pytest.mark.asyncio
async def test_shared_tools_match_the_python_stdio_golden(binaries):
    failures = []
    async with (
        session(sys.executable, ["-c", "from bikecraft.server import mcp; mcp.run()"], python_env(binaries)) as python,
        session(binaries[0], ["--catalog-file", str(CATALOG), "mcp"]) as rust,
    ):
        expected = {tool.name: tool for tool in (await python.list_tools()).tools}
        actual = {tool.name: tool for tool in (await rust.list_tools()).tools}
        cases, extra = await golden_cases(python)
        assert cases.keys() | RUST_PARTS_TOOLS <= actual.keys()
        for name in cases:
            tool = actual[name]
            reference = expected[name]
            assert_shared_schema(tool, reference)
        document_schema = Draft202012Validator(actual["project_geometry"].inputSchema)
        for name, arguments in [*cases.items(), *extra]:
            py_result = await python.call_tool(name, arguments)
            rs_result = await rust.call_tool(name, arguments)
            try:
                assert not py_result.isError, f"Python rejected fixture: {py_result.content[0].text}"
                assert not rs_result.isError, f"Rust rejected fixture: {rs_result.content[0].text}"
                rs_output = decode_result(rs_result)
                assert_parity(rs_output, decode_result(py_result))
                if isinstance(rs_output.get("document"), dict):
                    document_schema.validate({"document": rs_output["document"]})
            except (AssertionError, ValidationError) as error:
                failures.append(f"{name}: {str(error)[:800]}")
    assert not failures, "\n".join(failures)


async def test_personal_tube_save_through_all_shared_typed_tools(binaries, tmp_path):
    assembly = core_fixture("pinned_tube_assembly")
    frame = assembly["frame"]
    spec = frame["geometry"]
    assignment = spec["down_tube"]
    pin = assignment["code"]
    assert pin.startswith("user:") and assignment["revision"] == 1
    assert spec["parts_used"][pin]["origin"] == "user"
    # The canonical part digest is shared by 750 and 750.0.
    record = spec["parts_used"][pin]["part"]["record"]
    record["length"] = float(record["length"])

    cases = (
        ("project_geometry", {"document": frame}),
        ("project_geometry", {"document": assembly}),
        ("assembly_solve", {"document": assembly}),
        ("assembly_draw", {"document": assembly}),
        ("frame_solve", {"spec": spec}),
        ("frame_draw", {"spec": spec}),
        ("frame_interfaces", {"spec": spec}),
    )
    library = tmp_path / "empty-library"
    async with (
        session(sys.executable, ["-m", "bikecraft.server"], python_env(binaries)) as python,
        session(binaries[0], ["--parts-dir", str(library), "mcp"]) as rust,
    ):
        for tool, arguments in cases:
            results = [await client.call_tool(tool, arguments) for client in (python, rust)]
            for result in results:
                assert not result.isError, (tool, result.content[0].text)
            py_output, rust_output = map(decode_result, results)
            assert_parity(py_output, rust_output)
            for output in (py_output, rust_output):
                if tool == "project_geometry":
                    updated = output["document"]
                    geometry = updated.get("frame", updated)["geometry"]
                    assert geometry["down_tube"] == assignment
                    assert serialized(geometry["down_tube"]["revision"]) == serialized(assignment["revision"])
                    assert serialized(geometry["parts_used"]) == serialized(spec["parts_used"])
                    await assert_document_stable((python, rust), updated)
                elif tool in {"assembly_solve", "frame_solve"}:
                    geometry = output["geometry"] if tool == "assembly_solve" else output
                    assert geometry["tubes"]["down_tube"]["stock"]["code"] == pin


def full_four_bar():
    study = load(ROOT / "crates/bikecraft-core/src/kinematics/fixtures/horst_four_bar.json")
    study.update(end_angle_deg=1.0, stroke_limit_mm=50, drive={
        "ring_radius_mm": 35.0, "cog_radius_mm": 20, "ring_side": "left", "cog_side": "right",
        "idler": {"centre": {"body": "driver", "top_out": {"x": -120, "z": 40}},
                  "radius_mm": 12.5, "side": "left"},
    })
    return study


def saved_study_assembly():
    saved = core_fixture("saved_studies_assembly")
    studies = saved["frame"]["studies"]
    tandem = example("tandem-study-document")
    long_john = example("bakfiets-study-document")
    studies["tandem"] = {"configuration": tandem["configuration"]}
    studies["long_john"] = {
        "configuration": long_john["configuration"], "handlebar_deg": 0,
    }
    studies["longtail"]["preset"]["configuration"]["deck_length_mm"] = 840.0
    geometry = saved["frame"]["geometry"]
    project_geometry = studies["longtail"]["project"]["geometry"]
    project_geometry.update({key: geometry[key] for key in project_geometry})
    studies["longtail"]["project"]["configuration"]["deck_front_from_axle_mm"] = 400
    studies["power_unit"]["configuration"]["rotation_deg"] = 0.0
    saved["suspension_kinematics"]["layout"]["a"]["z"] = 76.0
    return saved


async def solve_saved_studies(client, document):
    frame = document.get("frame", document)
    studies = frame["studies"]
    await core_call(client, "project.tandem", document=document, **studies["tandem"])
    long_john = await core_call(client, "project.bakfiets", document=document, **studies["long_john"])
    assert long_john["state"] == "solved"
    await core_call(client, "project.power_unit", document=document, **studies["power_unit"])
    for source, host in (("preset", example("longtail-559-406-frame")), ("project", frame)):
        row = studies["longtail"][source]
        changes = {**row["geometry"], "rear_tire_width": row["geometry"]["rear_tire_height"]}
        edited = await core_call(client, "project.geometry", document=host, changes=changes)
        await core_call(client, "project.longtail", document=edited["document"],
                        configuration=row["configuration"])


async def test_saved_study_documents_through_both_typed_servers(binaries):
    saved = saved_study_assembly()
    longtail = saved["frame"]["studies"]["longtail"]
    assert {"preset", "project"} <= longtail.keys()
    assert len(saved["frame"]["headset_standard"]) == 1
    assert len(saved["frame"]["studies"]["power_unit"]["configuration"]["mount_pairs"]) == 2

    cases = []
    for keep_studies, keep_headset in ((True, True), (True, False), (False, True), (False, False)):
        assembly = deepcopy(saved)
        frame = assembly["frame"]
        if not keep_studies:
            del frame["studies"]
        if not keep_headset:
            del frame["headset_standard"]
        cases.append(("project_geometry", frame))
        cases.extend((name, assembly) for name in ("project_geometry", "assembly_solve", "assembly_draw"))

    # Both maps have their own 19-property limit. Reloading a saved study checks
    # their shape without requiring the project to solve the separate Longtail study.
    for field in ("configuration", "geometry"):
        boundary = deepcopy(saved)
        dimensions = boundary["frame"]["studies"]["longtail"]["preset"][field]
        dimensions.update({f"witness_{i}": 1.25 for i in range(19 - len(dimensions))})
        cases.append(("project_geometry", boundary))
    async with (
        session(sys.executable, ["-m", "bikecraft.server"], python_env(binaries)) as python,
        session(binaries[0], ["mcp"]) as rust,
    ):
        for index, (tool, document) in enumerate(cases):
            results = [await client.call_tool(tool, {"document": document}) for client in (python, rust)]
            for result in results:
                assert not result.isError, (tool, result.content[0].text)
            py_output, rust_output = map(decode_result, results)
            assert_parity(py_output, rust_output)
            if tool == "project_geometry":
                frame = document.get("frame", document)
                kinematics = rust_output["document"].get("suspension_kinematics")
                assert serialized(py_output["document"].get("suspension_kinematics")) == serialized(kinematics)
                for client, output in zip((python, rust), (py_output, rust_output), strict=True):
                    updated = output["document"]
                    updated_frame = updated.get("frame", updated)
                    for key in ("studies", "headset_standard"):
                        assert serialized(updated_frame.get(key)) == serialized(frame.get(key))
                    if index < 2:
                        await assert_document_stable((python, rust), updated)
                        await solve_saved_studies(client, updated)
        for (_, boundary), field in zip(cases[-2:], ("configuration", "geometry"), strict=True):
            dimensions = boundary["frame"]["studies"]["longtail"]["preset"][field]
            assert len(dimensions) == 19
            dimensions["one_too_many"] = 1
            for client in (python, rust):
                result = await client.call_tool("project_geometry", {"document": boundary})
                assert result.isError, field
        invalid = deepcopy(saved)
        invalid["suspension_kinematics"]["layout"]["extra"] = 1
        for client in (python, rust):
            for tool in ("project_geometry", "assembly_solve", "assembly_draw"):
                result = await client.call_tool(tool, {"document": invalid})
                assert result.isError, tool


async def test_power_mount_separation_is_decided_by_core(binaries):
    document = core_fixture("saved_studies_assembly")
    configuration = document["frame"]["studies"]["power_unit"]["configuration"]
    pair = configuration["mount_pairs"][1]
    # Rust's sqrt(dot(delta, delta)) rounds to 0.1 here, while math.dist rounds down.
    pair["unit_mm"] = [0.004757125, 0.09988678472017394, 0]
    async with (
        session(sys.executable, ["-m", "bikecraft.server"], python_env(binaries)) as python,
        session(binaries[0], ["mcp"]) as rust,
    ):
        for client in (python, rust):
            output = decode_result(await client.call_tool("project_geometry", {"document": document}))
            returned = output["document"]["frame"]["studies"]["power_unit"]["configuration"]
            assert serialized(returned) == serialized(configuration)
            await core_call(client, "project.power_unit", document=output["document"], configuration=returned)
        pair["unit_mm"][1] = 0.09
        for client in (python, rust):
            result = await client.call_tool("project_geometry", {"document": document})
            assert result.isError, result
            envelope = decode_result(await client.call_tool("core_execute", {"request": {
                "contract_version": 1, "operation": "project.geometry", "payload": {"document": document},
            }}))
            assert not envelope["ok"]
            assert "Mounting points must be bounded and distinct" in envelope["errors"][0]["message"]


@pytest.mark.parametrize("name", ["road", "assembly_drop"])
async def test_older_documents_keep_the_baseline_wire_text(binaries, name):
    document = core_fixture(name)
    # These are the defaults that project.geometry already added on 3723a2ef.
    expected = deepcopy(document)
    frame = expected.get("frame", expected)
    frame["geometry"]["seat_joint_inset"] = 40.0
    frame["evidence"]["seat_joint_inset"] = {
        "basis": "assumed", "note": "Demonstration default; not a measured dimension.", "reference": None,
    }
    if "frame" in expected:
        expected["front_end"]["fork_axle_diameter_mm"] = None
        expected.update(drivetrain=None, mass_properties=None, seating=None)
    integral = deepcopy(document)
    geometry = integral.get("frame", integral)["geometry"]
    for key in ("reach", "stack"):
        geometry[key] = int(geometry[key])
    geometry["down_tube"]["trim_start"] = int(geometry["down_tube"]["trim_start"])
    if "frame" in integral:
        wheel = integral["wheels"]["front"]
        wheel["tire_bsd_mm"] = int(wheel["tire_bsd_mm"])
    async with (
        session(sys.executable, ["-m", "bikecraft.server"], python_env(binaries)) as python,
        session(binaries[0], ["mcp"]) as rust,
    ):
        for client in (python, rust):
            for older in (document, integral):
                result = await client.call_tool("project_geometry", {"document": older})
                assert serialized(decode_result(result)["document"]) == serialized(expected)


MEMBER_MATERIAL_KEYS = ("head_tube", "chain_left", "chain_drive", "seat_left", "seat_drive",
                        "chain_bridge", "seat_bridge", "steering_column")


def material_witnesses():
    """A frame and an assembly that carry every member key and every material."""
    names = ("steel", "aluminium", "titanium", "carbon")
    for name in ("road", "assembly_drop"):
        document = core_fixture(name)
        document.get("frame", document)["geometry"]["member_materials"] = {
            key: names[index % 4] for index, key in enumerate(MEMBER_MATERIAL_KEYS)}
        yield f"member materials on {name}", document


@pytest.mark.parametrize("name", ["road", "assembly_drop"])
async def test_member_material_edits_match_on_both_servers(binaries, name):
    document = core_fixture(name)
    document.get("frame", document)["geometry"]["member_materials"] = {"head_tube": "steel"}
    kept = {"head_tube": "steel"}
    replaced = {"chain_left": "titanium", "head_tube": "carbon"}
    refused = object()
    cases = [
        ({}, kept),
        ({"member_materials": replaced}, replaced),
        ({"member_materials": {}}, None),
        ({"member_materials": None}, kept),
        ({"member_materials": {"top_tube": "steel"}}, refused),
        ({"member_materials": {"head_tube": "wood"}}, refused),
        ({"member_materials": {"head_tube": None}}, refused),
        ({"member_materials": {"head_tube": 1}}, refused),
        ({"member_materials": "carbon"}, refused),
        ({"member_materials": ["head_tube"]}, refused),
    ]
    async with (
        session(sys.executable, ["-m", "bikecraft.server"], python_env(binaries)) as python,
        session(binaries[0], ["mcp"]) as rust,
    ):
        for extra, expected in cases:
            # The typed tool: each server words its own schema refusal.
            results = [await client.call_tool("project_geometry", {"document": document, **extra})
                       for client in (python, rust)]
            assert [result.isError for result in results] == [expected is refused] * 2, extra
            if expected is not refused:
                py_output, rust_output = map(decode_result, results)
                assert_parity(py_output, rust_output)
                updated = rust_output["document"]
                assert updated.get("frame", updated)["geometry"].get("member_materials") == expected, extra
            # The versioned operation: the same core answer and refusal text.
            envelopes = [decode_result(await client.call_tool("core_execute", {"request": {
                "contract_version": 1, "operation": "project.geometry",
                "payload": {"document": document, **extra},
            }})) for client in (python, rust)]
            py_envelope, rust_envelope = envelopes
            assert py_envelope["ok"] == rust_envelope["ok"] == (expected is not refused), extra
            assert py_envelope.get("errors") == rust_envelope.get("errors"), extra
            if expected is refused:
                assert rust_envelope["errors"][0]["message"], extra
            else:
                assert_parity(py_envelope["result"], rust_envelope["result"])


async def test_member_material_tube_existence_matches_on_both_servers(binaries):
    """A material names a tube the frame has; a tube added later starts unset."""
    road = core_fixture("road")
    rear = defaults(FrameSpec.model_validate(road["geometry"])).model_dump(mode="json")
    rear["bridges"] = {"chain_bridge": {"axle_to_center_xz_mm": 290.0, "diameter_mm": 14.0, "wall_mm": 1.0}}
    bridge = {"chain_bridge": "carbon"}
    hand_made = deepcopy(road)
    hand_made["geometry"]["member_materials"] = {"head_tube": "steel", **bridge}
    saved_null = deepcopy(road)
    saved_null["geometry"]["member_materials"] = None
    bare = {**road["geometry"], "member_materials": {"head_tube": "carbon"}}
    refusal = "This frame has no chain_bridge tube: leave it out of member_materials."
    absent = {"document": road, "member_materials": bridge}
    async with (
        session(sys.executable, ["-m", "bikecraft.server"], python_env(binaries)) as python,
        session(binaries[0], ["mcp"]) as rust,
    ):
        async def both(operation, **payload):
            answers = [decode_result(await client.call_tool("core_execute", {"request": {
                "contract_version": 1, "operation": operation, "payload": payload}}))
                for client in (python, rust)]
            assert answers[0].get("errors") == answers[1].get("errors"), (operation, payload)
            assert answers[0]["ok"] == answers[1]["ok"], (operation, payload)
            return answers[1]

        def materials(answer):
            assert answer["ok"], answer["errors"]
            return answer["result"]["document"]["geometry"].get("member_materials")

        # Map-only, then mixed without the tube: refused by name.
        for payload in (absent, {**absent, "changes": {"seat_od": 31.8}}):
            assert (await both("project.geometry", **payload))["errors"][0]["message"] == refusal
            for client in (python, rust):
                assert (await client.call_tool("project_geometry", payload)).isError
        # The edit that adds the tube may give its material.
        added = await both("project.geometry", document=road, changes={"rear_triangle": rear},
                           member_materials=bridge)
        assert materials(added) == bridge
        # A hand-made file still opens, and its entry does not wake up.
        woken = await both("project.rear_triangle", document=hand_made, configuration=rear)
        assert materials(woken) == {"head_tube": "steel"}
        # The old bare form keeps its choices through a special frame.
        replaced = await both("project.special_frame.apply", document=bare, family="wheel_deck",
                              variant="diamond")
        assert materials(replaced) == {"head_tube": "carbon"}
        assert not (await both("project.geometry", document=saved_null))["ok"]
        for client in (python, rust):
            assert (await client.call_tool("project_geometry", {"document": saved_null})).isError
        # A null target is an omitted one.
        plain = await both("project.geometry", document=road, changes={"seat_od": 31.8})
        nulled = await both("project.geometry", document=road, changes={"seat_od": 31.8},
                            ground_targets=None)
        assert nulled["ok"] and nulled["result"] == plain["result"], nulled.get("errors")


async def pin_witnesses(rust):
    part = load(FIXTURES / "parts/v1/tube-measured-asymmetric.bcpart.json")
    for origin in ("user", "community"):
        result = await core_call(rust, "part.apply", document=core_fixture("road"),
                                 slot="down_tube", part=part, origin=origin)
        document, pin = result["document"], result["pin"]
        geometry = document["geometry"]
        assert geometry["down_tube"]["code"] == pin
        assert geometry["parts_used"][pin]["origin"] == origin
        yield origin, document, pin


async def test_core_serialized_nested_keys_match_advertised_schemas(binaries):
    assembly = saved_study_assembly()
    frame = assembly["frame"]
    frame["headset_standard"]["lower"] = "ZS56/40"
    studies = frame["studies"]
    power = studies["power_unit"]["configuration"]
    four_bar = full_four_bar()
    async with (
        session(sys.executable, ["-m", "bikecraft.server"], python_env(binaries)) as python,
        session(binaries[0], ["mcp"]) as rust,
    ):
        validators = []
        for client in (python, rust):
            tool = next(tool for tool in (await client.list_tools()).tools if tool.name == "project_geometry")
            validators.append(Draft202012Validator(tool.inputSchema))

        # core_execute obtains native output before the convenience tool validates its input.
        original = (await core_call(rust, "project.geometry", document=assembly))["document"]
        full = (await core_call(rust, "project.kinematics.apply", document=assembly, study=four_bar))["document"]
        saved_kinematics_text = serialized(full["suspension_kinematics"])
        for client in (python, rust):
            output = decode_result(await client.call_tool("project_geometry", {"document": full}))
            assert serialized(output["document"]["suspension_kinematics"]) == saved_kinematics_text
        witnesses = [original, full]
        legacy = ("advanced-tubing", "albarda-custom-assembly", "custom-joint-frame-study",
                  "gravel-drivetrain", "gravel-mass", "independent-seat-fit-study",
                  "longtail-wizard-project", "mixte-mounted-assembly-study")
        for host in (frame, core_fixture("pinned_tube_assembly"), *(example(name) for name in legacy)):
            witnesses.append((await core_call(rust, "project.geometry", document=host))["document"])
        studies["longtail"]["source"] = "project"
        for kind, mount in (("mid_drive", "none"), ("gearbox", "downtube_inner"), ("motor_gearbox", "rear_rack")):
            power.update(kind=kind, battery_mount=mount)
            if mount == "none":
                power["mount_pairs"] = []
            else:
                power["mount_pairs"] = original["frame"]["studies"]["power_unit"]["configuration"]["mount_pairs"]
            witnesses.append((await core_call(rust, "project.geometry", document=frame))["document"])

        # Normalize the checked-in projects as well, so coverage is counted from
        # the core's serialized result even when a project cannot be edited.
        async for _, document in sweep_witnesses(rust):
            envelope = decode_result(await rust.call_tool("core_execute", {"request": {
                "contract_version": 1, "operation": "document.normalize", "payload": {"document": document},
            }}))
            if envelope["ok"]:
                witnesses.append(envelope["result"]["document"])
        declared_branches = [(name, branches, document)
                             async for name, branches, document in branch_witnesses(rust)]
        pins = [(origin, document, pin) async for origin, document, pin in pin_witnesses(rust)]
        for path, options in (
            (("suspension_kinematics", "layout", "kind"), {"single_pivot", "four_bar"}),
            (("seating", "position_control", "mode"), {"height", "saddle_xy", "clamp_xy"}),
            (("brakes", "rear", "bridge_mount", "hardware", "nut_shape", "bore_kind"), {"through", "blind"}),
            (("special_frame", "family"), {"tandem", "long_john"}),
            (("special_frame", "variant"), {"diamond", "step-through", "mixte", "branched"}),
            (("geometry", "front_cargo", "family"), {"long_john", "wheel_deck"}),
            (("geometry", "front_cargo", "variant"), {"diamond", "step-through", "mixte", "branched"}),
        ):
            emitted = set()
            for witness in [*witnesses, *(doc for _, _, doc in declared_branches)]:
                for root in (witness, witness.get("frame", {})):
                    value = root
                    for key in path:
                        value = value.get(key) if isinstance(value, dict) else None
                    if value is not None:
                        emitted.add(value)
            assert options <= emitted, ("/".join(path), sorted(options - emitted))

        # Assert presence separately so omission of an optional branch cannot make the guard pass.
        assert original["suspension_kinematics"]["layout"]["kind"] == "single_pivot"
        assert set(full["suspension_kinematics"]["layout"]) == {"kind", "a", "b", "c", "d"}
        kinematics = full["suspension_kinematics"]
        assert {"drive", "stroke_limit_mm", "provenance"} <= kinematics.keys()
        assert "idler" in kinematics["drive"]
        assert {"long_john", "longtail", "tandem", "power_unit"} <= original["frame"]["studies"].keys()
        assert {"preset", "project"} <= original["frame"]["studies"]["longtail"].keys()
        assert {"upper", "lower"} <= original["frame"]["headset_standard"].keys()
        power_rows = [doc.get("frame", doc)["studies"]["power_unit"]["configuration"] for doc in witnesses
                      if "power_unit" in doc.get("frame", doc).get("studies", {})]
        assert {row["kind"] for row in power_rows} == {"mid_drive", "gearbox", "motor_gearbox"}
        assert {row["battery_mount"] for row in power_rows} == {
            "none", "downtube_inner", "downtube_outer", "rear_rack",
        }
        assert {doc.get("frame", doc)["studies"]["longtail"]["source"] for doc in witnesses
                if "longtail" in doc.get("frame", doc).get("studies", {})} == {"preset", "project"}

        # The member map is closed by its key and value lists, not by
        # additionalProperties: meet it on a frame and an assembly explicitly.
        for label, witness in material_witnesses():
            output = await core_call(rust, "project.geometry", document=witness)
            geometry = output["document"].get("frame", output["document"])["geometry"]
            assert set(geometry["member_materials"]) == set(MEMBER_MATERIAL_KEYS), label
            for validator in validators:
                validator.validate({"document": output["document"]})
                for key, material in (("top_tube", "steel"), ("head_tube", "wood")):
                    mutated = deepcopy(output["document"])
                    mutated.get("frame", mutated)["geometry"]["member_materials"] = {key: material}
                    assert not validator.is_valid({"document": mutated}), (label, key, material)

        renamed = deepcopy(full)
        drive = renamed["suspension_kinematics"]["drive"]
        drive["ring_radius"] = drive.pop("ring_radius_mm")
        added = deepcopy(full)
        added["suspension_kinematics"]["drive"]["idler"]["centre"]["top_out"]["unadvertised"] = 0
        for validator in validators:
            definitions = validator.schema["$defs"]
            root = validator.schema["properties"]["document"]
            found = set()
            for witness in witnesses:
                validator.validate({"document": witness})
                found.update(closed_object_names(root, definitions, value=witness, validator=validator))
            expected = closed_object_names(root, definitions)
            pin_envelope = "FrameSpec.parts_used[*]"
            assert pin_envelope in expected
            emitted_origins = set()
            for origin, document, pin in pins:
                validator.validate({"document": document})
                covered = closed_object_names(root, definitions, value=document, validator=validator)
                assert pin_envelope in covered, origin
                emitted_origins.add(document["geometry"]["parts_used"][pin]["origin"])
                found.update(covered)
            assert emitted_origins == {"user", "community"}
            for name, branches, witness in declared_branches:
                try:
                    validator.validate({"document": witness})
                except ValidationError as error:
                    errors = [error]
                    for child in errors:
                        errors.extend(child.context)
                    pytest.fail(f"{name}: " + "\n".join(
                        f"{child.json_path}: {child.message}" for child in errors if not child.context))
                covered = closed_object_names(root, definitions, value=witness, validator=validator)
                assert set(branches) <= covered, (name, sorted(set(branches) - covered))
                found.update(covered)
            missing = expected - found
            assert not missing, "Unwitnessed saved objects: " + ", ".join(sorted(missing))
            for mutation, key in ((renamed, "ring_radius"), (added, "unadvertised")):
                with pytest.raises(ValidationError) as failure:
                    validator.validate({"document": mutation})
                errors = [failure.value]
                for error in errors:
                    errors.extend(error.context)
                assert any(error.validator == "additionalProperties" and key in error.message
                           for error in errors), failure.value


_SCHEMA_ONLY = object()


def closed_object_names(root, definitions, *, value=_SCHEMA_ONLY, validator=None):
    """Inventory the schema, or count its closed objects visited by one document."""
    closed = set()
    seen_refs = set()
    inventory = value is _SCHEMA_ONLY

    def visit(schema, instance, name):
        if not isinstance(schema, dict):
            return
        if "$ref" in schema:
            ref = schema["$ref"].split("/")[-1]
            if not inventory or ref not in seen_refs:
                seen_refs.add(ref)
                visit(definitions[ref], instance, ref)
        if schema.get("additionalProperties") is False and (inventory or isinstance(instance, dict)):
            closed.add(name)
        for keyword in ("anyOf", "oneOf", "allOf"):
            for index, branch in enumerate(schema.get(keyword, ())):
                if inventory or keyword == "allOf" or validator.evolve(schema=branch).is_valid(instance):
                    visit(branch, instance, f"{name}.{keyword}[{index}]")
        properties = schema.get("properties", {})
        extra = schema.get("additionalProperties")
        prefix = schema.get("prefixItems", ())
        items = schema.get("items")
        if inventory:
            for key, member in properties.items():
                visit(member, instance, f"{name}.{key}")
            visit(extra, instance, f"{name}[*]")
            for index, member in enumerate(prefix):
                visit(member, instance, f"{name}[{index}]")
            visit(items, instance, f"{name}[*]")
        elif isinstance(instance, dict):
            for key, child in instance.items():
                if key in properties:
                    visit(properties[key], child, f"{name}.{key}")
                else:
                    visit(extra, child, f"{name}[*]")
        elif isinstance(instance, list):
            for index, child in enumerate(instance):
                if index < len(prefix):
                    visit(prefix[index], child, f"{name}[{index}]")
                else:
                    visit(items, child, f"{name}[*]")

    visit(root, value, "document")
    return closed


@dataclass(frozen=True)
class WireNumber:
    token: str

    @classmethod
    def parse(cls, token):
        mantissa, exponent, power = token.lower().partition("e")
        return cls(f"{mantissa}e{int(power)}" if exponent else token)


def wire_differences(before, after, path=()):
    if isinstance(before, dict) and isinstance(after, dict):
        missing, extra = before.keys() - after.keys(), after.keys() - before.keys()
        if missing or extra:
            yield path, f"keys only on left {sorted(missing)}, keys only on right {sorted(extra)}"
        elif list(before) != list(after):
            yield path, f"key order {list(before)} != {list(after)}"
        for key in before:
            if key in after:
                yield from wire_differences(before[key], after[key], (*path, str(key)))
    elif isinstance(before, list) and isinstance(after, list) and len(before) == len(after):
        for a, b in zip(before, after, strict=True):
            yield from wire_differences(a, b, (*path, "[]"))
    elif (before is None and isinstance(after, dict)) or (after is None and isinstance(before, dict)):
        yield path, "left refused" if before is None else "right refused"
    elif type(before) is not type(after) or before != after:
        yield path, f"{before!r} != {after!r}"


def saved_documents(value, path=()):
    if not isinstance(value, dict):
        if isinstance(value, list):
            for index, item in enumerate(value):
                yield from saved_documents(item, (*path, str(index)))
        return
    if ({"schema_version", "geometry"} <= value.keys()
            or {"assembly_version", "frame"} <= value.keys()):
        yield path, value
        return
    for key, child in value.items():
        yield from saved_documents(child, (*path, key))


async def sweep_witnesses(rust):
    seen = set()
    for folder in (FIXTURES, ROOT / "examples"):
        for path in sorted(folder.rglob("*.json")):
            for fields, document in saved_documents(load(path)):
                text = json.dumps(document, separators=(",", ":"), allow_nan=False)
                if text not in seen:
                    seen.add(text)
                    yield "/".join((str(path.relative_to(ROOT)), *fields)), document

    for witness in material_witnesses():
        yield witness

    yield "saved study witness", saved_study_assembly()
    full = await core_call(rust, "project.kinematics.apply", document=saved_study_assembly(), study=full_four_bar())
    yield "four-bar study witness", full["document"]

    cases, extra = await golden_cases(rust)
    document_tools = {
        "assembly_accessories", "assembly_brakes", "assembly_cables", "assembly_cargo",
        "assembly_drivetrain", "assembly_fenders", "assembly_front_end", "assembly_mass_properties",
        "assembly_pump", "assembly_rack", "assembly_rider", "assembly_seating",
        "component_preset_apply", "drivetrain_lab_save", "project_annotations", "project_appearance",
        "project_evidence", "project_fit_apply", "project_use_variant",
    }
    for tool, arguments in [*cases.items(), *extra]:
        if tool in document_tools:
            returned = decode_result(await rust.call_tool(tool, arguments))
            yield tool, returned["document"]
    rear = example("rear-chain-braced-study")
    rear["rear_triangle"]["dropouts"].update(plate_length_mm=67, plate_height_mm=78, fittings={
        "hanger": {"x_mm": -6, "z_mm": -30, "length_mm": 16, "height_mm": 18},
        "eyelets": [{"x_mm": -22, "z_mm": 20, "diameter_mm": 5}],
    })
    rear["rear_triangle"]["kickstand_plate"] = {
        "front_edge_mm": 8, "hole_spacing_mm": 18, "hole_diameter_mm": 5, "thickness_mm": 4,
    }
    frame = (await core_call(rust, "document.normalize", document=rear))["document"]
    frame["inspection"] = {"records": [{
        "id": "sweep", "revision": "a" * 64, "measured_on": "2026-12-23", "note": "Fixture",
        "readings": [
            {"id": "reach", "unit": "mm", "design": 395, "measured": 400, "tolerance": 2},
            {"id": "head_angle", "unit": "deg", "design": 1e-5, "measured": 1e-7, "tolerance": 2.0},
        ],
    }]}
    yield "inspection, dropout fittings and kickstand witness", frame


async def branch_witnesses(rust):
    # Each compact patch reconstructs a document saved by an existing domain
    # witness. Normalize it through the core before checking its wire branches.
    for witness in core_fixture("wire-branch-witnesses"):
        document = load(ROOT / witness["base"])
        for path, *values in witness["patch"]:
            parent = document
            for key in path[:-1]:
                parent = parent[key]
            if values:
                parent[path[-1]] = values[0]
            else:
                del parent[path[-1]]
        output = await core_call(rust, "document.normalize", document=document)
        yield witness["name"], witness["branches"], output["document"]
        if "NutShape" in witness["branches"]:
            blind = deepcopy(output["document"])
            hardware = blind["brakes"]["rear"]["bridge_mount"]["hardware"]
            hardware["nut_shape"]["bore_kind"] = "blind"
            hardware["nut_bore_depth_mm"] = 10
            result = await core_call(rust, "document.normalize", document=blind)
            yield "blind caliper nut", ["NutShape"], result["document"]

    vehicle = example("gravel-seating")
    solved = await core_call(rust, "assembly.solve", document=vehicle)
    x, _, z = solved["seating"]["datums"]["extended_clamp"]
    result = await core_call(rust, "assembly.seating", document=vehicle, changes={
        "position_control": {"mode": "clamp_xy", "x_mm": x - 6, "z_mm": z + 3},
    })
    yield "saddle clamp XY target", ["XYControl"], result["document"]

    for variant, family in (("diamond", "long_john"), ("step-through", "tandem"),
                            ("mixte", "long_john"), ("branched", "tandem")):
        configuration = {"front_offset_x_mm": 800} if family == "long_john" else {"chain_pitch_mm": 12.7}
        result = await core_call(rust, "project.special_frame.apply", variant=variant, family=family,
                                 configuration=configuration)
        yield f"{family} {variant} marker", ["AppliedSpecialFrame"], result["document"]
    for variant, family in (("diamond", "long_john"), ("step-through", "wheel_deck"),
                            ("mixte", "long_john"), ("branched", "wheel_deck")):
        result = await core_call(rust, "project.special_frame.apply", variant=variant, family=family)
        yield f"{family} {variant} cargo layout", ["FrontCargo"], result["document"]


def sweep_mutations(document, base_schema):
    validator = Draft202012Validator(base_schema)

    def walk(value, schema, path):
        while "$ref" in schema:
            schema = base_schema["$defs"][schema["$ref"].split("/")[-1]]
        for key in ("anyOf", "oneOf"):
            if key in schema:
                options = schema[key]
                matching = [option for option in options if validator.evolve(schema=option).is_valid(value)]
                schema = matching[0] if matching else {}
                yield from walk(value, schema, path)
                return
        if isinstance(value, dict):
            properties = schema.get("properties", {})
            required = schema.get("required", ())
            additional = schema.get("additionalProperties", {})
            for key, child in value.items():
                child_path = (*path, key)
                if key not in required:
                    yield child_path, "omitted", None
                child_schema = properties.get(key, additional)
                yield from walk(child, child_schema if isinstance(child_schema, dict) else {}, child_path)
        elif isinstance(value, list):
            for index, child in enumerate(value):
                prefix = schema.get("prefixItems", ())
                child_schema = prefix[index] if index < len(prefix) else schema.get("items", {})
                yield from walk(child, child_schema if isinstance(child_schema, dict) else {}, (*path, index))
        elif type(value) in (int, float):
            yield path, "integer", int(value)
            yield path, "float", float(value)

    for path, operation, value in walk(document, base_schema, ()):
        mutated = deepcopy(document)
        parent = mutated
        for key in path[:-1]:
            parent = parent[key]
        if operation == "omitted":
            del parent[path[-1]]
        else:
            parent[path[-1]] = value
        yield f"{operation} at {'/'.join(map(str, path))}", mutated


async def test_saved_document_wire_sweep(binaries):
    # Keep the real Python tool and its native-v1 checks. Only reuse the
    # native host's existing line protocol to avoid a fresh fork for every edit.
    python_server = """
import logging
import subprocess
from types import SimpleNamespace

from bikecraft import native_runtime
from bikecraft.server import mcp

logging.getLogger("mcp.server.lowlevel.server").setLevel(logging.WARNING)
process = None
command = None

def run(argv, *, input, **options):
    global process, command
    if process is None:
        command = argv
        process = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   text=True, encoding="utf-8")
    assert argv == command
    process.stdin.write(input)
    process.stdin.flush()
    line = process.stdout.readline()
    return subprocess.CompletedProcess(argv, 0 if line else 1, line, "")

native_runtime.subprocess = SimpleNamespace(run=run, TimeoutExpired=subprocess.TimeoutExpired)
try:
    mcp.run()
finally:
    if process is not None:
        process.stdin.close()
        process.wait(timeout=15)
"""

    async def call(client, document):
        reply = await client.call_tool("project_geometry", {"document": document})
        if reply.isError:
            return None, None
        text = reply.content[0].text
        return (json.loads(text, parse_int=WireNumber.parse, parse_float=WireNumber.parse)["document"],
                json.loads(text)["document"])

    failures = {}
    reported = set()

    def compare(stage, label, left, right):
        for path, difference in wire_differences(left, right):
            key = (stage, "/".join(path), difference)
            failures.setdefault(key, label)
            if key[:2] not in reported:
                reported.add(key[:2])
                print(f"{stage} {key[1]}: {difference} ({label})", flush=True)

    async with (
        session(sys.executable, ["-c", python_server], python_env(binaries)) as python,
        session(binaries[0], ["mcp"]) as rust,
    ):
        tools = await rust.list_tools()
        schema = next(tool.inputSchema for tool in tools.tools if tool.name == "project_geometry")
        document_schema = {**schema["properties"]["document"], "$defs": schema["$defs"]}
        witnesses = [(name, doc) async for name, doc in sweep_witnesses(rust)]
        witnesses.extend([(name, doc) async for name, _, doc in branch_witnesses(rust)])
        witnesses.extend([(f"{origin} pin from part.apply", doc)
                          async for origin, doc, _ in pin_witnesses(rust)])
        # These saved projects require the connectivity tools for their topology.
        connectivity_only = {
            "examples/seat-tube-less-connectivity-study.json",
            "examples/seat-tube-less-rear-connected-study.json",
            "examples/seat-tube-less-rear-hosted-study.json",
            "examples/seat-tube-less-rear-study.json",
        }
        submitted = {}
        first_passes = {}
        replayed = set()

        async def first_pass(label, document, *, expect_success=None):
            key = json.dumps(document, separators=(",", ":"))
            if key not in submitted:
                outputs = await asyncio.gather(call(python, document), call(rust, document))
                submitted[key] = (outputs[0][1] is not None, outputs[1][1] is not None)
                compare("first pass Python vs Rust", label, outputs[0][0], outputs[1][0])
                for source, (wire, first) in zip(("Python", "Rust"), outputs, strict=True):
                    if first is not None:
                        replay_key = json.dumps(first, separators=(",", ":"))
                        if replay_key not in replayed:
                            pending = first_passes.setdefault(replay_key, {})
                            pending.setdefault(source, (label, wire, first))
            if expect_success is not None:
                assert submitted[key] == (expect_success, expect_success), (label, submitted[key])

        async def replay():
            for key, pending in first_passes.items():
                _, _, first = next(iter(pending.values()))
                py_replay, rs_replay = await asyncio.gather(call(python, first), call(rust, first))
                for source, (label, wire, _) in pending.items():
                    compare(f"{source} to Python replay", label, wire, py_replay[0])
                    compare(f"{source} to Rust replay", label, wire, rs_replay[0])
                replayed.add(key)
            first_passes.clear()

        for name, witness in witnesses:
            await first_pass(name, witness, expect_success=name not in connectivity_only)
        await replay()
        for name, witness in witnesses:
            print(f"Sweeping {name}", flush=True)
            for mutation, document in sweep_mutations(witness, document_schema):
                await first_pass(f"{name} ({mutation})", document)
            await replay()
    accepted = sum(outcome == (True, True) for outcome in submitted.values())
    refused = sum(outcome == (False, False) for outcome in submitted.values())
    print(f"Swept {len(witnesses)} witnesses. Accepted by both: {accepted}; refused by both: {refused}; "
          f"distinct documents replayed through both: {len(replayed)}.")
    assert not failures, "\n".join(f"{stage} {path}: {diff} ({label})"
                                   for (stage, path, diff), label in failures.items())


@pytest.mark.parametrize("args", [
    ["solve", str(FIXTURES / "core_contract/v1/road.json")],
    ["new", "--preset", "gravel", "--name", "Parity"],
    ["catalog", "SHIMANO", "--kind", "cassette"],
    ["catalog-manifest"],
    ["draw", str(FIXTURES / "core_contract/v1/road.json"), "--view", "top"],
    ["draw", str(FIXTURES / "core_contract/v1/road.json"), "--format", "png", "--width-px", "200"],
    ["import-bikegeocalc", "--file", str(FIXTURES / "bikegeocalc/road.json"), "--document"],
])
def test_cli_matches_python(args, binaries):
    python = subprocess.run([sys.executable, "-m", "bikecraft.cli", *args],
                            cwd=ROOT, env=python_env(binaries), capture_output=True, check=True, timeout=30)
    rust = subprocess.run([str(binaries[0]), *args], cwd=ROOT,
                          capture_output=True, check=True, timeout=30)
    if args[0] == "draw":
        assert rust.stdout == python.stdout
    else:
        assert_parity(json.loads(rust.stdout), json.loads(python.stdout))


def test_cli_calls_registry_and_preserves_core_error_exit(binaries):
    called = subprocess.run([str(binaries[0]), "call", "frame_solve"], input=b'{"spec":{"reach":402}}',
                            capture_output=True, check=True, timeout=15)
    assert json.loads(called.stdout)["points"]["head_top"][0] == 402
    error = subprocess.run([str(binaries[0]), "core-run", "-"],
                           input=b'{"contract_version":1,"operation":"missing","payload":{}}',
                           capture_output=True, timeout=15)
    assert error.returncode == 2
    result = json.loads(error.stdout)
    assert result["errors"][0]["code"] == "unknown_operation"
    assert result["host_adapter"]["catalog_source"] == "embedded:catalog.json"


def test_stdio_recovers_from_bad_frames_and_keeps_inputs_private(binaries):
    messages = [
        b"bad\xff\n",
        b'{"jsonrpc":"2.0","id":0,"method":"tools/list"}\n',
        b'{"jsonrpc":"2.0","id":"start","method":"initialize","params":{"protocolVersion":"unknown",'
        b'"clientInfo":{"name":"test","version":"1"},"capabilities":{}}}\n',
        b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n',
        b'{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"private-tool-name"}}\n',
        b'{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"frame_solve",'
        b'"arguments":{"spec": "private-tool-input"}}}\n',
        b'{"jsonrpc":"2.0","id":3,"method":"ping"}\n',
    ]
    result = subprocess.run([str(binaries[0]), "mcp"], input=b"".join(messages),
                            capture_output=True, check=True, timeout=15)
    assert b"private-tool-" not in result.stderr + result.stdout
    frames = [json.loads(line) for line in result.stdout.splitlines()]
    assert [frame["id"] for frame in frames] == [None, 0, "start", 1, 2, 3]
    assert [frame["error"]["code"] for frame in frames[:2]] == [-32700, -32002]
    assert frames[2]["result"]["protocolVersion"] == "2025-11-25"
    assert all(frame["result"]["isError"] for frame in frames[3:5])
    assert frames[5]["result"] == {}


def test_stdio_rejects_oversized_frame_and_continues_serving(binaries):
    oversized = (
        b'{"jsonrpc":"2.0","id":1,"method":"ping","params":{"pad":"'
        + b"x" * (4 * 1024 * 1024 + 64)
        + b'"}}\n'
    )
    followup = b'{"jsonrpc":"2.0","id":2,"method":"ping"}\n'
    result = subprocess.run(
        [str(binaries[0]), "mcp"],
        input=oversized + followup,
        capture_output=True,
        check=True,
        timeout=15,
    )
    frames = [json.loads(line) for line in result.stdout.splitlines()]
    assert len(frames) == 2
    assert frames[0]["id"] is None
    assert frames[0]["error"]["code"] == -32600
    assert frames[1]["id"] == 2
    assert frames[1]["result"] == {}


def _mutate_duplicate_drivetrain(catalog):
    drivetrain = next(row for row in catalog["components"] if isinstance(row.get("drivetrain"), dict))
    catalog["components"].append(json.loads(json.dumps(drivetrain)))


def _mutate_missing_source(catalog):
    catalog["components"][0]["source_ids"] = ["missing-source"]


def _mutate_missing_unofficial_citation(catalog):
    row = next(row for row in catalog["components"] if row.get("unofficial_values"))
    field = next(iter(row["unofficial_values"]))
    row["unofficial_values"][field]["citations"][0]["source_id"] = "missing-unofficial-source"


def _mutate_dimensioned_without_dimensions(catalog):
    row = next(row for row in catalog["components"] if row.get("geometry_quality") == "dimensioned")
    row["dimensions_mm"] = {}
    row["angles_deg"] = {}


@pytest.mark.parametrize(
    "label,mutate",
    [
        ("duplicate_drivetrain_id", _mutate_duplicate_drivetrain),
        ("dimensioned_without_dimensions", _mutate_dimensioned_without_dimensions),
        ("missing_component_source", _mutate_missing_source),
        ("missing_unofficial_citation", _mutate_missing_unofficial_citation),
    ],
)
def test_alternate_catalog_invalid_ids_and_provenance_rejected_by_both(label, mutate, tmp_path, binaries):
    from bikecraft.catalog_schema import Catalog

    catalog = load(CATALOG)
    mutate(catalog)
    with pytest.raises(ValueError):
        Catalog.model_validate(catalog)

    bad_path = tmp_path / f"{label}.json"
    bad_path.write_text(json.dumps(catalog), encoding="utf-8")
    rust = subprocess.run(
        [str(binaries[0]), "--catalog-file", str(bad_path), "catalog-manifest"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=15,
    )
    assert rust.returncode != 0, f"Rust accepted invalid alternate catalog ({label})"
    assert rust.stderr.strip(), f"Expected diagnostic error for {label}"


def test_size_run_cli_replays_the_same_preview_and_apply(tmp_path, binaries):
    request = tmp_path / "request.json"
    payload = {"document": load(FIXTURES / "core_contract/v1/road.json"), "action": "preview",
               "rules": {"base": "L", "source": "endurance_road", "height": 1756, "height_step": 50}}
    for action in ("preview", "apply"):
        payload["action"] = action
        request.write_text(json.dumps(payload), encoding="utf-8")
        results = []
        for command in ([binaries[0]], [sys.executable, "-m", "bikecraft.cli"]):
            result = subprocess.run([*command, "size-run", str(request)], capture_output=True,
                                    cwd=ROOT, env=python_env(binaries), check=True)
            results.append(json.loads(result.stdout))
        assert_parity(*results)
        assert [row["label"] for row in results[0]["rows"]] == ["S", "M", "L", "XL", "XXL"]
        payload["expected"] = results[0]["expected"]
        payload["selected"] = [-1]
    assert len(results[0]["document"]["size_family"]["members"]) == 2
