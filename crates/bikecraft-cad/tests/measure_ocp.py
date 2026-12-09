"""Regenerate the Rust preview acceptance measurements from real OCP solids.

From the repo root, set PYTHONPATH=src and run this script with the prototype's
OCP environment. No Rust output is used to generate the reference.
"""
import json
from pathlib import Path

from bikecraft import step_ocp


def main():
    directory = Path(__file__).resolve().parent
    fixtures = directory.parents[2] / "prototypes/cadrum-step/fixtures"
    ocp = step_ocp._load_ocp()
    reference = {}
    for path in sorted(fixtures.glob("*.plan.json")):
        name = path.name.removesuffix(".plan.json")
        with path.open() as source:
            specs = step_ocp.validate_plan(json.load(source))
        measurements = []
        for spec in specs:
            solid = step_ocp.make_solid(ocp, spec)
            measured = step_ocp._measure(ocp, solid, spec.name, precise=True)
            measurements.append({
                "id": spec.name,
                "bbox_mm": [[round(value, 8) for value in bound] for bound in measured["bbox_mm"]],
                "volume_mm3": round(measured["volume_mm3"], 8),
            })
        reference[name] = measurements
        print(f"{name}: {len(measurements)} valid OCP solids", flush=True)
    assert len(reference) == 11 and sum(map(len, reference.values())) == 107
    cases = []
    for name, measurements in reference.items():
        bodies = ",\n".join(f"    {json.dumps(body)}" for body in measurements)
        cases.append(f"  {json.dumps(name)}: [\n{bodies}\n  ]")
    (directory / "ocp_preview_reference.json").write_text(
        "{\n" + ",\n".join(cases) + "\n}\n", encoding="utf-8"
    )


if __name__ == "__main__":
    main()
