"""Packaged Studio assets remain behind the Self-hosted HTTP boundary."""
from contextlib import closing
from http.client import HTTPConnection
from threading import Thread

from bikecraft.selfhost import NetworkAccess
from bikecraft.studio import make_server


def test_packaged_studio_serves_egui_and_protects_its_assets(tmp_path, monkeypatch):
    monkeypatch.setenv("BIKECRAFT_OUTPUT_DIR", str(tmp_path))
    assets = tmp_path / "_egui_studio"
    assets.mkdir()
    (assets / "index.html").write_text('<html><head></head><canvas id="bikecraft_canvas"></canvas>')
    (assets / "bikecraft_bg.wasm").write_bytes(b"\0asm")
    (assets / "headers.json").write_text('{"Content-Security-Policy":"frame-ancestors \'none\'"}')
    access = NetworkAccess("127.0.0.1", "http://127.0.0.1:8769", "fixture-password-1234567890")
    with make_server(None, 0, access=access, egui_assets=assets) as server:
        thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            def get(path, authorized=True):
                headers = {"Host": access.authority}
                if authorized:
                    headers["Authorization"] = access.authorization
                with closing(HTTPConnection("127.0.0.1", server.server_port, timeout=5)) as connection:
                    connection.request("GET", path, headers=headers)
                    response = connection.getresponse()
                    return response.status, dict(response.getheaders()), response.read()

            assert get("/", authorized=False)[0] == 401
            assert get("/bikecraft_bg.wasm", authorized=False)[0] == 401
            status, headers, body = get("/?lang=en")
            assert status == 200 and b'id="bikecraft_canvas"' in body
            assert headers["Content-Security-Policy"] == "frame-ancestors 'none'"
            status, headers, body = get("/bikecraft_bg.wasm")
            assert (status, headers["Content-Type"], body) == (200, "application/wasm", b"\0asm")
            assert get("/headers.json")[0] == 404
        finally:
            server.shutdown()
            thread.join()
