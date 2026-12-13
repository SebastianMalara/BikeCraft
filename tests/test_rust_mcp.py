"""Golden responses from the Python FastMCP and Rust stdio servers."""

import json
from inspect import cleandoc
import os
from pathlib import Path
import subprocess
import sys
from contextlib import asynccontextmanager
from datetime import timedelta

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.solidcraft import decode_result
from test_rust_core import assert_parity


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "tests" / "fixtures"
CATALOG = ROOT / "src" / "bikecraft" / "data" / "catalog.json"


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def core_fixture(name):
    return load(FIXTURES / "core_contract" / "v1" / f"{name}.json")


def example(name):
    return load(ROOT / "examples" / f"{name}.json")


@pytest.fixture(scope="module")
def binaries():
    if os.environ.get("BIKECRAFT_RUST_INTEGRATION") != "1":
        pytest.skip("Set BIKECRAFT_RUST_INTEGRATION=1 after building both Rust binaries")
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    extension = ".exe" if os.name == "nt" else ""
    paths = tuple(target / "release" / (name + extension) for name in ("bikecraft", "bikecraft-core-cli"))
    assert all(path.is_file() for path in paths), (
        "Run cargo build --release --locked -p bikecraft-cli -p bikecraft-core-cli"
    )
    return paths


def python_env(binaries):
    return {**os.environ, "PYTHONPATH": str(ROOT / "src"), "BIKECRAFT_CORE_BINARY": str(binaries[1])}


@asynccontextmanager
async def session(command, args, env=None):
    parameters = StdioServerParameters(command=str(command), args=args, env=env, cwd=ROOT)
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
                            "machine": load(ROOT / "src/bikecraft/studio_assets/miter-cnc-example.json")},
        "frame_miter": {**frame, "joint": "top_head", "output": "profile"},
        "frame_solve": {"spec": {"reach": 402}},
        "project_annotations": {**frame, "annotations": [{
            "id": "reach", "kind": "horizontal", "label": "Reach", "offset_mm": 55,
            "anchors": [{"kind": "datum", "datum": "bb"}, {"kind": "datum", "datum": "head_top"}],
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


RUST_PARTS_TOOLS = {
    "parts_kinds", "parts_list", "parts_get", "parts_validate",
    "parts_draft_create", "parts_draft_update", "parts_export",
    "parts_import_preview", "parts_import", "part_apply",
}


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
        assert actual.keys() == cases.keys() | RUST_PARTS_TOOLS
        for name in cases:
            tool = actual[name]
            reference = expected[name]
            schema = tool.model_dump(exclude={"description"})
            # The Rust tools can read frames carrying portable parts snapshots.
            # The Python server remains the reference for the shared inputs.
            definitions = schema["inputSchema"].get("$defs", {})
            if "FrameSpec" in definitions:
                assert definitions["FrameSpec"]["properties"].pop("parts_used")["type"] == "object"
            if "TubeAssignment" in definitions:
                revision = definitions["TubeAssignment"]["properties"].pop("revision")
                assert revision["type"] == ["integer", "null"]
            assert schema == reference.model_dump(exclude={"description"}), name
            assert cleandoc(tool.description) == cleandoc(reference.description), name
        for name, arguments in [*cases.items(), *extra]:
            py_result = await python.call_tool(name, arguments)
            rs_result = await rust.call_tool(name, arguments)
            try:
                assert not py_result.isError, f"Python rejected fixture: {py_result.content[0].text}"
                assert not rs_result.isError, f"Rust rejected fixture: {rs_result.content[0].text}"
                assert_parity(decode_result(rs_result), decode_result(py_result))
            except AssertionError as error:
                failures.append(f"{name}: {str(error)[:800]}")
    assert not failures, "\n".join(failures)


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
    payload = {"document": core_fixture("road"), "action": "preview",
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
