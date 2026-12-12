from __future__ import annotations

import hashlib
import http.client
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = Path(os.environ.get("BIKECRAFT_STATIC_BUNDLE", ROOT / "dist" / "bikecraft-static"))
def expected_commit() -> str:
    configured = os.environ.get("BIKECRAFT_EXPECT_COMMIT")
    if configured:
        return configured
    return subprocess.check_output(["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True).strip()
CAPABILITIES = {"cad": False, "study_documents": True}
FORBIDDEN = (b"/Users/", b"/Volumes/", b"/private/tmp", b"BIKECRAFT_CORE_BINARY", b"BIKECRAFT_WASM_BINDGEN")


def _free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def _wait_for(url: str, timeout: float = 10) -> None:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            with __import__("urllib.request", fromlist=["urlopen"]).urlopen(url, timeout=0.5):
                return
        except Exception:
            time.sleep(0.05)
    raise AssertionError(f"Static server did not start: {url}")


def _request(port: int, method: str, path: str) -> tuple[int, dict[str, str], bytes]:
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    connection.request(method, path)
    response = connection.getresponse()
    body = response.read()
    headers = {key.lower(): value for key, value in response.getheaders()}
    connection.close()
    return response.status, headers, body


@pytest.fixture()
def static_host(tmp_path):
    node = shutil.which("node")
    if node is None:
        pytest.skip("Node.js is required for the static host test")
    root = tmp_path / "site"
    root.mkdir()
    (root / "index.html").write_text("<!doctype html><title>demo</title>", encoding="utf-8")
    (root / "app.js").write_text("export const value = 1;\n", encoding="utf-8")
    (root / "engine.wasm").write_bytes(b"\x00asm\x01\x00\x00\x00")
    (root / "config.json").write_text("{}\n", encoding="utf-8")
    (tmp_path / "outside.txt").write_text("secret\n", encoding="utf-8")
    port = _free_port()
    process = subprocess.Popen(
        [node, str(ROOT / "scripts" / "static_host.mjs"), "--root", str(root), "--port", str(port)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
    )
    try:
        _wait_for(f"http://127.0.0.1:{port}/")
        yield port
    finally:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()


def test_static_host_mime_and_security_headers(static_host):
    status, headers, body = _request(static_host, "GET", "/")
    assert status == 200
    assert headers["content-type"] == "text/html; charset=utf-8"
    assert "wasm-unsafe-eval" in headers["content-security-policy"]
    assert "worker-src 'self'" in headers["content-security-policy"]
    assert headers["x-content-type-options"] == "nosniff"
    assert headers["content-length"] == str(len(body))
    assert "set-cookie" not in headers

    status, headers, _ = _request(static_host, "GET", "/app.js")
    assert status == 200
    assert headers["content-type"] == "text/javascript; charset=utf-8"

    status, headers, body = _request(static_host, "GET", "/engine.wasm")
    assert status == 200
    assert headers["content-type"] == "application/wasm"
    assert body.startswith(b"\x00asm")

    status, headers, body = _request(static_host, "HEAD", "/engine.wasm")
    assert status == 200
    assert headers["content-type"] == "application/wasm"
    assert body == b""


def test_static_host_rejects_traversal_and_methods(static_host):
    status, _, _ = _request(static_host, "GET", "/%2e%2e/outside.txt")
    assert status in (400, 403, 404)
    status, _, _ = _request(static_host, "POST", "/")
    assert status == 405
    status, _, _ = _request(static_host, "GET", "/missing.txt")
    assert status == 404


def test_bundle_manifest_and_provenance():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    manifest = json.loads((BUNDLE / "manifest.json").read_text(encoding="utf-8"))
    assert manifest["format"] == "bikecraft-static-bundle-v1"
    assert manifest["source"]["commit"] == expected_commit()
    assert manifest["engine"]["contract_version"] == 1
    assert manifest["engine"]["engine_id"] == "rust-native"
    assert len(manifest["engine"]["catalog_sha256"]) == 64
    assert manifest["edition"] == "online"
    assert manifest["capabilities"] == CAPABILITIES
    assert manifest["limits"]["generation_3d"] is False
    assert manifest["limits"]["host_api"] is False
    assert manifest["limits"]["runtime_python"] is False and manifest["limits"]["mcp"] is False
    assert manifest["limits"]["bcad_csv_import"] is True and manifest["limits"]["study_documents"] is True

    listed = {row["path"]: row for row in manifest["files"]}
    actual = {path.relative_to(BUNDLE).as_posix() for path in BUNDLE.rglob("*") if path.is_file()}
    assert set(listed) == actual - {"manifest.json"}
    for relative, row in listed.items():
        data = (BUNDLE / relative).read_bytes()
        assert row["bytes"] == len(data)
        assert row["sha256"] == hashlib.sha256(data).hexdigest()

    for name in ("LICENSE-MIT", "LICENSE-APACHE", "NOTICE"):
        assert (BUNDLE / name).read_bytes() == (ROOT / name).read_bytes()
    for name in ("THIRD-PARTY-NOTICES.txt", "licenses.md", "selfhost-sources.tsv"):
        assert (BUNDLE / name).read_bytes() == (ROOT / "docs/deploy" / name).read_bytes()

    assert manifest["totals"]["files"] == len(listed)
    assert manifest["totals"]["bytes"] == sum(row["bytes"] for row in listed.values())
    runtime_path = manifest["runtime_path"]
    assert re.fullmatch(r"_studio/[0-9a-f]{64}", runtime_path)
    fingerprint = hashlib.sha256()
    for path, item in sorted(listed.items()):
        if path.startswith(f"{runtime_path}/"):
            relative = path.removeprefix(f"{runtime_path}/")
            fingerprint.update(f"{relative}\0{item['sha256']}\n".encode())
    assert runtime_path == f"_studio/{fingerprint.hexdigest()}"
    compiled = {row["path"]: row for row in manifest["compiled_assets"]}
    assert set(compiled) == {f"{runtime_path}/wasm/{name}"
                             for name in ("bikecraft_wasm_bg.wasm", "bikecraft_sheet_pdf_bg.wasm")}
    assert all(row["wasm_bindgen"] == "0.2.106" for row in compiled.values())


def test_bundle_is_self_contained_and_private():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    index = (BUNDLE / "index.html").read_text(encoding="utf-8")
    runtime_path = json.loads((BUNDLE / "manifest.json").read_text(encoding="utf-8"))["runtime_path"]
    assert index.index("static-demo-adapter.js") < index.index("studio.js")
    assert "<title>BikeCraft Studio Online · Progettazione bici 2D</title>" in index
    for name in ("index.html", "guide.html", "privacy.html", "404.html"):
        html = (BUNDLE / name).read_text(encoding="utf-8")
        assert '<meta name="description" content="' in html
        assert re.search(r'<link rel="icon" type="image/svg\+xml" href="/?favicon.svg">', html)
    for name in ("studio.js", "static-demo-adapter.js", "studio.css", "static-demo.css", "direct-edit.css"):
        assert f'"{runtime_path}/{name}"' in index

    worker = (BUNDLE / runtime_path / "core-worker.js").read_text(encoding="utf-8")
    assert 'import("./wasm/bikecraft_wasm.js")' in worker
    assert 'const path = "./wasm/bikecraft_sheet_pdf.js";' in worker
    assert '"/wasm/' not in worker

    config = json.loads((BUNDLE / "static-demo-config.json").read_text(encoding="utf-8"))
    assert config["format"] == "bikecraft-static-demo-v1"
    bootstrap = config["bootstrap"]
    assert bootstrap["token"] == "static-demo-no-server"
    assert bootstrap["shared_archive_enabled"] is False
    assert "demo" not in bootstrap
    assert bootstrap["edition"] == config["edition"] == "online"
    assert bootstrap["capabilities"] == CAPABILITIES
    resources = bootstrap["core_resources_json"]
    assert hashlib.sha256(resources.encode()).hexdigest() == bootstrap["core_resources_sha256"]
    assert json.loads(resources)["tubes"] == bootstrap["tubes"]
    assert hashlib.sha256((ROOT / "src" / "bikecraft" / "data" / "catalog.json").read_bytes()).hexdigest() == (
        bootstrap["catalog_sha256"]
    )

    for path in BUNDLE.rglob("*"):
        if not path.is_file():
            continue
        data = path.read_bytes()
        for marker in FORBIDDEN:
            assert marker not in data, f"{path.relative_to(BUNDLE)} contains {marker!r}"

    assert (BUNDLE / "serve-static.mjs").is_file()
    assert (BUNDLE / "README.txt").is_file()


def test_bundle_adapter_documents_host_limits():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    runtime = BUNDLE / json.loads((BUNDLE / "manifest.json").read_text(encoding="utf-8"))["runtime_path"]
    adapter = (runtime / "static-demo-adapter.js").read_text(encoding="utf-8")
    for endpoint in ("/api/project", "/api/project-wizard", "/api/archive/save", "/api/build/start",
                     "/api/import-csv", "/api/import-bcad", "/api/tandem-document",
                     "/api/bakfiets-document", "/api/power-unit-document", "/api/beam-document"):
        assert endpoint in adapter
    assert "Generazione 3D e CAD non disponibile" in adapter
    # Imports and study documents are served in the page, never refused.
    disabled = adapter[adapter.index("const DISABLED = {"):adapter.index("async function handleApi")]
    for endpoint in ("/api/import-csv", "/api/import-bcad", "/api/tandem-document",
                     "/api/bakfiets-document", "/api/power-unit-document", "/api/beam-document"):
        assert endpoint not in disabled
    # What stays refused is CAD generation and the relay service, nothing else.
    refused = set(re.findall(r'"(/api/[a-z/-]+)":', disabled))
    assert all(route.startswith(("/api/build", "/api/shared-archive/", "/api/public-archive/"))
               or route in {"/api/freecad-build", "/api/step-build", "/api/beam-build"} for route in refused)
    for module in ("host-imports.js", "host-studies.js"):
        assert (runtime / module).read_bytes() == (ROOT / "static_demo" / module).read_bytes()
        assert f'"{module}"' in adapter


def test_bundle_build_identity_is_coherent():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    manifest = json.loads((BUNDLE / "manifest.json").read_text(encoding="utf-8"))
    version = json.loads((BUNDLE / "version.json").read_text(encoding="utf-8"))
    config = json.loads((BUNDLE / "static-demo-config.json").read_text(encoding="utf-8"))
    index = (BUNDLE / "index.html").read_text(encoding="utf-8")
    build = manifest["build_id"]
    assert len(build) == 20 and int(build, 16) >= 0
    assert version["build_id"] == config["build_id"] == build
    assert f'<meta name="bikecraft-build" content="{build}">' in index
    assert '<meta name="bikecraft-edition" content="online">' in index
    assert version["format"] == "bikecraft-online-version-v1"
    assert version["commit"] == manifest["source"]["commit"]
    assert version["created_at"] == manifest["created_at"]
    assert version["capabilities"] == CAPABILITIES
    # The engine the page will load is the one the bootstrap was generated for.
    assert version["engine"] == config["bootstrap"]["core"]
    assert version["catalog_sha256"] == config["bootstrap"]["catalog_sha256"]
    # Controls of missing capabilities are absent from the first paint.
    assert '<html lang="it" data-host-cad="unavailable">' in index


def test_bundle_headers_file_matches_manifest_and_host(tmp_path):
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    node = shutil.which("node")
    if node is None:
        pytest.skip("Node.js is required for the static host test")
    manifest = json.loads((BUNDLE / "manifest.json").read_text(encoding="utf-8"))
    declared = manifest["headers"]["values"]
    runtime_path = '/' + manifest["runtime_path"]
    cache = manifest["headers"]["runtime_cache"]
    lines = (BUNDLE / "_headers").read_text(encoding="utf-8").splitlines()
    rules = [line for line in lines if line and not line.startswith("#")]
    assert rules[0] == "/*"
    assert all(len(line) <= 2000 for line in lines)
    assert dict(line.strip().split(": ", 1) for line in rules[1:-3]) == declared
    assert rules[-3:] == [f"{runtime_path}/*", "  ! Cache-Control", f"  Cache-Control: {cache}"]
    assert cache == "public, max-age=31536000, immutable"
    policy = declared["Content-Security-Policy"]
    for directive in ("default-src 'self'", "script-src 'self' 'wasm-unsafe-eval'", "worker-src 'self'",
                      "connect-src 'self'", "frame-ancestors 'none'", "object-src 'none'", "form-action 'self'"):
        assert directive in policy
    assert "unsafe-eval'" not in policy.replace("'wasm-unsafe-eval'", "")
    assert declared["Cache-Control"] == "no-cache"

    # The bundled host serves exactly these headers and never the file itself.
    port = _free_port()
    process = subprocess.Popen(
        [node, str(BUNDLE / "serve-static.mjs"), "--root", str(BUNDLE), "--port", str(port)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
    )
    try:
        _wait_for(f"http://127.0.0.1:{port}/version.json")
        for path, media in (("/", "text/html; charset=utf-8"),
                            (f"{runtime_path}/wasm/bikecraft_wasm_bg.wasm", "application/wasm"),
                            (f"{runtime_path}/host-imports.js", "text/javascript; charset=utf-8"),
                            ("/version.json", "application/json; charset=utf-8"),
                            ("/static-demo-config.json", "application/json; charset=utf-8"),
                            ("/favicon.svg", "image/svg+xml")):
            status, headers, _ = _request(port, "GET", path)
            assert status == 200 and headers["content-type"] == media
            for name, value in declared.items():
                if name == "Cache-Control" and path.startswith(runtime_path):
                    value = cache
                assert headers[name.lower()] == value, (path, name)
        assert _request(port, "GET", "/_headers")[0] == 404
        error_page = (BUNDLE / "404.html").read_bytes()
        for path in ("/api/project", "/missing/nested/page"):
            status, headers, body = _request(port, "GET", path)
            assert status == 404 and body == error_page
            assert headers["content-type"] == "text/html; charset=utf-8"
            status, headers, body = _request(port, "HEAD", path)
            assert status == 404 and not body
            assert int(headers["content-length"]) == len(error_page)
        assert _request(port, "POST", "/api/preview")[0] == 405
    finally:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()


def test_studio_capability_rules_name_real_controls():
    """The host capability model: studio.js reads it, the CSS hides real ids."""
    assets = ROOT / "src" / "bikecraft" / "studio_assets"
    css = (assets / "studio.css").read_text(encoding="utf-8")
    index = (assets / "index.html").read_text(encoding="utf-8")
    script = (assets / "studio.js").read_text(encoding="utf-8")
    start = css.index('[data-host-cad="unavailable"]')
    rule = css[start:css.index("{", start)]
    selectors = re.findall(r"#[a-z0-9-]+", rule)
    assert {"#build", "#downloads", "#beam-study-build", "#miter-build-options", "#miter-help-cad"} <= set(selectors)
    for selector in selectors:
        assert f'id="{selector[1:]}"' in index, selector
    # The studies stay reachable without CAD: only their CAD commands are named.
    assert not {"#open-beam-study", "#open-tandem", "#open-bakfiets", "#open-power-unit"} & set(selectors)
    assert "applyHostCapabilities(bootstrap.capabilities)" in script
    assert "const hostCapabilities = {cad: true, study_documents: true};" in script
    # The complete local host declares no limits, so nothing is hidden there.
    server = (ROOT / "src" / "bikecraft" / "studio.py").read_text(encoding="utf-8")
    assert "capabilities" not in server
    assert "data-host-" not in index


def test_cloudflare_configuration_publishes_the_bundle_only():
    text = (ROOT / "wrangler.jsonc").read_text(encoding="utf-8")
    config = json.loads(re.sub(r"^\s*//.*$", "", text, flags=re.M))
    assert config["assets"]["directory"] == "./dist/bikecraft-online"
    assert config["assets"]["html_handling"] == "none"
    assert config["assets"]["not_found_handling"] == "404-page"
    assert "main" not in config, "the online edition has no server code"
    assert re.fullmatch(r"\d{4}-\d{2}-\d{2}", config["compatibility_date"])
    for forbidden in ("account_id", "api_token", "vars", "kv_namespaces", "d1_databases", "r2_buckets", "services"):
        assert forbidden not in config
    workflow = (ROOT / ".github" / "workflows" / "web.yml").read_text(encoding="utf-8")
    assert "scripts/release_online.py --no-deploy --expect-commit" in workflow
    assert "wasm-bindgen-0.2.130-" in workflow
    assert workflow.count("path: dist/bikecraft-online") == 2
    assert "dist/bikecraft-static" not in workflow
    # GitHub Actions is not used (paid, no budget): the workflow is dormant and
    # can only be started by hand. Nothing may start, or fail, by itself.
    triggers = workflow[workflow.index("\non:\n") + 5:workflow.index("\npermissions:")]
    events = [line.strip().rstrip(":") for line in triggers.splitlines() if line.startswith("  ") and not line.startswith("   ")]
    assert events == ["workflow_dispatch"], events
    for automatic in ("push", "pull_request", "schedule", "workflow_run", "repository_dispatch", "release"):
        assert f"\n  {automatic}:" not in triggers
    assert ("if: ${{ github.event_name == 'workflow_dispatch' && inputs.deploy"
            " && github.ref == 'refs/heads/main' }}") in workflow
    # A push cannot cancel a publication: manual runs have their own group and
    # the deploy job never cancels. A bundle from a dirty tree is not published.
    assert "group: web-manual-${{ github.ref }}\n  cancel-in-progress: false" in workflow
    deploy = workflow[workflow.index("\n  deploy:\n"):]
    assert "group: web-deploy\n      cancel-in-progress: false" in deploy
    assert 'manifest["source"]["tracked_worktree_clean"] is not True' in deploy
    assert workflow.count("${{ secrets.") == 2
    assert workflow.index("${{ secrets.") > workflow.index("\n  deploy:\n")
    assert "environment: online" in workflow
    assert "allow_draft_privacy" not in workflow
    assert "secrets.CLOUDFLARE_API_TOKEN" in workflow and "secrets.CLOUDFLARE_ACCOUNT_ID" in workflow
