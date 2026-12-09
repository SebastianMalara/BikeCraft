"""Resolve a BikeCraft document to its STEP body plan (the exact JSON step_ocp consumes).

Usage (from the repo root):
    PYTHONPATH=src BIKECRAFT_CORE_BINARY=<core-cli> python prototypes/cadrum-step/dump_plan.py \
        examples/albarda-m.json plan.json [--step reference.step]

Imports bikecraft only; changes nothing in the product.  With --step it also
runs the stock step_ocp exporter on the same plan and prints its wall time.
"""
import argparse
import json
import sys
import time
from pathlib import Path

from bikecraft import step_ocp


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("document", type=Path)
    parser.add_argument("plan_out", type=Path)
    parser.add_argument("--step", type=Path, help="also export the reference STEP here")
    args = parser.parse_args()
    document = json.loads(args.document.read_text(encoding="utf-8"))
    t0 = time.perf_counter()
    plan = step_ocp.plan_from_document(document)
    t1 = time.perf_counter()
    args.plan_out.write_text(json.dumps(plan, indent=1, sort_keys=False), encoding="utf-8")
    kinds = {}
    for body in plan["bodies"]:
        kinds[body["kind"]] = kinds.get(body["kind"], 0) + 1
    print(json.dumps({"profile": plan["profile"], "bodies": len(plan["bodies"]), "kinds": kinds,
                      "plan_seconds": round(t1 - t0, 3)}))
    if args.step:
        t2 = time.perf_counter()
        result = step_ocp.build_step(plan, args.step)
        t3 = time.perf_counter()
        print(json.dumps({"step_ocp_export_seconds": round(t3 - t2, 3), "solids": result["solid_count"],
                          "path": result["path"]}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
