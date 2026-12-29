"""Capture the Python MCP server's response for every parity fixture, once.

Run with a Python that has the `mcp` package and the repository's `src` on PYTHONPATH, and with
BIKECRAFT_CORE_BINARY set to a built `bikecraft-core-cli`:

    PYTHONPATH=src BIKECRAFT_CORE_BINARY=target/release/bikecraft-core-cli \
        python scripts/freeze_mcp_parity.py [--write | --raw OUT.json]

Without a flag it only reports. `--write` stores `expected` (or `expected_error`) in each fixture that
has none yet; `--raw` dumps the unnormalised responses, so two runs can be diffed for volatile fields.
"""

import argparse
import asyncio
import json
import os
import sys
import tempfile
from contextlib import asynccontextmanager
from datetime import timedelta
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests"))
from mcp import ClientSession, StdioServerParameters  # noqa: E402
from mcp.client.stdio import stdio_client  # noqa: E402

from bikecraft.solidcraft import decode_result  # noqa: E402
from mcp_frozen import (ROOT, SEED_PRESET, is_frozen, live_fixture_paths, load,  # noqa: E402
                        normalize, resolve_arguments)
from mcp_frozen_rules import VOLATILE  # noqa: E402


@asynccontextmanager
async def python_session(preset_dir):
    env = {**os.environ, "PYTHONPATH": str(ROOT / "src"),
           "BIKECRAFT_PRESET_DIR": str(preset_dir), "BIKECRAFT_OUTPUT_DIR": str(preset_dir)}
    parameters = StdioServerParameters(
        command=sys.executable, args=["-c", "from bikecraft.server import mcp; mcp.run()"],
        env=env, cwd=ROOT)
    async with stdio_client(parameters) as streams:
        async with ClientSession(*streams, read_timeout_seconds=timedelta(seconds=120)) as client:
            await client.initialize()
            yield client


def read(result):
    if result.isError:
        return True, "\n".join(item.text for item in result.content if item.type == "text")
    return False, decode_result(result)


async def capture(paths):
    captured = {}
    with tempfile.TemporaryDirectory() as store:
        async with python_session(store) as python:
            await python.call_tool("import_preset_save", {"preset": load(ROOT / SEED_PRESET)})
            for path in paths:
                fixture = load(path)
                tool = path.parent.name
                arguments = resolve_arguments(fixture["arguments"])
                result = await python.call_tool(tool, arguments)
                captured[str(path.relative_to(ROOT))] = read(result)
    return captured


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--raw")
    parser.add_argument("--all", action="store_true", help="also fixtures that already carry a golden")
    args = parser.parse_args()
    paths = [p for p in live_fixture_paths() if args.all or not is_frozen(load(p))]
    captured = asyncio.run(capture(live_fixture_paths()))
    if args.raw:
        Path(args.raw).write_text(json.dumps(captured, indent=1, sort_keys=True))
    todo = {str(p.relative_to(ROOT)) for p in paths}
    problems = 0
    for key, (is_error, value) in sorted(captured.items()):
        if key not in todo:
            continue
        path = ROOT / key
        fixture = load(path)
        if is_error != bool(fixture.get("error", False)):
            problems += 1
            print(f"MISMATCH {key}: error flag {fixture.get('error', False)} but Python returned error={is_error}")
            continue
        if args.write:
            tool = path.parent.name
            fixture["expected_error" if is_error else "expected"] = value if is_error else normalize(tool, value, VOLATILE)
            path.write_text(json.dumps(fixture, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"{len(todo)} fixtures to freeze, {problems} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
