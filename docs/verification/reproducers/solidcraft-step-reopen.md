# Draft upstream issue · SolidCraft 0.59.0 reopens its own closed STEP solids as open

On macOS arm64, SolidCraft CLI 0.59.0 saves a closed hollow oval loft in its native format and exports it as AP242 STEP in millimetres. Reopening the exported STEP loses two of the six faces and leaves two shells. The attached [command script](solidcraft-oval-loft.json) uses four annular ellipse sketches and two joined lofts. It runs in SolidCraft alone.

## Reproduction

From this directory, run the installed CLI in a writable temporary directory:

```sh
cli=/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli
work=$(mktemp -d)
"$cli" run solidcraft-oval-loft.json --save "$work/oval.sc" --out "$work/oval.step"
"$cli" run "$work/oval.sc"
"$cli" run "$work/oval.step"
```

Expected after either reopen: one body named `tube`, `closed: true`, one shell, six faces and a volume of approximately 41,951.748 mm³.

Actual on STEP reopen: one body named `tube`, `closed: false`, two shells, four faces and `volume_mm3: null`. The native reopen matches the expected result.

## Diagnostic evidence

- The original STEP declares a `MANIFOLD_SOLID_BREP` with a `CLOSED_SHELL` containing six `ADVANCED_FACE` entities. Each of its ten edge curves is used twice with opposite traversal after applying the face-bound orientation.
- OCP 8.0.1.1 reads the original STEP as one valid solid with one closed shell and six faces, with a volume of 41,951.748 mm³ using adaptive integration. FreeCAD 1.1.4 also reads one valid solid with one closed shell and six faces.
- Changing only the declared uncertainty to 0.0000001, 0.0001 or 0.001 mm still reproduces the open shell. Rewriting the isolated solids with OCP produces STEP files that SolidCraft reopens closed.
- The loss of faces and closure occurs on SolidCraft's STEP round trip. The evidence points to reconstruction of faces and adjacency from the original STEP representation. The exact importer routine and any role of the exporter's choice of trim representation require inspection in SolidCraft.

## Related BikeCraft witnesses

The same CLI reproduces three existing integration failures on the BikeCraft 1.6.1 candidate and on 1.5.0. All the named bodies are closed in their native files. The unchanged exported assemblies read as 10, 9 and 9 valid closed solids in both FreeCAD and OCP.

| Integration test | Open bodies on SolidCraft STEP reopen |
| --- | --- |
| `tests/test_tubing_cad.py::test_custom_frame_three_sections_two_bends_and_native_revision` | `top_tube`, `seat_tube_CUSTOM` |
| `tests/test_cad_miters.py::test_miter_jobs_verify_exports_revisions_and_option_snapshot` | `top_tube` in the custom round-stock case with two miter cuts |
| `tests/test_cad_miters.py::test_oval_cuts_survive_native_and_step_reopen[down]` | `down_tube` after head and bottom bracket miter cuts |

Each of the four affected bodies also reproduces on its own when the other bodies are removed from the original STEP without rewriting the retained faces and curves. FreeCAD and OCP reopen each isolated body as one valid solid with one closed shell. SolidCraft reopens all four after an OCP read and rewrite. The three BikeCraft assertions remain enabled.
