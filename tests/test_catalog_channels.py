"""Source verification is explicit, bounded and available without arbitrary host reads."""
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import server
from bikecraft.catalog import load_catalog


def test_source_bytes_cli_mcp_and_catalog_fingerprint(tmp_path):
    content = b'Independent source verification witness\n'
    catalog = load_catalog()
    source = catalog['sources'][0]
    source['sha256'] = hashlib.sha256(content).hexdigest()
    source_path = tmp_path/'source.bin'
    source_path.write_bytes(content)
    catalog_path = tmp_path/'catalog.json'
    catalog_path.write_text(json.dumps(catalog))
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'catalog-source-verify',
        source['id'], str(source_path), '--catalog-file', str(catalog_path)],
        env=env, text=True, capture_output=True)
    assert result.returncode == 0, result.stderr
    verified = server.catalog_source_verify(source['id'], base64.b64encode(content).decode(), catalog)
    assert json.loads(result.stdout) == verified
    assert verified['verified'] is True and verified['bytes'] == len(content)
    with pytest.raises(ValueError, match='SHA-256'):
        server.catalog_source_verify(source['id'], base64.b64encode(content+b'altered').decode(), catalog)
    manifest = server.catalog_manifest()
    assert manifest['source_hashes_verified'] is False
    assert manifest == server.catalog_manifest()


def test_mcp_binary_inputs_reject_malformed_and_oversized_data(monkeypatch):
    from bikecraft import asset_verification
    with pytest.raises(ValueError, match='base64'):
        server.component_asset_verify('../not/a/path!', {})
    monkeypatch.setattr(asset_verification, 'MAX_ASSET_BYTES', 2)
    with pytest.raises(ValueError, match='size limit'):
        server.catalog_source_verify('unknown', base64.b64encode(b'123').decode())


def test_asset_cli_unreadable_file_reports_error_without_traceback(tmp_path):
    metadata = tmp_path/'metadata.json'
    metadata.write_text('{}')
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'asset-verify',
        str(tmp_path/'missing.step'), '--metadata', str(metadata)], env=env, text=True, capture_output=True)
    assert result.returncode == 2
    assert 'File access failed:' in result.stderr
    assert 'Traceback' not in result.stderr
