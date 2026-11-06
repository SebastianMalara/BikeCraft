import io
import json
import math

import pytest

from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from bikecraft.studio import make_server


@pytest.fixture
def studio(monkeypatch):
    class Server:
        def __init__(self, address, handler):
            self.server_port = 8769
            self.handler = handler

    monkeypatch.setattr('bikecraft.studio.ThreadingHTTPServer', Server)
    return make_server(from_geometry(FrameSpec()), 0)


def request(server, method, path, payload=None, token=None, host=None):
    headers = {'Host': host or f'127.0.0.1:{server.server_port}'}
    if token is not None:
        headers['X-BikeCraft-Token'] = token
    body = b'' if payload is None else json.dumps(payload).encode()
    if payload is not None:
        headers['Content-Type'] = 'application/json'
        headers['Content-Length'] = str(len(body))
    raw = f'{method} {path} HTTP/1.1\r\n'.encode()
    raw += b''.join(f'{key}: {value}\r\n'.encode() for key, value in headers.items())
    raw += b'Connection: close\r\n\r\n' + body

    class Connection:
        def __init__(self):
            self.input = io.BytesIO(raw)
            self.output = io.BytesIO()

        def makefile(self, mode, *args):
            return self.input if 'r' in mode else self.output

        def sendall(self, data):
            self.output.write(data)

    connection = Connection()
    server.handler(connection, ('127.0.0.1', 12345), server)
    response = connection.output.getvalue()
    head, data = response.split(b'\r\n\r\n', 1)
    return int(head.split(b' ', 2)[1]), json.loads(data)


def test_new_projects_and_failed_creation_preserve_current_project(studio):
    status, initial = request(studio, 'GET', '/api/project')
    assert status == 200
    token = initial['token']
    assert {p['id'] for p in initial['presets']} >= {'blank', 'road', 'gravel', 'rigid_mtb'}
    assert {'reach', 'stack', 'effective_top_tube'} <= initial['controls'].keys()

    for preset in initial['presets']:
        status, created = request(studio, 'POST', '/api/new',
                                  {'preset': preset['id'], 'name': 'Test bicycle', 'view': 'side'}, token)
        assert status == 200, created
        assert created['document']['geometry']['name'] == 'Test bicycle'
        assert created['svg'].startswith('<svg')
        assert created['controls']['reach'] == pytest.approx(created['document']['geometry']['reach'])
        assert created['document']['evidence']['reach']['basis'] == 'assumed'

    for payload in ({'preset': 'missing', 'name': 'Test'}, {'preset': 'road', 'name': '  '}):
        status, _ = request(studio, 'POST', '/api/new', payload, token)
        assert status == 422
    _, after = request(studio, 'GET', '/api/project')
    assert after['document'] == initial['document']


def test_new_requires_session_and_valid_host(studio):
    _, initial = request(studio, 'GET', '/api/project')
    payload = {'preset': 'road', 'name': 'Test', 'view': 'side'}
    assert request(studio, 'POST', '/api/new', payload)[0] == 403
    assert request(studio, 'POST', '/api/new', payload, 'bad-token')[0] == 403
    assert request(studio, 'POST', '/api/new', payload, initial['token'], host='localhost')[0] == 403


def test_preview_control_modes_and_validation(studio):
    _, initial = request(studio, 'GET', '/api/project')
    token = initial['token']
    document = initial['document']
    reach, stack = 392, 610
    payload = {'document': document, 'view': 'side', 'control_mode': 'reach_stack',
               'controls': {'reach': reach, 'stack': stack}}
    status, direct = request(studio, 'POST', '/api/preview', payload, token)
    assert status == 200, direct
    assert direct['document']['geometry']['reach'] == pytest.approx(reach)
    assert direct['document']['geometry']['stack'] == pytest.approx(stack)
    assert direct['document']['evidence']['reach']['basis'] == 'declared'

    angle = document['geometry']['seat_angle']
    ett = reach + stack / math.tan(math.radians(angle))
    payload.update(control_mode='effective_top_tube_stack', controls={'effective_top_tube': ett, 'stack': stack})
    status, alternate = request(studio, 'POST', '/api/preview', payload, token)
    assert status == 200, alternate
    assert alternate['document']['geometry']['reach'] == pytest.approx(reach)
    assert alternate['controls']['effective_top_tube'] == pytest.approx(ett)
    assert alternate['metrics']['wheelbase'] == pytest.approx(direct['metrics']['wheelbase'])

    for mode, controls in [('bad', {'reach': reach, 'stack': stack}),
                           ('reach_stack', {'reach': reach}),
                           ('reach_stack', {'reach': True, 'stack': stack})]:
        payload.update(control_mode=mode, controls=controls)
        assert request(studio, 'POST', '/api/preview', payload, token)[0] == 422
    assert request(studio, 'GET', '/api/project')[1]['document'] == document


def test_preview_controls_preserve_assembly_and_apply_changed_seat_angle(studio):
    from pathlib import Path

    _, initial = request(studio, 'GET', '/api/project')
    assembly = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    stack, reach, angle = 600, 382, 73
    ett = reach + stack / math.tan(math.radians(angle))
    status, result = request(studio, 'POST', '/api/preview', {
        'document': assembly,
        'changes': {'seat_angle': angle},
        'wheel_changes': {'rear': {'tire_height_mm': 48}},
        'control_mode': 'effective_top_tube_stack',
        'controls': {'effective_top_tube': ett, 'stack': stack},
        'view': 'side',
    }, initial['token'])
    assert status == 200, result
    assert result['document']['frame']['geometry']['reach'] == pytest.approx(reach)
    assert result['document']['wheels']['rear']['tire_height_mm'] == 48
    assert result['effective_geometry']['rear_tire_height'] == 48
    assert result['ground'] is not None
