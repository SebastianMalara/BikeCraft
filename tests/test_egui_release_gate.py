"""The egui app's release gate (#253): startup budget script and wasm-opt guard."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

EGUI = Path(__file__).resolve().parents[1] / 'apps' / 'bikecraft-egui'


def test_startup_budget_script_fails_above_4_30_mb(tmp_path):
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
