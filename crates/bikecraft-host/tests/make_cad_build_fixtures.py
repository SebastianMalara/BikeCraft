"""Write the Python SolidCraft references for `tests/cad_build.rs` (the CAD gate).

Each `fixtures/cad_build/<tool>.python.json` holds, per body, the volume and
bounds SolidCraft measured on the Python build of the same example inputs the
Rust test builds (`measurements.json` of the build folder), plus the Rust body
names that differ (`names`) and the bodies only one side models.

From the repository root, with the dev venv, SolidCraft and a native core CLI
built from this checkout with `--features step`:

    PYTHONPATH=src BIKECRAFT_CORE_BINARY=$PWD/target/release/bikecraft-core-cli \
    BIKECRAFT_SOLIDCRAFT_CLI=/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli \
    .venv/bin/python crates/bikecraft-host/tests/make_cad_build_fixtures.py [tool ...]

Name tools to write only their files (each case still builds, so list the ones
you need). The assembly cases write `assembly_build`, `assembly_build_partial` and
one `assembly_build_<section>` per attached section, plus `assembly_build_all_sections`
(Rust builds every section of it), `assembly_build_seating_custom`, `assembly_build_seating_thin`, `assembly_build_seat_sleeves`,
`assembly_build_brakes_rim`, `assembly_build_cargo_rack`, `assembly_build_cargo_outline`, `assembly_build_bridge_drilled` and
`assembly_build_brakes_bridge` (modelled:
nothing omitted), with the input documents under
`tests/fixtures/mcp_parity/inputs/assembly-sections/`.

Each fixture also records what Python's report says that the Rust response must
match (`response`: `body_count`, `warnings`, `miter_joints`, `limitations`), and which section each
Python-only body belongs to (`python_only_by_section`).
"""

import asyncio
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from bikecraft import native_runtime, server
from bikecraft.beam_study import build_beam
from bikecraft.models import FrameSpec
from bikecraft.specifications import SpecDocument
from bikecraft.assembly import load_project
from bikecraft.solidcraft import build_assembly, build_bakfiets, build_frame, build_power_unit, build_tandem

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent / "fixtures/cad_build"
SECTION_DOCUMENTS = ROOT / "tests/fixtures/mcp_parity/inputs/assembly-sections"
# The attached sections in `ATTACHED_SECTIONS` order, each added to a bare assembly by
# the Python tool that edits it. The plan models every section.
SECTIONS = {
    "seating": lambda document: server.assembly_seating(document, {}),
    "drivetrain": lambda document: server.assembly_drivetrain(document, {}),
    "brakes": lambda document: server.assembly_brakes(document, {}),
    "fenders": lambda document: server.assembly_fenders(document, {"front": {}, "rear": {}}),
    "pump": lambda document: server.assembly_pump(document, {}),
    "rack": lambda document: server.assembly_rack(document, {}),
    "cargo": lambda document: server.assembly_cargo(document, {"frame_bag": {}}),
}


def example(name):
    return json.loads((ROOT / "examples" / name).read_text())


# Python SolidCraft body name for each Rust plan body that is named differently.
NAMES = {
    "head_tube": "Head_tube_PROXY",
    "bb_shell": "BB_shell_PROXY",
    "seat_tube": "Bent_seat_tube_PROXY",
    "chainstay_left": "Left_chainstay_PROXY",
    "chainstay_drive": "Drive_chainstay_PROXY",
    "seatstay_left": "Left_seatstay_PROXY",
    "seatstay_drive": "Drive_seatstay_PROXY",
}


def python_name(name):
    for side in ("front", "rear"):
        if name.startswith(side + "_wheel_"):
            return f"wheel_{side}_" + name.removeprefix(side + "_wheel_")
    if name.startswith("extra_") and not name.startswith("extra_tube_"):
        return "extra_tube_" + name.removeprefix("extra_").replace("-", "_")
    return NAMES.get(name, name)


async def cases(root):
    spec = example("albarda-m.json")
    document = example("albarda-custom-m.json")
    frame = native_runtime.run("document.normalize", {"document": spec})["document"]
    yield "frame_build", {"document": frame}, await build_frame(FrameSpec.model_validate(spec), root=root)
    yield "document_build", {"document": document}, await build_frame(
        SpecDocument.model_validate(document).geometry, root=root, document=SpecDocument.model_validate(document))
    tandem, configuration = example("tandem-reference-frame.json"), example("tandem-two-station-study.json")
    study = native_runtime.run("study.document.create", {"kind": "tandem", "document": tandem, "configuration": configuration})
    yield "tandem_build", {"document": study}, await build_tandem(tandem, configuration, root=root)
    cargo, configuration = example("step-through-study.json"), example("bakfiets-long-john-study.json")
    study = native_runtime.run("study.document.create", {"kind": "bakfiets", "document": cargo, "configuration": configuration, "handlebar_deg": 32})
    yield "bakfiets_build", {"document": study}, await build_bakfiets(cargo, configuration, 32, root=root)
    beam = example("beam-plate-path-study.json")
    yield "beam_document_build", {"document": beam}, await build_beam(beam, root=root)
    portable = example("power-unit-study-document.json")
    study = native_runtime.run("study.document.create", {"kind": "power_unit", "document": portable["document"], "configuration": portable["configuration"]})
    yield "power_unit_build", {"document": study, "python_build": True}, await build_power_unit(portable["document"], portable["configuration"], root=root)
    # Two assemblies the plan models completely: one without seating and one seated gravel bike.
    for tool, name in (("assembly_build", "albarda-custom-assembly.json"), ("assembly_build_partial", "gravel-seating.json")):
        assembly = example(name)
        yield tool, {"document": assembly, "omit_attached_sections": True, "python_build": True}, await build_assembly(
            load_project(assembly), root=root)
    # Each section alone, and all seven together, on the assembly the plan models fully
    # (the plan models every section, so nothing is Python-only).
    SECTION_DOCUMENTS.mkdir(parents=True, exist_ok=True)
    bare = example("albarda-custom-assembly.json")
    everything = bare
    for section, add in SECTIONS.items():
        alone = add(bare)["document"]
        everything = add(everything)["document"]
        for tool, assembly in ((f"assembly_build_{section}", alone),):
            (SECTION_DOCUMENTS / f"{section}.json").write_text(json.dumps(assembly, indent=1) + "\n")
            yield tool, {"document": assembly, "omit_attached_sections": True, "python_build": True}, await build_assembly(
                load_project(assembly), root=root)
    # Saddles that are not the default: a long tilted one with a fore-aft offset and a thin steep
    # one, so the loft is compared with Python's across the dimensions the solver allows.
    for name, changes in (
        ("seating-custom", {"saddle_length_mm": 230, "saddle_width_mm": 150, "saddle_thickness_mm": 9,
                            "saddle_tilt_deg": -12, "saddle_fore_aft_mm": 12}),
        ("seating-thin", {"saddle_length_mm": 120, "saddle_width_mm": 70, "saddle_thickness_mm": 3,
                          "saddle_tilt_deg": 30}),
    ):
        seated = server.assembly_seating(bare, changes)["document"]
        (SECTION_DOCUMENTS / f"{name}.json").write_text(json.dumps(seated, indent=1) + "\n")
        yield f"assembly_build_{name.replace('-', '_')}", {"document": seated, "omit_attached_sections": True, "python_build": True}, await build_assembly(
            load_project(seated), root=root)
    # Both seat sleeves are bodies of the plan: nothing is omitted.
    sleeved = json.loads(json.dumps(bare))
    for key in ("seat_sleeve", "seat_sleeve_lower"):
        sleeved["frame"]["geometry"][key] = {"length_mm": 60, "wall_mm": 1.5, "setback_mm": 8, "radial_gap_mm": 0.2}
    (SECTION_DOCUMENTS / "seat-sleeves.json").write_text(json.dumps(sleeved, indent=1) + "\n")
    yield "assembly_build_seat_sleeves", {"document": sleeved, "omit_attached_sections": True, "python_build": True}, await build_assembly(
        load_project(sleeved), root=root)
    # Rim brakes with no drilled bridge, as `tests/test_rim_brakes.py` mounts them: a central front brake
    # and a cantilever rear one. Pads, arms, bosses and the caliper bridge get their own witness. The
    # default seating the brake tool adds is left out.
    rim = native_runtime.run("assembly.brakes", {"document": native_runtime.run("project.new", {"preset": "gravel"})["document"], "changes": {
        "front": {"kind": "rim", "mount_setback_mm": 8},
        "rear": {"kind": "rim", "mount_family": "cantilever", "angle_deg": 73}}})["document"]
    rim.pop("seating", None)
    (SECTION_DOCUMENTS / "brakes-rim.json").write_text(json.dumps(rim, indent=1) + "\n")
    yield "assembly_build_brakes_rim", {"document": rim, "omit_attached_sections": True, "python_build": True}, await build_assembly(
        load_project(rim), root=root)
    # Rear bridges with a drilled brake hole, as `tests/test_rear_triangle_cad.py` builds them: a chain bridge
    # with a nut recess and a seat bridge (rise, oval section) with a hole and a recess on the other side.
    # The second case clamps the rear rim brake to that seat bridge, as `tests/test_rim_brakes.py` does.
    frame = native_runtime.run("project.rear_triangle", {"document": bare["frame"]})["document"]
    config = frame["geometry"]["rear_triangle"]
    config["bridges"] = {
        "chain_bridge": dict(from_dropout_mm=310, diameter_mm=18, wall_mm=2.4, brake_hole_diameter_mm=6,
                             brake_nut_recess=dict(side="negative", diameter_mm=8.6, depth_mm=1.7)),
        "seat_bridge": dict(axle_to_hole_face_xz_mm=330, diameter_mm=16, normal_diameter_mm=10, wall_mm=1.5, rise_mm=8,
                            brake_hole_diameter_mm=6,
                            brake_nut_recess=dict(side="positive", diameter_mm=8.2, depth_mm=1.15))}
    drilled = {**bare, "frame": native_runtime.run("project.rear_triangle", {"document": frame, "configuration": config})["document"]}
    # The clamped bridge puts its nut recess on the face opposite the brake, and the mount declares the
    # measured stud and nut, so the plan builds `brakes_rear_rim_stud` and `brakes_rear_rim_recessed_nut`.
    opposite = json.loads(json.dumps(config))
    opposite["bridges"]["seat_bridge"]["brake_nut_recess"]["side"] = "negative"
    behind = {**bare, "frame": native_runtime.run("project.rear_triangle", {"document": frame, "configuration": opposite})["document"]}
    measured_hardware = {"stud_diameter_mm": 5.5, "stud_length_mm": 12, "stud_threaded_length_mm": 10, "nut_head_diameter_mm": 7.9,
                         "nut_barrel_diameter_mm": 5.7, "nut_barrel_length_mm": 4, "nut_thread_depth_mm": 9, "min_engagement_mm": 6,
                         "nut_bore_depth_mm": 10}
    clamped = native_runtime.run("assembly.brakes", {"document": behind, "changes": {"rear": {"kind": "rim", "bridge_mount": {
        "bridge": "seat_bridge", "body_side": "positive", "hardware": measured_hardware}}}})["document"]
    # A bent oval seat bridge (25 mm rise) with a wide 10 mm hole and no recess: the removed wall is
    # the largest share of the bridge here, so Python's integral and Rust's cut are both stressed.
    config["bridges"] = {"seat_bridge": dict(axle_to_hole_face_xz_mm=330, diameter_mm=16, normal_diameter_mm=10, wall_mm=1.5,
                                             rise_mm=25, brake_hole_diameter_mm=10)}
    bent = {**bare, "frame": native_runtime.run("project.rear_triangle", {"document": frame, "configuration": config})["document"]}
    for name, document in (("bridge-drilled", drilled), ("brakes-bridge", clamped), ("bridge-bent", bent)):
        document.pop("seating", None)
        (SECTION_DOCUMENTS / f"{name}.json").write_text(json.dumps(document, indent=1) + "\n")
        yield "assembly_build_" + name.replace("-", "_"), {"document": document, "omit_attached_sections": True, "python_build": True}, await build_assembly(
            load_project(document), root=root)
    # A frame bag with its own convex outline: the generated one drawn 10 % smaller about its centre.
    generated = native_runtime.run("assembly.solve", {"document": SECTIONS["cargo"](bare)["document"]})["cargo"]["frame_bag"]["primitives"][0]["outline_mm"]
    centre = [sum(p[k] for p in generated) / len(generated) for k in (0, 1)]
    outline = [[round(centre[k] + 0.9 * (p[k] - centre[k]), 3) for k in (0, 1)] for p in generated]
    shaped = native_runtime.run("assembly.cargo", {"document": bare, "changes": {"frame_bag": {"outline_mm": outline}}})["document"]
    (SECTION_DOCUMENTS / "cargo-outline.json").write_text(json.dumps(shaped, indent=1) + "\n")
    yield "assembly_build_cargo_outline", {"document": shaped, "omit_attached_sections": True, "python_build": True}, await build_assembly(
        load_project(shaped), root=root)
    # Cargo on a rack: the frame bag, a rack load and a pannier each side. The seating the tools add is left out.
    loaded = native_runtime.run("assembly.cargo", {"document": native_runtime.run("assembly.rack", {"document": bare, "changes": {}})["document"], "changes": {
        "frame_bag": {},
        "rack_load": {"length_mm": 220, "width_mm": 140, "height_mm": 110, "offset_mm": 10, "lateral_mm": 0},
        "pannier_left": {"length_mm": 260, "width_mm": 120, "height_mm": 300, "offset_mm": 0, "drop_mm": 20, "rail_gap_mm": 8},
        "pannier_right": {"length_mm": 260, "width_mm": 120, "height_mm": 300, "offset_mm": 0, "drop_mm": 20, "rail_gap_mm": 8}}})["document"]
    (SECTION_DOCUMENTS / "cargo-rack.json").write_text(json.dumps(loaded, indent=1) + "\n")
    yield "assembly_build_cargo_rack", {"document": loaded, "omit_attached_sections": True, "python_build": True}, await build_assembly(
        load_project(loaded), root=root)
    (SECTION_DOCUMENTS / "all.json").write_text(json.dumps(everything, indent=1) + "\n")
    yield "assembly_build_all_sections", {"document": everything, "omit_attached_sections": True, "python_build": True}, await build_assembly(
        load_project(everything), root=root)


async def main():
    solidcraft = subprocess.run([os.environ["BIKECRAFT_SOLIDCRAFT_CLI"], "--version"],
                                capture_output=True, text=True, check=True).stdout.strip()
    revision = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as root:
        async for tool, payload, result in cases(Path(root)):
            if len(sys.argv) > 1 and tool not in sys.argv[1:]:
                continue
            folder = Path(result["directory"])
            measured = json.loads((folder / "measurements.json").read_text())
            bodies = {b["name"]: {"volume_mm3": b["volume_mm3"], "bbox": [b["bbox"]["min"], b["bbox"]["max"]]}
                      for b in measured["bodies"]}
            rust = [b["name"] for b in native_runtime.run("project.cad_plan", payload)["bodies"]]
            names = {name: python_name(name) for name in rust if name not in bodies and python_name(name) in bodies}
            mapped = [names.get(name, name) for name in rust]
            matched = set(mapped)
            rust_only = sorted(matched - bodies.keys())
            python_only = sorted(bodies.keys() - matched)
            omitted = native_runtime.run("project.cad_plan", payload).get("omitted", [])
            # Python-only bodies are acceptable only when Rust says it left something out,
            # and each belongs to one of the sections it names (`<section>_<id>`).
            by_section = {section: [n for n in python_only if n.startswith(section + "_")]
                          for section in omitted if section in SECTIONS}
            tied = sorted(name for names_ in by_section.values() for name in names_)
            if rust_only or (python_only and not omitted) or len(mapped) != len(matched) or tied != python_only:
                raise ValueError(f"{tool}: bodies differ. Missing in Rust: {python_only}. "
                                 f"Missing in Python: {rust_only}. Mapped Rust bodies: {mapped}. "
                                 f"Python-only by omitted section: {by_section}")
            if any(not names_ for names_ in by_section.values()):
                raise ValueError(f"{tool}: an omitted section has no Python body: {by_section}")
            fixture = {
                "tool": tool,
                "generated_with": {"commit": revision, "solidcraft": solidcraft, "python": "bikecraft.solidcraft build_plan"},
                "names": names,
                "rust_only": [],
                "python_only": python_only,
                "python_only_by_section": by_section,
                "omitted": omitted,
                "response": {key: result[key] for key in ("body_count", "warnings", "miter_joints", "limitations") if key in result},
                "bodies": bodies,
            }
            validation = json.loads((folder / "validation.json").read_text())
            if "power_unit_checks" in validation:
                fixture["power_unit_checks"] = validation["power_unit_checks"]
            (OUT / f"{tool}.python.json").write_text(json.dumps(fixture, indent=1) + "\n")
            print(tool, len(bodies), "matched bodies")


if __name__ == "__main__":
    sys.exit(asyncio.run(main()))
