"""Loopback-only studio for editing BikeCraft documents and exporting CAD."""
import asyncio
from contextlib import contextmanager
import base64
import hashlib
from html import escape
import json
import logging
import os
import re
import shutil
import subprocess
import tempfile
import secrets
import threading
import time
from datetime import timezone
from email.utils import formatdate, parsedate_to_datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from importlib.resources import files
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

from pydantic import ValidationError

from .core_contract import validate_json
from .catalog import core_resources, load_catalog
from .assembly import AssemblyDocument, effective_frame, load_project, resolve_assembly
from .drawing import draw_assembly, draw_frame
from .geometry import solve
from .projects import geometry_controls
from .bcad import import_bcad, MAX_BYTES as MAX_BCAD_BYTES
from .presets import CSVImportPreset, CSVInputError, import_with_preset
from .diagnostics import PublicInputError, log_failure, redact
from .solidcraft import BuildValidationError, build_assembly, build_frame, output_root
# Legacy import compatibility; production requests below use native_runtime.
from .project_edits import apply_project_changes, WHEEL_DRIVEN_FIELDS
from . import native_runtime, wheel_integrity
from .build_jobs import build_body_names, BuildJobs, JobConflict, JobNotFound, SourceUnavailable, retention_days
from .project_archive import ArchiveNotFound, ArchiveUnavailable, ProjectArchive


ASSETS = {
    "/guide.html": ("guide.html", "text/html; charset=utf-8"),
    "/guide-en.html": ("guide-en.html", "text/html; charset=utf-8"),
    "/guide-de.html": ("guide-de.html", "text/html; charset=utf-8"),
    "/guide-es.html": ("guide-es.html", "text/html; charset=utf-8"),
    "/guide-fr.html": ("guide-fr.html", "text/html; charset=utf-8"),
    "/guide-pt.html": ("guide-pt.html", "text/html; charset=utf-8"),
    "/guide.css": ("guide.css", "text/css; charset=utf-8"),
    "/guide.js": ("guide.js", "text/javascript; charset=utf-8"),
    "/guide-figures/workspace.webp": ("guide-figures/workspace.webp", "image/webp"),
    "/guide-figures/dimensions.webp": ("guide-figures/dimensions.webp", "image/webp"),
    "/guide-figures/tube.webp": ("guide-figures/tube.webp", "image/webp"),
    "/guide-figures/node.webp": ("guide-figures/node.webp", "image/webp"),
    "/guide-figures/bend.webp": ("guide-figures/bend.webp", "image/webp"),
    "/guide-figures/results.webp": ("guide-figures/results.webp", "image/webp"),
    "/privacy.html": ("privacy.html", "text/html; charset=utf-8"),
    "/privacy.css": ("privacy.css", "text/css; charset=utf-8"),
    "/privacy.js": ("privacy.js", "text/javascript; charset=utf-8"),
    "/privacy-config.json": ("privacy-config.json", "application/json"),
    "/favicon.svg": ("favicon.svg", "image/svg+xml"),
    # Panel definitions and six-language catalog fragments shared by both editions.
    "/panels/catalogs.js": ("panels/catalogs.js", "text/javascript; charset=utf-8"),
    "/panels/accessories.js": ("panels/accessories.js", "text/javascript; charset=utf-8"),
    "/panels/loads.js": ("panels/loads.js", "text/javascript; charset=utf-8"),
    "/panels/rider.js": ("panels/rider.js", "text/javascript; charset=utf-8"),
    "/panels/project.js": ("panels/project.js", "text/javascript; charset=utf-8"),
    "/panels/equipment-messages.js": ("panels/equipment-messages.js", "text/javascript; charset=utf-8"),
    "/panels/wheels.js": ("panels/wheels.js", "text/javascript; charset=utf-8"),
    "/panels/brakes.js": ("panels/brakes.js", "text/javascript; charset=utf-8"),
    "/panels/drivetrain.js": ("panels/drivetrain.js", "text/javascript; charset=utf-8"),
    "/panels/saddle.js": ("panels/saddle.js", "text/javascript; charset=utf-8"),
    "/panels/seatpost.js": ("panels/seatpost.js", "text/javascript; charset=utf-8"),
    "/panels/fork.js": ("panels/fork.js", "text/javascript; charset=utf-8"),
    "/panels/headset.js": ("panels/headset.js", "text/javascript; charset=utf-8"),
    "/panels/stem.js": ("panels/stem.js", "text/javascript; charset=utf-8"),
    "/panels/mounted-messages.js": ("panels/mounted-messages.js", "text/javascript; charset=utf-8"),
    "/panels/mounted-geometry.js": ("panels/mounted-geometry.js", "text/javascript; charset=utf-8"),
    "/panels/index.js": ("panels/index.js", "text/javascript; charset=utf-8"),
    "/panels/diagram.js": ("panels/diagram.js", "text/javascript; charset=utf-8"),
    "/panels/topology.js": ("panels/topology.js", "text/javascript; charset=utf-8"),
    "/panels/tubes.js": ("panels/tubes.js", "text/javascript; charset=utf-8"),
    "/panels/seat-stays.js": ("panels/seat-stays.js", "text/javascript; charset=utf-8"),
    "/panels/chain-stays.js": ("panels/chain-stays.js", "text/javascript; charset=utf-8"),
    "/panels/catalog-stay.js": ("panels/catalog-stay.js", "text/javascript; charset=utf-8"),
    "/panels/stay-section.js": ("panels/stay-section.js", "text/javascript; charset=utf-8"),
    "/panels/stay-deformation.js": ("panels/stay-deformation.js", "text/javascript; charset=utf-8"),
    "/tube-sections.js": ("tube-sections.js", "text/javascript; charset=utf-8"),
    "/panels/frame-messages.js": ("panels/frame-messages.js", "text/javascript; charset=utf-8"),
    "/panels/primary.js": ("panels/primary.js", "text/javascript; charset=utf-8"),
    "/panels/handlebar.js": ("panels/handlebar.js", "text/javascript; charset=utf-8"),
    "/solidcraft-web.js": ("solidcraft-web.js", "text/javascript; charset=utf-8"),
    "/i18n.js": ("i18n.js", "text/javascript; charset=utf-8"),
    "/frame-evidence.js": ("frame-evidence.js", "text/javascript; charset=utf-8"),
    "/messages.js": ("messages.js", "text/javascript; charset=utf-8"),
    "/messages-de.js": ("messages-de.js", "text/javascript; charset=utf-8"),
    "/messages-es.js": ("messages-es.js", "text/javascript; charset=utf-8"),
    "/messages-fr.js": ("messages-fr.js", "text/javascript; charset=utf-8"),
    "/messages-pt.js": ("messages-pt.js", "text/javascript; charset=utf-8"),
    "/mass-support.js": ("mass-support.js", "text/javascript; charset=utf-8"),
    "/project-wizard.js": ("project-wizard.js", "text/javascript; charset=utf-8"),
    "/bike-wizard.js": ("bike-wizard.js", "text/javascript; charset=utf-8"),
    "/use-variant.js": ("use-variant.js", "text/javascript; charset=utf-8"),
    "/front-cargo.js": ("front-cargo.js", "text/javascript; charset=utf-8"),
    "/longtail-wizard.js": ("longtail-wizard.js", "text/javascript; charset=utf-8"),
    "/station-launch.js": ("station-launch.js", "text/javascript; charset=utf-8"),
    "/rider-anthropometry.js": ("rider-anthropometry.js", "text/javascript; charset=utf-8"),
    "/rider-profile.js": ("rider-profile.js", "text/javascript; charset=utf-8"),
    "/seat-sleeve.js": ("seat-sleeve.js", "text/javascript; charset=utf-8"),
    "/rider.js": ("rider.js", "text/javascript; charset=utf-8"),
    "/fit.js": ("fit.js", "text/javascript; charset=utf-8"),
    "/miter-cnc.js": ("miter-cnc.js", "text/javascript; charset=utf-8"),
    "/miter-cnc-example.json": ("miter-cnc-example.json", "application/json"),
    "/miter-cnc-drill-example.json": ("miter-cnc-drill-example.json", "application/json"),
    "/component-catalog.js": ("component-catalog.js", "text/javascript; charset=utf-8"),
    "/component-library.js": ("component-library.js", "text/javascript; charset=utf-8"),
    "/rack.js": ("rack.js", "text/javascript; charset=utf-8"),
    "/drivetrain-grid.js": ("drivetrain-grid.js", "text/javascript; charset=utf-8"),
    "/drivetrain-lab.js": ("drivetrain-lab.js", "text/javascript; charset=utf-8"),
    "/drivetrain-lab-messages.js": ("drivetrain-lab-messages.js", "text/javascript; charset=utf-8"),
    "/drivetrain-wizard.js": ("drivetrain-wizard.js", "text/javascript; charset=utf-8"),
    "/drivetrain-grid-model.js": ("drivetrain-grid-model.js", "text/javascript; charset=utf-8"),
    "/cargo.js": ("cargo.js", "text/javascript; charset=utf-8"),
    "/cables.js": ("cables.js", "text/javascript; charset=utf-8"),
    "/cable-steering.js": ("cable-steering.js", "text/javascript; charset=utf-8"),
    "/pump.js": ("pump.js", "text/javascript; charset=utf-8"),
    "/fenders.js": ("fenders.js", "text/javascript; charset=utf-8"),
    "/accessories.js": ("accessories.js", "text/javascript; charset=utf-8"),
    "/boss-access.js": ("boss-access.js", "text/javascript; charset=utf-8"),
    "/uci.js": ("uci.js", "text/javascript; charset=utf-8"),
    "/lean.js": ("lean.js", "text/javascript; charset=utf-8"),
    "/power-unit.js": ("power-unit.js", "text/javascript; charset=utf-8"),
    "/tandem.js": ("tandem.js", "text/javascript; charset=utf-8"),
    "/beam-study.js": ("beam-study.js", "text/javascript; charset=utf-8"),
    "/bakfiets.js": ("bakfiets.js", "text/javascript; charset=utf-8"),
    "/steering.js": ("steering.js", "text/javascript; charset=utf-8"),
    "/fork-travel.js": ("fork-travel.js", "text/javascript; charset=utf-8"),
    "/workshop.js": ("workshop.js", "text/javascript; charset=utf-8"),
    "/pedal-fit.js": ("pedal-fit.js", "text/javascript; charset=utf-8"),
    "/palettes.js": ("palettes.js", "text/javascript; charset=utf-8"),
    "/front-derailleur.js": ("front-derailleur.js", "text/javascript; charset=utf-8"),
    "/rear-derailleur.js": ("rear-derailleur.js", "text/javascript; charset=utf-8"),
    "/drive-sizing.js": ("drive-sizing.js", "text/javascript; charset=utf-8"),
    "/brakes.js": ("brakes.js", "text/javascript; charset=utf-8"),
    "/rear-triangle.js": ("rear-triangle.js", "text/javascript; charset=utf-8"),
    "/frame-appearance.js": ("frame-appearance.js", "text/javascript; charset=utf-8"),
    "/preferences.js": ("preferences.js", "text/javascript; charset=utf-8"),
    "/project-archive.js": ("project-archive.js", "text/javascript; charset=utf-8"),
    "/fabrication.js": ("fabrication.js", "text/javascript; charset=utf-8"),
    "/project-templates.js": ("project-templates.js", "text/javascript; charset=utf-8"),
    "/frame-topology.js": ("frame-topology.js", "text/javascript; charset=utf-8"),
    "/step-through.js": ("step-through.js", "text/javascript; charset=utf-8"),
    "/topology-presets.js": ("topology-presets.js", "text/javascript; charset=utf-8"),
    "/special-frames.js": ("special-frames.js", "text/javascript; charset=utf-8"),
    "/topology-preset-ui.js": ("topology-preset-ui.js", "text/javascript; charset=utf-8"),
    "/longtail.js": ("longtail.js", "text/javascript; charset=utf-8"),
    "/longtail-preset.js": ("longtail-preset.js", "text/javascript; charset=utf-8"),
    "/frame-connectivity.js": ("frame-connectivity.js", "text/javascript; charset=utf-8"),
    "/": ("index.html", "text/html; charset=utf-8"),
    "/component-inspector.js": ("component-inspector.js", "text/javascript; charset=utf-8"),
    "/drawing-handles.js": ("drawing-handles.js", "text/javascript; charset=utf-8"),
    "/drawing-overlays.js": ("drawing-overlays.js", "text/javascript; charset=utf-8"),
    "/drawing-tubes.js": ("drawing-tubes.js", "text/javascript; charset=utf-8"),
    "/tube-bend.js": ("tube-bend.js", "text/javascript; charset=utf-8"),
    "/compact-part-card.js": ("compact-part-card.js", "text/javascript; charset=utf-8"),
    "/side-dimensions.js": ("side-dimensions.js", "text/javascript; charset=utf-8"),
    "/tube-inspector.js": ("tube-inspector.js", "text/javascript; charset=utf-8"),
    "/tube-catalog-picker.js": ("tube-catalog-picker.js", "text/javascript; charset=utf-8"),
    "/direct-edit-messages.js": ("direct-edit-messages.js", "text/javascript; charset=utf-8"),
    "/direct-edit.css": ("direct-edit.css", "text/css; charset=utf-8"),
    "/studio.css": ("studio.css", "text/css; charset=utf-8"),
    "/studio.js": ("studio.js", "text/javascript; charset=utf-8"),
    "/cad-preview.js": ("cad-preview.js", "text/javascript; charset=utf-8"),
    "/cad-section.js": ("cad-section.js", "text/javascript; charset=utf-8"),
    "/core-client.js": ("core-client.js", "text/javascript; charset=utf-8"),
    "/construction-export.js": ("construction-export.js", "text/javascript; charset=utf-8"),
    "/drawing-comparison.js": ("drawing-comparison.js", "text/javascript; charset=utf-8"),
    "/orientation.js": ("orientation.js", "text/javascript; charset=utf-8"),
    "/standard-dimensions.js": ("standard-dimensions.js", "text/javascript; charset=utf-8"),
    "/tube-shades.js": ("tube-shades.js", "text/javascript; charset=utf-8"),
    "/drawing-parts.js": ("drawing-parts.js", "text/javascript; charset=utf-8"),
    "/detached-drawing.js": ("detached-drawing.js", "text/javascript; charset=utf-8"),
    "/drawing-view.js": ("drawing-view.js", "text/javascript; charset=utf-8"),
    "/component-export.js": ("component-export.js", "text/javascript; charset=utf-8"),
    "/drawing-export.js": ("drawing-export.js", "text/javascript; charset=utf-8"),
    "/drawing-sheet.js": ("drawing-sheet.js", "text/javascript; charset=utf-8"),
    "/decimal-input.js": ("decimal-input.js", "text/javascript; charset=utf-8"),
    "/geometry-limits.js": ("geometry-limits.js", "text/javascript; charset=utf-8"),
    "/project-recovery.js": ("project-recovery.js", "text/javascript; charset=utf-8"),
    "/annotations.js": ("annotations.js", "text/javascript; charset=utf-8"),
    "/core-worker.js": ("core-worker.js", "text/javascript; charset=utf-8"),
    "/wasm/bikecraft_sheet_pdf.js": ("wasm/bikecraft_sheet_pdf.js", "text/javascript; charset=utf-8"),
    "/wasm/bikecraft_sheet_pdf_bg.wasm": ("wasm/bikecraft_sheet_pdf_bg.wasm", "application/wasm"),
    "/wasm/bikecraft_wasm.js": ("wasm/bikecraft_wasm.js", "text/javascript; charset=utf-8"),
    "/wasm/bikecraft_wasm_bg.wasm": ("wasm/bikecraft_wasm_bg.wasm", "application/wasm"),
}


def _versioned_studio_assets():
    """Keep one immutable module graph, including its WASM dependencies."""
    directory = files("bikecraft").joinpath("studio_assets")
    assets = {}
    fingerprint = hashlib.sha256()
    for path, (name, media) in sorted(ASSETS.items()):
        if not name.endswith((".js", ".css", ".wasm")):
            continue
        try:
            data = directory.joinpath(name).read_bytes()
            if name.startswith("wasm/"):
                wheel_integrity.verify(f"studio_assets/{name}", data=data)
        except (OSError, wheel_integrity.WheelIntegrityError):
            # Leave a missing or damaged optional build retryable.
            continue
        if name == "core-client.js":
            data = data.replace(b'"/core-worker.js"', b'new URL("./core-worker.js", import.meta.url)')
        elif name == "core-worker.js":
            data = data.replace(b'"/wasm/', b'"./wasm/')
        digest = hashlib.sha256(data).hexdigest()
        fingerprint.update(f"{path}\0{digest}\n".encode("ascii"))
        assets[path] = (data, media, f'"{digest}"')
    return f"/_studio/{fingerprint.hexdigest()}", assets


def _studio_entry(data, prefix):
    prefix = prefix.encode("ascii")
    for attr, url in ((b"href", b"/studio.css"), (b"href", b"./direct-edit.css"), (b"src", b"/studio.js")):
        data = data.replace(attr + b'="' + url + b'"', attr + b'="' + prefix + b"/" + url.lstrip(b"./") + b'"')
    return data


def reference_preview(document, view="side"):
    """Frozen Python path for regression comparison, never a production fallback."""
    resolved = resolve_assembly(document) if isinstance(document, AssemblyDocument) else None
    spec = effective_frame(document) if resolved else document.geometry
    geometry = resolved["geometry"] if resolved else solve(spec)
    suspension = resolved and (resolved.get("front_end") or {}).get("suspension")
    control_spec = effective_frame(document, posed=False) if suspension else spec
    controls = geometry_controls(
        document.frame.model_copy(update={"geometry": control_spec}) if resolved else document,
        document.drivetrain.crank_length_mm if resolved and document.drivetrain else None)
    if resolved and resolved.get("front_end"):
        center = resolved["front_end"]["datums"]["handlebar_center"]
        from .frontend import hand_polar
        length, angle = hand_polar(resolved["front_end"]["datums"]["hand_left"])
        controls.update(handlebar_x=center[0], handlebar_z=center[2], bb_to_hands=length, bb_to_hands_angle=angle)
        if resolved.get("seating"):
            from .frontend import handlebar_distances
            saddle = resolved["seating"]["datums"]["extended_saddle_reference"]
            bb_distance, saddle_distance = handlebar_distances(center, saddle)
            controls.update(bb_to_handlebar=bb_distance, saddle_to_handlebar=saddle_distance)
    import math
    from ._reference_geometry import ground_scene
    setup = None
    if resolved and resolved.get("seating"):
        datums = resolved["seating"]["datums"]
        setup = {key:datums[key] for key in ("extended_saddle_reference","extended_clamp","seat_axis_origin","seat_axis")}
    local_front = geometry["points"]["front_axle"][0]
    local_geometry, local_assembly = geometry, resolved
    geometry, resolved = ground_scene(geometry, resolved)
    drawing_geometry = local_geometry if view in ("top", "seat_plan") else geometry
    drawing_assembly = local_assembly if view in ("top", "seat_plan") else resolved
    m = geometry["ground_metrics"]
    a = geometry["points"]["top_head_joint"]
    b = geometry["tubes"]["top_tube"]["start"] if spec.has_top_tube else geometry["points"]["top_seat_joint"]
    grounded = {"head_angle":m["effective_head_angle_deg"],"seat_angle":m["effective_seat_angle_deg"],
                "reach":m["reach_mm"],"stack":m["stack_mm"],"bb_drop":m["bb_drop_mm"],"bb_height":m["bb_height_mm"],
                "front_center":m["front_center_ground_mm"],"rear_horizontal":m["rear_center_ground_mm"],
                "effective_top_tube":m["reach_mm"]+m["stack_mm"]/math.tan(math.radians(m["effective_seat_angle_deg"])),
                "top_tube_angle":math.degrees(math.atan2(a[2]-b[2],a[0]-b[0]))}
    if resolved and resolved.get("front_end"):
        datums = resolved["front_end"]["datums"]
        grounded.update(handlebar_x=datums["handlebar_center"][0], handlebar_z=datums["handlebar_center"][2],
                        bb_to_hands_angle=hand_polar(datums["hand_left"])[1])
    if resolved and "pedal_axle_height_mm" in resolved["ground"]:
        grounded["pedal_axle_height"] = resolved["ground"]["pedal_axle_height_mm"]
    if setup:
        for prefix, key in (("saddle","extended_saddle_reference"), ("clamp","extended_clamp")):
            x, _, z = resolved["seating"]["datums"][key]
            grounded.update({prefix+"_x":x,prefix+"_z":z})
    from .annotations import preview_datums
    return {
        **({"seating_setup_datums":setup} if setup else {}),
        "drawing": {"datums":preview_datums(geometry, resolved),"annotations":[]} if view == "side" else None,
        "document": document.model_dump(mode="json"),
        "controls": controls,
        "ground_controls": grounded, "ground_points":geometry["points"],
        "constraints": (document.frame if resolved else document).constraints.model_dump(mode="json"),
        "effective_geometry": spec.model_dump(mode="json"),
        "svg": draw_assembly(document, view, resolved=drawing_assembly) if resolved else draw_frame(spec, view, geometry=drawing_geometry),
        "ground": resolved["ground"] if resolved else None,
        "front_end": resolved.get("front_end") if resolved else None,
        "front_hub_fit": resolved.get("front_hub_fit") if resolved else "not_evaluated",
        "seating": resolved.get("seating") if resolved else None,
        "drivetrain": resolved.get("drivetrain") if resolved else None,
        "brakes": resolved.get("brakes") if resolved else None,
        "accessories": resolved.get("accessories") if resolved else None,
        "fenders": resolved.get("fenders") if resolved else None,
        "pump": resolved.get("pump") if resolved else None,
        "rack": resolved.get("rack") if resolved else None,
        "cables": resolved.get("cables") if resolved else None,
        "cargo": resolved.get("cargo") if resolved else None,
        "tubing": geometry.get("tubing"),
        "rear_triangle": geometry.get("rear_triangle"),
        **{key: geometry[key] for key in ("seat_sleeve", "seat_sleeve_lower") if key in geometry},
        "mass_properties": resolved.get("mass_properties") if resolved else None,
        "metrics": {
            **geometry["ground_metrics"],
            **({"front_center_frame_mm": local_front} if suspension else {}),
            "wheelbase": m["wheelbase_mm"],
            "pitch": geometry["ground_pitch_deg"],
            "seat_id": None if "seat_tube" in geometry.get("tubing", {}) else spec.seat_od - 2 * spec.seat_wall,
        },
    }


def preview(document, view="side"):
    payload = document.model_dump(mode="json") if hasattr(document, "model_dump") else document
    return native_runtime.preview(payload, view)


# The mesh is a transient visualization, never a verified CAD artifact.
MAX_MESH_BYTES = 32 * 1024 * 1024
MESH_TIMEOUT_SECONDS = 30
# Direct FreeCAD and STEP exports are downloads, not jobs. Studio keeps the
# newest DIRECT_EXPORT_KEEP per directory and ages the rest like finished jobs.
DIRECT_EXPORT_KEEP = 50
DIRECT_EXPORT_PREFIXES = ('freecad-', 'step-ocp-')


class MeshUnavailable(Exception):
    pass


def export_preview_mesh(native):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable:
        raise MeshUnavailable('SolidCraft unavailable')
    try:
        with tempfile.TemporaryDirectory(prefix='bikecraft-preview-') as directory:
            output = Path(directory) / 'preview.obj'
            subprocess.run([executable, 'run', '--in', str(native), '--out', str(output), '--quiet'],
                           stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                           timeout=MESH_TIMEOUT_SECONDS, check=True)
            with output.open('rb') as stream:
                data = stream.read(MAX_MESH_BYTES + 1)
            if not data or len(data) > MAX_MESH_BYTES:
                raise MeshUnavailable('Mesh empty or too large')
            # Materials are intentionally not served or fetched by the browser.
            return b''.join(line for line in data.splitlines(keepends=True)
                            if not line.lstrip().startswith(b'mtllib '))
    except (OSError, subprocess.SubprocessError) as exc:
        raise MeshUnavailable('Mesh export failed') from exc


_ARCHIVE_ROUTES = {
    "/api/archive/save": ("save", {"document", "note"}, {"document"}),
    "/api/archive/list": ("list", {"query", "limit", "before"}, set()),
    "/api/archive/get": ("get", {"revision"}, {"revision"}),
}

_DRIVETRAIN_LAB_ROUTES = {
    "/api/drivetrain-lab/analyze": "drivetrain.lab.analyze",
    "/api/drivetrain-lab/export": "drivetrain.lab.export",
    "/api/drivetrain-lab/save": "project.drivetrain_lab.save",
}

_OPERATIONS = {
    **{route: ("drivetrain_lab", "Drivetrain lab") for route in _DRIVETRAIN_LAB_ROUTES},
    "/api/project": ("project_load", "Open project"),
    "/api/new": ("project_new", "Create project"),
    "/api/project-wizard": ("project_wizard", "Project wizard"),
    "/api/preview": ("project_preview", "Project preview"),
    "/api/front-end": ("front_end", "Front-end setup"),
    "/api/special-frame": ("special_frame", "Apply special frame"),
    "/api/special-frame-catalog": ("special_catalog", "Load special frame catalog"),
    "/api/import-csv": ("csv_import", "CSV import"),
    "/api/import-bcad": ("bcad_import", ".bcad import"),
    "/api/archive/save": ("archive_save", "Save archive revision"),
    "/api/archive/list": ("archive_list", "List archive revisions"),
    "/api/archive/get": ("archive_get", "Open archive revision"),
    "/api/shared-archive/search": ("shared_search", "Search shared archive"),
    "/api/shared-archive/fetch": ("shared_fetch", "Open shared revision"),
    "/api/public-archive/search": ("public_search", "Search public archive"),
    "/api/public-archive/fetch": ("public_fetch", "Open public project"),
    "/api/public-archive/publish": ("public_publish", "Publish public project"),
    "/api/public-archive/unpublish": ("public_unpublish", "Remove public project"),
    "/api/tandem-document": ("tandem_document", "Tandem study"),
    "/api/bakfiets-document": ("cargo_document", "Cargo study"),
    "/api/power-unit-document": ("power_document", "Motor and battery study"),
    "/api/beam-document": ("beam_document", "Beam study"),
    "/api/beam-build": ("beam_build", "Build beam study"),
    "/api/build": ("cad_build", "CAD generation"),
    "/api/build/start": ("cad_start", "Start CAD job"),
    "/api/build/status": ("cad_status", "Read CAD job status"),
    "/api/build/cancel": ("cad_cancel", "Cancel CAD job"),
    "/api/build/retry": ("cad_retry", "Retry CAD job"),
    "/api/freecad-build": ("freecad_export", "FreeCAD export"),
    "/api/step-build": ("step_export", "STEP export"),
}
_GET_OPERATIONS = {"/api/project", "/api/build/status"}
_LOGGER = logging.getLogger(__name__)


class ArtifactRejected(Exception):
    """Generated output failed Studio’s integrity checks."""


@contextmanager
def _local_slot(lock):
    admitted = lock.acquire(blocking=False)
    try:
        yield admitted
    finally:
        if admitted:
            lock.release()


def packaged_egui():
    assets = Path(__file__).with_name("_egui_studio")
    return assets if assets.is_dir() else None


def make_server(document, port, shared_archive_relay=None, pilot_assets=None, *, access=None,
                starter_preset=None, egui_assets=None):
    # `starter_preset` marks `document` as the app-generated starting project of
    # a fresh launch: Studio recreates it titled in the interface language. A
    # project opened from a file keeps its name.
    if shared_archive_relay is not None:
        from .share_relay_client import _url
        _url(shared_archive_relay, resource=False)
    from .multiuser_http import MultiUserAccess
    multi = access if isinstance(access, MultiUserAccess) else None
    if multi:
        if shared_archive_relay is not None:
            raise ValueError('Named account sharing is required in multi-user mode.')
        document = native_runtime.run('project.new', {})['document']
        starter_preset = 'blank'
    if access is None:
        from .multiuser import MultiUserStore
        if MultiUserStore().path.exists():
            raise ValueError('Use multi-user Studio or a separate data folder.')
    token = None if multi else secrets.token_urlsafe(24)
    if multi:
        from .cad_queue import CadQueue
        queue = CadQueue(multi.store.root / '.cad.lock')
        account_cad = {}
        account_cad_lock = threading.Lock()
    artifacts = {}
    jobs = None if multi else BuildJobs()
    job_downloads = {}
    download_lock = threading.Lock()
    build_lock = threading.Lock()
    mesh_lock = threading.Lock()
    freecad_lock = threading.Lock()
    step_lock = threading.Lock()
    catalog = load_catalog()
    tube_source_ids = {tube["source_id"] for tube in catalog["tubes"]}
    tube_sources = [source for source in catalog["sources"] if source["id"] in tube_source_ids]
    resources_json = json.dumps(core_resources(catalog), separators=(",", ":"), allow_nan=False)
    resource_metadata = {
        "core": {"contract_version": native_runtime.CONTRACT_VERSION,
                 "engine_version": native_runtime.ENGINE_VERSION,
                 "generator_versions": native_runtime.GENERATOR_VERSIONS},
        "core_resources_json": resources_json,
        "core_resources_sha256": hashlib.sha256(resources_json.encode()).hexdigest(),
        "catalog_sha256": hashlib.sha256(files("bikecraft").joinpath("data/catalog.json").read_bytes()).hexdigest(),
    }
    asset_prefix, versioned_assets = _versioned_studio_assets()
    egui_files = {}
    egui_headers = {}
    if egui_assets is not None:
        types = {".html": "text/html; charset=utf-8", ".css": "text/css; charset=utf-8",
                 ".js": "text/javascript; charset=utf-8", ".wasm": "application/wasm",
                 ".json": "application/json", ".ttf": "font/ttf"}
        for path in egui_assets.rglob("*"):
            if path.is_file() and path.suffix in types and path.name != "headers.json":
                relative = path.relative_to(egui_assets).as_posix()
                egui_files["/" if relative == "index.html" else "/" + relative] = (path, types[path.suffix])
        header_bytes = (egui_assets / "headers.json").read_bytes()
        wheel_integrity.verify("_egui_studio/headers.json", data=header_bytes)
        egui_headers = json.loads(header_bytes)

    def forget_removed_jobs(jobs, artifacts, job_downloads):
        # Downloads of jobs deleted by the retention period (a job store without
        # retention has no `removed`).
        removed = getattr(jobs, 'removed', None)
        if not removed: return
        with download_lock:
            jobs.removed = set()
            for url in [url for url, target in artifacts.items() if isinstance(target, tuple) and target[0] in removed]:
                del artifacts[url]
            for key in [key for key in job_downloads if key[0] in removed]:
                del job_downloads[key]

    def prune_direct_exports(root, artifacts):
        """Delete expired or surplus direct exports and their download links."""
        if root.is_symlink():  # A linked directory may contain user-managed files.
            return
        cutoff = time.time() - retention_days() * 86400
        try:
            folders = []
            for folder in root.iterdir():
                if not folder.name.startswith(DIRECT_EXPORT_PREFIXES) or folder.is_symlink() or not folder.is_dir():
                    continue
                try: folders.append((folder.stat().st_mtime, folder))
                except OSError: continue
        except OSError:
            return
        removed = set()
        for index, (stamp, folder) in enumerate(sorted(folders, key=lambda item: item[0], reverse=True)):
            if index < DIRECT_EXPORT_KEEP and stamp >= cutoff: continue
            try:
                resolved = folder.resolve()
                shutil.rmtree(folder)
            except OSError:
                continue
            removed.add(resolved)
        if not removed: return
        with download_lock:
            # Other export routes can register downloads during cleanup.
            for url, target in list(artifacts.items()):
                if isinstance(target, dict) and (target.get('freecad') or target.get('step')):
                    if target['resolved'].parent in removed:
                        del artifacts[url]

    def public_job(job, artifacts=artifacts, job_downloads=job_downloads):
        data = {key: job.get(key) for key in ('job_id','status','input_sha256','attempt','error')}
        data['source_job_id'] = job['source']['job_id'] if job.get('source') else None
        data['source'] = job.get('source')
        if job.get('miter_joints'): data['miter_joints'] = job['miter_joints']
        if job.get('study'): data['study'] = job['study']
        if job['status'] == 'complete':
            key=(job['job_id'],job['attempt'],job['manifest_sha256'])
            with download_lock:
                if key not in job_downloads:
                    prefix = f"/download/{(secrets.token_hex(16) if multi else secrets.token_urlsafe(18))}"
                    kinds = ['native','step','manifest','validation','report','mesh']
                    if 'mass_report' in job['result'] and 'bom' in job['result']: kinds += ['mass_report','bom']
                    if 'update_report' in job['result']: kinds += ['update_report']
                    if job.get('source'):
                        source_kinds={'source_native':'frame.solidcraft','source_step':'frame.step',
                                      'source_manifest':'manifest.json','source_report':'validation.json',
                                      'source_mass_report':'mass-report.json','source_bom':'BOM.csv',
                                      'source_update_report':'update-report.json'}
                        kinds += [kind for kind,name in source_kinds.items() if name in job['source_files']]
                    downloads = {kind: f'{prefix}/{kind}' for kind in kinds}
                    for kind, url in downloads.items():
                        artifacts[url] = (job['job_id'],kind,job['attempt'],job['manifest_sha256'])
                    try:
                        names = build_body_names(Path(job['result']['directory'])/'validation.json')
                    except (OSError, ValueError, KeyError, TypeError):
                        names = []
                    bodies = []
                    for index, name in enumerate(names):
                        url = f'{prefix}/body-{index}'
                        artifacts[url] = (job['job_id'], ('body', name), job['attempt'], job['manifest_sha256'])
                        bodies.append({'name':name, 'url':url})
                    job_downloads[key] = (downloads, bodies)
            data['download'], data['body_downloads'] = job_downloads[key]
            data['body_count'] = job['result']['body_count']
            # status() already checked the manifest hash. Runtime compatibility
            # is rechecked when an update is actually requested.
            try:
                manifest=json.loads((Path(job['result']['directory'])/'manifest.json').read_text())
                data['update_eligible'] = not job.get('study') and type(manifest.get('cad_identity_version')) is int and manifest['cad_identity_version'] == 1
            except (OSError, ValueError):
                data['update_eligible'] = False
            if 'update_summary' in job['result']: data['update_summary'] = job['result']['update_summary']
        return data

    class Handler(BaseHTTPRequestHandler):
        def cad_root(self):
            if multi:
                return multi.store.root / 'accounts' / str(self.account.id)
            return output_root()

        def cad_state(self):
            if not multi:
                return jobs, artifacts, job_downloads
            with account_cad_lock:
                owner = self.account.id
                if owner not in account_cad:
                    account_cad[owner] = (BuildJobs(self.cad_root() / 'jobs', queue=queue, owner=owner), {}, {})
                return account_cad[owner]

        def cad_slot(self, lock):
            return queue.slot(self.account.id) if multi else _local_slot(lock)

        def handle_one_request(self):
            self._relay_token = None
            self.account = self.session = None
            try:
                if access is None:
                    return super().handle_one_request()
                from .selfhost_http import read_deadline
                with read_deadline(self.connection, self.server.header_deadline) as timer:
                    # End the header deadline after parse_request, before CAD work.
                    self._header_timer = timer
                    return super().handle_one_request()
            except (BrokenPipeError, ConnectionResetError):
                self.close_connection = True
            except Exception as exc:
                self.close_connection = True
                log_failure(_LOGGER, "Studio HTTP request", exc)

        def parse_request(self):
            try:
                return super().parse_request()
            finally:
                if access is not None:
                    self._header_timer.cancel()

        def read_body(self, size):
            if access is None:
                return self.rfile.read(size)
            from .selfhost_http import read_deadline
            self.connection.settimeout(self.server.body_deadline)
            with read_deadline(self.connection, self.server.body_deadline):
                body = self.rfile.read(size)
            if len(body) != size:
                raise PublicInputError('Richiesta incompleta o scaduta.')
            return body

        def send_data(self, status, data, media, *, filename=None, cache="no-store", validators=(), security=None):
            self.send_response(status)
            if status != 304:
                self.send_header("Content-Type", media)
                self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", cache)
            for key, value in validators:
                self.send_header(key, value)
            if security is not None:
                for key, value in security.items():
                    self.send_header(key, value)
            else:
                self.send_header("X-Content-Type-Options", "nosniff")
                self.send_header("Content-Security-Policy", "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; img-src 'self' blob:; frame-ancestors 'none'; object-src 'none'")
            if filename:
                self.send_header("Content-Disposition", f'attachment; filename="{filename}"')
            self.end_headers()
            if status != 304:
                self.wfile.write(data)

        def send_asset(self, data, media, *, etag=None, modified=None, immutable=False):
            etag = etag or f'"{hashlib.sha256(data).hexdigest()}"'
            validators = [("ETag", etag)]
            if modified is not None:
                validators.append(("Last-Modified", formatdate(modified, usegmt=True)))
            tags = self.headers.get_all("If-None-Match")
            if tags:
                unchanged = any(
                    tag.strip().removeprefix("W/") in ("*", etag)
                    for header in tags for tag in header.split(",")
                )
            else:
                unchanged = False
                since = self.headers.get("If-Modified-Since")
                if since and modified is not None:
                    try:
                        date = parsedate_to_datetime(since)
                        unchanged = date.tzinfo == timezone.utc and modified <= date.timestamp()
                    except (ValueError, OverflowError, OSError):
                        pass  # Ignore invalid HTTP dates.
            cache = "private, max-age=31536000, immutable" if immutable else "private, no-cache"
            self.send_data(304 if unchanged else 200, data, media, cache=cache, validators=validators)

        def reply(self, status, data):
            if status >= 400:
                secrets = self.diagnostic_secrets()
                data = {**data, "error": redact(data["error"], secrets)}
                if "errors" in data:
                    data["errors"] = [
                        {key: redact(value, secrets) if isinstance(value, str) else value
                         for key, value in error.items()}
                        for error in data["errors"]
                    ]
            self.send_data(status, json.dumps(data, allow_nan=False).encode(), "application/json; charset=utf-8")

        def diagnostic_secrets(self):
            values = [token, self._relay_token]
            if self._relay_token:
                values.append(self._relay_token.strip())
            if access is not None and not multi:
                values.extend((access.password, access.authorization))
            for header in self.headers.get_all("Authorization", []):
                values.append(header)
                if len(parts := header.split(maxsplit=1)) == 2:
                    values.append(parts[1])
            values.extend(self.headers.get_all("X-BikeCraft-Token", []))
            for header in self.headers.get_all("Cookie", []):
                values.append(header)
                values.extend(item.partition("=")[2].strip().strip('"') for item in header.split(";"))
            return values

        def internal_error(self, operation, exc, *, status=500):
            key, label = operation
            log_failure(_LOGGER, label, exc, secrets=None if multi else self.diagnostic_secrets())
            self.reply(status, {"code": f"studio_{key}_failed",
                             "error": f"{label} failed. Retry the operation. If it still fails, check the local server log."})

        def send_error(self, code, message=None, explain=None):
            # The standard handler interpolates malformed request lines and methods.
            super().send_error(code)

        def valid_host(self):
            if access is not None:
                return self.headers.get("Host") == access.authority
            return self.headers.get("Host") == f"127.0.0.1:{self.server.server_port}"

        def expected_origin(self):
            return access.origin if access is not None else f"http://127.0.0.1:{self.server.server_port}"

        def do_GET(self):
            try:
                if access is not None and not access.authorize(self):
                    return
                self.dispatch_get()
            except (BrokenPipeError, ConnectionResetError):
                self.close_connection = True
            except Exception as exc:
                operation = _OPERATIONS.get(self.path.partition("?")[0])
                if operation is None:
                    log_failure(_LOGGER, "Studio resource download", exc)
                    self.reply(500, {"code": "studio_download_failed",
                                     "error": "Resource download failed. Reload Studio and retry."})
                else:
                    self.internal_error(operation, exc)

        def dispatch_get(self):
            path = urlsplit(self.path).path
            if multi and multi.get(self, path):
                return
            if not self.valid_host():
                self.reply(403, {"error": "Usa l'indirizzo 127.0.0.1 indicato dal comando."})
            elif path in egui_files:
                asset, media = egui_files[path]
                data = asset.read_bytes()
                wheel_integrity.verify("_egui_studio/" + asset.relative_to(egui_assets).as_posix(), data=data)
                if path == "/" and multi:
                    username = escape(self.account.username, quote=True)
                    meta = f'<meta name="bikecraft-account" content="{username}"></head>'
                    data = data.replace(b"</head>", meta.encode(), 1)
                self.send_data(200, data, media, security=egui_headers)
            elif pilot_assets is not None and path in pilot_assets:
                asset, media = pilot_assets[path]
                try:
                    asset = Path(asset)
                    data = asset.read_bytes()
                    if asset.parent == Path(__file__).resolve().parent / "_leptos_pilot":
                        wheel_integrity.verify(f"_leptos_pilot/{asset.name}", data=data)
                except (OSError, wheel_integrity.WheelIntegrityError):
                    self.reply(503, {"error":"Risorsa del prototipo non disponibile. Ricompila e riprova."})
                else:
                    self.send_data(200, data, media)
            elif path.startswith(asset_prefix + "/"):
                original = path.removeprefix(asset_prefix)
                if original in versioned_assets:
                    data, media, etag = versioned_assets[original]
                    self.send_asset(data, media, etag=etag, immutable=True)
                elif original.startswith("/wasm/") and original in ASSETS:
                    self.read_asset(original)
                else:
                    self.reply(404, {"error": "Risorsa dell’editor non disponibile."})
            elif path in ASSETS:
                self.read_asset(path)
            elif self.path == "/api/project":
                try:
                    self.reply(200, {**({"multi_user": True, "account": self.account.username, "admin": self.account.admin}
                                       if multi else {"token": token}), "shared_archive_enabled": shared_archive_relay is not None, "tubes": catalog["tubes"],
                                     "bent_stays": catalog.get("bent_stays"),
                                     "tube_sources": tube_sources,
                                     "catalog_references": {"components": catalog["components"], "sources": catalog["sources"]},
                                     "presets": native_runtime.run("project.presets", {})["presets"],
                                     **({"starter_preset": starter_preset} if starter_preset else {}),
                                     **preview(document), **resource_metadata})
                except native_runtime.NativeCoreUnavailable as exc:
                    log_failure(_LOGGER, "Open project", exc, secrets=None if multi else self.diagnostic_secrets())
                    self.reply(503, {"error": "Motore locale non disponibile. Ripristina il servizio e riprova."})
            elif path == "/api/build/status":
                if not multi and self.headers.get("X-BikeCraft-Token") != token:
                    self.reply(403, {"error": "Sessione locale non valida. Ricarica l'editor."}); return
                try:
                    query = parse_qs(urlsplit(self.path).query)
                    if set(query) != {'id'} or len(query['id']) != 1: raise JobNotFound('Job non trovato.')
                    jobs, artifacts, job_downloads = self.cad_state()
                    self.reply(200, public_job(jobs.status(query['id'][0]), artifacts, job_downloads))
                except JobNotFound:
                    self.reply(404, {"error": "Job non trovato."})
            elif self.path.startswith('/download/'):
                jobs, artifacts, _ = self.cad_state()
                target = artifacts.get(self.path)
                if target is None:
                    self.reply(404, {"error":"Artefatto non disponibile."})
                    return
                try:
                    if isinstance(target, tuple):
                        if isinstance(target[1], tuple):
                            with self.cad_slot(mesh_lock) as admitted:
                                if not admitted:
                                    self.reply(503, {"error":"SolidCraft is busy."})
                                    return
                                filename, data = jobs.body_step(target[0], target[1][1], *target[2:])
                            self.send_data(200, data, "application/step", filename=filename)
                            return
                        if target[1] == 'mesh':
                            with self.cad_slot(mesh_lock) as admitted:
                                if not admitted:
                                    self.reply(503, {"code":"mesh_unavailable", "error":"Anteprima 3D temporaneamente occupata. Riprova."})
                                    return
                                native_target = (target[0], 'native', target[2], target[3])
                                native = jobs.artifact(*native_target)
                                data = export_preview_mesh(native)
                                # Recheck the pinned revision after conversion; stale links never serve a mesh.
                                jobs.artifact(*native_target)
                            try:
                                self.send_data(200, data, "text/plain; charset=utf-8")
                            except (BrokenPipeError, ConnectionResetError):
                                pass  # The viewport can cancel a fetch when its dialog closes.
                            return
                        path = jobs.artifact(*target)
                        data = path.read_bytes()
                    elif target.get('freecad') or target.get('step'):
                        path = target['path']
                        if path.is_symlink() or path.resolve() != target['resolved']:
                            raise JobNotFound('Artefatto non disponibile.')
                        with path.open('rb') as stream:
                            data = stream.read(64 * 1024 * 1024 + 1)
                        if not data or len(data) > 64 * 1024 * 1024 or hashlib.sha256(data).hexdigest() != target['artifact_sha256']:
                            raise JobNotFound('Artefatto non disponibile.')
                    else:
                        path = target['path']; data = path.read_bytes()
                        manifest_bytes=target['manifest'].read_bytes()
                        if (hashlib.sha256(manifest_bytes).hexdigest()!=target['manifest_sha256'] or
                                hashlib.sha256(data).hexdigest()!=target['artifact_sha256'] or
                                ('document' in target and hashlib.sha256(target['document'].read_bytes()).hexdigest()!=target['document_sha256'])):
                            raise JobNotFound('Artefatto non disponibile.')
                    filename = "model-coped.step" if isinstance(target, dict) and target.get("coped") else path.name
                    self.send_data(200, data, "application/octet-stream", filename=filename)
                except JobNotFound:
                    self.reply(404, {"error":"Artefatto non disponibile."})
                except BuildValidationError:
                    self.reply(503, {"error":"SolidCraft could not export the selected body."})
                except MeshUnavailable:
                    self.reply(503, {"code":"mesh_unavailable", "error":"Anteprima 3D non disponibile. Verifica SolidCraft e riprova."})
                except OSError:
                    self.reply(404, {"error":"Artefatto non disponibile."})
            else:
                self.reply(404, {"error": "Risorsa non trovata."})

        def read_asset(self, path):
            name, media = ASSETS[path]
            asset = files("bikecraft").joinpath("studio_assets", name)
            try:
                with asset.open("rb") as stream:
                    data = stream.read()
                    modified = int(os.fstat(stream.fileno()).st_mtime)
                if name.startswith("wasm/"):
                    wheel_integrity.verify(f"studio_assets/{name}", data=data)
            except (OSError, wheel_integrity.WheelIntegrityError):
                self.reply(503, {"error": "Risorsa dell’editor non disponibile."})
                return
            if path == "/":
                # The rendered HTML also depends on the module graph. Its ETag
                # changes even if its file timestamp is preserved on upgrade.
                entry = _studio_entry(data, asset_prefix)
                if multi:
                    entry = entry.replace(b'</head>', b'<meta name="bikecraft-mode" content="multi-user"></head>')
                    self.send_data(200, entry, media)
                else:
                    self.send_asset(entry, media)
            else:
                self.send_asset(data, media, modified=modified)

        def do_POST(self):
            try:
                if access is not None and not access.authorize(self):
                    return
                if multi and multi.post(self):
                    return
                if multi and self.path.startswith(('/api/public-archive/', '/api/shared-archive/')):
                    self.reply(404, {"error": "Resource not found."})
                    return
            except (BrokenPipeError, ConnectionResetError):
                self.close_connection = True
                return
            except Exception as exc:
                self.internal_error(('authorization', 'Studio authorization'), exc)
                return
            if not self.valid_host() or (not multi and self.headers.get("X-BikeCraft-Token") != token):
                self.reply(403, {"error": "Sessione locale non valida. Ricarica l'editor."})
                return
            operation = _OPERATIONS.get(self.path)
            if operation is None or self.path in _GET_OPERATIONS:
                self.reply(404, {"error": "Risorsa non trovata."})
                return
            try:
                try:
                    size = int(self.headers.get("Content-Length", "0"))
                except ValueError:
                    raise PublicInputError("Dimensione del progetto non valida.") from None
                # JSON escaping can expand a valid UTF-8 BCAD by up to 6×.
                limit = (516096 if self.path == "/api/public-archive/publish" else
                         4096 if self.path.startswith(("/api/shared-archive/", "/api/public-archive/")) else
                         6 * MAX_BCAD_BYTES + 4096 if self.path == "/api/import-bcad" else 512_000)
                if not 0 < size <= limit:
                    raise PublicInputError("Dimensione del progetto non valida.")
                body = self.read_body(size)
                try:
                    payload = json.loads(body)
                    validate_json(payload)
                except ValueError:
                    raise PublicInputError("Il progetto deve essere un documento JSON valido.") from None
                if not isinstance(payload, dict) or not isinstance(payload.get("changes", {}), dict):
                    raise PublicInputError("Progetto o modifiche non validi.")
                if self.path.startswith(("/api/shared-archive/", "/api/public-archive/")):
                    if isinstance(payload.get("token"), str):
                        self._relay_token = payload["token"]
                if self.path in {"/api/public-archive/search", "/api/public-archive/fetch", "/api/public-archive/publish", "/api/public-archive/unpublish"}:
                    if shared_archive_relay is None:
                        self.reply(404, {"error": "Archivio pubblico non abilitato."})
                        return
                    if self.headers.get("Origin") != self.expected_origin():
                        self.reply(403, {"error": "Origine non valida."})
                        return
                    from .share_relay_client import list_public_projects, fetch_public_bytes, publish_public_document, unpublish_public_id
                    if self.path.endswith('/search') and set(payload) == {'query'}:
                        result = list_public_projects(shared_archive_relay, payload['query'])
                        self.reply(200, {'snapshots':[{'id':row['url'].rsplit('/',1)[1], 'title':row['title'], 'created_at':row['created_at']} for row in result['snapshots']]})
                    elif self.path.endswith('/fetch') and set(payload) == {'id'}:
                        raw = fetch_public_bytes(shared_archive_relay, payload['id'])
                        self.reply(200, {'documentJson':raw.decode('utf-8')})
                    elif self.path.endswith('/publish') and set(payload) == {'document','token','title','confirmation'}:
                        if payload['confirmation'] != 'PUBLIC':
                            raise PublicInputError('Conferma la pubblicazione esplicita.')
                        result = publish_public_document(shared_archive_relay, payload['document'], payload['token'], payload['title'], True, require_exact=True)
                        self.reply(200, {'published':True, 'url':result['url'], 'sha256':result['sha256']})
                    elif self.path.endswith('/unpublish') and set(payload) == {'id','token'}:
                        unpublish_public_id(shared_archive_relay, payload['id'], payload['token'])
                        self.reply(200, {'unpublished':True})
                    else:
                        raise PublicInputError('Richiesta archivio pubblico non valida.')
                    return
                if self.path in {"/api/shared-archive/search", "/api/shared-archive/fetch"}:
                    if shared_archive_relay is None:
                        self.reply(404, {"error": "Archivio condiviso non abilitato."})
                        return
                    if self.headers.get("Origin") != self.expected_origin():
                        self.reply(403, {"error": "Origine non valida."})
                        return
                    from .share_relay_client import search_shared_archive_with_token, fetch_archive_bytes
                    if self.path.endswith('/search') and set(payload) == {'token','query'}:
                        result = search_shared_archive_with_token(shared_archive_relay, payload['token'], payload['query'])
                        self.reply(200, {'shares':[{'id':row['url'].rsplit('/',1)[1], 'title':row['title'], 'expires_at':row['expires_at']} for row in result['shares']]})
                    elif self.path.endswith('/fetch') and set(payload) == {'token','id'}:
                        envelope = fetch_archive_bytes(shared_archive_relay, payload['id'], payload['token'])
                        self.reply(200, {'envelope':base64.b64encode(envelope).decode('ascii')})
                    else:
                        raise PublicInputError('Richiesta archivio condiviso non valida.')
                    return
                if self.path in _ARCHIVE_ROUTES:
                    method, allowed, required = _ARCHIVE_ROUTES[self.path]
                    if payload.keys() - allowed or required - payload.keys():
                        raise PublicInputError('Richiesta archivio non valida.')
                    self.reply(200, getattr(ProjectArchive(), method)(**payload))
                    return
                if self.path in _DRIVETRAIN_LAB_ROUTES:
                    self.reply(200, native_runtime.run(_DRIVETRAIN_LAB_ROUTES[self.path], payload))
                    return
                if self.path == "/api/power-unit-document":
                    from .power_unit_document import apply_battery_preset, apply_housing_preset, create_power_unit_document, load_power_unit_document
                    if set(payload) == {'study'}:
                        source, _ = load_power_unit_document(payload['study'])
                    elif set(payload) == {'study', 'preset'}:
                        source = apply_battery_preset(payload['study'], payload['preset'])
                    elif set(payload) == {'study', 'housing_preset'}:
                        source = apply_housing_preset(payload['study'], payload['housing_preset'])
                    elif (set(payload) >= {'document', 'configuration'} and
                          set(payload) <= {'document', 'configuration', 'battery_preset', 'housing_preset'}):
                        source = create_power_unit_document(payload['document'], payload['configuration'],
                            battery_preset=payload.get('battery_preset'), housing_preset=payload.get('housing_preset'))
                    else:
                        raise PublicInputError('Documento motore e batteria non valido.')
                    self.reply(200, {'study': source.model_dump(mode='json')})
                    return
                if self.path == "/api/beam-document":
                    from .beam_study import load_beam_document
                    if set(payload) != {'study'}:
                        raise PublicInputError('Documento beam non valido.')
                    source, solved = load_beam_document(payload['study'])
                    self.reply(200, {'study':source.model_dump(mode='json'), 'beam':solved})
                    return
                if self.path == "/api/beam-build":
                    from .beam_study import BeamStudyDocument, build_beam
                    if set(payload) != {'study','core'}:
                        raise PublicInputError('Richiesta beam non valida.')
                    if not isinstance(payload['core'], dict) or type(payload['core'].get('contract_version')) is not int or payload['core'] != resource_metadata['core']:
                        self.reply(409, {'code':'core_mismatch','error':'Versione incompatibile. Ricarica l’editor.'})
                        return
                    with self.cad_slot(build_lock) as admitted:
                        if not admitted:
                            self.reply(409, {'error':'È già in corso una generazione SolidCraft.'})
                            return
                        _, artifacts, _ = self.cad_state()
                        options = {'root': self.cad_root() / 'beam'} if multi else {}
                        result = asyncio.run(build_beam(payload['study'], **options))
                        folder=Path(result['directory']); manifest_path=folder/'manifest.json'
                        manifest_bytes=manifest_path.read_bytes(); manifest=json.loads(manifest_bytes)
                        manifest_sha256=hashlib.sha256(manifest_bytes).hexdigest()
                        document_bytes=(folder/'document.json').read_bytes()
                        if (hashlib.sha256(document_bytes).hexdigest() != manifest.get('document_sha256') or
                                json.loads(document_bytes) != BeamStudyDocument.model_validate(payload['study']).model_dump(mode='json')):
                            raise ArtifactRejected('Il documento generato non corrisponde allo studio aperto.')
                        prefix=f"/download/{(secrets.token_hex(16) if multi else secrets.token_urlsafe(18))}"; downloads={}
                        for kind, filename in (('native','frame.solidcraft'),('step','frame.step')):
                            path=Path(result[kind]); entry=manifest['artifacts'].get(filename)
                            data=path.read_bytes()
                            if path.resolve() != (folder/filename).resolve() or not entry or len(data) != entry['bytes'] or hashlib.sha256(data).hexdigest() != entry['sha256']:
                                raise ArtifactRejected('Artefatto non valido nel manifest.')
                            downloads[kind]=f'{prefix}/{kind}'
                            artifacts[downloads[kind]]={'path':path,'artifact_sha256':entry['sha256'],
                                                       'manifest':manifest_path,'manifest_sha256':manifest_sha256,
                                                       'document':folder/'document.json','document_sha256':manifest['document_sha256']}
                        self.reply(200, {'body_count':result['body_count'], 'download':downloads})
                    return
                if self.path == "/api/tandem-document":
                    from .tandem_document import create_tandem_document, load_tandem_document
                    if set(payload) == {'study'}:
                        source, _ = load_tandem_document(payload['study'])
                    elif set(payload) == {'document', 'configuration'}:
                        source = create_tandem_document(payload['document'], payload['configuration'])
                    else:
                        raise PublicInputError('Documento tandem non valido.')
                    self.reply(200, {'study':source.model_dump(mode='json')})
                    return
                if self.path == "/api/bakfiets-document":
                    from .bakfiets_document import create_bakfiets_document, load_bakfiets_document
                    if set(payload) == {'study'}:
                        source, _ = load_bakfiets_document(payload['study'])
                    elif set(payload) in ({'document', 'configuration', 'handlebar_deg'}, {'document', 'configuration', 'handlebar_deg', 'bucket_wall_mm'}):
                        source = create_bakfiets_document(payload['document'], payload['configuration'], payload['handlebar_deg'], payload.get('bucket_wall_mm'))
                    else:
                        raise PublicInputError('Documento cargo non valido.')
                    self.reply(200, {'study':source.model_dump(mode='json')})
                    return
                if self.path in {"/api/build/cancel", "/api/build/retry"}:
                    if set(payload) != {'job_id'}: raise PublicInputError('Richiesta job non valida.')
                    jobs, artifacts, job_downloads = self.cad_state()
                    action = jobs.cancel if self.path.endswith('/cancel') else jobs.retry
                    self.reply(200, public_job(action(payload['job_id']), artifacts, job_downloads))
                    return
                if self.path == "/api/freecad-build":
                    if set(payload) - {'document', 'core', 'format'} or not {'document', 'core'} <= set(payload):
                        raise PublicInputError('La generazione FreeCAD accetta documento, versione del motore e formato facoltativo.')
                    export_format = payload.get('format', 'fcstd')
                    if export_format not in ('fcstd', 'step'):
                        raise PublicInputError('Formato FreeCAD non valido. Scegli fcstd o step.')
                    step = export_format == 'step'
                    if (not isinstance(payload['core'], dict) or type(payload['core'].get('contract_version')) is not int
                            or payload['core'] != resource_metadata['core']):
                        self.reply(409, {'code':'core_mismatch','error':'Versione incompatibile. Ricarica l’editor.'})
                        return
                    document = payload['document']
                    kind = document.get('kind') if isinstance(document, dict) else None
                    if kind == 'bakfiets':
                        profiles = ('nominal-long-john-v1', 'nominal-long-john-bucket-v1')
                    elif kind == 'tandem':
                        profiles = ('nominal-planar-tandem-v1',)
                    elif kind == 'beam':
                        profiles = ('explicit-beam-graph-v1', 'explicit-beam-graph-rear-v1')
                    else:
                        native_runtime.preview(document)
                        profiles = ('frame', 'frame_and_wheels', 'frame_wheels_and_front_end')
                    with self.cad_slot(freecad_lock) as admitted:
                        if not admitted:
                            self.reply(409, {'code':'freecad_busy','error':'È già in corso una generazione FreeCAD.'})
                            return
                        from .freecad_export import build_new_freecad, build_new_freecad_step
                        from .freecad_runtime import FreeCADRuntimeError, FreeCADUnavailableError
                        _, artifacts, _ = self.cad_state()
                        root = self.cad_root() / 'freecad-studio'
                        prune_direct_exports(root, artifacts)
                        try:
                            build = build_new_freecad_step if step else build_new_freecad
                            result = build(document, root)
                        except FreeCADUnavailableError:
                            self.reply(503, {'code':'freecad_unavailable','error':'FreeCAD non disponibile. Controlla installazione e configurazione.'})
                            return
                        except FreeCADRuntimeError as exc:
                            log_failure(_LOGGER, "FreeCAD export", exc, secrets=None if multi else self.diagnostic_secrets())
                            self.reply(503, {'code':'freecad_failed','error':'Generazione FreeCAD non riuscita.'})
                            return
                        path = Path(result['path'])
                        filename, prefix = ('model.step', 'freecad-step-') if step else ('model.FCStd', 'freecad-')
                        if (not path.is_absolute() or path.is_symlink() or path.parent.is_symlink() or path.name != filename
                                or path.parent.parent.resolve() != root.resolve() or path.resolve().parent.parent != root.resolve()
                                or not path.parent.name.startswith(prefix)):
                            raise ArtifactRejected('Percorso FreeCAD non valido.')
                        with path.open('rb') as stream:
                            data = stream.read(64 * 1024 * 1024 + 1)
                        document_bytes = json.dumps(document, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()
                        if (not data or len(data) > 64 * 1024 * 1024 or hashlib.sha256(data).hexdigest() != result['sha256']
                                or hashlib.sha256(document_bytes).hexdigest() != result['document_sha256']
                                or result.get('profile') not in profiles
                                or not isinstance(result.get('freecad_version'), str)
                                or not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+', result['freecad_version'])):
                            raise ArtifactRejected('Artefatto FreeCAD non valido.')
                        url = f"/download/{(secrets.token_hex(16) if multi else secrets.token_urlsafe(18))}/freecad"
                        artifacts[url] = {'freecad':True, 'path':path, 'resolved':path.resolve(), 'artifact_sha256':result['sha256']}
                        self.reply(200, {'download':url, 'sha256':result['sha256'],
                                         'document_sha256':result['document_sha256'], 'profile':result['profile'],
                                         **({'omitted':result['omitted']} if result.get('omitted') else {}),
                                         'freecad_version':result['freecad_version']})
                    return
                if self.path == "/api/step-build":
                    # Direct STEP with the optional OCP backend: no FreeCAD,
                    # SolidCraft or other CAD process, and no fallback to one.
                    cope = payload.get('cope_tube_ends', False)
                    if set(payload) - {'cope_tube_ends'} != {'document', 'core'} or type(cope) is not bool:
                        raise PublicInputError('STEP expects document, core and an optional boolean cope_tube_ends.')
                    if (not isinstance(payload['core'], dict) or type(payload['core'].get('contract_version')) is not int
                            or payload['core'] != resource_metadata['core']):
                        self.reply(409, {'code':'core_mismatch','error':'Versione incompatibile. Ricarica l’editor.'})
                        return
                    from . import step_ocp
                    document = payload['document']
                    if not isinstance(document, dict):
                        raise PublicInputError('Documento non valido.')
                    with self.cad_slot(step_lock) as admitted:
                        if not admitted:
                            self.reply(409, {'code':'step_busy','error':'È già in corso un’esportazione STEP.'})
                            return
                        _, artifacts, _ = self.cad_state()
                        root = self.cad_root() / 'step-studio'
                        prune_direct_exports(root, artifacts)
                        try:
                            result = step_ocp.build_new_step(document, root, cope)
                        except step_ocp.StepBackendUnavailable:
                            self.reply(503, {'code':'step_unavailable', 'install':step_ocp.INSTALL_HINT,
                                             'error':'Backend STEP diretto non installato. Installa con '
                                                     f'{step_ocp.INSTALL_HINT} e riavvia Studio.'})
                            return
                        except step_ocp.UnsupportedStepData as exc:
                            self.reply(422, {'code':'step_unsupported', 'error':str(exc),
                                             **({'reason':exc.reason} if exc.reason else {})})
                            return
                        except step_ocp.StepOcpError as exc:
                            log_failure(_LOGGER, "STEP export", exc, secrets=None if multi else self.diagnostic_secrets())
                            self.reply(500, {'code':'step_failed', 'error':'STEP export failed. Check the local server log and retry.'})
                            return
                        path = Path(result['path'])
                        if (not path.is_absolute() or path.is_symlink() or path.parent.is_symlink() or path.name != 'model.step'
                                or path.parent.parent.resolve() != root.resolve() or path.resolve().parent.parent != root.resolve()
                                or not path.parent.name.startswith('step-ocp-')):
                            raise ArtifactRejected('Percorso STEP non valido.')
                        with path.open('rb') as stream:
                            data = stream.read(64 * 1024 * 1024 + 1)
                        document_bytes = json.dumps(document, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()
                        if (not data or len(data) > 64 * 1024 * 1024 or hashlib.sha256(data).hexdigest() != result['sha256']
                                or hashlib.sha256(document_bytes).hexdigest() != result['document_sha256']
                                or result.get('backend') != 'ocp' or type(result.get('solid_count')) is not int
                                or result['solid_count'] <= 0 or result.get('validated_bodies') != result['solid_count']
                                or result.get('profile') not in step_ocp.SUPPORTED_PLAN_PROFILES):
                            raise ArtifactRejected('Artefatto STEP non valido.')
                        url = f"/download/{(secrets.token_hex(16) if multi else secrets.token_urlsafe(18))}/step-ocp"
                        artifacts[url] = {'step':True, 'coped':cope, 'path':path, 'resolved':path.resolve(), 'artifact_sha256':result['sha256']}
                        self.reply(200, {'download':url, 'sha256':result['sha256'], 'document_sha256':result['document_sha256'],
                                         'profile':result['profile'], 'backend':'ocp', 'ocp_version':result['ocp_version'],
                                         'solid_count':result['solid_count'], 'body_kinds':result['body_kinds'],
                                         **({'omitted':result['omitted']} if result.get('omitted') else {}),
                                         'limitations':result['limitations']})
                    return
                if self.path == "/api/build/start":
                    if set(payload) - {'document','core','idempotency_key','source_job_id','miter_joints','study','export_language'} or not {'document','core'} <= set(payload):
                        raise PublicInputError('La generazione accetta documento, versione del motore e opzioni del job.')
                    if (not isinstance(payload['core'], dict) or type(payload['core'].get('contract_version')) is not int or
                            payload['core'] != resource_metadata['core']):
                        raise PublicInputError('Versione del progetto incompatibile. Ricarica l’editor prima di generare.')
                    native_runtime.preview(payload['document'])
                    options = {key:payload[key] for key in ('miter_joints','study','export_language') if key in payload}
                    jobs, artifacts, job_downloads = self.cad_state()
                    job = jobs.start(payload['document'], payload.get('idempotency_key'),
                                     source_job_id=payload.get('source_job_id'), **options)
                    forget_removed_jobs(jobs, artifacts, job_downloads)
                    self.reply(200, public_job(job, artifacts, job_downloads))
                    return
                if self.path == "/api/project-wizard":
                    if set(payload) - {'action', 'draft', 'answers', 'move', 'version', 'language'} or 'action' not in payload:
                        raise PublicInputError('Richiesta della procedura guidata non valida.')
                    from .project_wizard import wizard_action
                    self.reply(200, wizard_action(payload['action'], draft=payload.get('draft'),
                                                  answers=payload.get('answers'), move=payload.get('move', 'stay'),
                                                  version=payload.get('version', 1), language=payload.get('language')))
                    return
                if self.path == "/api/special-frame-catalog":
                    self.reply(200, native_runtime.run("project.special_frame.catalog", payload))
                    return
                if self.path == "/api/special-frame":
                    active = native_runtime.run("project.special_frame.apply", payload)['document']
                    self.reply(200, preview(active, "side"))
                    return
                if self.path == "/api/new":
                    active = native_runtime.run("project.new", {"preset": payload.get("preset", "blank"),
                                                               "name": payload.get("name"),
                                                               "language": payload.get("language")})["document"]
                    self.reply(200, preview(active, payload.get("view", "side")))
                    return
                if self.path == "/api/front-end":
                    active = native_runtime.run("assembly.front_end", {"document": payload.get("document")})["document"]
                    self.reply(200, preview(active, payload.get("view", "side")))
                    return
                if self.path == "/api/import-bcad":
                    if set(payload) - {"bcad_text", "preset", "view"} or not isinstance(payload.get("preset"), str):
                        raise PublicInputError("Seleziona un preset BikeCraft per importare il file .bcad.")
                    report = import_bcad(payload.get("bcad_text"), payload["preset"])
                    active = report.pop("document")
                    self.reply(200, {**preview(active, payload.get("view", "side")), "import_report": report})
                    return
                if self.path == "/api/import-csv":
                    csv_text = payload.get("csv_text")
                    if not isinstance(csv_text, str):
                        raise PublicInputError("Seleziona un file CSV di testo.")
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
                    raise PublicInputError("Modifiche alle ruote non valide.")
                if self.path == "/api/build":
                    if set(payload) != {"document", "core"}:
                        raise PublicInputError("La generazione accetta solo documento e versione del motore.")
                    core = payload["core"]
                    if (not isinstance(core, dict) or type(core.get("contract_version")) is not int or
                            core != resource_metadata["core"]):
                        raise PublicInputError("Versione del progetto incompatibile. Ricarica l’editor prima di generare.")
                active = native_runtime.run("project.geometry", {
                    "document": payload.get("document"), "changes": payload.get("changes", {}),
                    "wheel_changes": wheel_changes, "mode": payload.get("control_mode"),
                    "values": payload.get("controls"), "constraints": payload.get("constraints"),
                    "front_end_changes": payload.get("front_end_changes", {}),
                    "brake_changes": payload.get("brake_changes", {}),
                })["document"]
                if self.path == "/api/preview":
                    self.reply(200, preview(active, payload.get("view", "side")))
                    return
                with self.cad_slot(build_lock) as admitted:
                    if not admitted:
                        self.reply(409, {"error": "È già in corso una generazione SolidCraft."})
                        return
                    active = load_project(active)
                    _, artifacts, _ = self.cad_state()
                    options = {'root': self.cad_root() / 'solidcraft'} if multi else {}
                    job = (build_assembly(active, **options) if isinstance(active, AssemblyDocument)
                           else build_frame(active.geometry, document=active, **options))
                    result = asyncio.run(job)
                    prefix = f"/download/{(secrets.token_hex(16) if multi else secrets.token_urlsafe(18))}"
                    folder=Path(result['directory']); manifest_path=folder/'manifest.json'
                    manifest_bytes=manifest_path.read_bytes(); manifest=json.loads(manifest_bytes)
                    manifest_sha256=hashlib.sha256(manifest_bytes).hexdigest()
                    downloads={}
                    for kind, filename in (('native','frame.solidcraft'),('step','frame.step'),
                                           ('mass_report','mass-report.json'),('bom','BOM.csv')):
                        if kind not in result: continue
                        path=Path(result[kind])
                        if path.resolve() != (folder/filename).resolve() or filename not in manifest['artifacts']:
                            raise ArtifactRejected('Artefatto non valido nel manifest.')
                        data=path.read_bytes()
                        if hashlib.sha256(data).hexdigest() != manifest['artifacts'][filename]['sha256']:
                            raise ArtifactRejected('Artefatto non valido nel manifest.')
                        downloads[kind]=f"{prefix}/{kind}"
                        artifacts[downloads[kind]]={'path':path,'artifact_sha256':manifest['artifacts'][filename]['sha256'],
                                                   'manifest':manifest_path,'manifest_sha256':manifest_sha256}
                    self.reply(200, {**({"body_count": result["body_count"]} if multi else result), "download": downloads})
            except SourceUnavailable as exc:
                self.reply(409, {"error": str(exc), "code": "source_unavailable"})
            except JobConflict as exc:
                self.reply(409, {"error": str(exc), "code": "job_conflict"})
            except JobNotFound as exc:
                self.reply(404, {"error": str(exc)})
            except native_runtime.NativeCoreUnavailable as exc:
                log_failure(_LOGGER, operation[1], exc, secrets=None if multi else self.diagnostic_secrets())
                self.reply(503, {"error": "Motore locale non disponibile. Ripristina il servizio e riprova."})
            except ArchiveNotFound as exc:
                self.reply(404, {"error": str(exc)})
            except ArchiveUnavailable as exc:
                log_failure(_LOGGER, operation[1], exc, secrets=None if multi else self.diagnostic_secrets())
                self.reply(503, {"error": str(exc)})
            except native_runtime.NativeCoreError as exc:
                self.reply(422, {"error": str(exc), "errors": exc.errors})
            except RecursionError:
                self.reply(422, {"error": "Il documento contiene troppi livelli annidati."})
            except ArtifactRejected as exc:
                self.internal_error(operation, exc, status=422)
            except (PublicInputError, CSVInputError) as exc:
                self.reply(422, {"error": str(exc)})
            except ValidationError:
                self.reply(422, {"code": "studio_invalid_input",
                                 "error": "Check the selected file and input values, then retry."})
            except (BrokenPipeError, ConnectionResetError):
                self.close_connection = True
            except Exception as exc:
                self.internal_error(operation, exc)

        def log_message(self, format, *args):
            pass

    if access is not None:
        from .selfhost_http import BoundedHTTPServer
        if multi:
            class MultiUserServer(BoundedHTTPServer):
                def server_close(self):
                    queue.close()
                    super().server_close()
            try:
                return MultiUserServer((access.listen, port), Handler)
            except OSError:
                queue.close()
                raise
        return BoundedHTTPServer((access.listen, port), Handler)
    return ThreadingHTTPServer(("127.0.0.1", port), Handler)


def serve(document, port=8769, shared_archive_relay=None, starter_preset=None):
    with make_server(document, port, shared_archive_relay, starter_preset=starter_preset,
                     egui_assets=packaged_egui()) as server:
        print(f"BikeCraft · http://127.0.0.1:{server.server_port}", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
