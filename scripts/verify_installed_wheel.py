#!/usr/bin/env python3
"""Check one offline-edited project across the installed Studio, CLI and MCP."""
import asyncio
import hashlib
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result


SCRIPTS = Path(__file__).resolve().parent
TOLERANCE_MM = 1e-6


def installed_entry_points():
    package = Path(native_runtime.__file__).resolve().parent
    binary = package / "_native" / "bikecraft-core-cli"
    prefix = Path(sys.prefix).resolve()
    if (sys.prefix == sys.base_prefix or not package.is_relative_to(prefix)
            or native_runtime.binary_path() != binary or not os.access(binary, os.X_OK)):
        raise SystemExit("Run this script with a virtual environment containing a bundled BikeCraft wheel.")
    entry_points = [Path(sys.executable).parent / name for name in ("bikecraft", "bikecraft-mcp")]
    if not all(os.access(path, os.X_OK) for path in entry_points):
        raise SystemExit("The installed BikeCraft CLI and MCP entry points are required.")
    return entry_points


async def check_studio(cli, working, env):
    studio = await asyncio.create_subprocess_exec(
        cli, "studio", "--port", "0", cwd=working, env=env,
        stdout=asyncio.subprocess.PIPE,
    )
    try:
        line = (await asyncio.wait_for(studio.stdout.readline(), timeout=15)).decode()
        match = re.fullmatch(r"BikeCraft · (http://127\.0\.0\.1:\d+)\n", line)
        if not match:
            raise RuntimeError(f"Installed Studio did not start: {line.strip()}")
        witness = working / "offline-witness.json"
        runner = await asyncio.create_subprocess_exec(
            "node", SCRIPTS / "studio_worker_recovery.cjs", cwd=working,
            env={**env, "BIKECRAFT_STUDIO_URL": match[1], "BIKECRAFT_UX_ARTIFACTS": str(working),
                 "BIKECRAFT_INSTALLED_WHEEL_WITNESS": str(witness)},
        )
        if await runner.wait():
            raise RuntimeError("Installed Studio Worker recovery test failed.")
        return json.loads(witness.read_text(encoding="utf-8"))
    finally:
        if studio.returncode is None:
            studio.terminate()
            await studio.wait()


async def check_hosts(cli, mcp, working, env, witness):
    request = {
        "contract_version": 1, "operation": "studio.preview",
        "request_id": "installed-wheel-offline-project",
        "payload": {"document": witness["saved"], "view": "top"},
    }
    request_file = working / "request.json"
    request_file.write_text(json.dumps(request, ensure_ascii=False), encoding="utf-8")
    cli_reply = json.loads(subprocess.check_output(
        [cli, "core-run", request_file], cwd=working, env=env, text=True, timeout=20,
    ))
    parameters = StdioServerParameters(command=str(mcp), cwd=str(working), env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await asyncio.wait_for(session.initialize(), timeout=15)
            mcp_reply = decode_result(await asyncio.wait_for(
                session.call_tool("core_execute", {"request": request}), timeout=20))

    assert cli_reply == mcp_reply, "Installed CLI and MCP responses differ"
    assert cli_reply["ok"] and cli_reply["engine"]["id"] == "rust-native", cli_reply
    native = cli_reply["result"]
    browser = witness["preview"]
    assert native["document"] == browser["document"] == witness["saved"], "Project differs across hosts"
    for group, fields in {"controls": ("reach", "stack"), "metrics": ("wheelbase",)}.items():
        for key in fields:
            assert math.isclose(native[group][key], browser[group][key],
                                rel_tol=0, abs_tol=TOLERANCE_MM), f"Worker and native differ at {group}.{key}"
    print(json.dumps({
        "engine": cli_reply["engine"],
        "catalog_sha256": cli_reply["host_adapter"]["catalog_sha256"],
        "document_sha256": hashlib.sha256(json.dumps(
            witness["saved"], ensure_ascii=False, sort_keys=True).encode()).hexdigest(),
        "reach_mm": native["controls"]["reach"],
        "stack_mm": native["controls"]["stack"],
        "wheelbase_mm": native["metrics"]["wheelbase"],
    }, indent=2))


async def main():
    env = {key: value for key, value in os.environ.items()
           if key not in {"PYTHONPATH", "PYTHONHOME", "BIKECRAFT_CORE_BINARY"}}
    os.environ.pop("BIKECRAFT_CORE_BINARY", None)
    cli, mcp = installed_entry_points()
    with tempfile.TemporaryDirectory(prefix="bikecraft-installed-wheel-") as directory:
        working = Path(directory)
        witness = await check_studio(cli, working, env)
        await check_hosts(cli, mcp, working, env, witness)


if __name__ == "__main__":
    asyncio.run(main())
