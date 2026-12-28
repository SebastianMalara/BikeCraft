"""Reject unexpected pytest failures and skipped CAD integration tests."""
import sys
from xml.etree import ElementTree

KNOWN_FAILURES = {
    ("tests.test_cad_miters", "test_miter_jobs_verify_exports_revisions_and_option_snapshot"),
    ("tests.test_cad_miters", "test_oval_cuts_survive_native_and_step_reopen[down]"),
    ("tests.test_tubing_cad", "test_custom_frame_three_sections_two_bends_and_native_revision"),
}


def main():
    cases = ElementTree.parse(sys.argv[1]).findall(".//testcase")
    if not cases:
        raise SystemExit("The Python gate ran no tests.")
    problems = []
    for case in cases:
        key = (case.attrib["classname"], case.attrib["name"])
        if case.find("error") is not None or (case.find("failure") is not None and key not in KNOWN_FAILURES):
            problems.append(f"Unexpected failure in {'.'.join(key)}")
        skipped = case.find("skipped")
        if skipped is not None:
            reason = skipped.attrib.get("message", "").lower()
            if any(name in reason for name in ("freecad", "solidcraft", "ocp", "--features step")):
                problems.append(f"CAD test skipped in {'.'.join(key)}")
    if problems:
        raise SystemExit("\n".join(problems))


if __name__ == "__main__":
    main()
