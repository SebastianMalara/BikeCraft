# Wave 3 workshop fixtures

Prepared before the behaviour lands (Wave 3 sub-wave A), from the road fixture `tests/fixtures/core_contract/v1/road.json`. `scripts/wave3_workshop_fixtures.py` writes them; `--check` compares them with the current core output.

| File | Issue | What it fixes |
| --- | --- | --- |
| `allowance-245.json` | #245 facing and reaming allowance | Asymmetric head-tube (1.0 top, 2.5 bottom) and BB-shell (0.5 left, 1.5 drive) allowance: cut 143.5 and 70.0 mm, finished 140 and 68 mm unchanged; the other rows, the drawing and the #208 purchase CSV stay as in `baseline`. |
| `stock-240.json` | #240 cutting stock | Hand-computed allocation cases: kerf and offcut, a butt layout that blocks a packing length alone would allow, reversed orientation, a member too long for any piece ("buy"), and one piece never allocated twice. Positions and kerf follow `conventions`. |
| `labels-241.json` | #241 tube-end labels | The current wrap-template seam references for both ends of the top and down tubes, their cut lengths, and the A4 and US Letter sheets with a 100 mm calibration mark. |

`baseline` records the core output at the commit in `generated_at`. Once #235, #245 or the canonical seam of #225/#230 change those values, regenerate the files and review the difference: `expected` must still hold.
