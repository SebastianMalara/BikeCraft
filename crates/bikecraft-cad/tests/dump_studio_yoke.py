"""Dump the Albarda Studio plan in portable form and measure its OCP solids.

Run from the repo root with PYTHONPATH=src, the native CLI, and the OCP extra.
Studio's direct STEP route rejects the document, so use the SolidCraft command
plan from its Generate 3D route as the geometry source.
"""
import json
from pathlib import Path

from bikecraft import native_runtime, step_ocp
from bikecraft.assembly import load_project
from bikecraft.solidcraft import compile_frame


def endpoint(origin, axis, length):
    return [point + length * direction for point, direction in zip(origin, axis)]


def main():
    directory = Path(__file__).resolve().parent
    raw = json.loads((directory.parents[2] / "examples/albarda-m.json").read_text())
    document = load_project(raw)
    studio = compile_frame(document.geometry, document=document)
    names = {
        "Head_tube_PROXY": "head_tube",
        "BB_shell_PROXY": "bb_shell",
        "Bent_seat_tube_PROXY": "seat_tube",
        "Left_chainstay_PROXY": "chainstay_left",
        "Left_seatstay_PROXY": "seatstay_left",
        "Drive_chainstay_PROXY": "chainstay_drive",
        "Drive_seatstay_PROXY": "seatstay_drive",
    }
    planes, profiles, parameters = {}, {}, {}
    bodies = []
    for command in studio["commands"]:
        kind, params = command["command"], command["params"]
        studio_name = params.get("body_name")
        name = names.get(studio_name, studio_name)
        if kind == "sketch.create":
            sketch = params["name"]
            planes[sketch] = params["plane"]
        elif kind == "sketch.line" and params.get("closed"):
            profiles[sketch] = params["points"]
        elif kind == "parameters.add":
            parameters[params["name"]] = float(params["expression"].removesuffix(" mm"))
        elif kind == "solid.revolve":
            plane, profile = planes[params["sketch"]], profiles[params["sketch"]]
            length = max(s for s, _ in profile)
            if name == "bb_shell":
                bodies.append(dict(name=name, kind="bb_shell", width=length,
                                   diameter=2 * profile[0][1], bore=2 * profile[-1][1]))
            else:
                bodies.append(dict(name=name, kind="revolution", start=plane["origin"],
                                   end=endpoint(plane["origin"], plane["x_dir"], length),
                                   profile=profile))
        elif kind == "solid.pipe":
            assert name == "seat_tube"
            curve = studio["geometry"]["seat_curve"]
            bodies.append(dict(name=name, kind="bent_tube", samples=curve["samples"],
                               radius=curve["radius"], diameter=parameters[params["diameter"]],
                               wall=parameters[params["wall"]]))
        elif kind == "solid.cylinder":
            assert name == "Drive_yoke_ENVELOPE_ONLY"
            length, radius = params["height"], params["diameter"] / 2
            bodies.append(dict(name=name, kind="revolution", start=params["base"],
                               end=endpoint(params["base"], params["axis"], length),
                               profile=[[0, 0], [0, radius], [length, radius], [length, 0]]))
        elif studio_name is not None:
            raise ValueError(f"Unhandled Studio body command: {kind}")

    assert len(bodies) == 10
    datums = native_runtime.run("frame.interfaces", {"document": raw, "space": "ground"})["datums"]
    plan = dict(version=1, units="mm", label=document.geometry.name, profile="frame",
                datums=datums, bodies=bodies,
                limitations=[line for line in studio["limitations"] if line.startswith("Yoke ")])
    assert len(plan["limitations"]) == 1
    (directory / "fixtures/albarda-m.plan.json").write_text(json.dumps(plan, indent=2) + "\n")

    ocp = step_ocp._load_ocp()
    measurements = []
    for spec in step_ocp.validate_plan(plan):
        solid = step_ocp.make_solid(ocp, spec)
        measured = step_ocp._measure(ocp, solid, spec.name, precise=True)
        measurements.append(dict(id=spec.name, bbox_mm=measured["bbox_mm"],
                                 volume_mm3=measured["volume_mm3"]))
    rows = ",\n".join(f"  {json.dumps(body)}" for body in measurements)
    (directory / "fixtures/albarda-m.ocp.json").write_text(f"[\n{rows}\n]\n")


if __name__ == "__main__":
    main()
