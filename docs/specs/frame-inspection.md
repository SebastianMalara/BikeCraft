# Finished-frame inspection

After welding, builders measure the frame and compare it with the design. BikeCraft keeps these readings in the project, next to the design they were measured against (#242).

In the egui app open **Project → Checks → Inspection → Frame inspection**. Choose **New record** or an earlier record, type the measured values and their tolerances, and apply. The table shows, for each reading, the design value, the measured value, the signed deviation (measured − design), the tolerance and whether the reading is within it. **Disegno → Workshop → Cut list**, view **Inspection**, lists every record and downloads the same rows as CSV.

## Readings and datum

| Reading | Unit | Design value |
| --- | --- | --- |
| `head_angle` | deg | Steering axis from the frame's negative X direction toward Z. |
| `seat_angle` | deg | BB-to-seat-top chord, the document's `seat_angle_reference`. |
| `reach`, `stack` | mm | Head-tube top centre from the BB centre, in X and Z. |
| `chainstay` | mm | BB centre to rear axle in the side plane. |
| `bb_drop` | mm | Rear axle height above the BB centre. |
| `rear_left`, `rear_right` | mm | Frame centre plane to each dropout face (half the rear spacing). |

Design values come from the solved frame in the frame datum as drawn: BB origin, X forward, Y left, Z up, before any fixture tilt or ground pose. They match the geometry inputs whatever constraint mode set them. Left and right rear alignment are separate readings, so an asymmetric frame shows each side's deviation.

A reading is within tolerance when |measured − design| ≤ tolerance; the boundary counts as within. Tolerances are per reading, from 0 to 100 in the reading's unit. The app suggests 0.5° for angles, 1 mm for lengths and 0.5 mm for rear alignment.

## Records and revisions

The frame document holds the records under `inspection` (inside `frame` for an assembly):

```json
"inspection": {"records": [{
  "id": "m1",
  "revision": "<64 lowercase hex>",
  "measured_on": "2026-12-10",
  "note": "After welding",
  "readings": [{"id": "rear_left", "unit": "mm", "design": 65, "measured": 64.6, "tolerance": 0.5}]
}]}
```

- `revision` is the SHA-256 revision of the project without its `inspection` field: the design that was measured. Adding or editing a record does not change it.
- Each reading keeps the design value and unit of that revision. After a design edit, old records keep their design values and deviations, and the app says they were measured on an earlier revision. Readings missing from an earlier record cannot be added to it, because their design value at that revision is unknown; start a new record instead.
- Records save, archive, share, undo and restore with the project, because they are part of the document. An empty list is dropped on load.
- The core loader and the Python model reject unknown fields, a revision that is not 64 lowercase hex digits, a record without readings, unknown or repeated readings, a unit that does not match the reading, non-finite numbers, tolerances outside 0–100, record ids that repeat or are not 1–32 letters, digits or `_`, and dates or notes that are longer than 120 characters or contain control characters. At most 50 records.
- `document.compare` reports `inspection_changed` when the records differ.

## Workshop report

`frame.workshop` reads the records at the dispatch boundary and adds:

- `inspection.design`: the current design value of every reading (`id`, `unit`, `value`);
- `inspection.records`: each record with its readings plus `deviation` and `within`;
- `inspection_csv`: `project,record,revision,measured_on,reading,unit,design,measured,deviation,tolerance,within`, one row per reading, numbers with six decimals, cells escaped as in the other workshop CSVs.

From the CLI, `bikecraft workshop project.json --format inspection-csv` writes that CSV; in MCP, `frame_workshop` takes `output=inspection_csv`.

Proof: `crates/bikecraft-core/src/inspection.rs` tests, [Python and native parity](../../tests/test_inspection.py) and the app tests in `apps/bikecraft-egui/app/tests/verifiche.rs`.
