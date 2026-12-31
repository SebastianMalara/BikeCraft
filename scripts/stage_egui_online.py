#!/usr/bin/env python3
"""Stage the built egui Studio for the production Online Worker."""
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

from online_bundle import RUNTIME_CACHE, build_id, git, load_privacy_config, scan_bundle, sha256_file

from egui_stage_headers import response_headers

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = ROOT / "dist/bikecraft-online"
# The retired web Studio (Online 1.6.1 and earlier) served these paths from this
# Worker. Each answers 301 to the egui Studio's start page. Cloudflare keeps the
# request's own query string on the Location; no rule adds one. "/" itself is the
# egui page (an internal 200 rewrite), so no redirect leads back to a redirect.
RETIRED_STUDIO = ("/index.html", "/index", "/favicon.svg", "/README.txt", "/serve-static.mjs",
                  "/static-demo-config.json", "/bikecraft-static-manifest.json", "/miter-cnc-example.json",
                  "/miter-cnc-drill-example.json", "/_studio/*")
GUIDES = ("guide", "guide-en", "guide-de", "guide-es", "guide-fr", "guide-pt")
# Published addresses whose content now lives elsewhere.
MOVED = {"/selfhost-sources.tsv": "/third-party-sources.tsv",
         "/guide-figures/results.webp": "/guide#elaborati"}


def stage(web_dist: Path, commit: str, privacy_path: str | None) -> None:
    if git(ROOT, "rev-parse", "HEAD") != commit or git(ROOT, "status", "--porcelain"):
        raise ValueError("The production stage requires the clean candidate checkout.")
    privacy, privacy_meta = load_privacy_config(ROOT, privacy_path)
    BUNDLE.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=BUNDLE.parent, prefix=".online-") as directory:
        out = Path(directory) / "stage"
        subprocess.run([ROOT / "apps/bikecraft-egui/deploy/stage-preview.sh", web_dist.resolve(), out],
                       env={**os.environ, "BIKECRAFT_STAGE": "production"}, check=True)
        assets = ROOT / "deploy/online/assets"
        for pattern in ("privacy.*", "guide.*", "guide-*.html"):
            for path in assets.glob(pattern):
                shutil.copyfile(path, out / path.name)
        shutil.copytree(assets / "guide-figures", out / "guide-figures")
        for name in ("LICENSE-MIT", "LICENSE-APACHE", "NOTICE"):
            shutil.copyfile(ROOT / name, out / name)
        for name in ("THIRD-PARTY-NOTICES.txt", "licenses.md", "third-party-sources.tsv"):
            shutil.copyfile(ROOT / "docs/deploy" / name, out / name)
        shutil.copyfile(ROOT / "src/bikecraft/data/licenses/DejaVuSans.txt", out / "DejaVuSans.txt")
        (out / "privacy-config.json").write_text(json.dumps(privacy, ensure_ascii=False), encoding="utf-8")
        with (out / "_redirects").open("a", encoding="utf-8") as redirects:
            for page in ("privacy", *GUIDES):
                redirects.write(f"/{page} /{page}.html 200\n")
            for path, target in MOVED.items():
                redirects.write(f"{path} {target} 301\n")
            for path in RETIRED_STUDIO:
                redirects.write(f"{path} / 301\n")
        build = build_id(out, commit)
        index = out / "index.html"
        html = index.read_text(encoding="utf-8")
        index.write_text(html.replace("</head>", f'<meta name="bikecraft-build" content="{build}"></head>'),
                         encoding="utf-8")
        cargo = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
        version = {"version": cargo["workspace"]["package"]["version"], "edition": "online", "studio": "egui", "build_id": build, "commit": commit,
                   "created_at": datetime.now(timezone.utc).isoformat(timespec="seconds")}
        (out / "version.json").write_text(json.dumps(version) + "\n", encoding="utf-8")
        files = [{"path": p.relative_to(out).as_posix(), "bytes": p.stat().st_size, "sha256": sha256_file(p)}
                 for p in sorted(out.rglob("*")) if p.is_file()]
        # What a release check downloads and compares: the modules and the data one of them fetches.
        compiled = [row for row in files if row["path"].endswith(".wasm") or "/parts/drive_config_v1." in row["path"]]
        manifest = {**version, "source": {"commit": commit, "tracked_worktree_clean": True},
                    "privacy": privacy_meta, "compiled_assets": compiled, "files": files,
                    "headers": {"values": response_headers(html), "runtime_cache": RUNTIME_CACHE}}
        (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        scan_bundle(out)
        if BUNDLE.exists():
            shutil.rmtree(BUNDLE)
        out.rename(BUNDLE)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--web-dist", type=Path, required=True)
    parser.add_argument("--expect-commit", required=True)
    parser.add_argument("--privacy-config")
    args = parser.parse_args()
    stage(args.web_dist, args.expect_commit, args.privacy_config)
