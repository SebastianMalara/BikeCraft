#!/usr/bin/env python3
"""Build BikeCraft online: the static, deployable edition of Studio.

BikeCraft ships in two editions. Self-hosted runs Studio against
the local Python service with MCP and the CAD toolchains. The online edition
is this bundle: a folder of static files with no runtime Python, MCP or CAD.

The bundle keeps the real Studio files and the real WebAssembly engine. It
replaces only the host boundary: a generated config carries the data that the
Python server normally returns at /api/project (catalog, presets, first
document, engine identity and the edition capabilities), and an in-page host
answers the wizard, the browser-local archive, CSV/BCAD import and the tandem,
long-john, power-unit and beam study documents with the WebAssembly core.
Studio hides what the capabilities leave out: 3D/CAD generation and export,
including the CAD build of a study. Relay archives need a cloud service and
are not configured.

The script is deliberately stdlib-only. It invokes the pinned native core CLI
to obtain the bootstrap document/presets and the catalog identity, then copies
the assets declared by bikecraft.studio.ASSETS. No local path or secret is
written into the bundle. manifest.json records the commit, tool versions and a
SHA-256 for every file; version.json, the config and index.html carry the same
build id; _headers holds the response headers for static hosts that read it
(Cloudflare) and for the bundled Node host.

Usage:
    python scripts/build_static_bundle.py
    python scripts/build_static_bundle.py --build-core --build-wasm
    python scripts/build_static_bundle.py --out dist/bikecraft-static
"""
from __future__ import annotations

import argparse
import ast
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

REFERENCE_COMMIT = "cb0543746cf1b91bfa172ad27185c2326a6bf0a8"
BUNDLE_FORMAT = "bikecraft-static-bundle-v1"
CONFIG_FORMAT = "bikecraft-static-demo-v1"
STATIC_TOKEN = "static-demo-no-server"
FORBIDDEN = ("/private/tmp", "/Users/", "/Volumes/", "BIKECRAFT_CORE_BINARY", "BIKECRAFT_WASM_BINDGEN")
COMPILED = ("wasm/bikecraft_wasm_bg.wasm", "wasm/bikecraft_sheet_pdf_bg.wasm")
GUIDE_LANGUAGES = ("it", "en", "de", "es", "fr", "pt")
GUIDE_META = {"page": "guide.html", "language": "it", "languages": list(GUIDE_LANGUAGES), "privacy_page": "privacy.html"}
EDITION = "online"
VERSION_FORMAT = "bikecraft-online-version-v1"
# Host modules loaded on demand by the adapter (static_demo/ -> bundle root).
HOST_MODULES = ("host-imports.js", "host-studies.js")
PAGE_ASSETS = {"guide.css", "guide.js", "privacy.css", "privacy.js"}
RUNTIME_CACHE = "public, max-age=31536000, immutable"
# What Studio must not offer in this edition. Keys absent here are available;
# the self-hosted service omits these keys and provides all capabilities.
CAPABILITIES = {"cad": False, "study_documents": True}
# The engine runs in a module Worker and compiles WebAssembly, so the page
# needs 'wasm-unsafe-eval' and worker-src 'self'. Nothing else leaves the origin.
CONTENT_SECURITY_POLICY = "; ".join((
    "default-src 'self'",
    "script-src 'self' 'wasm-unsafe-eval'",
    "style-src 'self' 'unsafe-inline'",
    "worker-src 'self'",
    "img-src 'self' data: blob:",
    "connect-src 'self'",
    "font-src 'self'",
    "object-src 'none'",
    "base-uri 'none'",
    "frame-ancestors 'none'",
    "form-action 'self'",
))
# Stable URLs, including the entry page and bootstrap, revalidate.
RESPONSE_HEADERS = (
    ("Cache-Control", "no-cache"),
    ("X-Content-Type-Options", "nosniff"),
    ("X-Frame-Options", "DENY"),
    ("Referrer-Policy", "no-referrer"),
    ("Cross-Origin-Resource-Policy", "same-origin"),
    ("Permissions-Policy", "camera=(), microphone=(), geolocation=()"),
    ("Content-Security-Policy", CONTENT_SECURITY_POLICY),
)
PRIVACY_REQUIRED = (
    ("controller.name", "nome del titolare"),
    ("controller.email", "email o contatto privacy"),
    ("hosting.provider", "fornitore di hosting"),
    ("hosting.role", "ruolo del fornitore"),
    ("hosting.server_location", "sede o regione del server"),
    ("hosting.logs_enabled", "presenza dei log"),
    ("hosting.privacy_url", "informativa del fornitore"),
    ("hosting.dpa", "accordo sul trattamento"),
    ("policy.version", "versione della policy"),
    ("policy.updated_at", "data di aggiornamento"),
    ("policy.effective_at", "data di decorrenza"),
)


class BuildError(RuntimeError):
    pass


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def git(source: Path, *args: str) -> str:
    completed = subprocess.run(
        ["git", "-C", str(source), *args],
        capture_output=True, text=True, check=False,
    )
    if completed.returncode:
        raise BuildError(f"git {' '.join(args)} failed: {completed.stderr.strip()}")
    return completed.stdout.strip()


def run_version(command: list[str]) -> str:
    try:
        completed = subprocess.run(command, capture_output=True, text=True, check=False, timeout=20)
    except (OSError, subprocess.TimeoutExpired):
        return "unavailable"
    if completed.returncode:
        return "unavailable"
    return (completed.stdout or completed.stderr).splitlines()[0].strip()


def rust_remap_env(source: Path, env: dict[str, str]) -> dict[str, str]:
    """Keep checkout, Rust toolchain and cargo registry paths out of WASM."""
    prefixes = {str(Path.home())}
    try:
        prefixes.add(str(Path.home().resolve()))
    except OSError:
        pass
    try:
        sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True, timeout=20).strip())
        prefixes.add(str(sysroot.parents[2]))
    except (OSError, subprocess.SubprocessError, IndexError):
        pass
    encoded = env.get("CARGO_ENCODED_RUSTFLAGS")
    flags = env.get("RUSTFLAGS", "").split() if encoded is None else encoded.split("\x1f") if encoded else []
    flags.extend(f"--remap-path-prefix={prefix}=/build/home" for prefix in sorted(prefixes) if prefix)
    flags.append(f"--remap-path-prefix={source}=/build/source")
    return {**env, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags)}


def parse_assets(source: Path) -> dict[str, tuple[str, str]]:
    studio = source / "src" / "bikecraft" / "studio.py"
    tree = ast.parse(studio.read_text(encoding="utf-8"), filename=str(studio))
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(
            isinstance(target, ast.Name) and target.id == "ASSETS" for target in node.targets
        ):
            assets = ast.literal_eval(node.value)
            if not isinstance(assets, dict) or "/" not in assets:
                break
            for url, item in assets.items():
                if not (isinstance(url, str) and isinstance(item, tuple) and len(item) == 2
                        and all(isinstance(part, str) for part in item)):
                    raise BuildError(f"Unexpected ASSETS entry: {url!r}")
                relative = Path(item[0])
                if relative.is_absolute() or ".." in relative.parts:
                    raise BuildError(f"Unsafe asset path: {item[0]!r}")
            return assets
    raise BuildError("Could not read ASSETS from src/bikecraft/studio.py")


def run_core(binary: Path, catalog: Path, operation: str, payload: dict) -> dict:
    request = {
        "contract_version": 1,
        "operation": operation,
        "payload": payload,
        "request_id": f"bundle-{operation}",
    }
    completed = subprocess.run(
        [str(binary), "--catalog", str(catalog)],
        input=json.dumps(request, separators=(",", ":"), ensure_ascii=True) + "\n",
        capture_output=True, text=True, check=False, timeout=30,
    )
    if completed.returncode:
        raise BuildError(f"Native core failed for {operation}: {completed.stderr.strip() or completed.returncode}")
    lines = [line for line in completed.stdout.splitlines() if line.strip()]
    if len(lines) != 1:
        raise BuildError(f"Native core returned {len(lines)} lines for {operation}")
    try:
        envelope = json.loads(lines[0])
    except ValueError as exc:
        raise BuildError(f"Native core returned invalid JSON for {operation}") from exc
    if envelope.get("ok") is not True or not isinstance(envelope.get("result"), dict):
        raise BuildError(f"Native core rejected {operation}: {envelope.get('errors')}")
    if envelope.get("contract_version") != 1:
        raise BuildError("Native core contract version mismatch")
    return envelope


def _defined(value) -> bool:
    return value is not None and value != "" and (not isinstance(value, str) or value.strip() != "")


def load_privacy_config(source: Path, path: str | None = None) -> tuple[dict, dict]:
    config_path = Path(path).resolve() if path else source / "src/bikecraft/studio_assets/privacy-config.json"
    try:
        config = json.loads(config_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise BuildError(f"Privacy configuration unreadable: {config_path}") from error
    if not isinstance(config, dict) or config.get("format") != "bikecraft-privacy-config-v1":
        raise BuildError("Privacy configuration has the wrong format")
    policy = config.get("policy")
    controller = config.get("controller")
    hosting = config.get("hosting")
    if not all(isinstance(part, dict) for part in (policy, controller, hosting)):
        raise BuildError("Privacy configuration must contain policy, controller and hosting objects")
    status = policy.get("status")
    if status not in ("draft", "final"):
        raise BuildError("Privacy policy.status must be draft or final")
    for field in ("logs_enabled", "dpa"):
        if hosting.get(field) is not None and not isinstance(hosting[field], bool):
            raise BuildError(f"Privacy hosting.{field} must be true, false or null")
    missing = [label for path_name, label in PRIVACY_REQUIRED if not _defined(_at(config, path_name))]
    if _defined(hosting.get("logs_enabled")) and hosting.get("logs_enabled") is True:
        if not _defined(hosting.get("logs_fields")):
            missing.append("campi dei log")
        if not _defined(hosting.get("logs_retention")):
            missing.append("conservazione dei log")
    if status == "final" and missing:
        raise BuildError(
            "Privacy configuration is marked final but is missing: " + ", ".join(missing)
        )
    meta = {
        "page": "privacy.html",
        "config": "privacy-config.json",
        "policy_status": status,
        "complete": status == "final" and not missing,
        "missing_fields": len(missing),
    }
    return config, meta


def _at(value, path_name):
    current = value
    for key in path_name.split("."):
        if not isinstance(current, dict):
            return None
        current = current.get(key)
    return current


def make_bootstrap(source: Path, core_binary: Path) -> tuple[dict, dict, dict]:
    catalog_path = source / "src" / "bikecraft" / "data" / "catalog.json"
    catalog_bytes = catalog_path.read_bytes()
    catalog = json.loads(catalog_bytes)
    if not isinstance(catalog.get("tubes"), list):
        raise BuildError("catalog.json has no tubes array")
    presets_envelope = run_core(core_binary, catalog_path, "project.presets", {})
    new_envelope = run_core(core_binary, catalog_path, "project.new", {"preset": "blank", "name": None})
    document = new_envelope["result"].get("document")
    if not isinstance(document, dict) or "geometry" not in document:
        raise BuildError("Native core did not return a blank document")

    catalog_sha256 = sha256_bytes(catalog_bytes)
    host_sha256 = (new_envelope.get("host_adapter") or {}).get("catalog_sha256")
    if host_sha256 != catalog_sha256:
        raise BuildError("Native core read a different catalog identity")
    engine = new_envelope.get("engine") or {}
    generator_versions = new_envelope.get("generator_versions")
    if engine.get("id") != "rust-native" or not isinstance(generator_versions, dict):
        raise BuildError("Unexpected native core identity")

    resources_json = json.dumps(
        {"tubes": catalog["tubes"],
         "components": [row for row in catalog["components"]
                        if "drivetrain" in row or row.get("kind") in ("cassette", "crankset")],
         "sources": [row for row in catalog["sources"] if row.get("official") is False]},
        separators=(",", ":"), allow_nan=False,
    )
    tube_source_ids = {tube["source_id"] for tube in catalog["tubes"]}
    bootstrap = {
        "token": STATIC_TOKEN,
        "shared_archive_enabled": False,
        "tubes": catalog["tubes"],
        "bent_stays": catalog.get("bent_stays"),
        "tube_sources": [source for source in catalog["sources"] if source["id"] in tube_source_ids],
        "catalog_references": {
            "components": catalog.get("components", []),
            "sources": catalog["sources"],
        },
        "presets": presets_envelope["result"]["presets"],
        "document": document,
        # Studio recreates this starting project titled in the interface language.
        "starter_preset": "blank",
        "core": {
            "contract_version": new_envelope["contract_version"],
            "engine_version": engine["version"],
            "generator_versions": generator_versions,
        },
        "core_resources_json": resources_json,
        "core_resources_sha256": sha256_bytes(resources_json.encode()),
        "catalog_sha256": catalog_sha256,
        "edition": EDITION,
        "capabilities": dict(CAPABILITIES),
    }
    core_meta = {
        "contract_version": new_envelope["contract_version"],
        "engine_id": engine["id"],
        "engine_version": engine["version"],
        "generator_versions": generator_versions,
        "catalog_sha256": catalog_sha256,
        "core_binary_sha256": sha256_file(core_binary),
    }
    return bootstrap, core_meta, catalog


def headers_file(runtime_path: str) -> str:
    lines = [
        "# BikeCraft online: response headers for every file of the bundle.",
        "# Read by Cloudflare static hosting and by serve-static.mjs.",
        "/*",
    ]
    lines += [f"  {name}: {value}" for name, value in RESPONSE_HEADERS]
    lines += ["", f"/{runtime_path}/*", "  ! Cache-Control", f"  Cache-Control: {RUNTIME_CACHE}"]
    return "\n".join(lines) + "\n"


def version_runtime(bundle: Path, files: list[str]) -> str:
    """Give the module graph one content address while keeping relative imports."""
    digest = hashlib.sha256()
    for name in sorted(files):
        digest.update(f"{name}\0{sha256_file(bundle / name)}\n".encode())
    prefix = f"_studio/{digest.hexdigest()}"
    for name in files:
        target = bundle / prefix / name
        target.parent.mkdir(parents=True, exist_ok=True)
        (bundle / name).rename(target)
    return prefix


def build_id(temp: Path, commit: str, *unstamped: str) -> str:
    """Identity of this build's inputs: the same sources give the same id."""
    digest = hashlib.sha256(commit.encode())
    for path in sorted(temp.rglob("*")):
        if path.is_file():
            digest.update(f"\0{path.relative_to(temp).as_posix()}\0{sha256_file(path)}".encode())
    for text in unstamped:
        digest.update(b"\0" + sha256_bytes(text.encode()).encode())
    return digest.hexdigest()[:20]


def rewrite_index(source_index: str, build: str, runtime_path: str) -> str:
    replacements = [
        (
            '<link rel="stylesheet" href="/studio.css">',
            f'<link rel="stylesheet" href="{runtime_path}/studio.css">\n'
            f'  <link rel="stylesheet" href="{runtime_path}/static-demo.css">',
        ),
        ('href="./direct-edit.css"', f'href="{runtime_path}/direct-edit.css"'),
        (
            '<script src="/studio.js" type="module"></script>',
            f'<script src="{runtime_path}/static-demo-adapter.js"></script>\n'
            f'  <script src="{runtime_path}/studio.js" type="module"></script>',
        ),
        ('href="/miter-cnc-example.json"', 'href="miter-cnc-example.json"'),
        ('href="/miter-cnc-drill-example.json"', 'href="miter-cnc-drill-example.json"'),
        ("<title>BikeCraft Studio</title>", "<title>BikeCraft Studio Online · Progettazione bici 2D</title>"),
        # Same attributes studio.js sets from the bootstrap capabilities: set
        # here too so controls of missing capabilities never flash at load.
        ('<html lang="it">', '<html lang="it"' + "".join(
            f' data-host-{key.replace("_", "-")}="unavailable"'
            for key, available in CAPABILITIES.items() if not available) + ">"),
    ]
    result = source_index
    for old, new in replacements:
        count = result.count(old)
        if count != 1:
            raise BuildError(f"index.html replacement expected once, found {count}: {old[:60]!r}")
        result = result.replace(old, new)
    result = result.replace(
        '<meta name="viewport" content="width=device-width, initial-scale=1">',
        '<meta name="viewport" content="width=device-width, initial-scale=1">\n'
        f'  <meta name="bikecraft-edition" content="{EDITION}">\n'
        f'  <meta name="bikecraft-build" content="{build}">\n'
        '  <meta name="description" content="Progetta il telaio in 2D nel browser con BikeCraft Studio. '
        'Importa quote, modifica la geometria e salva il progetto in JSON.">\n'
        '  <link rel="icon" type="image/svg+xml" href="favicon.svg">',
        1,
    )
    if result.index("static-demo-adapter.js") > result.index("studio.js"):
        raise BuildError("Static adapter must load before studio.js")
    tools_marker = '<div class="topbar-tools">'
    if result.count(tools_marker) != 1:
        raise BuildError("index.html must contain exactly one topbar-tools block")
    tools_end = '    </div>\n  </header>'
    if result.count(tools_end) != 1:
        raise BuildError("index.html must contain exactly one topbar-tools closing block")
    result = result.replace(
        tools_end,
        '      <a class="static-demo-privacy-link" href="privacy.html" data-l10n="online.privacy">Privacy e dati locali</a>\n'
        + tools_end,
        1,
    )
    if result.count("static-demo-privacy-link") != 1:
        raise BuildError("Generated index.html must contain exactly one privacy link")
    return result


def worker_relative(source: bytes) -> bytes:
    text = source.decode("utf-8")
    absolute = text.count('"/wasm/')
    if absolute != 2:
        raise BuildError(f"core-worker.js: expected 2 absolute /wasm/ imports, found {absolute}")
    text = text.replace('import("/wasm/bikecraft_wasm.js")', 'import("./wasm/bikecraft_wasm.js")')
    text = text.replace('const path = "/wasm/bikecraft_sheet_pdf.js";', 'const path = "./wasm/bikecraft_sheet_pdf.js";')
    if '"/wasm/' in text:
        raise BuildError("core-worker.js still has absolute /wasm/ imports")
    return text.encode("utf-8")


def readme(commit: str, build: str) -> str:
    return f"""BikeCraft online - edizione statica di Studio (bundle {BUNDLE_FORMAT})

Commit di origine: {commit}
Build: {build}

L'edizione online esegue Studio nel browser da una cartella di file statici.
L'edizione self-hosted include il servizio Python, MCP e la generazione 3D/CAD.

Il bootstrap e' in static-demo-config.json; wizard, archivio locale,
importazioni e studi girano nel browser con il motore WebAssembly. Nessuna
richiesta /api/ raggiunge la rete.

Avvio locale
------------
  node serve-static.mjs
  Apri http://127.0.0.1:8769/

Serve Node.js 18 o successivo. Il server incluso imposta application/wasm e
text/javascript e applica gli header di _headers (CSP con worker-src 'self').

Pubblicazione
-------------
Pubblica questa cartella cosi' com'e' alla radice del sito. Su Cloudflare
(Workers static assets o Pages) _headers viene letto dall'host. Il bundle deve
stare alla radice (index.html, studio.js e wasm/ allo stesso livello).
version.json identifica la build pubblicata.

Incluso
-------
- Modifica della geometria, anteprima SVG, viste laterale/dall'alto/cockpit.
- Wizard bici e procedura guidata classica.
- Apri/Salva progetto JSON, archivio locale del browser, copia cifrata locale.
- Importazione CSV (preset di mappatura) e .bcad.
- Studi tandem, long john, longtail e motore/batteria: calcolo 2D, file dello
  studio salvato e riaperto. Studio beam: apertura e verifica del documento.
- Export disegno SVG/PDF/DXF e immagini prodotti dal browser.
- Guida utente in sei lingue (guide.html) e pagina Privacy.

Non incluso (controlli assenti, non pulsanti che falliscono)
-----------------------------------------------------------
- Generazione 3D, file SolidCraft/STEP, FreeCAD, anteprima CAD, anche dagli
  studi.
- Archivi condivisi o pubblici: richiedono un servizio relay. L'archivio
  locale del browser funziona.
- Server MCP.

Dati e privacy
--------------
Apri privacy.html per l'informativa provvisoria e l'inventario reale di
localStorage/sessionStorage. Non ci sono tracker, analytics, cookie di
profilazione, fingerprinting o geo-IP; le richieste di rete sono solo GET di
file statici. L'archivio progetti usa localStorage di questo browser e non
viene inviato nulla. Salva i JSON che vuoi conservare. Il bundle non contiene
segreti, token di servizio o percorsi locali. Titolare e hosting sono in
privacy-config.json e restano "Da definire" finche' non vengono compilati.
manifest.json elenca commit, versioni degli strumenti e SHA-256 di ogni file.
"""


def manifest_for(out: Path, source: Path, commit: str, core_meta: dict, assets: dict,
                 wasm_bindgen: str, worker_source: bytes, privacy_meta: dict,
                 build: str, created_at: str, runtime_path: str, runtime_files: list[str]) -> dict:
    files = []
    for path in sorted(out.rglob("*")):
        if not path.is_file() or path.name == "manifest.json":
            continue
        relative = path.relative_to(out).as_posix()
        files.append({"path": relative, "bytes": path.stat().st_size, "sha256": sha256_file(path)})
    compiled = [
        item for item in files
        if item["path"].removeprefix(f"{runtime_path}/") in COMPILED
    ]
    worker_path = f"{runtime_path}/core-worker.js"
    return {
        "format": BUNDLE_FORMAT,
        "version": core_meta["engine_version"],
        "edition": EDITION,
        "build_id": build,
        "runtime_path": runtime_path,
        "created_at": created_at,
        "capabilities": dict(CAPABILITIES),
        "source": {
            "repository": "BikeCraft",
            "commit": commit,
            "tracked_worktree_clean": bool(git(source, "status", "--porcelain", "--untracked-files=no") == ""),
        },
        "builder": {
            "command": "python3 scripts/build_static_bundle.py --build-core --build-wasm",
            "python": sys.version.split()[0],
            "node": run_version(["node", "--version"]),
            "rustc": run_version(["rustc", "--version"]),
            "cargo": run_version(["cargo", "--version"]),
            "wasm_bindgen": wasm_bindgen,
        },
        "engine": {**core_meta, "runtime_engine_id": "rust-wasm"},
        "privacy": privacy_meta,
        "guide": GUIDE_META,
        "compiled_assets": [
            {**item, "source_commit": commit, "wasm_bindgen": wasm_bindgen,
             "producer": "cargo build --release --locked --target wasm32-unknown-unknown -p bikecraft-wasm -p bikecraft-sheet-pdf-wasm"}
            for item in compiled
        ],
        "transforms": [{
            "path": worker_path,
            "source_sha256": sha256_bytes(worker_source),
            "output_sha256": sha256_file(out / worker_path),
            "description": "absolute /wasm/ imports made relative to the bundle folder",
        }],
        "assets": {
            url: {"path": f"{runtime_path}/{item[0]}" if item[0] in runtime_files else item[0], "media": item[1]}
            for url, item in sorted(assets.items())
        },
        "files": files,
        "totals": {"files": len(files), "bytes": sum(item["bytes"] for item in files)},
        "headers": {"path": "_headers", "values": dict(RESPONSE_HEADERS), "runtime_cache": RUNTIME_CACHE},
        "limits": {
            "host_api": False,
            "runtime_python": False,
            "mcp": False,
            "generation_3d": False,
            "relay_archives": False,
            "bcad_csv_import": True,
            "study_documents": True,
            "project_archive": "localStorage",
            "archive_max_bytes": 4_000_000,
            "archive_max_entries": 24,
        },
    }


def scan_bundle(out: Path) -> None:
    for path in out.rglob("*"):
        if not path.is_file():
            continue
        data = path.read_bytes()
        for needle in FORBIDDEN:
            if needle.encode() in data:
                raise BuildError(
                    f"{path.relative_to(out)} contains a forbidden local path marker. "
                    "Rebuild the WASM with --build-wasm so the pinned remap flags apply."
                )
        if path.name == "static-demo-adapter.js" and b"/api/" not in data:
            raise BuildError("static-demo-adapter.js does not expose the API adapter")


def build(args: argparse.Namespace) -> Path:
    source = Path(args.source).resolve()
    if not (source / "src" / "bikecraft" / "studio.py").is_file():
        raise BuildError(f"Not a BikeCraft checkout: {source}")
    commit = git(source, "rev-parse", "HEAD")
    if args.expect_commit and not args.allow_commit and commit != args.expect_commit:
        raise BuildError(f"Checkout is {commit}, expected {args.expect_commit}. Use --allow-commit to override.")

    if args.build_core:
        print("Building native core CLI...")
        subprocess.run(["cargo", "build", "--release", "--locked", "-p", "bikecraft-core-cli"],
                       cwd=source, check=True)
    if args.build_wasm:
        print("Building WebAssembly assets...")
        env = dict(os.environ)
        if args.wasm_bindgen:
            env["BIKECRAFT_WASM_BINDGEN"] = args.wasm_bindgen
        subprocess.run([sys.executable, "scripts/build_wasm.py"], cwd=source,
                       env=rust_remap_env(source, env), check=True)

    core_binary = Path(args.core_binary).resolve() if args.core_binary else source / "target" / "release" / "bikecraft-core-cli"
    if not core_binary.is_file():
        raise BuildError(f"Native core CLI missing: {core_binary}. Run with --build-core.")
    wasm_dir = source / "src" / "bikecraft" / "studio_assets" / "wasm"
    for name in COMPILED:
        if not (wasm_dir / Path(name).name).is_file():
            raise BuildError(f"WASM asset missing: {name}. Run with --build-wasm.")

    assets = parse_assets(source)
    bootstrap, core_meta, _catalog = make_bootstrap(source, core_binary)
    _privacy_config, privacy_meta = load_privacy_config(source, args.privacy_config)

    out = Path(args.out).resolve() if args.out else source / "dist" / "bikecraft-static"
    if out == source or out == Path("/") or out == Path.home():
        raise BuildError("Refusing to build over the checkout, root or home directory")
    if out.exists() and any(out.iterdir()) and not (out / "manifest.json").is_file() and not args.overwrite:
        raise BuildError(f"Output directory is not empty and is not a previous bundle: {out}. Use --overwrite.")

    temp = out.parent / f".{out.name}.tmp-{os.getpid()}"
    if temp.exists():
        shutil.rmtree(temp)
    temp.mkdir(parents=True)
    try:
        asset_dir = source / "src" / "bikecraft" / "studio_assets"
        worker_source = (asset_dir / "core-worker.js").read_bytes()
        for url, (relative, _media) in sorted(assets.items()):
            if url == "/":
                continue
            data = (asset_dir / relative).read_bytes()
            if relative == "core-worker.js":
                data = worker_relative(data)
            target = temp / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        for name in ("LICENSE-MIT", "LICENSE-APACHE", "NOTICE"):
            shutil.copyfile(source / name, temp / name)
        for name in ("THIRD-PARTY-NOTICES.txt", "licenses.md", "selfhost-sources.tsv"):
            shutil.copyfile(source / "docs/deploy" / name, temp / name)
        shutil.copyfile(source / "src/bikecraft/data/licenses/DejaVuSans.txt", temp / "DejaVuSans.txt")
        shutil.copyfile(source / "static_demo" / "adapter.js", temp / "static-demo-adapter.js")
        for name in HOST_MODULES:
            shutil.copyfile(source / "static_demo" / name, temp / name)
        shutil.copyfile(source / "static_demo" / "demo.css", temp / "static-demo.css")
        runtime_files = [name for name, _ in assets.values()
                         if name.endswith((".js", ".css", ".wasm")) and name not in PAGE_ASSETS]
        runtime_files += ["static-demo-adapter.js", "static-demo.css", *HOST_MODULES]
        runtime_path = version_runtime(temp, runtime_files)
        shutil.copyfile(source / "scripts" / "static_host.mjs", temp / "serve-static.mjs")
        shutil.copyfile(source / "static_demo" / "404.html", temp / "404.html")
        if args.privacy_config:
            shutil.copyfile(Path(args.privacy_config).resolve(), temp / "privacy-config.json")
        (temp / "_headers").write_text(headers_file(runtime_path), encoding="utf-8")
        # Everything above is the build's input. Stamp its identity into the
        # files a deployed page reads, so a mixed deploy is detectable.
        source_index = (asset_dir / "index.html").read_text(encoding="utf-8")
        build = build_id(temp, commit, source_index,
                         json.dumps(bootstrap, sort_keys=True, ensure_ascii=False, allow_nan=False))
        created_at = datetime.now(timezone.utc).isoformat(timespec="seconds").replace("+00:00", "Z")
        (temp / "index.html").write_text(rewrite_index(source_index, build, runtime_path), encoding="utf-8")
        (temp / "static-demo-config.json").write_text(
            json.dumps({"format": CONFIG_FORMAT, "edition": EDITION, "build_id": build,
                        "bootstrap": bootstrap},
                       separators=(",", ":"), ensure_ascii=False, allow_nan=False),
            encoding="utf-8",
        )
        (temp / "version.json").write_text(json.dumps({
            "format": VERSION_FORMAT,
            "version": core_meta["engine_version"],
            "edition": EDITION,
            "build_id": build,
            "commit": commit,
            "created_at": created_at,
            "engine": {key: core_meta[key] for key in ("contract_version", "engine_version", "generator_versions")},
            "catalog_sha256": core_meta["catalog_sha256"],
            "capabilities": dict(CAPABILITIES),
        }, indent=2, ensure_ascii=False, allow_nan=False) + "\n", encoding="utf-8")
        (temp / "README.txt").write_text(readme(commit, build), encoding="utf-8")
        wasm_bindgen = "unavailable"
        candidate = args.wasm_bindgen or os.environ.get("BIKECRAFT_WASM_BINDGEN")
        candidate_path = Path(candidate).expanduser() if candidate else source / "build" / "tools" / "bin" / "wasm-bindgen"
        if candidate_path.is_file():
            wasm_bindgen = run_version([str(candidate_path), "--version"]).removeprefix("wasm-bindgen ")
        elif shutil.which("wasm-bindgen"):
            wasm_bindgen = run_version(["wasm-bindgen", "--version"]).removeprefix("wasm-bindgen ")
        manifest = manifest_for(temp, source, commit, core_meta, assets, wasm_bindgen, worker_source,
                                privacy_meta, build, created_at, runtime_path, runtime_files)
        (temp / "manifest.json").write_text(
            json.dumps(manifest, indent=2, ensure_ascii=False, allow_nan=False) + "\n",
            encoding="utf-8",
        )
        scan_bundle(temp)
        if out.exists():
            shutil.rmtree(out)
        temp.rename(out)
    except Exception:
        shutil.rmtree(temp, ignore_errors=True)
        raise

    manifest = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
    print(f"Bundle: {out}")
    print(f"Files: {manifest['totals']['files']} ({manifest['totals']['bytes']} bytes)")
    print(f"Commit: {commit}")
    print(f"Build: {manifest['build_id']}")
    print(f"Serve: node serve-static.mjs --root {out} --port 8769")
    print("Open: http://127.0.0.1:8769/")
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description="Build BikeCraft online, the static edition of Studio")
    parser.add_argument("--source", default=Path(__file__).resolve().parents[1])
    parser.add_argument("--out", default=None)
    parser.add_argument("--core-binary", default=None)
    parser.add_argument("--expect-commit", default=None,
                        help="Optional exact commit to verify before building")
    parser.add_argument("--allow-commit", action="store_true")
    parser.add_argument("--build-core", action="store_true")
    parser.add_argument("--build-wasm", action="store_true")
    parser.add_argument("--wasm-bindgen", default=None)
    parser.add_argument("--privacy-config", default=None, help="Optional privacy-config.json for the bundle")
    parser.add_argument("--overwrite", action="store_true")
    args = parser.parse_args()
    try:
        build(args)
    except (BuildError, subprocess.CalledProcessError, OSError) as error:
        print(f"ERROR: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
