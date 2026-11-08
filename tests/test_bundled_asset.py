"""The packaged reference asset is selected by ID and verified before use."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import zipfile

import pytest

from bikecraft.catalog_assets import load_bundled_asset, load_bundled_asset_license


ID = 'openframe-dl0009-v02'
SHA = '26465fba92b453523d1657ee933abcee0f24c38146b4bde59b65f7f5793b3519'
LICENSE_SHA = '30f68063db64f7ef5b550c9b29c52a74e4680e28945c2e97d7f4853841507a07'


def test_reviewed_asset_and_license_are_packaged_and_verified():
    component, data = load_bundled_asset(ID)
    assert component['kind'] == 'dropout' and component['geometry_quality'] == 'exact_asset'
    assert component['interfaces']['study_reference_target'] == 'rear_axle_left'
    assert component['asset']['unit'] == 'mm' and component['asset']['sha256'] == SHA
    assert hashlib.sha256(data).hexdigest() == SHA
    assert hashlib.sha256(load_bundled_asset_license(ID)).hexdigest() == LICENSE_SHA
    assert b'Copyright (c) 2025 openframe-cc' in load_bundled_asset_license(ID)


@pytest.mark.parametrize('invalid', ['', '../data/catalog.json', '/tmp/file.step', 'https://example.com/a.step', 'paragon-dr0079', None])
def test_rejects_nonapproved_ids(invalid):
    with pytest.raises(ValueError, match='Unknown bundled asset'):
        load_bundled_asset(invalid)
    with pytest.raises(ValueError, match='Unknown bundled asset'):
        load_bundled_asset_license(invalid)


def test_modified_bytes_and_unreviewed_metadata_rejected(monkeypatch):
    import bikecraft.catalog_assets as assets
    original = assets._read_resource
    monkeypatch.setattr(assets, '_read_resource', lambda path: original(path) + b'corrupt')
    with pytest.raises(ValueError, match='SHA-256'):
        load_bundled_asset(ID)
    with pytest.raises(ValueError, match='SHA-256'):
        load_bundled_asset_license(ID)
    monkeypatch.setattr(assets, '_read_resource', original)
    data = assets.load_catalog()
    record = next(item for item in data['components'] if item['id'] == ID)
    record['asset']['unit'] = 'unknown'
    monkeypatch.setattr(assets, 'load_catalog', lambda: data)
    with pytest.raises(ValueError):
        load_bundled_asset(ID)


def test_wheel_installed_package_contains_reviewed_bytes(tmp_path):
    wheel = os.environ.get('BIKECRAFT_TEST_WHEEL')
    if not wheel:
        pytest.skip('Set BIKECRAFT_TEST_WHEEL to a built wheel for package-install verification')
    site = tmp_path/'site'
    with zipfile.ZipFile(wheel) as archive:
        archive.extractall(site)  # Pure-Python wheel: unpacked package is the installed layout.
    code = '''from bikecraft.catalog_assets import load_bundled_asset, load_bundled_asset_license
import bikecraft, hashlib
assert bikecraft.__file__.startswith(SITE)
component, data = load_bundled_asset(ID)
assert hashlib.sha256(data).hexdigest() == SHA
assert hashlib.sha256(load_bundled_asset_license(ID)).hexdigest() == LICENSE_SHA
'''
    prefix = f'SITE={str(site)!r}\nID={ID!r}\nSHA={SHA!r}\nLICENSE_SHA={LICENSE_SHA!r}\n'
    subprocess.run([sys.executable, '-c', prefix+code], cwd=tmp_path,
                   env={**os.environ, 'PYTHONPATH': str(site)}, check=True, capture_output=True, text=True)
