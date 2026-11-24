# BikeCraft — prototipo 0.1

[Repository](https://github.com/SebastianMalara/BikeCraft) · [Backlog e milestone](docs/planning/BACKLOG.md) · [Analisi BikeCAD](docs/research/BIKECAD.md)

BikeCraft è un modulo Python e un server MCP per passare da geometria ciclistica e componenti documentati a un modello SolidCraft. Il caso iniziale è la **Nordest Albarda 3 M**, con una scelta **dimostrativa** di tubi Columbus: non è una ricostruzione dei tubi OEM Nordest.

Il CAD corrente MOOSE è in `Albarda/cad/master/`; i file di produzione sono in `Albarda/produzione/`. Questo modulo Python è indipendente.

Per usare Studio nel browser con WebAssembly, vedi [BikeCraft Online](docs/deploy/online.md). Per i comandi CLI e MCP e gli export CAD descritti in questa guida, vedi [Self-hosted](docs/deploy/self-hosting.md).

## Direzione architetturale approvata

La migrazione progressiva usa **bikecraft-core in Rust**, compilato nativamente e in **WebAssembly**, con **SolidCraft come backend CAD**. Il core nativo è integrato; CORE-03 porta calcoli e anteprima di Studio in un Worker locale ed è integrato con la [PR #42](https://github.com/SebastianMalara/BikeCraft/pull/42). CORE-04 porta CLI, MCP e geometria CAD sul core nativo ed è integrato con la [PR #43](https://github.com/SebastianMalara/BikeCraft/pull/43); il server Python mantiene bootstrap, import CSV e orchestrazione CAD. [Uso e prove del core nativo](docs/specs/core-rust-native.md) · [Compilazione e verifica WASM](docs/specs/core-wasm-studio.md) · [Adapter nativi](docs/specs/core-native-adapters.md). Proa è escluso dal piano attuale. [Architettura e prove di uscita](docs/specs/bikecraft-core.md) · [Epic #33](https://github.com/SebastianMalara/BikeCraft/issues/33).

## Studio 2D → SolidCraft

L’ispettore raggruppa **Geometria telaio**, **Tubi e costruzione**, **Ruote**, **Forcella e cockpit** e **Progetto** in sezioni apribili. Le modalità alternative e le quote calcolate si espandono su richiesta; selezionare una ruota o un componente apre il relativo gruppo. La [UX-SOP](docs/specs/studio-ux.md#sop-obbligatoria-per-ogni-modifica-di-studio) e il template delle PR guidano ogni nuova funzione.

Prima del primo avvio da sorgente, [compila il motore nativo](docs/specs/core-native-adapters.md#avvio-dal-sorgente-e-compatibilità) e gli [asset WASM](docs/specs/core-wasm-studio.md#compilazione-locale). Poi avvia `bikecraft studio` per un progetto personalizzato. Il comando **Nuovo progetto** offre basi modificabili Strada, Gravel e MTB rigida, con quote iniziali dichiarate come assunzioni. Puoi assegnare un nome, scegliere le quote pilotanti, bloccare singole quote o il telaio, salvare e riaprire il JSON ed esportare il disegno o il modello CAD.

L’orizzontale equivalente è la distanza orizzontale, alla sommità dello sterzo, fino alla retta che unisce il movimento alla sommità del piantone. Su un piantone curvo segue quindi la convenzione della corda. Il cambio di modalità conserva la geometria. Il file salva quote risolte, modalità e blocchi. Sono disponibili anche orizzontale equivalente/angolo del tubo orizzontale e front center/lunghezza sterzo. Il front center è la distanza orizzontale nel riferimento del telaio e questa modalità mantiene lo stack. L’angolo dell’orizzontale segue la linea tra sommità del piantone e giunzione superiore sullo sterzo.

Per il carro puoi pilotare lunghezza diretta o proiezione orizzontale. Per il movimento puoi scegliere BB drop o altezza da terra, calcolata includendo assetto e raggi delle due ruote. I blocchi impediscono anche modifiche indirette. Con il telaio bloccato si possono cambiare forcella e ruote per osservarne il nuovo assetto.

**Importa CSV** consente di caricare un file e il relativo preset JSON di mapping, selezionare il modello e controllare quote importate, assunzioni e avvisi prima di aprire il risultato. I preset sono nella cartella `examples/import-presets`.

```sh
bikecraft project-presets
bikecraft new --preset road --name "Strada personale" > strada.json
bikecraft studio strada.json
```

Gli strumenti MCP `project_presets`, `project_new` e `project_geometry` usano gli stessi preset e la stessa conversione dello Studio.

**Aggiungi forcella e cockpit** monta una forcella rigida generica, serie sterzo, distanziali, attacco e manubrio flat o drop. L’ispettore modifica lunghezza e angolo dell’attacco, diametri di serraggio, stack, larghezza, arretramento e rialzo del manubrio. I riferimenti di corona, asse e manubrio alimentano sia la vista laterale sia i solidi esportati. La vista Pianta carro resta dedicata al carro.

```sh
bikecraft front-end strada.json --changes '{"stem_length_mm":90,"handlebar_width_mm":680}' > strada-assieme.json
bikecraft studio strada-assieme.json
bikecraft assembly-build strada-assieme.json
```

Nel gruppo **Forcella e cockpit → Manubrio**, il selettore Flat/Drop mostra solo le quote della variante attiva. Le quote dell’altra variante restano salvate. **Pianta cockpit** mostra il manubrio, l’attacco e la serie sterzo nel piano XY: X avanti verso destra, Y a sinistra del ciclista verso l’alto. La vista richiede un avantreno montato ed è disponibile anche con `bikecraft draw assieme.json --view cockpit` e MCP `assembly_draw`.

Il drop generico usa larghezza centro-centro alle spalle superiori, reach massimo in X dalla mezzeria del morsetto, drop verticale in Z, flare come allargamento per unità di discesa e coda misurata all’indietro lungo X. Il profilo è una polilinea campionata da una semiellisse, esportata come ingombri cilindrici; non rappresenta una piega di tubo pronta per la produzione o un modello vendor.

Il campo opzionale `front_end` conserva i parametri nell’assieme. Il comando MCP `assembly_front_end` offre la stessa operazione. Su un telaio senza ruote, l’aggiunta crea due ruote generiche conservando diametro e altezza gomma: le altre quote sono assunte ed elencate negli avvisi. Diametri di serraggio, passaggio del cannotto nel tubo sterzo e battuta del mozzo sono verificati nominalmente. I componenti anteriori sono ingombri cilindrici pieni; profili costruttivi, interferenze, standard dei cuscinetti e rotazione dello sterzo restano da implementare. L’angolo attacco parte dalla perpendicolare all’asse sterzo; il rialzo del manubrio segue Z del telaio, la larghezza è la distanza trasversale tra estremità.


L'assieme Albarda include ruota anteriore e posteriore, ognuna con gomma, cerchio e mozzo. Nello Studio puoi selezionare una ruota, modificare le sue quote e salvarle con il progetto. La vista laterale, la pianta del carro e l'export SolidCraft/STEP derivano dagli stessi profili di rivoluzione.

```sh
bikecraft studio examples/albarda-custom-assembly.json
bikecraft assembly-solve examples/albarda-custom-assembly.json
bikecraft draw examples/albarda-custom-assembly.json --view top
bikecraft assembly-build examples/albarda-custom-assembly.json
```

Il documento di assieme usa `assembly_version: 1` e contiene una specifica telaio e le due istanze. Le quote delle gomme montate alimentano il solver senza riscrivere la specifica telaio. Il preset usa due gomme 29×2.2 con quote di studio e un mozzo anteriore da 100 mm assunto. Per quote gonfiate rilevate, registra il riferimento della misura. Il rapporto include punti di contatto, interasse e altezza BB a terra. I solidi semplificati coprono gomma, cerchio e mozzo e il rapporto CAD ne verifica dimensioni e posa. Raggi, freni e verifica completa delle interfacce della forcella sono incrementi successivi. [Piano di copertura](docs/specs/README.md) · [Issue #9](https://github.com/SebastianMalara/BikeCraft/issues/9)

Dalla radice del repository, nell’ambiente Python già configurato:

```sh
.venv/bin/bikecraft studio examples/albarda-custom-m.json
```

Apri **http://127.0.0.1:8769**. Trascina sterzo e asse posteriore nella vista laterale o immetti le quote. La pianta mostra il carro e l’inviluppo nominale della gomma. Puoi scegliere tubi a catalogo, salvare e riaprire un progetto JSON, esportare SVG e generare un file SolidCraft e uno STEP. Il cambio di codice tubo nell’editor riparte da taglio iniziale zero. Per intervenire su taglio e orientamento modifica le assegnazioni nel JSON.

```sh
.venv/bin/bikecraft draw examples/albarda-custom-m.json --view top > carro.svg
.venv/bin/bikecraft build examples/albarda-custom-m.json
.venv/bin/bikecraft-mcp
```

Studio, CLI e MCP condividono lo schema e il calcolo geometrico. L’editor usa HTML, SVG e JavaScript senza dipendenze web o connessioni esterne. La generazione richiede SolidCraft CLI e scrive i file in una sessione CAD isolata. Gli strumenti MCP `frame_draw`, `frame_plan`, `frame_build` e `document_build` permettono lo stesso flusso da un agente.

Il preset Albarda Custom M usa 88 mm di BB drop, 426 mm di carro, due foderi curvi senza yoke, piantone curvo con foro di studio da 31,6 mm, scatola con inviluppo T47-68 e due tubi Spirit HSS da catalogo. Il modello geometrico serve per iterare sulla disposizione dei tubi. Forcellini, sgolature, filettatura, ovalizzazioni, guide, attacchi e interferenze con i componenti reali richiedono un incremento di modellazione.

L’interfaccia è un’implementazione indipendente. Il flusso di riferimento è stato ricavato dalla guida pubblica di BikeCAD e dall’osservazione della sua finestra. Le quote dei tubi provengono dal catalogo Columbus, con riferimenti di pagina. Il codice originale BikeCraft è distribuito con doppia licenza MIT OR Apache-2.0. Le condizioni di cataloghi, modelli, font e dipendenze sono descritte nell’[inventario delle licenze](docs/deploy/licenses.md).

## Cosa funziona

- Catalogo curato con **23 tubi Columbus** circolari (Spirit HSS, Zona, 29’r, Cromor) e **5 schede componenti** Nordest, SEIDO, Ritchey, Bicycle Fabrication Supply e Paragon.
- Centerline da reach, stack, angoli e lunghezze; scelta e orientamento dei tubi; taglio del grezzo conservando la posizione del butting.
- Tubo orizzontale e obliquo cavi, con spessori variabili e transizioni lineari dichiarate. Non sono cilindri pieni.
- Piantone piegato, tubo sterzo, scatola movimento, foderi e un ingombro separato dello yoke. Questi elementi sono **proxy**, non disegni OEM.
- Generazione di `.solidcraft`, STEP, piano comandi, specifica e rapporti di verifica, in una **sessione MCP headless indipendente** per ogni build.
- Specifiche versionate con migrazione legacy, confronto e provenienza per campo: [guida](docs/SPECIFICATIONS.md).
- Importazione CSV singola o multi-modello con [preset riutilizzabili](docs/IMPORT_PRESETS.md), unità per colonna e separatore decimale esplicito. Adatta a un export tabellare configurato di BikeCAD; non legge direttamente `.bcad`.
- [Carro generico opzionale](docs/specs/rear-triangle.md) con quattro foderi, piani forcellini separati dall’OLD e slider; modelli e distanze restano di studio e non certificano componenti reali. Le prove dedicate CAD, MCP e browser sono passate; i risultati della suite sono dettagliati nel rapporto di parità.
- Server MCP per agenti e CLI per l’uso manuale.
- Datum orientati per BB, sterzo, asse posteriore e reggisella; posizionamento rigido dei componenti con rotazione e offset. Vedere [contratto delle interfacce](docs/INTERFACES.md).

## Avvio

Richiede Python 3.11+ e `solidcraft-cli` installato per costruire il CAD. Catalogo e calcolo geometrico funzionano anche senza SolidCraft.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -e '.[dev]'
.venv/bin/bikecraft catalog --kind tube
.venv/bin/bikecraft solve examples/albarda-m.json
.venv/bin/bikecraft interfaces examples/albarda-m.json
.venv/bin/bikecraft build examples/albarda-m.json
```

In questo workspace l’ambiente `.venv` è già installato. Con `uv` si può usare `uv pip install --python .venv/bin/python -e '.[dev]'` al posto di pip.

Ogni build salva anche `interfaces.json`, con i riferimenti geometrici e le relative assunzioni.

Ogni build crea una nuova cartella in `build/bikecraft/`, restituita dal comando. Aprire `frame.solidcraft` in SolidCraft. `build/demo-result.json` indica il risultato dimostrativo generato durante lo sviluppo.

Per cambiare geometria modificare il JSON e rigenerare. I profili locali nel file nativo sono fissati geometricamente; il file non contiene ancora un telaio interamente associativo governabile da un unico parametro SolidCraft. `Seat_OD`, `Seat_wall` e `Seat_bend_radius` sono parametri nativi locali. Non cambiare il raggio dopo aver sbloccato/modificato il percorso senza controllarne gli estremi.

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

Non è ancora un configuratore completo come BikeCAD. Genera ruote semplificate e ingombri parametrici di forcella rigida, serie sterzo e cockpit flat. Il CAD MOOSE è un progetto separato. Non esegue analisi strutturali, ottimizzazione del fitting o simulazione dello sterzo.

Le giunzioni sono sovrapposte e non sgolate. Nel percorso legacy lo yoke è un cilindro di ingombro; il carro generico opzionale usa piastre di studio, non forcellini vendor verificati. Nessuna geometria va confusa con un file pronto per costruire un telaio. Il materiale CAD è acciaio generico; il peso totale dei proxy non è una previsione del peso dell’Albarda.

Restano aperti sgolature, yoke e forcellini con geometria autorizzata, standard di montaggio, sterzo e verifiche delle interferenze di componenti reali. La politica degli agenti è in [docs/harnesses/frame-builder.md](docs/harnesses/frame-builder.md).


## Contratto per il core condiviso

Il contratto JSON v1 descrive le operazioni già consegnate. `bikecraft core-schema` esporta gli schemi; `bikecraft core-run request.json` usa il motore nativo e `bikecraft core-run request.json --reference` seleziona esplicitamente il riferimento Python. Le fixture, le prove indipendenti e il benchmark separato di solve, preview e CAD preparano il confronto con Rust e WebAssembly. [Contratto e comandi](docs/specs/core-contract-v1.md) · [Roadmap del core](docs/specs/bikecraft-core.md)

Studio usa il core WASM nel Worker dopo il bootstrap. Per compilare gli asset locali prima di avviare Studio, segui le [istruzioni CORE-03](docs/specs/core-wasm-studio.md); la distribuzione e il primo avvio offline restano nell’ambito CORE-05.
