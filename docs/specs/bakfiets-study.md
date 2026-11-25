# Studio cargo a passo lungo

In Studio apri **Forcella e cockpit**, **Cargo a passo lungo** e **Studia lo sterzo remoto**. Il progetto aperto fornisce carro, movimento e asse del manubrio. Lo studio colloca un secondo sterzo più avanti e calcola la propria forcella e ruota. Cambia l’angolo del manubrio e premi **Calcola posa**. La pianta mostra le due leve e il tirante. La laterale mostra telaio schematico, cassone e ruote. **Scarica parametri JSON** salva la configurazione da riutilizzare in CLI.

## Modello

- L’origine resta il movimento centrale. X punta avanti, Y a sinistra e Z in alto. Gli scostamenti della base dello sterzo anteriore e del cassone sono riferiti alla base dello sterzo centrale.
- Ogni leva parte da una base di sterzo e punta lungo Y positivo nella posa neutra. La lunghezza del tirante è la distanza iniziale fra i suoi due perni. Gli angoli seguono la regola della mano destra rispetto al proprio asse rivolto verso l’alto.
- Il perno anteriore appartiene alla circonferenza descritta dalla leva della forcella. Deve stare anche sulla sfera centrata sul perno del manubrio con raggio uguale al tirante. Il risolutore seleziona la soluzione che a manubrio neutro corrisponde a forcella neutra. Restituisce `solved`, `singular` quando le soluzioni coincidono o `unreachable` quando la chiusura è impossibile per la posa richiesta.
- In posizione neutra le ruote possono avere raggi diversi. La tangente comune dà interasse, altezza del movimento e avancorsa di studio. Il disegno di una posa sterzata mantiene lo stesso assetto neutro per mostrare lo spostamento della forcella.
- Il cassone è un inviluppo rettangolare dichiarato. L’operazione è separata dal progetto principale e lascia invariati il suo JSON, la cronologia e il 3D. La configurazione scaricata separatamente contiene le dimensioni dello studio; il documento portabile descritto sotto conserva anche telaio e posa.

## CLI e MCP

```sh
bikecraft bakfiets progetto.json --configuration studio-bakfiets.json --angle-deg 30
```

Omettendo `--configuration` si usano i valori di studio. Su MCP, `project_bakfiets` riceve `document`, `configuration` facoltativa e `handlebar_deg`. `core_execute` espone la stessa operazione come `project.bakfiets`. I parametri sono validati nel core Rust usato da CLI, MCP e WebAssembly.

## Esempio riproducibile

L’esempio combina il [telaio step-through](../../examples/step-through-study.json)
con una [configurazione sintetica a passo lungo](../../examples/bakfiets-long-john-study.json).
Le due ruote hanno raggi nominali di 250 mm davanti e 359 mm dietro.
Le leve misurano 65 e 88 mm e gli assi sono inclinati rispettivamente
di 71° al manubrio e 79° alla forcella.

```sh
bikecraft bakfiets examples/step-through-study.json \
  --configuration examples/bakfiets-long-john-study.json --angle-deg 32
```

A 32° di comando il tirante di circa 840,618 mm chiude la posa e la
forcella ruota di circa 21,431°. L’interasse neutro a terra è circa
1747,291 mm. Il cassone è un inviluppo di 670 × 520 × 340 mm.
Le quote sono dichiarate per lo studio geometrico.

P82 resta parziale. Lo studio tratta pose puntuali, tirante rigido, ruote nominali e ingombro del cassone. Restano cerniere e finecorsa reali, interferenze lungo la corsa, verifica strutturale e confronto diretto con Pro. [Guida cargo BikeCAD](https://www.bikecad.ca/bakfiets)

### Studio CAD nominale long-john

`bikecraft bakfiets progetto.json --configuration studio-bakfiets.json --angle-deg 32 --build`
e MCP `bakfiets_build` generano uno studio nativo SolidCraft e STEP alla posa risolta.
Il telaio sorgente è riprodotto con il compilatore telaio esistente; il secondo sterzo
usa i riferimenti anteriori risolti. Due tubi cavi nominali collegano gli estremi dei
canotti, mentre altre aste cave uniscono i pin calcolati del rinvio. Il proxy forcella
è un solo tubo centrale da corona ad asse ruota ruotato. La posa irraggiungibile o
singolare viene respinta. Il documento di partenza deve essere un telaio, non
un'assemblea. Per cambiare la posa o le dimensioni, rigenera il file CAD.

Sezioni ipotizzate OD × parete in mm: canotto anteriore 44 × 2, tubi di collegamento
38 × 1,2 e 44 × 1,5, bracci 14 × 1,5, tirante 12 × 1 e proxy forcella 28,6 × 1,2.
Corpi separati e non sgolati possono sovrapporsi. Nessun perno, snodo, cuscinetto,
finecorsa, ruota, cassone o giunto strutturale è modellato. Il fascicolo confronta
quote, volumi e riapertura dei corpi nativi e STEP; non certifica interferenze,
resistenza, cinematica sotto carico o idoneità alla costruzione.

Nel `plan.json` della stessa build, `bakfiets_frame_connectivity` collega i due
canotti e i due tubi di collegamento attraverso quattro riferimenti nominali
sulle mezzerie, in millimetri. Le chiavi di `members` sono i nomi dei corpi
verificati alla riapertura nel `validation.json`. I riferimenti descrivono il
sottografo fisso tra i due sterzi e rimangono uguali cambiando la posa.
Rinvio, forcella e cassone sono esclusi. I nodi condivisi rappresentano
coincidenza delle mezzerie, senza descrivere giunti fisici.

Il campo **additivo** `base_frame` (con `base_frame_shared_cad_bodies`) è il
grafo nominale del telaio base effettivamente risolto, prodotto dallo stesso
codice di `frame.connectivity`/`bikecraft connectivity`, carro proxy incluso:
a differenza del tandem, il cargo conserva l'intera bicicletta di base con la
propria ruota posteriore. Vale per il diamante e per lo step-through con tubi
aggiuntivi ancorati a membri modellati; un ospite astratto come `rear_axle`
resta un riferimento senza collegamento e gli ospiti non validi sono rifiutati
dal core. Nello step-through il tubo orizzontale non compare: nessun top tube
fantasma. I campi esistenti (`basis`, `anchors_mm`, `members`) sono invariati.
`Head_tube_PROXY` è l'unico corpo condiviso fra telaio base e sottografo dei
due sterzi; cassone e tirante non aggiungono membri né giunti. Un collegamento
nominale non è un giunto fisico né una prova di saldatura o resistenza.
`tests/test_bakfiets_base_frame.py` confronta le membership del grafo con
quelle dei corpi SolidCraft e FreeCAD. La
[matrice delle topologie speciali](special-topology-connectivity.md#formato-comune-nominal_graph)
elenca fixture, canali, formato e criteri #20 ancora aperti. La risposta
include `nominal_graph`, la vista comune composta dai sottografi risolti e dal
solo corpo condiviso `Head_tube_PROXY`.

Lo stesso sottografo, con il `base_frame` additivo, è restituito come
`frame_connectivity` da
`bikecraft bakfiets` senza `--build`, da MCP `project_bakfiets` e dal core
WASM. È disponibile anche se la posa dello sterzo non si risolve, perché
usa solo i riferimenti fissi. Il compilatore CAD usa gli stessi dati per
posizionare i tubi di collegamento e il canotto anteriore.

In Studio, apri **Collegamenti nominali** nel risultato cargo per leggere i
quattro membri e i loro riferimenti. Il dettaglio è inizialmente chiuso e
usa il risultato già calcolato. Durante una modifica conserva apertura e
focus sul riepilogo e sostituisce le righe precedenti con un avviso fino al
ricalcolo. I riferimenti fissi sono consultabili anche quando la posa dello
sterzo è irraggiungibile. Verificati tastiera, recupero e riapertura di uno
studio a 1366 e 390 CSS px e in reflow a 720 px. A zoom reale Chrome 200%
sono verificati dettaglio, focus e ricalcolo. Screen reader non provato.

### Documento portabile dello studio CAD

Il [documento di esempio](../../examples/bakfiets-study-document.json) riunisce un telaio, la configurazione completa normalizzata e la posa del manubrio esplicita. L'envelope versione 1 è distinto dai progetti telaio e assieme; il profilo CAD `nominal-long-john-v1` identifica lo studio nominale descritto sopra. Il caricamento rifiuta configurazioni incomplete, valori non validi e pose non risolte, senza sostituire valori mancanti con nuovi default.

```sh
bikecraft bakfiets-document-create examples/step-through-study.json --configuration examples/bakfiets-long-john-study.json --angle-deg 32 > studio-cargo.json
bikecraft bakfiets-document-load studio-cargo.json
bikecraft bakfiets-document-solve studio-cargo.json
bikecraft bakfiets-document-build studio-cargo.json
```

La variante nativa FreeCAD usa
`bikecraft freecad-build studio-cargo.json cargo.FCStd` oppure il tool MCP
`freecad_build` con il documento di studio. Il file contiene il telaio, i sette
tubi nominali alla posa salvata e, per il profilo con cassone, il corpo cavo
`bakfiets_bucket` con pareti e fondo dello spessore dichiarato. Il cassone usa
l'inviluppo neutro già risolto e resta fisso cambiando la posa dello sterzo.
I corpi restano separati e non attestano saldature, fissaggi o resistenza.
[Ambito e verifica FreeCAD](freecad-export.md).

In Studio, apri **Documento dello studio** nel dialogo cargo per aprire o salvare il file. Uno studio aperto conserva una copia separata del telaio; il CAD usa questa copia e la posa calcolata, senza modificare il progetto corrente o la sua cronologia. Se il progetto corrente cambia durante lo studio, riapri lo studio prima di continuare. Il lavoro CAD mantiene le limitazioni geometriche e costruttive sopra indicate.

### Cassone aperto nominale

Il [documento con cassone](../../examples/bakfiets-bucket-study-document.json)
usa il profilo aggiuntivo `nominal-long-john-bucket-v1` e dichiara
`bucket_wall_mm`: crea un corpo cavo, aperto superiormente, con pareti e
fondo di uguale spessore, collocato entro i limiti già risolti per il cassone.
Il vecchio profilo resta invariato. Esempio CLI:

```sh
bikecraft bakfiets-document-create examples/step-through-study.json \
  --configuration examples/bakfiets-long-john-study.json --angle-deg 32 \
  --bucket-wall-mm 5 > cargo-con-cassone.json
bikecraft bakfiets-document-build cargo-con-cassone.json
```

MCP `bakfiets_document_create` accetta `bucket_wall_mm` opzionale. Studio apre,
salva e costruisce questo profilo, conservandone lo spessore; il valore si
sceglie alla creazione tramite CLI o MCP. Il corpo non contiene fissaggi,
materiale, rinforzi o coperchio e non è verificato contro interferenze,
carichi o resistenza. Perni e giunti del rinvio restano schematici.

Il file salvato `examples/bakfiets-bucket-study-document.json` è letto anche da
`bikecraft project-connectivity` e da MCP `project_connectivity`: la prova
`tests/test_bakfiets_bucket.py` confronta CLI, MCP, core nativo e file riaperto
con `bakfiets-document-load`, e rifiuta un `kind` diverso. Il cassone non
amplia il grafo con membri propri: restano `basis`, `anchors_mm` e i quattro
`members` del sottografo tra i due sterzi, affiancati dal `base_frame`
additivo descritto sopra, senza cassone, rinvio o forcella come membri; il
traverso basso compare solo dentro `base_frame`, come tubo aggiuntivo
dichiarato del telaio base risolto. L'assenza è la limitazione dichiarata,
non una prova di scollegamento.

La fixture usa 670 × 520 × 340 mm e spessore 5 mm. A 0° e 32° i file nativi e
STEP sono riaperti e verificati; la lettura indipendente con FreeCAD 1.1.4
misura volume 5.695.000 mm³, verifica quattro pareti, fondo e cavità con
punti interni e conferma che il cassone rimane fisso nelle due pose. Per
ripetere, avendo generato le due cartelle di build `POSA0` e `POSA32`:

```sh
PYTHONHOME=/Applications/FreeCAD.app/Contents/Resources \
PYTHONPATH=/Applications/FreeCAD.app/Contents/Resources/lib:/Applications/FreeCAD.app/Contents/Resources/Mod \
/Applications/FreeCAD.app/Contents/Resources/bin/python \
  docs/harnesses/bakfiets-bucket-freecad.py POSA0 POSA32
```

Il controllo è una verifica geometrica circoscritta, non una prova di
fissaggio, sicurezza, tolleranze o costruibilità.

### Interfacce del tirante: profilo opt-in

Il profilo `nominal-long-john-tie-v1` aggiunge due occhi anulari parametrici
attorno ai centri che il solver restituisce per `input_pin_mm` e
`pose.fork_pin_mm`. È opt-in: i profili `nominal-long-john-v1` e
`nominal-long-john-bucket-v1` restano invariati.

Parametri espliciti del documento:

```json
{"pin_axis": [0, 0, 1], "outer_diameter_mm": 24,
 "bore_diameter_mm": 12, "width_mm": 8}
```

Il piano FreeCAD riusa il piano long-john e aggiunge:

- `bakfiets_tie_eye_input` e `bakfiets_tie_eye_output`, corpi anulari separati;
- i datum `tie_rod_input_center` e `tie_rod_output_center`, separati dai corpi;
- il tirante esistente `bakfiets_tie_rod` resta un corpo distinto.

Le fixture [`bakfiets-tie-interface-study.json`](../../examples/bakfiets-tie-interface-study.json)
e [`bakfiets-tie-interface-steered-study.json`](../../examples/bakfiets-tie-interface-steered-study.json)
verificano due pose: manubrio a 0° e a 25°. In entrambe il centro di ciascun
occhio coincide con il centro solver corrispondente, l'asse resta quello
dichiarato e lo STEP viene riaperto con 18 solidi (16 del long-john più 2 occhi).
Non si tratta di una verifica lungo tutta la corsa di sterzo né di un montaggio
commerciale: sono due campioni di posa.

Limiti: gli occhi sono elementi anulari semplificati, non cuscinetti, snodi
sferici, perni filettati o collegamenti fisici; non si deducono saldatura,
resistenza, interferenza, gioco, coassialità del perno o fabbricabilità. Il
profilo è host/CLI/MCP, non è un'operazione core/WASM.
