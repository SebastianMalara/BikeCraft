# Studio UX workflow

For every change to Studio UI, follow the practical SOP and acceptance matrix in
`../../../docs/specs/studio-ux.md#sop-obbligatoria-per-ogni-modifica-di-studio`.

Choose the task group, primary controls, secondary controls and initial state before
adding UI. Preserve edit values across disclosure and selection. Keep errors and
recovery reachable when sections are collapsed. Verify keyboard, responsive layout,
invalid-input recovery and save/reopen as applicable. Record evidence and limitations
in the PR template. This workflow does not require a separate user approval step.

The browser regression runner is `scripts/studio_ux_smoke.cjs` at repository root.
