"""The local release gate checks prerequisites and records verified commits."""
import os
from pathlib import Path
import shutil
import subprocess

import pytest

SCRIPT = Path(__file__).resolve().parents[1] / 'scripts/verify-local.sh'


@pytest.mark.parametrize('failed_stage', [None, 'wasm-bindgen', 'node', 'clippy', 'test', 'online', 'python311', 'python312', 'dirty'])
def test_local_gate_only_records_success_after_all_stages(tmp_path, failed_stage):
    (tmp_path / 'scripts').mkdir()
    shutil.copy(SCRIPT, tmp_path / 'scripts')
    commands = tmp_path / 'commands'
    commands.mkdir()
    log = tmp_path / 'calls'
    for name in ('git', 'cargo', 'python311', 'python312', 'wasm-bindgen', 'node', 'solidcraft-cli'):
        tool = commands / name
        tool.write_text(r"""#!/bin/sh
name=${0##*/}
case "$name $1" in
  'git status')
    if [ "$FAILED_STAGE" = dirty ] && grep -q '^python312 ' "$CALL_LOG"; then
      echo ' M changed'
    fi
    ;;
  'git rev-parse') echo abc123 ;;
  'wasm-bindgen --version')
    [ "$FAILED_STAGE" != wasm-bindgen ] || exit 1
    echo 'wasm-bindgen 0.2.130'
    ;;
  'node -e') [ "$FAILED_STAGE" != node ] ;;
  'python311 -c'|'python312 -c') ;;
  *)
    printf '%s %s\n' "$name" "$*" >> "$CALL_LOG"
    case " $* " in
      *" ${FAILED_STAGE:-none} "*) exit 12 ;;
    esac
    case "$name $1" in
      'python312 scripts/release_online.py') [ "$FAILED_STAGE" != online ] || exit 13 ;;
      'python311 -m'|'python312 -m') [ "$FAILED_STAGE" != "$name" ] || exit 14 ;;
    esac
    ;;
esac
""")
        tool.chmod(0o755)
    (tmp_path / 'apps/bikecraft-egui').mkdir(parents=True)
    env = {**os.environ, 'PATH': f'{commands}:{os.environ["PATH"]}',
           'BIKECRAFT_PY311': str(commands / 'python311'), 'BIKECRAFT_PY312': str(commands / 'python312'),
           'BIKECRAFT_SOLIDCRAFT_CLI': 'solidcraft-cli', 'CARGO_TARGET_DIR': str(tmp_path / 'target'),
           'FAILED_STAGE': failed_stage or '', 'CALL_LOG': str(log)}
    result = subprocess.run(['bash', 'scripts/verify-local.sh'], cwd=tmp_path, env=env,
                            capture_output=True, text=True, timeout=30)
    markers = list(tmp_path.glob('build/local-verification/*/PASSED'))
    calls = log.read_text().splitlines() if log.exists() else []
    if failed_stage is None:
        assert result.returncode == 0, result.stderr + result.stdout
        assert markers[0].read_text() == 'abc123\n'
        stages = [call.split()[:3] for call in calls if call.startswith('python')]
        assert stages == [
            ['python312', 'scripts/release_online.py', '--no-deploy'],
            ['python311', '-m', 'pytest'],
            ['python311', 'scripts/check_python_gate.py', str(markers[0].parent / 'python311.xml')],
            ['python312', '-m', 'pytest'],
            ['python312', 'scripts/check_python_gate.py', str(markers[0].parent / 'python312.xml')],
        ]
    else:
        assert result.returncode != 0
        assert not markers
        if failed_stage in {'wasm-bindgen', 'node'}:
            assert not calls
        if failed_stage == 'python311':
            assert not any(call.startswith('python312 -m') for call in calls)
