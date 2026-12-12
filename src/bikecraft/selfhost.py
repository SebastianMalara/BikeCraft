"""Explicit, password-protected network hosting; ordinary Studio stays local."""
import argparse
import base64
from contextlib import ExitStack
from collections import deque
from dataclasses import dataclass, field
import http.client
import os
from pathlib import Path
import secrets
import signal
import stat
import sqlite3
import threading
import time
from urllib.parse import urlsplit

from .diagnostics import redact


class FailedLogins:
    """One bounded budget also covers clients behind a reverse proxy."""
    def __init__(self, limit=20, window=60, clock=time.monotonic):
        self.limit, self.window, self.clock = limit, window, clock
        self.failures = deque(maxlen=limit)
        self.lock = threading.Lock()

    def check(self, valid):
        with self.lock:
            now = self.clock()
            while self.failures and self.failures[0] <= now - self.window:
                self.failures.popleft()
            if len(self.failures) >= self.limit:
                return False
            if not valid:
                self.failures.append(now)
            return True


def validate_network(listen, origin, allow_insecure_http=False):
    try:
        url = urlsplit(origin)
        _ = url.port  # Reject malformed ports before binding a socket.
    except ValueError:
        raise ValueError('Public origin must be http(s)://host[:port], without a path.') from None
    if (url.scheme not in ('http', 'https') or not url.hostname or url.username
            or url.password or url.path or url.query or url.fragment
            or any(c.isspace() for c in origin)):
        raise ValueError('Public origin must be http(s)://host[:port], without a path.')
    if url.scheme == 'http' and url.hostname != '127.0.0.1' and not allow_insecure_http:
        raise ValueError('Remote HTTP requires --allow-insecure-http; use SSH or a TLS reverse proxy instead.')
    if listen not in ('127.0.0.1', '0.0.0.0'):
        raise ValueError('Listen must be 127.0.0.1 or the explicit opt-in 0.0.0.0.')


@dataclass(frozen=True)
class NetworkAccess:
    listen: str
    origin: str
    password: str = field(repr=False)
    allow_insecure_http: bool = False
    logins: FailedLogins = field(default_factory=FailedLogins, repr=False, compare=False)

    def __post_init__(self):
        validate_network(self.listen, self.origin, self.allow_insecure_http)
        if (len(self.password) < 24 or len(set(self.password)) < 12
                or not self.password.isascii() or any(c.isspace() for c in self.password)):
            raise ValueError('Keep the generated password, or use at least 24 random ASCII characters (12 distinct), without whitespace.')

    @property
    def authority(self):
        return urlsplit(self.origin).netloc

    @property
    def authorization(self):
        return 'Basic ' + base64.b64encode(f'bikecraft:{self.password}'.encode()).decode()

    def authorize(self, handler):
        # No forwarded headers are trusted. A TLS proxy must preserve Host.
        if (handler.headers.get_all('Host', []) != [self.authority]
                or handler.headers.get('Origin') not in (None, self.origin)):
            handler.reply(403, {'error': 'Host o origine non autorizzati.'})
            return False
        supplied = handler.headers.get_all('Authorization', [])
        valid = len(supplied) == 1 and secrets.compare_digest(supplied[0].encode(), self.authorization.encode())
        if not self.logins.check(valid):
            handler.send_response(429)
            handler.send_header('Retry-After', '60')
            handler.send_header('Cache-Control', 'no-store')
            handler.send_header('Content-Length', '0')
            handler.end_headers()
            return False
        if not valid:
            handler.send_response(401)
            handler.send_header('WWW-Authenticate', 'Basic realm="BikeCraft", charset="UTF-8"')
            handler.send_header('Cache-Control', 'no-store')
            handler.send_header('Content-Length', '0')
            handler.end_headers()
            return False
        return True


def password_file(path):
    """Create once, persist across restarts, never print the credential."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    flags = os.O_NOFOLLOW | os.O_NONBLOCK
    try:
        fd = os.open(path, flags | os.O_RDWR | os.O_CREAT | os.O_EXCL, 0o600)
    except FileExistsError:
        fd = os.open(path, flags | os.O_RDONLY)
        created = False
    else:
        created = True
    try:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_uid != os.geteuid() or info.st_nlink != 1:
            raise ValueError('Password file must be an owned regular file with no links.')
        if stat.S_IMODE(info.st_mode) != 0o600:
            raise ValueError('Password file must have mode 0600. Fix its permissions before starting Studio.')
        if created:
            os.write(fd, (secrets.token_urlsafe(32) + '\n').encode('ascii'))
            os.lseek(fd, 0, os.SEEK_SET)
        data = os.read(fd, 4097)
        if len(data) > 4096:
            raise ValueError('Password file is too large.')
        try:
            return data.decode('ascii').strip()
        except UnicodeError:
            raise ValueError('Password file must contain an ASCII password.') from None
    finally:
        os.close(fd)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--listen', default=os.environ.get('BIKECRAFT_LISTEN', '127.0.0.1'))
    parser.add_argument('--port', type=int, default=int(os.environ.get('BIKECRAFT_PORT', '8769')))
    parser.add_argument('--origin', default=os.environ.get('BIKECRAFT_PUBLIC_ORIGIN', 'http://127.0.0.1:8769'))
    parser.add_argument('--password-file', type=Path,
                        default=Path(os.environ.get('BIKECRAFT_PASSWORD_FILE', 'data/studio.password')))
    parser.add_argument('--healthcheck', action='store_true')
    parser.add_argument('--allow-insecure-http', action='store_true',
                        default=os.environ.get('BIKECRAFT_ALLOW_INSECURE_HTTP') == '1')
    parser.add_argument('--multi-user', action='store_true',
                        default=os.environ.get('BIKECRAFT_MULTI_USER') == '1')
    args = parser.parse_args()
    try:
        if args.multi_user:
            from .multiuser_http import MultiUserAccess
            access = MultiUserAccess(args.listen, args.origin)
            if not args.healthcheck:
                access.store.initialize()
        else:
            from .multiuser import MultiUserStore
            if MultiUserStore().path.exists():
                parser.error('This data folder belongs to a multi-user installation. Use --multi-user or a separate data folder.')
            access = NetworkAccess(args.listen, args.origin, password_file(args.password_file), args.allow_insecure_http)
    except (OSError, sqlite3.Error):
        parser.error('Unable to open the Self-hosted data folder. Check its location and permissions.')
    except ValueError as exc:
        parser.error(str(exc))
    if args.healthcheck:
        connection = http.client.HTTPConnection('127.0.0.1', args.port, timeout=10)
        try:
            headers = {'Host': access.authority}
            if not args.multi_user:
                headers['Authorization'] = access.authorization
            connection.request('GET', '/healthz' if args.multi_user else '/api/project', headers=headers)
            response = connection.getresponse()
            response.read()
            return 0 if response.status == 200 else 1
        finally:
            connection.close()
    from . import native_runtime
    from .studio import make_server, packaged_egui
    document = None if args.multi_user else native_runtime.run('project.new', {})['document']
    stopping = False

    def request_stop(*_):
        nonlocal stopping
        stopping = True

    # Finish dispatching a request before closing the socket and releasing the data lock.
    signal.signal(signal.SIGINT, request_stop)
    signal.signal(signal.SIGTERM, request_stop)
    with ExitStack() as stack:
        if args.multi_user:
            from . import file_lock
            lock = stack.enter_context((access.store.root / '.studio.lock').open('a+b'))
            try:
                file_lock.acquire(lock, blocking=False)
            except BlockingIOError:
                parser.error('This data folder already has a running Studio server.')
        server = stack.enter_context(make_server(
            document, args.port, access=access, starter_preset='blank', egui_assets=packaged_egui(),
        ))
        if args.multi_user:
            print(f'BikeCraft · {access.origin} · multi-user', flush=True)
        else:
            print(redact(f'BikeCraft · {access.origin} · utente: bikecraft', [access.password]), flush=True)
            print(redact(f'Password nel file {args.password_file} (non viene stampata nei log).',
                         [access.password]), flush=True)
        server.timeout = 0.5
        while not stopping:
            server.handle_request()
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
