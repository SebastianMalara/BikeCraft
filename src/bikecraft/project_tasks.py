"""Typed, reproducible project tasks for MCP clients."""

import asyncio
import hashlib
import math
import os
from pathlib import Path
import shutil
import tempfile
from typing import Annotated

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from pydantic import Field, StrictFloat, StrictInt, StringConstraints

from .diagnostics import PublicInputError
from . import native_runtime
from .asset_verification import verify_asset_bytes
from .catalog_schema import AssetProvenance
from .models import StrictModel
from .project_archive import ProjectArchive, _encode
from .solidcraft import backend_identity, decode_result

Note = Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=1000)]
Size = Annotated[StrictFloat, Field(gt=0, le=2000)]


class TaskContext(StrictModel):
    decisions: list[Note] = Field(default_factory=list, max_length=20)
    assumptions: list[Note] = Field(default_factory=list, max_length=20)
    sources: list[Note] = Field(default_factory=list, max_length=20,
                                description='Opaque citations or source notes. No retrieval or execution.')


class StemChange(StrictModel):
    length_mm: StrictFloat = Field(ge=10, le=250)
    angle_deg: StrictFloat | None = Field(default=None, ge=-60, le=60)


class CageCheck(StrictModel):
    mount_id: Note


class AccessoryCorridorCheck(StrictModel):
    mount_id: Note
    boss_index: StrictInt = Field(ge=1, le=3)
    tool_radius_mm: StrictFloat = Field(ge=1, le=30)
    approach_length_mm: StrictFloat = Field(ge=5, le=300)


class AccessoryFastenerCheck(StrictModel):
    mount_id: Note
    boss_index: StrictInt = Field(ge=1, le=3)
    seated_head_offset_mm: StrictFloat = Field(ge=0, le=100)
    head_diameter_mm: StrictFloat = Field(gt=0, le=60)
    head_height_mm: StrictFloat = Field(gt=0, le=60)
    shank_diameter_mm: StrictFloat = Field(gt=0, le=60)
    shank_length_mm: StrictFloat = Field(gt=0, le=150)
    insertion_travel_mm: StrictFloat = Field(gt=0, le=300)


class SuppliedStep(StrictModel):
    metadata: AssetProvenance
    expected_size_mm: tuple[Size, Size, Size]
    size_tolerance_mm: StrictFloat = Field(gt=0, le=5)


class YokeImport(SuppliedStep):
    pass


def _normalize(document):
    _encode(document)
    return native_runtime.run('document.normalize', {'document': document})['document']


def _assembly(document):
    if 'assembly_version' not in document:
        raise PublicInputError('This task requires an existing assembly.')
    return native_runtime.run('assembly.solve', {'document': document})


def _stem(document, change):
    if not document.get('front_end'):
        raise PublicInputError('Mount a front end before changing the stem.')
    current = _assembly(document)['front_end']['datums']
    changes = {'stem_length_mm': change.length_mm}
    if change.angle_deg is not None:
        changes['stem_angle_deg'] = change.angle_deg
    updated = native_runtime.run('assembly.front_end', {
        'document': document, 'changes': changes,
    })['document']
    solved = _assembly(updated)
    datums = solved['front_end']['datums']
    measured_length = math.dist(datums['stem_center'], datums['handlebar_center'])
    stem = [b - a for a, b in zip(datums['stem_center'], datums['handlebar_center'])]
    axis = solved['geometry']['steering_axis']
    forward = [axis[2], 0, -axis[0]]
    measured_angle = math.degrees(math.atan2(math.fsum(a*b for a, b in zip(stem, axis)),
                                             math.fsum(a*b for a, b in zip(stem, forward))))
    expected_angle = changes.get('stem_angle_deg', document['front_end']['stem_angle_deg'])
    unchanged_frame = updated['frame'] == document['frame']
    fixed_clamp = math.dist(current['stem_center'], datums['stem_center']) <= 1e-8
    return updated, {
        'status': 'passed' if (abs(measured_length - change.length_mm) <= 1e-8
                               and abs(measured_angle - expected_angle) <= 1e-8
                               and unchanged_frame and fixed_clamp) else 'failed',
        'expected_length_mm': change.length_mm, 'length_mm': measured_length,
        'expected_angle_deg': expected_angle, 'angle_deg': measured_angle,
        'frame_unchanged': unchanged_frame, 'steerer_clamp_unchanged': fixed_clamp,
        'handlebar_displacement_mm': [
            b - a for a, b in zip(current['handlebar_center'], datums['handlebar_center'])
        ],
        'scope': 'Stem centerline and handlebar clamp displacement in the nominal assembly.',
    }


def _cage(document, check):
    assembly = _assembly(document)
    mount = next((m for m in (assembly.get('accessories') or {}).get('mounts', [])
                  if m['id'] == check.mount_id), None)
    if mount is None:
        raise PublicInputError('The project does not contain that accessory mount.')
    result = mount['equipment_status']
    return document, {
        'status': {'aligned': 'passed', 'incompatible': 'failed',
                   'bosses_only': 'not_evaluated'}[result],
        'equipment_status': result,
        'mount_id': mount['id'], 'boss_count': len(mount['bosses']),
        'center_error_mm': mount['max_center_error_mm'], 'axis_error_deg': mount['max_axis_error_deg'],
        'max_center_error_mm': 0.5, 'max_axis_error_deg': 2,
        'boss_faces_mm': [boss['face_mm'] for boss in mount['bosses']],
        'scope': 'Nominal boss alignment for the generic cage. Clearance and load capacity are outside this check.',
    }


async def _measure_step(data: bytes):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable:
        raise RuntimeError('solidcraft-cli not found. It is required to import a yoke.')
    with tempfile.TemporaryDirectory(prefix='bikecraft-yoke-') as folder:
        path = Path(folder).resolve() / 'yoke.step'
        path.write_bytes(data)
        server = StdioServerParameters(command=executable, args=[
            'mcp', '--headless', '--allow-path', str(path.parent),
        ])
        async with asyncio.timeout(60):
            async with stdio_client(server) as (read, write):
                async with ClientSession(read, write) as session:
                    await session.initialize()
                    decode_result(await session.call_tool('open', {'path': str(path)}))
                    return decode_result(await session.call_tool('measure', {}))


async def _measure_supplied_step(request: SuppliedStep, data: bytes, label: str) -> dict:
    provenance = verify_asset_bytes(data, request.metadata.model_dump(mode='json'), standalone=True)
    measured = await _measure_step(data)
    bodies = measured['bodies']
    if len(bodies) != 1 or bodies[0]['closed'] is not True:
        raise PublicInputError(f'A {label} import requires one closed STEP solid.')
    body = bodies[0]
    volume = body['volume_mm3']
    box = body['bbox']
    size = [hi - lo for lo, hi in zip(box['min'], box['max'])]
    if not (len(size) == 3 and all(math.isfinite(x) and x > 0 for x in [volume, *size])):
        raise PublicInputError('The imported STEP has no measurable solid volume or extent.')
    error = max(abs(a-b) for a, b in zip(size, request.expected_size_mm))
    return {
        'status': 'passed' if error <= request.size_tolerance_mm else 'failed',
        'closed_body_count': 1, 'volume_mm3': volume,
        'bbox_mm': box, 'size_mm': size, 'max_size_error_mm': error,
        'asset_verification': provenance, 'cad_backend': backend_identity(),
        'scope': 'STEP imported and measured in isolation. Datum and rights are declared. Assembly fit is outside this check.',
    }


async def _yoke(document, request, data):
    return document, await _measure_supplied_step(request, data, 'yoke')


async def run_task(document: dict, parameters: StemChange | CageCheck | YokeImport, context: TaskContext,
                   *, archive: bool = False, step: bytes | None = None):
    original = _normalize(document)
    if isinstance(parameters, StemChange):
        task = 'change_stem'
        updated, evidence = _stem(original, parameters)
    elif isinstance(parameters, CageCheck):
        task = 'check_cage'
        updated, evidence = _cage(original, parameters)
    else:
        if step is None:
            raise PublicInputError('A yoke import requires STEP bytes.')
        task = 'import_yoke'
        updated, evidence = await _yoke(original, parameters, step)
    report = {
        'schema_version': 1, 'task': task,
        'parameters': parameters.model_dump(mode='json'),
        'context': context.model_dump(mode='json'),
        'core': {'id': 'rust-native', 'version': native_runtime.ENGINE_VERSION,
                 'generator_versions': native_runtime.GENERATOR_VERSIONS},
        'input_document': original, 'document': updated, 'evidence': evidence,
        'document_changed': original != updated,
        'step_sha256': hashlib.sha256(step).hexdigest() if step is not None else None,
    }
    return ProjectArchive().save_task(report, step) if archive else {'report': report}
