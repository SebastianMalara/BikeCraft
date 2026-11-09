# Roadmap BikeCraft per la copertura di BikeCAD Pro

L’obiettivo è progettare, verificare e documentare una bici nuova da un progetto vuoto o da un preset. Il riferimento include sia i flussi di progettazione della guida BikeCAD sia le capacità aggiuntive di BikeCAD Pro, dalle quote libere alle dime e al CNC. BikeCraft usa la propria interfaccia e il proprio modello dati. La matrice tecnica conserva le fonti per singola funzione. [BikeCAD Pro](https://www.bikecad.ca/bikecadpro) · [Guida BikeCAD](https://www.bikecad.ca/user_guide) · [Matrice tecnica](bikecad-coverage.md)

**Punto di partenza.** Il risolutore, l’import CSV, le viste 2D del telaio e la build SolidCraft/STEP danno una base parziale. La [PR #27](https://github.com/SebastianMalara/BikeCraft/pull/27), integrata insieme alle PR #28 e #29, estende questo percorso a due ruote generiche parametriche. È la prima famiglia utilizzabile dal documento alla geometria esportata. Le tappe qui sotto sono obiettivi di consegna, con prove che ne determinano la chiusura.

L’[audit di copertura](bikecad-pro-audit.md) confronta i menu e i pannelli di BikeCAD Pro 20.1 con la guida pubblica e le note fino alla 24.5. Le operazioni aggiunte dall’audit fanno parte dei criteri di uscita delle rispettive issue. La corrispondenza fra indice e issue dimostra la tracciabilità delle famiglie. La parità richiede le prove per operazione.

## Priorità corrente · chiusure verificabili

La priorità è completare e chiudere le issue con criteri di accettazione verificabili. Il [rapporto di copertura](bikecad-parity-report.md#copertura-funzionale-per-la-roadmap) distingue flussi BikeCraft disponibili, capacità parziali e lavoro pianificato. I confronti diretti con BikeCAD Pro rimangono un registro separato. MCP, coerenza Rust/WASM e UX-SOP accompagnano le nuove funzioni. La [localizzazione](../planning/BACKLOG.md#localizzazione-di-studio) parte dall’inglese.

BC-012 include il carro pilotato dalla distanza laterale minima al profilo curvo del piantone, la sella, l’asse pedale e le modalità di cockpit, compresa la posizione BB–mani. Studio mostra le variazioni delle quote calcolate. Le prove di parità per modalità seguono il loro registro. BC-014 include freni a disco con interassi nominali, freni a pattino con fissaggio centrale o due perni, dimensionamento discreto di catena e cinghia e pose dei deragliatori con percorso teorico della catena e attacchi anteriori di studio, oltre alle pose di scarpe e tacchette rispetto ai pedali. Restano interfacce complete, adattatori di catalogo, ponticelli e verifiche di installazione catena/cinghia, oltre alle altre capacità di componenti e analisi delle tappe 2–3. Seguono le tavole di officina della tappa 4, secondo le dipendenze. Ogni incremento dichiara il proprio perimetro e mantiene aperta l'issue quando restano criteri non soddisfatti; l'implementazione di un algoritmo non dimostra da sola equivalenza numerica con Pro.

BC-004 include [importazione offline BCAD](bcad-import.md) per quote telaio selezionate, con modalità, assunzioni e conferma prima di sostituire il progetto. Restano il modello completo, l’export BCAD e le prove Pro dirette.

BC-010 dispone della [sterzata rigida con analisi degli ingombri](steering-study.md) per scarpa, pneumatico, corona della forcella e tubo obliquo. Include lo [studio dell’inclinazione con luce a terra](lean-study.md) per pedivelle e pedali. Restano la forcella completa, mani, leve, oggetti montati e le combinazioni di sterzata e inclinazione.

BC-011 include [boss, gabbie e borracce](accessory-mounts.md) con posizione parametrica e controllo dell’allineamento. I [parafanghi](fenders.md) includono profilo, arco, aste di studio e controllo della luce dalla gomma. La [pompa da telaio](frame-pump.md) segue il tubo e verifica la corsa. Il [portapacchi posteriore](rear-rack.md) distingue gli attacchi su foderi e forcellini dalla piattaforma riferita alla ruota e verifica la luce da gomma e guscio del parafango. Le [guide cavo](cable-routing.md) includono punti sui canali, percorsi con archi tangenti e asole su una parete dei tubi tondi standard obliquo e orizzontale. Gli [ingombri di borsa e carico](cargo-envelopes.md) includono la sagoma del triangolo, il volume sulla piattaforma e i controlli di luce. Le borse laterali seguono il portapacchi e includono una verifica continua di studio rispetto alla scarpa. Restano portapacchi anteriori, supporti reali, carichi deformabili, aperture sugli altri tubi e interferenze dei cavi.

BC-021 include la [livrea del telaio](frame-appearance.md) con colori per parte e decal relative ai tubi, persistenti nel progetto ed esportabili nella vista laterale. P85 resta parziale. I [template riutilizzabili](project-templates.md) trasferiscono sei gruppi fra progetti, con convalida prima dell’applicazione. P86 resta parziale. Le [preferenze di Studio](studio-preferences.md) conservano impostazioni di lavoro e delle tavole. P87 resta parziale. L’[archivio locale](project-archive.md) conserva revisioni immutabili e permette di riaprirle e scaricarle. P88 resta parziale.

BC-022 include i [controlli geometrici UCI](uci-checks.md) per un profilo strada versionato, con rapporto dei limiti e origine delle misure. P89 resta parziale. P90 aggiunge la [simulazione CNC X/A](miter-cnc.md) di una singola estremità tonda. Restano il ciclo macchina completo e le verifiche su controller e attrezzaggio.

Per Studio, il backlog include la [revisione ergonomica e di usabilità (#68)](https://github.com/SebastianMalara/BikeCraft/issues/68) e la [revisione visiva della GUI (#69)](https://github.com/SebastianMalara/BikeCraft/issues/69), collegate alla scheda [#18](https://github.com/SebastianMalara/BikeCraft/issues/18). Entrambe seguono la UX-SOP e hanno criteri propri, separati dal conteggio di parità.

## Direzione architetturale: bikecraft-core

Decisione approvata il 6 novembre 2026, **core nativo e Worker WASM integrati con [PR #42](https://github.com/SebastianMalara/BikeCraft/pull/42); adapter CORE-04 integrati con [PR #43](https://github.com/SebastianMalara/BikeCraft/pull/43)**: nucleo `bikecraft-core` in Rust compilabile nativamente e in WebAssembly; Studio sopra il nucleo condiviso, con calcoli browser in Worker; SolidCraft resta il backend CAD attraverso un adapter nativo. Proa è escluso dal piano attuale. Il codice Python rimane operativo durante una migrazione per incrementi verificati.

L’[epic #33](https://github.com/SebastianMalara/BikeCraft/issues/33) e la [specifica architetturale](bikecraft-core.md) definiscono contratto e baseline ([#34](https://github.com/SebastianMalara/BikeCraft/issues/34)), core nativo ([#35](https://github.com/SebastianMalara/BikeCraft/issues/35)), WASM/Studio ([#36](https://github.com/SebastianMalara/BikeCraft/issues/36)), adapter CAD/CLI/MCP ([#37](https://github.com/SebastianMalara/BikeCraft/issues/37)) e adozione/distribuzione ([#38](https://github.com/SebastianMalara/BikeCraft/issues/38)). La preparazione del contratto accompagna la tappa 2; il Worker WASM è integrato con CORE-03 e gli [adapter nativi CORE-04](core-native-adapters.md) sono implementati. L’adozione predefinita richiede compatibilità dei documenti, prove Python/Rust/WASM, export CAD e UX-SOP.

Questo percorso è trasversale alle tappe funzionali: il porting non aggiunge da solo copertura BikeCAD. Ogni nuova funzione dichiara il proprio contratto di dominio e applica la [UX-SOP](studio-ux.md#sop-obbligatoria-per-ogni-modifica-di-studio); la scelta del motore non richiede una riscrittura della UI. Le prove di prestazione separano preview e CAD e non presumono guadagni dal solo uso di Rust.

## Tappe e prove di uscita

| Tappa | Copertura da consegnare | Prova di uscita | Issue principali |
| --- | --- | --- | --- |
| **1 · Progettare una bici nello Studio** | Nuovo progetto da zero o preset strada, gravel e MTB rigida. Quote pilotanti e derivate, modalità geometriche alternative, blocco delle quote, viste laterale e in pianta, misure associate al modello. Apertura e salvataggio locale, import CSV con mapping e provenienza. | Creare da zero un telaio, crearne un secondo da preset, modificare BB e geometria anteriore, cambiare modalità mantenendo le quote equivalenti e riaprire entrambi i file. Ripetere il confronto geometrico con almeno un CSV esportato da BikeCAD Pro. | [#18 Studio](https://github.com/SebastianMalara/BikeCraft/issues/18), [#12 geometria](https://github.com/SebastianMalara/BikeCraft/issues/12), [#4 import](https://github.com/SebastianMalara/BikeCraft/issues/4) |
| **2 · Assemblare in 2D e 3D** | Tubi sagomati e butting, forcellini e yoke configurabili. Generatori 3D per ruote, forcella, headset, cockpit, sella/reggisella, movimento, pedivelle, corone, trasmissione e freni. Librerie di preset generici, personali e vendor. Viste coordinate e navigazione 3D. Build ed export ripetibili. | Completare una bici offline con parti generiche, salvare una parte personalizzata e riusarla in un altro progetto. Sostituire una parte con una variante vendor documentata. Riaprire lo STEP e misurare gli stessi attacchi e ingombri delle viste. Ripetere su strada e gravel con attacchi diversi. | [#3 tubi](https://github.com/SebastianMalara/BikeCraft/issues/3), [#5 build](https://github.com/SebastianMalara/BikeCraft/issues/5), [#6 libreria](https://github.com/SebastianMalara/BikeCraft/issues/6), [#7 forcella/cockpit](https://github.com/SebastianMalara/BikeCraft/issues/7), [#8 carro](https://github.com/SebastianMalara/BikeCraft/issues/8), [#9 ruote](https://github.com/SebastianMalara/BikeCraft/issues/9), [#14 trasmissione/freni](https://github.com/SebastianMalara/BikeCraft/issues/14) |
| **3 · Verificare e confrontare** | Viste di foderi, corone e forcella, sezioni, distanze e collisioni. Sterzo, toe overlap, inclinazione e corona forcella. Accessori, cavi, portapacchi, portaborracce e borse. Contatti del rider, Fit Advisor con formule configurabili, rapporti e lunghezza catena o cinghia. Snapshot e sovrapposizione foto calibrata. | Trovare una collisione nota lungo lo sterzo, leggere il gioco minimo con la posa e la geometria usate, confrontare due revisioni e verificare il fit dopo un cambio di cockpit. Un componente privo di quote sufficienti produce un esito esplicito. | [#10 interferenze](https://github.com/SebastianMalara/BikeCraft/issues/10), [#11 accessori](https://github.com/SebastianMalara/BikeCraft/issues/11), [#16 fit](https://github.com/SebastianMalara/BikeCraft/issues/16). Estende #14, #17 e #18. |
| **4 · Consegnare il progetto all’officina** | Sgolature con profili tondi, ovali e conici, dime in scala 1:1, quote dima e distinta taglio. Distinta componenti, massa e baricentro bici/rider. Quote libere, note, tabelle e cartigli. Tavole PDF/SVG/raster, PDF multiprogetto e CSV batch. | Partire da una revisione salvata e ottenere un pacchetto con tavole quotate, lista tagli, dime e STEP. Verificare indipendentemente una sgolatura, il riferimento di scala stampato e la corrispondenza tra quote, distinta e revisione esportata. | [#13 officina](https://github.com/SebastianMalara/BikeCraft/issues/13), [#15 massa/distinta](https://github.com/SebastianMalara/BikeCraft/issues/15), [#17 tavole/export](https://github.com/SebastianMalara/BikeCraft/issues/17) |
| **5 · Chiudere i flussi avanzati di Pro** | Topologie speciali come mixte, step-through, cargo, tandem ed e-bike. Template riutilizzabili, palette e personalizzazione, archivio condiviso, animazioni e transizioni esportabili. Diagnosi dei tubi curvi, verifiche regolamentari versionate, stime di carico e G-code per le sgolature. | Una fixture per topologia e una prova per modulo. Riusare un template in un progetto nuovo e riprodurre il confronto animato. Per regole e carichi, registrare rispettivamente versione e condizioni al contorno. Per il CNC, verificare il percorso con un postprocessor e un profilo macchina dichiarati. | [#20 topologie](https://github.com/SebastianMalara/BikeCraft/issues/20), [#21 template/archivio](https://github.com/SebastianMalara/BikeCraft/issues/21), [#22 analisi/CNC](https://github.com/SebastianMalara/BikeCraft/issues/22). Estende #3 e #17. |

La validazione attraversa tutte le tappe. Studio, CLI e MCP usano le stesse operazioni di dominio e restituiscono le stesse quote e incompatibilità. La disponibilità da Studio si verifica separatamente da quella via MCP. Le fixture includono una bici da strada, una gravel e una MTB rigida. L’Albarda rimane una regressione per piantone piegato, carro e ruote larghe. [#19 automazione e verifiche](https://github.com/SebastianMalara/BikeCraft/issues/19)

## Come registrare la copertura

- Una riga per operazione documentata, con riferimento BikeCAD Pro, issue, classe di bici, stato e prova ripetibile. Gli stati sono **da fare**, **parziale**, **verificata** ed **equivalente verificato**. La [matrice tecnica](bikecad-coverage.md#matrice-di-copertura) è il punto di partenza. Prima di chiudere una tappa, separare le operazioni raggruppate che hanno prove o stati differenti.
- Una funzione interattiva è verificata quando i parametri si possono impostare, validare e riaprire con lo stesso risultato. Se l’operazione riguarda la geometria, verificare la coerenza fra viste, solidi ed export pertinenti. Per ogni parte indicare se rappresenta un ingombro, una geometria nominale o un modello verificato da misure.
- Un equivalente è verificato quando consente lo stesso lavoro e supera una prova specifica. Per il passaggio del modello a un CAD 3D, verificare SolidCraft e STEP riaprendo i solidi. La generazione dello script FreeCAD è una voce distinta. Analogamente, verificare le varianti CSV supportate su export reali e tenere separata la compatibilità con il formato progetto nativo di BikeCAD. [Export FreeCAD](https://www.bikecad.ca/freecad_export) · [Varianti CSV](https://www.bikecad.ca/csv_versions)
- Tenere distinta la copertura dei flussi dalla quantità di record vendor. Un attacco manubrio generico modificabile, montabile e riutilizzabile copre un’operazione di progetto. Un preset commerciale aggiunge una variante con quote documentate. [Specifica componenti](parametric-components.md) · [Fonti vendor](vendor-components.md)

## Verifica della prima tappa

Il flusso telaio della prima tappa include ora le prove seguenti. Le modalità geometriche e le quote calcolate sono tracciate in #12. Fit e interfaccia 3D proseguono nelle rispettive issue.

| Operazione | Implementazione e prova |
| --- | --- |
| Creare e riaprire | Preset personalizzato, strada, gravel e MTB rigida, nome e provenienza delle quote. JSON riapribile con modalità e blocchi persistenti. |
| Geometria anteriore | Reach/stack, orizzontale equivalente/stack, orizzontale equivalente/angolo e front center/lunghezza sterzo. Conversioni verificate sui riferimenti geometrici del modello. |
| Carro e BB | Lunghezza carro diretta/orizzontale o [gap laterale ruota–piantone](rear-wheel-gap.md), BB drop o altezza da terra. Il gap si combina con altezza BB o altezza minima asse pedale, con trasmissione montata per quest’ultima. Il calcolo delle quote a terra include assetto e raggi differenti; profili e rami non supportati sono espliciti. |
| Bloccare quote | Blocchi per quote numeriche e blocco telaio. Gli edit diretti e indiretti passano dalla stessa transazione, usata da Studio, CLI e MCP. Un edit fallito conserva il documento precedente. |
| Analizzare il modello | Viste laterale e in pianta, quote derivate nell’ispettore, trascinamento compatibile con modalità e blocchi. |
| Importare quote | Anteprima CSV con preset esplicito, campi importati, valori assunti e avvisi prima dell’accettazione. Supporto delle tabelle e dell’export verticale del singolo modello. |
| Confrontare BikeCAD | Fixture numerica esportata dalla copia 20.1 disponibile, con convenzione della corda sella e categorie esplicite. [Provenienza e limiti della verifica](../research/bikecad-csv-validation.md). |
| Scambiare il progetto | Stesse quote e vincoli dopo salvataggio, apertura e chiamata MCP. Export SVG e build SolidCraft/STEP sulla revisione validata. |

Il front center qui è la distanza orizzontale BB–asse anteriore nelle coordinate del telaio, con stack mantenuto nel modo front center/lunghezza sterzo. Le modalità guidate dai contatti sella, manubrio e mani richiedono le famiglie di componenti e il fit delle tappe 2 e 3. Il confronto CSV copre il layout italiano esportato dalla 20.1 e le quote selezionate, con la precisione del file. La 24.5 rimane un riferimento documentale per l’estensione della copertura.

## Avanzamento della seconda tappa

Primo incremento BC-007: assieme opzionale con forcella rigida, serie sterzo, distanziali, attacco e manubrio flat generici. Lo Studio aggiunge e modifica le parti; CLI e MCP applicano lo stesso modello. Riferimenti e ingombri condivisi alimentano SVG laterale, SolidCraft e STEP. I test verificano convenzioni angolari, ingombri, compatibilità nominale dei morsetti e battuta, conservazione del telaio bloccato, JSON, API e protocollo MCP. La build di integrazione riapre lo STEP e confronta i 12 solidi anteriori con i riferimenti calcolati entro 0,1 mm. La prova Chrome comprende modifica, recupero da valori incompatibili, salvataggio/riapertura e layout a 390 px.

Le parti anteriori sono ingombri cilindrici pieni. Restano aperti modelli drop, tapered e sospesi, standard completi headset/assi/freni, preset vendor, librerie riutilizzabili e navigazione 3D. BC-007 e la seconda tappa restano aperte fino alle rispettive prove di uscita.


### R1B · Varianti manubrio e pianta cockpit

Le PR #30 e #31 sono integrate in main: avantreno generico e ispettore per compiti con UX-SOP. Il successivo incremento aggiunge flat/drop con quote indipendenti persistenti e una pianta XY del cockpit. Larghezza superiore, reach, profondità, flare e coda del drop governano le stesse primitive nelle viste e nell’export. La forma resta un ingombro segmentato; profili vendor, comandi, dettagli costruttivi e verifica del fit meccanico restano aperti nella #7.

Applicazione SOP: punto di ingresso nel gruppo Forcella e cockpit, sottogruppo Manubrio; Flat resta il default dei file esistenti. Solo i campi della variante attiva sono visibili. La pianta è disabilitata senza avantreno; aprire un telaio semplice mentre è attiva riporta alla laterale. Le prove comprendono cambio variante, quote conservate, errori e recupero, JSON, tastiera, layout mobile e precisione CAD/STEP.

### R2 · Sella e reggisella generici

L’assieme opzionale aggiunge reggisella rigido o telescopico e ingombro parametrico della sella. Si regolano esposizione, inserimento, setback, corsa/compressione, scorrimento e inclinazione della sella. L’asse segue la tangente superiore del piantone piegato. La profondità libera misurata è opzionale: senza dato il controllo resta sconosciuto. I riferimenti risolti alimentano Studio, CLI/MCP e CAD; il riferimento sella è il centro della superficie superiore del modello di studio.

Questo incremento copre una parte di BC-006 e BC-016. Le quote pilotanti di altezza e posizione XY sono descritte nel [contratto sella](seating-assembly.md). P65 aggiunge il [fit assistito](fit-advisor.md) con formule affini, applicazione esplicita delle quote e trasferimento delle misure al manichino. P64 aggiunge lo [studio sagittale di postura e pedalata](rider-study.md) con sella, presa e pedali del progetto, riproduzione di un giro e pose scaricabili. Restano geometria dettagliata dei rail e morsetti, modelli vendor, anatomia completa, ulteriori formule e quote. Non conclude la seconda tappa. Il prossimo assieme R2 è movimento/pedivelle/pedali e corone, prima di cassetta e freni.

### Consolidamento · Ruote, quote a terra e lavoro annullabile

La consegna aggiunge trail, standover e quote rispetto al terreno con testimoni indipendenti e raggi diversi, più accoppiamento nominale mozzo/forcella con diametro sconosciuto esplicito. Lo Studio espone i dettagli su richiesta e offre annulla/ripristina. I job CAD persistenti isolano le generazioni, permettono annullamento e ripetizione e mantengono gli artefatti associati alla revisione inviata. Il [rapporto di parità](bikecad-parity-report.md) distingue queste capacità dalle equivalenze numeriche Pro ancora da dimostrare.

Alla consegna di questo incremento (#46), BC-005 rimaneva aperta per aggiornamenti e identità delle feature CAD in situ: il consolidamento successivo sotto completa quel flusso. BC-018 rimane aperta per viste 3D, sezioni e altri flussi. La trasmissione è descritta nell’incremento seguente; freni e ulteriori standard della seconda tappa restano da completare.


### R2 · Trasmissione generica e rapporti

L’incremento monta pedivelle, pedali, una–tre corone e una–quattordici ruote dentate della cassetta come primitive generiche condivise da SVG e CAD. Le quote delle singole corone/pignoni e la marcia selezionata sono persistenti; linee catena e tabella dei rapporti si aggiornano con cadenza, pedivelle e ruota posteriore. Lo Studio raccoglie configurazione delle liste, dettagli costruttivi e tabella in sezioni richiudibili; i test coprono annulla/ripristina, errori, JSON, tastiera e mobile.

[Contratto](drivetrain-assembly.md) e [parity report](bikecad-parity-report.md) conservano formule, prove e limiti. BC-014 rimane aperta per freni, deragliatori, catena/cinghia reale e clearance; il completamento dipende anche da carro/forcellini BC-008. La famiglia cresce in copertura utile senza confondere le primitive al raggio primitivo con dentature o accoppiamenti verificati.


### Distinta e masse · avanzamento della quarta tappa

L’inventario distingue gruppi modellati e componenti/carichi inseriti esplicitamente. Ogni massa conserva fonte e base misurata, dichiarata o calcolata da volume fisico qualificato; quantità, variante, posizione e incertezza sono persistenti. Le variazioni del componente o del generatore invalidano i record precedenti finché aggiornati o riconfermati. Report JSON/CSV e analisi di baricentro/reazioni statiche sono legati alla revisione.

Questo rende utilizzabile un primo flusso di distinta, senza sommare i volumi sovrapposti dei proxy. I limiti di massa e posizione si propagano, mentre geometria degli appoggi e raggi delle ruote restano fissi. Il [contratto](mass-bom.md) e il [parity report](bikecad-parity-report.md) separano queste prove da un’equivalenza BikeCAD non ancora misurata. Tavole complete, quote per dima e pacchetto officina restano aperti.


### Sgolature · avanzamento della quarta tappa

Studio, CLI e MCP restituiscono i contorni di quattro giunzioni, con sorgenti tonde o ellittiche diritte a sezione costante, orientamento, spessore variabile e dime SVG, PDF e DXF in millimetri. L’uscita sul bordo dello sterzo è visibile. Per il capo inferiore dell’obliquo si può calcolare anche il profilo composto sul movimento e sul piantone. I tagli opzionali conservano corpi separati e sono verificati nel nativo e nello STEP riaperti. La vista Officina esporta coordinate di attrezzaggio generico e distinta con grezzo, rifili e misure dei tagli disponibili. Restano la stampa fisica, le fixture commerciali e il perimetro completo di giunzioni e sezioni. [Sgolature](miter-templates.md) · [Quote d’officina](workshop-report.md)

### Consolidamento BC-005 · Revisioni CAD e identità native

Un job verificato può essere usato come sorgente di una nuova revisione, in una copia isolata. La mappa nativa lega parti e sketch alle feature effettive, verificandoli dopo salvataggio/riapertura; il rapporto distingue conservazione, aggiunta, rimozione e sostituzione. Modifiche dimensionali e cambi di struttura coprono tutte le famiglie attualmente generate, con sorgente immutabile, cancellazione/retry e due aggiornamenti concorrenti. [Contratto e prove](cad-revision-updates.md).

Lo Studio offre «Aggiorna 3D» e l’alternativa esplicita da zero, mantiene accessibili i risultati precedenti e rifiuta una sorgente incompatibile. Questo completa il flusso di backend previsto da BC-005; non conclude l’intera tappa dell’assieme, che richiede ancora standard e componenti delle altre issue. La distribuzione degli eseguibili resta in CORE-05 e il confronto numerico con l’export BikeCAD non è dimostrato.


### BC-003 · Profili, stazioni materiali e curve

Orizzontale, obliquo e piantone accettano profili tondi, ovali, rettangolari anche arrotondati e a goccia generica. Le stazioni del grezzo definiscono dimensioni e spessori interpolati, conservati sul taglio anche invertito e misurati lungo gli archi. Fino a tre raccordi circolari e orientamento della sezione sono condivisi fra core nativo, browser, viste e CAD. L’editor si apre da «Tubi e costruzione», raccoglie grezzo e curve nei dettagli e consente di ispezionare le sezioni senza lasciare il progetto.

Il CAD seleziona la regione cava, conserva le transizioni materiali, colloca il tubo con un movimento rigido e verifica volume, ingombro e una sola shell anche nelle riaperture. Le revisioni distinguono modifiche compatibili da sostituzioni della catena di feature. Le prove includono un piantone con due pieghe e profili arrotondati/aero ruotati e piegati. [Contratto e limiti](advanced-tubing.md) · [Regressioni CAD](../../tests/test_tubing_cad.py).

Il carro parametrico include [ponticelli cavi diritti e curvi](rear-triangle.md#ponticelli-dei-foderi). Il piantone tondo può avere due [manicotti cavi indipendenti](advanced-tubing.md#manicotto-del-piantone). L’issue #3 resta aperta per altre forme di manicotto, offset dedicati, estensione dei profili agli altri membri, lavorazioni e verifica continua delle auto-intersezioni. Il confronto diretto con BikeCAD resta aperto.

### BC-006 · Libreria riutilizzabile e provenienza

Dieci famiglie generiche, undici destinazioni e undici preset supportano estrazione, revisione e applicazione esplicita. La copia nel progetto conserva parametri ed evidenze, distinguendoli dalla posa di installazione. Studio, CLI e MCP condividono il core; sono disponibili livelli di qualità del catalogo, verifica limitata di STEP dichiarati e manifest dell’export SQLite. [Contratto e limiti](component-library.md).

La #6 resta aperta: mancano altre famiglie, asset vendor autorizzati effettivamente montabili e preset commerciali verificati. L’export deterministico e il confronto degli hash forniti non costituiscono da soli un workflow completo di aggiornamento delle fonti. Nessuna nuova equivalenza numerica BikeCAD è dimostrata.

### BC-008 · Carro e forcellini generici

L’incremento aggiunge un carro opzionale con quattro foderi circolari, piastre generiche, riferimenti distinti dall’OLD e regolazione slider soggetta ai blocchi. Le distanze di studio restituiscono intervalli conservativi e stato esplicito, riferiti a primitive e posa dichiarate. [Contratto e limiti](rear-triangle.md).

L’issue #8 resta aperta per yoke, varianti, standard e verifiche dei componenti reali. Prove dedicate CAD, MCP e browser sono passate nei perimetri descritti dal contratto; la suite complessiva è stata verificata in esecuzioni separate documentate nel rapporto di parità e non viene dichiarata nuova equivalenza numerica BikeCAD.

### Quote e note · avanzamento della quarta tappa

La vista laterale accetta quote lineari, angolari e note, su punti fissi o riferimenti che seguono telaio e componenti. Studio salva le annotazioni nel JSON e le include nello SVG. CLI e MCP usano lo stesso documento. Restano altre viste, cartigli, scala e PDF delle tavole. [Contratto](drawing-annotations.md)

### Tavole SVG in scala · avanzamento della quarta tappa

Le tre viste si esportano su fogli fisici A4, A3 o Letter, con cartiglio, scala fissa o automatica, millimetri o pollici e riferimento di stampa. L’SVG corrente resta disponibile. Studio, CLI e MCP esportano anche PDF vettoriali con pagine di progetti diversi. Ogni pagina conserva il proprio formato, scala e revisione. Disegno e tavole si esportano anche in PNG, JPG e BMP. L’export in blocco crea uno ZIP di tavole SVG o PDF separate da progetti o cartelle locali. Il CSV di costruzione confronta fino a 1.000 progetti con colonne selezionabili e revisioni. La sovrapposizione laterale confronta revisioni o una foto calibrata. Il morph laterale genera GIF fra progetti compatibili. Il GIF di sterzo campiona le pose in una pianta a inquadratura fissa. Restano animazione del rider e verifica di stampa fisica. [Confronto](drawing-comparison.md) · [Morph](drawing-morph.md) · [Tavole](drawing-sheet.md) · [Tabella CSV](construction-table.md)
