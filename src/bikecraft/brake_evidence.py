"""Narrow, user-evidenced checks against a published brake application."""
import math
from decimal import Decimal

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


def shorty_boss_spacing(spacing_mm=None, uncertainty_mm=None, evidence=None):
    """Compare declared centre spacing and symmetric uncertainty with 79–82 mm.

    The range is specific to SRAM Shorty Ultimate, not a cantilever standard.
    No input is inferred from generic model geometry. Partial evidence is unknown.
    """
    for name, value in (('spacing_mm', spacing_mm), ('uncertainty_mm', uncertainty_mm)):
        if value is not None and (isinstance(value, bool) or not isinstance(value, (int, float))
                                  or not math.isfinite(value) or value < 0 or value > 1000):
            raise ValueError(f'{name} must be a finite number between 0 and 1000 mm')
    if spacing_mm == 0:
        raise ValueError('spacing_mm must be positive')
    if uncertainty_mm is not None and spacing_mm is None:
        raise ValueError('uncertainty_mm requires spacing_mm')
    if spacing_mm is not None and uncertainty_mm is not None and uncertainty_mm >= spacing_mm:
        raise ValueError('uncertainty interval must remain positive')
    if evidence is not None and (not isinstance(evidence, str) or not evidence.strip() or len(evidence) > 500):
        raise ValueError('evidence must be a non-empty description of at most 500 characters')
    interval = None
    status = 'unknown'
    if spacing_mm is not None and uncertainty_mm is not None:
        spacing, uncertainty = Decimal(str(spacing_mm)), Decimal(str(uncertainty_mm))
        lower, upper = spacing - uncertainty, spacing + uncertainty
        interval = [float(lower), float(upper)]
        if evidence is not None:
            if lower >= 79 and upper <= 82:
                status = 'within'
            elif upper < 79 or lower > 82:
                status = 'outside'
    return {
        'check': 'sram_shorty_ultimate_boss_spacing',
        'source': SOURCE.copy(),
        'applicability': 'SRAM Shorty Ultimate brake; boss centre-to-centre spacing only.',
        'published_range_mm': [79.0, 82.0],
        'measurement': {'spacing_mm': spacing_mm, 'uncertainty_mm': uncertainty_mm,
                        'evidence': evidence, 'interval_mm': interval},
        'status': status,
        'scope': ('Comparison of user-declared spacing interval only; not verification of the measurement, '
                  'mounting, rim, pads, cable, mechanical function or product compatibility.'),
    }
