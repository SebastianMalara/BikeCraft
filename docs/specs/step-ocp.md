# Backend STEP diretto con OCP

Il backend facoltativo `bikecraft.step_ocp` scrive STEP usando Open CASCADE
(OCP), senza avviare FreeCAD o SolidCraft. In Studio è il percorso
della scelta **STEP** nel dialogo **Genera 3D** e nei pannelli di esportazione
degli studi tandem e cargo; l'FCStd resta generato da FreeCAD. Il percorso
`freecad-step` (CLI, MCP e `/api/freecad-build` con `format: "step"`) resta
disponibile e separato: non esiste alcun ripiego automatico da un backend
all'altro.

## Ingresso

Il backend accetta:

1. un piano CAD BikeCraft già risolto (`version: 1`, `units: "mm"`, un profilo
   noto e l'elenco `bodies`), lo stesso inventario usato dal percorso FreeCAD;
2. un documento salvato (telaio, assieme con ruote e avantreno nominale,
   grafo generale, beam, tandem, cargo, power unit, telaio senza piantone),
   risolto con `make_freecad_plan`, cioè l'adattatore Python/JSON esistente
   basato sul motore nativo locale.

Profili accettati: `frame`, `frame_and_wheels`, `frame_wheels_and_front_end`,
`explicit-general-graph-v1`, `explicit-beam-graph-v1`,
`explicit-beam-graph-rear-v1`, `nominal-planar-tandem-v1`,
`nominal-planar-tandem-rear-bb-v1`, `nominal-long-john-v1`,
`nominal-long-john-bucket-v1`, `nominal-long-john-tie-v1`,
`power-unit-mount-plate-v1`, `seat-tube-less-frame-members-v1`,
`seat-tube-less-frame-explicit-rear-v1`.

## Geometrie rappresentate

Nel profilo telaio, i foderi orizzontali tondi con più pieghe usano la stessa
sequenza di rette e archi tangenti del disegno e della distinta.
Per un carro esplicito i foderi risolti sostituiscono anche lo yoke schematico.
Se mancano le piastre scorrevoli o con incasso per il mozzo oppure i manicotti
del piantone, Studio elenca le esclusioni prima del download. Il piano e il
rapporto le registrano in `omitted` e un commento nell’intestazione STEP le
conserva nel file. La verifica riguarda solo i solidi presenti.

Ogni corpo deve essere di uno di questi tipi, con dati coerenti; per ognuno il
backend calcola un'attesa indipendente dai dati del piano.

| Tipo | Solido OCP | Volume atteso | Bbox attesa | Baricentro |
| --- | --- | --- | --- | --- |
| `revolution` | poligono `[stazione, raggio]` semplice rivoluzionato (tubi uniformi, a spessore variabile, rastremati, ruote, avantreno) | Pappus esatto | esatta dai vertici | esatto |
| `bb_shell` | anello sull'asse Y centrato nell'origine | esatto | esatta | esatto |
| `bent_tube` | anello tondo costante su retta/arco/retta | esatto | campionata, tolleranza = sagitta | esatto |
| `custom_fillet` | anello tondo o ellittico costante su rette e archi | esatto (Pappus) | campionata, tolleranza = sagitta | esatto se tondo |
| `oval_loft` | loft rigato di anelli ellittici coassiali | Simpson esatto | esatta dalle stazioni | — |
| `dropout_plate`, `mounting_plate` | piastra rettangolare con fori passanti | esatto | esatta | esatto |
| `open_bucket` | scatola aperta a parete costante | esatto | esatta | esatto |

Vengono rifiutati esplicitamente, con `UnsupportedStepData` e senza file:
tipi sconosciuti, profili che si autointersecano o attraversano l'asse,
coordinate non finite, nomi duplicati, assi ambigui, campioni di un
`bent_tube` fuori piano, fuori raggio o fuori ordine, discontinuità di
tangente o di orientamento della sezione tra segmenti di un `custom_fillet`,
sezioni variabili su percorsi curvi, loft che ruotano la sezione, fori fuori
piastra o sovrapposti, pareti senza cavità, volumi dichiarati incoerenti.

Quando l'adattatore rifiuta un documento, il messaggio indica il campo da
cambiare quando è determinabile, senza nominare FreeCAD: per esempio un
progetto senza carro esplicito con `chainstay_layout: "legacy_yoke"` (default del modello storico
`FrameSpec()`, usato per esempio da `examples/albarda-m.json`; il nuovo
progetto creato nello Studio egui è `tubular` ed è esportabile) riceve
"set geometry.chainstay_layout to "tubular""; un profilo personalizzato non
esportabile nomina `geometry.tube_overrides.<tubo>`.

## Frame features in the native plan (#231)

An assembly with accessory mounts or cable fittings now resolves to a CAD
plan (`project.cad_plan`, `project.cad_mesh`, native `project.cad_step`).
The seating, drivetrain, brakes, fenders, pump, rack and cargo sections are bodies
of the native plan (`seating_<id>`, `drivetrain_<id>`, …); the web preview still
leaves them out and names them. A fender shell is a partial revolution of its
profile about the wheel axis, measured exactly by the kernel. The saddle is a ruled loft through
its 49 ellipse sections with four Catmull-Rom steps between each pair of them
(Python lofts a smooth solid; ruled through the 49 alone, the volume is 0.08 %
short). Its STEP volume is checked against the exact volume of the ruled loft,
`pi h ((a0 b0 + a1 b1) / 2 - (a1 - a0)(b1 - b0) / 6)` per pair of sections, within
0.1 %, measured on the B-rep by the kernel's adaptive integral (the plain integral
is up to 20 % low on such a loft, and a tessellation is 0.16 % low on a 1 mm
saddle); its box, read from the sampled section curves of the B-rep (every
coordinate of a ruled loft peaks on one), is checked against the section ellipses
within 0.5 mm, as Python checks it. Against Python's saddle the agreement is a measured one, 0.04 % in
volume and 0.012 mm at the worst corner for the default saddle, and the parity set
holds two more saddles; a matching volume and box do not show that the two
surfaces agree locally. Sections that are not parallel, aligned and advancing in
one direction have no such volume and the STEP refuses them. The
adapter is [`cad/features.rs`](../../crates/bikecraft-core/src/cad/features.rs);
it reads the same resolved rows as the drawing and the workshop.

- **Bodies.** Each boss, guide sleeve and base, stop and clip is a separate
  body named `feature_<id>` (`feature_bottle_boss_1`, `feature_guide_base`).
  The rail, cages and bottle of a mount are `envelope_<id>` and appear only
  when the mount's `equipment` asks for them. Clips are `prism` bodies, a
  closed outline extruded along an axis.
- **Holes.** The tube hole under each boss and each port, vent or drain is cut
  through one wall of its host: the host body becomes `drilled`, its stock
  (`base`) plus `holes`. A hole is a rounded slot (`length_mm`, `width_mm`,
  `end_radius_mm`) normal to the tool axis at the resolved surface point,
  turned by `long_axis`, swept from outside to about the host centreline, so
  the far wall stays whole. Hosts are the top, down, seat and head tubes and
  the BB shell, on round and oval sections (straight, bent, lofted oval or
  custom round/oval sweeps).
- **Checks.** While cutting, each hole must remove 0.6–1.6 × its estimate
  (profile area × local wall ÷ |tool · normal|); a hole that misses the wall
  or reaches the far one is refused by name. The body's expected volume is
  the stock's exact volume less the estimates.
- **Markers.** A feature on a host the cuts do not cover is listed in the
  plan's `features.markers` and the preview's `markers` with `id`, `host` and
  `reason`: `host` (fork blades, stays and other members without a solid
  wall in the plan) or `section` (rectangular, aero and blended sections,
  #248). Cable routes are listed with `route`: their housings are not modelled.
  The 3D view lists them in its body tree and outlines each cut hole on its tube.
- **Report.** `features` holds `bodies`, `holes` (id, host, centre, tool axis,
  slot axis and size) and `markers`.

The Python OCP backend (`bikecraft.step_ocp`) does not build `prism` or
`drilled` bodies and refuses them as unknown kinds; use the native export.
[Rust tests](../../crates/bikecraft-host/tests/cad_plan.rs) ·
[OCP reopen test](../../tests/test_cad_features.py) (needs a native core built
with `--features step`)


The seat slot and its relief hole (#243) are cut the same way into the seat tube, relief first, the slot from 1 mm above the open top end so it opens through it; the collar or binder ears are `feature_seat_collar` or `feature_seat_binder_1`/`_2`. A frame-only document with a seat slot gets the same cuts.

Gussets (#244) are `feature_gusset_<id>` prisms: a plate is its outline extruded through its thickness about the centre plane, a wrap is an annular sector extruded along the member. [Tests](../../crates/bikecraft-host/tests/cad_plan.rs): the plate's origin sits half its thickness below the resolved corner, and the reopened STEP volumes are the plate's outline area times its thickness (0.1 %) and the wrap's length × developed width × thickness (1 %).

## Joint fillets in the native plan (#234)

A project that sets joining adds one `joint_fillet` body `fillet_<joint>` per
modelled fillet or bead ([Fillet and filler](joining.md#fillet-and-filler-234)).
The body is a closed ring through its sections, placed in the plan's space
with the same rigid fit as the frame. STEP builds it as one B-spline face,
periodic round the joint and round each section, turned so its normal points
out; the preview meshes the faceted ring. Validation compares the reopened
solid with the faceted ring's volume within 5 %: the smooth ring runs inside
the chords of each section's arc (about 4 % at an 8 mm fillet), so the check
catches a turned or broken solid, not the fillet model. Native builds only
(Q170); the Python OCP backend does not build these bodies.
[Rust tests](../../crates/bikecraft-host/tests/cad_plan.rs)

## Coped tube ends (#265)

`project.cad_plan`, `project.cad_mesh` and the native `project.cad_step`
take `cope_tube_ends` (default `false`: the plain export stays the default,
as agreed for #265 and its duplicate #292). When `true`, the top tube (`top_seat`, `top_head`) and
the down tube (`down_head`, `down_bb_seat`) become `fitted_tube` bodies cut
by their joints' `cut_profile.cutters` from `frame.miter`, as extra tubes
with a material already are. An end with an incomplete
wrap stays plain (for example, the seat end of the Albarda top tube). The plan
lists these ends and any tubes it leaves plain because of wall holes or
unsupported sections. The option applies to the main triangle of standard
frames and assemblies. Stays and separate study models keep their existing shapes.

| Output | Off (default) | On |
| --- | --- | --- |
| 3D view, OBJ (Online and native) | plain stock | the cuts, meshed |
| STEP, single-body STEP (native) | plain stock | cut with OCCT booleans |
| Python SolidCraft build | cut only at the joints listed in `miter_joints` | unchanged |

The preview also shows the existing cuts on fitted extra tubes with either
setting. For each `fitted_tube`, each generator of the
revolved stock is trimmed where it enters a cutter, with the envelope math
the miter templates use (`bikecraft_cad::cutter`), so the view, the STEP and
the printed wraps agree. The egui app keeps the switch in its settings flags
(`cope_tube_ends`) and shows it in 3D › View and in every 3D export panel.
[Rust tests](../../crates/bikecraft-host/tests/cad_plan.rs)

## API Python

```python
from bikecraft.step_ocp import (build_step, build_step_from_document, build_new_step,
                                export_step, plan_from_document, validate_plan)

report = build_step(plan, "telaio.step")
report = build_step_from_document(document, "telaio.step")
report = export_step(source, "telaio.step")           # piano oppure documento
report = build_new_step(document, "cartella")          # nuova sottocartella step-ocp-*
```

Una destinazione esistente è rifiutata con `FileExistsError`. Se OCP non è
installato, `StepBackendUnavailable` indica `pip install "bikecraft[step-ocp]"`.

Il report contiene `backend: "ocp"`, versione OCP, `profile`, `solid_count`,
`validated_bodies`, `body_kinds`, `matching: "geometry_bipartite"`,
`scope: "solid_geometry_only"`, volume, bbox e baricentro misurati per corpo,
`sha256`, `plan_sha256`, `source_kind`, `source_sha256`, `document_sha256` per
un documento e i limiti.

## Studio

`POST /api/step-build` con `{document, core}` e token di sessione:

| Esito | Stato | `code` |
| --- | --- | --- |
| token assente o errato | 403 | — |
| versione del motore diversa | 409 | `core_mismatch` |
| esportazione già in corso | 409 | `step_busy` |
| OCP non installato | 503 | `step_unavailable` (con `install`) |
| geometria non rappresentabile | 422 | `step_unsupported` |
| verifica dei solidi fallita | 500 | `step_failed` |
| file verificato | 200 | — |

La risposta 200 contiene un link `/download/<token>/step-ocp`. Prima di
pubblicarlo Studio controlla percorso (nessun link simbolico, cartella
`step-ocp-*` sotto `output_root()/step-studio`), SHA-256 del file e del
documento, `backend`, profilo e `solid_count` intero positivo uguale a
`validated_bodies`. Ogni download ricontrolla l'hash: un file alterato
restituisce 404.

## CLI

```bash
pip install "bikecraft[step-ocp]"
bikecraft-step-ocp piano-o-progetto.json telaio.step
# equivalente: python -m bikecraft.step_ocp piano-o-progetto.json telaio.step
```

Il comando stampa il report JSON su stdout e gli errori su stderr, con codice 2.

## Scrittura e verifica

1. Piano e corpi vengono validati prima di caricare OCP.
2. Ogni corpo è costruito come un solo solido OCP valido (`BRepCheck`), con
   volume, bbox e, dove esiste in forma chiusa, baricentro uguali all'attesa.
3. Il composto viene scritto in una directory temporanea accanto alla
   destinazione e deve dichiarare millimetri.
4. Il file viene riaperto con `STEPControl_Reader`: ogni solido deve essere
   valido e i solidi vengono assegnati uno a uno ai corpi con un matching
   bipartito (cammini aumentanti), così corpi duplicati o ambigui non vengono
   contati due volte.
5. Solo dopo la verifica il file viene collegato atomicamente al nome finale
   con `os.link`, che non sovrascrive. Un errore non lascia output parziali.

## Test e smoke

- `tests/test_step_ocp.py`: attese analitiche (Pappus, tronco di cono, piastre
  con fori), rifiuti, matching con duplicati e ambiguità, dipendenza assente,
  roundtrip reali per tutti gli otto tipi di corpo su documenti reali.
- `tests/test_studio_step.py`: route con token, `core_mismatch`, dipendenza
  assente, geometria rifiutata, identità dell'artefatto, download con hash e
  copy aggiornata in tutte le lingue.
- `scripts/studio_step_smoke.cjs`: smoke browser del dialogo Genera 3D.

Nessuno di questi avvia FreeCAD o SolidCraft.

## Limiti

- I corpi restano solidi separati: nessuna fusione, saldatura, rifilatura,
  raccordo o verifica di giunto; i nomi dei corpi non sono scritti come
  identità nel file STEP.
- Il layout `legacy_yoke` dei foderi (default di `FrameSpec()`), i manicotti del
  piantone e gli assiemi con componenti diversi da ruote e avantreno nominale
  non hanno una definizione solida esplicita e sono rifiutati.
- I riferimenti (datum) del piano non sono scritti nello STEP.
- Non sono modellati filettature, tolleranze di fabbricazione o resistenza.
- OCP è una dipendenza facoltativa: senza di essa il resto di BikeCraft
  continua a funzionare e Studio mostra come installarla.
