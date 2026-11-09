"""Start the experimental pilot explicitly; regular Studio remains unchanged."""
import argparse
from pathlib import Path
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from bikecraft.studio import make_server

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / 'pilot/leptos/assets'
GENERATED = ROOT / 'build/leptos-pilot'
FILES = {
    '/studio-sleeve-experiment.js': (ASSETS/'studio-sleeve-experiment.js', 'text/javascript; charset=utf-8'),
    '/pilot-host-sleeve': (ASSETS/'host-sleeve.html', 'text/html; charset=utf-8'),
    '/host-sleeve.js': (ASSETS/'host-sleeve.js', 'text/javascript; charset=utf-8'),
    '/host-sleeve-bridge.mjs': (ROOT/'pilot/leptos/host-experiment/bridge.mjs', 'text/javascript; charset=utf-8'),
    '/pilot': (ASSETS/'index.html', 'text/html; charset=utf-8'),
    '/pilot-seat-sleeve': (ASSETS/'index.html', 'text/html; charset=utf-8'),
    '/pilot-js': (ASSETS/'control.html', 'text/html; charset=utf-8'),
    '/pilot-control.js': (ASSETS/'control.js', 'text/javascript; charset=utf-8'),
    '/pilot-app.js': (ASSETS/'pilot-app.js', 'text/javascript; charset=utf-8'),
    '/pilot-bridge.js': (ASSETS/'pilot-bridge.js', 'text/javascript; charset=utf-8'),
    '/pilot-style.css': (ASSETS/'pilot-style.css', 'text/css; charset=utf-8'),
    '/pilot-generated.js': (GENERATED/'bikecraft_leptos_pilot.js', 'text/javascript; charset=utf-8'),
    '/bikecraft_leptos_pilot_bg.wasm': (GENERATED/'bikecraft_leptos_pilot_bg.wasm', 'application/wasm'),
}

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--port',type=int,default=8776)
    parser.add_argument('--memory-isolation', action='store_true',
                        help='Opt in to cross-origin isolation for local memory measurements')
    args = parser.parse_args()
    if not all(path.is_file() for path,_ in FILES.values()):
        raise SystemExit('Build the pilot first: python pilot/leptos/build.py')
    with make_server(from_geometry(FrameSpec()), args.port, pilot_assets=FILES) as server:
        if args.memory_isolation:
            base_handler = server.RequestHandlerClass
            class IsolatedPilotHandler(base_handler):
                def end_headers(self):
                    self.send_header('Cross-Origin-Opener-Policy', 'same-origin')
                    self.send_header('Cross-Origin-Embedder-Policy', 'require-corp')
                    super().end_headers()
            server.RequestHandlerClass = IsolatedPilotHandler
        print(f'BikeCraft Leptos · http://127.0.0.1:{server.server_port}/pilot',flush=True)
        try: server.serve_forever()
        except KeyboardInterrupt: pass

if __name__ == '__main__': main()
