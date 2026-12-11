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


class FrameFit(StrictModel):
    rear_dropout: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_axle: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_axle_diameter_mm: float | None = Field(default=None, gt=0, exclude_if=lambda value: value is None)
    rear_sprocket_interface: str | None = Field(default=None, exclude_if=lambda value: value is None)
    motor_torque_nm: float | None = Field(default=None, gt=0, exclude_if=lambda value: value is None)
    rear_torque_reaction: str | None = Field(default=None, exclude_if=lambda value: value is None)
    gearbox_mount: str | None = Field(default=None, exclude_if=lambda value: value is None)
    gearbox_clearance_verified: StrictBool | None = Field(default=None, exclude_if=lambda value: value is None)
    gearbox_stock_sprocket: StrictBool | None = Field(default=None, exclude_if=lambda value: value is None)
    drive_line: Literal['chain', 'belt'] | None = Field(default=None, exclude_if=lambda value: value is None)
    bb_shell_standard: str | None = Field(default=None, exclude_if=lambda value: value is None)
    bb_shell_chamfered: bool | None = Field(default=None, exclude_if=lambda value: value is None)
    bb_shell_chamfer_od_mm: float | None = Field(default=None, ge=20, le=80, exclude_if=lambda value: value is None)
    bb_shell_id_mm: float | None = Field(default=None, gt=0, exclude_if=lambda value: value is None)
    chainring_bcd_mm: float | None = Field(default=None, gt=0, exclude_if=lambda value: value is None)
    installed_chainline_mm: float | None = Field(default=None, gt=0, exclude_if=lambda value: value is None)
    bb_torque_arm_attached: bool | None = Field(default=None, exclude_if=lambda value: value is None)
    bb_mount_mode: str | None = Field(default=None, exclude_if=lambda value: value is None)
    ebike: bool | None = Field(default=None, exclude_if=lambda value: value is None)

    @field_validator('rear_axle_diameter_mm', 'bb_shell_chamfer_od_mm', 'motor_torque_nm',
                     'bb_shell_id_mm', 'chainring_bcd_mm', 'installed_chainline_mm', mode='before')
    @classmethod
    def no_bool_dims(cls, value):
        if isinstance(value, bool):
            raise ValueError('Frame fit numeric dimensions must not be boolean')
        return value


class InternalDrive(StrictModel):
    id: str
    gear_index: StrictInt | None = Field(default=None, ge=0, exclude_if=lambda value: value is None)


class DrivetrainCatalogSelection(StrictModel):
    internal_drive: InternalDrive | None = Field(default=None, exclude_if=lambda value: value is None)
    front_derailleur_id: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_derailleur_id: str | None = Field(default=None, exclude_if=lambda value: value is None)
    front_derailleur_mount: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_derailleur_mount: str | None = Field(default=None, exclude_if=lambda value: value is None)
    front_clamp_diameter_mm: float | None = Field(default=None, gt=0, exclude_if=lambda value: value is None)
    cassette_id: str | None = Field(default=None, exclude_if=lambda value: value is None)
    chain_id: str | None = Field(default=None, exclude_if=lambda value: value is None)
    frame_fit: FrameFit | None = Field(default=None, exclude_if=lambda value: value is None)


def catalog_component(kind, component_id, *, allow_retired_cassette=False):
    from .catalog import load_catalog
    catalog = load_catalog()
    record = next((r for r in catalog['components']
                   if r['kind'] == kind and r['id'] == component_id), None)
    if record is None:
        if allow_retired_cassette and kind == 'cassette' and component_id == 'sram-xg-1099-11-32':
            # Keep the saved binding and use the project's teeth for calculations.
            return {'id': component_id}
        raise ValueError(f'Unknown {kind} catalog reference: {component_id}')
    if fields := record.get('unofficial_values'):
        sources = {source['id']: source for source in catalog['sources'] if source.get('official') is False}
        for evidence in fields.values():
            for citation in evidence['citations']:
                citation['source'] = sources[citation['source_id']]
    return record


def internal_gearing(selection):
    if selection is None:
        return None, None, [1.0], 0
    cassette_record = None
    if selection.cassette_id is not None:
        cassette_record = catalog_component('cassette', selection.cassette_id, allow_retired_cassette=True)
    if selection.internal_drive is None:
        return None, cassette_record, [1.0], 0
    drive = selection.internal_drive
    record = catalog_component('internal_drive', drive.id)
    ratios = record['drivetrain'].get('ratios', [])
    if drive.gear_index is not None and drive.gear_index >= len(ratios):
        raise ValueError('Selected internal gear index is out of range')
    return record, cassette_record, ratios, drive.gear_index or 0


def _summarize_checks(checks):
    if not checks:
        return 'unknown'
    if any(v['status'] == 'incompatible' for v in checks.values()):
        return 'incompatible'
    if any(v['status'] == 'unknown' for v in checks.values()):
        return 'unknown'
    return 'compatible'


def _evaluate_hub_fit(spec, record, cassette_record, frame_fit, context):
    checks = {}
    fit = record['drivetrain'].get('fit') or {}
    dims = record.get('dimensions_mm') or {}
    ctx = context or {}

    req_old = dims.get('hub_spacing')
    if req_old is not None:
        obs = ctx.get('rear_hub_old_mm')
        if obs is None:
            checks['rear_old'] = {'status': 'unknown', 'reason': f'Rear hub O.L.D. not specified; hub requires {req_old:.1f} mm.'}
        elif abs(obs - req_old) <= 1e-6:
            checks['rear_old'] = {'status': 'compatible', 'reason': f'Rear hub O.L.D. {obs:.1f} mm matches {req_old:.1f} mm.'}
        else:
            checks['rear_old'] = {'status': 'incompatible', 'reason': f'Rear hub O.L.D. {obs:.1f} mm does not match required {req_old:.1f} mm.'}

    req_axle = dims.get('axle_diameter')
    req_dropouts = fit.get('rear_dropout') or []
    req_axles = fit.get('rear_axle') or []
    if req_axle is not None or req_dropouts or req_axles:
        frame_axle = frame_fit.rear_axle_diameter_mm if frame_fit else None
        wheel_axle = ctx.get('rear_axle_diameter_mm')
        obs_axle = frame_axle if frame_axle is not None else wheel_axle
        obs_dropout = frame_fit.rear_dropout if frame_fit else None
        obs_rear_axle = frame_fit.rear_axle if frame_fit else None
        if frame_axle is not None and wheel_axle is not None and abs(frame_axle - wheel_axle) > 1e-6:
            checks['axle_interface'] = {'status': 'incompatible', 'reason': 'Declared frame and modeled rear wheel axle diameters disagree.'}
        elif req_axle is not None and obs_axle is not None and abs(obs_axle - req_axle) > 1e-6:
            checks['axle_interface'] = {'status': 'incompatible', 'reason': f'Rear axle diameter {obs_axle:.1f} mm does not match required {req_axle:.1f} mm.'}
        elif req_dropouts and obs_dropout is not None and obs_dropout not in req_dropouts:
            checks['axle_interface'] = {'status': 'incompatible', 'reason': f"Rear dropout '{obs_dropout}' is incompatible; requires {', '.join(req_dropouts)}."}
        elif req_axles and obs_rear_axle is not None and obs_rear_axle not in req_axles:
            checks['axle_interface'] = {'status': 'incompatible', 'reason': f"Rear axle '{obs_rear_axle}' is incompatible; requires {', '.join(req_axles)}."}
        elif (req_axle is None or obs_axle is not None) and (not req_dropouts or obs_dropout is not None) and (not req_axles or obs_rear_axle is not None):
            checks['axle_interface'] = {'status': 'compatible', 'reason': 'Rear dropout and axle interface match hub requirements.'}
        else:
            checks['axle_interface'] = {'status': 'unknown', 'reason': 'Rear dropout or axle retention standard is not specified in frame_fit.'}

    single_sprocket = fit.get('single_sprocket_pair') is True
    hub_driver = fit.get('driver_interface') or 'hub driver'
    compat_drivers = fit.get('compatible_cassette_drivers') or []
    if single_sprocket:
        if cassette_record is not None:
            cid = cassette_record['id']
            checks['cassette_pairing'] = {'status': 'incompatible', 'reason': f'{hub_driver} accepts a single sprocket only; cassette {cid} is incompatible.'}
        elif len(spec.cassette) > 1:
            checks['cassette_pairing'] = {'status': 'incompatible', 'reason': f'{hub_driver} accepts a single rear sprocket only, not a {len(spec.cassette)}-speed cassette.'}
        else:
            interface = frame_fit.rear_sprocket_interface if frame_fit else None
            status = 'unknown' if interface is None else 'compatible' if interface == '9_spline' else 'incompatible'
            checks['cassette_pairing'] = {'status': status, 'reason': 'A single rear sprocket must have the 9-spline interface.'}
    elif compat_drivers:
        if cassette_record is None:
            checks['cassette_pairing'] = {'status': 'unknown', 'reason': f'No catalog cassette selected; verify compatibility with {hub_driver}.'}
        else:
            cid = cassette_record['id']
            cass_drivers = (cassette_record.get('drivetrain') or {}).get('cassette_drivers') or []
            if not cass_drivers:
                checks['cassette_pairing'] = {'status': 'incompatible', 'reason': f'Cassette {cid} does not support {hub_driver}.'}
            elif any(d in cass_drivers for d in compat_drivers) and sorted(c.teeth for c in spec.cassette) != sorted(cassette_record['drivetrain'].get('cassette_teeth', [])):
                checks['cassette_pairing'] = {'status': 'incompatible', 'reason': 'Modeled teeth differ from the selected catalog cassette.'}
            elif any(d in cass_drivers for d in compat_drivers):
                checks['cassette_pairing'] = {'status': 'compatible', 'reason': f'Cassette {cid} matches {hub_driver}.'}
            else:
                checks['cassette_pairing'] = {'status': 'incompatible', 'reason': f"Cassette {cid} requires {' / '.join(cass_drivers)}, incompatible with {hub_driver}."}

    min_ring_req = fit.get('min_chainring_teeth')
    if min_ring_req is not None:
        min_ring = min(r.teeth for r in spec.chainrings)
        if min_ring < min_ring_req:
            checks['front_chainring_min'] = {'status': 'incompatible', 'reason': f'Smallest chainring {min_ring}T is below minimum {min_ring_req}T.'}
        else:
            checks['front_chainring_min'] = {'status': 'compatible', 'reason': f'Smallest chainring {min_ring}T meets minimum {min_ring_req}T.'}

    max_cog = max(c.teeth for c in spec.cassette)
    ebike = frame_fit.ebike if frame_fit else None
    ebike_supported = fit.get('ebike_supported')
    if ebike is True and ebike_supported is False:
        checks['cassette_range_and_ebike'] = {'status': 'incompatible', 'reason': 'Hub is not approved for electric bicycles.'}
    elif single_sprocket:
        max_sprocket = fit.get('max_rear_sprocket_teeth')
        if max_sprocket is not None:
            if max_cog > max_sprocket:
                checks['cassette_range_and_ebike'] = {'status': 'incompatible', 'reason': f'Rear sprocket {max_cog}T exceeds maximum {max_sprocket}T.'}
            else:
                checks['cassette_range_and_ebike'] = {'status': 'compatible', 'reason': f'Rear sprocket {max_cog}T is within maximum {max_sprocket}T.'}
    elif fit.get('max_cassette_teeth') is not None:
        max_cass = fit['max_cassette_teeth']
        max_ebike = fit.get('max_cassette_teeth_ebike')
        if ebike is True and max_ebike is not None:
            if max_cog > max_ebike:
                checks['cassette_range_and_ebike'] = {'status': 'incompatible', 'reason': f'Largest rear cog {max_cog}T exceeds e-bike limit {max_ebike}T.'}
            else:
                checks['cassette_range_and_ebike'] = {'status': 'compatible', 'reason': f'Largest rear cog {max_cog}T is within e-bike limit {max_ebike}T.'}
        elif max_cog > max_cass:
            checks['cassette_range_and_ebike'] = {'status': 'incompatible', 'reason': f'Largest rear cog {max_cog}T exceeds maximum {max_cass}T.'}
        elif ebike is None and max_ebike is not None and max_cog > max_ebike:
            checks['cassette_range_and_ebike'] = {'status': 'unknown', 'reason': f'Largest rear cog {max_cog}T fits non-electric limit ({max_cass}T) but exceeds e-bike limit ({max_ebike}T); specify frame_fit.ebike.'}
        else:
            checks['cassette_range_and_ebike'] = {'status': 'compatible', 'reason': f'Largest rear cog {max_cog}T is within maximum {max_cass}T.'}

    motor_limit = fit.get('max_motor_torque_nm')
    if motor_limit is not None and ebike is not False:
        torque = frame_fit.motor_torque_nm if frame_fit else None
        status = 'unknown' if torque is None else 'compatible' if torque <= motor_limit else 'incompatible'
        checks['motor_torque'] = {'status': status, 'reason': f'Mid-drive motor torque limit is {motor_limit:g} Nm.'}
    if ebike is True and ebike_supported is None:
        checks['ebike_application'] = {'status': 'unknown', 'reason': 'Electric compatibility is unconfirmed for this hub variant.'}
    elif ebike is None and ebike_supported is False:
        checks['ebike_application'] = {'status': 'unknown', 'reason': 'Specify whether the frame is for an electric bicycle.'}

    if fit.get('brake_compatibility') == 'disc_only':
        rear_brake = ctx.get('rear_brake_kind')
        mount = ctx.get('rear_brake_mount')
        support = frame_fit.rear_torque_reaction if frame_fit else None
        requirements = fit.get('rear_torque_reaction', [])
        external_mount = {'classified_flat_mount': 'flat_mount', 'classified_post_mount': 'post_mount'}
        status = 'unknown'
        if rear_brake == 'rim' or (support is not None and support not in requirements):
            status = 'incompatible'
        elif rear_brake == 'disc' and support in requirements:
            required_mount = external_mount.get(support)
            status = 'compatible' if required_mount is None or mount == required_mount else 'incompatible'
        checks['brake_and_torque_support'] = {
            'status': status, 'reason': 'Confirm the rear disc brake and a matching Classified external arm or internal torque support.',
        }

    return checks


def _evaluate_bottom_bracket_fit(spec, frame, fit, observations):
    def check(key, observed, matches, reason):
        status = 'unknown' if observed is None else 'compatible' if matches(observed) else 'incompatible'
        checks[key] = {'status': status, 'reason': reason}

    obs = observations or FrameFit()
    checks = {}
    check('shell_standard', obs.bb_shell_standard, lambda v: v in fit['bb_shell_standard'],
          'The drive requires a BSA bottom bracket shell.')
    for key, observed, requirement in (
        ('shell_width', frame.bb_width, 'bb_shell_width_mm'),
        ('shell_bore', obs.bb_shell_id_mm, 'bb_shell_id_mm'),
        ('chamfer_diameter', obs.bb_shell_chamfer_od_mm, 'bb_chamfer_od_mm'),
    ):
        if requirement in fit:
            low, high = fit[requirement]
            check(key, observed, lambda v: low <= v <= high, f'Required dimension is {low:g}–{high:g} mm.')
    modes = fit['bb_mount_modes']
    check('mount_mode', obs.bb_mount_mode, lambda v: v in modes, 'Confirm the selected torque-reaction mount.')
    if 'toothed_cone' in modes:
        check('torque_reaction', obs.bb_shell_chamfered, bool, 'The toothed cone requires a right-side shell chamfer.')
    if 'torque_arm' in modes:
        check('torque_reaction', obs.bb_torque_arm_attached, bool, 'The torque arm requires an attachment on the frame.')
    if 'chainring_bcd_mm' in fit:
        check('chainring_interface', obs.chainring_bcd_mm, lambda v: abs(v - fit['chainring_bcd_mm']) <= 1e-6,
              'The mounted chainring must match the published spider BCD.')
    if 'chainring_teeth' in fit:
        expected = fit['chainring_teeth']
        check('chainring_interface', [ring.teeth for ring in spec.chainrings], lambda v: v == [expected],
              f'The selected drive has a single integrated {expected}T ring.')
    chainline = spec.chainrings[spec.selected_chainring].chainline_mm
    check('chainline', obs.installed_chainline_mm, lambda v: abs(v - chainline) <= 1e-6,
          'Match the modeled chainline to the fitted drive with its axle, ring and spacers.')
    return checks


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


def resolve_drivetrain(spec, geometry, frame, context=None):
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
    record, cassette_record, ratios, gear = internal_gearing(spec.catalog)
    input_over_output = bool(record and record['drivetrain'].get('ratio_convention') == 'input_over_output')
    combinations = []
    selected = None
    for i, ring in enumerate(spec.chainrings):
        for j, cog in enumerate(spec.cassette):
            for g, published_ratio in enumerate(ratios):
                internal_ratio = 1.0 / published_ratio if input_over_output else published_ratio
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
    internal_fit_data = (record['drivetrain'].get('fit') or {}) if record else {}
    uses_drive_system_fit = 'driver_interface' in internal_fit_data or 'bb_mount_modes' in internal_fit_data
    if record and not uses_drive_system_fit:
        from .drivetrain_catalog import internal_drive as internal_fit
        derailleur['catalog'] = {'internal_drive': internal_fit(
            record, spec.catalog.frame_fit, frame, spec.chainrings, spec.cassette, spec.selected_cog, bool(ratios),
        )}
    def gear_preset(kind):
        presets = (context or {}).get('component_presets', {})
        component_id = presets.get(kind, {}).get('id')
        if component_id:
            try:
                return catalog_component(kind, component_id)
            except ValueError:
                return None
        return None

    if record is None and (crankset := gear_preset('crankset')):
        from .drivetrain_catalog import crankset_fit
        derailleur.setdefault('catalog', {})['crankset'] = crankset_fit(crankset, len(spec.cassette))
    fit_cassette = cassette_record or gear_preset('cassette')
    if spec.catalog:
        from .drivetrain_catalog import derailleur as derailleur_fit
        installed = {}
        for kind in ('front_derailleur', 'rear_derailleur'):
            if (component_id := getattr(spec.catalog, f'{kind}_id')) is not None:
                component = installed[kind] = catalog_component(kind, component_id)
                mount = getattr(spec.catalog, f'{kind}_mount')
                diameter = spec.catalog.front_clamp_diameter_mm if kind == 'front_derailleur' else None
                derailleur.setdefault('catalog', {})[kind] = derailleur_fit(
                    component, mount, diameter, spec.chainrings, spec.cassette, fit_cassette,
                )
        if spec.catalog.chain_id:
            from .drivetrain_catalog import chain_fit
            component = catalog_component('chain', spec.catalog.chain_id)
            parts = [('cassette_chain', fit_cassette), ('crankset_chain', gear_preset('crankset')),
                     *[(f'{kind}_chain', part) for kind, part in installed.items()]]
            derailleur.setdefault('catalog', {})['chain'] = chain_fit(component, len(spec.cassette), parts)
    catalog_out = derailleur.get('catalog', {})
    if uses_drive_system_fit:
        entry = {'id': record['id'], 'gearing_status': 'published' if ratios else 'unknown'}
        dt_meta = record['drivetrain']
        if dt_meta.get('family'):
            entry['family'] = dt_meta['family']
        if dt_meta.get('system_type'):
            entry['system_type'] = dt_meta['system_type']
        if combinations:
            min_r = min(c['ratio'] for c in combinations)
            max_r = max(c['ratio'] for c in combinations)
            if min_r > 0:
                entry['calculated_range_percent'] = round(max_r / min_r * 100.0, 2)
        if dt_meta.get('fit'):
            frame_fit = spec.catalog.frame_fit if spec.catalog else None
            checks = {}
            if dt_meta.get('system_type') == 'hub':
                checks = _evaluate_hub_fit(spec, record, cassette_record, frame_fit, context)
            elif dt_meta.get('system_type') == 'bottom_bracket' and 'bb_mount_modes' in dt_meta['fit']:
                checks = _evaluate_bottom_bracket_fit(spec, frame, dt_meta['fit'], frame_fit)
            if checks:
                entry['status'] = _summarize_checks(checks)
                entry['checks'] = checks
        catalog_out['internal_drive'] = entry
    if cassette_record:
        catalog_out['cassette'] = {'id': cassette_record['id']}
    if catalog_out:
        derailleur['catalog'] = catalog_out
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
