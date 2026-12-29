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
# Operator data pasted as a key: a key is data too.
EXPECTED_KEY, STAGED_KEY = "chiave-attesa-q4@example.invalid", "chiave-caricata-z4@example.invalid"
SECRETS = [*EXPECTED.values(), *STAGED.values(), EXPECTED_KEY, STAGED_KEY]
NOTICE, ENTRY = "the staged privacy notice", "the manifest's privacy entry"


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


def run_pytest(cwd, nodes, options, env=()):
    child = {**os.environ, **dict(env), "PYTHONDONTWRITEBYTECODE": "1"}
    child.pop("PYTEST_ADDOPTS", None)
    done = subprocess.run([sys.executable, "-m", "pytest", *nodes, "-q", "-p", "no:cacheprovider", *options],
                          cwd=cwd, env=child, capture_output=True, text=True, timeout=120)
    return done.returncode, done.stdout + done.stderr


def hidden(output):
    leaked = [index for index, value in enumerate(SECRETS) if value in output]
    assert not leaked, f"values {leaked} reached the output"


def run_gate(tmp_path, staged_text, manifest_privacy=None, options=(), expected_config=None):
    expected = tmp_path / "expected.json"
    expected.write_text(json.dumps(expected_config or config(EXPECTED)), encoding="utf-8")
    bundle = tmp_path / "bundle"
    bundle.mkdir()
    for name in ("privacy.html", "privacy.css", "privacy.js"):
        shutil.copyfile(ASSETS / name, bundle / name)
    (bundle / "_redirects").write_text("/privacy /privacy.html 200\n", encoding="utf-8")
    (bundle / "privacy-config.json").write_text(staged_text, encoding="utf-8")
    (bundle / "manifest.json").write_text(
        json.dumps({"privacy": manifest_privacy or meta(expected)}), encoding="utf-8")
    return run_pytest(ROOT, [GATE], options, {"BIKECRAFT_ONLINE_BUNDLE": str(bundle),
                                              "BIKECRAFT_EXPECT_PRIVACY_CONFIG": str(expected)})


# The driver's own call, then the settings under which pytest prints the most.
OPTIONS = [(), ("-vv", "--showlocals", "--tb=long", "--full-trace")]


@pytest.mark.parametrize("options", OPTIONS, ids=["driver", "verbose"])
def test_matching_notice_passes(tmp_path, options):
    code, output = run_gate(tmp_path, json.dumps(config(EXPECTED)), options=options)
    assert code == 0 and "1 passed" in output


@pytest.mark.parametrize("options", OPTIONS, ids=["driver", "verbose"])
@pytest.mark.parametrize(("case", "named"), [
    ("notice", [NOTICE]),
    ("key-expected", [NOTICE]),
    ("key-staged", [NOTICE]),
    ("manifest", [ENTRY]),
    ("manifest-key", [ENTRY]),
    ("unreadable", ["unreadable"]),
])
def test_mismatch_says_which_side_and_hides_keys_and_values(tmp_path, case, named, options):
    staged, expected, manifest = config(EXPECTED), None, None
    if case == "notice":
        staged = config(STAGED)
    if case == "key-expected":
        expected = config({**EXPECTED, EXPECTED_KEY: STAGED["name"]})
    if case == "key-staged":
        staged["hosting"][STAGED_KEY] = STAGED["name"]
    if case == "manifest":
        manifest = {"page": "privacy.html", "config": "privacy-config.json", "policy_status": STAGED["name"],
                    "complete": False, "note": STAGED["email"]}
    if case == "manifest-key":
        manifest = {STAGED_KEY: STAGED["name"]}
    text = json.dumps(staged)
    if case == "unreadable":
        text = text[:-1]
    code, output = run_gate(tmp_path, text, manifest, options, expected)
    assert code == 1
    hidden(output)
    for words in named:
        assert words in output, words


def filled_template(case):
    template = json.loads((ASSETS / "privacy-config.json").read_text(encoding="utf-8"))
    if case == "value":
        template["controller"]["email"] = STAGED["email"]
    if case == "key":
        template["hosting"][STAGED_KEY] = STAGED["name"]
    if case == "status":
        template["policy"]["status"] = STAGED["email"]
    if case == "format":
        template["format"] = STAGED["email"]
    text = json.dumps(template)
    return text[:-1] + STAGED["email"] if case == "unreadable" else text


@pytest.mark.parametrize("options", OPTIONS, ids=["driver", "verbose"])
@pytest.mark.parametrize("case", ["value", "key", "status", "format", "unreadable"])
def test_filled_template_fails_without_printing_it(tmp_path, case, options):
    for name in ("tests/test_privacy_bundle.py", "scripts/online_bundle.py"):
        (tmp_path / name).parent.mkdir(exist_ok=True)
        shutil.copyfile(ROOT / name, tmp_path / name)
    target = tmp_path / "deploy/online/assets/privacy-config.json"
    target.parent.mkdir(parents=True)
    target.write_text(filled_template(case), encoding="utf-8")
    nodes = [f"tests/test_privacy_bundle.py::{name}" for name in (
        "test_privacy_config_is_an_incomplete_template", "test_final_privacy_config_cannot_hide_missing_fields")]
    code, output = run_pytest(tmp_path, nodes, ("--rootdir", str(tmp_path), *options))
    assert code == 1
    hidden(output)
    assert "privacy-config.json" in output
