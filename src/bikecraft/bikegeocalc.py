"""Shared native entry point for importing geometry calculator exports and share URLs."""
from . import native_runtime

MAX_BYTES = 64_000


def import_bikegeocalc(source: str, kind: str) -> dict:
    return native_runtime.run('import.bikegeocalc', {'kind': kind, 'source': source})
