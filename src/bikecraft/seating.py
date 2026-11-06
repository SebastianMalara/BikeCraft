"""Generic saddle and seatpost study geometry in frame coordinates.

The saddle reference is the center of its upper envelope, not a rider-fit point.
Dimensions and the nominal tube bore are not compatibility certification.
"""
import math
from typing import Literal
from pydantic import Field, field_validator, model_validator
from .models import StrictModel
from .geometry import add, scale, sub, unit, norm


class SeatingSpec(StrictModel):
    post_kind: Literal['rigid', 'dropper'] = 'rigid'
    post_diameter_mm: float = Field(default=27.2, gt=10, lt=60)
    insertion_mm: float = Field(default=120, gt=0, lt=1000)
    minimum_insertion_mm: float = Field(default=80, gt=0, lt=1000)
    free_insertion_depth_mm: float | None = Field(default=None, gt=0, lt=1000)
    exposed_length_mm: float = Field(default=220, gt=10, lt=1000)
    dropper_travel_mm: float = Field(default=0, ge=0, lt=500)
    dropper_compression_mm: float = Field(default=0, ge=0, lt=500)
    post_setback_mm: float = Field(default=20, ge=0, lt=100)
    saddle_length_mm: float = Field(default=270, gt=50, lt=500)
    saddle_width_mm: float = Field(default=145, gt=30, lt=400)
    saddle_thickness_mm: float = Field(default=24, gt=1, lt=150)
    rail_to_top_mm: float = Field(default=45, gt=1, lt=200)
    saddle_tilt_deg: float = Field(default=0, gt=-45, lt=45)
    saddle_fore_aft_mm: float = Field(default=0, gt=-150, lt=150)

    @field_validator('*', mode='before')
    @classmethod
    def reject_boolean_dimensions(cls, value, info):
        if info.field_name != 'post_kind' and isinstance(value, bool):
            raise ValueError('Seating dimensions must be numeric, not boolean')
        return value

    @model_validator(mode='after')
    def valid_seating(self):
        if self.insertion_mm < self.minimum_insertion_mm:
            raise ValueError('Insertion is less than the minimum insertion')
        if self.dropper_compression_mm > self.dropper_travel_mm:
            raise ValueError('Dropper compression exceeds travel')
        if self.post_kind == 'rigid' and (self.dropper_travel_mm != 0 or self.dropper_compression_mm != 0):
            raise ValueError('Rigid seatpost cannot have dropper travel or compression')
        if self.exposed_length_mm - self.dropper_travel_mm < 10:
            raise ValueError('Dropper travel leaves less than 10 mm above the collar')
        return self


def resolve_seating(spec, geometry, frame):
    seat_top = geometry['points']['seat_top']
    axis = unit(sub(seat_top, geometry['seat_path'][-2]))
    along = lambda distance: add(seat_top, scale(axis, distance))
    post_top = along(spec.exposed_length_mm - spec.dropper_compression_mm)
    clamp = add(post_top, [-spec.post_setback_mm, 0, 0])
    angle = math.radians(spec.saddle_tilt_deg)
    forward = [math.cos(angle), 0, math.sin(angle)]
    normal = [-math.sin(angle), 0, math.cos(angle)]
    reference = add(add(clamp, scale(forward, spec.saddle_fore_aft_mm)), scale(normal, spec.rail_to_top_mm))
    # Generic shell: elliptical transverse sections, smooth transitions between
    # broad rear, narrow waist and rounded nose. Reference is x=0, z=0.
    controls = [(-.50,.12,.20,.35), (-.42,.80,.38,.72), (-.32,1.,.24,1.),
                (-.18,.92,.08,.84), (0.,.58,0.,.64), (.22,.35,-.02,.48),
                (.40,.27,.035,.32), (.48,.20,.04,.19), (.50,.12,-.04,.12)]
    def section(control):
        x, width, top, thickness = control
        return {'x_mm':x*spec.saddle_length_mm, 'half_width_mm':width*spec.saddle_width_mm/2,
                'top_mm':top*spec.saddle_thickness_mm,
                'bottom_mm':(top-thickness)*spec.saddle_thickness_mm}
    # Shape-preserving cubic Hermite slopes avoid flat spots at every control
    # while retaining each local extremum and keeping section widths positive.
    h=[b[0]-a[0] for a,b in zip(controls,controls[1:])]
    def slopes(column):
        d=[(b[column]-a[column])/width for a,b,width in zip(controls,controls[1:],h)]
        def endpoint(h0,h1,d0,d1):
            m=((2*h0+h1)*d0-h0*d1)/(h0+h1)
            if m*d0 <= 0: return 0.
            if d0*d1 < 0 and abs(m)>3*abs(d0): return 3*d0
            return m
        result=[endpoint(h[0],h[1],d[0],d[1])]
        for i in range(1,len(controls)-1):
            if d[i-1]*d[i] <= 0: result.append(0.)
            else:
                w1=2*h[i]+h[i-1]; w2=h[i]+2*h[i-1]
                result.append((w1+w2)/(w1/d[i-1]+w2/d[i]))
        result.append(endpoint(h[-1],h[-2],d[-1],d[-2]))
        return result
    derivatives={col:slopes(col) for col in range(1,4)}
    sections=[]
    for index,(first,last) in enumerate(zip(controls,controls[1:])):
        width=h[index]
        for i in range(6):
            t=i/6; t2=t*t; t3=t2*t
            h00=2*t3-3*t2+1; h10=t3-2*t2+t; h01=-2*t3+3*t2; h11=t3-t2
            values=[first[0]+width*t]
            for col in range(1,4):
                values.append(h00*first[col]+h10*width*derivatives[col][index]
                              +h01*last[col]+h11*width*derivatives[col][index+1])
            sections.append(section(values))
    sections.append(section(controls[-1]))
    def point(x, y, z):
        return add(add(add(reference,scale(forward,x)),[0,y,0]),scale(normal,z))
    primitives = []
    def cylinder(name, start, end, diameter):
        if norm(sub(end,start)) > 1e-9:
            primitives.append({'id':name, 'kind':'cylinder', 'start_mm':start, 'end_mm':end, 'diameter_mm':diameter})
    if spec.post_kind == 'dropper' and spec.dropper_travel_mm > 0:
        shoulder = along(spec.exposed_length_mm - spec.dropper_travel_mm)
        cylinder('seatpost_body', along(-spec.insertion_mm), shoulder, spec.post_diameter_mm)
        cylinder('seatpost_sliding', shoulder, post_top, spec.post_diameter_mm*.85)
    else:
        cylinder('seatpost_body', along(-spec.insertion_mm), post_top, spec.post_diameter_mm)
    cylinder('seatpost_clamp_offset', post_top, clamp, min(spec.post_diameter_mm, 14))
    # Rail endpoints touch the lower elliptical surface, and clamp branches
    # connect them to the post. They are round study proxies, not rail standards.
    rear = min(sections, key=lambda sec: abs(sec['x_mm']/spec.saddle_length_mm - (-.32)))
    front = min(sections, key=lambda sec: abs(sec['x_mm']/spec.saddle_length_mm - .40))
    rail_y = min(18., rear['half_width_mm']*.7, front['half_width_mm']*.7)
    def underside(sec):
        middle=(sec['top_mm']+sec['bottom_mm'])/2
        radius=(sec['top_mm']-sec['bottom_mm'])/2
        return middle-radius*math.sqrt(max(0,1-(rail_y/sec['half_width_mm'])**2))
    for side, sign in [('left',1),('right',-1)]:
        y=sign*rail_y
        back=point(rear['x_mm'],y,underside(rear))
        nose=point(front['x_mm'],y,underside(front))
        rail_center=add(clamp,[0,y,0])
        half=min(15.,spec.saddle_length_mm*.08)
        level_rear=add(rail_center,scale(forward,-half))
        level_front=add(rail_center,scale(forward,half))
        rear_control=add(level_rear,scale(forward,-abs(-spec.saddle_fore_aft_mm-half-rear['x_mm'])*.3))
        front_control=add(level_front,scale(forward,abs(front['x_mm']+spec.saddle_fore_aft_mm-half)*.3))
        def curve(a,b,c,t): return add(add(scale(a,(1-t)**2),scale(b,2*(1-t)*t)),scale(c,t*t))
        previous=back
        for i in range(1,5):
            current=curve(back,rear_control,level_rear,i/4)
            cylinder(f'saddle_rail_{side}_rear_{i-1}',previous,current,5.); previous=current
        cylinder('saddle_rail_'+side+'_level',level_rear,level_front,5.)
        previous=level_front
        for i in range(1,5):
            current=curve(level_front,front_control,nose,i/4)
            cylinder(f'saddle_rail_{side}_front_{i-1}',previous,current,5.); previous=current
        cylinder('saddle_rail_'+side+'_clamp',clamp,rail_center,5.)
    primitives.append({'id':'saddle','kind':'saddle_shell','origin_mm':reference,'x_axis':forward,'y_axis':[0,1,0],
                       'z_axis':normal,'length_mm':spec.saddle_length_mm,'width_mm':spec.saddle_width_mm,
                       'thickness_mm':spec.saddle_thickness_mm,'sections':sections})
    depth = spec.free_insertion_depth_mm
    return {'parameters':spec.model_dump(mode='json'),
            'datums':{'seat_axis_origin':seat_top,'seat_axis':axis,'post_top':post_top,'clamp':clamp,
                      'saddle_reference':reference,'saddle_top':reference},
            'metrics':{'saddle_height_mm':norm(reference), 'saddle_vertical_mm':reference[2],
                       'saddle_setback_mm':-reference[0], 'total_length_mm':spec.insertion_mm+spec.exposed_length_mm,
                       'available_insertion':'unknown' if depth is None else 'fits' if spec.insertion_mm <= depth else 'exceeds',
                       'nominal_seat_bore_mm':None if 'seat_tube' in frame.tube_overrides else frame.seat_od-2*frame.seat_wall},
            'primitives':primitives,
            'warnings':['Generic saddle and seatpost envelopes are for study, not rider fit or manufacturing.',
                        'Nominal seat-tube bore does not certify seatpost fit; insertion depth is unknown unless supplied.']}
