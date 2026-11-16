# Bundle statico di BikeCraft Studio

Questo pacchetto è l'edizione online di BikeCraft: Studio senza il servizio
Python e senza generazione 3D. Il browser esegue il motore Rust in WebAssembly
dentro il Worker reale di Studio; un host nella pagina sostituisce solo il
confine HTTP con il servizio locale. Edizioni, inventario del confine,
pubblicazione su Cloudflare e CI/CD sono in [online.md](online.md); qui restano
i dettagli di build, guida e privacy del bundle. Verifica e rilascio si eseguono
in locale con `python3 scripts/release_online.py` (`--no-deploy` per la sola
verifica); il workflow GitHub è dormiente, avviabile solo a mano.

La build registra in `manifest.json` il commit corrente del checkout. Per
bloccare una revisione specifica usare `--expect-commit <sha>`; la prima
consegna era basata su `cb0543746cf1b91bfa172ad27185c2326a6bf0a8`.

## Che cosa resta reale

- Apertura di Studio, anteprima SVG, viste laterale, dall'alto e cockpit.
- Modifica di geometria, ruote, avantreno, assieme e componenti con le
  operazioni del core WebAssembly.
- Wizard bici (versione 2) e procedura guidata classica (versione 1), inclusi
  misurazioni del ciclista, postura e riepilogo prima della conferma.
- Apri e Salva progetto JSON, cronologia, confronto e archivio locale del
  browser (localStorage), copia cifrata locale.
- Export del disegno e delle tavole prodotti dal browser (SVG, PDF, DXF,
  immagini), component library e preferenze locali.
- Guida utente italiana (`guide.html`) con indice interno, link Aiuto
  nell'header generato e rimando alla pagina Privacy.
- Import BCAD e CSV: file letti nel browser, quote calcolate dal motore.
- Studi tandem, long john, longtail e motore/batteria (Topologia → Studi di
  telai speciali, Forcella e cockpit): calcolo nel motore WebAssembly, disegno
  2D, salvataggio e riapertura del documento dello studio. Studio beam:
  apertura e verifica del documento.

## Che cosa non è incluso

Ciò che richiede una catena CAD non fa parte dell'edizione: Studio legge le
capacità dal bootstrap e non disegna quei controlli. Gli archivi condivisi
richiedono un servizio relay che il bundle non ha.

| Funzione | Comportamento nel bundle |
| --- | --- |
| Generazione 3D, SolidCraft/STEP, anteprima CAD | Controlli assenti; le API rispondono `501 static_unavailable` a un chiamante rimasto indietro. |
| Export FreeCAD e CAD di studio (tandem, long john, beam) | Controlli assenti; API `501`. Gli studi restano utilizzabili. |
| Archivi condivisi e pubblici su relay | Nessun relay configurato: controlli assenti, come in uno Studio locale avviato senza relay; API `501`. |
| Archivio progetti | Funziona nel browser (localStorage): massimo 24 revisioni e 4 MB. |

Il token incluso nel bundle è un identificatore fisso della demo, non un segreto
di servizio. Non ci sono chiavi, credenziali o percorsi locali.

## Build

Prerequisiti: Python 3.11+, Node.js 18+, Rust 1.93 con target
`wasm32-unknown-unknown`, e `wasm-bindgen` 0.2.106 (lo script di build lo cerca
in `build/tools/bin` o nel `PATH`). Il comando completo:

```sh
python3 scripts/build_static_bundle.py --build-core --build-wasm
```

Lo script compila il core nativo e gli asset WASM, genera il bootstrap da
`project.presets` e `project.new`, copia gli asset dichiarati da
`bikecraft.studio.ASSETS`, rende relativi gli import `/wasm/` del Worker e
scrive il pacchetto in `dist/bikecraft-static/`.

La build applica `--remap-path-prefix` alle directory home e toolchain Rust,
così i percorsi locali non finiscono nei messaggi di panic del WASM. Se gli
asset sono stati compilati senza remap, `manifest.json` non viene creato e la
build fallisce indicando di usare `--build-wasm`.

Per riusare artefatti già compilati:

```sh
python3 scripts/build_static_bundle.py \
  --core-binary target/release/bikecraft-core-cli
```

## Privacy e dati locali

Il bundle include `privacy.html`, raggiungibile dal link fisso nell'header di
Studio e dal banner. Descrive i dati realmente salvati in localStorage e
sessionStorage, l'assenza di cookie/tracker/fingerprinting/geo-IP, la
distinzione tra dati locali e log dell'hosting, e la configurazione di titolare
e provider. Il file `privacy-config.json` è incluso con valori `null`: la policy
resta provvisoria finché non viene compilato. Dettagli e verifica in
[privacy.md](privacy.md).

## Guida utente

Il bundle include `guide.html`, una guida italiana autoconsistente con indice
delle dodici sezioni nella pagina. Il link fisso **Aiuto** è inserito
nell'header dell'`index.html` generato, accanto a **Privacy e dati locali**;
la guida rimanda alla pagina Privacy dalla testata, dalla sezione dedicata e
dal footer.

I file sorgente sono `static_demo/guide.html`, `guide.css` e `guide.js`. La
build li copia nel bundle e registra `guide.page`, `guide.language` e
`guide.privacy_page` nel manifest. Restano invariati `index.html`, `studio.js`,
`studio.py` e gli schemi del wizard: l'iniezione del link avviene solo
nell'`index.html` generato, come per il link Privacy.

La pagina usa landmark, un solo `h1`, collegamenti di salto, tabelle con
didascalia e intestazioni, focus visibile e testi alternativi non necessari
(nessuna immagine). Su schermi stretti le tabelle diventano schede verticali;
l'indice desktop diventa un disclosure nativo. `guide.js` è un miglioramento
progressivo: evidenzia la sezione corrente e chiude l'indice mobile dopo un
salto, senza storage, cookie o richieste di rete. La pagina resta leggibile e
navigabile con JavaScript disabilitato.

Verifica:

```sh
python3 -m pytest tests/test_guide_bundle.py -q
NODE_PATH=/percorso/node_modules node scripts/static_guide_smoke.cjs \
  --bundle dist/bikecraft-static \
  --axe /percorso/axe.min.js
```

La prova browser controlla il link Aiuto nell'header di Studio a desktop e
390 px, le 24 ancore dell'indice (12 per l'indice desktop e 12 per quello
mobile), il link Privacy, l'assenza di overflow orizzontale, il salto con
`aria-current`, il primo focus sul collegamento di salto e, se `--axe` è
fornito, le regole WCAG 2.0/2.1/2.2 A/AA. Salva rapporto e schermate in
`build/guide-verification/`.

## Avvio e prova browser

Il bundle include un server statico Node senza dipendenze:

```sh
node dist/bikecraft-static/serve-static.mjs
# http://127.0.0.1:8769/
```

In alternativa, dalla radice del repository:

```sh
node scripts/static_host.mjs --root dist/bikecraft-static --port 8769
```

Il server serve `.wasm` come `application/wasm`, `.js` come
`text/javascript`, e imposta `worker-src 'self'`, `wasm-unsafe-eval`,
`nosniff`, CSP e `frame-ancestors 'none'`. Non esiste alcuna rotta `/api/`:
tutte le richieste API sono intercettate nell'adattatore prima della rete.

Prova browser automatica (Playwright deve essere risolvibile):

```sh
NODE_PATH=/percorso/node_modules node scripts/static_bundle_smoke.cjs \
  --bundle dist/bikecraft-static
NODE_PATH=/percorso/node_modules node scripts/static_language_smoke.cjs \
  --bundle dist/bikecraft-static
```

La prova avvia solo il server statico incluso, crea una bici con misure body e
postura dal wizard, esporta e riapre il JSON, archivia una revisione, riusa il
profilo in un nuovo progetto, importa BCAD e CSV, modifica e riapre una quota,
salva e riapre uno studio tandem, verifica il MIME del WASM, l'assenza dei
controlli 3D e che nessuna richiesta `/api/` arrivi al server
([online.md](online.md#verifica)). La prova lingua copre prima visita `en/fr/de/es/pt`,
override manuale persistente e passaggio della lingua alla pagina Privacy.

Test del manifest, degli header e del server statico:

```sh
python3 -m pytest tests/test_static_bundle.py tests/test_privacy_bundle.py tests/test_guide_bundle.py -q
node scripts/static_privacy_smoke.cjs --bundle dist/bikecraft-static
```

## Hosting statico

Pubblicare la cartella così com'è, alla radice del sito, senza riscrivere URL:
`index.html`, `studio.js`, `core-worker.js` e `wasm/` devono stare allo stesso
livello. Configurare:

- `.wasm` → `application/wasm`
- `.js` / `.mjs` → `text/javascript`
- `Content-Security-Policy` con `script-src 'self' 'wasm-unsafe-eval'` e
  `worker-src 'self'`
- `X-Content-Type-Options: nosniff`

Gli header sono nel file `_headers` del bundle, letto da Cloudflare e dal server
Node incluso, che resta il riferimento per i MIME. Non aprire il bundle
con `file://`: i moduli, il Worker e WebAssembly richiedono HTTP.

## Provenienza e integrità

`dist/bikecraft-static/manifest.json` contiene:

- commit di origine e stato del worktree tracciato;
- versioni di Python, Node, Rust, Cargo e wasm-bindgen;
- SHA-256, dimensione e percorso relativo di ogni file;
- impronta del catalogo, del core nativo e dei due asset WASM compilati;
- la trasformazione applicata a `core-worker.js` per rendere relativi gli
  import `/wasm/`.

Il bootstrap in `static-demo-config.json` contiene documento iniziale, preset,
tubi, cataloghi e identità del motore. Non contiene percorsi locali né segreti.
L'archivio della demo resta nel browser: salvare i JSON che si vogliono
conservare.
