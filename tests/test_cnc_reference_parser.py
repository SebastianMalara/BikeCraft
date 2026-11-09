"""Cross-check emitted X/A programs using a separate modal decoder."""
from decimal import Decimal
import json
from pathlib import Path
import subprocess
import sys

import pytest

from cnc_reference_parser import ProgramError, decode
from bikecraft import native_runtime

ROAD = Path('tests/fixtures/core_contract/v1/road.json')
MACHINE = Path('src/bikecraft/studio_assets/miter-cnc-example.json')


def test_actual_cli_output_decodes_with_independent_modal_state():
    machine = json.loads(MACHINE.read_text())
    document = json.loads(ROAD.read_text())
    for joint in ('top_head', 'down_bb'):
        report = native_runtime.run('frame.miter_cnc', {'document': document, 'joint': joint, 'machine': machine})
        program = subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'miter-cnc', str(ROAD),
                                           joint, '--machine', str(MACHINE), '--format', 'gcode'], text=True)
        moves = decode(program)
        assert len(moves) == len(report['points']) - 1
        assert tuple(map(float, moves[0][0])) == pytest.approx(
            (report['points'][0]['x_mm'], report['points'][0]['a_deg']), abs=1e-6)
        for (_, target, feed), point in zip(moves, report['points'][1:], strict=True):
            assert tuple(map(float, target)) == pytest.approx((point['x_mm'], point['a_deg']), abs=1e-6)
            assert feed > 0
        # In G93 each block takes 1/F minutes, independently sum decoded words.
        assert float(sum((Decimal(1)/feed for _, _, feed in moves), Decimal(0))) == pytest.approx(
            report['contour_feed_minutes'], abs=1e-10)
        assert float(moves[-1][1][1] - moves[0][0][1]) == pytest.approx(360 * machine['a_direction'], abs=1e-6)


VALID = '''(A reference program)
G21 G90 G54 G40 G49 G80 G61 G94
M0
G0 X2 A0
G93
G1 X3 A180 F5
G1 X2 A360 F4
G94
M2
'''


def test_decoder_witnesses_inverse_time_from_handwritten_program():
    moves = decode(VALID)
    assert moves == [((Decimal(2), Decimal(0)), (Decimal(3), Decimal(180)), Decimal(5)),
                     ((Decimal(3), Decimal(180)), (Decimal(2), Decimal(360)), Decimal(4))]
    assert sum(Decimal(1)/feed for _, _, feed in moves) == Decimal('.45')


@pytest.mark.parametrize('bad', [
    VALID.replace('G93\n', ''),
    VALID.replace('G93\n', 'G94\n'),
    VALID.replace('G1 X2 A360 F4', 'G0 X2 A360'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 A360'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 A360 F0'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 X3 A360 F4'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 A360 Z2 F4'),
    VALID.replace('G1 X2 A360 F4', 'G1 X2 A360 F4 ;hidden'),
    VALID.replace('G90', 'G91'),
    VALID.replace('M0\n', ''),
    VALID.replace('M2\n', 'M3\n'),
    VALID.replace('G94\nM2', 'M2'),
])
def test_decoder_rejects_mutated_programs(bad):
    with pytest.raises(ProgramError):
        decode(bad)


def test_both_cli_ends_and_mutated_real_output(tmp_path):
    document_path = ROAD.with_name('dropout_miters.json')
    machine = {**json.loads(MACHINE.read_text()), 'x_range_mm': [-30, 500]}
    profile = tmp_path / 'machine.json'
    profile.write_text(json.dumps(machine))
    common = [sys.executable, '-m', 'bikecraft.cli', 'miter-cnc', str(document_path), 'chain_left_bb',
              '--end-joint', 'chain_left_dropout', '--machine', str(profile)]
    for form in ('gcode', 'end-gcode'):
        text = subprocess.check_output([*common, '--format', form], text=True)
        moves = decode(text)
        assert len(moves) >= 4
        for corrupted in (text.replace('\nG93\n', '\nG94\n', 1),
                          text.replace('\nG1 X', '\nG0 X', 1),
                          text.replace('\nM0\n', '\n', 1)):
            assert corrupted != text
            with pytest.raises(ProgramError):
                decode(corrupted)
