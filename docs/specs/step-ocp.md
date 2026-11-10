# Backend STEP diretto con OCP

Il backend facoltativo `bikecraft.step_ocp` scrive STEP usando Open CASCADE
(OCP), senza avviare FreeCAD o SolidCraft e senza passare dalla UI. Resta
separato dal percorso `freecad-step`, che continua a usare il runtime FreeCAD
locale.

## Perimetro iniziale

Sono esportati solo membri cilindrici cavi rettilinei a parete costante. Un
corpo è ammesso quando:

- il piano dichiara `version: 1`, `units: "mm"` e `profile:
  "explicit-general-graph-v1"`;
- il corpo ha `kind: "revolution"`;
- il profilo ha esattamente quattro punti nella forma
  `[[0, raggio_esterno], [lunghezza, raggio_esterno],
  [lunghezza, raggio_interno], [0, raggio_interno]]`;
- entrambi i raggi sono positivi e quello interno è minore dell'esterno;
- inizio e fine sono distinti e il profilo coincide con l'asse entro 1e-8 mm.

Ogni altro caso viene rifiutato esplicitamente, senza saltare o approssimare
corpi: profili a parete variabile o a più stazioni, ovali, loft, piastre,
scatole BB, tubi piegati e studi non grafici. Un piano non supportato non
produce alcun file.

## Ingresso

Il backend accetta due forme dei dati CAD esistenti:

1. un piano già risolto `explicit-general-graph-v1`, lo stesso inventario di
   corpi usato dal percorso FreeCAD;
2. un documento `kind: "graph"` salvato, risolto con
   `make_freecad_plan`, quindi con lo stesso contratto nativo già usato dal
   resto del progetto.

Non vengono chiamati FreeCAD o SolidCraft. Il documento grafico viene risolto
dal motore nativo locale, come già avviene per gli altri export.

## API Python

```python
from bikecraft.step_ocp import build_step, build_step_from_document, export_step

report = build_step(plan, "telaio.step")
report = build_step_from_document(graph_document, "telaio.step")
report = export_step(source, "telaio.step")  # piano oppure documento grafico
```

`build_step` e `export_step` rifiutano una destinazione già esistente con
`FileExistsError`. `validate_plan(plan)` restituisce i membri ammessi oppure
solleva `UnsupportedStepData` con il motivo preciso. Se OCP non è installato,
`StepBackendUnavailable` indica come installare l'extra.

Il report contiene `backend: "ocp"`, versione OCP, `solid_count`,
`validated_bodies`, `matching: "geometry_multiset"`,
`scope: "solid_geometry_only"`, volume e bbox misurati per ogni corpo,
`sha256`, `plan_sha256`, `source_kind`, `source_sha256`, `document_sha256` per
un documento grafico e i limiti.
Il percorso e il digest del piano sorgente rendono ripetibile la provenienza.

## CLI

L'installazione facoltativa abilita il comando dedicato:

```bash
pip install "bikecraft[step-ocp]"
bikecraft-step-ocp piano.json telaio.step
# equivalente: python -m bikecraft.step_ocp piano.json telaio.step
```

Il comando stampa il report JSON su stdout e gli errori su stderr, con codice 2.
Accetta sia un piano risolto sia un documento grafico. Un secondo invio sulla
stessa destinazione fallisce e non modifica il file esistente.

## Scrittura e verifica

1. Il piano viene validato prima di caricare OCP.
2. Ogni tubo è costruito come cilindro esterno meno cilindro interno e il
   B-rep deve essere valido.
3. Volume e bbox del B-rep devono coincidere con il calcolo analitico.
4. Il composto viene scritto in una directory temporanea accanto alla
   destinazione.
5. Il file viene riaperto con `STEPControl_Reader`: devono esserci tanti solidi
   validi quanti i membri, con volume e bbox corrispondenti come multiset.
6. Solo dopo la verifica il file viene collegato atomicamente al nome finale
   con `os.link`, che non sovrascrive. Un errore rimuove la directory
   temporanea e non lascia output parziali.

Il test `tests/test_step_ocp.py` copre il roundtrip reale di cinque solidi,
volume e bbox, il rifiuto dei profili non supportati, l'output atomico,
la mancata sovrascrittura e la CLI. Il fixture
`tests/fixtures/step_ocp/open-branched-five-tube-plan.json` è il piano risolto
di `examples/open-branched-frame-graph.json`; quando il motore nativo è
disponibile il test verifica che coincida con la derivazione corrente.

## Limiti

- I membri restano solidi separati: nessuna fusione, saldatura, rifilatura,
  raccordo o verifica di giunto.
- Non sono modellati spessori variabili, profili non circolari, curve,
  filettature, tolleranze di fabbricazione o resistenza.
- Il backend non modifica la UI né il percorso FreeCAD esistente.
- OCP è una dipendenza facoltativa: senza di essa il resto di BikeCraft
  continua a funzionare e il backend risponde con un errore esplicito.
