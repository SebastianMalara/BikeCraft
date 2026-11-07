#!/usr/bin/env python3
"""Capture a BikeCAD CSV cell and compare explicitly recorded observations.

The numerical result is not a parity decision. See docs/research/pro20-comparison.md.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
import sys


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def finite_number(value: object, name: str) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValueError(f"{name} must be a finite number")
    try:
        number = float(value)
    except OverflowError as exc:
        raise ValueError(f"{name} must be a finite number") from exc
    if not math.isfinite(number):
        raise ValueError(f"{name} must be a finite number")
    return number


def csv_value(path: Path, category: str, label: str, unit: str) -> dict:
    """Read an exact category/label/unit; duplicate identical values are retained."""
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream, skipinitialspace=True)
        headers = {str(h).strip(): h for h in (reader.fieldnames or [])}
        required = ("Categorie", "Dimensione", "Valore", "Unità")
        if any(name not in headers for name in required):
            raise ValueError("CSV does not have the expected Italian single-model headers")
        matches = []
        for row in reader:
            fields = [str(row.get(headers[k]) or "").strip() for k in required]
            if fields[0] != category or fields[1] != label or fields[3] != unit:
                continue
            try:
                value = float(fields[2].replace(",", "."))
            except ValueError as exc:
                raise ValueError("Matching CSV row is not numeric") from exc
            if not math.isfinite(value):
                raise ValueError("Matching CSV row is not finite")
            matches.append({"line": reader.line_num, "value": value, "raw": fields[2]})
    if not matches:
        raise ValueError("No matching category, dimension and unit")
    if any(row["value"] != matches[0]["value"] for row in matches[1:]):
        raise ValueError("Matching CSV rows disagree")
    return {"file": str(path), "sha256": digest(path), "category": category, "label": label,
            "unit": unit, "value": matches[0]["value"], "matches": matches}


def verify_source(source: object, directory: Path, name: str) -> str | None:
    if not isinstance(source, dict):
        return f"{name} source path and SHA-256 are required"
    recorded_path, recorded_digest = source.get("path"), source.get("sha256")
    if not isinstance(recorded_path, str) or not recorded_path.strip():
        return f"{name} source path is required"
    if (not isinstance(recorded_digest, str) or len(recorded_digest) != 64
            or any(char not in "0123456789abcdefABCDEF" for char in recorded_digest)):
        return f"{name} source must have a valid SHA-256"
    path = Path(recorded_path)
    if not path.is_absolute():
        path = directory / path
    try:
        actual = digest(path)
    except OSError as exc:
        return f"{name} source cannot be read: {exc}"
    if actual != recorded_digest.lower():
        return f"{name} source SHA-256 does not match"
    return None


def compare(case: dict, directory: Path) -> dict:
    issues = []
    if case.get("pro_version") != "20.1":
        issues.append("Pro version must be explicitly recorded as 20.1")
    for field in ("setup", "input_equivalence", "acceptance_basis"):
        if not isinstance(case.get(field), str) or not case[field].strip():
            issues.append(f"{field} must describe the recorded setup")
    for side in ("pro", "bikecraft"):
        issue = verify_source(case.get(f"{side}_source"), directory, side)
        if issue:
            issues.append(issue)
    measurements = case.get("measurements")
    if not isinstance(measurements, list) or not measurements:
        issues.append("At least one measurement is required")
        measurements = []
    results = []
    for item in measurements:
        label = item.get("name", "unnamed") if isinstance(item, dict) else "unnamed"
        if not isinstance(item, dict) or not item.get("unit"):
            issues.append(f"{label}: unit is required")
            continue
        try:
            pro = finite_number(item.get("pro"), f"{label}.pro")
            bikecraft = finite_number(item.get("bikecraft"), f"{label}.bikecraft")
            tolerance = finite_number(item.get("absolute_tolerance"), f"{label}.absolute_tolerance")
            if tolerance < 0:
                raise ValueError(f"{label}: tolerance must be nonnegative")
        except ValueError as exc:
            issues.append(str(exc))
            continue
        delta = bikecraft - pro
        results.append({"name": label, "unit": item["unit"], "pro": pro, "bikecraft": bikecraft,
                        "delta": delta, "absolute_tolerance": tolerance,
                        "within_tolerance": abs(delta) <= tolerance})
    return {"case_id": case.get("case_id"), "status": "incomplete" if issues else "compared",
            "measurements": results, "issues": issues,
            "interpretation": "Numerical comparison only; not a BikeCAD parity or ledger decision."}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    capture = sub.add_parser("csv-cell", help="Extract one exact Italian single-model CSV dimension")
    capture.add_argument("path", type=Path)
    capture.add_argument("--category", required=True)
    capture.add_argument("--label", required=True)
    capture.add_argument("--unit", required=True)
    check = sub.add_parser("compare", help="Compare an explicitly documented case JSON")
    check.add_argument("path", type=Path)
    args = parser.parse_args()
    try:
        if args.command == "csv-cell":
            result = csv_value(args.path, args.category, args.label, args.unit)
        else:
            case = json.loads(args.path.read_text(encoding="utf-8"))
            if not isinstance(case, dict):
                raise ValueError("Case must be an object")
            result = compare(case, args.path.parent)
        print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
        return 2 if result.get("status") == "incomplete" else 0
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
