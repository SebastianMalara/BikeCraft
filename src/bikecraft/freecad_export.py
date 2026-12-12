"""Build an independently verified FreeCAD document from a BikeCraft revision."""
from hashlib import sha256
import json
import math
import os
from pathlib import Path
from tempfile import TemporaryDirectory, mkdtemp

from .freecad_plan import make_freecad_plan
from .freecad_runtime import run_freecad_script
from .geometry import norm, sub, unit, cross


# Exact section lofts can exceed the old limit in either the native or the
# STEP worker. Each worker still has its own bounded verification window.
_EXPORT_WORKER_TIMEOUT_SECONDS = 300


def _revolution_expectations(body):
    polygon = body['profile']
    first_moment = sum((r0 + r1) * (s0 * r1 - s1 * r0) for
                       (s0, r0), (s1, r1) in zip(polygon, polygon[1:] + polygon[:1]))
    volume = abs(first_moment) * math.pi / 3
    origin = body['start']
    axis = unit(body['axis'] if 'axis' in body else sub(body['end'], origin))
    lower, upper = [], []
    for coordinate, component in zip(origin, axis):
        radial_projection = math.sqrt(max(0, 1 - component ** 2))
        lower.append(min(coordinate + component * s - radial_projection * r for s, r in polygon))
        upper.append(max(coordinate + component * s + radial_projection * r for s, r in polygon))
    return volume, [lower, upper]


def _expected(body):
    if body['kind'] == 'revolution':
        return _revolution_expectations(body)
    if body['kind'] in ('oval_loft', 'fitted_tube', 'section_loft'):
        return body['volume_mm3'], body['bbox_mm']
    if body['kind'] == 'custom_fillet':
        return body['volume_mm3'], None
    if body['kind'] == 'bb_shell':
        width, diameter, bore = (body[key] for key in ('width', 'diameter', 'bore'))
        radius = diameter / 2
        volume = math.pi * width * (diameter ** 2 - bore ** 2) / 4
        return volume, [[-radius, -width / 2, -radius], [radius, width / 2, radius]]
    if body['kind'] == 'dropout_plate':
        volume = (body['length'] * body['height'] * body['thickness']
                  - math.pi * (body['hole_diameter'] / 2) ** 2 * body['thickness'])
        return volume, None
    if body['kind'] == 'mounting_plate':
        volume = body['length_mm'] * body['height_mm'] * body['thickness_mm']
        for hole in body['holes']:
            volume -= math.pi * (hole['diameter_mm'] / 2) ** 2 * body['thickness_mm']
        return volume, None
    if body['kind'] == 'open_bucket':
        lower, upper = body['min_mm'], body['max_mm']
        length, width, height = [b - a for a, b in zip(lower, upper)]
        wall = body['wall_mm']
        if 2 * wall >= min(length, width) or wall >= height:
            raise ValueError('Cargo bucket wall leaves no interior')
        volume = length * width * height - (length - 2 * wall) * (width - 2 * wall) * (height - wall)
        return volume, [lower, upper]
    start, entry, exit, end = (body['samples'][index] for index in (0, 1, -2, -1))
    first, last = sub(entry, start), sub(end, exit)
    angle = math.atan2(norm(cross(first, last)), sum(a * b for a, b in zip(first, last)))
    length = norm(first) + angle * body['radius'] + norm(last)
    wall = body['wall']
    return math.pi * length * wall * (body['diameter'] - wall), None


def _assert_close(actual, expected, label, *, tolerance=1e-6):
    if len(actual) != len(expected) or not all(
        math.isclose(value, target, abs_tol=tolerance, rel_tol=0)
        for value, target in zip(actual, expected)
    ):
        raise ValueError(f'FreeCAD measurement differs from BikeCraft: {label}')


def _verify(plan, report):
    if report['units'] != 'mm' or set(report['bodies']) != {body['name'] for body in plan['bodies']}:
        raise ValueError('FreeCAD units or body inventory differ from BikeCraft.')
    for body in plan['bodies']:
        name = body['name']
        actual = report['bodies'][name]
        volume, bbox = _expected(body)
        loft = body['kind'] == 'section_loft'
        relative = body['volume_tolerance'] if loft else .001 if body['kind'] == 'fitted_tube' else 1e-6
        if not math.isclose(actual['volume_mm3'], volume, rel_tol=relative, abs_tol=1e-6):
            raise ValueError(f'FreeCAD volume differs from BikeCraft: {name}')
        if bbox is not None:
            tolerance = body['bbox_tolerance_mm'] if loft else .06 if body['kind'] == 'fitted_tube' else 1e-6
            for measured, expected in zip(actual['bbox_mm'], bbox, strict=True):
                _assert_close(measured, expected, name, tolerance=tolerance)
    if report['datums'].keys() != plan['datums'].keys():
        raise ValueError('FreeCAD mounting reference inventory differs from BikeCraft.')
    for name, datum in plan['datums'].items():
        for key in ('origin_mm', 'x_axis', 'z_axis'):
            _assert_close(report['datums'][name][key], datum[key], f'{name} {key}')


def build_freecad(document, destination):
    """Write one verified FCStd atomically, failing if the destination exists."""
    destination = Path(destination).absolute()
    if destination.suffix.casefold() != '.fcstd':
        raise ValueError('Choose an output filename ending in .FCStd.')
    if destination.exists() or destination.is_symlink():
        raise FileExistsError(f'Output already exists: {destination}')
    plan = make_freecad_plan(document)
    source_digest = sha256(json.dumps(document, sort_keys=True, separators=(',', ':'),
                                      allow_nan=False).encode()).hexdigest()
    with TemporaryDirectory(prefix='.bikecraft-freecad-', dir=destination.parent) as temporary:
        temporary = Path(temporary)
        input_path, output_path = temporary / 'plan.json', temporary / 'model.FCStd'
        input_path.write_text(json.dumps(plan, allow_nan=False), encoding='utf-8')
        result = run_freecad_script(Path(__file__).with_name('freecad_worker.py'),
                                    [str(input_path), str(output_path)],
                                    timeout_seconds=_EXPORT_WORKER_TIMEOUT_SECONDS)
        report = json.loads(result.stdout)
        _verify(plan, report)
        digest = sha256(output_path.read_bytes()).hexdigest()
        os.link(output_path, destination)
    return {**report, 'path': str(destination), 'sha256': digest, 'profile': plan['profile'],
            'document_sha256': source_digest, **({'omitted': plan['omitted']} if plan.get('omitted') else {}),
            **({'limitations': plan['limitations']} if 'limitations' in plan else {})}


def build_new_freecad(document, root):
    root.mkdir(parents=True, exist_ok=True)
    folder = Path(mkdtemp(prefix='freecad-', dir=root))
    try:
        return build_freecad(document, folder / 'model.FCStd')
    except Exception:
        folder.rmdir()
        raise


def build_freecad_step(document, destination):
    """Build and verify a new STEP through FreeCAD; never overwrite output."""
    destination = Path(destination).absolute()
    if destination.suffix.casefold() not in ('.step', '.stp'):
        raise ValueError('Choose an output filename ending in .step or .stp.')
    if destination.exists() or destination.is_symlink():
        raise FileExistsError(f'Output already exists: {destination}')
    with TemporaryDirectory(prefix='.bikecraft-freecad-step-', dir=destination.parent) as temporary:
        temporary = Path(temporary)
        native = temporary / 'model.FCStd'
        output = temporary / 'model.step'
        metadata = temporary / 'report.json'
        source = build_freecad(document, native)
        metadata.write_text(json.dumps(source, allow_nan=False), encoding='utf-8')
        result = run_freecad_script(
            Path(__file__).with_name('freecad_step_worker.py'),
            [str(native), str(metadata), str(output)],
            timeout_seconds=_EXPORT_WORKER_TIMEOUT_SECONDS,
        )
        checked = json.loads(result.stdout)
        if (
            checked['units'] != 'mm'
            or checked['solid_count'] != len(source['bodies'])
            or checked['validated_bodies'] != len(source['bodies'])
            or checked['source_fcstd_sha256'] != source['sha256']
        ):
            raise ValueError('The STEP verification report does not match the FreeCAD source.')
        digest = sha256(output.read_bytes()).hexdigest()
        os.link(output, destination)
    return {
        **checked,
        'path': str(destination),
        'sha256': digest,
        'profile': source['profile'],
        'document_sha256': source['document_sha256'],
        'scope': 'solid_geometry_only',
        **({'omitted': source['omitted']} if source.get('omitted') else {}),
        **({'limitations': source['limitations']} if 'limitations' in source else {}),
    }


def build_new_freecad_step(document, root):
    root.mkdir(parents=True, exist_ok=True)
    folder = Path(mkdtemp(prefix='freecad-step-', dir=root))
    try:
        return build_freecad_step(document, folder / 'model.step')
    except Exception:
        folder.rmdir()
        raise
