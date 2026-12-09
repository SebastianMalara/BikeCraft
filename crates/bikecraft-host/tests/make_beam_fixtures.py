"""Regenerate beam parity fixtures with PYTHONPATH=src and BIKECRAFT_CORE_BINARY set."""
import copy
import json
from pathlib import Path

from pydantic import ValidationError

from bikecraft.beam_study import compile_beam, create_beam_document, load_beam_document
from bikecraft.diagnostics import PublicInputError
from bikecraft.native_runtime import NativeCoreError

HERE = Path(__file__).resolve().parent
EXAMPLES = HERE.parents[2] / "examples"
FIXTURES = HERE / "fixtures" / "beam"


def example(name):
    return json.loads((EXAMPLES / name).read_text())


def studio_error(action):
    try:
        action()
    except (PublicInputError, NativeCoreError) as error:
        return str(error)
    except ValidationError:
        return "Check the selected file and input values, then retry."
    raise AssertionError("Expected Python to reject this study")


def accepted(study):
    document, beam = load_beam_document(study)
    plan = compile_beam(document)
    normalized = document.model_dump(mode="json")
    assert create_beam_document(
        study["reference_assembly"], study.get("rear_support")
    ).model_dump(mode="json") == normalized
    assert plan["beam"] == beam
    # The binary fingerprint and catalog identity belong to the Python CLI host.
    del plan["engine_metadata"]["binary_sha256"]
    plan["engine_metadata"]["host_adapter"] = {}
    return {"study": normalized, "plan": plan}


def write_case(name, expected):
    (FIXTURES / f"{name}.json").write_text(json.dumps(expected, indent=2) + "\n")


def main():
    for path in sorted(EXAMPLES.glob("*beam*study.json")):
        write_case(path.stem, accepted(example(path.name)))

    base = "explicit-beam-study.json"
    rear = "beam-rear-support-study.json"
    frame = "/reference_assembly/frame/geometry"
    support = "/rear_support"
    cases = [
        {"name": "tapered-head-and-bored-bb", "example": base,
         "replace": {frame + "/head_upper_od": 56, frame + "/bb_bore": 32}},
        {"name": "missing-reference-assembly", "example": base, "remove": ["/reference_assembly"]},
        {"name": "missing-saddle-reference", "example": base,
         "remove": ["/reference_assembly/seating/independent_fit_datum"]},
        {"name": "unsupported-host", "example": base,
         "replace": {frame + "/topology/extra_tubes/0/start/tube": "seat_tube"}},
        {"name": "unsupported-joint-host", "example": "beam-hosted-joint-study.json",
         "replace": {frame + "/topology/joints/0/host/tube": "seat_tube"}},
        {"name": "bad-version", "example": base, "replace": {"/study_document_version": True}},
        {"name": "float-version", "example": base, "replace": {"/study_document_version": 1.0}},
        {"name": "profile-mismatch", "example": rear, "remove": [support]},
        {"name": "bad-dropout-spacing", "example": rear,
         "replace": {support + "/dropouts/left_reference_y_mm": 80}},
        {"name": "undersized-axle-span", "example": rear,
         "replace": {support + "/axle_length_mm": 125}},
        {"name": "inadequate-clearance", "example": rear,
         "replace": {support + "/axle_diameter_mm": 12.4}},
        {"name": "off-plate", "example": rear,
         "replace": {support + "/connections/0/side": "drive"}},
        {"name": "unknown-endpoint-member", "example": rear,
         "replace": {support + "/connections/0/member": "not-declared"}},
        {"name": "wrong-axle-type", "example": rear,
         "replace": {support + "/axle_length_mm": "165"}},
        {"name": "hole-outside-plate", "example": rear,
         "replace": {support + "/dropouts/plate_length_mm": 10}},
    ]

    # These members meet only on the abstract axle. Their endpoints cannot
    # establish a nominal path from head to BB.
    tube = example(base)["reference_assembly"]["frame"]["geometry"]["topology"]["extra_tubes"][0]
    cases.append({"name": "axle-is-only-a-datum", "example": base,
                  "replace": {frame + "/topology/extra_tubes": [
                      {**tube, "id": f"{host}-rear",
                       "start": {"tube": reference, "fraction": 0.5},
                       "end": {"tube": "rear_axle", "fraction": 0.5}}
                      for host, reference in [("bb", "bb_shell"), ("head", "head_tube")]
                  ]}})

    for case in cases:
        study = copy.deepcopy(example(case["example"]))
        for pointer in [*case.get("replace", {}), *case.get("remove", [])]:
            *path, key = pointer.split("/")[1:]
            parent = study
            for part in path:
                parent = parent[int(part)] if isinstance(parent, list) else parent[part]
            key = int(key) if isinstance(parent, list) else key
            if pointer in case.get("remove", []):
                del parent[key]
            else:
                parent[key] = case["replace"][pointer]
        if case["name"] == "tapered-head-and-bored-bb":
            write_case(case["name"], accepted(study))
        else:
            case["error"] = studio_error(lambda: load_beam_document(study))
            assert studio_error(lambda: compile_beam(study)) == case["error"]
    write_case("edges", cases)

    error = studio_error(lambda: create_beam_document(example(base)["reference_assembly"]["frame"]))
    write_case("create-errors", {"frame_only": error})


if __name__ == "__main__":
    main()
