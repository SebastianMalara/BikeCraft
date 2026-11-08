# CORE-04 — adapter nativi CLI, MCP e CAD

L'incremento [#37](https://github.com/SebastianMalara/BikeCraft/issues/37) è implementato e si trova nella [PR #43](https://github.com/SebastianMalara/BikeCraft/pull/43), in revisione; il Worker di CORE-03 è integrato con [#42](https://github.com/SebastianMalara/BikeCraft/pull/42). CLI, MCP e server Studio usano il core Rust nativo per i calcoli di dominio e le anteprime lato host. Dopo il bootstrap, le modifiche interattive nello Studio usano il medesimo core compilato in WASM nel Worker. CSV, catalogo e I/O restano responsabilità degli host Python; SolidCraft resta un processo CAD separato. Il riferimento Python rimane disponibile per confronti e test.

## Avvio dal sorgente e compatibilità

Oltre alla preparazione degli [asset WASM](core-wasm-studio.md), occorre compilare il processo nativo dalla radice del repository:

```sh
cargo build --release --locked -p bikecraft-core-cli
```

Il runtime cerca prima il percorso impostato in `BIKECRAFT_CORE_BINARY`, poi il binario incluso nel pacchetto, infine `target/release/bikecraft-core-cli` nel checkout. Verifica versione del contratto, identità del motore, versioni dei generatori e impronta del catalogo. Ogni invocazione è isolata e con tempo limitato. Se il binario è assente, non risponde o è incompatibile, il comando restituisce un errore esplicito: non passa automaticamente al solver Python.

`bikecraft core-run request.json` usa il motore nativo. Per riprodurre esplicitamente il riferimento Python usa `bikecraft core-run request.json --reference`; l'envelope indica l'identità effettiva del motore. `import.csv` è un'operazione host: usa il comando `bikecraft import-csv` o il riferimento esplicito, non il dispatcher nativo. Lo strumento MCP `core_execute` restituisce l’envelope completo con errori strutturati, versioni e ID richiesta; gli strumenti precedenti mantengono la forma delle risposte. `studio.preview` è un’estensione di presentazione dell’host nativo, dichiarata in `--capabilities`, separata dalle 11 operazioni di dominio. Documenti e convenzioni v1 restano gli stessi; i testi diagnostici possono differire. Gli strumenti CLI e MCP di solve, trasformazione, confronto e disegno chiamano il core nativo. Lo Studio conserva l'interazione precedente; la variazione delle icone è soltanto grafica.

## Wheel locale per macOS arm64

Su macOS arm64, con Python 3.11 o successivo, Hatchling, gli strumenti Xcode da riga di comando, Rust 1.93 con i target `aarch64-apple-darwin` e `wasm32-unknown-unknown`, e `wasm-bindgen` 0.2.106:

```sh
python scripts/build_macos_wheel.py
python -m venv .venv-wheel
.venv-wheel/bin/python -m pip install dist/bikecraft-*-py3-none-macosx_11_0_arm64.whl
.venv-wheel/bin/bikecraft studio
```

Lo script compila dalla stessa revisione il core nativo e i moduli WASM in modalità release con `Cargo.lock`. Controlla architettura e versione minima dichiarata dal binario prima di creare la wheel. La wheel include anche il catalogo e gli asset Studio. Conservare la stessa revisione e le versioni degli strumenti di build per riprodurre l'artefatto. L'installazione usa le normali dipendenze Python, reperibili anche da una cache locale.

Studio richiede il server locale per il bootstrap. Dopo il caricamento, anteprima, modifica, apertura e salvataggio dei progetti possono funzionare senza rete nella scheda già aperta. La build CAD, il montaggio di riferimenti STEP e l’importazione di yoke richiedono `solidcraft-cli` esterno, individuato nel `PATH` o tramite `BIKECRAFT_SOLIDCRAFT_CLI`. Questo percorso copre la distribuzione locale su macOS arm64. Restano da verificare macOS Intel, Linux, Windows e la pubblicazione automatica.

## CAD e verifiche

Il compilatore CAD consuma geometria, profili e pose risolti dal core nativo; l'adapter traduce questi dati in comandi SolidCraft. Il campo additivo `study_proxies` espone i riferimenti e le sezioni semplificate del carro per evitare un secondo solver nell'adapter. I tubi catalogati, gli inviluppi di forcella/cockpit, le ruote e i proxy rimangono modelli di studio: non certificano saldature, sgolature, giochi, compatibilità o produzione.

Ogni build ha una cartella e una sessione isolate, con timeout. Conserva documento, piano, interfacce, misure e log. Prima della pubblicazione del risultato, controlla corpi chiusi, volumi dei tubi e ingombri di telaio, ruote e avantreno; esporta e riapre lo STEP, verifica unità millimetriche, numero e chiusura dei corpi, volumi e bounding box in coordinate globali. I datum astratti non sono entità STEP: la verifica dei riferimenti passa attraverso gli ingombri dei corpi associati e non sostituisce un controllo geometrico completo delle interfacce.

`manifest.json` registra versione del contratto, motore e generatori, impronta del catalogo, SHA-256 del binario nativo usato per il solve, documento e artefatti, più commit e stato sporco del checkout quando disponibili. Il commit con modifiche locali non identifica il contenuto esatto dei sorgenti: il manifest aiuta a tracciare gli input ma non garantisce una ricostruzione completa dell'ambiente o della build.

Le prove dedicate verificano gli errori e la corrispondenza geometrica anche con dati STEP malformati; con `BIKECRAFT_INTEGRATION=1` usano SolidCraft installato per costruire e riaprire modelli reali. Le misure di prestazione non includono automaticamente avvio, rendering o latenza percepita e non dimostrano guadagni senza un benchmark comparabile.
