"""Export verified FCStd bodies to STEP and check a fresh import in millimetres.

Generalizes the geometric witness in docs/harnesses/freecad-road-step.py.
Only the explicit verified body list is exported, never construction features.
"""

import hashlib
import json
import math
from pathlib import Path
import re
import sys

import FreeCAD as App
import Import
import Part
from freecad_step_match import matches_multiset
from step_omissions import mark_partial_step


def measure(shape):
    if (
        len(shape.Solids) != 1
        or not shape.isClosed()
        or not shape.isValid()
        or shape.Volume <= 0
    ):
        raise ValueError('STEP body is not one valid closed solid.')
    shape.check(True)
    box = shape.optimalBoundingBox(False, False)
    return {
        'volume_mm3': shape.Volume,
        'center_mm': list(shape.Solids[0].CenterOfMass),
        'bbox_mm': [[box.XMin, box.YMin, box.ZMin], [box.XMax, box.YMax, box.ZMax]],
    }


def verify(native, report_path, output):
    expected = json.loads(report_path.read_text())
    native_digest = hashlib.sha256(native.read_bytes()).hexdigest()
    if native_digest != expected['sha256'] or expected['units'] != 'mm':
        raise ValueError('The verified FreeCAD source changed or has unexpected units.')
    document = App.openDocument(str(native))
    try:
        document.recompute()
        objects = []
        source = []
        for label, record in expected['bodies'].items():
            obj = document.getObject(record['object'])
            if obj is None or obj.Label != label:
                raise ValueError('A verified FreeCAD body is missing.')
            current = measure(obj.Shape)
            if not math.isclose(
                current['volume_mm3'], record['volume_mm3'], rel_tol=1e-9, abs_tol=1e-6
            ):
                raise ValueError('A verified FreeCAD body changed before STEP export.')
            for before, after in zip(current['bbox_mm'], record['bbox_mm']):
                if math.dist(before, after) > 1e-6:
                    raise ValueError(
                        'A verified FreeCAD body moved before STEP export.'
                    )
            objects.append(obj)
            source.append(current)
        Import.export(objects, str(output))
    finally:
        App.closeDocument(document.Name)
    mark_partial_step(output, expected.get('omitted'))
    if not re.search(rb'SI_UNIT\(\.MILLI\.,\s*\.METRE\.\)', output.read_bytes()):
        raise ValueError('The STEP file does not declare millimetre length units.')
    imported = Part.read(str(output))
    solids = list(imported.Solids)
    if len(solids) != len(source):
        raise ValueError('STEP solid count differs from the verified FreeCAD bodies.')
    measured = [measure(solid) for solid in solids]
    # Match geometry as a multiset, independent of labels and order.
    if not matches_multiset(source, measured):
        raise ValueError(
            'STEP solid geometry differs from the verified FreeCAD bodies.'
        )
    if hashlib.sha256(native.read_bytes()).hexdigest() != native_digest:
        raise ValueError('The FreeCAD source changed during STEP export.')
    return {
        'freecad_version': '.'.join(App.Version()[:3]),
        'units': 'mm',
        'solid_count': len(solids),
        'validated_bodies': len(source),
        'matching': 'geometry_multiset',
        'source_fcstd_sha256': native_digest,
    }


if __name__ == '__main__':
    native, report, output = map(Path, sys.argv[1:])
    print(json.dumps(verify(native, report, output), allow_nan=False))
