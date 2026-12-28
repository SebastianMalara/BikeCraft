import argparse
import asyncio
import base64
import json
import sys
from pathlib import Path
from typing import get_args
from .templates import TEMPLATE_KINDS
from .core_contract import MiterCncJoint
from .specifications import SpecDocument, load_document
from .catalog import search, export_sqlite
from .catalog_schema import Catalog, DimensionFilter
from .presets import CSVImportPreset, save_preset, list_presets, import_with_preset
from .solidcraft import compile_frame, build_frame, build_assembly, build_power_unit, build_tandem, build_bakfiets
from .assembly import AssemblyDocument, load_project
from .build_jobs import BuildJobs
from .freecad_runtime import FreeCADRuntimeError
from .project_archive import ArchiveUnavailable, ProjectArchive
from .frame_graph import frame_to_graph
from .project_connectivity import HostConnectivityKind, query_project_connectivity
from . import miters_cad, native_runtime


def _write_binary(result):
    sys.stdout.buffer.write(base64.b64decode(result['content_base64'],validate=True))


def _write_pdf(pages):
    _write_binary(native_runtime.drawing_pdf(pages))


def _sheet_pages(manifest):
    pages = json.loads(manifest.read_text())
    if not isinstance(pages, list) or not 1 <= len(pages) <= 20:
        raise ValueError('Il manifest deve contenere da 1 a 20 pagine.')
    for i, page in enumerate(pages, 1):
        if not isinstance(page, dict) or ('project' in page) == ('document' in page):
            raise ValueError(f'Pagina {i}. Indica un percorso project oppure un documento inline.')
        if 'project' in page:
            project = page.pop('project')
            if not isinstance(project,str) or not project.strip():
                raise ValueError(f'Pagina {i}. Percorso del progetto non valido.')
            try:
                page['document'] = json.loads((manifest.parent/project).read_text(encoding='utf-8'))
            except (OSError, ValueError) as exc:
                raise ValueError(f'Pagina {i}. Impossibile leggere il progetto JSON {project}.') from exc
    return pages


def _batch_pages(args):
    if not args.source.is_dir():
        if any(value is not None for value in (args.view, args.paper, args.orientation, args.scale)):
            raise ValueError('Nel manifest indica le impostazioni per ogni pagina.')
        return _sheet_pages(args.source)
    paths = sorted((path for path in args.source.iterdir()
                    if path.is_file() and path.suffix.lower() == '.json'),
                   key=lambda path: (path.name.casefold(), path.name))
    if not 1 <= len(paths) <= 20:
        raise ValueError('La cartella deve contenere da 1 a 20 progetti JSON.')
    settings = {key: value for key, value in (
        ('paper', args.paper), ('orientation', args.orientation), ('scale', args.scale)) if value is not None}
    pages = []
    for path in paths:
        try:
            document = json.loads(path.read_text(encoding='utf-8'))
        except (OSError, ValueError) as exc:
            raise ValueError(f'{path.name}. Impossibile leggere il progetto JSON.') from exc
        pages.append({'document': document, 'label': path.stem,
                      'view': args.view or 'side', 'settings': settings})
    return pages


def _construction_documents(sources):
    paths = []
    for source in sources:
        if source.is_dir():
            paths.extend(sorted((path for path in source.iterdir()
                                 if path.is_file() and path.suffix.lower() == '.json'),
                                key=lambda path: (path.name.casefold(), path.name)))
        else:
            paths.append(source)
    if not 1 <= len(paths) <= 1000:
        raise ValueError('Scegli da 1 a 1000 progetti JSON.')
    documents = []
    size = 0
    for path in paths:
        try:
            with path.open('rb') as file:
                raw = file.read(512_001)
            if len(raw) > 512_000:
                raise ValueError('Il file supera 512 kB.')
            size += len(raw)
            if size > 32_000_000:
                raise ValueError('I progetti superano il limite complessivo di 32 MB.')
            documents.append(json.loads(raw.decode('utf-8-sig')))
        except (OSError, ValueError) as exc:
            raise ValueError(f'{path.name}. {exc}') from exc
    return documents


def _main():
    parser=argparse.ArgumentParser(prog='bikecraft')
    sub=parser.add_subparsers(dest='command',required=True)
    def miter_options(subparser):
        subparser.add_argument('--miter-joint', choices=miters_cad.JOINTS, action='append',
                               help='Apply this study miter to the CAD build. Repeat for more joints.')
    def gif_options(p, *, frames=12, width=800, delay=120, allow_boomerang=True):
        p.add_argument('--frames',type=int,default=frames)
        p.add_argument('--width-px',type=int,default=width)
        p.add_argument('--delay-ms',type=int,default=delay)
        p.add_argument('--no-repeat',dest='repeat',action='store_false')
        if allow_boomerang:
            p.add_argument('--boomerang',action='store_true')
    for name in ['solve','plan','build','interfaces','connectivity','normalize']:
        p=sub.add_parser(name); p.add_argument('spec',type=Path)
        if name in ('plan', 'build'): miter_options(p)
    p=sub.add_parser('project-connectivity', help='Inspect nominal connectivity for a frame or topology study')
    p.add_argument('spec', type=Path)
    p.add_argument('--kind', choices=get_args(HostConnectivityKind), help='Required for frame and assembly files')
    p.add_argument('--configuration', type=Path, help='Study configuration JSON')
    p.add_argument('--angle-deg', type=float, help='Handlebar angle for bakfiets only')
    p=sub.add_parser('frame-graph', help='Derive a general graph document from a saved frame; refuses unrepresentable geometry')
    p.add_argument('spec', type=Path)
    p.add_argument('--graph-only', action='store_true', help='Print only the graph document, ready for project-connectivity or freecad-build')
    p=sub.add_parser('miter',help='Study a tube joint and export a 1:1 template')
    p.add_argument('spec',type=Path)
    p.add_argument('joint', help='Modeled joint ID or extra:<tube-id>:start/end for a fitted tube')
    p.add_argument('--head-diameters', type=float, nargs=2, metavar=('LOWER_MM', 'UPPER_MM'))
    formats = p.add_mutually_exclusive_group()
    formats.add_argument('--svg', action='store_true', help='Write the 1:1 SVG to stdout')
    formats.add_argument('--format', choices=['svg', 'pdf', 'dxf'], help='Write the selected file format to stdout')
    p.add_argument('--paper', choices=['a4', 'a3', 'letter'], help='PDF paper size (default: A4)')
    p=sub.add_parser('miter-cnc', help='Postprocess one or two round tube ends for LinuxCNC backplot')
    p.add_argument('spec', type=Path)
    p.add_argument('joint', choices=get_args(MiterCncJoint))
    p.add_argument('--end-joint', choices=get_args(MiterCncJoint))
    p.add_argument('--machine', required=True, type=Path)
    p.add_argument('--head-diameters', type=float, nargs=2, metavar=('LOWER_MM', 'UPPER_MM'))
    p.add_argument('--format', choices=['json', 'gcode', 'end-gcode', 'drill-gcode'], default='json')
    p=sub.add_parser('workshop',help='Report fixture setup and tube cut-list measurements')
    p.add_argument('spec',type=Path)
    p.add_argument('--origin',choices=['bb','rear_axle'],default='bb')
    p.add_argument('--tilt-deg',type=float,default=0)
    p.add_argument('--head-lower-extension-mm',type=float,default=0)
    p.add_argument('--head-upper-extension-mm',type=float,default=0)
    p.add_argument('--head-allowance-mm',type=float,nargs=2,default=(0,0),metavar=('TOP','BOTTOM'),help='Facing allowance per head tube end')
    p.add_argument('--bb-allowance-mm',type=float,nargs=2,default=(0,0),metavar=('LEFT','DRIVE'),help='Facing allowance per BB shell side')
    p.add_argument('--stock',type=Path,help='JSON {"kerf_mm":2.5,"pieces":[{"spec","length_mm","quantity","location"}]} for the cut plan')
    p.add_argument('--format',choices=['json','fixture-csv','cutlist-csv','inspection-csv','drilling-csv','stock-csv'],default='json')
    p=sub.add_parser('annotations', help='Replace drawing annotations from a JSON array')
    p.add_argument('spec',type=Path); p.add_argument('annotations',type=Path)
    p=sub.add_parser('sheet',help='Render a physical sheet with scale and title block')
    p.add_argument('spec',type=Path)
    p.add_argument('--view',choices=['side','top','seat_plan','cockpit'],default='side')
    p.add_argument('--paper',choices=['a4','a3','letter'])
    p.add_argument('--orientation',choices=['landscape','portrait'])
    p.add_argument('--scale',type=int,help='Denominator, e.g. 10 for 1:10. Omit for automatic fit.')
    p.add_argument('--units',choices=['mm','in'])
    p.add_argument('--font',choices=['sans','mono'],help='Typeface used on the sheet')
    p.add_argument('--language',choices=['it','en','de','es','fr','pt'],help='Language of generated title-block labels')
    p.add_argument('--title')
    p.add_argument('--subtitle')
    p.add_argument('--grid',action='store_true',default=None)
    p.add_argument('--template',type=Path,help='Use a Tavola e cartiglio JSON template from Studio')
    p.add_argument('--format',choices=['svg','pdf','png','jpg','bmp'],default='svg')
    p.add_argument('--dpi',type=int,help='Raster sheet resolution (72–300, default 150)')
    p.add_argument("--component", action="append", help="Export this component ID or group:<id>. Repeat to select more.")
    p=sub.add_parser('sheet-pdf',help='Export a multi-project PDF from a page manifest')
    p.add_argument('manifest',type=Path)
    p=sub.add_parser('sheet-batch',help='Export one drawing per project in a ZIP archive')
    p.add_argument('source',type=Path,help='JSON manifest or folder of project JSON files')
    p.add_argument('--format',choices=['svg','pdf','pdf-a4'],default='svg')
    p.add_argument('--view',choices=['side','top','seat_plan','cockpit'],help='Drawing view for folder input')
    p.add_argument('--paper',choices=['a4','a3','letter'],help='Sheet format for folder input')
    p.add_argument('--orientation',choices=['landscape','portrait'],help='Sheet orientation for folder input')
    p.add_argument('--scale',type=int,help='Scale denominator for folder input')
    p=sub.add_parser('construction',help='Export a configurable construction CSV for local projects')
    p.add_argument('sources',type=Path,nargs='*',help='Project JSON files or folders')
    p.add_argument('--fields',help='Comma-separated field IDs in output order')
    p.add_argument('--list-fields',action='store_true',help='List available field IDs and defaults as JSON')
    p=sub.add_parser('drawing-compare',help='Compare side-view geometry of two projects')
    p.add_argument('current',type=Path)
    p.add_argument('reference',type=Path)
    p.add_argument('--anchor',choices=['bb','rear_axle','front_axle','head_top'],default='bb')
    p.add_argument('--format',choices=['json','svg','csv'],default='json')
    p.add_argument('--language',choices=['it','en','de','es','fr','pt'],help='Language for the comparison labels')
    p=sub.add_parser('calibrate-photo',help='Compute a photo overlay matrix from two point pairs')
    p.add_argument('calibration',type=Path,help='JSON with image_size_px, source_points_px and target_points_mm')
    p=sub.add_parser('morph',help='Export a solved geometry morph as animated GIF')
    p.add_argument('start',type=Path)
    p.add_argument('end',type=Path)
    p.add_argument('--alignment',choices=['bb','rear_wheel','center'],default='bb')
    p.add_argument('--language',choices=['it','en','de','es','fr','pt'],help='Language for morph feedback')
    gif_options(p)
    p=sub.add_parser('steering-gif',help='Export sampled steering poses as a plan-view GIF')
    p.add_argument('spec',type=Path)
    p.add_argument('--from-deg',type=float,required=True)
    p.add_argument('--to-deg',type=float,required=True)
    p.add_argument('--analysis',choices=['front','toe'],default='front')
    gif_options(p)
    p=sub.add_parser('rider-gif',help='Export one revolution of the rider in a fixed side view')
    p.add_argument('spec',type=Path)
    p.add_argument('--configuration',type=Path,help='Override the saved rider settings with JSON')
    p.add_argument('--phase-deg',type=float,help='First right crank phase')
    gif_options(p, frames=36, width=640, delay=140, allow_boomerang=False)
    p=sub.add_parser('draw',help='Export the whole drawing as SVG, DXF or an image')
    p.add_argument('spec',type=Path); p.add_argument('--view',choices=['side','top','seat_plan','cockpit'],default='side')
    p.add_argument('--chainline', choices=['active', 'mean'], help='Include chainline dimensions in a top SVG')
    p.add_argument('--format',choices=['svg','dxf','png','jpg','bmp'],default='svg')
    p.add_argument('--width-px',type=int,help='Raster image width (default 1600)')
    p.add_argument("--component", action="append", help="Export this component ID or group:<id>. Repeat to select more.")
    p=sub.add_parser('component-bom', help='Export selected assembly inventory rows as CSV')
    p.add_argument('spec', type=Path)
    p.add_argument('--component', action='append', required=True)
    p=sub.add_parser('tube-interior-check',help='Verify a tapered tube section on temporary CAD copies')
    p.add_argument('bundle',type=Path)
    p.add_argument('--tube',choices=['top_tube','down_tube','seat_tube'],required=True)
    station=p.add_mutually_exclusive_group()
    station.add_argument('--fraction',type=float,default=None)
    station.add_argument('--fractions',type=float,nargs='+',help='Check 1–8 distinct fractions independently')
    p=sub.add_parser('studio',help='Run the local 2D editor')
    p.add_argument('spec',type=Path,nargs='?'); p.add_argument('--port',type=int,default=8769)
    p.add_argument('--shared-archive-relay', help='Enable read-only archive access to this fixed relay origin')
    p=sub.add_parser('new',help='Create a generic project as JSON')
    p.add_argument('--preset',default='blank')
    p.add_argument('--name')
    p=sub.add_parser('size-run', help='Preview or apply a size family from a project_size_run JSON request')
    p.add_argument('request', type=Path)
    sub.add_parser('project-presets')
    p=sub.add_parser('accessories', help='Replace tube-mounted accessory patterns from JSON', description='Each mount takes reference/distance_mm/clock_deg or the shared placement object (docs/specs/feature-placement.md): reference start|end|percent|joint|miter_start|miter_end, offset_mm, around angle|perimeter|face. thread M5|M4|M5_rivnut|plain (plain needs bore_diameter_mm). For a brazed M5 shifter pair use the down-tube-shifters preset parameters with trunnions, joint down_head_joint, offset_mm -120 and angle_deg 90. No tube drilling.')
    p.add_argument('spec', type=Path)
    p.add_argument('mounts', type=Path)
    p=sub.add_parser('rider', help='Study rider position or save its settings in the project')
    p.add_argument('spec', type=Path)
    settings=p.add_mutually_exclusive_group()
    settings.add_argument('--configuration', type=Path, help='Rider JSON with optional bikecraft-body-v2 body_measurements in mm')
    settings.add_argument('--remove', action='store_true', help='Remove saved rider settings')
    p.add_argument('--phase-deg', type=float, help='Override right crank phase for a study')
    p.add_argument('--cycle-frames', action='store_true', help='Include all 72 poses of one pedal revolution')
    p.add_argument('--save-configuration', action='store_true', help='Return the project and write v2 advisories to stderr')
    p=sub.add_parser('fit', help='Compare or apply fit targets from measured dimensions')
    p.add_argument('spec', type=Path)
    schemes = p.add_mutually_exclusive_group()
    schemes.add_argument('--scheme', type=Path, help='Custom fit scheme JSON')
    schemes.add_argument('--scheme-preset', choices=['rider-direct'], help='Use the direct rider measurement scheme')
    p.add_argument('--measurements', type=Path, help='Measurement values by ID in mm')
    p.add_argument('--apply', choices=['saddle_height', 'saddle_xy', 'handlebar_xy', 'hands_xy',
                                     'crank_length', 'rider_anatomy'])
    p=sub.add_parser('uci-check', help='Screen geometry against the pinned UCI mass-start road profile')
    p.add_argument('spec', type=Path)
    p.add_argument('--profile', default='uci-road-mass-2026-02')
    p.add_argument('--measurements', type=Path, help='Optional measured dimensions JSON')
    p=sub.add_parser('lean', help='Study lean and crank or pedal ground contact')
    p.add_argument('spec', type=Path)
    p.add_argument('--side', choices=['left', 'right'], default='right')
    p.add_argument('--angle-deg', type=float, default=0)
    p.add_argument('--phase', choices=['lowest', 'current'], default='lowest')
    p=sub.add_parser('archive', help='Save and reopen private local project snapshots')
    archive_commands=p.add_subparsers(dest='archive_command', required=True)
    archive_save=archive_commands.add_parser('save', help='Archive a project JSON')
    archive_save.add_argument('spec', type=Path)
    archive_save.add_argument('--note', help='Short label stored with a new revision (up to 120 characters)')
    archive_list=archive_commands.add_parser('list', help='Search archived revisions')
    archive_list.add_argument('--query', default='')
    archive_list.add_argument('--limit', type=int, default=20)
    archive_list.add_argument('--before', type=int)
    archive_get=archive_commands.add_parser('get', help='Write the archived project as a reusable JSON')
    archive_get.add_argument('revision')
    share_export=sub.add_parser('share-export', help='Encrypt a project for offline sharing')
    share_export.add_argument('spec', type=Path)
    share_export.add_argument('destination', type=Path)
    share_export.add_argument('--key-file', type=Path, required=True)
    share_open=sub.add_parser('share-open', help='Authenticate and open an encrypted project')
    share_open.add_argument('share', type=Path)
    share_open.add_argument('--key-file', type=Path, required=True)
    share_open.add_argument('--output', type=Path, help='Write a new private JSON file after authentication')
    share_token=sub.add_parser('share-token', help='Create a private relay credential file')
    share_token.add_argument('output', type=Path)
    share_serve=sub.add_parser('share-serve', help='Run an encrypted-share relay on local loopback')
    share_serve.add_argument('database', type=Path)
    share_serve.add_argument('--owner-token-file', type=Path, required=True)
    share_serve.add_argument('--port', type=int, default=8775)
    share_serve.add_argument('--archive-token-file', type=Path, help='Enable a separately credentialed shared archive')
    share_serve.add_argument('--allow-public-archive', action='store_true', help='Allow explicit anonymous plaintext project publications')
    share_publish=sub.add_parser('share-publish', help='Publish an already encrypted share to a relay')
    share_publish.add_argument('origin')
    share_publish.add_argument('share', type=Path)
    share_publish.add_argument('--owner-token-file', type=Path, required=True)
    share_publish.add_argument('--read-token-file', type=Path, required=True)
    share_publish.add_argument('--ttl', type=int, default=86400)
    share_fetch=sub.add_parser('share-fetch', help='Fetch encrypted bytes from a relay')
    share_fetch.add_argument('url')
    share_fetch.add_argument('destination', type=Path)
    share_fetch.add_argument('--read-token-file', type=Path, required=True)
    share_revoke=sub.add_parser('share-revoke', help='Revoke future downloads of a relay share')
    share_revoke.add_argument('url')
    share_revoke.add_argument('--owner-token-file', type=Path, required=True)
    archive_index=sub.add_parser('share-index', help='Explicitly expose a share title to the shared archive')
    archive_index.add_argument('url')
    archive_index.add_argument('--owner-token-file', type=Path, required=True)
    archive_index.add_argument('--title', required=True)
    archive_unindex=sub.add_parser('share-unindex', help='Remove a share from the shared archive')
    archive_unindex.add_argument('url')
    archive_unindex.add_argument('--owner-token-file', type=Path, required=True)
    archive_search=sub.add_parser('share-search', help='Search explicitly indexed relay shares')
    archive_search.add_argument('origin')
    archive_search.add_argument('--archive-token-file', type=Path, required=True)
    archive_search.add_argument('--query', default='')
    grant=sub.add_parser('share-grant', help='Create a separately revocable read token for a share')
    grant.add_argument('url'); grant.add_argument('--owner-token-file',type=Path,required=True)
    grant.add_argument('--read-token-file',type=Path,required=True)
    grants=sub.add_parser('share-grants', help='List individual grants for a share')
    grants.add_argument('url'); grants.add_argument('--owner-token-file',type=Path,required=True)
    revoke_grant=sub.add_parser('share-revoke-grant', help='Revoke one individual share grant')
    revoke_grant.add_argument('url'); revoke_grant.add_argument('grant_id')
    revoke_grant.add_argument('--owner-token-file',type=Path,required=True)
    public_publish=sub.add_parser('public-publish', help='Explicitly publish a plaintext project snapshot')
    public_publish.add_argument('origin'); public_publish.add_argument('project',type=Path)
    public_publish.add_argument('--owner-token-file',type=Path,required=True)
    public_publish.add_argument('--title',required=True)
    public_publish.add_argument('--confirm-public',action='store_true',help='Confirm all project content will be public')
    public_list=sub.add_parser('public-list', help='List anonymous public snapshots')
    public_list.add_argument('origin');public_list.add_argument('--query',default='')
    public_open=sub.add_parser('public-open', help='Download a public snapshot into a new file')
    public_open.add_argument('url');public_open.add_argument('destination',type=Path)
    public_remove=sub.add_parser('public-unpublish', help='Remove future public access to a snapshot')
    public_remove.add_argument('url');public_remove.add_argument('--owner-token-file',type=Path,required=True)
    p=sub.add_parser('template', help='Export or apply a reusable BikeCraft template')
    template_commands=p.add_subparsers(dest='template_command', required=True)
    template_export=template_commands.add_parser('export', help='Capture a template from a project')
    template_export.add_argument('spec', type=Path)
    template_export.add_argument('kind', choices=TEMPLATE_KINDS)
    template_apply=template_commands.add_parser('apply', help='Apply a template to a project')
    template_apply.add_argument('spec', type=Path)
    template_apply.add_argument('template', type=Path)
    p=sub.add_parser('appearance', help='Apply frame colors and tube-relative artwork')
    p.add_argument('spec', type=Path)
    p.add_argument('configuration', type=Path, help='Appearance JSON')
    p=sub.add_parser('joining', help='Read or change the joining method of the frame and each joint')
    p.add_argument('spec', type=Path)
    p.add_argument('--changes', type=Path, help='JSON with "default" and/or "joints" settings; null clears one')
    p=sub.add_parser('frame-evidence', help='Update declared sources of existing frame dimensions')
    p.add_argument('spec', type=Path)
    p.add_argument('changes', type=Path, help='Evidence replacements by frame field')
    p=sub.add_parser('power-unit', help='Study mid-drive, gearbox and battery placement')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path, help='Optional drive study parameters in JSON')
    p.add_argument('--build', action='store_true', help='Build a frame and housing study in SolidCraft and STEP')
    p=sub.add_parser('power-unit-document-create', help='Capture a portable motor and battery study')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path)
    p=sub.add_parser('power-unit-document-load', help='Validate and normalize a portable motor and battery study')
    p.add_argument('study', type=Path)
    p=sub.add_parser('power-unit-document-solve', help='Validate and solve a portable motor and battery study')
    p.add_argument('study', type=Path)
    p=sub.add_parser('power-unit-document-apply-battery', help='Apply a reusable battery envelope to a portable study')
    p.add_argument('study', type=Path)
    p.add_argument('preset', type=Path)
    p=sub.add_parser('power-unit-document-apply-housing', help='Apply a reusable nominal housing envelope to a portable study')
    p.add_argument('study', type=Path)
    p.add_argument('preset', type=Path)
    p=sub.add_parser('tandem', help='Study tandem fit, wheelbase and both chain circuits')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path, help='Optional tandem study parameters in JSON')
    p.add_argument('--build', action='store_true', help='Build a nominal tandem frame study in SolidCraft and STEP')
    p=sub.add_parser('tandem-document-create', help='Capture a portable nominal tandem study')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path)
    p=sub.add_parser('tandem-document-load', help='Validate and normalize a portable tandem study')
    p.add_argument('study', type=Path)
    p=sub.add_parser('tandem-document-solve', help='Validate and solve a portable tandem study')
    p.add_argument('study', type=Path)
    p=sub.add_parser('tandem-document-build', help='Start a verified CAD job from a portable tandem study')
    p.add_argument('study', type=Path)
    p.add_argument('--key', help='Optional idempotency key')
    p=sub.add_parser('beam-document-create', help='Capture an explicit nominal beam study')
    p.add_argument('spec', type=Path, help='Reference assembly with independent saddle datum')
    p.add_argument('--rear-support', type=Path, help='Optional declared fixed dropout plates and axle in JSON')
    for action in ('load','solve','build'):
        p=sub.add_parser('beam-document-'+action, help=action.capitalize()+' a portable nominal beam study')
        p.add_argument('study', type=Path)
    p=sub.add_parser('bakfiets', help='Solve a two-axis cargo steering study')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path, help='Optional cargo study parameters in JSON')
    p.add_argument('--angle-deg', type=float, default=0)
    p.add_argument('--build', action='store_true', help='Build a nominal cargo frame and linkage study in SolidCraft and STEP')
    p=sub.add_parser('longtail', help='Study a longtail cargo deck on a frame')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path, required=True, help='Deck and wheel study parameters in JSON')
    p.add_argument('--svg', type=Path, help='Write the resolved side view as SVG')
    p=sub.add_parser('bakfiets-document-create', help='Capture a portable nominal cargo study')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path)
    p.add_argument('--angle-deg', type=float, required=True)
    p.add_argument('--bucket-wall-mm', type=float, help='Optional thickness of a nominal open bucket')
    p=sub.add_parser('bakfiets-document-load', help='Validate and normalize a portable cargo study')
    p.add_argument('study', type=Path)
    p=sub.add_parser('bakfiets-document-solve', help='Validate and solve a portable cargo study')
    p.add_argument('study', type=Path)
    p=sub.add_parser('bakfiets-document-build', help='Start a verified CAD job from a portable cargo study')
    p.add_argument('study', type=Path)
    p.add_argument('--key', help='Optional idempotency key')
    p=sub.add_parser('boss-access', help='Study nominal boss access against modeled obstructions')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path, required=True)
    p=sub.add_parser('cable-steering', help='Sample declared cable routes through steering poses')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path, required=True)
    p=sub.add_parser('steering', help='Study rigid steering and clearance around the front wheel')
    p.add_argument('spec', type=Path)
    p.add_argument('--analysis', choices=['toe', 'front', 'mounted'], default='toe')
    p.add_argument('--mounted-clearance', type=Path, help='JSON with hand and lever envelopes')
    p.add_argument('--angle-deg', type=float, default=0)
    p.add_argument('--step-deg', type=float)
    p.add_argument('--tolerance-mm', type=float, default=1)
    p=sub.add_parser('fork-steering-envelope', help='Bound tire clearance across steering and compression')
    p.add_argument('spec', type=Path)
    p.add_argument('--from-deg', type=float, default=-30)
    p.add_argument('--to-deg', type=float, default=30)
    p.add_argument('--max-step-deg', type=float, default=15)
    p.add_argument('--max-step-mm', type=float, default=10)
    p.add_argument('--tolerance-mm', type=float, default=1)
    p=sub.add_parser('fork-travel', help='Check tire clearance through full telescopic fork travel')
    p.add_argument('spec', type=Path)
    p.add_argument('--max-step-mm', type=float, default=5)
    p.add_argument('--tolerance-mm', type=float, default=1)
    p.add_argument('--steering-angle-deg', type=float, default=0)
    p=sub.add_parser('rear-triangle', help='Configure generic rear stays and dropout plates')
    p.add_argument('spec', type=Path)
    p.add_argument('--configuration', type=Path, help='Explicit rear triangle configuration JSON; omitted creates generic defaults')
    sub.add_parser('component-library', help='List reusable generic components and supported slots')
    p=sub.add_parser('component-validate', help='Validate one reusable component preset')
    p.add_argument('preset', type=Path)
    p=sub.add_parser('library-validate', help='Validate a portable component library atomically')
    p.add_argument('library', type=Path)
    p=sub.add_parser('component-extract', help='Copy a mounted part into a reusable preset')
    p.add_argument('spec', type=Path); p.add_argument('--slot', required=True)
    p.add_argument('--id', required=True); p.add_argument('--name', required=True)
    p.add_argument('--revision', type=int, default=1)
    p=sub.add_parser('component-apply', help='Return a proposed document and changes without overwriting input')
    p.add_argument('spec', type=Path); p.add_argument('preset', type=Path)
    p.add_argument('--slot', required=True)
    p.add_argument('--document', action='store_true', help='Emit only the resulting project JSON')
    p=sub.add_parser('component-inspect', help='Inspect frozen preset revisions and modified parts')
    p.add_argument('spec', type=Path)
    p=sub.add_parser('front-end',help='Add and configure a generic fork and cockpit assembly')
    p.add_argument('spec',type=Path)
    p.add_argument('--changes',type=json.loads,default={})
    p=sub.add_parser('brake-boss-check', help='Compare declared Shorty Ultimate brake boss spacing with the published range')
    p.add_argument('--spacing-mm', type=float); p.add_argument('--uncertainty-mm', type=float); p.add_argument('--evidence')
    p=sub.add_parser('brake-paul-racer-reach-check', help='Compare the declared diagonal reach of a Paul Racer Center Mount')
    p.add_argument('--reach-mm', type=float)
    p.add_argument('--uncertainty-mm', type=float)
    p.add_argument('--evidence')
    p=sub.add_parser('brake-bolt-projection-check', help='Compare both declared SRAM rear direct Flat Mount bolt projections')
    p.add_argument('--configuration', help='Select sram_rear_flat_mount_fd0 for the direct rear mount')
    p.add_argument('--bolt-1', type=json.loads, help='JSON with projection_mm, uncertainty_mm and evidence')
    p.add_argument('--bolt-2', type=json.loads, help='JSON with projection_mm, uncertainty_mm and evidence')
    p=sub.add_parser('brake-post-mount-thread-check', help='Compare declared complete thread depths of both SRAM Post Mount bosses')
    p.add_argument('--configuration', help='Select sram_front_post_mount for the fork or sram_rear_post_mount for the frame')
    p.add_argument('--boss-1', type=json.loads, help='JSON with depth_mm, uncertainty_mm and evidence')
    p.add_argument('--boss-2', type=json.loads, help='JSON with depth_mm, uncertainty_mm and evidence')
    p=sub.add_parser('brake-rear-flat-mount-height', help='Measure SRAM rear Flat Mount dimension A')
    p.add_argument('--rotor-diameter-mm', required=True, type=int, choices=(140, 160, 180, 200, 220))
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument('--datums', type=Path, help='JSON with axle and planar mating-face datums')
    source.add_argument('--cad', type=Path, help='Read selected axle and mating faces from a local CAD file')
    p.add_argument('--selection', type=Path, help='JSON selecting CAD bodies and faces; required with --cad')
    p=sub.add_parser('brake-rear-flat-mount-thickness', help='Compare both SRAM rear Flat Mount boss thicknesses')
    p.add_argument('--nominal-thickness-mm', required=True, type=int, choices=(10, 15, 20, 25, 30, 35))
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument('--datums', type=Path, help='JSON with the caliper and washer seating planes')
    source.add_argument('--cad', type=Path, help='Read selected seating planes from a local CAD file')
    p.add_argument('--selection', type=Path, help='JSON selecting CAD bodies and faces; required with --cad')
    p=sub.add_parser('brake-rear-flat-mount-lateral', help='Measure SRAM rear Flat Mount dimension C')
    p.add_argument('--hub-spacing-mm', required=True, type=int, choices=(135, 142, 148, 157))
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument('--datums', type=Path, help='JSON with dropout face and slot axes')
    source.add_argument('--cad', type=Path, help='Read selected dropout face and slot ends from a local CAD file')
    p.add_argument('--selection', type=Path, help='JSON selecting CAD bodies and faces; required with --cad')
    p=sub.add_parser('brake-front-flat-thru-slots', help='Compare SRAM front Flat Mount thru-bolt slot dimensions')
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument('--datums', type=Path, help='JSON with declared upper and lower slot measurements')
    source.add_argument('--cad', type=Path, help='Read selected round-ended slots from local CAD')
    p.add_argument('--selection', type=Path, help='JSON selecting CAD slot ends; required with --cad')
    p=sub.add_parser('brake-front-flat-mount-bracket', help='Measure SRAM front bracket Flat Mount A, B and optional lateral offset')
    p.add_argument('--rotor-pair', required=True, choices=('140/160', '160/180', '180/200', '200/220'))
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument('--datums', type=Path, help='JSON with axle, mating planes, and optional bore and measured thread datums')
    source.add_argument('--cad', type=Path, help='Read selected planes and bores from a local CAD file')
    p.add_argument('--selection', type=Path, help='JSON selecting CAD bodies and faces; required with --cad')
    p=sub.add_parser('brake-rear-flat-mount-report', help='Summarize rear Flat Mount interface dimensions')
    p.add_argument('input', type=Path, help='JSON with shared datums and selected nominal dimensions')
    p=sub.add_parser('brake-is-rear-mount-report', help='Compare rear IS mount dimensions with Shimano C-074')
    p.add_argument('input', type=Path, help='JSON with mount, hub and measured dimensions')
    p=sub.add_parser('brake-is-fork-hole-check', help='Compare measured SRAM IS fork mount hole spacing and bore diameters')
    p.add_argument('--configuration', help='Select sram_is_fork_mount')
    for dimension in ('spacing', 'upper-bore', 'lower-bore'):
        p.add_argument('--' + dimension, type=json.loads, help='JSON with value_mm, uncertainty_mm and evidence')
    p=sub.add_parser('brake-is-fork-thickness-check', help='Compare measured SRAM IS fork lug thicknesses')
    p.add_argument('--configuration', help='Select sram_is_fork_mount')
    for lug in ('upper-lug', 'lower-lug'):
        p.add_argument('--' + lug, type=json.loads, help='JSON with value_mm, uncertainty_mm and evidence')
    p=sub.add_parser('brake-is-fork-axle-check', help='Compare SRAM IS fork bore axes with the wheel axle')
    p.add_argument('--configuration', help='Select sram_is_fork_mount')
    p.add_argument('--datums', type=Path, help='JSON with measured wheel and bore axes and uncertainty')
    p=sub.add_parser('brake-is-fork-cad-check', help='Measure selected bore axes in a local CAD file')
    p.add_argument('cad', type=Path)
    p.add_argument('--configuration', required=True, choices=('sram_is_fork_mount',))
    p.add_argument('--selection', required=True, type=Path, help='JSON identifying axle and bore surfaces')
    p=sub.add_parser('brake-post-mount-lateral-check', help='Compare measured SRAM rear Post Mount lateral datum X with the published nominal')
    p.add_argument('--configuration', help='Select sram_rear_post_mount')
    p.add_argument('--hub-standard', help='Select 10x135_qr, 12x142, 12x148_boost or 12x157_super_boost')
    p.add_argument('--offset-mm', type=float); p.add_argument('--uncertainty-mm', type=float); p.add_argument('--evidence')
    p=sub.add_parser('brake-zipp-rotor-seat-check', help='Compare Zipp rear ISO six-bolt rotor seating face with the drawing')
    p.add_argument('--configuration', help='Select zipp_rear_iso_6_bolt')
    p.add_argument('--hub-standard', help='Select 10x135_qr, 12x135_thru_axle, 12x142 or 10x135_thru_bolt')
    p.add_argument('--offset-mm', type=float); p.add_argument('--uncertainty-mm', type=float); p.add_argument('--evidence')
    p=sub.add_parser('brakes', help='Add or edit front and rear brake study envelopes')
    p.add_argument('spec', type=Path)
    p.add_argument('--changes', type=json.loads, default={})
    p=sub.add_parser('seating',help='Add or edit a generic saddle and rigid/dropper seatpost')
    p.add_argument('spec',type=Path)
    p.add_argument('--changes',type=json.loads,default={})
    p=sub.add_parser('drivetrain',help='Add or edit a generic drivetrain')
    p.add_argument('spec',type=Path)
    p.add_argument('--changes',type=json.loads,default={})
    p=sub.add_parser('cargo',help='Edit frame bag and rack load envelopes')
    p.add_argument('spec',type=Path); p.add_argument('--changes',type=json.loads,required=True)
    p=sub.add_parser('frame-bag-template',help='Export the saved nominal frame bag outline at 1:1')
    p.add_argument('spec',type=Path)
    p.add_argument('--format',choices=['svg','pdf','pdf-a4'],default='svg')
    p=sub.add_parser('cables',help='Edit cable fittings and centerlines', description='Replace guides or routes. A guide takes reference/distance_mm/clock_deg or the shared placement object (docs/specs/feature-placement.md). Ports may set fitting cable|grommet|electronic|vent|drain; routes cannot pass vents or drains. A port tool sets axis normal|radial, tilt_along_deg, tilt_side_deg (±60), slot_angle_deg (±90) and end_radius_mm; routes pass such a port along its tool axis. sealed_tubes marks tubes sealed (true) or open (false) for the venting report (#229). Clip guides require opening_mm < width_mm. Routes accept motor purpose and unspecified, external, internal or mixed routing. For mixed routing, internal_spans contains ordered entry/exit port ID pairs.')
    p.add_argument('spec',type=Path); p.add_argument('--changes',type=json.loads,default={})
    p=sub.add_parser('rack',help='Edit or remove a rear rack')
    p.add_argument('spec',type=Path)
    p.add_argument('--changes',type=json.loads,required=True)
    p=sub.add_parser('pump',help='Edit or remove a frame pump')
    p.add_argument('spec',type=Path)
    p.add_argument('--changes',type=json.loads,required=True)
    p=sub.add_parser('fenders',help='Add, edit or remove wheel-relative fenders')
    p.add_argument('spec',type=Path)
    p.add_argument('--changes',type=json.loads,required=True)
    p=sub.add_parser('mass-properties',help='Add or edit declared mass records')
    p.add_argument('spec',type=Path)
    p.add_argument('--changes',type=json.loads,default={})
    p=sub.add_parser('project-review',help='List the same study-model findings shown in Studio')
    p.add_argument('spec',type=Path)
    p=sub.add_parser('front-stack-check',help='Report axial steerer reach and request missing headset measurements')
    p.add_argument('spec',type=Path)
    p.add_argument('--measurements',type=json.loads,help='JSON with measured lower/upper headset stack and available steerer')
    p=sub.add_parser('geometry',help='Edit geometry and persistent constraints atomically')
    p.add_argument('spec',type=Path)
    p.add_argument('--mode')
    p.add_argument('--values',type=json.loads)
    p.add_argument('--changes',type=json.loads,default={})
    p.add_argument('--constraints',type=json.loads)
    p.add_argument('--wheel-changes',type=json.loads,help='JSON edits to mounted front or rear wheels')
    for name in ('assembly-solve', 'assembly-build'):
        p=sub.add_parser(name); p.add_argument('spec',type=Path)
        if name == 'assembly-build': miter_options(p)
    p=sub.add_parser('freecad-build', help='Generate and verify an editable FreeCAD frame, assembly or supported saved study')
    p.add_argument('spec', type=Path)
    p.add_argument('output', type=Path)
    p = sub.add_parser('freecad-step', help='Export and verify STEP geometry through local FreeCAD')
    p.add_argument('spec', type=Path)
    p.add_argument('output', type=Path)
    p=sub.add_parser('core-run',help='Run a versioned request through the native core')
    p.add_argument('request',type=Path); p.add_argument('--reference',action='store_true',help='Use the Python reference explicitly')
    p=sub.add_parser('job-start',help='Start an isolated persistent CAD job')
    p.add_argument('spec',type=Path); p.add_argument('--key'); p.add_argument('--from-job',dest='source_job_id'); miter_options(p)
    p.add_argument('--study', type=Path, help='JSON CAD study options for a tandem or long-john frame')
    p=sub.add_parser('job-bodies', help='List verified SolidCraft body names from a completed job')
    p.add_argument('job_id')
    p=sub.add_parser('job-body-step', help='Export one verified SolidCraft body as STEP to stdout')
    p.add_argument('job_id')
    p.add_argument('body')
    for name in ('job-status','job-cancel','job-retry'):
        p=sub.add_parser(name); p.add_argument('job_id')
    sub.add_parser('core-schema',help='Export request and response JSON schemas for contract v1')
    sub.add_parser('schema')
    sub.add_parser('catalog-coverage', help='Summarize declared catalog and reusable preset coverage')
    sub.add_parser('catalog-schema')
    p=sub.add_parser('catalog-validate'); p.add_argument('path',type=Path)
    sub.add_parser('catalog-manifest', help='Print reproducible catalog and source fingerprints')
    p=sub.add_parser('catalog-source-verify', help='Compare supplied source bytes with a recorded catalog hash')
    p.add_argument('source_id'); p.add_argument('path', type=Path)
    p.add_argument('--catalog-file', type=Path)
    p=sub.add_parser('asset-verify', help='Verify local STEP bytes, declared units and provenance metadata')
    p.add_argument('path', type=Path); p.add_argument('--metadata', type=Path, required=True)
    p=sub.add_parser('mount-reference', help='Place a bundled STEP in a separate datum-aligned CAD study')
    p.add_argument('spec', type=Path); p.add_argument('component_id')
    yoke = sub.add_parser('mount-yoke', help='Verify and position a supplied yoke STEP as a separate CAD reference')
    accessory = sub.add_parser('mount-accessory', help='Verify and position a supplied cage or adapter STEP')
    accessory.add_argument('kind', choices=('cage', 'adapter'))
    approaches = accessory.add_mutually_exclusive_group()
    approaches.add_argument('--boss-cylinder', type=Path, help='Optional named boss and finite cylindrical approach JSON')
    approaches.add_argument('--boss-capsule', type=Path, help='Optional named boss and full capsule approach JSON')
    accessory.add_argument('--boss-fastener', type=Path,
                           help='Declared axial fastener sweep JSON, optionally with a tool check at the same boss')
    for mount_parser in (yoke, accessory):
        mount_parser.add_argument('spec', type=Path)
        mount_parser.add_argument('step', type=Path)
        mount_parser.add_argument('--parameters', type=Path, required=True, help='STEP metadata and expected dimensions JSON')
        mount_parser.add_argument('--target', type=Path, required=True, help='Target datum in frame coordinates JSON')
    p = yoke
    p.add_argument('--chainring-id', help='Check this resolved chainring outer envelope')
    p.add_argument('--check-rear-tire', action='store_true', help='Check the mounted rear tire study solid')
    p.add_argument('--check-crank-arms', action='store_true', help='Check both crank arms in the saved pose')
    p.add_argument('--check-crank-sweep', action='store_true', help='Check the full rotation of both modeled crank arms')
    p.add_argument('--check-chainstay-crank-sweep', action='store_true', help='Check both rotating crank envelopes against the explicit CAD chainstays')
    sub.add_parser('preset-schema')
    sub.add_parser('preset-list')
    p=sub.add_parser('preset-save'); p.add_argument('preset',type=Path)
    p=sub.add_parser('import-bcad',help='Import supported frame controls from a .bcad file')
    p.add_argument('bcad',type=Path); p.add_argument('--preset',required=True)
    p.add_argument('--name'); p.add_argument('--document',action='store_true')
    p=sub.add_parser('import-bikegeocalc', help='Import a geometry calculator JSON export or share link locally')
    source=p.add_mutually_exclusive_group(required=True)
    source.add_argument('--file', type=Path, help='Geometry calculator JSON export (including bikecalc.txt)')
    source.add_argument('--link', help='Complete geometry calculator share URL')
    p.add_argument('--document', action='store_true', help='Emit only the BikeCraft project')
    p=sub.add_parser('import-csv'); p.add_argument('csv',type=Path); p.add_argument('--preset',required=True,type=Path)
    p.add_argument('--row',action='append',type=int); p.add_argument('--document',action='store_true',help='Emit one buildable document; requires exactly one imported row')
    p=sub.add_parser('compare'); p.add_argument('before',type=Path); p.add_argument('after',type=Path)
    p=sub.add_parser('catalog'); p.add_argument('query',nargs='?',default=''); p.add_argument('--kind')
    p.add_argument('--interface'); p.add_argument('--geometry-status')
    p.add_argument('--geometry-quality', choices=['metadata','envelope','dimensioned','exact_asset'])
    p.add_argument('--dimension',action='append',default=[],help='JSON range: name, unit, minimum and/or maximum')
    p=sub.add_parser('export-db'); p.add_argument('path',type=Path)
    p=sub.add_parser('catalog-update', help='Validate sources and export a candidate catalog')
    p.add_argument('catalog_file', type=Path); p.add_argument('path', type=Path)
    p.add_argument('--source', action='append', nargs=2, metavar=('ID', 'FILE'), default=[])
    p.add_argument('--require-all-sources', action='store_true')
    from . import multiuser_cli
    multiuser_cli.add_commands(sub)
    args=parser.parse_args()
    if args.command=='users':
        multiuser_cli.run(args)
        return
    if args.command=='archive':
        from .multiuser import MultiUserStore
        if MultiUserStore().path.exists():
            parser.error('Use multi-user Studio or the personal-token MCP bridge for projects.')

    if args.command.startswith('job-'):
        jobs=BuildJobs()
        if args.command == 'job-body-step':
            _, data = jobs.body_step(args.job_id, args.body)
            sys.stdout.buffer.write(data)
            return
        if args.command == 'job-bodies':
            print(json.dumps(jobs.body_names(args.job_id), indent=2))
            return
        if args.command=='job-start':
            study = json.loads(args.study.read_text()) if args.study else None
            result=jobs.start(json.loads(args.spec.read_text()),args.key,source_job_id=args.source_job_id,
                              miter_joints=args.miter_joint,study=study)
        else: result={'job-status':jobs.status,'job-cancel':jobs.cancel,'job-retry':jobs.retry}[args.command](args.job_id)
        print(json.dumps(result,indent=2,allow_nan=False)); return
    if args.command=='core-run':
        try:
            request=json.loads(args.request.read_text())
        except (OSError, UnicodeError, json.JSONDecodeError) as exc:
            parser.error(str(exc))
        if args.reference:
            try:
                from .reference_engine import execute
            except ModuleNotFoundError as exc:
                if exc.name != 'bikecraft.reference_engine':
                    raise
                from . import __version__
                from .core_contract import CoreResponse

                request_id = request.get('request_id') if isinstance(request, dict) else None
                response = CoreResponse(
                    engine={'id':'python-reference', 'version':__version__},
                    generator_versions={}, host_adapter={},
                    request_id=request_id if isinstance(request_id, str) else None,
                    ok=False,
                    errors=[{'code':'reference_unavailable', 'path':'',
                             'message':'The Python reference adapter is unavailable in this installation. '
                                       'Run this request from a matching BikeCraft source checkout with '
                                       '--reference, or omit --reference to use the native core.'}],
                ).model_dump(mode='json', exclude={'result'})
            else:
                response = execute(request)
        else:
            response = native_runtime.execute(request)
        print(json.dumps(response,indent=2,allow_nan=False))
        if not response['ok']: raise SystemExit(2)
        return
    if args.command=='core-schema':
        from .core_contract import CoreRequest, CoreResponse
        from .core_payloads import operation_schemas
        print(json.dumps({'contract_version':1,'request':CoreRequest.model_json_schema(),
                          'response':CoreResponse.model_json_schema(),'operations':operation_schemas()},indent=2))
        return
    if args.command=='tube-interior-check':
        from .tube_interior import verify_tube_interior, verify_tube_interior_stations
        if args.fractions is not None:
            report = asyncio.run(verify_tube_interior_stations(args.bundle,args.tube,args.fractions))
        else:
            report = asyncio.run(verify_tube_interior(args.bundle,args.tube,args.fraction if args.fraction is not None else .5))
        print(json.dumps(report,indent=2,allow_nan=False))
        return
    if args.command=='studio':
        from .studio import serve
        document=load_project(json.loads(args.spec.read_text()) if args.spec else native_runtime.run('project.new',{})['document'])
        serve(document,args.port,args.shared_archive_relay,starter_preset=None if args.spec else 'blank')
        return
    if args.command=='annotations':
        result = native_runtime.run('project.annotations', {
            'document':json.loads(args.spec.read_text()), 'annotations':json.loads(args.annotations.read_text()),
        })
        print(json.dumps(result['document'], ensure_ascii=False, indent=2))
        return
    if args.command=='sheet':
        document=json.loads(args.spec.read_text())
        settings = {key: getattr(args, key) for key in (
            'paper', 'orientation', 'scale', 'units', 'title', 'subtitle', 'grid', 'font', 'language',
        ) if getattr(args, key) is not None}
        if args.template is not None:
            if settings:
                raise ValueError('--template replaces the manual sheet settings.')
            settings = native_runtime.require_sheet_template(json.loads(args.template.read_text()))
        if args.format in ('svg', 'pdf') and args.dpi is not None:
            raise ValueError('--dpi requires --format png, jpg or bmp.')
        if args.format == 'pdf':
            page = {'document':document,'view':args.view,'settings':settings}
            if args.component is not None:
                page['components'] = args.component
            _write_pdf([page])
        elif args.format == 'svg':
            print(native_runtime.drawing_sheet(document,args.view,components=args.component,**settings)['svg'])
        else:
            _write_binary(native_runtime.drawing_image(document,args.view,args.format,dpi=args.dpi,settings=settings,components=args.component))
        return
    if args.command=='sheet-pdf':
        _write_pdf(_sheet_pages(args.manifest))
        return
    if args.command=='sheet-batch':
        _write_binary(native_runtime.drawing_batch(_batch_pages(args), args.format))
        return
    if args.command=='construction':
        if args.list_fields:
            if args.sources or args.fields is not None:
                raise ValueError('--list-fields is used without projects or --fields.')
            print(json.dumps(native_runtime.construction_fields(), ensure_ascii=False, indent=2))
        else:
            fields = None if args.fields is None else [field.strip() for field in args.fields.split(',')]
            result = native_runtime.construction_table(_construction_documents(args.sources), fields)
            sys.stdout.buffer.write(result['csv'].encode('utf-8'))
        return
    if args.command=='drawing-compare':
        result = native_runtime.drawing_compare(json.loads(args.current.read_text()),
            json.loads(args.reference.read_text()),args.anchor,language=args.language)
        if args.format == 'csv':
            sys.stdout.buffer.write(result['csv'].encode('utf-8'))
        else:
            print(result['svg'] if args.format == 'svg' else json.dumps(result,ensure_ascii=False,indent=2))
        return
    if args.command=='calibrate-photo':
        result = native_runtime.run('studio.calibrate_photo',json.loads(args.calibration.read_text()))
        print(json.dumps(result,ensure_ascii=False,indent=2))
        return
    if args.command=='morph':
        result = native_runtime.morph_gif(json.loads(args.start.read_text()),json.loads(args.end.read_text()),
            frame_count=args.frames,alignment=args.alignment,width_px=args.width_px,
            delay_ms=args.delay_ms,repeat=args.repeat,boomerang=args.boomerang,language=args.language)
        _write_binary(result)
        return
    if args.command=='steering-gif':
        result = native_runtime.steering_gif(json.loads(args.spec.read_text()),args.from_deg,args.to_deg,
            analysis=args.analysis,frame_count=args.frames,width_px=args.width_px,delay_ms=args.delay_ms,
            repeat=args.repeat,boomerang=args.boomerang)
        _write_binary(result)
        return
    if args.command=='rider-gif':
        configuration = json.loads(args.configuration.read_text()) if args.configuration else None
        result = native_runtime.rider_gif(json.loads(args.spec.read_text()),
            configuration=configuration, phase_deg=args.phase_deg, frame_count=args.frames,
            width_px=args.width_px, delay_ms=args.delay_ms, repeat=args.repeat)
        _write_binary(result)
        return
    if args.command == 'component-bom':
        sys.stdout.write(native_runtime.component_bom(json.loads(args.spec.read_text()), args.component))
        return
    if args.command=='draw':
        document=json.loads(args.spec.read_text())
        if args.format in ('svg', 'dxf') and args.width_px is not None:
            raise ValueError('--width-px requires --format png, jpg or bmp.')
        if args.format != 'svg' and args.chainline is not None:
            raise ValueError('--chainline requires --format svg.')
        if args.format == 'svg':
            print(native_runtime.preview(document,args.view,chainline=args.chainline,components=args.component)['svg'])
        elif args.format == 'dxf':
            sys.stdout.write(native_runtime.drawing_dxf(document,args.view,components=args.component)['dxf'])
        else:
            _write_binary(native_runtime.drawing_image(document,args.view,args.format,width_px=args.width_px,components=args.component))
        return
    if args.command=='brake-boss-check':
        from .brake_evidence import shorty_boss_spacing
        result=shorty_boss_spacing(args.spacing_mm,args.uncertainty_mm,args.evidence)
    elif args.command=='brake-paul-racer-reach-check':
        from .brake_evidence import paul_racer_center_mount_reach
        result = paul_racer_center_mount_reach(args.reach_mm, args.uncertainty_mm, args.evidence)
    elif args.command=='brake-bolt-projection-check':
        from .brake_evidence import BoltProjection, flat_mount_bolt_projection
        first = BoltProjection.model_validate(args.bolt_1) if args.bolt_1 is not None else None
        second = BoltProjection.model_validate(args.bolt_2) if args.bolt_2 is not None else None
        result=flat_mount_bolt_projection(args.configuration, first, second)
    elif args.command=='brake-post-mount-thread-check':
        from .brake_evidence import CompleteThreadDepth, post_mount_complete_thread_depth
        first = CompleteThreadDepth.model_validate(args.boss_1) if args.boss_1 is not None else None
        second = CompleteThreadDepth.model_validate(args.boss_2) if args.boss_2 is not None else None
        result=post_mount_complete_thread_depth(args.configuration, first, second)
    elif args.command=='brake-rear-flat-mount-height':
        from .brake_evidence import RearFlatMountHeightDatums, rear_flat_mount_height
        if (args.cad is None) != (args.selection is None):
            raise ValueError('--cad and --selection must be supplied together')
        if args.cad is not None:
            from .flat_mount_cad import RearFlatMountCADSelection, rear_flat_mount_height_from_cad
            selection = RearFlatMountCADSelection.model_validate_json(args.selection.read_text())
            result = asyncio.run(rear_flat_mount_height_from_cad(args.cad, args.rotor_diameter_mm, selection))
        else:
            datums = RearFlatMountHeightDatums.model_validate_json(args.datums.read_text())
            result = rear_flat_mount_height(args.rotor_diameter_mm, datums)
    elif args.command=='brake-rear-flat-mount-thickness':
        from .brake_evidence import RearFlatMountThicknessDatums, rear_flat_mount_thickness
        if (args.cad is None) != (args.selection is None):
            raise ValueError('--cad and --selection must be supplied together')
        if args.cad is not None:
            from .flat_mount_cad import RearFlatMountCADThicknessSelection, rear_flat_mount_thickness_from_cad
            selection = RearFlatMountCADThicknessSelection.model_validate_json(args.selection.read_text())
            result = asyncio.run(rear_flat_mount_thickness_from_cad(args.cad, args.nominal_thickness_mm, selection))
        else:
            datums = RearFlatMountThicknessDatums.model_validate_json(args.datums.read_text())
            result = rear_flat_mount_thickness(args.nominal_thickness_mm, datums)
    elif args.command=='brake-rear-flat-mount-lateral':
        from .brake_evidence import RearFlatMountLateralDatums, rear_flat_mount_lateral
        if (args.cad is None) != (args.selection is None):
            raise ValueError('--cad and --selection must be supplied together')
        if args.cad is not None:
            from .flat_mount_cad import RearFlatMountCADLateralSelection, rear_flat_mount_lateral_from_cad
            selection = RearFlatMountCADLateralSelection.model_validate_json(args.selection.read_text())
            result = asyncio.run(rear_flat_mount_lateral_from_cad(args.cad, args.hub_spacing_mm, selection))
        else:
            datums = RearFlatMountLateralDatums.model_validate_json(args.datums.read_text())
            result = rear_flat_mount_lateral(args.hub_spacing_mm, datums)
    elif args.command=='brake-front-flat-thru-slots':
        from .brake_evidence import FrontFlatThruSlots, front_flat_thru_slots
        if (args.cad is None) != (args.selection is None):
            raise ValueError('--cad and --selection must be supplied together')
        if args.cad is not None:
            from .flat_mount_cad import FrontFlatThruCADSlotSelection, front_flat_thru_slots_from_cad
            selection = FrontFlatThruCADSlotSelection.model_validate_json(args.selection.read_text())
            result = asyncio.run(front_flat_thru_slots_from_cad(args.cad, selection))
        else:
            result = front_flat_thru_slots(FrontFlatThruSlots.model_validate_json(args.datums.read_text()))
    elif args.command=='brake-front-flat-mount-bracket':
        from .brake_evidence import FrontFlatMountBracketDatums, front_flat_mount_bracket
        if (args.cad is None) != (args.selection is None):
            raise ValueError('--cad and --selection must be supplied together')
        if args.cad is not None:
            from .flat_mount_cad import FrontFlatMountCADBracketSelection, front_flat_mount_bracket_from_cad
            selection = FrontFlatMountCADBracketSelection.model_validate_json(args.selection.read_text())
            result = asyncio.run(front_flat_mount_bracket_from_cad(args.cad, args.rotor_pair, selection))
        else:
            datums = FrontFlatMountBracketDatums.model_validate_json(args.datums.read_text())
            result = front_flat_mount_bracket(args.rotor_pair, datums)
    elif args.command=='brake-rear-flat-mount-report':
        from .rear_flat_mount_report import RearFlatMountReportInput, rear_flat_mount_interface_report
        result = rear_flat_mount_interface_report(RearFlatMountReportInput.model_validate_json(args.input.read_text()))
    elif args.command=='brake-is-rear-mount-report':
        from .brake_evidence import RearISMountReportInput, rear_is_mount_interface_report
        result = rear_is_mount_interface_report(RearISMountReportInput.model_validate_json(args.input.read_text()))
    elif args.command=='brake-is-fork-hole-check':
        from .brake_evidence import ForkMountDimension, is_fork_hole_dimensions
        dimensions = [ForkMountDimension.model_validate(value) if value is not None else None
                      for value in (args.spacing, args.upper_bore, args.lower_bore)]
        result=is_fork_hole_dimensions(args.configuration, *dimensions)
    elif args.command=='brake-is-fork-thickness-check':
        from .brake_evidence import ForkMountDimension, is_fork_lug_thickness
        dimensions = [ForkMountDimension.model_validate(value) if value is not None else None
                      for value in (args.upper_lug, args.lower_lug)]
        result=is_fork_lug_thickness(args.configuration, *dimensions)
    elif args.command=='brake-is-fork-axle-check':
        from .brake_evidence import ISForkAxleDatums, is_fork_axle_datum
        datums = ISForkAxleDatums.model_validate_json(args.datums.read_text()) if args.datums is not None else None
        result = is_fork_axle_datum(args.configuration, datums)
    elif args.command=='brake-is-fork-cad-check':
        from .is_fork_cad import ISForkCADSelection, is_fork_axle_from_cad
        selection = ISForkCADSelection.model_validate_json(args.selection.read_text())
        result = asyncio.run(is_fork_axle_from_cad(args.cad, selection, args.configuration))
    elif args.command=='brake-post-mount-lateral-check':
        from .brake_evidence import post_mount_lateral_datum
        result=post_mount_lateral_datum(args.configuration, args.hub_standard, args.offset_mm,
                                       args.uncertainty_mm, args.evidence)
    elif args.command=='brake-zipp-rotor-seat-check':
        from .brake_evidence import zipp_rear_rotor_seat
        result=zipp_rear_rotor_seat(args.configuration, args.hub_standard, args.offset_mm,
                                   args.uncertainty_mm, args.evidence)
    elif args.command=='frame-bag-template':
        document=json.loads(args.spec.read_text())
        if args.format == 'svg':
            print(native_runtime.run('project.frame_bag_template', {'document': document})['svg'])
        else:
            payload = {'document': document}
            if args.format == 'pdf-a4':
                payload['paper'] = 'a4'
            _write_binary(native_runtime.run('studio.frame_bag_pdf', payload))
        return
    elif args.command in ('front-end','seating','drivetrain','brakes','fenders','pump','rack','cables','cargo','mass-properties'):
        operation={'front-end':'assembly.front_end','seating':'assembly.seating','drivetrain':'assembly.drivetrain','brakes':'assembly.brakes','fenders':'assembly.fenders','pump':'assembly.pump','rack':'assembly.rack','cables':'assembly.cables','cargo':'assembly.cargo','mass-properties':'assembly.mass_properties'}[args.command]
        result=native_runtime.run(operation,{'document':json.loads(args.spec.read_text()),'changes':args.changes})['document']
    elif args.command=='front-stack-check':
        from .front_stack import FrontStackMeasurements, check_front_stack
        measurements = FrontStackMeasurements.model_validate(args.measurements) if args.measurements is not None else None
        result = check_front_stack(json.loads(args.spec.read_text()), measurements)
    elif args.command=='geometry':
        payload = {'document':json.loads(args.spec.read_text()),'changes':args.changes,
                   'mode':args.mode,'values':args.values,'constraints':args.constraints}
        if args.wheel_changes is not None:
            payload['wheel_changes'] = args.wheel_changes
        result = native_runtime.run('project.geometry',payload)['document']
    elif args.command=='new':
        result=native_runtime.run('project.new',{'preset':args.preset,'name':args.name})['document']
    elif args.command=='size-run':
        result=native_runtime.run('project.size_run', json.loads(args.request.read_text()))
    elif args.command=='project-presets':
        result=native_runtime.run('project.presets',{})['presets']
    elif args.command=='accessories':
        result=native_runtime.run('assembly.accessories', {'document':json.loads(args.spec.read_text()),
            'mounts':json.loads(args.mounts.read_text())})['document']
    elif args.command=='rider':
        payload = {'document': json.loads(args.spec.read_text())}
        if args.configuration is not None:
            payload['configuration'] = json.loads(args.configuration.read_text())
        if args.save_configuration or args.remove:
            if args.phase_deg is not None or args.cycle_frames:
                raise ValueError('A phase override and cycle frames are only available for a rider study')
            if args.remove:
                payload['configuration'] = None
            else:
                payload.setdefault('configuration', {})
            saved = native_runtime.run('assembly.rider', payload)
            result = saved.pop('document')
            if saved:
                print(json.dumps(saved), file=sys.stderr)
        else:
            if args.phase_deg is not None:
                payload['phase_deg'] = args.phase_deg
            if args.cycle_frames:
                payload['include_frames'] = True
            result = native_runtime.run('project.rider', payload)
    elif args.command=='fit':
        payload = {'document': json.loads(args.spec.read_text())}
        for field in ('scheme', 'measurements'):
            path = getattr(args, field)
            if path is not None:
                payload[field] = json.loads(path.read_text())
        if args.scheme_preset is not None:
            payload['scheme'] = args.scheme_preset
        if args.apply is None:
            result = native_runtime.run('project.fit', payload)
        else:
            result = native_runtime.run('project.fit.apply', {**payload, 'target': args.apply})['document']
    elif args.command=='uci-check':
        payload = {'document':json.loads(args.spec.read_text()), 'profile':args.profile}
        if args.measurements:
            payload['measurements'] = json.loads(args.measurements.read_text())
        result = native_runtime.run('project.uci', payload)
    elif args.command=='lean':
        result=native_runtime.run('project.lean', {'document':json.loads(args.spec.read_text()),
            'side':args.side, 'angle_deg':args.angle_deg, 'phase':args.phase})
    elif args.command=='workshop':
        from .core_payloads import workshop_allowance
        result=native_runtime.run('frame.workshop',{'document':json.loads(args.spec.read_text()),'setup':{
            'origin':args.origin,'tilt_deg':args.tilt_deg,
            'head_lower_extension_mm':args.head_lower_extension_mm,'head_upper_extension_mm':args.head_upper_extension_mm,
            **workshop_allowance(args.head_allowance_mm, args.bb_allowance_mm)},
            'fillers':True, **({'stock':json.loads(args.stock.read_text())} if args.stock else {})})
        if args.format != 'json':
            sys.stdout.buffer.write(result[args.format.replace('-','_')].encode('utf-8'))
            return
    elif args.command=='miter-cnc':
        if args.format in ('end-gcode', 'drill-gcode') and args.end_joint is None:
            parser.error(f'--format {args.format} requires --end-joint')
        payload = {'document':json.loads(args.spec.read_text()), 'joint':args.joint,
                   'machine':json.loads(args.machine.read_text())}
        if args.end_joint is not None:
            payload['end_joint'] = args.end_joint
        if args.head_diameters is not None:
            payload['head_diameters_mm'] = args.head_diameters
        result = native_runtime.run('frame.miter_cnc', payload)
        if args.format == 'drill-gcode':
            if 'drill' not in result:
                parser.error('--format drill-gcode requires a drill section in --machine')
            print(result['drill']['gcode'], end='')
            return
        if args.format != 'json':
            program = result if args.end_joint is None else result['programs'][int(args.format == 'end-gcode')]
            print(program['gcode'], end='')
            return
    elif args.command=='miter':
        payload={'document':json.loads(args.spec.read_text()),'joint':args.joint}
        if args.head_diameters is not None:
            payload['head_diameters_mm']=args.head_diameters
        output = 'svg' if args.svg else args.format
        if args.paper is not None and output != 'pdf':
            parser.error('--paper requires --format pdf')
        if output in ('pdf', 'dxf'):
            payload['template_format'] = output
            if args.paper is not None:
                payload['paper'] = args.paper
        elif output == 'svg':
            payload['include_template_geometry'] = True
        result=native_runtime.run('frame.miter',payload)
        if output:
            if result['template_svg'] is None:
                if result['source'].get('path_kind') == 'arc':
                    raise ValueError('A curved bridge has a 3D cut profile only. Use JSON output for contour points.')
                raise ValueError('Incomplete joint profile cannot be exported.')
            if output == 'svg':
                print(result['template_svg'])
            else:
                sys.stdout.buffer.write(base64.b64decode(result['template_export']['content_base64'], validate=True))
            return
    elif args.command == 'share-export':
        from .private_share import MAX_PROJECT_BYTES, write_share

        with args.spec.open('rb') as stream:
            raw = stream.read(MAX_PROJECT_BYTES + 1)
        if len(raw) > MAX_PROJECT_BYTES:
            raise ValueError('Il progetto supera il limite di 512 kB per la condivisione.')
        write_share(json.loads(raw.decode('utf-8')), args.destination, args.key_file)
        return
    elif args.command == 'share-open':
        from .private_share import MAX_SHARE_BYTES, open_share, write_opened_project

        with args.share.open('rb') as stream:
            raw = stream.read(MAX_SHARE_BYTES + 1)
        with args.key_file.open(encoding='ascii') as stream:
            key = stream.read(65)
        if len(key) > 64:
            raise ValueError('Il file della chiave di condivisione non è valido.')
        result = open_share(raw, key)
        if args.output is not None:
            write_opened_project(result, args.output)
            return
    elif args.command == 'share-token':
        from .share_relay_client import generate_token

        generate_token(args.output)
        return
    elif args.command == 'share-serve':
        from .share_relay import serve_shared_projects

        serve_shared_projects(args.database, args.owner_token_file, args.port, args.archive_token_file, args.allow_public_archive)
        return
    elif args.command == 'share-publish':
        from .share_relay_client import publish_share

        result = publish_share(args.origin, args.share, args.owner_token_file, args.read_token_file, args.ttl)
    elif args.command == 'share-fetch':
        from .share_relay_client import fetch_share

        fetch_share(args.url, args.read_token_file, args.destination)
        return
    elif args.command == 'share-revoke':
        from .share_relay_client import revoke_share

        revoke_share(args.url, args.owner_token_file)
        return
    elif args.command == 'share-index':
        from .share_relay_client import index_share
        index_share(args.url, args.owner_token_file, args.title)
        return
    elif args.command == 'share-unindex':
        from .share_relay_client import unindex_share
        unindex_share(args.url, args.owner_token_file)
        return
    elif args.command == 'share-search':
        from .share_relay_client import search_shared_archive
        result = search_shared_archive(args.origin, args.archive_token_file, args.query)
    elif args.command == 'share-grant':
        from .share_relay_client import grant_share
        result = grant_share(args.url,args.owner_token_file,args.read_token_file)
    elif args.command == 'share-grants':
        from .share_relay_client import list_share_grants
        result = list_share_grants(args.url,args.owner_token_file)
    elif args.command == 'share-revoke-grant':
        from .share_relay_client import revoke_share_grant
        revoke_share_grant(args.url,args.owner_token_file,args.grant_id)
        return
    elif args.command == 'public-publish':
        from .share_relay_client import publish_public_project
        result=publish_public_project(args.origin,args.project,args.owner_token_file,args.title,args.confirm_public)
    elif args.command == 'public-list':
        from .share_relay_client import list_public_projects
        result=list_public_projects(args.origin,args.query)
    elif args.command == 'public-open':
        from .share_relay_client import open_public_project
        open_public_project(args.url,args.destination)
        return
    elif args.command == 'public-unpublish':
        from .share_relay_client import unpublish_public_project
        unpublish_public_project(args.url,args.owner_token_file)
        return
    elif args.command=='archive':
        archive = ProjectArchive()
        if args.archive_command=='save':
            result = archive.save(json.loads(args.spec.read_text(encoding='utf-8')), note=args.note)
        elif args.archive_command=='list':
            result = archive.list(args.query, args.limit, args.before)
        else:
            result = archive.get(args.revision)['document']
    elif args.command=='template':
        document = json.loads(args.spec.read_text())
        if args.template_command=='export':
            result = native_runtime.run('project.template.extract', {'document':document, 'kind':args.kind})['template']
        else:
            result = native_runtime.run('project.template.apply', {'document':document,
                'template':json.loads(args.template.read_text())})['document']
    elif args.command=='appearance':
        result = native_runtime.run('project.appearance', {'document':json.loads(args.spec.read_text()),
            'appearance':json.loads(args.configuration.read_text())})['document']
    elif args.command=='joining':
        changes = json.loads(args.changes.read_text()) if args.changes else None
        output = native_runtime.run('project.joining', {'document':json.loads(args.spec.read_text()), 'changes':changes})
        result = output['document'] if args.changes else output['joining']
    elif args.command=='frame-evidence':
        result = native_runtime.run('project.evidence', {'document':json.loads(args.spec.read_text()),
            'changes':json.loads(args.changes.read_text())})['document']
    elif args.command=='power-unit':
        document = json.loads(args.spec.read_text())
        configuration = json.loads(args.configuration.read_text()) if args.configuration else None
        if args.build:
            result = asyncio.run(build_power_unit(document,configuration))
        else:
            payload = {'document':document}
            if configuration is not None:
                payload['configuration'] = configuration
            result = native_runtime.run('project.power_unit',payload)
    elif args.command=='power-unit-document-create':
        from .power_unit_document import create_power_unit_document
        configuration = json.loads(args.configuration.read_text()) if args.configuration else None
        result = create_power_unit_document(json.loads(args.spec.read_text()), configuration).model_dump(mode='json')
    elif args.command in ('power-unit-document-load', 'power-unit-document-solve'):
        from .power_unit_document import load_power_unit_document
        source, solved = load_power_unit_document(json.loads(args.study.read_text()))
        result = source.model_dump(mode='json') if args.command.endswith('-load') else solved
    elif args.command=='power-unit-document-apply-battery':
        from .power_unit_document import apply_battery_preset
        result = apply_battery_preset(json.loads(args.study.read_text()),
                                      json.loads(args.preset.read_text())).model_dump(mode='json')
    elif args.command=='power-unit-document-apply-housing':
        from .power_unit_document import apply_housing_preset
        result = apply_housing_preset(json.loads(args.study.read_text()),
                                      json.loads(args.preset.read_text())).model_dump(mode='json')
    elif args.command=='tandem-document-create':
        from .tandem_document import create_tandem_document
        configuration = json.loads(args.configuration.read_text()) if args.configuration else None
        result = create_tandem_document(json.loads(args.spec.read_text()), configuration).model_dump(mode='json')
    elif args.command=='tandem-document-load':
        from .tandem_document import load_tandem_document
        source, _ = load_tandem_document(json.loads(args.study.read_text()))
        result = source.model_dump(mode='json')
    elif args.command=='tandem-document-solve':
        from .tandem_document import load_tandem_document
        _, result = load_tandem_document(json.loads(args.study.read_text()))
    elif args.command=='tandem-document-build':
        from .tandem_document import start_tandem_document_job
        result = start_tandem_document_job(json.loads(args.study.read_text()), idempotency_key=args.key)
    elif args.command=='tandem':
        payload = {'document':json.loads(args.spec.read_text())}
        if args.configuration is not None:
            payload['configuration'] = json.loads(args.configuration.read_text())
        result = (asyncio.run(build_tandem(payload['document'], payload.get('configuration')))
                  if args.build else native_runtime.run('project.tandem',payload))
    elif args.command=='bakfiets-document-create':
        from .bakfiets_document import create_bakfiets_document
        configuration = json.loads(args.configuration.read_text()) if args.configuration else None
        result = create_bakfiets_document(json.loads(args.spec.read_text()), configuration, args.angle_deg, args.bucket_wall_mm).model_dump(mode='json')
    elif args.command=='bakfiets-document-load':
        from .bakfiets_document import load_bakfiets_document
        source, _ = load_bakfiets_document(json.loads(args.study.read_text()))
        result = source.model_dump(mode='json')
    elif args.command=='bakfiets-document-solve':
        from .bakfiets_document import load_bakfiets_document
        _, result = load_bakfiets_document(json.loads(args.study.read_text()))
    elif args.command=='bakfiets-document-build':
        from .bakfiets_document import start_bakfiets_document_job
        result = start_bakfiets_document_job(json.loads(args.study.read_text()), idempotency_key=args.key)
    elif args.command=='beam-document-create':
        from .beam_study import create_beam_document
        rear_support = json.loads(args.rear_support.read_text()) if args.rear_support else None
        result = create_beam_document(json.loads(args.spec.read_text()),rear_support).model_dump(mode='json')
    elif args.command in ('beam-document-load','beam-document-solve'):
        from .beam_study import load_beam_document
        study, solved = load_beam_document(json.loads(args.study.read_text()))
        result = study.model_dump(mode='json') if args.command.endswith('load') else solved
    elif args.command=='beam-document-build':
        from .beam_study import build_beam
        result = asyncio.run(build_beam(json.loads(args.study.read_text())))
    elif args.command=='bakfiets':
        payload = {'document':json.loads(args.spec.read_text()), 'handlebar_deg':args.angle_deg}
        if args.configuration is not None:
            payload['configuration'] = json.loads(args.configuration.read_text())
        result = (asyncio.run(build_bakfiets(payload['document'], payload.get('configuration'), args.angle_deg))
                  if args.build else native_runtime.run('project.bakfiets',payload))
    elif args.command=='longtail':
        from .cargo_longtail import render_svg, study_longtail
        result = study_longtail(json.loads(args.spec.read_text()),
                                json.loads(args.configuration.read_text()))
        if args.svg is not None:
            args.svg.write_text(render_svg(result))
    elif args.command=='boss-access':
        result = native_runtime.run('project.boss_access', {'document':json.loads(args.spec.read_text()),
            'configuration':json.loads(args.configuration.read_text())})
    elif args.command=='cable-steering':
        result = native_runtime.run('project.cable_steering', {'document':json.loads(args.spec.read_text()),
            'configuration':json.loads(args.configuration.read_text())})
    elif args.command=='steering':
        payload = {'document':json.loads(args.spec.read_text()), 'angle_deg':args.angle_deg,
                   'step_deg':args.step_deg, 'tolerance_mm':args.tolerance_mm, 'analysis':args.analysis}
        if args.mounted_clearance is not None:
            payload['mounted_clearance'] = json.loads(args.mounted_clearance.read_text())
        result = native_runtime.run('project.steering', payload)
    elif args.command=='fork-steering-envelope':
        result=native_runtime.run('project.fork_steering_envelope', {'document':json.loads(args.spec.read_text()),
            'from_deg':args.from_deg, 'to_deg':args.to_deg, 'max_step_deg':args.max_step_deg,
            'max_step_mm':args.max_step_mm, 'tolerance_mm':args.tolerance_mm})
    elif args.command=='fork-travel':
        result=native_runtime.run('project.fork_travel', {'document':json.loads(args.spec.read_text()),
            'max_step_mm':args.max_step_mm, 'tolerance_mm':args.tolerance_mm,
            'steering_angle_deg':args.steering_angle_deg})
    elif args.command=='rear-triangle':
        payload={'document':json.loads(args.spec.read_text())}
        if args.configuration is not None:
            payload['configuration']=json.loads(args.configuration.read_text())
        result=native_runtime.run('project.rear_triangle',payload)['document']
    elif args.command=='component-library':
        result=native_runtime.run('component.library',{})
    elif args.command=='component-validate':
        result=native_runtime.run('component.validate',{'preset':json.loads(args.preset.read_text())})['preset']
    elif args.command=='library-validate':
        result=native_runtime.run('component.validate_library',{'library':json.loads(args.library.read_text())})['library']
    elif args.command=='component-extract':
        result=native_runtime.run('component.extract',{'document':json.loads(args.spec.read_text()),
            'slot':args.slot,'id':args.id,'name':args.name,'revision':args.revision})['preset']
    elif args.command=='component-apply':
        result=native_runtime.run('component.apply',{'document':json.loads(args.spec.read_text()),
            'slot':args.slot,'preset':json.loads(args.preset.read_text())})
        if args.document: result=result['document']
    elif args.command=='component-inspect':
        result=native_runtime.run('component.inspect',{'document':json.loads(args.spec.read_text())})
    elif args.command=='project-review':
        result=native_runtime.preview(json.loads(args.spec.read_text()))['project_review']
    elif args.command == 'freecad-step':
        from .freecad_export import build_freecad_step
        result = build_freecad_step(json.loads(args.spec.read_text()), args.output)
    elif args.command=='freecad-build':
        from .freecad_export import build_freecad
        result=build_freecad(json.loads(args.spec.read_text()), args.output)
    elif args.command in ('assembly-solve','assembly-build'):
        payload=json.loads(args.spec.read_text())
        result=(native_runtime.run('assembly.solve',{'document':payload}) if args.command=='assembly-solve'
                else asyncio.run(build_assembly(AssemblyDocument.model_validate(payload), miter_joints=args.miter_joint)))
    elif args.command=='catalog-coverage':
        from .catalog_coverage import coverage
        result = coverage()
    elif args.command=='catalog-schema': result=Catalog.model_json_schema()
    elif args.command=='catalog-manifest':
        from .catalog import catalog_manifest
        result=catalog_manifest()
    elif args.command=='catalog-source-verify':
        from .catalog import verify_source_bytes
        from .asset_verification import MAX_ASSET_BYTES
        with args.path.open('rb') as stream: data=stream.read(MAX_ASSET_BYTES+1)
        if len(data)>MAX_ASSET_BYTES: raise ValueError('Source exceeds the supported size limit')
        supplied_catalog=json.loads(args.catalog_file.read_text()) if args.catalog_file else None
        result=verify_source_bytes(args.source_id,data,supplied_catalog)
    elif args.command=='asset-verify':
        from .asset_verification import verify_asset
        result=verify_asset(args.path,json.loads(args.metadata.read_text()))
    elif args.command=='mount-reference':
        from .reference_mount import mount_catalog_reference
        result = asyncio.run(mount_catalog_reference(json.loads(args.spec.read_text()), args.component_id))
    elif args.command in ('mount-yoke', 'mount-accessory'):
        from .asset_verification import MAX_ASSET_BYTES
        from .catalog_schema import AssetDatum
        from .project_tasks import AccessoryCorridorCheck, AccessoryFastenerCheck, SuppliedStep, YokeImport
        from .reference_mount import mount_supplied_accessory, mount_supplied_yoke
        parameter_model = SuppliedStep if args.command == 'mount-accessory' else YokeImport
        parameters = parameter_model.model_validate_json(args.parameters.read_text())
        target = AssetDatum.model_validate_json(args.target.read_text())
        with args.step.open('rb') as stream:
            data = stream.read(MAX_ASSET_BYTES + 1)
        document = json.loads(args.spec.read_text())
        if args.command == 'mount-accessory':
            corridor = AccessoryCorridorCheck.model_validate_json(args.boss_cylinder.read_text()) if args.boss_cylinder else None
            capsule = AccessoryCorridorCheck.model_validate_json(args.boss_capsule.read_text()) if args.boss_capsule else None
            fastener = AccessoryFastenerCheck.model_validate_json(args.boss_fastener.read_text()) if args.boss_fastener else None
            result = asyncio.run(mount_supplied_accessory(
                document, args.kind, parameters, target, data, corridor, capsule, fastener))
        else:
            result = asyncio.run(mount_supplied_yoke(
                document, parameters, target, data, args.chainring_id,
                check_rear_tire=args.check_rear_tire, check_crank_arms=args.check_crank_arms,
                check_crank_sweep=args.check_crank_sweep, check_chainstay_crank_sweep=args.check_chainstay_crank_sweep,
            ))
    elif args.command=='catalog-validate':
        catalog=Catalog.model_validate_json(args.path.read_text())
        result={'valid':True,'components':len(catalog.components),'tubes':len(catalog.tubes),'sources':len(catalog.sources)}
    elif args.command=='preset-schema': result=CSVImportPreset.model_json_schema()
    elif args.command=='preset-list': result=list_presets()
    elif args.command=='preset-save': result=save_preset(CSVImportPreset.model_validate_json(args.preset.read_text()))
    elif args.command=='import-bcad':
        from .bcad import import_bcad, MAX_BYTES
        with args.bcad.open('rb') as stream:
            text = stream.read(MAX_BYTES+1).decode('utf-8')
        result = import_bcad(text, args.preset, args.name)
        if args.document: result=result['document']
    elif args.command=='import-bikegeocalc':
        from .bikegeocalc import import_bikegeocalc, MAX_BYTES
        if args.file is not None:
            with args.file.open('rb') as stream:
                raw = stream.read(MAX_BYTES + 1)
            if len(raw) > MAX_BYTES:
                parser.error('The geometry calculator export exceeds 64 kB.')
            try:
                source = raw.decode('utf-8-sig')
            except UnicodeDecodeError:
                parser.error('The geometry calculator export must be UTF-8 JSON.')
            result = import_bikegeocalc(source, 'file')
        else:
            result = import_bikegeocalc(args.link, 'link')
        if args.document:
            result = result['document']
    elif args.command=='import-csv':
        preset=CSVImportPreset.model_validate_json(args.preset.read_text())
        result=import_with_preset(args.csv.read_bytes().decode('utf-8'),preset,args.row)
        if args.document:
            if len(result['results'])!=1: parser.error('--document requires exactly one row; use --row')
            result=result['results'][0]['document']
    elif args.command=='schema': result=SpecDocument.model_json_schema()
    elif args.command=='compare': result=native_runtime.run('document.compare',{'before':json.loads(args.before.read_text()),'after':json.loads(args.after.read_text())})
    elif args.command=='project-connectivity':
        payload = {'document': json.loads(args.spec.read_text())}
        if args.kind is not None:
            payload['kind'] = args.kind
        if args.configuration is not None:
            payload['configuration'] = json.loads(args.configuration.read_text())
        if args.angle_deg is not None:
            payload['handlebar_deg'] = args.angle_deg
        result = query_project_connectivity(payload)
    elif args.command=='frame-graph':
        derived = frame_to_graph(json.loads(args.spec.read_text()))
        result = derived['graph'] if args.graph_only else derived
    elif args.command=='normalize': result=native_runtime.run('document.normalize',{'document':json.loads(args.spec.read_text())})['document']
    elif args.command=='catalog': result=search(args.query,args.kind,[DimensionFilter.model_validate_json(d) for d in args.dimension],args.interface,args.geometry_status,args.geometry_quality)
    elif args.command=='export-db': result=export_sqlite(args.path)
    elif args.command=='catalog-update':
        from .catalog import update_catalog_sqlite
        source_files = dict(args.source)
        if len(source_files) != len(args.source): raise ValueError('Duplicate source ID')
        result=update_catalog_sqlite(args.path,json.loads(args.catalog_file.read_text()),source_files,args.require_all_sources)
    else:
        payload=json.loads(args.spec.read_text())
        if args.command in ('interfaces','solve','connectivity'):
            operation={'interfaces':'frame.interfaces', 'solve':'frame.solve', 'connectivity':'frame.connectivity'}[args.command]
            result=native_runtime.run(operation,{'document':payload})
        else:
            document=load_document(payload)
            spec=document.geometry
            options={'document':document,'miter_joints':args.miter_joint}
            result=(compile_frame(spec, **options) if args.command=='plan'
                    else asyncio.run(build_frame(spec, **options)))
    print(json.dumps(result,indent=2,allow_nan=False))

def main():
    try:
        _main()
    except native_runtime.NativeCoreError as exc:
        print(json.dumps({'errors': exc.errors}, ensure_ascii=False), file=sys.stderr)
        raise SystemExit(2) from None
    except native_runtime.NativeCoreUnavailable as exc:
        print(f'Native core unavailable: {exc}', file=sys.stderr)
        raise SystemExit(2) from None
    except ValueError as exc:
        print(f'Invalid input: {exc}', file=sys.stderr)
        raise SystemExit(2) from None
    except ArchiveUnavailable as exc:
        print(str(exc), file=sys.stderr)
        raise SystemExit(2) from None
    except FreeCADRuntimeError as exc:
        print(f'FreeCAD build failed: {exc}', file=sys.stderr)
        raise SystemExit(2) from None
    except OSError as exc:
        print(f'File access failed: {exc}', file=sys.stderr)
        raise SystemExit(2) from None


if __name__=='__main__': main()
