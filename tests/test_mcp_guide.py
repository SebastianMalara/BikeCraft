import asyncio
import json
import re
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
RUST_TOOLS = ROOT / "crates/bikecraft-cli/src/tools.json"
LEDGER = ROOT / "tests/fixtures/mcp_parity/ledger.json"
MIGRATION_HEADING = "## Moving from the Python server\n"
TOOL_NAME = re.compile(r"`([a-z][a-z0-9]*(?:_[a-z0-9]+)+)`")
# Existing fields, starter IDs and diagnostic codes, rather than MCP tools.
OTHER_IDENTIFIERS = {
    "docs/MCP.md": {"ground_uncertainty", "source_job_id"},
    "crates/bikecraft-cli/README.md": set("""
        angle_limit bar_x bar_z endurance_road hands_x hands_z saddle_height
        saddle_x saddle_z tube_intersection
    """.split()),
    "docs/specs/project-wizard.md": set("""
        body_arm_mm body_estimated_fields body_foot_mm body_height_mm body_inseam_mm
        body_leg_provenance body_prefill_method body_provenance body_reference_group
        body_shank_mm body_shoulder_provenance body_shoulder_width_mm body_thigh_mm
        body_torso_mm forearm_mm front_fender gravel_tires long_john minivelo_406
        minivelo_451 rear_fender rear_rack road_setup shank_mm thigh_mm torso_mm
        unavailable_uses upper_arm_mm wheel_format
    """.split()),
}


def test_guide_covers_the_rust_registry_and_python_migration():
    rust = {row["name"] for row in json.loads(RUST_TOOLS.read_text())["tools"]}
    ledger = json.loads(LEDGER.read_text())
    old = set(ledger) - rust
    guide, heading, migration = (ROOT / "docs/MCP.md").read_text().partition(MIGRATION_HEADING)
    assert heading
    rows = re.findall(r"^\| `([a-z0-9_]+)` \|", guide, re.M)
    assert set(rows) == rust, {"missing": sorted(rust - set(rows)), "unknown": sorted(set(rows) - rust)}
    assert len(rows) == len(rust), "List each tool once"
    names = set(TOOL_NAME.findall(guide)) - OTHER_IDENTIFIERS["docs/MCP.md"]
    assert names <= rust
    previous_names = re.findall(r"^\| (.+?) \|", migration, re.M)
    assert set(TOOL_NAME.findall("\n".join(previous_names))) == old
    assert set(TOOL_NAME.findall(migration)) <= rust | old
    assert all(ledger[name]["status"] == "done" for name in old)


def test_related_guides_reference_current_tools():
    rust = {row["name"] for row in json.loads(RUST_TOOLS.read_text())["tools"]}
    for path in (
        "README.md",
        "README-BIKECRAFT.md",
        "crates/bikecraft-cli/README.md",
        "crates/bikecraft-cli/guides/bikecraft-mcp.md",
        "docs/specs/project-wizard.md",
    ):
        names = set(TOOL_NAME.findall((ROOT / path).read_text())) - OTHER_IDENTIFIERS.get(path, set())
        assert names <= rust, (path, sorted(names - rust))


async def test_python_mcp_warns_once_and_keeps_stdout_for_protocol():
    messages = [
        {"id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "deprecation test", "version": "1"},
        }},
        {"method": "notifications/initialized"},
        {"id": 2, "method": "ping"},
    ]
    process = await asyncio.create_subprocess_exec(
        sys.executable, "-m", "bikecraft.server",
        stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.PIPE,
    )
    replies = []
    try:
        # Keep stdin open until the server has answered both requests.
        for item in messages:
            process.stdin.write((json.dumps({"jsonrpc": "2.0", **item}) + "\n").encode())
            await process.stdin.drain()
            if "id" in item:
                line = await asyncio.wait_for(process.stdout.readline(), timeout=30)
                assert line, f"No reply to {item['method']}"
                replies.append(json.loads(line))
        stdout, stderr = await asyncio.wait_for(process.communicate(), timeout=30)
    finally:
        if process.returncode is None:
            process.kill()
            await process.wait()
    initialized, ping = replies
    assert process.returncode == 0
    assert stdout == b""
    assert initialized["id"] == 1
    assert ping["id"] == 2 and "result" in ping
    notice = "bikecraft-mcp is deprecated. Use bikecraft-cli mcp instead."
    assert stderr.decode().count(notice) == 1
    assert initialized["result"]["instructions"].count(notice) == 1
