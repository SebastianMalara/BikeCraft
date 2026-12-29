"""The release log never carries the operator's notice values when the privacy gate fails."""
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "deploy/online/assets"
GATE = "tests/test_privacy_bundle.py::test_bundle_contains_privacy_page_and_selected_notice"
# Made-up operator values: none of them may reach the output.
EXPECTED = {"name": "Nome-Atteso-Q1", "email": "atteso-q2@example.invalid", "address": "Via Attesa Q3"}
STAGED = {"name": "Nome-Caricato-Z1", "email": "caricato-z2@example.invalid", "address": "Via Caricata Z3"}
SECRETS = [*EXPECTED.values(), *STAGED.values()]


def config(controller):
    value = json.loads((ASSETS / "privacy-config.json").read_text(encoding="utf-8"))
    value["controller"].update(controller)
    return value


def meta(path):
    sys.path.insert(0, str(ROOT / "scripts"))
    try:
        from online_bundle import load_privacy_config
    finally:
        sys.path.pop(0)
    return load_privacy_config(ROOT, str(path))[1]


def run_gate(tmp_path, staged_text, manifest_privacy=None, options=()):
    expected = tmp_path / "expected.json"
    expected.write_text(json.dumps(config(EXPECTED)), encoding="utf-8")
    bundle = tmp_path / "bundle"
    bundle.mkdir()
    for name in ("privacy.html", "privacy.css", "privacy.js"):
        shutil.copyfile(ASSETS / name, bundle / name)
    (bundle / "_redirects").write_text("/privacy /privacy.html 200\n", encoding="utf-8")
    (bundle / "privacy-config.json").write_text(staged_text, encoding="utf-8")
    (bundle / "manifest.json").write_text(
        json.dumps({"privacy": manifest_privacy or meta(expected)}), encoding="utf-8")
    env = {**os.environ, "BIKECRAFT_ONLINE_BUNDLE": str(bundle), "BIKECRAFT_EXPECT_PRIVACY_CONFIG": str(expected),
           "PYTHONDONTWRITEBYTECODE": "1"}
    done = subprocess.run([sys.executable, "-m", "pytest", GATE, "-q", "-p", "no:cacheprovider", *options],
                          cwd=ROOT, env=env, capture_output=True, text=True, timeout=120)
    return done.returncode, done.stdout + done.stderr


# The driver's own call, then the settings under which pytest prints the most.
OPTIONS = [(), ("-vv", "--showlocals", "--tb=long", "--full-trace")]


@pytest.mark.parametrize("options", OPTIONS, ids=["driver", "verbose"])
def test_matching_notice_passes(tmp_path, options):
    code, output = run_gate(tmp_path, json.dumps(config(EXPECTED)), options=options)
    assert code == 0 and "1 passed" in output


@pytest.mark.parametrize("options", OPTIONS, ids=["driver", "verbose"])
@pytest.mark.parametrize(("case", "named"), [
    ("notice", ["controller.address", "controller.email", "controller.name"]),
    ("manifest", ["manifest.privacy.policy_status", "manifest.privacy.note"]),
    ("unreadable", ["privacy-config.json"]),
])
def test_mismatch_names_fields_and_hides_values(tmp_path, case, named, options):
    staged = json.dumps(config(STAGED if case == "notice" else EXPECTED))
    manifest = None
    if case == "manifest":
        manifest = {"page": "privacy.html", "config": "privacy-config.json", "policy_status": STAGED["name"],
                    "complete": False, "note": STAGED["email"]}
    if case == "unreadable":
        staged = staged[:-1]
    code, output = run_gate(tmp_path, staged, manifest, options)
    assert code == 1
    leaked = [index for index, value in enumerate(SECRETS) if value in output]
    assert not leaked, f"values {leaked} reached the output"
    for field in named:
        assert field in output, field
