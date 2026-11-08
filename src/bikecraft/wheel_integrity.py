"""Integrity checks for the native and browser runtime files of a bundled wheel."""
import base64
from functools import lru_cache
import hashlib
from importlib.metadata import PackageNotFoundError, distribution
from pathlib import Path


PACKAGE = Path(__file__).resolve().parent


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
    """Check an owned bundle file, hashing the exact bytes if already loaded."""
    record = installed_record()
    if record is None:
        return
    expected = record.get(f"bikecraft/{relative}")
    if expected is None or expected.mode != "sha256":
        raise WheelIntegrityError(f"Missing wheel SHA-256 record for {relative}.")
    if data is None:
        try:
            with (PACKAGE / relative).open("rb") as stream:
                digest = hashlib.file_digest(stream, "sha256").digest()
        except OSError as exc:
            raise WheelIntegrityError(f"Cannot read bundled wheel file: {relative}.") from exc
    else:
        digest = hashlib.sha256(data).digest()
    actual = base64.urlsafe_b64encode(digest).rstrip(b"=").decode("ascii")
    if actual != expected.value:
        raise WheelIntegrityError(f"Bundled wheel file does not match its SHA-256 record: {relative}.")
