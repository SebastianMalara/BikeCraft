# CORE-04 — adapter nativi CLI, MCP e CAD

CLI e MCP usano il core Rust nativo per i calcoli di dominio e le anteprime lato host. CSV, `.bcad`, catalogo, archivio e I/O restano responsabilità degli host Python; SolidCraft resta un processo CAD separato. Il riferimento Python rimane disponibile per confronti e test. Vedi anche la [guida di sviluppo](../../README-BIKECRAFT.md).

## Avvio dal sorgente e compatibilità

Compila il processo nativo dalla radice del repository:

```sh
cargo build --release --locked -p bikecraft-core-cli
```

Il runtime cerca prima il percorso impostato in `BIKECRAFT_CORE_BINARY`, poi il binario incluso nel pacchetto, infine `target/release/bikecraft-core-cli` nel checkout. Verifica versione del contratto, identità del motore, versioni dei generatori e impronta del catalogo. Ogni invocazione è isolata e con tempo limitato. Se il binario è assente, non risponde o è incompatibile, il comando restituisce un errore esplicito: non passa automaticamente al solver Python.

`bikecraft core-run request.json` usa il motore nativo. Per riprodurre esplicitamente il riferimento Python usa `bikecraft core-run request.json --reference`; l'envelope indica l'identità effettiva del motore. `import.csv` è un'operazione host: usa il comando `bikecraft import-csv` o il riferimento esplicito, non il dispatcher nativo. Lo strumento MCP `core_execute` restituisce l’envelope completo con errori strutturati, versioni e ID richiesta; gli strumenti precedenti mantengono la forma delle risposte. `studio.preview` è un’estensione di presentazione dell’host nativo, dichiarata in `--capabilities`, separata dalle 11 operazioni di dominio.

## Wheel locale

Su macOS arm64, con Python 3.11 o successivo, Hatchling, gli strumenti Xcode da riga di comando e Rust 1.93 con il target `aarch64-apple-darwin`:

```sh
python scripts/build_macos_wheel.py --runtime-only --out-dir build/runtime-macos-arm64
python -m venv .venv-wheel
.venv-wheel/bin/python -m pip install build/runtime-macos-arm64/bikecraft-*-py3-none-macosx_11_0_arm64.whl
.venv-wheel/bin/bikecraft new
```

Su una macchina Linux aarch64 nativa, con checkout pulito, usa `scripts/build_linux_arm64_wheel.py` con le stesse opzioni. Il tag `py3-none-linux_aarch64` non dichiara compatibilità manylinux né una versione minima di glibc.

La wheel contiene CLI, MCP, core nativo e catalogo. Ogni build usa una cartella Cargo temporanea privata. Con `--runtime-only` compila da una copia del commit ed esclude i tre moduli Python di riferimento; `bikecraft/_native/runtime_build.json` registra commit, target e impronte, e `core-run --reference` restituisce `reference_unavailable`.

### Verifica CAD dalla wheel installata

Da una cartella esterna al checkout, con `solidcraft-cli` nel `PATH` o indicato con `BIKECRAFT_SOLIDCRAFT_CLI`:

```sh
cd /tmp
/percorso/ambiente-wheel/bin/python -I /percorso/BikeCraft/scripts/verify_installed_wheel.py \
  --report /percorso/esistente/installed-cad-report.json
```

La CLI installata costruisce un telaio strada e MCP stdio un assieme con cockpit drop. Il verificatore controlla le impronte degli artefatti, l’identità del motore incluso e gli esiti di riapertura nativa e STEP; un secondo processo MCP senza SolidCraft deve conservare il piano e lasciare il lavoro in errore senza file CAD. Il rapporto copre queste due geometrie.

`scripts/benchmark_wheel_footprint.py` confronta l’ingombro della wheel con quello della wheel Python di riferimento (`--help` per le opzioni).

## CAD e verifiche

Il compilatore CAD consuma geometria, profili e pose risolti dal core nativo; l'adapter traduce questi dati in comandi SolidCraft. Il campo additivo `study_proxies` espone i riferimenti e le sezioni semplificate del carro per evitare un secondo solver nell'adapter. I tubi catalogati, gli inviluppi di forcella/cockpit, le ruote e i proxy rimangono modelli di studio: non certificano saldature, sgolature, giochi, compatibilità o produzione.

Ogni build ha una cartella e una sessione isolate, con timeout. Conserva documento, piano, interfacce, misure e log. Prima della pubblicazione del risultato, controlla corpi chiusi, volumi dei tubi e ingombri di telaio, ruote e avantreno; esporta e riapre lo STEP, verifica unità millimetriche, numero e chiusura dei corpi, volumi e bounding box in coordinate globali. I datum astratti non sono entità STEP: la verifica dei riferimenti passa attraverso gli ingombri dei corpi associati e non sostituisce un controllo geometrico completo delle interfacce.

`manifest.json` registra versione del contratto, motore e generatori, impronta del catalogo, SHA-256 del binario nativo usato per il solve, documento e artefatti, più commit e stato sporco del checkout quando disponibili. Il commit con modifiche locali non identifica il contenuto esatto dei sorgenti: il manifest aiuta a tracciare gli input ma non garantisce una ricostruzione completa dell'ambiente o della build.

Le prove dedicate verificano gli errori e la corrispondenza geometrica anche con dati STEP malformati; con `BIKECRAFT_INTEGRATION=1` usano SolidCraft installato per costruire e riaprire modelli reali.

## Cambiare versione o tornare indietro

Conserva **ogni wheel con il suo SHA-256 e la revisione Git completa** in una cartella separata: due revisioni possono avere lo stesso nome. Prima di cambiare versione salva il progetto come JSON e conservane una copia immutata. Lo script seguente crea un ambiente nuovo senza toccare quello precedente:

```sh
python3 scripts/install_local_wheel.py /percorso/nuovo/bikecraft-VERSIONE-py3-none-PIATTAFORMA.whl \
  --sha256 HASH_SHA256_ATTESO --wheelhouse /percorso/wheelhouse \
  --destination /percorso/bikecraft-nuovo --project /percorso/progetto-salvato.json
```

La destinazione deve essere nuova. Lo script verifica una copia privata della wheel prima dell'installazione, usa solo dipendenze nella wheelhouse, controlla l'hash RECORD del core installato e lo avvia; con `--project` richiede che la normalizzazione non cambi il JSON. Solo dopo il successo scrive `BIKECRAFT-INSTALL-VERIFIED.json`. Non verifica la provenienza dell'hash né delle dipendenze e non garantisce la compatibilità di tutti i progetti. Per tornare indietro usa i comandi dell'ambiente precedente, senza `PYTHONPATH` né `BIKECRAFT_CORE_BINARY`; se quella versione rifiuta il progetto, conserva l'originale e non eliminare campi per forzare il downgrade.

Storico: le verifiche della wheel che avviavano lo Studio JavaScript, con le loro misure, sono descritte in questo file alla revisione `v1.6.1`.
