# CORE-03 — Studio con Worker e WebAssembly

This specification records the retired JavaScript Studio. For current
Studio behavior (the retired one is at revision `v1.6.1`), see the [egui app guide](../../apps/bikecraft-egui/README.md)
and [Online release instructions](../deploy/online.md).

La modifica per [#36](https://github.com/SebastianMalara/BikeCraft/issues/36) è integrata con la [PR #42](https://github.com/SebastianMalara/BikeCraft/pull/42). Il [core Rust nativo](core-rust-native.md) è integrato con [#41](https://github.com/SebastianMalara/BikeCraft/pull/41). Il contratto e le tolleranze rimangono quelli di [CORE-01](core-contract-v1.md).

Dopo il bootstrap dal server locale, Studio invia modifiche e richieste di anteprima a un Worker nel browser. Il Worker verifica impronta delle risorse e versioni, invoca il binding WebAssembly del core Rust e l'adapter di presentazione SVG, e restituisce il risultato associato alla revisione. Le risposte superate vengono scartate; un errore di avvio o un Worker non disponibile produce uno stato recuperabile. Non esiste un secondo solver JavaScript. Il server Python continua a fornire bootstrap, importazione CSV e generazione CAD tramite SolidCraft; CLI e MCP usano il core nativo tramite gli [adapter CORE-04](core-native-adapters.md). Il disegno e il modello usano lo stesso core Rust nel Worker.

## Compilazione nello Studio storico

I comandi seguenti si eseguono nel [checkout storico](https://github.com/SebastianMalara/BikeCraft/tree/06291d9b1b360a26029d28c8083b7f934b150130). Per lo Studio attuale, vedi le [istruzioni di verifica locale](../planning/LOCAL-VERIFICATION.md).

Occorrono Rust 1.93, il target `wasm32-unknown-unknown`, Python e la CLI `wasm-bindgen` **0.2.106**, versione identica a quella fissata nei binding. Dalla radice del repository:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.106 --locked --root build/tools
python scripts/build_wasm.py
bikecraft studio
```

Lo script compila in release con `--locked` e genera il modulo e il glue web in `build/reference-wasm/`. Cerca la CLI prima nel percorso indicato da `BIKECRAFT_WASM_BINDGEN`, poi in `build/tools/bin` e infine nel `PATH`; rifiuta versioni differenti. Gli asset generati non sono sorgenti e vanno ricostruiti dopo un checkout o una modifica al core. L'assenza degli asset rende indisponibile il calcolo locale: il messaggio nello Studio offre il recupero dopo la compilazione e il riavvio.

## Verifica e misure

La CI costruisce gli asset, esegue le prove di interazione e recupero del Worker e confronta il WASM eseguito in Chromium con Python e Rust nativo. `scripts/wasm_parity.cjs` usa le fixture congelate e `scripts/wasm_cases.py`; copre le 11 operazioni di dominio, le modalità e gli errori di blocco, più le viste SVG laterale, dall'alto e cockpit. Il confronto usa le tolleranze CORE-01 e verifica struttura, attributi e testo SVG, senza richiedere formattazioni identiche dei numeri.

Il report generato include una sezione `coverage`. Per ogni operazione
di dominio mostra le fixture effettivamente confrontate, i motori di
riferimento, gli esiti riusciti e i primi errori verificati. Per le
anteprime distingue il riferimento Python dal risultato nativo. Per
gli export separa il confronto del solo codificatore, con SVG nativo
in ingresso, da quello eseguito a partire da un disegno o da fotogrammi
generati in WASM. Il report include solo confronti completati con successo.

La normalizzazione della fixture strada legacy è una verifica del
contratto. La stessa fixture con quote alla radice passa anche direttamente
attraverso risoluzione, modifica del reach e creazione di una sagoma PDF:
il runner confronta i risultati nativo/WASM, con il riferimento Python per
risoluzione e modifica. Gli stessi flussi ricevono anche la versione normalizzata
e devono restituire lo stesso risultato. Il rapporto elenca questi soli tre flussi; non copre
tutti i progetti storici. Il runner di parità non prova la riapertura di file con
l’interfaccia Studio né confronta i parser host `.bcad`/CSV o le build CAD.
Per una fixture `.bcad` e una riga CSV già importate dal parser host Python,
il runner confronta nativo/WASM anche su normalizzazione, solve, modifica del
reach e sagoma PDF; solve, normalizzazione e modifica sono confrontati anche
con il riferimento Python. La modifica conserva l'evidenza dell'angolo piantone.
Questo copre i documenti ottenuti dalle due fixture, non la parità dei parser.
Per PDF e raster singoli il report distingue anche la prova completa
`standalone`. Il nativo riceve il documento e le impostazioni
d’esportazione. Il browser rigenera l’SVG in WASM prima di codificarlo.
La prova confronta i file byte per byte e verifica ordine e dimensioni
fisiche delle due pagine PDF dai `MediaBox`. Per il raster, Chromium
decodifica le immagini e confronta le dimensioni in pixel con il
risultato nativo. I casi coprono PNG, JPEG e BMP della vista intera e
PNG di una tavola a 72 dpi. Il ritaglio della vista corrente in Studio
dipende dal viewport del browser ed è fuori da questo confronto.

Per `studio.batch` il runner riapre gli ZIP SVG e PDF con un lettore
indipendente, confronta ordine, impronte delle tavole e valori del
manifesto. Le richieste di rendering sono le stesse nel nativo e nel
WASM. Entrambi rifiutano una raccolta vuota; il nativo
valida la richiesta delle tavole, mentre nel browser il codificatore
riceve le tavole già renderizzate.
La prova del Worker `legacyProjectReplay` apre tre fixture JSON
rappresentative in Studio, salva il progetto e riapre il file scaricato.
Dopo il bootstrap il browser resta offline e la prova verifica che non
partano richieste. Le fixture coprono un telaio strada con quote alla
radice, un telaio step-through con traverso e un assemblaggio v1 con
ruote e manubrio flat. `scripts/verify_installed_wheel.py` esegue la
stessa prova sugli asset della wheel e confronta documento salvato,
reach, stack e interasse con l’anteprima Rust nativa delle fixture
originali. Per ciascuna fixture la CLI e MCP ricevono la stessa richiesta
di anteprima e restituiscono l’envelope nativo identico; con Studio si
confrontano il documento completo e i tre valori indicati. La riapertura
riguarda soltanto queste fixture JSON locali.

Una prova separata usa anche il documento storico del repository
[Albarda assieme](../../examples/albarda-custom-assembly.json): è un assieme v1
senza `constraints` e senza cockpit. Dopo l'apertura offline in Studio, il
Worker applica il blocco del reach e modifica lo stack, salva e riapre. Il test
verifica i default, le ruote e le evidenze non modificate; l'evidenza dello stack
modificato conserva la base e registra la transazione. Il confronto installato
ripete le due modifiche con la CLI nativa e MCP, verifica il rifiuto di una
modifica al reach bloccato anche direttamente nel WASM, confronta gli errori e confronta documento e anteprima con il browser.
È una prova su questa fixture, non una garanzia per tutti i progetti storici.
I parser di importazione host restano separati e il riferimento Python resta
parte del percorso di rollback.

La prova separata `hostImportReplay` usa gli endpoint HTTP locali per
un file `.bcad` 15.0 e per la seconda riga di un CSV con preset di mappatura v1.
Controlla il rifiuto dei file malformati, l’impronta del file sorgente,
l’origine del documento e la provenienza delle quote. Il parser è un
adattatore Python dell’host. Dopo l’anteprima d’importazione il browser
passa offline, conferma il documento normalizzato con il Worker WASM,
lo salva e lo riapre senza richieste. Dalla wheel installata, le CLI
`import-bcad` e `import-csv` rileggono gli stessi file. Gli strumenti MCP
di importazione ricevono gli stessi byte e il medesimo preset; il preset
CSV viene registrato in una cartella temporanea isolata. Il documento
importato coincide con la CLI e l’anteprima MCP coincide con l’envelope
CLI. Con Studio si confrontano documento completo, reach, stack e interasse.
La prova riguarda questi due file e preset; gli importatori restano
adattatori host Python e le build CAD una verifica separata.

Il [report registrato](../research/core-wasm-baseline.json), rigenerabile in `build/wasm/parity-report.json`, conserva versioni, revisione e stato del checkout, impronte degli asset e degli input, campioni e ambiente. Le misure comprendono inizializzazione del modulo e del motore, p95 di solve e preview a caldo, dimensione dei corpi scaricati e memoria lineare WASM. Non rappresentano memoria totale del browser, rendering o latenza percepita dell'interfaccia; non dimostrano un'accelerazione rispetto a Python.

L'elaborazione locale dopo il bootstrap non garantisce un primo caricamento offline né la distribuzione di binari precompilati. Pacchettizzazione, disponibilità delle risorse e prove di installazione restano a [CORE-05 / #38](https://github.com/SebastianMalara/BikeCraft/issues/38).
