"""Verify public STEP bodies from the road fixture on FreeCAD's own kernel."""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import sys


def measure(shape):
    box = shape.optimalBoundingBox(False, False)
    surfaces = [face.Surface for face in shape.Faces]
    return {
        'center_of_mass_mm': list(shape.Solids[0].CenterOfMass),
        'toroids_mm': sorted([surface.MajorRadius, surface.MinorRadius] for surface in surfaces
                             if type(surface).__name__ == 'Toroid'),
        'volume_mm3': shape.Volume,
        'bbox_mm': [[box.XMin, box.YMin, box.ZMin], [box.XMax, box.YMax, box.ZMax]],
        'surface_kinds': sorted({type(surface).__name__ for surface in surfaces}),
    }


def validate(shape):
    assert len(shape.Solids) == 1 and shape.isClosed() and shape.isValid() and shape.Volume > 0
    shape.check(True)


def errors(a, b):
    bbox = max(abs(v - w) for x, y in zip(a['bbox_mm'], b['bbox_mm']) for v, w in zip(x, y))
    return abs(a['volume_mm3'] - b['volume_mm3']), bbox


def verify(native, public_report, output):
    import FreeCAD as App
    import Import
    import Part

    expected = json.loads(public_report.read_text())
    digest = sha256(native.read_bytes()).hexdigest()
    assert digest == expected['sha256'] and expected['units'] == 'mm'
    doc = App.openDocument(str(native))
    try:
        doc.recompute()
        public = {}
        for label, recorded in expected['bodies'].items():
            obj = doc.getObject(recorded['object'])
            assert obj is not None and obj.Label == label
            validate(obj.Shape)
            dimensions = measure(obj.Shape)
            assert errors(dimensions, recorded)[0] <= 1e-6 and errors(dimensions, recorded)[1] <= 1e-6
            public[label] = (obj, dimensions)
        assert set(public) == {
            'bb_shell', 'top_tube', 'down_tube', 'seat_tube', 'head_tube',
            'chainstay_left', 'chainstay_drive', 'seatstay_left', 'seatstay_drive',
        }
        excluded = sorted(obj.Name for obj in doc.Objects if obj not in [pair[0] for pair in public.values()])
        Import.export([pair[0] for pair in public.values()], str(output))
    finally:
        App.closeDocument(doc.Name)

    step_text = output.read_text(encoding='utf-8')
    assert re.search(r'SI_UNIT\(\.MILLI\.,\.METRE\.\)', step_text), 'STEP lacks a millimetre unit'
    product_labels = re.findall(r"PRODUCT\('([^']*)','", step_text)
    assert sorted(product_labels) == sorted(['road', *public]), product_labels
    reopened = Part.read(str(output))
    solids = list(reopened.Solids)
    assert len(solids) == len(public), f'expected {len(public)} public solids, got {len(solids)}'
    measured = [measure(solid) for solid in solids]
    used = set()
    evidence = {}
    for label, (_, source) in public.items():
        # Match by both volume and world-space bounds, independent of STEP order.
        candidates = []
        for i, imported in enumerate(measured):
            volume_error, bbox_error = errors(source, imported)
            if math.isclose(source['volume_mm3'], imported['volume_mm3'], rel_tol=1e-7, abs_tol=1e-5) and bbox_error <= 1e-5:
                candidates.append((i, volume_error, bbox_error))
        assert len(candidates) == 1, f'{label}: geometric matches: {candidates}'
        index, volume_error, bbox_error = candidates[0]
        assert index not in used
        used.add(index)
        validate(solids[index])
        imported = measured[index]
        assert imported['surface_kinds'] == source['surface_kinds']
        centroid_error = math.dist(imported['center_of_mass_mm'], source['center_of_mass_mm'])
        assert centroid_error <= 1e-5
        if label.startswith('chainstay_'):
            for major_minor, expected_radii in zip(imported['toroids_mm'], [[100, 8.6], [100, 9.5]], strict=True):
                assert math.dist(major_minor, expected_radii) <= 1e-7
        evidence[label] = {
            'native':source, 'step':measured[index], 'step_solid_index':index,
            'absolute_volume_error_mm3':volume_error, 'absolute_bbox_error_mm':bbox_error,
            'absolute_center_of_mass_error_mm':centroid_error,
            'advanced_bop_passed':True,
            'label_in_step':label in product_labels,
        }
    assert sha256(native.read_bytes()).hexdigest() == digest
    print(json.dumps({
        'freecad_version':'.'.join(App.Version()[:3]), 'headless':App.GuiUp == 0,
        'native_sha256':digest, 'step_sha256':sha256(output.read_bytes()).hexdigest(),
        'length_unit':'mm', 'public_count':len(public), 'excluded_native_objects':excluded,
        'step_solids':len(solids), 'bodies':evidence,
    }, allow_nan=False))


def main():
    if sys.argv[1:2] == ['--worker']:
        verify(*map(Path, sys.argv[2:]))
        return

    from bikecraft.freecad_runtime import run_freecad_script

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('native', type=Path)
    parser.add_argument('public_report', type=Path)
    parser.add_argument('step', type=Path)
    args = parser.parse_args()
    if args.step.exists():
        parser.error('Choose a new output STEP path.')
    if args.step.suffix.lower() != '.step':
        parser.error('The output path must end in .step.')
    paths = [args.native.resolve(strict=True), args.public_report.resolve(strict=True), args.step.resolve()]
    result = run_freecad_script(Path(__file__), ['--worker', *map(str, paths)])
    sys.stderr.write(result.stderr)
    sys.stdout.write(result.stdout)


if __name__ == '__main__':
    main()
