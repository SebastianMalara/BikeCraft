import math
import pytest
from pydantic import ValidationError
from bikecraft.geometry import solve, norm, sub
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import compile_frame


def test_frame_coordinate_invariants_and_ground_pitch():
    s=FrameSpec(); g=solve(s); p=g['points']
    assert p['head_top']==[s.reach,0,s.stack]
    assert norm(sub(p['head_top'],p['head_bottom']))==pytest.approx(s.head_length)
    assert norm(p['rear_axle'])==pytest.approx(s.chainstay)
    assert norm(sub(p['fork_crown'],p['front_axle']))==pytest.approx(s.fork_length)
    theta=math.radians(g['ground_pitch_deg']); dx,_,dz=sub(p['front_axle'],p['rear_axle'])
    assert dx*math.sin(theta)+dz*math.cos(theta)==pytest.approx((s.front_bsd-s.rear_bsd)/2+s.front_tire_height-s.rear_tire_height)


def test_reach_change_rebuilds_joints_but_never_stretches_stock():
    a=solve(FrameSpec()); b=solve(FrameSpec(reach=402))
    assert b['points']['head_bottom'][0]-a['points']['head_bottom'][0]==pytest.approx(20)
    assert b['points']['rear_axle']==a['points']['rear_axle']
    short, long = (g['tubes']['top_tube'] for g in (a, b))
    assert long['length'] > short['length']
    assert long['stock'] == short['stock']
    # The 40 mm seat-joint inset moves the cut across the end of the last
    # butt transition. Columbus ZONL12670 has that station at 550 mm,
    # or 535 mm after the 15 mm start trim. Shared stations do not move.
    assert short['length'] < 535 < long['length']
    assert long['profile'][1:-1] == [*short['profile'][1:-1], (535.0, 0.7)]
    assert short['profile'][-1][1] == pytest.approx(0.5 + 0.2 * (short['length'] - 495) / 40)
    assert long['profile'][-1][1] == 0.7


def test_unknown_and_too_short_stock_refused():
    with pytest.raises(ValueError): solve(FrameSpec(top_tube={'code':'invented'}))
    with pytest.raises(ValueError): solve(FrameSpec(reach=650))


@pytest.mark.parametrize('change',[{'head_od':40},{'head_length':50},{'seat_bend_height':290,'seat_length':400},{'stack':float('nan')},{'arbitrary_command':'rm'}])
def test_invalid_specs_refused(change):
    with pytest.raises(ValidationError): FrameSpec(**change)


def test_collinear_seat_skips_fillet():
    plan=compile_frame(FrameSpec(seat_bend_offset=0))
    assert not any(c['command']=='sketch.fillet' for c in plan['commands'])
