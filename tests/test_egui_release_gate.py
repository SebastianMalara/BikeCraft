"""The egui app's release gate (#253): startup budget script and wasm-opt guard."""
import json
import os
from pathlib import Path
import re
import subprocess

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
