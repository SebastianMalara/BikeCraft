"""Exercise release-gate ordering and marker safety without running the suites."""
import os
from pathlib import Path
import shutil
import subprocess

import pytest

SCRIPT = Path(__file__).resolve().parents[1] / 'scripts/verify-local.sh'


@pytest.mark.parametrize('browser_first', [False, True])
@pytest.mark.parametrize('with_leptos', [False, True])
def test_full_gate_and_failures(tmp_path, browser_first, with_leptos):
    option = (['--browser-first'] if browser_first else []) + (['--with-leptos'] if with_leptos else [])
    repo = tmp_path / 'repo'
    (repo / 'scripts').mkdir(parents=True)
    shutil.copy(SCRIPT, repo / 'scripts/verify-local.sh')
    commands = tmp_path / 'bin'
    commands.mkdir()
    fake = commands / 'fake'
    fake.write_text('''#!/usr/bin/env bash
set -eu
name=${0##*/}
case "$name" in
 git) case "$1" in status) exit 0;; rev-parse) if [[ -e "$CHANGE" ]]; then echo changed; else echo abc123; fi;; esac ;;
 rustc) echo 'rustc 1.93.0';;
 cargo|curl) exit 0;;
 py311|py312)
   if [[ "$1" == -c ]]; then [[ "$name" == py311 ]] && echo 3.11 || echo 3.12
   elif [[ "$1" == --version ]]; then echo "$name"
   elif [[ "$1" == pilot/leptos/serve.py ]]; then
     [[ "${FAIL:-}" != "$1" ]] || exit 1
     echo 'BikeCraft Leptos ready'
     while :; do sleep 1; done
   elif [[ "${4:-}" == studio ]]; then
     echo "BikeCraft Studio ready at $BIKECRAFT_STUDIO_URL"
     while :; do sleep 1; done
   elif [[ "$1" == pilot/leptos/build.py ]]; then [[ "${FAIL:-}" != "$1" ]] || exit 1
   elif [[ "$1" == scripts/studio_*_smoke.py ]]; then echo "$1" >> "$TRACE"
   elif [[ "${2:-}" == pytest ]]; then echo "$name" >> "$TRACE"
   fi;;
 node)
   if [[ "$1" == --version ]]; then echo v22
   elif [[ "$1" == -p ]]; then [[ "$2" == *playwright* ]] && echo 1.62.1 || echo 22
   else
     echo "$1" >> "$TRACE"
     [[ "${FAIL:-}" == "$1" ]] && exit 1
     [[ "${MUTATE:-}" == "$1" ]] && touch "$CHANGE"
     :
   fi;;
esac
''')
    fake.chmod(0o755)
    for name in ('git', 'rustc', 'cargo', 'curl', 'py311', 'py312', 'node'):
        (commands / name).symlink_to(fake)
    # The egui workspace's web build and startup budget (#253), recorded apart.
    egui = repo / 'apps/bikecraft-egui'
    (egui / 'tools').mkdir(parents=True)
    for script in ('build-web.sh', 'tools/check-startup-size.sh'):
        (egui / script).write_text(f'#!/usr/bin/env bash\necho {script} >> "$TRACE.egui"\n'
                                   f'[[ "${{FAIL:-}}" != {script} ]]\n')
        (egui / script).chmod(0o755)
    env = {**os.environ, 'PATH': f'{commands}:{os.environ["PATH"]}',
           'BIKECRAFT_PY311': str(commands/'py311'), 'BIKECRAFT_PY312': str(commands/'py312'),
           'BIKECRAFT_SOLIDCRAFT_CLI': str(fake),
           'BIKECRAFT_NODE': str(commands/'node'), 'TRACE': str(tmp_path/'trace'),
           'CHANGE': str(tmp_path/'change')}
    def run(extra=None):
        (tmp_path/'trace').unlink(missing_ok=True)
        return subprocess.run(['bash', str(repo/'scripts/verify-local.sh'), *option], cwd=repo,
                              env={**env, **(extra or {})}, capture_output=True, text=True, timeout=15)
    result = run()
    assert result.returncode == 0, result.stdout + result.stderr
    logs = sorted((repo/'build/local-verification').iterdir())
    assert len(logs) == 1 and (logs[0]/'PASSED').read_text().strip() == 'abc123'
    assert f'with_leptos={int(with_leptos)}' in (logs[0]/'environment.txt').read_text()
    trace = (tmp_path/'trace').read_text().splitlines()
    python_steps = ['py311', 'py312']
    browser_steps = [
        'scripts/studio_ux_smoke.cjs',
        'scripts/studio_direct_edit_smoke.cjs',
        'scripts/studio_drawing_display_smoke.cjs',
        'scripts/studio_component_edit_smoke.cjs',
        'scripts/studio_solidcraft_web_smoke.cjs',
        'scripts/studio_drivetrain_grid_smoke.cjs',
        'scripts/studio_mounted_panels_smoke.cjs',
        'scripts/studio_tandem_front_frame_smoke.cjs',
        'scripts/studio_freecad_smoke.cjs',
        'scripts/studio_rear_review_smoke.cjs',
        'scripts/studio_suspension_library_smoke.cjs',
        'scripts/studio_frame_bag_library_smoke.cjs',
        'scripts/studio_dropout_library_smoke.cjs',
        'scripts/studio_bridge_library_smoke.cjs',
        'scripts/studio_sleeve_library_smoke.cjs',
        'scripts/studio_bb_shell_library_smoke.cjs',
        'scripts/studio_bottle_library_smoke.cjs',
        'scripts/studio_cage_library_smoke.cjs',
        'scripts/studio_boss_library_smoke.cjs',
        'scripts/studio_caliper_library_smoke.cjs',
        'scripts/studio_crank_library_smoke.cjs',
        'scripts/studio_chainring_library_smoke.cjs',
        'scripts/studio_bag_pdf_smoke.cjs',
        'scripts/studio_cable_guide_library_smoke.cjs',
        'scripts/studio_cable_port_library_smoke.cjs',
        'scripts/studio_cable_stop_library_smoke.cjs',
        'scripts/studio_rack_load_library_smoke.cjs',
        'scripts/studio_vendor_reference_smoke.cjs',
        'scripts/studio_detached_drawing_smoke.cjs',
        'scripts/studio_worker_recovery.cjs',
        'scripts/guarded_transaction_smoke.cjs',
        'scripts/studio_encrypted_share.cjs',
        'scripts/studio_archive_share_smoke.cjs',
        'scripts/studio_shared_archive_smoke.py',
        'scripts/studio_public_archive_smoke.py',
        'scripts/studio_public_manage_smoke.py',
        'scripts/wasm_parity.cjs',
    ]
    if with_leptos:
        browser_steps += [
            'pilot/leptos/host-experiment/accessibility.cjs',
            'pilot/leptos/host-experiment/studio-locales.cjs',
            'pilot/leptos/host-experiment/studio-browser.cjs',
            'pilot/leptos/host-experiment/both-sleeves.cjs',
            'pilot/leptos/host-experiment/studio-fallback.cjs',
        ]
    assert trace == (browser_steps + python_steps if browser_first else python_steps + browser_steps)
    assert (tmp_path/'trace.egui').read_text().splitlines() == ['build-web.sh', 'tools/check-startup-size.sh']
    shutil.rmtree(repo/'build')
    result = run({'FAIL': 'tools/check-startup-size.sh'})
    assert result.returncode != 0
    assert not list((repo/'build').rglob('PASSED'))
    shutil.rmtree(repo/'build')
    result = run({'FAIL': 'scripts/studio_worker_recovery.cjs'})
    assert result.returncode != 0
    assert not list((repo/'build').rglob('PASSED'))
    shutil.rmtree(repo/'build')
    result = run({'MUTATE': 'scripts/wasm_parity.cjs'})
    assert result.returncode != 0
    assert not list((repo/'build').rglob('PASSED'))

    if with_leptos:
        shutil.rmtree(repo/'build')
        result = run({'FAIL': 'pilot/leptos/build.py'})
        assert result.returncode != 0
        assert not list((repo/'build').rglob('PASSED'))
        shutil.rmtree(repo/'build')
        result = run({'FAIL': 'pilot/leptos/host-experiment/accessibility.cjs'})
        assert result.returncode != 0
        assert not list((repo/'build').rglob('PASSED'))
        shutil.rmtree(repo/'build')
        result = run({'FAIL': 'pilot/leptos/serve.py'})
        assert result.returncode != 0
        assert not list((repo/'build').rglob('PASSED'))


def test_unknown_gate_option_fails_before_environment_checks(tmp_path):
    result = subprocess.run(['bash', str(SCRIPT), '--with-leptos', '--unknown'],
                            cwd=tmp_path, capture_output=True, text=True)
    assert result.returncode == 2
    assert 'Usage:' in result.stderr
