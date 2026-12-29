"""The Rust MCP server against the frozen Python goldens: no Python server is started.

    cargo build --release --locked -p bikecraft-cli
    BIKECRAFT_RUST_INTEGRATION=1 python -m pytest tests/test_rust_mcp_frozen.py

The same check runs without pytest: `python tests/mcp_frozen.py --binary target/release/bikecraft-cli`.
A fixture of a tool that is not in Rust yet shows as xfailed with its reason, never as skipped.
"""

import os
from pathlib import Path

import pytest

import mcp_frozen as frozen

ROOT = frozen.ROOT
LABELS = [case[0] for case in frozen.cases()]


@pytest.fixture(scope="module")
def outcomes():
    if os.environ.get("BIKECRAFT_RUST_INTEGRATION") != "1":
        pytest.skip("Set BIKECRAFT_RUST_INTEGRATION=1 after building the Rust binary")
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    binary = target / "release" / ("bikecraft-cli.exe" if os.name == "nt" else "bikecraft-cli")
    assert binary.is_file(), "Run cargo build --release --locked -p bikecraft-cli"
    return frozen.run(binary)


def test_every_live_fixture_has_a_golden():
    assert frozen.unfrozen() == []


@pytest.mark.parametrize("label", LABELS)
def test_rust_matches_frozen_golden(outcomes, label):
    status, detail = outcomes[label]
    if status == "pending":
        pytest.xfail(f"pending in Rust: {detail}")
    assert status == "pass", detail


@pytest.mark.parametrize("mode,actual,expected,passes", [
    ("exact", {"value": 2.0}, {"value": 2}, True),
    ("exact", {"value": 2}, {"value": 3}, False),
    ("contract", {"value": [7, "rust"]}, {"value": [2, "python"]}, True),
    ("contract", {"value": [1]}, {"value": [True]}, False),
    ("tolerance", {"value": {"bbox": [[0, 0, 0.0000001], [12.01, 8, 1]], "volume": 1000.9}},
     {"value": {"bbox": [[0, 0, 0], [12, 8, 1]], "volume": 1000}}, True),
    ("tolerance", {"value": {"bbox": [[0, 0, 0], [12, 8, 1.002]], "volume": 1000}},
     {"value": {"bbox": [[0, 0, 0], [12, 8, 1]], "volume": 1000}}, False),
    ("tolerance", {"value": {"bbox": [[0, 0, 0], [12, 8, 1]], "volume": 1001.1}},
     {"value": {"bbox": [[0, 0, 0], [12, 8, 1]], "volume": 1000}}, False),
])
def test_fixture_comparison_modes(mode, actual, expected, passes):
    fixture = {"mode": mode, "metrics": [["value", "bbox"], ["value", "volume"]]}
    if passes:
        frozen.assert_fixture_parity(actual, expected, fixture)
    else:
        with pytest.raises(AssertionError):
            frozen.assert_fixture_parity(actual, expected, fixture)
