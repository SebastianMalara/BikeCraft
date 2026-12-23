"""Parametric generic rear frame construction; dimensions are study geometry."""
import math
from typing import Annotated, Literal
from pydantic import BaseModel, ConfigDict, Field, StrictBool, field_validator, model_serializer, model_validator
from .catalog_stay import CatalogTube
from .saved_numbers import SavedNumber, SavedRange
from .stay_deformation import Deformation, validate_all as validate_deformations
from .stay_section import StaySection, apply as apply_section

class StrictModel(BaseModel):
    model_config=ConfigDict(extra='forbid', allow_inf_nan=False)

class DropoutHood(StrictModel):
    diameter_mm: float=Field(gt=2,lt=160)
    center_x_mm: float=Field(ge=-100,le=100)
    center_z_mm: float=Field(ge=-100,le=100)
    inward_limit_mm: float=Field(ge=-100,le=100)
    outward_limit_mm: float=Field(ge=-100,le=100)

    @field_validator('*',mode='before')
    @classmethod
    def strict_numbers(cls,value):
        if isinstance(value,bool) or not isinstance(value,(int,float)):
            raise ValueError('Dropout hood dimensions must be numeric')
        return value

    @model_validator(mode='after')
    def valid(self):
        if self.outward_limit_mm-self.inward_limit_mm <= .1:
            raise ValueError('Invalid dropout hood cylinder')
        return self

    def envelope(self,carrier,reference,sign):
        def point(offset):
            return [carrier[0]+self.center_x_mm,reference+sign*offset,carrier[2]+self.center_z_mm]
        return {'start_mm':point(self.inward_limit_mm),'end_mm':point(self.outward_limit_mm),
                'diameter_mm':self.diameter_mm}


MIN_PLATE_WEB_MM=2.0


class HangerArea(StrictModel):
    """Plate kept for a derailleur hanger on the drive plate (#239), axle-relative."""
    x_mm: Annotated[SavedNumber, SavedRange(-200, 200)]
    z_mm: Annotated[SavedNumber, SavedRange(-200, 200)]
    length_mm: Annotated[SavedNumber, SavedRange(2, 100)]
    height_mm: Annotated[SavedNumber, SavedRange(2, 100)]
    hole_diameter_mm: Annotated[SavedNumber, SavedRange(0, 200)] = 0

    @model_serializer(mode='wrap')
    def keep_declared_hole(self, handler):
        data = handler(self)
        if 'hole_diameter_mm' not in self.model_fields_set:
            data.pop('hole_diameter_mm', None)
        return data

    @model_validator(mode='after')
    def valid(self):
        if self.hole_diameter_mm>=min(self.length_mm,self.height_mm):
            raise ValueError('Invalid hanger area dimensions')
        return self


class FittingHole(StrictModel):
    x_mm: Annotated[SavedNumber, SavedRange(-200, 200)]
    z_mm: Annotated[SavedNumber, SavedRange(-200, 200)]
    diameter_mm: Annotated[SavedNumber, SavedRange(1, 30)]


class PlateFittings(StrictModel):
    """Optional hanger area and eyelet holes; the mirror of ``dropout_plate.rs``."""
    hanger: HangerArea | None = None
    eyelets: list[FittingHole] = Field(default_factory=list, max_length=4)

    @model_serializer(mode='wrap')
    def keep_declared_fittings(self, handler):
        data = handler(self)
        return {key: value for key, value in data.items() if key in self.model_fields_set}

    def empty(self):
        return self.hanger is None and not self.eyelets

    def holes(self,side):
        holes=[{'role':'eyelet','x_mm':e.x_mm,'z_mm':e.z_mm,'diameter_mm':e.diameter_mm} for e in self.eyelets]
        if side=='drive' and self.hanger is not None and self.hanger.hole_diameter_mm>0:
            h=self.hanger
            holes.append({'role':'hanger','x_mm':h.x_mm,'z_mm':h.z_mm,'diameter_mm':h.hole_diameter_mm})
        return holes

    def check(self,length,height,axle):
        h=self.hanger
        if h is not None and (abs(h.x_mm)+h.length_mm/2>length/2+1e-9 or abs(h.z_mm)+h.height_mm/2>height/2+1e-9):
            raise ValueError('Hanger area must lie on the dropout plate')
        for side in ('left','drive'):
            holes=self.holes(side)
            for i,a in enumerate(holes):
                r=a['diameter_mm']/2+MIN_PLATE_WEB_MM
                if abs(a['x_mm'])+r>length/2+1e-9 or abs(a['z_mm'])+r>height/2+1e-9:
                    raise ValueError('Fitting hole must lie inside the dropout plate')
                if math.hypot(a['x_mm'],a['z_mm'])<r+axle/2-1e-9:
                    raise ValueError('Fitting hole must clear the axle hole')
                if any(math.hypot(a['x_mm']-b['x_mm'],a['z_mm']-b['z_mm'])<r+b['diameter_mm']/2-1e-9 for b in holes[i+1:]):
                    raise ValueError('Fitting holes must not overlap')


def plate_holes(dropouts,side):
    """The holes of one resolved plate, axle first, in axle-relative plate coordinates."""
    holes=[{'role':'axle','x_mm':0.0,'z_mm':0.0,'diameter_mm':dropouts['axle_diameter_mm']}]
    if dropouts.get('fittings'):
        holes.extend(PlateFittings.model_validate(dropouts['fittings']).holes(side))
    return holes


class DropoutFlange(StrictModel):
    cylinder: DropoutHood
    center_angle_deg: float=Field(ge=-180,le=180,strict=True)
    sweep_deg: float=Field(gt=0,le=360,strict=True)
    wall_mm: float|None=Field(default=None,gt=0,strict=True,exclude_if=lambda value: value is None)

    @model_validator(mode='after')
    def valid(self):
        if self.wall_mm is not None and self.wall_mm >= self.cylinder.diameter_mm/2:
            raise ValueError('Dropout flange wall must be below its radius')
        return self


class Dropouts(StrictModel):
    mode: Literal['fixed','slider']='fixed'
    left_reference_y_mm: float=Field(default=67.5,gt=0,lt=200)
    drive_reference_y_mm: float=Field(default=-67.5,gt=-200,lt=0)
    plate_length_mm: float=Field(default=45,gt=5,lt=200)
    plate_height_mm: float=Field(default=30,gt=5,lt=200)
    plate_thickness_mm: float=Field(default=8,gt=0,lt=40)
    axle_diameter_mm: float=Field(default=12,gt=1,lt=40)
    hub_seat_diameter_mm: float|None=Field(default=None,gt=1,lt=100)
    slider_min_mm: float=Field(default=0,ge=-100,le=100)
    slider_max_mm: float=Field(default=0,ge=-100,le=100)
    slider_position_mm: float=Field(default=0,ge=-100,le=100)
    hoods: dict[Literal["left","drive"],DropoutHood]=Field(default_factory=dict,exclude_if=lambda value: not value)
    fittings: PlateFittings|None=Field(default=None,exclude_if=lambda value: value is None)
    @field_validator('*',mode='before')
    @classmethod
    def strict_numbers(cls,value,info):
        if info.field_name not in ('mode','hoods','fittings') and value is not None and (isinstance(value,bool) or not isinstance(value,(int,float))): raise ValueError('Dropout dimensions must be numeric')
        return value
    @model_validator(mode='after')
    def valid(self):
        if self.slider_min_mm>self.slider_max_mm or not self.slider_min_mm<=self.slider_position_mm<=self.slider_max_mm: raise ValueError('Slider position must lie within its travel')
        if self.mode=='fixed' and any(v!=0 for v in (self.slider_min_mm,self.slider_max_mm,self.slider_position_mm)): raise ValueError('Fixed dropout cannot have slider travel')
        if self.hub_seat_diameter_mm is not None and self.hub_seat_diameter_mm<=self.axle_diameter_mm+1e-8: raise ValueError('Hub seat diameter must exceed axle diameter')
        diameter=max(self.axle_diameter_mm,self.hub_seat_diameter_mm or 0)
        if diameter>=self.plate_height_mm or 2*max(abs(self.slider_min_mm),abs(self.slider_max_mm))+diameter>=self.plate_length_mm: raise ValueError('Axle slot must remain inside the plate')
        if self.fittings is not None:
            if self.mode!='fixed' or self.hub_seat_diameter_mm is not None: raise ValueError('Plate fittings require a fixed dropout plate without a hub recess')
            self.fittings.check(self.plate_length_mm,self.plate_height_mm,self.axle_diameter_mm)
        return self

class Bend(StrictModel):
    fraction: float=Field(gt=0,lt=1)
    offset_y_mm: float=Field(default=0,ge=-200,le=200)
    offset_z_mm: float=Field(default=0,ge=-200,le=200)
    radius_mm: float=Field(gt=0,le=2000)
    @field_validator('*',mode='before')
    @classmethod
    def strict_numbers(cls,v):
        if isinstance(v,bool) or not isinstance(v,(int,float)): raise ValueError('Bend dimensions must be numeric')
        return v

class StayHost(StrictModel):
    """Explicit attachment of a seat stay start to a modeled member of a seat-tube-less frame."""
    tube: str=Field(min_length=1,max_length=24)
    fraction: float=Field(ge=0,le=1,strict=True)


class Stay(StrictModel):
    diameter_mm: float=Field(gt=2,lt=80)
    wall_mm: float=Field(gt=0,lt=20)
    start_offset_mm: tuple[float,float,float]
    start_host: StayHost|None=Field(default=None,exclude_if=lambda value: value is None)
    start_at_seat_stay_joint: bool = Field(default=False, exclude_if=lambda value: not value)
    end_offset_mm: tuple[float,float,float]
    end_on_dropout: StrictBool=Field(default=False,exclude_if=lambda value: not value)
    bends: list[Bend]=Field(default_factory=list,max_length=3)
    catalog_tube: CatalogTube|None=Field(default=None,exclude_if=lambda value: value is None)
    dropout_flange: DropoutFlange|None=Field(default=None,exclude_if=lambda value: value is None)
    section: StaySection|None=Field(default=None,exclude_if=lambda value: value is None)
    deformations: list[Deformation]=Field(default_factory=list,exclude_if=lambda value: not value)
    @field_validator('diameter_mm','wall_mm',mode='before')
    @classmethod
    def numeric(cls,v):
        if isinstance(v,bool) or not isinstance(v,(int,float)): raise ValueError('Stay dimensions must be numeric')
        return v
    @field_validator('start_offset_mm','end_offset_mm',mode='before')
    @classmethod
    def vector(cls,v):
        if not isinstance(v,(list,tuple)) or len(v)!=3 or any(isinstance(x,bool) or not isinstance(x,(int,float)) or not math.isfinite(x) or abs(x)>500 for x in v): raise ValueError('Stay offsets must be finite XYZ vectors')
        return v
    @model_validator(mode='after')
    def valid(self):
        if 2*self.wall_mm>=self.diameter_mm: raise ValueError('Stay wall must be below its radius')
        if self.start_host is not None and any(v!=0 for v in self.start_offset_mm):
            raise ValueError('A stay with a start host must keep a zero start offset')
        if any(a.fraction>=b.fraction for a,b in zip(self.bends,self.bends[1:])): raise ValueError('Stay bends must be ordered')
        if self.catalog_tube is not None and self.bends: raise ValueError('A catalogue stay takes its bends from the catalogue shape')
        if self.section is not None: self.section.check_wall(self.wall_mm)
        validate_deformations(self.deformations)
        return self
    def envelope_mm(self):
        return self.diameter_mm if self.section is None else self.section.envelope()

class BridgeNutRecess(StrictModel):
    diameter_mm: float = Field(gt=0, le=60)
    depth_mm: float = Field(gt=0, le=30)
    side: Literal['positive', 'negative']


class Bridge(StrictModel):
    from_dropout_mm: float | None = Field(default=None, gt=0, le=1000, exclude_if=lambda v: v is None)
    axle_to_center_xz_mm: float | None = Field(default=None, gt=0, le=1000, exclude_if=lambda v: v is None)
    axle_to_hole_face_xz_mm: float | None = Field(default=None, gt=0, le=1000, exclude_if=lambda v: v is None)
    brake_hole_diameter_mm: float | None = Field(default=None, ge=1, le=30, exclude_if=lambda v: v is None)
    brake_nut_recess: BridgeNutRecess | None = Field(default=None, exclude_if=lambda v: v is None)
    locked_slider_reference_mm: float | None = Field(default=None, ge=-100, le=100, exclude_if=lambda v: v is None)
    drive_offset_mm: float = Field(default=0, ge=-500, le=500)
    diameter_mm: float = Field(ge=4, le=60)
    normal_diameter_mm: float | None = Field(default=None, ge=4, le=60, exclude_if=lambda v: v is None)
    wall_mm: float = Field(gt=0)
    rise_mm: float = Field(default=0, ge=-100, le=100)

    @model_validator(mode='after')
    def dimensions(self):
        minor = min(self.diameter_mm, self.normal_diameter_mm or self.diameter_mm)
        positions = (self.from_dropout_mm, self.axle_to_center_xz_mm, self.axle_to_hole_face_xz_mm)
        if (sum(value is not None for value in positions) != 1
                or self.axle_to_hole_face_xz_mm is not None and self.brake_hole_diameter_mm is None
                or self.locked_slider_reference_mm is not None and self.from_dropout_mm is not None
                or self.wall_mm >= minor / 2 or 0 < abs(self.rise_mm) < .01):
            raise ValueError('Invalid bridge dimensions')
        if (self.brake_hole_diameter_mm is not None
                and self.brake_hole_diameter_mm/2 + .05 >= self.diameter_mm/2 - self.wall_mm):
            raise ValueError('Bridge brake hole is too large for the radial bore')
        if recess := self.brake_nut_recess:
            if self.brake_hole_diameter_mm is None:
                raise ValueError('Bridge nut recess requires a through hole')
            if not self.brake_hole_diameter_mm + .1 < recess.diameter_mm < self.diameter_mm:
                raise ValueError('Bridge nut recess diameter must exceed the hole and fit the bridge')
            ratio = recess.diameter_mm / self.diameter_mm
            sag = (self.normal_diameter_mm or self.diameter_mm)/2 * (1 - math.sqrt(1 - ratio**2))
            if not sag + .02 < recess.depth_mm < self.wall_mm - .02:
                raise ValueError('Bridge nut recess needs a complete seat within one wall')
        return self


KICKSTAND_MIN_WEB_MM=2.0
KICKSTAND_MARGIN_MM=6.0


class KickstandPlate(StrictModel):
    """A generic kickstand plate between the chain stays (#246); the mirror of ``kickstand_plate.rs``."""
    front_edge_mm: SavedNumber
    hole_spacing_mm: SavedNumber
    hole_diameter_mm: SavedNumber
    thickness_mm: SavedNumber
    length_mm: SavedNumber | None = None

    @model_serializer(mode='wrap')
    def keep_declared_length(self, handler):
        data = handler(self)
        if 'length_mm' not in self.model_fields_set:
            data.pop('length_mm', None)
        return data

    @model_validator(mode='after')
    def valid(self):
        if not 0<self.front_edge_mm<=1000:
            raise ValueError('Kickstand plate station must lie along the chain stays')
        if not (10<=self.hole_spacing_mm<=80 and 3<=self.hole_diameter_mm<=12 and 1<=self.thickness_mm<=12):
            raise ValueError('Invalid kickstand plate dimensions')
        if self.length_mm is not None and not (self.length_mm>=self.min_length()-1e-9 and self.length_mm<=200):
            raise ValueError('Kickstand plate is too short for its hole pair')
        return self

    def min_length(self):
        return self.hole_spacing_mm+self.hole_diameter_mm+2*KICKSTAND_MIN_WEB_MM

    def length(self):
        if self.length_mm is not None:
            return self.length_mm
        return float(math.ceil(self.hole_spacing_mm+self.hole_diameter_mm+2*KICKSTAND_MARGIN_MM))


def _station(stay, station):
    """Point and unit tangent (towards the dropout) ``station`` mm along a resolved stay."""
    length=stay['length_mm']
    def at(s):
        s=min(max(s,0.0),length)
        segment=next(segment for segment in stay['segments'] if s<=segment['s1_mm'])
        return _path_point(segment,(s-segment['s0_mm'])/(segment['s1_mm']-segment['s0_mm']))
    step=min(.5,length/4)
    return at(station),_unit(_sub(at(station+step),at(station-step)))


def resolve_kickstand_plate(spec,stays,bb):
    left,drive=stays['chain_left'],stays['chain_drive']
    length=spec.length()
    middle=spec.front_edge_mm+length/2
    if spec.front_edge_mm+length>=min(left['length_mm'],drive['length_mm']):
        raise ValueError('Kickstand plate must lie along the chain stays')
    l,tl=_station(left,middle)
    d,td=_station(drive,middle)
    across=_sub(l,d)
    width=_norm(across)
    if across[1]<=0 or width/2<spec.hole_diameter_mm/2+KICKSTAND_MIN_WEB_MM:
        raise ValueError('Chain stays are too close at the kickstand plate station')
    y_axis=_mul(across,1/width)
    mean=_add(tl,td)
    x_axis=_unit(_sub(_mul(y_axis,_dot(mean,y_axis)),mean))
    normal=_cross(x_axis,y_axis)
    center=_mul(_add(l,d),.5)
    holes=[{'x_mm':x,'y_mm':0.0,'diameter_mm':spec.hole_diameter_mm,'center_mm':_add(center,_mul(x_axis,x))}
           for x in (spec.hole_spacing_mm/2,-spec.hole_spacing_mm/2)]
    return {'front_edge_mm':spec.front_edge_mm,'station_mm':middle,'center_mm':center,'x_axis':x_axis,'y_axis':y_axis,
            'normal':normal,'length_mm':length,'width_mm':width,'thickness_mm':spec.thickness_mm,
            'hole_spacing_mm':spec.hole_spacing_mm,'hole_diameter_mm':spec.hole_diameter_mm,'holes':holes,
            'attachments_mm':{'left':l,'drive':d},
            'bb_to_center_xz_mm':math.hypot(center[0]-bb[0],center[2]-bb[2]),
            'asymmetric':abs(l[0]-d[0])>.5 or abs(l[2]-d[2])>.5,
            'note':'Generic kickstand plate: hole pair at a common spacing, not certified for any kickstand standard'}


class RearTriangle(StrictModel):
    dropouts: Dropouts
    stays: dict[Literal['chain_left','chain_drive','seat_left','seat_drive'],Stay]
    bridges: dict[Literal['chain_bridge', 'seat_bridge'], Bridge] = Field(default_factory=dict, exclude_if=lambda value: not value)
    # Declared intent of #136/#137; only edits read it, the solve never does.
    chain_stays_per_side: StrictBool = Field(default=False, exclude_if=lambda value: not value)
    seat_stays_per_side: StrictBool = Field(default=False, exclude_if=lambda value: not value)
    kickstand_plate: KickstandPlate | None = Field(default=None, exclude_if=lambda value: value is None)
    @model_validator(mode='after')
    def valid(self):
        if set(self.stays)!={'chain_left','chain_drive','seat_left','seat_drive'}: raise ValueError('Four stays are required')
        d=self.dropouts
        for role,stay in self.stays.items():
            if stay.start_host is not None and role.startswith('chain_') and stay.start_host.tube != 'bb_shell':
                raise ValueError(f'{role}: A chain stay can declare a start host only on bb_shell')
            x,y,z=stay.end_offset_mm
            side, outward = ('left',y) if role.endswith('_left') else ('drive',-y)
            in_outline = abs(x)<d.plate_length_mm/2 and abs(z)<d.plate_height_mm/2
            plate = in_outline and 0<=outward<=d.plate_thickness_mm
            if stay.end_on_dropout and (d.mode != 'fixed' or d.hub_seat_diameter_mm is not None or not plate):
                raise ValueError(f'{role}: Declared dropout endpoint requires a fixed plate without a hub recess and an endpoint on the plate')
            hood = stay.dropout_flange.cylinder if stay.dropout_flange else d.hoods.get(side)
            if not plate and not (hood and hood.inward_limit_mm<=outward<=hood.outward_limit_mm
                                  and math.hypot(x-hood.center_x_mm,z-hood.center_z_mm)<hood.diameter_mm/2):
                reason = ('Stay endpoint must lie within the dropout plate or declared hood' if hood else
                          'Stay endpoint must lie within the dropout thickness' if in_outline else
                          'Stay endpoint must lie on the dropout plate')
                raise ValueError(f'{role}: {reason}')
            nearest=max(-d.slider_max_mm,min(-d.slider_min_mm,x))
            if plate and math.hypot(x-nearest,z)<=d.axle_diameter_mm/2+1e-8: raise ValueError(f'{role}: Stay endpoint must not lie in the axle slot')
        return self


def defaults(spec):
    from .geometry import seat_points, sub, top_seat_joint
    dx, _, dz = (0, 0, 0) if spec.seat_stay_drop else sub(top_seat_joint(spec), seat_points(spec)[0])
    offsets={'chain_left':[-15,spec.bb_width/2-8,0], 'chain_drive':[-15,-(spec.bb_width/2-8),0],
             'seat_left':[dx,spec.seat_od/2,dz], 'seat_drive':[dx,-spec.seat_od/2,dz]}
    ref=spec.rear_old/2
    return RearTriangle(dropouts=Dropouts(left_reference_y_mm=ref,drive_reference_y_mm=-ref),
        stays={key:Stay(diameter_mm=19 if key.startswith('chain') else 16,wall_mm=.9 if key.startswith('chain') else .8,
                        start_offset_mm=value,end_offset_mm=[18,0,0],
                        start_at_seat_stay_joint=bool(spec.seat_stay_drop and key.startswith('seat'))) for key,value in offsets.items()})


def _add(a,b): return [x+y for x,y in zip(a,b)]
def _sub(a,b): return [x-y for x,y in zip(a,b)]
def _mul(a,k): return [x*k for x in a]
def _dot(a,b): return sum(x*y for x,y in zip(a,b))
def _cross(a,b): return [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]
def _norm(a): return math.sqrt(_dot(a,a))
def _unit(a):
    n=_norm(a)
    if n<1e-8: raise ValueError('Degenerate stay path')
    return _mul(a,1/n)


def resolve_stay(spec,start,end,side=1):
    catalog=None
    bends=spec.bends
    if spec.catalog_tube is not None:
        from .catalog_stay import fit
        bends,catalog=fit(spec.catalog_tube,list(start),list(end),side)
    chord=_sub(end,start)
    points=[start]+[_add(_add(start,_mul(chord,b.fraction)),[0,b.offset_y_mm,b.offset_z_mm]) for b in bends]+[end]
    directions=[_unit(_sub(b,a)) for a,b in zip(points,points[1:])]
    fillets=[]
    for i,bend in enumerate(bends):
        if bend.radius_mm<=spec.envelope_mm()/2+1e-8: raise ValueError('Stay bend radius is too small for its section')
        a,b=directions[i:i+2];normal=_cross(a,b);sine=_norm(normal)
        if sine<1e-8: raise ValueError('Stay bend has no definable angle')
        normal=_mul(normal,1/sine);angle=math.atan2(sine,_dot(a,b));distance=bend.radius_mm*math.tan(angle/2)
        if not math.isfinite(distance): raise ValueError('Invalid stay bend angle')
        entry=_sub(points[i+1],_mul(a,distance));exit=_add(points[i+1],_mul(b,distance));center=_add(entry,_mul(_cross(normal,a),bend.radius_mm))
        fillets.append((entry,exit,center,normal,angle,distance))
    for i,(a,b) in enumerate(zip(points,points[1:])):
        before=fillets[i-1][5] if i else 0;after=fillets[i][5] if i<len(fillets) else 0
        if before+after>=_norm(_sub(b,a))-1e-7: raise ValueError('Stay bends overlap or leave no tangent length')
    segments=[];current=start;s=0.
    for i,(entry,exit,center,normal,angle,_) in enumerate(fillets):
        length=_norm(_sub(entry,current));segments.append({'kind':'line','start_mm':current,'end_mm':entry,'s0_mm':s,'s1_mm':s+length});s+=length
        length=bends[i].radius_mm*angle;segments.append({'kind':'arc','start_mm':entry,'end_mm':exit,'center_mm':center,'normal':normal,'radius_mm':bends[i].radius_mm,'angle_rad':angle,'s0_mm':s,'s1_mm':s+length});s+=length;current=exit
    length=_norm(_sub(end,current));segments.append({'kind':'line','start_mm':current,'end_mm':end,'s0_mm':s,'s1_mm':s+length});s+=length
    resolved = _circular_path(segments, spec.diameter_mm, spec.wall_mm)
    if spec.section is not None or spec.deformations:
        # A round stay with deformations (#167) is pressed from its round section.
        section = spec.section or StaySection(stations=[{'from_tip_mm': 0., 'side_mm': spec.diameter_mm,
                                                         'plan_mm': spec.diameter_mm}])
        apply_section(resolved, section, spec.wall_mm,
                      spec.catalog_tube.tip_cut_mm if spec.catalog_tube is not None else 0., spec.deformations)
    envelope = _stay_envelope(segments, spec.envelope_mm())
    witness = (_stay_wall_intersection(segments, spec.diameter_mm, spec.wall_mm)
               if envelope['status'] == 'inconclusive' and spec.section is None else None)
    return {**resolved, 'points': points, 'self_intersection_status': 'overlap' if witness else 'not_certified',
            **({'self_intersection_witness': witness} if witness else {}), 'continuous_envelope': envelope,
            **({'catalog_tube': catalog} if catalog else {})}


def _arc_radial(segment, angle):
    radial = _sub(segment['start_mm'], segment['center_mm'])
    return _add(_mul(radial, math.cos(angle)), _mul(_cross(segment['normal'], radial), math.sin(angle)))


def _path_point(segment, fraction):
    if segment['kind'] == 'arc':
        return _add(segment['center_mm'], _arc_radial(segment, segment['angle_rad'] * fraction))
    return _add(segment['start_mm'], _mul(_sub(segment['end_mm'], segment['start_mm']), fraction))


def _stay_wall_intersection(segments, diameter, wall):
    """Witness strictly interior intersection of two nonparallel annular sections.

    A finite station search proves only positive cases. Near-parallel planes and
    tangencies are deliberately excluded rather than inferred from tolerance.
    """
    outer, inner, margin = diameter / 2, diameter / 2 - wall, 1e-5
    radius = min((s['radius_mm'] for s in segments if s['kind'] == 'arc'), default=None)
    if radius is None:
        return None
    length = segments[-1]['s1_mm']
    local_limit = math.pi * radius

    def section(s):
        segment = next((p for p in segments if s <= p['s1_mm']), segments[-1])
        if min(abs(s-segment['s0_mm']), abs(segment['s1_mm']-s)) < margin:
            return None
        f = (s-segment['s0_mm']) / (segment['s1_mm']-segment['s0_mm'])
        point = _path_point(segment, f)
        tangent = (_unit(_cross(segment['normal'], _arc_radial(segment, segment['angle_rad']*f)))
                   if segment['kind'] == 'arc' else _unit(_sub(segment['end_mm'], segment['start_mm'])))
        return point, tangent

    samples = [(length*i/50, section(length*i/50)) for i in range(1, 50)]
    for i, (s, first) in enumerate(samples):
        if first is None:
            continue
        p, a = first
        for t, second in samples[i+1:]:
            if second is None or t-s <= local_limit:
                continue
            q, b = second
            n = _cross(a, b)
            n2 = _dot(n, n)
            if n2 < 1e-8:
                continue
            direction = _mul(n, 1/math.sqrt(n2))
            line = _add(p, _mul(_cross(n, a), _dot(b, _sub(q, p))/n2))
            ranges = []
            for center in (p, q):
                delta = _sub(center, line)
                station = _dot(delta, direction)
                distance = _norm(_sub(delta, _mul(direction, station)))
                if distance >= outer - margin:
                    break
                high = math.sqrt(outer**2-distance**2)
                low = math.sqrt(max(0, inner**2-distance**2))
                ranges.append([(station-high, station-low), (station+low, station+high)])
            if len(ranges) != 2:
                continue
            for a0, a1 in ranges[0]:
                for b0, b1 in ranges[1]:
                    lo, hi = max(a0,b0), min(a1,b1)
                    if hi-lo <= 2*margin:
                        continue
                    witness = _add(line, _mul(direction, (lo+hi)/2))
                    radial = [_norm(_sub(witness, center)) for center in (p,q)]
                    plane_errors = [abs(_dot(_sub(witness, center), tangent))
                                    for center, tangent in ((p,a),(q,b))]
                    correction = 2*sum(plane_errors)/math.sqrt(n2)
                    if all(error < 1e-7 for error in plane_errors) and all(inner+margin+correction < r < outer-margin-correction for r in radial):
                        return {'stations_mm':[s,t], 'point_mm':witness, 'radial_mm':radial}
    return None


def _stay_envelope(segments, diameter):
    def report(reason=None, intervals=None):
        return {'status':'separated' if reason is None else 'inconclusive',
                'method':'curvature_and_distance_bounds', 'reason':reason, 'intervals_mm':intervals}

    epsilon = 1e-7
    radius = min((s['radius_mm'] for s in segments if s['kind'] == 'arc'), default=None)
    if radius is None:
        return report()
    length = segments[-1]['s1_mm']
    # Over short arcs, projection on the midpoint tangent separates the normal disks.
    local_limit = math.pi * radius - epsilon

    def center(s):
        segment = next((p for p in segments if s <= p['s1_mm']), segments[-1])
        return _path_point(segment, (s - segment['s0_mm']) / (segment['s1_mm'] - segment['s0_mm']))

    pending = [((0., length), (0., length))]
    examined = 0
    while pending:
        a, b = pending.pop()
        if b[1] - a[0] <= local_limit:
            continue
        examined += 1
        sa, sb = a[1] - a[0], b[1] - b[0]
        m, n = a[0] + sa / 2, b[0] + sb / 2
        distance = _norm(_sub(center(m), center(n)))
        if distance - (sa + sb) / 2 > diameter + epsilon:
            continue
        if n - m > local_limit and distance <= diameter + epsilon:
            return report('envelopes_may_overlap', [list(a), list(b)])
        if max(sa, sb) <= 0.01 or examined >= 8192:
            return report('subdivision_limit', [list(a), list(b)])
        if sa >= sb:
            pending.extend((((m, a[1]), b), ((a[0], m), b)))
        else:
            pending.extend(((a, (n, b[1])), (a, (b[0], n))))
    return report()


def _circular_path(segments, diameter, wall):
    sections=[]
    def append(point,tangent,s_mm):
        reference=[0,1,0] if abs(tangent[1])<.9 else [0,0,1]
        axis_u=_unit(_cross(reference,tangent));axis_v=_cross(tangent,axis_u)
        sections.append({'s_mm':s_mm,'origin_mm':point,'tangent':tangent,'axis_u':axis_u,'axis_v':axis_v})
    for segment in segments:
        if segment['kind']=='line':
            t=_unit(_sub(segment['end_mm'],segment['start_mm']))
            if not sections: append(segment['start_mm'],t,segment['s0_mm'])
            length=segment['s1_mm']-segment['s0_mm'];count=max(1,math.ceil(length/2))
            for i in range(1,count+1): append(_add(segment['start_mm'],_mul(_sub(segment['end_mm'],segment['start_mm']),i/count)),t,segment['s0_mm']+length*i/count)
        else:
            normal=segment['normal'];length=segment['s1_mm']-segment['s0_mm'];count=max(1,math.ceil(length/2))
            if not sections:
                append(segment['start_mm'], _unit(_cross(normal, _sub(segment['start_mm'], segment['center_mm']))), segment['s0_mm'])
            for i in range(1,count+1):
                r=_arc_radial(segment, segment['angle_rad']*i/count)
                append(_add(segment['center_mm'],r),_unit(_cross(normal,r)),segment['s0_mm']+length*i/count)
    if len(sections)>5000: raise ValueError('Stay needs too many section planes')
    return {'start_mm':segments[0]['start_mm'],'end_mm':segments[-1]['end_mm'],'diameter_mm':diameter,'wall_mm':wall,
            'segments':segments,'samples':[v['origin_mm'] for v in sections],'sections':sections,
            'length_mm':segments[-1]['s1_mm'],
            'sample_max_interval_mm':max(b['s_mm']-a['s_mm'] for a,b in zip(sections,sections[1:]))}


def _from_dropout(stay, distance):
    station = stay['length_mm'] - distance
    if distance <= 0 or station <= 0:
        raise ValueError('Bridge attachment lies outside the stay')
    segment = next(segment for segment in stay['segments'] if station <= segment['s1_mm'])
    return _path_point(segment, (station - segment['s0_mm']) / (segment['s1_mm'] - segment['s0_mm']))


def _bridge_segment(spec, left, drive, carrier, station):
    start = _from_dropout(drive, station + spec.drive_offset_mm)
    end = _from_dropout(left, station)
    chord = _sub(end, start)
    length = _norm(chord)
    if chord[1] <= 0 or length <= max(spec.diameter_mm, spec.normal_diameter_mm or spec.diameter_mm):
        raise ValueError('Bridge needs separated left and drive attachment points')
    segment = {'kind': 'line', 'start_mm': start, 'end_mm': end, 's0_mm': 0, 's1_mm': length}
    rise = abs(spec.rise_mm)
    if rise:
        if rise >= length / 2:
            raise ValueError('Bridge rise must be less than half its span')
        midpoint = _add(start, _mul(chord, .5))
        axis = _mul(chord, 1 / length)
        radial = [midpoint[0] - carrier[0], 0, midpoint[2] - carrier[2]]
        direction = _mul(_unit(_sub(radial, _mul(axis, _dot(radial, axis)))), math.copysign(1, spec.rise_mm))
        radius = length * length / (8 * rise) + rise / 2
        angle = 4 * math.atan(2 * rise / length)
        segment.update(kind='arc', center_mm=_add(midpoint, _mul(direction, rise - radius)),
                       normal=_unit(_cross(direction, axis)), radius_mm=radius, angle_rad=angle,
                       s1_mm=radius * angle)
    return segment


def _bridge_axes(segment, carrier, point):
    if segment['kind'] == 'arc':
        radial = _unit(_sub(point, segment['center_mm']))
        tangent = _cross(segment['normal'], radial)
    else:
        tangent = _unit(_sub(segment['end_mm'], segment['start_mm']))
        center = _path_point(segment, .5)
        direction = [center[0] - carrier[0], 0, center[2] - carrier[2]]
        projected = _sub(direction, _mul(tangent, _dot(direction, tangent)))
        reference = [0, 1, 0] if abs(tangent[1]) < .9 else [0, 0, 1]
        radial = _unit(projected if _norm(projected) >= 1e-8 else _cross(reference, tangent))
    return radial, _cross(tangent, radial)


def _axle_bridge_station(spec, left, drive, carrier, reference):
    low = max(0, -spec.drive_offset_mm) + 1e-7
    high = min(left['length_mm'], drive['length_mm'] - spec.drive_offset_mm) - 1e-7
    if high <= low:
        raise ValueError('Bridge axle distance is unreachable on these stays')

    target = spec.axle_to_center_xz_mm or spec.axle_to_hole_face_xz_mm

    def residual(station):
        try:
            segment = _bridge_segment(spec, left, drive, carrier, station)
            point = _path_point(segment, .5)
            if spec.axle_to_hole_face_xz_mm is not None:
                _, axis = _bridge_axes(segment, carrier, point)
                point = _add(point, _mul(axis, (spec.normal_diameter_mm or spec.diameter_mm) / 2))
        except ValueError:
            return None
        return math.hypot(point[0] - reference[0], point[2] - reference[2]) - target

    count = max(1, math.ceil(high - low))
    previous = None
    for i in range(count + 1):
        station = low + (high - low) * i / count
        error = residual(station)
        if error is not None:
            if abs(error) <= 1e-8:
                return station
            if previous and (previous[1] < 0) != (error < 0):
                a, first = previous
                b = station
                for _ in range(48):
                    mid = (a + b) / 2
                    value = residual(mid)
                    if value is None:
                        break
                    if abs(value) <= 1e-8:
                        return mid
                    if (value < 0) == (first < 0):
                        a = mid
                    else:
                        b = mid
        previous = (station, error) if error is not None else None
    raise ValueError('Bridge axle distance is unreachable on these stays')


def _resolve_bridge(spec, left, drive, carrier, axle):
    station = spec.from_dropout_mm
    if station is None:
        reference = axle if spec.locked_slider_reference_mm is None else [
            carrier[0] - spec.locked_slider_reference_mm, 0, axle[2]]
        station = _axle_bridge_station(spec, left, drive, carrier, reference)
    segment = _bridge_segment(spec, left, drive, carrier, station)
    center = _path_point(segment, .5)
    result = _circular_path([segment], spec.diameter_mm, spec.wall_mm)
    if spec.normal_diameter_mm is not None:
        for section in result['sections']:
            section['axis_u'], section['axis_v'] = _bridge_axes(segment, carrier, section['origin_mm'])
        result['normal_diameter_mm'] = spec.normal_diameter_mm
    if spec.brake_hole_diameter_mm is not None:
        _, axis = _bridge_axes(segment, carrier, center)
        half = (spec.normal_diameter_mm or spec.diameter_mm) / 2
        start, end = _sub(center, _mul(axis, half)), _add(center, _mul(axis, half))
        result['brake_hole'] = {'diameter_mm': spec.brake_hole_diameter_mm, 'center_mm': center, 'axis': axis,
                                'start_face_mm': start, 'end_face_mm': end,
                                'axle_to_face_xz_mm': math.hypot(end[0] - axle[0], end[2] - axle[2])}
        if recess := spec.brake_nut_recess:
            outward = axis if recess.side == 'positive' else _mul(axis, -1)
            floor = _add(center, _mul(outward, half - recess.depth_mm))
            result['brake_hole']['nut_recess'] = {
                **recess.model_dump(), 'axis':outward, 'floor_center_mm':floor,
                'mouth_center_mm':_add(center, _mul(outward, half)),
                'axle_to_floor_xz_mm':math.hypot(floor[0]-axle[0], floor[2]-axle[2]),
            }
    return {**result, 'center_mm': center, 'from_dropout_mm': station,
            'axle_to_center_xz_mm': math.hypot(center[0] - axle[0], center[2] - axle[2])}


def interface_check(hole,wheel_axle):
    return {'axle_hole_diameter_mm':hole,'wheel_axle_diameter_mm':wheel_axle,
            'axle_status':'unknown' if wheel_axle is None else 'diameter_mismatch' if wheel_axle>hole+1e-6 else 'diameter_only',
            'hub_seat_fit':'unknown',
            'note':'Diameter comparison only; axle standard, threads and hub endcap fit are not certified.'}


def resolve_dropouts(d,rear_axle,rear_old):
    """Resolve declared dropout plates independently of any stay bodies."""
    carrier=[rear_axle[0]+d.slider_position_mm,0,rear_axle[2]]
    depths={'left':rear_old/2-d.left_reference_y_mm,'drive':rear_old/2+d.drive_reference_y_mm}
    if d.hub_seat_diameter_mm is not None and any(x>=d.plate_thickness_mm-1e-8 for x in depths.values()):
        raise ValueError('Hub seat recess exceeds dropout thickness')
    dropouts={'carrier_origin_mm':carrier,'rear_axle_mm':rear_axle,'old_mm':rear_old,
              'left_reference_y_mm':d.left_reference_y_mm,'drive_reference_y_mm':d.drive_reference_y_mm,
              'reference_spacing_mm':d.left_reference_y_mm-d.drive_reference_y_mm,
              'slider_position_mm':d.slider_position_mm,'slider_min_mm':d.slider_min_mm,'slider_max_mm':d.slider_max_mm,
              'mode':d.mode,'plate_length_mm':d.plate_length_mm,'plate_height_mm':d.plate_height_mm,
              'plate_thickness_mm':d.plate_thickness_mm,'axle_diameter_mm':d.axle_diameter_mm,
              'hub_seat_diameter_mm':d.hub_seat_diameter_mm,'hub_seat_status':'unknown' if d.hub_seat_diameter_mm is None else 'declared_not_certified',
              'hub_seat_recess_depth_mm':{side:max(0,depth) if d.hub_seat_diameter_mm is not None else None for side,depth in depths.items()},
              'hub_seat_plane_gap_mm':{side:max(0,-depth) for side,depth in depths.items()}}
    dropouts['interface_check']=interface_check(d.axle_diameter_mm,None)
    if d.hoods:
        envelopes={}
        for side,hood in d.hoods.items():
            reference,sign=(d.left_reference_y_mm,1) if side=='left' else (d.drive_reference_y_mm,-1)
            envelopes[side]=hood.envelope(carrier,reference,sign)
        dropouts['hood_envelopes']=envelopes
    if d.fittings is not None and not d.fittings.empty():
        fittings = {}
        if d.fittings.hanger is not None:
            hanger = d.fittings.hanger.model_dump(mode='json')
            hanger['hole_diameter_mm'] = d.fittings.hanger.hole_diameter_mm
            fittings['hanger'] = hanger
        if d.fittings.eyelets:
            fittings['eyelets'] = [hole.model_dump(mode='json') for hole in d.fittings.eyelets]
        dropouts['fittings'] = fittings
    return dropouts


def resolve(spec,bb,seat_top,rear_axle,rear_old, *, seat_joint=None, seat_shift=(0, 0, 0)):
    d=spec.dropouts
    dropouts=resolve_dropouts(d,rear_axle,rear_old)
    carrier=dropouts['carrier_origin_mm']
    depths={'left':rear_old/2-d.left_reference_y_mm,'drive':rear_old/2+d.drive_reference_y_mm}
    stays={}
    for role,stay in spec.stays.items():
        if stay.start_host is not None:
            raise ValueError(f'{role}: The Python reference does not resolve stay start hosts')
        left=role.endswith('_left')
        base=bb if role.startswith('chain_') else (
            seat_joint if stay.start_at_seat_stay_joint else _add(seat_top, seat_shift))
        if d.hub_seat_diameter_mm is not None:
            depth=depths['left' if left else 'drive']; x,y,z=stay.end_offset_mm
            outward=y if left else -y
            nearest=max(-d.slider_max_mm,min(-d.slider_min_mm,x))
            if depth>0 and outward<=depth+1e-8 and math.hypot(x-nearest,z)<=d.hub_seat_diameter_mm/2+1e-8:
                raise ValueError(f'{role}: Stay endpoint falls within the declared hub seat recess')
        ref=[carrier[0],d.left_reference_y_mm if left else d.drive_reference_y_mm,carrier[2]]
        try:
            stays[role]=resolve_stay(stay,_add(base,stay.start_offset_mm),_add(ref,stay.end_offset_mm),1 if left else -1)
        except ValueError as exc:
            raise ValueError(f'{role}: {exc}') from exc
        if flange := stay.dropout_flange:
            stays[role]['dropout_flange']={**flange.cylinder.envelope(carrier,ref[1],1 if left else -1),
                                         'center_angle_deg':flange.center_angle_deg,'sweep_deg':flange.sweep_deg}
            if flange.wall_mm is not None:
                stays[role]['dropout_flange']['wall_mm']=flange.wall_mm
    flanges=[stay.dropout_flange for stay in spec.stays.values() if stay.dropout_flange]
    result = {'dropouts':dropouts,'stays':stays,'warnings':['Generic initial face positions are assumptions, not a dropout-standard inference.',
      'Generic rear triangle and dropouts are study geometry; no manufacturer interface, brake or strength qualification.',
      'Dropout reference planes and OLD are separately declared; no hub compatibility is certified.',
      'The stay envelope report concerns the analytic path. Sampled lofts and complete component clearance are not certified.',
      *(['Dropout hood cylinders are miter study envelopes; CAD plates and clearance exclude their material.']
        if d.hoods or any(flange.wall_mm is None for flange in flanges) else []),
      *(['Declared flange walls are separate CAD solids. Clearance checks exclude the flanges.']
        if any(flange.wall_mm is not None for flange in flanges) else [])]}
    if spec.bridges:
        result['bridges'] = {}
        for role, bridge in sorted(spec.bridges.items()):
            prefix = role.split('_', 1)[0]
            try:
                result['bridges'][role] = _resolve_bridge(bridge, stays[prefix + '_left'], stays[prefix + '_drive'], carrier, rear_axle)
            except ValueError as exc:
                raise ValueError(f'{role}: {exc}') from exc
        result['warnings'].insert(4, 'Bridge tubes are uncoped stock envelopes between stay centerlines. Their ends and joint overlap require trimming.')
    if spec.kickstand_plate is not None:
        try:
            plate=resolve_kickstand_plate(spec.kickstand_plate,stays,bb)
        except ValueError as exc:
            raise ValueError(f'kickstand_plate: {exc}') from exc
        if plate['asymmetric']:
            result['warnings'].append('The chain stays are not mirrored at the kickstand plate station: the plate spans unequal attachment points.')
        result['kickstand_plate']=plate
    return result
