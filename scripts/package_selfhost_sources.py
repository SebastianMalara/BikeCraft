#!/usr/bin/env python3
"""Collect the corresponding sources identified by the self-hosted binary audit."""
import argparse
import csv
import hashlib
from pathlib import Path
import shutil
import tarfile
import tempfile
from urllib.request import urlopen

LOCK = Path(__file__).resolve().parents[1] / 'docs/deploy/selfhost-sources.tsv'


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def add_file(archive, path, name):
    entry = tarfile.TarInfo(str(name))
    entry.size = path.stat().st_size
    with path.open('rb') as data:
        archive.addfile(entry, data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', required=True, type=Path, help='New uncompressed .tar (sources are already compressed)')
    parser.add_argument('--cache', type=Path, default=Path('build/selfhost-source-cache'))
    args = parser.parse_args()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    if args.out.exists():
        parser.error(f'Output already exists: {args.out}')
    with tempfile.TemporaryDirectory(dir=args.out.parent) as td, LOCK.open() as manifest:
        work = Path(td)
        staging = work / 'sources.tar'
        with tarfile.open(staging, 'w') as archive:
            for name in ('selfhost-sources.tsv', 'selfhost-runtime-inputs.json', 'licenses.md', 'THIRD-PARTY-NOTICES.txt'):
                add_file(archive, LOCK.parent / name, name)
            for row in csv.DictReader(manifest, delimiter='\t'):
                name = Path(row['path'])
                if name.is_absolute() or '..' in name.parts or not row['url'].startswith('https://'):
                    raise ValueError(f'Invalid source entry: {name}')
                cached = args.cache / name
                if not cached.is_file() or digest(cached) != row['sha256']:
                    cached.parent.mkdir(exist_ok=True, parents=True)
                    with tempfile.TemporaryDirectory(dir=cached.parent) as tmp:
                        download = Path(tmp) / 'download'
                        print(f'Downloading {name}', flush=True)
                        with urlopen(row['url'], timeout=120) as source, download.open('wb') as output:
                            shutil.copyfileobj(source, output)
                        if digest(download) != row['sha256']:
                            raise ValueError(f'Unexpected source digest: {name}')
                        download.replace(cached)
                add_file(archive, cached, name)
        checksum = digest(staging)
        # link() fails if a concurrent invocation has already finished this release.
        args.out.hardlink_to(staging)
    print(f'{checksum}  {args.out.name}')


if __name__ == '__main__':
    main()
