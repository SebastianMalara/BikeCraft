"""Declared mass inventory. No study CAD volume or inferred center is used."""
import math
from typing import Any, Literal
from pydantic import Field, StrictInt, field_validator, model_validator
from .models import StrictModel


class Material(StrictModel):
    name: str = Field(min_length=1, max_length=120)
    density_g_cm3: float = Field(ge=1e-6, le=100)
    density_uncertainty_g_cm3: float | None = Field(default=None, ge=0, le=100)
    source: str = Field(min_length=1, max_length=500)

    @field_validator('density_g_cm3','density_uncertainty_g_cm3', mode='before')
    @classmethod
    def no_bool(cls,v):
        if isinstance(v,bool): raise ValueError('Numeric value cannot be boolean')
        return v

    @model_validator(mode='after')
    def check(self):
        if not self.name.strip() or not self.source.strip(): raise ValueError('Material name and source are required')
        if self.density_uncertainty_g_cm3 is not None and self.density_uncertainty_g_cm3 > self.density_g_cm3: raise ValueError('Density uncertainty exceeds density')
        return self


class MassRecord(StrictModel):
    basis: Literal['measured','declared','calculated']
    source: str = Field(min_length=1,max_length=500)
    quantity: StrictInt = Field(default=1, ge=1, le=1000)
    variant: str | None = Field(default=None,max_length=120)
    mass_g: float | None = Field(default=None, ge=1e-6, le=10000000)
    mass_uncertainty_g: float | None = Field(default=None, ge=0, le=10000000)
    volume_mm3: float | None = Field(default=None, ge=1e-6, le=1000000000)
    volume_uncertainty_mm3: float | None = Field(default=None, ge=0, le=1000000000)
    volume_source: str | None = Field(default=None,max_length=500)
    volume_basis: Literal['qualified_physical','proxy'] | None = None
    material: Material | None = None
    center_mm: tuple[float,float,float] | None = None
    center_basis: Literal['measured','declared','assumed'] | None = None
    center_source: str | None = Field(default=None,max_length=500)
    center_uncertainty_mm: tuple[float,float,float] | None = None
    component_snapshot: dict[str, Any] | None = None

    @field_validator('mass_g','mass_uncertainty_g','volume_mm3','volume_uncertainty_mm3',mode='before')
    @classmethod
    def no_bool(cls,v):
        if isinstance(v,bool): raise ValueError('Numeric value cannot be boolean')
        return v

    @field_validator('center_mm','center_uncertainty_mm',mode='before')
    @classmethod
    def no_bool_vector(cls,v):
        if isinstance(v,(list,tuple)) and any(isinstance(x,bool) for x in v): raise ValueError('Coordinates cannot be boolean')
        return v

    @model_validator(mode='after')
    def valid(self):
        if not self.source.strip(): raise ValueError('Mass source is required')
        if self.variant is not None and not self.variant.strip(): raise ValueError('Variant must be nonblank')
        if self.basis=='calculated':
            if self.mass_g is not None or self.mass_uncertainty_g is not None: raise ValueError('Calculated mass cannot be entered directly')
            if self.volume_mm3 is None or self.volume_basis!='qualified_physical' or not (self.volume_source or '').strip() or self.material is None:
                raise ValueError('Calculated mass requires an externally qualified physical volume, material and sources')
            if self.volume_uncertainty_mm3 is not None and self.volume_uncertainty_mm3>self.volume_mm3: raise ValueError('Volume uncertainty exceeds volume')
        elif any(v is not None for v in (self.volume_mm3,self.volume_uncertainty_mm3,self.volume_source,self.volume_basis,self.material)):
            raise ValueError('Volume and material apply only to calculated mass')
        if self.mass_uncertainty_g is not None and (self.mass_g is None or self.mass_uncertainty_g>self.mass_g): raise ValueError('Invalid mass uncertainty')
        if self.center_mm is None:
            if any(v is not None for v in (self.center_basis,self.center_source,self.center_uncertainty_mm)): raise ValueError('Center information requires a center')
        elif self.center_basis is None or not (self.center_source or '').strip(): raise ValueError('Center requires basis and source')
        if self.center_mm is not None and any(not math.isfinite(v) or abs(v)>1000000 for v in self.center_mm): raise ValueError('Center is out of bounds')
        if self.center_uncertainty_mm is not None and any(not math.isfinite(v) or v<0 or v>1000000 for v in self.center_uncertainty_mm): raise ValueError('Center uncertainty is out of bounds')
        return self


class Load(StrictModel):
    id: str = Field(min_length=1,max_length=100)
    label: str = Field(min_length=1,max_length=200)
    category: Literal['rider','cargo','extra_component']
    record: MassRecord
    @model_validator(mode='after')
    def valid(self):
        if not self.id.strip() or not self.label.strip(): raise ValueError('Load id and label are required')
        if self.record.component_snapshot is not None: raise ValueError('Loads do not use component snapshots')
        return self


class GroundUncertainty(StrictModel):
    front_axle_xz_mm: tuple[float, float]
    rear_axle_xz_mm: tuple[float, float]
    front_radius_mm: float = Field(ge=0, le=500)
    rear_radius_mm: float = Field(ge=0, le=500)
    source: str = Field(min_length=1, max_length=500)

    @field_validator('front_axle_xz_mm', 'rear_axle_xz_mm', 'front_radius_mm', 'rear_radius_mm', mode='before')
    @classmethod
    def no_bool(cls, value):
        items = value if isinstance(value, (list, tuple)) else (value,)
        if any(isinstance(item, bool) for item in items):
            raise ValueError('Numeric value cannot be boolean')
        return value

    @model_validator(mode='after')
    def valid(self):
        if not self.source.strip() or any(not 0 <= value <= 500 for value in
                                          (*self.front_axle_xz_mm, *self.rear_axle_xz_mm)):
            raise ValueError('Invalid ground support uncertainty or source')
        return self


class MassProperties(StrictModel):
    components: dict[str,MassRecord] = Field(default_factory=dict)
    loads: list[Load] = Field(default_factory=list,max_length=100)
    ground_uncertainty: GroundUncertainty | None = Field(default=None, exclude_if=lambda value: value is None)
    @model_validator(mode='after')
    def valid(self):
        if len(self.components)>100: raise ValueError('Too many component records')
        if any(not key.strip() or len(key)>100 or item.quantity!=1 for key,item in self.components.items()): raise ValueError('Modeled component records require quantity 1 and a valid id')
        ids=[load.id for load in self.loads]
        if len(ids)!=len(set(ids)) or set(ids)&(set(self.components)|set(ALL_IDS)): raise ValueError('Load ids must be unique and distinct from component ids')
        return self


ALL_IDS=('frame','front_wheel','rear_wheel','fork','headset','spacers','stem','handlebar','seatpost','saddle','crankset','cassette','pedal_left','pedal_right','rear_derailleur','front_derailleur')
LABELS={'frame':'Frame','front_wheel':'Front wheel','rear_wheel':'Rear wheel','fork':'Fork','headset':'Headset','spacers':'Spacers','stem':'Stem','handlebar':'Handlebar','seatpost':'Seatpost','saddle':'Saddle','crankset':'Crankset','cassette':'Cassette','pedal_left':'Left pedal','pedal_right':'Right pedal','front_brake':'Front brake','rear_brake':'Rear brake','rear_derailleur':'Rear derailleur','front_derailleur':'Front derailleur and mount','accessory_mounts':'Accessory mounts and equipment','fender_set':'Fenders and stays','frame_pump':'Frame pump','rear_rack':'Rear rack'}


def modeled_ids(document):
    ids=['frame','front_wheel','rear_wheel']
    if document.front_end is not None:
        ids+=['fork','headset']
        if document.front_end.spacer_stack_mm > 0: ids.append('spacers')
        ids+=['stem','handlebar']
    if document.seating is not None:
        if document.seating.independent_fit_datum is None: ids.append('seatpost')
        ids.append('saddle')
    if document.drivetrain is not None:
        ids+=['crankset','cassette','pedal_left','pedal_right']
        if document.drivetrain.rear_derailleur is not None: ids.append('rear_derailleur')
        if document.drivetrain.front_derailleur is not None: ids.append('front_derailleur')
    if document.brakes:
        ids.extend(f'{side}_brake' for side in ('front', 'rear') if getattr(document.brakes, side))
    if document.accessories: ids.append('accessory_mounts')
    if document.fenders and (document.fenders.front or document.fenders.rear): ids.append('fender_set')
    if document.pump: ids.append('frame_pump')
    if document.rack: ids.append('rear_rack')
    if document.cables:
        from .cables import cable_parts
        ids.extend(key for key, _ in cable_parts(document.cables.model_dump()))
    return ids


def snapshot(document, identifier):
    data=document.model_dump(mode='json')
    geometry=dict(data['frame']['geometry']); geometry.pop('name',None)
    result={'geometry':geometry,'wheels':data['wheels'],
            'generator_revisions':{'geometry':'0.4.0','wheels':'0.1.0'}}
    if identifier in ('fork','headset','spacers','stem','handlebar'):
        result['front_end']=data['front_end']; result['generator_revisions']['front_end']='0.2.0'
    if identifier in ('seatpost','saddle'):
        result['seating']=data['seating']; result['generator_revisions']['seating']='0.3.0'
    if identifier in ('crankset','cassette','pedal_left','pedal_right'):
        result['drivetrain'] = {key: value for key, value in data['drivetrain'].items() if key not in ('sizing', 'rear_derailleur', 'front_derailleur', 'pedal_fit')}
        result['generator_revisions']['drivetrain'] = '0.1.0'
    if identifier == 'front_derailleur':
        drive = data['drivetrain']
        result['front_derailleur'] = {
            'pose': drive['front_derailleur'], 'chain_pitch_mm': drive['chain_pitch_mm'],
            'chainrings': drive['chainrings'], 'selected_chainring': drive['selected_chainring'],
        }
        result['generator_revisions']['front_derailleur'] = '0.1.0'
    if identifier == 'rear_derailleur':
        drive = data['drivetrain']
        result['rear_derailleur'] = {
            'pose': drive['rear_derailleur'], 'chain_pitch_mm': drive['chain_pitch_mm'],
            'cog': drive['cassette'][drive['selected_cog']],
        }
        result['generator_revisions']['rear_derailleur'] = '0.1.0'
    if identifier in ('front_brake', 'rear_brake'):
        result['brake'] = data['brakes'][identifier.removesuffix('_brake')]
        result['generator_revisions']['brakes'] = '0.2.0'
    if identifier == 'accessory_mounts':
        result['accessories'] = data['accessories']
        if any(mount['tube'].startswith('fork_') for mount in data['accessories']):
            result['front_end'] = data['front_end']
        result['generator_revisions']['accessories'] = '0.1.0'
    if identifier == 'fender_set':
        result['fenders'] = data['fenders']
        result['generator_revisions']['fenders'] = '0.1.0'
    if identifier == 'frame_pump':
        result['pump'] = data['pump']
        result['generator_revisions']['pump'] = '0.1.0'
    if identifier == 'rear_rack':
        result['rack'] = data['rack']
        result['generator_revisions']['rack'] = '0.1.0'
    if identifier.startswith('cable_'):
        from .cables import cable_snapshot
        result['cable'] = cable_snapshot(data, identifier)
        result['generator_revisions']['cables'] = '0.1.0'
    return result


def apply_changes(document, changes):
    if not isinstance(changes,dict) or set(changes)-{'components','loads','reconfirm_components','ground_uncertainty'}: raise ValueError('Invalid mass properties changes')
    data=(document.mass_properties or MassProperties()).model_dump(mode='json')
    patch=changes.get('components',{})
    if not isinstance(patch,dict): raise ValueError('Components must be an object')
    valid=set(modeled_ids(document))
    for identifier, record in patch.items():
        if identifier not in valid: raise ValueError('Only currently modeled components can be edited')
        if record is None:
            data['components'].pop(identifier,None); continue
        if not isinstance(record,dict): raise ValueError('Mass record must be an object or null')
        record=dict(record); record.pop('component_snapshot',None)
        parsed=MassRecord.model_validate(record).model_dump(mode='json')
        previous=data['components'].get(identifier)
        old={k:v for k,v in previous.items() if k!='component_snapshot'} if previous else None
        if old != {k:v for k,v in parsed.items() if k!='component_snapshot'}:
            parsed['component_snapshot']=snapshot(document,identifier)
        else: parsed['component_snapshot']=previous['component_snapshot']
        data['components'][identifier]=parsed
    if 'loads' in changes: data['loads']=changes['loads']
    if 'ground_uncertainty' in changes: data['ground_uncertainty']=changes['ground_uncertainty']
    reconfirm=changes.get('reconfirm_components',[])
    if not isinstance(reconfirm,list) or any(not isinstance(x,str) for x in reconfirm) or len(reconfirm)!=len(set(reconfirm)):
        raise ValueError('Invalid reconfirm list')
    for identifier in reconfirm:
        if identifier not in valid or identifier not in data['components']: raise ValueError('Reconfirm requires an existing modeled component record')
        data['components'][identifier]['component_snapshot']=snapshot(document,identifier)
    return MassProperties.model_validate(data)


def _unit_mass(record):
    if record.basis != 'calculated': return record.mass_g
    return record.volume_mm3 * record.material.density_g_cm3 / 1000


def _interval(record):
    if record.basis == 'calculated':
        if record.volume_uncertainty_mm3 is None or record.material.density_uncertainty_g_cm3 is None: return None
        v,u=record.volume_mm3,record.volume_uncertainty_mm3
        d,du=record.material.density_g_cm3,record.material.density_uncertainty_g_cm3
        return [(v-u)*(d-du)/1000*record.quantity,(v+u)*(d+du)/1000*record.quantity]
    if record.mass_g is None or record.mass_uncertainty_g is None: return None
    return [(record.mass_g-record.mass_uncertainty_g)*record.quantity,(record.mass_g+record.mass_uncertainty_g)*record.quantity]


def _row(identifier,label,category,record,status):
    unit = _unit_mass(record) if record is not None else None
    current=status=='current'
    return {'id':identifier,'label':label,'category':category,'variant':record.variant if record else None,
            'quantity':record.quantity if record else 1,'status':status,
            'record':record.model_dump(mode='json') if record else None,'unit_mass_g':unit,
            'known_mass_g':unit*record.quantity if current and unit is not None else 0.,
            'mass_interval_g':_interval(record) if current and record else None,
            'center_mm':list(record.center_mm) if current and record and record.center_mm is not None else None}


def _product(a,b):
    values=[x*y for x in a for y in b]
    return [min(values),max(values)]


def _add(a, b):
    return [a[0]+b[0], a[1]+b[1]]


def _subtract(a, b):
    return [a[0]-b[1], a[1]-b[0]]


def _square(interval):
    lo, hi = interval
    ends = [lo*lo, hi*hi]
    return [0 if lo <= 0 <= hi else min(ends), max(ends)]


def _reciprocal(interval):
    lo, hi = interval
    return [1/hi, 1/lo]


def _support_bounds(geometry, wheels, uncertainty):
    def around(value, tolerance):
        return [value-tolerance, value+tolerance]

    def axle(side):
        x, _, z = geometry['points'][side+'_axle']
        ux, uz = getattr(uncertainty, side+'_axle_xz_mm')
        return [around(x,ux), around(z,uz)]

    def radius(side):
        wheel = getattr(wheels, side)
        return around(wheel.tire_bsd_mm/2+wheel.tire_height_mm, getattr(uncertainty, side+'_radius_mm'))

    front, rear = axle('front'), axle('rear')
    rf, rr = radius('front'), radius('rear')
    if rf[0] <= 0 or rr[0] <= 0:
        return None, 'possible_nonpositive_radius'
    dx, dz = _subtract(front[0], rear[0]), _subtract(front[1], rear[1])
    if dx[0] <= 0:
        return None, 'possible_reversed_axles'
    delta = _subtract(rf, rr)
    distance_squared = _add(_square(dx), _square(dz))
    tangent_squared = _subtract(distance_squared, _square(delta))
    if tangent_squared[0] <= 1e-12:
        return None, 'possible_invalid_tangent'
    base = [math.sqrt(v) for v in tangent_squared]
    inverse_distance = _reciprocal(distance_squared)
    cs = _product(_add(_product(base,dx),_product(delta,dz)),inverse_distance)
    sn = _product(_subtract(_product(delta,dx),_product(base,dz)),inverse_distance)
    cs, sn = ([max(-1,v[0]), min(1,v[1])] for v in (cs,sn))
    return (rear, base, cs, sn), None


def _group(rows):
    known=sum(row['known_mass_g'] for row in rows)
    missing=sum(row['status']!='current' or row['unit_mass_g'] is None for row in rows)
    stale=sum(row['status']=='stale' for row in rows)
    complete=missing==0
    mass=known if complete else None
    intervals=[row['mass_interval_g'] for row in rows]
    mass_interval=[sum(v[0] for v in intervals),sum(v[1] for v in intervals)] if complete and all(v is not None for v in intervals) else None
    center=None; center_interval=None
    if complete and known>0 and all(row['center_mm'] is not None for row in rows):
        center=[sum(row['known_mass_g']*row['center_mm'][i] for row in rows)/known for i in range(3)]
        if mass_interval is not None and mass_interval[0]>0 and all(row['record']['center_uncertainty_mm'] is not None for row in rows):
            center_interval=[]
            for i in range(3):
                terms=[]
                for row in rows:
                    c=row['center_mm'][i]; u=row['record']['center_uncertainty_mm'][i]
                    terms.append(_product(row['mass_interval_g'],[c-u,c+u]))
                numerator=[sum(term[0] for term in terms),sum(term[1] for term in terms)]
                center_interval.append(_product(numerator,[1/mass_interval[1],1/mass_interval[0]]))
    eligible=[row for row in rows if row['status']=='current' and row['unit_mass_g'] is not None]
    basis={key:sum(row['known_mass_g'] for row in eligible if row['record']['basis']==key)
           for key in ('measured','declared','calculated')}
    return {'known_mass_g':known,'mass_g':mass,'mass_interval_g':mass_interval,
            'center_of_mass_mm':center,'center_of_mass_interval_mm':center_interval,
            'missing_count':missing,'stale_count':stale,'basis_subtotals_g':basis,
            'missing_center_count':sum(row['center_mm'] is None for row in eligible),
            'assumed_center_count':sum(row['center_mm'] is not None and row['record']['center_basis']=='assumed' for row in eligible),
            'unknown_mass_uncertainty_count':sum(row['mass_interval_g'] is None for row in eligible),
            'unknown_center_uncertainty_count':sum(row['center_mm'] is not None and row['record']['center_uncertainty_mm'] is None for row in eligible)}


def resolve_mass_properties(document, geometry):
    properties=document.mass_properties or MassProperties()
    ids=modeled_ids(document); inventory=[]
    if any(load.id in {'accessory_mounts', 'fender_set', 'frame_pump', 'rear_rack'} and load.id in ids for load in properties.loads):
        raise ValueError('Load ids must be unique and distinct from component ids')
    for identifier in ids:
        record=properties.components.get(identifier)
        status='missing' if record is None else 'current' if record.component_snapshot==snapshot(document,identifier) else 'stale'
        inventory.append(_row(identifier,LABELS.get(identifier,identifier),'bike',record,status))
    orphans=[_row(key,LABELS.get(key,key),'bike',record,'orphan') for key,record in sorted(properties.components.items()) if key not in ids]
    loads=[_row(load.id,load.label,load.category,load.record,'current') for load in properties.loads]
    bike=inventory+[row for row in loads if row['category']=='extra_component']
    rider=[row for row in loads if row['category']=='rider']; cargo=[row for row in loads if row['category']=='cargo']
    groups={'bike':_group(bike),'rider':_group(rider),'cargo':_group(cargo),'combined':_group(bike+rider+cargo)}
    total=groups['combined']; ground=None
    uncertainty = properties.ground_uncertainty
    support, support_reason = _support_bounds(geometry,document.wheels,uncertainty) if uncertainty else (None,None)
    if total['mass_g'] is not None and total['mass_g']>0 and total['center_of_mass_mm'] is not None:
        theta=math.radians(geometry['ground_pitch_deg']); sn,cs=math.sin(theta),math.cos(theta)
        x,_,z=total['center_of_mass_mm']; x_ground=x*cs-z*sn
        rear=-geometry['ground_metrics']['rear_center_ground_mm']; front=geometry['ground_metrics']['front_center_ground_mm']; wheelbase=front-rear
        if wheelbase>1e-9:
            fraction=(x_ground-rear)/wheelbase
            front_g=total['mass_g']*fraction; rear_g=total['mass_g']-front_g
            fi=ri=None
            if (total['mass_interval_g'] is not None and total['center_of_mass_interval_mm'] is not None
                and support_reason is None):
                bounds = total['center_of_mass_interval_mm']
                if support:
                    rear_bounds, base, cos_bounds, sin_bounds = support
                    xb = _product(_subtract(bounds[0],rear_bounds[0]),cos_bounds)
                    zb = _product(_subtract(bounds[2],rear_bounds[1]),sin_bounds)
                    fractions = _product(_subtract(xb,zb),_reciprocal(base))
                else:
                    xb=_product(bounds[0],[cs,cs]); zb=_product(bounds[2],[-sn,-sn])
                    fractions=[(xb[0]+zb[0]-rear)/wheelbase,(xb[1]+zb[1]-rear)/wheelbase]
                fi=[v*9.80665/1000 for v in _product(total['mass_interval_g'],fractions)]
                ri=[v*9.80665/1000 for v in _product(total['mass_interval_g'],[1-fractions[1],1-fractions[0]])]
            ground={'front_load_N':front_g*9.80665/1000,'rear_load_N':rear_g*9.80665/1000,
                    'front_mass_equivalent_g':front_g,'rear_mass_equivalent_g':rear_g,
                    'front_load_interval_N':fi,'rear_load_interval_N':ri,'outside_support':not rear<=x_ground<=front}
    return {'inventory':inventory,'orphan_components':orphans,'loads':loads,'groups':groups,'ground_loads':ground,
            **({'ground_support':{'status':'bounded' if support else 'indeterminate',
                                  'reason':support_reason, 'wheelbase_interval_mm':support[1] if support else None,
                                  'uncertainty':uncertainty.model_dump(mode='json')}} if uncertainty else {}),
            'warnings':['Totals cover only the listed inventory and loads; unlisted parts are not certified complete.',
                        'Qualified physical volume is an external assertion; study CAD proxy volumes are not accepted.',
                        'Intervals are conservative bounds, not statistical confidence intervals.',
                        'Assumed centers are estimates and are not verified measurements.',
                        'Ground-load intervals include the declared axle and tire-radius bounds. Other geometry is held fixed.'
                        if uncertainty else 'Frame geometry, wheel radii and ground contacts are held fixed; their uncertainties are not propagated.']}
