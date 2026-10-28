import argparse
import asyncio
import json
from pathlib import Path
from .models import FrameSpec
from .catalog import search, export_sqlite
from .geometry import solve
from .interfaces import frame_interfaces
from .solidcraft import compile_frame, build_frame


def main():
    parser=argparse.ArgumentParser(prog='bikecraft')
    sub=parser.add_subparsers(dest='command',required=True)
    for name in ['solve','plan','build','interfaces']:
        p=sub.add_parser(name); p.add_argument('spec',type=Path)
    p=sub.add_parser('catalog'); p.add_argument('query',nargs='?',default=''); p.add_argument('--kind')
    p=sub.add_parser('export-db'); p.add_argument('path',type=Path)
    args=parser.parse_args()
    if args.command=='catalog': result=search(args.query,args.kind)
    elif args.command=='export-db': result=export_sqlite(args.path)
    else:
        spec=FrameSpec.model_validate_json(args.spec.read_text())
        result={'interfaces':frame_interfaces,'solve':solve,'plan':compile_frame,'build':lambda s:asyncio.run(build_frame(s))}[args.command](spec)
    print(json.dumps(result,indent=2,allow_nan=False))

if __name__=='__main__': main()
