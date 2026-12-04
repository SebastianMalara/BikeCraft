# Contratto del core v1

CORE-01 fissa la baseline eseguibile del riferimento Python per le operazioni già supportate. Gli incrementi successivi confrontano Rust nativo e WebAssembly con questa baseline. La matrice JSON documenta input, fixture, prove indipendenti e criteri di confronto. I modelli del riferimento definiscono il contratto eseguibile. [Roadmap del core](bikecraft-core.md) · [Matrice delle operazioni](core-operations-v1.json)

## Confine del contratto

| Livello | Responsabilità |
| --- | --- |
| Core obiettivo | Validazione e normalizzazione dei documenti, transazioni geometriche atomiche, pose, sezioni e datum. Riceve documenti e record di catalogo già disponibili in memoria. |
| Riferimento Python v1 | Adatta le operazioni esistenti a una richiesta e a una risposta comuni. I solver Python riusano il catalogo pacchettizzato tramite il loader corrente. L’impronta del catalogo rende identificabile la baseline. |
| Host e adapter | Leggono e scrivono file, caricano cataloghi e preset, gestiscono CLI/MCP e trasporto HTTP. L’import CSV è un’operazione di compatibilità dell’host che riceve testo e mapping e restituisce documenti v1. |
| Studio e CAD | Studio usa il progetto risolto per interazione e viste. L’adapter SolidCraft produce file nativi e STEP e verifica i corpi. SVG, mesh, sessioni CAD e file di build hanno criteri propri. |

L’I/O implicito del catalogo appartiene alla baseline Python. Il porting deve separare la risoluzione dei codici tubo dalla geometria, passando al core record identificati e validati. Lo stesso catalogo e la stessa revisione di input sono prerequisiti del confronto. Il comando `core-run` usa il motore nativo; `core-run --reference` seleziona il riferimento Python. I flussi esistenti di Studio, CLI e MCP mantengono le interfacce correnti. [Catalogo Python](../../src/bikecraft/catalog.py)

## Versioni e provenienza

| Identificatore | Ambito |
| --- | --- |
| `contract_version: 1` | Richieste, risposte, operazioni e semantica di errore. Un’altra versione richiede una negoziazione o un adapter esplicito. |
| `schema_version: 1` del documento telaio | Geometria, unità, convenzioni, vincoli, evidenza e formato di origine. L’ingresso accetta anche il telaio legacy v0.1 e lo normalizza. |
| `assembly_version: 1` | Telaio v1, coppia di ruote, avantreno opzionale. Documenti precedenti senza avantreno restano apribili. L’avantreno preesistente senza tipo manubrio assume `flat`. |
| `schema_version: 1` del preset CSV | Mapping, unità, separatore, marcatore decimale, riferimento sella e layout tabellare o verticale. È distinto dallo schema del documento. |
| `schema_version: 1` dei riferimenti e delle pose | Struttura dei datum restituiti e della trasformazione rigida. È indipendente dallo schema del documento. |
| `engine` | Identità e versione dell’implementazione che ha eseguito l’operazione. Python, Rust nativo e WASM potranno riportare identità proprie pur condividendo il contratto. |
| `generator_versions` | Versione delle ricette di geometria e dei componenti. Rimane distinta dalla versione del documento e da quella dell’engine. |
| `host_adapter.catalog_sha256` | Impronta dei dati di catalogo usati dal riferimento. |

Conservare i valori numerici in precisione di calcolo. La precisione visualizzata nello Studio è una scelta di presentazione. `null` rappresenta un valore assente quando previsto dallo schema, ad esempio `bb_bore`, `rear_tire_width` o `front_end`/`seating`. Una ricetta può usare un valore di studio per risolvere la geometria e lasciare l’input originale a `null`. Lo stato del fit distingue un accoppiamento `matched_old_only` da `not_evaluated`. Nessuno dei due stati attesta le altre verifiche di compatibilità.

L’evidenza per quota usa `declared`, `assumed`, `imported`, `measured` o `catalog`. Importazioni, misure e dati di catalogo richiedono un riferimento. Il riferimento documenta la fonte dichiarata e resta disponibile anche dopo normalizzazione. Le quote dimostrative e quelle introdotte dal preset restano `assumed`. L’aggiornamento di una quota in una transazione registra la nuova dichiarazione. La migrazione legacy conserva i valori e distingue dati forniti da valori di esempio. Le ruote documentano gomma assunta o misurata e relativo riferimento. [Documenti ed evidenza](../../src/bikecraft/specifications.py) · [Assieme](../../src/bikecraft/assembly.py)

## Unità e convenzioni

- Distanze, coordinate, raggi e spessori sono in millimetri, gli angoli in gradi, i volumi in millimetri cubi. Le direzioni unitarie sono adimensionali. L’origine è il centro del movimento centrale, con X avanti, Y verso sinistra per il ciclista e Z verso l’alto. Il piano della vista laterale è XZ. La pianta cockpit usa XY.
- `reach` e `stack` sono X e Z della sommità del tubo sterzo. L’avancentro è la distanza X dal BB all’asse anteriore nel riferimento telaio. L’angolo sterzo è riferito all’orizzontale, con asse ascendente verso il retro. La forcella usa lunghezza retta asse-corona e offset perpendicolare all’asse sterzo.
- `seat_angle` segue la corda BB-sommità del piantone. La tangente superiore di un piantone curvo è una grandezza distinta. L’orizzontale effettivo misura la distanza orizzontale dalla sommità dello sterzo alla proiezione della corda alla stessa quota. `top_tube_angle` è l’inclinazione dalla sommità del piantone alla giunzione alta sullo sterzo.
- Il carro diretto misura la distanza BB–asse posteriore. Il carro orizzontale ne è la proiezione positiva. Il BB drop è la quota Z dell’asse posteriore nel sistema telaio. L’altezza BB da terra usa la tangente comune ai due inviluppi pneumatico, inclusi raggi differenti e assetto del telaio. L’interasse nel piano telaio e quello al suolo rimangono grandezze distinte.
- Lo stack dell’headset e dei distanziali è lungo l’asse sterzo. L’angolo dell’attacco parte dalla perpendicolare anteriore al cannotto, positivo verso l’alto. Per il manubrio drop la larghezza è tra le spalle superiori, il reach è l’avanzamento massimo dal morsetto e il drop è la profondità massima. Il flare allarga le prese basse in Y. La coda procede verso il retro. L’inviluppo è segmentato e destinato allo studio della posa. [Solutore](../../src/bikecraft/geometry.py) · [Quote di controllo](../../src/bikecraft/projects.py) · [Avantreno](../../src/bikecraft/frontend.py)
- I datum di posa sono destrorsi, con Y definito da Z × X. La trasformazione applica la rotazione alla coordinata locale e poi la traslazione. Il roll agisce attorno allo Z del datum di destinazione e l’offset è misurato lungo lo stesso asse. `same` e `opposed` determinano il verso della posa. `not_evaluated` indica che la posa non certifica l’accoppiamento. [Interfacce e trasformazioni](../../src/bikecraft/interfaces.py)

## Inventario del comportamento v1

| Famiglia | Capacità della baseline |
| --- | --- |
| Progetti e migrazione | Elenco e creazione dei preset `blank`, `road`, `gravel`, `rigid_mtb`. Normalizzazione di telaio legacy o v1 e confronto delle modifiche a geometria, evidenza e vincoli. |
| Telaio e tubi | Profili tubi da catalogo con taglio e inversione delle stazioni, volume teorico, piantone diritto o curvo e carro `legacy_yoke` o `tubular`. Datum per BB, tubo sterzo, assi ruota e tangente piantone. |
| Pose | Allineamento rigido di due datum con verso, roll e offset. Risultato in forma di rotazione e traslazione, matrice omogenea e residuo sull’origine. |
| Geometria transazionale | Modi anteriori `reach_stack`, `effective_top_tube_stack`, `effective_top_tube_angle`, `front_center_head_length`, [`handlebar_xy`](parametric-components.md#coordinate-pilotanti-del-manubrio), [`handlebar_distances`](parametric-components.md#distanze-pilotanti-sellamanubrio-e-bbmanubrio) e [`hand_polar`](parametric-components.md#distanza-e-angolo-bbmani). Il modo avancentro mantiene lo stack. Modi posteriori `chainstay`, `rear_horizontal` e `rear_wheel_gap`. Modi BB `bb_drop`, `bb_height` e `pedal_axle_height` con trasmissione montata. Il solve inverso dell’altezza BB richiede una soluzione fisicamente valida e univoca. |
| Vincoli | Blocco dei campi scalari canonici e blocco globale del telaio. La transazione verifica modifiche dirette e indirette contro i blocchi originali. Un cambio del solo modo conserva la geometria. Con telaio bloccato restano possibili modifiche compatibili a ruote, forcella e stack inferiore. |
| Ruote e ground | Due istanze `wheel.front` e `wheel.rear` con inviluppi assiali/radiali di pneumatico, cerchio e mozzo. La ruota montata governa BSD e dimensioni pneumatico effettive. Si verificano BSD, dimensioni relative del profilo e battuta OLD posteriore. |
| Avantreno | Promozione di un telaio a un assieme con ruote generiche e forcella rigida, headset, distanziali, attacco e manubrio. In assiemi esistenti l’aggiunta conserva il telaio e le ruote. Il manubrio `flat` o `drop` conserva entrambi i set di parametri. Validazione dei diametri di serraggio, foro sterzo e OLD anteriore. |
| CSV | Preset esplicito v1 con import tabellare per righe o verticale per etichette. Normalizzazione in mm e gradi. Assunzioni, colonne ignorate, riferimenti per campo e impronte del CSV e del preset sono restituiti nel rapporto. Il riferimento sella richiesto è la corda BB-sommità. Il caso reale verificato è un export numerico verticale con il preset corrispondente. |

## Transazioni ed errori

Un esempio di richiesta per creare un telaio di studio è il seguente.

```json
{
  "contract_version": 1,
  "operation": "project.new",
  "payload": { "preset": "road", "name": "Strada di studio" },
  "request_id": "road-baseline"
}
```

Salvare la richiesta come `request.json` ed eseguire `bikecraft core-run request.json`. Il comando legge il file nell’host e invoca il core nativo; aggiungi `--reference` per invocare il riferimento Python. La risposta include `contract_version`, `engine`, `generator_versions`, `host_adapter`, `request_id`, `ok` ed `errors`. Con `ok: true` include anche `result`, `errors` è vuoto e il processo termina con codice `0`. Con `ok: false` include almeno un errore, omette `result` e il processo termina con codice `2`. I problemi di lettura o parsing JSON sono diagnostica CLI su stderr, con codice `2`. Un `request_id` stringa è riportato anche in una risposta di errore, altrimenti il campo vale `null`. La versione del contratto richiede l’intero `1`. L’envelope rifiuta valori numerici non finiti. `bikecraft core-schema` stampa gli schemi JSON di request, response e payload delle operazioni inventariate con la versione del contratto. L’esportazione e il riferimento Python condividono i modelli di payload. Il comando di esportazione può essere eseguito anche senza importare il modulo del riferimento.

La firma del riferimento attuale usa `engine.id` uguale a `python-reference`, la versione del pacchetto come `engine.version` e `legacy-python-0.1.0` per `geometry`, `wheels`, `tubes` , `front_end` e `seating` in `generator_versions`. I metadati host riportano l’origine e SHA-256 del catalogo pacchettizzato. Una richiesta JSON v1 non porta risorse di catalogo sostitutive. [Boundary models](../../src/bikecraft/core_contract.py) · [Adapter Python](../../src/bikecraft/reference_engine.py)

L’esecuzione valuta l’input e costruisce un risultato in memoria. Una richiesta riuscita restituisce un risultato completo. Una richiesta fallita restituisce errori strutturati e lascia il documento fornito dal chiamante disponibile come ultima revisione valida. I vincoli originali continuano a governare la stessa transazione anche se il patch modifica i blocchi. Le integrazioni possono scegliere come mostrare o conservare l’ultima revisione valida.

Il client si basa su `code` e `path` per classificare e localizzare gli errori. `path` è un puntatore JSON relativo alla richiesta, con `""` per la radice. `message` è testo diagnostico. La matrice confronta il codice, il percorso quando previsto, la struttura della risposta e l’assenza del risultato su errore. Messaggi localizzati o dettagli Pydantic sono informativi.

| Codice | Significato e percorso |
| --- | --- |
| `unsupported_version` | Versione presente ma diversa dall’intero `1`, su `/contract_version`. |
| `invalid_request` | Envelope malformato o payload con valori fuori dal dominio JSON. Il puntatore identifica il campo quando disponibile. |
| `unknown_operation` | Operazione assente dall’inventario, su `/operation`. |
| `validation_error` | Payload o modello di dominio non valido. Il puntatore indica un campo del payload quando la sua posizione è certa, altrimenti `/payload`. |
| `geometry_error` | Vincolo, solve o operazione di compatibilità rifiutati dall’implementazione di dominio, su `/payload`. |
| `internal_error` | Errore imprevisto dell’adapter, alla radice. |

## Parità e misurazione

Confrontare prima invarianti indipendenti, poi le uscite del riferimento con quelle delle implementazioni successive. Per coordinate, lunghezze e spessori applicare una tolleranza assoluta di `1e-6 mm`, per gli angoli `1e-8 °`, per componenti di versori `1e-9` e per i volumi teorici `1e-3 mm³`. Confrontare esattamente versioni del contratto e documento, identificatori, enum, `null`, riferimenti, codici di errore e ordine quando significativo, come stazioni di profilo e righe CSV richieste. Engine e generatori si confrontano con le versioni previste per la prova. Escludere dalla parità testuale la diagnostica e la serializzazione dei float. Il controllo rispetto all’interasse arrotondato nel file di prova ammette `1 mm` e resta distinto dalla tolleranza tra implementazioni. Per SolidCraft e STEP usare verifiche geometriche degli artefatti. [Fixture congelate](../../tests/fixtures/core_contract/v1/manifest.json) · [Prove indipendenti](../../tests/test_core_contract.py)

Usare la stessa revisione, le stesse fixture e lo stesso catalogo nei confronti. Da un checkout installato, il comando seguente registra la baseline Python locale. L’opzione `--cad-runs 3` aggiunge misure SolidCraft separate per gli assiemi flat e drop, comprensive di avvio della sessione, build, verifiche ed export nativo/STEP. La riapertura STEP si verifica separatamente.

```sh
PYTHONPATH=src python scripts/benchmark_core.py --iterations 100 --warmups 10 --cad-runs 3 --output build/core-baseline.json
```

Il rapporto registra ambiente, revisione Git, impronta dei sorgenti Python e del catalogo e, per fixture, byte e SHA-256 del documento. Distingue il solve con envelope dalla preview con serializzazione del modello e SVG. Per ciascuna misura riporta la prima chiamata per fixture a processo già avviato, p50 come mediana, p95 con nearest rank e campioni dopo warmup. L’avvio dell’interprete e degli import resta escluso, come il layout browser. Il picco `tracemalloc` viene da una chiamata separata. Il picco RSS è cumulativo per processo, se disponibile sulla piattaforma. La baseline descrive il costo osservato e serve da riferimento per confronti successivi. [Runner](../../scripts/benchmark_core.py)

### Baseline registrata — 6 novembre 2026

[Risultati e campioni completi](../research/core-python-baseline.json), misurati sulla revisione `f400f4e4a2b45d27dfd503a237e6ee4e4061a0a3` con checkout pulito: Apple M1 Pro, 8 CPU logiche, 16 GiB RAM, macOS 26.6.2 arm64, Python 3.12.13. Modello CPU e RAM verificati separatamente con `sysctl`; il runner limitato nei permessi riporta solo `arm` come fallback del modello. 10 warmup e 100 campioni per operazione/fixture. I numeri seguenti sono millisecondi; non includono rendering o interazione del browser.

| Fixture | Solve p50 | Solve p95 | Preview p50 | Preview p95 |
| --- | ---: | ---: | ---: | ---: |
| road | 0.629 | 0.861 | 0.503 | 0.691 |
| gravel | 0.625 | 0.791 | 0.493 | 0.603 |
| rigid_mtb | 0.633 | 0.787 | 0.506 | 0.626 |
| bent_seat | 0.671 | 0.805 | 0.568 | 1.347 |
| assembly_flat | 0.852 | 1.050 | 0.640 | 0.766 |
| assembly_drop | 0.930 | 1.118 | 0.718 | 0.825 |

Il CAD è misurato separatamente su tre esecuzioni per assieme: flat p50 **1.459 s**, p95 **1.496 s**, 27 corpi; drop p50 **1.616 s**, p95 **1.636 s**, 47 corpi. Tutte le validazioni dei sei build sono passate. Con tre campioni il p95 è semplicemente il massimo osservato; queste misure sono descrittive e non costituiscono una soglia CI. Il rapporto contiene anche dimensione e impronta delle fixture, picchi di allocazione Python e RSS cumulativo. Le prove d’integrazione verificano separatamente la riapertura STEP.

La regressione browser di Studio rimane in CI. CORE-01 conserva il flusso dell’editor, quindi le nuove prove UX della SOP si applicheranno quando cambierà l’interazione. [UX-SOP](studio-ux.md#sop-obbligatoria-per-ogni-modifica-di-studio)

## Implementazione Rust

CORE-02 implementa le 11 operazioni di dominio in Rust e lascia `import.csv` all’host. Il [contratto del confine nativo](core-rust-native.md) documenta le capabilities, l’errore `host_operation`, il parsing JSON standard e le differenze nella molteplicità degli errori. La baseline Python e le tolleranze restano il riferimento di confronto.


L’incremento R2 aggiunge `assembly.seating` alle operazioni di dominio e `seating_changes` alla transazione `project.geometry`. Le capabilities correnti contano 12 operazioni di dominio; `import.csv` rimane host. `seating` è una famiglia generatrice esplicita. Il documento di assieme conserva la versione 1: il nuovo campo è opzionale e i file precedenti si normalizzano con `seating:null`. Vedere [contratto sella/reggisella](seating-assembly.md).

La revisione della sagoma sella usa `seating:rust-0.2.0` e `seating:legacy-python-0.2.0`; le altre famiglie restano alla versione 0.1.0. La forma risolta include scocca per sezioni e rail schematici. Il documento mantiene gli stessi parametri e la versione 1.


## Incremento trasmissione

`assembly.drivetrain` aggiunge la tredicesima operazione di dominio; `project.geometry` accetta `drivetrain_changes`. Il campo assieme opzionale `drivetrain` conserva la versione documento 1; i file precedenti rimangono leggibili. La nuova famiglia usa `drivetrain:rust-0.1.0` / `drivetrain:legacy-python-0.1.0`. Quote, primitivi e risultati dei rapporti seguono il [contratto trasmissione](drivetrain-assembly.md). Le capabilities correnti sono la fonte delle revisioni dei generatori: geometria, avantreno e sella sono alla revisione 0.2; tubi e ruote alla 0.1.
