# Portare un telaio BikeCraft in SolidCraft web

Verifica del 24 novembre 2026. La fattibilità Online è stata valutata su BikeCraft `release/1.0` a `8d9d6bd`; la successiva [verifica STEP della Self-hosted](#compatibilità-step-della-self-hosted) include `c3993bf4` e la correzione dei foderi.

**Esito.** SolidCraft web può aprire dal computer un progetto nativo o uno STEP. Nella Self-hosted questi file sono già artefatti della build CAD. Nell’edizione Online i file esportabili in comune con SolidCraft sono disegni 2D. Il documento BikeCraft, il risultato del calcolo WASM e lo script di comandi SolidCraft hanno tre strutture diverse. Nessuna delle tre è documentata come progetto 3D importabile dal menu File dell'app pubblica. [Guida all'importazione](https://docs.solidcraft.io/guide/files.html) · [Perimetro Online](../deploy/online.md)

## Quale SolidCraft

Il collegamento «Try it in the browser» del progetto porta da [solidcraft.io/app](https://solidcraft.io/app) a **[app.solidcraft.io](https://app.solidcraft.io/)**. La richiesta HTTPS ha restituito l'applicazione e il suo manifesto dichiarava `0.47.0-7268c4484220d686`. Il bundle locale in `/Applications/SolidCraft.app` riportava **0.44.1** in `Contents/Info.plist`, confermato da `Contents/MacOS/solidcraft-cli --version`. Il README incluso in `Contents/Resources/Licenses/README.md` collega app, guida e API browser. Il menu Aiuto apre il manuale online. La **0.24.1** citata nel brief è stata verificata con il suo manuale e con la CLI ufficiale estratta separatamente. [Manifesto della build pubblica](https://app.solidcraft.io/build.json) · [Aiuto della 0.44.1](https://github.com/tangency-labs/solidcraft/blob/v0.44.1/crates/ui-egui/src/help.rs) · [Manuale della 0.24.1](https://github.com/tangency-labs/solidcraft/blob/v0.24.1/docs/book/src/guide/files.md)

| Ingresso | Cosa documenta SolidCraft | Conseguenza per BikeCraft |
|---|---|---|
| File → Open / Open from computer | Progetto nativo con timeline, in contenitore o JSON di progetto. Estensione `.solidcraft` nella 0.24.1, `.sc` nella release web rilevata, che legge anche i precedenti. | La Self-hosted può già fornire `frame.solidcraft`. La serializzazione richiede un documento CAD con feature. |
| File CAD | STEP AP203/214/242 porta corpi solidi, posizioni e assiemi. La guida elenca anche IGES e mesh 3MF/STL/OBJ/glTF. Il supporto del selettore dipende dalla versione. | STEP è adatto al telaio misurabile. Una mesh porta triangoli e richiederebbe una tassellazione 3D delle pareti, dei fori e dei tagli. |
| DXF e SVG | Entrano come geometria di sketch. | La vista laterale, la pianta e le dime di BikeCraft sono utilizzabili come riferimenti 2D. Non contengono i corpi del telaio. |
| Script JSON | Il formato pubblico contiene `commands` con `command` e `params`. Il manuale ne documenta l'esecuzione tramite CLI. Nella scheda SolidCraft l'API JavaScript offre anche `engine.batch` e `engine.script`. | Portare il compilatore in WASM produrrebbe una lista eseguibile dal motore. Manca un import della lista da file documentato per l'utente dell'app web. |
| Collegamento `?open=` | Accetta un URL HTTPS codificato verso un **progetto nativo ospitato**, con CORS consentito dall'host, o un percorso della stessa origine. | Richiede un progetto già serializzato e raggiungibile. Il meccanismo esclude i Blob URL locali di BikeCraft e gli URL `data:`. |
| Editor incorporato | `?embed=editor` espone `window.solidcraft` alla pagina che ospita l'editor sulla **stessa origine**. `document.import` legge il JSON nativo. | Il dominio BikeCraft e l'app pubblica hanno origini diverse. Le fonti consultate non documentano un ricevitore `postMessage` per consegnare un modello o una lista di comandi tra questi domini. |

Fonti del comportamento web: [guida file della 0.47.0](https://github.com/tangency-labs/solidcraft/blob/v0.47.0/docs/book/src/guide/files.md), [selettore del browser](https://github.com/tangency-labs/solidcraft/blob/v0.47.0/apps/solidcraft-web/src/disk.rs), [collegamenti e modalità embed](https://github.com/tangency-labs/solidcraft/blob/v0.47.0/docs/book/src/guide/getting-started.md#design-links-and-embeds), [API browser](https://github.com/tangency-labs/solidcraft/blob/v0.47.0/docs/browser-api.md), [script](https://github.com/tangency-labs/solidcraft/blob/v0.47.0/docs/scripts.md). Anche la [guida web 0.24.1](https://github.com/tangency-labs/solidcraft/blob/v0.24.1/docs/book/src/guide/getting-started.md#web) e la relativa [API](https://github.com/tangency-labs/solidcraft/blob/v0.24.1/docs/browser-api.md) distinguono il collegamento a un progetto dai comandi eseguiti nella scheda.

## Confine fra geometria e modello CAD

Il binding WASM espone `Engine.execute` sullo stesso core Rust dell'host. `frame.solve`, `tube.cut`, `assembly.solve` e `frame.miter` producono dati geometrici strutturati. La presentazione usa tali dati per viste, tavole e disegni. La mesh mostrata dal visualizzatore CAD della Self-hosted viene scaricata dalla build locale. Quel visualizzatore contiene un lettore OBJ. [Contratto Rust](../../crates/bikecraft-core/src/lib.rs) · [Binding WASM](../../crates/bikecraft-wasm/src/lib.rs) · [Lettore della mesh](../../src/bikecraft/studio_assets/cad-preview.js)

| Parte | Già calcolato in Rust/WASM | Lavoro eseguito oggi in Python per SolidCraft |
|---|---|---|
| Tubi e butting | Assi, lunghezze, taglio del grezzo, inversione, profilo di spessore per stazione. Per le sezioni personalizzate anche percorso, orientamento e sezioni. | Disegna il profilo chiuso della parete e lo rivoluziona. Per le sezioni variabili costruisce sezioni e loft, compreso il vuoto interno. |
| Piantone, sterzo e movimento | Punti e raccordo del piantone, quote di sterzo e scatola, profili degli eventuali manicotti. | Crea i parametri locali, lo sketch del percorso raccordato e il tubo cavo; realizza sterzo, scatola e manicotti per rivoluzione. |
| Carro | Percorsi dei foderi e geometria di studio, oppure segmenti retti/archi, ponticelli, forcellini e flange quando dichiarati. | Costruisce i rispettivi solidi, i fori e gli scassi previsti. Il carro semplificato mantiene le approssimazioni dichiarate nella build originale. |
| Sgolature | Per la giunzione selezionata restituisce il bersaglio, l'intervallo sul tubo, il profilo di intersezione e, su richiesta, il volume asportato. | Controlla ammissibilità e sovrapposizioni, costruisce gli utensili finiti e applica i tagli booleani solo alle giunzioni selezionate. |
| Assieme | Posizioni, profili di ruote e primitive dei sottogruppi presenti nel documento. | `compile_assembly` aggiunge rivoluzioni, cilindri, estrusioni e loft, lavorazioni cavi, nomi e colori. Tandem e cargo hanno compilatori dedicati. |

Il porting di un piano comandi può quindi riutilizzare il risolutore e il catalogo. Resta da condividere la traduzione in feature di `_compile_frame` e `compile_assembly`, inclusi nomi, piani locali, pareti interne, ordine e selezione dei tagli. La scrittura del file nativo o STEP avviene **dopo** l'esecuzione del piano. Il backend STEP diretto usa a sua volta il piano dell'host Python e OCP, con un elenco esplicito di forme supportate. [Compilatore e verifica](../../src/bikecraft/solidcraft.py) · [Sezioni](../../src/bikecraft/tubing_cad.py) · [Carro](../../src/bikecraft/rear_triangle_cad.py) · [Sgolature](../../src/bikecraft/miters_cad.py) · [STEP diretto](step-ocp.md)

## Scelta per le due edizioni

| Strada | Costo e limite |
|---|---|
| Scaricare il nativo dalla Self-hosted e aprirlo in SolidCraft web | Disponibile quando l'host ha generato il modello. Mantiene la timeline. Per l'Online servirebbero il compilatore e uno scrittore nativo compatibile, oppure il motore ufficiale. |
| Scaricare un file comandi da entrambe le edizioni | Porting del solo compilatore, senza secondo kernel in BikeCraft. È la strada preferibile per conservare le feature se SolidCraft offre un comando web per scegliere ed eseguire lo script in un nuovo documento. Servirebbero contratto versionato, gestione dell'errore e comportamento delle esecuzioni parziali. |
| Aprire la web app direttamente | Un semplice link apre l'editor vuoto. Il link al modello richiede hosting del file e permessi CORS; comporta trasferimento del progetto e una scelta esplicita dell'utente. Per il trasferimento locale tra origini servirebbe un protocollo documentato lato SolidCraft. |
| Ospitare l'editor SolidCraft sulla stessa origine | È possibile usare l'API documentata per eseguire il piano e salvare il nativo. Richiede distribuire e aggiornare anche l'editor, oltre al porting del compilatore. Il solo WASM della build pubblica rilevata dichiara 208 469 380 byte nell’intestazione Content-Length di una richiesta HEAD senza compressione. |
| Scaricare uno STEP generato nel browser | L'import del formato è già documentato. Richiede un backend B-rep/WASM in BikeCraft con rivoluzioni, sweep, loft, fori e booleane per il perimetro dichiarato, scrittore STEP e verifica corpo per corpo. Conserva i solidi come feature importate; la storia di costruzione resta in BikeCraft. |
| Esportare una mesh o un disegno | Una mesh multi-corpo richiede un nuovo generatore e una tolleranza di tassellazione. I disegni 2D già disponibili costano solo l'apertura manuale, ma non permettono di misurare i corpi richiesti. |

**Raccomandazione iniziale.** Usare il download nativo seguito da File → Open nella Self-hosted. Per l'Online, chiedere a SolidCraft se intende supportare il caricamento locale del proprio formato comandi. Se l'obiettivo è avere solidi indipendentemente da questa funzione, la strada consigliata è sviluppare il backend STEP nel browser, caricandolo solo su richiesta. L'import STEP esiste già in SolidCraft; il lavoro è in BikeCraft. In entrambi i casi il download locale consente di mantenere privato il progetto e lascia all'utente la scelta di aprirlo nell'altra applicazione.

## Prove di fattibilità sulla baseline 8d9d6bd

Il caso telaio è [Albarda Custom M](../../examples/albarda-custom-m.json), con l'[assieme corrispondente](../../examples/albarda-custom-assembly.json) usato per verificare il secondo compilatore. Il catalogo è quello del worktree. Per ripetere il controllo dei due formati JSON, con il core nativo compilato e le dipendenze BikeCraft installate:

```sh
cargo build --locked --release -p bikecraft-core-cli
PYTHONPATH=src python -m bikecraft.cli plan examples/albarda-custom-m.json > plan.json
jq '{commands}' plan.json > commands.json
solidcraft-cli exec doc.open '{"path":"commands.json"}'
solidcraft-cli run commands.json --save frame-native.json --json-out misure.json --quiet
```

- **Motore BikeCraft.** Eseguito il modulo WASM reale del worktree con wasm-bindgen 0.2.106 in Node, senza host Python. Le 60 operazioni dichiarate comprendono `frame.solve`, `assembly.solve` e `frame.miter`. Le tre chiamate riescono e restituiscono rispettivamente geometria del telaio, geometria dell'assieme e studio della giunzione `top_head`. Il confronto di tutta la geometria del telaio con quella usata dal compilatore Python dà le stesse chiavi, stringhe ed elementi, con scarto numerico massimo di 1,5 × 10⁻¹⁴. Il compilatore Python emette 69 comandi per il telaio e 106 per l'assieme.
- **Disegno.** L'SVG laterale prodotto da `Engine.preview`, aperto con `open` nel server MCP SolidCraft, genera uno sketch con 62 curve. `measure` restituisce zero corpi. La skill MCP `skill_reference("solidcraft-modeling")` descrive le feature e le misure; `list_commands` per `doc.open`, `import` e `script` distingue l'apertura di un progetto dall'esportazione di uno script di timeline.
- **Progetti nella web app pubblica.** Da Chromium/Playwright, nella scheda SolidCraft 0.47.0, `document.import({text, name})` rifiuta il JSON BikeCraft e il file con i soli 69 comandi. Gli errori sono rispettivamente `invalid type: map, expected a string` e «missing field `name`». Il comando locale `doc.open` della 0.44.1 dà gli stessi errori. Il JSON di progetto salvato da SolidCraft 0.44.1 con `--save` viene invece aperto dalla web app con **19 feature, zero errori e nove corpi chiusi**. Questa prova usa l'API nella scheda di destinazione.
- **Misure.** Confrontati per nome tutti i corpi del progetto web con la misura nativa del backend Self-hosted 0.44.1. Scarto massimo su ciascuno dei sei estremi di un corpo inferiore a 4 × 10⁻¹⁵ mm. L'ingombro complessivo va da (−423,199; −80,464; −26,000) a (460,636; 80,464; 609,105) mm nel riferimento BikeCraft con origine al movimento centrale. Volume totale 312 190,924 mm³.
- **Replay nella scheda.** In un secondo contesto Chromium, editor vuoto, la chiamata pubblica `window.solidcraft.request("engine.batch", {commands, rollback: true})` eseguita **nella pagina SolidCraft** completa tutti i 69 comandi e produce i nove corpi chiusi. Questo conferma la compatibilità del piano per la fixture. Un pulsante sull'origine BikeCraft non ha accesso a quell'oggetto nella scheda pubblica.
- **Controllo della Self-hosted per versione.** Eseguita `python -m bikecraft.cli build examples/albarda-custom-m.json` due volte. Con la [CLI ufficiale 0.24.1](https://github.com/tangency-labs/solidcraft/releases/tag/v0.24.1), estratta nel worktree dopo verifica dello SHA-256 pubblicato, la build completa supera la riapertura nativa e STEP. I nove nomi coincidono con quelli del replay web 0.47.0; scarto massimo sugli estremi di ogni corpo **0,000772 mm** (arrotondato per eccesso). Con la 0.44.1 installata il nativo si riapre con tutti e nove i corpi. Il controllo sullo STEP fallisce perché alla riapertura risultano sette corpi. Mancano `Left_chainstay_PROXY` e `Drive_chainstay_PROXY`. BikeCraft segnala il fallimento della build. La causa e la verifica della correzione per la Self-hosted sono riportate sotto.

- **File della build verificata.** Trascinato il `frame.solidcraft` della Self-hosted 0.24.1, tramite Chromium, nella web app pubblica 0.47.0. Dopo il caricamento `inspect` riporta gli stessi nove corpi chiusi, con identici nomi. Confronto con `native-measurements.json` della build 0.24.1: massimo scarto sugli estremi **0,000772 mm**, sul volume di un corpo **0,018%**. Ripetuto con il comando Apri da tastiera e lo stesso file restituito automaticamente dal selettore Chromium: misure identiche al trascinamento.

## Percorso consegnato nella 1.0

La generazione resta nella Self-hosted. Da BikeCraft Online si salva il JSON e lo si apre nella Self-hosted. Dopo **Genera 3D → Genera con SolidCraft**, in **Risultati 3D** il comando **Apri in SolidCraft web** è accanto a **File SolidCraft**. Disponibile anche accanto al nativo dello studio beam. Scarica il nativo verificato della revisione e apre l'editor pubblico in una nuova scheda. L'utente sceglie **File → Open from computer** e seleziona il file. BikeCraft non invia il progetto a SolidCraft. [Guida Online](../../static_demo/guide.html#limiti-web) · [Guida di SolidCraft](https://docs.solidcraft.io/guide/getting-started.html)

Il browser richiede solo la pagina iniziale dell'editor, senza referrer, parametri o collegamento alla scheda di origine. Il parametro `?open=` richiederebbe che l'editor possa recuperare il progetto da un URL ospitato. La scheda Self-hosted ricorda la richiesta di download per URL di artefatto, anche dopo un ricaricamento. Se il download è stato annullato o il file è stato cancellato, **File SolidCraft** consente di scaricarlo di nuovo. [Modulo Studio](../../src/bikecraft/studio_assets/solidcraft-web.js)

Lo smoke genera Albarda Custom M attraverso Studio, confronta lo SHA-256 del file scaricato con il manifest e riapre quel file con la CLI SolidCraft. Controlla nove corpi chiusi per nome, i testi nelle sei lingue, l'attivazione da tastiera e i due ordini di download. Il test intercetta la sola navigazione verso l'editor per verificare destinazione, metodo, assenza di corpo e referrer senza dipendere dal sito esterno. Per ripeterlo, avviare Studio con SolidCraft disponibile e indicare il suo URL:

```sh
BIKECRAFT_STUDIO_URL=http://127.0.0.1:8773 node scripts/studio_solidcraft_web_smoke.cjs
node scripts/static_bundle_smoke.cjs
node scripts/online_host_parity.cjs
```

La prova dal vivo ha aperto la pagina iniziale dell’editor pubblico 0.47.0 e vi ha trascinato il file effettivamente scaricato dalla Self-hosted 0.48.1. Tutti e nove i corpi riaperti sono chiusi e hanno gli stessi nomi; scarto massimo sugli estremi rispetto alle misure della generazione locale pari a 5,7 × 10⁻¹⁴ mm.

Il modulo viene richiesto solo dall'host con capacità CAD. La nota Online e la guida descrivono il percorso in testo semplice. Sul bundle statico la prova browser ha contato 88 GET a risorse locali, zero chiamate a `/api/` e zero richieste esterne. La prova di parità ha confrontato 405 risposte con la Self-hosted. [Smoke Self-hosted](../../scripts/studio_solidcraft_web_smoke.cjs) · [Smoke Online](../../scripts/static_bundle_smoke.cjs) · [Parità](../../scripts/online_host_parity.cjs)

## Compatibilità STEP della Self-hosted

Per Albarda Custom M, il vecchio piano usava `solid.pipe` per i due foderi bassi cavi. Il nativo salvato da SolidCraft 0.44.1 contiene entrambi i foderi. Anche il suo STEP contiene le nove entità `MANIFOLD_SOLID_BREP` con i nomi previsti. Quando lo rilegge, SolidCraft 0.44.1 rifiuta una faccia toroidale di ciascun fodero. Su un file con altri corpi l'import può terminare con un risultato parziale. La verifica BikeCraft ha rilevato la perdita.

Il compilatore mantiene il percorso con i due tratti tangenti e il raccordo circolare. Ora disegna la parete con due cerchi concentrici all'inizio del percorso e realizza uno sweep della corona. L'asse X della sezione giace nel piano della piega, l'asse Y è normale a quel piano. Questo fissa l'orientamento della sezione e della cucitura circolare. Raggio di raccordo, diametri, spessore, posizione e nomi dei corpi restano quelli del progetto. La mappa di revisione segue entrambi gli sketch; passando da un vecchio piano con pipe a uno con sweep registra la sostituzione dei relativi produttori. [Compilatore](../../src/bikecraft/solidcraft.py) · [Revisioni native](../../src/bikecraft/cad_updates.py)

| Verifica su Albarda Custom M | Risultato |
|---|---|
| Build completa con 0.44.1, riapertura nativa e STEP | Nove corpi chiusi a ogni passaggio. Ciascun fodero contiene un guscio chiuso e misura 21 192,7863 mm³ anche dopo il passaggio STEP. |
| Stessa build con 0.24.1 | Nove corpi, controlli di ingombro e volume superati. Rispetto al vecchio nativo 0.24.1, lo scarto massimo sugli estremi dei foderi è 0,00072 mm. |
| Stessa build con 0.48.1, installata durante le prove | Nove corpi e verifiche native e STEP superate. |
| Revisione di una build precedente 0.24.1 | La revisione termina con nove corpi; il rapporto identifica la sostituzione dei due produttori dei foderi. |
| Modifica del carro da 426 a 431 mm nel nuovo nativo 0.44.1 | Build e riaperture superate, tutti e nove gli identificatori dei produttori conservati. |
| File nativo corretto 0.44.1 trascinato nell'editor pubblico 0.47.0 | Nove corpi chiusi con gli stessi nomi. Massimo scarto sugli estremi dei corpi rispetto alla misura nativa inferiore a 4 × 10⁻¹⁵ mm. |

### Ripetere la verifica Self-hosted

Attivare l'ambiente Python di sviluppo dalla radice del repository. Impostare `cad_cli` sul percorso assoluto della CLI da verificare. Durante le prove l'applicazione installata è passata dalla 0.44.1 alla 0.48.1. Per completare la suite con la versione richiesta si è usata una copia della CLI dal [pacchetto ufficiale 0.44.1](https://github.com/tangency-labs/solidcraft/releases/tag/v0.44.1). Lo SHA-256 coincide con quello registrato nel manifest della prima build con l'app installata, `7733251a4cea2cce41f45140a326b594f162261c76fb4ab3b8fb29f2d6049004`.

```sh
export PYTHONPATH=src
export BIKECRAFT_SOLIDCRAFT_CLI="$cad_cli"
export PATH="$(dirname "$cad_cli"):$PATH"
export BIKECRAFT_OUTPUT_DIR="$PWD/build/solidcraft-check"
cargo build --locked --release -p bikecraft-core-cli
export BIKECRAFT_CORE_BINARY="$PWD/target/release/bikecraft-core-cli"
"$cad_cli" --version
python -m bikecraft.cli build examples/albarda-custom-m.json
export BIKECRAFT_INTEGRATION=1 BIKECRAFT_SOLIDCRAFT_INTEGRATION=1 BIKECRAFT_RUST_INTEGRATION=1
rg -l 'BIKECRAFT_(SOLIDCRAFT_)?INTEGRATION' tests -g 'test_*.py' |
  sort | xargs python -m pytest -ra
```

La build stampa i percorsi del nativo e dello STEP. Nella stessa directory `native-measurements.json` e `step-measurements.json` riportano nomi, volumi, gusci e ingombri. Per il controllo web trascinare `frame.solidcraft` nell'editor e confrontare `solidcraft.inspect({measure:true})` con la misura nativa. [Editor pubblico](https://app.solidcraft.io/)

### Altri esiti della suite CAD su 0.44.1

Nei 52 moduli che contengono test opt-in SolidCraft sono stati eseguiti anche i rispettivi test ordinari: **696 superati, 26 falliti e 4 saltati su 726 casi**. I quattro saltati richiedono FreeCAD per la verifica Longtail. Tutti i casi SolidCraft opt-in sono stati eseguiti. Il prospetto seguente comprende tutti e 26 i fallimenti.

L'assieme Albarda con ruote passa con 15 corpi. Passano i nove casi del modulo di integrazione principale, i sei del modulo revisioni, il tandem nativo e STEP, il Long John con sterzo e le quattro configurazioni Longtail (diamond 17 corpi, step-through 16, mixte 18, branched 17). [Integrazione](../../tests/test_solidcraft_integration.py) · [Tandem](../../tests/test_tandem_cad.py) · [Long John](../../tests/test_bakfiets_cad.py) · [Longtail](../../tests/test_longtail_project.py)

| Casi in errore | Riscontro |
|---|---|
| Mixte con attacchi ai foderi curvi (1) e carro esplicito con flange o asole (2) | Nel Mixte il nativo è chiuso. Dopo la riapertura STEP `rear_chain_left` ha due gusci, è aperto e non ha volume misurabile. Nei due test del carro esplicito manca lo stesso corpo: 12 su 13 nella prova delle flange, 10 su 11 in quella delle asole. Il Mixte fallisce anche prima della correzione su `c3993bf4`. Questi telai usano il compilatore del carro a segmenti e giunzioni. [Topologie](../../tests/test_frame_topology.py) · [Carro](../../tests/test_rear_triangle_cad.py) |
| Guaine nominali e fuori griglia (2) | Nelle misure STEP, l'estremo della guaina freno anteriore n. 2 nominale si discosta di 1,068 mm e quello della guaina cambio anteriore n. 2 fuori griglia di 0,282 mm. Entrambe hanno ancora un guscio chiuso. [Guaine](../../tests/test_cables.py) |
| Sgolature (10) | Il job con piantone piegato e taglio `down_bb_seat` fallisce sul tubo obliquo prima della revisione. I due tagli ovali del tubo orizzontale (profilo costante e variabile), il carro con forcellini e il caso dei quattro tagli ai foderi falliscono i controlli sulla topologia. Sui ponticelli falliscono la prova dei due tagli nella configurazione curva, entrambe le configurazioni con taglio ad arco ed entrambe con raccordo. Il raccordo sul ponticello diritto fallisce il controllo di superficie; sugli altri quattro la riapertura fallisce il controllo di validità dei corpi. [Sgolature](../../tests/test_cad_miters.py) |
| Import di componenti STEP forniti (11) | Un caso ciascuno per catalogo, portaborraccia con corridoi e import yoke, sei per il montaggio yoke (anche sull'assieme Albarda) e due per il montaggio di portaborraccia/adattatore. Il verificatore BikeCraft rifiuta l'unità prima di misurare il componente. Per esempio, nello STEP del portaborraccia il contesto geometrico 3D usa millimetri; il contesto parametrico 2D non ha `GLOBAL_UNIT_ASSIGNED_CONTEXT`. BikeCraft richiede oggi un'assegnazione in ogni contesto geometrico. [Verificatore](../../src/bikecraft/asset_verification.py) · [Montaggi yoke](../../tests/test_reference_mount.py) · [Accessori](../../tests/test_supplied_accessory.py) |

Sulla 0.24.1 anche il codice precedente, estratto da `c3993bf4`, fallisce la revisione che modifica il reach e quella che porta il carro Albarda da 426 a 431 mm. In entrambi i casi `sketch.inspect` restituisce `that sketch is not evaluated (rolled back or not a sketch)`. La build da documento, le due riaperture e la migrazione del vecchio nativo Albarda alla nuova rappresentazione dei foderi sono state verificate con successo sulla 0.24.1. Per la revisione con modifica di geometria è stata verificata la 0.44.1.

### Segnalazione upstream pronta per l'invio

**SolidCraft 0.44.1 rejects the toroidal face of its own STEP export for an oblique hollow pipe**

On macOS arm64, save the following as `pipe.json`. Units are millimetres. A single body reproduces the failure without BikeCraft, an assembly, materials or boolean cuts.

```json
{"commands":[
  {"command":"sketch.create","params":{"name":"P","plane":{
    "origin":[-15,26,0],
    "x_dir":[-0.9636399284602003,0.1772385584079689,0.1999614505115547],
    "y_dir":[-0.1396728268661245,-0.9720861653857376,0.188520525410042]
  }}},
  {"command":"sketch.line","params":{"points":[[0,0],[100,0],[400,30]],"infer":false}},
  {"command":"sketch.fillet","params":{"a":"l1","b":"l2","radius":100}},
  {"command":"sketch.finish","params":{}},
  {"command":"solid.pipe","params":{"path_sketch":"P","path":["l1","a1","l2"],"diameter":19,"wall":0.9,"body_name":"Tube"}}
]}
```

```sh
solidcraft-cli run pipe.json --save pipe.solidcraft --out pipe.step --json-out native.json --quiet
solidcraft-cli exec doc.open '{"path":"pipe.step"}'
```

Expected: one closed hollow solid named `Tube`. SolidCraft 0.44.1 writes the STEP successfully, then its reader rejects the only body with `face 3 loop 0: loop encloses no (u, v) area`. With the unchanged file, SolidCraft 0.24.1 reads one closed solid and Open CASCADE 7.8.1 (FreeCAD `Part.read`) reads one valid closed solid with volume 20,546.7689 mm³. In the original frame, both chainstays are omitted from the import while seven other bodies survive. An explicit annular sweep on the same path, with the radial axis of the section in the plane of the bend, round-trips on both SolidCraft versions. SolidCraft CLI 0.47.0 and 0.48.1 both read the original 0.44.1 STEP and reopen their own export of this reproducer. The observed failure is version-specific. This case may be useful as a regression test or for a 0.44.x backport.
