"""Narrow, user-evidenced checks against a published brake application."""
from decimal import Decimal

from pydantic import BaseModel, ConfigDict, Field, StrictFloat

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


class BoltProjection(BaseModel):
    model_config = ConfigDict(extra='forbid')

    projection_mm: StrictFloat | None = Field(
        default=None, description='Signed axial position of the bolt tip from the mating face, positive toward the caliper.')
    uncertainty_mm: StrictFloat | None = Field(default=None, description='Declared symmetric measurement uncertainty.')
    evidence: str | None = Field(default=None, description='Description identifying this measured bolt and setup.')


def _measurement_interval(field, value_mm, uncertainty_mm, evidence, *, signed=False):
    minimum = -1000 if signed else 0
    for name, value, lower in ((field, value_mm, minimum), ('uncertainty_mm', uncertainty_mm, 0)):
        if value is not None and (isinstance(value, bool) or not isinstance(value, (int, float))
                                  or not lower <= value <= 1000):
            raise ValueError(f'{name} must be a finite number between {lower} and 1000 mm')
    if not signed and value_mm == 0:
        raise ValueError(f'{field} must be positive')
    if uncertainty_mm is not None and value_mm is None:
        raise ValueError(f'uncertainty_mm requires {field}')
    if not signed and value_mm is not None and uncertainty_mm is not None and uncertainty_mm >= value_mm:
        raise ValueError('uncertainty interval must remain positive')
    if evidence is not None and (not isinstance(evidence, str) or not evidence.strip() or len(evidence) > 500):
        raise ValueError('evidence must be a non-empty description of at most 500 characters')
    if value_mm is None or uncertainty_mm is None:
        return None
    value, uncertainty = Decimal(str(value_mm)), Decimal(str(uncertainty_mm))
    return value - uncertainty, value + uncertainty


def _classification(interval, evidence, minimum, maximum):
    if interval is not None and evidence is not None:
        lower, upper = interval
        if lower >= minimum and upper <= maximum:
            return 'within'
        if upper < minimum or lower > maximum:
            return 'outside'
    return 'unknown'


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
    states = {bolt['status'] for bolt in bolts.values()}
    status = 'outside' if 'outside' in states else 'unknown' if 'unknown' in states else 'within'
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
        'status': status,
        'scope': ('Comparison of user-declared projection intervals only. Usable thread engagement, bottoming, '
                  'clamping, compatibility and installation safety are outside this check.'),
    }
