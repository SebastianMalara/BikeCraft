"""Run the native STEP acceptance gate with the project's OCP Python environment.

Build the bikecraft-cad release example step_export with feature step, then pass
the executable and a fresh output directory to this script. It builds fresh
step_ocp reference files and compares both files after reopening with OCP.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
PROTOTYPE = ROOT / "prototypes/cadrum-step"
sys.path.insert(0, str(ROOT / "src"))
sys.path.insert(0, str(PROTOTYPE))

from bikecraft.step_ocp import build_step
from compare_step import read


def compare(plan, expected_path, actual_path):
    expected, _ = read(expected_path)
    actual, names = read(actual_path)
    assert len(actual) == len(expected) == len(plan["bodies"]), actual_path
    assert names == [body["name"] for body in plan["bodies"]], (actual_path, names)
    assert all(r["valid"] and c["valid"] for r, c in zip(expected, actual)), actual_path

    def deltas(expected, actual):
        return {key: abs(actual[key] / expected[key] - 1) for key in ("volume", "adapt", "mesh")}

    def within_tolerance(delta):
        return delta["mesh"] <= 0.001 and min(delta["volume"], delta["adapt"]) <= 0.001

    rows = []
    for name, ref, new in zip(names, expected, actual):
        delta = deltas(ref, new)
        bounds = max(abs(a - b) for lo, hi in zip(ref["bbox"], new["bbox"]) for a, b in zip(lo, hi))
        assert within_tolerance(delta) and bounds <= 0.001, (actual_path, name, delta, bounds)
        rows.append({"name": name, "relative_volume_errors": delta, "bounds_error_mm": bounds})

    def totals(solids):
        return {key: sum(solid[key] for solid in solids) for key in ("volume", "adapt", "mesh")}

    total = deltas(totals(expected), totals(actual))
    assert within_tolerance(total), (actual_path, total)
    return {"bodies": rows, "total_relative_volume_errors": total}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exporter", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    results = {}
    fixtures = sorted((PROTOTYPE / "fixtures").glob("*.plan.json"))
    fitted = ROOT / "crates/bikecraft-host/tests/fixtures/cad/fitted-frame.plan.json"
    assert len(fixtures) == 11
    for fixture in [*fixtures, fitted]:
        name = fixture.name.removesuffix(".plan.json")
        plan = json.loads(fixture.read_text())
        reference = args.output / f"{name}.ocp.step"
        actual = args.output / f"{name}.step"
        build_step(plan, reference)
        report = subprocess.check_output([args.exporter.resolve(), fixture, actual], text=True)
        (args.output / f"{name}.report.json").write_text(report)
        assert json.loads(report)["solid_count"] == len(plan["bodies"]), actual
        results[name] = compare(plan, reference, actual)
        print(f"{name}: {len(plan['bodies'])} valid solids", flush=True)

    assert sum(len(results[p.name.removesuffix(".plan.json")]["bodies"]) for p in fixtures) == 107
    fixture = PROTOTYPE / "fixtures/advanced-tubing.plan.json"
    plan = json.loads(fixture.read_text())
    plan["bodies"] = [next(body for body in plan["bodies"] if body["kind"] == "oval_loft")]
    reference, actual = (args.output / f"one{suffix}.step" for suffix in (".ocp", ""))
    build_step(plan, reference)
    report = subprocess.check_output(
        [args.exporter.resolve(), fixture, actual, plan["bodies"][0]["name"]], text=True
    )
    assert json.loads(report)["solid_count"] == 1
    results["single_body"] = compare(plan, reference, actual)
    (args.output / "comparison.json").write_text(json.dumps(results, indent=2) + "\n")
    print("Single-body oval STEP: valid and named")


if __name__ == "__main__":
    main()
