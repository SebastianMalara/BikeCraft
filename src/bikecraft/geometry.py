"""Frame coordinates: BB at zero, +X forward, +Y rider left, +Z up, mm."""
import math
from .models import FrameSpec
from .catalog import get_tube, trimmed_profile, tube_volume


def add(a,b): return [x+y for x,y in zip(a,b)]
def sub(a,b): return [x-y for x,y in zip(a,b)]
def scale(a,s): return [x*s for x in a]
def norm(a): return math.sqrt(sum(x*x for x in a))
def unit(a): return scale(a,1/norm(a))
def cross(a,b): return [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]


def solve(spec: FrameSpec):
    ha,sa=map(math.radians,[spec.head_angle,spec.seat_angle])
    u=[-math.cos(ha),0,math.sin(ha)]; f=[math.sin(ha),0,math.cos(ha)]
    ht=[spec.reach,0,spec.stack]; hb=sub(ht,scale(u,spec.head_length))
    st=[-spec.seat_length*math.cos(sa),0,spec.seat_length*math.sin(sa)]
    bend=[-spec.seat_bend_height/math.tan(sa)+spec.seat_bend_offset,0,spec.seat_bend_height]
    rear=[-math.sqrt(spec.chainstay**2-spec.bb_drop**2),0,spec.bb_drop]
    crown=sub(hb,scale(u,spec.lower_headset_stack))
    axle=add(sub(crown,scale(u,math.sqrt(spec.fork_length**2-spec.fork_offset**2))),scale(f,spec.fork_offset))
    points={"bb":[0,0,0],"head_top":ht,"head_bottom":hb,"seat_top":st,"seat_bend":bend,
            "rear_axle":rear,"fork_crown":crown,"front_axle":axle,
            "top_head_joint":sub(ht,scale(u,spec.top_joint_inset)),
            "down_head_joint":add(hb,scale(u,spec.down_joint_inset))}
    tubes={}
    for name,start,end,assignment in [("top_tube",st,points["top_head_joint"],spec.top_tube),
                                       ("down_tube",points["bb"],points["down_head_joint"],spec.down_tube)]:
        stock=get_tube(assignment.code); length=norm(sub(end,start))
        profile=trimmed_profile(stock,length,assignment.trim_start,assignment.reverse)
        tubes[name]={"start":start,"end":end,"length":length,"stock":stock.model_dump(),
                     "profile":profile,"volume_mm3":tube_volume(stock,profile),
                     "trim_start":assignment.trim_start,"trim_end":stock.length-length-assignment.trim_start}
    # Pitch the whole rigid frame to seat the unequal tire envelopes on one ground plane.
    rf=spec.front_bsd/2+spec.front_tire_height; rr=spec.rear_bsd/2+spec.rear_tire_height
    d=sub(axle,rear); theta=math.asin((rf-rr)/math.hypot(d[0],d[2]))-math.atan2(d[2],d[0])
    return {"coordinates":"BB origin; X forward, Y left, Z up; millimetres", "points":points,
            "steering_axis":u,"tubes":tubes,"seat_path":[points["bb"],bend,st],
            "wheelbase_frame_coordinates":axle[0]-rear[0],"ground_pitch_deg":math.degrees(theta),
            "warnings":["Columbus top/down tubes are an illustrative assignment, not Nordest OEM identification.",
                        "Seat bend, yoke, stay profiles, tube outside diameters and junction insets are visual proxies, not OEM drawings.",
                        "Fork/headset/tire setup differs from Nordest nominal geometry; ground pitch is reported separately.",
                        "Fork length is interpreted as crown-to-axle straight distance; verify against a dimensioned drawing before fit decisions.",
                        "Butt transition interpolation is linear; actual mandrel profile is not specified."]}
