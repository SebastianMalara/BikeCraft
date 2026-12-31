"""The egui app's release gate (#253): startup budget script and wasm-opt guard."""
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys

import pytest

EGUI = Path(__file__).resolve().parents[1] / 'apps' / 'bikecraft-egui'


def late_data(dist, content=b'{"schema_version": 1}'):
    """What the check needs beside the startup module: the snippet, the data it names, its copy."""
    name = 'parts/drive_config_v1.0123456789ab.json'
    (dist / 'snippets/demo').mkdir(parents=True, exist_ok=True)
    (dist / 'snippets/demo/inline0.js').write_text(f"new URL('{name}', base)")
    (dist / 'parts').mkdir(exist_ok=True)
    data = dist / name
    data.write_bytes(content)
    subprocess.run(['brotli', '-f', '-k', str(data)], check=True)
    return data


@pytest.mark.parametrize('fault', ['no_parts', 'no_file', 'other_name', 'no_copy', 'stale_copy'])
def test_startup_budget_script_wants_the_data_the_snippet_names(tmp_path, fault):
    (tmp_path / 'bikecraft_bg.wasm.br').write_bytes(b'\0')
    data = late_data(tmp_path)
    check = [str(EGUI / 'tools' / 'check-startup-size.sh'), str(tmp_path)]
    assert subprocess.run(check, capture_output=True).returncode == 0
    copy = data.with_name(data.name + '.br')
    if fault == 'no_parts':
        shutil.rmtree(tmp_path / 'parts')
    elif fault == 'no_file':
        data.unlink()
    elif fault == 'other_name':
        for path in (data, copy):
            path.rename(path.with_name(path.name.replace('0123456789ab', 'ffffffffffff')))
    elif fault == 'no_copy':
        copy.unlink()
    else:
        data.write_bytes(b'{"schema_version": 1, "changed": true}')
    failed = subprocess.run(check, capture_output=True, text=True)
    assert failed.returncode == 1 and 'drivetrain data' in failed.stderr


def test_startup_budget_script_fails_above_4_30_mb(tmp_path):
    late_data(tmp_path)
    wasm = tmp_path / 'bikecraft_bg.wasm.br'
    check = [str(EGUI / 'tools' / 'check-startup-size.sh'), str(tmp_path)]
    budget = 4_300_000
    wasm.write_bytes(b'\0' * budget)
    assert subprocess.run(check, capture_output=True).returncode == 0
    wasm.write_bytes(b'\0' * (budget + 1))
    over = subprocess.run(check, capture_output=True, text=True)
    assert over.returncode == 1 and '1 over' in over.stderr
    wasm.unlink()
    assert subprocess.run(check, capture_output=True).returncode == 1


def test_web_build_refuses_to_run_without_wasm_opt_in_the_gate(tmp_path):
    env = {'PATH': '/usr/bin:/bin', 'BIKECRAFT_REQUIRE_WASM_OPT': '1', 'CARGO_TARGET_DIR': str(tmp_path)}
    result = subprocess.run(['sh', str(EGUI / 'build-web.sh')], env=env, capture_output=True, text=True, timeout=30)
    assert result.returncode == 1 and 'WARNING: wasm-opt' in result.stderr


def test_web_build_digest_refuses_a_failing_openssl(tmp_path):
    """The build stops unless the digest is 'sha256-' plus 44 base64 characters: an
    openssl failure must not write an empty digest into the snippet, which the browser
    would discard and fetch the data body unverified."""
    tool = EGUI / 'tools' / 'drive-data-digest.sh'
    assert 'drive-data-digest.sh' in (EGUI / 'build-web.sh').read_text(), 'build-web.sh must use the digest tool'
    data = tmp_path / 'drive_config_v1.json'
    data.write_bytes(b'{"schema_version": 1}')
    good = subprocess.run(['sh', str(tool), str(data)], capture_output=True, text=True)
    assert good.returncode == 0 and re.fullmatch(r'[A-Za-z0-9+/]{43}=', good.stdout), good
    # dgst fails while base64 still succeeds: silently (empty input) or after emitting
    # a full digest. A pipeline masks the failure (base64's exit wins); the helper's
    # separate checked commands must not.
    emitting = (
        'if [ "$1" = dgst ]; then\n'
        '  out=\n'
        '  while [ $# -gt 0 ]; do\n'
        '    if [ "$1" = -out ]; then shift; out=$1; fi\n'
        '    shift\n'
        '  done\n'
        '  if [ -n "$out" ]; then printf \'0123456789abcdef0123456789abcdef\' > "$out"\n'
        '  else printf \'0123456789abcdef0123456789abcdef\'\n'
        '  fi\n'
        '  exit 1\n'
        'fi\n'
    )
    for name, body in [('silent', 'if [ "$1" = dgst ]; then exit 1; fi\n'), ('emitting', emitting)]:
        stub = tmp_path / 'openssl'
        stub.write_text('#!/bin/sh\n' + body + 'exec /usr/bin/openssl "$@"\n')
        stub.chmod(0o755)
        env = {'PATH': f'{tmp_path}:/usr/bin:/bin'}
        bad = subprocess.run(['sh', str(tool), str(data)], env=env, capture_output=True, text=True)
        assert bad.returncode == 1 and 'digest' in bad.stderr, (name, bad)


def test_wasm_release_crate_metadata_keeps_features_but_drops_checkout(tmp_path):
    wrapper = EGUI.parents[1] / 'scripts/wasm-release-rustc.sh'
    for checkout, cargo_metadata in [('a', '84e99e0e'), ('a much longer checkout', 'b2dc17f0')]:
        root = tmp_path / checkout
        (root / 'scripts').mkdir(parents=True)
        local_wrapper = shutil.copy2(wrapper, root / 'scripts')
        env = {**os.environ, 'BIKECRAFT_RUSTC_WRAPPER': '', 'CARGO_PKG_VERSION': '0.3.0',
               'CARGO_MANIFEST_DIR': str(root / 'crates/bikecraft-core')}
        for feature in ('feature="wasm"', 'feature="native"'):
            args = subprocess.check_output(
                [local_wrapper, sys.executable, '-c', 'import json, sys; print(json.dumps(sys.argv[1:]))',
                 '-C', f'metadata={cargo_metadata}', '--cfg', feature],
                env=env, text=True,
            )
            assert json.loads(args) == ['-C', f'metadata=crates/bikecraft-core@0.3.0,{feature}', '--cfg', feature]


def test_retired_preview_worker_redirects_every_path_to_production():
    deploy = EGUI / 'deploy'
    config = json.loads(re.sub(r'^\s*//.*$', '', (deploy / 'wrangler.preview.jsonc').read_text(), flags=re.M))
    assert config['name'] == 'bikecraft-egui-preview'
    assert (deploy / config['assets']['directory']).resolve() == deploy / 'preview-redirect'
    rules = [line.split() for line in (deploy / 'preview-redirect' / '_redirects').read_text().splitlines()
             if line.strip() and not line.startswith('#')]
    assert rules == [['/*', 'https://bikecraft-online.jebysblog.workers.dev/', '301']]


def test_release_gate_runs_the_egui_workspace():
    gate = (EGUI.parents[1] / 'scripts' / 'verify-local.sh').read_text()
    for step in ('cd apps/bikecraft-egui', 'cargo test --workspace --locked', '--target wasm32-unknown-unknown -- -D warnings',
                 'scripts/release_online.py', '--no-deploy --expect-commit'):
        assert step in gate, step


def test_svg_pictures_in_the_app_are_only_the_comparison_photo():
    # The web build draws only PNG pictures inside an SVG: build-web.sh leaves resvg's
    # JPEG, GIF and WebP decoders out (tools/resvg-0.47-web-images.patch).
    repo = EGUI.parents[1]
    photo = EGUI / 'app/src/forms/confronta.rs'
    picture = re.compile(r'<(?:\w+:)?(?:image|feImage)\b(?!::)[^>\n]{0,14}')
    found = []
    for folder in (EGUI / 'app', EGUI / 'kit', repo / 'crates/bikecraft-presentation', repo / 'crates/bikecraft-core'):
        assert folder.is_dir(), folder
        for path in sorted(folder.rglob('*')):
            if path.suffix in {'.rs', '.svg', '.json', '.txt', '.html'} and path.is_file():
                text = path.read_text(encoding='utf-8')
                found += [(str(path.relative_to(repo)), tag) for tag in picture.findall(text)]
    assert found == [(str(photo.relative_to(repo)), '<image href="{href}"')] * 2, (
        'The web build draws only PNG pictures inside an SVG; a JPEG, GIF or WebP would be left blank without a '
        f'message. Convert the picture to PNG as the comparison photo does, then add it here. Found: {found}')
    # Both show the PNG that preview_png makes of any photo.
    kinds = set(re.findall(r'data:image/\w+', photo.read_text(encoding='utf-8')))
    assert kinds == {'data:image/png'}, f'The web build draws only PNG pictures inside an SVG. Found: {kinds}'


def test_parts_split_only_follows_private_calls(tmp_path):
    roots = tmp_path / 'parts.txt'
    graph = tmp_path / 'calls.dot'
    roots.write_text('picker\ndiagram\n')
    names = ['private', 'helper', 'shared', 'indirect', 'exported', 'startup']
    nodes = ''.join(f'  "{name}" [style="filled", fillcolor="white"];\n' for name in names)
    calls = """  "picker" -> "private"; // call
  "diagram" -> "private"; // call
  "private" -> "helper"; // call
  "private" -> "shared"; // call
  "startup" -> "shared"; // call
  "picker" -> "indirect"; // call
  "picker" -> "exported"; // call
  "indirect" [style="filled, rounded"];
  "exported" [style="filled", fillcolor="gray"];
"""
    command = ['awk', '-f', EGUI / 'tools' / 'parts-helpers.awk', roots, graph]
    graph.write_text(nodes + calls)
    assert subprocess.check_output(command, text=True).splitlines() == ['picker', 'diagram', 'private', 'helper']
    graph.write_text(nodes + calls.replace('filled, rounded', 'unknown'))
    assert subprocess.run(command, capture_output=True).returncode != 0


def test_packaged_cli_mcp(tmp_path):
    """Use the DMG mount, extracted Linux root, or Windows install folder."""
    package = os.environ.get('BIKECRAFT_PACKAGE_ROOT')
    if not package:
        pytest.skip('Set BIKECRAFT_PACKAGE_ROOT to the mounted or extracted package root')

    root = Path(package).resolve()
    studio_to_cli = {
        'BikeCraft.app/Contents/MacOS/BikeCraft': 'bikecraft-cli',
        'usr/bin/bikecraft': 'bikecraft-cli',
        'BikeCraft.exe': 'bikecraft-cli.exe',
    }
    studios = [root / path for path in studio_to_cli if (root / path).is_file()]
    assert len(studios) == 1, f'Expected one Studio executable in {root}'
    studio, = studios
    cli = studio.with_name(studio_to_cli[studio.relative_to(root).as_posix()])
    assert cli.is_file(), f'Missing packaged CLI at {cli}'

    command = [str(cli)]
    env = {**os.environ, 'BIKECRAFT_PARTS_DIR': str(tmp_path / 'parts')}
    if cli.suffix == '.exe' and os.name != 'nt':
        wine = shutil.which('wine')
        assert wine, 'Run on Windows or install Wine to verify the Windows package'
        command.insert(0, wine)
    else:
        assert os.access(cli, os.X_OK)
        env['PATH'] = str(tmp_path)

    options = dict(cwd=tmp_path, env=env, text=True, capture_output=True, check=True, timeout=30)
    version = subprocess.run([*command, '--version'], **options).stdout.strip()
    plist = studio.parents[1] / 'Info.plist'
    expected = os.environ.get('BIKECRAFT_PACKAGE_VERSION')
    if plist.is_file():
        expected = plistlib.loads(plist.read_bytes())['CFBundleShortVersionString']
    if not expected:
        expected = re.search(r'^version = "([^"]+)"', (EGUI / 'Cargo.toml').read_text(), re.M)[1]
    assert version == f'bikecraft-cli {expected}', version

    guide = subprocess.run([*command, 'skill', 'bikecraft-mcp'], **options).stdout
    assert guide.startswith('# Driving BikeCraft over MCP\n')

    protocol = '2025-11-25'
    requests = [
        {'id': 1, 'method': 'initialize', 'params': {
            'protocolVersion': protocol, 'capabilities': {},
            'clientInfo': {'name': 'package-check', 'version': '1'},
        }},
        {'method': 'notifications/initialized'},
        {'id': 2, 'method': 'tools/list'},
        {'id': 3, 'method': 'tools/call', 'params': {
            'name': 'frame_solve', 'arguments': {'spec': {'reach': 402}},
        }},
    ]
    wire = ''.join(json.dumps({'jsonrpc': '2.0', **request}) + '\n' for request in requests)
    result = subprocess.run([*command, 'mcp'], input=wire, **options)
    initialized, listing, solved = map(json.loads, result.stdout.splitlines())
    assert initialized['id'] == 1
    assert initialized['result']['protocolVersion'] == protocol
    assert 'bikecraft-cli skill bikecraft-mcp' in initialized['result']['instructions']
    assert initialized['result']['serverInfo']['version'] == version.split()[1]
    assert listing['id'] == 2
    tools = {tool['name'] for tool in listing['result']['tools']}
    assert len(tools) >= 90
    assert {'frame_solve', 'parts_list'} <= tools
    assert solved['id'] == 3
    assert not solved['result']['isError'], solved
    frame = json.loads(solved['result']['content'][0]['text'])
    assert frame['points']['head_top'][0] == 402
