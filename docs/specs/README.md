# Piano di copertura BikeCraft

La [roadmap di copertura di BikeCAD Pro](bikecad-pro-roadmap.md) ordina le consegne di prodotto e le relative prove. Questa pagina descrive in dettaglio il primo incremento della libreria 3D, dalle ruote parametriche agli altri componenti e ai relativi attacchi. L’Albarda è la fixture del primo incremento. Le sezioni di pianificazione sotto registrano il piano iniziale; lo stato consegnato e verificato è nel [parity report](bikecad-parity-report.md).

| Specifica | Decisione che prepara |
| --- | --- |
| [Copertura BikeCAD](bikecad-coverage.md) | Capacità da riprodurre, stato di BikeCraft, priorità e prove di accettazione. |
| [Componenti parametrici](parametric-components.md) | Famiglie generabili, preset, parametri, attacchi e prima implementazione. |
| [Libreria e catalogo componenti](component-library.md) | Preset riutilizzabili, provenienza, qualità e limiti della verifica asset. |
| [Scheda di avanzamento](progress-scorecard.md) | Issue, capacità per canale e confronti Pro con denominatori espliciti. |
| [Componenti da fonti vendor](vendor-components.md) | Quali quote si possono ricavare da ogni fonte e quali modelli sono realisticamente fattibili. |
| [bikecraft-core Rust e WebAssembly](bikecraft-core.md) | Core nativo, parità Python/Rust, confini e integrazioni successive. |
| [Adapter nativi CLI, MCP e CAD](core-native-adapters.md) | Preparazione, verifica STEP e limiti del modello di studio. |
| [Studio WASM e Worker](core-wasm-studio.md) | Compilazione locale, parità browser, misure e limiti di distribuzione. |
| [Core Rust nativo](core-rust-native.md) | Operazioni implementate, compilazione WASM, comandi di verifica, misure e limiti del confine. |
| [Trasmissione generica](drivetrain-assembly.md) | Corone/cassetta, pedivelle, rapporti, primitive e limiti verificati. |
| [Scheda di qualifica CNC](cnc-qualification.md) | Prove esistenti sulla simulazione CNC, ambiente richiesto, limiti e checklist dei casi non provati; nessun output produttivo. |
| [Norme per sterzo e toe clearance](standards-scope.md) | Edizioni, ambito per tipo di bicicletta, cosa manca e quale accesso serve; nessuna soglia né conformità. |
| [UX dello Studio](studio-ux.md) | Viste, operazioni di ispezione e comportamento durante la modifica del progetto. |
| [Geometria cargo longtail](cargo-longtail.md) | Piano posteriore dichiarato, ruote miste 559/406, interasse e distanza ruota-piano; distingue la longtail dal long john e non aggiunge membri strutturali. |
| [Accettazione delle topologie speciali](special-topology-connectivity.md) | Matrice per topologia con fixture, prove, canali, copertura costruttiva e gap; distingue grafo standalone da `nominal_graph` nativo e criteri #20 espliciti da idee future. |
| [Grafo nominale generale](general-graph.md) | Documento additivo di membri, giunzioni e datum senza ruoli telaio fissi; validazione, CLI/MCP e limiti nominali. |
| [Backend STEP diretto con OCP](step-ocp.md) | Export STEP facoltativo senza FreeCAD né SolidCraft, usato da Genera 3D e dagli studi in Studio: tubi di rivoluzione, curvi e ovali, scatola MC, piastre e cassone, con verifica indipendente e rifiuto esplicito delle geometrie non rappresentabili. |

## Base da cui partire

BikeCraft sa già risolvere la geometria del telaio, rappresentare la gomma in 2D, ritagliare i tubi dal catalogo e compilare il telaio in una sessione SolidCraft isolata. `component_place` restituisce la trasformazione tra due datum; l’applicazione della trasformazione ai componenti di un assieme è il collegamento da costruire. Il catalogo attuale distingue dati pubblicati e disponibilità di geometria. [Studio](../../src/bikecraft/studio.py) · [Build](../../src/bikecraft/solidcraft.py) · [Datum](../INTERFACES.md) · [Catalogo](../CATALOGO.md)

BikeCAD documenta quote di progetto alternative, componenti personalizzabili salvabili in libreria, viste ausiliarie ed export di uno script FreeCAD. BikeCraft adotta le capacità che sostengono un flusso di lavoro verificabile, con modello dati e interfaccia propri. [Guida BikeCAD](https://www.bikecad.ca/user_guide) · [Quote imposte e derivate](https://www.bikecad.ca/driving_vs_driven) · [Libreria](https://www.bikecad.ca/standard_parts_library) · [Export FreeCAD](https://www.bikecad.ca/freecad_export)

## Un modello per libreria, viste e assieme

1. **Famiglia.** Un generatore indipendente dal produttore definisce parametri tipizzati in millimetri e gradi, vincoli e datum. Restituisce geometria locale, ingombri e riferimenti per le viste. La generazione è deterministica e funziona con parametri inseriti a mano.
2. **Preset.** Un preset riutilizza una famiglia e propone valori. Quelli generici sono esempi dichiarati. Quelli vendor identificano modello, variante e fonte per quota; le dimensioni di cui manca evidenza restano aperte. Un file CAD del produttore eventualmente autorizzato è un asset distinto, con revisione e condizioni d’uso.
3. **Istanza.** L’assieme conserva valori risolti, override, provenienza, revisione del generatore e ID stabili per istanze e attacchi. Un progetto salvato si riapre con gli stessi valori anche se la libreria si aggiorna. Un preset può alimentare più istanze con quote diverse.
4. **Posa.** Usa i datum esistenti e trasformazioni rigide, con X avanti, Y a sinistra e Z verso l’alto. Una posa riuscita dimostra l’allineamento dei riferimenti. La compatibilità richiede regole e dati separati, per esempio diametro, larghezza di battuta, sede e variante.
5. **Rappresentazione.** SVG, eventuale mesh interattiva e solidi derivano dagli stessi parametri risolti e dalla stessa posa. La mesh serve alla vista; la build isolata SolidCraft produce i solidi e gli artefatti di scambio. La vista indica quando sta mostrando un ingombro e quando sta mostrando un solido verificato.

Il contratto dell’assieme avrà una versione propria e conterrà o farà riferimento a una specifica telaio v1. Gli input v1 di CLI, Studio e MCP restano validi. I nomi definitivi di endpoint e classi si decidono nella prima PR. Il server Python e il backend SolidCraft restano integrati; Studio usa il Worker WASM per i calcoli locali dopo il bootstrap. La direzione approvata è [bikecraft-core in Rust, nativo e WebAssembly](bikecraft-core.md), con migrazione progressiva verificata; SolidCraft resta il backend CAD e Proa è escluso dal piano.

**Regola sulle quote condivise.** Quando si aggiungono le ruote a un telaio v1, si possono inizializzare da BSD e altezza nominale del documento. In un assieme con ruote assegnate, le istanze governano quei valori nella geometria effettiva e il risolutore del telaio continua a governare le posizioni degli assi. Lo Studio mostra quale dato è modificabile e quale è derivato. Una larghezza sconosciuta non diventa una misura utile per un controllo laterale. Il datum posteriore è già esposto; quello anteriore va esposto dal punto già risolto, con base e assi espliciti.

## Sequenza di implementazione

| Passo | Consegna | Criterio di uscita | Backlog esistente |
| --- | --- | --- | --- |
| 1A | **Ruote anteriori e posteriori generiche** con mozzo, cerchio e profilo gomma semplice. Contratto minimo di assieme, una fixture Albarda e un comando di build. | Modifica, salva, riapri e rigenera la fixture. Gli stessi assi, BSD e raggi risultano nella vista e nei corpi esportati. Le battute delle ruote provengono da parametri espliciti. | BC-002, BC-005, BC-009 |
| 1B | **Forcella rigida, headset, stem e manubrio generici.** I relativi datum collegano ruota anteriore e telaio. | Una modifica a lunghezza o angolo dello stem sposta l’attacco del manubrio nel disegno e in 3D. Un diametro fuori contratto dà un esito leggibile. | BC-007 |
| 2 | **Reggisella e sella, assi e forcellini di riferimento, pedivelle, corona, rotori e pinze generici.** Viste per carro, trasmissione e freni, con le prime verifiche statiche. | Si possono ispezionare inserimento del reggisella, chainline e piani dei rotori. Le verifiche distinguono distanza misurabile, dati mancanti e interferenza. | BC-008, BC-010, BC-014, BC-016, BC-018 |
| 3 | **Preset vendor per le famiglie già coperte.** Aggiornamento esplicito, ricerca per interfaccia e fonti per quota. | Almeno una variante per il flusso Albarda ha una scheda riproducibile. Il prodotto e il generatore condividono lo stesso contratto di montaggio; le parti non documentate sono riconoscibili. | BC-006, BC-007, BC-014 |
| 4 | **Controlli e strumenti di progetto.** Aggiungere quote alternative, confronti, misure, distanza a sterzo ruotato, supporti, guaine e tavole. | Il passaggio tra quote di controllo conserva la geometria iniziale. I controlli distinguono progetto valido, interferenza e geometria insufficiente. Le esportazioni riportano la revisione da cui derivano. | BC-010, BC-011, BC-012, BC-013, BC-017 |

I passi 1A, 1B e 2 suddividono la tranche A della specifica di copertura in consegne utilizzabili. La ricerca vendor può procedere fin dall’inizio. I record entrano nella libreria quando il generatore e gli attacchi della famiglia possono usarli. L’UX cresce con ogni consegna: in 1A bastano selezione, visibilità e viste coordinate; le analisi con il movimento arrivano quando esistono vincoli e geometrie per calcolarle.

## Come misurare la copertura

L’unità di avanzamento è un’operazione con input, risultato e prova, come «configura un rotore generico e ispeziona il suo piano rispetto alla pinza». Per ciascuna si registrano separatamente supporto dei parametri, vista 2D, posa, corpo 3D, export e verifica. Un’operazione può risultare utile solo per ingombri o ispezione. Le voci documentate da BikeCAD e gli ID del backlog danno tracciabilità, senza sommare come equivalenti operazioni di complessità diversa.

Le fixture devono includere un progetto senza record vendor e un caso con variante documentata quando la famiglia lo consente. Verificano quote indipendenti dal CAD, errori su dati insufficienti, coerenza 2D/3D e regressione del telaio v1. I test di integrazione controllano solidi, riferimenti ed export sul backend disponibile. Il manifest lega artefatti, documento risolto e versioni usate; lo Studio distingue la revisione in modifica dall’ultima esportazione.

## Confini della prima PR

- Aggiungere due ruote generiche configurabili all’assieme, senza convertire tutto il catalogo esistente in una volta.
- Riutilizzare il risolutore e il compilatore attuali. Aggiungere solo i datum necessari alla posa delle ruote, le proiezioni e i solidi per il caso minimo.
- Agganciare anteprima e build allo stesso assieme; il trascinamento aggiorna l’anteprima, mentre l’export dei solidi resta un’azione esplicita.
- Consegnare insieme fixture, prova di apertura e rigenerazione, documentazione del flusso nello Studio e accesso alla stessa generazione da CLI e MCP.

Il [backlog esistente](../planning/BACKLOG.md) rimane il riferimento degli ID e delle dipendenze. La sequenza qui sopra ordina le consegne trasversali necessarie per rendere ogni famiglia utilizzabile.
