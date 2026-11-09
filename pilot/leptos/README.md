# Pilot Leptos opt-in

Questa prova locale usa Leptos 0.8.14 per un solo flusso: cambia il reach,
valida il dato e aggiorna il disegno laterale con `project.geometry` nel
Worker WASM BikeCraft esistente. **Annulla** ripristina la precedente revisione;
sono conservate al massimo 50 modifiche. Il progetto iniziale è una copia di
studio nuova, distinta dalla sessione dello Studio normale. Non salva né apre
progetti, non migra pannelli, non cambia MCP e non sostituisce Studio. La
pagina pilota è in italiano; restano da verificare altre lingue e screen reader.

Decisione di adozione di #53: [Decisione di chiusura](#decisione-di-chiusura-di-53). Il pilota resta opt-in.

Il prototipo viene servito solo dal lanciatore esplicito: lo Studio normale
risponde 404 a `/pilot`. L'avvio carica il catalogo e le versioni dal normale
bootstrap locale; `CoreClient` verifica il Worker e la versione del motore.
Input non valido o fallimento del calcolo lasciano visibile l'ultimo disegno
valido. Usare un valore maggiore di 100 e minore di 700 mm. La prova non è una
misurazione di parità con BikeCAD Pro.

## Avvio riproducibile

Servono Rust con target `wasm32-unknown-unknown`, Python del progetto,
`wasm-bindgen` 0.2.106 e gli asset core WASM usuali di Studio. Le dipendenze
Rust del pilot sono isolate e bloccate nel suo `Cargo.lock`. La prima build può
richiedere la rete per scaricarle; dopo il download Cargo può lavorare offline.

```sh
export PYTHONPATH="$PWD/src"
export BIKECRAFT_WASM_BINDGEN="/percorso/a/wasm-bindgen"
python pilot/leptos/build.py
python pilot/leptos/serve.py --port 8776
```

Aprire `http://127.0.0.1:8776/pilot`; l'indirizzo normale dello Studio rimane
separato. Per la prova Chrome installare Playwright locale e avviare in un altro
terminale `node pilot/leptos/smoke.cjs`; `BIKECRAFT_PILOT_URL` seleziona la
porta, `BIKECRAFT_BROWSER_CHANNEL=chrome` il browser. La prova verifica
Worker, assenza di richieste di anteprima server, validazione, recupero,
annullamento, tastiera, 390 px e zoom Chrome reale 200%. Il JSON con misure e
screenshot finisce in `build/leptos-pilot/`.

## Prima misurazione locale

Su macOS arm64, Node 22.23.4, Chrome 156.0.8078.81 e sorgente core `0313a7e`, una
singola esecuzione ha registrato avvio 275/152/135 ms e modifica 28/28/25 ms
per desktop/390 px/200%, rispettivamente. Il WASM del solo pilot pesa 334.074
byte; non include il WASM del core nel Worker. Le misure usano tempo da
navigazione a disegno pronto e da invio quota a disegno aggiornato; sono prove
singole, non benchmark né confronto con Studio. `performance.memory`, quando
esposto, misura solo una stima non standard del processo pagina e non la memoria
completa del Worker. Il report registra anche etichetta input, regione live e
nome del disegno: non sostituisce audit di accessibilità o prove con screen
reader. Per confronti futuri usare stessa macchina, revisione, browser,
condizioni di cache e campioni ripetuti per entrambi i frontend.

Riferimenti: [Leptos 0.8.14, componenti e mount](https://github.com/leptos-rs/leptos/blob/v0.8.14/README.md) · [Leptos, proprietà degli input](https://github.com/leptos-rs/leptos/blob/v0.8.14/docs/COMMON_BUGS.md).

Per un confronto descrittivo locale, `node pilot/leptos/compare.cjs` registra
tre campioni alternati per Studio e pilot nello stesso browser, con avvio,
modifica reach, stima heap pagina e conteggi DOM utili a impostare un audit.
Nel campione raccolto Studio avvia in 290/229/244 ms e aggiorna in 126/122/119
ms; il pilot in 129/123/126 ms e 36/33/34 ms. I due frontend hanno ambiti
molto diversi (Studio offre molti pannelli, il pilot un solo campo): questi
numeri non dimostrano un vantaggio di framework. Il confronto non include la
memoria del Worker; i conteggi di elementi non sono punteggi di accessibilità.
Le misure grezze sono in `build/leptos-pilot/comparison.json`.

## Confronto edit e annulla con Worker verificato

Il confronto esteso usa lo stesso documento di bootstrap, viewport 1100 × 844,
scala 1, lingua `it-IT`, browser e Worker. Ogni campione modifica il reach da
382 a 410 mm e annulla. Il test controlla l'avvio di `/core-worker.js`, il
successo di `project.geometry`, il ripristino tramite `preview`, l'assenza di
`/api/preview`, e l'uguaglianza fra frontend dei documenti e degli SVG restituiti
dal core. Verifica anche che il disegno visibile cambi e ritorni allo stato
iniziale. Un controllo fallito interrompe la prova senza scrivere un nuovo
report. L'ordine di esecuzione dei frontend alterna a ogni coppia.

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome BIKECRAFT_COMPARE_SAMPLES=10 \
  node pilot/leptos/compare.cjs
```

Il numero di coppie è configurabile da 3 a 100; il report locale
`build/leptos-pilot/comparison.json` contiene campioni grezzi, mediana, p95
nearest-rank e impronte degli output, dello script, del Worker e dei WASM.
L'avvio usa contesti nuovi nello stesso processo browser, non un riavvio a
freddo. Cache e carico dell'host non sono controllati. La durata Worker è il
tempo tra invio e ricezione del messaggio, non tempo CPU. La stima heap
non standard riguarda la pagina, include la strumentazione e non misura la
memoria del Worker o il totale. Conteggi DOM e regioni live non sono un audit
accessibilità.

Esecuzione locale su macOS arm64, Node 22.23.4, Chrome 156.0.8078.81,
base `864189915184c3f6e233f13a1b215c91a5d3dae2` con lo script modificato
(SHA-256 `4f5bbf635fd2a710e8932aca928fe4de919b034c7eb3be202007d48c146cbd7f`),
dopo prove preliminari e con dieci coppie:

| Misura | Studio mediana / p95 | Pilot mediana / p95 |
| --- | ---: | ---: |
| Avvio | 245,8 / 281,8 ms | 131,7 / 185,1 ms |
| Modifica fino a disegno | 122,0 / 125,9 ms | 32,1 / 36,7 ms |
| Annulla fino a disegno | 26,9 / 29,8 ms | 27,3 / 29,6 ms |
| Messaggio Worker modifica | 4,3 / 4,6 ms | 7,8 / 16,8 ms |
| Messaggio Worker annulla | 7,2 / 8,9 ms | 9,2 / 17,0 ms |

I p95 di dieci campioni coincidono con il massimo osservato e non stimano
una coda stabile. Studio espone molti più controlli del pilot (in questa prova
678 input contro uno), quindi non si può attribuire la differenza al solo
framework. Questo confronto non giustifica da solo una migrazione: restano
memoria complessiva, uso prolungato, accessibilità con tecnologie assistive,
manutenzione e flussi equivalenti da verificare. Non è una misura di parità
con BikeCAD Pro.

## Due controlli minimi equivalenti

Il server pilota espone anche `/pilot-js`: un controllo JavaScript separato
con lo stesso contenuto, stile e `pilot-bridge.js` del controllo Leptos. Entrambi
usano il Worker esistente, validano reach, mantengono al massimo 50 stati e
supportano annullamento e recupero. Non è il frontend Studio completo.
La prova seguente confronta etichette, stato, errore, navigazione da tastiera,
Worker, output e annullamento a desktop e 390 px:

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/equivalence.cjs
BIKECRAFT_BROWSER_CHANNEL=chrome BIKECRAFT_COMPARE_SAMPLES=10 \
  node pilot/leptos/compare-equivalent.cjs
```

Il secondo comando non sostituisce `compare.cjs`: scrive un rapporto separato
`build/leptos-pilot/equivalent-comparison.json`, con campioni e impronte. Ogni
coppia usa lo stesso progetto, dimensioni, scala, lingua, operazioni, documento
e SVG; controlla anche il disegno visibile e l'assenza di anteprima server.
Misura due modalità: un processo Chrome nuovo per ogni osservazione e un processo
riutilizzato; entrambe usano contesti nuovi. C'è una coppia preliminare esclusa
per modalità e l'ordine dei frontend alterna. L'avvio misura navigazione fino
a pronto, **escludendo** il lancio del processo Chrome. La cache del sistema
operativo e il carico dell'host non sono controllati: il processo nuovo non è
una misura di macchina fredda. I tempi Worker comprendono il messaggio, non
sono tempo CPU. Con dieci campioni il p95 nearest-rank è il massimo osservato.

Per una stima memoria separata, avviare esplicitamente un secondo server di
prova con `--memory-isolation` e usare la sua porta:

```sh
python pilot/leptos/serve.py --port 8777 --memory-isolation
BIKECRAFT_PILOT_URL=http://127.0.0.1:8777 BIKECRAFT_BROWSER_CHANNEL=chrome \
  BIKECRAFT_MEMORY_SAMPLES=5 node pilot/leptos/memory-equivalent.cjs
```

L'opzione applica COOP/COEP solo a quel server pilota; Studio normale non viene
modificato. La prova usa un processo Chrome nuovo per campione e il flag locale
`ForceEagerMeasureMemory`; misura dopo avvio e dopo dieci coppie modifica/undo,
separatamente dai tempi, senza trattenere documenti o SVG nella strumentazione.
Scrive `build/leptos-pilot/equivalent-memory.json` con campioni, mediana,
attribuzioni e disponibilità; un'API non disponibile non diventa zero. La
stima Chromium comprende pagina e Worker associati nel processo corrente, ma
può omettere regioni e aggregare attribuzioni. I byte attribuiti al Worker non
sono la sua memoria totale, né la stima è il picco o il consumo del processo OS.
[Metodo Chrome](https://web.dev/articles/monitor-total-page-memory-usage).

Esecuzione locale su base `d6bf6b10ba86c37fad5489122f1f82cb117877eb` con i
file del pilot modificati, macOS arm64, Node 22.23.4 e Chrome 156.0.8078.81;
viewport 1100 × 844, scala 1, lingua `it-IT`. Dieci coppie per modalità:

| Modalità | Frontend | Avvio mediana / p95 | Modifica mediana / p95 | Undo mediana / p95 |
| --- | --- | ---: | ---: | ---: |
| Processo nuovo | JavaScript | 160,8 / 183,9 ms | 33,4 / 35,2 ms | 27,7 / 28,7 ms |
| Processo nuovo | Leptos | 153,6 / 321,4 ms | 31,8 / 39,0 ms | 27,9 / 34,3 ms |
| Processo riutilizzato | JavaScript | 130,5 / 181,4 ms | 33,0 / 40,7 ms | 27,6 / 41,2 ms |
| Processo riutilizzato | Leptos | 131,3 / 155,9 ms | 32,4 / 35,5 ms | 26,3 / 27,8 ms |

In cinque coppie separate con isolamento, la mediana della stima complessiva
è stata 6.046.506 / 6.173.946 byte per JavaScript e 6.265.621 / 6.719.602 byte
per Leptos, rispettivamente dopo avvio / dieci modifica-undo. In tutti i
campioni Chrome ha attribuito una parte a `/core-worker.js`; l'attribuzione
non misura necessariamente tutte le sue allocazioni. Gli hash del codice,
del core e dei singoli risultati sono nei rispettivi JSON. Campioni così pochi
non stabiliscono una distribuzione affidabile né rappresentano uso prolungato,
altri pannelli o tecnologie assistive. Non si deduce una decisione di migrazione.

## Pannello di studio: manicotto superiore

Nel server pilota opt-in, `/pilot-seat-sleeve` apre un pannello Leptos separato
per il **manicotto superiore** del piantone. Usa una copia del documento di
bootstrap e la stessa operazione Worker `project.geometry` dello Studio. I
quattro campi corrispondono al dialogo Studio: lunghezza e parete visibili,
distanza dalla sommità e gioco nel dettaglio inizialmente chiuso. Aggiunta,
modifica e rimozione aggiornano disegno e riepilogo; annullamento ed errori
lasciano invariata l'ultima revisione valida. Un errore su un campo avanzato
riapre il dettaglio e porta il focus al messaggio o al campo da correggere.

Questo è un esperimento isolato, non un pannello migrato: non apre o salva il
progetto della sessione Studio, non offre il manicotto inferiore, la cronologia
Studio, le altre lingue o il recupero completo da interruzione del Worker. Il
progetto di Studio e MCP non sono modificati. Non è una prova di parità con
BikeCAD Pro né una base sufficiente per una decisione di migrazione.

A server pilota avviato, confrontare con il vero dialogo Studio sulla stessa
configurazione iniziale:

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/sleeve-compare.cjs
node pilot/leptos/sleeve-compare.cjs --zoom
```

La prova verifica i quattro controlli e i loro limiti, tastiera e ritorno del
focus, Escape e annullamento, errore geometrico e correzione, campo obbligatorio
nel dettaglio chiuso, aggiunta, modifica, rimozione, riepilogo, Worker effettivo
e assenza di `/api/preview`. Confronta documenti e SVG restituiti dal core e
controlla che il pilot non modifichi il progetto del server. Passata su base
`6f571bb`, Chrome locale, a 1366 × 768 e 390 × 844 CSS px e a zoom Chrome reale
200% (720 CSS px). Le schermate locali `sleeve-{studio,pilot}-{1366,390,720}.png`
sono in `build/leptos-pilot/`; il precedente smoke reach e la prova di
uguaglianza dei controlli restano verdi. Non sono stati provati screen reader.

### Misura ripetuta del dialogo superiore

`pilot/leptos/sleeve-benchmark.cjs` misura quattro traguardi dopo che il
pannello è stato già selezionato: apertura del dialogo fino al primo campo
focalizzato; invio di lunghezza 300 e distanza 300 fino all'errore focalizzato;
invio dei valori validi 65/1,5/8/0 mm fino a chiusura, focus e disegno; e
rimozione dal dialogo già riaperto fino a chiusura, focus e disegno. La
compilazione dei valori e la selezione iniziale del pannello sono escluse dai
tempi di entrambi. Ogni coppia verifica lo stesso documento iniziale e gli
stessi documenti/SVG dopo aggiunta e rimozione, errore senza mutazione,
Worker effettivo e assenza di anteprima server. I tempi includono Playwright,
Worker e rendering: non sono tempi CPU né misure dell'intera applicazione.

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome BIKECRAFT_SLEEVE_SAMPLES=10 \
  node pilot/leptos/sleeve-benchmark.cjs
```

Il comando salva i campioni in `build/leptos-pilot/sleeve-benchmark.json`.
Un browser viene riutilizzato con un contesto nuovo per osservazione; due
coppie preliminari sono escluse e l'ordine alterna. Cache e carico dell'host
non sono controllati. Le impronte del codice, Worker, WASM e output sono nel
report. [Campioni grezzi di questa esecuzione](evidence/sleeve-comparison-3af0bb0.json).

Su macOS arm64, Chrome 156.0.8078.81, Node 22.23.4, viewport 1366 × 768,
scala 1 e lingua italiana, base `3af0bb0ba295d4bb22a97c68d85fa2fed1c4c121`
con script di misura aggiunto (SHA-256
`39181b1beb6fd607ec91c6144b9743369a56c8b2088b721e719bae8d1bf0fbee`):

| Traguardo | Studio mediana / p95 | Pilot mediana / p95 |
| --- | ---: | ---: |
| Dialogo e focus | 11,9 / 19,9 ms | 7,4 / 8,1 ms |
| Errore e focus | 34,6 / 39,3 ms | 29,6 / 31,0 ms |
| Applicazione e disegno | 19,7 / 43,2 ms | 31,4 / 38,7 ms |
| Rimozione e disegno | 27,6 / 44,1 ms | 28,9 / 31,0 ms |

Sono dieci coppie: il p95 nearest-rank coincide col massimo e non rappresenta
una coda stabile. I WASM e il binario nativo usati erano quelli già compilati
per il pilot `3af0bb0`; il binario nativo ha SHA-256
`d199608f82a0b203d2dca2e2581c025305ad7789a77eaafd1b5a25fb3b652c2e`.
Questa misura non comprende memoria, screen reader o uso prolungato e non
permette conclusioni causali sul framework o sull'adozione.

### Superficie di manutenzione osservata

- Studio usa `src/bikecraft/studio_assets/seat-sleeve.js` (103 righe per
  superiore **e** inferiore), il dialogo in `index.html`, i messaggi di Studio
  nelle sei lingue e il collegamento `commitProjectEdit` in `studio.js` per
  progetto corrente, blocchi e cronologia.
- Il pilot aggiunge `pilot/leptos/src/sleeve.rs` (198 righe, solo superiore),
  funzioni nel `pilot-bridge.js` condiviso e stile nel `pilot-style.css`;
  `sleeve-compare.cjs` contiene 126 righe di confronto funzionale. Riusa
  `CoreClient`, `core-worker.js`, `project.geometry`, riepilogo e messaggi di
  errore dal catalogo Studio. Etichette e alcuni stati del pilot restano invece
  scritti in italiano nel componente.
- Il pilot usa quattro dipendenze Rust dirette dichiarate nel proprio manifest;
  il lock contiene 194 voci di pacchetto per l'intero pilot. Non equivale a
  194 dipendenze aggiunte dal pannello e non è un punteggio di rischio.

Questi inventari descrivono file e duplicazioni, non il costo o la produttività
per riga. Il pilot non copre inferiore, selezione del progetto attivo, blocchi,
salvataggio, cronologia Studio, altre lingue o recupero completo del Worker;
lo screen reader non è stato provato. La prova è limitata al dialogo superiore.

### Audit accessibilità comparato del manicotto

Su base `bdde201`, Chrome locale 156 su macOS, il confronto dei due dialoghi
verifica anche nome e descrizione accessibili, dialogo modale, navigazione Tab
senza raggiungere i controlli sottostanti, `role=alert` e focus sull'errore.
Passano tastiera, Escape, correzione, rimozione e reflow a 390 CSS px; passa
anche Chrome con zoom reale 200% (720 CSS px). La seguente prova aggiunge testo
radice al 200%, colori forzati e movimento ridotto emulati insieme a 390 px:

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/sleeve-compare.cjs --accessibility
node pilot/leptos/sleeve-compare.cjs --zoom --large-text
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/sleeve-preferences.cjs
node pilot/leptos/sleeve-preferences.cjs --zoom
```

Il pilot legge il solo `large_text` booleano dalla versione 1 delle preferenze
salvate di Studio e lo aggiorna anche quando cambia in un'altra scheda. Un dato
assente, non leggibile o malformato usa il testo normale. La lettura verifica
versione e campo interessato, non valida le altre preferenze; queste restano
indipendenti, inclusa la lingua italiana del pilot. Il testo passa da 16 a
18 px con le impostazioni predefinite. I controlli verificano la variazione
misurata e il flusso completo a 390 px e a zoom Chrome reale 200%.
La localizzazione e gli altri limiti funzionali restano differenze per l'adozione.
Il test ispeziona ruolo, testo e focus dell'errore, ma non prova cosa venga
annunciato o se sia ripetuto da uno screen reader. Non è stata eseguita una
verifica con screen reader né con axe-core (non disponibile nell'ambiente); i
colori forzati sono emulati, non una prova con un tema di sistema reale. Questi
controlli non equivalgono a una certificazione di accessibilità.

### Esperimento del ponte verso un host

`node pilot/leptos/host-experiment/witness.mjs` esegue un host fittizio e il
controller in `host-experiment/bridge.mjs`. È una prova del contratto, non monta
ancora Leptos nello Studio e non usa il Worker reale. L'host fornisce snapshot
`{revision, ready, value}`, sottoscrizione con cleanup e `commit(value,
expectedRevision, signal)`. Il solo `value` è il manicotto superiore: il ponte
non detiene documento, disegno, cronologia o Worker. L'host pubblica lo snapshot
aggiornato prima della risposta positiva `{ok:true, revision}`; rifiuti e
fallimenti restano espliciti. Una revisione diversa o un blocco durante la
richiesta impediscono di mostrare come attuale una risposta superata.

L'host deve verificare atomicamente revisione, lock e cancellazione prima di
scrivere; `AbortSignal` non può annullare una modifica già accettata. Lo
smontaggio cancella la sottoscrizione, segnala l'aborto e ignora ogni risposta
successiva. Il test copre modifica, errore, indisponibilità, blocco prima e
durante una richiesta, cambio documento e smontaggio. La prova usa un host
finto, quindi non dimostra ancora recupero o comportamento transazionale di
Studio.

L'integrazione opt-in nello Studio, descritta più avanti, collega il componente
a `commitProjectEdit`, usa lock e documento reali, mantiene il fallback JS e
verifica i percorsi principali; questa prova con host fittizio resta distinta
e non dimostra da sola il comportamento dello Studio. Non viene affermata
parità o idoneità alla migrazione.

### Componente Leptos collegato a un host fittizio

Il server pilota locale espone anche `/pilot-host-sleeve`: monta un vero
componente Leptos con i quattro campi del manicotto superiore e usa
`host-experiment/bridge.mjs`. L'host fittizio in `assets/host-sleeve.js`
possiede documento, revisione e cronologia; il componente riceve solo lo
snapshot ridotto, lo stato di disponibilità, gli errori e la conferma. Non
crea Worker, disegno, documento o cronologia. L'host controlla revisione,
blocco e cancellazione prima di applicare la modifica.

A server pilota avviato, verificare con Chrome locale:

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/host-experiment/browser.cjs
node pilot/leptos/host-experiment/browser.cjs --zoom
```

La prova esercita modifica e rimozione, errore e focus, lock prima e durante
una richiesta, cambio documento durante una richiesta e smontaggio con
cancellazione; verifica anche che non venga creato alcun Worker. Passata a
1366 e 390 CSS px e a zoom Chrome reale 200% (720 CSS px). L'host è fittizio:
non dimostra ancora integrazione con `commitProjectEdit`, lock o recovery reali,
cronologia e salvataggio Studio. La vista è un pannello inline solo italiano,
non ancora il dialogo Studio; non sono stati provati screen reader. La wheel
sperimentale precedente non include automaticamente questa nuova pagina.

### Wheel runtime sperimentale con pilot

Il normale build non include il pilot e non richiede strumenti Rust aggiuntivi.
Per costruire una wheel sperimentale macOS arm64 dallo stesso checkout:

```sh
python scripts/build_macos_wheel.py --with-leptos --out-dir build/pilot-wheel
```

Il comando prepara core nativo, WASM Studio e pilot in directory private
e scrive la wheel sperimentale in una destinazione separata, priva di wheel BikeCraft.

Per confezionare invece una wheel **separata e sperimentale** da asset già
compilati, preparare prima il pilot con
`python pilot/leptos/build.py`; quindi attivare l'hook runtime esistente e
passare la directory dei suoi due file già generati:

```sh
HATCH_BUILD_HOOK_ENABLE_CUSTOM=true \
BIKECRAFT_WHEEL_RUNTIME=/percorso/runtime-staged \
BIKECRAFT_WHEEL_LEPTOS="$PWD/build/leptos-pilot" \
python -m hatchling build -t wheel -d build/pilot-wheel
```

`BIKECRAFT_WHEEL_RUNTIME` contiene il binario e i quattro asset WASM già
richiesti dall'hook runtime. La compilazione del pilot è esplicita e separata;
l'hook copia soltanto file già presenti, non esegue Cargo né accede alla rete.
Usare asset prodotti dalla stessa revisione: la verifica RECORD garantisce
l'integrità dei byte installati, non la provenienza o la corrispondenza del
runtime allo snapshot sorgente. La wheel sperimentale ha lo stesso nome/versione
della wheel runtime ordinaria: conservarla e installarla separatamente.

Dopo installazione in un ambiente isolato, `python -m bikecraft.leptos_pilot`
avvia il server sperimentale su localhost. Studio normale non espone le rotte
pilot. L'avvio verifica i dieci asset nel RECORD della wheel e ogni risposta
controlla nuovamente i propri byte; asset mancanti o alterati sono rifiutati.
In un'installazione temporanea e modificabile, eseguire con quell'interprete
`python /percorso/BikeCraft/pilot/leptos/wheel-witness.py`: controlla rotte,
contenuto e rifiuto di asset alterati, ripristinandoli al termine. Per aprire
lo Studio con il manicotto sperimentale usare
`python -m bikecraft.leptos_pilot --studio` e seguire l’indirizzo indicato. L’avvio Studio ordinario e MCP non
attivano questa funzione.

### Prerequisito di transazione Studio con guardia

`commitProjectEdit` accetta facoltativamente un settimo argomento
`{signal, isCurrent, onRecovered?}`. La guardia non crea una transazione né
aggira i lock: il chiamante deve far sì che `isCurrent()` controlli generazione,
contesto e permessi, inclusi i lock. Una funzione che non restituisce `true` o
che genera un'eccezione rifiuta la modifica. Il documento corrente all'avvio
(o `expectedDocument`, se dato) deve rimanere identico; segnale e guardia sono
controllati prima dell'invio e dopo la risposta, prima di history/render.
Una richiesta scartata restituisce `false` e non invoca callback di successo o
fallimento; se lo stato mostra ancora l'attesa della sola richiesta scartata,
lo stato precedente viene ripristinato.

Se il Worker fallisce, la richiesta con guardia restituisce `false`: **Riprova**
riavvia il Worker ma non ripete la modifica. Dopo il riavvio viene richiamato
`onRecovered`, se fornito, soltanto se la guardia è ancora valida. Il chiamante
può quindi richiedere una nuova azione esplicita. I chiamanti senza guardia
mantengono il retry precedente. Il segnale non annulla un calcolo già avviato;
impedisce di applicarne il risultato. Il test reale con risposte Worker
sospese è `node scripts/guarded_transaction_smoke.cjs` con Studio locale e
Playwright in `NODE_PATH`: copre cancellazione, predicato cambiato durante la
richiesta, lock reale e rifiuto del motore, modifica concorrente, undo/redo,
salvataggio/riapertura e recovery guardato/non guardato. Il cambio di predicato
in volo simula il lock comunicato dal futuro host; l'editor reale non permette
un cambio lock interattivo mentre Studio è occupato. L’editor Leptos opt-in
usato nello Studio si collega a questa API.

### Manicotto superiore nello Studio, su richiesta

Dopo il build esplicito del pilot (`python pilot/leptos/build.py`) avviare il
server sorgente `python pilot/leptos/serve.py` e aprire
`http://127.0.0.1:8776/?leptos_sleeve=1`. I pulsanti esistenti dei manicotti
superiore e inferiore aprono lo stesso dialogo sperimentale Leptos nella lingua
corrente di Studio (italiano, inglese, tedesco, spagnolo, francese o portoghese).
Il riferimento dell'inferiore è il centro del movimento; quello del superiore è
la sommità del piantone. Il progetto, i lock, il Worker e la cronologia restano
quelli di Studio. Annullando si scarta anche una risposta
ancora in arrivo; se il Worker si interrompe, il dialogo si chiude e **Riprova**
riavvia il motore senza riapplicare automaticamente la modifica.

L'indirizzo senza opzione non carica il pilot. Se il caricamento fallisce resta
l'editor standard con un avviso localizzato. La wheel sperimentale opt-in supporta lo stesso percorso tramite
`python -m bikecraft.leptos_pilot --studio`; la wheel ordinaria e lo Studio
avviato normalmente non espongono le risorse del pilot.

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/host-experiment/studio-browser.cjs
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/host-experiment/both-sleeves.cjs
node pilot/leptos/host-experiment/both-sleeves.cjs --zoom
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/host-experiment/studio-browser.cjs --large-text
node pilot/leptos/host-experiment/studio-browser.cjs --zoom
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/host-experiment/studio-fallback.cjs
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/host-experiment/studio-locales.cjs
node pilot/leptos/host-experiment/studio-locales.cjs --zoom
```

Per provare nel browser il rifiuto di un file realmente alterato, usare soltanto
un'installazione temporanea e modificabile, con il server installato già avviato:

```sh
BIKECRAFT_PILOT_TAMPER_FILE=/percorso/ambiente/bikecraft/_leptos_pilot/studio-sleeve-experiment.js \
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/host-experiment/studio-tamper.cjs
```

Il test ripristina i byte nel blocco `finally`; in caso di interruzione forzata
reinstallare la wheel nella copia temporanea. Controlla risposta 503, avviso e
apertura dell'editor standard.

Le prove coprono modifica, annulla, errore, richiesta sospesa, recovery, lock,
undo/redo, salvataggio/riapertura, rimozione selettiva e confronto dei due
manicotti tra editor standard e Leptos; anche fallback,
390 CSS px, preferenza testo grande, sei lingue e zoom Chrome reale 200%
in inglese. La prova con Worker sospeso è un test controllato, non una prova
con screen reader. Questi comandi sono opt-in:
richiedono il build Leptos separato e non fanno parte del gate ordinario; il
witness della guardia, che non richiede Leptos, è invece nel gate ordinario.

### Confronto nello Studio integrato

Avvia il server sorgente del pilota dopo aver compilato WASM di Studio e
Leptos. Il confronto apre lo stesso Studio con e senza l'opzione del manicotto,
alterna l'ordine e verifica progetto e SVG identici dopo modifica e annullamento.

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/host-experiment/studio-benchmark.cjs
```

Per la misura di memoria, separata dai tempi, riavvia il server del pilota
con `--memory-isolation` ed esegui lo stesso comando con `--memory`.
Le stime Chromium includono la pagina e i Worker associati, quando l'API
è disponibile; la scomposizione per attribuzione è in
[Memoria pagina e Worker](#memoria-pagina-e-worker-nello-stesso-flusso). I
campioni e le impronte degli asset sono sotto
`build/leptos-pilot/`. Queste misure riguardano un solo pannello e non
quantificano memoria del processo, uso prolungato o accessibilità assistiva.

#### Risultati e decisione sul pilota

Prove del 9 novembre 2026 su `1634a36`, Chrome 156 su macOS arm64,
1366 × 768, scala 1, lingua italiana. Le due varianti hanno restituito
gli stessi documenti e SVG in ogni coppia. Entrambe hanno usato un solo
Worker Studio. Le mediane dei tempi su 10 coppie sono in millisecondi.

| Operazione | Editor standard | Editor Leptos |
| --- | ---: | ---: |
| Studio pronto dopo la navigazione | 255 | 234 |
| Editor disponibile dopo la navigazione | 255 | 244 |
| Dialogo aperto con focus sul primo campo | 16 | 25 |
| Errore visibile con focus | 37 | 41 |
| Modifica applicata e focus ripristinato | 36 | 39 |
| Annullamento con progetto ripristinato | 38 | 23 |

Nel caso standard il massimo di avvio è 899 ms a fronte di una mediana
di 255 ms. Con questo campione e il carico variabile del Mac, il
contributo del frontend alla differenza di avvio resta indeterminato. L'opzione ha richiesto
506.348 byte di risorse specifiche del pannello in ogni coppia.

Nella sessione separata, con cinque coppie e isolamento tra origini,
la stima mediana di Chrome per pagina e Worker associati è passata da
10,99 a 11,67 MB all'avvio e da 12,26 a 12,56 MB dopo dieci modifiche
annullate. Le cifre dipendono dalle regioni attribuite da Chrome.
Memoria totale e picco del processo sono fuori dal metodo di stima.

La wheel della revisione `97cec5f` è stata verificata con tutte le sei
lingue a 390 px, in inglese al 200%, con tastiera, blocco, recupero del
Worker e ripiego su risorsa alterata. Resta da verificare l'uso con
screen reader. Il pannello riusa Worker, cronologia e dizionario di
Studio. Per manutenerlo servono anche il componente, il ponte e la
build opzionale. L'editor standard serve ancora per il manicotto
inferiore e come ripiego.

**Decisione**. Mantenere il manicotto Leptos come opzione sperimentale.
Questo confronto riguarda un singolo pannello e mostra differenze
di segno diverso nei tempi, oltre al costo aggiuntivo degli asset.
Il passaggio predefinito a Leptos e l'estensione ad altri pannelli
restano decisioni separate. Il pacchetto sperimentale distribuisce il
pilota separatamente.

[Campioni dei tempi](evidence/embedded-comparison-1634a36.json) ·
[Campioni della memoria](evidence/embedded-memory-1634a36.json)

### Memoria pagina e Worker nello stesso flusso

Il gap della prova del 9 novembre era il solo totale Chromium. La modalità
`--memory` del confronto integrato ora scompone ogni stima secondo
l'attribuzione che Chromium dichiara: **pagina** (solo scope `Window`),
**Worker** (solo `core-worker.js`), **misto** e **non attribuito** (DOM e
memoria `Shared`, che non hanno scope). Lo stesso documento e le stesse
operazioni (manicotto superiore, errore, applica, annulla, poi altri nove
cicli) girano nello stesso Studio con e senza l'opzione, in coppie alternate,
con un processo Chrome nuovo per campione, `ForceEagerMeasureMemory`,
server `--memory-isolation` e Chrome headless; documenti e SVG sono
confrontati in ogni coppia. Non usa desktop, VoiceOver, BikeCAD né byte
trasferiti (Resource Timing non è memoria).

```sh
BIKECRAFT_PILOT_URL=http://127.0.0.1:8777 BIKECRAFT_BROWSER_CHANNEL=chrome \
  BIKECRAFT_EMBEDDED_SAMPLES=5 node pilot/leptos/host-experiment/studio-benchmark.cjs --memory
```

Cinque coppie, base `e6b82a3` (albero pulito, sorgenti di `acc10e4` più lo
script di misura), Chrome 156.0.8078.81 su macOS arm64, Node 22.23.4,
1366 × 768, lingua italiana. Mediane per gruppo e mediana delle differenze appaiate (Leptos meno
standard) con intervallo tra le coppie, in byte; il WASM del core, il WASM
Leptos e il binario nativo provengono da una compilazione precedente con crate,
lockfile e sorgenti Rust del pilot identici (impronte nel
[JSON](evidence/embedded-memory-split-e6b82a3.json); binario nativo SHA-256
`6fd615a7ded5533156c6da871d41b30addc26f1f1c1a936c51a590c22816ae19`).

| Voce Chromium | Avvio standard | Avvio Leptos | Differenza appaiata (min…max) |
| --- | ---: | ---: | ---: |
| Totale | 11.360.575 | 12.049.125 | +688.550 (+685.858…+691.960) |
| Attribuito al Worker | 475.638 | 475.742 | +104 (costante) |
| Attribuito alla pagina | 3.083.244 | 8.550.342 | +4.394.011 (+2.179.445…+6.233.614) |
| Non attribuito | 7.790.642 | 3.023.041 | −3.708.205 (−5.545.168…−1.493.691) |

| Voce Chromium | Dopo 10 cicli standard | Dopo 10 cicli Leptos | Differenza appaiata (min…max) |
| --- | ---: | ---: | ---: |
| Totale | 12.696.310 | 12.942.382 | +253.303 (+218.426…+487.038) |
| Attribuito al Worker | 512.886 | 512.990 | +104 (costante) |
| Attribuito alla pagina | 9.004.078 | 5.351.878 | −2.931.185 (−4.126.656…+5.200.237) |
| Non attribuito | 3.123.923 | 7.077.119 | +3.418.119 (−4.947.038…+4.428.047) |

Lettura, con i limiti:

- Solo il **totale** e il **byte attribuito al Worker** sono stabili. Il
  totale Leptos supera lo standard di circa 0,69 MB all'avvio (circa 6%) e di
  circa 0,25 MB dopo i cicli, con differenze appaiate da +218 a +487 kB.
- Il Worker è lo stesso nelle due varianti: Chromium gli attribuisce 104 byte in
  più, una differenza trascurabile. Quel valore è solo l'heap JavaScript
  attribuito a `core-worker.js` (circa 0,5 MB); la memoria lineare del
  WASM del core non vi compare con scope e sta con tutta probabilità nella
  voce `Shared` senza attribuzione. **La memoria totale del Worker non è
  separabile** con questo metodo e non va dedotta né dai totali né dai byte
  trasferiti.
- La ripartizione fra pagina e non attribuito oscilla di milioni di byte tra
  coppie e tra esecuzioni (due esecuzioni della stessa variante standard danno mediane di 4,0 e
  3,1 MB di pagina all'avvio): dipende dal momento del GC e da come Chromium aggrega
  `Shared`. Non deve essere letta come "Leptos usa 4 MB in più nella pagina".
  L'unico dato robusto sul costo del pannello è il totale; la somma di pagina, misto e non attribuito (totale meno
  Worker) segue quasi del tutto il totale.
- Cinque coppie e un solo pannello: i valori massimi/minimi non sono code
  stabili. Chromium può omettere regioni; non è memoria del processo OS, picco o
  prova di assenza di perdite. Nessuna decisione di migrazione segue da un solo
  pannello: la decisione resta quella sopra (opzione sperimentale).

[Campioni con scomposizione](evidence/embedded-memory-split-e6b82a3.json)

### Confronto accessibile durante una richiesta

Con il server pilota avviato, eseguire:

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome node pilot/leptos/host-experiment/accessibility.cjs
```

Il confronto usa i dialoghi standard e Leptos in italiano e inglese a 390 CSS
px, con testo grande, colori forzati e movimento ridotto emulati. Interroga l'albero accessibile di Chrome per nome e
descrizione del dialogo, ruolo e testo dell'errore, nome e disponibilità di
Annulla e stato occupato del dialogo Leptos. Una risposta Worker trattenuta
verifica da tastiera Annulla ed Escape, nessuna modifica tardiva, ritorno del
focus e nessuno spostamento se l'utente ha già scelto un altro controllo. Nel
dialogo standard Annulla ed Escape restano disabilitati durante la richiesta;
nel pilot Annulla rimane disponibile. Un nuovo invio cancella il vecchio errore.
Le schermate inglesi sono scritte in `build/leptos-pilot/accessibility-*-en-busy.png`.

Questa prova misura semantica e focus del browser e non dimostra cosa annunci
uno screen reader; non sono stati usati VoiceOver o altri screen reader. Gli
asset compilati Leptos rimangono un prerequisito solo per la prova opt-in.

Il gate locale completo può includere questa prova e quelle di lingua,
interazione e ripiego con `scripts/verify-local.sh --with-leptos`, anche insieme
a `--browser-first`. Il gate compila il pilot nella propria directory, usa prima
il normale server Studio e poi un server pilota separato, e salva log e immagini
tra gli artefatti della verifica. Senza il flag il pilot non viene compilato né
eseguito. Le prove nel gate usano Chromium a 390 CSS px; lo zoom Chrome reale
200% rimane una verifica separata e nessuna prova sostituisce uno screen reader.

### Confronto del manicotto inferiore nello Studio

`studio-benchmark.cjs --lower` misura lo stesso percorso del confronto
integrato, selezionando il manicotto inferiore. Usa due coppie di warmup e dieci
coppie alternate; per ogni coppia confronta documento e SVG iniziali, applicati
e ripristinati, e controlla che Studio usi un solo Worker. L'impostazione dei
campi avviene prima dei tempi di invio; i tempi includono Playwright, Worker e
rendering, non isolano la CPU. Si misurano apertura, errore, applicazione e
**Annulla** della cronologia, non la rimozione del manicotto.

```sh
BIKECRAFT_BROWSER_CHANNEL=chrome BIKECRAFT_EMBEDDED_SAMPLES=10 \
  node pilot/leptos/host-experiment/studio-benchmark.cjs --lower
```

Esecuzione locale macOS arm64, Chrome 156.0.8078.81, Node 22.23.4, viewport
1366 × 768: codice applicativo della revisione `78d32bf` e script sul commit
`e88870e`; directory tracciata pulita durante la prova. I core nativo e WASM
Studio sono stati compilati offline da questa revisione. Il WASM del componente
Leptos è stato riutilizzato da una compilazione precedente dopo confronto
identico di sorgenti e lockfile. I [campioni grezzi](evidence/embedded-lower-comparison-78d32bf.json)
includono condizioni, impronte e risultati per ciascuna coppia.

| Misura | Mediana standard | Mediana Leptos | Mediana differenze appaiate |
|---|---:|---:|---:|
| Studio pronto | 230,80 ms | 232,24 ms | +2,39 ms |
| Editor pronto | 230,80 ms | 241,91 ms | +12,42 ms |
| Apri dialogo | 13,15 ms | 27,08 ms | +14,24 ms |
| Errore | 40,33 ms | 41,53 ms | +2,14 ms |
| Applica | 39,71 ms | 43,51 ms | +3,12 ms |
| Annulla modifica | 37,83 ms | 24,49 ms | −4,12 ms |

Le differenze sono calcolate per coppia, quindi la loro mediana non deve
coincidere con la differenza fra le due mediane. Il browser ha riportato una
mediana di 507.745 byte trasferiti per gli asset aggiuntivi del pilot, contro
zero senza pilot: è Resource Timing, non memoria occupata. I contesti sono
nuovi ma condividono un processo Chrome; cache e carico del computer non sono
controllati. Con dieci campioni il p95 nel file è il massimo. Questa prova
circoscritta mostra un costo di apertura e trasferimento per questo pannello,
ma non stabilisce il comportamento generale dei framework o una decisione di
migrazione; memoria e screen reader non sono stati misurati qui.

## Decisione di chiusura di #53

Redatta il 9 novembre 2026 sulla base `a845404`, con gli script di misura di
`ae96c50`. **Decisione: il manicotto Leptos resta un'opzione sperimentale
opt-in; la migrazione per pannelli (terza e quarta voce di #53) è condizionale
e non applicabile ora.** Nessun pannello viene migrato, Studio standard resta
il predefinito, il ripiego e l'unico editor per tutto il resto, e MCP resta
indipendente dall'interfaccia. Le prove non mostrano un vantaggio che
giustifichi l'adozione e mostrano costi misurati; non escludono però Leptos per
sempre. Il motivo di fondo è che un solo pannello, con differenze di segno
diverso, non basta per cambiare il predefinito di un'interfaccia con 58 moduli
JavaScript e 46 dialoghi.

### Criteri di #53, uno per uno

| Criterio di #53 | Esito | Prova |
| --- | --- | --- |
| Flusso completo in browser: quote, validazione, annulla, disegno | Soddisfatto | `smoke.cjs`, `host-experiment/studio-browser.cjs` a 1366, 390, testo grande e Chrome 200%, `both-sleeves.cjs`, fallback, sei lingue, `accessibility.cjs`, `sleeve-compare.cjs`, `sleeve-preferences.cjs`. Rieseguiti su questa base (escluso `smoke.cjs`): tutti passati |
| Confronto su avvio, memoria, fluidità, accessibilità, manutenzione, con decisione registrata | Soddisfatto con limiti (tabella sotto) e registrato qui | Sezioni precedenti, [fluidità](evidence/embedded-fluidity-ae96c50.json), [inventario](evidence/maintenance-inventory-ae96c50.json) |
| Se il confronto giustifica l'adozione, migrare Studio per pannelli | **Non applicabile ora**: la condizione non è soddisfatta | Motivi e condizioni di riapertura sotto |
| Verifica dei flussi e UX-SOP per ogni pannello migrato | **Non applicabile ora**: nessun pannello migrato | La SOP si applicherebbe a un pannello che diventasse predefinito |

### Che cosa dicono le prove

| Dimensione | Evidenza | Lettura |
| --- | --- | --- |
| Tempi | Studio pronto 267,3 standard / 268,7 Leptos ms; apertura dialogo 18,3 / 37,6; applica 42,1 / 48,7; annulla 27,7 / 35,9 (mediane di 10 coppie). Le prove precedenti davano apertura 16 / 25 ms, e +14 ms per il manicotto inferiore | Il segno di errore e annulla cambia tra esecuzioni; costante solo l'apertura più lenta di Leptos (+7…+31 ms per coppia). Nessun vantaggio dimostrato |
| Memoria | Stima Chromium per pagina e Worker associati: +0,69 MB all'avvio (circa 6%) e +0,25 MB dopo dieci cicli; Worker attribuito invariato (+104 byte) | Costo piccolo ma presente. La scomposizione pagina/non attribuito non è affidabile e la memoria totale del Worker non è separabile (sezione sopra) |
| Fluidità | Nel flusso nessun long task (>50 ms) in entrambe le varianti; interazioni lente (≥16 ms, una per `interactionId`) 7 standard / 6 Leptos in mediana, la più lunga 32 / 40 ms; un long task di avvio in entrambe (63 / 61 ms) | Nessuna differenza rilevabile di blocco del thread principale. Misura con automazione, non un punteggio INP né di frame |
| Accessibilità | Albero accessibile Chromium: ruolo, nome e descrizione del dialogo, `role=alert`, focus, Annulla durante la richiesta, stato occupato, testo grande, colori forzati, 390 px, 200%, sei lingue | Equivalente, con la differenza voluta che Annulla resta attivo nel pilot. **Nessun annuncio VoiceOver verificato** (sotto) |
| Manutenzione | Standard: `seat-sleeve.js` 103 righe, 26 di markup, 28–29 righe di messaggi per file di lingua. Leptos: 506 righe Rust, 228 di raccordo JS, 141 di build/serve, WASM di 462 kB (151 kB compresso), circa 508 kB di asset trasferiti, 4 dipendenze dirette e 194 pacchetti nel lock. Studio: 58 moduli, 37.120 righe, 137 `<details>`, 46 `<dialog>` | Leptos non sostituisce nulla: l'editor standard resta ripiego e per il resto di Studio, quindi si mantengono due implementazioni più una toolchain Rust/wasm-bindgen separata. Sono conteggi, non costo di lavoro |

Lacune colmate ora: la fluidità, elencata in #53 ma finora senza prova oltre
alle latenze, ha una misura di long task e interazioni lente
(`studio-benchmark.cjs`, deduplicata per `interactionId`; il supporto è
verificato con `PerformanceObserver.supportedEntryTypes` e il test fallisce se
l'API manca, invece di riportare zero). L'inventario di manutenzione è
riproducibile con `python pilot/leptos/maintenance-inventory.py`. Le nuove
misure usano Chrome 157.0.8103.39 headless isolato; le precedenti il 156. Una
prima esecuzione scartata, con la metrica delle interazioni ancora etichettata
male, mostrava anch'essa differenze di segno diverso su errore e annulla.

### Chromium contro VoiceOver

- **Provato in Chromium** (albero accessibile, DOM, focus, proprietà ARIA,
  emulazioni): tutto ciò che è nella riga «Accessibilità».
- **Non verificato**: che cosa VoiceOver annunci. Restano da ascoltare
  l'ingresso nel dialogo (titolo e descrizione), l'errore (una volta sola, non
  ripetuto), il ritorno del focus alla chiusura, lo stato occupato con Annulla
  attivo e la correzione dopo l'errore, per standard e Leptos a confronto. Le
  attese derivano dall'albero di Chrome e non sono un risultato.
- Questa decisione non ha usato il desktop, VoiceOver né altri screen reader:
  servirebbe una sessione coordinata con il proprietario.

### Condizioni per riaprire la migrazione

Riaprire la valutazione solo se si verificano tutte queste condizioni:

1. Una prova VoiceOver coordinata sul dialogo, con esito registrato e senza
   regressioni rispetto all'editor standard.
2. Un secondo pannello di tipo diverso (per esempio una lista con selezione dal
   disegno) portato con lo stesso metodo e la stessa batteria di prove, che
   mostri che il costo marginale di asset, memoria e manutenzione non cresce
   pannello per pannello.
3. Un vantaggio ripetuto e riproducibile, su almeno 20 coppie appaiate e con
   intervallo che non attraversa lo zero, in una metrica utile all'utente
   (tempo di risposta, memoria o riduzione misurata di codice duplicato), non
   la sola parità.
4. Un piano di build e distribuzione che porti la toolchain Rust/wasm-bindgen nel
   gate ordinario e nella wheel ordinaria, oppure la decisione esplicita di
   mantenerla opt-in, con ripiego sull'editor standard e MCP indipendente
   conservati.

Il passaggio predefinito a Leptos e l'estensione ad altri pannelli restano
decisioni separate, da prendere dopo queste condizioni e non con questa
chiusura.
