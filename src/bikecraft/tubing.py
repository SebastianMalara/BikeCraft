"""Parameterized study tubing: material stations follow the centerline arc length."""
from __future__ import annotations
import math
import sys
from typing import Literal
from pydantic import BaseModel, ConfigDict, Field, StrictBool, field_validator, model_validator

class StrictModel(BaseModel):
    model_config = ConfigDict(extra='forbid', allow_inf_nan=False)

class TubeStation(StrictModel):
    s_mm: float = Field(ge=0)
    kind: Literal['round', 'oval', 'rectangular', 'aero', 'd']
    width_mm: float = Field(gt=0, le=200)
    height_mm: float = Field(gt=0, le=200)
    wall_mm: float = Field(gt=0)
    corner_radius_mm: float = Field(default=0, ge=0)

    @field_validator('s_mm','width_mm','height_mm','wall_mm','corner_radius_mm',mode='before')
    @classmethod
    def numeric(cls,value):
        if isinstance(value,bool) or not isinstance(value,(int,float)): raise ValueError('Expected a number')
        return value

    @model_validator(mode='after')
    def physical(self):
        return _check_section(self)


def _check_section(self):
    """Physical limits shared by stock and centreline stations."""
    smaller=min(self.width_mm,self.height_mm)
    if 2*self.wall_mm >= smaller:
        raise ValueError(f'a {self.wall_mm:g} mm wall leaves no bore in a {smaller:g} mm section; keep it under {smaller/2:g} mm')
    if self.kind == 'round' and abs(self.width_mm-self.height_mm)>1e-9:
        raise ValueError('Round section requires equal width and height')
    if self.kind == 'aero' and self.height_mm <= self.width_mm+0.1:
        raise ValueError('Aero section height must exceed width by more than 0.1 mm')
    if self.kind != 'rectangular' and self.corner_radius_mm:
        raise ValueError('Corner radius requires rectangular section')
    if self.corner_radius_mm > 0 and self.corner_radius_mm >= min(self.width_mm,self.height_mm)/2-1e-8:
        raise ValueError('Corner radius must be smaller than the section half-width and half-height')
    return self


class TubeBend(StrictModel):
    fraction: float = Field(gt=0,lt=1)
    offset_mm: float = Field(ge=-200,le=200)
    radius_mm: float = Field(gt=0,le=2000)

    @field_validator('fraction','offset_mm','radius_mm',mode='before')
    @classmethod
    def numeric(cls,value):
        if isinstance(value,bool) or not isinstance(value,(int,float)): raise ValueError('Expected a number')
        return value

class TubeCentrelineStation(StrictModel):
    """A section authored at a node or extra position of the developed centreline (#181)."""
    at: float = Field(ge=0, le=1)
    kind: Literal['round', 'oval', 'rectangular', 'aero', 'd']
    width_mm: float = Field(gt=0, le=200)
    height_mm: float = Field(gt=0, le=200)
    wall_mm: float = Field(gt=0)
    corner_radius_mm: float = Field(default=0, ge=0)

    @field_validator('at','width_mm','height_mm','wall_mm','corner_radius_mm',mode='before')
    @classmethod
    def numeric(cls,value):
        if isinstance(value,bool) or not isinstance(value,(int,float)): raise ValueError('Expected a number')
        return value

    @model_validator(mode='after')
    def physical(self):
        return _check_section(self)

# Nominal densities for a mass estimate; carbon is a generic composite tube.
MATERIAL_DENSITY = {'steel': 7.85, 'aluminium': 2.70, 'titanium': 4.51, 'carbon': 1.55}


class TubeOverride(StrictModel):
    stock_length_mm: float | None = Field(default=None,gt=0,le=5000,exclude_if=lambda v: v is None)
    trim_start_mm: float = Field(default=0,ge=0)
    reverse: StrictBool = False
    roll_deg: float = Field(default=0,ge=-180,le=180)
    source: str = Field(min_length=1,max_length=500)
    stations: list[TubeStation] = Field(default_factory=list,max_length=16,exclude_if=lambda v: not v)
    centreline_stations: list[TubeCentrelineStation] = Field(default_factory=list,max_length=16,exclude_if=lambda v: not v)
    bends: list[TubeBend] = Field(default_factory=list,max_length=3)
    material: Literal['steel', 'aluminium', 'titanium', 'carbon'] | None = Field(default=None,exclude_if=lambda v: v is None)

    @field_validator('stock_length_mm','trim_start_mm','roll_deg',mode='before')
    @classmethod
    def numeric(cls,value):
        if value is None: return value
        if isinstance(value,bool) or not isinstance(value,(int,float)): raise ValueError('Expected a number')
        return value

    @model_validator(mode='after')
    def physical(self):
        if not self.source.strip(): raise ValueError('Stock source is required')
        if bool(self.centreline_stations) == bool(self.stations):
            raise ValueError('Give a tube either stock stations or centreline stations')
        if self.centreline_stations:
            c = self.centreline_stations
            if self.stock_length_mm is not None or self.trim_start_mm != 0 or self.reverse:
                raise ValueError('Centreline stations follow the tube itself: remove the stock length, trim and reversal')
            if (len(c) < 3 or c[0].at != 0 or c[-1].at != 1 or not any(x.at == 0.5 for x in c)
                    or any(a.at >= b.at for a, b in zip(c, c[1:]))):
                raise ValueError('Centreline stations need the start, middle and end nodes, in increasing order, and at most 13 more')
            ss = c
        else:
            ss=self.stations
            if self.stock_length_mm is None: raise ValueError('Invalid tube stock')
            if len(ss) < 2: raise ValueError('Invalid tube stock')
            if ss[0].s_mm != 0 or ss[-1].s_mm != self.stock_length_mm or any(a.s_mm>=b.s_mm for a,b in zip(ss,ss[1:])):
                raise ValueError('Stations must cover stock in strictly increasing order')
        if all(s.kind == 'rectangular' for s in ss) and len({s.corner_radius_mm > 0 for s in ss}) != 1:
            raise ValueError('Rectangle corner topology must remain consistent along the stock')
        if any(a.fraction>=b.fraction for a,b in zip(self.bends,self.bends[1:])):
            raise ValueError('Bends must be ordered by fraction')
        return self

    def on_centreline(self):
        return bool(self.centreline_stations)

    def effective(self, length):
        """The stock form every resolver uses: centreline stations become an uncut stock as long as the tube."""
        if not self.centreline_stations:
            return self
        stations = [TubeStation.model_construct(
            s_mm=length if c.at == 1 else c.at*length, kind=c.kind, width_mm=c.width_mm, height_mm=c.height_mm,
            wall_mm=c.wall_mm, corner_radius_mm=c.corner_radius_mm) for c in self.centreline_stations]
        return TubeOverride.model_construct(
            stock_length_mm=length, trim_start_mm=0., reverse=False, roll_deg=self.roll_deg, source=self.source,
            stations=stations, centreline_stations=[], bends=self.bends, material=self.material)

    def radial_loft(self):
        return self.mixed() or any(s.kind == 'd' for s in self.centreline_stations or self.stations)

    def mixed(self):
        ss = self.centreline_stations or self.stations
        return any(a.kind != b.kind for a, b in zip(ss, ss[1:]))


def _add(a,b): return [a[i]+b[i] for i in range(3)]
def _sub(a,b): return [a[i]-b[i] for i in range(3)]
def _mul(a,k): return [x*k for x in a]
def _dot(a,b): return sum(x*y for x,y in zip(a,b))
def _cross(a,b): return [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]
def _norm(a): return math.sqrt(_dot(a,a))
def _unit(a):
    n=_norm(a)
    if n < 1e-8: raise ValueError('Degenerate tubing path')
    return _mul(a,1/n)

def _path(start,end,bends):
    direction=_unit(_sub(end,start)); transverse=_unit([direction[2],0,-direction[0]])
    chord=_sub(end,start)
    points=[start]+[_add(_add(start,_mul(chord,b.fraction)),_mul(transverse,b.offset_mm)) for b in bends]+[end]
    directions=[_unit(_sub(b,a)) for a,b in zip(points,points[1:])]
    fillets=[]
    for i,b in enumerate(bends):
        a,c=directions[i:i+2]; axis=_cross(a,c); sine=_norm(axis); cosine=_dot(a,c)
        if sine < 1e-8: raise ValueError('Bend has no definable turning angle')
        angle=math.atan2(sine,cosine); tangent=b.radius_mm*math.tan(angle/2)
        if not math.isfinite(tangent): raise ValueError('Invalid bend angle')
        axis=_mul(axis,1/sine); corner=points[i+1]
        entry=_sub(corner,_mul(a,tangent)); exit=_add(corner,_mul(c,tangent))
        center=_add(entry,_mul(_cross(axis,a),b.radius_mm))
        fillets.append((entry,exit,center,axis,angle,tangent))
    for i,(a,b) in enumerate(zip(points,points[1:])):
        before=fillets[i-1][5] if i>0 else 0
        after=fillets[i][5] if i<len(fillets) else 0
        if before+after >= _norm(_sub(b,a))-1e-7: raise ValueError('Bends overlap or leave no tangent length')
    segments=[]; s=0.; cursor=start
    for i,fillet in enumerate(fillets):
        entry,exit,center,axis,angle,_=fillet
        length=_norm(_sub(entry,cursor)); segments.append(dict(kind='line',start_mm=cursor,end_mm=entry,s0_mm=s,s1_mm=s+length)); s+=length
        length=bends[i].radius_mm*angle
        segments.append(dict(kind='arc',start_mm=entry,end_mm=exit,center_mm=center,normal=axis,radius_mm=bends[i].radius_mm,angle_rad=angle,s0_mm=s,s1_mm=s+length));s+=length; cursor=exit
    length=_norm(_sub(end,cursor));segments.append(dict(kind='line',start_mm=cursor,end_mm=end,s0_mm=s,s1_mm=s+length));s+=length
    return points,segments,s


def terminal_start(stock, start, end):
    _, segments, _ = _path(start, end, stock.bends)
    return segments[-1]['start_mm']


def _at(segments,s):
    seg=next((p for p in segments if s <= p['s1_mm']+1e-9),segments[-1])
    d=seg['s1_mm']-seg['s0_mm']; f=max(0,min(1,(s-seg['s0_mm'])/d))
    if seg['kind']=='line': return _add(seg['start_mm'],_mul(_sub(seg['end_mm'],seg['start_mm']),f)),_unit(_sub(seg['end_mm'],seg['start_mm']))
    radial=_sub(seg['start_mm'],seg['center_mm']); normal=seg['normal']; angle=seg['angle_rad']*f
    rotated=_add(_mul(radial,math.cos(angle)),_mul(_cross(normal,radial),math.sin(angle)))
    return _add(seg['center_mm'],rotated),_unit(_cross(normal,rotated))


def _teardrop(width,height,wall):
    radius=width/2; center=-height/2+radius; distance=height-radius
    ratio=radius/distance; q=radius*ratio; x=radius*math.sqrt(1-ratio*ratio)
    theta=math.atan2(q,x); start=math.pi-theta; sweep=math.pi+2*theta
    scale=(radius-wall)/radius
    def outline(r):
        return [[r*math.cos(start+sweep*i/30),center+r*math.sin(start+sweep*i/30)] for i in range(31)]+[[0,center+distance*r/radius]]
    outer=outline(radius); inner=outline(radius-wall)
    area_outer=math.pi*radius**2-radius**2*math.acos(ratio)+q*x+x*(distance-q)
    area=area_outer*(1-scale**2)
    relative_moment=-2*x**3/3+x*(distance-q)*(2*q+distance)/3
    moment=center*area+relative_moment*(1-scale**3)
    def profile(r):
        return {'center':[0,center], 'start':[-x*r/radius,center+q*r/radius],
                'end':[x*r/radius,center+q*r/radius], 'sweep_deg':math.degrees(sweep),
                'tip':[0,center+distance*r/radius]}
    return outer,inner,area,moment,{'outer':profile(radius),'inner':profile(radius-wall)}


def _contour(kind,width,height,wall,corner):
    a,b=width/2,height/2
    if kind in ('round','oval'):
        outer=[[a*math.cos(2*math.pi*i/32),b*math.sin(2*math.pi*i/32)] for i in range(32)]
        inner=[[(a-wall)*math.cos(2*math.pi*i/32),(b-wall)*math.sin(2*math.pi*i/32)] for i in range(32)]
        area=math.pi*(a*b-(a-wall)*(b-wall))
    elif kind=='aero':
        outer,inner,area,_,_=_teardrop(width,height,wall)
    else:
        def rounded(x,y,r):
            if r < 1e-9: return [[x,y],[-x,y],[-x,-y],[x,-y]]
            return [[cx+r*math.cos(ang),cy+r*math.sin(ang)]
                    for cx,cy,base in [(x-r,y-r,0),(-x+r,y-r,90),(-x+r,-y+r,180),(x-r,-y+r,270)]
                    for ang in [math.radians(base+90*j/8) for j in range(8)]]
        outer=rounded(a,b,corner);inner=rounded(a-wall,b-wall,max(corner-wall,0))
        # Rounded rectangle contours have different point counts if the inner corners collapse.
        if len(outer)!=len(inner): raise ValueError('Inner corner topology changes; increase corner radius or use sharp corners')
        area=width*height-(4-math.pi)*corner**2-((width-2*wall)*(height-2*wall)-(4-math.pi)*max(corner-wall,0)**2)
    return outer,inner,area



def _elliptic_wall_minimum(width, height, wall):
    """Minimum in-plane distance between concentric axis-reduced ellipses."""
    a, b = max(width, height)/2, min(width, height)/2
    if a == b:
        return wall
    total = a+b
    t = (2*b*total-wall*(a+3*b))/(2*total*(total-2*wall))
    t = min(1., max(0., t))
    outer = math.sqrt(b*b+(a*a-b*b)*t)
    inner = math.sqrt((b-wall)**2+((a-wall)**2-(b-wall)**2)*t)
    # Rationalized support difference avoids subtracting nearly equal radii.
    return (wall*(2*b-wall)+2*wall*(a-b)*t)/(outer+inner)

# Shape transitions (#181): each outline point moves in a straight line
# between the outlines of the bracketing stations, sampled at fixed angles.
BLEND_POINTS = 128
BLEND_SLOPE = 1.


def _ray(kind, width, height, wall, corner, c, s):
    """Distance from the section centre to a convex outline along (c, s)."""
    a, b = width/2, height/2
    if kind == 'd':
        kind = 'oval' if s > 0 else 'rectangular'
    if kind in ('round', 'oval'):
        a, b = a-wall, b-wall
        return a*b/math.hypot(b*c, a*s)
    if kind == 'rectangular':
        x, y, r = a-wall, b-wall, max(corner-wall, 0.)
        ca, sa = abs(c), abs(s)
        flat = y/sa if ca < 1e-15 else x/ca if sa < 1e-15 else min(x/ca, y/sa)
        if r > 0 and flat*ca > x-r and flat*sa > y-r:
            cx, cy = x-r, y-r
            along = ca*cx+sa*cy
            return along+math.sqrt(along*along-cx*cx-cy*cy+r*r)
        return flat
    r = a
    centre = -b+r
    d = height-r
    ratio = r/d
    scale = (r-wall)/r
    radius = r-wall
    tx = r*math.sqrt(1-ratio*ratio)*scale
    ty = centre+r*ratio*scale
    tip = centre+d*scale
    along = s*centre
    hit = along+math.sqrt(along*along-centre*centre+radius*radius)
    if hit*s <= ty:
        return hit
    side = tx if c >= 0 else -tx
    dx, dy = -side, tip-ty
    det = dx*s-c*dy
    return (dx*ty-side*dy)/det


def _outlines(station):
    key = (station.kind, station.width_mm, station.height_mm, station.wall_mm, station.corner_radius_mm)
    cached = _OUTLINE_CACHE.get(key)
    if cached is None:
        step = 2*math.pi/BLEND_POINTS
        def at(wall, angle):
            c, s = math.cos(angle), math.sin(angle)
            rho = _ray(key[0], key[1], key[2], wall, key[4], c, s)
            return [rho*c, rho*s]
        outer = [at(0., step*i) for i in range(BLEND_POINTS)]
        inner = [at(key[3], step*i) for i in range(BLEND_POINTS)]
        cached = (outer, inner, _outline_error(key, outer))
        if len(_OUTLINE_CACHE) > 256:
            _OUTLINE_CACHE.clear()
        _OUTLINE_CACHE[key] = cached
    return cached


_OUTLINE_CACHE = {}


def _outline_error(key, outer):
    kind, w, h, _, r = key
    step = 2*math.pi/BLEND_POINTS
    error = 0.
    for i in range(BLEND_POINTS):
        p, q = outer[i], outer[(i+1) % BLEND_POINTS]
        probes = [step*(i+j/8) for j in range(1, 8)]
        if kind in ('rectangular', 'd'):
            corner = math.atan2(h/2, w/2)
            for angle in (corner, math.pi-corner, math.pi+corner, 2*math.pi-corner):
                if step*i < angle < step*(i+1):
                    probes.append(angle)
        for angle in probes:
            s, c = math.sin(angle), math.cos(angle)
            exact = _ray(kind, w, h, 0., r, c, s)
            dx, dy = q[0]-p[0], q[1]-p[1]
            det = c*dy-s*dx
            if abs(det) > 1e-15:
                error = max(error, exact-(p[0]*dy-p[1]*dx)/det)
    return error


def _polygon_area_moment(points):
    area = mu = mv = 0.
    for i, p in enumerate(points):
        q = points[(i+1) % len(points)]
        cross = p[0]*q[1]-q[0]*p[1]
        area += cross
        mu += (p[0]+q[0])*cross
        mv += (p[1]+q[1])*cross
    return area/2, mu/6, mv/6


def sampled_wall(outer, inner):
    """Smallest vertex-to-edge distance between two same-angle outlines."""
    window = BLEND_POINTS//8
    n = len(outer)
    def gap(points, outline):
        best = math.inf
        for index, p in enumerate(points):
            for offset in range(2*window):
                i = (index+n+offset-window) % n
                a, b = outline[i], outline[(i+1) % n]
                dx, dy = b[0]-a[0], b[1]-a[1]
                length = dx*dx+dy*dy
                t = min(1., max(0., ((p[0]-a[0])*dx+(p[1]-a[1])*dy)/length)) if length > 0 else 0.
                best = min(best, math.hypot(p[0]-a[0]-t*dx, p[1]-a[1]-t*dy))
        return best
    return min(gap(outer, inner), gap(inner, outer))


def _check_blend(stock):
    for index, (a, b) in enumerate(zip(stock.stations, stock.stations[1:])):
        for station in (a, b):
            if station.kind == 'aero':
                r = station.width_mm/2
                centre = -station.height_mm/2+r
                scale = (r-station.wall_mm)/r
                tip = centre+(station.height_mm-r)*scale
                if tip <= 0 and -centre >= r-station.wall_mm:
                    raise ValueError("An aero section's bore no longer surrounds the tube axis; "
                                     "reduce its wall or its chord to join it to another shape")
        if a.kind == b.kind:
            continue
        pa, pb = _outlines(a), _outlines(b)
        moved = 0.
        for p, q in [*zip(pa[0], pb[0]), *zip(pa[1], pb[1])]:
            moved = max(moved, math.hypot(p[0]-q[0], p[1]-q[1]))
        span = b.s_mm-a.s_mm
        if moved > BLEND_SLOPE*span:
            raise ValueError(f'The shape change between stations {index+1} and {index+2} moves the outline '
                             f'{moved:.1f} mm over {span:.1f} mm; place them at least {moved/BLEND_SLOPE:.1f} mm apart')


def _frame(stock, segments, s):
    origin,tangent=_at(segments,s); u=[0,1,0]; v=_cross(tangent,u); roll=math.radians(stock.roll_deg)
    ur=_add(_mul(u,math.cos(roll)),_mul(v,math.sin(roll))); vr=_add(_mul(v,math.cos(roll)),_mul(u,-math.sin(roll)))
    return origin, tangent, ur, vr


def _evaluate_blend(stock, segments, s, original, a, b, t, wall):
    pa, pb = _outlines(a), _outlines(b)
    def mix(p, q):
        return [[x[0]+(y[0]-x[0])*t, x[1]+(y[1]-x[1])*t] for x, y in zip(p, q)]
    outer, inner = mix(pa[0], pb[0]), mix(pa[1], pb[1])
    ao, uo, vo = _polygon_area_moment(outer)
    ai, ui, vi = _polygon_area_moment(inner)
    origin, tangent, ur, vr = _frame(stock, segments, s)
    section = {'kind':'blend','from_kind':a.kind,'to_kind':b.kind,'blend':t,
               'width_mm':2*max(abs(p[0]) for p in outer),'height_mm':2*max(abs(p[1]) for p in outer),
               'wall_mm':wall,'corner_radius_mm':0.,'outer':outer,'inner':inner,'area_mm2':ao-ai,
               'outer_outline_error_bound_mm':max(pa[2], pb[2])}
    return ({'s_mm':s,'stock_s_mm':original,'origin_mm':origin,'tangent':tangent,'axis_u':ur,'axis_v':vr,
             'section':section}, [uo-ui, vo-vi])


def _shape(station):
    """The preset a station was authored with: a rectangle with equal sides is a square."""
    return 'square' if station.kind == 'rectangular' and station.width_mm == station.height_mm else station.kind


def _join_report(stock, length):
    """Sweep for one constant section; otherwise a loft that tapers or blends between stations."""
    key = lambda x: (x.kind, x.width_mm, x.height_mm, x.wall_mm, x.corner_radius_mm)
    ss = stock.stations
    constant = all(key(a) == key(b) for a, b in zip(ss, ss[1:]))
    def to_cut(x):
        physical = (stock.stock_length_mm-x if stock.reverse else x)-stock.trim_start_mm
        return min(length, max(0., physical)) if -1e-9 <= physical <= length+1e-9 else None
    transitions = [{'from_station':i,'to_station':i+1,
                    'kind':'constant' if key(a) == key(b) else 'taper' if a.kind == b.kind else 'blend',
                    'from_shape':_shape(a),'to_shape':_shape(b),'from_stock_s_mm':a.s_mm,'to_stock_s_mm':b.s_mm,
                    'from_s_mm':to_cut(a.s_mm),'to_s_mm':to_cut(b.s_mm)}
                   for i, (a, b) in enumerate(zip(ss, ss[1:]))]
    return {'mode':'sweep' if constant else 'loft','transitions':transitions}


def _evaluate_section(stock, segments, s):
    physical=stock.trim_start_mm+s; original=stock.stock_length_mm-physical if stock.reverse else physical
    i=next((i for i in range(len(stock.stations)-1) if original<=stock.stations[i+1].s_mm),len(stock.stations)-2)
    a,b=stock.stations[i:i+2]; t=(original-a.s_mm)/(b.s_mm-a.s_mm)
    lerp=lambda name: getattr(a,name)+(getattr(b,name)-getattr(a,name))*t
    width,height,wall,corner=[lerp(n) for n in ('width_mm','height_mm','wall_mm','corner_radius_mm')]
    if stock.radial_loft():
        return _evaluate_blend(stock, segments, s, original, a, b, t, wall)[0]
    outer,inner,area=_contour(a.kind,width,height,wall,corner)
    origin,tangent=_at(segments,s); u=[0,1,0]; v=_cross(tangent,u); roll=math.radians(stock.roll_deg)
    ur=_add(_mul(u,math.cos(roll)),_mul(v,math.sin(roll))); vr=_add(_mul(v,math.cos(roll)),_mul(u,-math.sin(roll)))
    section={'kind':a.kind,'width_mm':width,'height_mm':height,'wall_mm':wall,'corner_radius_mm':corner,'outer':outer,'inner':inner,'area_mm2':area,
             'minimum_wall_bound_mm':wall*(min(width,height)-wall)/(max(width,height)-wall) if a.kind in ('round','oval') else wall,
             'outer_outline_error_bound_mm':corner*(1-math.cos(math.pi/32)) if a.kind=='rectangular' else
                width/2*(1-math.cos((math.pi+2*math.atan2((width/2)**2/(height-width/2), math.sqrt((width/2)**2-((width/2)**2/(height-width/2))**2)))/60)) if a.kind=='aero' else max(width,height)/2*(1-math.cos(math.pi/32))}
    planar = all(segment['start_mm'][1] == segments[0]['start_mm'][1] == segment['end_mm'][1]
                 for segment in segments)
    if a.kind in ('round', 'oval') and planar and tangent[1] == 0:
        section['minimum_wall_exact_mm'] = _elliptic_wall_minimum(width, height, wall)
    if a.kind=='aero': section['analytic_profile']=_teardrop(width,height,wall)[4]
    return {'s_mm':s,'stock_s_mm':original,'origin_mm':origin,'tangent':tangent,'axis_u':ur,'axis_v':vr,'section':section}

def sample_section(stock, start, end, s):
    _, segments, length = _path(start, end, stock.bends)
    return _evaluate_section(stock.effective(length), segments, s)


def _continuous_envelope(points, within_stock):
    # Each minor tangent fillet stays in the forward tangent half-plane.
    # The radius check makes every normal offset advance along the chord.
    start = points[0]
    chord = _sub(points[-1], start)
    legs = [_sub(b, a) for a, b in zip(points, points[1:])]
    if not within_stock:
        reason = 'cut_extends_past_stock'
    elif any(point[1] != start[1] for point in points):
        reason = 'non_planar_path'
    elif any(_dot(leg, chord) <= 1e-10 * _norm(leg) * _norm(chord) for leg in legs):
        reason = 'longitudinal_progress_unproven'
    else:
        reason = None
    return {'status':'separated' if reason is None else 'inconclusive',
            'method':'monotone_planar_sweep', 'reason':reason}


def _minimum_section_wall(stations):
    def bound(a, b):
        wall = min(a['wall_mm'], b['wall_mm'])
        if a['kind'] not in ('round', 'oval'):
            return wall
        # Width and height are positive linear functions over this interval.
        # Their ratio is monotone; min(width/height, height/width) can
        # attain its minimum only at an endpoint (a crossing has value 1).
        ratios = [min(s['width_mm'], s['height_mm']) / max(s['width_mm'], s['height_mm'])
                  for s in (a, b)]
        return wall * min(ratios)
    return min(bound(a['section'], b['section']) for a, b in zip(stations, stations[1:]))


def _stock_cut_bounds(stock, length):
    cut_end = stock.trim_start_mm + length
    if stock.reverse:
        return stock.stock_length_mm - cut_end, stock.stock_length_mm - stock.trim_start_mm
    return stock.trim_start_mm, cut_end


def _material_intervals_preserved(stock, length, resolved):
    start, end = _stock_cut_bounds(stock, length)
    pad = 32 * math.ulp(1.) * stock.stock_length_mm
    # Knots just outside a rounded cut endpoint remain possible contributors.
    if any(start-pad <= station.s_mm < start or end < station.s_mm <= end+pad
           for station in stock.stations):
        return False
    original = [start, *(station.s_mm for station in stock.stations if start < station.s_mm < end), end]
    if len(original) != len(resolved):
        return False
    intervals = [b-a for a, b in zip(original, original[1:])]
    if stock.reverse:
        intervals.reverse()
    # Check both coordinates in case an evaluated section snapped back to
    # a different material knot even though its cut coordinate survived.
    return all(abs(abs(b[key] - a[key]) - source) <= source * 1e-8
               for a, b, source in zip(resolved, resolved[1:], intervals)
               for key in ('s_mm', 'stock_s_mm'))


def _cut_has_constant_section(stock, length):
    start, end = _stock_cut_bounds(stock, length)
    return all((a.width_mm, a.height_mm, a.wall_mm) == (b.width_mm, b.height_mm, b.wall_mm)
               for a, b in zip(stock.stations, stock.stations[1:]) if a.s_mm < end and b.s_mm > start)


def _inner_semiaxis_change(a, b):
    wall_delta = b.wall_mm - a.wall_mm
    u = abs((b.width_mm - a.width_mm) / 2 - wall_delta)
    v = abs((b.height_mm - a.height_mm) / 2 - wall_delta)
    return max(u, v)


def _inner_profile_change(a, b):
    da = (b.width_mm - a.width_mm) / 2
    db = (b.height_mm - a.height_mm) / 2
    dw = b.wall_mm - a.wall_mm
    if a.kind == 'rectangular':
        sharp = math.hypot(da - dw, db - dw)
        if a.corner_radius_mm == 0:
            return sharp
        dc = b.corner_radius_mm - a.corner_radius_mm
        # Box plus disk, bounding both branches of max(corner - wall, 0).
        return max(sharp, math.hypot(da - dc, db - dc) + abs(dc - dw))
    if a.kind == 'aero':
        # Convex hull of an inner disk and a tip at center + d*(1-wall/r).
        center_change = abs(da) + abs(db)
        min_r = min(a.width_mm, b.width_mm) / 2
        if min_r == 0:
            return math.inf
        max_d = max(a.height_mm - a.width_mm/2, b.height_mm - b.width_mm/2)
        max_wall = max(a.wall_mm, b.wall_mm)
        tip_change = abs(da) + 2*abs(db) + (max_d/min_r) * (abs(dw) + (max_wall/min_r)*abs(da))
        return center_change + max(tip_change, abs(da) + abs(dw))
    return _inner_semiaxis_change(a, b)


def _curved_progress(stock, points, extent):
    epsilon = math.ulp(1.)
    chord = _unit(_sub(points[-1], points[0]))
    progress = min(_dot(_unit(_sub(b, a)), chord) for a, b in zip(points, points[1:]))
    radius = min(bend.radius_mm for bend in stock.bends)
    rate = (progress - 1e-12) * ((radius - extent) / radius - 32 * epsilon)
    return rate if progress > 1e-12 and math.isfinite(rate) and rate > 0 else None


def _original_wall_limits(stock, length, extent):
    epsilon = math.ulp(1.)
    start, end = _stock_cut_bounds(stock, length)
    pad = 32 * epsilon * stock.stock_length_mm
    sectional, slope = math.inf, 0.
    for a, b in zip(stock.stations, stock.stations[1:]):
        if a.s_mm <= end + pad and b.s_mm >= start - pad:
            ratio = (min(min(s.width_mm, s.height_mm) / max(s.width_mm, s.height_mm) for s in (a, b))
                     if a.kind in ('round', 'oval') else 1.)
            sectional = min(sectional, min(a.wall_mm, b.wall_mm) * ratio)
            change = _inner_profile_change(a, b)
            upper = (change * (1 + 64 * epsilon) + 32 * epsilon * extent
                     if math.isfinite(change) else math.inf)
            slope = max(slope, upper / (b.s_mm - a.s_mm))
    return sectional * (1 - 64 * epsilon), slope


def _continuous_lateral_wall_bound(stock, length, points, extent):
    rate = _curved_progress(stock, points, extent) if stock.bends else None
    if stock.bends and rate is None:
        return None
    sectional, slope = _original_wall_limits(stock, length, extent)
    # λ|s-t| <= 2D and b <= D + L|s-t|, with a downward arithmetic margin.
    divisor = math.hypot(1, slope) if rate is None else 1 + 2 * (slope / rate)
    bound = sectional / divisor
    return bound if math.isfinite(bound) and bound >= sys.float_info.min else None


def _straight_elliptic_lateral_wall_bound(stock, length, sectional_bound, exact_section):
    if stock.bends or stock.stations[0].kind not in ('round', 'oval'):
        return None
    if exact_section is not None:
        return exact_section
    cut_start, cut_end = _stock_cut_bounds(stock, length)

    # Equal azimuths bound displacement by the fastest inner semiaxis.
    # Use source knots even for intervals only partially inside the cut.
    slope = 0.
    for a, b in zip(stock.stations, stock.stations[1:]):
        if a.s_mm <= cut_end and b.s_mm >= cut_start:
            slope = max(slope, _inner_semiaxis_change(a, b) / (b.s_mm - a.s_mm))
    # Minimize hypot(d, max(0, sectional_bound - slope*d)) over d >= 0.
    return sectional_bound / math.hypot(1, slope) if math.isfinite(slope) else None


def _straight_round_lateral_wall(stations):
    outer, inner = [], []
    for station in stations:
        section = station['section']
        if section['kind'] != 'round' or section['width_mm'] != section['height_mm']:
            return None
        radius = section['width_mm'] / 2
        outer.append((station['s_mm'], radius, 0.))
        inner.append((station['s_mm'], radius - section['wall_mm'], 0.))

    def distance(point, start, end):
        segment = _sub(end, start)
        offset = _sub(point, start)
        length = math.hypot(segment[0], segment[1])
        direction = (segment[0] / length, segment[1] / length, 0.)
        projection = min(length, max(0., _dot(offset, direction)))
        delta = _sub(offset, _mul(direction, projection))
        return math.hypot(delta[0], delta[1])

    # Coaxial surface points are nearest at the same azimuth. In that
    # meridian, the disjoint polylines are closest at a vertex of either one.
    return min(distance(point, a, b)
               for source, target in ((outer, inner), (inner, outer))
               for point in source for a, b in zip(target, target[1:]))


def _unique(values):
    """Sorted, with values within 1e-9 mm merged into the first: a station at
    the middle node and the middle sample can differ by an ulp."""
    result=[]
    for value in sorted(values):
        if not result or value-result[-1] > 1e-9: result.append(value)
    return result


def resolve_tube(declared: TubeOverride,start,end):
    points,segments,length=_path(start,end,declared.bends)
    stock=declared.effective(length)
    mixed=stock.radial_loft()
    if mixed:
        _check_blend(stock)
    if stock.trim_start_mm+length > stock.stock_length_mm+1e-8: raise ValueError('Tube stock is too short for the curved cut')
    max_extent=max(max(s.width_mm,s.height_mm)/2 if s.kind in ('round','oval') else
                   math.hypot(s.width_mm/2-s.corner_radius_mm,s.height_mm/2-s.corner_radius_mm)+s.corner_radius_mm if s.kind in ('rectangular', 'd') else
                   s.height_mm/2
                   for s in stock.stations)
    if any(b.radius_mm<=max_extent+1e-8 for b in stock.bends): raise ValueError('Bend radius is too small for section envelope')
    material=[stock.stock_length_mm-s.s_mm if stock.reverse else s.s_mm for s in stock.stations]
    knots=_unique({0.,length,*[x-stock.trim_start_mm for x in material if stock.trim_start_mm<x<stock.trim_start_mm+length]})
    samples=set(knots+[length/2])
    for segment in segments:
        samples.add(segment['s0_mm']); samples.add(segment['s1_mm'])
        if segment['kind']=='arc':
            count=max(2,math.ceil(segment['angle_rad']/math.radians(5)))
            if count>49: raise ValueError('Bend requires more than 50 section planes')
            for i in range(1,count): samples.add(segment['s0_mm']+(segment['s1_mm']-segment['s0_mm'])*i/count)
    samples=_unique(samples)
    if len(samples)>150: raise ValueError('Tubing requires more than 150 section planes')
    # Conservative nonlocal sampled envelope test; adjacent points on a curve
    # necessarily have overlapping local disks, so exclude local arc distances.
    for i,s in enumerate(samples):
        p,_=_at(segments,s)
        for t in samples[i+1:]:
            if t-s>4*max_extent and _norm(_sub(p,_at(segments,t)[0])) < 2*max_extent:
                raise ValueError('Tubing centerline envelopes may self-intersect')
    within_stock = stock.trim_start_mm + length <= stock.stock_length_mm
    envelope = _continuous_envelope(points, within_stock)
    def evaluate(s):
        return _evaluate_section(stock, segments, s)
    sections=[evaluate(s) for s in samples]; material_sections=[evaluate(s) for s in knots]
    # Every window lies on one segment (the samples include the segment ends);
    # take it from the window's middle so a bend's shared end points are
    # integrated with the segment they belong to.
    def integrand(s, segment):
        if mixed:
            physical=stock.trim_start_mm+s; original=stock.stock_length_mm-physical if stock.reverse else physical
            i=next((i for i in range(len(stock.stations)-1) if original<=stock.stations[i+1].s_mm),len(stock.stations)-2)
            a,b=stock.stations[i:i+2]; t=(original-a.s_mm)/(b.s_mm-a.s_mm)
            item,moment=_evaluate_blend(stock,segments,s,original,a,b,t,0.)
            area=item['section']['area_mm2']
            if segment['kind']=='line': return area
            dt=_mul(_cross(segment['normal'],item['tangent']),1/segment['radius_mm'])
            return area-_dot(dt,item['axis_u'])*moment[0]-_dot(dt,item['axis_v'])*moment[1]
        item=evaluate(s); section=item['section']; area=section['area_mm2']
        if section['kind']!='aero': return area
        moment=[0.,_teardrop(section['width_mm'],section['height_mm'],section['wall_mm'])[3]]
        if segment['kind']=='line': return area
        dt=_mul(_cross(segment['normal'],item['tangent']),1/segment['radius_mm'])
        return area-_dot(dt,item['axis_u'])*moment[0]-_dot(dt,item['axis_v'])*moment[1]
    volume=0.
    for a,b in zip(samples,samples[1:]):
        n=8; step=(b-a)/n
        segment=next((p for p in segments if (a+b)/2 <= p['s1_mm']),segments[-1])
        volume+=step/3*sum((1 if i in (0,n) else 4 if i%2 else 2)*integrand(a+i*step,segment) for i in range(n+1))
    section_kind = 'blend' if mixed else stock.stations[0].kind
    lost_intervals = (not mixed and within_stock and not stock.bends and section_kind in ('round', 'oval')
                      and not _material_intervals_preserved(stock, length, material_sections))
    exact_wall = None
    minimum_wall = None
    if not mixed and within_stock and envelope['reason'] != 'non_planar_path':
        if lost_intervals:
            bound, _ = _original_wall_limits(stock, length, max_extent)
            minimum_wall = bound if math.isfinite(bound) and bound >= sys.float_info.min else None
        else:
            minimum_wall = _minimum_section_wall(material_sections)
        shapes = [station['section'] for station in material_sections]
        # Original intervals remain distinct if reversed cut coordinates round
        # closely spaced source knots to the same resolved station.
        if (not lost_intervals and _cut_has_constant_section(stock, length)
                and all(section['kind'] in ('round', 'oval') and 'minimum_wall_exact_mm' in section
                           and all(section[k] == shapes[0][k] for k in ('kind', 'width_mm', 'height_mm', 'wall_mm'))
                           for section in shapes)):
            exact_wall = shapes[0]['minimum_wall_exact_mm']
    lateral_wall = None
    if mixed:
        pass
    elif stock.bends and envelope['reason'] is None:
        # Injective offsets on the tangent-ray extension are signed distances.
        # The 1-Lipschitz planar distance and fixed lateral coordinate together
        # give the same-section lower bound for every cross-station pair.
        lateral_wall = exact_wall
    elif within_stock and not stock.bends and not lost_intervals:
        lateral_wall = _straight_round_lateral_wall(material_sections)
    lateral_wall_bound = None
    if mixed:
        pass
    elif (envelope['reason'] is None and exact_wall is None
            and (lost_intervals or stock.bends or section_kind in ('rectangular', 'aero'))):
        lateral_wall_bound = _continuous_lateral_wall_bound(stock, length, points, max_extent)
    elif lateral_wall is None and minimum_wall is not None:
        lateral_wall_bound = _straight_elliptic_lateral_wall_bound(stock, length, minimum_wall, exact_wall)
    sampled_minimum = math.inf
    if mixed:
        for plane in [*material_sections, *sections]:
            section = plane['section']
            section['minimum_wall_sampled_mm'] = sampled_wall(section['outer'], section['inner'])
            sampled_minimum = min(sampled_minimum, section['minimum_wall_sampled_mm'])
    if declared.on_centreline():
        for plane in material_sections:
            at = plane['s_mm']/length
            match = next((c for c in declared.centreline_stations if abs(c.at*length-at*length) < 1e-9), None)
            plane['at'] = at
            plane['node'] = None if match is None else {0: 'start', 0.5: 'middle', 1: 'end'}.get(match.at, 'station')
    out = {'path':{'points':points,'segments':segments,'length_mm':length},'stations':material_sections,'sections':sections,
            'volume_mm3':volume,'volume_method':'composite Simpson integration of section area and curved-centroid Jacobian','volume_error_bound_mm3':None,
            'trim_start_mm':stock.trim_start_mm,'trim_end_mm':stock.stock_length_mm-stock.trim_start_mm-length,
            'source':stock.source,'self_intersection_status':'not_certified','continuous_envelope':envelope,
            'minimum_section_wall_bound_mm':minimum_wall,
            'minimum_lateral_wall_bound_mm':lateral_wall_bound,
            'minimum_lateral_wall_mm':lateral_wall,
            'minimum_section_wall_exact_mm':exact_wall,'warnings':['Generic study section; no vendor or manufacturing qualification.',
              'The continuous envelope result applies to the analytic sweep. The sampled loft is not certified.',
              'Rendered contours and curved loft planes are sampled approximations.']}
    out['join'] = _join_report(stock, length)
    out['station_reference'] = 'centreline' if declared.on_centreline() else 'stock'
    if mixed:
        out['minimum_section_wall_sampled_mm'] = sampled_minimum
        out['warnings'].append('Shape transitions are lofts between outlines sampled at 128 points; the polygons are the geometry.')
    if declared.material is not None:
        density = MATERIAL_DENSITY[declared.material]
        out['material'] = declared.material
        out['assumed_density_g_cm3'] = density
        out['estimated_mass_g'] = volume*density/1000
    return out
