# Gate locale BikeCraft 1.1.0

Verifica del 26 novembre 2026 sul ramo `ghostex/daf836c5`. Il fast-forward richiesto ha portato il worktree da `3984da82` a `70bbd8b0ab4a7c787d492e86db950daec8c2b413`. Il commit `b1fd6556ca32846331229545d66d513411990cae` adatta due smoke all'edizione Online. Il commit di prodotto **`a145fab9f18e9c82e0773ae51634d2aa5ea1a9eb`** corregge il layout di Trasmissione e aggiunge l'asserzione al runner delle schede montate. È lo SHA usato dai gate finali, dagli artefatti e dalle anteprime. Il commit del rapporto aggiunge questo file.

## Esiti dei gate

| Prova | Esito | Secondi di parete | Risultato |
| --- | --- | ---: | --- |
| Generale `--browser-first` | Verde | 4.943,59 | 110 test Rust, formattazione e Clippy, build nativa e WASM, 36 prove browser e parità, benchmark a 100 iterazioni. |
| Python 3.11 | Verde | 490,12 | 2.369 passati, 355 saltati e 14 sottotest passati. |
| Python 3.12 con integrazione Rust | Verde | 549,24 | 2.496 passati, 228 saltati e 14 sottotest passati. |
| Parità nativo/WASM | Verde | ≈ 64 | 1.015 casi e 311 anteprime. |
| Online ordinaria `--no-deploy` | Verde | 71,32 | Build `96176aa7e6b6046e9983`. |
| Online definitiva `--no-deploy --privacy-final` | Verde | 48,87 | Build `e4973f3761adbb6f8284`. Informativa definitiva aggiornata ed efficace dal 26 novembre 2026. |
| Self-hosted `--no-publish` | Verde | 1.062,66 | Tre archivi 1.1.0, due immagini locali e nove solidi STEP per piattaforma. |
| Matrice Online | Verde | 3.367,87 cumulativi | 23/23 serie, 980 azioni inventariate, zero violazioni axe in 76 stati di Studio. |
| Matrice Self-hosted | Verde | 2.683,50 cumulativi | 24/24 serie, 980 azioni inventariate, zero violazioni axe in 78 stati di Studio. |

Ogni dry-run Online ha verificato 150 file con i rispettivi hash, 41 test passati e un test opzionale sul wheel saltato, quattro smoke del bundle, 443 risposte uguali al servizio Self-hosted e il dry-run di Wrangler 4.168.0. Il test del wheel della guida è poi passato sui pacchetti finali. Il gate generale ha scritto `PASSED` sullo SHA provato. [Gate generale](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/generale.log) · [Parità WASM](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/generale-dettaglio/wasm-parity.log) · [Online ordinaria](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/online-ordinaria.log) · [Online definitiva](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/online-definitiva.log)

Lo zoom effettivo di Chrome al 200% ha verificato le 18 schede di ciascuna edizione. La finestra è passata da 1750 × 1013 a 875 × 506 CSS px, con DPR da 1 a 2 e 0 px di overflow orizzontale. L'inventario conta 490 azioni per viewport e per edizione. Gli smoke Self-hosted hanno generato e riaperto nove corpi SolidCraft sul desktop e sul telefono. L'editor web `0.50.0-4d87fc3dcda68362` ha riaperto nove corpi con rete disattivata dopo il caricamento dell'editor. [Audit Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/accessibility_audit/studio-accessibility.json) · [Audit Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/accessibility_audit/studio-accessibility.json) · [Modello aperto nell'editor](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/solidcraft_web_reale/)

Per Equipaggiamento Self-hosted il primo tentativo ha atteso 30 s la chiusura della libreria sul telefono. Il runner preme «Chiudi» appena si apre il dialogo, quando la libreria può ancora tenere il pulsante disabilitato mentre carica il catalogo. La ripetizione invariata è passata a 1366 × 768, 390 × 844 e 1650 × 962. Il riepilogo conta l'esecuzione riuscita. Le riprese della coda locale hanno completato tutti i runner programmati dopo due errori dello script di orchestrazione con Bash 3.2. [Primo tentativo Equipaggiamento](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/equipment_panels.202119.log) · [Ripetizione Equipaggiamento](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/equipment_panels.log) · [Riepilogo delle matrici](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/matrici-riepilogo.tsv)

## Diagnosi dei tre punti aperti

Le prove comparative hanno servito le risorse di `5600356219ffa5f34931ffdb27a1fb9585585544` e `70bbd8b0` da due bundle statici con `version.json` verificato. Per la modifica diretta e l'inventario è stato usato lo stesso runner sui due bundle, un browser per volta.

| Prova | Online 1.0 | Online 1.1 iniziale | Esito e causa |
| --- | --- | --- | --- |
| `studio_direct_edit_smoke.cjs`, 390 × 844 | Passa, 162,44 s | Passa, 117,65 s | Timeout del tentativo di sviluppo. Il limite esterno di 195 s ha terminato il processo mentre il runner attendeva l'input della lunghezza del longherone cargo dopo Invio. Il comando integrale è passato su entrambe le versioni in Chromium, con 459 catture per versione. Il tratto cargo in Chrome reale è passato in 12,75 e 12,04 s. L'attesa originaria non è ricomparsa e il runner è rimasto intatto. |
| `studio_mounted_panels_smoke.cjs --commands-only`, 1650 × 962 | 491 azioni, 83,34 s | 489 azioni, 93,28 s | Timeout intermittente del runner. Il log di sviluppo registra 30 s in `locator.press("Enter")` su «Blocca Stack». Il comando è stato attivato nelle due ripetizioni. Sulla scheda larga i salti alla corona da 40 denti e al pignone da 24 denti scompaiono perché gli elementi sono già visibili. La matrice finale riesegue l'inventario a 1366 × 768 e 390 × 844. |
| `studio_ux_smoke.cjs` e `studio_vendor_reference_smoke.cjs` su Online | Stessi errori, 4,01 e 31,50 s | Stessi errori, 2,11 e 32,01 s | Limiti dei runner. Nella 1.0 il runner UX completo girava sul servizio Self-hosted nel gate generale, dove «Genera 3D» esiste. Il bundle Online era coperto dagli smoke statici e dalle serie dedicate. La nuova modalità `--online` esercita la modifica, il recupero da errore e il giro salva/riapri a entrambe le misure, verificando esplicitamente l'assenza del CAD. Per i riferimenti commerciali il runner ora rimuove il catalogo dalla prima risposta dell'adattatore Online, richiede esattamente un retry e conserva i controlli di filtro, fonti e ricerca senza rete. Il mock HTTP Self-hosted e il runner UX completo continuano a essere verificati nel gate generale. |

[Log comparativi](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/) · [Schermate e risultati precedenti alla correzione](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/diagnosi/) · [Procedura 1.0](release-1.0.md)

La prova mirata su `b1fd6556` ha rilevato anche un difetto reale a 1366 × 768 in Self-hosted. Con il progetto Mixte, la riga aggiunta dal pulsante della guida insieme ai comandi CAD lasciava 26 px di scorrimento nel corpo di Trasmissione. La correzione aumenta di 30 px il budget massimo della sola scheda Trasmissione orizzontale agganciata. Lo smoke controlla il disegno separato dalla scheda e lo scorrimento verticale a zero sullo stesso assieme montato. I gate sono ripartiti sul commit della correzione. [Misure a confronto](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/fit-trasmissione.log) · [Riproduzione Self-hosted prima della correzione](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/diagnosi/layout-selfhost-b1fd6556/1366x768-03-trasmissione.png)

## Perimetro CAD

`git diff --stat 56003562..70bbd8b0` elenca 38 file. Il delta contiene Studio, guida, specifiche, smoke e changelog. Nei manifest Cargo cambia la versione di workspace da 1.0.0 a 1.1.0 e il lockfile aggiorna le sei crate del progetto. Le due correzioni del gate toccano CSS e runner JavaScript. Il perimetro esclude codice Python, geometria e CAD. Il gate ha comunque esercitato la generazione STEP sulle tre piattaforme e il percorso SolidCraft e FreeCAD previsto dagli smoke. [Delta originale](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/delta-1.0-1.1.txt)

## Layout, riapertura e menu

Misure in italiano sul progetto `examples/mixte-mounted-assembly-study.json`, in vista laterale con Avanzate chiuse. La distanza è misurata dal fondo dell'SVG al bordo superiore della scheda agganciata.

| Edizione | Viewport CSS | Scheda L × H | Scorrimento verticale | SVG visibile | Distanza | Overflow orizzontale |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| Online | 1366 × 768 | 1334 × 286,80 px | 0 px | 192 px | 4,02 px | 0 px |
| Online | 1920 × 1080 | 1438 × 286,80 px | 0 px | 527 px | 4,81 px | 0 px |
| Self-hosted | 1366 × 768 | 1334 × 286,80 px | 0 px | 156 px | 4,02 px | 0 px |
| Self-hosted | 1920 × 1080 | 1438 × 286,80 px | 0 px | 504 px | 4,02 px | 0 px |

A 390 × 844 il disegno iniziale è alto 295,390625 CSS px a progetto aperto in entrambe le edizioni. È il 35,00% arrotondato e coincide con la misura su `56003562` alla precisione di layout di Chromium (1/64 px). L'avviso Online era chiuso. L'overflow della pagina è di 0 px. [Misure Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/layout/misure.json) · [Misure Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/layout/misure.json)

La 1.0 ha salvato il JSON tramite «Salva JSON» e ha memorizzato quattro schede spostate da tastiera verso i bordi. La 1.1 è partita con quello stesso valore di `sessionStorage` e ha riaperto il file. Le schede Topologia, Dimensioni primarie, Trasmissione e Ruote sono rimaste interamente entro la finestra, con almeno 8 px dal bordo più vicino, in tutte e quattro le combinazioni di edizione e risoluzione desktop. A 390 × 844 la stessa sessione salvata su desktop ha permesso di alternare le quattro schede con il selettore. Tutte rientravano con 8 px a sinistra, a destra e in basso. [Prova di migrazione su telefono](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/migrazione-telefono.log)

| Edizione | Trasmissione 1366 × 768 | Trasmissione 1920 × 1080 | Progetto 390 × 844 | Altro |
| --- | --- | --- | --- | --- |
| Online | [Schermata](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/layout/1366x768-03-trasmissione.png) | [Schermata](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/layout/1920x1080-03-trasmissione.png) | [Schermata](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/layout/390x844-02-progetto.png) | [Desktop](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/view_more/menu-altro-1366x768-aperto.png) · [Telefono](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/view_more/menu-altro-390x844-aperto.png) |
| Self-hosted | [Schermata](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/layout/1366x768-03-trasmissione.png) | [Schermata](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/layout/1920x1080-03-trasmissione.png) | [Schermata](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/layout/390x844-02-progetto.png) | [Desktop](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/view_more/menu-altro-1366x768-aperto.png) · [Telefono](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/view_more/menu-altro-390x844-aperto.png) |

In entrambe le edizioni il menu «Altro» presenta cinque voci su una riga. In italiano il menu è alto 170 px a 1366 × 768 e 1920 × 1080, con righe da 32 px. A 390 × 844 è alto 230 px, con righe da 44 px. Hanno passato 18 combinazioni per edizione, tre risoluzioni in sei lingue, con apertura da tastiera, chiusura e ripristino del focus. Tempo 26,00 s Online e 17,37 s Self-hosted. Il percorso UX Online è passato in 33,75 s. Il retry dei riferimenti commerciali è passato a 390 e 1440 CSS px, rispettivamente in 13,51 e 15,43 s. [Altro Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/view_more.log) · [Altro Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/view_more.log)

## Pacchetti Self-hosted

I tre archivi dichiarano la versione 1.1.0 nel manifest e nel wheel. In ciascuna installazione il progetto è stato modificato da 385,9 a 390,9 mm di reach, salvato e riaperto. Il test ha scaricato SVG e STEP senza errori JavaScript. Il bridge MCP ha esposto 161 strumenti per piattaforma. Su macOS il ripristino in una seconda installazione conserva revisione e STEP. Su Linux lo smoke ha verificato archivio senza rete, riavvio e ripristino Compose su volumi vuoti con revisione, hash STEP e password preservati.

| Piattaforma | Archivio, byte | Immagine locale, byte | STEP, byte | Solidi OCP |
| --- | ---: | ---: | ---: | ---: |
| macOS arm64, Python 3.12 | 85.257.840 | — | 146.977 | 9 |
| Linux arm64, Python 3.11 | 83.981.762 | 723.632.512 | 146.964 | 9 |
| Linux amd64, Python 3.11 | 89.643.783 | 834.676.276 | 146.789 | 9 |

Ricalcolati 11 hash di consegna e 409 hash nel tar delle fonti da 1.159.219.200 byte. Gli avvisi, l'inventario e le fonti coincidono fra bundle, archivi, wheel e immagini. I 19 asset di guida, informativa e favicon corrispondono ai sorgenti nei tre wheel e sono serviti in HTTP dalle due immagini senza rete Docker. I cinque test della guida con bundle e wheel macOS sono passati. Linux amd64 è stato eseguito in emulazione sul Mac. [Manifest](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/manifest-selfhost.json) · [Log del gate](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/selfhost.log) · [Rilettura indipendente STEP](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/ocp.log) · [Tre sessioni browser](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/pacchetti/)

## Caricamento Online a freddo

Lo stesso driver della 1.0 ha aperto tre contesti nuovi a 1650 × 962 e ha seguito ciascuno con un reload. Il test misura dalla navigazione alla presenza del primo SVG. Le prove sono in serie su host locale, senza limitazione artificiale di rete o CPU, a gate concluso. La tabella riporta le mediane.

| Build | Cache | Disegno | TTFB | FCP | LCP | CLS | Risposte HTTP | Byte |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1.0 `56003562` | Fredda | 307,7 ms | 4,6 ms | 64 ms | 208 ms | 0,01464 | 110 | 9.747.869 |
| 1.0 `56003562` | Reload | 251,4 ms | 1,8 ms | 36 ms | 148 ms | 0,01464 | 110 | 9.747.869 |
| 1.1 `a145fab9` | Fredda | 306,8 ms | 1,5 ms | 60 ms | 204 ms | 0,01464 | 110 | 9.774.706 |
| 1.1 `a145fab9` | Reload | 252,3 ms | 2,1 ms | 32 ms | 148 ms | 0,01464 | 110 | 9.774.706 |

Il primo disegno arriva in 306,8 ms, 6,2 ms più tardi dei 300,6 ms documentati nel gate 1.0 e 0,9 ms prima di `56003562` rimisurato nella stessa sessione. Il confronto affianca il bundle 1.0 con impostazione ordinaria al bundle 1.1 con informativa definitiva. Le serie sono durate 9,47 s e 8,50 s. [Campioni e tracce CDP](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/prestazioni/) · [Mediane e differenze](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/perf.json)

## Comandi e ambiente

Esecuzione nel worktree `/Volumes/Workspace/Repos/BikeCraft-daf836c5`, con gli strumenti configurati da `build/final-gate/env.sh`. L'host è macOS arm64. Rust e Cargo 1.93.0, Python 3.11.13 e 3.12.13, Node 22.23.4, wasm-bindgen 0.2.106, Playwright 1.62.1 e Chromium 151.0.7922.34. Chrome 158.0.8127.38 per lo zoom reale. SolidCraft CLI e server MCP headless 0.48.1. Il launcher Node locale serializza gli script browser. Il tempo di parete dei gate e i tempi cumulativi delle matrici includono l'attesa del browser. [Verifica ambiente SolidCraft](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/ambiente.json)

```bash
git merge --ff-only release/1.0
git diff --stat 56003562..70bbd8b0

sha=a145fab9f18e9c82e0773ae51634d2aa5ea1a9eb
source build/final-gate/gate-1.1/env.sh
scripts/verify-local.sh --browser-first
"$BIKECRAFT_PY312" scripts/release_online.py --no-deploy --expect-commit "$sha"
"$BIKECRAFT_PY312" scripts/release_online.py --no-deploy --expect-commit "$sha" --privacy-final
"$BIKECRAFT_PACKAGE_PY" scripts/release_selfhost.py --no-publish --expect-commit "$sha" \
  --linux arm64 amd64 --source-cache build/final-gate/source-cache --evidence "$EVID/pacchetti"

# Dopo il collaudo dei due artefatti sulle porte 39884 e 39885
bash "$BC11/dedicated.sh" online 39884
bash "$BC11/dedicated.sh" selfhost 39885
bash "$BC11/dedicated.sh" online 39884 view_more ux_online vendor_mobile vendor_desktop
bash "$BC11/dedicated.sh" selfhost 39885 view_more
bash "$BC11/layout-release.sh" "$sha" online
bash "$BC11/layout-release.sh" "$sha" selfhost
node "$BC11/mobile-migration.cjs"
bash "$BC11/perf-release.sh" "$sha"
```

Le matrici impiegano i driver della 1.0 per l'inventario, l'audit axe, lo zoom, la guida, gli studi, la galleria e il passaggio a SolidCraft. Le righe dei TSV riportano il runner, il codice di uscita e i secondi di parete. Il runner generale resta quello del repository con `--browser-first`. Le utilità di collaudo risiedono sotto `build/final-gate` nel worktree. [Matrice Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/online-matrice-verificata.tsv) · [Matrice Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/selfhost-matrice-verificata.tsv)

## Anteprime attive

Entrambe le porte rispondono con HTTP 200. `version.json` restituisce 1.1.0 e il commit `a145fab9f18e9c82e0773ae51634d2aa5ea1a9eb` in entrambe le edizioni. Il browser ha aperto Studio sulle due porte definitive. Il launcher locale Self-hosted serve i metadati e usa il runtime installato offline dall'archivio macOS arm64. Il suo ID di build è lo SHA-256 dell'archivio.

| Edizione | Studio | Build |
| --- | --- | --- |
| Online con informativa definitiva | [39880](http://127.0.0.1:39880/) · [version.json](http://127.0.0.1:39880/version.json) | `e4973f3761adbb6f8284` |
| Self-hosted macOS arm64 | [39881](http://127.0.0.1:39881/) · [version.json](http://127.0.0.1:39881/version.json) | `556c01b5641e9900f9e8349fe5e366119548e006382f5e999b89c55a5dc668a5` |

I processi restano in ascolto sulle porte definitive. Il cambio ha richiesto 0,216 s Online e 0,688 s Self-hosted. [Cambio delle anteprime](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/prove/anteprime.log) · [Apertura Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/online/anteprima/) · [Apertura Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.1-schede/gate/selfhost/anteprima/)

## Prove escluse

Suite CAD completa per il delta descritto sopra, casi Python indicati come saltati nei log, pilota Leptos, prova manuale con screen reader e misura sul campo. Le immagini Linux sono state provate tramite Docker sul Mac. Il controllo FreeCAD è quello simulato nel gate. Tutti gli artefatti BikeCraft sono locali.
