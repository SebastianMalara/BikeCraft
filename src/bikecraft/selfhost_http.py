"""Bounded network transport used only by the explicit self-hosted server."""
from contextlib import contextmanager
from http.server import ThreadingHTTPServer
import socket
import threading


@contextmanager
def read_deadline(connection, seconds):
    # A socket timeout alone is reset by each byte and permits slow trickles.
    # Shut down reading at an absolute deadline, including buffered readline().
    def expire():
        try:
            connection.shutdown(socket.SHUT_RD)
        except OSError:
            pass
    timer = threading.Timer(seconds, expire)
    timer.daemon = True
    timer.start()
    try:
        yield timer
    finally:
        timer.cancel()


class BoundedHTTPServer(ThreadingHTTPServer):
    max_connections = 16
    request_queue_size = 16
    header_deadline = 10
    body_deadline = 15
    daemon_threads = True

    def __init__(self, *args, **kwargs):
        self._slots = threading.BoundedSemaphore(self.max_connections)
        super().__init__(*args, **kwargs)

    def process_request(self, request, client_address):
        if not self._slots.acquire(blocking=False):
            self.shutdown_request(request)
            return
        try:
            request.settimeout(self.header_deadline)
            super().process_request(request, client_address)
        except BaseException:
            self._slots.release()
            raise

    def process_request_thread(self, request, client_address):
        try:
            super().process_request_thread(request, client_address)
        finally:
            self._slots.release()
