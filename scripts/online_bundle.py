"""Shared build metadata, privacy validation and response headers for Online."""
from __future__ import annotations

import hashlib
import json
from pathlib import Path
import subprocess

FORBIDDEN = ("/private/tmp", "/Users/", "/Volumes/", "BIKECRAFT_CORE_BINARY", "BIKECRAFT_WASM_BINDGEN")
RUNTIME_CACHE = "public, max-age=31536000, immutable"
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


def _defined(value) -> bool:
    return value is not None and value != "" and (not isinstance(value, str) or value.strip() != "")


def load_privacy_config(source: Path, path: str | None = None) -> tuple[dict, dict]:
    config_path = Path(path).resolve() if path else source / "deploy/online/assets/privacy-config.json"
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


def build_id(temp: Path, commit: str) -> str:
    """Identity of this build's inputs: the same sources give the same id."""
    digest = hashlib.sha256(commit.encode())
    for path in sorted(temp.rglob("*")):
        if path.is_file():
            digest.update(f"\0{path.relative_to(temp).as_posix()}\0{sha256_file(path)}".encode())
    return digest.hexdigest()[:20]


def scan_bundle(out: Path) -> None:
    for path in out.rglob("*"):
        if not path.is_file():
            continue
        data = path.read_bytes()
        for needle in FORBIDDEN:
            if needle.encode() in data:
                raise BuildError(
                    f"{path.relative_to(out)} contains a forbidden local path marker. "
                    "Rebuild with the path remappings in the Online build script."
                )
