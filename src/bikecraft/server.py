"""Domain-level MCP tools; never exposes arbitrary shell or CAD commands."""
import asyncio
import logging
import tempfile
from typing import Annotated, Any, Literal
from pathlib import Path
from jsonschema import Draft202012Validator
from mcp.server.fastmcp import FastMCP
from mcp.server.fastmcp.exceptions import ToolError, ResourceError
from pydantic import Field, PlainValidator, StrictBool, StrictFloat, TypeAdapter
from .templates import TemplateKind
from .catalog import load_catalog, search, export_sqlite
from .catalog_schema import AssetDatum, Catalog, DimensionFilter
from .assembly import AssemblyDocument
from .importers import import_geometry_csv
from .models import FrameSpec
from .core_contract import MiterCadJoint, MiterCncJoint, MiterStudyJoint
from .presets import CSVImportPreset, CSVInputError, RowIndex, save_preset, list_presets, load_preset, import_with_preset
from .specifications import SpecDocument
from .interfaces import PlacementRequest
from .solidcraft import compile_frame, build_frame, build_assembly, build_power_unit, build_tandem, build_bakfiets, output_root
from .build_jobs import BuildJobs
from .rear_flat_mount_report import RearFlatMountReportInput, rear_flat_mount_interface_report
from .brake_evidence import (
    BoltProjection, CompleteThreadDepth, ForkMountDimension, ISForkAxleDatums, flat_mount_bolt_projection,
    is_fork_axle_datum, is_fork_hole_dimensions, is_fork_lug_thickness, post_mount_complete_thread_depth, post_mount_lateral_datum, zipp_rear_rotor_seat,
    FrontFlatThruSlots, front_flat_thru_slots,
    FrontFlatMountBracketDatums, FrontFlatMountBracketRow, front_flat_mount_bracket,
    RearFlatMountHeightDatums, RearFlatMountRotor, rear_flat_mount_height,
    RearFlatMountThickness, RearFlatMountThicknessDatums, rear_flat_mount_thickness,
    RearFlatMountHubSpacing, RearFlatMountLateralDatums, rear_flat_mount_lateral,
    RearISMountReportInput, rear_is_mount_interface_report,
)
from .project_archive import ProjectArchive
from .frame_graph import frame_to_graph as _frame_to_graph
from .project_connectivity import HostConnectivityKind, query_project_connectivity
from .front_stack import FrontStackMeasurements, check_front_stack
from .project_tasks import AccessoryCorridorCheck, AccessoryFastenerCheck, CageCheck, StemChange, SuppliedStep, TaskContext, YokeImport, run_task
from .reference_mount import (
    AccessoryKind, ReferenceTarget, mount_catalog_reference, mount_supplied_accessory, mount_supplied_yoke,
)
from . import native_runtime
from .annotations import AnnotationList
from .diagnostics import PublicInputError, log_failure

_LOGGER = logging.getLogger(__name__)


class BikeCraftMCP(FastMCP):
    async def call_tool(self, name, arguments):
        try:
            return await super().call_tool(name, arguments)
        except Exception as exc:
            # FastMCP wraps tool and validation exceptions, including their inputs.
            cause = exc.__cause__ if isinstance(exc, ToolError) else exc
            if isinstance(cause, PublicInputError):
                raise ToolError(str(cause)) from None
            if isinstance(cause, native_runtime.NativeCoreError):
                # Core messages can include submitted values. Report the rejection
                # category without forwarding its message, path or attached input.
                if any(error["code"] == "geometry_error" for error in cause.errors):
                    raise ToolError("The geometry could not be resolved. Check the dimensions and component choices.") from None
                raise ToolError("The native core rejected the request. Check the input document and tool parameters.") from None
            if cause is None:
                raise ToolError("Unknown BikeCraft tool. Check the tool list and retry.") from None
            log_failure(_LOGGER, "BikeCraft MCP tool", cause)
            raise ToolError("BikeCraft tool failed. Check the inputs or local server log and retry.") from None

    async def read_resource(self, uri):
        raise ResourceError("BikeCraft exposes tools. Request the tool list.")

    async def get_prompt(self, name, arguments=None):
        raise ValueError("BikeCraft exposes tools. Request the tool list.")


mcp=BikeCraftMCP('BikeCraft',instructions='Bicycle geometry in mm/degrees. Read provenance and limitations. Catalog dimensions are not manufacturing certification. Builds run isolated SolidCraft sessions and preserve existing documents.')

MiterJoints = list[MiterCadJoint]


@mcp.tool()
def project_archive_save(document: dict, note: str | None = None) -> dict:
    """Archive a private local snapshot. Saving the same normalized document is idempotent.

    note is an optional label of up to 120 characters kept with a new revision. Each
    entry also reports changes: the frame dimensions that differ from the previous
    revision with the same name (null for the first one)."""
    return ProjectArchive().save(document, note)


@mcp.tool()
def project_archive_list(query: str = "", limit: int = 20, before: int | None = None) -> dict:
    """Search local revision metadata by project name, newest first. Continue with next_before."""
    return ProjectArchive().list(query, limit, before)


@mcp.tool()
def project_archive_get(revision: str) -> dict:
    """Retrieve a complete local document by the exact revision returned by the archive."""
    return ProjectArchive().get(revision)


@mcp.tool()
def project_share_export(document: dict) -> dict:
    """Encrypt a project for explicit offline sharing.

    The tool result contains a key and a Base64 file. Treat the key as a
    secret. Whoever receives both can open the file.
    """
    import base64
    from .private_share import export_share

    envelope, key = export_share(document)
    return {'file_base64': base64.b64encode(envelope).decode('ascii'), 'key': key}


@mcp.tool()
def project_share_open(file_base64: Any = None, key: Any = None) -> dict:
    """Open an authenticated offline share from Base64 text and a separate text key."""
    from .private_share import open_share_base64

    # Pydantic's standard type errors can echo inputs. Keep these two
    # arguments out of that formatter and reject wrong types here.
    if not isinstance(file_base64, str) or not isinstance(key, str):
        raise PublicInputError('Il file Base64 e la chiave devono essere testo.')
    return {'document': open_share_base64(file_base64, key)}


RelayText = Annotated[Any, Field(json_schema_extra={'type':'string'})]
RelayTTL = Annotated[Any, Field(json_schema_extra={'type':'integer'})]
RelayBoolean = Annotated[Any, Field(json_schema_extra={'type':'boolean'})]


def _relay_path(value: Any) -> Path:
    # Avoid Pydantic echoing accidental credentials in validation errors.
    if not isinstance(value, str) or not value or len(value) > 4096 or '\x00' in value:
        raise PublicInputError('Percorso locale non valido.')
    return Path(value)


def _relay_url(value: Any) -> str:
    if not isinstance(value, str):
        raise PublicInputError('Indirizzo del servizio non valido.')
    return value


@mcp.tool()
def project_share_publish(origin: RelayText, share_path: RelayText, owner_token_path: RelayText,
                          read_token_path: RelayText, ttl_seconds: RelayTTL = 86400) -> dict:
    """Explicitly publish a local encrypted envelope to a user-selected relay.

    Token paths are local files; their contents and the decryption key are not
    returned. The read-token file must not already exist. A remote relay uses HTTPS.
    """
    from .share_relay_client import publish_share
    if type(ttl_seconds) is not int:
        raise PublicInputError('La durata deve essere un numero intero di secondi.')
    try:
        return publish_share(_relay_url(origin), _relay_path(share_path), _relay_path(owner_token_path),
                             _relay_path(read_token_path), ttl_seconds)
    except (OSError, UnicodeError):
        raise PublicInputError('Impossibile leggere o creare un file locale richiesto.') from None


@mcp.tool()
def project_share_fetch(url: RelayText, read_token_path: RelayText, destination: RelayText) -> dict:
    """Fetch an encrypted envelope to a new local file, without decrypting it."""
    from .share_relay_client import fetch_share
    try:
        fetch_share(_relay_url(url), _relay_path(read_token_path), _relay_path(destination))
    except (OSError, UnicodeError):
        raise PublicInputError('Impossibile leggere o creare un file locale richiesto.') from None
    return {'saved': True}


@mcp.tool()
def project_share_revoke(url: RelayText, owner_token_path: RelayText) -> dict:
    """Explicitly revoke future downloads; already downloaded copies remain readable."""
    from .share_relay_client import revoke_share
    try:
        revoke_share(_relay_url(url), _relay_path(owner_token_path))
    except (OSError, UnicodeError):
        raise PublicInputError('Impossibile leggere il file locale richiesto.') from None
    return {'revoked': True}


@mcp.tool()
def project_share_index(url: RelayText, owner_token_path: RelayText, title: RelayText) -> dict:
    """Explicitly disclose this share's title to holders of the archive credential."""
    from .share_relay_client import index_share
    try:
        index_share(_relay_url(url), _relay_path(owner_token_path), title)
    except (OSError, UnicodeError):
        raise PublicInputError('Impossibile leggere il file locale richiesto.') from None
    return {'indexed': True}


@mcp.tool()
def project_share_unindex(url: RelayText, owner_token_path: RelayText) -> dict:
    """Remove archive discovery and archive-wide access without revoking the individual link."""
    from .share_relay_client import unindex_share
    try:
        unindex_share(_relay_url(url), _relay_path(owner_token_path))
    except (OSError, UnicodeError):
        raise PublicInputError('Impossibile leggere il file locale richiesto.') from None
    return {'indexed': False}


@mcp.tool()
def project_share_search(origin: RelayText, archive_token_path: RelayText, query: RelayText = '') -> dict:
    """Search explicitly shared archive titles with the separate archive credential."""
    from .share_relay_client import search_shared_archive
    try:
        return search_shared_archive(_relay_url(origin), _relay_path(archive_token_path), query)
    except (OSError, UnicodeError):
        raise PublicInputError('Impossibile leggere il file locale richiesto.') from None


@mcp.tool()
def project_share_grant(url: RelayText, owner_token_path: RelayText, read_token_path: RelayText) -> dict:
    """Create a separately revocable token in a new local file; no key is sent."""
    from .share_relay_client import grant_share
    try:
        return grant_share(_relay_url(url), _relay_path(owner_token_path), _relay_path(read_token_path))
    except (OSError, UnicodeError):
        raise PublicInputError('Impossibile leggere o creare un file locale richiesto.') from None


@mcp.tool()
def project_share_grants(url: RelayText, owner_token_path: RelayText) -> dict:
    """List grant identifiers without revealing credentials."""
    from .share_relay_client import list_share_grants
    try:
        return list_share_grants(_relay_url(url), _relay_path(owner_token_path))
    except (OSError, UnicodeError):
        raise PublicInputError('Impossibile leggere il file locale richiesto.') from None


@mcp.tool()
def project_share_revoke_grant(url: RelayText, owner_token_path: RelayText, grant_id: RelayText) -> dict:
    """Revoke one credential; other tokens and downloaded copies remain unaffected."""
    from .share_relay_client import revoke_share_grant
    try:
        revoke_share_grant(_relay_url(url), _relay_path(owner_token_path), grant_id)
    except (OSError, UnicodeError):
        raise PublicInputError('Impossibile leggere il file locale richiesto.') from None
    return {'revoked':True}


@mcp.tool()
def project_public_publish(origin: RelayText, project_path: RelayText, owner_token_path: RelayText,
                           title: RelayText, confirm_public: RelayBoolean = False) -> dict:
    """Publish an unencrypted project snapshot; explicit confirmation is required."""
    from .share_relay_client import publish_public_project
    try:
        return publish_public_project(_relay_url(origin),_relay_path(project_path),_relay_path(owner_token_path),title,confirm_public)
    except (OSError,UnicodeError):
        raise PublicInputError('Impossibile leggere il file locale richiesto.') from None


@mcp.tool()
def project_public_list(origin: RelayText, query: RelayText = '') -> dict:
    """List explicitly published public snapshots; no credential is needed."""
    from .share_relay_client import list_public_projects
    return list_public_projects(_relay_url(origin),query)


@mcp.tool()
def project_public_open(url: RelayText, destination: RelayText) -> dict:
    """Validate a public snapshot and save it to a new local file."""
    from .share_relay_client import open_public_project
    try:
        open_public_project(_relay_url(url),_relay_path(destination))
    except (OSError,UnicodeError):
        raise PublicInputError('Impossibile creare il file locale richiesto.') from None
    return {'saved':True}


@mcp.tool()
def project_public_unpublish(url: RelayText, owner_token_path: RelayText) -> dict:
    """Unpublish a snapshot; previously downloaded copies remain available."""
    from .share_relay_client import unpublish_public_project
    try:
        unpublish_public_project(_relay_url(url),_relay_path(owner_token_path))
    except (OSError,UnicodeError):
        raise PublicInputError('Impossibile leggere il file locale richiesto.') from None
    return {'unpublished':True}


@mcp.tool()
def build_job_start(document: dict, idempotency_key: str | None = None, source_job_id: str | None = None,
                    miter_joints: MiterJoints | None = None, study: dict | None = None) -> dict:
    """Start persistent CAD. A frame-only study can use kind tandem or bakfiets with configuration and cargo handlebar_deg."""
    return BuildJobs().start(document, idempotency_key, source_job_id=source_job_id, miter_joints=miter_joints, study=study)

@mcp.tool()
def build_job_status(job_id: str) -> dict:
    """Inspect a job and verify completed artifact hashes and validation."""
    return BuildJobs().status(job_id)

@mcp.tool()
def build_job_bodies(job_id: str) -> list[str]:
    """List the verified SolidCraft body names in a completed job."""
    return BuildJobs().body_names(job_id)


@mcp.tool()
def build_job_body_step(job_id: str, body: str) -> dict:
    """Export one verified body from a completed SolidCraft job in assembly coordinates."""
    import base64
    filename, data = BuildJobs().body_step(job_id, body)
    return {"filename":filename, "content_type":"application/step",
            "content_base64":base64.b64encode(data).decode("ascii")}


@mcp.tool()
def build_job_cancel(job_id: str) -> dict:
    """Request cancellation; poll until the worker confirms its final state."""
    return BuildJobs().cancel(job_id)

@mcp.tool()
def build_job_retry(job_id: str) -> dict:
    """Retry a failed, cancelled or interrupted job under the same identity."""
    return BuildJobs().retry(job_id)


@mcp.tool()
def core_execute(request: dict) -> dict:
    """Run a versioned read-only native domain or presentation request.

    Returns the full native envelope, including engine and generator versions,
    request ID and structured errors. Existing convenience tools retain their
    response shapes. This does not execute CAD builds or arbitrary commands.
    """
    return native_runtime.execute(request)


@mcp.tool()
def drivetrain_lab_analyze(study: dict | None = None, document: dict | None = None) -> dict:
    """Compare single-cable hub positions, evidence, and available pulley travel."""
    payload = {key: value for key, value in (("study", study), ("document", document)) if value is not None}
    return native_runtime.run("drivetrain.lab.analyze", payload)


@mcp.tool()
def drivetrain_lab_export(study: dict, format: Literal["study", "json", "csv"] = "json") -> dict:
    """Return portable study JSON, full results JSON or per-gear CSV with metadata."""
    return native_runtime.run("drivetrain.lab.export", {"study": study, "format": format})


@mcp.tool()
def drivetrain_lab_save(document: dict, study: dict) -> dict:
    """Return an updated assembly document, retaining the installed components."""
    return native_runtime.run("project.drivetrain_lab.save", {"document": document, "study": study})


@mcp.tool()
def project_presets() -> dict:
    """List generic editable starting geometries."""
    return native_runtime.run("project.presets", {})


@mcp.tool()
def catalog_coverage() -> dict:
    """Summarize declared catalog and preset coverage; do not infer fit or verify sources."""
    from .catalog_coverage import coverage
    return coverage()


@mcp.tool()
def component_library() -> dict:
    """List supported reusable parts and generic study presets; no vendor accuracy is implied."""
    return native_runtime.run('component.library', {})


@mcp.tool()
def assembly_rack(document: dict, changes: dict | None) -> dict:
    """Set or remove a rear rack with tire and rear fender shell clearance.

    Patch deck dimensions and pose, upper_fraction and upper_outboard_mm,
    lower_reference (dropout/axle), lower_radius_mm, lower_angle_deg,
    lower_outboard_mm and rod_diameter_mm. Pass null to remove the rack.
    Mount points are study datums, and the report separates wheel and fender.
    """
    updated = native_runtime.run("assembly.rack", {"document": document, "changes": changes})["document"]
    result = native_runtime.run("assembly.solve", {"document": updated})
    return {"document": updated, "rack": result.get("rack")}


@mcp.tool()
def assembly_pump(document: dict, changes: dict | None) -> dict:
    """Set or remove a tube-relative frame pump and check its tube clearance.

    Patch tube, reference (start/end), distance_mm, clock_deg, offset_mm,
    tilt_deg, extended_length_mm, travel_mm, compression_mm and
    barrel_diameter_mm. Use head_at_anchor and head_roll_deg to orient the
    head. Pass null to remove the pump. Bounds cover installed, extended
    and full travel against the selected tube envelope only.
    """
    updated = native_runtime.run("assembly.pump", {"document": document, "changes": changes})["document"]
    result = native_runtime.run("assembly.solve", {"document": updated})
    return {"document": updated, "pump": result.get("pump")}


@mcp.tool()
def assembly_fenders(document: dict, changes: dict) -> dict:
    """Edit wheel-relative front or rear fenders and report tire clearance.

    Send front and/or rear in changes, or null to remove that side. A side
    supports start_deg, sweep_deg, gap_mm, inner_width_mm, lip_depth_mm,
    thickness_mm and optional stay. A fixed_inner_radius_mm overrides gap_mm.
    A stay object replaces its previous
    parameters: angle_deg, eyelet_x_mm, eyelet_z_mm, eyelet_outboard_mm,
    diameter_mm. Clearance describes the shell against the resolved tire.
    """
    updated = native_runtime.run("assembly.fenders", {"document": document, "changes": changes})["document"]
    result = native_runtime.run("assembly.solve", {"document": updated})
    return {"document": updated, "fenders": result.get("fenders")}


@mcp.tool()
def frame_bag_template(document: dict) -> dict:
    """Export the saved nominal frame bag outline as a 1:1 SVG.

    The template includes a bottom-bracket datum and 100 mm scale witness.
    """
    return native_runtime.run("project.frame_bag_template", {"document": document})


@mcp.tool()
def frame_bag_template_pdf(document: dict, paper: Literal["full", "a4"] = "full") -> dict:
    """Export the nominal bag outline as a vector PDF at actual size.

    Select a4 for numbered A4 pages with 10 mm overlap and registration
    marks, or full for a single custom page. Check the 100 mm scale bar.
    """
    payload = {"document": document}
    if paper == "a4":
        payload["paper"] = "a4"
    return native_runtime.run("studio.frame_bag_pdf", payload)


@mcp.tool()
def assembly_cargo(document: dict, changes: dict | None) -> dict:
    """Edit and resolve a frame bag or rear-rack load envelope.

    Supply frame_bag and/or rack_load to patch each part. A frame bag uses
    width_mm, gap_mm, offset_x_mm, offset_z_mm and optional convex outline_mm
    in BB-relative [x,z] coordinates. Null outline generates an inset again.
    Optional area_percent (1–100) sizes only the automatic outline relative to
    its inset area. Null restores the full automatic outline.
    Rack load uses length_mm, width_mm, height_mm, offset_mm and lateral_mm,
    and requires a rear rack. Add pannier_left and/or pannier_right with
    length_mm, width_mm (lateral depth), height_mm, offset_mm, drop_mm and
    rail_gap_mm. Panniers require a rear rack. A shoe configured on that
    side enables a bounded full-crank sweep. Null removes the relevant part.
    Returns nominal clearances, frame-bag side area and rack-deck footprint coverage.
    """
    updated = native_runtime.run("assembly.cargo", {"document": document, "changes": changes})["document"]
    result = native_runtime.run("assembly.solve", {"document": updated})
    return {"document": updated, "cargo": result.get("cargo")}


@mcp.tool()
def assembly_cables(document: dict, changes: dict | None) -> dict:
    """Edit cable fittings and resolved centerline paths.

    Replace guides and/or routes. A guide needs an id, and supports tube,
    reference (start/end), distance_mm, clock_deg, kind (guide/stop/port/clip),
    length_mm, width_mm, channels and stand_off_mm. Clock 0 is drive side
    and 90 is upper side. Instead of reference/distance_mm/clock_deg a guide
    may carry the shared placement object (see assembly_accessories). A port
    may set fitting (cable/grommet/electronic/vent/drain); routes cannot pass
    through vent or drain ports. A port may set tool {axis: normal|radial,
    tilt_along_deg, tilt_side_deg (±60, toward the tube end and the positive
    angular side), slot_angle_deg (±90), end_radius_mm}; the solved port reports
    the tool axis, the wall opening and its cut limits. A guide or port on bb_shell
    (drain, internal routing) needs a placement and reports shell_footprints. Vents and drains may be 2 mm.
    changes may also set sealed_tubes {tube: true|false} to mark a tube sealed or open for venting;
    frame_workshop reports venting (sealing, vents, proposed vents and low-point drains, heat warnings). preset records a library preset id. A route has an id, ordered waypoints, optional
    purpose (including motor), diameter_mm and bend_radius_mm. A clip requires
    opening_mm smaller than its usable diameter width_mm. Route routing is
    unspecified (default), external, internal or mixed. Mixed routes require
    internal_spans with entry/exit port IDs occurring once in waypoint order.
    A waypoint is [x,y,z] in
    frame mm or {"guide":"id","channel":1}. Null clears the layout.
    Reports bend feasibility and nominal channel dimensions.
    """
    updated = native_runtime.run("assembly.cables", {"document": document, "changes": changes})["document"]
    result = native_runtime.run("assembly.solve", {"document": updated})
    return {"document": updated, "cables": result.get("cables")}


@mcp.tool()
def assembly_accessories(document: dict, mounts: list[dict]) -> dict:
    """Replace tube-relative boss patterns and resolve their generic equipment.

    Each mount has a unique id and optional tube, reference (start/end),
    distance_mm, clock_deg, count (1-3), spacing_mm, boss_diameter_mm,
    boss_height_mm, and equipment (bosses/cage/bottle). Bottle dimensions
    use bottle_diameter_mm, bottle_height_mm and bottle_offset_mm. Pass an
    empty list to remove all mounts. A fork mount requires a mounted fork.
    thread is M5 (default), M4, M5_rivnut or plain; a plain hole needs
    bore_diameter_mm (3-12). Mounts may also sit on chain_left, chain_drive,
    seat_left and seat_drive (eyelets), or on bb_shell (a threaded shell hole,
    such as a cable guide bolt; it needs a placement: angle 0 on top, +90
    forward, offset from the centre plane with reference joint bb). The solved
    boss on the shell lists shell_footprints, the mating tubes whose end covers
    the hole. preset records a library preset id.
    Instead of reference/distance_mm/clock_deg a mount may carry placement:
    {reference: start|end|percent|joint|miter_start|miter_end, offset_mm,
    joint (a frame point such as bb or down_head_joint), percent,
    around: angle|perimeter|face, angle_deg (0 at the projected top,
    positive by the right-hand rule around the start-to-end tangent),
    perimeter_mm (developed from the top seam, same sense), face
    (top/bottom/left/right) and face_offset_mm}. Each resolved mount and
    boss reports placement with station, surface point, tangent, radial,
    true normal, angle_deg and perimeter_mm; legacy mounts also report
    migrated_placement, the equivalent placement at the same point.
    For a down tube shifter pair use equipment bosses, count 2, thread M5,
    placement {reference: joint, joint: down_head_joint, offset_mm: -120, angle_deg: 90}
    and trunnions {style: flats|square, flat_deg, hardware, routing: exposed|stops|adapters|continuous,
    right_stop, left_stop, bar_shifters, lever_length_mm, lever_width_mm, start_deg, end_deg, lock_deg}.
    Empty stop IDs create linked stops. The thread never drills the tube.
    """
    updated = native_runtime.run("assembly.accessories", {"document": document, "mounts": mounts})["document"]
    result = native_runtime.run("assembly.solve", {"document": updated})
    return {"document": updated, "accessories": result.get("accessories")}


@mcp.tool()
def project_rider(document: dict, configuration: dict | None = None,
                  phase_deg: StrictFloat | None = None, include_frames: StrictBool = False) -> dict:
    """Study both legs, the sagittal arm and bike contacts without editing the project.

    Omit configuration to use saved rider settings or the default study dimensions.
    Phase is the right crank angle from the forward horizontal, positive upwards.
    Set include_frames for one forward revolution of 72 poses starting at that phase.
    Use bikecraft-body-v2 in configuration.body_measurements for thigh_mm and shank_mm
    together or shoulder_width_mm independently. Optional leg_provenance and
    shoulder_provenance default to profile provenance. Returns avatar_source,
    non-blocking warnings and hood_spacing when applicable. Check landmarks and
    units before saving. The hint uses hood centres and never changes the bike.
    """
    payload = {"document": document, "include_frames": include_frames}
    if configuration is not None:
        payload["configuration"] = configuration
    if phase_deg is not None:
        payload["phase_deg"] = phase_deg
    return native_runtime.run("project.rider", payload)


@mcp.tool()
def assembly_rider(document: dict, configuration: dict | None) -> dict:
    """Save rider settings in the project. Pass null to remove saved settings.

    Use bikecraft-body-v2 in configuration.body_measurements for thigh_mm and shank_mm
    together or shoulder_width_mm independently. Optional leg_provenance and
    shoulder_provenance default to profile provenance. Returns avatar_source,
    non-blocking warnings and hood_spacing when applicable. Check landmarks and
    units before saving. The hint uses hood centres and never changes the bike."""
    return native_runtime.run("assembly.rider", {"document": document, "configuration": configuration})


def _fit_payload(document: dict, scheme: dict | Literal["rider-direct"] | None, measurements: dict | None) -> dict:
    payload = {"document": document}
    if scheme is not None:
        payload["scheme"] = scheme
    if measurements is not None:
        payload["measurements"] = measurements
    return payload


@mcp.tool()
def project_fit(document: dict, scheme: dict | Literal["rider-direct"] | None = None,
                measurements: dict[str, StrictFloat | None] | None = None) -> dict:
    """Compare fit targets from a reference bicycle or user-defined affine fit scheme in mm.

    Omit scheme for reference-bicycle measurements or use "rider-direct" for
    direct rider measurements. The report lists current, target and delta,
    missing or estimated inputs, and whether each target can be applied. This tool does not edit the document.
    """
    return native_runtime.run("project.fit", _fit_payload(document, scheme, measurements))


@mcp.tool()
def project_fit_apply(
    document: dict,
    target: Literal["saddle_height", "saddle_xy", "handlebar_xy", "hands_xy", "crank_length", "rider_anatomy"],
    scheme: dict | Literal["rider-direct"] | None = None,
    measurements: dict[str, StrictFloat | None] | None = None,
) -> dict:
    """Apply one fit target. Rider anatomy merges its measured lengths into the saved rider configuration."""
    return native_runtime.run("project.fit.apply", {
        **_fit_payload(document, scheme, measurements), "target": target,
    })


@mcp.tool()
def project_uci(document: dict, profile: Literal["uci-road-mass-2026-02", "uci-road-mass-2026-10-19"] = "uci-road-mass-2026-02",
                measurements: dict[str, StrictFloat] | None = None) -> dict:
    """Screen selected UCI road mass-start dimensions. Return model, declared and missing evidence per article."""
    payload = {"document":document, "profile":profile}
    if measurements is not None:
        payload["measurements"] = measurements
    return native_runtime.run("project.uci", payload)


@mcp.tool()
def project_lean(document: dict, side: Literal["left", "right"] = "right",
                 angle_deg: float = 0, phase: Literal["lowest", "current"] = "lowest") -> dict:
    """Study rigid lean from 0 to 80 degrees and first crank or pedal ground contact.

    Both modeled tires remain tangent to level ground at zero steering.
    Use "lowest" for the inside crank down in the upright ground reference,
    or "current" to hold the document's crank phase. Only cranks and pedals
    are checked for contact. A null first_contact means no contact in the
    study range or no drivetrain, as reported by has_drivetrain.
    """
    return native_runtime.run("project.lean", {
        "document": document, "side": side, "angle_deg": angle_deg, "phase": phase,
    })


@mcp.tool()
def project_template_extract(
    document: dict, kind: TemplateKind,
) -> dict:
    """Capture an independent, reusable BikeCraft template from a project."""
    return native_runtime.run("project.template.extract", {"document": document, "kind": kind})


@mcp.tool()
def project_template_apply(document: dict, template: dict) -> dict:
    """Apply a BikeCraft template atomically, preserving other groups and validating the result."""
    return native_runtime.run("project.template.apply", {"document": document, "template": template})


@mcp.tool()
def project_joining(document: dict, changes: dict | None = None) -> dict:
    """Read the joining report (frame default, every joint's effective method and parameters,
    catalogue of methods, limits and filler alloys), or apply `changes`: `default` replaces the
    frame default and `joints.<id>` replaces one joint's override; `null` clears either. The
    native core rejects out-of-limit values and new incompatible material/method pairs."""
    return native_runtime.run("project.joining", {"document": document, "changes": changes})


@mcp.tool()
def project_appearance(document: dict, appearance: dict) -> dict:
    """Replace frame colors and tube-relative decals. An empty object clears the appearance."""
    return native_runtime.run("project.appearance", {"document":document, "appearance":appearance})


@mcp.tool()
def project_evidence(document: dict, changes: dict) -> dict:
    """Replace evidence for explicitly named numeric frame dimensions. The project geometry is preserved."""
    return native_runtime.run("project.evidence", {"document": document, "changes": changes})


@mcp.tool()
def project_power_unit(document: dict, configuration: dict | None = None) -> dict:
    """Study a crank-referenced motor or gearbox, battery, and declared mount points."""
    payload = {"document": document}
    if configuration is not None:
        payload["configuration"] = configuration
    return native_runtime.run("project.power_unit", payload)


@mcp.tool()
async def power_unit_build(document: dict, configuration: dict | None = None) -> dict:
    """Build the frame with rectangular power-unit and battery envelopes in SolidCraft and STEP."""
    return await build_power_unit(document, configuration)


@mcp.tool()
def power_unit_document_create(document: dict, configuration: dict | None = None) -> dict:
    """Capture the frame or assembly and all resolved motor and battery study settings."""
    from .power_unit_document import create_power_unit_document
    return create_power_unit_document(document, configuration).model_dump(mode='json')


@mcp.tool()
def power_unit_document_load(study: dict) -> dict:
    """Validate and normalize a portable motor and battery study."""
    from .power_unit_document import load_power_unit_document
    return load_power_unit_document(study)[0].model_dump(mode='json')


@mcp.tool()
def power_unit_document_solve(study: dict) -> dict:
    """Solve a portable motor and battery study in its embedded bike context."""
    from .power_unit_document import load_power_unit_document
    return load_power_unit_document(study)[1]


@mcp.tool()
def power_unit_document_apply_battery(study: dict, preset: dict) -> dict:
    """Resolve a portable study with a validated battery preset, keeping the bike and mount pose."""
    from .power_unit_document import apply_battery_preset
    return apply_battery_preset(study, preset).model_dump(mode='json')


@mcp.tool()
def power_unit_document_apply_housing(study: dict, preset: dict) -> dict:
    """Apply nominal housing envelope dimensions, preserving the study pose and mounts."""
    from .power_unit_document import apply_housing_preset
    return apply_housing_preset(study, preset).model_dump(mode='json')


@mcp.tool()
async def tandem_build(document: dict, configuration: dict | None = None) -> dict:
    """Build a nominal tandem frame study with separate bodies in SolidCraft and STEP."""
    return await build_tandem(document, configuration)


@mcp.tool()
def tandem_document_create(document: dict, configuration: dict | None = None) -> dict:
    """Capture a portable nominal tandem study with all resolved settings."""
    from .tandem_document import create_tandem_document
    return create_tandem_document(document, configuration).model_dump(mode='json')


@mcp.tool()
def tandem_document_load(study: dict) -> dict:
    """Validate and normalize a portable tandem document without changing it."""
    from .tandem_document import load_tandem_document
    return load_tandem_document(study)[0].model_dump(mode='json')


@mcp.tool()
def tandem_document_solve(study: dict) -> dict:
    """Validate and solve a portable tandem study without modifying it."""
    from .tandem_document import load_tandem_document
    return load_tandem_document(study)[1]


@mcp.tool()
def tandem_document_build(study: dict, idempotency_key: str | None = None) -> dict:
    """Start a verified persistent CAD job from portable tandem inputs."""
    from .tandem_document import start_tandem_document_job
    return start_tandem_document_job(study, idempotency_key=idempotency_key)


@mcp.tool()
def project_tandem(document: dict, configuration: dict | None = None) -> dict:
    """Study two tandem stations, wheelbase and both theoretical chain circuits."""
    payload = {"document": document}
    if configuration is not None:
        payload["configuration"] = configuration
    return native_runtime.run("project.tandem", payload)


@mcp.tool()
def beam_document_create(document: dict, rear_support: dict | None = None) -> dict:
    """Capture a beam study, optionally with declared fixed plates and axle."""
    from .beam_study import create_beam_document
    return create_beam_document(document,rear_support).model_dump(mode='json')


@mcp.tool()
def beam_document_load(study: dict) -> dict:
    """Validate and normalize a portable beam study."""
    from .beam_study import load_beam_document
    return load_beam_document(study)[0].model_dump(mode='json')


@mcp.tool()
def beam_document_solve(study: dict) -> dict:
    """Resolve declared beam members and abstract fit datums."""
    from .beam_study import load_beam_document
    return load_beam_document(study)[1]


@mcp.tool()
async def beam_document_build(study: dict) -> dict:
    """Build only declared beam bodies in SolidCraft and STEP."""
    from .beam_study import build_beam
    return await build_beam(study)


@mcp.tool()
def bakfiets_document_create(document: dict, handlebar_deg: float, configuration: dict | None = None, bucket_wall_mm: float | None = None) -> dict:
    """Capture a portable cargo study with resolved settings and explicit pose."""
    from .bakfiets_document import create_bakfiets_document
    return create_bakfiets_document(document, configuration, handlebar_deg, bucket_wall_mm).model_dump(mode='json')


@mcp.tool()
def bakfiets_document_load(study: dict) -> dict:
    """Validate and normalize a portable cargo study."""
    from .bakfiets_document import load_bakfiets_document
    return load_bakfiets_document(study)[0].model_dump(mode='json')


@mcp.tool()
def bakfiets_document_solve(study: dict) -> dict:
    """Validate and solve a portable cargo study without mutation."""
    from .bakfiets_document import load_bakfiets_document
    return load_bakfiets_document(study)[1]


@mcp.tool()
def bakfiets_document_build(study: dict, idempotency_key: str | None = None) -> dict:
    """Start a verified CAD job from a portable cargo study."""
    from .bakfiets_document import start_bakfiets_document_job
    return start_bakfiets_document_job(study, idempotency_key=idempotency_key)


@mcp.tool()
async def bakfiets_build(document: dict, handlebar_deg: float = 0,
                         configuration: dict | None = None) -> dict:
    """Build a nominal cargo frame and linkage study in SolidCraft and STEP."""
    return await build_bakfiets(document, configuration, handlebar_deg)


@mcp.tool()
def project_bakfiets(document: dict, handlebar_deg: float = 0,
                     configuration: dict | None = None) -> dict:
    """Solve a long-john cargo study with separate handlebar and fork axes.

    The tie rod keeps its neutral length. Report the fork pose or an
    unreachable state, the neutral wheelbase and bucket envelope. The
    input document is a rear-frame reference and remains unchanged.
    """
    payload = {"document": document, "handlebar_deg": handlebar_deg}
    if configuration is not None:
        payload["configuration"] = configuration
    return native_runtime.run("project.bakfiets", payload)


@mcp.tool()
def project_longtail(document: dict, configuration: dict) -> dict:
    """Solve a longtail cargo deck over an ordinary frame.

    The document supplies a solved frame and both declared wheels; the
    configuration declares the rear deck envelope. Returns the mixed-wheel
    ground pitch, wheelbase, deck height and overhang, tire/deck clearance,
    and side-view polylines. The deck is not a modeled frame member.
    """
    from .cargo_longtail import study_longtail
    return study_longtail(document, configuration)


@mcp.tool()
def project_boss_access(document: dict, configuration: dict) -> dict:
    """Study a declared tool capsule at each nominal M5 boss against modeled obstructions.

    tool_radius_mm is 1–30 and approach_length_mm is 5–300. The capsule
    starts at the boss face and extends outward; its inward hemispherical cap
    enters the nominal boss. Direction of insertion points inward. Set
    include_frame_tubes=true for the top, down and head tubes except the boss
    host. Set include_seat_tube=true for a straight or modeled custom seat tube;
    an unsupported standard bent seat is reported as not evaluated. Set
    include_cage_rings=true for modeled cage annuli. Cage rails without
    modeled fastener openings stay not evaluated. Set include_rear_rack=true
    to include the modeled rear rack deck and rods as obstructions. Results
    apply to reported study pairs at the saved pose. Optional tool_approach
    identifies one existing boss with mount_id and boss_index (1-based) and
    supplies an outward_direction unit vector in frame XYZ. The bolt insertion
    axis stays independent. This compares one static tool envelope.
    """
    return native_runtime.run("project.boss_access", {"document": document, "configuration": configuration})


@mcp.tool()
def project_cable_steering(document: dict, configuration: dict) -> dict:
    """Sample cable routing while steering without editing the assembly.

    Set moving_waypoints to a map of route IDs to distinct one-based free
    waypoint indices. Frame guides and other points stay fixed. Optional
    from_deg, to_deg and step_deg default to -70, 70 and 10. The housing
    envelope covers only feasible sampled poses, without collision or
    between-pose guarantees.
    """
    return native_runtime.run("project.cable_steering", {
        "document": document, "configuration": configuration,
    })


@mcp.tool()
def project_steering(document: dict, angle_deg: float = 0, step_deg: float | None = None,
                     tolerance_mm: float = 1, analysis: Literal["toe", "front", "mounted"] = "toe",
                     mounted_clearance: dict | None = None) -> dict:
    """Study rigid steering around the head axis without editing the project.

    Angle is in degrees, positive by the right-hand rule about the upward
    steering axis. Supply step_deg to sample the selected angular interval
    at that maximum spacing. The default "toe" mode covers -70 to +70
    degrees and compares configured shoes with the tire at the current
    crank phase. "front" covers -110 to +110 and compares the down tube
    with the tire and the optional crown. A mounted crown also yields an
    angle-invariant crown-to-tire distance. Negative witness values
    indicate overlap of the study envelopes. A bound that includes zero
    is indeterminate. "mounted" covers -70 to +70 and compares declared hand
    spheres and lever capsules in mounted_clearance with frame-mounted bottles
    and, with include_frame_bag=True, the modeled frame-bag prism when present.
    Bag straps and deformation are not modeled.
    Set mounted_clearance.include_frame_tubes to add the fixed top and down tubes.
    Configure left and/or right. Each side accepts hand_radius_mm (5–100)
    and/or lever with start_offset_mm, end_offset_mm and radius_mm (1–50).
    Offsets are three numbers in forward, left, up order relative to that
    hand's neutral cockpit point, before steering rotation. The model uses
    rigid, generic geometry.
    """
    payload = {"document": document, "angle_deg": angle_deg, "step_deg": step_deg,
               "tolerance_mm": tolerance_mm, "analysis": analysis}
    if mounted_clearance is not None:
        payload["mounted_clearance"] = mounted_clearance
    return native_runtime.run("project.steering", payload)


@mcp.tool()
def project_fork_steering_envelope(document: dict, from_deg: StrictFloat = -30, to_deg: StrictFloat = 30,
                                   max_step_deg: StrictFloat = 15, max_step_mm: StrictFloat = 10,
                                   tolerance_mm: StrictFloat = 1) -> dict:
    """Bound modeled tire-to-down-tube clearance over fork travel and steering.

    Angles are within ±110°, angular step 5–35°, compression step 2.5–25 mm,
    tolerance 0.2–5 mm. At most 256 poses, including saved compression, are
    permitted. The conservative bounds cover the entire rectangle; unknown or
    omitted parts are not checked. Crown-to-tire is rotation-invariant.
    """
    return native_runtime.run("project.fork_steering_envelope", {"document":document,
        "from_deg":from_deg, "to_deg":to_deg, "max_step_deg":max_step_deg,
        "max_step_mm":max_step_mm, "tolerance_mm":tolerance_mm})


@mcp.tool()
def project_fork_travel(document: dict, max_step_mm: float = 5, tolerance_mm: float = 1,
                        steering_angle_deg: StrictFloat = 0) -> dict:
    """Study tire clearance to the down tube and crown over full fork travel.

    Requires a telescopic fork. Uses a fixed steering angle from -110 to 110
    degrees and the saved frame and tire. Returns bounds over compression.
    Overlap has a negative witness. Indeterminate bounds contain zero.
    max_step_mm accepts 2.5 to 25, tolerance_mm accepts 0.2 to 5.
    The study leaves the project and its saved compression intact.
    """
    return native_runtime.run("project.fork_travel", {"document": document,
        "max_step_mm": max_step_mm, "tolerance_mm": tolerance_mm, "steering_angle_deg": steering_angle_deg})


@mcp.tool()
def project_rear_triangle(document: dict, configuration: dict | None = None) -> dict:
    """Return a project with explicit generic stays and dropout plates.

    Omitted configuration creates editable assumptions from the current frame.
    OLD and frame reference planes remain separate; no UDH or other standard
    compatibility is implied. To add bridges, include configuration.bridges
    with keys chain_bridge or seat_bridge. Each takes diameter_mm, wall_mm,
    optional drive_offset_mm and rise_mm, and exactly one position input:
    from_dropout_mm (developed along the left stay from the dropout) or
    axle_to_center_xz_mm (rear axle to bridge center in side view), or
    axle_to_hole_face_xz_mm with brake_hole_diameter_mm (rear axle to
    the positive outer surface before machining in side view). The transverse
    through-hole can also use other position references. Optionally add
    brake_nut_recess with diameter_mm, depth_mm and side (positive or negative).
    Its flat annular floor must remain within one wall. Locked
    slider edits hold the bridge on the stays until the frame is unlocked.
    Positive rise arches away from the carrier; zero is straight. Set
    normal_diameter_mm for an oval section. diameter_mm is then radial and
    the second diameter is perpendicular to the bend plane. Both bore
    semi-axes subtract wall_mm. Ends need coping.
    The four stays are independent; set chain_stays_per_side or
    seat_stays_per_side to true to declare that a family differs per side
    (Studio edits then change one side). Without them Studio keeps the two
    sides mirrored, unless they already differ.
    The operation preserves locks and writes no file.
    """
    payload = {'document': document}
    if configuration is not None:
        payload['configuration'] = configuration
    return native_runtime.run('project.rear_triangle', payload)


@mcp.tool()
def component_preset_validate(preset: dict) -> dict:
    """Validate one versioned preset and its per-parameter provenance, without storing it."""
    return native_runtime.run('component.validate', {'preset': preset})


@mcp.tool()
def component_library_validate(library: dict) -> dict:
    """Validate an entire portable library atomically; never install or fetch its references."""
    return native_runtime.run('component.validate_library', {'library': library})


@mcp.tool()
def component_preset_extract(document: dict, slot: str, id: str, name: str, revision: int = 1) -> dict:
    """Copy one mounted part into a portable preset, excluding the bike's installation settings."""
    return native_runtime.run('component.extract', {'document': document, 'slot': slot,
        'id': id, 'name': name, 'revision': revision})


@mcp.tool()
def component_preset_apply(document: dict, slot: str, preset: dict) -> dict:
    """Return a proposed document, diff and warnings. This does not save files or mutate CAD.

    A preset snapshot stays in the returned project. Installation settings and
    frame locks are preserved; incompatible dimensions fail atomically. Review
    the changes before replacing a saved project or starting a CAD build.
    """
    return native_runtime.run('component.apply', {'document': document, 'slot': slot, 'preset': preset})


@mcp.tool()
def component_presets_inspect(document: dict) -> dict:
    """Compare mounted parts with their frozen presets; a newer library never changes a bike implicitly."""
    return native_runtime.run('component.inspect', {'document': document})


def _supplied_bytes(content_base64: str) -> bytes:
    import base64
    import binascii
    from .asset_verification import MAX_ASSET_BYTES
    if len(content_base64) > 4 * ((MAX_ASSET_BYTES + 2) // 3):
        raise PublicInputError('Supplied content exceeds the supported size limit')
    try:
        data = base64.b64decode(content_base64, validate=True)
    except (binascii.Error, ValueError) as exc:
        raise PublicInputError('Supplied content must be valid base64') from exc
    if len(data) > MAX_ASSET_BYTES:
        raise PublicInputError('Supplied content exceeds the supported size limit')
    return data


@mcp.tool()
def component_asset_verify(content_base64: str, metadata: dict) -> dict:
    """Check supplied STEP bytes and metadata; never read arbitrary host paths or URLs.

    This verifies integrity and supported unit declarations, not CAD topology,
    manufacturer accuracy or the truth of a license/consent declaration.
    """
    from .asset_verification import verify_asset_bytes
    data = _supplied_bytes(content_base64)
    return verify_asset_bytes(data, metadata)


@mcp.tool()
def front_stack_check(document: dict, measurements: FrontStackMeasurements | None = None) -> dict:
    """Report axial steerer reach to the modeled stem top and request missing measurements.

    Declare the two actual headset stacks and the available steerer measured
    from the crown-race seat to its end. The report does not set a cut length.
    """
    return check_front_stack(document, measurements)


@mcp.tool()
async def project_task_change_stem(document: dict, parameters: StemChange,
                                   context: TaskContext, archive: StrictBool = False) -> dict:
    """Propose a stem change and verify its solved length, angle and clamp displacement.

    Review the report before adopting its proposed document. Set archive=true
    to retain both documents, evidence, decisions, assumptions and source notes.
    """
    return await run_task(document, parameters, context, archive=archive)


@mcp.tool()
async def project_task_check_cage(document: dict, parameters: CageCheck,
                                  context: TaskContext, archive: StrictBool = False) -> dict:
    """Check an existing generic cage's boss alignment and report measured errors.

    This is a read-only check of the project's nominal geometry.
    """
    return await run_task(document, parameters, context, archive=archive)


@mcp.tool()
async def project_task_import_yoke(document: dict, parameters: YokeImport, step_base64: str,
                                   context: TaskContext, archive: StrictBool = False) -> dict:
    """Import a supplied self-contained millimetre STEP into isolated SolidCraft.

    Checks a single closed solid against declared X/Y/Z dimensions. Set
    archive=true to retain the original STEP with the project and report.
    Source and licence statements are recorded as data. Import does not mount
    the part in the frame or establish manufacturing compatibility.
    """
    return await run_task(document, parameters, context, archive=archive, step=_supplied_bytes(step_base64))


@mcp.tool()
async def project_task_mount_supplied_yoke(document: dict, parameters: YokeImport,
                                            target: AssetDatum, step_base64: str,
                                            chainring_id: str | None = None,
                                            check_rear_tire: StrictBool = False,
                                            check_crank_arms: StrictBool = False,
                                            check_crank_sweep: StrictBool = False,
                                            check_chainstay_crank_sweep: StrictBool = False) -> dict:
    """Verify and position a supplied STEP in a separate CAD study.

    Source and target datums and rights are user-declared. The frame and stays
    remain unchanged. Optionally check a resolved chainring outer envelope by
    ID, the mounted rear tire, or the two crank arms in the saved pose or over
    a full revolution of their nominal rectangular solids. The same sweep
    can also be checked against the explicit CAD chainstays. The study does
    not establish physical fit, mating or strength.
    """
    return await mount_supplied_yoke(document, parameters, target, _supplied_bytes(step_base64),
                                     chainring_id, check_rear_tire=check_rear_tire,
                                     check_crank_arms=check_crank_arms, check_crank_sweep=check_crank_sweep,
                                     check_chainstay_crank_sweep=check_chainstay_crank_sweep)


@mcp.tool()
async def project_task_mount_supplied_accessory(document: dict, kind: AccessoryKind,
                                                parameters: SuppliedStep, target: AssetDatum,
                                                step_base64: str, corridor_check: AccessoryCorridorCheck | None = None,
                                                capsule_check: AccessoryCorridorCheck | None = None,
                                                fastener_check: AccessoryFastenerCheck | None = None) -> dict:
    """Measure and position a supplied cage or adapter STEP in a separate CAD study.

    Requires one closed solid in millimetres, matching hash and declared XYZ
    dimensions, rights and source/target datums. Retains the supplied bytes
    alongside the reopened native and STEP study. Placement does not modify
    the project or establish physical fit, bolt access or strength. Choose
    either corridor_check (finite cylinder) or capsule_check (including end
    caps) for the tool. Add fastener_check for the same boss to check declared
    head and shank cylinders along axial travel in a separate report.
    """
    return await mount_supplied_accessory(document, kind, parameters, target, _supplied_bytes(step_base64), corridor_check, capsule_check, fastener_check)


@mcp.tool()
async def project_task_mount_catalog_reference(document: dict, component_id: str,
                                               target: ReferenceTarget = 'rear_axle_left') -> dict:
    """Place a reviewed bundled STEP in a separate CAD study at a project datum.

    Use component_id openframe-dl0009-v02 for the left rear axle reference.
    Returns native and STEP copies, the applied transform, provenance and
    reopen checks. The original project is untouched. CAD export can take
    several minutes. Physical fit, clearance and strength are unevaluated.
    """
    return await mount_catalog_reference(document, component_id, target)


@mcp.tool()
def project_task_get(revision: str, include_step: StrictBool = False) -> dict:
    """Retrieve an archived task by exact fingerprint and optionally return its original STEP."""
    return ProjectArchive().get_task(revision, include_step=include_step)


@mcp.tool()
def assembly_front_end(document: dict, changes: dict | None = None) -> dict:
    """Add or edit a generic fork, headset, stem and handlebar.

    Set changes.suspension to {"travel_mm": 100, "compression_mm": 20}
    to study a static telescopic fork. Compression defaults to zero and is
    measured along the steering axis. Send the whole object when editing it
    or null to return to a rigid fork. Frame fork_length stays the direct
    crown-to-axle distance at full extension. Frame driving dimensions use
    that reference, while assembly.solve returns the selected mounted pose.
    """
    result = native_runtime.run("assembly.front_end", {"document": document, "changes": changes or {}})
    result["front_end"] = native_runtime.run("assembly.solve", {"document": result["document"]})["front_end"]
    return result

@mcp.tool()
def assembly_seating(document: dict, changes: dict | None = None) -> dict:
    """Add or edit a generic saddle and rigid/dropper seatpost.

    Dimensions are in mm, tilt in degrees (positive nose up). Seatpost follows
    the upper seat-tube tangent. Unmeasured insertion clearance remains unknown;
    saddle height is the direct distance from BB to the saddle reference.
    To drive position, set changes.position_control to one of:
    {"mode":"height","height_mm":720}, {"mode":"saddle_xy","x_mm":-200,"z_mm":690},
    or {"mode":"clamp_xy","x_mm":-190,"z_mm":650}. Use null to return to manual exposure.
    X is forward and Z is up from BB. Targets refer to full dropper extension.
    XY modes derive the seat tube chord angle and respect frame and angle locks.
    """
    result = native_runtime.run("assembly.seating", {"document": document, "changes": changes or {}})
    result["seating"] = native_runtime.run("assembly.solve", {"document": result["document"]})["seating"]
    return result

@mcp.tool()
def assembly_drivetrain(document: dict, changes: dict | None = None) -> dict:
    """Add or edit generic drivetrain envelopes and gearing.

    Positive chainline is towards the drive side (-Y); Q-factor measures
    pedal mounting faces. Parts are study proxies, not compatibility data.
    A chainrings or cassette entry may declare outer_diameter_mm for rear stay
    clearance. Use its thickness_mm to cover both faces about the chainline.
    Chainrings may also set bolt_heads with count, bolt_circle_mm,
    head_diameter_mm, inward_projection_mm and optional phase_offset_deg.
    Set changes.sizing to {mode: derailleur|single_speed|belt, extra_pairs,
    belt_pitch_mm, belt_teeth}. The sizing metric estimates discrete links or
    evaluates supplied belt tooth counts and the modeled axle travel.
    Null sizing restores the default derailleur estimate. Set
    changes.rear_derailleur to an object ({} for the generic pose) or null
    to remove it. Pose fields: pitch_gap_mm, cage_length_mm, guide_angle_deg,
    cage_angle_deg, guide_teeth and tension_teeth. The resulting drivetrain
    includes pulley centers and a schematic tangent route in the selected gear.
    changes.front_derailleur accepts {} for a braze-on study, a replacement
    object, or null to remove. Set mount_family (braze_on|clamp|direct),
    mount_height_mm and direct_spacing_mm for the mounting envelope. Cage
    fields: show_cage, swing (radial_and_lateral|lateral), pitch_gap_mm,
    cage_length_mm, cage_width_mm, cage_angle_deg and cage_yaw_deg.
    changes.pedal_fit takes {left: shoe|null, right: shoe|null}. The shoe
    fields include mounting (platform|clipless), length_mm, width_mm,
    height_mm, fore_aft_reference (toe|heel), fore_aft_mm, lateral_offset_mm,
    pitch_deg, yaw_deg and cleat_length_mm, cleat_width_mm, cleat_stack_mm.
    Null pedal_fit removes both study shoes. Resolved toe and heel datums
    are in drivetrain.pedal_fit.feet.
    """
    result = native_runtime.run("assembly.drivetrain", {"document": document, "changes": changes or {}})
    result["drivetrain"] = native_runtime.run("assembly.solve", {"document": result["document"]})["drivetrain"]
    return result

@mcp.tool()
def brake_boss_spacing_check(spacing_mm: StrictFloat | None = None, uncertainty_mm: StrictFloat | None = None,
                             evidence: str | None = None) -> dict:
    """Compare user-declared Shorty Ultimate boss-centre spacing with SRAM's published range.

    Supply symmetric measurement uncertainty and evidence description for a
    within/outside result. Missing or boundary-overlapping evidence is unknown.
    This does not check brake compatibility or modify a project.
    """
    from .brake_evidence import shorty_boss_spacing
    return shorty_boss_spacing(spacing_mm, uncertainty_mm, evidence)


@mcp.tool()
def brake_paul_racer_reach_check(reach_mm: StrictFloat | None = None, uncertainty_mm: StrictFloat | None = None,
                                 evidence: str | None = None) -> dict:
    """Compare the declared Racer Center Mount diagonal reach with the product page.

    Use the centre of the mounting bolt and the top of the pad. The scope
    excludes other Racer variants and does not establish installation fit.
    """
    from .brake_evidence import paul_racer_center_mount_reach
    return paul_racer_center_mount_reach(reach_mm, uncertainty_mm, evidence)


@mcp.tool()
def brake_bolt_projection_check(configuration: str | None = None, bolt_1: BoltProjection | None = None,
                                bolt_2: BoltProjection | None = None) -> dict:
    """Screen declared projection for both SRAM rear direct Flat Mount bolts.

    Select sram_rear_flat_mount_fd0 explicitly. Measure along each bolt axis
    from the caliper-side boss mating face to the seated threaded bolt tip,
    positive toward the caliper. Supply symmetric uncertainty and evidence for each bolt.
    The result compares projection only and does not modify the project.
    """
    return flat_mount_bolt_projection(configuration, bolt_1, bolt_2)


@mcp.tool()
def brake_post_mount_thread_check(configuration: str | None = None, boss_1: CompleteThreadDepth | None = None,
                                  boss_2: CompleteThreadDepth | None = None) -> dict:
    """Compare declared complete thread depth for both SRAM Post Mount bosses.

    Select sram_front_post_mount for the fork or sram_rear_post_mount for the
    frame. Supply complete thread depth, symmetric uncertainty and evidence.
    The result screens that dimension only and does not modify the project.
    """
    return post_mount_complete_thread_depth(configuration, boss_1, boss_2)


@mcp.tool()
def brake_rear_flat_mount_height(rotor_diameter_mm: RearFlatMountRotor,
                                 datums: RearFlatMountHeightDatums) -> dict:
    """Measure rear Flat Mount dimension A from declared axle and mating-face datums.

    Applies to the SRAM rear Flat Mount thru-bolt frame drawing. Reports the
    signed distance and nominal deviation for each face. The drawing supplies
    no explicit tolerance on A.
    """
    return rear_flat_mount_height(rotor_diameter_mm, datums)


@mcp.tool()
def brake_rear_flat_mount_thickness(nominal_thickness_mm: RearFlatMountThickness,
                                    datums: RearFlatMountThicknessDatums) -> dict:
    """Compare two measured rear Flat Mount frame boss thicknesses.

    Select the common design nominal from SRAM section Z–Z. For each boss,
    declare its two opposed seating planes and thickness uncertainty. Bolt
    selection, engagement and installation safety are outside this check.
    """
    return rear_flat_mount_thickness(nominal_thickness_mm, datums)


@mcp.tool()
def brake_rear_flat_mount_lateral(hub_spacing_mm: RearFlatMountHubSpacing,
                                  datums: RearFlatMountLateralDatums) -> dict:
    """Measure rear Flat Mount dimension C from a dropout face and slot axes.

    Select the exact SRAM hub spacing row. Report the signed distances and
    nominal deviations. Dimension C does not establish the rotor position.
    """
    return rear_flat_mount_lateral(hub_spacing_mm, datums)


@mcp.tool()
def brake_front_flat_thru_slots(datums: FrontFlatThruSlots) -> dict:
    """Compare declared slot cross-section measurements on the SRAM thru-bolt fork."""
    return front_flat_thru_slots(datums)


@mcp.tool()
def brake_front_flat_mount_bracket(rotor_pair: FrontFlatMountBracketRow, datums: FrontFlatMountBracketDatums) -> dict:
    """Report nominal A/B deviations for the selected SRAM front-bracket fork row.

    Declare the axle, two outward bracket mating planes and the lower bore
    axis. An unavailable or ambiguous lower bore leaves B unknown. Optionally
    declare the brake-side dropout seating plane and upper bore for lateral
    offsets. Complete thread depths require separate declared measurements.
    The measurements do not establish fit or manufacturing conformance.
    """
    return front_flat_mount_bracket(rotor_pair, datums)


@mcp.tool()
def brake_rear_flat_mount_report(request: RearFlatMountReportInput) -> dict:
    """Review rear Flat Mount dimensions A, C, slot spacing and boss thickness.

    Use one coordinate system and one selected hub, rotor and boss nominal.
    Returns per-dimension evidence and gaps, without an overall fit verdict.
    """
    return rear_flat_mount_interface_report(request)


@mcp.tool()
def brake_is_rear_mount_report(request: RearISMountReportInput) -> dict:
    """Compare declared dimensions of Shimano C-074 rear IS mount lugs M and N.

    Select the actual seat-stay or chainstay drawing and hub family. Supply
    measured values, symmetric uncertainty, and evidence. This dimension
    check optionally reports angle I against C-077 separately from the
    linear dimensions. Caliper clearance and installation safety are separate.
    """
    return rear_is_mount_interface_report(request)


@mcp.tool()
def brake_is_fork_hole_check(configuration: str | None = None, spacing: ForkMountDimension | None = None,
                             upper_bore: ForkMountDimension | None = None,
                             lower_bore: ForkMountDimension | None = None) -> dict:
    """Compare declared centre spacing and both bore diameters for the SRAM IS fork mount.

    Select sram_is_fork_mount explicitly. Supply measurements, symmetric uncertainty
    and evidence. The check covers the three dimensions only.
    """
    return is_fork_hole_dimensions(configuration, spacing, upper_bore, lower_bore)


@mcp.tool()
def brake_is_fork_thickness_check(configuration: str | None = None, upper_lug: ForkMountDimension | None = None,
                                  lower_lug: ForkMountDimension | None = None) -> dict:
    """Compare declared IS fork lug thicknesses with the SRAM drawing.

    Select sram_is_fork_mount and measure each lug between opposing faces,
    parallel to its bolt-hole axis. Supply uncertainty and evidence for each.
    This checks only those dimensions, not complete brake compatibility.
    """
    return is_fork_lug_thickness(configuration, upper_lug, lower_lug)


@mcp.tool()
def brake_is_fork_axle_check(configuration: str | None = None, datums: ISForkAxleDatums | None = None) -> dict:
    """Screen two declared fork bore axes against the axle-relative SRAM IS drawing.

    Select sram_is_fork_mount. Provide measured wheel and bore axes in one
    coordinate system, projected distance uncertainty and evidence. Nominal
    generic study markers do not establish a physical fork datum.
    """
    return is_fork_axle_datum(configuration, datums)


@mcp.tool()
def brake_post_mount_lateral_check(configuration: str | None = None, hub_standard: str | None = None,
                                  offset_mm: StrictFloat | None = None, uncertainty_mm: StrictFloat | None = None,
                                  evidence: str | None = None) -> dict:
    """Compare the declared rear Post Mount lateral dimension X to SRAM's nominal value.

    Select sram_rear_post_mount and the exact published hub row. The signed
    offset is measured from the dropout face to the pattern centreline,
    positive on the side shown in section Y-Y. The result is not a fit verdict.
    """
    return post_mount_lateral_datum(configuration, hub_standard, offset_mm, uncertainty_mm, evidence)


@mcp.tool()
def brake_zipp_rotor_seat_check(configuration: str | None = None, hub_standard: str | None = None,
                               offset_mm: StrictFloat | None = None, uncertainty_mm: StrictFloat | None = None,
                               evidence: str | None = None) -> dict:
    """Compare Zipp rear six-bolt hub dimension D with the published tolerance.

    Select zipp_rear_iso_6_bolt and the exact hub row. Measure from the
    brake-side dropout contact face to the rotor seating face, positive
    inward. This is a dimensional comparison of the hub face only.
    """
    return zipp_rear_rotor_seat(configuration, hub_standard, offset_mm, uncertainty_mm, evidence)


@mcp.tool()
def assembly_brakes(document: dict, changes: dict | None = None) -> dict:
    """Add or edit disc or rim brake study envelopes by wheel.

    Empty changes install generic defaults on both wheels if no brakes exist.
    Pass front and/or rear objects with changed fields, or null to remove a side.
    Disc is implicit in legacy files. Explicit kind disc or rim switches type.
    Disc mount families: flat_mount, flat_thru (front only), post_mount, is_mount.
    Rim uses mount_family central or cantilever. Set angle_deg, mount_radius_mm,
    mount_setback_mm, boss_spacing_mm, pad_drop_mm, pad_gap_mm, pad_height_mm
    and pad_length_mm. The result includes shoe centers, fastener references,
    signed radial reach and alignment to the geometric rim band.
    For a rear central rim brake, bridge_mount accepts bridge (seat_bridge or
    chain_bridge), body_side (positive or negative) and optional hardware
    measurements for the stud and recessed nut. An optional hardware.nut_shape
    with head_height_mm, bore_diameter_mm and bore_kind (through or blind)
    creates a nominal nut solid. A blind bore also needs nut_bore_depth_mm.
    Pass bridge_mount=null to restore wheel-relative placement.
    Rotor inset is inboard from the left hub face. The caliper angle is measured
    from forward (+X) towards up (+Z). Bolt pitch is nominal; fit is not evaluated.
    """
    result = native_runtime.run("assembly.brakes", {"document": document, "changes": changes or {}})
    result["brakes"] = native_runtime.run("assembly.solve", {"document": result["document"]})["brakes"]
    return result


@mcp.tool()
def assembly_mass_properties(document: dict, changes: dict | None = None) -> dict:
    """Add or edit explicit mass evidence and return the resulting analysis.

    Mass and centers must be sourced; generic CAD proxies are not physical mass.
    Optional ground_uncertainty contains front_axle_xz_mm, rear_axle_xz_mm,
    front_radius_mm, rear_radius_mm and source. Null clears the declared bounds.
    The report covers only its listed inventory, not an automatically complete bike.
    """
    result = native_runtime.run("assembly.mass_properties", {"document": document, "changes": changes or {}})
    result["mass_properties"] = native_runtime.run("assembly.solve", {"document": result["document"]})["mass_properties"]
    return result

@mcp.tool()
def project_wizard(action: Literal['start', 'resume', 'update', 'confirm'],
                   draft: dict | None = None, answers: dict | None = None,
                   move: Literal['stay', 'next', 'back'] = 'stay', version: Literal[1, 2] = 1) -> dict:
    """Start, inspect, update or confirm a portable new-project wizard draft.

    Version 1 (default) asks preset, wheels and geometry. Version 2 is the bike wizard:
    use (road, gravel, mtb, city, minivelo, tandem, long_john), optional road_setup
    (frame or equipped), topology, optional body
    measurements in mm (body_*_mm with body_provenance; stored as rider.body_measurements,
    never converted), optional avatar joint-centre lengths (rider-direct), a declared
    posture preference that changes no angle or geometry, and review. `version` only matters for `start`;
    other actions follow the draft's `wizard_version`. `confirm` returns a document and,
    for tandem or long_john, `summary.special_study` names the study to open next.
    """
    from .project_wizard import wizard_action
    return wizard_action(action, draft, answers, move, version)


@mcp.tool()
def project_size_run(document: dict, action: Literal["preview", "apply", "activate", "single"],
                     rules: dict | None = None, selected: list[int] | None = None,
                     expected: dict | None = None, id: int | None = None) -> dict:
    """Preview or apply an editable size family without writing files.

    Use rules.base, smaller and larger, a starter source or down and up
    increments [stack, reach, seat length] in mm. Optional height, height_step,
    group (male or female), clearance and rows keyed by signed size id control
    checks and overrides. The base is 0. For apply, repeat the preview inputs
    with its expected revisions and the selected non-base ids. Activate by id.
    Single returns the active size without its family.
    """
    payload = {"document": document, "action": action, "rules": rules,
               "selected": selected, "expected": expected, "id": id}
    return native_runtime.run("project.size_run", {k: v for k, v in payload.items() if v is not None})


@mcp.tool()
def project_use_variant(document: dict, target: Literal['gravel', 'touring'],
                        gravel_tires: bool = False, front_fender: bool = False,
                        rear_fender: bool = False, rear_rack: bool = False) -> dict:
    """Preview a variant of an ordinary bike and return its independent document.

    Frame dimensions, existing equipment and locks are retained. The optional
    Gravel preset tires require matching rim diameters and replace the associated
    tire or whole-wheel preset links only where tire dimensions change. Touring
    can add each missing mudguard and the rear rack using nominal editor defaults.
    Before and after values describe study envelopes. Store the returned document
    separately to keep the original version.
    """
    return native_runtime.run("project.use_variant", {"document": document, "options": {
        "target": target, "gravel_tires": gravel_tires, "front_fender": front_fender,
        "rear_fender": rear_fender, "rear_rack": rear_rack,
    }})


@mcp.tool()
def project_new(preset: str = "blank", name: str | None = None) -> dict:
    """Create a versioned project with explicit assumed provenance."""
    result = native_runtime.run("project.new", {"preset": preset, "name": name})
    result["controls"] = native_runtime.preview(result["document"])["controls"]
    return result

_GeometryDocument = SpecDocument | AssemblyDocument
_geometry_document_schema = Draft202012Validator(TypeAdapter(_GeometryDocument).json_schema())


def _validate_geometry_document(value):
    # Validate the advertised input shape without applying Python defaults or
    # serializing its nested models. The core normalizes the original document.
    if not _geometry_document_schema.is_valid(value):
        raise PublicInputError('Check the saved document fields and their types.')
    return value


GeometryDocumentInput = Annotated[
    dict[str, Any] | _GeometryDocument,
    PlainValidator(_validate_geometry_document, json_schema_input_type=_GeometryDocument),
]


@mcp.tool()
def project_geometry(document: GeometryDocumentInput, mode: str | None = None, values: dict[str, Any] | None = None,
                     changes: dict | None = None, constraints: dict | None = None,
                     seating_changes: dict | None = None, drivetrain_changes: dict | None = None,
                     front_end_changes: dict | None = None, brake_changes: dict | None = None,
                     wheel_changes: dict | None = None,
                     member_materials: Annotated[dict[Literal['head_tube','chain_left','chain_drive','seat_left','seat_drive','chain_bridge','seat_bridge','steering_column'], Literal['steel','aluminium','titanium','carbon']] | None, Field(title='Member Materials', description='Per-member material choices for the head tube and the stays. Omission leaves selections alone; a supplied object replaces the map; {} clears it. Naming a tube the frame does not have is refused.')] = None) -> dict:
    """Edit a frame or assembled bicycle and its persistent locks atomically.

    Pass the complete latest document returned by a project/assembly tool.
    Returns a proposed document and controls without modifying files or CAD.
    For a tapered head tube, changes.head_od is the lower outside diameter
    and changes.head_upper_od is the upper outside diameter in mm. Set the
    latter to null to use the lower diameter throughout. The bore is constant.
    To add an external seat-tube sleeve, set changes.seat_sleeve to
    {"length_mm": 60, "wall_mm": 1.5, "setback_mm": 8, "radial_gap_mm": 0.2}.
    This locates the upper sleeve from the seat-tube top. Use
    changes.seat_sleeve_lower with the same fields to locate a separate sleeve
    along the lower straight segment, measured from the BB center.
    The last two fields default to zero. Set the sleeve to null to remove it.
    For rear tire clearance, use mode="reach_stack" and values containing reach,
    stack and rear_wheel_gap (mm). This solves chainstay from the side-view gap
    to the BB shell and a round, oval, rectangular or aero seat tube,
    including variable sections and rotation. Combine rear_wheel_gap with
    bb_height, or with pedal_axle_height for an assembly with a drivetrain.
    Later edits retain the gap from the latest document unless you supply a
    new target or change the rear mode, including when using bb_drop. Select
    a direct rear control before moving the axle independently. For mounted
    wheels, use wheel_changes with front or rear edits such as tire_height_mm.
    With the standard seat tube, pair values.rear_axle_to_seat_tube (mm)
    with chainstay or rear_horizontal. This drives the bend offset from the
    perpendicular distance to the extended rear edge of the upper straight.
    The rear modes rear_axle_seat_direct and rear_axle_seat_horizontal retain
    that distance on subsequent edits. Saddle or clamp XY can be paired
    with this rear control using an independent front mode such as reach_stack.
    Manual and radial saddle positioning also work. For a bend change use
    a front control independent of saddle-to-handlebar distance.
    For an assembly with seating, use seating_changes to edit the position_control
    described by assembly_seating in the same transaction as frame dimensions.
    With a mounted drivetrain, values.pedal_axle_height drives BB drop from the
    pedal axle's lowest height above ground (mm). Omit it in later edits to keep
    the active height, including when updating crank_length_mm via drivetrain_changes.
    With a mounted cockpit, mode="handlebar_xy" and values containing handlebar_x
    and handlebar_z (mm) drive the bar clamp center from the BB in frame coordinates.
    Omit the pair in subsequent edits to preserve it, including via front_end_changes.
    With seating mounted as well, mode="handlebar_distances" uses bb_to_handlebar
    and saddle_to_handlebar (mm) to the same clamp center. The saddle reference
    is the configured point at full extension. Omit the pair to preserve both lengths.
    With a cockpit, mode="hand_polar" takes bb_to_hands (mm) and
    bb_to_hands_angle (degrees above frame +X) in the side plane. Omit the pair
    to preserve the hand point when changing bar, stem or contact settings.
    Set drop_hand_position (tops/hoods/drops) and hand_offset_x_mm/hand_offset_z_mm
    via front_end_changes. Flat bars use the grip reference.
    """
    saved = document if isinstance(document, dict) else document.model_dump(mode="json")
    payload = {"document": saved, "mode": mode,
               "values": values, "changes": changes, "constraints": constraints}
    if seating_changes is not None:
        payload["seating_changes"] = seating_changes
    if drivetrain_changes is not None:
        payload["drivetrain_changes"] = drivetrain_changes
    if front_end_changes is not None:
        payload["front_end_changes"] = front_end_changes
    if brake_changes is not None:
        payload["brake_changes"] = brake_changes
    if wheel_changes is not None:
        payload["wheel_changes"] = wheel_changes
    if member_materials is not None:
        payload["member_materials"] = member_materials
    result = native_runtime.run("project.geometry", payload)
    result["controls"] = native_runtime.preview(result["document"])["controls"]
    return result

@mcp.tool()
def catalog_search(query: str = '', kind: str | None = None,
                   dimensions: list[DimensionFilter] | None = None,
                   interface: str | None = None, geometry_status: str | None = None,
                   geometry_quality: str | None = None) -> dict:
    """Find sourced tube/component records. Kinds: tube, frame, fork, handlebar, headset, yoke, dropout, brake_lever, brake_rotor, rim_brake_caliper, disc_brake_caliper, hub, crankset, bb_shell, stem, seatpost, cassette, internal_drive, belt, belt_sprocket, front_derailleur, rear_derailleur."""
    return {'records':search(query,kind,dimensions,interface,geometry_status,geometry_quality),
            'units':load_catalog()['units'], 'compatibility':'not_evaluated'}

@mcp.tool()
def catalog_validate(payload: dict) -> dict:
    """Validate a candidate catalog without installing it or changing CAD."""
    catalog = Catalog.model_validate(payload)
    return {'valid': True, 'components': len(catalog.components), 'tubes': len(catalog.tubes),
            'sources': len(catalog.sources)}

@mcp.tool()
def catalog_sources() -> dict:
    """Source URLs, PDF checksum, curation policy and known provenance limits."""
    c=load_catalog()
    return {'sources':c['sources'],'curation':c['curation'],
            'tube_counts_by_source':c['tube_counts_by_source'],
            'bent_stay_counts_by_source':c.get('bent_stay_counts_by_source')}


@mcp.tool()
def catalog_manifest() -> dict:
    """Return reproducible catalog and source fingerprints; no network/source verification is implied."""
    from .catalog import catalog_manifest as manifest
    return manifest()


@mcp.tool()
def catalog_source_verify(source_id: str, content_base64: str, catalog: dict | None = None) -> dict:
    """Compare supplied source bytes with a recorded hash, without fetching URLs or reading host paths."""
    from .catalog import verify_source_bytes
    return verify_source_bytes(source_id, _supplied_bytes(content_base64), catalog)


@mcp.tool()
def tube_cut(code: str, length: float, trim_start: float = 0, reverse: bool = False) -> dict:
    """Clip a tube's real stock profile without scaling butting; zero is the painted end unless reversed."""
    return native_runtime.run("tube.cut", {"code": code, "length": length, "trim_start": trim_start, "reverse": reverse})

@mcp.tool()
def frame_workshop(document: dict, origin: Literal['bb', 'rear_axle'] = 'bb', tilt_deg: float = 0,
                   head_lower_extension_mm: float = 0, head_upper_extension_mm: float = 0,
                   head_allowance_mm: tuple[float, float] = (0, 0), bb_allowance_mm: tuple[float, float] = (0, 0),
                   stock: dict | None = None,
                   output: Literal['report', 'fixture_csv', 'cutlist_csv', 'inspection_csv', 'drilling_csv', 'stock_csv'] = 'report') -> dict:
    """Calculate read-only frame fixture coordinates and cut-list lengths. Positive tilt raises the front and positive extensions move outward.
    The report also names the bottom bracket shell standard and lists the feature holes to drill (bosses and ports, shell holes included).
    joints is the joint sheet: method, parameters, filler alloy, material diagnostics and fabrication notes per joint.
    fillers gives each fillet's or bead's nominal volume and filler mass, and their total (projects that set joining).
    member_masses gives the canonical mass report for the head tube, stays, bridges and Long John steering column, with stock conflicts and exclusions.
    head_allowance_mm (top, bottom) and bb_allowance_mm (left, drive) add facing stock to those cut lengths; finished lengths stay.
    stock ({"kerf_mm", "pieces": [{"spec", "length_mm", "quantity", "location"}]}) sets the saw kerf and the pieces in hand for
    stock_plan: one row per stock piece with its cuts and offcut; butted stock keeps its trims and orientation. Nothing is reserved."""
    from .core_payloads import workshop_allowance
    result = native_runtime.run('frame.workshop', {'document':document,'setup':{
        'origin':origin,'tilt_deg':tilt_deg,
        'head_lower_extension_mm':head_lower_extension_mm,'head_upper_extension_mm':head_upper_extension_mm,
        **workshop_allowance(head_allowance_mm, bb_allowance_mm)}, 'fillers':True, **({'stock':stock} if stock else {})})
    if output != 'report':
        return {'format':'csv','filename':output.replace('_csv','')+'.csv','csv':result[output]}
    for key in ('fixture_csv', 'cutlist_csv', 'inspection_csv', 'drilling_csv', 'stock_csv'):
        result.pop(key)
    return result


@mcp.tool()
def frame_miter_cnc(document: dict, joint: MiterCncJoint,
                    machine: dict, head_diameters_mm: tuple[StrictFloat, StrictFloat] | None = None,
                    end_joint: MiterCncJoint | None = None) -> dict:
    """Simulate round tube miters in a shared X/A datum. For paired ends, machine.drill optionally adds a separate boss drilling backplot."""
    payload = {'document':document, 'joint':joint, 'machine':machine}
    if head_diameters_mm is not None:
        payload['head_diameters_mm'] = list(head_diameters_mm)
    if end_joint is not None:
        payload['end_joint'] = end_joint
    return native_runtime.run('frame.miter_cnc', payload)


@mcp.tool()
def frame_miter(document: dict, joint: MiterStudyJoint,
                head_diameters_mm: tuple[float, float] | None = None,
                output: Literal['summary', 'svg', 'pdf', 'dxf', 'profile'] = 'summary',
                paper: Literal['a4', 'a3', 'letter'] | None = None) -> dict:
    """Study a straight round, elliptical or linearly tapered round source joint.

    Request a template or sampled profile. PDF defaults to A4. Head diameters
    are lower then upper. Complete head joints include local edge diameters
    and a geometric precut reference when all contact is lateral. For a
    declared rear triangle, choose the front joint or a dropout joint with a
    measured hood cylinder on that side or a flange sector on the stay.
    Rear bridges support straight stays, circular arcs and tangent line-arc joins.
    Curved bridge stock has a sampled 3D profile without a flat template.
    """
    payload = {'document': document, 'joint': joint}
    if head_diameters_mm is not None:
        payload['head_diameters_mm'] = list(head_diameters_mm)
    if output in ('pdf', 'dxf'):
        payload['template_format'] = output
    elif output == 'svg':
        # A drawing to print: refused, not left empty, when its captions do not fit.
        payload['include_template_geometry'] = True
    if paper is not None:
        if output != 'pdf':
            raise PublicInputError('Paper size applies only to PDF templates.')
        payload['paper'] = paper
    result = native_runtime.run('frame.miter', payload)
    result.pop('template_geometry', None)
    result['template_available'] = result['template_svg'] is not None
    if output != 'profile':
        result.pop('samples')
    if output != 'svg':
        result.pop('template_svg')
    return result


@mcp.tool()
def frame_solve(spec: FrameSpec) -> dict:
    """Solve centreline points and tube cuts, without modifying SolidCraft."""
    return native_runtime.run("frame.solve", {"document": spec.model_dump(mode="json")})

@mcp.tool()
def project_annotations(document: dict, annotations: AnnotationList) -> dict:
    """Replace the side-view annotation list. An empty list removes all annotations."""
    return native_runtime.run("project.annotations", {
        "document":document, "annotations":[item.model_dump(mode="json") for item in annotations],
    })


@mcp.tool()
def drawing_sheet(document: dict, view: Literal["side", "top", "seat_plan", "cockpit"] = "side",
                  paper: Literal["a4", "a3", "letter"] = "a4",
                  orientation: Literal["landscape", "portrait"] = "landscape",
                  scale: int | None = None, units: Literal["mm", "in"] = "mm",
                  title: str = "", subtitle: str = "", grid: bool = False,
                  font: Literal["sans", "mono"] = "sans", language: Literal["it", "en", "de", "es", "fr", "pt"] = "it",
                  template: dict | None = None, components: list[str] | None = None) -> dict:
    """Render a physical SVG sheet with revision and a 50 mm ruler. A Studio sheet template supplies all layout settings."""
    settings = native_runtime.require_sheet_template(template) if template is not None else dict(
        paper=paper, orientation=orientation, scale=scale, units=units, title=title,
        subtitle=subtitle, grid=grid, font=font, language=language,
    )
    return native_runtime.drawing_sheet(document, view, components=components, **settings)


@mcp.tool()
def drawing_dxf(document: dict, view: Literal["side", "top", "seat_plan", "cockpit"] = "side",
                components: list[str] | None = None) -> dict:
    """Export the resolved view as metric 1:1 DXF linework with its project revision."""
    return native_runtime.drawing_dxf(document, view, components=components)


@mcp.tool()
def component_bom(document: dict, components: list[str]) -> dict:
    """Export only the selected assembly inventory rows as CSV. Use component IDs or group:<id>."""
    return {"filename":"bikecraft-components.csv", "content_type":"text/csv",
            "csv":native_runtime.component_bom(document, components)}


@mcp.tool()
def drawing_pdf(pages: list[dict]) -> dict:
    """Export 1–20 ordered vector PDF pages. Each page has document, optional view, and optional drawing_sheet settings."""
    return native_runtime.drawing_pdf(pages)


@mcp.tool()
def drawing_batch(pages: list[dict], format: Literal["svg", "pdf"] = "svg") -> dict:
    """Export 1–20 separate drawings in a ZIP. Each entry has document, optional view, settings and label."""
    return native_runtime.drawing_batch(pages, format)


@mcp.tool()
def construction_fields() -> dict:
    """List construction CSV field IDs, units, groups and default selection."""
    return native_runtime.construction_fields()


@mcp.tool()
def construction_table(documents: list[dict], fields: list[str] | None = None) -> dict:
    """Export construction measurements for 1–1000 projects. Optional field IDs select columns in order. Returns CSV and structured rows."""
    return native_runtime.construction_table(documents, fields)


@mcp.tool()
def drawing_compare(current: dict, reference: dict | None = None,
                    anchor: Literal["bb", "rear_axle", "front_axle", "head_top"] = "bb",
                    language: Literal["it", "en", "de", "es", "fr", "pt"] | None = None) -> dict:
    """Return side-view layers and datum points. A reference also yields aligned SVG and CSV with revision IDs and optionally localized labels."""
    return native_runtime.drawing_compare(current, reference, anchor, language=language)


@mcp.tool()
def photo_calibration(image_size_px: tuple[int, int],
                      source_points_px: tuple[tuple[float, float], tuple[float, float]],
                      target_points_mm: tuple[tuple[float, float], tuple[float, float]],
                      language: Literal["it", "en", "de", "es", "fr", "pt"] | None = None) -> dict:
    """Calibrate a photo overlay from two pixel pairs and two X/Z coordinates in millimetres. Returns a 2D similarity matrix for SVG."""
    return native_runtime.photo_calibration(image_size_px, source_points_px, target_points_mm, language=language)


@mcp.tool()
def morph_gif(start: dict, end: dict, frame_count: int = 12,
              alignment: Literal["bb", "rear_wheel", "center"] = "bb",
              width_px: int = 800, delay_ms: int = 120, repeat: bool = True,
              boomerang: bool = False, language: Literal["it", "en", "de", "es", "fr", "pt"] | None = None) -> dict:
    """Solve intermediate side views between compatible projects and return an animated GIF in Base64."""
    return native_runtime.morph_gif(start, end, frame_count=frame_count, alignment=alignment,
        width_px=width_px, delay_ms=delay_ms, repeat=repeat, boomerang=boomerang, language=language)


@mcp.tool()
def steering_gif(document: dict, from_deg: float, to_deg: float, analysis: Literal["front", "toe"] = "front",
                 frame_count: int = 12, width_px: int = 800, delay_ms: int = 120,
                 repeat: bool = True, boomerang: bool = False) -> dict:
    """Export actual steering poses from a fixed top camera to a GIF in Base64."""
    return native_runtime.steering_gif(document, from_deg, to_deg, analysis=analysis,
        frame_count=frame_count,width_px=width_px,delay_ms=delay_ms,repeat=repeat,boomerang=boomerang)


@mcp.tool()
def rider_gif(document: dict, configuration: dict | None = None,
              phase_deg: StrictFloat | None = None, frame_count: int = 36,
              width_px: int = 640, delay_ms: int = 140, repeat: bool = True) -> dict:
    """Export one forward pedal revolution with a fixed side camera as a Base64 GIF."""
    return native_runtime.rider_gif(document, configuration=configuration, phase_deg=phase_deg,
        frame_count=frame_count, width_px=width_px, delay_ms=delay_ms, repeat=repeat)


@mcp.tool()
def drawing_image(document: dict, view: Literal["side", "top", "seat_plan", "cockpit"] = "side",
                  format: Literal["png", "jpg", "bmp"] = "png",
                  width_px: int | None = None, dpi: int | None = None,
                  settings: dict | None = None, components: list[str] | None = None) -> dict:
    """Export a drawing image in Base64. Use width_px for a whole view, or provide drawing_sheet settings (even {}) and optional dpi for a physical sheet."""
    return native_runtime.drawing_image(document, view, format, width_px=width_px, dpi=dpi, settings=settings, components=components)


@mcp.tool()
def project_review(document: dict) -> dict:
    """Return Studio's read-only review findings for the saved project. An empty list is not a fit check."""
    return native_runtime.preview(document)["project_review"]


@mcp.tool()
def project_drawing(document: dict, view: Literal["side", "top", "seat_plan", "cockpit"] = "side",
                    chainline: Literal["active", "mean"] | None = None) -> dict:
    """Render the project as SVG. The top view can include the active or mean chainline."""
    result = native_runtime.preview(document, view, chainline=chainline)
    return {"view":view,"svg":result["svg"],"drawing":result["drawing"]}


@mcp.tool()
def frame_draw(spec: FrameSpec, view: str = 'side') -> dict:
    """Render a scale-preserving SVG profile (side) or rear triangle (top), using the CAD geometry."""
    return {'view':view,'svg':native_runtime.preview(spec.model_dump(mode='json'),view)['svg']}

@mcp.tool()
def assembly_solve(document: AssemblyDocument) -> dict:
    """Resolve a saved assembly's wheels, axle references, ground contacts and component fit studies.

    With a declared rear triangle, see geometry.rear_triangle.clearance.rows.
    crank_sweep rows check the full rotation of each generic crank arm.
    sprocket_outer_envelope rows use the declared sprocket diameter and thickness.
    chainring_bolt_sweep rows check the declared heads through a full revolution.
    """
    return native_runtime.run("assembly.solve", {"document": document.model_dump(mode="json")})

@mcp.tool()
def assembly_draw(document: AssemblyDocument, view: str = 'side') -> dict:
    """Draw the side view, either stay plane, or the cockpit plan with an attached front end."""
    return {'view':view,'svg':native_runtime.preview(document.model_dump(mode='json'),view)['svg']}

@mcp.tool()
async def tube_interior_check(bundle: str, role: Literal['top_tube','down_tube','seat_tube'],
                              fraction: float = .5) -> dict:
    """Check one section of a verified CAD bundle using isolated native and STEP copies."""
    from .tube_interior import verify_tube_interior
    return await verify_tube_interior(Path(bundle),role,fraction)


@mcp.tool()
async def tube_interior_check_stations(bundle: str, role: Literal['top_tube','down_tube','seat_tube'],
                                       fractions: list[float]) -> dict:
    """Check 1–8 sections independently; unverified sections are not measurements or a global minimum."""
    from .tube_interior import verify_tube_interior_stations
    return await verify_tube_interior_stations(Path(bundle),role,fractions)


@mcp.tool()
async def freecad_build(document: dict) -> dict:
    """Build a verified FreeCAD frame, supported assembly, or saved nominal tandem or long-john study without bucket."""
    from .freecad_export import build_new_freecad
    return await asyncio.to_thread(build_new_freecad, document, output_root())


@mcp.tool()
async def freecad_step(document: dict) -> dict:
    """Export verified solid geometry as STEP via local FreeCAD, without datums or sketches."""
    from .freecad_export import build_new_freecad_step
    return await asyncio.to_thread(build_new_freecad_step, document, output_root())


@mcp.tool()
async def assembly_build(document: AssemblyDocument, miter_joints: MiterJoints | None = None) -> dict:
    """Export a new SolidCraft and STEP assembly with dimensional checks."""
    return await build_assembly(document, miter_joints=miter_joints)

@mcp.tool()
def frame_plan(spec: FrameSpec, miter_joints: MiterJoints | None = None) -> dict:
    """Preview deterministic SolidCraft commands and limitations; no CAD changes."""
    return compile_frame(spec, miter_joints=miter_joints)

@mcp.tool()
async def frame_build(spec: FrameSpec, miter_joints: MiterJoints | None = None) -> dict:
    """Build a NEW isolated frame document, STEP and validation reports in the configured output directory."""
    return await build_frame(spec, miter_joints=miter_joints)

@mcp.tool()
def catalog_export_database() -> dict:
    """Create a fresh SQLite snapshot of the curated catalog without overwriting files."""
    root=output_root(); root.mkdir(parents=True,exist_ok=True)
    folder=Path(tempfile.mkdtemp(prefix='catalog-',dir=root))
    return export_sqlite(folder/'components.sqlite')


@mcp.tool()
def geometry_import_bcad(bcad_text: str, preset: str, name: str | None = None) -> dict:
    """Preview supported frame controls from a UTF-8 .bcad properties file.

    Choose an explicit BikeCraft preset for unmapped fields. Returns a native
    document, original property names and numbers, source version and hash,
    assumed fields and warnings. The input is not executed or transmitted.
    """
    from .bcad import import_bcad
    return import_bcad(bcad_text, preset, name)


@mcp.tool()
def geometry_import_bikegeocalc(source: str, kind: Literal['file', 'link']) -> dict:
    """Preview a new BikeCraft project from a geometry calculator export or share link.

    Supply the UTF-8 JSON contents for kind='file' or a full share URL for
    kind='link'. Returns the document and a review of imported, derived and
    assumed dimensions. Share links are decoded locally.
    """
    from .bikegeocalc import import_bikegeocalc
    return import_bikegeocalc(source, kind)


@mcp.tool()
def geometry_import_csv(csv_text: str, column_map: dict[str,str], row: int = 0, delimiter: str = ",") -> dict:
    """Import a tabular CSV using explicit column-to-field mapping, mm and degrees. Does not parse .bcad files."""
    return import_geometry_csv(csv_text,column_map,row,delimiter)


@mcp.tool()
def frame_connectivity(document: dict) -> dict:
    """Report nominal modeled-frame connections and abstract datums; not physical joints or structural validation."""
    return native_runtime.run("frame.connectivity", {"document": document})

@mcp.tool()
def frame_to_graph(document: dict) -> dict:
    """Derive a general kind-graph document from a saved frame with straight uniform round tubes. Unrepresentable geometry (butted or bent tubes, taper, sleeves, rear triangle, joints) is refused with every reason; rear-stay proxies are listed as excluded. Nominal only."""
    return _frame_to_graph(document)


@mcp.tool()
def project_connectivity(document: dict, kind: HostConnectivityKind | None = None,
                         configuration: dict | None = None, handlebar_deg: float | None = None) -> dict:
    """Get the nominal graph for a frame, assembly or saved study. Saved studies select their own kind and options. Frame, tandem and bakfiets include the common nominal_graph view."""
    payload = {"document": document}
    if kind is not None:
        payload["kind"] = kind
    if configuration is not None:
        payload["configuration"] = configuration
    if handlebar_deg is not None:
        payload["handlebar_deg"] = handlebar_deg
    return query_project_connectivity(payload)


@mcp.tool()
def frame_interfaces(spec: FrameSpec) -> dict:
    """Get named assembly datums, axes and explicit provenance limits for a frame."""
    return native_runtime.run("frame.interfaces", {"document": spec.model_dump(mode="json")})

@mcp.tool()
def component_place(request: PlacementRequest) -> dict:
    """Compute a rigid local-to-parent placement between two datums. Does not certify compatibility or modify CAD."""
    return native_runtime.run("component.place", {"request": request.model_dump(mode="json")})


@mcp.tool()
def spec_normalize(payload: dict) -> dict:
    """Validate/migrate a legacy or v1 specification, making units, conventions and assumptions explicit."""
    return native_runtime.run("document.normalize", {"document": payload})

@mcp.tool()
def spec_compare(before: dict, after: dict) -> dict:
    """Compare geometry and evidence independently; refuses unsupported versions or units."""
    return native_runtime.run("document.compare", {"before": before, "after": after})

@mcp.tool()
async def document_build(document: SpecDocument, miter_joints: MiterJoints | None = None) -> dict:
    """Build a versioned document through SolidCraft and preserve its evidence beside the artifacts."""
    return await build_frame(document.geometry,document=document, miter_joints=miter_joints)


@mcp.tool()
def import_preset_save(preset: CSVImportPreset) -> dict:
    """Persist a validated CSV recipe by content hash; identical saves reuse the same ID."""
    return save_preset(preset)

@mcp.tool()
def import_preset_list() -> dict:
    """List saved recipes and report invalid files without silently using them."""
    return list_presets()

@mcp.tool()
def geometry_import_preset(csv_text: str, preset_id: str, rows: list[RowIndex] | None = None) -> dict:
    """Import up to 100 CSV rows using a saved preset with explicit units and angle convention. No CAD mutation."""
    preset = load_preset(preset_id)
    try:
        return import_with_preset(csv_text, preset, rows)
    except CSVInputError:
        # CSV diagnostics can contain user-supplied column names and labels.
        raise PublicInputError('Check the CSV layout, numeric values and row selection against the saved preset.') from None


def main():
    import os
    from .multiuser import MultiUserStore
    from .multiuser_mcp import ArchiveBridge, make_mcp

    origin = os.environ.get('BIKECRAFT_MCP_ORIGIN')
    token_file = os.environ.get('BIKECRAFT_MCP_TOKEN_FILE')
    server = mcp
    if origin or token_file or MultiUserStore().path.exists() or os.environ.get('BIKECRAFT_MULTI_USER') == '1':
        if not origin or not token_file:
            raise SystemExit('Configure BIKECRAFT_MCP_ORIGIN and BIKECRAFT_MCP_TOKEN_FILE for multi-user MCP.')
        try:
            bridge = ArchiveBridge(origin, token_file)
        except (OSError, ValueError):
            raise SystemExit('Check the multi-user MCP origin and the private token file.') from None
        server = make_mcp(bridge, BikeCraftMCP)
    # MCP 1.30 logs incoming frames, unknown tool names and protocol validation
    # errors. SDK shared.session uses the root logger for its diagnostics.
    def safe_session_record(record):
        return not Path(record.pathname).as_posix().endswith('/mcp/shared/session.py')

    def safe_server_record(record):
        return record.levelno == logging.INFO and record.msg == "Processing request of type %s"

    logging.getLogger().addFilter(safe_session_record)
    logging.getLogger('mcp.server.lowlevel.server').addFilter(safe_server_record)
    server.run(transport='stdio')
if __name__=='__main__': main()
