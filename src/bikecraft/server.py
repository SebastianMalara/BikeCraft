"""Domain-level MCP tools; never exposes arbitrary shell or CAD commands."""
import tempfile
from typing import Any
from pathlib import Path
from mcp.server.fastmcp import FastMCP
from .catalog import load_catalog, search, get_tube, trimmed_profile, tube_volume, export_sqlite
from .catalog_schema import Catalog, DimensionFilter
from .geometry import solve
from .assembly import AssemblyDocument, resolve_assembly, load_project, add_front_end
from .drawing import draw_assembly, draw_frame
from .importers import import_geometry_csv
from .models import FrameSpec
from .projects import create_project, list_project_presets, geometry_controls, apply_geometry_controls
from .presets import CSVImportPreset, RowIndex, save_preset, list_presets, load_preset, import_with_preset
from .specifications import SpecDocument, normalize_document, compare_documents
from .interfaces import PlacementRequest, frame_interfaces as solve_interfaces, place_component
from .solidcraft import compile_frame, build_frame, build_assembly, output_root

mcp=FastMCP('BikeCraft',instructions='Bicycle geometry in mm/degrees. Read provenance and limitations. Catalog dimensions are not manufacturing certification. Builds run isolated SolidCraft sessions and preserve existing documents.')

@mcp.tool()
def project_presets() -> dict:
    """List generic editable starting geometries."""
    return {"presets": list_project_presets()}

@mcp.tool()
def assembly_front_end(document: dict, changes: dict | None = None) -> dict:
    """Add a generic fork, headset, stem and flat bar, or edit their dimensions."""
    from .project_edits import apply_project_changes
    assembly = add_front_end(load_project(document))
    assembly = apply_project_changes(assembly, {}, {}, front_end_changes=changes)
    return {"document": assembly.model_dump(mode="json"), "front_end": resolve_assembly(assembly)["front_end"]}

@mcp.tool()
def project_new(preset: str = "blank", name: str | None = None) -> dict:
    """Create a versioned project with explicit assumed provenance."""
    document = create_project(preset, name)
    return {"document": document.model_dump(mode="json"), "controls": geometry_controls(document)}

@mcp.tool()
def project_geometry(document: SpecDocument, mode: str | None = None, values: dict[str, Any] | None = None,
                     changes: dict | None = None, constraints: dict | None = None) -> dict:
    """Apply geometry edits and persistent dimension locks atomically."""
    from .projects import apply_geometry_transaction
    updated = apply_geometry_transaction(document, mode=mode, values=values, changes=changes, constraints=constraints)
    return {"document": updated.model_dump(mode="json"), "controls": geometry_controls(updated)}

@mcp.tool()
def catalog_search(query: str = '', kind: str | None = None,
                   dimensions: list[DimensionFilter] | None = None,
                   interface: str | None = None, geometry_status: str | None = None) -> dict:
    """Find sourced tube/component records. Kinds: tube, frame, fork, handlebar, yoke, dropout."""
    return {'records':search(query,kind,dimensions,interface,geometry_status),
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
    return {'sources':c['sources'],'curation':c['curation']}

@mcp.tool()
def tube_cut(code: str, length: float, trim_start: float = 0, reverse: bool = False) -> dict:
    """Clip a tube's real stock profile without scaling butting; zero is the painted end unless reversed."""
    t=get_tube(code); profile=trimmed_profile(t,length,trim_start,reverse)
    return {'tube':t.model_dump(),'profile_mm':profile,'volume_mm3':tube_volume(t,profile),'trim_end_mm':t.length-trim_start-length}

@mcp.tool()
def frame_solve(spec: FrameSpec) -> dict:
    """Solve centreline points and tube cuts, without modifying SolidCraft."""
    return solve(spec)

@mcp.tool()
def frame_draw(spec: FrameSpec, view: str = 'side') -> dict:
    """Render a scale-preserving SVG profile (side) or rear triangle (top), using the CAD geometry."""
    return {'view':view,'svg':draw_frame(spec,view)}

@mcp.tool()
def assembly_solve(document: AssemblyDocument) -> dict:
    """Resolve wheel profiles, axle references and ground contacts for a saved assembly."""
    return resolve_assembly(document)

@mcp.tool()
def assembly_draw(document: AssemblyDocument, view: str = 'side') -> dict:
    """Draw side, rear top, or cockpit XY plan (requires an attached front end)."""
    return {'view':view,'svg':draw_assembly(document,view)}

@mcp.tool()
async def assembly_build(document: AssemblyDocument) -> dict:
    """Export a new SolidCraft and STEP assembly with dimensional checks."""
    return await build_assembly(document)

@mcp.tool()
def frame_plan(spec: FrameSpec) -> dict:
    """Preview deterministic SolidCraft commands and limitations; no CAD changes."""
    return compile_frame(spec)

@mcp.tool()
async def frame_build(spec: FrameSpec) -> dict:
    """Build a NEW isolated frame document, STEP and validation reports in the configured output directory."""
    return await build_frame(spec)

@mcp.tool()
def catalog_export_database() -> dict:
    """Create a fresh SQLite snapshot of the curated catalog without overwriting files."""
    root=output_root(); root.mkdir(parents=True,exist_ok=True)
    folder=Path(tempfile.mkdtemp(prefix='catalog-',dir=root))
    return export_sqlite(folder/'components.sqlite')


@mcp.tool()
def geometry_import_csv(csv_text: str, column_map: dict[str,str], row: int = 0, delimiter: str = ",") -> dict:
    """Import a tabular BikeCAD-style CSV using explicit column-to-field mapping, mm and degrees. Does not parse BCAD files."""
    return import_geometry_csv(csv_text,column_map,row,delimiter)


@mcp.tool()
def frame_interfaces(spec: FrameSpec) -> dict:
    """Get named assembly datums, axes and explicit provenance limits for a frame."""
    return solve_interfaces(spec)

@mcp.tool()
def component_place(request: PlacementRequest) -> dict:
    """Compute a rigid local-to-parent placement between two datums. Does not certify compatibility or modify CAD."""
    return place_component(request)


@mcp.tool()
def spec_normalize(payload: dict) -> dict:
    """Validate/migrate a legacy or v1 specification, making units, conventions and assumptions explicit."""
    return normalize_document(payload)

@mcp.tool()
def spec_compare(before: dict, after: dict) -> dict:
    """Compare geometry and evidence independently; refuses unsupported versions or units."""
    return compare_documents(before,after)

@mcp.tool()
async def document_build(document: SpecDocument) -> dict:
    """Build a versioned document through SolidCraft and preserve its evidence beside the artifacts."""
    return await build_frame(document.geometry,document=document)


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
    return import_with_preset(csv_text,load_preset(preset_id),rows)


def main(): mcp.run(transport='stdio')
if __name__=='__main__': main()
