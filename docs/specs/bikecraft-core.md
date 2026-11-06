# bikecraft-core: nucleo Rust, WebAssembly e backend CAD

Decisione del 6 novembre 2026. **CORE-01 definisce il riferimento Python; CORE-02 e CORE-03 sono integrati; CORE-04 è implementato e si trova nella [PR #43](https://github.com/SebastianMalara/BikeCraft/pull/43), in revisione.** [Epic #33](https://github.com/SebastianMalara/BikeCraft/issues/33) · [Contratto del core v1](core-contract-v1.md).

## Decisione e stato

BikeCraft adotterà un nucleo di dominio `bikecraft-core` in Rust, compilabile per uso nativo e WebAssembly. Studio resterà una webapp sopra quel nucleo. SolidCraft resterà il backend CAD, invocato da un adapter nativo per generare file nativi e STEP. Proa è escluso dal piano attuale; non è prevista una sostituzione del framework UI per questa migrazione.

Il [crate Rust e il suo host nativo](core-rust-native.md) implementano le operazioni di dominio e si confrontano con il riferimento Python. Il [Worker WASM di Studio](core-wasm-studio.md) esegue calcoli e anteprime dopo il bootstrap; import CSV e orchestrazione CAD rimangono sul server Python; la geometria CAD è risolta dal core nativo. SolidCraft opera in un processo separato.

La copertura funzionale di BikeCAD Pro rimane l’obiettivo di prodotto. Il porting non aumenta da solo quella copertura e non azzera le capacità già verificate. La migrazione procede per operazione o famiglia, mantenendo un percorso funzionante durante la transizione.

## Confini del sistema obiettivo

| Livello | Responsabilità | Fuori dal suo confine |
| --- | --- | --- |
| `bikecraft-core` | Modelli di dominio, validazione, vincoli e transazioni atomiche, geometria, datum, trasformazioni, generatori e modello risolto. | DOM, rete, filesystem, processi, protocollo MCP, rendering HTML e comandi specifici SolidCraft. |
| Binding nativi e WASM | Traduzione sottile dei contratti e degli errori; stesso nucleo e versione. | Algoritmi geometrici duplicati nei binding. |
| Studio | Interazione, selezione, disclosure, stato, viste 2D/3D, gestione del documento. Richiede calcoli al core WASM in un Worker. | Un secondo solver JavaScript o dettagli del trasporto esposti nel flusso ordinario. |
| Host locale, CLI e MCP | I/O, import/export dei documenti, cataloghi, operazioni native e invocazione del core. | Geometria implementata nuovamente per ciascun canale. |
| Adapter SolidCraft | Conversione del modello risolto in operazioni CAD, sessioni isolate, manifest e verifiche degli artefatti. | Riscrittura del kernel SolidCraft, porting di SolidCraft in WASM o esecuzione di script arbitrari inviati dal browser. |

Flussi previsti:

- **Anteprima:** modifica nello Studio → messaggio con revisione al Worker → core WASM → modello risolto → vista. Le risposte obsolete vengono scartate; l’ultima revisione valida rimane riconoscibile durante errori e calcoli.
- **Export CAD:** documento e versione → host locale → validazione e ricalcolo nel core nativo → adapter → SolidCraft → file nativo/STEP e rapporto. Il risultato proveniente dal browser non sostituisce la validazione nativa.
- **Automazione:** CLI/MCP → lo stesso core nativo → gli stessi dati di dominio, errori e adapter di export.

Il core restituisce geometria e riferimenti indipendenti dalla UI: primitive, curve, sezioni e pose con identità stabili, non soltanto triangoli. SVG e mesh sono rappresentazioni derivate; il backend CAD usa le stesse quote e pose. Gli ingombri di studio restano distinguibili dalle geometrie costruttive.

## Contratti e compatibilità

1. Definire prima del porting un contratto versionato per documento, operazioni e risultati. Versione del documento, del core e dei generatori sono distinte e registrate negli artefatti.
2. Conservare unità, sistema di coordinate, convenzioni degli angoli, quote imposte/derivate, blocchi, provenienza, valori sconosciuti e semantica atomica degli errori. La formattazione UI non deve ridurre la precisione salvata.
3. Riutilizzare le fixture esistenti e aggiungere casi indipendenti. Confrontare Python, Rust nativo e WASM con tolleranze definite per quantità; non richiedere uguaglianza binaria dei floating point o dei file STEP.
4. Preservare apertura e salvataggio dei progetti esistenti tramite migrazioni esplicite. Non accoppiare silenziosamente core nativo, modulo WASM e schema incompatibili.
5. Il nucleo riceve i dati di catalogo necessari attraverso contratti espliciti. Caricamento, persistenza e aggiornamenti dei cataloghi restano negli adapter; non duplicare le fonti nel solver.
6. Python può rimanere transitoriamente per confronto, importatori e adapter. Rimuovere gli algoritmi duplicati solo dopo le prove del relativo incremento; mantenere un riferimento riproducibile e una possibilità di rollback durante l’adozione.

## Incrementi e prove di uscita

CORE-01 definisce il riferimento attuale. CORE-02 è integrato con #41 e CORE-03 con #42; [CORE-04](core-native-adapters.md) è implementato e si trova nella [PR #43](https://github.com/SebastianMalara/BikeCraft/pull/43), in revisione. CORE-05 è pianificato.

| Ordine / issue | Consegna | Dipendenze | Prova di uscita |
| --- | --- | --- | --- |
| [CORE-01 · #34](https://github.com/SebastianMalara/BikeCraft/issues/34) | [Contratto e baseline Python](core-contract-v1.md) | Capacità già integrate | [Inventario operazioni e prove](core-operations-v1.json), fixture strada/gravel/MTB/piantone curvo, assiemi flat/drop, import CSV, errori, tolleranze e misure Python riproducibili. |
| [CORE-02 · #35](https://github.com/SebastianMalara/BikeCraft/issues/35) | [Nucleo Rust nativo](core-rust-native.md) | #34 | Parità per operazione/famiglia, verifiche analitiche, casi degeneri ed errori; build nativa e compatibilità target WASM in CI. |
| [CORE-03 · #36](https://github.com/SebastianMalara/BikeCraft/issues/36) | [WASM in Worker e Studio](core-wasm-studio.md), [PR #42](https://github.com/SebastianMalara/BikeCraft/pull/42) integrata | #34, #35 | Parità nativo/browser; nessun round-trip di solve dopo il caricamento; risposte obsolete, avvio fallito, recupero, JSON e UX-SOP verificati. |
| [CORE-04 · #37](https://github.com/SebastianMalara/BikeCraft/issues/37) | [Adapter CAD, CLI e MCP](core-native-adapters.md), [PR #43](https://github.com/SebastianMalara/BikeCraft/pull/43) in revisione | #34, #35; integrazione Studio con #36 | Stessi input e datum; build isolata, STEP riaperto, corpi e dimensioni verificati, compatibilità delle interfacce documentata. |
| [CORE-05 · #38](https://github.com/SebastianMalara/BikeCraft/issues/38) | Adozione e distribuzione | #36, #37 | Parità delle capacità consegnate, pacchetto locale verificato, versioni allineate, regressioni UX e piano di rollback; dismissione controllata del solver Python. |

CORE-03 e CORE-04 possono procedere in parallelo dopo che il relativo sottoinsieme del core nativo è verificato. Per ogni incremento si dichiara quali operazioni passano al core e quali restano nel percorso Python. Non mantenere indefinitamente due implementazioni autorevoli della stessa operazione.

La preparazione del contratto accompagna la tappa 2 della [roadmap di copertura](bikecad-pro-roadmap.md); il passaggio predefinito al nuovo motore avviene soltanto dopo le prove di uscita. Le nuove famiglie della roadmap devono dichiarare come rispettano quel contratto e dove stanno i relativi algoritmi. Le issue di prodotto esistenti restano aperte finché non soddisfano i propri criteri.

## Prestazioni, offline e UX

- Misurare solve/preview separatamente dall’avvio del processo e dal lavoro CAD: latenza p50/p95, memoria, fixture e hardware. Per WASM includere caricamento iniziale e dimensione del modulo. Non promettere accelerazioni dal solo cambio di linguaggio.
- Il browser può elaborare l’anteprima senza richieste al solver remoto dopo il caricamento. Questo non equivale automaticamente a un’app distribuibile e completamente offline: pacchetto, risorse, cataloghi e gestione dei file devono superare le prove di CORE-05.
- SolidCraft resta una dipendenza nativa per gli export CAD. La scelta del packaging desktop e del server HTTP è separata dal core e non è ancora fissata.
- Se WASM non parte, mostrare uno stato recuperabile. Un eventuale fallback deve rispettare gli stessi contratti/versioni ed essere verificato, non introdurre calcoli differenti senza segnalarlo.
- Applicare la [UX-SOP](studio-ux.md#sop-obbligatoria-per-ogni-modifica-di-studio) a ogni nuova funzione e a ogni passaggio che cambia l’interazione: ingresso nel gruppo corretto, dettagli su richiesta, selezione, errori raggiungibili, tastiera, mobile, zoom e salvataggio/riapertura. Il porting del motore preserva queste proprietà.

## Collegamenti al backlog funzionale

- #1, #4, #12: convenzioni, compatibilità documenti e geometria.
- #3, #7, #9, #14: generatori e componenti da migrare per famiglia.
- #5, #17: build, manifest e artefatti.
- #18, #19, #21: Studio, prove trasversali e distribuzione.

Le issue CORE aggiungono un percorso architetturale, non sostituiscono il backlog funzionale. Licenze e dipendenze dei futuri crate/binding saranno registrate prima dell’adozione; nessuna nuova libreria UI viene adottata con questa decisione.
