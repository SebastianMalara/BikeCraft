"""The optional local pilot never becomes a default Studio route."""
from pathlib import Path
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from bikecraft.studio import make_server
from test_studio import request


def test_pilot_routes_are_explicitly_opt_in(monkeypatch, tmp_path):
    class Server:
        def __init__(self,address,handler): self.server_port=8769; self.handler=handler
    monkeypatch.setattr('bikecraft.studio.ThreadingHTTPServer',Server)
    document=from_geometry(FrameSpec())
    default=make_server(document,0)
    assert request(default,'GET','/pilot')[0]==404
    asset=tmp_path/'pilot.html';asset.write_text('<h1>Pilot</h1>')
    pilot=make_server(document,0,pilot_assets={'/pilot':(asset,'text/html; charset=utf-8')})
    status,headers,body=request(pilot,'GET','/pilot',raw_response=True)
    assert status==200 and b'<h1>Pilot</h1>' in body and b'no-store' in headers
    assert request(pilot,'GET','/not-an-asset')[0]==404
    assert request(pilot,'GET','/pilot',host='example.com:8769')[0]==403
