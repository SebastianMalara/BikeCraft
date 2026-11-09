"""Run with the optional wheel installed into a disposable environment only."""
import threading
from urllib.error import HTTPError
from urllib.request import urlopen

from bikecraft import leptos_pilot
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from bikecraft.studio import make_server


def request(port, path):
    try:
        with urlopen(f'http://127.0.0.1:{port}{path}', timeout=10) as response:
            return response.status, response.read()
    except HTTPError as exc:
        return exc.code, exc.read()


def witness(assets=None):
    server = make_server(from_geometry(FrameSpec()), 0, pilot_assets=assets)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, thread


normal, thread = witness()
try:
    assert request(normal.server_port, '/pilot-seat-sleeve')[0] == 404
    assert request(normal.server_port, '/studio-sleeve-experiment.js')[0] == 404
    assert request(normal.server_port, '/host-sleeve-bridge.mjs')[0] == 404
    assert request(normal.server_port, '/')[0] == 200
finally:
    normal.shutdown(); thread.join(); normal.server_close()

assets = leptos_pilot.installed_assets()
server, thread = witness(assets)
try:
    for route, (asset, _media) in assets.items():
        status, data = request(server.server_port, route)
        assert status == 200 and data == asset.read_bytes(), route
    # Each optional script is protected both on requests and restart.
    for route in ('/pilot-generated.js', '/studio-sleeve-experiment.js', '/host-sleeve-bridge.mjs'):
        asset = assets[route][0]
        original = asset.read_bytes()
        try:
            asset.write_bytes(original + b'\n// witness tamper\n')
            assert request(server.server_port, route)[0] == 503
            try:
                leptos_pilot.installed_assets()
            except RuntimeError:
                pass
            else:
                raise AssertionError(f'tampered pilot accepted at startup: {route}')
        finally:
            asset.write_bytes(original)
finally:
    server.shutdown(); thread.join(); server.server_close()
print('Installed wheel: normal Studio excludes pilot; opt-in routes and integrity verified.')
