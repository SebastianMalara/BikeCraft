"""Exclusive advisory locks on an open file, for POSIX and Windows.

The job store keeps empty marker files and locks them to serialize access and
to tell whether a worker is alive. On POSIX this is ``fcntl.flock`` exactly as
before. Windows has no ``fcntl``: the same contract is provided there by
locking the first byte of the file with ``msvcrt.locking``.

In both cases the lock belongs to the open file, another open of the same
file is refused while it is held, and the system releases it when the file is
closed or its process ends.
"""
import time

try:
    import fcntl
except ImportError:  # Windows
    fcntl = None
    import msvcrt
else:
    msvcrt = None

_RETRY_SECONDS = 0.05


def _windows_acquire(module, stream, blocking, sleep=time.sleep):
    while True:
        # A byte-range lock starts at the file position; marker files are
        # opened for appending, so return to the first byte every time.
        stream.seek(0)
        try:
            module.locking(stream.fileno(), module.LK_NBLCK, 1)
            return
        except OSError as exc:
            if not blocking:
                raise BlockingIOError(exc.errno, "The file is locked by another process") from exc
        # msvcrt's own blocking mode gives up after ten seconds; flock waits.
        sleep(_RETRY_SECONDS)


def _windows_release(module, stream):
    stream.seek(0)
    module.locking(stream.fileno(), module.LK_UNLCK, 1)


def acquire(stream, *, blocking=True):
    """Lock an open file exclusively.

    With ``blocking=False`` a lock held elsewhere raises ``BlockingIOError``
    instead of waiting.
    """
    if fcntl is not None:
        fcntl.flock(stream, fcntl.LOCK_EX if blocking else fcntl.LOCK_EX | fcntl.LOCK_NB)
    else:
        _windows_acquire(msvcrt, stream, blocking)


def release(stream):
    """Release a lock taken with :func:`acquire` on the same open file."""
    if fcntl is not None:
        fcntl.flock(stream, fcntl.LOCK_UN)
    else:
        _windows_release(msvcrt, stream)
