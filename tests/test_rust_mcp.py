"""Golden responses from the Python FastMCP and Rust stdio servers."""

import asyncio
from copy import deepcopy
from dataclasses import dataclass
import json
from inspect import cleandoc
import os
from pathlib import Path
import subprocess
import sys
from contextlib import asynccontextmanager
from datetime import timedelta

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
CATALOG = ROOT / "src" / "bikecraft" / "data" / "catalog.json"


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
            assert schema == reference.model_dump(exclude={"description"}), name
            assert cleandoc(tool.description) == cleandoc(reference.description), name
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
