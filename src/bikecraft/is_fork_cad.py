"""Read selected cylindrical axes from an isolated SolidCraft CAD copy."""
import asyncio
import math
import os
from pathlib import Path
import shutil
import tempfile
from typing import Annotated

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from pydantic import BaseModel, ConfigDict, Field, StrictFloat, StringConstraints

from .brake_evidence import ISForkAxleDatums, is_fork_axle_datum
from .geometry import add, scale, sub, unit
from .reference_mount import _check_clearance
from .solidcraft import _sha256, backend_identity, decode_result

_Name = Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=200)]
_MAX_CAD_BYTES = 32 * 1024 * 1024
_SCOPE = 'Central cylindrical bore witness on the selected CAD body.'


class CADBoreSelector(BaseModel):
    model_config = ConfigDict(extra='forbid')

    body: _Name
    diameter_mm: StrictFloat = Field(ge=1, le=100)
    face: _Name | None = None


class ISForkCADSelection(BaseModel):
    model_config = ConfigDict(extra='forbid')

    axle: CADBoreSelector
    upper_hole: CADBoreSelector
    lower_hole: CADBoreSelector
    upper_uncertainty_mm: StrictFloat = Field(ge=0, le=1000)
    lower_uncertainty_mm: StrictFloat = Field(ge=0, le=1000)
    evidence: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=500)]


async def _measure_bore(call, selector, role, bodies):
    if bodies.count(selector.body) != 1:
        raise ValueError(f'{role}: CAD body is missing or ambiguous')
    measured = await call('measure', {'body': selector.body, 'summary': True})
    if (len(measured['bodies']) != 1 or measured['bodies'][0]['name'] != selector.body
            or measured['bodies'][0].get('closed') is not True):
        raise ValueError(f'{role}: expected one closed CAD body')
    topology = await call('body_topology', {'body': selector.body, 'faces': 'cylinders'})
    matches = [row for row in topology.get('cylinders', [])
               if abs(2 * row['radius'] - selector.diameter_mm) <= .05
               and (selector.face is None or selector.face in row['names'])]
    if len(matches) != 1:
        raise ValueError(f'{role}: expected one cylindrical axis, found {len(matches)}')
    bore, = matches
    if not bore['names']:
        raise ValueError(f'{role}: cylinder has no CAD face identity')
    faces = await call('body_topology', {'body': selector.body, 'faces': 'all'})
    exact = {row['name'] for row in faces['faces'] if row.get('exact') is True and row.get('cylinder')}
    if not set(bore['names']) <= exact:
        raise ValueError(f'{role}: cylinder is not exact CAD geometry')

    radius = bore['radius']
    direction = unit(bore['axis'])
    low, high = bore['extent']
    height = (high - low) / 2
    if not math.isfinite(height) or height < .1:
        raise ValueError(f'{role}: insufficient cylindrical extent')
    base = add(bore['origin'], scale(direction, low + height / 2))
    # One probe checks the void just inside the cylinder. The second crosses
    # its boundary and must find the expected annular material outside it.
    inner, outer = radius - .005, radius + .02
    for label, probe_radius in (('void', inner), ('wall', outer)):
        probe = f'BikeCraft_IS_{role}_{label}'
        if probe in bodies:
            raise ValueError('CAD body conflicts with a reserved witness name')
        created = await call('execute', {'command': 'solid.cylinder', 'params': {
            'diameter': 2 * probe_radius, 'height': height, 'base': base, 'axis': direction,
            'operation': 'new', 'body_name': probe}})
        if created.get('created_bodies') != [probe]:
            raise ValueError(f'{role}: CAD probe was not created unambiguously')
        result = await _check_clearance(call, selector.body, probe, _SCOPE)
        if label == 'void' and result['status'] != 'separated':
            raise ValueError(f'{role}: cylindrical axis does not have a verified bore void')
        if label == 'wall':
            expected = math.pi * (outer**2 - radius**2) * height
            if (result['status'] != 'envelope_overlap' or
                    not math.isclose(result['overlap_volume_mm3'], expected, rel_tol=.02, abs_tol=1e-5)):
                raise ValueError(f'{role}: material around the selected cylinder is inconclusive')
    return {'body': selector.body, 'faces': bore['names'], 'diameter_mm': 2 * radius,
            'point_mm': bore['origin'], 'direction': direction}


def _coincident(first, second):
    axis, other = first['direction'], second['direction']
    alignment = math.fsum(a * b for a, b in zip(axis, other))
    delta = sub(first['point_mm'], second['point_mm'])
    axial = math.fsum(a * b for a, b in zip(delta, axis))
    return abs(alignment) >= 1 - 1e-12 and math.hypot(*sub(delta, scale(axis, axial))) <= 1e-7


async def is_fork_axle_from_cad(path: Path, selection: ISForkCADSelection, configuration: str) -> dict:
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable:
        raise ValueError('solidcraft-cli is required to measure fork CAD')
    suffix = path.suffix.lower()
    if suffix not in ('.sc', '.solidcraft', '.step', '.stp') or not path.is_file():
        raise ValueError('Choose a local SolidCraft or STEP CAD file')
    with path.open('rb') as source:
        data = source.read(_MAX_CAD_BYTES + 1)
    if not 0 < len(data) <= _MAX_CAD_BYTES:
        raise ValueError('CAD input must be nonempty and at most 32 MiB')

    with tempfile.TemporaryDirectory(prefix='bikecraft-is-fork-') as temporary:
        copy = Path(temporary).resolve() / f'fork{suffix}'
        copy.write_bytes(data)
        digest = _sha256(copy)
        server = StdioServerParameters(command=executable, args=['mcp', '--headless', '--allow-path', str(copy.parent)])
        try:
            async with asyncio.timeout(120):
                async with stdio_client(server) as (read, write):
                    async with ClientSession(read, write) as session:
                        await session.initialize()

                        async def call(name, args):
                            return decode_result(await session.call_tool(name, args))

                        opened = await call('open', {'path': str(copy)})
                        if opened.get('errors') or opened.get('warnings'):
                            raise ValueError('SolidCraft did not open the CAD file cleanly')
                        design = await call('inspect_design', {'measure': False, 'sketches': False})
                        if any(feature.get('error') for feature in design['timeline']):
                            raise ValueError('SolidCraft CAD timeline contains errors')
                        bodies = [body['name'] for body in design['bodies']]
                        roles = ('axle', 'upper_hole', 'lower_hole')
                        axes = {role: await _measure_bore(call, getattr(selection, role), role, bodies)
                                for role in roles}
        except ExceptionGroup as exc:
            cause = exc
            while isinstance(cause, ExceptionGroup) and len(cause.exceptions) == 1:
                cause = cause.exceptions[0]
            raise ValueError(f'SolidCraft could not verify the CAD bores: {cause}') from exc
        except TimeoutError as exc:
            raise ValueError('SolidCraft timed out while measuring the CAD bores') from exc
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
                                 'scope': _SCOPE + ' Full through-hole continuity is unevaluated.'}
    return report
