"""The job store's file locks keep one contract on POSIX and Windows.

The first three tests run against the real backend of the system they run on.
The others exercise the Windows backend with a stand-in for ``msvcrt``, so its
logic is covered on every system; they do not replace a run on Windows.
"""
import errno
import subprocess
import sys
import textwrap
import threading
import time

import pytest

from bikecraft import file_lock

def test_a_second_open_of_the_file_is_refused_until_release(tmp_path):
    path = tmp_path / "worker.lock"
    with path.open("a+") as first, path.open("a+") as second:
        file_lock.acquire(first)
        with pytest.raises(BlockingIOError):
            file_lock.acquire(second, blocking=False)
        file_lock.release(first)
        file_lock.acquire(second, blocking=False)
        file_lock.release(second)


def test_blocking_acquire_waits_for_the_holder(tmp_path):
    path = tmp_path / ".lock"
    order = []
    with path.open("a+") as holder:
        file_lock.acquire(holder)

        def wait():
            with path.open("a+") as waiter:
                file_lock.acquire(waiter)
                order.append("acquired")
                file_lock.release(waiter)

        thread = threading.Thread(target=wait)
        thread.start()
        time.sleep(0.2)
        order.append("released")
        file_lock.release(holder)
        thread.join(5)
    assert order == ["released", "acquired"]


def test_the_system_releases_the_lock_when_its_process_ends(tmp_path):
    path = tmp_path / "worker.lock"
    script = textwrap.dedent("""
        import sys
        from bikecraft import file_lock
        stream = open(sys.argv[1], "a+")
        file_lock.acquire(stream)
        print("locked", flush=True)
        sys.stdin.read()
    """)
    worker = subprocess.Popen([sys.executable, "-c", script, str(path)], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True)
    try:
        assert worker.stdout.readline().strip() == "locked"
        with path.open("a+") as probe:
            with pytest.raises(BlockingIOError):
                file_lock.acquire(probe, blocking=False)
            worker.kill()
            worker.wait(10)
            file_lock.acquire(probe, blocking=False)
            file_lock.release(probe)
    finally:
        worker.kill()
        worker.wait(10)


class FakeMsvcrt:
    """Byte-range locking as msvcrt reports it, with a scripted number of refusals."""
    LK_NBLCK, LK_UNLCK = 2, 0

    def __init__(self, refusals=0):
        self.refusals = refusals
        self.calls = []

    def locking(self, descriptor, mode, count):
        self.calls.append((descriptor, mode, count))
        if mode == self.LK_NBLCK and self.refusals:
            self.refusals -= 1
            raise OSError(errno.EACCES, "Permission denied")


def test_windows_backend_locks_the_first_byte_and_reports_contention(tmp_path):
    with (tmp_path / "worker.lock").open("a+") as stream:
        stream.write("appended")
        module = FakeMsvcrt()
        file_lock._windows_acquire(module, stream, blocking=False)
        assert stream.tell() == 0, "the lock covers the first byte, not the end of an appended file"
        assert module.calls == [(stream.fileno(), FakeMsvcrt.LK_NBLCK, 1)]
        stream.seek(0, 2)
        file_lock._windows_release(module, stream)
        assert stream.tell() == 0
        assert module.calls[-1] == (stream.fileno(), FakeMsvcrt.LK_UNLCK, 1)

        busy = FakeMsvcrt(refusals=1)
        with pytest.raises(BlockingIOError):
            file_lock._windows_acquire(busy, stream, blocking=False)


def test_windows_backend_waits_without_the_ten_second_limit_of_msvcrt(tmp_path):
    with (tmp_path / ".lock").open("a+") as stream:
        module, pauses = FakeMsvcrt(refusals=250), []
        file_lock._windows_acquire(module, stream, blocking=True, sleep=pauses.append)
        assert len(pauses) == 250 and len(module.calls) == 251
        assert all(mode == FakeMsvcrt.LK_NBLCK for _, mode, _ in module.calls)


def test_the_job_store_imports_where_fcntl_does_not_exist():
    script = textwrap.dedent("""
        import subprocess, sys, tempfile, types  # the standard library loads as on this system
        sys.modules["fcntl"] = None  # from here on "import fcntl" fails, as on Windows
        fake = types.ModuleType("msvcrt")
        fake.LK_NBLCK, fake.LK_UNLCK, fake.calls = 2, 0, []
        fake.locking = lambda *arguments: fake.calls.append(arguments[1])
        sys.modules["msvcrt"] = fake
        from bikecraft import file_lock
        del sys.modules["msvcrt"]
        from bikecraft import build_jobs
        assert file_lock.fcntl is None and file_lock.msvcrt is fake
        with tempfile.TemporaryDirectory() as folder:
            jobs = build_jobs.BuildJobs(folder)
            with jobs._lock():
                assert fake.calls == [fake.LK_NBLCK]
            assert fake.calls == [fake.LK_NBLCK, fake.LK_UNLCK]
        print("ok")
    """)
    result = subprocess.run([sys.executable, "-c", script], capture_output=True, text=True, timeout=120)
    assert result.returncode == 0 and result.stdout.strip() == "ok", result.stderr
