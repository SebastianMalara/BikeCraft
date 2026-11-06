import math
import random
import pytest
from pydantic import ValidationError
from bikecraft.models import FrameSpec
from bikecraft.interfaces import Datum, RigidTransform, PlacementRequest, frame_interfaces, place_component, matvec, dot, matmul, transpose


def datum(**kwargs):
    return Datum(name='fixture',origin_mm=(0,0,0),basis='proxy',**kwargs)


def test_datum_rejects_degenerate_and_nonfinite_axes():
    for axes in [dict(x_axis=(0,0,0)),dict(x_axis=(2,0,0)),dict(x_axis=(0,0,1)),dict(z_axis=(0,0,float('nan')))]:
        with pytest.raises(ValidationError):datum(**axes)
    with pytest.raises(ValidationError):Datum(name='unsubstantiated',origin_mm=(0,0,0),basis='measured')
    with pytest.raises(ValidationError):datum(source_ids=[' '])


def test_transform_rejects_reflection_scale_shear_and_nonfinite():
    for r in [((1,0,0),(0,1,0),(0,0,-1)),((2,0,0),(0,1,0),(0,0,1)),((1,1,0),(0,1,0),(0,0,1))]:
        with pytest.raises(ValidationError):RigidTransform(rotation=r)
    with pytest.raises(ValidationError):RigidTransform(translation_mm=(0,0,float('inf')))


@pytest.mark.parametrize('facing,normal',[('same',1),('opposed',-1)])
def test_nonzero_local_origin_rotated_target_roll_and_offset(facing,normal):
    source=Datum(name='source',origin_mm=(10,20,30),basis='proxy',x_axis=(0,1,0),z_axis=(1,0,0))
    target=Datum(name='target',origin_mm=(-4,8,11),basis='proxy',x_axis=(1,0,0),z_axis=(0,1,0))
    result=place_component(PlacementRequest(source=source,target=target,facing=facing,roll_deg=90,offset_mm=7))
    t=RigidTransform.model_validate(result['transform'])
    assert t.apply(source.origin_mm)==pytest.approx((-4,15,11))
    assert matvec(t.rotation,source.z_axis)==pytest.approx((0,normal,0),abs=1e-12)
    # Target Y=Z cross X=(0,0,-1): 90 degree roll sends source X here.
    assert matvec(t.rotation,source.x_axis)==pytest.approx((0,0,-1),abs=1e-12)
    assert result['compatibility']=='not_evaluated'
    assert result['origin_residual_mm']<1e-10


def test_inverse_composition_round_trip_many_points():
    rng=random.Random(42)
    t=RigidTransform(rotation=((0,-1,0),(1,0,0),(0,0,1)),translation_mm=(7,-12,51))
    u=RigidTransform(rotation=((1,0,0),(0,0,-1),(0,1,0)),translation_mm=(-2,4,9))
    for _ in range(50):
        p=tuple(rng.uniform(-1000,1000) for _ in range(3))
        assert t.inverse().apply(t.apply(p))==pytest.approx(p)
        assert t.compose(u).apply(p)==pytest.approx(t.apply(u.apply(p)))
        assert math.dist(t.apply(p),t.apply((0,0,0)))==pytest.approx(math.dist(p,(0,0,0)))


def test_frame_datums_use_actual_bent_seat_tangent_and_stable_names():
    bent=frame_interfaces(FrameSpec())
    straight=frame_interfaces(FrameSpec(seat_bend_offset=0))
    assert set(bent['datums'])=={'bb_axis','head_top','head_bottom','rear_axle','front_axle','seatpost_axis'}
    assert bent['datums']['front_axle']['z_axis'] == (0, 1, 0)
    assert bent['upper_seat_tangent_angle_deg'] != pytest.approx(74)
    assert straight['upper_seat_tangent_angle_deg']==pytest.approx(74)
    assert bent['datums']['seatpost_axis']['basis']=='proxy'
    for item in bent['datums'].values():
        d=Datum.model_validate(item)
        gram=matmul(d.rotation(),transpose(d.rotation()))
        for i in range(3):
            for j in range(3):assert gram[i][j]==pytest.approx(float(i==j),abs=1e-12)


def test_reach_variant_changes_head_datums_not_bb_or_rear():
    a=frame_interfaces(FrameSpec())['datums'];b=frame_interfaces(FrameSpec(reach=402))['datums']
    assert b['head_top']['origin_mm'][0]-a['head_top']['origin_mm'][0]==pytest.approx(20)
    assert a['bb_axis']==b['bb_axis'] and a['rear_axle']==b['rear_axle']
