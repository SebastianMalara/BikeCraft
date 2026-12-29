"""Check the Rust MCP server against the frozen Python goldens. Standard library only.

`scripts/freeze_mcp_parity.py` captured `expected` / `expected_error` from the Python server once.
Here the Rust server is started alone and every fixture is compared with its golden, with the same
modes as the live parity (`exact`, `tolerance`, `contract`, `distinct_error`). Run it directly,
`python tests/mcp_frozen.py --binary target/release/bikecraft-cli`, or through
`tests/test_rust_mcp_frozen.py`.

The comparison code mirrors `assert_parity` (tests/test_rust_core.py) and `assert_fixture_parity`
(tests/test_rust_mcp.py), copied so this file needs no `bikecraft` package and no `mcp` client.
"""

import base64
import json
import math
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PARITY = ROOT / "tests" / "fixtures" / "mcp_parity"
# Directories whose goldens live elsewhere: brake checks carry their own `expected`, the CAD
# families point at a SolidCraft `reference`, `inputs` only holds shared request snapshots.
SPECIAL = {"inputs", "brake_mount_check", "cad_build", "cad_jobs", "cad_tasks"}
SEED_PRESET = "examples/import-presets/geometry-table-v1.json"


def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def resolve_arguments(value):
    if isinstance(value, dict):
        if value.keys() == {"$json_string"}:
            return json.dumps(resolve_arguments(value["$json_string"]))
        if value.keys() == {"$base64_file"}:
            return base64.b64encode((ROOT / value["$base64_file"]).read_bytes()).decode("ascii")
        if value.keys() == {"$text_file"}:
            return (ROOT / value["$text_file"]).read_text(encoding="utf-8")
        if value.keys() in ({"$file"}, {"$file", "$path"}):
            selected = load(ROOT / value["$file"])
            for key in value.get("$path", []):
                selected = selected[key]
            return selected
        return {key: resolve_arguments(item) for key, item in value.items()}
    if isinstance(value, list):
        return [resolve_arguments(item) for item in value]
    return value


def live_fixture_paths():
    """The fixtures the live Python/Rust comparison runs, in its order."""
    return sorted(path for path in PARITY.glob("*/*.json") if path.parent.name not in SPECIAL)


def is_frozen(fixture):
    return "expected" in fixture or "expected_error" in fixture or fixture["mode"] == "distinct_error"


def normalize(tool, value, volatile=()):
    """Drop fields that differ per run or per machine (store paths, clocks); the checkout root becomes $ROOT."""
    if isinstance(value, str):
        return value.replace(str(ROOT), "$ROOT")
    if isinstance(value, dict):
        return {key: normalize(tool, item, volatile) for key, item in value.items()
                if (tool, key) not in volatile}
    if isinstance(value, list):
        return [normalize(tool, item, volatile) for item in value]
    return value


# ---- comparison (same rules as the live parity) ----

ANGLE_FIELDS = {"head_angle", "seat_angle", "top_tube_angle", "ground_pitch_deg",
                "declared_seat_chord_angle_deg", "upper_seat_tangent_angle_deg"}
NUMBER = (float, int)


def close(actual, expected, abs_tol=0.0, rel_tol=0.0):
    return abs(actual - expected) <= max(abs_tol, rel_tol * abs(expected))


def assert_shape(actual, expected, path=()):
    if type(expected) in NUMBER:
        assert type(actual) in NUMBER, path
    else:
        assert type(actual) is type(expected), path
    if isinstance(expected, dict):
        assert actual.keys() == expected.keys(), path
        for key in expected:
            assert_shape(actual[key], expected[key], (*path, key))
    elif isinstance(expected, list):
        assert len(actual) == len(expected), path
        for index, value in enumerate(expected):
            assert_shape(actual[index], value, (*path, index))


def assert_parity(actual, expected, path=()):
    """Absolute tolerances by physical quantity, never a broad relative epsilon."""
    if isinstance(expected, dict):
        assert isinstance(actual, dict) and actual.keys() == expected.keys(), path
        for key, value in expected.items():
            assert_parity(actual[key], value, (*path, key))
    elif isinstance(expected, list):
        assert isinstance(actual, list) and len(actual) == len(expected), path
        for index, value in enumerate(expected):
            assert_parity(actual[index], value, (*path, index))
    elif type(expected) in NUMBER:
        assert type(actual) in NUMBER, path
        key = next((str(k) for k in reversed(path) if isinstance(k, str)), "")
        tolerance = (1e-3 if "volume" in key else 1e-8 if key in ANGLE_FIELDS or key.endswith("_deg")
                     else 1e-9 if any(k in path for k in ("rotation", "x_axis", "z_axis", "steering_axis"))
                     else 1e-6)
        assert close(actual, expected, tolerance), (path, actual, expected)
    else:
        assert actual == expected, (path, actual, expected)


def assert_bbox(actual, expected, path):
    for box in (actual, expected):
        assert isinstance(box, list) and len(box) == 2, path
        assert all(isinstance(corner, list) and len(corner) == 3 for corner in box), path
        assert all(type(value) in NUMBER for corner in box for value in corner), path
        assert all(high >= low for low, high in zip(*box)), path
    expected_extents = [high - low for low, high in zip(*expected)]
    actual_extents = [high - low for low, high in zip(*actual)]
    assert all(close(a, e, rel_tol=0.001) for a, e in zip(actual_extents, expected_extents)), path
    corner_tolerance = 0.001 * math.dist(*expected)
    assert all(math.dist(first, second) <= corner_tolerance
               for first, second in zip(actual, expected)), path


def assert_cad_metric(actual, expected, path):
    if path and path[-1] in {"bbox", "bbox_mm"}:
        assert_bbox(actual, expected, path)
    elif isinstance(expected, dict):
        assert expected, path
        for key in expected:
            assert_cad_metric(actual[key], expected[key], (*path, key))
    elif isinstance(expected, list):
        assert expected, path
        for index, value in enumerate(expected):
            assert_cad_metric(actual[index], value, (*path, index))
    else:
        assert type(expected) in NUMBER, path
        assert close(actual, expected, rel_tol=0.001), (path, actual, expected)


def assert_fixture_parity(actual, expected, fixture):
    mode = fixture["mode"]
    assert mode in {"exact", "tolerance", "contract", "distinct_error"}, f"Unknown parity mode {mode!r}"
    if mode == "distinct_error":
        assert fixture["error"] is True
        assert fixture["rust_error"] != fixture["python_error"]
        assert actual == fixture["rust_error"], (actual, fixture["rust_error"])
        assert expected == fixture["python_error"]
        return
    assert_shape(actual, expected)
    if mode == "exact":
        assert_parity(actual, expected)
    elif mode == "tolerance":
        metrics = fixture["metrics"]
        assert metrics, "Tolerance fixtures must select at least one CAD metric"
        for path in metrics:
            actual_metric, expected_metric = actual, expected
            for key in path:
                actual_metric, expected_metric = actual_metric[key], expected_metric[key]
            assert_cad_metric(actual_metric, expected_metric, tuple(path))


# ---- the Rust stdio server (newline-delimited JSON-RPC) ----

class RustServer:
    def __init__(self, binary, store):
        env = {**os.environ, "BIKECRAFT_PRESET_DIR": str(store), "BIKECRAFT_DATA_DIR": str(store)}
        self.process = subprocess.Popen(
            [str(binary), "--catalog-file", str(ROOT / "src" / "bikecraft" / "data" / "catalog.json"),
             "mcp", "--allow-path", str(store)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            cwd=ROOT, env=env, text=True, encoding="utf-8")
        self.next_id = 0
        self.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                    "clientInfo": {"name": "mcp-frozen", "version": "1"}})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def send(self, message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def request(self, method, params):
        self.next_id += 1
        self.send({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params})
        while True:
            line = self.process.stdout.readline()
            if not line:
                raise RuntimeError("the Rust server closed its output")
            message = json.loads(line)
            if message.get("id") == self.next_id:
                if "error" in message:
                    raise RuntimeError(message["error"])
                return message["result"]

    def tool_names(self):
        names, cursor = set(), None
        while True:
            page = self.request("tools/list", {"cursor": cursor} if cursor else {})
            names |= {tool["name"] for tool in page["tools"]}
            cursor = page.get("nextCursor")
            if not cursor:
                return names

    def call(self, name, arguments):
        """(is_error, decoded result or error text), decoded as the Python client library does."""
        result = self.request("tools/call", {"name": name, "arguments": arguments})
        texts = [item["text"] for item in result.get("content", []) if item.get("type") == "text"]
        if result.get("isError"):
            return True, "\n".join(texts)
        if result.get("structuredContent") is not None:
            return False, result["structuredContent"]
        text = "\n".join(texts)
        try:
            return False, json.loads(text)
        except json.JSONDecodeError:
            return False, {"message": text}

    def close(self):
        self.process.stdin.close()
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.kill()


# ---- cases ----

def cases():
    """Every fixture with a frozen golden: (label, python tool, fixture, golden, is_error_golden)."""
    found = []
    for path in live_fixture_paths():
        fixture = load(path)
        label = str(path.relative_to(PARITY))
        if fixture["mode"] == "distinct_error":
            found.append((label, path.parent.name, fixture, fixture["python_error"], True))
        elif "expected_error" in fixture:
            found.append((label, path.parent.name, fixture, fixture["expected_error"], True))
        elif "expected" in fixture:
            found.append((label, path.parent.name, fixture, fixture["expected"], False))
    for path in sorted((PARITY / "brake_mount_check").glob("*.json")):
        fixture = load(path)
        error = "expected_error" in fixture
        found.append((str(path.relative_to(PARITY)), fixture["python_tool"], fixture,
                      fixture["expected_error"] if error else fixture["expected"], error))
    return found


def unfrozen():
    """Live fixtures that still have no golden (should be none)."""
    return [str(path.relative_to(PARITY)) for path in live_fixture_paths() if not is_frozen(load(path))]


def run(binary):
    """Call the Rust server for every frozen case. Returns {label: (status, detail)}.

    status is `pass`, `fail` or `pending` (the tool is not in Rust yet: see mcp_frozen_rules.PENDING).
    """
    from mcp_frozen_rules import PENDING, VOLATILE

    outcomes = {}
    ledger = load(PARITY / "ledger.json")
    with tempfile.TemporaryDirectory() as store:
        server = RustServer(binary, store)
        try:
            registered = server.tool_names()
            server.call("import_preset_save", {"preset": load(ROOT / SEED_PRESET)})
            for label, python_tool, fixture, golden, golden_is_error in cases():
                if python_tool in PENDING or ledger.get(python_tool, {}).get("status") == "pending":
                    rust_tool = fixture.get("rust_tool", python_tool)
                    if rust_tool not in registered:
                        outcomes[label] = ("pending", PENDING.get(python_tool, "pending in the port ledger"))
                        continue
                is_brake = label.startswith("brake_mount_check/")
                if is_brake:
                    rust_tool, arguments = "brake_mount_check", {"check": python_tool, "inputs": fixture["arguments"]}
                else:
                    rust_tool = fixture.get("rust_tool", python_tool)
                    arguments = resolve_arguments(fixture.get("rust_arguments", fixture["arguments"]))
                try:
                    if rust_tool not in registered:
                        raise AssertionError(f"tool {rust_tool!r} is not registered in Rust")
                    is_error, actual = server.call(rust_tool, arguments)
                    assert is_error is golden_is_error, f"error={is_error}, golden error={golden_is_error}: {str(actual)[:300]}"
                    if not is_error:
                        actual = normalize(python_tool, actual, VOLATILE)
                    if is_brake:
                        assert_shape(actual, golden)
                        assert actual == golden
                    else:
                        assert_fixture_parity(actual, golden, fixture)
                    outcomes[label] = ("pass", "")
                except AssertionError as error:
                    outcomes[label] = ("fail", f"[{rust_tool}] {str(error)[:600]}")
                except RuntimeError as error:
                    outcomes[label] = ("fail", f"[{rust_tool}] {str(error)[:600]}")
        finally:
            server.close()
    return outcomes


def main(argv=None):
    import argparse
    import collections

    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    binary_name = "bikecraft-cli.exe" if os.name == "nt" else "bikecraft-cli"
    parser.add_argument("--binary", default=str(ROOT / "target" / "release" / binary_name))
    parser.add_argument("--json", help="write the outcomes here")
    args = parser.parse_args(argv)
    missing = unfrozen()
    if missing:
        print("fixtures without a golden:", *missing, sep="\n  ")
    outcomes = run(args.binary)
    counts = collections.Counter(status for status, _ in outcomes.values())
    for label, (status, detail) in sorted(outcomes.items()):
        if status != "pass":
            print(f"{status.upper():8} {label}: {detail}")
    print(dict(counts), f"unfrozen={len(missing)}")
    if args.json:
        Path(args.json).write_text(json.dumps(outcomes, indent=1, sort_keys=True))
    return 1 if counts["fail"] or missing else 0


if __name__ == "__main__":
    sys.exit(main())
