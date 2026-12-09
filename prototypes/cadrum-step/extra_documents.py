"""Write the extra project documents the repo's own tests use to reach body kinds that no
file in examples/ produces (pressed stays -> smooth/ruled section_loft, constant bends ->
custom_fillet round + oval).  Reads tests/ helpers; changes nothing in the repo.

Usage (repo root): PYTHONPATH=src BIKECRAFT_CORE_BINARY=... python extra_documents.py <out_dir>
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "src"), str(ROOT / "tests")]

import test_stay_deformations as sd  # noqa: E402
import test_step_ocp as so  # noqa: E402


def main(out):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    docs = {
        "pressed-stay-dimple": sd.deformed([sd.DIMPLE]),
        "constant-fillet-frame": so._constant_fillet_frame(),
        "custom-profile-frame": so._custom_profile_frame(),
    }
    import copy
    base = json.loads((ROOT / "examples/advanced-tubing.json").read_text())
    # Constant rectangular down tube on a bent path -> 'revolve' pieces.
    rect = copy.deepcopy(base)
    overrides = rect["geometry"]["tube_overrides"]
    overrides["down_tube"]["stations"][1].update(width_mm=44, height_mm=34, wall_mm=1.2, corner_radius_mm=4)
    overrides["down_tube"]["bends"] = [{"fraction": 0.5, "offset_mm": 20, "radius_mm": 90}]
    docs["rect-bend"] = rect
    # Tapered rectangular down tube on a bent path -> 'smooth' piece next to the bend.
    taper = copy.deepcopy(base)
    taper["geometry"]["tube_overrides"]["down_tube"]["bends"] = [{"fraction": 0.5, "offset_mm": 20, "radius_mm": 90}]
    docs["rect-taper-bend"] = taper
    for name, doc in docs.items():
        (out / f"{name}.json").write_text(json.dumps(doc))
        print(name)


if __name__ == "__main__":
    main(sys.argv[1])
