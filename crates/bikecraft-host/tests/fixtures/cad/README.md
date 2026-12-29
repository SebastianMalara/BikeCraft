# CAD plan parity fixtures

The 11 plans listed in `PROTOTYPE_CASES` in the host test cover the same input
documents as the original STEP prototype. The plans now also serve the CAD preview and STEP parity tests. The supplemental plans cover
fitted cuts, wheel and front-end bodies, an aero outline, oval bridges and
other saved study profiles.

Each `*.plan.json` is the output of the Python reference. From the repository
root, with the project venv and the matching native core CLI:

```sh
export PYTHONPATH=src
export BIKECRAFT_CORE_BINARY=/absolute/path/to/bikecraft-core-cli
INPUT=examples/albarda-m.json OUTPUT=plan.json .venv/bin/python - <<'PYTHON'
import json
import os
from pathlib import Path

from bikecraft.step_ocp import plan_from_document

document = json.loads(Path(os.environ["INPUT"]).read_text())
Path(os.environ["OUTPUT"]).write_text(json.dumps(plan_from_document(document), indent=1) + "\n")
PYTHON
```

For each plan, use the matching `*.json` in this directory if present, or the
same basename in `examples/`. The five synthetic prototype inputs are saved in this directory. The fitted frame and flat assembly
come from `tests/test_drawing_tubes_cad.py::fitted_frame` and
`tests/test_step_ocp.py::_core("assembly_flat")`. The bridge input uses the
straight chain bridge and curved seat bridge dimensions from
`tests/test_rear_triangle_cad.py::test_oval_bridges_survive_native_step_and_parameter_revision`
on a tubular frame. The aero input puts three teardrop stations on the
Albarda top tube.

`beam-plate-path-study.plan.json` also carries the `beam_rear_axle` solid
cylinder (#363), appended by hand: the reference adapter left it out, while
the Python SolidCraft build models it (`beam_study.compile_beam`'s
`solid.cylinder`). Its start, end and diameter are the solver's
`rear_support.axle`.
