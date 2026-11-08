import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft.brake_evidence import shorty_boss_spacing
from bikecraft.server import brake_boss_spacing_check


@pytest.mark.parametrize('spacing,uncertainty,evidence,status', [
    (None,None,None,'unknown'), (80,None,'measured','unknown'),
    (80,.5,None,'unknown'), (79,0,'measured','within'), (82,0,'measured','within'),
    (79.1,.1,'measured','within'), (80,.5,'measured','within'),
    (78,.5,'measured','outside'), (83,.5,'measured','outside'),
    (79,.1,'measured','unknown'), (82,.1,'measured','unknown'),
])
def test_interval_classification(spacing, uncertainty, evidence, status):
    result = shorty_boss_spacing(spacing, uncertainty, evidence)
    assert result['status'] == status
    assert result['published_range_mm'] == [79,82]
    assert result['source']['document'] == 'GEN.0000000007996'
    assert result['source']['revision'] == 'C' and result['source']['page'] == 137
    assert 'not verification' in result['scope']
    assert brake_boss_spacing_check(spacing, uncertainty, evidence) == result


@pytest.mark.parametrize('args', [(-1,0,'x'), (float('nan'),0,'x'), (10**400,0,'x'), (True,0,'x'),
                                  (80,float('inf'),'x'), (None,1,'x'), (80,80,'x'),
                                  (80,0,''), (80,0,'x'*501)])
def test_rejects_invalid_measurements(args):
    with pytest.raises(ValueError): shorty_boss_spacing(*args)


def test_cli_matches_direct_check_without_modifying_project(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    command = [sys.executable, '-m', 'bikecraft.cli', 'brake-boss-check', '--spacing-mm', '80',
               '--uncertainty-mm', '.5', '--evidence', 'bench measurement']
    process = subprocess.run(command, env=env, capture_output=True, text=True, cwd=Path.cwd())
    assert process.returncode == 0, process.stderr
    assert json.loads(process.stdout) == shorty_boss_spacing(80, .5, 'bench measurement')
    missing = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'brake-boss-check'],
                             env=env, capture_output=True, text=True)
    assert json.loads(missing.stdout)['status'] == 'unknown'
