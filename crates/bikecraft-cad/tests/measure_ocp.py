"""Regenerate the Rust preview acceptance measurements from real OCP solids.

From the repo root, set PYTHONPATH=src and run this script with an
OCP-enabled Python environment. No Rust output is used to generate the reference.
"""
import json
from pathlib import Path

from bikecraft import step_ocp


DIRECTORY = Path(__file__).resolve().parent
REFERENCE = DIRECTORY / "ocp_preview_reference.json"
FIXTURES = DIRECTORY.parents[1] / "bikecraft-host/tests/fixtures/cad"


def reference_plan_paths():
    cases = json.loads(REFERENCE.read_text(encoding="utf-8"))
    return [FIXTURES / f"{name}.plan.json" for name in sorted(cases)]


def main():
    ocp = step_ocp._load_ocp()
    reference = {}
    for path in reference_plan_paths():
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
    REFERENCE.write_text(
        "{\n" + ",\n".join(cases) + "\n}\n", encoding="utf-8"
    )


if __name__ == "__main__":
    main()
