"""A wrap refused only for its captions keeps its numbers for Python callers."""
import json
import os
from pathlib import Path
import sys

import pytest

from bikecraft import cli, native_runtime
from bikecraft.server import frame_miter

pytestmark = pytest.mark.skipif(os.environ.get('BIKECRAFT_RUST_INTEGRATION') != '1',
                                reason='Set BIKECRAFT_RUST_INTEGRATION=1 after cargo build --release')
JOINT = 'extra:brace:start'


@pytest.fixture(scope='module')
def brace():
    """Two ports on one spot of a 20 mm brace, with names wider than its wrap."""
    study = json.loads((Path(__file__).parents[1] / 'examples/custom-joint-frame-study.json').read_text())
    guides = [{'id': c * 32, 'kind': 'port', 'tube': 'brace', 'length_mm': 6, 'width_mm': 4, 'channels': 1,
               'stand_off_mm': 0, 'placement': {'reference': 'start', 'offset_mm': 60, 'around': 'angle',
                                                'angle_deg': 90}} for c in 'ab']
    return native_runtime.run('assembly.cables', {'document': study,
                                                  'changes': {'guides': guides, 'routes': []}})['document']


def test_the_mcp_tool_keeps_the_numbers(brace):
    for output in ('summary', 'profile'):
        result = frame_miter(brace, JOINT, output=output)
        assert not result['template_available']
        assert result['template_unavailable']['subcode'] == 'caption_room'
        assert result['outer_depth_range_mm']
    assert len(frame_miter(brace, JOINT, output='profile')['samples']) > 100
    for output in ('svg', 'pdf', 'dxf'):
        with pytest.raises(native_runtime.NativeCoreError) as refused:
            frame_miter(brace, JOINT, output=output)
        assert refused.value.errors[0]['subcode'] == 'caption_room'


def test_the_command_line_keeps_the_numbers(brace, tmp_path, monkeypatch, capsys):
    path = tmp_path / 'brace.json'
    path.write_text(json.dumps(brace))
    monkeypatch.setattr(sys, 'argv', ['bikecraft', 'miter', str(path), JOINT])
    cli.main()
    result = json.loads(capsys.readouterr().out)
    assert result['samples'] and result['template_unavailable']['subcode'] == 'caption_room'
    monkeypatch.setattr(sys, 'argv', ['bikecraft', 'miter', str(path), JOINT, '--svg'])
    with pytest.raises(SystemExit):
        cli.main()
    assert '"subcode": "caption_room"' in capsys.readouterr().err
