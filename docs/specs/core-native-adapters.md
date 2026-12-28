# CORE-04 — adapter nativi CLI, MCP e CAD

Le procedure che avviano `bikecraft studio` descrivono lo Studio JavaScript storico. Per CLI e MCP attuali, vedi la [guida di sviluppo](../../README-BIKECRAFT.md). Per compilare la versione Online, usa le [istruzioni di distribuzione](../deploy/online.md).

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
python scripts/build_macos_wheel.py --runtime-only --out-dir build/runtime-macos-arm64
python -m venv .venv-wheel
.venv-wheel/bin/python -m pip install build/runtime-macos-arm64/bikecraft-*-py3-none-macosx_11_0_arm64.whl
.venv-wheel/bin/bikecraft studio
```

Lo script compila dalla stessa revisione il core nativo e i moduli WASM in modalità release con `Cargo.lock`. Ogni build della wheel usa una cartella Cargo temporanea privata, anche se `CARGO_TARGET_DIR` è impostato. Così un’altra build in un checkout separato non può sostituire i file da impacchettare. Le compilazioni da sorgente al di fuori di questo script mantengono la configurazione Cargo abituale. Controlla architettura e versione minima dichiarata dal binario prima di creare la wheel. La wheel include anche il catalogo e gli asset Studio. Conservare la stessa revisione e le versioni degli strumenti di build per riprodurre l'artefatto. L'installazione usa le normali dipendenze Python, reperibili anche da una cache locale.

Studio richiede il server locale per il bootstrap. Dopo il caricamento, anteprima, modifica, apertura e salvataggio dei progetti possono funzionare senza rete nella scheda già aperta. La build CAD, il montaggio di riferimenti STEP e l’importazione di yoke richiedono `solidcraft-cli` esterno, individuato nel `PATH` o tramite `BIKECRAFT_SOLIDCRAFT_CLI`. Questa procedura copre macOS arm64. Debian 13 ARM64 ha una procedura separata. Restano da verificare macOS Intel, Windows, altre distribuzioni e la pubblicazione automatica.

Nella wheel installata, BikeCraft confronta il binario incluso e i quattro
file del runtime WebAssembly con le impronte SHA-256 del `RECORD` della
distribuzione. Un binario mancante o sostituito viene rifiutato prima
dell’esecuzione. Un asset alterato produce l’errore di caricamento di Studio e
può essere ricaricato con **Riprova** dopo il ripristino della wheel. Il controllo
non aggiunge richieste dal browser. Il checkout e un binario selezionato
esplicitamente con `BIKECRAFT_CORE_BINARY` conservano il comportamento esistente.
Le impronte rilevano sostituzioni rispetto alla wheel installata. La provenienza
comune dei file al momento della creazione dipende dalla build della wheel.

### Verifica di Studio, CLI e MCP dalla wheel installata

Usa l’interprete dell’ambiente in cui hai installato la wheel. Da una cartella
fuori dal checkout, con Node.js e Playwright disponibili, esegui:

```sh
cd /tmp
NODE_PATH=/percorso/node_modules BIKECRAFT_BROWSER_CHANNEL=chrome \
  /percorso/ambiente-wheel/bin/python -I /percorso/BikeCraft/scripts/verify_installed_wheel.py \
  --report /percorso/esistente/installed-wheel-report.json
```

Lo script avvia Studio dal pacchetto installato su una porta locale libera e
riusa la prova di recupero del Worker. Dopo il bootstrap il browser lavora
senza rete, modifica un progetto, salva il JSON e lo riapre. Lo stesso JSON
passa a `bikecraft core-run` e al server `bikecraft-mcp` via stdio, con
l’operazione `studio.preview`. Le due risposte native devono coincidere.
Il documento, il reach, lo stack e l’interasse vengono confrontati anche
con l’anteprima del Worker. Il rapporto riporta le misure e le impronte del
documento e del catalogo. L'opzione `--report` salva il JSON completo solo al
termine della verifica, con le impronte SHA-256 del binario nativo e dei quattro
file WASM installati e i limiti espliciti dei confronti.

La verifica ripete il confronto CLI/MCP anche per tre progetti precedenti
e per un file `.bcad` e un CSV: gli importatori host forniscono lo stesso documento
alla CLI e a MCP; il browser confronta il documento e le tre misure sopra.
Il preset MCP del CSV usa una cartella temporanea isolata. Il rapporto
indica i singoli casi verificati, non la compatibilità di ogni progetto.

Per la fixture strada riaperta, la CLI `miter`, lo strumento MCP `frame_miter`
e il core WASM nel browser esportano inoltre lo stesso PDF A4 per il giunto
`top_head`: la prova confronta i byte e i metadati di sorgente, destinazione ed
export restituiti da MCP e WASM. Un nome di giunto non valido viene rifiutato
da tutti e tre; i meccanismi e i messaggi di errore possono differire. Questa
prova non copre tutti i giunti, formati o progetti.

La stessa verifica scambia una condivisione cifrata locale tra la CLI installata,
Studio offline e gli strumenti MCP nominati: CLI verso Studio e MCP, Studio
verso CLI e MCP, MCP verso CLI. Controlla anche il rifiuto di chiavi errate e
file alterati in Studio e MCP. Il rapporto contiene solo gli esiti, non chiavi
o file cifrati; i file temporanei sono eliminati al termine della verifica.

Questa prova usa il binario incluso nella wheel. Il confronto delle altre
operazioni e viste rimane
nel [test di parità WASM](core-wasm-studio.md#verifica-e-misure).

### Verifica CAD dalla wheel installata

Da una cartella esterna al checkout, usa la stessa installazione in ambiente
isolato. Occorre `solidcraft-cli` nel `PATH` o indicato con
`BIKECRAFT_SOLIDCRAFT_CLI`. La prova CAD è separata dal replay nel browser.

```sh
cd /tmp
/percorso/ambiente-wheel/bin/python -I /percorso/BikeCraft/scripts/verify_installed_wheel.py \
  --cad-only --report /percorso/esistente/installed-cad-report.json
```

La CLI installata costruisce un telaio strada e MCP stdio costruisce un
assieme con cockpit drop. Il verificatore controlla le impronte degli
artefatti, l’identità del motore incluso e gli esiti di riapertura nativa e
STEP. Un secondo processo MCP senza SolidCraft deve indicare dove è stato
conservato il piano e lasciare il lavoro in stato di errore senza file CAD.
Se il manifesto dichiara l’esclusione dei tre moduli Python di riferimento,
la prova ne verifica l’assenza nei file installati e nel RECORD.
Il rapporto copre queste due geometrie e registra l’impronta del backend
SolidCraft effettivamente usato.

### Confronto dell’ingombro della wheel

Dallo stesso checkout, crea la wheel Python di riferimento senza il runtime
compilato e la wheel locale macOS arm64:

```sh
env -u HATCH_BUILD_HOOK_ENABLE_CUSTOM -u BIKECRAFT_WHEEL_RUNTIME \
  python -m hatchling build -t wheel -d build/footprint/reference
python scripts/build_macos_wheel.py --out-dir build/footprint/runtime
python -m venv build/footprint/reference-venv
python -m venv build/footprint/runtime-venv
build/footprint/reference-venv/bin/python -m pip install build/footprint/reference/*.whl
build/footprint/runtime-venv/bin/python -m pip install build/footprint/runtime/*.whl
python scripts/benchmark_wheel_footprint.py \
  --reference-wheel build/footprint/reference/*.whl \
  --reference-python build/footprint/reference-venv/bin/python \
  --runtime-wheel build/footprint/runtime/*.whl \
  --runtime-python build/footprint/runtime-venv/bin/python \
  > build/footprint/report.json
```

Lo script confronta byte e impronte degli archivi, verifica i file installati
contro le rispettive wheel e controlla che i file comuni sotto `bikecraft`
siano identici. Le sole aggiunte al pacchetto devono essere il core nativo e
le quattro risorse WebAssembly. Per confermare quale motore viene usato,
risolve la stessa fixture strada con `core-run --reference` nella wheel
Python e `core-run` nella wheel macOS, confrontando catalogo e interasse.

L’ingombro installato è la somma dei byte logici dei file del pacchetto
`bikecraft`. Esclude dipendenze, bytecode Python e allocazione del file
system. La wheel Python è il controllo per il motore di riferimento. I due
pacchetti conservano lo stesso codice Python e la wheel Python non fornisce
lo Studio offline completo. Questo confronto non misura l’effetto di una
futura rimozione del riferimento né la latenza dell’interfaccia.

Su macOS 26.6.2 arm64, con Python 3.12.13 e due installazioni pulite da
`96db40d978dae6869e0bb8300a334b2ca4d48a6d`, la wheel di riferimento misura
2.552.796 byte compressi e 8.398.628 byte installati. La wheel con runtime
misura 11.370.829 byte compressi e 31.864.760 byte installati. Il runtime
aggiunge 8.818.033 byte all’archivio e 23.466.132 byte installati. I due solve
riportano lo stesso catalogo e un interasse di 983,828889485799 mm.

## CAD e verifiche

Il compilatore CAD consuma geometria, profili e pose risolti dal core nativo; l'adapter traduce questi dati in comandi SolidCraft. Il campo additivo `study_proxies` espone i riferimenti e le sezioni semplificate del carro per evitare un secondo solver nell'adapter. I tubi catalogati, gli inviluppi di forcella/cockpit, le ruote e i proxy rimangono modelli di studio: non certificano saldature, sgolature, giochi, compatibilità o produzione.

Ogni build ha una cartella e una sessione isolate, con timeout. Conserva documento, piano, interfacce, misure e log. Prima della pubblicazione del risultato, controlla corpi chiusi, volumi dei tubi e ingombri di telaio, ruote e avantreno; esporta e riapre lo STEP, verifica unità millimetriche, numero e chiusura dei corpi, volumi e bounding box in coordinate globali. I datum astratti non sono entità STEP: la verifica dei riferimenti passa attraverso gli ingombri dei corpi associati e non sostituisce un controllo geometrico completo delle interfacce.

`manifest.json` registra versione del contratto, motore e generatori, impronta del catalogo, SHA-256 del binario nativo usato per il solve, documento e artefatti, più commit e stato sporco del checkout quando disponibili. Il commit con modifiche locali non identifica il contenuto esatto dei sorgenti: il manifest aiuta a tracciare gli input ma non garantisce una ricostruzione completa dell'ambiente o della build.

Le prove dedicate verificano gli errori e la corrispondenza geometrica anche con dati STEP malformati; con `BIKECRAFT_INTEGRATION=1` usano SolidCraft installato per costruire e riaprire modelli reali. Le misure di prestazione non includono automaticamente avvio, rendering o latenza percepita e non dimostrano guadagni senza un benchmark comparabile.

### Conservare una wheel e tornare a una versione precedente

Conserva **ogni wheel con il suo SHA-256 e la revisione Git completa** in una
cartella separata. Due revisioni possono avere lo stesso nome e la stessa
versione Python `0.1.0`: il nome non identifica il contenuto. Per una build
locale registra anche `git status --short`, piattaforma, Python, Rust,
`wasm-bindgen`, Hatchling e `Cargo.lock`. Un checkout modificato richiede di
conservare anche il diff; l'hash identifica il file, ma non ne dimostra da solo
la provenienza. Non sostituire separatamente il binario nativo o i file WASM.

Prima di cambiare versione salva il progetto come JSON e conserva una copia
immutata. Conserva le wheel in cartelle distinte e crea un ambiente separato
per ciascuna revisione.

Per preparare la nuova versione offline su macOS arm64 o Linux aarch64,
usa lo script seguente con Python 3.11 o successivo. Scegli la wheel della
piattaforma corrente e una wheelhouse di dipendenze adatta al suo Python.
L'hash atteso deve provenire da una fonte affidabile.

```sh
python3 scripts/install_local_wheel.py /percorso/nuovo/bikecraft-0.1.0-py3-none-macosx_11_0_arm64.whl \
  --sha256 HASH_SHA256_ATTESO --wheelhouse /percorso/wheelhouse \
  --destination /percorso/bikecraft-nuovo --project /percorso/progetto-salvato.json
```

Su Linux aarch64 passa il file con tag `py3-none-linux_aarch64`.

La destinazione deve essere nuova. Lo script verifica una copia privata della
wheel prima dell'installazione, usa solo dipendenze nella wheelhouse e controlla
gli hash RECORD del core e dei quattro asset WASM installati, poi avvia il core.
Se fornisci `--project`, normalizza in memoria una copia del JSON e richiede
che il contenuto resti uguale; l'originale non viene scritto. Una migrazione
che modifica il JSON richiede una verifica separata. Solo dopo il successo viene
scritto `BIKECRAFT-INSTALL-VERIFIED.json` nel nuovo ambiente. Un errore può
lasciare un ambiente incompleto, senza marcatore: usa un'altra destinazione o
rimuovi quello incompleto dopo averlo controllato. L'ambiente precedente non
viene cambiato. Lo script non sceglie automaticamente la versione da avviare;
per tornare indietro usa il comando dell'ambiente precedente. Non verifica la
provenienza dell'hash né delle dipendenze della wheelhouse, e non garantisce
la compatibilità di tutti i progetti o la build CAD.

In alternativa, prepara manualmente due ambienti separati:

```sh
PYTHON312=/percorso/a/python3.12
NEW_WHEEL=/percorso/nuovo/bikecraft-0.1.0-py3-none-macosx_11_0_arm64.whl
OLD_WHEEL=/percorso/precedente/bikecraft-0.1.0-py3-none-macosx_11_0_arm64.whl
shasum -a 256 "$NEW_WHEEL" "$OLD_WHEEL"
"$PYTHON312" -m venv /percorso/bikecraft-nuovo
"$PYTHON312" -m venv /percorso/bikecraft-precedente
/percorso/bikecraft-nuovo/bin/python -m pip install "$NEW_WHEEL"
/percorso/bikecraft-precedente/bin/python -m pip install "$OLD_WHEEL"
```

Confronta gli hash con quelli registrati **prima** dell'installazione. Per
un'installazione offline prepara prima una raccolta locale delle dipendenze
compatibili e aggiungi `--no-index --find-links /percorso/wheelhouse` ai due
comandi `pip install`. Le dipendenze non sono incorporate nella wheel.

Per la prova usa una directory fuori dal checkout e disattiva gli override del
core: altrimenti `PYTHONPATH` o `BIKECRAFT_CORE_BINARY` potrebbero selezionare
codice diverso da quello della wheel. Non sovrascrivere il progetto originale:

```sh
cd /tmp
env -u PYTHONPATH -u BIKECRAFT_CORE_BINARY \
  /percorso/bikecraft-precedente/bin/bikecraft normalize /percorso/progetto-salvato.json \
  > /percorso/progetto-verifica-precedente.json
```

Se la normalizzazione riesce, confronta il JSON risultante con il progetto
salvato e controlla le quote importanti. Avvia la versione desiderata con
`env -u PYTHONPATH -u BIKECRAFT_CORE_BINARY /percorso/bikecraft-precedente/bin/bikecraft studio`;
per tornare alla nuova usa il comando dell'altro ambiente. Chiudi e ricarica la
scheda Studio dopo il cambio, così il Worker non conserva il WASM della sessione
precedente. Preferenze e archivi del browser sono separati dal JSON del progetto.
Se la versione precedente rifiuta il progetto o la normalizzazione cambia dati
necessari, conserva l'originale e riapri l'ambiente nuovo: non eliminare campi
per forzare il downgrade senza una migrazione verificata.

Per confrontare il riferimento Python **della wheel selezionata**, prepara una
richiesta di contratto v1 `request.json` con `operation: "frame.solve"` e il
progetto in `payload.document`, poi esegui, sempre fuori dal checkout:

```sh
env -u PYTHONPATH -u BIKECRAFT_CORE_BINARY \
  /percorso/bikecraft-precedente/bin/bikecraft core-run /percorso/request.json --reference
```

Se il modulo di riferimento manca, `core-run --reference` restituisce un
errore JSON `reference_unavailable` con codice di uscita 2. Per ripetere
il confronto usare un checkout sorgente della stessa revisione.

Senza `--reference` lo stesso comando usa il core nativo incluso; controlla
`engine.id` nella risposta. Il riferimento è un percorso di confronto esplicito,
non un fallback automatico né una garanzia che tutte le operazioni native siano
supportate.

**Test locale circoscritto.** Su macOS arm64 con Python 3.12 sono stati usati
due ambienti già installati separati: wheel da `af5215ca52c06955407b18c9170b36a3ce154a8f` (SHA-256
`14ce4cd2766815bcc5f1ee33fd8c1494dab051c0db3b50aafb6250069158f89d`) e
wheel da `162848ddfb7dbd73fafd7d140297afe462549635`, cioè `2b3d83e` più il commit di packaging (SHA-256
`7b9b97bc04b745ac930826ccad982da2484224119f35516dcbeeba90a4b98c7e`).
Il JSON v1 di un nuovo telaio strada creato con la prima wheel (nome
`Rollback witness`, reach 385 mm, stack 555 mm; SHA-256 del file
`c69e85b21349b37b2480aeeb65bc400998e569d72721c4fc86c7c0a043d44f24`) è stato
normalizzato dalla seconda senza differenze nel contenuto JSON. I solve nativi
di entrambe e il riferimento Python della seconda hanno restituito, per quel
solo esempio, interasse `983.828889485799 mm` e lo stesso hash del catalogo.
In entrambi gli ambienti i byte del core nativo, dei due WASM e dei relativi
file JavaScript corrispondevano alla rispettiva wheel. Questa prova non ha
esercitato il Worker nel browser durante il rollback e non dimostra compatibilità
retroattiva per documenti con funzioni o schemi introdotti successivamente.

### Wheel locale Linux aarch64

Su una macchina Linux **aarch64 nativa**, con checkout Git pulito del commit
scelto, preparare Python 3.11 o 3.12, `hatchling`, Rust/Cargo, linker e libc
GNU di sviluppo, i target Rust `aarch64-unknown-linux-gnu` e
`wasm32-unknown-unknown`, e `wasm-bindgen` CLI **0.2.106**. Installare prima
le dipendenze e gli strumenti nella macchina isolata. Se si usa una cache,
verificare che includa le dipendenze Python compatibili con Linux aarch64.

```sh
rustup target add aarch64-unknown-linux-gnu wasm32-unknown-unknown
python -m venv /tmp/bikecraft-linux-builder
/tmp/bikecraft-linux-builder/bin/python -m pip install hatchling
BIKECRAFT_WASM_BINDGEN=/percorso/wasm-bindgen \
  /tmp/bikecraft-linux-builder/bin/python scripts/build_linux_arm64_wheel.py \
  --runtime-only --out-dir /tmp/bikecraft-linux-runtime
sha256sum /tmp/bikecraft-linux-runtime/*.whl
```

Il builder verifica host e intestazione ELF e usa output Cargo privati.
La variante runtime richiede un checkout pulito e compila da una copia del
commit. La variante standard verifica che il checkout rimanga pulito e che
il commit resti invariato fino alla pubblicazione della wheel.
Il tag è `py3-none-linux_aarch64`: non dichiara compatibilità manylinux né una
versione minima universale di glibc. Usare l'ambiente Linux di destinazione o
uno compatibile; le dipendenze e librerie di sistema restano da verificare.

Per un controllo locale ripetibile, creare un secondo venv pulito e installare
la wheel con le dipendenze presenti in una wheelhouse locale, quindi eseguire
lo stesso verificatore installato (servono Node 22, Playwright e Chromium locali):

```sh
python -m venv /tmp/bikecraft-linux-check
/tmp/bikecraft-linux-check/bin/python -m pip install --no-index \
  --find-links /percorso/wheelhouse /tmp/bikecraft-linux-runtime/*.whl
/tmp/bikecraft-linux-check/bin/python -m pip check
NODE_PATH=/percorso/node_modules PLAYWRIGHT_BROWSERS_PATH=/percorso/browser \
  /tmp/bikecraft-linux-check/bin/python -I scripts/verify_installed_wheel.py \
  --report /tmp/bikecraft-linux-report.json
```

Questa procedura costruisce un candidato locale; la verifica reale su Debian,
le sue librerie e le dipendenze nella wheelhouse è necessaria prima di
attribuire supporto a quella piattaforma.

### Wheel runtime per la distribuzione locale

La distribuzione locale usa la wheel prodotta con
`--runtime-only --out-dir CARTELLA`. Usare una cartella nuova per ogni
piattaforma e revisione. Per riprodurre il riferimento e il rollback
conservare separatamente il checkout o la wheel costruita senza
`--runtime-only`. Installare le due varianti in ambienti distinti.

La variante parte da un checkout pulito e usa una copia del commit
per compilare il nativo e i due moduli WebAssembly nello stesso
albero, con output Cargo privato. Dal pacchetto runtime sono
esclusi `reference_engine.py`, `_reference_geometry.py` e
`_reference_assembly.py`.
Rimangono gli adattatori Python per CLI e MCP, il server locale di Studio,
gli importatori `.bcad` e CSV, il catalogo, l’archivio, l’I/O e l’orchestrazione
del CAD. Restano anche i modelli, la validazione e gli helper condivisi.
Il solve nativo e quello nel browser usano il core Rust. SolidCraft resta
una dipendenza esterna. La wheel ha lo stesso nome e tag della variante
standard. Scegliere per SHA-256 e tenere le varianti separate anche nelle cache.

Il manifesto `bikecraft/_native/runtime_build.json` contiene il
commit completo, il target, la versione, gli hash dei cinque
file nativi/WASM e quelli dei sorgenti Python esclusi. Il
`build_id` è lo SHA-256 degli altri campi in JSON UTF-8, con chiavi
ordinate e separatori `,` e `:` senza spazi. Il builder verifica
il contenuto della wheel prima di pubblicarla e rifiuta la
sovrascrittura. Il manifesto è incluso nel RECORD della wheel.

Una futura distribuzione separata del riferimento dovrà confrontare
questo identificativo completo con quello atteso prima di eseguire
il solver. La variante corrente usa il checkout corrispondente per
`core-run --reference` e restituisce `reference_unavailable` se il
modulo manca.

Le due wheel verificate provengono da `1d3b1ebaf29055ffc7316fad66a92b5b3171cdee`.

| Ambiente della prova installata | SHA-256 wheel | Build ID |
| --- | --- | --- |
| macOS arm64, Python 3.11 | `ba49625d7bab3f10e9ff126c702ec71f3d1722b890df7a948dbac8cec5319d4c` | `f266764141fd2a3ee349c558bef2849b4732091c8ffc2e814edd7d3885bd105c` |
| Debian 13 ARM64, Python 3.13 | `d4ce16fd5c048aced29739b66bea1ea8bab50698e18001968cd6c52e81c8c9f5` | `b700cd6d0ec166b30f88073664731d03539d5a321ac1687f39c17ca4a742e91a` |

Entrambe contengono i cinque asset dello stesso commit, escludono i tre
moduli di riferimento e passano modifica, salvataggio e riapertura offline
in Studio, confronto con CLI e MCP, import legacy `.bcad`/CSV, PDF di sgolatura
e condivisione cifrata nelle fixture del verificatore. Il confronto nativo/WASM
della revisione ha 542 casi e 266 anteprime, con testimoni per tutte le 51
operazioni del core. CSV e `.bcad` hanno prove host separate. Le due
compilazioni producono WASM con hash diversi. In Chrome su macOS,
il WASM estratto dalla wheel Debian ha superato gli stessi 542 casi
e 266 anteprime usando come confronto la CLI macOS della stessa revisione.
Le impronte del modulo servito corrispondono a quelle del pacchetto Debian.

Su macOS, SolidCraft CLI 0.30.1 ha riaperto **9 corpi chiusi del telaio**
da CLI e **47 corpi chiusi dell’assieme** da MCP, sia nel nativo sia in STEP.
Il test con backend assente ha preservato il piano e restituito un errore
senza file CAD. La prova Debian copre i flussi Studio, CLI e MCP della wheel.
La generazione CAD con SolidCraft è stata provata su macOS.

Sui due sistemi il riferimento esplicito ha restituito
`reference_unavailable` dalla wheel runtime e ha risolto il telaio
dal checkout del commit corrispondente.

### Matrice delle prove disponibili

`scripts/core_readiness_matrix.py` riassume l'inventario e, quando disponibili,
i report già generati dal confronto WASM e dalla verifica della wheel installata:

```sh
python scripts/core_readiness_matrix.py \
  --parity build/wasm/parity-report.json \
  --installed /percorso/installed-wheel-report.json \
  --worker-recovery /percorso/studio-worker-recovery.json \
  --expected-revision COMMIT_COMPLETO \
  --output build/readiness-matrix.json
```

I report sono facoltativi. La matrice conserva per ogni operazione testimoni,
esiti, confronto dichiarato, fixture e numero di casi confrontati anche con il
riferimento Python; riporta separatamente presentazione, riaperture legacy e
importazioni host. Le tolleranze e i campi dichiarati informativi provengono
dall'inventario; i messaggi diagnostici possono differire anche quando codice e
percorso del primo errore coincidono. Il riepilogo indica i report assenti,
revisioni diverse o sporche, e confronta gli hash WASM dove entrambi i report
li contengono. Il rapporto Worker conserva a parte gli esiti e le fixture
delle riaperture e degli import dal browser. I suoi risultati non cambiano
lo stato delle operazioni WASM o della wheel. Il file Worker non riporta il
commit. Per attribuirlo a un gate, conservare anche cartella e registro della
verifica che l’ha prodotto. Il report delle wheel standard non registra
la revisione sorgente. Per una wheel runtime-only, `runtime_build` riporta
la revisione e il build ID dopo aver verificato il manifesto in `RECORD`
e confrontato tutti gli asset installati. Gli SHA-256 degli input
identificano i report riassunti. L’autenticità dipende dalla fonte
da cui si è ottenuta la wheel.

I casi registrati sono prove circoscritte, non una certificazione di parità
complessiva o una decisione di rimuovere il riferimento Python. `.bcad` e CSV,
catalogo, orchestrazione CAD e i percorsi host indicati restano Python; un
flusso che passa anche dal core non elimina tale dipendenza.


### Percorsi predefiniti con il riferimento Python disabilitato

Sul candidato `cd16d586`, una prova isolata ha bloccato `geometry.solve`,
`assembly.resolve_assembly` e l’import del modulo `reference_engine`
prima di caricare i consumatori. I controlli negativi hanno confermato il
blocco del solve Python diretto e di `core-run --reference`. I percorsi
predefiniti provati hanno completato creazione, modifica, solve, SVG,
dima PDF, schema CLI, import host CSV e `.bcad` e generazione CAD con
riapertura SolidCraft e STEP, via CLI o MCP secondo il percorso.
Il risultato riguarda questi flussi. Gli adattatori host Python sono
rimasti attivi e il comando esplicito di riferimento richiede ancora
l’oracolo Python.

Il corpo del solve di assieme di riferimento risiede in
`_reference_assembly.py`. L’API Python `assembly.resolve_assembly` lo
carica su richiesta, anche quando il chiamante fornisce la geometria già
risolta. Il test dei canali nativi blocca l’import di quel modulo e prova
montaggio e solve via CLI, solve e disegno cockpit via MCP stdio e il
controllo negativo del comando esplicito `core-run --reference`.
La wheel runtime-only esclude anche questo modulo e include nel
manifesto l’impronta del suo sorgente.

Restano nell’host i modelli e la validazione dei documenti in `assembly.py`,
il calcolo delle dimensioni montate e i profili condivisi, il parsing
CSV/.bcad, l’I/O di CLI, MCP e Studio e la preparazione e orchestrazione CAD
(`build_jobs.py` e `solidcraft.py`). Questi sono distinti dal solve di
riferimento. La prova riguarda i percorsi citati e non l’assenza di ogni
helper Python di geometria o calcolo dal pacchetto.
