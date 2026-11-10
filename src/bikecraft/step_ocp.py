"""Direct, optional STEP export for straight hollow circular members.

This backend is deliberately independent of FreeCAD, SolidCraft and the Studio
UI.  It consumes either an already-resolved ``explicit-general-graph-v1`` CAD
plan (the same body inventory used by the FreeCAD exporter) or a saved general
graph document, which is resolved with the existing ``make_freecad_plan``
adapter.  A body is exported only when it is a straight annular cylinder with a
constant wall; every other kind or profile is refused explicitly.

The STEP file is written to a temporary directory next to the destination,
reopened and measured as a multiset of valid B-rep solids, and only then linked
atomically into place.  An existing destination is never overwritten.
"""
from __future__ import annotations

import argparse
from contextlib import contextmanager
from dataclasses import dataclass
from functools import lru_cache
import hashlib
import json
import math
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

SUPPORTED_PLAN_PROFILE = 'explicit-general-graph-v1'
SUPPORTED_BODY_KIND = 'revolution'
SUPPORTED_SUFFIXES = ('.step', '.stp')
_profile_tolerance_mm = 1e-8
_measure_tolerance_mm = 1e-6
_volume_relative_tolerance = 1e-9

_LIMITATIONS = (
    'Direct OCP export writes one separate valid B-rep solid per declared member; '
    'it does not fuse, weld, trim or validate joints.',
    'Only straight hollow circular members with a constant wall thickness are exported.',
)


class StepOcpError(ValueError):
    """The direct STEP request is invalid or its output fails verification."""


class UnsupportedStepData(StepOcpError):
    """The supplied plan contains a shape the direct STEP backend cannot represent."""


class StepBackendUnavailable(RuntimeError):
    """The optional OCP dependency is not installed or cannot be loaded."""


@dataclass(frozen=True)
class StraightTube:
    """One supported member: a straight constant-wall annular cylinder."""

    name: str
    start: tuple[float, float, float]
    end: tuple[float, float, float]
    outer_radius: float
    inner_radius: float

    @property
    def length(self) -> float:
        return math.dist(self.start, self.end)

    @property
    def wall(self) -> float:
        return self.outer_radius - self.inner_radius

    @property
    def axis(self) -> tuple[float, float, float]:
        length = self.length
        return tuple((b - a) / length for a, b in zip(self.start, self.end))

    @property
    def volume_mm3(self) -> float:
        return math.pi * (self.outer_radius ** 2 - self.inner_radius ** 2) * self.length

    @property
    def bbox_mm(self) -> list[list[float]]:
        """Tight axis-aligned bounds of the annular cylinder."""
        lower, upper = [], []
        for origin, end, component in zip(self.start, self.end, self.axis):
            radial = math.sqrt(max(0.0, 1.0 - component ** 2))
            low, high = min(origin, end), max(origin, end)
            lower.append(low - radial * self.outer_radius)
            upper.append(high + radial * self.outer_radius)
        return [lower, upper]


def _unsupported(message: str) -> None:
    raise UnsupportedStepData(message)


def _point(value: object, label: str) -> tuple[float, float, float]:
    if (not isinstance(value, (list, tuple)) or len(value) != 3
            or any(type(item) not in (int, float) or not math.isfinite(item) for item in value)):
        _unsupported(f'{label}: expected three finite millimetre coordinates.')
    return float(value[0]), float(value[1]), float(value[2])


def _profile_point(value: object, label: str) -> tuple[float, float]:
    if (not isinstance(value, (list, tuple)) or len(value) != 2
            or any(type(item) not in (int, float) or not math.isfinite(item) for item in value)):
        _unsupported(f'{label}: expected a finite [station_mm, radius_mm] pair.')
    return float(value[0]), float(value[1])


def validate_plan(plan: object) -> list[StraightTube]:
    """Return the supported tubes, or refuse the plan with an explicit reason.

    The accepted body profile is exactly the four-point closed polygon emitted
    by ``_round_profile`` for a uniform tube::

        [(0, outer_radius), (length, outer_radius),
         (length, inner_radius), (0, inner_radius)]

    Any other kind, profile, unit or plan version is rejected instead of being
    approximated or silently skipped.
    """
    if not isinstance(plan, dict):
        _unsupported('The STEP plan must be a JSON object.')
    if type(plan.get('version')) is not int or plan['version'] != 1:
        _unsupported('The STEP plan must declare version 1.')
    if plan.get('units') != 'mm':
        _unsupported(f"The STEP plan must declare millimetres, not {plan.get('units')!r}.")
    if plan.get('profile') != SUPPORTED_PLAN_PROFILE:
        _unsupported(
            f"Unsupported plan profile {plan.get('profile')!r}; direct STEP accepts only "
            f'{SUPPORTED_PLAN_PROFILE!r}.')
    bodies = plan.get('bodies')
    if not isinstance(bodies, list) or not bodies:
        _unsupported('The STEP plan must contain at least one body.')

    tubes = []
    names = set()
    for index, body in enumerate(bodies):
        if not isinstance(body, dict):
            _unsupported(f'body {index}: expected a JSON object.')
        name = body.get('name')
        if not isinstance(name, str) or not name.strip():
            _unsupported(f'body {index}: expected a non-empty name.')
        label = f'body {index} ({name!r})'
        if name in names:
            _unsupported(f'{label}: duplicate body name.')
        names.add(name)
        kind = body.get('kind')
        if kind != SUPPORTED_BODY_KIND:
            _unsupported(
                f'{label}: unsupported kind {kind!r}; direct STEP supports only straight '
                "hollow circular members (kind 'revolution' with a four-point constant-wall profile).")
        start = _point(body.get('start'), f'{label} start')
        end = _point(body.get('end'), f'{label} end')
        length = math.dist(start, end)
        if not math.isfinite(length) or length <= _profile_tolerance_mm:
            _unsupported(f'{label}: start and end must be distinct and finite.')
        profile = body.get('profile')
        if not isinstance(profile, list) or len(profile) != 4:
            _unsupported(
                f'{label}: unsupported profile; expected exactly four [station, radius] points '
                'for one constant-wall annulus.')
        points = [_profile_point(point, f'{label} profile point {position}')
                  for position, point in enumerate(profile)]
        outer_radius = points[0][1]
        inner_radius = points[2][1]
        expected = (
            (0.0, outer_radius),
            (length, outer_radius),
            (length, inner_radius),
            (0.0, inner_radius),
        )
        for (station, radius), (expected_station, expected_radius) in zip(points, expected):
            if (not math.isclose(station, expected_station, rel_tol=0, abs_tol=_profile_tolerance_mm)
                    or not math.isclose(radius, expected_radius, rel_tol=0, abs_tol=_profile_tolerance_mm)):
                _unsupported(
                    f'{label}: unsupported profile; expected a straight constant-wall annulus '
                    '[(0, outer), (length, outer), (length, inner), (0, inner)], '
                    f'not [[{station!r}, {radius!r}], ...].')
        if outer_radius <= 0 or inner_radius <= 0:
            _unsupported(f'{label}: the outer and inner radii must both be positive.')
        if inner_radius >= outer_radius:
            _unsupported(f'{label}: the inner radius must be smaller than the outer radius.')
        tubes.append(StraightTube(name, start, end, outer_radius, inner_radius))
    return tubes


@lru_cache(maxsize=1)
def _load_ocp():
    try:
        import OCP
        from OCP.Bnd import Bnd_Box
        from OCP.BRep import BRep_Builder
        from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut
        from OCP.BRepBndLib import BRepBndLib
        from OCP.BRepCheck import BRepCheck_Analyzer
        from OCP.BRepGProp import BRepGProp
        from OCP.BRepPrimAPI import BRepPrimAPI_MakeCylinder
        from OCP.GProp import GProp_GProps
        from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt
        from OCP.IFSelect import IFSelect_RetDone
        from OCP.Message import Message, Message_PrinterOStream
        from OCP.STEPControl import STEPControl_AsIs, STEPControl_Reader, STEPControl_Writer
        from OCP.TopAbs import TopAbs_SOLID
        from OCP.TopExp import TopExp_Explorer
        from OCP.TopoDS import TopoDS_Compound
    except (ImportError, OSError) as exc:
        raise StepBackendUnavailable(
            'The optional OCP dependency is unavailable. Install the direct STEP backend with '
            '`pip install "bikecraft[step-ocp]"`.') from exc
    return {
        'Bnd_Box': Bnd_Box,
        'BRep_Builder': BRep_Builder,
        'BRepAlgoAPI_Cut': BRepAlgoAPI_Cut,
        'BRepBndLib': BRepBndLib,
        'BRepCheck_Analyzer': BRepCheck_Analyzer,
        'BRepGProp': BRepGProp,
        'BRepPrimAPI_MakeCylinder': BRepPrimAPI_MakeCylinder,
        'GProp_GProps': GProp_GProps,
        'gp_Ax2': gp_Ax2,
        'gp_Dir': gp_Dir,
        'gp_Pnt': gp_Pnt,
        'IFSelect_RetDone': IFSelect_RetDone,
        'Message': Message,
        'Message_PrinterOStream': Message_PrinterOStream,
        'STEPControl_AsIs': STEPControl_AsIs,
        'STEPControl_Reader': STEPControl_Reader,
        'STEPControl_Writer': STEPControl_Writer,
        'TopAbs_SOLID': TopAbs_SOLID,
        'TopExp_Explorer': TopExp_Explorer,
        'TopoDS_Compound': TopoDS_Compound,
        'version': str(getattr(OCP, '__version__', 'unknown')),
    }


@contextmanager
def _quiet_ocp(ocp):
    """Temporarily detach OCP's console printers, then restore them.

    ``STEPControl_Writer`` prints transfer statistics to the process stdout from
    C++.  A library or JSON CLI must keep stdout clean, so the printers are
    removed only for the duration of the export.
    """
    messenger = ocp['Message'].DefaultMessenger_s()
    printers = messenger.Printers()
    original = [printers.Value(index) for index in range(1, printers.Length() + 1)]
    messenger.RemovePrinters(ocp['Message_PrinterOStream']().DynamicType())
    try:
        yield
    finally:
        for printer in original:
            messenger.AddPrinter(printer)


def _measure(ocp, shape, label: str) -> tuple[float, list[list[float]]]:
    if not ocp['BRepCheck_Analyzer'](shape).IsValid():
        raise StepOcpError(f'{label}: OCP produced an invalid B-rep.')
    props = ocp['GProp_GProps']()
    ocp['BRepGProp'].VolumeProperties_s(shape, props)
    volume = props.Mass()
    bounds = ocp['Bnd_Box']()
    ocp['BRepBndLib'].AddOptimal_s(shape, bounds, False, False)
    if bounds.IsVoid():
        raise StepOcpError(f'{label}: OCP produced a solid without finite bounds.')
    bbox = [[*bounds.CornerMin().Coord()], [*bounds.CornerMax().Coord()]]
    return volume, bbox


def _same_volume(actual: float, expected: float) -> bool:
    return math.isclose(actual, expected, rel_tol=_volume_relative_tolerance,
                        abs_tol=_measure_tolerance_mm)


def _same_bbox(actual: list[list[float]], expected: list[list[float]]) -> bool:
    return len(actual) == len(expected) and all(
        math.isclose(measured, declared, rel_tol=0, abs_tol=_measure_tolerance_mm)
        for measured_corner, declared_corner in zip(actual, expected)
        for measured, declared in zip(measured_corner, declared_corner))


def _make_tube(ocp, tube: StraightTube):
    axis = ocp['gp_Ax2'](ocp['gp_Pnt'](*tube.start), ocp['gp_Dir'](*tube.axis))
    outer = ocp['BRepPrimAPI_MakeCylinder'](axis, tube.outer_radius, tube.length).Shape()
    inner = ocp['BRepPrimAPI_MakeCylinder'](axis, tube.inner_radius, tube.length).Shape()
    cut = ocp['BRepAlgoAPI_Cut'](outer, inner)
    if not cut.IsDone():
        raise StepOcpError(f'{tube.name}: OCP could not cut the annular section.')
    return cut.Shape()


def _canonical_digest(value: object) -> str:
    try:
        encoded = json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False)
    except (TypeError, ValueError) as exc:
        raise StepOcpError('The STEP source is not JSON-serializable.') from exc
    return hashlib.sha256(encoded.encode('utf-8')).hexdigest()


def _check_destination(destination: Path) -> None:
    if destination.suffix.casefold() not in SUPPORTED_SUFFIXES:
        raise StepOcpError('Choose an output filename ending in .step or .stp.')
    if destination.exists() or destination.is_symlink():
        raise FileExistsError(f'Output already exists: {destination}')


def _read_step(ocp, path: Path) -> list[tuple[float, list[list[float]]]]:
    reader = ocp['STEPControl_Reader']()
    if reader.ReadFile(str(path)) != ocp['IFSelect_RetDone']:
        raise StepOcpError('The written STEP file could not be reopened.')
    if not reader.TransferRoots():
        raise StepOcpError('The written STEP file contains no transferable root.')
    explorer = ocp['TopExp_Explorer'](reader.OneShape(), ocp['TopAbs_SOLID'])
    solids = []
    while explorer.More():
        solids.append(_measure(ocp, explorer.Current(), 'reopened STEP solid'))
        explorer.Next()
    return solids


def build_step(plan: object, destination: str | os.PathLike[str], *,
               source_kind: str = 'plan', source_sha256: str | None = None) -> dict:
    """Export a validated ``explicit-general-graph-v1`` plan atomically.

    The destination is checked before any OCP work.  The file is written and
    reopened in a temporary directory beside the destination; only a verified
    file is hard-linked to the final name, so an existing file is never
    overwritten and a failed export leaves no output.
    """
    tubes = validate_plan(plan)
    plan_digest = _canonical_digest(plan)
    destination = Path(destination).absolute()
    _check_destination(destination)

    ocp = _load_ocp()
    with _quiet_ocp(ocp):
        return _build_verified(ocp, plan, tubes, destination, plan_digest,
                               source_kind, source_sha256 or plan_digest)


def _build_verified(ocp, plan, tubes, destination, plan_digest,
                    source_kind, source_sha256):
    shapes = []
    for tube in tubes:
        shape = _make_tube(ocp, tube)
        measured = _measure(ocp, shape, tube.name)
        if (not _same_volume(measured[0], tube.volume_mm3)
                or not _same_bbox(measured[1], tube.bbox_mm)):
            raise StepOcpError(f'{tube.name}: OCP geometry differs from the declared constant-wall annulus.')
        shapes.append(shape)

    with TemporaryDirectory(prefix='.bikecraft-step-ocp-', dir=destination.parent) as temporary:
        output = Path(temporary) / 'model.step'
        compound = ocp['TopoDS_Compound']()
        builder = ocp['BRep_Builder']()
        builder.MakeCompound(compound)
        for shape in shapes:
            builder.Add(compound, shape)
        writer = ocp['STEPControl_Writer']()
        if writer.Transfer(compound, ocp['STEPControl_AsIs']) != ocp['IFSelect_RetDone']:
            raise StepOcpError('OCP could not transfer the solid inventory to STEP.')
        if writer.Write(str(output)) != ocp['IFSelect_RetDone']:
            raise StepOcpError('OCP could not write the STEP file.')

        data = output.read_bytes()
        if not data.startswith(b'ISO-10303-21;') or b'END-ISO-10303-21;' not in data[-128:]:
            raise StepOcpError('The written STEP file is not a complete ISO-10303-21 exchange file.')
        if b'SI_UNIT(.MILLI.,.METRE.)' not in data:
            raise StepOcpError('The written STEP file does not declare millimetre units.')

        actual = _read_step(ocp, output)
        if len(actual) != len(tubes):
            raise StepOcpError(
                f'The reopened STEP file contains {len(actual)} solids instead of {len(tubes)}.')
        remaining = list(actual)
        bodies = {}
        for tube in tubes:
            match = next((position for position, solid in enumerate(remaining)
                          if _same_volume(solid[0], tube.volume_mm3)
                          and _same_bbox(solid[1], tube.bbox_mm)), None)
            if match is None:
                raise StepOcpError(
                    f'{tube.name}: no reopened STEP solid matches the declared volume and bounds.')
            volume, bbox = remaining.pop(match)
            bodies[tube.name] = {'volume_mm3': volume, 'bbox_mm': bbox}
        if remaining:
            raise StepOcpError('The reopened STEP file contains an unexpected extra solid.')

        digest = hashlib.sha256(data).hexdigest()
        try:
            os.link(output, destination)
        except FileExistsError:
            raise FileExistsError(f'Output already exists: {destination}') from None

    declared_limitations = plan.get('limitations')
    limitations = list(declared_limitations) if isinstance(declared_limitations, list) else []
    limitations.extend(item for item in _LIMITATIONS if item not in limitations)
    return {
        'backend': 'ocp',
        'ocp_version': ocp['version'],
        'units': 'mm',
        'profile': plan['profile'],
        'solid_count': len(actual),
        'validated_bodies': len(bodies),
        'matching': 'geometry_multiset',
        'scope': 'solid_geometry_only',
        'bodies': bodies,
        'path': str(destination),
        'sha256': digest,
        'plan_sha256': plan_digest,
        'source_kind': source_kind,
        'source_sha256': source_sha256,
        **({'document_sha256': source_sha256} if source_kind == 'document' else {}),
        'limitations': limitations,
    }


def _plan_from_document(document: object) -> dict:
    if not isinstance(document, dict) or document.get('kind') != 'graph':
        _unsupported(
            "Direct STEP document input accepts only a saved general graph document (kind 'graph'); "
            'resolve other studies to an explicit-general-graph-v1 plan first.')
    # The plan adapter is the existing pure Python/JSON resolution of the graph;
    # it neither imports nor starts FreeCAD or SolidCraft.
    from .freecad_plan import make_freecad_plan

    return make_freecad_plan(document)


def build_step_from_document(document: object, destination: str | os.PathLike[str]) -> dict:
    """Resolve a saved general graph with the existing plan adapter, then export STEP."""
    plan = _plan_from_document(document)
    return build_step(plan, destination, source_kind='document',
                      source_sha256=_canonical_digest(document))


def export_step(source: object, destination: str | os.PathLike[str]) -> dict:
    """Export either a resolved plan or a saved general graph document."""
    if isinstance(source, dict) and source.get('kind') == 'graph':
        return build_step_from_document(source, destination)
    if isinstance(source, dict) and 'bodies' in source:
        return build_step(source, destination)
    raise UnsupportedStepData(
        "Direct STEP accepts an explicit-general-graph-v1 plan or a saved general graph document "
        "(kind 'graph').")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog='bikecraft-step-ocp',
        description='Export straight constant-wall circular members directly to STEP with OCP, '
                    'without FreeCAD or SolidCraft.')
    parser.add_argument('source', type=Path,
                        help='explicit-general-graph-v1 plan JSON or saved general graph document')
    parser.add_argument('output', type=Path, help='new .step or .stp destination')
    args = parser.parse_args(argv)
    try:
        source = json.loads(args.source.read_text(encoding='utf-8'))
        result = export_step(source, args.output)
    except StepBackendUnavailable as exc:
        print(f'Direct STEP backend unavailable: {exc}', file=sys.stderr)
        return 2
    except FileExistsError as exc:
        print(str(exc), file=sys.stderr)
        return 2
    except (StepOcpError, ValueError, OSError) as exc:
        print(f'Invalid input: {exc}', file=sys.stderr)
        return 2
    print(json.dumps(result, indent=2, allow_nan=False))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
