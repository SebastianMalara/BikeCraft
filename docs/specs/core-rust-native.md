# CORE-02 — nucleo Rust nativo

Implementazione del dominio corrente affiancata al [riferimento Python CORE-01](core-contract-v1.md). In CORE-02 Studio, CLI Python, MCP e build SolidCraft usavano Python. La successiva modifica [CORE-03](core-wasm-studio.md), integrata con la [PR #42](https://github.com/SebastianMalara/BikeCraft/pull/42), porta i calcoli di Studio nel Worker; gli [adapter nativi CORE-04](core-native-adapters.md) sono implementati nella PR #43.

## Confini e uso

`crates/bikecraft-core` contiene modelli tipizzati, validazione, documenti, geometria, vincoli, componenti, datum e trasformazioni. Non carica file o cataloghi, non apre processi o connessioni e non usa DOM, MCP o SolidCraft. `Resources::from_catalog` riceve JSON già caricato dall'host e valida i record dei tubi. `execute(&request, &resources)` usa input immutabili: una risposta riuscita contiene una revisione completa; un errore lascia invariato il documento del chiamante.

`crates/bikecraft-core-cli` è un host separato: carica il catalogo, calcola SHA-256 e riceve/restituisce una richiesta/risposta JSON per riga. Il processo rimane disponibile dopo una richiesta rifiutata. I metadati `host_adapter` riportano percorso e impronta dei byte effettivamente letti. Il trasporto serve alle prove e all'automazione; non modifica i comandi Python distribuiti.

Richiede Rust 1.93, verificato localmente e fissato in CI. `Cargo.lock` blocca le dipendenze. I crate non sono pubblicabili: [licenze delle dipendenze e stato del progetto](../research/rust-dependencies.md).

```sh
cargo build --release --locked
target/release/bikecraft-core-cli --capabilities
target/release/bikecraft-core-cli --catalog src/bikecraft/data/catalog.json < requests.jsonl
```

Richiesta minima, da salvare su una riga in `requests.jsonl`:

```json
{"contract_version":1,"operation":"project.new","payload":{"preset":"road","name":"Strada"},"request_id":"new-road"}
```

## Copertura e versioni

`--capabilities` restituisce l'inventario eseguibile, confrontato nei test con la [matrice CORE-01](core-operations-v1.json).

| Famiglia | Operazioni native | Comportamento conservato |
| --- | --- | --- |
| Progetti | `project.presets`, `project.new`, `document.normalize`, `document.compare` | Preset, migrazione legacy, provenienza per campo, vincoli e confronto ordinato delle modifiche. |
| Telaio | `frame.solve`, `frame.interfaces` | Punti, curve piantone/foderi, tubi con butting, assetto, datum e tangente del piantone curvo. |
| Transazioni | `project.geometry` | Quattro modalità anteriori, due carro e due BB, blocchi diretti/indiretti/globali, modifiche atomiche di telaio, ruote e avantreno. |
| Assieme | `assembly.solve`, `assembly.front_end` | Pneumatici/cerchi/mozzi, contatti a terra, forcella, headset, distanziali, attacco, manubri flat/drop. |
| Pose e tubi | `component.place`, `tube.cut` | Rotazioni proprie, offset e facce opposte, profili tagliati/invertiti, volume analitico, metadati dello stock. |
| Host | `import.csv` rimane Python | Il documento normalizzato entra nel solver Rust; prova sull'export numerico reale BikeCAD Pro 20.1. |

Il modello risolto conserva chiavi dei punti, nomi dei tubi/datum, `wheel.front`/`wheel.rear` e ID delle primitive dell'avantreno. Profili, centerline e parametri sono dati geometrici indipendenti da renderer e mesh. Gli ingombri generici e gli accoppiamenti non verificati mantengono le avvertenze del riferimento. Non vengono aggiunte famiglie commerciali o verifiche costruttive.

Contratto e documenti restano alla versione 1. Engine: `rust-native`, versione `0.1.0`. Generatori attuali: `geometry`, `front_end` e `seating` alla revisione `rust-0.2.0`; `tubes` e `wheels` a `rust-0.1.0`. Le revisioni 0.2 aggiungono quote a terra, diametro asse opzionale e scocca sella sagomata. I modelli conservano gli alias numerici/booleani legacy verificati; `contract_version` e `schema_version` del telaio restano interi stretti. Gli alias storici dell'assieme sono normalizzati a `assembly_version: 1`. I record di catalogo iniettati sono già tipizzati e validati: l'adapter non applica coercizioni ai campi dello stock.

### Errori e limiti del confine

- Le operazioni native usano i codici del contratto Python. Rust può restituire il primo errore individuato dove Pydantic ne elenca diversi. Il testo diagnostico non è un formato di scambio; le prove confrontano codice e percorso per i casi concordati.
- `import.csv` inviato al core restituisce `host_operation` su `/operation`: estensione esplicita degli errori v1 per un'operazione nota riservata all'host, dichiarata nelle capabilities. Non avvia Python né restituisce un falso risultato.
- `execute_json` accetta JSON standard. Sintassi malformata, letterali `NaN`/`Infinity` e numeri fuori intervallo producono `invalid_request` alla radice e `request_id: null`, perché non esiste una richiesta decodificata valida. È diverso dall'estensione permissiva del parser Python; entrambi rifiutano il calcolo.
- Numeri non finiti nei modelli tipizzati e overflow sono errori, non `null` in un risultato riuscito. I test coprono tubi con valori finiti estremi, origini dei datum fuori intervallo e recupero del processo.

## Prove di uscita

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
BIKECRAFT_RUST_INTEGRATION=1 python -m pytest tests/test_rust*.py -q
rustup target add wasm32-unknown-unknown
cargo build -p bikecraft-core --lib --target wasm32-unknown-unknown --locked
```

Si riusano i testimoni analitici CORE-01 e si confrontano i risultati completi Python/Rust con tolleranze assolute per quantità. Sono inclusi documenti congelati, evidenze, modalità, blocchi, modifiche dei componenti, rotazioni dei datum e variazioni deterministiche di ruote/cockpit. I test Rust verificano geometria, volumi, inversioni, validazione e atomicità. I test nativi richiedono la variabile indicata e il binario release: altrimenti vengono esplicitamente saltati, non contati come riusciti.

La CI compila anche la libreria per `wasm32-unknown-unknown`. Questa verifica prova la compatibilità di compilazione; binding JavaScript, Worker, gestione delle revisioni e parità nel browser sono verificati separatamente in CORE-03.

Misure: `PYTHONPATH=src python scripts/benchmark_rust.py --iterations 100 --output build/rust-baseline.json`, dopo la build release. Il rapporto registra compilatore, macchina, revisione, impronte di sorgenti/binario/catalogo/fixture e campioni p50/p95. Sono inclusi calcolo e costruzione della risposta in memoria; caricamento iniziale del catalogo, parsing/serializzazione host, trasporto, disegno e CAD sono esclusi. Python mantiene le proprie letture interne del catalogo: si confrontano le implementazioni attuali, non il solo costo aritmetico a parità di cache. Nessuna soglia prestazionale in CI; la memoria nativa non è misurata da questo runner.

## Misure registrate — 6 novembre 2026

[Rapporto completo e campioni](../research/core-rust-baseline.json), revisione pulita `2a9ed18c941c9552556e26684e9e1412c18b6f05`. Mac Apple M1 Pro, 8 CPU logiche, 16 GiB RAM, macOS 26.6.2 arm64; Python 3.12.13 e Rust 1.93.0 release. CPU/RAM verificati separatamente con `sysctl` durante CORE-01; il runner nei permessi limitati restituisce `arm` come fallback. Dieci warmup, cento campioni per fixture/engine, tempi in millisecondi.

| Fixture | Python p50 | Python p95 | Rust p50 | Rust p95 |
| --- | ---: | ---: | ---: | ---: |
| road | 0.5921 | 0.5995 | 0.0606 | 0.0625 |
| gravel | 0.6159 | 0.6249 | 0.0604 | 0.0607 |
| rigid_mtb | 0.6146 | 0.6240 | 0.0604 | 0.0608 |
| bent_seat | 0.6547 | 0.6832 | 0.0624 | 0.0628 |
| assembly_flat | 0.7896 | 0.7997 | 0.1267 | 0.1290 |
| assembly_drop | 0.9053 | 0.9180 | 0.1508 | 0.1517 |

Le misure indicano il costo del solve con le strategie di catalogo descritte sopra. Non misurano il tempo percepito nello Studio, il costo WASM o il CAD. Queste misure precedono il disegno WASM introdotto da CORE-03. Il rapporto mantiene i campioni grezzi e le impronte per futuri confronti.

## UX-SOP

Compito: preservare il comportamento geometrico prima di cambiare il motore dell'editor. Ingresso: API e host di verifica. Completamento: risposta valida o errore strutturato con input invariato. Non vengono aggiunti controlli o passaggi allo Studio. Disclosure, focus, selezione, salvataggio e viewport mantengono il flusso esistente; la regressione browser resta in CI. CORE-03 verifica nuovamente questi comportamenti insieme a caricamento, errori, recupero e risposte obsolete del Worker.

### Avvio e memoria dei processi

Dopo una build release, `PYTHONPATH=src python scripts/benchmark_cold.py --runs 5 --output build/cold-baseline.json` avvia un nuovo processo per ogni solve della fixture `road`, alternando l'ordine Python/Rust. `--binary` permette di indicare il binario release da misurare; l'operatore deve accertarne la provenienza. Il rapporto registra impronte di binario, sorgenti, catalogo, fixture, richiesta e runner, revisione e macchina. Ogni risposta deve rispettare l'envelope, l'hash del catalogo e le tolleranze del modello risolto prima di accettare il campione.

La durata comprende avvio, import Python, lettura catalogo, parsing, calcolo e serializzazione dell'envelope fino all'uscita del processo. Il picco RSS è quello del singolo processo figlio tramite `wait4` (macOS/Linux). Sono esclusi la preparazione della richiesta e il controllo della risposta nel processo padre, browser, disegno e CAD. Il sistema operativo può mantenere cache tra le esecuzioni; altri carichi possono influenzare la misura. Non è un confronto dell'interfaccia né una soglia di prestazione.
