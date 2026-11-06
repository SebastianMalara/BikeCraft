"""Loopback-only studio for editing BikeCraft documents and exporting CAD."""
import asyncio
import json
import secrets
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from importlib.resources import files
from pathlib import Path

from .catalog import load_catalog
from .assembly import AssemblyDocument, WheelPair, effective_frame, load_project, resolve_assembly, add_front_end
from .drawing import draw_assembly, draw_frame
from .geometry import solve
from .projects import create_project, list_project_presets, geometry_controls, apply_geometry_transaction
from .presets import CSVImportPreset, import_with_preset
from .solidcraft import build_assembly, build_frame


WHEEL_DRIVEN_FIELDS = {"front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "rear_tire_width"}


ASSETS = {
    "/": ("index.html", "text/html; charset=utf-8"),
    "/studio.css": ("studio.css", "text/css; charset=utf-8"),
    "/studio.js": ("studio.js", "text/javascript; charset=utf-8"),
}


def apply_project_changes(document, changes, wheel_changes, *, mode=None, values=None, constraints=None, front_end_changes=None):
    front_end_changes = {} if front_end_changes is None else front_end_changes
    if not isinstance(front_end_changes, dict):
        raise ValueError("Modifiche ai componenti anteriori non valide.")
    if not isinstance(document, AssemblyDocument):
        if wheel_changes or front_end_changes:
            raise ValueError("Component edits require an assembly")
        return apply_geometry_transaction(document, changes=changes, mode=mode, values=values, constraints=constraints)
    if WHEEL_DRIVEN_FIELDS.intersection(changes):
        raise ValueError("Edit the mounted wheel to change tire dimensions")
    wheels = document.wheels.model_dump(mode="json")
    for position, edits in wheel_changes.items():
        previous = wheels[position]
        wheel = {**previous, **edits}
        if any(previous[key] != wheel[key] for key in ("tire_bsd_mm", "tire_height_mm", "tire_width_mm")):
            wheel.update(tire_basis="assumed", measurement_reference=None)
        wheels[position] = wheel
    pair = WheelPair.model_validate(wheels)
    effective_before = effective_frame(document)
    effective_after = effective_frame(document.model_copy(update={"wheels": pair}))
    mounted_changes = {key: getattr(effective_after, key) for key in WHEEL_DRIVEN_FIELDS
                       if getattr(effective_after, key) != getattr(effective_before, key)}
    original = document.frame.model_copy(update={"geometry": effective_before})
    updated = apply_geometry_transaction(original, changes={**changes, **mounted_changes},
                                         mode=mode, values=values, constraints=constraints)
    # Mounted wheels own tire dimensions; retain the standalone frame's stored values.
    data = updated.model_dump(mode="json")
    for key in WHEEL_DRIVEN_FIELDS:
        data["geometry"][key] = getattr(document.frame.geometry, key)
        data["evidence"][key] = document.frame.evidence[key].model_dump(mode="json")
    front_end = document.front_end
    if front_end_changes:
        if front_end is None:
            raise ValueError("Aggiungi prima forcella e cockpit.")
        front_end = {**front_end.model_dump(mode="json"), **front_end_changes}
    return AssemblyDocument(frame=data, wheels=pair, front_end=front_end)


def preview(document, view="side"):
    resolved = resolve_assembly(document) if isinstance(document, AssemblyDocument) else None
    spec = effective_frame(document) if resolved else document.geometry
    geometry = resolved["geometry"] if resolved else solve(spec)
    return {
        "document": document.model_dump(mode="json"),
        "controls": geometry_controls(document.frame.model_copy(update={"geometry": spec}) if resolved else document),
        "constraints": (document.frame if resolved else document).constraints.model_dump(mode="json"),
        "effective_geometry": spec.model_dump(mode="json"),
        "svg": draw_assembly(document, view, resolved=resolved) if resolved else draw_frame(spec, view, geometry=geometry),
        "ground": resolved["ground"] if resolved else None,
        "front_end": resolved.get("front_end") if resolved else None,
        "metrics": {
            "wheelbase": geometry["wheelbase_frame_coordinates"],
            "pitch": geometry["ground_pitch_deg"],
            "seat_id": spec.seat_od - 2 * spec.seat_wall,
        },
    }


def make_server(document, port):
    token = secrets.token_urlsafe(24)
    artifacts = {}
    build_lock = threading.Lock()

    class Handler(BaseHTTPRequestHandler):
        def send_data(self, status, data, media, *, filename=None):
            self.send_response(status)
            self.send_header("Content-Type", media)
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header("Content-Security-Policy", "default-src 'self'; frame-ancestors 'none'; object-src 'none'")
            if filename:
                self.send_header("Content-Disposition", f'attachment; filename="{filename}"')
            self.end_headers()
            self.wfile.write(data)

        def reply(self, status, data):
            self.send_data(status, json.dumps(data, allow_nan=False).encode(), "application/json; charset=utf-8")

        def valid_host(self):
            return self.headers.get("Host") == f"127.0.0.1:{self.server.server_port}"

        def do_GET(self):
            if not self.valid_host():
                self.reply(403, {"error": "Usa l'indirizzo 127.0.0.1 indicato dal comando."})
            elif self.path in ASSETS:
                name, media = ASSETS[self.path]
                self.send_data(200, files("bikecraft").joinpath("studio_assets", name).read_bytes(), media)
            elif self.path == "/api/project":
                self.reply(200, {"token": token, "tubes": load_catalog()["tubes"],
                                 "presets": list_project_presets(), **preview(document)})
            elif self.path in artifacts:
                path = artifacts[self.path]
                self.send_data(200, path.read_bytes(), "application/octet-stream", filename=path.name)
            else:
                self.reply(404, {"error": "Risorsa non trovata."})

        def do_POST(self):
            if not self.valid_host() or self.headers.get("X-BikeCraft-Token") != token:
                self.reply(403, {"error": "Sessione locale non valida. Ricarica l'editor."})
                return
            if self.path not in {"/api/preview", "/api/build", "/api/new", "/api/import-csv", "/api/front-end"}:
                self.reply(404, {"error": "Risorsa non trovata."})
                return
            try:
                size = int(self.headers.get("Content-Length", "0"))
                if not 0 < size <= 512_000:
                    raise ValueError("Dimensione del progetto non valida.")
                payload = json.loads(self.rfile.read(size))
                if not isinstance(payload, dict) or not isinstance(payload.get("changes", {}), dict):
                    raise ValueError("Progetto o modifiche non validi.")
                if self.path == "/api/new":
                    active = create_project(payload.get("preset", "blank"), payload.get("name"))
                    self.reply(200, preview(active, payload.get("view", "side")))
                    return
                if self.path == "/api/front-end":
                    active = add_front_end(load_project(payload.get("document")))
                    self.reply(200, preview(active, payload.get("view", "side")))
                    return
                if self.path == "/api/import-csv":
                    csv_text = payload.get("csv_text")
                    if not isinstance(csv_text, str):
                        raise ValueError("Seleziona un file CSV di testo.")
                    preset = CSVImportPreset.model_validate(payload.get("preset"))
                    report = import_with_preset(csv_text, preset, [payload.get("row", 0)])
                    imported = report.pop("results")[0]
                    active = load_project(imported["document"])
                    report.update(row=imported["row"], assumed_fields=imported["assumed_fields"],
                                  imported_fields=sorted(binding.field for binding in preset.columns.values()))
                    self.reply(200, {**preview(active, payload.get("view", "side")), "import_report": report})
                    return
                wheel_changes = payload.get("wheel_changes", {})
                if not isinstance(wheel_changes, dict) or not all(isinstance(edits, dict) for edits in wheel_changes.values()):
                    raise ValueError("Modifiche alle ruote non valide.")
                active = apply_project_changes(
                    load_project(payload.get("document")), payload.get("changes", {}), wheel_changes,
                    mode=payload.get("control_mode"), values=payload.get("controls"),
                    constraints=payload.get("constraints"),
                    front_end_changes=payload.get("front_end_changes"),
                )
                if self.path == "/api/preview":
                    self.reply(200, preview(active, payload.get("view", "side")))
                    return
                if not build_lock.acquire(blocking=False):
                    self.reply(409, {"error": "È già in corso una generazione SolidCraft."})
                    return
                try:
                    job = build_assembly(active) if isinstance(active, AssemblyDocument) else build_frame(active.geometry, document=active)
                    result = asyncio.run(job)
                    prefix = f"/download/{secrets.token_urlsafe(18)}"
                    native, step = Path(result["native"]), Path(result["step"])
                    artifacts[f"{prefix}/native"] = native
                    artifacts[f"{prefix}/step"] = step
                    self.reply(200, {**result, "download": {"native": f"{prefix}/native", "step": f"{prefix}/step"}})
                finally:
                    build_lock.release()
            except (ValueError, KeyError, ArithmeticError, TypeError) as exc:
                self.reply(422, {"error": str(exc)})
            except Exception as exc:
                self.reply(500, {"error": f"SolidCraft: {exc}"})

        def log_message(self, format, *args):
            pass

    preview(document)
    return ThreadingHTTPServer(("127.0.0.1", port), Handler)


def serve(document, port=8769):
    with make_server(document, port) as server:
        print(f"BikeCraft · http://127.0.0.1:{server.server_port}", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
