"""The local release gate only records success for a verified clean commit."""
import os
from pathlib import Path
import shutil
import subprocess

import pytest

SCRIPT = Path(__file__).resolve().parents[1] / 'scripts/verify-local.sh'


@pytest.mark.parametrize('failed_stage', [None, 'clippy', 'test', 'online', 'dirty'])
def test_local_gate_only_records_success_after_all_stages(tmp_path, failed_stage):
    (tmp_path / 'scripts').mkdir()
    shutil.copy(SCRIPT, tmp_path / 'scripts')
    commands = tmp_path / 'commands'
    commands.mkdir()
    log = tmp_path / 'calls'
    for name in ('git', 'cargo', 'python'):
        tool = commands / name
        tool.write_text("""#!/bin/sh
name=${0##*/}
case "$name $1" in
  'git status')
    if [ "$FAILED_STAGE" = dirty ] && grep -q '^python ' "$CALL_LOG"; then
      echo ' M changed'
    fi
    ;;
  'git rev-parse') echo abc123 ;;
  *)
    printf '%s %s\n' "$name" "$*" >> "$CALL_LOG"
    case " $* " in
      *" ${FAILED_STAGE:-none} "*) exit 12 ;;
    esac
    if [ "$name" = python ] && [ "$FAILED_STAGE" = online ]; then exit 13; fi
    ;;
esac
""")
        tool.chmod(0o755)
    (tmp_path / 'apps/bikecraft-egui').mkdir(parents=True)
    env = {**os.environ, 'PATH': f'{commands}:{os.environ["PATH"]}',
           'BIKECRAFT_PYTHON': str(commands / 'python'), 'FAILED_STAGE': failed_stage or '',
           'CALL_LOG': str(log)}
    result = subprocess.run(['bash', 'scripts/verify-local.sh'], cwd=tmp_path, env=env,
                            capture_output=True, text=True, timeout=30)
    markers = list(tmp_path.glob('build/local-verification/*/PASSED'))
    calls = log.read_text().splitlines()
    if failed_stage is None:
        assert result.returncode == 0, result.stderr + result.stdout
        assert markers[0].read_text() == 'abc123\n'
        assert calls[-1] == 'python scripts/release_online.py --no-deploy --expect-commit abc123'
    else:
        assert result.returncode != 0
        assert not markers
        assert any(call.startswith('python ') for call in calls) == (failed_stage in {'dirty', 'online'})
