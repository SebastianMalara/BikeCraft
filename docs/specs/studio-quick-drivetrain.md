# Corone e pacco pignoni

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

Apri **Pedivelle e trasmissione** dalla barra componenti, poi **Corone e pacco pignoni**.
Un progetto senza trasmissione offre **Aggiungi trasmissione**. Nell’assieme montato
il pannello mostra lo schema delle linee catena, il rapporto e le due griglie dei denti.
Ogni griglia ha scorrimento orizzontale proprio. Le frecce sulla corona o sul pignone
spostano il pezzo di un dente. **Avanzate** raccoglie preset, rimozione e istruzioni.
Le dimensioni degli elementi attivi includono spessore, diametro e teste dei bulloni.
Esc chiude la scheda e riporta il focus alla barra.

[Contratto delle griglie](drivetrain-assembly.md#griglie-di-corone-e-pignoni) ·
[Smoke tastiera, tocco e salvataggio](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_drivetrain_grid_smoke.cjs)


### Catalog compatibility in the setup wizard

Studio submits the draft tooth counts, chainlines and selected catalog IDs to
`drivetrain.picker` in the shared Rust core. By default the picker lists parts
that pass the available constraints, with a known speed count for derailleurs
and chains. An unlisted specification stays unknown. The compatibility
toggle adds out-of-spec and unverified options with their limiting check.
The current selection stays visible when the toggle is closed.

The review shows the required and component values with each verdict.
Positive derailleur tooth limits use the provisional 7% band from #183 for
warnings. Exact sizes, mount and indexing families, and 1×-only limits use
the published constraint. Apply saves the chosen IDs even when fit checks
report warnings or errors. The drivetrain panel recomputes its fit badge
and details from the project on reopening or undo/redo.
