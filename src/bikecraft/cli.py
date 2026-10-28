import argparse
import asyncio
import json
from pathlib import Path
from .specifications import SpecDocument, load_document, normalize_document, compare_documents
from .catalog import search, export_sqlite
from .geometry import solve
from .interfaces import frame_interfaces
from .solidcraft import compile_frame, build_frame


def main():
    parser=argparse.ArgumentParser(prog='bikecraft')
    sub=parser.add_subparsers(dest='command',required=True)
    for name in ['solve','plan','build','interfaces','normalize']:
        p=sub.add_parser(name); p.add_argument('spec',type=Path)
    sub.add_parser('schema')
    p=sub.add_parser('compare'); p.add_argument('before',type=Path); p.add_argument('after',type=Path)
    p=sub.add_parser('catalog'); p.add_argument('query',nargs='?',default=''); p.add_argument('--kind')
    p=sub.add_parser('export-db'); p.add_argument('path',type=Path)
    args=parser.parse_args()
    if args.command=='schema': result=SpecDocument.model_json_schema()
    elif args.command=='compare': result=compare_documents(json.loads(args.before.read_text()),json.loads(args.after.read_text()))
    elif args.command=='normalize': result=normalize_document(json.loads(args.spec.read_text()))['document']
    elif args.command=='catalog': result=search(args.query,args.kind)
    elif args.command=='export-db': result=export_sqlite(args.path)
    else:
        document=load_document(json.loads(args.spec.read_text()))
        spec=document.geometry
        result={'interfaces':frame_interfaces,'solve':solve,'plan':compile_frame,'build':lambda s:asyncio.run(build_frame(s,document=document))}[args.command](spec)
    print(json.dumps(result,indent=2,allow_nan=False))

if __name__=='__main__': main()
