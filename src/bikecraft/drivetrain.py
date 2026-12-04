"""Generic drivetrain envelopes and gearing; not manufacturer fit data."""
import math
from typing import Literal
from pydantic import Field, StrictBool, StrictInt, field_validator, model_validator
from .models import StrictModel
from .drive_sizing import DriveSizing, resolve_sizing
from .rear_derailleur import RearDerailleurSpec, resolve_rear_derailleur
from .front_derailleur import FrontDerailleurSpec, resolve_front_derailleur
from .pedal_fit import PedalFit, resolve_pedal_fit


class ChainringBoltHeads(StrictModel):
    count: StrictInt = Field(ge=2, le=8)
    bolt_circle_mm: float = Field(ge=.1, le=200)
    head_diameter_mm: float = Field(ge=.1, le=30)
    inward_projection_mm: float = Field(ge=.1, le=30)
    phase_offset_deg: float = Field(default=0, ge=-360, le=360)

    @field_validator('bolt_circle_mm', 'head_diameter_mm', 'inward_projection_mm', 'phase_offset_deg', mode='before')
    @classmethod
    def no_bool(cls, value):
        if isinstance(value, bool):
            raise ValueError('Bolt head dimensions must not be boolean')
        return value

    @model_validator(mode='after')
    def separate_heads(self):
        if self.head_diameter_mm + 1e-9 >= self.bolt_circle_mm * math.sin(math.pi/self.count):
            raise ValueError('Adjacent chainring bolt heads overlap or touch')
        return self


class SprocketSpec(StrictModel):
    teeth: StrictInt = Field(ge=8, le=100)
    chainline_mm: float = Field(ge=0, lt=150)
    thickness_mm: float = Field(gt=0, lt=20)

    outer_diameter_mm: float | None = Field(default=None, gt=0, le=1200, exclude_if=lambda value: value is None)
    bolt_heads: ChainringBoltHeads | None = Field(default=None, exclude_if=lambda value: value is None)

    @field_validator('chainline_mm', 'thickness_mm', 'outer_diameter_mm', mode='before')
    @classmethod
    def no_bool(cls, value):
        if isinstance(value, bool): raise ValueError('Dimensions must not be boolean')
        return value


def _chainrings():
    return [SprocketSpec(teeth=40,chainline_mm=47.5,thickness_mm=3), SprocketSpec(teeth=24,chainline_mm=42.5,thickness_mm=3)]


def _cassette():
    return [SprocketSpec(teeth=t,chainline_mm=c,thickness_mm=2)
            for t,c in zip((11,13,15,17,19,21,24,28,32,36),(58,54,50,46,42,38,34,30,26,22))]


class InternalDrive(StrictModel):
    id: str
    gear_index: StrictInt | None = Field(default=None, ge=0, exclude_if=lambda value: value is None)


class DrivetrainFrameFit(StrictModel):
    rear_dropout: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_axle: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_axle_diameter_mm: float | None = Field(default=None, gt=0, exclude_if=lambda value: value is None)
    rear_torque_reaction: str | None = Field(default=None, exclude_if=lambda value: value is None)
    gearbox_mount: str | None = Field(default=None, exclude_if=lambda value: value is None)
    gearbox_clearance_verified: StrictBool | None = Field(default=None, exclude_if=lambda value: value is None)
    gearbox_stock_sprocket: StrictBool | None = Field(default=None, exclude_if=lambda value: value is None)
    drive_line: Literal['chain', 'belt'] | None = Field(default=None, exclude_if=lambda value: value is None)


class DrivetrainCatalogSelection(StrictModel):
    internal_drive: InternalDrive | None = Field(default=None, exclude_if=lambda value: value is None)
    front_derailleur_id: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_derailleur_id: str | None = Field(default=None, exclude_if=lambda value: value is None)
    front_derailleur_mount: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_derailleur_mount: str | None = Field(default=None, exclude_if=lambda value: value is None)
    front_clamp_diameter_mm: float | None = Field(default=None, gt=0, exclude_if=lambda value: value is None)
    frame_fit: DrivetrainFrameFit | None = Field(default=None, exclude_if=lambda value: value is None)


def catalog_component(kind, component_id):
    from .catalog import load_catalog
    catalog = load_catalog()
    record = next((r for r in catalog['components']
                   if r['kind'] == kind and r['id'] == component_id), None)
    if record is None:
        raise ValueError(f'Unknown {kind} catalog reference: {component_id}')
    if fields := record.get('unofficial_values'):
        sources = {source['id']: source for source in catalog['sources'] if source.get('official') is False}
        for evidence in fields.values():
            for citation in evidence['citations']:
                citation['source'] = sources[citation['source_id']]
    return record


def internal_gearing(selection):
    if selection is None or selection.internal_drive is None:
        return None, [1.0], 0
    drive = selection.internal_drive
    record = catalog_component('internal_drive', drive.id)
    ratios = record['drivetrain'].get('ratios', [])
    if drive.gear_index is not None and drive.gear_index >= len(ratios):
        raise ValueError('Selected internal gear index is out of range')
    if record['drivetrain'].get('ratio_convention') == 'input_over_output':
        ratios = [1 / ratio for ratio in ratios]
    return record, ratios, drive.gear_index or 0


class DrivetrainSpec(StrictModel):
    crank_length_mm: float = Field(default=170, gt=50, lt=260)
    q_factor_mm: float = Field(default=150, gt=40, lt=300)
    crank_arm_width_mm: float = Field(default=25, gt=5, lt=80)
    crank_arm_thickness_mm: float = Field(default=15, gt=2, lt=50)
    spindle_diameter_mm: float = Field(default=24, gt=5, lt=50)
    crank_phase_deg: float = Field(default=0, ge=-360, le=360)
    chain_pitch_mm: float = Field(default=12.7, gt=5, lt=30)
    sizing: DriveSizing | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_derailleur: RearDerailleurSpec | None = Field(default=None, exclude_if=lambda value: value is None)
    front_derailleur: FrontDerailleurSpec | None = Field(default=None, exclude_if=lambda value: value is None)
    pedal_fit: PedalFit | None = Field(default=None, exclude_if=lambda value: value is None)
    catalog: DrivetrainCatalogSelection | None = Field(default=None, exclude_if=lambda value: value is None)
    chainrings: list[SprocketSpec] = Field(default_factory=_chainrings, min_length=1, max_length=3)
    cassette: list[SprocketSpec] = Field(default_factory=_cassette, min_length=1, max_length=14)
    selected_chainring: StrictInt = Field(default=0, ge=0)
    selected_cog: StrictInt = Field(default=4, ge=0)
    cadence_rpm: float = Field(default=90, ge=0, le=300)
    pedal_length_mm: float = Field(default=90, gt=20, lt=200)
    pedal_width_mm: float = Field(default=90, gt=20, lt=200)
    pedal_thickness_mm: float = Field(default=18, gt=5, lt=80)

    @field_validator('*', mode='before')
    @classmethod
    def no_boolean_numbers(cls, value):
        if isinstance(value, bool): raise ValueError('Drivetrain numbers must not be boolean')
        return value

    @model_validator(mode='after')
    def check_geometry(self):
        if self.selected_chainring >= len(self.chainrings) or self.selected_cog >= len(self.cassette):
            raise ValueError('Selected chainring or cog index is out of range')
        if any(cog.bolt_heads is not None for cog in self.cassette):
            raise ValueError('Bolt heads are supported only on chainrings')
        for sprockets in (self.chainrings, self.cassette):
            for i, a in enumerate(sprockets):
                if (a.outer_diameter_mm is not None
                    and a.outer_diameter_mm + 1e-9 < self.chain_pitch_mm/math.sin(math.pi/a.teeth)):
                    raise ValueError('Sprocket outer diameter must cover its pitch circle')
                if any(abs(a.chainline_mm-b.chainline_mm) < (a.thickness_mm+b.thickness_mm)/2
                       for b in sprockets[i+1:]):
                    raise ValueError('Sprocket envelopes overlap axially')
        if self.q_factor_mm <= 2*self.crank_arm_thickness_mm:
            raise ValueError('Q factor is too small for the crank envelopes')
        return self


def resolve_drivetrain(spec, geometry, frame):
    rear=geometry['points']['rear_axle']; radius=frame.rear_bsd/2+frame.rear_tire_height
    def pitch_radius(teeth): return spec.chain_pitch_mm/(2*math.sin(math.pi/teeth))
    ring_centers=[[0,-part.chainline_mm,0] for part in spec.chainrings]
    cog_centers=[[rear[0],-part.chainline_mm,rear[2]] for part in spec.cassette]
    primitives=[{'id':'spindle','kind':'cylinder','start_mm':[0,-(spec.q_factor_mm-spec.crank_arm_thickness_mm)/2,0],
                 'end_mm':[0,(spec.q_factor_mm-spec.crank_arm_thickness_mm)/2,0],'diameter_mm':spec.spindle_diameter_mm}]
    outer_envelopes = []
    for prefix,parts,centers in [('chainring',spec.chainrings,ring_centers),('cog',spec.cassette,cog_centers)]:
        for index,(part,center) in enumerate(zip(parts,centers)):
            outer=pitch_radius(part.teeth)
            primitives.append({'id':f'{prefix}_{index}','kind':'annulus','center_mm':center,'axis':[0,1,0],
                               'outer_radius_mm':outer,'inner_radius_mm':.55*outer,'thickness_mm':part.thickness_mm})
            if part.outer_diameter_mm is not None:
                outer_envelopes.append({'id':f'{prefix}_{index}_outer','kind':'axial_cylinder',
                    'center_mm':center,'radius_mm':part.outer_diameter_mm/2,'thickness_mm':part.thickness_mm})
    bolt_sweeps = []
    for index, ring in enumerate(spec.chainrings):
        heads = ring.bolt_heads
        if heads is None:
            continue
        face_y = -ring.chainline_mm + ring.thickness_mm/2
        tip_y = face_y + heads.inward_projection_mm
        bolt_radius, head_radius = heads.bolt_circle_mm/2, heads.head_diameter_mm/2
        for bolt in range(heads.count):
            angle = math.radians(spec.crank_phase_deg + heads.phase_offset_deg + 360*bolt/heads.count)
            x, z = bolt_radius*math.cos(angle), bolt_radius*math.sin(angle)
            primitives.append({'id':f'chainring_bolt_{index}_{bolt}','kind':'cylinder',
                               'start_mm':[x,face_y,z],'end_mm':[x,tip_y,z],'diameter_mm':heads.head_diameter_mm})
        bolt_sweeps.append({'id':f'chainring_{index}_bolt_sweep','kind':'annulus',
                            'center_mm':[0,(face_y+tip_y)/2,0],'inner_radius_mm':bolt_radius-head_radius,
                            'outer_radius_mm':bolt_radius+head_radius,'thickness_mm':heads.inward_projection_mm})
    phase=math.radians(spec.crank_phase_deg); base=[math.cos(phase),0,math.sin(phase)]; mounts={}
    for side,sign in [('left',1),('right',-1)]:
        direction=[-v for v in base] if side=='left' else base
        normal=[-direction[2],0,direction[0]]
        mount=[direction[0]*spec.crank_length_mm,sign*spec.q_factor_mm/2,direction[2]*spec.crank_length_mm]
        mounts[side]=mount
        primitives.append({'id':'crank_'+side,'kind':'oriented_box',
          'center_mm':[mount[0]/2,sign*(spec.q_factor_mm/2-spec.crank_arm_thickness_mm/2),mount[2]/2],
          'x_axis':direction,'y_axis':[0,1,0],'z_axis':normal,
          'dimensions_mm':[spec.crank_length_mm,spec.crank_arm_thickness_mm,spec.crank_arm_width_mm]})
        primitives.append({'id':'pedal_'+side,'kind':'oriented_box',
          'center_mm':[mount[0],mount[1]+sign*spec.pedal_width_mm/2,mount[2]],
          'x_axis':[1,0,0],'y_axis':[0,1,0],'z_axis':[0,0,1],
          'dimensions_mm':[spec.pedal_length_mm,spec.pedal_width_mm,spec.pedal_thickness_mm]})
    record, ratios, gear = internal_gearing(spec.catalog)
    combinations = []
    selected = None
    for i, ring in enumerate(spec.chainrings):
        for j, cog in enumerate(spec.cassette):
            for g, internal_ratio in enumerate(ratios):
                ratio = ring.teeth / cog.teeth * internal_ratio
                rollout = 2 * math.pi * radius * ratio
                combination = {'chainring_index': i, 'cog_index': j, 'ratio': ratio, 'rollout_mm': rollout,
                               'gear_inches': 2 * radius / 25.4 * ratio, 'gain_ratio': radius / spec.crank_length_mm * ratio,
                               'speed_kph': rollout * spec.cadence_rpm * 60 / 1e6}
                if record:
                    combination.update(internal_gear_index=g, internal_ratio=internal_ratio)
                    if record.get('unofficial_values', {}).get('drivetrain.ratios', {}).get('note_only') is False:
                        combination['internal_ratio_provenance'] = 'third_party'
                if (i, j, g) == (spec.selected_chainring, spec.selected_cog, gear):
                    selected = combination
                combinations.append(combination)
    ring=spec.chainrings[spec.selected_chainring]; cog=spec.cassette[spec.selected_cog]
    offset=ring.chainline_mm-cog.chainline_mm
    distance=math.hypot(rear[0],rear[2]); r1=pitch_radius(ring.teeth); r2=pitch_radius(cog.teeth); diff=r1-r2
    length=None
    if abs(offset)<=1e-6 and distance>abs(diff):
        length=2*math.sqrt(distance*distance-diff*diff)+math.pi*(r1+r2)+2*diff*math.asin(diff/distance)
    derailleur = {}
    if record:
        from .drivetrain_catalog import internal_drive as internal_fit
        derailleur['catalog'] = {'internal_drive': internal_fit(
            record, spec.catalog.frame_fit, frame, spec.chainrings, spec.cassette, spec.selected_cog, bool(ratios),
        )}
    if spec.catalog:
        from .drivetrain_catalog import derailleur as derailleur_fit
        for kind in ('front_derailleur', 'rear_derailleur'):
            if (component_id := getattr(spec.catalog, f'{kind}_id')) is not None:
                component = catalog_component(kind, component_id)
                mount = getattr(spec.catalog, f'{kind}_mount')
                diameter = spec.catalog.front_clamp_diameter_mm if kind == 'front_derailleur' else None
                derailleur.setdefault('catalog', {})[kind] = derailleur_fit(
                    component, mount, diameter, spec.chainrings, spec.cassette,
                )
    if spec.rear_derailleur is not None:
        pose, solids = resolve_rear_derailleur(spec.rear_derailleur,
            ring_centers[spec.selected_chainring], cog_centers[spec.selected_cog], r1, r2, pitch_radius)
        derailleur['rear_derailleur'] = pose
        primitives.extend(solids)
    if spec.front_derailleur is not None:
        pose, solids = resolve_front_derailleur(spec.front_derailleur, geometry, frame.seat_od,
            spec.chainrings, spec.selected_chainring, pitch_radius)
        derailleur['front_derailleur'] = pose
        primitives.extend(solids)
    if spec.pedal_fit is not None:
        fit, solids = resolve_pedal_fit(spec.pedal_fit, mounts, spec.pedal_width_mm, spec.pedal_thickness_mm)
        derailleur['pedal_fit'] = fit
        primitives.extend(solids)
    return {**derailleur, **({'sprocket_outer_envelopes':outer_envelopes} if outer_envelopes else {}),
            **({'chainring_bolt_sweeps':bolt_sweeps} if bolt_sweeps else {}),
            'parameters':spec.model_dump(mode='json'),
            'datums':{'bb_origin':[0,0,0],'spindle_axis':[0,1,0],'rear_axle':rear,
                      'chainring_centers':ring_centers,'cog_centers':cog_centers,
                      'pedal_mount_left':mounts['left'],'pedal_mount_right':mounts['right']},
            'primitives':primitives,
            'metrics':{'selected':selected,'combinations':combinations,
                       'chainring_pitch_radii_mm':[pitch_radius(x.teeth) for x in spec.chainrings],
                       'cog_pitch_radii_mm':[pitch_radius(x.teeth) for x in spec.cassette],
                       'front_chainline_mean_mm':sum(x.chainline_mm for x in spec.chainrings)/len(spec.chainrings),
                       'rear_chainline_mean_mm':sum(x.chainline_mm for x in spec.cassette)/len(spec.cassette),
                       'front_chainline_selected_mm':ring.chainline_mm,'rear_chainline_selected_mm':cog.chainline_mm,
                       'chainline_offset_mm':offset,'ideal_loop_length_mm':length,
                       'sizing':resolve_sizing(spec, frame, rear)},
            'warnings':['Generic drivetrain envelopes are study geometry, not manufacturer or compatibility data.',
                        'Ideal loop is a coplanar two-sprocket geometric estimate, not chain sizing, derailleur routing or belt specification.',
                        'Sprocket annuli show pitch circles, not toothed outer envelopes; spindle bearing fit is unknown.']}
