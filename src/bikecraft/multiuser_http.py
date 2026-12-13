"""HTTP boundary for multi-user Studio and the personal-token MCP bridge."""
from http.cookies import CookieError, SimpleCookie
from importlib.resources import files
import json
from threading import Lock
from urllib.parse import urlsplit

from . import native_runtime
from .diagnostics import PublicInputError
from .multiuser import AccessDenied, Conflict, MultiUserStore, SESSION_SECONDS
from .project_archive import ArchiveNotFound, ArchiveUnavailable
from .selfhost import FailedLogins, validate_network

CSRF_HEADER = 'X-BikeCraft-Intent'
CSRF_VALUE = 'studio'
ARCHIVE = {
    'save': ({'document', 'revision', 'note'}, {'document'}),
    'list': ({'query', 'limit', 'before'}, set()),
    'get': ({'revision'}, {'revision'}),
    'sharing': ({'revision', 'username', 'role'}, {'revision'}),
}
ACCOUNT_ASSETS = {
    '/account': ('multiuser.html', 'text/html; charset=utf-8'),
    '/multiuser.css': ('multiuser.css', 'text/css; charset=utf-8'),
    '/multiuser-page.js': ('multiuser-page.js', 'text/javascript; charset=utf-8'),
    '/multiuser-studio.js': ('multiuser-studio.js', 'text/javascript; charset=utf-8'),
    '/multiuser-text.js': ('multiuser-text.js', 'text/javascript; charset=utf-8'),
}
PUBLIC_POSTS = {'/api/account/login', '/api/account/reset'}


class MultiUserAccess:
    def __init__(self, listen, origin, store=None):
        validate_network(listen, origin)
        self.listen, self.origin = listen, origin
        url = urlsplit(origin)
        self.authority = url.netloc
        self.secure = url.scheme == 'https'
        self.cookie = '__Host-bikecraft_session' if self.secure else 'bikecraft_session'
        self.store = store if store is not None else MultiUserStore()
        self._attempts = FailedLogins(limit=20, window=60)
        self._login_lock = Lock()

    @staticmethod
    def _error(handler, status, code, message):
        handler.reply(status, {'code': code, 'error': message})

    def _session(self, handler):
        headers = handler.headers.get_all('Cookie', [])
        if len(headers) != 1:
            return None
        cookie = SimpleCookie()
        try:
            cookie.load(headers[0])
        except CookieError:
            return None
        return cookie[self.cookie].value if self.cookie in cookie else None

    def authorize(self, handler):
        path = urlsplit(handler.path).path
        origins = handler.headers.get_all('Origin', [])
        if (handler.headers.get_all('Host', []) != [self.authority]
                or origins not in ([], [self.origin])):
            self._error(handler, 403, 'multi_forbidden', 'Host or origin is not allowed.')
            return False
        # The stdio bridge makes HTTPS requests without browser cookies.
        if handler.command == 'POST' and handler.path.startswith('/api/mcp/'):
            headers = handler.headers.get_all('Authorization', [])
            if not origins and len(headers) == 1 and headers[0].startswith('Bearer '):
                handler.account = self.store.authenticate(headers[0][7:], 'mcp')
                if handler.account:
                    return True
            self._error(handler, 401, 'multi_signin', 'A personal MCP token is required.')
            return False
        if handler.command == 'POST' and (
            origins != [self.origin] or handler.headers.get_all(CSRF_HEADER, []) != [CSRF_VALUE]
            or handler.headers.get_all('Content-Type', []) != ['application/json']
        ):
            self._error(handler, 403, 'multi_forbidden', 'A same-origin Studio request is required.')
            return False
        if (handler.command == 'GET' and (path in ACCOUNT_ASSETS or path == '/healthz')
                or handler.command == 'POST' and handler.path in PUBLIC_POSTS):
            return True

        handler.session = self._session(handler)
        handler.account = self.store.authenticate(handler.session, 'session')
        if handler.account:
            expected = handler.headers.get_all('X-BikeCraft-Account', [])
            if (handler.command == 'POST' or expected or path == '/api/build/status') and expected != [handler.account.username]:
                self._error(handler, 401, 'multi_signin', 'The signed-in account has changed.')
                return False
            return True
        if handler.command == 'GET' and path == '/':
            handler.send_data(303, b'', 'text/plain', validators=(('Location', '/account'),))
        else:
            self._error(handler, 401, 'multi_signin', 'Sign in to continue.')
        return False

    def get(self, handler, path):
        if path == '/healthz':
            handler.reply(200, {'status': 'ok'})
        elif path in ACCOUNT_ASSETS:
            name, media = ACCOUNT_ASSETS[path]
            data = files('bikecraft').joinpath('studio_assets', name).read_bytes()
            handler.send_data(200, data, media)
        elif path == '/api/account':
            account = handler.account
            handler.reply(200, {'username': account.username, 'admin': account.admin})
        else:
            return False
        return True

    def _cookie_response(self, handler, value, duration):
        secure = '; Secure' if self.secure else ''
        cookie = f'{self.cookie}={value}; Path=/; Max-Age={duration}; HttpOnly; SameSite=Strict{secure}'
        handler.send_data(200, b'{}', 'application/json; charset=utf-8', validators=(('Set-Cookie', cookie),))

    def _limited(self, action):
        # Bound both online guesses and concurrent KDF memory/CPU use. No IPs
        # or account names are retained, including behind a reverse proxy.
        # Overlapping sign-ins wait their turn (one KDF at a time) instead of
        # being refused; only a long queue is.
        if not self._login_lock.acquire(timeout=5):
            raise RateLimited
        try:
            if not self._attempts.check(True):
                raise RateLimited
            try:
                return action()
            except PublicInputError:
                self._attempts.check(False)
                raise AccessDenied('The credentials are invalid or expired.') from None
        finally:
            self._login_lock.release()

    def post(self, handler):
        path = handler.path
        if not path.startswith(('/api/account/', '/api/mcp/', '/api/archive/', '/api/tenant/')):
            return False
        try:
            limits = handler.headers.get_all('Content-Length', [])
            limit = 512_512 if path.startswith(('/api/archive/', '/api/mcp/')) or path in ('/api/tenant/library', '/api/tenant/stock') else 8192
            if len(limits) != 1 or handler.headers.get_all('Transfer-Encoding', []):
                raise PublicInputError('Invalid request body.')
            try:
                size = int(limits[0])
                if not 0 < size <= limit:
                    raise ValueError
                payload = json.loads(handler.read_body(size))
                if not isinstance(payload, dict):
                    raise ValueError
            except (ValueError, RecursionError):
                raise PublicInputError('Invalid request body.') from None
            if path.startswith(('/api/mcp/', '/api/archive/')):
                action = path.rsplit('/', 1)[-1]
                routes = ARCHIVE if path.startswith('/api/archive/') else {key: ARCHIVE[key] for key in ('list', 'get', 'save')}
                if action not in routes or path not in ('/api/archive/' + action, '/api/mcp/' + action):
                    raise ArchiveNotFound('Operation not found.')
                allowed, required = routes[action]
                if not required <= payload.keys() <= allowed:
                    raise PublicInputError('Invalid archive request.')
                archive = self.store.archive(handler.account)
                result = getattr(archive, action)(**payload)
            else:
                result = self._action(handler, path, payload)
                if result is None:
                    return True  # The action has already set or cleared a cookie.
            handler.reply(200, result)
        except RateLimited:
            handler.send_data(429, b'{"code":"multi_rate","error":"Wait and retry."}',
                              'application/json', validators=(('Retry-After', '60'),))
        except AccessDenied:
            status = 401 if path in PUBLIC_POSTS else 403
            self._error(handler, status, 'multi_credentials' if status == 401 else 'multi_forbidden',
                        'Credentials are invalid or expired.' if status == 401 else 'Access denied.')
        except Conflict:
            self._error(handler, 409, 'multi_conflict', 'The operation conflicts with current data.')
        except ArchiveNotFound:
            self._error(handler, 404, 'multi_missing', 'The requested item was not found.')
        except (PublicInputError, native_runtime.NativeCoreError, ValueError, RecursionError):
            self._error(handler, 422, 'multi_invalid', 'Check the submitted values and retry.')
        except (ArchiveUnavailable, native_runtime.NativeCoreUnavailable):
            self._error(handler, 503, 'multi_unavailable', 'The archive or geometry engine is unavailable.')
        except (BrokenPipeError, ConnectionResetError):
            handler.close_connection = True
        except Exception as exc:
            handler.internal_error(('multiuser', 'Multi-user request'), exc)
        return True

    def _action(self, handler, path, payload):
        store, actor = self.store, handler.account
        routes = {
            '/api/account/login': ('username', 'password'),
            '/api/account/reset': ('code', 'password'),
            '/api/account/logout': (),
            '/api/account/password': ('current', 'password'),
            '/api/account/token': ('token',),
            '/api/account/users': (),
            '/api/account/create': ('username', 'password'),
            '/api/account/enable': ('username', 'enabled'),
            '/api/account/issue-reset': ('username', 'code'),
        }
        if path == '/api/tenant/stock':
            if set(payload) not in (set(), {'update', 'version'}):
                raise PublicInputError('Invalid stock request.')
            return store.stock(actor, **payload)
        if path == '/api/tenant/profile':
            if set(payload) == {'update'}:
                return store.profile(actor, update=payload['update'])
            if not payload:
                return store.profile(actor)
            raise PublicInputError('Invalid rider profile.')
        if path == '/api/tenant/library':
            if set(payload) not in (set(), {'update', 'version'}) or ('update' in payload and not isinstance(payload['update'], dict)):
                raise PublicInputError('Invalid parts library.')
            return store.library(actor, **payload)
        if path not in routes:
            raise ArchiveNotFound('Operation not found.')
        if set(payload) != set(routes[path]):
            raise PublicInputError('Invalid account request.')

        if path == '/api/account/login':
            secret = self._limited(lambda: store.sign_in(**payload))
            self._cookie_response(handler, secret, SESSION_SECONDS)
            return None
        if path == '/api/account/reset':
            self._limited(lambda: store.reset_password(**payload))
            return {}
        if path == '/api/account/logout':
            store.sign_out(handler.session)
            self._cookie_response(handler, '', 0)
            return None
        if path == '/api/account/password':
            self._limited(lambda: store.change_password(actor, payload['current'], payload['password']))
            self._cookie_response(handler, '', 0)
            return None
        if path == '/api/account/token':
            store.set_mcp_token(actor, payload['token'])
        elif path == '/api/account/users':
            return {'users': store.users(actor)}
        elif path == '/api/account/create':
            store.create_user(**payload, actor=actor)
        elif path == '/api/account/enable':
            store.set_enabled(actor, **payload)
        elif path == '/api/account/issue-reset':
            store.issue_reset(**payload, actor=actor)
        return {}


class RateLimited(Exception):
    pass
