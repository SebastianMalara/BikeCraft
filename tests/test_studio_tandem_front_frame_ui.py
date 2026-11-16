"""Studio shows the tandem front frame inside the existing disclosure (no browser)."""
import json
from pathlib import Path
import shutil
import subprocess

import pytest

from bikecraft import native_runtime

pytestmark = pytest.mark.skipif(shutil.which('node') is None, reason='Node is optional')


def test_front_frame_disclosure_renders_members_and_limits(tmp_path):
    def graph(path, edit=lambda d: d):
        document = edit(json.loads(Path(path).read_text()))
        return native_runtime.run('project.tandem', {'document': document, 'configuration': {}})['frame_connectivity']
    data = {'step': graph('examples/step-through-study.json'),
            'diamond': graph('tests/fixtures/core_contract/v1/road.json')}
    from bikecraft.project_wizard import wizard_action
    for topology in ('mixte', 'branched'):
        document = wizard_action('confirm', {'wizard_version': 2, 'step': 'review',
            'answers': {'use': 'tandem', 'topology': topology}})['document']
        data[topology] = native_runtime.run('project.tandem',
            {'document': document, 'configuration': {}})['frame_connectivity']
    file = tmp_path / 'graphs.json'
    file.write_text(json.dumps(data))
    run = subprocess.run(['node', 'scripts/test_tandem_front_frame_ui.cjs', str(file)],
                         capture_output=True, text=True)
    assert run.returncode == 0, run.stderr + run.stdout
    assert 'tandem front frame UI ok' in run.stdout
