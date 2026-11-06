# Rapporto di parità BikeCAD Pro

Aggiornamento: 6 novembre 2026. Stato della revisione: CORE-03 integrato con #42; CORE-04 integrato con [PR #43](https://github.com/SebastianMalara/BikeCraft/pull/43); incremento R2 sella/reggisella integrato con PR #45; quote a terra, cronologia e job CAD integrati con #46; trasmissione generica integrata con #47; distinta/masse e revisione della sagoma sella verificate localmente. Questo rapporto descrive ciò che si può sostenere con le prove conservate nel repository; non è una certificazione di equivalenza generale.

## Come leggere il rapporto

- **Operazione verificata**: un'operazione circoscritta ha un confronto ripetibile con un risultato BikeCAD identificato, con versione, input, convenzioni e tolleranza dichiarati. Non estende la conclusione ad altre operazioni o configurazioni.
- **Parziale**: esiste almeno una capacità BikeCraft pertinente, ma mancano parte del flusso, varianti o confronto necessario per dichiarare l'equivalenza.
- **Assente**: la capacità indicata è ancora da realizzare secondo la matrice tecnica. Non implica che ogni possibile prerequisito sia assente.
- **Non verificata**: non esiste qui prova sufficiente per decidere l'equivalenza. Può applicarsi anche a una funzione implementata.

Le righe raggruppano famiglie della [matrice BC-001–022](bikecad-coverage.md#matrice-di-copertura), non operazioni atomiche. Una famiglia parziale può contenere operazioni assenti o non verificate. Non si riporta una percentuale globale: il numero di link FAQ o di famiglie non è un denominatore di funzionalità confrontabili. L'[inventario](../research/bikecad-inventory.json) è un indice di fonti, non una misura di parità.

## Confronto diretto disponibile

| Operazione e risultato | Evidenza e limite |
| --- | --- |
| **Verificata, caso circoscritto:** import delle righe numeriche selezionate di un CSV italiano di BikeCAD Pro 20.1 e controllo dell'interasse risolto. Il CSV espone 990 mm; BikeCraft calcola circa 989,57 mm con i valori selezionati e le assunzioni documentate. | [Provenienza, convenzioni e limiti](../research/bikecad-csv-validation.md) · [fixture](../../examples/import-presets/bikecad-pro-20.1-it-numeric.csv) · [test import](../../tests/test_bikecad_export.py) · [test contratto](../../tests/test_core_contract.py). Accordo entro l'arrotondamento visualizzato, non ricostruzione completa: modello strada predefinito, piantone dritto, una lingua e un layout. |

L'[audit](bikecad-pro-audit.md) ha censito menu e pannelli della **20.1** in esecuzione; censire un controllo non equivale a provarne il comportamento. Le novità fino alla **24.5** provengono dalle note ufficiali: la 24.5 non è stata eseguita per questo confronto. Sottoschede, varianti, export e calcoli richiedono prove dedicate. I test geometrici con valori indipendenti verificano proprietà di BikeCraft; il confronto Python/Rust verifica coerenza fra implementazioni BikeCraft. Nessuno dei due, da solo, dimostra corrispondenza completa con Pro. [Test geometrici](../../tests/test_geometry.py) · [test Python/Rust](../../tests/test_rust_core.py)

## Stato per famiglia

Le evidenze BikeCraft nelle righe parziali mostrano capacità interne, non equivalenza BikeCAD salvo il caso CSV sopra. La matrice collegata contiene fonti ufficiali e criteri di uscita per ogni ID.

| ID | Famiglia | Stato e limite principale | Evidenza BikeCraft |
| --- | --- | --- | --- |
| BC-001, 012 | Geometria, quote e modalità | **Parziale**: solver, modalità anteriori e posteriori e blocchi; modalità basate sui contatti rider e confronto Pro per ciascuna modalità non verificati. | [Contratto e prove](../../tests/test_core_contract.py) |
| BC-002 | Interfacce e posizionamento | **Parziale**: trasformazioni e riferimenti; montaggio completo e compatibilità degli standard restano aperti. | [Test posizionamento](../../tests/test_core_contract.py) |
| BC-003, 008 | Tubi, carro, yoke e forcellini | **Parziale**: tubi e carro con limitazioni geometriche; sezioni, sagomature e attacchi completi restano aperti. | [Geometria](../../src/bikecraft/geometry.py) · [matrice](bikecad-coverage.md#matrice-di-copertura) |
| BC-004 | Import e scambio | **Parziale**: caso CSV 20.1 verificato sopra; varianti, altre lingue e BCAD nativo non verificati. | [Test CSV](../../tests/test_bikecad_export.py) |
| BC-005 | Build CAD ed export 3D | **Parziale**: job persistenti isolati, cancellazione/ripetizione, manifest e riapertura nativa/STEP; aggiornamenti delle feature CAD in situ e equivalenza all’export Pro non verificati. | [Integrazione SolidCraft](../../tests/test_solidcraft_integration.py) · [Percorso editor–STEP](../../tests/test_native_studio_build.py) |
| BC-006, 007 | Librerie, forcella e cockpit | **Parziale**: parti generiche e varianti manubrio; librerie riutilizzabili, modelli e standard completi restano aperti. | [Roadmap, seconda tappa](bikecad-pro-roadmap.md#avanzamento-della-seconda-tappa) |
| BC-009 | Ruote e metriche a terra | **Parziale rispetto a BikeCAD**: ruote generiche, raggi differenti, BB, trail, standover e centri rispetto al terreno; interfaccia nominale mozzo/forcella. Raggiatura, varianti e confronto numerico Pro non verificati. | [Test assieme](../../tests/test_assembly.py) · [Quote a terra](ground-metrics.md) |
| BC-010 | Sterzo e interferenze | **Assente** per l'analisi richiesta: distanze e minimi lungo il movimento. | [Criteri](bikecad-coverage.md#matrice-di-copertura) |
| BC-011 | Accessori e cavi | **Assente** come assieme configurabile e analizzabile. | [Criteri](bikecad-coverage.md#matrice-di-copertura) |
| BC-013 | Sgolature e dime | **Assente** per sgolature, dime e fixture: i calcoli dei tagli dei grezzi a spessore variabile sono solo un prerequisito e non calcolano la sgolatura. | [Test taglio](../../tests/test_core_contract.py) |
| BC-014 | Trasmissione e freni | **Parziale**: pedivelle, pedali, corone/cassetta e rapporti configurabili; freni, deragliatori, catena/cinghia reale e verifiche di distanza dal carro assenti. | [Contratto trasmissione](drivetrain-assembly.md) |
| BC-015 | Distinta, massa e baricentro | **Parziale rispetto a Pro**: inventario con fonti, quantità e varianti; masse, COM e reazioni statiche con dati mancanti e limiti espliciti. Nessun confronto numerico diretto Pro; nessun peso automatico da proxy. | [Contratto masse](mass-bom.md) · [Testimoni indipendenti](../../tests/test_mass_bounds.py) |
| BC-016 | Rider e fit | **Parziale**: sella, reggisella rigido/dropper e quote del riferimento; manichino, formule fit, vincoli altezza/XY e confronto diretto Pro assenti. | [Contratto sella](seating-assembly.md) |
| BC-017, 018 | Quote, tavole e viste | **Parziale**: viste ed export disponibili per geometrie supportate; tavole complete, sezioni e confronto restano aperti. | [Test Studio](../../tests/test_studio.py) · [roadmap](bikecad-pro-roadmap.md) |
| BC-019 | Automazione MCP | **Parziale**: operazioni native e contratto versionato `core_execute` esposti; questa automazione non è una funzione di parità Pro e non copre ancora tutti i flussi previsti. | [Test MCP](../../tests/test_mcp.py) |
| BC-020 | Topologie speciali | **Assente** come famiglie dedicate verificate. | [Criteri](bikecad-coverage.md#matrice-di-copertura) |
| BC-021 | Presentazione, template e archivio | **Parziale**: esistono elementi di presentazione; template e archivio con i flussi Pro restano aperti. | [Audit](bikecad-pro-audit.md#operazioni-da-rendere-esplicite-nella-roadmap) |
| BC-022 | Regole, analisi e CNC | **Assente** come moduli dedicati verificati. | [Criteri](bikecad-coverage.md#matrice-di-copertura) |

## Avanzamento tecnico e prossime prove

Il porting Rust e l'integrazione WASM/Worker sono avanzamenti tecnici: **aggiungono zero nuove capacità funzionali BikeCAD per il solo fatto del porting**. Conservare le capacità esistenti e dimostrare la coerenza dei percorsi è una prova separata dalla parità con BikeCAD. CORE-03 ha superato il confronto nel browser su 26 casi relativi a 11 operazioni di dominio, confrontando Python, Rust nativo e WASM; 14 anteprime WASM sono state confrontate con Python. Sono passati anche la prova UX e quattro scenari di recupero del Worker, con progetto vuoto e assieme gravel con manubrio drop; nei percorsi osservati non ci sono state chiamate ai vecchi endpoint di calcolo. Queste prove riguardano la migrazione BikeCraft, non un confronto aggiuntivo con BikeCAD. [Procedura di confronto](../../scripts/wasm_parity.cjs) · [Recupero Worker](../../scripts/studio_worker_recovery.cjs).

La misurazione in Chrome 156 ha registrato avvio di circa 25,8 ms, p95 a caldo di circa 0,30 ms per solve e 0,40 ms per preview, memoria lineare di 1.441.792 byte e risposte decodificate di 9.273 byte per il binding JS e 802.993 byte per WASM. Il contesto browser era nuovo; avvio include import, inizializzazione WASM e costruzione del motore, mentre i tempi a caldo usano 10 riscaldamenti e 100 chiamate ciascuno, inclusi serializzazione e parsing JSON. Non includono layout, rendering o memoria totale del processo e non dimostrano un'accelerazione rispetto ad altri motori. Il report generato è `build/wasm/parity-report.json`; i valori dipendono dall'ambiente della prova.

Priorità di prodotto: completare e verificare l'assieme generico e i suoi export; aggiungere misure e interferenze con pose dichiarate; poi sgolature, dime e tavole riproducibili. In parallelo ampliare il confronto con export BikeCAD reali, configurazioni e convenzioni diverse, e verificare separatamente i flussi della versione aggiornata. Le [prove di uscita della roadmap](bikecad-pro-roadmap.md#tappe-e-prove-di-uscita) definiscono la chiusura delle tappe.

## Incremento CORE-04 e GUI

**Delta funzionale BikeCAD: zero nuove funzioni equivalenti dichiarate.** Il passaggio di CLI, MCP e generazione CAD al core nativo conserva le famiglie implementate. Aumentano le verifiche dell’export e la tracciabilità: manifest con documento, binario, catalogo e artefatti; STEP riaperto con controllo di unità, corpi chiusi, volumi e ingombri. Queste verifiche non provano la coincidenza con lo STEP di BikeCAD, né la producibilità dei componenti. I datum astratti sono controllati attraverso gli ingombri globali, non esportati come entità STEP. BC-005 resta **parziale**.

Le icone affiancano le etichette di azioni, viste e gruppi; non introducono nuove viste o capacità di disegno. Sono stati verificati tastiera, mobile e recupero degli errori. Il test a 720 × 500 CSS px è un proxy di reflow: zoom reale al 200% e screen reader restano non verificati. Il nuovo strumento MCP restituisce il contratto nativo completo senza cambiare le risposte degli strumenti esistenti; è un avanzamento BikeCraft, non una prova di equivalenza a BikeCAD.

Prove locali dell’incremento: **332 test Python**, incluse integrazioni Rust, MCP reale, SolidCraft e HTTP editor–download; **21 test Rust**; **26 casi WASM** confrontati con Python e nativo e **14 anteprime** confrontate con il riferimento Python. Prove GUI e quattro scenari Worker passati. Nessun nuovo caso diretto BikeCAD eseguito. [Adapter e limiti](core-native-adapters.md) · [Protocollo nativo](../../tests/test_native_runtime.py) · [Canali](../../tests/test_native_channels.py) · [STEP](../../tests/test_solidcraft_native.py) · [UX-SOP](studio-ux.md).

## Incremento R2 · Sella e reggisella

**Nuova capacità BikeCraft, equivalenza BikeCAD non verificata.** BC-016 passa da assente a parziale per la sola geometria sella/reggisella. Sono disponibili regolazioni parametriche, corsa/compressione dropper, asse sul tratto superiore del piantone e quote derivate del riferimento sella. La sella usa una scocca generica sagomata e rail schematici, condivisi fra SVG e CAD; superfici reali e accoppiamenti del morsetto non sono modellati. Il controllo sulla profondità fornita confronta due lunghezze, non esegue una collisione interna del telaio.

La documentazione BikeCAD definisce l’altezza come distanza diretta BB–riferimento sella, permette di scegliere quel riferimento e di mantenere l’altezza durante le regolazioni. BikeCraft usa la stessa convenzione di distanza ma fissa il riferimento al centro superiore del proprio ingombro e ricava l’altezza dall’esposizione del reggisella. Non implementa ancora altezza pilotante, posizione XY vincolata o compensazione automatica. Fonti ufficiali consultate il 6 novembre 2026; nessuna nuova prova nell’app Pro. [Altezza sella](https://www.bikecad.ca/saddle_height) · [Riferimento sella](https://www.bikecad.ca/saddle_reference_point) · [Posizionamento](https://www.bikecad.ca/saddle_position).

L’incremento ha superato **357 test Python**, **21 test Rust**, **32 casi WASM e 20 anteprime**, oltre alle prove browser desktop/mobile, recupero e uso offline. I test includono export e riapertura STEP con sella inclinata e dropper completamente compresso. Le prove interne e i relativi limiti sono riportati nel [contratto dell’incremento](seating-assembly.md). Il caso CSV 20.1 rimane l’unico confronto numerico diretto conservato con BikeCAD; la 24.5 rimane documentale.

### Revisione della forma della sella

La revisione 0.2 del generatore sostituisce l’ellissoide con una scocca a coda larga e naso rastremato e aggiunge rail schematici. Migliora la rappresentazione generica mantenendo i parametri e il riferimento delle quote. **Nessuna nuova equivalenza BikeCAD dichiarata**; BC-016 resta parziale. Le quote dei rail sono assunzioni del modello, non standard verificati.

## Incremento · Quote a terra, cronologia e job CAD

Sono nuove capacità BikeCraft: trail firmato, standover, angolo sterzo effettivo e centri anteriore/posteriore nel riferimento a terra, anche con raggi differenti; controllo nominale del diametro asse forcella quando dichiarato. Lo standover è l’apice della sezione circolare normale all’asse dell’orizzontale a metà lunghezza. La definizione è esplicita: non certifica la coincidenza con ogni convenzione o variante BikeCAD. Le quote nominali e misurate restano distinte; modificare la misura invalida la precedente provenienza. [Convenzioni e testimoni indipendenti](ground-metrics.md).

Lo Studio aggiunge 50 passi annullabili, separati dalla cronologia nativa dei campi di testo, e job 3D persistenti che consentono di continuare a modificare il progetto. Gli artefatti restano legati alla revisione inviata; dopo una ricarica si recupera lo stato del job, non una bozza del documento. Le prove browser simulano il trasporto dei job per coprire gli stati in modo ripetibile; i test di integrazione separati verificano il backend reale con due build concorrenti, riapertura nativa/STEP, cancellazione e integrità. [Contratto dei job e limiti](build-jobs.md).

Prove locali: suite completa di **372 test Python** passata, più **2 percorsi HTTP–CAD–download** (sincrono e persistente, il secondo aggiunto dopo la suite); **21 test Rust**, **36 casi WASM e 26 anteprime**, smoke desktop/mobile/reflow e quattro scenari di recupero Worker passati. Il primo giro aveva individuato l’importazione del checkout errato nel worker: corretta e verificata senza `PYTHONPATH` esterno.

**Nessuna nuova equivalenza numerica BikeCAD dimostrata.** Il confronto CSV 20.1 resta l’unico caso diretto conservato. BC-005 e BC-018 restano parziali: aggiornamenti CAD in situ, vista 3D navigabile e altri criteri delle issue non sono consegnati da questo incremento.

## Incremento R2 · Trasmissione e rapporti

BC-014 passa da **assente a parziale**: assieme generico da una a tre corone e da uno a quattordici pignoni, pedivelle/pedali, Q-factor, fase e linee catena modificabili. Studio, CLI, MCP, viste laterale/pianta e CAD usano le medesime primitive. La marcia selezionata e la matrice completa restituiscono rapporto, sviluppo, gear inches, gain ratio e velocità alla cadenza impostata. La ruota posteriore determina la circonferenza; l’asse risolto determina la posa della cassetta.

La guida BikeCAD documenta linee catena selezionate e medie e le formule dei rapporti. Queste operazioni BikeCraft seguono convenzioni esplicite, ma **non hanno un nuovo confronto numerico diretto con Pro**. Il modello di lunghezza opzionale è solo un anello geometrico continuo su due circonferenze coplanari: non dimensiona catene reali, non include pulegge, tensionamento o maglie e non dimensiona cinghie. Gli anelli 3D seguono il raggio primitivo e non comprendono i denti: non dimostrano una distanza corona–yoke utilizzabile per costruire. [Linee catena](https://www.bikecad.ca/chainline) · [Rapporti](https://www.bikecad.ca/gearing_data) · [Catena/cinghia](https://www.bikecad.ca/chain_or_belt_drive), consultati il 6 novembre 2026.

Prove: **386 test Python** dell’intera suite passati con integrazioni native/CAD, più **2 nuovi test CLI/MCP** eseguiti separatamente dopo l’avvio della suite; **21 test Rust**, **43 casi WASM e 35 anteprime** passati. Le prove includono 3×14 combinazioni, monorapporto coplanare, valori numerici indipendenti, input invalidi, telaio bloccato e riapertura JSON. Il percorso HTTP persistente e sincrono esporta l’assieme con sella inclinata, dropper compresso e pedivelle a 37°; SolidCraft riapre nativo/STEP e verifica volumi e ingombri. Lo smoke browser copre modifica/rimozione delle righe con selezione aggiornata, scelta della marcia, cadenza, annullamento, errore per sovrapposizione, recupero e mobile/reflow. I quattro scenari Worker passano. Zoom browser reale al 200% e screen reader restano non verificati.

L’issue #14 **resta aperta**: mancano distanze corona–yoke/pedivella–fodero, freni e relativi standard documentati, catena/cinghia con metodo di dimensionamento completo, deragliatori e dipendenza da uno slider realmente modellato. [Contratto e prove](drivetrain-assembly.md). Il confronto CSV 20.1 rimane l’unico confronto numerico diretto BikeCAD conservato.

## Incremento · Distinta, masse e revisione della sella

BC-015 passa da assente a **parziale rispetto a Pro**. L’inventario esplicito conserva quantità, varianti e fonti, distingue massa misurata/dichiarata/calcolata e mantiene sconosciuti i dati mancanti. Il calcolo da materiale richiede volume fisico qualificato e fonti; i volumi dei proxy non vengono sommati. I record diventano obsoleti quando cambiano parametri o generatori pertinenti e si riconfermano per riga. Un componente senza volume modellato, come distanziali con stack zero, non impone una massa fittizia; il record precedente rimane orfano e viene escluso.

Sono disponibili baricentri di bici, ciclista, carico e insieme, intervalli conservativi e reazioni statiche sugli assi. Le prove indipendenti usano somme di momenti e campioni di massa/posizione, anche con raggi ruota differenti, limite inferiore della massa nullo e centro fuori dall’appoggio. La qualità del dato resta esplicita: un valore nominale noto può avere intervalli sconosciuti; una posizione assunta non diventa misurata. **Geometria del telaio, raggi delle ruote e appoggi sono fissi:** la propagazione delle loro tolleranze resta aperta in #15. Non sono analisi dinamiche o strutturali.

Studio segue la UX-SOP con un gruppo richiudibile, selezione della riga e dialogo progressivo; gli errori conservano la bozza. CSV/JSON sono legati alla revisione, inclusi gli artefatti CAD verificati dal manifest. La prova browser copre dati misurati/dichiarati/calcolati, rifiuto proxy, invalidazione/riconferma, carichi e quantità, annullamento, riapertura e layout desktop/mobile. Un bug reale di serializzazione JSON fra numeri interi e decimali è stato riprodotto nel browser e corretto: una riapertura senza modifiche non invalida più i record.

Il generatore sella **0.3.0** ha una coda rialzata, una punta arrotondata e rail con tratto di serraggio orizzontale e raccordi curvi segmentati. Le viste interpolano le sezioni condivise senza superare i rettangoli dei segmenti; il CAD usa le stesse sezioni di studio. Lo spessore iniziale è 24 mm per nuove selle; i valori espliciti salvati restano conservati. Rimangono assenti geometria vendor, superfici di serraggio e verifica fit: BC-016 resta parziale.

Prove finali locali: **413 test Python** con integrazioni native/CAD/HTTP/MCP, **22 test Rust**, formattazione e lint; **52 casi WASM e 47 anteprime** confrontati con nativo/riferimento. Smoke Studio desktop/390 px/reflow e recupero Worker passati; il caso zero distanziali è stato verificato anche nel browser con ripristino tramite annulla. La suite include il profilo finale della sella, inclinazione/compressione, riapertura nativa/STEP, integrità JSON/CSV e report della stessa revisione. Zoom reale al 200% e screen reader restano non verificati.

**Nessuna nuova equivalenza numerica BikeCAD dimostrata.** I calcoli e il confronto fra Rust nativo, Python e WASM verificano BikeCraft. L’unico confronto diretto conservato resta il CSV 20.1; la 24.5 rimane documentale. Il flusso COM BikeCAD con posizioni sperimentali e istanze del ciclista non viene dichiarato riprodotto integralmente. [Contratto masse](mass-bom.md) · [Test indipendenti](../../tests/test_mass_bounds.py) · [Contratto sella](seating-assembly.md).

## Aggiornamento a ogni PR

Per ogni cambiamento funzionale o di migrazione, indicare nella PR gli ID e le operazioni interessate, stato prima/dopo, versione e fonte BikeCAD, interfaccia e classe di bici, prova ripetibile e risultato, limiti e gap rimasti. Aggiornare questo rapporto e la matrice quando cambia lo stato; se la PR non cambia la parità, dichiarare esplicitamente **nessun delta funzionale** e riportare comunque la verifica tecnica pertinente. Non promuovere una famiglia intera sulla base di una singola fixture. Registrare come non verificato ciò che non è stato eseguito; una prova fallita o mancante non è una prova di equivalenza.
