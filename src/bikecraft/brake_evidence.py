"""Narrow, user-evidenced checks against a published brake application."""
from decimal import Decimal
import math
from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field, StrictFloat, StringConstraints, field_validator

from .diagnostics import PublicInputError

SOURCE = {
    'manufacturer': 'SRAM',
    'product': 'Shorty Ultimate',
    'title': '2024 MTB Components Frame Fit Specifications',
    'document': 'GEN.0000000007996',
    'revision': 'C',
    'page': 137,
    'url': 'https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf',
    'pdf_sha256': '3653acb46a065a70aba9cacfc12656fd6e75f6133ae5fb29519d55defac7fe8b',
}


FLAT_MOUNT_SOURCE = {
    'manufacturer': 'SRAM',
    'title': 'Disc Brake Caliper Mounting Specifications for Road and MTB',
    'document': 'GEN.0000000005232',
    'revision': 'V',
    'year': 2025,
    'page': 3,
    'figure': 'Flat Mount Frame and Thru Bolt Fork',
    'url': 'https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/aftermarket/disc-brake-caliper-mounting-specifications-for-road-and-mtb.pdf#page=3',
    'pdf_sha256': '4d5e2aeaab3bb93364ba749e44006d961dbee9fc188479939fe2e379c5bee93e',
}
FLAT_MOUNT_CONFIGURATION = 'sram_rear_flat_mount_fd0'


POST_MOUNT_SOURCE = {
    **{key: value for key, value in SOURCE.items() if key != 'product'},
    'year': 2026,
    'page': 130,
    'figure': 'Post Mount Frame Specification',
    'url': SOURCE['url'] + '#page=130',
}
POST_MOUNT_CONFIGURATION = 'sram_rear_post_mount'
FRONT_POST_MOUNT_CONFIGURATION = 'sram_front_post_mount'
POST_MOUNT_MIN_DEPTH_MM = 12.0
POST_MOUNT_LATERAL_NOMINAL_MM = {
    '10x135_qr': Decimal('5.7'),
    '12x142': Decimal('9.2'),
    '12x148_boost': Decimal('9.2'),
    '12x157_super_boost': Decimal('9.2'),
}


REAR_FLAT_MOUNT_HEIGHT_SOURCE = {
    **POST_MOUNT_SOURCE,
    'page': 131,
    'figure': 'Flat Mount Thru Bolt Frame Specification',
    'dimension': 'A',
    'url': SOURCE['url'] + '#page=131',
}
REAR_FLAT_MOUNT_HEIGHT_MM = {140: 16, 160: 21, 180: 26, 200: 31, 220: 36}
RearFlatMountRotor = Literal[140, 160, 180, 200, 220]


REAR_FLAT_MOUNT_THICKNESS_SOURCE = {
    **REAR_FLAT_MOUNT_HEIGHT_SOURCE,
    'dimension': 'Rear mount thickness, section Z–Z',
}
RearFlatMountThickness = Literal[10, 15, 20, 25, 30, 35]
REAR_FLAT_MOUNT_THICKNESSES_MM = (10, 15, 20, 25, 30, 35)


REAR_FLAT_MOUNT_LATERAL_SOURCE = {**REAR_FLAT_MOUNT_HEIGHT_SOURCE, 'dimension': 'C'}
RearFlatMountHubSpacing = Literal[135, 142, 148, 157]
REAR_FLAT_MOUNT_LATERAL_MM = {135: Decimal('3.55'), 142: Decimal('7.05'),
                              148: Decimal('7.05'), 157: Decimal('7.05')}


IS_FORK_SOURCE = {
    **POST_MOUNT_SOURCE,
    'page': 129,
    'figure': 'International Standard Fork Mount',
    'url': SOURCE['url'] + '#page=129',
}
IS_FORK_CONFIGURATION = 'sram_is_fork_mount'

REAR_IS_SOURCE = {
    'manufacturer': 'Shimano',
    'title': '2020–2021 Technical Information',
    'revision': '3.4, 2020-08-19',
    'figure': 'C-074',
    'host': 'Alex Meade Bikeworks, archived manufacturer pages',
    'url': 'https://alexmeadetools.com/wp-content/uploads/2022/02/Website-Disc-Mount-Fixture-Instructions-with-Shimano-Drawings-2022-.pdf',
    'pdf_sha256': '542278ea238c29f37b9176427b823b342e51ce943ffea2825d1736ee58784c58',
}
REAR_IS_HUB_OFFSET_MM = {
    '135_qr': (Decimal('-0.3'), Decimal('1.3')),
    '142_e_thru': (Decimal('2.2'), Decimal('3.8')),
    '148_e_thru': (Decimal('2.2'), Decimal('3.8')),
}
PAUL_RACER_REACH_SOURCE = {
    'manufacturer': 'Paul Component Engineering',
    'product': 'Racer Center Mount',
    'title': 'Racer product specification',
    'revision': None,
    'accessed': '2026-11-09',
    'url': 'https://www.paulcomp.com/shop/components/brakes/center-pull-brakes/racer/',
}


FRONT_FLAT_MOUNT_BRACKET_SOURCE = {
    'manufacturer': 'SRAM',
    'title': '2024 Road Components Frame Fit Specifications',
    'document': 'GEN.0000000007844',
    'revision': 'J',
    'year': 2026,
    'page': 83,
    'figure': 'Flat Mount Fork with Front Bracket Specification',
    'url': 'https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=83',
    'pdf_sha256': '1a3b44a34032a82c6810bf60acc847e1814964a483197335f211b151d32da00a',
}
FrontFlatMountBracketRow = Literal['140/160', '160/180', '180/200', '200/220']
FRONT_FLAT_MOUNT_BRACKET_MM = {
    '140/160': (11, 23.5),
    '160/180': (16.7, 32),
    '180/200': (22.4, 40.5),
    '200/220': (28.1, 49),
}


FRONT_POST_MOUNT_SOURCE = {
    **FRONT_FLAT_MOUNT_BRACKET_SOURCE,
    'page': 89,
    'figure': 'Post Mount Fork Specification',
    'url': FRONT_FLAT_MOUNT_BRACKET_SOURCE['url'].replace('#page=83', '#page=89'),
}


ZIPP_ROTOR_SEAT_SOURCE = {
    'manufacturer': 'SRAM / Zipp',
    'title': '2024 Road Components Frame Fit Specifications',
    'document': 'GEN.0000000007844',
    'revision': 'J',
    'year': 2026,
    'page': 121,
    'figure': 'Zipp Hubs with ISO 6 Bolt Disc Brake Mount — Rear Hub Specifications',
    'dimension': 'D',
    'url': 'https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=121',
    'pdf_sha256': '1a3b44a34032a82c6810bf60acc847e1814964a483197335f211b151d32da00a',
}
ZIPP_ROTOR_SEAT_CONFIGURATION = 'zipp_rear_iso_6_bolt'
ZIPP_ROTOR_SEAT_NOMINAL_MM = {
    '10x135_qr': Decimal('15.5'),
    '12x135_thru_axle': Decimal('15.5'),
    '12x142': Decimal('19.0'),
    '10x135_thru_bolt': Decimal('15.5'),
}


class ForkMountDimension(BaseModel):
    model_config = ConfigDict(extra='forbid')

    value_mm: StrictFloat | None = Field(default=None, description='Measured interface dimension in mm.')
    uncertainty_mm: StrictFloat | None = Field(default=None, description='Declared symmetric measurement uncertainty.')
    evidence: str | None = Field(default=None, description='Description identifying the measurement and setup.')


class RearISMountLug(BaseModel):
    model_config = ConfigDict(extra='forbid')

    bore: ForkMountDimension | None = None
    axle_radius: ForkMountDimension | None = None
    thickness: ForkMountDimension | None = None
    hub_face_offset: ForkMountDimension | None = None


class RearISClocking(BaseModel):
    model_config = ConfigDict(extra='forbid')

    rotor_diameter_mm: StrictFloat = Field(gt=0, le=1000)
    angle_i_deg: StrictFloat = Field(ge=0, le=360)
    uncertainty_deg: StrictFloat | None = Field(default=None, ge=0, le=180)
    evidence: str | None = Field(default=None, max_length=500)


class RearISMountReportInput(BaseModel):
    model_config = ConfigDict(extra='forbid')

    mount: Literal['seat_stay', 'chainstay']
    hub: Literal['135_qr', '142_e_thru', '148_e_thru']
    spacing: ForkMountDimension | None = None
    lug_m: RearISMountLug | None = None
    lug_n: RearISMountLug | None = None
    clocking: RearISClocking | None = None


class FrontFlatThruSlotDimensions(BaseModel):
    model_config = ConfigDict(extra='forbid')

    overall_width: ForkMountDimension | None = None
    minor_dimension: ForkMountDimension | None = None


class FrontFlatThruSlots(BaseModel):
    model_config = ConfigDict(extra='forbid')

    upper_slot: FrontFlatThruSlotDimensions | None = None
    lower_slot: FrontFlatThruSlotDimensions | None = None


_AxisCoordinate = Annotated[StrictFloat, Field(ge=-10_000, le=10_000)]
_AxisVector = tuple[_AxisCoordinate, _AxisCoordinate, _AxisCoordinate]


class ForkDatumAxis(BaseModel):
    model_config = ConfigDict(extra='forbid')

    point_mm: _AxisVector
    direction: _AxisVector

    @field_validator('direction')
    @classmethod
    def nonzero_direction(cls, value):
        if math.hypot(*value) < 1e-12:
            raise ValueError('Axis direction must be nonzero')
        return value


class ISForkAxleDatums(BaseModel):
    model_config = ConfigDict(extra='forbid')

    axle: ForkDatumAxis
    upper_hole: ForkDatumAxis
    lower_hole: ForkDatumAxis
    upper_uncertainty_mm: StrictFloat = Field(ge=0, le=1000)
    lower_uncertainty_mm: StrictFloat = Field(ge=0, le=1000)
    evidence: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=500)]


class BrakeDatumPlane(BaseModel):
    model_config = ConfigDict(extra='forbid')

    point_mm: _AxisVector
    outward_normal: _AxisVector

    @field_validator('outward_normal')
    @classmethod
    def nonzero_normal(cls, value):
        if math.hypot(*value) < 1e-12:
            raise ValueError('Plane normal must be nonzero')
        return value


class RearFlatMountPlaneEvidence(BaseModel):
    model_config = ConfigDict(extra='forbid')

    uncertainty_mm: StrictFloat = Field(ge=0, le=1000)
    evidence: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=500)]


class RearFlatMountHeightDatums(RearFlatMountPlaneEvidence):
    axle: ForkDatumAxis
    forward_face: BrakeDatumPlane
    rear_face: BrakeDatumPlane


class RearFlatMountBossThickness(RearFlatMountPlaneEvidence):
    caliper_face: BrakeDatumPlane
    washer_seat: BrakeDatumPlane


class RearFlatMountThicknessDatums(BaseModel):
    model_config = ConfigDict(extra='forbid')

    forward_boss: RearFlatMountBossThickness | None = None
    rear_boss: RearFlatMountBossThickness | None = None


class RearFlatMountLateralDatums(RearFlatMountPlaneEvidence):
    dropout_face: BrakeDatumPlane
    forward_slot: ForkDatumAxis | None = None
    rear_slot: ForkDatumAxis | None = None


class FrontFlatMountLateralDatums(BaseModel):
    model_config = ConfigDict(extra='forbid')

    dropout_face: BrakeDatumPlane = Field(description='Brake-side hub seating plane, with outward_normal toward the hub.')
    upper_bore: ForkDatumAxis | None = None
    uncertainty_mm: StrictFloat = Field(ge=0, le=1000, description='Symmetric uncertainty of each lateral distance.')


class CompleteThreadDepth(BaseModel):
    model_config = ConfigDict(extra='forbid')

    depth_mm: StrictFloat | None = Field(
        default=None, description='Axial depth of continuous complete internal thread, excluding incomplete threads.')
    uncertainty_mm: StrictFloat | None = Field(default=None, description='Declared symmetric measurement uncertainty.')
    evidence: str | None = Field(default=None, description='Description identifying this measured hole and setup.')


class FrontFlatMountThreadDepths(BaseModel):
    model_config = ConfigDict(extra='forbid')

    upper_bore: CompleteThreadDepth | None = None
    lower_bore: CompleteThreadDepth | None = None


class FrontFlatMountBracketDatums(BaseModel):
    model_config = ConfigDict(extra='forbid')

    axle: ForkDatumAxis
    upper_face: BrakeDatumPlane
    lower_face: BrakeDatumPlane
    lower_bore: ForkDatumAxis | None = None
    lateral: FrontFlatMountLateralDatums | None = None
    complete_thread_depth: FrontFlatMountThreadDepths | None = None
    uncertainty_mm: StrictFloat = Field(ge=0, le=1000, description='Symmetric uncertainty of each A and B distance.')
    evidence: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=500)]


class BoltProjection(BaseModel):
    model_config = ConfigDict(extra='forbid')

    projection_mm: StrictFloat | None = Field(
        default=None, description='Signed axial position of the bolt tip from the mating face, positive toward the caliper.')
    uncertainty_mm: StrictFloat | None = Field(default=None, description='Declared symmetric measurement uncertainty.')
    evidence: str | None = Field(default=None, description='Description identifying this measured bolt and setup.')


def _measurement_interval(field, value_mm, uncertainty_mm, evidence, *, signed=False, allow_zero=False):
    minimum = -1000 if signed else 0
    for name, value, lower in ((field, value_mm, minimum), ('uncertainty_mm', uncertainty_mm, 0)):
        if value is not None and (isinstance(value, bool) or not isinstance(value, (int, float))
                                  or not lower <= value <= 1000):
            raise PublicInputError(f'{name} must be a finite number between {lower} and 1000 mm')
    if not signed and not allow_zero and value_mm == 0:
        raise PublicInputError(f'{field} must be positive')
    if uncertainty_mm is not None and value_mm is None:
        raise PublicInputError(f'uncertainty_mm requires {field}')
    if not signed and value_mm is not None and uncertainty_mm is not None:
        if allow_zero and uncertainty_mm > value_mm:
            raise PublicInputError('uncertainty interval must remain nonnegative')
        if not allow_zero and uncertainty_mm >= value_mm:
            raise PublicInputError('uncertainty interval must remain positive')
    if evidence is not None and (not isinstance(evidence, str) or not evidence.strip() or len(evidence) > 500):
        raise PublicInputError('evidence must be a non-empty description of at most 500 characters')
    if value_mm is None or uncertainty_mm is None:
        return None
    value, uncertainty = Decimal(str(value_mm)), Decimal(str(uncertainty_mm))
    return value - uncertainty, value + uncertainty


def _classification(interval, evidence, minimum, maximum=None):
    if interval is not None and evidence is not None:
        lower, upper = interval
        if lower >= minimum and (maximum is None or upper <= maximum):
            return 'within'
        if upper < minimum or (maximum is not None and lower > maximum):
            return 'outside'
    return 'unknown'


def _overall_status(results):
    states = {result['status'] for result in results.values()}
    if 'outside' in states:
        return 'outside'
    return 'within' if states == {'within'} else 'unknown'


def shorty_boss_spacing(spacing_mm=None, uncertainty_mm=None, evidence=None):
    """Compare declared centre spacing and symmetric uncertainty with 79–82 mm.

    The range is specific to SRAM Shorty Ultimate, not a cantilever standard.
    No input is inferred from generic model geometry. Partial evidence is unknown.
    """
    interval = _measurement_interval('spacing_mm', spacing_mm, uncertainty_mm, evidence)
    status = _classification(interval, evidence, 79, 82)
    return {
        'check': 'sram_shorty_ultimate_boss_spacing',
        'source': SOURCE.copy(),
        'applicability': 'SRAM Shorty Ultimate brake; boss centre-to-centre spacing only.',
        'published_range_mm': [79.0, 82.0],
        'measurement': {'spacing_mm': spacing_mm, 'uncertainty_mm': uncertainty_mm,
                        'evidence': evidence, 'interval_mm': list(map(float, interval)) if interval else None},
        'status': status,
        'scope': ('Comparison of user-declared spacing interval only; not verification of the measurement, '
                  'mounting, rim, pads, cable, mechanical function or product compatibility.'),
    }

def flat_mount_bolt_projection(configuration=None, bolt_1=None, bolt_2=None):
    """Compare both declared bolt projections for the selected rear direct mount."""
    applicable = configuration == FLAT_MOUNT_CONFIGURATION
    bolts = {}
    for name, measurement in (('bolt_1', bolt_1), ('bolt_2', bolt_2)):
        measured = (measurement or BoltProjection()).model_dump()
        interval = _measurement_interval(
            'projection_mm', measured['projection_mm'], measured['uncertainty_mm'], measured['evidence'], signed=True)
        status = _classification(interval, measured['evidence'], 5, 7) if applicable else 'unknown'
        bolts[name] = {
            'measurement': {**measured, 'interval_mm': list(map(float, interval)) if interval else None},
            'status': status,
        }
    return {
        'check': 'sram_rear_flat_mount_bolt_projection',
        'source': FLAT_MOUNT_SOURCE.copy(),
        'configuration': configuration,
        'supported_configuration': FLAT_MOUNT_CONFIGURATION,
        'applicable': applicable,
        'datum': ('Along each bolt axis, from the caliper-side mating face of the rear frame boss '
                  'to the threaded bolt tip, positive toward the caliper, with the bolt seated in the declared FD0 hardware stack.'),
        'published_range_mm': [5.0, 7.0],
        'bolts': bolts,
        'status': _overall_status(bolts),
        'scope': ('Comparison of user-declared projection intervals only. Usable thread engagement, bottoming, '
                  'clamping, compatibility and installation safety are outside this check.'),
    }


def paul_racer_center_mount_reach(reach_mm=None, uncertainty_mm=None, evidence=None):
    """Compare a measured diagonal with the current Center Mount product range."""
    interval = _measurement_interval('reach_mm', reach_mm, uncertainty_mm, evidence)
    return {
        'check': 'paul_racer_center_mount_reach',
        'source': PAUL_RACER_REACH_SOURCE.copy(),
        'datum': 'Diagonal from the centre of the mounting bolt to the top edge of the pad.',
        'published_range_mm': [57.0, 72.0],
        'measurement': {'reach_mm': reach_mm, 'uncertainty_mm': uncertainty_mm, 'evidence': evidence,
                        'interval_mm': list(map(float, interval)) if interval else None},
        'status': _classification(interval, evidence, 57, 72),
        'scope': ('The current Racer Center Mount product page only. The older instruction drawing '
                  'gives a different reach range. This checks neither that drawing nor Braze-On, '
                  'Racer Medium, radial reach, clearance, fit or safe installation.'),
    }


def _complete_thread_depth(measurement, minimum, *, applicable=True):
    measured = (measurement or CompleteThreadDepth()).model_dump()
    interval = _measurement_interval(
        'depth_mm', measured['depth_mm'], measured['uncertainty_mm'], measured['evidence'], allow_zero=True)
    return {
        'measurement': {**measured, 'interval_mm': list(map(float, interval)) if interval else None},
        'status': _classification(interval, measured['evidence'], minimum) if applicable else 'unknown',
    }


def post_mount_complete_thread_depth(configuration=None, boss_1=None, boss_2=None):
    """Compare declared complete thread depths on the selected SRAM fork or frame."""
    front = configuration == FRONT_POST_MOUNT_CONFIGURATION
    profile = FRONT_POST_MOUNT_CONFIGURATION if front else POST_MOUNT_CONFIGURATION
    source = FRONT_POST_MOUNT_SOURCE if front else POST_MOUNT_SOURCE
    support = 'front fork boss' if front else 'rear frame boss'
    applicable = configuration == profile
    bosses = {
        name: _complete_thread_depth(measurement, POST_MOUNT_MIN_DEPTH_MM, applicable=applicable)
        for name, measurement in (('boss_1', boss_1), ('boss_2', boss_2))
    }
    return {
        'check': f'{profile}_complete_thread_depth',
        'source': source.copy(),
        'configuration': configuration,
        'supported_configuration': profile,
        'applicable': applicable,
        'published_thread_designation': 'M6×1–6H',
        'published_minimum_mm': POST_MOUNT_MIN_DEPTH_MM,
        'datum': (f'Axial span of continuous complete internal thread in each {support}, '
                  'excluding chamfer and incomplete thread runout.'),
        'bosses': bosses,
        'status': _overall_status(bosses),
        'scope': ('Comparison of user-declared complete thread depth intervals only. Drilled hole depth, thread form, '
                  'bolt engagement, bottoming, torque, geometry, compatibility and installation safety are outside this check.'),
    }


def is_fork_hole_dimensions(configuration=None, spacing=None, upper_bore=None, lower_bore=None):
    """Compare three declared dimensions of the IS fork mount with SRAM's drawing."""
    applicable = configuration == IS_FORK_CONFIGURATION
    dimensions = {}
    bore_range = (Decimal('6.05'), Decimal('6.35'))
    for name, measurement, bounds, datum in (
        ('spacing', spacing, (Decimal('50.90'), Decimal('51.10')),
         'Centre-to-centre spacing of the upper and lower bolt holes in the fork-side mounting view.'),
        ('upper_bore', upper_bore, bore_range, 'Diameter across the upper bolt bore normal to its axis.'),
        ('lower_bore', lower_bore, bore_range, 'Diameter across the lower bolt bore normal to its axis.'),
    ):
        measured = (measurement or ForkMountDimension()).model_dump()
        interval = _measurement_interval('value_mm', **measured)
        status = _classification(interval, measured['evidence'], *bounds) if applicable else 'unknown'
        dimensions[name] = {
            'datum': datum,
            'published_range_mm': list(map(float, bounds)),
            'measurement': {**measured, 'interval_mm': list(map(float, interval)) if interval else None},
            'status': status,
        }
    return {
        'check': 'sram_is_fork_hole_dimensions',
        'source': IS_FORK_SOURCE.copy(),
        'configuration': configuration,
        'supported_configuration': IS_FORK_CONFIGURATION,
        'applicable': applicable,
        'dimensions': dimensions,
        'status': _overall_status(dimensions),
        'scope': ('Comparison of declared hole spacing and bore diameters only. Axle-relative position, axes, '
                  'mount faces, adapter, rotor and caliper clearance, and installation safety are outside this check.'),
    }


def _rear_is_clocking_report(mount, measurement):
    minimum, maximum = (Decimal(56), None) if mount == 'chainstay' else (None, Decimal(201))
    supported_rotor = 140 <= measurement.rotor_diameter_mm <= 203
    interval = None
    status = 'unknown'
    if measurement.uncertainty_deg is not None:
        angle = Decimal(str(measurement.angle_i_deg))
        uncertainty = Decimal(str(measurement.uncertainty_deg))
        interval = angle - uncertainty, angle + uncertainty
        if supported_rotor and 0 <= interval[0] <= interval[1] <= 360:
            status = _classification(interval, (measurement.evidence or '').strip(), minimum or 0, maximum)
    return {
        'source': {**REAR_IS_SOURCE, 'figure': 'C-077', 'page': 10, 'url': f'{REAR_IS_SOURCE["url"]}#page=10'},
        'datum': 'Angle I, as drawn for the selected C-074 mount type.',
        'published_rotor_range_mm': [140, 203],
        'published_minimum_deg': float(minimum) if minimum is not None else None,
        'published_maximum_deg': float(maximum) if maximum is not None else None,
        'measurement': {**measurement.model_dump(), 'interval_deg': list(map(float, interval)) if interval else None},
        'status': status,
    }


def rear_is_mount_interface_report(request: RearISMountReportInput):
    """Compare declared rear IS datums with the selected Shimano C-074 drawing."""
    def row(measurement, bounds, datum, *, signed=False):
        values = (measurement or ForkMountDimension()).model_dump()
        interval = _measurement_interval('value_mm', **values, signed=signed)
        return {
            'datum': datum,
            'published_range_mm': list(map(float, bounds)),
            'measurement': {**values, 'interval_mm': list(map(float, interval)) if interval else None},
            'status': _classification(interval, values['evidence'], *bounds),
        }

    def lug(measurement, radius):
        values = measurement or RearISMountLug()
        dimensions = {
            'bore': row(values.bore, (Decimal('6.1'), Decimal('6.3')),
                        'Through-bore diameter normal to its axis.'),
            'axle_radius': row(values.axle_radius, radius,
                               'Bore centre to rear axle centre in the mounting side view.'),
            'thickness': row(values.thickness, (Decimal('7'), Decimal('8')),
                             'Lug thickness along the bore axis.'),
            'hub_face_offset': row(values.hub_face_offset, REAR_IS_HUB_OFFSET_MM[request.hub],
                                   'Signed distance from hub-side datum K to caliper face J, '
                                   'in the direction shown by C-074.', signed=True),
        }
        return {'dimensions': dimensions, 'status': _overall_status(dimensions)}

    page = 7 if request.mount == 'seat_stay' else 8
    dimensions = {
        'spacing': row(request.spacing, (Decimal('50.9'), Decimal('51.1')),
                       'Centre spacing between holes M and N in the mounting side view.'),
        'lug_m': lug(request.lug_m, (Decimal('78.0'), Decimal('78.2'))),
        'lug_n': lug(request.lug_n, (Decimal('39.8'), Decimal('40.0'))),
    }
    return {
        'check': 'shimano_rear_is_mount_dimensions',
        'source': {**REAR_IS_SOURCE, 'page': page, 'url': f'{REAR_IS_SOURCE["url"]}#page={page}'},
        'mount': request.mount,
        'hub': request.hub,
        'dimensions': dimensions,
        'status': _overall_status(dimensions),
        'clocking': _rear_is_clocking_report(request.mount, request.clocking) if request.clocking else None,
        'scope': ('Selected archived drawing dimensions and optional angle I with declared uncertainty. '
                  'Face flatness, caliper envelope, rotor compatibility, adapter and safe installation '
                  'require separate checks.'),
    }


def is_fork_lug_thickness(configuration=None, upper_lug=None, lower_lug=None):
    """Compare both IS fork lug thicknesses with the SRAM drawing's 2X callout."""
    applicable = configuration == IS_FORK_CONFIGURATION
    bounds = (Decimal('3.7'), Decimal('5.3'))  # 4 +1.3/-0.3 mm
    lugs = {}
    for name, measurement in (('upper_lug', upper_lug), ('lower_lug', lower_lug)):
        measured = (measurement or ForkMountDimension()).model_dump()
        interval = _measurement_interval('value_mm', **measured)
        lugs[name] = {
            'measurement': {**measured, 'interval_mm': list(map(float, interval)) if interval else None},
            'status': _classification(interval, measured['evidence'], *bounds) if applicable else 'unknown',
        }
    return {
        'check': 'sram_is_fork_lug_thickness',
        'source': IS_FORK_SOURCE.copy(),
        'configuration': configuration,
        'supported_configuration': IS_FORK_CONFIGURATION,
        'applicable': applicable,
        'datum': ('Thickness of each fork mounting lug between its two opposed faces, '
                 'measured parallel to the bolt-hole axis as shown in the end view.'),
        'published_nominal_mm': 4.0,
        'published_tolerance_mm': {'minus': 0.3,'plus': 1.3},
        'published_range_mm': list(map(float, bounds)),
        'lugs': lugs,
        'status': _overall_status(lugs),
        'scope': ('Comparison of the two user-declared lug thickness intervals only. Hole position, '
                 'mounting face position and flatness, adapter, rotor, caliper, compatibility and '
                 'installation safety remain outside this check.'),
    }


def rear_flat_mount_height(rotor_diameter_mm: int, datums: RearFlatMountHeightDatums) -> dict:
    """Measure nominal dimension A; the drawing supplies no tolerance on A."""
    from .geometry import sub, unit

    if rotor_diameter_mm not in REAR_FLAT_MOUNT_HEIGHT_MM:
        raise PublicInputError('Select one of the rotor diameters in the SRAM dimension A table')
    nominal = REAR_FLAT_MOUNT_HEIGHT_MM[rotor_diameter_mm]
    axle_direction = unit(datums.axle.direction)
    normals = {role: unit(getattr(datums, role).outward_normal) for role in ('forward_face', 'rear_face')}
    same_orientation = math.dist(*normals.values()) <= 1e-8
    faces = {}
    for role, normal in normals.items():
        face = getattr(datums, role)
        # A line-to-plane distance only exists if the line is parallel to the plane.
        parallel = abs(math.fsum(a * b for a, b in zip(axle_direction, normal))) <= 1e-8
        row = {'parallel_for_projection': parallel, 'height_mm': None, 'deviation_mm': None,
               'interval_mm': None}
        if parallel and same_orientation:
            delta = sub(face.point_mm, datums.axle.point_mm)
            height = round(math.fsum(a * b for a, b in zip(delta, normal)), 9)
            uncertainty = Decimal(str(datums.uncertainty_mm))
            measured = Decimal(str(height))
            row.update(height_mm=height, deviation_mm=float(measured - nominal),
                       interval_mm=[float(measured - uncertainty), float(measured + uncertainty)])
        faces[role] = row
    return {
        'check': 'sram_rear_flat_mount_height',
        'source': REAR_FLAT_MOUNT_HEIGHT_SOURCE.copy(),
        'rotor_diameter_mm': rotor_diameter_mm,
        'nominal_height_mm': nominal,
        'published_tolerance_mm': None,
        'datums': datums.model_dump(mode='json'),
        'common_face_orientation': same_orientation,
        'faces': faces,
        'status': 'measured' if all(row['height_mm'] is not None for row in faces.values()) else 'unknown',
        'scope': ('Dimension A only: signed distance from the rear axle to each caliper mating face, '
                  'positive toward the caliper. The drawing supplies no explicit tolerance for A. '
                  'This report does not evaluate slot position, face profile tolerance, bolt engagement, '
                  'rotor clearance, compatibility or installation safety.'),
    }


def rear_flat_mount_thickness(nominal_thickness_mm: RearFlatMountThickness,
                              datums: RearFlatMountThicknessDatums) -> dict:
    """Compare the two frame boss thicknesses with SRAM section Z–Z."""
    from .geometry import sub, unit

    if nominal_thickness_mm not in REAR_FLAT_MOUNT_THICKNESSES_MM:
        raise PublicInputError('Select a published SRAM rear mount thickness')
    tolerance = Decimal('0.5')
    minimum, maximum = nominal_thickness_mm - tolerance, nominal_thickness_mm + tolerance
    bosses = {}
    for role in ('forward_boss', 'rear_boss'):
        boss = getattr(datums, role)
        row = {'opposed_for_projection': None, 'thickness_mm': None, 'interval_mm': None,
               'status': 'unknown'}
        if boss is not None:
            axis = unit(boss.caliper_face.outward_normal)
            other = unit(boss.washer_seat.outward_normal)
            opposed = math.dist(axis, [-value for value in other]) <= 1e-8
            row['opposed_for_projection'] = opposed
            if opposed:
                delta = sub(boss.caliper_face.point_mm, boss.washer_seat.point_mm)
                measured = Decimal(str(round(math.fsum(a * b for a, b in zip(delta, axis)), 9)))
                if measured > 0:
                    uncertainty = Decimal(str(boss.uncertainty_mm))
                    interval = max(Decimal(0), measured - uncertainty), measured + uncertainty
                    row.update(thickness_mm=float(measured), interval_mm=list(map(float, interval)),
                               status=_classification(interval, boss.evidence, minimum, maximum))
        bosses[role] = row
    return {
        'check': 'sram_rear_flat_mount_thickness',
        'source': REAR_FLAT_MOUNT_THICKNESS_SOURCE.copy(),
        'nominal_thickness_mm': nominal_thickness_mm,
        'published_range_mm': [float(minimum), float(maximum)],
        'datums': datums.model_dump(mode='json'),
        'bosses': bosses,
        'status': _overall_status(bosses),
        'scope': ('Frame material between the caliper mating plane and the washer seating plane. '
                  'Flatness, parallelism tolerances, washer support, slot geometry, bolt length, '
                  'engagement, compatibility and installation safety are outside this check.'),
    }


def rear_flat_mount_lateral(hub_spacing_mm: RearFlatMountHubSpacing,
                            datums: RearFlatMountLateralDatums) -> dict:
    """Compare nominal C with each declared slot centreline offset."""
    from .geometry import sub, unit

    if hub_spacing_mm not in REAR_FLAT_MOUNT_LATERAL_MM:
        raise PublicInputError('Select a hub spacing from the SRAM dimension C table')
    nominal = REAR_FLAT_MOUNT_LATERAL_MM[hub_spacing_mm]
    normal = unit(datums.dropout_face.outward_normal)
    uncertainty = Decimal(str(datums.uncertainty_mm))
    slots = {}
    for role in ('forward_slot', 'rear_slot'):
        slot = getattr(datums, role)
        row = {'parallel_for_projection': None, 'offset_mm': None, 'deviation_mm': None, 'interval_mm': None}
        if slot is not None:
            parallel = abs(math.fsum(a * b for a, b in zip(unit(slot.direction), normal))) <= 1e-8
            row['parallel_for_projection'] = parallel
            if parallel:
                delta = sub(slot.point_mm, datums.dropout_face.point_mm)
                offset = Decimal(str(round(math.fsum(a * b for a, b in zip(delta, normal)), 9)))
                row.update(offset_mm=float(offset), deviation_mm=float(offset - nominal),
                           interval_mm=[float(offset - uncertainty), float(offset + uncertainty)])
        slots[role] = row
    return {
        'check': 'sram_rear_flat_mount_lateral',
        'source': REAR_FLAT_MOUNT_LATERAL_SOURCE.copy(),
        'hub_spacing_mm': hub_spacing_mm,
        'nominal_offset_mm': float(nominal),
        'published_tolerance_mm': None,
        'datums': datums.model_dump(mode='json'),
        'slots': slots,
        'status': 'measured' if all(row['offset_mm'] is not None for row in slots.values()) else 'unknown',
        'scope': ('Dimension C only: signed distance from the brake-side dropout hub seating face to each '
                  'slot centreline, positive toward the hub. The drawing supplies no explicit dimensional '
                  'tolerance on C. The rotor seating plane depends on the hub specification. Slot form, '
                  'GD&T, compatibility and installation safety are outside this check.'),
    }


def front_flat_thru_slots(datums: FrontFlatThruSlots) -> dict:
    """Compare the two slot cross-section dimensions from the front thru-bolt fork drawing."""
    limits = {
        'overall_width': (Decimal('7.2'), Decimal('8.7')),
        'minor_dimension': (Decimal('5.1'), Decimal('5.3')),
    }
    slots = {}
    for role in ('upper_slot', 'lower_slot'):
        slot = getattr(datums, role)
        dimensions = {}
        for key, bounds in limits.items():
            measurement = getattr(slot, key) if slot is not None else None
            values = (measurement or ForkMountDimension()).model_dump()
            interval = _measurement_interval('value_mm', **values)
            dimensions[key] = {
                'published_range_mm': list(map(float, bounds)),
                'measurement': {**values, 'interval_mm': list(map(float, interval)) if interval else None},
                'status': _classification(interval, values['evidence'], *bounds),
            }
        slots[role] = {'dimensions': dimensions, 'status': _overall_status(dimensions)}
    return {
        'check': 'sram_front_flat_thru_slot_dimensions',
        'source': {
            **FRONT_FLAT_MOUNT_BRACKET_SOURCE,
            'page': 84,
            'figure': 'Flat Mount Thru Bolt Fork Specification',
            'url': FRONT_FLAT_MOUNT_BRACKET_SOURCE['url'].replace('#page=83', '#page=84'),
        },
        'datums': datums.model_dump(mode='json'),
        'slots': slots,
        'status': _overall_status(slots),
        'scope': ('Two rounded slot cross-section dimensions only. Overall width runs end to end, '
                  'and minor dimension runs between the straight sidewalls. Through-depth, slot '
                  'position and orientation, GD&T, fastener support, compatibility and safety are outside this check.'),
    }


def front_flat_mount_bracket(rotor_pair: FrontFlatMountBracketRow, datums: FrontFlatMountBracketDatums) -> dict:
    """Measure dimensions A and B from the declared fork datums in section Z–Z."""
    from .geometry import cross, sub, unit

    if rotor_pair not in FRONT_FLAT_MOUNT_BRACKET_MM:
        raise PublicInputError('Select a published SRAM front bracket rotor pair')
    nominal_a, nominal_b = FRONT_FLAT_MOUNT_BRACKET_MM[rotor_pair]
    uncertainty = Decimal(str(datums.uncertainty_mm))

    def row(nominal, value=None, reason=None, *, nonnegative=False, uncertainty=uncertainty):
        measurement = {'nominal_mm': nominal, 'published_tolerance_mm': None, 'measured_mm': None,
                       'deviation_mm': None, 'interval_mm': None, 'reason': reason}
        if value is not None:
            measured = Decimal(str(round(value, 9)))
            lower = measured - uncertainty
            if nonnegative:
                lower = max(Decimal(0), lower)
            measurement.update(measured_mm=float(measured), deviation_mm=float(measured - Decimal(str(nominal))),
                               interval_mm=[float(lower), float(measured + uncertainty)])
        return measurement

    def dot(a, b):
        return math.fsum(x * y for x, y in zip(a, b))

    axle_direction = unit(datums.axle.direction)
    upper_normal = unit(datums.upper_face.outward_normal)
    lower_normal = unit(datums.lower_face.outward_normal)
    common_orientation = math.dist(upper_normal, lower_normal) <= 1e-8
    a_faces = {}
    for role, normal in (('upper_face', upper_normal), ('lower_face', lower_normal)):
        if not common_orientation:
            a_faces[role] = row(nominal_a, reason='inconsistent_mount_face_normals')
        elif abs(dot(axle_direction, normal)) > 1e-8:
            a_faces[role] = row(nominal_a, reason='axle_not_parallel_to_mount_face')
        else:
            delta = sub(getattr(datums, role).point_mm, datums.axle.point_mm)
            a_faces[role] = row(nominal_a, dot(delta, normal))

    if datums.lower_bore is None:
        b = row(nominal_b, reason='lower_bore_missing_or_ambiguous')
    elif a_faces['lower_face']['reason'] is not None:
        b = row(nominal_b, reason=a_faces['lower_face']['reason'])
    elif math.hypot(*cross(unit(datums.lower_bore.direction), lower_normal)) > 1e-8:
        b = row(nominal_b, reason='lower_bore_not_normal_to_mount_face')
    else:
        delta = sub(datums.lower_bore.point_mm, datums.axle.point_mm)
        side_direction = unit(cross(axle_direction, lower_normal))
        b = row(nominal_b, abs(dot(delta, side_direction)), nonnegative=True)

    optional = ('lateral', 'complete_thread_depth')
    report = {
        'check': 'sram_front_flat_mount_bracket',
        'source': FRONT_FLAT_MOUNT_BRACKET_SOURCE.copy(),
        'rotor_pair': rotor_pair,
        'datums': datums.model_dump(mode='json', exclude={name for name in optional if getattr(datums, name) is None}),
        'dimension_a': a_faces,
        'dimension_b': b,
        'status': 'measured' if b['reason'] is None and all(face['reason'] is None for face in a_faces.values())
        else 'unknown',
        'scope': ('Front bracket fork only. A is signed toward the bracket. B is the magnitude projected '
                  'along the mounting faces in side view, to the declared lower bore. A and B are nominal '
                  'comparisons. GD&T, bore identity on physical parts, threads, rotor position, compatibility '
                  'and installation safety are outside this check.'),
    }
    if (lateral := datums.lateral) is not None:
        normal = unit(lateral.dropout_face.outward_normal)
        axle_normal = math.hypot(*cross(axle_direction, normal)) <= 1e-8
        lateral_uncertainty = Decimal(str(lateral.uncertainty_mm))
        lower, upper = datums.lower_bore, lateral.upper_bore
        same_axis = False
        if lower is not None and upper is not None:
            direction = unit(lower.direction)
            same_axis = (math.hypot(*cross(direction, unit(upper.direction))) <= 1e-8
                         and math.hypot(*cross(direction, sub(upper.point_mm, lower.point_mm))) <= 1e-8)
        bores = {}
        for role, bore in (('lower_bore', lower), ('upper_bore', upper)):
            reason = None
            offset = None
            if bore is None:
                reason = 'bore_missing_or_ambiguous'
            elif same_axis:
                reason = 'upper_and_lower_bore_share_axis'
            elif not axle_normal:
                reason = 'axle_not_normal_to_dropout_face'
            elif abs(dot(unit(bore.direction), normal)) > 1e-8:
                reason = 'bore_not_parallel_to_dropout_face'
            else:
                offset = dot(sub(lateral.dropout_face.point_mm, bore.point_mm), normal)
            bores[role] = row(1.7, offset, reason, uncertainty=lateral_uncertainty)
        report['lateral'] = {
            'bores': bores,
            'status': 'measured' if all(bore['reason'] is None for bore in bores.values()) else 'unknown',
            'scope': ('Basic distance from brake-side hub seating plane D to each hole axis, positive '
                      'away from the hub. The bore axes are compared independently. The drawing defers '
                      'the rotor mounting face to the hub specification. The position GD&T is not a '
                      'scalar offset tolerance.'),
        }
    if (depths := datums.complete_thread_depth) is not None:
        report['scope'] += ' The separate complete_thread_depth section compares declared depths only.'
        minimum = Decimal('10.0')
        bores = {
            role: _complete_thread_depth(getattr(depths, role), minimum)
            for role in ('upper_bore', 'lower_bore')
        }
        report['complete_thread_depth'] = {
            'published_thread_designation': 'M5×0.8–6H',
            'published_minimum_mm': float(minimum),
            'bores': bores,
            'status': _overall_status(bores),
            'datum': ('Axial span of continuous complete internal thread in each fork mounting bore, '
                      'excluding chamfer and incomplete thread runout.'),
            'scope': ('Comparison of declared depth intervals only. Drilled or smooth CAD bore depth, '
                      'thread designation and quality, bolt engagement, torque, compatibility and '
                      'installation safety are outside this measurement.'),
        }
    return report


def is_fork_axle_datum(configuration=None, datums: ISForkAxleDatums | None = None):
    """Screen axle-to-bore offsets for measured, parallel CAD or bench axes."""
    def unit(direction):
        length = math.hypot(*direction)
        return [value / length for value in direction]

    applicable = configuration == IS_FORK_CONFIGURATION
    dimensions = {}
    for name, bounds in (
        ('upper', (Decimal('87.20'), Decimal('87.40'))),
        ('lower', (Decimal('49.60'), Decimal('49.80'))),
    ):
        dimension = {'published_range_mm': list(map(float, bounds)), 'status': 'unknown'}
        if applicable and datums is not None:
            axle = datums.axle
            hole = getattr(datums, f'{name}_hole')
            axis = unit(axle.direction)
            direction = unit(hole.direction)
            sign = 1 if math.fsum(a * b for a, b in zip(axis, direction)) >= 0 else -1
            # Numerical guard for extracting a radial datum, not an angular fit allowance.
            parallel = math.dist(axis, [sign * value for value in direction]) <= 1e-8
            dimension['parallel_for_projection'] = parallel
            if parallel:
                delta = [b - a for a, b in zip(axle.point_mm, hole.point_mm)]
                axial = math.fsum(a * b for a, b in zip(axis, delta))
                offset = math.hypot(*(value - axial * axis_value for value, axis_value in zip(delta, axis)))
                uncertainty = Decimal(str(getattr(datums, f'{name}_uncertainty_mm')))
                # Eliminate floating arithmetic noise before applying decimal drawing bounds.
                measured = Decimal(str(round(offset, 9)))
                interval = max(Decimal(0), measured - uncertainty), measured + uncertainty
                dimension.update(offset_mm=offset, interval_mm=list(map(float, interval)),
                                 status=_classification(interval, datums.evidence, *bounds))
        dimensions[name] = dimension
    return {
        'check': 'sram_is_fork_axle_datum',
        'source': IS_FORK_SOURCE.copy(),
        'configuration': configuration,
        'supported_configuration': IS_FORK_CONFIGURATION,
        'applicable': applicable,
        'datums': datums.model_dump(mode='json') if datums is not None else None,
        'dimensions': dimensions,
        'status': _overall_status(dimensions),
        'scope': ('Side-view distance from the wheel axis to each declared bore axis. '
                  'Generic brake markers do not supply bore datums. Clocking around the wheel axis, '
                  'face location, caliper and rotor clearance, fit and safety are outside this check.'),
    }


def post_mount_lateral_datum(configuration=None, hub_standard=None, offset_mm=None, uncertainty_mm=None, evidence=None):
    """Compare a declared signed rear mount location with dimension X of the selected hub row."""
    interval = _measurement_interval('offset_mm', offset_mm, uncertainty_mm, evidence, signed=True)
    applicable = configuration == POST_MOUNT_CONFIGURATION and hub_standard in POST_MOUNT_LATERAL_NOMINAL_MM
    nominal = POST_MOUNT_LATERAL_NOMINAL_MM[hub_standard] if applicable else None
    deviation = None
    status = 'unknown'
    if nominal is not None and interval is not None and evidence is not None:
        deviation = Decimal(str(offset_mm)) - nominal
        status = 'nominal_in_interval' if interval[0] <= nominal <= interval[1] else 'nominal_outside_interval'
    return {
        'check': 'sram_rear_post_mount_lateral_datum',
        'source': {**POST_MOUNT_SOURCE, 'dimension': 'X', 'section': 'Y-Y'},
        'configuration': configuration,
        'supported_configuration': POST_MOUNT_CONFIGURATION,
        'hub_standard': hub_standard,
        'supported_hub_standards': list(POST_MOUNT_LATERAL_NOMINAL_MM),
        'applicable': applicable,
        'datum': ('Dimension X normal to the brake-side dropout face shown in section Y-Y, '
                  'to the two-hole pattern centreline. Positive on the side shown by the drawing; '
                  'negative on the opposite side.'),
        'published_nominal_mm': float(nominal) if nominal is not None else None,
        'published_linear_tolerance_mm': None,
        'measurement': {'offset_mm': offset_mm, 'uncertainty_mm': uncertainty_mm, 'evidence': evidence,
                        'interval_mm': list(map(float, interval)) if interval is not None else None},
        'deviation_from_nominal_mm': float(deviation) if deviation is not None else None,
        'status': status,
        'scope': ('Comparison with a published nominal location only. This does not evaluate the drawing’s '
                  'geometric tolerances, rotor plane, hole axes, mounting faces, adapter or fit.'),
    }


def zipp_rear_rotor_seat(configuration=None, hub_standard=None, offset_mm=None, uncertainty_mm=None, evidence=None):
    """Compare measured hub dimension D with the selected Zipp rear ISO six-bolt drawing row."""
    interval = _measurement_interval('offset_mm', offset_mm, uncertainty_mm, evidence, signed=True)
    applicable = configuration == ZIPP_ROTOR_SEAT_CONFIGURATION and hub_standard in ZIPP_ROTOR_SEAT_NOMINAL_MM
    nominal = ZIPP_ROTOR_SEAT_NOMINAL_MM[hub_standard] if applicable else None
    tolerance = Decimal('0.2')
    bounds = (nominal - tolerance, nominal + tolerance) if nominal is not None else None
    return {
        'check': 'zipp_rear_iso_6_bolt_rotor_seat',
        'source': ZIPP_ROTOR_SEAT_SOURCE.copy(),
        'configuration': configuration,
        'supported_configuration': ZIPP_ROTOR_SEAT_CONFIGURATION,
        'hub_standard': hub_standard,
        'supported_hub_standards': list(ZIPP_ROTOR_SEAT_NOMINAL_MM),
        'applicable': applicable,
        'datum': ('Axial distance D from the brake-side hub endcap dropout-contact plane to the '
                  'six-bolt rotor seating face, positive toward the hub centre.'),
        'published_nominal_mm': float(nominal) if nominal is not None else None,
        'published_range_mm': list(map(float, bounds)) if bounds is not None else None,
        'measurement': {'offset_mm': offset_mm, 'uncertainty_mm': uncertainty_mm, 'evidence': evidence,
                        'interval_mm': list(map(float, interval)) if interval is not None else None},
        'status': _classification(interval, evidence, *bounds) if bounds is not None else 'unknown',
        'scope': ('Comparison of the declared hub rotor seating face only. Rotor braking-track centre plane, '
                  'caliper alignment, mounting tolerance stack-up and installation fit are outside this check.'),
    }
