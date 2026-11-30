"""Place a reviewed catalog solid in a separate SolidCraft study copy."""

import asyncio
import json
import math
import os
from pathlib import Path
import shutil
import tempfile
from typing import Literal
from uuid import uuid4

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from .diagnostics import PublicInputError
from .assembly import AssemblyDocument, load_project
from .catalog_schema import AssetDatum
from .project_tasks import AccessoryCorridorCheck, AccessoryFastenerCheck, SuppliedStep, YokeImport, _measure_supplied_step, _normalize
from .rear_clearance import crank_sweep_envelope
from .interfaces import Datum, PlacementRequest
from . import native_runtime
from .solidcraft import (
    BuildValidationError, _sha256, _wheel_body_name, backend_identity, build_assembly,
    build_frame, decode_result, output_root,
)

ReferenceTarget = Literal['rear_axle_left']
AccessoryKind = Literal['cage', 'adapter']


_CHAINRING_SCOPE = (
    'Nominal supplied solid versus declared full disc only. Envelope overlap is not '
    'proof of physical chainring interference; teeth, tolerances and motion are unverified.'
)
_TIRE_SCOPE = (
    'Nominal supplied solid versus the mounted rear tire study solid in its saved pose. '
    'Tread, deformation, mud, tolerances and motion are unverified.'
)

_CRANK_SCOPE = (
    'Nominal supplied solid versus one modeled crank arm at the saved phase. '
    'Arm shape, spindle, pedal, motion and tolerances are unverified.'
)


_CRANK_SWEEP_SCOPE = (
    'Nominal supplied solid versus the exact full revolution of a modeled rectangular crank arm. '
    'Commercial arm shape, spindle, pedal, flex and tolerances are unverified.'
)


_CHAINSTAY_SWEEP_SCOPE = (
    'Nominal explicit chainstay solid versus the exact full revolution of a modeled rectangular crank arm. '
    'Commercial arm shape, spindle, pedal, flex and tolerances are unverified.'
)
_CHAINSTAYS = ('rear_chain_left', 'rear_chain_drive')


def _classify_clearance(result: dict, reference: str, envelope: str, scope: str = _CHAINRING_SCOPE) -> dict:
    report = {'status': 'unknown', 'reference_body': reference, 'envelope_body': envelope,
              'scope': scope}
    if result.get('truncated') or result.get('unchecked') or result.get('pairs_checked') != 1:
        return report
    pair = {reference, envelope}
    overlaps = [x for x in result.get('overlaps', []) if {x.get('a'), x.get('b')} == pair]
    near = [x for x in result.get('near', []) if {x.get('a'), x.get('b')} == pair]
    if len(overlaps) == 1 and not near:
        volume = overlaps[0].get('volume_mm3')
        if isinstance(volume, (int, float)) and math.isfinite(volume) and volume > 1e-6:
            report.update(status='envelope_overlap', overlap_volume_mm3=volume)
    elif len(near) == 1 and not overlaps and near[0].get('exact') is not False:
        distance = near[0].get('distance_mm')
        if isinstance(distance, (int, float)) and math.isfinite(distance) and distance >= 0:
            report.update(status='separated' if distance > 1e-6 else 'contact_or_near',
                          distance_mm=distance)
    return report


def _part_clearance_status(parts, expected_count):
    statuses = [part['status'] for part in parts.values()]
    if len(statuses) != expected_count or any(value not in {'unknown', 'envelope_overlap', 'contact_or_near', 'separated'}
                                 for value in statuses) or 'unknown' in statuses:
        return 'unknown'
    if 'envelope_overlap' in statuses:
        return 'envelope_overlap'
    if 'contact_or_near' in statuses:
        return 'contact_or_near'
    return 'separated' if all(value == 'separated' for value in statuses) else 'unknown'


def _capsule_status(parts):
    return _part_clearance_status(parts, 3)


def _valid_capsule_primitive(measured, label, cylinder):
    """Reject unclosed, misplaced or mis-sized temporary solids before inspection."""
    try:
        body, = measured['bodies']
        radius = cylinder['radius_mm']
        start, axis, length = cylinder['start_mm'], cylinder['axis'], cylinder['length_mm']
        if label == 'cylinder':
            end = [a + length*b for a, b in zip(start, axis, strict=True)]
            extents = [radius*math.sqrt(max(0., 1-b*b)) for b in axis]
            low = [min(a, b)-r for a, b, r in zip(start, end, extents, strict=True)]
            high = [max(a, b)+r for a, b, r in zip(start, end, extents, strict=True)]
            volume, kind = math.pi*radius*radius*length, 'cylinder'
        else:
            center = start if label == 'start_sphere' else [a + length*b for a, b in zip(start, axis, strict=True)]
            low, high = ([a-radius for a in center], [a+radius for a in center])
            volume, kind = 4*math.pi*radius**3/3, 'sphere'
        return (body['closed'] is True and body['kernel']['shells'] == 1
                and body['face_types'].get(kind) == 1
                and math.isclose(body['volume_mm3'], volume, rel_tol=.001, abs_tol=.001)
                and all(math.isclose(a, b, abs_tol=.005, rel_tol=0)
                        for key, expected in (('min', low), ('max', high))
                        for a, b in zip(body['bbox'][key], expected, strict=True)))
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def _placement(source: AssetDatum, target: tuple[float, float, float]) -> list[float]:
    matrix = []
    for axis, destination in zip((source.x_axis, source.y_axis, source.z_axis), target, strict=True):
        translation = destination - math.fsum(a * b for a, b in zip(axis, source.origin_mm, strict=True))
        matrix.extend((*axis, translation))
    return matrix


async def _check_clearance(call, reference, envelope, scope):
    try:
        query = await call('execute', {'command': 'inspect.clearance', 'params': {
            'bodies': [reference], 'against': [envelope], 'nearest': 1,
            'clearance': 10000, 'min_volume': 1e-6, 'tolerance': 1e-6}})
        return _classify_clearance(query, reference, envelope, scope)
    except Exception:
        return _classify_clearance({}, reference, envelope, scope)


def _fastener_cylinders(check, face, axis):
    # Offset is measured outward from the boss face to the underside of the
    # seated head. The shank extends in the opposite direction from that plane.
    parts = {}
    for name, offset, length, diameter in (
        ('head', check.seated_head_offset_mm, check.head_height_mm, check.head_diameter_mm),
        ('shank', check.seated_head_offset_mm - check.shank_length_mm, check.shank_length_mm,
         check.shank_diameter_mm),
    ):
        parts[name] = {'start_mm':[a + offset*b for a,b in zip(face, axis, strict=True)],
                       'axis':axis, 'length_mm':length, 'radius_mm':diameter / 2}
    return parts


async def _check_fastener(call, reference, can_inspect, fastener):
    scope = ('Supplied STEP versus declared coaxial fastener cylinders, seated and along a straight '
             'axial insertion. No checks of threads, the host, other obstacles or the tool.')
    poses = {}
    for phase, travel in (('seated', 0.), ('insertion_sweep', fastener['dimensions']['insertion_travel_mm'])):
        parts = {}
        for label, cylinder in fastener['seated_cylinders'].items():
            # Translation of a coaxial finite cylinder sweeps precisely a
            # cylinder of the same radius and length increased by the travel.
            envelope = {**cylinder, 'length_mm':cylinder['length_mm'] + travel}
            name = 'BikeCraft_fastener_' + uuid4().hex
            report = _classify_clearance({}, reference, name, scope)
            if can_inspect:
                try:
                    created = await call('execute', {'command':'solid.cylinder', 'params':{
                        'diameter':2*envelope['radius_mm'], 'height':envelope['length_mm'],
                        'base':envelope['start_mm'], 'axis':envelope['axis'],
                        'operation':'new', 'body_name':name}})
                    if (created.get('created_bodies') == [name] and not created.get('warning')
                            and not created.get('changed_bodies') and not created.get('removed_bodies')):
                        measured = await call('measure', {'body':name})
                        if _valid_capsule_primitive(measured, 'cylinder', envelope):
                            report = await _check_clearance(call, reference, name, scope)
                except Exception:
                    pass
            parts[label] = {**report, 'envelope':envelope}
        status = _part_clearance_status(parts, 2)
        poses[phase] = {'status':status, 'parts':parts}
        if status == 'separated':
            poses[phase]['distance_mm'] = min(part['distance_mm'] for part in parts.values())
    return {**fastener, 'scope':scope, **poses}


async def _insert_reference(executable, folder, baseline, asset_path, asset_name, matrix,
                            chainring=None, rear_tire=None, cranks=None, crank_sweeps=None, chainstay_sweeps=None,
                            accessory_corridor=None, accessory_capsule=None, accessory_fastener=None):
    server = StdioServerParameters(command=executable, args=['mcp', '--headless', '--allow-path', str(folder)])
    native = folder / 'output' / 'reference.solidcraft'
    step = folder / 'output' / 'reference.step'
    async with asyncio.timeout(420):
        async with stdio_client(server) as (read, write):
            async with ClientSession(read, write) as session:
                await session.initialize()

                async def call(name, arguments):
                    return decode_result(await session.call_tool(name, arguments))

                async def inspect():
                    return await call('inspect_design', {'measure': False, 'sketches': False})

                await call('open', {'path': str(baseline)})
                before = await inspect()
                insertion = await call('execute', {'command': 'file.insert_step', 'verbose': False,
                    'params': {'path': str(asset_path), 'name': asset_name, 'matrix': matrix}})
                expected_rows = [matrix[i:i+4] for i in range(0, 12, 4)] + [[0, 0, 0, 1]]
                # SolidCraft reports occurrence matrices as columns.
                actual_rows = zip(*insertion['transform'], strict=True)
                if any(not math.isclose(actual, expected, abs_tol=1e-8, rel_tol=0)
                       for row, expected_row in zip(actual_rows, expected_rows, strict=True)
                       for actual, expected in zip(row, expected_row, strict=True)):
                    raise BuildValidationError('The imported occurrence did not retain the requested datum transform.')

                placed = await inspect()
                imported = [body for body in placed['bodies'] if body['feature'] == insertion['feature']]
                retained = [body for body in placed['bodies'] if body['feature'] != insertion['feature']]
                if (len(imported) != 1 or retained != before['bodies']
                        or any(feature.get('error') for feature in placed['timeline'])):
                    raise BuildValidationError('Expected one reference body and unchanged original body identities.')

                await call('save', {'path': str(native)})
                native_open = await call('open', {'path': str(native)})
                if native_open.get('errors') or (await inspect())['bodies'] != placed['bodies']:
                    raise BuildValidationError('The native study did not reopen with the same bodies.')
                await call('export', {'path': str(step)})
                step_open = await call('open', {'path': str(step)})
                if step_open.get('errors') or len((await inspect())['bodies']) != len(placed['bodies']):
                    raise BuildValidationError('The STEP study did not reopen with the expected number of bodies.')
                evidence = {'original_bodies': len(retained), 'reference_bodies': len(imported),
                            'native_reopened': True, 'step_reopened': True}
                if all(check is None for check in (chainring, rear_tire, cranks, crank_sweeps, chainstay_sweeps, accessory_corridor, accessory_capsule, accessory_fastener)):
                    return evidence
                reference = imported[0]['name']
                names = [body['name'] for body in placed['bodies']]
                try:
                    reopened = await call('open', {'path': str(native)})
                    identifiable = (not reopened.get('errors') and names.count(reference) == 1
                                    and (await inspect())['bodies'] == placed['bodies'])
                except Exception:
                    identifiable = False  # Failed CAD inspection cannot establish separation.

                async def check_mounted_body(name, scope):
                    if identifiable and name != reference and names.count(name) == 1:
                        return await _check_clearance(call, reference, name, scope)
                    return _classify_clearance({}, reference, name, scope)

                if rear_tire is not None:
                    report = await check_mounted_body(_wheel_body_name(rear_tire, 'tire'), _TIRE_SCOPE)
                    report['tire'] = rear_tire
                    evidence['rear_tire_clearance'] = report
                if cranks is not None:
                    checks = {}
                    for side, arm in cranks['arms'].items():
                        report = await check_mounted_body('drivetrain_' + arm['id'], _CRANK_SCOPE)
                        report['arm'] = arm
                        checks[side] = report
                    evidence['crank_arm_clearance'] = {'phase_deg': cranks['phase_deg'], 'sides': checks}

                async def check_temporary_cylinder(cylinder, scope, against=(reference,)):
                    envelope = 'BikeCraft_envelope_' + uuid4().hex
                    created = {}
                    if identifiable:
                        try:
                            center = cylinder['center_mm']
                            created = await call('execute', {'command': 'solid.cylinder', 'params': {
                                'diameter': 2 * cylinder['radius_mm'], 'height': cylinder['thickness_mm'],
                                'base': [center[0], center[1] - cylinder['thickness_mm'] / 2, center[2]],
                                'axis': [0, 1, 0], 'operation': 'new', 'body_name': envelope}})
                        except Exception:
                            created = {}
                    reports = {}
                    for body in against:
                        report = _classify_clearance({}, body, envelope, scope)
                        if created.get('created_bodies') == [envelope] and names.count(body) == 1:
                            report = await _check_clearance(call, body, envelope, scope)
                        report['envelope'] = cylinder
                        reports[body] = report
                    return reports

                if accessory_fastener is not None:
                    evidence['boss_fastener_clearance'] = await _check_fastener(
                        call, reference, identifiable and names.count(reference) == 1, accessory_fastener)

                if accessory_corridor is not None:
                    scope = ('Supplied STEP solid versus the declared finite cylindrical approach only; '
                             'capsule end caps, other obstacles, real tool shape and physical access are not checked.')
                    name = 'BikeCraft_tool_cylinder_' + uuid4().hex
                    check = _classify_clearance({}, reference, name, scope)
                    if identifiable and names.count(reference) == 1:
                        try:
                            cylinder = accessory_corridor['cylinder']
                            created = await call('execute', {'command':'solid.cylinder', 'params':{
                                'diameter':2*cylinder['radius_mm'], 'height':cylinder['length_mm'],
                                'base':cylinder['start_mm'], 'axis':cylinder['axis'],
                                'operation':'new', 'body_name':name}})
                            if created.get('created_bodies') == [name]:
                                check = await _check_clearance(call, reference, name, scope)
                        except Exception:
                            pass
                    check.update(accessory_corridor)
                    evidence['boss_cylinder_clearance'] = check

                if accessory_capsule is not None:
                    scope = ('Supplied STEP solid versus one nominal capsule (finite cylinder and two spheres); '
                             'other obstacles, real tool shape and physical access are not checked. '
                             'Per-part overlaps are not additive because the solids overlap.')
                    cylinder = accessory_capsule['cylinder']
                    start = cylinder['start_mm']
                    end = [a + cylinder['length_mm'] * b for a, b in zip(start, cylinder['axis'], strict=True)]
                    parts = {}
                    for label in ('cylinder', 'start_sphere', 'end_sphere'):
                        name = 'BikeCraft_tool_capsule_' + uuid4().hex
                        report = _classify_clearance({}, reference, name, scope)
                        if identifiable and names.count(reference) == 1:
                            try:
                                if label == 'cylinder':
                                    command = 'solid.cylinder'
                                    params = {'diameter': 2*cylinder['radius_mm'], 'height': cylinder['length_mm'],
                                              'base': start, 'axis': cylinder['axis']}
                                else:
                                    command = 'solid.sphere'
                                    params = {'radius': cylinder['radius_mm'],
                                              'center': start if label == 'start_sphere' else end}
                                created = await call('execute', {'command': command, 'params': {
                                    **params, 'operation':'new', 'body_name':name}})
                                if (created.get('created_bodies') == [name] and not created.get('warning')
                                        and not created.get('changed_bodies') and not created.get('removed_bodies')):
                                    measured = await call('measure', {'body':name})
                                    if _valid_capsule_primitive(measured, label, cylinder):
                                        report = await _check_clearance(call, reference, name, scope)
                            except Exception:
                                pass
                        parts[label] = report
                    status = _capsule_status(parts)
                    check = {'status':status, 'scope':scope, 'parts':parts, **accessory_capsule,
                             'capsule':{'start_mm':start, 'end_mm':end, 'radius_mm':cylinder['radius_mm'],
                                        'end_caps':'hemispherical'}}
                    if status == 'separated':
                        check['distance_mm'] = min(part['distance_mm'] for part in parts.values())
                    evidence['boss_capsule_clearance'] = check

                if chainring is not None:
                    evidence['chainring_envelope'] = (await check_temporary_cylinder(chainring, _CHAINRING_SCOPE))[reference]
                if crank_sweeps is not None:
                    checks = {}
                    for side, sweep in crank_sweeps.items():
                        checks[side] = (await check_temporary_cylinder(sweep, _CRANK_SWEEP_SCOPE))[reference]
                    evidence['crank_sweep_clearance'] = {'rotation_deg': 360, 'sides': checks}
                if chainstay_sweeps is not None:
                    checks = {}
                    for side, sweep in chainstay_sweeps.items():
                        checks[side] = await check_temporary_cylinder(sweep, _CHAINSTAY_SWEEP_SCOPE, _CHAINSTAYS)
                    evidence['chainstay_crank_sweep_clearance'] = {'rotation_deg': 360, 'sides': checks}
    return evidence


async def mount_catalog_reference(document: dict, component_id: str, target: ReferenceTarget = 'rear_axle_left') -> dict:
    """Add a reviewed part as a separate reference using a project datum."""
    from .catalog_assets import load_bundled_asset, load_bundled_asset_license

    component, content = load_bundled_asset(component_id)
    if (target != 'rear_axle_left' or component['kind'] != 'dropout'
            or component.get('interfaces', {}).get('study_reference_target') != target):
        raise PublicInputError('The reviewed component is unavailable for this reference target.')
    license_bytes = load_bundled_asset_license(component_id)
    project = load_project(_normalize(document))
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable:
        raise RuntimeError('solidcraft-cli is required to mount a catalog reference.')
    root = output_root()
    root.mkdir(parents=True, exist_ok=True)
    destination = root / f'reference-{uuid4().hex}'
    with tempfile.TemporaryDirectory(prefix='.reference-', dir=root) as temporary:
        folder = Path(temporary).resolve()
        output = folder / 'output'
        output.mkdir()
        if isinstance(project, AssemblyDocument):
            baseline = await build_assembly(project, root=folder / 'baseline')
        else:
            baseline = await build_frame(project.geometry, document=project, root=folder / 'baseline')

        plan = json.loads((Path(baseline['directory']) / 'plan.json').read_text())
        x, y, z = plan['geometry']['points']['rear_axle']
        target_point = (x, y + plan['spec']['rear_old'] / 2, z)
        datum = AssetDatum.model_validate(component['asset']['datum'])
        matrix = _placement(datum, target_point)
        asset_path = folder / 'asset.step'
        asset_path.write_bytes(content)
        try:
            evidence = await _insert_reference(executable, folder, baseline['native'], asset_path, component_id, matrix)
        except TimeoutError as exc:
            raise RuntimeError('SolidCraft timed out while verifying the catalog reference.') from exc
        (output / 'LICENSE.txt').write_bytes(license_bytes)
        names = {'native': 'reference.solidcraft', 'step': 'reference.step', 'license': 'LICENSE.txt'}
        report = {
            'schema_version': 1, 'status': 'complete', 'component': component, 'target': target,
            'target_point_mm': target_point, 'matrix_row_major_3x4': matrix,
            'project_sha256': _sha256(Path(baseline['directory']) / 'document.json'),
            'cad_backend': backend_identity(), 'evidence': evidence,
            'scope': 'Nominal datum-aligned research reference. Physical fit, clearance and strength are unevaluated.',
            'directory': str(destination), 'report': str(destination / 'reference-report.json'),
            **{kind: str(destination / name) for kind, name in names.items()},
            'artifacts': {name: {'sha256': _sha256(output / name), 'bytes': (output / name).stat().st_size}
                          for name in names.values()},
        }
        (output / 'reference-report.json').write_text(json.dumps(report, ensure_ascii=False, allow_nan=False, indent=2) + '\n', encoding='utf-8')
        os.replace(output, destination)
    return report


def _declared_datum(datum: AssetDatum, name: str) -> Datum:
    return Datum(name=name, origin_mm=datum.origin_mm, x_axis=datum.x_axis,
                 z_axis=datum.z_axis, basis='proxy',
                 note='User-declared reference; physical interface not independently verified.')


async def mount_supplied_yoke(document: dict, parameters: YokeImport,
                              target: AssetDatum, data: bytes,
                              chainring_id: str | None = None, *,
                              check_rear_tire: bool = False, check_crank_arms: bool = False,
                              check_crank_sweep: bool = False, check_chainstay_crank_sweep: bool = False) -> dict:
    """Verify and place one supplied STEP as an independent study reference."""
    original = _normalize(document)
    measurement = await _measure_supplied_step(parameters, data, 'yoke')
    if measurement['status'] != 'passed':
        raise PublicInputError('The supplied yoke dimensions exceed the declared tolerance.')
    request = PlacementRequest(source=_declared_datum(parameters.metadata.datum, 'supplied_yoke'),
                               target=_declared_datum(target, 'frame_target'))
    placement = native_runtime.run('component.place', {'request': request.model_dump(mode='json')})
    matrix = [value for row in placement['matrix4x4'][:3] for value in row]
    project = load_project(original)
    chainring = None
    rear_tire = None
    cranks = None
    crank_sweeps = None
    chainstay_sweeps = None
    if (chainring_id is not None or check_rear_tire or check_crank_arms
            or check_crank_sweep or check_chainstay_crank_sweep):
        if not isinstance(project, AssemblyDocument):
            if chainring_id is not None:
                raise PublicInputError('A chainring envelope requires an assembly.')
            if check_rear_tire:
                raise PublicInputError('A rear tire clearance check requires an assembly.')
            raise PublicInputError('A crank arm clearance check requires an assembly.')
        solved = native_runtime.run('assembly.solve', {'document': original, 'space': 'ground'})
        if check_rear_tire:
            rear = solved['wheels']['rear']
            rear_tire = {field: rear[field] for field in ('id', 'center_mm', 'axis', 'parameters')}
            rear_tire['profile'] = rear['profiles']['tire']
        if check_chainstay_crank_sweep and not solved['geometry'].get('rear_triangle'):
            raise PublicInputError('A chainstay crank sweep requires an explicit rear triangle.')
        if check_crank_arms or check_crank_sweep or check_chainstay_crank_sweep:
            drivetrain = solved.get('drivetrain')
            if not drivetrain:
                raise PublicInputError('A crank arm clearance check requires an installed drivetrain.')
            arms = {item['id']: item for item in drivetrain['primitives'] if item['kind'] == 'oriented_box'}
            sides = {side: arms['crank_' + side] for side in ('left', 'right')}
            if check_crank_arms:
                cranks = {'phase_deg': drivetrain['parameters']['crank_phase_deg'], 'arms': sides}
            if check_crank_sweep or check_chainstay_crank_sweep:
                sweeps = {side: crank_sweep_envelope(arm) for side, arm in sides.items()}
                if check_crank_sweep:
                    crank_sweeps = sweeps
                if check_chainstay_crank_sweep:
                    chainstay_sweeps = sweeps
    if chainring_id is not None:
        envelopes = (solved.get('drivetrain') or {}).get('sprocket_outer_envelopes', [])
        matches = [item for item in envelopes if item.get('id') == chainring_id
                   and chainring_id.startswith('chainring_') and item.get('kind') == 'axial_cylinder']
        if len(matches) != 1:
            raise PublicInputError('The requested chainring has no declared outer envelope.')
        chainring = matches[0]
    return await _publish_supplied_reference(
        project, data, 'yoke', measurement, placement, target, matrix,
        chainring=chainring, rear_tire=rear_tire, cranks=cranks,
        crank_sweeps=crank_sweeps, chainstay_sweeps=chainstay_sweeps,
    )


async def mount_supplied_accessory(document: dict, kind: AccessoryKind, parameters: SuppliedStep,
                                   target: AssetDatum, data: bytes,
                                   corridor_check: AccessoryCorridorCheck | None = None,
                                   capsule_check: AccessoryCorridorCheck | None = None,
                                   fastener_check: AccessoryFastenerCheck | None = None) -> dict:
    """Place a dimension-checked, user-supplied cage or adapter in a CAD study."""
    if kind not in ('cage', 'adapter'):
        raise PublicInputError('An accessory STEP kind must be cage or adapter.')
    if corridor_check is not None and capsule_check is not None:
        raise PublicInputError('Choose either the cylindrical or capsule approach check.')
    tool_check = corridor_check or capsule_check
    if (tool_check is not None and fastener_check is not None
            and (tool_check.mount_id, tool_check.boss_index) != (fastener_check.mount_id, fastener_check.boss_index)):
        raise PublicInputError('Tool and fastener checks must target the same boss.')
    original = _normalize(document)
    chosen = tool_check or fastener_check
    corridor = None
    fastener = None
    if chosen is not None:
        # A fastener-only request still needs the nominal boss datum.
        configuration = {'tool_radius_mm':tool_check.tool_radius_mm if tool_check else 1,
                         'approach_length_mm':tool_check.approach_length_mm if tool_check else 5}
        report = native_runtime.run('project.boss_access', {'document':original, 'configuration':configuration})
        matches = [row for row in report['rows'] if row['mount_id'] == chosen.mount_id
                   and row['boss_index'] == chosen.boss_index]
        if len(matches) != 1:
            raise PublicInputError('The requested boss must exist exactly once in the saved project.')
        row = matches[0]
        capsule = row['corridor']
        start, end, direction = capsule.get('start_mm'), capsule.get('end_mm'), row.get('insertion_direction')
        if any(not isinstance(v, (list, tuple)) or len(v) != 3 or
               any(not isinstance(x, (int, float)) or isinstance(x, bool) or not math.isfinite(x) for x in v)
               for v in (start, end, direction)):
            raise PublicInputError('The requested boss has no valid resolved approach pose.')
        length = math.dist(start, end)
        if (not math.isfinite(length) or length <= 0 or
            any(not math.isclose(direction[i], (start[i]-end[i])/length, abs_tol=1e-8, rel_tol=0) for i in range(3))):
            raise PublicInputError('The requested boss has no valid resolved approach pose.')
        corridor = {'mount_id':row['mount_id'], 'boss_index':row['boss_index'],
                    'insertion_direction':row['insertion_direction'],
                    'cylinder':{'start_mm':start, 'axis':[(b-a)/length for a,b in zip(start,end,strict=True)],
                                'length_mm':length, 'radius_mm':capsule['radius_mm']}}
        if fastener_check is not None:
            axis = corridor['cylinder']['axis']
            fastener = {'mount_id':row['mount_id'], 'boss_index':row['boss_index'],
                        'boss_face_mm':start, 'insertion_direction':direction,
                        'dimensions':fastener_check.model_dump(exclude={'mount_id', 'boss_index'}),
                        'seated_cylinders':_fastener_cylinders(fastener_check, start, axis)}
    measurement = await _measure_supplied_step(parameters, data, 'supplied accessory')
    if measurement['status'] != 'passed':
        raise PublicInputError('The supplied accessory dimensions exceed the declared tolerance.')
    request = PlacementRequest(source=_declared_datum(parameters.metadata.datum, f'supplied_{kind}'),
                               target=_declared_datum(target, 'frame_target'))
    placement = native_runtime.run('component.place', {'request': request.model_dump(mode='json')})
    matrix = [value for row in placement['matrix4x4'][:3] for value in row]
    return await _publish_supplied_reference(
        load_project(original), data, kind, measurement, placement, target, matrix,
        retain_source=True, accessory_corridor=corridor if corridor_check is not None else None,
        accessory_capsule=corridor if capsule_check is not None else None, accessory_fastener=fastener,
    )


async def _publish_supplied_reference(project, data, kind, measurement, placement, target, matrix,
                                      *, retain_source=False, **checks):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable:
        raise RuntimeError(f'solidcraft-cli is required to mount a supplied {kind}.')
    root = output_root()
    root.mkdir(parents=True, exist_ok=True)
    destination = root / f'{kind}-reference-{uuid4().hex}'
    with tempfile.TemporaryDirectory(prefix=f'.{kind}-reference-', dir=root) as temporary:
        folder = Path(temporary).resolve()
        output = folder / 'output'
        output.mkdir()
        if isinstance(project, AssemblyDocument):
            baseline = await build_assembly(project, root=folder / 'baseline')
        else:
            baseline = await build_frame(project.geometry, document=project, root=folder / 'baseline')
        asset_path = output / 'source.step' if retain_source else folder / 'asset.step'
        asset_path.write_bytes(data)
        try:
            evidence = await _insert_reference(executable, folder, baseline['native'], asset_path,
                                               f'Supplied_{kind}_reference', matrix, **checks)
        except TimeoutError as exc:
            raise RuntimeError(f'SolidCraft timed out while verifying the supplied {kind} reference.') from exc
        names = {'native': 'reference.solidcraft', 'step': 'reference.step'}
        if retain_source:
            names['source_step'] = 'source.step'
        report = {
            'schema_version': 1, 'status': 'complete', 'measurement': measurement,
            'placement': placement, 'target_datum': target.model_dump(mode='json'),
            'matrix_row_major_3x4': matrix,
            'project_sha256': _sha256(Path(baseline['directory']) / 'document.json'),
            'cad_backend': backend_identity(), 'evidence': evidence,
            'scope': ('User-supplied reference body; existing stays are retained. '
                      'Datums and rights are declared, not verified. Physical fit, clearance, '
                      'mating, welds and strength are not evaluated.'),
            'directory': str(destination), 'report': str(destination / 'reference-report.json'),
            **{kind: str(destination / name) for kind, name in names.items()},
            'artifacts': {name: {'sha256': _sha256(output / name), 'bytes': (output / name).stat().st_size}
                          for name in names.values()},
        }
        if retain_source:
            report['kind'] = kind
            report['scope'] = (
                'Static user-supplied reference body in a separate CAD study. Source and target datums '
                'and rights are declared. The project and its modeled mounts are unchanged. Physical '
                'fit, bolt access, clearance, mating and strength are unevaluated.'
            )
        (output / 'reference-report.json').write_text(json.dumps(report, ensure_ascii=False, allow_nan=False, indent=2) + '\n', encoding='utf-8')
        os.replace(output, destination)
    return report
