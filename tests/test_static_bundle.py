from __future__ import annotations

import hashlib
import http.client
import json
import os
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
    assert manifest["limits"]["generation_3d"] is False
    assert manifest["limits"]["host_api"] is False

    listed = {row["path"]: row for row in manifest["files"]}
    actual = {path.relative_to(BUNDLE).as_posix() for path in BUNDLE.rglob("*") if path.is_file()}
    assert set(listed) == actual - {"manifest.json"}
    for relative, row in listed.items():
        data = (BUNDLE / relative).read_bytes()
        assert row["bytes"] == len(data)
        assert row["sha256"] == hashlib.sha256(data).hexdigest()

    assert manifest["totals"]["files"] == len(listed)
    assert manifest["totals"]["bytes"] == sum(row["bytes"] for row in listed.values())
    compiled = {row["path"]: row for row in manifest["compiled_assets"]}
    assert set(compiled) == {"wasm/bikecraft_wasm_bg.wasm", "wasm/bikecraft_sheet_pdf_bg.wasm"}
    assert all(row["wasm_bindgen"] == "0.2.106" for row in compiled.values())


def test_bundle_is_self_contained_and_private():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    index = (BUNDLE / "index.html").read_text(encoding="utf-8")
    assert index.index("static-demo-adapter.js") < index.index("studio.js")
    assert "static-demo.css" in index
    assert 'src="/studio.js"' not in index
    assert 'href="/studio.css"' not in index

    worker = (BUNDLE / "core-worker.js").read_text(encoding="utf-8")
    assert 'import("./wasm/bikecraft_wasm.js")' in worker
    assert 'const path = "./wasm/bikecraft_sheet_pdf.js";' in worker
    assert '"/wasm/' not in worker

    config = json.loads((BUNDLE / "static-demo-config.json").read_text(encoding="utf-8"))
    assert config["format"] == "bikecraft-static-demo-v1"
    bootstrap = config["bootstrap"]
    assert bootstrap["token"] == "static-demo-no-server"
    assert bootstrap["shared_archive_enabled"] is False
    assert bootstrap["demo"] == {"mode": "static", "host_api": False, "generation_3d": False}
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
    adapter = (BUNDLE / "static-demo-adapter.js").read_text(encoding="utf-8")
    for endpoint in ("/api/project", "/api/project-wizard", "/api/archive/save", "/api/build/start"):
        assert endpoint in adapter
    assert "Generazione 3D e CAD non disponibile" in adapter
    assert "Importazione BCAD/CSV non disponibile" in adapter
