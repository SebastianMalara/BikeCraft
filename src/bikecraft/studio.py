"""Loopback-only studio for editing BikeCraft documents and exporting CAD."""
import asyncio
import json
import secrets
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from importlib.resources import files
from pathlib import Path

from .catalog import load_catalog
from .drawing import draw_frame
from .geometry import solve
from .models import FrameSpec
from .solidcraft import build_frame
from .specifications import FieldEvidence, from_geometry, load_document


ASSETS = {
    "/": ("index.html", "text/html; charset=utf-8"),
    "/studio.css": ("studio.css", "text/css; charset=utf-8"),
    "/studio.js": ("studio.js", "text/javascript; charset=utf-8"),
}


def apply_changes(document, changes):
    before = document.geometry.model_dump(mode="json")
    updated = FrameSpec.model_validate({**before, **changes})
    after = updated.model_dump(mode="json")
    evidence = dict(document.evidence)
    for field in changes:
        if before[field] != after[field]:
            evidence[field] = FieldEvidence(basis="declared", note="Modifica nell'editor BikeCraft.")
    return from_geometry(updated, origin_format=document.origin_format, evidence=evidence)


def preview(document, view="side"):
    spec = document.geometry
    geometry = solve(spec)
    return {
        "document": document.model_dump(mode="json"),
        "svg": draw_frame(spec, view, geometry=geometry),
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
                self.reply(200, {"token": token, "tubes": load_catalog()["tubes"], **preview(document)})
            elif self.path in artifacts:
                path = artifacts[self.path]
                self.send_data(200, path.read_bytes(), "application/octet-stream", filename=path.name)
            else:
                self.reply(404, {"error": "Risorsa non trovata."})

        def do_POST(self):
            if not self.valid_host() or self.headers.get("X-BikeCraft-Token") != token:
                self.reply(403, {"error": "Sessione locale non valida. Ricarica l'editor."})
                return
            if self.path not in {"/api/preview", "/api/build"}:
                self.reply(404, {"error": "Risorsa non trovata."})
                return
            try:
                size = int(self.headers.get("Content-Length", "0"))
                if not 0 < size <= 512_000:
                    raise ValueError("Dimensione del progetto non valida.")
                payload = json.loads(self.rfile.read(size))
                if not isinstance(payload, dict) or not isinstance(payload.get("changes", {}), dict):
                    raise ValueError("Progetto o modifiche non validi.")
                active = apply_changes(load_document(payload.get("document")), payload.get("changes", {}))
                if self.path == "/api/preview":
                    self.reply(200, preview(active, payload.get("view", "side")))
                    return
                if not build_lock.acquire(blocking=False):
                    self.reply(409, {"error": "È già in corso una generazione SolidCraft."})
                    return
                try:
                    result = asyncio.run(build_frame(active.geometry, document=active))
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
