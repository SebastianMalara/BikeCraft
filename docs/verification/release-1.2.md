# Gate locale BikeCraft 1.2.0

**Gate 1.2.0 verde senza riserve.** Verifica del 26–27 novembre 2026 sul ramo `ghostex/daf836c5`. Il candidato provato e servito è **`e92dde85b9128b6ec8a6f6c970213afad40337c6`**, che contiene `39c94daf42084a17e7327a59c3b1f6ab0aafeeb7` e i tre commit locali descritti sotto. I due artefatti finali dichiarano 1.2.0.

## Esiti dei gate

| Prova | Revisione | Secondi di parete | Risultato |
| --- | --- | ---: | --- |
| Generale `--browser-first` | `e92dde85` | 5.081,00 | Verde. 111 prove Rust, fmt e Clippy, build nativa e WASM, 37 prove Studio e parità, benchmark di 100 iterazioni. |
| Python 3.11 | `e92dde85` | 497,16 | 2.372 passati, 355 saltati, 14 sottotest passati. |
| Python 3.12 con Rust | `e92dde85` | 551,00 | 2.499 passati, 228 saltati, 14 sottotest passati. |
| Parità nativo/WASM | `e92dde85` | ≈ 67 | 1.015 casi e 311 anteprime, incluse le mezzerie. Controllate anche 12 tavole, 11 pagine PDF e 5 immagini raster. |
| Online ordinaria `--no-deploy` | `e92dde85` | 1.618,67 | Verde. Build `e713de13334e6f02d861`. |
| Online definitiva `--no-deploy --privacy-final` | `e92dde85` | 1.285,88 | Verde. Build `41843a11cd7b78bc5076`. |
| Self-hosted `--no-publish` | `e92dde85` | 1.468,39 | Verde. Tre archivi 1.2.0, due immagini locali, nove solidi STEP per piattaforma. |
| CAD completo, SolidCraft e FreeCAD | `e92dde85` | 1.686,22 | Verde. 2.706 passati, 17 saltati, 0 falliti. |
| Matrice Online | `b50c3780` | 4.456,80 cumulativi | 25/25. Anche 6/6 serie aggiuntive in 327,75 s cumulativi. |
| Matrice Self-hosted | `b50c3780` | 3.826,23 cumulativi | 26/26. Anche 3/3 serie aggiuntive in 113,24 s cumulativi. |
| Conferme Online e Self-hosted del candidato | `e92dde85` | 463,86 e 1.011,30 cumulativi | 5/5 per edizione, più le misure mirate di progetto, esportazione e migrazione. |

Su `b50c3780` erano già passati i due dry-run Online, in 271,70 e 64,60 s, e Self-hosted `--no-publish` in 1.328,99 s. Sul candidato finale il controllo combinato del bundle definitivo e del wheel macOS ha aggiunto 30 prove verdi in 4,71 s. Il primo avvio di questo controllo usava l'attesa predefinita di bozza. La ripetizione ricalcola l'attesa dal file dell'informativa approvata, con stato definitivo e data della build. [Generale](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/generale.log) · [Parità esatta](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/parita-wasm.json) · [Controllo bundle e wheel](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/prove-bundle-wheel.log)

## Commit e perimetro

Il worktree `ghostex/daf836c5` parte dalla 1.1.0 pubblicata, `6e68c25705019abf6b9f339eec62617fb2c08cd3`. Il primo fast-forward porta all'integrazione 1.2 `d95cb9c08ea8bc2e1ea04dc2273330a30914ae08` per la suite CAD completa. Il secondo porta a `b50c378070425da84e89e42a1b1883fd4e673632`. I 22 file del delta introducono le sigle, la legenda, le traduzioni, la guida e le rispettive prove. Non ci sono variazioni in `crates/`, nei file Python o nei metadati dei tubi. La modifica di `tube-inspector.js` riguarda testo ed evidenziazione delle quote.

Il terzo fast-forward porta alla punta `39c94daf42084a17e7327a59c3b1f6ab0aafeeb7` di `release/1.0`. Il delta di dieci file aggiunge SA e HA al preset da telefono e aggiorna smoke, guida nelle sei lingue, specifica e changelog. Il filtro del preset cambia a larghezza massima di 600 CSS px. I renderer nativo e WebAssembly e i file Python sono identici. Le matrici estese usano gli artefatti e i runner fissati a `b50c3780`. Il gate generale, i dry-run, la suite CAD, gli smoke finali di disegno, lingua, schede e accessibilità e i controlli mirati usano il candidato finale. [Delta sigle](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/delta-quote.txt) · [Delta telefono](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/delta-telefono.txt)

| Commit locale | Correzione |
| --- | --- |
| `8e2c89ce11963a1ae787f5f689f8dcdf827679b7` | Ricalcola i limiti delle schede salvate senza larghezza fissa quando il contenuto cresce. |
| `b0bc61c51aad51d474eacb7e19a52dd7a6114888` | Confronta le misure FreeCAD nello stesso riferimento geometrico. |
| `e92dde85b9128b6ec8a6f6c970213afad40337c6` | Aggiorna la sequenza attesa del gate e i selettori dello smoke UX per le mezzerie e le quote. |

Il commit del rapporto aggiunge questo file al candidato provato. Il contenuto di prodotto degli artefatti e di `version.json` è quello di `e92dde85`.

## Correzioni osservate

L'assieme Mixte montato riproduce il difetto di migrazione in entrambe le edizioni di `b50c3780`. Una posizione salvata dalla 1.0 a 1920 × 1080 riapre Trasmissione a 1366 × 768 con il bordo inferiore a **904 px**. Durante il caricamento del progetto il contenuto cresce dopo il primo posizionamento. Il nuovo layout ricalcola la posizione anche quando ci sono coordinate salvate senza dimensioni. Lo smoke carica l'assieme dopo il ripristino delle vecchie coordinate e verifica che la scheda e il disegno rientrino nella finestra. [Riproduzione Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/base-b50c3780/prove/online-mirate.log) · [Riproduzione Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/base-b50c3780/prove/selfhost-mirate.log)

Il gate generale avviato su `b50c3780` è arrivato a 111 test Rust passati e si è fermato in Studio UX. Il selettore del piantone trovava due polilinee, il tubo e la mezzeria decorativa, con conseguente errore di univocità. Dopo la correzione del selettore, il runner attendeva il clic al centro del portapacchi per 30 s. A 390 × 844 la quota Stack copre quel punto. Tredici dei 39 campioni lungo il pianale restano cliccabili. Il test clicca al primo quarto della larghezza, con le quote accese e senza forzare Playwright. Il seguito del runner passa sul pacchetto Self-hosted `b50c3780`, con lo stesso controllo di modifica, annulla, salvataggio e riapertura. È poi passato il runner UX completo sul candidato finale. Una prova esplorativa sul sorgente esportato era scaduta in avvio perché mancavano gli asset WASM generati. La ripetizione ha usato il servizio con il WASM della build del gate. [Primo arresto](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/base-b50c3780/prove/generale.log) · [Attesa del clic](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/ux-centreline-corretto.log) · [Prova dei punti raggiungibili](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/rack-b50-probe.log) · [Ripetizione Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/ux-resto-b50.log)

## Comandi e ambiente

Esecuzione su macOS arm64 nel worktree assegnato. Il launcher Node di `build/final-gate/gate-1.1/env.sh` concede il browser a un runner per volta. I tempi di parete comprendono l'attesa del browser. Dopo il fast-forward finale, i runner `b50c3780` rimasti in coda accedono alla stessa esportazione Git del bundle `b50c3780`. La distribuzione Online è costruita da un'esportazione dell'albero Git con indice locale dedicato per lasciare in servizio la 1.1 durante il gate. Linux amd64 gira in emulazione sul Mac. [Launcher usato](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/launcher-node-1.2.py)

```bash
source build/final-gate/gate-1.2/env.sh
git diff --stat 6e68c257..d95cb9c0
BIKECRAFT_SOLIDCRAFT_INTEGRATION=1 BIKECRAFT_FREECAD_INTEGRATION=1 \
  BIKECRAFT_STATIC_BUNDLE="$BC12/without-bundle" \
  scripts/verify-cad-local.sh d95cb9c08ea8bc2e1ea04dc2273330a30914ae08 --full

git merge --ff-only release/1.0
git diff --stat d95cb9c0..b50c3780
BIKECRAFT_GATE_EVID="$EVID/base-b50c3780" bash "$BC12/run-main.sh" b50c378070425da84e89e42a1b1883fd4e673632

# Dopo il fast-forward a 39c94daf e i tre commit di correzione.
git diff --stat b50c3780..39c94daf
git diff --stat 6e68c257..HEAD -- examples/
sha=e92dde85b9128b6ec8a6f6c970213afad40337c6
BIKECRAFT_STATIC_BUNDLE="$BC12/without-bundle" scripts/verify-local.sh --browser-first
BIKECRAFT_PY312="$BC12/cad-ocp-venv/bin/python" BIKECRAFT_SOLIDCRAFT_INTEGRATION=1 \
  BIKECRAFT_FREECAD_INTEGRATION=1 BIKECRAFT_STATIC_BUNDLE="$BC12/without-bundle" \
  scripts/verify-cad-local.sh "$sha" --full

# Nell'esportazione Git del candidato, con indice dedicato.
"$BIKECRAFT_PY312" scripts/release_online.py --no-deploy --expect-commit "$sha"
"$BIKECRAFT_PY312" scripts/release_online.py --no-deploy --privacy-final --expect-commit "$sha"

"$BIKECRAFT_PACKAGE_PY" scripts/release_selfhost.py --no-publish --expect-commit "$sha" \
  --linux arm64 amd64 --source-cache build/final-gate/source-cache --evidence "$EVID/pacchetti"

# Dopo l'avvio dei server di collaudo con stage.sh.
bash "$BC12/dedicated.sh" online 39976 floating_panels drawing_display language accessibility_audit quality
bash "$BC12/dedicated.sh" selfhost 39977 floating_panels drawing_display language accessibility_audit quality
BIKECRAFT_GATE_PHONE_ANGLES=1 bash "$BC12/targeted-final.sh"
bash "$BC12/perf-release.sh" "$sha"
```

## Suite CAD completa

Il gate su `d95cb9c08ea8bc2e1ea04dc2273330a30914ae08` ha usato SolidCraft CLI e MCP headless **0.48.1** e il runtime effettivo **FreeCAD 1.1.4**, con entrambi i flag di integrazione attivi. In **1.729,28 s** di parete ha contato **2.682 passati, 34 saltati, 7 falliti**. I 55 moduli individuati dal filtro CAD del gate 1.0 contano **748 passati e 1 saltato**. I casi FreeCAD qui sotto cadono anche in moduli esterni a quel filtro. [Log](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-d95cb9c0.log) · [JUnit](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-dettaglio/results.xml) · [Contatori](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-contatori.json)

| Caso fallito | Misura | Confronto con 1.1.0 pubblicata |
| --- | --- | --- |
| `test_real_step_of_the_derived_graph_matches_the_frame_bodies` | Un estremo del bounding box differisce di 0,005546 mm, tolleranza 0,000001 mm. | Stesso valore, stesso runtime. |
| `test_constant_custom_fillet_cli_mcp_and_reopened_roll` | Il raggio dell'ovale riaperto differisce fino a 0,120467 mm, tolleranza 0,0000001 mm. | Stesso valore, stesso runtime. |
| `test_constant_custom_multiple_bends_native_reopen` | Il raggio riaperto differisce fino a 0,047865 mm, stessa tolleranza. | Stesso valore, stesso runtime. |
| `test_full_gate_and_failures`, quattro varianti | Manca `studio_drawing_display_smoke.cjs` dalla sequenza attesa dal test di `verify-local.sh`. | Il runner 1.1 e la sua lista concordano. La modifica della lista mantiene l'asserzione sull'ordine completo. |

Il confronto FreeCAD usa lo stesso codice dei tre casi, due esportazioni sorgenti immutabili e i rispettivi motori nativi. Nel rapporto 1.0 i test che richiedono esplicitamente `BIKECRAFT_FREECAD_INTEGRATION` risultavano saltati. La causa è il riferimento delle misure. L'export del telaio si allinea al terreno, mentre il grafo derivato conserva gli assi di costruzione. La prova riapre ora il telaio, annulla la sua inclinazione e ricalcola il bounding box dei solidi prima di confrontarlo con il grafo. Le due prove sui profili ovali chiedono esplicitamente i campioni nella posa a terra, quella dell'FCStd. Le tolleranze, i controlli dei volumi, i controlli CLI e MCP e la generazione STEP rimangono identici. Le tre ripetizioni mirate passano. [Runtime](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/freecad-runtime.txt) · [STEP 1.1](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/freecad-derived-1.1.log) · [STEP 1.2](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/freecad-derived-1.2.log) · [Curve 1.1](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/freecad-fillet-1.1.log) · [Curve 1.2](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/freecad-fillet-1.2.log) · [Ripetizione STEP](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/freecad-derived-frame-space.log) · [Ripetizione curve](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/freecad-fillet-ground.log)

Il test che legge i metadati dei tubi dall'anteprima e genera il pezzo SolidCraft e la tavola officina passa. Con OCP 8.0.1.1.0, una ripetizione supplementare ha passato 49 casi di export STEP e rilettura della lunghezza assiale in 10,73 s e 7 casi di STEP in Studio in 18,01 s. Un primo tentativo esponeva OCP solo in `PYTHONPATH`, che lo smoke CLI rimpiazza quando avvia il processo figlio. L'ambiente locale dedicato rende OCP importabile anche dal processo figlio. [Rilettura OCP](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-ocp.log) · [STEP in Studio](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-ocp-studio.log)

Il delta fino a `39c94daf` mantiene quindi valido il perimetro del CAD di `d95cb9c0`. Poiché il candidato cambia anche le prove Python, la suite completa è stata eseguita sullo SHA finale `e92dde85` con OCP disponibile per le verifiche indipendenti. La prima ripetizione conta 2.702 passati, 17 saltati e quattro timeout. I quattro test eseguono Node senza browser e sono scaduti in attesa del blocco usato per serializzare Playwright. Dopo aver escluso dal blocco i soli script verificati come privi di browser, i quattro casi passano in 0,69 s. L'ultima suite completa passa in **1.686,22 s** di parete, con **2.706 passati, 17 saltati, 0 falliti**, e scrive `PASSED` sullo SHA esatto. Tutti i 749 casi nei 55 moduli del filtro CAD storico passano. [Tentativo con coda Node](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-finale-coda-node.log) · [Quattro ripetizioni](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-ripetizione-node.log) · [Gate CAD finale](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-finale.log) · [JUnit finale](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-finale-dettaglio/results.xml)

## Matrici browser, lingue e accessibilità

Le matrici estese di `b50c3780` coprono le serie della 1.1 e le nuove serie del disegno e delle schede. Ciascuna edizione inventaria 490 azioni a 1366 × 768 e 490 a 390 × 844. Lo zoom reale di Chrome 158.0.8127.38 passa da 1750 × 1013 CSS px a 875 × 506, con DPR da 1 a 2, 18 schede e 0 px di overflow orizzontale per edizione. Il passaggio a SolidCraft riapre nove corpi chiusi. La prova Self-hosted nell'editor web `0.50.0-4d87fc3dcda68362` riapre gli stessi nove corpi con rete disattivata dopo il caricamento. [Matrici](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/base-b50c3780/prove/) · [Importazione nell'editor](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/base-b50c3780/selfhost/solidcraft_web_reale/)

Sul candidato finale passano 5/5 serie mirate per edizione. Gli audit axe controllano 76 stati Online e 78 Self-hosted, con zero violazioni. Lo smoke lingua verifica sigle, legenda, unità e descrizioni accessibili in italiano, inglese, tedesco, spagnolo, francese e portoghese. Il controllo di reflow misura **234 combinazioni per edizione**, con 18 schede e 13 combinazioni lingua/viewport. Le opzioni nuove, «Ripristina disposizione» e le schede al 90% rientrano senza tagli orizzontali. [Ripetizioni Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/online-final.tsv) · [Ripetizioni Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/selfhost-final.tsv) · [Audit Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/accessibility_audit/studio-accessibility.json) · [Audit Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/accessibility_audit/studio-accessibility.json)

Il confronto pixel per pixel delle catture a 1366 × 768 dà **zero pixel diversi** tra `b50c3780` e il candidato finale su Gravel, Albarda e Mixte, in entrambe le edizioni. [Confronto delle sei coppie](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/confronto-pixel-desktop.tsv)

## Disegno, schede e dati esistenti

Misure con l'assieme `examples/mixte-mounted-assembly-study.json`, vista laterale in italiano. In entrambe le edizioni, il riquadro e l'SVG conservano esattamente larghezza, altezza e `viewBox` con la scheda aperta. Lo stesso vale durante trascinamento, ridimensionamento e sovrapposizione fra schede.

| Finestra CSS | Riquadro del disegno, px | Altezza SVG, px | Larghezza iniziale di Trasmissione, px | Overflow orizzontale |
| --- | --- | ---: | ---: | ---: |
| 1366 × 768 | 1332 × 506,88 | 482,88 | 1200,59 | 0 px |
| 1920 × 1080 | 1436 × 712,80 | 688,80 | 1294,19 | 0 px |
| 390 × 844 | 368 × 319,39 | 295,39 | 374,00 | 0 px |

Il `viewBox` del Mixte è `-835.310 -771.225 1871.253 1100.229` a tutte e tre le misure. I 295,390625 px dell'SVG sul telefono corrispondono al 35,00% dell'altezza alla precisione di layout del browser. Trasmissione apre centrata al 90% della larghezza utile su desktop. Passano trascinamento sopra la barra e sopra un'altra scheda, presa da otto bordi e angoli, movimento e ridimensionamento da tastiera, recupero al bordo e scheda fissata con selezioni di due tubi e di una ruota. In una ricarica reale a 1366 × 768, una scheda da 1200,59 × 294,98 px spostata di −16 px e allungata di 16 px conserva entrambe le modifiche. «Ripristina disposizione» la riporta alle misure e alla posizione di partenza.

Le prove di migrazione importano i valori di `sessionStorage` emessi dai bundle effettivi di 1.0 e 1.1. Alla partenza della 1.1 Trasmissione è agganciata, con `anchored:true`. Geometria e Ruote hanno posizioni salvate lavorando nella 1.1. Nella 1.0 vengono spostate e salvate tutte e tre. Le tre schede riaperte rimangono nella finestra in ciascuna delle dodici combinazioni fra edizione, provenienza e misura. I vecchi profili partono con mezzerie e quote standard attive e con il disegno a tutta misura.

Il confronto fra motori nativi della 1.1 pubblicata e della 1.2 comprende tre Albarda, Mixte montato, Gravel e Longtail, sulle viste laterale, superiore e piano sella. Sono identici **53.502 valori numerici**, con scarto massimo **0**. Anche le altre chiavi del risultato, escluso l'SVG, coincidono. Il confronto in Studio usa gli stessi file con il preset attivo nella 1.2. `git diff --stat 6e68c257..HEAD -- examples/` restituisce zero modifiche. [Confronto dei motori](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/progetti-confronto.json)

Su Gravel e Albarda le 16 quote desktop compaiono senza collisioni. Ne compaiono 15 sul Mixte, che ha due longheroni al posto della corda di un unico tubo superiore. Lo smoke verifica il testo con sigle, le unità pronunciate e la legenda nella tabella del telaio e in «Scegli le quote». Linee e testo hanno opacità 0,8 in riposo e 1 al puntatore, al focus e in modifica. Il contrasto del testo alla sua opacità di riposo è 6,42:1. Passa la modifica sul disegno con una scheda aperta. Tandem, longtail, long john e cargo a pianale si aprono nei runner dei telai speciali.

Sul Mixte sono visibili 13 mezzerie e 14 elementi con tinta graduata. Il test aggiunge un tubo, controlla che riceva una tinta distinta e verifica che le tinte già assegnate restino stabili dopo aggiunta e rimozione. Il formato alto breve verifica anche la larghezza iniziale di 351 CSS px, pari al 90% del riferimento da 390 px della specifica. [Specifica delle schede](../specs/studio-panels.md)

A 390 × 844 le sei quote rimangono tutte nel riquadro e nel viewport, senza sovrapporsi. Lo smoke modifica SA sul posto su ciascun progetto e confronta il valore della quota ridisegnata con la geometria aggiornata.

| Progetto | WB | Stack | Reach | BBD | SA | HA |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Gravel | 1052,7 | 588,9 | 396,6 | 76,2 | 73,2° | 71,2° |
| Albarda | 1049,3 | 602,4 | 378,2 | 85,3 | 73,6° | 69,1° |
| Mixte | 1015,4 | 575 | 382 | 85 | 74° | 71° |

I confronti in Studio contano **811 misure per edizione**, tutte identiche alla 1.1 con il preset attivo sul candidato. Le posizioni, le etichette e i limiti del disegno sono nei rapporti JSON. [Misure Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/mirate/misure.json) · [Misure Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/mirate/misure.json) · [Sei quote Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/telefono/quote.json) · [Sei quote Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/telefono/quote.json)

| Edizione | Disegno 1366 × 768 | Disegno 1920 × 1080 | Scheda al centro | Scheda sopra la barra | Telefono 390 × 844 |
| --- | --- | --- | --- | --- | --- |
| Online | [Disegno](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/mirate/1366-disegno.png) | [Disegno](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/mirate/1920-disegno.png) | [Attacco](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/floating_panels/1366x768-attacco-centrato.png) | [Trasmissione](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/floating_panels/1366x768-trasmissione-sopra-barra.png) | [Mixte](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/mirate/390-disegno.png) |
| Self-hosted | [Disegno](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/mirate/1366-disegno.png) | [Disegno](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/mirate/1920-disegno.png) | [Attacco](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/floating_panels/1366x768-attacco-centrato.png) | [Trasmissione](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/floating_panels/1366x768-trasmissione-sopra-barra.png) | [Mixte](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/mirate/390-disegno.png) |

## Tavole esportate

Confronto da Studio sul Mixte, per entrambe le edizioni. Il PDF è confrontato rasterizzando la tavola a 2000 px sul lato più lungo. Nel controllo SVG si confrontano sia il file scaricato sia il markup della tavola.

| Versione e impostazione | SVG, byte | PDF, byte | Mezzerie nella tavola | Pixel PDF diversi dalla 1.1 |
| --- | ---: | ---: | ---: | ---: |
| 1.1.0 | 595.033 | 203.757 | 0 | 0 |
| 1.2.0, spente | 595.033 | 203.757 | 0 | 0 |
| 1.2.0, accese | 612.515 | 210.764 | 13 | 6.163 |

Tolte le 13 mezzerie, i due SVG canonicalizzati coincidono con la 1.1. Il peso aumenta di 17.482 byte in SVG e 7.007 byte in PDF. Le sfumature e le etichette del preset di Studio restano fuori dalle tavole. [Tavole Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/mirate/) · [Tavole Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/mirate/)

## Artefatti di rilascio

I due dry-run Online verificano 152 file e i relativi hash, 41 test Python passati, un test opzionale del wheel saltato, quattro smoke del bundle e 443 risposte identiche al servizio Self-hosted. Wrangler 4.168.0 termina con `--dry-run`. Il bundle definitivo usa l'informativa aggiornata ed efficace il 26 novembre 2026, data UTC della build. Lo smoke di rete osserva 122 richieste GET agli asset locali, senza contatti esterni. [Dry-run ordinario](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/online-ordinaria.log) · [Dry-run definitivo](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/online-definitiva.log)

I tre archivi Self-hosted riportano 1.2.0 nel manifest e nel wheel. Le tre installazioni modificano una quota, salvano e riaprono il progetto, scaricano SVG e STEP ed espongono 161 strumenti MCP ciascuna. La prova macOS ripristina il progetto in un'altra installazione. Le due prove Linux conservano revisione, hash STEP e password dopo riavvio e ripristino Compose su volumi vuoti.

| Piattaforma | Archivio, byte | Immagine locale, byte | STEP, byte | Solidi OCP |
| --- | ---: | ---: | ---: | ---: |
| macOS arm64, Python 3.12 | 85.253.032 | — | 146.977 | 9 |
| Linux arm64, Python 3.11 | 83.998.987 | 723.679.217 | 146.964 | 9 |
| Linux amd64, Python 3.11 | 89.646.912 | 834.727.996 | 146.789 | 9 |

Il controllo indipendente ricalcola 11 hash di consegna e 409 hash nel tar delle fonti da 1.159.219.200 byte. I 19 asset di guida, privacy e favicon coincidono con il sorgente nei tre wheel e sono serviti via HTTP dalle due immagini senza rete Docker. [Manifest Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/manifest-selfhost.json) · [Consegna](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/consegna.log) · [Rilettura STEP](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/ocp.log)

## Caricamento Online a freddo

Stesso driver del gate 1.1, con tre contesti nuovi a 1650 × 962 e una ricarica per contesto. Entrambe le versioni sono servite su loopback e misurate in serie alla fine del gate, senza limitazioni artificiali di rete o CPU. La tabella riporta le mediane dalla navigazione alla presenza del primo SVG e i tempi di caricamento.

| Versione | Cache | Disegno | TTFB | FCP | LCP | CLS | Risposte HTTP | Byte |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1.1.0 pubblicata | Fredda | 296,7 ms | 1,7 ms | 60 ms | 196 ms | 0,01464 | 110 | 9.774.706 |
| 1.1.0 pubblicata | Ricarica | 245,1 ms | 1,2 ms | 32 ms | 144 ms | 0,01464 | 110 | 9.774.706 |
| 1.2.0 candidata | Fredda | 312,8 ms | 1,7 ms | 60 ms | 208 ms | 0,01464 | 112 | 9.822.014 |
| 1.2.0 candidata | Ricarica | 251,7 ms | 1,2 ms | 32 ms | 148 ms | 0,01464 | 112 | 9.822.014 |

Il primo disegno 1.2 arriva **6,0 ms** dopo i **306,8 ms** del gate 1.1, **16,1 ms** dopo la 1.1 rimisurata nella stessa sessione e **0,4 ms** dopo i **312,4 ms** dello sviluppo. Le due serie durano 9,34 s e 8,64 s. [Mediane e differenze](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/perf.json) · [Campioni e screenshot](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/prestazioni/)

## Anteprime attive

Le due porte rispondono con HTTP 200. Il browser apre Studio e legge da `version.json` la versione 1.2.0, l'ID di build e lo SHA completo `e92dde85b9128b6ec8a6f6c970213afad40337c6`. Online serve il bundle con informativa definitiva e Self-hosted il runtime installato offline dall'archivio macOS arm64. L'ID di quest'ultimo è lo SHA-256 dell'archivio.

| Edizione | Studio | ID di build |
| --- | --- | --- |
| Online, informativa definitiva | [39880](http://127.0.0.1:39880/) · [version.json](http://127.0.0.1:39880/version.json) | `41843a11cd7b78bc5076` |
| Self-hosted, macOS arm64 | [39881](http://127.0.0.1:39881/) · [version.json](http://127.0.0.1:39881/version.json) | `f7e619c45a45913de5b795736e205cce76625b61f6200c47da5b5046a782c144` |

I due processi di anteprima rimangono in ascolto. Il cambio interrompe il servizio per 0,223 s Online e 0,709 s Self-hosted. [Cambio delle anteprime](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/anteprime.log) · [Studio Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/online/anteprima/01-studio.png) · [Studio Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/selfhost/anteprima/01-studio.png)

## Prove escluse

La lista delle prove saltate rimane nei log. Bundle, guida e wheel sono stati verificati separatamente sui due artefatti finali. Restano fuori LinuxCNC opzionale e la rilettura DXF con `ezdxf`, il pilota Leptos, la prova manuale con screen reader, i dispositivi mobili fisici, Linux amd64 su hardware nativo e le misure sul campo. Tutti gli artefatti BikeCraft sono locali. [Ambiente](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/ambiente-finale.txt) · [Salti del CAD](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.2/gate/prove/cad-finale-contatori.json)
