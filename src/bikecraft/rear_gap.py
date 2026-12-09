"""Exact side-view wheel-to-frame envelope gap on a conservative rear branch.

The wheel is a circle. The seat tube outline uses straight offset edges,
concentric arc edges and only the two real flat end caps; the BB is a circle.
No lateral tire, stay, chainring or manufacturing clearance is implied.
"""
import math
from .geometry import rounded_path
from .tubing import _path

PROFILE='Seat tube profile must be circular and constant diameter'
RADIUS='Seat tube bend radius must exceed its radius'
BRANCH='Rear axle must remain behind the complete seat tube and BB'
INSIDE='Rear axle is inside modeled seat tube or BB'


def _sub(a,b): return [a[0]-b[0],a[1]-b[1]]
def _add(a,b): return [a[0]+b[0],a[1]+b[1]]
def _mul(a,k): return [a[0]*k,a[1]*k]
def _length(a): return math.hypot(*a)
def _unit(a):
    n=_length(a)
    if n<1e-12: raise ValueError(INSIDE)
    return _mul(a,1/n)
def _xz(p): return [p[0],p[2]]
def _cross(a,b): return a[0]*b[1]-a[1]*b[0]
def _dot(a,b): return a[0]*b[0]+a[1]*b[1]


def _on_arc(angle,start,sweep):
    tau=2*math.pi
    return ((angle-start)%tau <= sweep+1e-12 if sweep>=0 else (start-angle)%tau <= -sweep+1e-12)


def _arc_point(arc,angle): return [arc['center'][0]+arc['radius']*math.cos(angle),arc['center'][1]+arc['radius']*math.sin(angle)]
def _ends(arc): return _arc_point(arc,arc['start']),_arc_point(arc,arc['start']+arc['sweep'])


def _closest(shape,p):
    if shape['kind']=='line':
        a,b=shape['a'],shape['b'];v=_sub(b,a);length2=_dot(v,v)
        t=max(0.,min(1.,_dot(_sub(p,a),v)/length2)) if length2 else 0.
        q=_add(a,_mul(v,t));return _length(_sub(p,q)),q
    c=shape['center'];vector=_sub(p,c);angle=math.atan2(vector[1],vector[0]);a,b=_ends(shape)
    options=[a,b]
    if _length(vector)>1e-12 and _on_arc(angle,shape['start'],shape['sweep']): options.append(_arc_point(shape,angle))
    q=min(options,key=lambda q:_length(_sub(p,q)))
    return _length(_sub(p,q)),q


def _min_x(shape):
    if shape['kind']=='line': return min(shape['a'][0],shape['b'][0])
    a,b=_ends(shape);values=[a[0],b[0]]
    if _on_arc(math.pi,shape['start'],shape['sweep']): values.append(shape['center'][0]-shape['radius'])
    return min(values)


def _legacy_segments(spec):
    angle=math.radians(spec.seat_angle)
    start=[0.,0.,0.];corner=[-spec.seat_bend_height/math.tan(angle)+spec.seat_bend_offset,0.,spec.seat_bend_height]
    end=[-spec.seat_length*math.cos(angle),0.,spec.seat_length*math.sin(angle)]
    path=rounded_path([start,corner,end],80)
    if path['radius'] is None:
        return [{'kind':'line','start_mm':start,'end_mm':end}]
    a=_unit(_sub(_xz(corner),_xz(start)));b=_unit(_sub(_xz(end),_xz(corner)))
    turn=math.atan2(abs(_cross(a,b)),_dot(a,b));r=path['radius'];distance=r*math.tan(turn/2)
    entry=_sub(_xz(corner),_mul(a,distance));exit=_add(_xz(corner),_mul(b,distance))
    sign=1 if _cross(a,b)>0 else -1
    center=_add(entry,_mul([-a[1],a[0]],r*sign))
    to3=lambda p:[p[0],0.,p[1]]
    return [{'kind':'line','start_mm':start,'end_mm':to3(entry)},
            {'kind':'arc','start_mm':to3(entry),'end_mm':to3(exit),'center_mm':to3(center),'normal':[0.,-sign,0.],'radius_mm':r,'angle_rad':turn},
            {'kind':'line','start_mm':to3(exit),'end_mm':end}]


def _outline(spec):
    custom=spec.tube_overrides.get('seat_tube')
    if custom:
        angle=math.radians(spec.seat_angle);end=[-spec.seat_length*math.cos(angle),0.,spec.seat_length*math.sin(angle)]
        _,segments,length=_path([0.,0.,0.],end,custom.bends)
        custom=custom.effective(length)
        first=custom.stations[0]
        if first.kind!='round' or custom.mixed(): raise ValueError(PROFILE)
        start=custom.trim_start_mm; stop=start+length
        if stop>custom.stock_length_mm+1e-8: raise ValueError('Tube stock is too short for the curved cut')
        a,b=(custom.stock_length_mm-stop,custom.stock_length_mm-start) if custom.reverse else (start,stop)
        def width_at(s):
            for left,right in zip(custom.stations,custom.stations[1:]):
                if s<=right.s_mm+1e-9:
                    t=(s-left.s_mm)/(right.s_mm-left.s_mm)
                    return left.width_mm+t*(right.width_mm-left.width_mm)
            return custom.stations[-1].width_mm
        widths=[width_at(a),width_at(b)]+[s.width_mm for s in custom.stations if a<s.s_mm<b]
        if max(widths)-min(widths)>1e-9: raise ValueError(PROFILE)
        radius=widths[0]/2
    else:
        radius=spec.seat_od/2;segments=_legacy_segments(spec)
    shapes=[]
    for seg in segments:
        a,b=_xz(seg['start_mm']),_xz(seg['end_mm'])
        if seg['kind']=='line':
            v=_unit(_sub(b,a));n=[-v[1],v[0]]
            for sign in (-1,1): shapes.append({'kind':'line','a':_add(a,_mul(n,radius*sign)),'b':_add(b,_mul(n,radius*sign))})
        else:
            r=seg['radius_mm']
            if r<=radius+1e-8: raise ValueError(RADIUS)
            center=_xz(seg['center_mm']);radial=_sub(a,center);start=math.atan2(radial[1],radial[0]);sweep=-seg['normal'][1]*seg['angle_rad']
            for rr in (r-radius,r+radius): shapes.append({'kind':'arc','center':center,'radius':rr,'start':start,'sweep':sweep})
    first=segments[0];last=segments[-1]
    for segment,point in ((first,'start_mm'),(last,'end_mm')):
        a,b=_xz(segment['start_mm']),_xz(segment['end_mm'])
        if segment['kind']=='line': tangent=_unit(_sub(b,a))
        else:
            radial=_unit(_sub(_xz(segment[point]),_xz(segment['center_mm'])));sign=-segment['normal'][1]
            tangent=_mul([-radial[1],radial[0]],sign)
        normal=[-tangent[1],tangent[0]];p=_xz(segment[point])
        shapes.append({'kind':'line','a':_add(p,_mul(normal,radius)),'b':_sub(p,_mul(normal,radius))})
    return shapes,min([-spec.bb_od/2]+[_min_x(s) for s in shapes])


def _at(spec,shapes,x):
    center=[x,spec.bb_drop];radius=spec.rear_bsd/2+spec.rear_tire_height
    candidates=[(*_closest(shape,center),'seat_tube') for shape in shapes]
    bb=spec.bb_od/2;bbpoint=_mul(_unit(center),bb)
    candidates.append((_length(center)-bb,bbpoint,'bb_shell'))
    distance,body,part=min(candidates,key=lambda item:item[0]);direction=_unit(_sub(body,center));tire=_add(center,_mul(direction,radius))
    return {'status':'available','reason':None,'rear_wheel_gap_mm':distance-radius,'limiting_body':part,'witness':{'tire_mm':tire,'body_mm':body}}


def measure(spec):
    try:
        shapes,xmin=_outline(spec);x=-math.sqrt(spec.chainstay**2-spec.bb_drop**2)
        if x>=xmin-1e-9: raise ValueError(BRANCH)
        return _at(spec,shapes,x)
    except (ValueError,ArithmeticError) as exc:
        return {'status':'unsupported','reason':str(exc),'rear_wheel_gap_mm':None,'limiting_body':None,'witness':None}


def inverse(spec,target):
    if not math.isfinite(target): raise ValueError('Rear wheel gap must be finite')
    if spec.rear_bsd/2+spec.rear_tire_height+target<=0: raise ValueError('Rear wheel gap is outside the supported branch')
    shapes,xmin=_outline(spec);drop=spec.bb_drop
    low=-math.sqrt((700-1e-7)**2-drop**2)
    high=min(-math.sqrt((200+1e-7)**2-drop**2),xmin-1e-7)
    if low>=high: raise ValueError('Rear wheel gap has no solution on the supported branch')
    lo=_at(spec,shapes,low)['rear_wheel_gap_mm'];hi=_at(spec,shapes,high)['rear_wheel_gap_mm']
    if target>lo+1e-8 or target<hi-1e-8: raise ValueError('Rear wheel gap has no solution on the supported branch')
    for _ in range(80):
        middle=(low+high)/2;value=_at(spec,shapes,middle)['rear_wheel_gap_mm']
        if value>target: low=middle
        else: high=middle
    return math.hypot((low+high)/2,drop)
