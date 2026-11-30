"""Personal-token stdio bridge for a remote multi-user BikeCraft server."""
import http.client
import json
import os
from pathlib import Path
import stat
from urllib.parse import urlsplit

from .diagnostics import PublicInputError

from .multiuser import _digest_secret
from .selfhost import validate_network


class ArchiveBridge:
    def __init__(self, origin, token_file):
        validate_network('127.0.0.1', origin)
        self.origin = urlsplit(origin)
        self._token_file = Path(token_file)
        self._read_token()

    def _read_token(self):
        descriptor = os.open(self._token_file, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        try:
            info = os.fstat(descriptor)
            if (not stat.S_ISREG(info.st_mode) or info.st_uid != os.geteuid()
                    or info.st_nlink != 1 or stat.S_IMODE(info.st_mode) != 0o600):
                raise ValueError('Unsafe token file.')
            token = os.read(descriptor, 66).decode('ascii').strip()
            _digest_secret(token)
            return token
        finally:
            os.close(descriptor)

    def call(self, operation, payload):
        factory = http.client.HTTPSConnection if self.origin.scheme == 'https' else http.client.HTTPConnection
        conn = factory(self.origin.hostname, self.origin.port, timeout=25)
        try:
            body = json.dumps(payload, allow_nan=False).encode()
            conn.request('POST', '/api/mcp/' + operation, body, {
                'Host': self.origin.netloc,
                'Authorization': 'Bearer ' + self._read_token(),
                'Content-Type': 'application/json',
            })
            response = conn.getresponse()
            raw = response.read(1_100_000)
            if response.status != 200:
                messages = {
                    401: 'The personal MCP token is invalid or expired.',
                    403: 'You do not have permission for this operation.',
                    404: 'Revision not found.',
                    409: 'The project changed. Read the latest revision and retry.',
                    422: 'Check the submitted project or archive parameters.',
                }
                raise PublicInputError(messages.get(response.status, 'The BikeCraft archive is unavailable.'))
            return json.loads(raw)
        except (OSError, ValueError, http.client.HTTPException):
            raise PublicInputError('The BikeCraft archive is unavailable. Check the connection and token file.') from None
        finally:
            conn.close()


def make_mcp(bridge, server_type):
    server = server_type('BikeCraft', instructions='Manage saved BikeCraft projects with your named account.')

    @server.tool()
    def project_archive_save(document: dict, revision: str | None = None, note: str | None = None) -> dict:
        """Save a private project or append to an editable project at its current revision.

        note is an optional label of up to 120 characters kept with a new revision. Each
        entry also reports changes: the frame dimensions that differ from the previous
        revision with the same name (null for the first one)."""
        return bridge.call('save', {'document': document, 'revision': revision, 'note': note})

    @server.tool()
    def project_archive_list(query: str = '', limit: int = 20, before: int | None = None) -> dict:
        """List projects you own or can access through a named grant."""
        return bridge.call('list', {'query': query, 'limit': limit, 'before': before})

    @server.tool()
    def project_archive_get(revision: str) -> dict:
        """Open an accessible project by the exact archive revision ID."""
        return bridge.call('get', {'revision': revision})

    return server
