"""Explicit, password-protected network hosting; ordinary Studio stays local."""
import argparse
import base64
from dataclasses import dataclass
import http.client
import os
from pathlib import Path
import secrets
import signal
from urllib.parse import urlsplit


@dataclass(frozen=True)
class NetworkAccess:
    listen: str
    origin: str
    password: str

    def __post_init__(self):
        url = urlsplit(self.origin)
        if (url.scheme not in ('http', 'https') or not url.hostname or url.username
                or url.password or url.path or url.query or url.fragment
                or any(c.isspace() for c in self.origin)):
            raise ValueError('Public origin must be http(s)://host[:port], without a path.')
        _ = url.port  # Reject malformed ports before binding a socket.
        if self.listen not in ('127.0.0.1', '0.0.0.0'):
            raise ValueError('Listen must be 127.0.0.1 or the explicit opt-in 0.0.0.0.')
        if len(self.password) < 24 or not self.password.isascii() or any(c.isspace() for c in self.password):
            raise ValueError('Studio password must contain at least 24 ASCII characters without whitespace.')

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
        if len(supplied) != 1 or not secrets.compare_digest(supplied[0].encode(), self.authorization.encode()):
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
    try:
        fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    except FileExistsError:
        if path.is_symlink() or not path.is_file():
            raise ValueError('Password file must be a regular file, not a symlink.')
    else:
        with os.fdopen(fd, 'w') as stream:
            stream.write(secrets.token_urlsafe(32) + '\n')
    return path.read_text(encoding='ascii').strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--listen', default=os.environ.get('BIKECRAFT_LISTEN', '127.0.0.1'))
    parser.add_argument('--port', type=int, default=int(os.environ.get('BIKECRAFT_PORT', '8769')))
    parser.add_argument('--origin', default=os.environ.get('BIKECRAFT_PUBLIC_ORIGIN', 'http://127.0.0.1:8769'))
    parser.add_argument('--password-file', type=Path,
                        default=Path(os.environ.get('BIKECRAFT_PASSWORD_FILE', 'data/studio.password')))
    parser.add_argument('--healthcheck', action='store_true')
    args = parser.parse_args()
    try:
        access = NetworkAccess(args.listen, args.origin, password_file(args.password_file))
    except (ValueError, OSError) as exc:
        parser.error(str(exc))
    if args.healthcheck:
        connection = http.client.HTTPConnection('127.0.0.1', args.port, timeout=10)
        try:
            connection.request('GET', '/api/project', headers={'Host': access.authority,
                                                              'Authorization': access.authorization})
            response = connection.getresponse()
            response.read()
            return 0 if response.status == 200 else 1
        finally:
            connection.close()
    from . import native_runtime
    from .studio import make_server
    document = native_runtime.run('project.new', {})['document']
    # Match Ctrl-C for Docker's stop signal; close the socket on the main thread.
    signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(KeyboardInterrupt()))
    with make_server(document, args.port, access=access) as server:
        print(f'BikeCraft · {access.origin} · utente: bikecraft', flush=True)
        print(f'Password nel file {args.password_file} (non viene stampata nei log).', flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
