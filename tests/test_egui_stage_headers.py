"""Both egui stages carry the production browser protections."""
import base64
import hashlib
from pathlib import Path
import re
import subprocess

import pytest

EGUI = Path(__file__).resolve().parents[1] / "apps/bikecraft-egui"


@pytest.mark.parametrize("stage", ["preview", "production"])
def test_staged_shell_preserves_security_and_cache_headers(tmp_path, monkeypatch, stage):
    web = tmp_path / "web"
    out = tmp_path / "stage"
    for filename in (
        "bikecraft.js", "bikecraft_bg.wasm", "catalog.json", "sliding-dropouts-v1.json", "export-worker.js", "a11y-bridge.js",
        "export/bikecraft_export.js", "export/bikecraft_export_bg.wasm",
        "fonts/DejaVuSans-subset.ttf", "fonts/DejaVuSans.ttf", "fonts/DejaVuSansMono.ttf", "snippets/demo/inline.js",
        "parts/drive_config_v1.0123456789ab.json",
        "i18n/lang.en.json", "index.html", "favicon.ico", "icon.svg", "apple-touch-icon.png",
    ):
        path = web / filename
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes((EGUI / "web/index.html").read_bytes() if filename == "index.html" else b"fixture")
    monkeypatch.setenv("BIKECRAFT_STAGE", stage)
    subprocess.run([EGUI / "deploy/stage-preview.sh", web, out], check=True)

    assert (out / "sliding-dropouts-v1.json").read_bytes() == b"fixture"
    rules = (out / "_headers").read_text()
    assert "X-Frame-Options: DENY" in rules
    assert "X-Content-Type-Options: nosniff" in rules
    assert "Referrer-Policy: no-referrer" in rules
    assert "Permissions-Policy: camera=(), microphone=(), geolocation=()" in rules
    csp = re.search(r"Content-Security-Policy: (.+)", rules).group(1)
    script_src = next(d for d in csp.split("; ") if d.startswith("script-src "))
    assert "'unsafe-inline'" not in script_src
    assert "'wasm-unsafe-eval'" in script_src
    assert "worker-src 'self'" in csp
    assert "frame-ancestors 'none'" in csp
    html = (out / "index.html").read_text()
    glue = next((out / "a").glob("*/bikecraft.js"))
    assert glue.with_name("a11y-bridge.js").read_bytes() == b"fixture"
    # The drivetrain data is served beside the module that asks for it.
    assert glue.with_name("parts").joinpath("drive_config_v1.0123456789ab.json").read_bytes() == b"fixture"
    for script in re.findall(r"<script[^>]*>(.*?)</script>", html, re.DOTALL):
        digest = base64.b64encode(hashlib.sha256(script.encode()).digest()).decode()
        assert f"'sha256-{digest}'" in script_src
    assert ("X-Robots-Tag: noindex" in rules) == (stage == "preview")
    for prefix in ("a", "c"):
        assert f"/{prefix}/*\n  ! Cache-Control\n  Cache-Control: public, max-age=31536000, immutable" in rules
