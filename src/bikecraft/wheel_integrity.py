"""Integrity checks for the native and browser runtime files of a bundled wheel."""
import base64
from functools import lru_cache
import hashlib
from importlib.metadata import PackageNotFoundError, distribution
import os
from pathlib import Path


PACKAGE = Path(__file__).resolve().parent

_verified = {}


def file_identity(stat):
    """Cheap identity of a stat result; changes when the file is replaced."""
    return (stat.st_dev, stat.st_ino, stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns)


class WheelIntegrityError(RuntimeError):
    """A bundled runtime file does not match its installed wheel record."""


@lru_cache(maxsize=1)
def installed_record():
    try:
        installed = distribution("bikecraft")
    except PackageNotFoundError:
        return None
    if Path(installed.locate_file("bikecraft")).resolve() != PACKAGE:
        return None
    wheel = installed.read_text("WHEEL") or ""
    if "root-is-purelib: false" not in wheel.casefold().splitlines():
        return None
    try:
        return {str(entry): entry.hash for entry in installed.files or ()}
    except (OSError, ValueError):
        return {}


def verify(relative, *, data=None):
    """Check an owned bundle file, hashing each unchanged file only once."""
    record = installed_record()
    if record is None:
        return
    expected = record.get(f"bikecraft/{relative}")
    if expected is None or expected.mode != "sha256":
        raise WheelIntegrityError(f"Missing wheel SHA-256 record for {relative}.")
    path = PACKAGE / relative
    key = (str(path), expected.value)
    identity = None
    if data is None:
        try:
            identity = file_identity(path.stat())
        except OSError as exc:
            raise WheelIntegrityError(f"Cannot read bundled wheel file: {relative}.") from exc
        if _verified.get(key) == identity:
            return
        try:
            with path.open("rb") as stream:
                identity = file_identity(os.fstat(stream.fileno()))
                digest = hashlib.file_digest(stream, "sha256").digest()
        except OSError as exc:
            raise WheelIntegrityError(f"Cannot read bundled wheel file: {relative}.") from exc
    else:
        digest = hashlib.sha256(data).digest()
    actual = base64.urlsafe_b64encode(digest).rstrip(b"=").decode("ascii")
    if actual != expected.value:
        raise WheelIntegrityError(f"Bundled wheel file does not match its SHA-256 record: {relative}.")
    if identity is not None:
        _verified[key] = identity
