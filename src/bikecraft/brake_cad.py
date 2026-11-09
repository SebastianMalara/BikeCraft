"""Read named exact geometry in an isolated SolidCraft CAD copy."""
import asyncio
from contextlib import asynccontextmanager
import math
import os
from pathlib import Path
import shutil
import tempfile
from typing import Annotated

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from pydantic import BaseModel, ConfigDict, Field, StrictFloat, StringConstraints

from .geometry import add, scale, sub, unit
from .reference_mount import _check_clearance
from .solidcraft import _sha256, decode_result

_Name = Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=200)]
_MAX_CAD_BYTES = 32 * 1024 * 1024
_SCOPE = 'Central cylindrical bore witness on the selected CAD body.'


class CADBoreSelector(BaseModel):
    model_config = ConfigDict(extra='forbid')

    body: _Name
    diameter_mm: StrictFloat = Field(ge=1, le=100)
    face: _Name | None = None


class CADPlaneSelector(BaseModel):
    model_config = ConfigDict(extra='forbid')

    body: _Name
    face: _Name


class CADSlotSelector(BaseModel):
    model_config = ConfigDict(extra='forbid')

    body: _Name
    end_faces: tuple[_Name, _Name]


async def _require_closed_body(call, body, role, bodies):
    if bodies.count(body) != 1:
        raise ValueError(f'{role}: CAD body is missing or ambiguous')
    measured = await call('measure', {'body': body, 'summary': True})
    if (len(measured['bodies']) != 1 or measured['bodies'][0]['name'] != body
            or measured['bodies'][0].get('closed') is not True):
        raise ValueError(f'{role}: expected one closed CAD body')


async def measure_plane(call, selector, role, bodies):
    await _require_closed_body(call, selector.body, role, bodies)
    topology = await call('body_topology', {'body': selector.body, 'faces': 'all'})
    matches = [face for face in topology['faces'] if face['name'] == selector.face]
    if len(matches) != 1 or matches[0].get('exact') is not True or not matches[0].get('plane_normal'):
        raise ValueError(f'{role}: expected one exact named planar face')
    plane, = matches
    return {'body': selector.body, 'face': selector.face,
            'point_mm': plane['point'], 'outward_normal': plane['plane_normal']}


async def measure_bore(call, selector, role, bodies):
    await _require_closed_body(call, selector.body, role, bodies)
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


async def measure_slot_center(call, selector, role, bodies, *, include_dimensions=False):
    """Extract a slot centreline from two named half-cylinder end surfaces."""
    await _require_closed_body(call, selector.body, role, bodies)
    if selector.end_faces[0] == selector.end_faces[1]:
        raise ValueError(f'{role}: select two distinct slot end faces')
    topology = await call('body_topology', {'body': selector.body, 'faces': 'cylinders'})
    raw_faces = await call('body_topology', {'body': selector.body, 'faces': 'all'})
    cylinders = []
    for name in selector.end_faces:
        matches = [row for row in topology['cylinders'] if name in row['names']]
        if len(matches) != 1:
            raise ValueError(f'{role}: expected one cylindrical end for {name}')
        cylinder, = matches
        faces = [face for face in raw_faces['faces'] if face['name'] in cylinder['names']
                 and face.get('exact') is True and face.get('cylinder')]
        extent = cylinder['extent'][1] - cylinder['extent'][0]
        if extent <= .1 or len(faces) != len(cylinder['names']):
            raise ValueError(f'{role}: expected an exact cylindrical slot end')
        cylinders.append(cylinder)

    first, second = cylinders
    axis, other = unit(first['axis']), unit(second['axis'])
    sign = 1 if math.fsum(a * b for a, b in zip(axis, other)) >= 0 else -1
    delta = sub(second['origin'], first['origin'])
    axial = math.fsum(a * b for a, b in zip(delta, axis))
    if (math.dist(axis, scale(other, sign)) > 1e-8 or math.hypot(*sub(delta, scale(axis, axial))) <= 1e-7
            or abs(first['radius'] - second['radius']) > 1e-6):
        raise ValueError(f'{role}: slot ends must have distinct parallel axes and equal radii')
    interval = sorted(axial + sign * value for value in second['extent'])
    if math.dist(first['extent'], interval) > 1e-5:
        raise ValueError(f'{role}: slot ends must share an axial extent')
    # Both caps must connect to the same planar sidewalls along axial
    # tangent edges. Use their geometry rather than tessellated face area.
    def adjacent(cylinder):
        neighbors = {}
        names = set(cylinder['names'])
        extent = cylinder['extent'][1] - cylinder['extent'][0]
        for edge in raw_faces['edges']:
            pair = set(edge['name'].rsplit('~', 1)[0].split('|'))
            if len(pair) != 2 or len(pair & names) != 1:
                continue
            vector = sub(edge['end'], edge['start'])
            projected = math.fsum(a * b for a, b in zip(vector, axis))
            if (abs(abs(projected) - extent) > 1e-5
                    or math.hypot(*sub(vector, scale(axis, projected))) > 1e-5
                    or abs(edge['length'] - extent) > 1e-5):
                continue
            name, = pair - names
            neighbors.setdefault(name, []).append(edge['mid'])
        return neighbors

    walls_first, walls_second = adjacent(first), adjacent(second)
    common = walls_first.keys() & walls_second.keys()
    walls = [face for face in raw_faces['faces'] if face['name'] in common
             and face.get('exact') is True and face.get('plane_normal')]
    if len(walls) != 2 or math.dist(unit(walls[0]['plane_normal']), scale(unit(walls[1]['plane_normal']), -1)) > 1e-8:
        raise ValueError(f'{role}: slot ends must share two exact opposed sidewalls')
    for cylinder, neighbors in ((first, walls_first), (second, walls_second)):
        radial = []
        for wall in walls:
            points = neighbors[wall['name']]
            if len(points) != 1:
                raise ValueError(f'{role}: ambiguous slot end boundary')
            relative = sub(points[0], cylinder['origin'])
            offset = math.fsum(a * b for a, b in zip(relative, axis))
            radius_vector = sub(relative, scale(axis, offset))
            if include_dimensions and math.hypot(*sub(radius_vector, scale(unit(wall['plane_normal']),
                                                                          -cylinder['radius']))) > 1e-5:
                raise ValueError(f'{role}: expected tangent sidewalls facing into the slot')
            radial.append(radius_vector)
        if (math.dist(radial[0], scale(radial[1], -1)) > 1e-5 or
                any(abs(math.hypot(*value) - cylinder['radius']) > 1e-5 for value in radial)):
            raise ValueError(f'{role}: expected diametrically opposed slot tangencies')
    result = {'body': selector.body, 'end_faces': list(selector.end_faces),
              'point_mm': scale(add(first['origin'], second['origin']), .5), 'direction': axis}
    if include_dimensions:
        minor = 2 * first['radius']
        result['minor_dimension_mm'] = round(minor, 9)
        result['overall_width_mm'] = round(minor + math.hypot(*sub(delta, scale(axis, axial))), 9)
    return result


@asynccontextmanager
async def open_brake_cad(path: Path):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable:
        raise ValueError('solidcraft-cli is required to measure brake CAD')
    suffix = path.suffix.lower()
    if suffix not in ('.sc', '.solidcraft', '.step', '.stp') or not path.is_file():
        raise ValueError('Choose a local SolidCraft or STEP CAD file')
    with path.open('rb') as source:
        data = source.read(_MAX_CAD_BYTES + 1)
    if not 0 < len(data) <= _MAX_CAD_BYTES:
        raise ValueError('CAD input must be nonempty and at most 32 MiB')

    with tempfile.TemporaryDirectory(prefix='bikecraft-brake-cad-') as temporary:
        copy = Path(temporary).resolve() / f'study{suffix}'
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
                        yield call, bodies, digest
        except ExceptionGroup as exc:
            cause = exc
            while isinstance(cause, ExceptionGroup) and len(cause.exceptions) == 1:
                cause = cause.exceptions[0]
            raise ValueError(f'SolidCraft could not verify CAD datums: {cause}') from exc
        except TimeoutError as exc:
            raise ValueError('SolidCraft timed out while measuring CAD datums') from exc
