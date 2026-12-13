"""Cross-account boundaries exercised through HTTP and the real MCP transport."""
from contextlib import closing
import copy
import http.client
import json
import os
from pathlib import Path
import sqlite3
import sys
import threading

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.cad_queue import CadQueue
from bikecraft.multiuser import MultiUserStore, SESSION_SECONDS
from bikecraft.multiuser_http import MultiUserAccess
from bikecraft.project_archive import ProjectArchive
from bikecraft.studio import make_server

ALICE = 'alice-password-test-128'
BOB = 'bob-password-test-128'
TOKEN = '9' * 64
RESET = '7' * 64
ORIGIN = 'http://127.0.0.1:8769'


class Client:
    def __init__(self, server, origin, username=None):
        self.server = server
        self.origin = origin
        self.username = username
        self.cookie = None

    def request(self, path, payload=None, *, extra=None, status=200):
        headers = {'Host': self.origin.split('://')[1]}
        if self.cookie:
            headers['Cookie'] = self.cookie
        if self.username:
            headers['X-BikeCraft-Account'] = self.username
        if payload is not None:
            headers.update({'Origin': self.origin, 'Content-Type': 'application/json', 'X-BikeCraft-Intent': 'studio'})
        for name, value in (extra or {}).items():
            if value is None:
                headers.pop(name, None)
            else:
                headers[name] = value
        with closing(http.client.HTTPConnection('127.0.0.1', self.server.server_port, timeout=30)) as conn:
            conn.request('GET' if payload is None else 'POST', path,
                         None if payload is None else json.dumps(payload), headers)
            response = conn.getresponse()
            raw = response.read()
            assert response.status == status, (path, response.status, raw)
            assert all(secret.encode() not in raw for secret in (ALICE, BOB, TOKEN, RESET))
            cookie = response.getheader('Set-Cookie')
            if cookie is not None:
                self.cookie = cookie.split(';', 1)[0]
                assert b'Set-Cookie' not in raw
                assert self.cookie.encode() not in raw
            return (json.loads(raw) if raw.startswith(b'{') else raw), cookie

    def post(self, endpoint, payload, **kwargs):
        return self.request('/api/' + endpoint, payload, **kwargs)[0]

    def sign_in(self, password, **kwargs):
        return self.request('/api/account/login', {'username': self.username, 'password': password}, **kwargs)[1]


@pytest.fixture
def workspace(tmp_path):
    now = [1_000.0]
    store = MultiUserStore(tmp_path, clock=lambda: now[0])
    store.initialize('alice', ALICE)
    store.create_user('bob', BOB)
    document = native_runtime.run('project.new', {'preset': 'road', 'name': 'Alice project'})['document']
    with make_server(document, 0, access=MultiUserAccess('127.0.0.1', ORIGIN, store)) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            alice, bob = (Client(server, ORIGIN, user) for user in ('alice', 'bob'))
            alice.sign_in(ALICE)
            bob.sign_in(BOB)
            yield store, now, server, alice, bob, document
        finally:
            server.shutdown()
            thread.join(timeout=10)


def test_api_isolates_projects_and_applies_named_grants(workspace):
    _, _, _, alice, bob, document = workspace
    bootstrap, _ = bob.request('/api/project')
    assert bootstrap['document'] != document and bootstrap['starter_preset'] == 'blank'
    private = bob.post('archive/save', {'document': document})['entry']
    revision = private['revision']
    assert alice.post('archive/list', {})['entries'] == []
    alice.post('archive/get', {'revision': revision}, status=404)  # Administrators have no implicit grant.
    for crafted in (revision, private['project_id'], '../../' + revision, f"{revision}' OR 1=1 --"):
        alice.post('archive/get', {'revision': crafted}, status=404)
        alice.post('archive/save', {'revision': crafted, 'document': document}, status=404)
        alice.post('archive/sharing', {'revision': crafted, 'username':'alice', 'role':'edit'}, status=404)
    own = alice.post('archive/save', {'document': document})['entry']
    assert own['revision'] != revision and own['project_id'] != private['project_id']

    share = {'revision': revision, 'username': 'alice'}
    bob.post('archive/sharing', {**share, 'role':'read'})
    assert alice.post('archive/get', {'revision': revision})['entry']['role'] == 'read'
    alice.post('archive/save', {'revision': revision, 'document': document}, status=403)
    alice.post('archive/sharing', {'revision': revision}, status=403)

    bob.post('archive/sharing', {**share, 'role':'edit'})
    changed = native_runtime.run('project.new', {'preset':'road', 'name':'Alice edit'})['document']
    latest = alice.post('archive/save', {'revision': revision, 'document': changed})['entry']
    assert latest['project_id'] == private['project_id']
    assert bob.post('archive/get', {'revision': latest['revision']})['document'] == changed
    bob.post('archive/save', {'revision': revision, 'document': document}, status=409)
    bob.post('archive/sharing', {**share, 'role':'remove'})
    alice.post('archive/get', {'revision': latest['revision']}, status=404)
    assert len(alice.post('archive/list', {})['entries']) == 1


@pytest.mark.parametrize('modified', [
    {'Origin': None}, {'Origin': 'https://other.invalid'},
    {'X-BikeCraft-Intent': None}, {'X-BikeCraft-Intent': 'other'},
    {'Content-Type':'text/plain'}, {'Host': 'other.invalid'},
    {'X-BikeCraft-Account':'bob'},
])
def test_csrf_and_account_binding(workspace, modified):
    _, _, _, alice, _, document = workspace
    response = alice.post('archive/save', {'document': document}, extra=modified,
                          status=401 if 'X-BikeCraft-Account' in modified else 403)
    assert response['code'] in ('multi_forbidden', 'multi_signin')
    assert alice.post('archive/list', {})['entries'] == []


def test_session_expiry_logout_reset_and_disable(workspace):
    store, now, server, alice, bob, _ = workspace
    unauthenticated = Client(server, ORIGIN, 'bob')
    unauthenticated.sign_in(BOB, extra={'Origin':None}, status=403)
    unsigned = unauthenticated.request('/', status=303)
    assert unsigned[0] == b''
    session = bob.cookie
    bob.post('account/logout', {})
    bob.cookie = session
    bob.request('/api/project', status=401)
    bob.sign_in(BOB)
    now[0] += SESSION_SECONDS
    bob.request('/api/project', status=401)
    alice.sign_in(ALICE)
    bob.sign_in(BOB)
    alice.post('account/enable', {'username':'bob','enabled':False})
    bob.request('/api/project', status=401)
    bob.sign_in(BOB, status=401)
    alice.post('account/enable', {'username':'bob','enabled':True})
    bob.sign_in(BOB)
    bob.post('account/token', {'token': TOKEN})
    alice.post('account/issue-reset', {'username':'bob','code':RESET})
    secret = 'bob-test-new-password'
    unauthenticated.post('account/reset', {'code': RESET,'password':secret}, extra={'X-BikeCraft-Intent':None}, status=403)
    unauthenticated.post('account/reset', {'code': RESET,'password':secret})
    unauthenticated.post('account/reset', {'code': RESET,'password':secret}, status=401)
    assert store.authenticate(TOKEN, 'mcp') is None
    bob.request('/api/project', status=401)
    bob.sign_in(secret)
    bob.post('account/password', {'current':secret,'password':BOB})
    bob.request('/api/project', status=401)
    bob.sign_in(BOB)


def test_secure_cookie_only_in_set_cookie_and_generic_diagnostics(workspace, caplog, monkeypatch):
    store, _, _, _, _, document = workspace
    origin = 'https://bikes.example'
    with make_server(document, 0, access=MultiUserAccess('127.0.0.1', origin, store)) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            client = Client(server, origin, 'alice')
            value = client.sign_in(ALICE)
            assert value.startswith('__Host-bikecraft_session=')
            assert all(flag in value for flag in ('HttpOnly', 'SameSite=Strict', 'Secure', 'Max-Age=43200', 'Path=/'))
            session = client.cookie.split('=', 1)[1]
            data, _ = client.request('/api/project')
            assert 'token' not in data and session not in json.dumps(data)
            def unexpected(**payload):
                raise RuntimeError(ALICE + ' ' + session)
            monkeypatch.setattr(store, 'sign_in', unexpected)
            client.sign_in(ALICE, status=500)
            assert 'Traceback' in caplog.text
            assert ALICE not in caplog.text and session not in caplog.text
        finally:
            server.shutdown()
            thread.join(timeout=10)


def test_failed_sign_ins_have_a_bounded_budget(workspace):
    _, _, server, _, _, _ = workspace
    client = Client(server, ORIGIN, 'alice')
    for _ in range(20):
        client.sign_in('short-but-incorrect', status=401)
    client.sign_in(ALICE, status=429)
    client.request('/healthz')


def test_migration_from_132_is_private_atomic_and_idempotent(tmp_path):
    # The 1.3.2 ProjectArchive writes this database format and content hash.
    legacy = ProjectArchive(tmp_path)
    document = native_runtime.run('project.new', {'preset': 'road', 'name': 'Legacy 1.3.2'})['document']
    entry = legacy.save(document)['entry']
    previous = legacy.path.read_bytes()
    store = MultiUserStore(tmp_path)
    store.initialize('alice', ALICE)
    store.initialize()
    alice = store.authenticate(store.sign_in('alice', ALICE), 'session')
    bob = store.create_user('bob', BOB)
    assert alice.admin and store.archive(bob).list()['entries'] == []
    archived = store.archive(alice).get(entry['revision'])
    assert archived['document'] == legacy.get(entry['revision'])['document']
    assert archived['entry']['archived_at'] == entry['archived_at']
    assert legacy.path.read_bytes() == previous
    backup = tmp_path / 'backup.sqlite'
    store.backup(backup)
    assert backup.stat().st_mode & 0o777 == 0o600
    with closing(sqlite3.connect(backup)) as database:
        assert database.execute('PRAGMA integrity_check').fetchone()[0] == 'ok'
        assert database.execute('PRAGMA user_version').fetchone()[0] == 3
        assert database.execute('SELECT count(*) FROM credentials').fetchone()[0] == 0
        assert database.execute('SELECT count(*) FROM revisions').fetchone()[0] == 1


def test_revision_notes_and_changes_stay_within_the_caller_projects(workspace):
    """#162 in multi-user mode: the note and the dimensions changed since the
    previous revision with the same name, scoped to the project or the caller's own projects."""
    _, _, _, alice, bob, document = workspace
    first = alice.post('archive/save', {'document': document, 'note': 'Baseline'})['entry']
    assert first['note'] == 'Baseline' and first['changes'] is None
    changed = copy.deepcopy(document)
    geometry = changed.get('frame', changed)['geometry']
    geometry['reach'] = geometry['reach'] + 7
    second = alice.post('archive/save', {'revision': first['revision'], 'document': changed, 'note': 'Reach +7'})['entry']
    assert second['note'] == 'Reach +7' and second['changes']['against'] == first['revision']
    assert [row['field'] for row in second['changes']['fields']] == ['reach']
    repeated = alice.post('archive/save', {'revision': second['revision'], 'document': changed, 'note': 'ignored'})
    assert repeated['created'] is False and repeated['entry']['note'] == 'Reach +7'
    listed = alice.post('archive/list', {})['entries']
    assert [(row['note'], row['changes'] is None) for row in listed] == [('Reach +7', False), ('Baseline', True)]
    # Bob's same-name project is compared with his own revisions only.
    assert bob.post('archive/save', {'document': changed})['entry']['changes'] is None
    alice.post('archive/save', {'document': document, 'note': 'line\nbreak'}, status=422)


def test_repeated_private_saves_keep_one_original(workspace):
    """Apply a use variant, undo, apply another: Studio archives the same original
    twice without a revision. The caller's identical private revision is reused;
    a project another user shares never counts as a duplicate."""
    _, _, _, alice, bob, document = workspace
    first = alice.post('archive/save', {'document': document})
    assert first['created'] is True
    variant = copy.deepcopy(document)
    variant.get('frame', variant)['geometry']['name'] = 'Alice gravel variant'
    alice.post('archive/save', {'document': variant})
    again = alice.post('archive/save', {'document': document, 'note': 'second apply'})
    assert again['created'] is False and again['entry']['revision'] == first['entry']['revision']
    assert again['entry']['note'] is None
    originals = [row for row in alice.post('archive/list', {})['entries'] if row['revision'] == first['entry']['revision']]
    assert len(alice.post('archive/list', {'query': 'Alice project'})['entries']) == 1 and len(originals) == 1
    alice.post('archive/sharing', {'revision': first['entry']['revision'], 'username': 'bob', 'role': 'edit'})
    copied = bob.post('archive/save', {'document': document})
    assert copied['created'] is True and copied['entry']['role'] == 'owner'
    assert copied['entry']['project_id'] != first['entry']['project_id']
    # Bob's next identical private save reuses his own copy.
    assert bob.post('archive/save', {'document': document})['entry']['revision'] == copied['entry']['revision']


def test_profile_and_library_are_authorized(workspace):
    _, _, _, alice, bob, _ = workspace
    profile = {'body_measurements': {'height_mm': 1700, 'protocol':'bikecraft-body-v1', 'provenance':'self_measured'}}
    alice.post('tenant/profile', {'update':profile})
    assert bob.post('tenant/profile', {}) == {'profile':None}
    assert alice.post('tenant/profile', {})['profile']['body_measurements']['height_mm'] == 1700
    alice.post('tenant/profile', {'update':None})
    assert alice.post('tenant/profile', {}) == {'profile':None}
    library = {'library_version':1, 'presets':[]}
    bob.post('tenant/library', {'update':library, 'version':0}, status=403)
    assert alice.post('tenant/library', {'update':library, 'version':0})['version'] == 1
    assert bob.post('tenant/library', {}) == {'library':library, 'version':1}
    alice.post('tenant/library', {'update':library, 'version':0}, status=409)


@pytest.mark.asyncio
async def test_real_mcp_transport_never_crosses_accounts(workspace, tmp_path):
    store, _, _, alice, bob, document = workspace
    own = alice.post('archive/save', {'document':document})['entry']
    other = bob.post('archive/save', {'document':document})['entry']
    alice.post('account/token', {'token':TOKEN})
    token_file = tmp_path / 'alice.token'
    token_file.write_text(TOKEN + '\n')
    token_file.chmod(0o600)
    access = MultiUserAccess('127.0.0.1', ORIGIN, store)
    with make_server(document, 0, access=access) as mcp_server:
        origin = f'http://127.0.0.1:{mcp_server.server_port}'
        access.origin = origin
        access.authority = origin.split('://')[1]
        thread = threading.Thread(target=mcp_server.serve_forever)
        thread.start()
        log_path = tmp_path / 'mcp.log'
        try:
            params = StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env={
                **os.environ, 'PYTHONPATH':str(Path('src').resolve()), 'BIKECRAFT_MCP_ORIGIN':origin,
                'BIKECRAFT_MCP_TOKEN_FILE':str(token_file),
            })
            with log_path.open('w') as log:
                async with stdio_client(params, errlog=log) as streams:
                    async with ClientSession(*streams) as mcp:
                        await mcp.initialize()
                        tools = await mcp.list_tools()
                        assert {tool.name for tool in tools.tools} == {
                            'project_archive_get','project_archive_list','project_archive_save'}
                        listing = await mcp.call_tool('project_archive_list', {})
                        assert not listing.isError and own['revision'] in listing.model_dump_json()
                        assert other['revision'] not in listing.model_dump_json()
                        for name, args in (
                            ('project_archive_get', {'revision':other['revision']}),
                            ('project_archive_save', {'revision':other['revision'], 'document':document}),
                            ('project_archive_get', {'revision':'../' + other['project_id']}),
                            ('project_archive_get', {'revision':TOKEN}),
                        ):
                            response = await mcp.call_tool(name, args)
                            assert response.isError
                            assert TOKEN not in response.model_dump_json()
                        alice.post('account/token', {'token':None})
                        assert (await mcp.call_tool('project_archive_list', {})).isError
            assert TOKEN not in log_path.read_text()
        finally:
            mcp_server.shutdown()
            thread.join(timeout=10)


def test_cad_queue_reserves_one_waiting_turn_per_account():
    queue = CadQueue()
    entered, finish, complete = (threading.Event() for _ in range(3))
    order = []
    def block():
        entered.set()
        assert finish.wait(5)
    def record(owner):
        order.append(owner)
        if len(order) == 3:
            complete.set()
    try:
        assert queue.submit(1, 'active', block) and entered.wait(5)
        assert queue.submit(1, 'second', lambda: record(1))
        assert not queue.submit(1, 'monopolize', lambda: record(1))
        assert queue.submit(2, 'other', lambda: record(2))
        assert queue.submit(3, 'third', lambda: record(3))
        finish.set()
        assert complete.wait(5)
        assert order == [1, 2, 3]
    finally:
        finish.set()
        queue.close()


def test_real_step_download_is_private_even_with_exact_url(workspace):
    import importlib.util
    if importlib.util.find_spec('OCP') is None:
        pytest.skip('Requires the optional OCP dependency.')
    store, _, _, alice, bob, _ = workspace
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    bootstrap, _ = alice.request('/api/project')
    built = alice.post('step-build', {'core':bootstrap['core'], 'document':document})
    url = built['download']
    bob.request(url, status=404)
    assert alice.request(url)[0].startswith(b'ISO-10303-21')
    assert list((store.root / 'accounts' / '1' / 'step-studio').glob('*/model.step'))
    assert not (store.root / 'accounts' / '2' / 'step-studio').exists()
    job = '9' * 32
    bob.request(f'/api/build/status?id={job}', status=404)
    bob.post('build/cancel', {'job_id':job}, status=404)
    bob.post('build/retry', {'job_id':job}, status=404)


def test_account_administration_and_mcp_browser_boundary(workspace):
    _, _, server, alice, bob, _ = workspace
    new = 'member-test-password'
    bob.post('account/create', {'username':'member','password':new}, status=403)
    bob.post('account/users', {}, status=403)
    alice.post('account/enable', {'username':'alice','enabled':False}, status=409)
    alice.post('account/create', {'username':'member','password':new})
    assert {user['username'] for user in alice.post('account/users', {})['users']} == {'alice','bob','member'}
    member = Client(server, ORIGIN, 'member')
    member.sign_in(new)
    member.post('account/token', {'token':TOKEN})
    member.post('mcp/list', {}, extra={'Authorization':'Bearer ' + TOKEN}, status=401)
    member.post('mcp/list', {}, extra={'Authorization':'Bearer ' + TOKEN, 'Origin':None})


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires the local SolidCraft runtime.')
def test_real_solidcraft_jobs_share_queue_but_keep_results_private(workspace):
    import time
    _, _, _, alice, bob, _ = workspace
    doc = json.loads(Path('examples/albarda-custom-m.json').read_text())
    core = alice.request('/api/project')[0]['core']
    starts = [client.post('build/start', {'document':doc, 'core':core, 'idempotency_key':name})
              for client, name in ((alice, 'alice-cad-job'), (bob, 'bob-cad-job'))]
    assert all(job['status'] == 'queued' for job in starts)
    alice.request('/api/build/status?id=' + starts[1]['job_id'], status=404)
    bob.post('build/cancel', {'job_id':starts[0]['job_id']}, status=404)
    deadline = time.monotonic() + 120
    reports = starts
    while not all(job['status'] == 'complete' for job in reports):
        assert time.monotonic() < deadline
        reports = [client.request('/api/build/status?id=' + job['job_id'])[0]
                   for client, job in zip((alice, bob), starts)]
        assert all(job['status'] in {'queued','running','complete'} for job in reports), reports
        if all(job['status'] == 'running' for job in reports):
            # The first snapshot may predate the second worker's turn.
            assert alice.request('/api/build/status?id=' + starts[0]['job_id'])[0]['status'] == 'complete'
        time.sleep(.2)
    for client, other, job in zip((alice, bob), (bob, alice), reports):
        url = job['download']['step']
        other.request(url, status=404)
        assert client.request(url)[0].startswith(b'ISO-10303-21')


def test_overlapping_sign_ins_wait_instead_of_failing(tmp_path):
    # Ponytail audit #260: a second sign-in during another's KDF got HTTP 429.
    access = MultiUserAccess('127.0.0.1', ORIGIN, MultiUserStore(tmp_path))
    started, results = threading.Event(), []

    def slow_kdf():
        started.set()
        threading.Event().wait(0.3)
        return 'signed in'

    first = threading.Thread(target=lambda: results.append(access._limited(slow_kdf)))
    first.start()
    started.wait(5)
    results.append(access._limited(lambda: 'signed in'))
    first.join(5)
    assert results == ['signed in', 'signed in']


def test_stock_reloads_privately_and_rejects_stale_or_invalid_replacements(workspace):
    _, _, server, alice, bob, _ = workspace
    rack = [['ZONA12750', '750', '1', 'Rack B'], ['ZONL12670', '670', '2', '']]
    path = 'tenant/stock'
    key = 'bikecraft.stock.v1'
    assert alice.post(path, {'update': rack, 'version': 0}) == {'version': 1}
    assert bob.post(path, {}) == {'version': 0, key: []}
    bob.post(path, {'update': rack[:1], 'version': 0})
    alice.post(path, {'update': [], 'version': 0}, status=409)
    for bad in [['bad'], ['X', '5_00', '1', ''], ['X', '500', '1_0', '']]:
        alice.post(path, {'update': rack + [bad], 'version': 1}, status=422)
    alice.post(path, {}, extra={'X-BikeCraft-Account': 'bob'}, status=401)
    reopened = Client(server, ORIGIN, 'alice')
    reopened.sign_in(ALICE)
    assert reopened.post(path, {}) == {'version': 1, key: rack}
    assert bob.post(path, {})[key] == rack[:1]
