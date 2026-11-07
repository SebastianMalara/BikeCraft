"""Open the batch export with Python's independent ZIP reader."""
import base64
import io
import json
from pathlib import Path
import subprocess
import sys
import zipfile

import pytest

from bikecraft import native_runtime

FIXTURES = Path('tests/fixtures/core_contract/v1')


def page(name, label, **settings):
    return {'document': json.loads((FIXTURES / f'{name}.json').read_text()),
            'view': 'side', 'label': label, 'settings': settings}


@pytest.mark.parametrize('format', ['svg', 'pdf'])
def test_batch_contains_separate_ordered_sheets_and_manifest(format):
    pages = [page('road', '../../Strada', scale=10),
             page('gravel', '../../Strada', paper='letter', orientation='portrait')]
    result = native_runtime.drawing_batch(pages, format)
    assert native_runtime.drawing_batch(pages, format) == result
    assert result['content_type'] == 'application/zip'
    raw = base64.b64decode(result['content_base64'], validate=True)
    with zipfile.ZipFile(io.BytesIO(raw)) as archive:
        assert archive.testzip() is None
        names = [f'01-strada-side.{format}', f'02-strada-side.{format}']
        assert archive.namelist() == [*names, 'manifest.json']
        manifest = json.loads(archive.read('manifest.json'))
        assert manifest == result['manifest']
        assert manifest['format'] == format
        for file, paper, name in zip(manifest['files'], ('A4', 'Letter'), names):
            assert file['file'] == name
            assert file['sheet']['paper'] == paper
            content = archive.read(name)
            assert content.startswith(b'%PDF' if format == 'pdf' else b'<svg')
            if format == 'pdf':
                assert b'/Type/Pages/Count 1' in content
        assert manifest['files'][0]['sheet']['revision'] != manifest['files'][1]['sheet']['revision']


def test_batch_rejects_invalid_page():
    with pytest.raises(native_runtime.NativeCoreError, match='Pagina 2') as error:
        native_runtime.drawing_batch([page('road', 'A'), page('road', 'B', scale=1)])
    assert error.value.errors[0]['path'] == '/payload/pages/1/settings/scale'
    for pages in ([], [page('road', 'A')] * 21):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.drawing_batch(pages)


def test_cli_folder_order_and_manifest(tmp_path):
    folder = tmp_path / 'bikes'
    folder.mkdir()
    for file, document in [('Zeta.JSON', 'road'), ('alfa.json', 'gravel')]:
        (folder / file).write_bytes((FIXTURES / f'{document}.json').read_bytes())
    (folder / 'leggi.txt').write_text('note')
    command = [sys.executable, '-m', 'bikecraft.cli', 'sheet-batch']
    raw = subprocess.check_output([*command, str(folder), '--paper', 'a3', '--view', 'top'])
    with zipfile.ZipFile(io.BytesIO(raw)) as archive:
        assert archive.namelist() == ['01-alfa-top.svg', '02-zeta-top.svg', 'manifest.json']
        assert all(row['sheet']['paper'] == 'A3' for row in json.loads(archive.read('manifest.json'))['files'])
    manifest = tmp_path / 'pages.json'
    manifest.write_text(json.dumps([{'project': 'bikes/Zeta.JSON', 'label': 'Strada'}]))
    raw = subprocess.check_output([*command, str(manifest), '--format', 'pdf'])
    with zipfile.ZipFile(io.BytesIO(raw)) as archive:
        assert archive.namelist() == ['01-strada-side.pdf', 'manifest.json']
