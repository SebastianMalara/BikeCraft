"""Release gates: corruption, credentials, no-publish mode and recovery output."""
from __future__ import annotations

import gzip
import hashlib
import importlib.util
import json
import subprocess
import sys
from pathlib import Path

import pytest


@pytest.fixture
def release(monkeypatch, tmp_path):
    path = Path(__file__).resolve().parents[1] / 'scripts' / 'release_online.py'
    monkeypatch.syspath_prepend(str(path.parent))
    spec = importlib.util.spec_from_file_location('release_online', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    monkeypatch.setattr(module, 'ROOT', tmp_path)
    monkeypatch.setattr(module, 'BUNDLE', tmp_path / 'dist')
    return module


def make_bundle(release, monkeypatch):
    monkeypatch.setattr(release, 'check_clean_tree', lambda expected: 'a' * 40)
    bundle = release.BUNDLE
    bundle.mkdir()
    build = 'b' * 20
    for workspace in (release.ROOT, release.ROOT / 'apps/bikecraft-egui'):
        workspace.mkdir(parents=True, exist_ok=True)
        (workspace / 'Cargo.toml').write_text('[workspace.package]\nversion = "0.9.0"\n')
    (bundle / 'version.json').write_text(json.dumps({'version': '0.9.0', 'build_id': build, 'commit': 'a' * 40, 'studio': 'egui'}))
    (bundle / 'privacy-config.json').write_text(json.dumps({'hosting': {'logs_enabled': None}}))
    (bundle / 'index.html').write_text(f'<meta name="bikecraft-build" content="{build}"><canvas id="bikecraft_canvas"></canvas>')
    manifest = {'version': '0.9.0', 'source': {'commit': 'a' * 40, 'tracked_worktree_clean': True},
                'build_id': build, 'privacy': {'complete': True}, 'files': []}
    for path in bundle.iterdir():
        data = path.read_bytes()
        manifest['files'].append({'path': path.name, 'bytes': len(data),
                                  'sha256': hashlib.sha256(data).hexdigest()})
    (bundle / 'manifest.json').write_text(json.dumps(manifest))
    return manifest


@pytest.mark.parametrize('status', [' M tracked', 'M  staged', '?? new-source.py'])
def test_refuses_all_nonignored_changes(release, monkeypatch, status):
    def git(*args):
        assert args == ('status', '--porcelain', '--untracked-files=all')
        return status
    monkeypatch.setattr(release, 'git', git)
    with pytest.raises(release.ReleaseError, match='uncommitted or untracked'):
        release.check_clean_tree(None)


@pytest.mark.parametrize('fault', ['hash', 'inventory', 'duplicate', 'size', 'build', 'version', 'native_version', 'commit', 'dirty', 'symlink', 'path'])
def test_publication_rejects_bad_bundle(release, monkeypatch, fault):
    manifest = make_bundle(release, monkeypatch)
    assert release.publication_check('a' * 40) == manifest
    if fault == 'hash':
        (release.BUNDLE / 'index.html').write_text('corrupted')
    elif fault == 'inventory':
        (release.BUNDLE / 'extra.js').write_text('extra')
    elif fault == 'duplicate':
        manifest['files'].append(manifest['files'][0])
    elif fault == 'size':
        manifest['files'][0]['bytes'] += 1
    elif fault == 'build':
        manifest['build_id'] = 'c' * 20
    elif fault == 'version':
        manifest['version'] = '1.0.0'
    elif fault == 'native_version':
        (release.ROOT / 'apps/bikecraft-egui/Cargo.toml').write_text('[workspace.package]\nversion = "0.1.0"\n')
    elif fault == 'commit':
        manifest['source']['commit'] = 'c' * 40
    elif fault == 'dirty':
        manifest['source']['tracked_worktree_clean'] = False
    elif fault == 'symlink':
        (release.BUNDLE / 'linked').symlink_to('index.html')
    else:
        manifest['files'][0]['path'] = '../outside'
    (release.BUNDLE / 'manifest.json').write_text(json.dumps(manifest))
    with pytest.raises(release.ReleaseError):
        release.publication_check('a' * 40)


def test_token_sources_and_no_token_output(release, monkeypatch, tmp_path, capsys):
    monkeypatch.setenv('CLOUDFLARE_API_TOKEN', 'environment-secret')
    token_file = tmp_path / 'token'
    token_file.write_text('file-secret\n')
    assert release.read_token(None) == 'environment-secret'
    assert release.read_token(str(token_file)) == 'file-secret'
    def child(command, **kwargs):
        assert kwargs['env']['CLOUDFLARE_API_TOKEN'] == 'file-secret'
        assert 'file-secret' not in command
        assert '--env-file' in command
        return subprocess.CompletedProcess(command, 1, stdout='oops file-secret')
    monkeypatch.setattr(release.subprocess, 'run', child)
    with pytest.raises(release.ReleaseError, match='not shown'):
        release.wrangler(['deploy'], token='file-secret', account='account')
    assert 'file-secret' not in capsys.readouterr().out


def test_wrangler_dry_run_uses_pinned_cli_without_credentials(release, monkeypatch):
    monkeypatch.setenv('CLOUDFLARE_API_TOKEN', 'unused-test-token')

    def child(command, **kwargs):
        assert command[:-1] == ['npx', '--yes', 'wrangler@4.168.0', 'deploy', '--dry-run',
                                '--config', 'wrangler.jsonc', '--env-file']
        assert Path(command[-1]).read_bytes() == b''
        assert 'CLOUDFLARE_API_TOKEN' not in kwargs['env']
        return subprocess.CompletedProcess(command, 0, stdout='dry run')

    monkeypatch.setattr(release.subprocess, 'run', child)
    assert release.wrangler(['deploy', '--dry-run']) == 'dry run'


def test_rollback_uses_latest_active_deployment(release, monkeypatch):
    old, active = '1' * 8 + '-1111-1111-1111-' + '1' * 12, '2' * 8 + '-2222-2222-2222-' + '2' * 12
    rows = [{'created_on': date, 'versions': [{'version_id': version, 'percentage': 100}]}
            for date, version in [('2026-11-16', active), ('2026-11-15', old)]]
    monkeypatch.setattr(release, 'wrangler', lambda *args, **kwargs: json.dumps(rows))
    assert release.previous_version('secret', 'account') == active
    rows[0]['versions'][0]['percentage'] = 50
    with pytest.raises(release.ReleaseError, match='splits traffic'):
        release.previous_version('secret', 'account')


@pytest.mark.parametrize(('options', 'status', 'day'), [
    (['--privacy-release-date', '2027-01-02'], 'draft', '2027-01-02'),
    (['--privacy-final', '--privacy-release-date', '2027-01-02'], 'final', '2027-01-02'),
    (['--privacy-final'], 'final', None),
])
def test_release_dates_privacy_proposal_before_build(release, monkeypatch, capsys, options, status, day):
    day = day or release.datetime.now(release.timezone.utc).date().isoformat()
    head = 'a' * 40
    monkeypatch.setattr(release, 'check_clean_tree', lambda expected: head)
    proposal = release.ROOT / 'docs/deploy/privacy-config.proposta.json'
    proposal.parent.mkdir(parents=True)
    original = {'policy': {'status': 'draft', 'version': '1.0', 'updated_at': None, 'effective_at': None},
                'hosting': {'logs_enabled': None}}
    proposal.write_text(json.dumps(original))

    staged, tested = [], []

    def check_build(command, **kwargs):
        if 'scripts/stage_egui_online.py' in command:
            staged.append(json.loads(Path(command[command.index('--privacy-config') + 1]).read_text()))
            release.BUNDLE.mkdir(parents=True)
            (release.BUNDLE / 'privacy-config.json').write_text(json.dumps(staged[0]))
        elif 'pytest' in command:
            # The privacy gate compares the bundle with the file this variable names.
            tested.append(json.loads(Path(kwargs['env']['BIKECRAFT_EXPECT_PRIVACY_CONFIG']).read_text()))
            raise release.ReleaseError('stop after checking the gate input')

    monkeypatch.setattr(release, 'run', check_build)
    monkeypatch.setattr(release, 'publication_check', lambda commit: {'build_id': 'b'})
    monkeypatch.setattr(release, 'bundle_fingerprint', lambda: 'same')
    monkeypatch.setattr(sys, 'argv', ['release_online.py', '--no-deploy', *options])
    assert release.main() == 1
    assert 'stop after checking the gate input' in capsys.readouterr().err
    assert staged == tested == [{**original, 'policy': {**original['policy'], 'status': status, 'updated_at': day,
                                                        'effective_at': day}}]
    assert json.loads(proposal.read_text()) == original


PASTED = 'incollato-z5@example.invalid'


def stopped_run(release, monkeypatch, capsys, options=()):
    """A run with every external step stubbed, so only the driver itself can stop it."""
    monkeypatch.setattr(release, 'run', lambda command, **kwargs: '')
    monkeypatch.setattr(release, 'check_staged', lambda build, env: None)
    monkeypatch.setattr(release, 'wrangler', lambda args, **kwargs: '')
    monkeypatch.setattr(sys, 'argv', ['release_online.py', '--no-deploy', *options])
    assert release.main() == 1
    captured = capsys.readouterr()
    assert PASTED not in captured.out + captured.err
    return captured.err


@pytest.mark.parametrize('pasted', [PASTED, {'email': PASTED}, {PASTED: 1}], ids=['text', 'value', 'key'])
@pytest.mark.parametrize('field', ['policy_status', 'missing_fields', 'logs_enabled'])
def test_driver_stops_on_pasted_bundle_metadata(release, monkeypatch, capsys, field, pasted):
    manifest = make_bundle(release, monkeypatch)
    if field == 'logs_enabled':
        data = json.dumps({'hosting': {'logs_enabled': pasted}}).encode()
        (release.BUNDLE / 'privacy-config.json').write_bytes(data)
        row = next(row for row in manifest['files'] if row['path'] == 'privacy-config.json')
        row.update(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    else:
        manifest['privacy'] = {'complete': False, 'policy_status': 'draft', 'missing_fields': 2, field: pasted}
    (release.BUNDLE / 'manifest.json').write_text(json.dumps(manifest))
    assert field in stopped_run(release, monkeypatch, capsys)


@pytest.mark.parametrize(('text', 'said'), [
    (json.dumps([PASTED]), 'policy object'),
    (json.dumps(PASTED), 'policy object'),
    (json.dumps({'policy': PASTED}), 'policy object'),
    (json.dumps({PASTED: 1}), 'policy object'),
    ('{"policy": ' + PASTED, 'unreadable'),
], ids=['list', 'string', 'policy-text', 'no-policy', 'broken'])
@pytest.mark.parametrize('options', [['--privacy-final'], ['--privacy-release-date', '2027-01-02']],
                         ids=['final', 'draft'])
def test_driver_stops_on_pasted_proposal_data(release, monkeypatch, capsys, options, text, said):
    make_bundle(release, monkeypatch)
    proposal = release.ROOT / 'docs/deploy/privacy-config.proposta.json'
    proposal.parent.mkdir(parents=True)
    proposal.write_text(text)
    assert said in stopped_run(release, monkeypatch, capsys, options)


@pytest.mark.parametrize('version', ['2027-01-20', PASTED, {'email': PASTED}, {PASTED: 1}],
                         ids=['label', 'text', 'value', 'key'])
@pytest.mark.parametrize('options', [['--privacy-final', '--privacy-release-date', '2027-01-02'],
                                     ['--privacy-release-date', '2027-01-02']], ids=['final', 'draft'])
def test_driver_passes_any_version_on_and_never_prints_it(release, monkeypatch, capsys, options, version):
    """The stage validates the proposal; the driver only keeps the version out of the log."""
    make_bundle(release, monkeypatch)
    proposal = release.ROOT / 'docs/deploy/privacy-config.proposta.json'
    proposal.parent.mkdir(parents=True)
    proposal.write_text(json.dumps({'policy': {'status': 'draft', 'version': version}}))
    staged = []

    def run(command, **kwargs):
        if 'scripts/stage_egui_online.py' in command:
            staged.append(json.loads(Path(command[command.index('--privacy-config') + 1]).read_text()))
        return ''

    monkeypatch.setattr(release, 'run', run)
    monkeypatch.setattr(release, 'check_staged', lambda build, env: None)
    monkeypatch.setattr(release, 'wrangler', lambda args, **kwargs: '')
    monkeypatch.setattr(sys, 'argv', ['release_online.py', '--no-deploy', *options])
    assert release.main() == 0
    assert staged[0]['policy']['version'] == version
    captured = capsys.readouterr()
    assert PASTED not in captured.out + captured.err
    assert 'Privacy proposal: updated and effective 2027-01-02' in captured.out


@pytest.mark.parametrize('fault', [None, 'missing_wasm', 'missing_security_header', 'retired_studio_served',
                                   'guide_missing', 'guide_wrong_language', 'sources_wrong', 'data_uncompressed', 'data_wrong_compressed'])
def test_live_check_verifies_headers_and_retries_wasm(release, monkeypatch, fault):
    manifest = make_bundle(release, monkeypatch)
    path = '_studio/fingerprint/wasm/bikecraft_sheet_pdf_bg.wasm'
    wasm = b'\x00asm'
    cache = 'public, max-age=31536000, immutable'
    data_path, data = 'a/0123/parts/drive_config_v1.0123.json', b'{}'
    manifest['compiled_assets'] = [{'path': path, 'sha256': hashlib.sha256(wasm).hexdigest()},
                                   {'path': data_path, 'sha256': hashlib.sha256(data).hexdigest()}]
    manifest['headers'] = {'values': {'X-Frame-Options': 'DENY'}, 'runtime_cache': cache}
    (release.BUNDLE / 'manifest.json').write_text(json.dumps(manifest))
    browser_calls, requests, delays = [], [], []

    def fetch(url, **kwargs):
        suffix = url.removeprefix('https://release.example/')
        if suffix == path:
            requests.append(suffix)
            if fault != 'missing_wasm' and len(requests) == 2:
                return 200, {'content-type': 'application/wasm', 'cache-control': cache}, wasm
            return 404, {'content-type': 'text/html'}, b'<html>Missing</html>'
        if suffix == data_path:
            headers = {'content-type': 'application/json; charset=utf-8', 'cache-control': cache}
            if kwargs.get('accept') and fault != 'data_uncompressed':
                assert kwargs['accept'] == 'gzip'
                headers['content-encoding'] = 'gzip'
                return 200, headers, gzip.compress(b'[]' if fault == 'data_wrong_compressed' else data)
            return 200, headers, data
        if suffix == 'version.json':
            return 200, {}, (release.BUNDLE / suffix).read_bytes()
        if suffix == '':
            headers = {} if fault == 'missing_security_header' else {'x-frame-options': 'DENY'}
            return 200, headers, b'<html>' + (release.BUNDLE / 'index.html').read_bytes()
        if suffix in ('privacy.html?lang=de', 'privacy?lang=de'):
            return 200, {}, b'<html>'
        if suffix in retired:
            retired_seen.append(suffix)
            assert kwargs == {'follow': False}
            if fault == 'retired_studio_served' and suffix == 'static-demo-config.json':
                return 200, {}, b'{}'
            # Cloudflare answers with a relative Location.
            return 301, {'location': '/'}, b''
        if suffix in guides:
            guides_seen.append(suffix)
            if fault == 'guide_missing' and suffix == 'guide-fr':
                return 404, {}, b''
            served = 'it' if fault == 'guide_wrong_language' and suffix == 'guide-fr' else languages[suffix]
            return 200, {}, f'<html lang="{served}"><section id="elaborati">'.encode()
        if suffix in moved:
            if kwargs:
                assert kwargs == {'follow': False}
                moved_seen.append(suffix)
                return 301, {'location': moved[suffix]}, b''
            followed.append(suffix)
            return 200, {}, b'another file' if fault == 'sources_wrong' else b'name\tsource\n'
        assert suffix in ('_headers', 'api/project')
        return 404, {}, b''

    guides = ['guide', 'guide-en', 'guide-de', 'guide-es', 'guide-fr', 'guide-pt']
    moved = {'selfhost-sources.tsv': '/third-party-sources.tsv', 'guide-figures/results.webp': '/guide#elaborati'}
    languages = dict(zip(guides, ['it', 'en', 'de', 'es', 'fr', 'pt-PT']))
    guides_seen, moved_seen, followed = [], [], []
    (release.BUNDLE / 'third-party-sources.tsv').write_bytes(b'name\tsource\n')
    retired = [p.lstrip('/').replace('*', '0000/studio.js') for p in release.RETIRED_STUDIO]
    retired_seen = []
    monkeypatch.setattr(release, 'fetch', fetch)
    monkeypatch.setattr(release.time, 'sleep', delays.append)
    monkeypatch.setattr(release, 'run', lambda command, **kwargs: browser_calls.append(command))
    if fault == 'retired_studio_served':
        with pytest.raises(release.ReleaseError, match='/static-demo-config.json answers 200'):
            release.check_live('https://release.example/', manifest['build_id'], {}, attempts=2)
        assert not browser_calls
        return
    if fault == 'guide_missing':
        with pytest.raises(release.ReleaseError, match='/guide-fr: status 404'):
            release.check_live('https://release.example/', manifest['build_id'], {}, attempts=2)
        assert not browser_calls
        return
    if fault in ('guide_wrong_language', 'sources_wrong'):
        match = '/guide-fr: status 200' if fault == 'guide_wrong_language' else 'selfhost-sources.tsv does not reach'
        with pytest.raises(release.ReleaseError, match=match):
            release.check_live('https://release.example/', manifest['build_id'], {}, attempts=2)
        assert not browser_calls
        return
    if fault == 'missing_security_header':
        with pytest.raises(release.ReleaseError, match='Header X-Frame-Options'):
            release.check_live('https://release.example/', manifest['build_id'], {}, attempts=2)
        assert not browser_calls and not requests
        return
    if fault in ('data_uncompressed', 'data_wrong_compressed'):
        message = 'not served compressed' if fault == 'data_uncompressed' else 'compressed body differs'
        with pytest.raises(release.ReleaseError, match='drive_config_v1.0123.json: ' + message):
            release.check_live('https://release.example/', manifest['build_id'], {}, attempts=2)
        assert not browser_calls
        return
    if fault is None:
        release.check_live('https://release.example/', manifest['build_id'], {}, attempts=2)
        assert len(browser_calls) == 1
        assert retired_seen == retired and 'index.html' in retired and '_studio/0000/studio.js' in retired
        assert guides_seen == guides and moved_seen == list(moved) and followed == ['selfhost-sources.tsv']
    else:
        with pytest.raises(release.ReleaseError, match='bikecraft_sheet_pdf_bg.wasm: status 404'):
            release.check_live('https://release.example/', manifest['build_id'], {}, attempts=2)
        assert not browser_calls
    assert requests == [path, path]
    assert delays == [5]


@pytest.mark.parametrize('mode', ['no-deploy', 'live-fails', 'dry-run-mutates'])
def test_release_flow_and_recovery(release, monkeypatch, capsys, mode):
    make_bundle(release, monkeypatch)
    commands, wrangler_calls = [], []
    monkeypatch.setenv('CLOUDFLARE_API_TOKEN', 'never-in-tests')
    monkeypatch.setenv('PYTHONPATH', '/stale/checkout')
    monkeypatch.setenv('BIKECRAFT_CORE_BINARY', '/stale/core')
    monkeypatch.setattr(release, 'run', lambda command, **kwargs: commands.append((command, kwargs)))
    previous = '11111111-1111-1111-1111-111111111111'
    current = '22222222-2222-2222-2222-222222222222'
    monkeypatch.setattr(release, 'previous_version', lambda *args: previous)
    def wrangler(args, **kwargs):
        wrangler_calls.append(args)
        if mode == 'dry-run-mutates':
            (release.BUNDLE / 'index.html').write_text('changed')
        return f'Current Version ID: {current}'
    monkeypatch.setattr(release, 'wrangler', wrangler)
    def live(*args):
        assert mode == 'live-fails', 'no-deploy must never contact the live site'
        raise release.ReleaseError('live check failed')
    monkeypatch.setattr(release, 'check_live', live)
    def staged(build, env):
        release.run(['node', 'scripts/egui_release_smoke.cjs', 'http://127.0.0.1/', build], env=env)
    monkeypatch.setattr(release, 'check_staged', staged)
    args = ['release_online.py', '--account-id', 'account']
    if mode != 'live-fails':
        args.append('--no-deploy')
    monkeypatch.setattr(sys, 'argv', args)
    assert release.main() == (0 if mode == 'no-deploy' else 1)
    assert wrangler_calls == ([['deploy', '--dry-run'], ['deploy']] if mode == 'live-fails' else [['deploy', '--dry-run']])
    for command, kwargs in commands:
        env = kwargs['env']
        assert 'CLOUDFLARE_API_TOKEN' not in env
        assert env['PYTHONPATH'] == str(release.ROOT / 'src')
        assert 'BIKECRAFT_CORE_BINARY' not in env
    assert commands[0][0][1] == 'apps/bikecraft-egui/build-web.sh'
    assert any('scripts/egui_release_smoke.cjs' in command for command, _ in commands)
    captured = capsys.readouterr()
    assert 'hosting.logs_enabled = null (unconfirmed)' in captured.out
    if mode == 'live-fails':
        assert f'Published Worker version {current}' in captured.out
        assert f'rollback {previous}' in captured.out
        assert 'live check failed' in captured.err
