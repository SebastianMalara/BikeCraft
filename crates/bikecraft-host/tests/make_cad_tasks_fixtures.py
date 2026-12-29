"""Write the Python SolidCraft references for `tests/cad_tasks.rs` (the CAD gate).

`fixtures/cad_tasks/` holds the supplied STEP inputs (`yoke.step`, `cage.step`,
made once by SolidCraft as the Python tests make them; pass `--new-steps` to
remake them) and `python.json`: each case's inputs and what Python's SolidCraft
scripts report for it, with SolidCraft's measure of the reference body in each
study STEP. The Rust test runs the same cases with cadrum and compares.

From the repository root, with the dev venv, SolidCraft and a native core CLI
built from this checkout with `--features step`:

    PYTHONPATH=src BIKECRAFT_CORE_BINARY=$PWD/target/release/bikecraft-core-cli \
    BIKECRAFT_SOLIDCRAFT_CLI=/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli \
    .venv/bin/python crates/bikecraft-host/tests/make_cad_tasks_fixtures.py
"""

import asyncio
import hashlib
import json
import math
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft import native_runtime
from bikecraft.catalog_schema import AssetDatum
from bikecraft.models import FrameSpec
from bikecraft.project_tasks import (AccessoryCorridorCheck, AccessoryFastenerCheck, SuppliedStep,
                                     TaskContext, YokeImport, run_task)
from bikecraft.reference_mount import mount_catalog_reference, mount_supplied_accessory, mount_supplied_yoke
from bikecraft.solidcraft import build_frame, decode_result
from bikecraft.tube_interior import verify_tube_interior, verify_tube_interior_stations

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent / "fixtures/cad_tasks"
SOLIDCRAFT = os.environ["BIKECRAFT_SOLIDCRAFT_CLI"]
IDENTITY = {"origin_mm": [0, 0, 0], "x_axis": [1, 0, 0], "y_axis": [0, 1, 0], "z_axis": [0, 0, 1]}
ROAD = "tests/fixtures/core_contract/v1/road.json"
ASSEMBLY = "examples/albarda-custom-assembly.json"


def load(path):
    return json.loads((ROOT / path).read_text())


def command(name, /, **params):
    return {"command": name, "params": params}


async def make_step(path, name, outline, thickness):
    """An extruded U outline in SolidCraft, exported as STEP (as the Python tests do)."""
    server = StdioServerParameters(command=SOLIDCRAFT, args=["mcp", "--headless", "--allow-path", str(path.parent)])
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()

            async def call(tool, **arguments):
                return decode_result(await session.call_tool(tool, arguments))

            await call("new_design", name=name)
            await call("batch", commands=[
                command("sketch.create", name="profile", plane={"origin": [0, 0, 0], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]}),
                command("sketch.line", points=outline, closed=True, infer=False),
                command("sketch.finish"),
                command("solid.extrude", sketch="profile", distance=thickness, direction="symmetric",
                        operation="new", body_name=name),
            ], verbose=False, rollback=True)
            await call("export", path=str(path))


def evaluate(step):
    """SolidCraft's per-body name, volume and bounds of a STEP file."""
    out = subprocess.run([SOLIDCRAFT, "eval", "--in", str(step)], capture_output=True, text=True, check=True)
    return [{"name": b["name"], "volume_mm3": b["volume_mm3"], "bbox": [b["bbox"]["min"], b["bbox"]["max"]]}
            for b in json.loads(out.stdout)["bodies"]]


def parameters(data, datum, size):
    return {"metadata": {"sha256": hashlib.sha256(data).hexdigest(), "unit": "mm", "license_id": "CC0-1.0",
                         "rights_source_id": "bikecraft-test", "attribution": "BikeCraft test", "datum": datum},
            "expected_size_mm": size, "size_tolerance_mm": .01}


def in_ground_coordinates(document, datum):
    operation = "assembly.solve" if "assembly_version" in document else "frame.solve"
    solved = native_runtime.run(operation, {"document": document})
    angle = math.radians(solved.get("geometry", solved)["ground_pitch_deg"])
    c, s = math.cos(angle), math.sin(angle)
    return {key: [v[0]*c - v[2]*s, v[1], v[0]*s + v[2]*c] for key, v in datum.items()}


def study(report):
    """The study report fields both ports share, and SolidCraft's measure of its STEP."""
    bodies = evaluate(report["step"])
    kept = {key: report[key] for key in ("matrix_row_major_3x4", "target_point_mm", "measurement", "evidence")
            if key in report}
    # SolidCraft inserts the reference last and keeps the supplied body's own name.
    return {**kept, "body_count": len(bodies), "reference": bodies[-1]}


async def cases(work, yoke, cage):
    road, assembly = load(ROAD), load(ASSEMBLY)
    yoke_params = parameters(yoke, {**IDENTITY, "origin_mm": [10, 5, 2]}, [40, 70, 8])
    context = {"decisions": [], "assumptions": ["Machined study shape"], "sources": ["Original BikeCraft test yoke"]}
    for name, size in (("import_yoke_passed", [40, 70, 8]), ("import_yoke_failed", [40, 60, 8])):
        request = {**yoke_params, "expected_size_mm": size}
        report = (await run_task(road, YokeImport.model_validate(request), TaskContext.model_validate(context),
                                 step=yoke))["report"]
        yield name, {"task": "import_yoke", "document": ROAD, "step": "yoke.step", "parameters": request,
                     "context": context}, {"evidence": report["evidence"]}

    rotated = {"origin_mm": [-30, -15, 25], "x_axis": [0, 1, 0], "y_axis": [-1, 0, 0], "z_axis": [0, 0, 1]}
    for name, document in (("yoke_road", ROAD), ("yoke_assembly", ASSEMBLY)):
        inputs = {"task": "mount_supplied_yoke", "document": document, "step": "yoke.step",
                  "parameters": yoke_params, "target": rotated}
        report = await mount_supplied_yoke(load(document), SuppliedStep.model_validate(yoke_params),
                                           AssetDatum.model_validate(rotated), yoke)
        yield name, inputs, study(report)

    # The yoke web starts at local X=0; the tire reaches axle_x + outer radius at Z=drop.
    tire_params = parameters(yoke, IDENTITY, [40, 70, 8])
    wheel = assembly["wheels"]["rear"]
    outer_radius = wheel["tire_bsd_mm"] / 2 + wheel["tire_height_mm"]
    geometry = native_runtime.preview(assembly, "side")["effective_geometry"]
    drop = geometry["bb_drop"]
    axle_x = -math.sqrt(geometry["chainstay"] ** 2 - drop ** 2)
    for name, gap in (("yoke_tire_separated", 14), ("yoke_tire_overlap", -2)):
        target = in_ground_coordinates(assembly, {**IDENTITY, "origin_mm": [axle_x + outer_radius + gap, 0, drop]})
        inputs = {"task": "mount_supplied_yoke", "document": ASSEMBLY, "step": "yoke.step",
                  "parameters": tire_params, "target": target, "check_rear_tire": True}
        report = await mount_supplied_yoke(assembly, SuppliedStep.model_validate(tire_params),
                                           AssetDatum.model_validate(target), yoke, check_rear_tire=True)
        yield name, inputs, study(report)

    # The drivetrain checks of the supplied yoke: the chainring's declared outer disc, the crank
    # arms at the saved phase and their full revolutions, against the yoke and the chainstays. The
    # project is the mixte study without the sections the CAD plan does not model yet.
    drive = load("examples/mixte-mounted-assembly-study.json")
    for section in ("seating", "brakes"):
        del drive[section]
    drive["drivetrain"]["chainrings"][0]["outer_diameter_mm"] = 180
    (work / "drive.json").write_text(json.dumps(drive))
    checks = {"chainring_id": "chainring_0_outer", "check_crank_arms": True, "check_crank_sweep": True,
              "check_chainstay_crank_sweep": True}
    for name, origin in (("yoke_drivetrain_overlap", [30, -47, 0]), ("yoke_drivetrain_separated", [30, 0, 400])):
        target = in_ground_coordinates(drive, {**IDENTITY, "origin_mm": origin})
        inputs = {"task": "mount_supplied_yoke", "document": "drive.json", "step": "yoke.step",
                  "parameters": tire_params, "target": target, **checks}
        report = await mount_supplied_yoke(drive, SuppliedStep.model_validate(tire_params),
                                           AssetDatum.model_validate(target), yoke, **checks)
        yield name, inputs, study(report)

    # The synthetic cage against a real modeled water-bottle boss (Python's corridor study).
    mounted = native_runtime.run("assembly.accessories", {"document": road, "mounts": [
        {"id": "water", "tube": "down_tube", "equipment": "bosses"}]})["document"]
    (work / "water.json").write_text(json.dumps(mounted))
    cage_params = parameters(cage, IDENTITY, [40, 30, 4])
    tool = {"mount_id": "water", "boss_index": 1, "tool_radius_mm": 2., "approach_length_mm": 40.}
    fastener = {"mount_id": "water", "boss_index": 1, "seated_head_offset_mm": 2., "head_diameter_mm": 4.,
                "head_height_mm": 4., "shank_diameter_mm": 2., "shank_length_mm": 10., "insertion_travel_mm": 20.}
    boss = native_runtime.run("project.boss_access", {"document": mounted, "configuration": {
        "tool_radius_mm": 2, "approach_length_mm": 40}})["rows"][0]
    start, end = boss["corridor"]["start_mm"], boss["corridor"]["end_mm"]
    z = [(b - a) / 40 for a, b in zip(start, end)]
    x = [0., 1., 0.]
    y = [z[1]*x[2] - z[2]*x[1], z[2]*x[0] - z[0]*x[2], z[0]*x[1] - z[1]*x[0]]

    def datum(base, local_x, along):
        return {"origin_mm": [base[i] + along*z[i] - local_x*x[i] - 15*y[i] for i in range(3)],
                "x_axis": x, "y_axis": y, "z_axis": z}

    for name, target, checks in (
        ("cage_corridor_overlap", datum(start, 2, 20), {"corridor_check": tool}),
        ("cage_corridor_separated", datum(start, 20, 20), {"corridor_check": tool, "fastener_check": fastener}),
        ("cage_capsule_cap", datum(end, 2, 2.5), {"capsule_check": tool}),
        ("cage_capsule_separated", datum(start, 20, 20), {"capsule_check": tool}),
    ):
        inputs = {"task": "mount_supplied_accessory", "document": "water.json", "kind": "cage", "step": "cage.step",
                  "parameters": cage_params, "target": target, **checks}
        typed = {key: (AccessoryFastenerCheck if key == "fastener_check" else AccessoryCorridorCheck).model_validate(value)
                 for key, value in checks.items()}
        report = await mount_supplied_accessory(mounted, "cage", SuppliedStep.model_validate(cage_params),
                                                AssetDatum.model_validate(target), cage, **typed)
        yield name, inputs, study(report)

    report = await mount_catalog_reference(road, "openframe-dl0009-v02")
    yield "catalog_reference", {"task": "mount_catalog_reference", "document": ROAD,
                                "component_id": "openframe-dl0009-v02"}, study(report)

    yield await tube_interior_case(work, "tube_interior", "top_tube", FrameSpec(tube_overrides={"top_tube": {
        "stock_length_mm": 900, "trim_start_mm": 20, "reverse": False, "source": "independent study",
        "stations": taper([(0, 32, 1.2), (300, 40, .8), (900, 56, 1.4)])}}))
    # A tapered seat tube, whose wall also changes along its length.
    yield await tube_interior_case(work, "tube_interior_seat", "seat_tube", FrameSpec(
        seat_bend_height=30, seat_bend_offset=0, tube_overrides={"seat_tube": {
            "stock_length_mm": 600, "trim_start_mm": 20, "reverse": False, "roll_deg": 0, "bends": [],
            "source": "independent study", "stations": taper([(0, 32, 1.2), (200, 40, .8), (600, 56, 1.4)])}}))


def taper(rows):
    return [{"s_mm": s, "kind": "round", "width_mm": d, "height_mm": d, "wall_mm": w} for s, d, w in rows]


async def tube_interior_case(work, name, role, spec):
    """The Python witnesses of one tapered custom tube, at three sections."""
    built = await build_frame(spec, root=work / "frames" / name)
    fractions = [.25, .5, .75]
    inputs = {"task": "tube_interior", "spec": spec.model_dump(mode="json"), "role": role, "fractions": fractions}
    witnesses = [await verify_tube_interior(Path(built["directory"]), role, f) for f in fractions]
    stations = await verify_tube_interior_stations(Path(built["directory"]), role, fractions)
    return name, inputs, {"witnesses": witnesses, "stations": [row["status"] for row in stations["stations"]]}


async def main():
    OUT.mkdir(parents=True, exist_ok=True)
    yoke_path, cage_path = OUT / "yoke.step", OUT / "cage.step"
    # Each missing file is made; `--new-steps` remakes both.
    remake = "--new-steps" in sys.argv
    if remake or not yoke_path.exists():
        await make_step(yoke_path, "yoke", [[0, -35], [40, -35], [40, -25], [10, -25], [10, 25], [40, 25], [40, 35], [0, 35]], 8)
    if remake or not cage_path.exists():
        await make_step(cage_path, "cage", [[0, 0], [40, 0], [40, 30], [36, 30], [36, 4], [4, 4], [4, 30], [0, 30]], 4)
    revision = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()
    version = subprocess.run([SOLIDCRAFT, "--version"], capture_output=True, text=True, check=True).stdout.strip()
    core = hashlib.sha256(Path(os.environ["BIKECRAFT_CORE_BINARY"]).read_bytes()).hexdigest()
    fixture = {"generated_with": {"commit": revision, "solidcraft": version, "core_binary_sha256": core,
                                  "python": "bikecraft project_tasks, reference_mount, tube_interior"},
               "cases": {}}
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        os.environ["BIKECRAFT_OUTPUT_DIR"] = str(work / "output")
        async for name, inputs, python in cases(work, yoke_path.read_bytes(), cage_path.read_bytes()):
            if inputs.get("document") in ("water.json", "drive.json"):
                inputs["document_json"] = json.loads((work / inputs["document"]).read_text())
                del inputs["document"]
            fixture["cases"][name] = {"inputs": inputs, "python": python}
            print(name, "done", flush=True)
    (OUT / "python.json").write_text(json.dumps(fixture, indent=1) + "\n")


if __name__ == "__main__":
    sys.exit(asyncio.run(main()))
