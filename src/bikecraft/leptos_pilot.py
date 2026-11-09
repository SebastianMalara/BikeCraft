"""Explicit launcher for the optional, isolated Leptos experiment in a wheel."""
import argparse
from pathlib import Path

from . import wheel_integrity
from .models import FrameSpec
from .specifications import from_geometry
from .studio import make_server

_ASSETS = {
    '/studio-sleeve-experiment.js': ('studio-sleeve-experiment.js', 'text/javascript; charset=utf-8'),
    '/host-sleeve-bridge.mjs': ('host-sleeve-bridge.mjs', 'text/javascript; charset=utf-8'),
    '/pilot': ('index.html', 'text/html; charset=utf-8'),
    '/pilot-seat-sleeve': ('index.html', 'text/html; charset=utf-8'),
    '/pilot-js': ('control.html', 'text/html; charset=utf-8'),
    '/pilot-control.js': ('control.js', 'text/javascript; charset=utf-8'),
    '/pilot-app.js': ('pilot-app.js', 'text/javascript; charset=utf-8'),
    '/pilot-bridge.js': ('pilot-bridge.js', 'text/javascript; charset=utf-8'),
    '/pilot-style.css': ('pilot-style.css', 'text/css; charset=utf-8'),
    '/pilot-generated.js': ('bikecraft_leptos_pilot.js', 'text/javascript; charset=utf-8'),
    '/bikecraft_leptos_pilot_bg.wasm': ('bikecraft_leptos_pilot_bg.wasm', 'application/wasm'),
}


def installed_assets():
    """Check wheel membership before making the optional paths available."""
    if wheel_integrity.installed_record() is None:
        raise RuntimeError('The pilot requires an installed runtime wheel with optional pilot assets.')
    result = {}
    for route, (filename, media) in _ASSETS.items():
        asset = Path(__file__).resolve().parent / '_leptos_pilot' / filename
        try:
            data = asset.read_bytes()
            wheel_integrity.verify(f'_leptos_pilot/{filename}', data=data)
        except (OSError, wheel_integrity.WheelIntegrityError) as exc:
            raise RuntimeError('Pilot assets missing or invalid; install the optional pilot wheel.') from exc
        result[route] = (asset, media)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--port', type=int, default=8776)
    parser.add_argument('--studio', action='store_true', help='Print the opt-in Studio sleeve URL')
    args = parser.parse_args()
    try:
        assets = installed_assets()
    except RuntimeError as exc:
        parser.exit(1, f'{exc}\n')
    with make_server(from_geometry(FrameSpec()), args.port, pilot_assets=assets) as server:
        route = '/?leptos_sleeve=1' if args.studio else '/pilot-seat-sleeve'
        print(f'BikeCraft Leptos · http://127.0.0.1:{server.server_port}{route}', flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == '__main__':
    main()
