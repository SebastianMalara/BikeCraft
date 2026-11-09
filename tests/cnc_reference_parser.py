"""Independent, deliberately narrow state-machine witness for X/A backplots.

This is a test oracle, not an RS274 interpreter or machine safety check.
"""
from decimal import Decimal, InvalidOperation
import re


class ProgramError(ValueError):
    pass


WORD = re.compile(r'([A-Z])([+-]?(?:\d+(?:\.\d*)?|\.\d+))')
REQUIRED_SETUP = {'G21', 'G90', 'G54', 'G40', 'G49', 'G80', 'G61', 'G94'}


def blocks(program, addresses):
    """Lex the program without delegating to the postprocessor."""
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
        if len({k for k, _ in params}) != len(params) or any(k not in addresses for k, _ in params):
            raise ProgramError('unsupported or duplicate address')
        yield codes, dict(params)


def add_setup(codes, setup):
    new = {f'G{int(value)}' for _, value in codes if value == int(value)}
    if len(new) != len(codes) or not new <= REQUIRED_SETUP or setup & new:
        raise ProgramError('invalid setup')
    setup.update(new)


def decode(program):
    """Decode explicitly programmed absolute X/A moves and inverse-time F."""
    phase, setup, paused = 'setup', set(), False
    position = None
    moves = []
    for codes, p in blocks(program, 'XAF'):
        if phase == 'setup' and not paused and not p and all(k == 'G' for k, _ in codes):
            add_setup(codes, setup)
        elif codes == [('M', Decimal(0))] and not p and phase == 'setup' and setup == REQUIRED_SETUP and not paused:
            paused = True
        elif codes == [('G', Decimal(0))] and phase == 'setup' and paused and set(p) == {'X', 'A'}:
            position = (p['X'], p['A'])
            phase = 'positioned'
        elif codes == [('G', Decimal(93))] and not p and phase == 'positioned':
            phase = 'cutting'
        elif codes == [('G', Decimal(1))] and phase == 'cutting' and set(p) == {'X', 'A', 'F'} and p['F'] > 0:
            target = (p['X'], p['A'])
            moves.append((position, target, p['F']))
            position = target
        elif codes == [('G', Decimal(94))] and not p and phase == 'cutting' and moves:
            phase = 'cut_done'
        elif codes == [('M', Decimal(2))] and not p and phase == 'cut_done':
            phase = 'ended'
        else:
            raise ProgramError('unsupported or out-of-sequence block')
    if phase != 'ended':
        raise ProgramError('incomplete program')
    return moves


def decode_drill(program, *, retract_z, surface_z):
    """Decode indexed X/A plus a Z plunge/retract under the declared G94 setup."""
    if retract_z <= surface_z:
        raise ProgramError('retract must be above the declared surface')
    phase, setup = 'setup', set()
    holes = []
    for codes, params in blocks(program, 'XAZF'):
        if phase == 'setup' and not params and all(letter == 'G' for letter, _ in codes):
            add_setup(codes, setup)
        elif phase == 'setup' and codes == [('M', 0)] and not params and setup == REQUIRED_SETUP:
            phase = 'await_retract'
        elif phase in ('await_retract', 'plunged') and codes == [('G', 0)] and params == {'Z': retract_z}:
            phase = 'retracted'
        elif phase == 'retracted' and codes == [('G', 0)] and set(params) == {'X', 'A'}:
            index = params['X'], params['A']
            phase = 'indexed'
        elif (phase == 'indexed' and codes == [('G', 1)] and set(params) == {'Z', 'F'}
              and params['Z'] < surface_z and params['F'] > 0):
            holes.append((*index, params['Z'], params['F']))
            phase = 'plunged'
        elif phase == 'retracted' and codes == [('M', 2)] and not params and holes:
            phase = 'ended'
        else:
            raise ProgramError('unsupported or out-of-sequence drilling block')
    if phase != 'ended':
        raise ProgramError('incomplete drilling program')
    return holes


def check_canonical_limits(program, trace, *, x_range, a_range, x_feed_max, a_feed_max):
    """Check an RS274 X/A trace; report rotational-rate print uncertainty.

    LinuxCNC's canonical trace reports X and A at four decimals and, for
    nonzero X displacement in these inverse-time programs, reports linear
    feed as |delta X| * F. This is an interpreter witness, not a rapid-rate,
    acceleration, physical travel or machine-safety check.
    """
    moves = decode(program)
    entries = re.findall(r'SET_FEED_RATE\(([-0-9.]+)\)|STRAIGHT_(TRAVERSE|FEED)\(([^)]+)\)', trace)
    locations, feed = [], None
    for rate, motion, payload in entries:
        if rate:
            feed = Decimal(rate)
        elif motion:
            coordinates = payload.split(',')
            if len(coordinates) < 4:
                raise ProgramError('malformed canonical coordinates')
            try:
                location = tuple(Decimal(value.strip()) for value in coordinates[:4])
            except InvalidOperation as exc:
                raise ProgramError('malformed canonical coordinates') from exc
            locations.append((motion,location,feed))
            if motion == 'FEED':
                feed = None  # Each G93 block must generate an interpreted rate.
    if len(locations) != len(moves) + 1 or locations[0][0] != 'TRAVERSE':
        raise ProgramError('canonical motion sequence mismatch')
    tol = Decimal('0.00005')  # RS274 text rounds each printed coordinate and rate.
    if abs(locations[0][1][0]-moves[0][0][0])>tol or abs(locations[0][1][3]-moves[0][0][1])>tol:
        raise ProgramError('canonical initial destination mismatch')
    x_min,x_max = map(lambda n: Decimal(str(n)),x_range)
    a_min,a_max = map(lambda n: Decimal(str(n)),a_range)
    x_limit,a_limit = Decimal(str(x_feed_max)),Decimal(str(a_feed_max))
    ambiguous_a = 0
    ambiguous_x = 0
    ambiguous_position = 0
    for _,point,_ in locations:
        x,_,_,a = point
        if x + tol < x_min or x - tol > x_max or a + tol < a_min or a - tol > a_max:
            raise ProgramError('canonical coordinate outside declared range')
        ambiguous_position += (x - tol < x_min or x + tol > x_max or a - tol < a_min or a + tol > a_max)
    for index, ((start,target,f), (kind,point,rate)) in enumerate(zip(moves,locations[1:],strict=True)):
        if kind != 'FEED' or rate is None or rate < 0:
            raise ProgramError('missing interpreted feed')
        if abs(point[0]-target[0])>tol or abs(point[3]-target[1])>tol:
            raise ProgramError('canonical feed destination mismatch')
        exact_dx = abs(target[0]-start[0])
        if exact_dx == 0:
            raise ProgramError('zero X displacement needs a separate rotary-feed witness')
        if abs(rate - exact_dx*f) > tol:
            raise ProgramError('interpreted feed does not match inverse-time block')
        if rate - tol > x_limit:
            raise ProgramError('interpreted X feed exceeds declared limit')
        ambiguous_x += rate + tol > x_limit
        observed_delta = abs(point[3]-locations[index][1][3])
        lower = max(Decimal(0), observed_delta - 2*tol) * f
        upper = (observed_delta + 2*tol) * f
        if lower > a_limit:
            raise ProgramError('interpreted A feed exceeds declared limit')
        ambiguous_a += upper > a_limit
    return {'feed_moves':len(moves), 'position_rounding_ambiguous':ambiguous_position,
            'x_rate_rounding_ambiguous':ambiguous_x, 'a_rate_rounding_ambiguous':ambiguous_a}


def check_canonical_drill_limits(program, trace, *, x_range, a_range, z_range,
                                 retract_z, surface_z, feed_max):
    """Check explicitly commanded drill axes and interpreted G94 feed.

    Axes omitted by the first rapid retain an unknown physical starting
    position, even when the interpreter trace initializes them to zero.
    """
    retract, surface = Decimal(str(retract_z)), Decimal(str(surface_z))
    holes = decode_drill(program, retract_z=retract, surface_z=surface)
    statements = []
    for codes, params in blocks(program, 'XAZF'):
        if codes in ([('G', Decimal(0))], [('G', Decimal(1))]):
            statements.append((codes[0][1],params))
    entries = re.findall(r'SET_FEED_RATE\(([-0-9.]+)\)|STRAIGHT_(TRAVERSE|FEED)\(([^)]+)\)',trace)
    motions=[]; rate=None
    for value,kind,payload in entries:
        if value:
            rate=Decimal(value)
        elif kind:
            values=payload.split(',')
            if len(values)<4: raise ProgramError('malformed canonical coordinates')
            try: point=tuple(Decimal(value.strip()) for value in values[:4])
            except InvalidOperation as exc: raise ProgramError('malformed canonical coordinates') from exc
            motions.append((kind,point,rate))
            if kind=='FEED': rate=None
    if len(statements)!=len(motions): raise ProgramError('canonical drill motion count mismatch')
    tolerance=Decimal('0.00005')
    bounds={'X':tuple(map(lambda n:Decimal(str(n)),x_range)),
            'A':tuple(map(lambda n:Decimal(str(n)),a_range)),
            'Z':tuple(map(lambda n:Decimal(str(n)),z_range))}
    max_feed=Decimal(str(feed_max))
    for (code,params),(kind,point,rate) in zip(statements,motions,strict=True):
        if (kind=='TRAVERSE') != (code==0): raise ProgramError('canonical drill motion type mismatch')
        values={'X':point[0],'Z':point[2],'A':point[3]}
        for axis in ('X','A','Z'):
            if axis in params:
                if abs(values[axis]-params[axis])>tolerance: raise ProgramError('canonical drill destination mismatch')
                lo,hi=bounds[axis]
                if values[axis]+tolerance<lo or values[axis]-tolerance>hi:
                    raise ProgramError('canonical drill coordinate outside declared range')
        if ('X' in params or 'A' in params) and abs(point[2]-retract)>tolerance:
            raise ProgramError('canonical indexing without declared retract')
        if kind=='FEED':
            if rate is None or abs(rate-params['F'])>tolerance or rate-tolerance>max_feed:
                raise ProgramError('canonical drill feed invalid')
    return {'drill_holes':len(holes),'motions':len(motions)}
