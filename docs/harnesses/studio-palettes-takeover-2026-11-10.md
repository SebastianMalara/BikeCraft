# Studio: palette indipendenti e preset Topologia

Il candidato completa il lavoro non committato di Claude su `90e9a13` e integra
il modulo puro `c2f742908c50499a575354a45f1096e827512ba9` (cherry-pick locale
`e2c72e0`). La UI offre dieci palette indipendenti e quattro preset applicabili
con una sola transazione; nessun cambiamento a core geometrico o generatori CAD.

## Provenienza e isolamento

- Clone di lavoro unico: `/private/tmp/bikecraft-palettes-takeover.kh30wj8b/repo`,
  ramo `studio-palettes-takeover`.
- Il patch iniziale è `git diff --binary HEAD` di
  `/private/tmp/bikecraft-studio-palettes.Wbnpdu/repo`, comprendente il rename
  staged `panel-drag.js` → `palettes.js`. Confrontati byte per byte gli undici
  file presenti modificati; verificata anche la cancellazione del vecchio asset.
  Nessun untracked pertinente nell'inventario iniziale.
- Patch, hash e inventario sono nel contenitore esterno
  `/private/tmp/bikecraft-palettes-takeover.kh30wj8b/`:
  `claude-working-tree.patch`, `source-status.bin`, `takeover-inventory.json`.
- Nessuna modifica effettuata nei cloni sorgenti o alle demo 8794/8795. Durante
  il lavoro sono state osservate modifiche esterne successive nel sorgente:
  conservato `source-later-observed.patch`; il candidato rimane isolato e tutte
  le correzioni richieste sono verificate nel clone di subentro.
- Nuova demo locale: <http://127.0.0.1:8801/>. Nessun push.
- Native core e WASM riusati come artefatti locali, copiati nel clone; il sottoalbero
  Rust non cambia tra `5e20d87` e `90e9a13`. I test dei preset interrogano anche il
  core nativo; il browser usa il motore WASM. Nessuna compilazione CAD o verifica
  di produzione viene dedotta da questi test.

## Correzioni dei sette smoke

La diagnosi read-only di DeepSeek ha distinto tre difetti reali da quattro
percorsi di navigazione obsoleti:

- Riepilogo Topologia: ora usa `#topology-summary`, evitando il primo paragrafo
  del rapporto di connettività nascosto dopo lo spostamento dei controlli.
- RiderView/PedalFit: `palettes.show()` rende la palette davanti sincronicamente;
  il tab Ciclista passa da questa apertura prima di assegnare il focus.
- FrameTopology/BbShellTopology/ChainedTopology: riaperture dal nuovo launcher
  `panel-topology`, senza commutazioni aggiuntive che lo richiudano.
- OptionalDownTube: il percorso riporta davanti Tubi prima di riaprire la borsa
  e Topologia prima di rientrare nell'editor. Nessuna modifica a `cargo.js`:
  il calcolo della borsa non era la causa.

Le prove conservano le asserzioni su focus, convalida e documenti. Aperture e
drag dei nuovi flussi sono click, tasti e Pointer Events reali, senza auto-open
DOM o click forzati. Le prove di scroll usano la rotella e attendono che
l'animazione nativa sia stabile prima del confronto.

## Palette e preset

Le palette conservano set aperto, stacking e posizioni della sessione; posizione
e scroll sopravvivono alla chiusura/riapertura. Il drag annullato con Esc torna
all'origine e sopprime anche il click prodotto da un rilascio ritardato. Le
scorciatoie restano in un solo tooltip, senza barre Sposta/Ripristina ripetute.

La QA dedicata ha rilevato anche un difetto non coperto dagli smoke iniziali:
il selettore mobile delle palette propagava `input` al form geometrico. Il
ricalcolo cancellava il rapporto di connettività e accorciava il contenuto,
facendo saltare lo scroll. Il selettore ora è separato dal corpo scorrevole e
non propaga input geometrici; il test esige zero nuove preview durante la
navigazione delle palette, oltre a documento e offset invariati.

`topology-presets.js` e `topology-preset-ui.js` sono registrati in `studio.py`.
Diamante, Step-through, Mixte e Ramificato conservano quote e componenti esterni
alla topologia. La provenienza del campo topologia è aggiornata dal core.
Le ragioni di blocco restano visibili, le informazioni sono consultabili anche
su azioni disabilitate e le nuove stringhe coprono IT/EN/DE/ES/FR/PT. Hover,
focus tastiera e pulsante informativo touch non applicano il preset. Lo stato
già applicato è disabilitato e non chiama il core né aggiunge cronologia.

## Verifiche locali concluse

Tutti i percorsi sotto sono relativi al contenitore esterno del clone.

| Prova | Risultato | Log |
|---|---|---|
| Sette regressioni originali + palette | 8 passati | `logs/targeted-fixed.log` |
| Contratto puro, confronto default, sei cataloghi e placeholder | Passato | `logs/preset-contract-final.log` |
| Python Studio/frontend/topologie/preset | 136 passati, 25 saltati | `logs/pytest-final.log` |
| Smoke Studio ampio, desktop/390/720 proxy | Passato sul candidato finale | `logs/studio-ux-full-python.log` |
| Quattro preset: una transazione, Undo/Redo, niente undo sul corrente | Desktop e 390 passati | `logs/presets-browser-localized.log` |
| Sei lingue, blocco telaio, informazioni hover/focus/touch | Passato | Stesso log preset |
| Topologia/Ciclista insieme, drag/Esc, scroll e chiusura singola | Desktop e 390 passati | `logs/palette-persistence.log` |
| Preset e persistenza con zoom Chrome effettivo 200% | Passato | `logs/chrome200.log`, `chrome200-results.json` |

Lo zoom effettivo è impostato nelle preferenze di un profilo Chrome temporaneo:
prima 1440×957 CSS px / DPR 2, dopo 720×478 / DPR 4, con
`visualViewport.scale = 1`. Il DPR iniziale dipende dal display Retina; il
rapporto e la larghezza dimezzata provano lo zoom browser. Non è la prova
720×500 con `deviceScaleFactor`, che rimane esplicitamente un proxy di reflow.
I nuovi tab possono avere un'altezza diversa per la cornice del browser: ogni
asserzione di visibilità usa il viewport corrente.

Gli screenshot al 200% usano cattura nativa senza rettangolo CSS, per evitare
il ritaglio introdotto dalla normale cattura Playwright su una pagina con zoom.
Screenshot principali nella cartella esterna `screenshots/`:

- `palette-rider-front-desktop.png`: entrambe le palette sul desktop.
- `topology-overview-mobile.png`, `topology-touch-mobile.png`: preset e touch.
- `palette-topology-front-chrome200.png`: selettore e contenuto scorrevole al 200%.
- `topology-overview-chrome200.png`: preset nello zoom effettivo.

## Ripetizione

Con Playwright disponibile a Node, l'interprete dev e la demo attiva:

```sh
export PYTHONPATH=src
export BIKECRAFT_PYTHON=/percorso/python-dev
export BIKECRAFT_STUDIO_URL=http://127.0.0.1:8801/
export BIKECRAFT_UX_ARTIFACTS=/percorso/artefatti
export BIKECRAFT_BROWSER_CHANNEL=chrome
node scripts/test_topology_presets.cjs
python -m pytest -q tests/test_studio.py tests/test_topology_presets.py tests/test_frame_topology.py tests/test_frontend.py
node scripts/studio_topology_presets_smoke.cjs
node scripts/studio_palette_persistence_smoke.cjs
node scripts/studio_ux_smoke.cjs
```

Il runner esterno `chrome200.cjs` imposta lo zoom Chrome reale e richiama i due
smoke dedicati. Blocca tutte le richieste non GET/HEAD; nessuna è stata emessa.
Lo smoke Studio ampio conserva i suoi mock di generazione e le sue operazioni
locali di archivio: non costituisce una prova reale dei generatori CAD.

## Limiti

- I 25 test Python saltati restano distinti dai passati; non viene dichiarata
  verde l'intera suite del repository.
- Nessuna prova CAD reale, macchina, screen reader o dispositivo touch fisico.
  Il touch è input emulato del browser. Nessun uso di BikeCAD.
- I primi log non verdi sono conservati per diagnosi; i log nella tabella sono
  quelli conclusivi. La prima esecuzione ampia aveva l'interprete Python errato;
  il candidato finale è verificato con interprete dev e `PYTHONPATH=src`.
