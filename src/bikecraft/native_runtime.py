"""Version-checked native host adapter. Domain calculations stay in Rust.

Each invocation is bounded and isolated; no shell, code from callers, automatic
build, or silent Python fallback is used. Python remains the reference engine.
"""
import hashlib
import json
import os
from importlib.resources import as_file, files
from pathlib import Path
import subprocess

from . import __version__, wheel_integrity
from .core_contract import validate_json

CONTRACT_VERSION = 1
ENGINE_VERSION = __version__
GENERATOR_VERSIONS = dict.fromkeys(("geometry", "tubes", "wheels", "front_end", "seating", "drivetrain", "brakes", "accessories", "fenders", "pump", "rack", "cables", "cargo", "mass_properties", "component_library"), "rust-0.1.0")
GENERATOR_VERSIONS["seating"] = "rust-0.3.0"
GENERATOR_VERSIONS["geometry"] = "rust-0.4.0"
GENERATOR_VERSIONS["front_end"] = "rust-0.2.0"
GENERATOR_VERSIONS["cargo"] = "rust-0.2.0"
GENERATOR_VERSIONS["brakes"] = "rust-0.2.0"
TIMEOUT_SECONDS = 15
_catalog_hashes = {}


def _catalog_sha256(path):
    """Return the catalog digest, rereading it only when the file is replaced."""
    try:
        identity = wheel_integrity.file_identity(path.stat())
    except OSError:
        identity = None
    cached = _catalog_hashes.get(str(path))
    if identity is not None and cached is not None and cached[0] == identity:
        return cached[1]
    with path.open("rb") as stream:
        identity = wheel_integrity.file_identity(os.fstat(stream.fileno()))
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    _catalog_hashes.clear()
    _catalog_hashes[str(path)] = (identity, digest)
    return digest


class NativeCoreUnavailable(RuntimeError):
    """The installed native host is missing, incompatible or unresponsive."""


class NativeCoreError(ValueError):
    """A valid core response rejects the caller's request."""

    def __init__(self, response):
        self.response = response
        self.errors = response["errors"]
        super().__init__("; ".join(error["message"] for error in self.errors))


def binary_path():
    configured = os.environ.get("BIKECRAFT_CORE_BINARY")
    if configured:
        return Path(configured).expanduser().resolve()
    filename = "bikecraft-core-cli.exe" if os.name == "nt" else "bikecraft-core-cli"
    package = Path(__file__).resolve().parent
    bundled = package / "_native" / filename
    if bundled.is_file() or wheel_integrity.installed_record() is not None:
        return bundled
    return package.parents[1] / "target" / "release" / filename


def _verify(response, request, catalog_sha256):
    if not isinstance(response, dict):
        raise ValueError("Expected a response object")
    if (type(response.get("contract_version")) is not int or
            response["contract_version"] != CONTRACT_VERSION or
            response.get("engine") != {"id": "rust-native", "version": ENGINE_VERSION} or
            response.get("generator_versions") != GENERATOR_VERSIONS or
            response.get("host_adapter", {}).get("catalog_sha256") != catalog_sha256):
        raise ValueError("Native engine, generators or catalog identity mismatch")
    expected_id = request.get("request_id") if isinstance(request, dict) else None
    if not isinstance(expected_id, str):
        expected_id = None
    # JSON numbers may exceed serde_json's range even when Python can encode
    # them. A decoding error cannot recover the ID: the v1 contract uses null.
    first_error = next(iter(response.get("errors") or []), {})
    decoding_error = (response.get("ok") is False and response.get("request_id") is None and
                      isinstance(first_error, dict) and first_error.get("code") == "invalid_request" and
                      first_error.get("path") == "")
    if response.get("request_id") != expected_id and not decoding_error:
        raise ValueError("Native response does not belong to the request")
    errors = response.get("errors")
    if type(response.get("ok")) is not bool or not isinstance(errors, list):
        raise ValueError("Invalid native response status")
    if response["ok"]:
        if errors or response.get("result") is None:
            raise ValueError("Invalid successful native response")
    elif (not errors or "result" in response or
          not all(isinstance(error, dict) and
                  all(isinstance(error.get(key), str) for key in ("code", "path", "message"))
                  for error in errors)):
        raise ValueError("Invalid native error response")
    validate_json(response)


def execute(request):
    """Return the native v1 envelope, including structured domain errors."""
    # Validate JSON representability only; Rust validates the request and domain.
    validate_json(request)
    raw = json.dumps(request, ensure_ascii=True, allow_nan=False, separators=(",", ":")) + "\n"
    binary = binary_path()
    operation = request.get("operation") if isinstance(request, dict) else None
    timeout = {"studio.construction": 30, "studio.morph_gif": 60, "studio.steering_gif": 60, "studio.rider_gif": 60}.get(operation, TIMEOUT_SECONDS) if isinstance(operation, str) else TIMEOUT_SECONDS
    try:
        if not os.environ.get("BIKECRAFT_CORE_BINARY") and binary.parent == wheel_integrity.PACKAGE / "_native":
            wheel_integrity.verify(f"_native/{binary.name}")
        with as_file(files("bikecraft").joinpath("data/catalog.json")) as catalog:
            catalog_sha256 = _catalog_sha256(catalog)
            completed = subprocess.run(
                [str(binary), "--catalog", str(catalog)], input=raw, text=True,
                encoding="utf-8", capture_output=True, check=False,
                timeout=timeout,
            )
    except wheel_integrity.WheelIntegrityError as exc:
        raise NativeCoreUnavailable(
            "Motore locale non corrispondente al pacchetto. Reinstalla la wheel di BikeCraft."
        ) from exc
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise NativeCoreUnavailable(
            "Motore locale non disponibile. Compila bikecraft-core-cli con "
            "cargo build --release --locked -p bikecraft-core-cli oppure configura BIKECRAFT_CORE_BINARY."
        ) from exc
    if completed.returncode:
        raise NativeCoreUnavailable("Il motore locale si è interrotto senza un risultato valido.")
    try:
        response = json.loads(completed.stdout)
        _verify(response, request, catalog_sha256)
    except (ValueError, TypeError, AttributeError, RecursionError) as exc:
        raise NativeCoreUnavailable("Risposta del motore locale incompatibile o non valida.") from exc
    return response


def run(operation, payload):
    response = execute({"contract_version": CONTRACT_VERSION, "operation": operation, "payload": payload})
    if not response["ok"]:
        raise NativeCoreError(response)
    return response["result"]


def _reject_seatless_visual(document):
    geometry = document.get('geometry') if isinstance(document, dict) else None
    topology = geometry.get('topology') if isinstance(geometry, dict) else None
    if isinstance(topology, dict) and topology.get('omit_seat_tube'):
        raise ValueError('Seat-tube-less topology is supported only by frame.connectivity and project.connectivity')


def preview(document, view="side", *, chainline=None, components=None):
    _reject_seatless_visual(document)
    payload = {"document": document, "view": view}
    if chainline is not None:
        payload["chainline"] = chainline
    if components is not None:
        payload["components"] = components
    return run("studio.preview", payload)


def require_sheet_template(template):
    if not isinstance(template, dict) or 'template_version' not in template:
        raise ValueError('Expected a versioned sheet template.')
    return template


def _component_scope(components):
    return {"components": components} if components is not None else {}


def drawing_sheet(document, view="side", *, components=None, **settings):
    _reject_seatless_visual(document)
    return run("studio.sheet", {"document": document, "view": view, "settings": settings,
                                **_component_scope(components)})


def drawing_dxf(document, view="side", *, components=None):
    _reject_seatless_visual(document)
    return run("studio.dxf", {"document": document, "view": view, **_component_scope(components)})


def component_bom(document, components):
    from .solidcraft import mass_bom_csv
    result = run("studio.preview", {"document": document, "bom_components": components})
    return mass_bom_csv(result["mass_properties"])


def drawing_pdf(pages):
    return run("studio.pdf", {"pages":pages})



def drawing_image(document, view="side", format="png", *, width_px=None, dpi=None, settings=None, components=None):
    payload = {"document": document, "view": view, "format": format, **_component_scope(components)}
    for key, value in (("width_px", width_px), ("dpi", dpi), ("settings", settings)):
        if value is not None:
            payload[key] = value
    return run("studio.raster", payload)



def drawing_batch(pages, format="svg"):
    return run("studio.batch", {"pages": pages, "format": format})



def construction_fields():
    return run("studio.construction_fields", {})


def construction_table(documents, fields=None):
    payload = {"documents": documents}
    if fields is not None:
        payload["fields"] = fields
    return run("studio.construction", payload)



def drawing_compare(current, reference=None, anchor="bb", *, language=None):
    payload = {"current": current, "anchor": anchor}
    if reference is not None:
        payload["reference"] = reference
    if language is not None:
        payload["language"] = language
    return run("studio.compare", payload)


def photo_calibration(image_size_px, source_points_px, target_points_mm, *, language=None):
    payload = {
        "image_size_px": list(image_size_px),
        "source_points_px": [list(point) for point in source_points_px],
        "target_points_mm": [list(point) for point in target_points_mm],
    }
    if language is not None:
        payload["language"] = language
    return run("studio.calibrate_photo", payload)



def morph_gif(start, end, *, frame_count=12, alignment="bb", width_px=800,
              delay_ms=120, repeat=True, boomerang=False, language=None):
    morph = {"from": start, "to": end, "frame_count": frame_count, "alignment": alignment}
    if language is not None:
        morph["language"] = language
    return run("studio.morph_gif", {
        "morph": morph,
        "gif": {"width_px": width_px, "delay_ms": delay_ms, "repeat": repeat, "boomerang": boomerang},
    })



def steering_gif(document, from_deg, to_deg, *, analysis="front", frame_count=12,
                 width_px=800, delay_ms=120, repeat=True, boomerang=False):
    return run("studio.steering_gif", {
        "steering": {"document":document,"from_deg":from_deg,"to_deg":to_deg,
                     "frame_count":frame_count,"analysis":analysis},
        "gif": {"width_px":width_px,"delay_ms":delay_ms,"repeat":repeat,"boomerang":boomerang},
    })



def rider_gif(document, *, configuration=None, phase_deg=None, frame_count=36,
              width_px=640, delay_ms=140, repeat=True):
    rider = {"document":document, "frame_count":frame_count}
    if configuration is not None:
        rider["configuration"] = configuration
    if phase_deg is not None:
        rider["phase_deg"] = phase_deg
    return run("studio.rider_gif", {
        "rider":rider, "gif":{"width_px":width_px, "delay_ms":delay_ms, "repeat":repeat},
    })
