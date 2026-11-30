"""Read-only axial stack evidence for the modeled front end."""

import math

from pydantic import Field, StrictFloat

from .diagnostics import PublicInputError
from . import native_runtime
from .models import StrictModel


class FrontStackMeasurements(StrictModel):
    lower_headset_stack_mm: StrictFloat | None = Field(
        default=None, ge=0, le=100, description='Axial distance from crown-race seat to lower head-tube face.')
    upper_headset_stack_mm: StrictFloat | None = Field(
        default=None, ge=0, le=100, description='Axial distance from upper head-tube face to top of the installed cover.')
    available_steerer_mm: StrictFloat | None = Field(
        default=None, gt=0, le=1000, description='Axial distance from crown-race seat to the actual steerer end.')


def check_front_stack(document: dict, measurements: FrontStackMeasurements | None = None) -> dict:
    """Check axial reach to the nominal stem top without interpreting it as a cut length."""
    solved = native_runtime.run('assembly.solve', {'document': document})
    front = solved.get('front_end')
    if front is None:
        raise PublicInputError('Mount a front end before checking the steerer stack.')
    points = solved['geometry']['points']
    datums = front['datums']
    lengths = {body['id']: math.dist(body['start_mm'], body['end_mm']) for body in front['primitives']}
    model = {
        'head_tube_mm': math.dist(points['head_bottom'], points['head_top']),
        'lower_headset_stack_mm': lengths.get('headset_lower', 0.0),
        'upper_headset_stack_mm': lengths.get('headset_upper', 0.0),
        'spacer_below_stem_mm': lengths.get('spacers', 0.0),
        'stem_clamp_height_mm': lengths['stem_steerer_clamp'],
        'required_to_stem_top_mm': math.dist(datums['fork_crown'], datums['steerer_top']),
    }

    measured = measurements or FrontStackMeasurements()
    supplied = measured.model_dump()
    missing = [name for name, value in supplied.items() if value is None]
    required = None
    if measured.lower_headset_stack_mm is not None and measured.upper_headset_stack_mm is not None:
        required = math.fsum((measured.lower_headset_stack_mm, measured.upper_headset_stack_mm,
                              model['head_tube_mm'], model['spacer_below_stem_mm'], model['stem_clamp_height_mm']))
    delta = None
    status = 'unknown'
    if required is not None and measured.available_steerer_mm is not None:
        delta = measured.available_steerer_mm - required
        if abs(delta) <= 1e-9:
            delta = 0.0
        status = 'short_of_nominal_top' if delta < 0 else 'reaches_nominal_top'
    return {
        'check': 'front_stack_to_stem_top',
        'status': status,
        'model': model,
        'measurements': supplied,
        'measurements_requested': missing,
        'required_with_measured_headset_mm': required,
        'available_minus_required_mm': delta,
        'scope': ('Axial reach to the nominal top of the stem. The measured headset values replace model '
                  'headset heights only in this calculation. The frame, spacer and clamp dimensions come '
                  'from the model. Cutting, clamping overlap, tapered sections, preload and compatibility '
                  'are outside this check.'),
    }
