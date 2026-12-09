# CAD plan parity fixtures

The 11 plans listed in `PROTOTYPE_CASES` in the host test cover the same input
documents as `prototypes/cadrum-step/fixtures`. The supplemental plans cover
fitted cuts, wheel and front-end bodies, an aero outline, oval bridges and
other saved study profiles.

Each `*.plan.json` is the output of the Python reference. From the repository
root, with the project venv and the matching native core CLI:

```sh
export PYTHONPATH=src
export BIKECRAFT_CORE_BINARY=/absolute/path/to/bikecraft-core-cli
.venv/bin/python prototypes/cadrum-step/dump_plan.py INPUT OUTPUT
```

For each plan, use the matching `*.json` in this directory if present, or the
same basename in `examples/`. The five synthetic prototype inputs come from
`prototypes/cadrum-step/extra_documents.py`. The fitted frame and flat assembly
come from `tests/test_drawing_tubes_cad.py::fitted_frame` and
`tests/test_step_ocp.py::_core("assembly_flat")`. The bridge input uses the
straight chain bridge and curved seat bridge dimensions from
`tests/test_rear_triangle_cad.py::test_oval_bridges_survive_native_step_and_parameter_revision`
on a tubular frame. The aero input puts three teardrop stations on the
Albarda top tube.
