#!/usr/bin/env python3
"""Verify offline editing, legacy reopens and host imports in an installed wheel."""
import argparse
import asyncio
import base64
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

from bikecraft import __version__, native_runtime, wheel_integrity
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
    source = json.loads((SCRIPTS.parent / 'tests/fixtures/core_contract/v1/road.json').read_text())
    source['geometry']['name'] = 'Copia cifrata indipendente'
    (working / 'host-source.json').write_text(json.dumps(source), encoding='utf-8')
    subprocess.run([cli, 'share-export', working / 'host-source.json', working / 'host.bikecraft-share',
                    '--key-file', working / 'host.key'], cwd=working, env=env, check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
    subprocess.run([cli, 'share-open', working / 'host.bikecraft-share', '--key-file', working / 'host.key',
                    '--output', working / 'host-project.json'], cwd=working, env=env, check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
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
        share = await asyncio.create_subprocess_exec(
            'node', SCRIPTS / 'studio_encrypted_share.cjs', cwd=working,
            env={**env, 'BIKECRAFT_STUDIO_URL': match[1], 'BIKECRAFT_SHARE_INTEROP_DIR': str(working)},
            stdout=asyncio.subprocess.DEVNULL, stderr=asyncio.subprocess.DEVNULL,
        )
        if await share.wait():
            raise RuntimeError('Installed Studio encrypted-sharing test failed.')
        return json.loads(witness.read_text(encoding="utf-8"))
    finally:
        if studio.returncode is None:
            studio.terminate()
            await studio.wait()


def preview_request(document, view, request_id):
    return {
        "contract_version": 1, "operation": "studio.preview", "request_id": request_id,
        "payload": {"document": document, "view": view},
    }


def native_preview(cli, working, env, request):
    request_file = working / "request.json"
    request_file.write_text(json.dumps(request, ensure_ascii=False), encoding="utf-8")
    reply = json.loads(subprocess.check_output(
        [cli, "core-run", request_file], cwd=working, env=env, text=True, timeout=20,
    ))
    assert reply["ok"] and reply["engine"]["id"] == "rust-native", reply
    return reply


def compare_preview(native, witness, label):
    browser = witness["preview"]
    assert native["document"] == browser["document"] == witness["saved"], f"{label}: project differs across hosts"
    for group, fields in {"controls": ("reach", "stack"), "metrics": ("wheelbase",)}.items():
        for key in fields:
            assert math.isclose(native[group][key], browser[group][key], rel_tol=0, abs_tol=TOLERANCE_MM), (
                f"{label}: Worker and native differ at {group}.{key}"
            )


async def check_legacy(cli, working, env, witnesses, session):
    results = []
    for witness in witnesses:
        name = witness["name"]
        request = preview_request(witness["source"], "side", "installed-wheel-" + name)
        cli_reply = native_preview(cli, working, env, request)
        response = await asyncio.wait_for(session.call_tool("core_execute", {"request":request}), timeout=20)
        assert not response.isError, f"{name}: MCP preview failed"
        assert decode_result(response) == cli_reply, f"{name}: CLI and MCP responses differ"
        native = cli_reply["result"]
        compare_preview(native, witness, name)
        results.append({"fixture": name, "wheelbase_mm": native["metrics"]["wheelbase"],
                        "cli_mcp_equal": True})
    return results


async def check_historical_assembly(cli, working, env, witness, session):
    """Replay the browser's offline lock and edit through native CLI and MCP."""
    source = witness['source']
    assert witness['name'] == 'albarda-custom-assembly.json'
    assert 'constraints' not in source['frame'] and 'front_end' not in source

    async def execute(request):
        request_file = working / 'historical-assembly-request.json'
        request_file.write_text(json.dumps(request, ensure_ascii=False), encoding='utf-8')
        process = subprocess.run([cli, 'core-run', request_file], cwd=working, env=env,
                                 text=True, capture_output=True, timeout=20)
        native = json.loads(process.stdout)
        assert process.returncode == (0 if native['ok'] else 2), 'Unexpected CLI exit status'
        response = await asyncio.wait_for(session.call_tool('core_execute', {'request':request}), timeout=20)
        assert not response.isError
        assert decode_result(response) == native, 'Historical assembly: CLI/MCP differ'
        return native

    def request(payload):
        return {'contract_version':1, 'operation':'project.geometry',
                'request_id':'historical-assembly-edit', 'payload':payload}

    locked = await execute(request({'document':source, 'constraints':{'locked_fields':['reach']}}))
    assert locked['ok'] and locked['result']['document'] == witness['locked']['document']
    before = witness['original']['controls']
    changed = await execute(request({'document':locked['result']['document'], 'mode':'reach_stack',
                                     'values':{'reach':before['reach'], 'stack':before['stack']},
                                     'ground_targets':{'stack':witness['nextStack']}}))
    assert changed['ok'] and changed['result']['document'] == witness['saved']
    denied = await execute(request({'document':locked['result']['document'],
                                    'changes':{'reach':before['reach']+1}}))
    assert not denied['ok'] and 'result' not in denied, 'Locked reach was edited'
    assert not witness['wasmDenied']['ok'] and 'result' not in witness['wasmDenied']
    assert denied['errors'] == witness['wasmDenied']['errors'], 'Native and WASM lock errors differ'
    preview = native_preview(cli, working, env, preview_request(witness['saved'], 'side', 'historical-assembly-preview'))
    compare_preview(preview['result'], witness, 'Historical edited assembly')
    readings = preview['result']['ground_controls']
    assert math.isclose(readings['stack'], witness['nextStack'], abs_tol=TOLERANCE_MM, rel_tol=0)
    assert math.isclose(readings['reach'], witness['original']['ground_controls']['reach'],
                        abs_tol=TOLERANCE_MM, rel_tol=0)
    return {'fixture':witness['name'], 'absent_cockpit_preserved':True, 'locked_reach_rejected':True,
            'stack_mm':witness['nextStack'], 'cli_mcp_wasm_document_equal':True,
            'unchanged_evidence_preserved':True}


async def check_miter(cli, working, env, witnesses, session):
    witness = next(item for item in witnesses if item['name'] == 'legacy_road.json')
    document = witness['saved']
    browser = witness['miter']
    assert browser['ok'] and browser['engine']['id'] == 'rust-wasm'
    result = browser['result']
    document_file = working / 'miter-project.json'
    document_file.write_text(json.dumps(document, ensure_ascii=False), encoding='utf-8')
    cli_pdf = subprocess.check_output([cli, 'miter', document_file, 'top_head',
                                       '--format', 'pdf', '--paper', 'a4'],
                                      cwd=working, env=env, timeout=20)
    response = await asyncio.wait_for(session.call_tool('frame_miter', {
        'document': document, 'joint': 'top_head', 'output': 'pdf', 'paper': 'a4',
    }), timeout=20)
    assert not response.isError, 'MCP miter failed'
    mcp = decode_result(response)
    browser_pdf = base64.b64decode(result['template_export']['content_base64'], validate=True)
    mcp_pdf = base64.b64decode(mcp['template_export']['content_base64'], validate=True)
    assert cli_pdf.startswith(b'%PDF-') and cli_pdf == mcp_pdf == browser_pdf, 'Miter PDFs differ'
    for key in ('source', 'target', 'template_export'):
        assert mcp[key] == result[key], f'Miter {key} differs'
    assert mcp['template_available'] and result['template_svg'] is not None
    invalid = subprocess.run([cli, 'miter', document_file, 'invalid_joint', '--format', 'pdf',
                              '--paper', 'a4'], cwd=working, env=env, capture_output=True, timeout=20)
    assert invalid.returncode != 0 and not invalid.stdout, 'CLI accepted invalid joint'
    invalid_mcp = await asyncio.wait_for(session.call_tool('frame_miter', {
        'document': document, 'joint': 'invalid_joint', 'output': 'pdf', 'paper': 'a4',
    }), timeout=20)
    assert invalid_mcp.isError and not witness['miterInvalid']['ok'], 'Invalid joint accepted'
    return {'fixture': witness['name'], 'joint': 'top_head', 'format': 'pdf', 'paper': 'a4',
            'pdf_sha256': hashlib.sha256(cli_pdf).hexdigest(),
            'cli_mcp_wasm_pdf_equal': True, 'mcp_wasm_fields': ['source', 'target', 'template_export'],
            'invalid_joint_rejected': True}


async def check_imports(cli, working, env, witnesses, session):
    root = SCRIPTS.parent
    results = []
    for witness in witnesses:
        kind = witness["format"]
        source = root / witness["source"]
        assert hashlib.sha256(source.read_bytes()).hexdigest() == witness["sha256"], source
        if kind == "bcad":
            options = ["--preset", witness["preset"]]
        else:
            options = ["--preset", root / witness["preset"], "--row", "1"]
        imported = json.loads(subprocess.check_output(
            [cli, "import-" + kind, source, *options, "--document"],
            cwd=working, env=env, text=True, timeout=20,
        ))
        source_text = source.read_text(encoding="utf-8")
        if kind == "bcad":
            response = await asyncio.wait_for(session.call_tool("geometry_import_bcad", {
                "bcad_text":source_text, "preset":witness["preset"]}), timeout=20)
            assert not response.isError, "BCAD MCP import failed"
            mcp_document = decode_result(response)["document"]
        else:
            preset = json.loads((root / witness["preset"]).read_text(encoding="utf-8"))
            saved = await asyncio.wait_for(session.call_tool("import_preset_save", {"preset":preset}), timeout=20)
            assert not saved.isError, "CSV MCP preset save failed"
            identifier = decode_result(saved)["id"]
            response = await asyncio.wait_for(session.call_tool("geometry_import_preset", {
                "csv_text":source_text, "preset_id":identifier, "rows":[1]}), timeout=20)
            assert not response.isError, "CSV MCP import failed"
            mcp_document = decode_result(response)["results"][0]["document"]
        assert mcp_document == imported, f"{kind}: CLI and MCP imported documents differ"
        request = preview_request(imported, "side", "installed-wheel-import-" + kind)
        cli_reply = native_preview(cli, working, env, request)
        preview = await asyncio.wait_for(session.call_tool("core_execute", {"request":request}), timeout=20)
        assert not preview.isError, f"{kind}: MCP preview failed"
        assert decode_result(preview) == cli_reply, f"{kind}: CLI and MCP previews differ"
        native = cli_reply["result"]
        compare_preview(native, witness, kind)
        results.append({
            "format": kind,
            "cli_mcp_import_and_preview_equal": True,
            "source_sha256": witness["sha256"],
            "origin_format": native["document"]["origin_format"],
            "reach_reference": native["document"]["evidence"]["reach"]["reference"],
            "reach_mm": native["controls"]["reach"],
            "wheelbase_mm": native["metrics"]["wheelbase"],
        })
    return results


async def check_sharing(cli, working, env, session):
    async def open_mcp(data, key):
        return await asyncio.wait_for(session.call_tool('project_share_open', {
            'file_base64': base64.b64encode(data).decode('ascii'), 'key': key,
        }), timeout=20)

    for prefix in ('host', 'browser'):
        data = (working / f'{prefix}.bikecraft-share').read_bytes()
        key = (working / f'{prefix}.key').read_text().strip()
        expected = json.loads((working / f'{prefix}-project.json').read_text())
        response = await open_mcp(data, key)
        assert not response.isError and decode_result(response)['document'] == expected, 'MCP share open failed'
        cli_document = subprocess.check_output([cli, 'share-open', working / f'{prefix}.bikecraft-share',
                                                '--key-file', working / f'{prefix}.key'],
                                               cwd=working, env=env, timeout=20)
        assert json.loads(cli_document) == expected, 'CLI share open failed'
        wrong_key = ('A' if key[0] != 'A' else 'B') + key[1:]
        changed = data[:-1] + bytes([data[-1] ^ 1])
        assert (await open_mcp(data, wrong_key)).isError, 'MCP accepted wrong key'
        assert (await open_mcp(changed, key)).isError, 'MCP accepted tampered share'

    exported = await asyncio.wait_for(session.call_tool('project_share_export', {'document': expected}), timeout=20)
    assert not exported.isError, 'MCP share export failed'
    payload = decode_result(exported)
    (working / 'mcp.bikecraft-share').write_bytes(base64.b64decode(payload['file_base64'], validate=True))
    (working / 'mcp.key').write_text(payload['key'], encoding='ascii')
    opened = subprocess.check_output([cli, 'share-open', working / 'mcp.bikecraft-share',
                                      '--key-file', working / 'mcp.key'], cwd=working, env=env, timeout=20)
    assert json.loads(opened) == expected, 'CLI could not open MCP share'
    return {'cli_to_browser_mcp': True, 'browser_to_cli_mcp': True, 'mcp_to_cli': True,
            'wrong_key_and_tamper_rejected': True}


def runtime_build_evidence(package, runtime_sha256):
    relative = '_native/runtime_build.json'
    path = package / relative
    record = wheel_integrity.installed_record() or {}
    if not path.exists() and f'bikecraft/{relative}' not in record:
        return None
    if not record:
        raise ValueError('Runtime build manifest requires an installed wheel RECORD')
    data = path.read_bytes()
    wheel_integrity.verify(relative, data=data)
    manifest = json.loads(data)
    if (not isinstance(manifest, dict) or type(manifest.get('schema_version')) is not int
            or manifest['schema_version'] != 1 or manifest.get('package_version') != __version__
            or not isinstance(manifest.get('source_commit'), str)
            or not re.fullmatch(r'[0-9a-f]{40}(?:[0-9a-f]{24})?', manifest['source_commit'])):
        raise ValueError('Unsupported runtime build manifest')
    inputs = {key: value for key, value in manifest.items() if key != 'build_id'}
    encoded = json.dumps(inputs, sort_keys=True, separators=(',', ':')).encode()
    if manifest.get('build_id') != hashlib.sha256(encoded).hexdigest():
        raise ValueError('Runtime build ID does not match its manifest')
    if manifest.get('runtime_sha256') != runtime_sha256:
        raise ValueError('Runtime build manifest does not match the installed assets')
    return manifest


def installed_runtime_evidence():
    package = Path(native_runtime.__file__).resolve().parent
    runtime_files = {
        "native":package / "_native" / "bikecraft-core-cli",
        **{name:package / "studio_assets" / "wasm" / name for name in (
            "bikecraft_wasm.js", "bikecraft_wasm_bg.wasm",
            "bikecraft_sheet_pdf.js", "bikecraft_sheet_pdf_bg.wasm")},
    }
    runtime_sha256 = {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in runtime_files.items()}
    build = runtime_build_evidence(package, {
        path.relative_to(package).as_posix(): runtime_sha256[name] for name, path in runtime_files.items()
    })
    return runtime_sha256, build


async def check_hosts(cli, mcp, working, env, witness):
    request = preview_request(witness["saved"], "top", "installed-wheel-offline-project")
    cli_reply = native_preview(cli, working, env, request)
    mcp_env = {**env, "BIKECRAFT_PRESET_DIR":str(working / "mcp-presets")}
    parameters = StdioServerParameters(command=str(mcp), cwd=str(working), env=mcp_env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await asyncio.wait_for(session.initialize(), timeout=15)
            mcp_reply = decode_result(await asyncio.wait_for(
                session.call_tool("core_execute", {"request": request}), timeout=20))
            legacy = await check_legacy(cli, working, env, witness["legacy"], session)
            legacy_assembly = await check_historical_assembly(cli, working, env, witness["legacyAssembly"], session)
            imports = await check_imports(cli, working, env, witness["imports"], session)
            miter = await check_miter(cli, working, env, witness["legacy"], session)
            sharing = await check_sharing(cli, working, env, session)

    assert cli_reply == mcp_reply, "Installed CLI and MCP responses differ"
    assert {row["fixture"] for row in legacy} == {
        "legacy_road.json", "step-through-study.json", "assembly_flat.json"
    } and len(legacy) == 3, "Incomplete legacy replay witnesses"
    assert {row["format"] for row in imports} == {"bcad", "csv"} and len(imports) == 2, \
        "Incomplete import replay witnesses"
    native = cli_reply["result"]
    compare_preview(native, witness, "Offline-edited project")
    runtime_sha256, build = installed_runtime_evidence()
    return {
        "schema_version": 1,
        "runtime_sha256": runtime_sha256,
        **({"runtime_build": build} if build is not None else {}),
        "engine": cli_reply["engine"],
        "catalog_sha256": cli_reply["host_adapter"]["catalog_sha256"],
        "document_sha256": hashlib.sha256(json.dumps(
            witness["saved"], ensure_ascii=False, sort_keys=True).encode()).hexdigest(),
        "reach_mm": native["controls"]["reach"],
        "stack_mm": native["controls"]["stack"],
        "wheelbase_mm": native["metrics"]["wheelbase"],
        "legacy_browser_reopens": legacy,
        "legacy_assembly_offline_edit": legacy_assembly,
        "host_import_replays": imports,
        "legacy_miter_pdf": miter,
        "encrypted_sharing": sharing,
        "comparison_scope": {
            "cli_mcp_preview": "exact native response envelope for each listed fixture",
            "browser_preview": ["document", "controls.reach", "controls.stack", "metrics.wheelbase"],
            "host_import": "exact CLI/MCP imported document for each listed input and preset",
            "host_import_implementation": "Python host adapters",
            "miter": "legacy road top-head A4 PDF: exact CLI/MCP/WASM bytes and MCP/WASM source, target and export metadata",
            "encrypted_sharing": "CLI share to offline Studio and MCP; Studio share to CLI and MCP; MCP share to CLI; wrong key and tamper rejected in Studio and MCP",
            "limits": ["Only the listed legacy and import fixtures are covered.",
                       "Browser comparison does not compare every preview field or every operation.",
                       "This report does not establish readiness to remove the Python reference solver."],
        },
    }


def check_cad_bundle(result, output, native_sha256):
    folder = Path(result["directory"]).resolve()
    assert result["status"] == "complete" and folder.parent == output.resolve()
    manifest = json.loads((folder / "manifest.json").read_text())
    assert manifest["engine"]["id"] == "rust-native" and manifest["binary_sha256"] == native_sha256
    backend = manifest["solidcraft_backend"]
    assert backend["version"] and re.fullmatch(r"[0-9a-f]{64}", backend["sha256"])
    artifacts = manifest["artifacts"]
    assert {"frame.solidcraft", "frame.step", "validation.json"} <= artifacts.keys()
    for name, recorded in artifacts.items():
        assert name == Path(name).name
        data = (folder / name).read_bytes()
        assert len(data) == recorded["bytes"] > 0
        assert hashlib.sha256(data).hexdigest() == recorded["sha256"]
    assert hashlib.sha256((folder / "document.json").read_bytes()).hexdigest() == manifest["document_sha256"]

    validation = json.loads((folder / "validation.json").read_text())
    roundtrips = {}
    for kind in ("native", "step"):
        reopened = validation[f"{kind}_roundtrip"]
        bodies = reopened["body_checks"]
        assert reopened["units"] == "mm" and len(bodies) == result["body_count"] > 0
        assert all(body["closed"] is True and body["passed"] is True for body in bodies)
        measured = (folder / f"{kind}-measurements.json").read_bytes()
        assert len(json.loads(measured)["bodies"]) == len(bodies)
        roundtrips[kind] = {"verified_closed_bodies": len(bodies),
                            "measurements_sha256": hashlib.sha256(measured).hexdigest()}
    return {"document_sha256": manifest["document_sha256"], "solidcraft_backend": backend,
            "artifacts": artifacts, "roundtrips": roundtrips}


async def check_installed_cad(cli, mcp, working, env):
    fixture = SCRIPTS.parent / "tests/fixtures/core_contract/v1/road.json"
    frame = working / "road.json"
    frame.write_bytes(fixture.read_bytes())
    spec = json.loads(frame.read_text())["geometry"]
    runtime_sha256, build = installed_runtime_evidence()
    report = {"schema_version": 1, "native_sha256": runtime_sha256["native"]}
    if build is not None:
        report["runtime_build"] = build
        oracle_files = ("_reference_assembly.py", "_reference_geometry.py", "reference_engine.py")
        sources = build.get("reference_source_sha256", {})
        if set(sources) == set(oracle_files):
            assert all(re.fullmatch(r"[0-9a-f]{64}", digest) for digest in sources.values())
            package = Path(native_runtime.__file__).resolve().parent
            record = wheel_integrity.installed_record()
            for name in oracle_files:
                assert not (package / name).exists() and f"bikecraft/{name}" not in record
            report["omitted_reference_modules"] = list(oracle_files)

    output = working / "cad"
    env = {**env, "BIKECRAFT_OUTPUT_DIR": str(output)}
    run = subprocess.run([cli, "build", frame], cwd=working, env=env, check=True,
                         stdout=subprocess.PIPE, text=True, timeout=330)
    report["cli_frame"] = check_cad_bundle(json.loads(run.stdout), output, report["native_sha256"])
    params = StdioServerParameters(command=str(mcp), cwd=str(working), env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await asyncio.wait_for(session.initialize(), timeout=15)
            mounted = decode_result(await asyncio.wait_for(session.call_tool("assembly_front_end", {
                "document": json.loads(frame.read_text()), "changes": {"handlebar_kind": "drop"},
            }), timeout=20))
            assembly = decode_result(await asyncio.wait_for(session.call_tool(
                "assembly_build", {"document": mounted["document"]}), timeout=330))
    report["mcp_assembly"] = check_cad_bundle(assembly, output, report["native_sha256"])

    missing_output = working / "missing-cad"
    empty_path = working / "empty-path"
    empty_path.mkdir()
    missing_env = {**env, "BIKECRAFT_OUTPUT_DIR": str(missing_output), "PATH": str(empty_path),
                   "BIKECRAFT_SOLIDCRAFT_CLI": ""}
    params = StdioServerParameters(command=str(mcp), cwd=str(working), env=missing_env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await asyncio.wait_for(session.initialize(), timeout=15)
            error = await asyncio.wait_for(session.call_tool("frame_build", {"spec": spec}), timeout=20)
    assert error.isError
    statuses = list(missing_output.glob("frame-*/status.json"))
    assert len(statuses) == 1
    status, = statuses
    messages = [part.text for part in error.content if part.type == "text"]
    expected = f"solidcraft-cli not found; plan preserved in {status.parent.resolve()}"
    assert any(expected in message for message in messages), messages
    assert json.loads(status.read_text()) == {"status": "failed", "reason": "solidcraft-cli not found"}
    assert json.loads((status.parent / "plan.json").read_text())["commands"]
    assert not list(status.parent.glob("frame.*"))
    report["missing_solidcraft"] = {"channel": "MCP", "failed": True, "plan_preserved": True}
    report["scope"] = "One installed CLI frame and one installed MCP assembly CAD build; temporary artifacts are removed."
    return report


def write_report(path, data):
    # Publish only a completed report, preserving an older one on failure.
    with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent,
                                     prefix=".wheel-evidence-", delete=False) as stream:
        temporary = Path(stream.name)
        try:
            stream.write(data)
        except BaseException:
            temporary.unlink(missing_ok=True)
            raise
    try:
        os.replace(temporary, path)
    finally:
        temporary.unlink(missing_ok=True)


async def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, help="Write the completed machine-readable JSON report")
    parser.add_argument("--cad-only", action="store_true", help="Run the installed CAD witness instead of the browser replay")
    args = parser.parse_args()
    env = {key: value for key, value in os.environ.items()
           if key not in {"PYTHONPATH", "PYTHONHOME", "BIKECRAFT_CORE_BINARY"}}
    os.environ.pop("BIKECRAFT_CORE_BINARY", None)
    cli, mcp = installed_entry_points()
    with tempfile.TemporaryDirectory(prefix="bikecraft-installed-wheel-") as directory:
        working = Path(directory)
        if args.cad_only:
            report = await check_installed_cad(cli, mcp, working, env)
        else:
            witness = await check_studio(cli, working, env)
            report = await check_hosts(cli, mcp, working, env, witness)
    encoded = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
    if args.report:
        write_report(args.report, encoded)
    print(encoded, end="")


if __name__ == "__main__":
    asyncio.run(main())
