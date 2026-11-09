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

from .assembly import AssemblyDocument, load_project
from .catalog_schema import AssetDatum
from .project_tasks import YokeImport, _normalize, _yoke
from .interfaces import Datum, PlacementRequest
from . import native_runtime
from .solidcraft import (
    BuildValidationError, _sha256, backend_identity, build_assembly,
    build_frame, decode_result, output_root,
)

ReferenceTarget = Literal['rear_axle_left']


def _placement(source: AssetDatum, target: tuple[float, float, float]) -> list[float]:
    matrix = []
    for axis, destination in zip((source.x_axis, source.y_axis, source.z_axis), target, strict=True):
        translation = destination - math.fsum(a * b for a, b in zip(axis, source.origin_mm, strict=True))
        matrix.extend((*axis, translation))
    return matrix


async def _insert_reference(executable, folder, baseline, asset_path, asset_name, matrix):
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
    return {'original_bodies': len(retained), 'reference_bodies': len(imported),
            'native_reopened': True, 'step_reopened': True}


async def mount_catalog_reference(document: dict, component_id: str, target: ReferenceTarget = 'rear_axle_left') -> dict:
    """Add a reviewed part as a separate reference using a project datum."""
    from .catalog_assets import load_bundled_asset, load_bundled_asset_license

    component, content = load_bundled_asset(component_id)
    if (target != 'rear_axle_left' or component['kind'] != 'dropout'
            or component.get('interfaces', {}).get('study_reference_target') != target):
        raise ValueError('The reviewed component is unavailable for this reference target.')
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
                              target: AssetDatum, data: bytes) -> dict:
    """Verify and place one supplied STEP as an independent study reference."""
    original = _normalize(document)
    _, measurement = await _yoke(original, parameters, data)
    if measurement['status'] != 'passed':
        raise ValueError('The supplied yoke dimensions exceed the declared tolerance.')
    request = PlacementRequest(source=_declared_datum(parameters.metadata.datum, 'supplied_yoke'),
                               target=_declared_datum(target, 'frame_target'))
    placement = native_runtime.run('component.place', {'request': request.model_dump(mode='json')})
    matrix = [value for row in placement['matrix4x4'][:3] for value in row]
    project = load_project(original)
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable:
        raise RuntimeError('solidcraft-cli is required to mount a supplied yoke.')
    root = output_root()
    root.mkdir(parents=True, exist_ok=True)
    destination = root / f'yoke-reference-{uuid4().hex}'
    with tempfile.TemporaryDirectory(prefix='.yoke-reference-', dir=root) as temporary:
        folder = Path(temporary).resolve()
        output = folder / 'output'
        output.mkdir()
        if isinstance(project, AssemblyDocument):
            baseline = await build_assembly(project, root=folder / 'baseline')
        else:
            baseline = await build_frame(project.geometry, document=project, root=folder / 'baseline')
        asset_path = folder / 'asset.step'
        asset_path.write_bytes(data)
        try:
            evidence = await _insert_reference(executable, folder, baseline['native'], asset_path,
                                               'Supplied_yoke_reference', matrix)
        except TimeoutError as exc:
            raise RuntimeError('SolidCraft timed out while verifying the supplied yoke reference.') from exc
        names = {'native': 'reference.solidcraft', 'step': 'reference.step'}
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
        (output / 'reference-report.json').write_text(json.dumps(report, ensure_ascii=False, allow_nan=False, indent=2) + '\n', encoding='utf-8')
        os.replace(output, destination)
    return report
