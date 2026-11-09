# Pilot Leptos opt-in

Questa prova locale usa Leptos 0.8.14 per un solo flusso: cambia il reach,
valida il dato e aggiorna il disegno laterale con `project.geometry` nel
Worker WASM BikeCraft esistente. **Annulla** ripristina la precedente revisione;
sono conservate al massimo 50 modifiche. Il progetto iniziale è una copia di
studio nuova, distinta dalla sessione dello Studio normale. Non salva né apre
progetti, non migra pannelli, non cambia MCP e non sostituisce Studio. La
pagina pilota è in italiano; restano da verificare altre lingue e screen reader.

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
