import argparse
import asyncio
import json
from pathlib import Path
from .specifications import SpecDocument, load_document, normalize_document, compare_documents
from .catalog import search, export_sqlite
from .catalog_schema import Catalog, DimensionFilter
from .presets import CSVImportPreset, save_preset, list_presets, import_with_preset
from .geometry import solve
from .interfaces import frame_interfaces
from .solidcraft import compile_frame, build_frame, build_assembly
from .assembly import AssemblyDocument, load_project, resolve_assembly, add_front_end
from .projects import create_project, list_project_presets


def main():
    parser=argparse.ArgumentParser(prog='bikecraft')
    sub=parser.add_subparsers(dest='command',required=True)
    for name in ['solve','plan','build','interfaces','normalize']:
        p=sub.add_parser(name); p.add_argument('spec',type=Path)
    p=sub.add_parser('draw',help='Render the project to SVG')
    p.add_argument('spec',type=Path); p.add_argument('--view',choices=['side','top','cockpit'],default='side')
    p=sub.add_parser('studio',help='Run the local 2D editor')
    p.add_argument('spec',type=Path,nargs='?'); p.add_argument('--port',type=int,default=8769)
    p=sub.add_parser('new',help='Create a generic project as JSON')
    p.add_argument('--preset',default='blank')
    p.add_argument('--name')
    sub.add_parser('project-presets')
    p=sub.add_parser('front-end',help='Add and configure a generic fork and cockpit assembly')
    p.add_argument('spec',type=Path)
    p.add_argument('--changes',type=json.loads,default={})
    p=sub.add_parser('geometry',help='Edit geometry and persistent constraints atomically')
    p.add_argument('spec',type=Path)
    p.add_argument('--mode')
    p.add_argument('--values',type=json.loads)
    p.add_argument('--changes',type=json.loads,default={})
    p.add_argument('--constraints',type=json.loads)
    for name in ('assembly-solve', 'assembly-build'):
        p=sub.add_parser(name); p.add_argument('spec',type=Path)
    p=sub.add_parser('core-run',help='Run a versioned request through the Python reference adapter')
    p.add_argument('request',type=Path)
    sub.add_parser('core-schema',help='Export request and response JSON schemas for contract v1')
    sub.add_parser('schema')
    sub.add_parser('catalog-schema')
    p=sub.add_parser('catalog-validate'); p.add_argument('path',type=Path)
    sub.add_parser('preset-schema')
    sub.add_parser('preset-list')
    p=sub.add_parser('preset-save'); p.add_argument('preset',type=Path)
    p=sub.add_parser('import-csv'); p.add_argument('csv',type=Path); p.add_argument('--preset',required=True,type=Path)
    p.add_argument('--row',action='append',type=int); p.add_argument('--document',action='store_true',help='Emit one buildable document; requires exactly one imported row')
    p=sub.add_parser('compare'); p.add_argument('before',type=Path); p.add_argument('after',type=Path)
    p=sub.add_parser('catalog'); p.add_argument('query',nargs='?',default=''); p.add_argument('--kind')
    p.add_argument('--interface'); p.add_argument('--geometry-status')
    p.add_argument('--dimension',action='append',default=[],help='JSON range: name, unit, minimum and/or maximum')
    p=sub.add_parser('export-db'); p.add_argument('path',type=Path)
    args=parser.parse_args()
    if args.command=='core-run':
        from .reference_engine import execute
        try:
            request=json.loads(args.request.read_text())
        except (OSError, UnicodeError, json.JSONDecodeError) as exc:
            parser.error(str(exc))
        response=execute(request)
        print(json.dumps(response,indent=2,allow_nan=False))
        if not response['ok']: raise SystemExit(2)
        return
    if args.command=='core-schema':
        from .core_contract import CoreRequest, CoreResponse
        from .reference_engine import operation_schemas
        print(json.dumps({'contract_version':1,'request':CoreRequest.model_json_schema(),
                          'response':CoreResponse.model_json_schema(),'operations':operation_schemas()},indent=2))
        return
    if args.command=='studio':
        from .studio import serve
        document=load_project(json.loads(args.spec.read_text())) if args.spec else create_project()
        serve(document,args.port)
        return
    if args.command=='draw':
        from .drawing import draw_assembly, draw_frame
        document=load_project(json.loads(args.spec.read_text()))
        print(draw_assembly(document,args.view) if isinstance(document,AssemblyDocument) else draw_frame(document.geometry,args.view))
        return
    if args.command=='front-end':
        from .project_edits import apply_project_changes
        document=add_front_end(load_project(json.loads(args.spec.read_text())))
        result=apply_project_changes(document,{}, {},front_end_changes=args.changes).model_dump(mode='json')
    elif args.command=='geometry':
        from .projects import apply_geometry_transaction
        document=load_document(json.loads(args.spec.read_text()))
        result=apply_geometry_transaction(document,changes=args.changes,mode=args.mode,
                                          values=args.values,constraints=args.constraints).model_dump(mode='json')
    elif args.command=='new':
        result=create_project(args.preset,args.name).model_dump(mode='json')
    elif args.command=='project-presets':
        result=list_project_presets()
    elif args.command in ('assembly-solve','assembly-build'):
        document=AssemblyDocument.model_validate_json(args.spec.read_text())
        result=resolve_assembly(document) if args.command=='assembly-solve' else asyncio.run(build_assembly(document))
    elif args.command=='catalog-schema': result=Catalog.model_json_schema()
    elif args.command=='catalog-validate':
        catalog=Catalog.model_validate_json(args.path.read_text())
        result={'valid':True,'components':len(catalog.components),'tubes':len(catalog.tubes),'sources':len(catalog.sources)}
    elif args.command=='preset-schema': result=CSVImportPreset.model_json_schema()
    elif args.command=='preset-list': result=list_presets()
    elif args.command=='preset-save': result=save_preset(CSVImportPreset.model_validate_json(args.preset.read_text()))
    elif args.command=='import-csv':
        preset=CSVImportPreset.model_validate_json(args.preset.read_text())
        result=import_with_preset(args.csv.read_bytes().decode('utf-8'),preset,args.row)
        if args.document:
            if len(result['results'])!=1: parser.error('--document requires exactly one row; use --row')
            result=result['results'][0]['document']
    elif args.command=='schema': result=SpecDocument.model_json_schema()
    elif args.command=='compare': result=compare_documents(json.loads(args.before.read_text()),json.loads(args.after.read_text()))
    elif args.command=='normalize': result=normalize_document(json.loads(args.spec.read_text()))['document']
    elif args.command=='catalog': result=search(args.query,args.kind,[DimensionFilter.model_validate_json(d) for d in args.dimension],args.interface,args.geometry_status)
    elif args.command=='export-db': result=export_sqlite(args.path)
    else:
        document=load_document(json.loads(args.spec.read_text()))
        spec=document.geometry
        result={'interfaces':frame_interfaces,'solve':solve,'plan':compile_frame,'build':lambda s:asyncio.run(build_frame(s,document=document))}[args.command](spec)
    print(json.dumps(result,indent=2,allow_nan=False))

if __name__=='__main__': main()
