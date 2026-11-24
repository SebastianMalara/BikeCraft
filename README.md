# BikeCraft — prototipo 0.1

[Repository](https://github.com/SebastianMalara/BikeCraft) · [Backlog e milestone](docs/planning/BACKLOG.md) · [Analisi BikeCAD](docs/research/BIKECAD.md)

[Avvio dello Studio e assieme Albarda](README-BIKECRAFT.md) · [Piano di copertura e specifiche](docs/specs/README.md)

BikeCraft è un prototipo di progettazione ciclistica con Studio web, core geometrico Rust/WASM, CLI e server MCP. Genera modelli SolidCraft, STEP e documenti nativi FreeCAD nei perimetri documentati. Offre preset strada, gravel e MTB rigida; la Nordest Albarda rimane un caso di regressione, non l’unico progetto supportato.

Il progetto precedente, con bici completa, cage e render, rimane in `Albarda/`. Questo prototipo è indipendente.

## Cosa funziona

- Studio con quote, blocchi, viste 2D e gruppi di controlli richiudibili. Ruote e avantreno generici con manubri flat/drop.
- [Sella e reggisella rigido/dropper](docs/specs/seating-assembly.md) parametrici, corsa e posizione, quote dal BB e profondità d’inserimento esplicita. Modelli di studio, disponibili anche in CAD/STEP.
- [Distinta, masse e baricentri](docs/specs/mass-bom.md) con fonti, quantità, varianti, limiti e dati mancanti espliciti. Report JSON/CSV legati alla revisione, senza ricavare il peso dai solidi generici.
- [Libreria riutilizzabile](docs/specs/component-library.md) con 12 preset generici per 11 famiglie: estrazione, revisione, applicazione esplicita e scambio JSON; le quote di montaggio restano nel progetto.
- Catalogo curato con **23 tubi Columbus** circolari e **5 schede componenti** Nordest, SEIDO, Ritchey, Bicycle Fabrication Supply e Paragon.
- Centerline da reach, stack, angoli e lunghezze; scelta e orientamento dei tubi; taglio del grezzo conservando la posizione del butting.
- Tubo orizzontale e obliquo cavi, con spessori variabili e transizioni lineari dichiarate. Non sono cilindri pieni.
- [Profili e curve personalizzati](docs/specs/advanced-tubing.md) per orizzontale, obliquo e piantone: tondi, ovali, rettangolari anche arrotondati e a goccia generica; rastremazione, stazioni di spessore, taglio e inversione del grezzo, orientamento e fino a tre pieghe. Editor su richiesta e sezione ispezionabile; i controlli geometrici di studio non certificano fabbricazione o assenza continua di auto-intersezioni.
- Piantone standard piegato, tubo sterzo, scatola movimento, foderi e un ingombro separato dello yoke. Questi elementi standard sono **proxy**, non disegni OEM; il piantone personalizzato usa invece il profilo cavo dichiarato.
- Generazione di `.solidcraft`, STEP, piano comandi, specifica e rapporti di verifica, in una **sessione MCP headless indipendente** per ogni build. [Aggiornamento da una revisione verificata](docs/specs/cad-revision-updates.md), con storia nativa conservata dove possibile e sostituzioni esplicite.
- Generazione diretta di `.FCStd` e STEP verificati in FreeCAD per telai tubolari, assiemi nominali e studi long-john e tandem supportati. [Setup FreeCAD, CLI e MCP](docs/specs/freecad-export.md)
- STEP diretto con OCP, senza FreeCAD né SolidCraft, dal dialogo Genera 3D e dagli studi tandem e cargo di Studio (`pip install "bikecraft[step-ocp]"`). [Backend STEP diretto](docs/specs/step-ocp.md)
- Specifiche versionate con migrazione legacy, confronto e provenienza per campo: [guida](docs/SPECIFICATIONS.md).
- Importazione CSV singola o multi-modello con [preset riutilizzabili](docs/IMPORT_PRESETS.md), unità per colonna e separatore decimale esplicito. Adatta a un export tabellare configurato di BikeCAD. Studio offre anche una [revisione delle quote supportate da file BCAD](docs/specs/bcad-import.md).
- [Carro generico opzionale](docs/specs/rear-triangle.md) con quattro foderi, piani forcellini separati dall’OLD e slider; modelli e distanze restano di studio e non certificano componenti reali. Le prove dedicate CAD, MCP e browser sono passate; i risultati della suite sono dettagliati nel rapporto di parità.
- Server MCP per agenti e CLI per l’uso manuale.
- Datum orientati per BB, sterzo, asse posteriore e reggisella; posizionamento rigido dei componenti con rotazione e offset. Vedere [contratto delle interfacce](docs/INTERFACES.md).

## Avvio

[Online](docs/deploy/online.md) esegue Studio nel browser con WebAssembly. [Self-hosted](docs/deploy/self-hosting.md) aggiunge CLI, MCP e generazione 3D/CAD e si avvia da archivio con `start.sh` o con Docker Compose.

L’archivio Self-hosted include il motore Rust e gli asset WASM. Richiede la versione CPython indicata nel nome dell’archivio. Docker Compose include anche Python. I risultati per macOS arm64 e Linux arm64/x86_64 sono nel [rapporto di installazione e ripristino](docs/deploy/selfhost-1.0-readiness.md).

Per lo sviluppo dal sorgente servono Python 3.11+ e il core Rust compilato. Le esportazioni SolidCraft usano `solidcraft-cli`. I comandi `freecad-build` e `freecad-step` usano un runtime Python FreeCAD locale. Per lo Studio compilare anche gli asset WASM seguendo la [guida di avvio](README-BIKECRAFT.md).

Per costruire il solo wheel con core nativo e WASM sono disponibili le note per [macOS Apple Silicon](docs/specs/core-native-adapters.md#wheel-locale-per-macos-arm64) o [Debian ARM64](docs/specs/core-native-adapters.md#wheel-locale-linux-aarch64). Il [riferimento Python](docs/specs/core-native-adapters.md#wheel-runtime-per-la-distribuzione-locale) resta riproducibile dal sorgente della stessa revisione.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -e '.[dev]'
cargo build --release --locked -p bikecraft-core-cli
.venv/bin/bikecraft catalog --kind tube
.venv/bin/bikecraft solve examples/albarda-m.json
.venv/bin/bikecraft interfaces examples/albarda-m.json
.venv/bin/bikecraft build examples/albarda-m.json
```

In questo workspace l’ambiente `.venv` è già installato. Con `uv` si può usare `uv pip install --python .venv/bin/python -e '.[dev]'` al posto di pip.

Ogni build salva anche `interfaces.json`, con i riferimenti geometrici e le relative assunzioni.

Ogni build crea una nuova cartella in `build/bikecraft/`, restituita dal comando. Aprire `frame.solidcraft` in SolidCraft. `build/demo-result.json` indica il risultato dimostrativo generato durante lo sviluppo.

L’esempio [Tubazioni avanzate](examples/advanced-tubing.json) si apre nello Studio e contiene un orizzontale ovale rastremato, un obliquo rettangolare arrotondato e un piantone a due pieghe; è stato verificato anche nel percorso browser–CAD–STEP. Le dimensioni sono illustrative.

Per cambiare geometria modificare il progetto e scegliere «Aggiorna 3D» da una generazione verificata, oppure generare da zero. La CLI usa `job-start modificato.json --from-job JOB_SORGENTE`. I profili locali nel file nativo sono fissati geometricamente; il file non contiene ancora un telaio interamente associativo governabile da un unico parametro SolidCraft. `Seat_OD`, `Seat_wall` e `Seat_bend_radius` sono parametri nativi locali. Non cambiare il raggio dopo aver sbloccato/modificato il percorso senza controllarne gli estremi.

Variabili opzionali:

- `BIKECRAFT_SOLIDCRAFT_CLI`: percorso dell’eseguibile, se non è nel PATH.
- `BIKECRAFT_OUTPUT_DIR`: cartella di output. La directory è configurata dall’host, non scelta attraverso un parametro MCP arbitrario.

## MCP

Avvio stdio dal checkout scelto: `PYTHONPATH="$PWD/src" .venv/bin/python -m bikecraft.server`. Per un client configurato, usare lo stesso percorso assoluto per interprete e sorgenti nel [modello MCP](docs/MCP.md); non si modificano configurazioni personali automaticamente.

Gli strumenti si scoprono con `tools/list`; il flusso del carro usa `project_rear_triangle`, `assembly_solve` e, per errori strutturati, `core_execute`. Esempi e limiti sono nella [guida MCP](docs/MCP.md).

Non è una modifica a SolidCraft e non richiede accesso al documento attualmente aperto. Il flusso è:

```text
Agente / CSV BikeCAD
        ↓
BikeCraft MCP → catalogo e provenienza → geometria e taglio tubi
        ↓
Piano CAD deterministico
        ↓
SolidCraft MCP headless → file nativo + STEP + verifica
```

## Catalogo e database

Fonte modificabile: `src/bikecraft/data/catalog.json`. Snapshot SQLite già pronto: `data/components-v0.2.sqlite`.

```sh
.venv/bin/bikecraft export-db build/components.sqlite
```

Tabelle: `manifest`, `components`, `sources`, `component_sources`, `dimensions`. Le dimensioni hanno unità esplicite; dettagli, condizioni e conflitti restano nei record JSON. Un export non sovrascrive un database esistente.

Esempio SQL:

```sql
SELECT c.id, d.value, d.unit
FROM components c JOIN dimensions d ON d.component_id=c.id
WHERE c.kind='tube' AND d.name='od' AND d.value>=35;
```

Per aggiungere componenti seguire [la procedura di cura del catalogo](docs/CATALOGO.md). Il catalogo Columbus originale non è redistribuito: è identificato da nome, pagina e SHA-256. Le schede web conservano URL e data di revisione.

## Verifiche

```sh
.venv/bin/python -m pytest -q
BIKECRAFT_INTEGRATION=1 .venv/bin/python -m pytest -q
.venv/bin/python scripts/mcp_smoke.py
```

I test controllano tagli e inversione del butting, volumi con un’integrazione indipendente, geometria e assetto, import CSV, protocollo MCP reale e — con l’opzione — due build SolidCraft, una delle quali con reach diverso, tubo invertito e piantone diritto. Il backend confronta i volumi CAD dei due tubi Columbus con quelli analitici, con tolleranza relativa dello 0,1%, e verifica che i corpi siano chiusi.

## Confini del prototipo

Non è ancora un configuratore completo come BikeCAD. Ruote, forcella e cockpit sono modelli generici; il vecchio assieme cage resta disponibile in `Albarda/`. Non esegue analisi strutturali, ottimizzazione del fitting o simulazione dello sterzo.

Le giunzioni sono sovrapposte e non sgolate. Nel percorso legacy lo yoke è un cilindro di ingombro; il carro generico opzionale usa piastre di studio, non forcellini vendor verificati. Nessuna geometria va confusa con un file pronto per costruire un telaio. Il materiale CAD è acciaio generico; il peso totale dei proxy non è una previsione del peso dell’Albarda.

Restano aperti sgolature, yoke e forcellini con geometria autorizzata, standard di montaggio, sterzo e verifiche delle interferenze di componenti reali. La politica degli agenti è in [docs/harnesses/frame-builder.md](docs/harnesses/frame-builder.md).
