"""Raster export witnesses independent of the Rust encoder."""
import base64
import json
from pathlib import Path
import struct
import subprocess
import sys

import pytest

from bikecraft import native_runtime


def project():
    return json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())


def png_chunks(raw):
    assert raw[:8] == b'\x89PNG\r\n\x1a\n'
    offset = 8
    while offset < len(raw):
        length, name = struct.unpack_from('>I4s', raw, offset)
        yield name, raw[offset + 8:offset + 8 + length]
        offset += 12 + length


@pytest.mark.parametrize('format', ['png', 'jpg', 'bmp'])
def test_sheet_raster_resolution_and_revision(format):
    document = project()
    settings = {'paper': 'letter', 'orientation': 'portrait', 'scale': 10}
    result = native_runtime.drawing_image(document, format=format, dpi=150, settings=settings)
    assert (result['width_px'], result['height_px']) == (1275, 1650)
    assert result['filename'] == 'bikecraft-side.' + format
    assert result['sheet']['scale'] == 10
    assert result['revision'] == native_runtime.drawing_sheet(document, **settings)['sheet']['revision']
    raw = base64.b64decode(result['content_base64'], validate=True)
    if format == 'png':
        chunks = dict(png_chunks(raw))
        assert struct.unpack_from('>II', chunks[b'IHDR']) == (1275, 1650)
        assert struct.unpack('>IIB', chunks[b'pHYs']) == (5906, 5906, 1)
    elif format == 'jpg':
        assert raw.startswith(b'\xff\xd8\xff\xe0')
        assert raw[6:11] == b'JFIF\x00'
        assert struct.unpack_from('>BHH', raw, 13) == (1, 150, 150)
        assert raw.endswith(b'\xff\xd9')
    else:
        assert raw[:2] == b'BM'
        assert struct.unpack_from('<IiHHI', raw, 18) == (1275, -1650, 1, 24, 0)
        assert struct.unpack_from('<II', raw, 38) == (5906, 5906)
        assert len(raw) == 54 + 3828 * 1650
        assert raw[54:57] == b'\xff\xff\xff'


def test_view_matches_cli_and_validates_limits():
    path = Path('tests/fixtures/core_contract/v1/road.json')
    result = native_runtime.drawing_image(project(), 'top', width_px=401)
    raw = base64.b64decode(result['content_base64'], validate=True)
    chunks = dict(png_chunks(raw))
    assert struct.unpack_from('>II', chunks[b'IHDR']) == (401, result['height_px'])
    assert b'pHYs' not in chunks
    assert result['sheet'] is None
    assert subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'draw', str(path),
                                    '--view', 'top', '--format', 'png', '--width-px', '401']) == raw
    for kwargs in ({'width_px': 0}, {'width_px': 6001}, {'dpi': 100}, {'dpi': 301, 'settings': {}},
                   {'width_px': 1200, 'settings': {}}, {'format': 'gif'}):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.drawing_image(project(), **kwargs)
