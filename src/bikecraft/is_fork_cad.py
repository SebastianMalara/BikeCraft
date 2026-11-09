"""Read selected IS fork cylindrical axes from an isolated CAD copy."""
import math
from pathlib import Path
from typing import Annotated

from pydantic import BaseModel, ConfigDict, Field, StrictFloat, StringConstraints

from .brake_cad import CADBoreSelector, measure_bore, open_brake_cad
from .brake_evidence import ISForkAxleDatums, is_fork_axle_datum
from .geometry import scale, sub
from .solidcraft import backend_identity


class ISForkCADSelection(BaseModel):
    model_config = ConfigDict(extra='forbid')

    axle: CADBoreSelector
    upper_hole: CADBoreSelector
    lower_hole: CADBoreSelector
    upper_uncertainty_mm: StrictFloat = Field(ge=0, le=1000)
    lower_uncertainty_mm: StrictFloat = Field(ge=0, le=1000)
    evidence: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=500)]


def _coincident(first, second):
    axis, other = first['direction'], second['direction']
    alignment = math.fsum(a * b for a, b in zip(axis, other))
    delta = sub(first['point_mm'], second['point_mm'])
    axial = math.fsum(a * b for a, b in zip(delta, axis))
    return abs(alignment) >= 1 - 1e-12 and math.hypot(*sub(delta, scale(axis, axial))) <= 1e-7


async def is_fork_axle_from_cad(path: Path, selection: ISForkCADSelection, configuration: str) -> dict:
    roles = ('axle', 'upper_hole', 'lower_hole')
    async with open_brake_cad(path) as (call, bodies, digest):
        axes = {role: await measure_bore(call, getattr(selection, role), role, bodies)
                for role in roles}
    if any(_coincident(axes[first], axes[second]) for first, second in (
        ('axle', 'upper_hole'), ('axle', 'lower_hole'), ('upper_hole', 'lower_hole'),
    )):
        raise ValueError('The CAD roles must identify three distinct axes')
    datums = ISForkAxleDatums.model_validate({
        **{role: {key: axes[role][key] for key in ('point_mm', 'direction')} for role in roles},
        **selection.model_dump(exclude=set(roles)),
    })
    report = is_fork_axle_datum(configuration, datums)
    report['cad_measurement'] = {'sha256': digest, 'backend': backend_identity(), 'axes': axes,
                                 'scope': ('Central cylindrical bore witness on the selected CAD body. '
                                           'Full through-hole continuity is unevaluated.')}
    return report
