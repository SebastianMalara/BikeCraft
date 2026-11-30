"""Load only reviewed, bundled assets and notices by catalog component ID.

Resource paths are code-owned, never taken from catalog content or user input.
Hash and unit checks do not certify CAD geometry or physical compatibility.
"""
import hashlib
from importlib.resources import files

from .asset_verification import verify_asset_bytes
from .catalog import load_catalog
from .catalog_schema import Component
from .diagnostics import PublicInputError


_BUNDLED = {
    'openframe-dl0009-v02': {
        'asset_path': ('data', 'assets', 'openframe-dl0009-v02', 'DL0009-as-assembled.step'),
        'asset_sha256': '26465fba92b453523d1657ee933abcee0f24c38146b4bde59b65f7f5793b3519',
        'license_path': ('data', 'assets', 'openframe-dl0009-v02', 'LICENSE.txt'),
        'license_sha256': '30f68063db64f7ef5b550c9b29c52a74e4680e28945c2e97d7f4853841507a07',
    },
}


def _reviewed(component_id):
    if type(component_id) is not str or component_id not in _BUNDLED:
        raise PublicInputError('Unknown bundled asset component ID')
    review = _BUNDLED[component_id]
    matches = [item for item in load_catalog()['components'] if item['id'] == component_id]
    if len(matches) != 1:
        raise ValueError('Bundled asset component is missing or duplicated in the catalog')
    component = Component.model_validate(matches[0])
    if component.geometry_quality != 'exact_asset' or component.asset is None or component.asset.sha256 != review['asset_sha256']:
        raise ValueError('Bundled asset metadata does not match the reviewed record')
    return component, review


def _read_resource(parts):
    try:
        resource = files('bikecraft')
        for part in parts:
            resource = resource.joinpath(part)
        return resource.read_bytes()
    except (FileNotFoundError, OSError) as exc:
        raise ValueError('Bundled asset resource is unavailable') from exc


def load_bundled_asset(component_id: str) -> tuple[dict, bytes]:
    """Return (validated catalog component, verified millimetre STEP bytes)."""
    component, review = _reviewed(component_id)
    data = _read_resource(review['asset_path'])
    verify_asset_bytes(data, component.asset.model_dump(mode='json'), standalone=True)
    return component.model_dump(mode='json'), data


def load_bundled_asset_license(component_id: str) -> bytes:
    """Return the reviewed license notice bytes for inclusion with the asset."""
    _, review = _reviewed(component_id)
    data = _read_resource(review['license_path'])
    if hashlib.sha256(data).hexdigest() != review['license_sha256']:
        raise ValueError('Bundled asset license SHA-256 does not match the reviewed notice')
    return data
