"""Independent, deliberately narrow state-machine witness for X/A backplots.

This is a test oracle, not an RS274 interpreter or machine safety check.
"""
from decimal import Decimal, InvalidOperation
import re


class ProgramError(ValueError):
    pass


WORD = re.compile(r'([A-Z])([+-]?(?:\d+(?:\.\d*)?|\.\d+))')
REQUIRED_SETUP = {'G21', 'G90', 'G54', 'G40', 'G49', 'G80', 'G61', 'G94'}


def decode(program):
    """Decode explicitly programmed absolute X/A moves and inverse-time F."""
    phase, setup, paused = 'setup', set(), False
    position = None
    moves = []
    for raw in program.splitlines():
        # The supported subset has standalone parenthesized comments only.
        line = raw.strip().upper()
        if not line or (line.startswith('(') and line.endswith(')') and line.count('(') == line.count(')') == 1):
            continue
        pos, words = 0, []
        while pos < len(line):
            if line[pos].isspace():
                pos += 1
                continue
            match = WORD.match(line, pos)
            if not match:
                raise ProgramError('unrecognized text')
            letter, number = match.groups()
            try:
                value = Decimal(number)
            except InvalidOperation as exc:
                raise ProgramError('invalid number') from exc
            words.append((letter, value))
            pos = match.end()
        codes = [(k, v) for k, v in words if k in ('G', 'M')]
        params = [(k, v) for k, v in words if k not in ('G', 'M')]
        if len({k for k, _ in params}) != len(params) or any(k not in 'XAF' for k, _ in params):
            raise ProgramError('unsupported or duplicate address')
        p = dict(params)
        if phase == 'setup' and not paused and not params and all(k == 'G' for k, _ in codes):
            new = {f'G{int(v)}' for _, v in codes if v == int(v)}
            if len(new) != len(codes) or not new <= REQUIRED_SETUP or setup & new:
                raise ProgramError('invalid setup')
            setup.update(new)
        elif codes == [('M', Decimal(0))] and not params and phase == 'setup' and setup == REQUIRED_SETUP and not paused:
            paused = True
        elif codes == [('G', Decimal(0))] and phase == 'setup' and paused and set(p) == {'X', 'A'}:
            position = (p['X'], p['A'])
            phase = 'positioned'
        elif codes == [('G', Decimal(93))] and not params and phase == 'positioned':
            phase = 'cutting'
        elif codes == [('G', Decimal(1))] and phase == 'cutting' and set(p) == {'X', 'A', 'F'} and p['F'] > 0:
            target = (p['X'], p['A'])
            moves.append((position, target, p['F']))
            position = target
        elif codes == [('G', Decimal(94))] and not params and phase == 'cutting' and moves:
            phase = 'cut_done'
        elif codes == [('M', Decimal(2))] and not params and phase == 'cut_done':
            phase = 'ended'
        else:
            raise ProgramError('unsupported or out-of-sequence block')
    if phase != 'ended':
        raise ProgramError('incomplete program')
    return moves
