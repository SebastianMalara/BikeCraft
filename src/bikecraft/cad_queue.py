"""One CAD execution slot shared by the accounts of a Studio server."""
from collections import deque
from contextlib import contextmanager
from threading import Condition, Event, Thread

from . import file_lock


class CadQueue:
    def __init__(self, path=None):
        self.path = path
        self._changed = Condition()
        self._pending = deque()
        self._running = None
        self._closed = False
        self._thread = Thread(target=self._serve, name='BikeCraft CAD queue', daemon=True)
        self._thread.start()

    def submit(self, owner, key, work):
        with self._changed:
            # There is at most one waiting request per account. A running
            # account can rejoin at the tail, behind all other waiting accounts.
            if self._closed or len(self._pending) >= 8 or any(item[0] == owner for item in self._pending):
                return False
            self._pending.append((owner, key, work))
            self._changed.notify()
            return True

    def contains(self, owner, key):
        with self._changed:
            return self._running == (owner, key) or any(item[:2] == (owner, key) for item in self._pending)

    def discard(self, owner, key):
        with self._changed:
            for item in self._pending:
                if item[:2] == (owner, key):
                    self._pending.remove(item)
                    return

    def _serve(self):
        while True:
            with self._changed:
                self._changed.wait_for(lambda: self._closed or self._pending)
                if self._closed and not self._pending:
                    return
                owner, key, work = self._pending.popleft()
                self._running = (owner, key)
            try:
                work()
            finally:
                with self._changed:
                    self._running = None

    @contextmanager
    def slot(self, owner):
        entered, released = Event(), Event()

        def run():
            entered.set()
            released.wait()

        accepted = self.submit(owner, object(), run)
        try:
            if accepted:
                entered.wait()
            if accepted and self.path is not None:
                with self.path.open('a+b') as lock:
                    file_lock.acquire(lock)
                    yield True
            else:
                yield accepted
        finally:
            released.set()

    def close(self):
        with self._changed:
            self._closed = True
            self._changed.notify()
