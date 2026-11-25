# Backend STEP diretto con OCP

Il backend facoltativo `bikecraft.step_ocp` scrive STEP usando Open CASCADE
(OCP), senza avviare FreeCAD, SolidCraft o BikeCAD. In Studio è il percorso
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
progetto con `chainstay_layout: "legacy_yoke"` (default del modello storico
`FrameSpec()`, usato per esempio da `examples/albarda-m.json`; il nuovo
progetto di `bikecraft studio` è invece `tubular` ed è esportabile) riceve
"set geometry.chainstay_layout to "tubular""; un profilo personalizzato non
esportabile nomina `geometry.tube_overrides.<tubo>`.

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

Nessuno di questi avvia FreeCAD, SolidCraft o BikeCAD.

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
