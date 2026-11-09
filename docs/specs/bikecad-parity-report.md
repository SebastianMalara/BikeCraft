# Rapporto di parità BikeCAD Pro

Aggiornamento: 9 novembre 2026. Stato della revisione: CORE-03 integrato con #42; CORE-04 integrato con [PR #43](https://github.com/SebastianMalara/BikeCraft/pull/43); incremento R2 sella/reggisella integrato con PR #45; quote a terra, cronologia e job CAD integrati con #46; trasmissione generica integrata con #47; distinta/masse e revisione della sagoma sella integrate con #48; aggiornamenti CAD integrati con #49; tubazioni avanzate integrate con #50; libreria componenti verificata nei percorsi descritti sotto. Questo rapporto descrive ciò che si può sostenere con le prove conservate nel repository; non è una certificazione di equivalenza generale.

## Copertura funzionale per la roadmap

La priorità è la **capacità utilizzabile in BikeCraft**. Si conta un flusso
disponibile quando passa una prova BikeCraft da un canale supportato fino a
un risultato osservabile. Se manca parte del flusso o una variante rilevante,
la capacità è parziale. Le voci pianificate restano separate dalle funzioni
disponibili. Il confronto diretto con Pro arricchisce l’evidenza quando è
possibile. L’accettazione tecnica delle issue segue i loro criteri.

Il [registro funzionale delle 90 operazioni](bikecad-capability-ledger-v1.md)
documenta **71 disponibili (78,9%)**, **17 parziali** e **2 pianificate**
sulla revisione `3c1959b`. Il conteggio si riferisce alle voci della roadmap
e alle prove BikeCraft collegate.

Sul [campione documentato di 46 scenari](progress-scorecard.md#come-leggere-la-tabella),
**41** risultano verificati nel dominio BikeCraft e **5** parziali nel
perimetro indicato. I canali e i limiti sono espliciti per
riga. Il campione include funzioni proprie di BikeCraft e va letto come
misura operativa del campione. Il [registro diretto](bikecad-parity-ledger-v1.md)
rimane separato e conserva **3 confronti su 90**. Il 9 novembre il
proprietario ha autorizzato un pilota Leptos facoltativo. L’adozione sarà
valutata con prove comparative di Studio. [Issue #53](https://github.com/SebastianMalara/BikeCraft/issues/53)

Gli incrementi successivi aggiungono studi cargo ed elettrici portabili,
nodi nominali riutilizzabili con riferimenti al telaio e un archivio
cifrato ricercabile su relay. Per lo spessore dei tubi tondi diritti il
calcolo ora copre tutto il tratto analitico, con un riscontro di distanza
su STEP e un avviso di validità estesa registrato separatamente. Il
controllo utensile può includere gli ingombri del portapacchi presso
l’attacco selezionato. Queste prove sono interne a BikeCraft. Il
conteggio funzionale sopra rimane quello della revisione sottoposta ad audit.

## Come leggere il rapporto

- **Operazione verificata**: un'operazione circoscritta ha un confronto ripetibile con un risultato BikeCAD identificato, con versione, input, convenzioni e tolleranza dichiarati. Non estende la conclusione ad altre operazioni o configurazioni.
- **Parziale**: esiste almeno una capacità BikeCraft pertinente e restano da coprire parti del flusso o varianti. Il confronto diretto ha uno stato separato.
- **Assente**: la capacità indicata è ancora da realizzare secondo la matrice tecnica. Non implica che ogni possibile prerequisito sia assente.
- **Non verificata**: non esiste qui prova sufficiente per decidere l'equivalenza. Può applicarsi anche a una funzione implementata.

Le righe raggruppano famiglie della [matrice BC-001–022](bikecad-coverage.md#matrice-di-copertura), non operazioni atomiche. Una famiglia parziale può contenere operazioni assenti o non verificate. Non si riporta una percentuale globale: il numero di link FAQ o di famiglie non è un denominatore di funzionalità confrontabili. L'[inventario](../research/bikecad-inventory.json) è un indice di fonti, non una misura di parità.

La [scheda di avanzamento](progress-scorecard.md) distingue stato delle issue e capacità per canale. Il [registro di parità v1](bikecad-parity-ledger-v1.md) rende misurabile il traguardo del 30% su un perimetro fisso: **3 confronti verificati su 90 (soglia 27)**. È una misura circoscritta al registro, non una percentuale globale di parità.

## Confronti diretti disponibili

| Operazione e risultato | Evidenza e limite |
| --- | --- |
| **Verificata, caso circoscritto:** import delle righe numeriche selezionate di un CSV italiano di BikeCAD Pro 20.1 e controllo dell'interasse risolto. Il CSV espone 990 mm; BikeCraft calcola circa 989,57 mm con i valori selezionati e le assunzioni documentate. | [Provenienza, convenzioni e limiti](../research/bikecad-csv-validation.md) · [fixture](../../examples/import-presets/bikecad-pro-20.1-it-numeric.csv) · [test import](../../tests/test_bikecad_export.py) · [test contratto](../../tests/test_core_contract.py). Accordo entro l'arrotondamento visualizzato, non ricostruzione completa: modello strada predefinito, piantone dritto, una lingua e un layout. |
| **Verificate, casi circoscritti:** salvataggio e riapertura nei rispettivi formati, e annulla/ripeti su una modifica di angolo sterzo da 73° a 73,5°. | [Pro 20.1 e Studio WASM](../research/pro20-operational.md#confronti-diretti-dell8-novembre-2026). Reach, stack, carro e drop concordano alla riapertura. Reach e stack concordano anche nella sequenza di cronologia. |

L'[audit](bikecad-pro-audit.md) ha censito menu e pannelli della **20.1** in esecuzione; censire un controllo non equivale a provarne il comportamento. Le novità fino alla **24.5** provengono dalle note ufficiali: la 24.5 non è stata eseguita per questo confronto. Sottoschede, varianti, export e calcoli richiedono prove dedicate. I test geometrici con valori indipendenti verificano proprietà di BikeCraft; il confronto Python/Rust verifica coerenza fra implementazioni BikeCraft. Nessuno dei due, da solo, dimostra corrispondenza completa con Pro. [Test geometrici](../../tests/test_geometry.py) · [test Python/Rust](../../tests/test_rust_core.py)

## Ultimi incrementi verificabili in BikeCraft

- **#20.** Un documento tandem conserva telaio, evidenze, vincoli e impostazioni risolte in un file. CLI, MCP e Studio lo riaprono e possono generare il CAD nominale. Studio mantiene separati progetto corrente e cronologia. [Documento tandem](tandem-study.md)
- **#6.** La libreria riusa lunghezza e parete dei manicotti superiore e inferiore del piantone. Posizione e gioco restano quelli del progetto ricevente. [Libreria](component-library.md)

- **#11.** Il controllo dell’utensile può includere gli anelli nominali delle gabbie. Il rapporto distingue anelli, borracce e binari. La geometria dei fori sul binario resta da verificare. [Attacchi accessori](accessory-mounts.md)
- **#13.** Un controllo del filtro CUPS macOS riproduce la scala digitale 1:1 e rileva la riduzione di «adatta alla pagina». La misura su carta resta aperta. [Dime di sgolatura](miter-templates.md)
- **#21.** Studio può esportare una busta cifrata dalla riga di una revisione archiviata, senza cambiare progetto o cronologia. Chrome al 200% e decifratura CLI sono passati. [Archivio](project-archive.md)
- **#38.** La wheel runtime per macOS arm64 e Debian ARM64 esclude i tre moduli Python di riferimento. Verificate Studio offline, CLI e MCP su entrambe e la riapertura di telaio e assieme in SolidCraft e STEP su macOS. Il riferimento resta riproducibile dal checkout corrispondente. [Distribuzione](core-native-adapters.md#wheel-runtime-per-la-distribuzione-locale)

- **#18.** L’audit axe ha passato 22 stati. Chrome al 200% ha verificato il raddoppio di testo e icona del pulsante campione, senza scorrimento orizzontale. Il rapporto dei collegamenti è stato provato da tastiera e con Orca nelle condizioni documentate. [Prove di accessibilità](studio-ux.md#riscontro-dopo-la-correzione-degli-annunci)
- **#21.** Studio apre una finestra del disegno in sola lettura che segue vista, zoom e revisione dell’istanza di origine. La prova Chrome usa due progetti separati e verifica blocco, chiusura e ripristino. [Vista separata](studio-preferences.md)
- **#14.** Il controllo Post Mount verifica anche il filetto completo dei due fori anteriori dichiarati, minimo 12 mm per foro per la configurazione SRAM della forcella. [Freni a disco](disc-brake-assembly.md)

- **#6.** La libreria salva e riapplica un preset per la coppia di piastre forcellino posteriore. Copia lunghezza, altezza e spessore. Asse, slider e riferimenti di montaggio restano quelli del progetto ricevente. [Libreria componenti](component-library.md)
- **#14.** CLI e MCP controllano la profondità del filetto completo di entrambi i fori anteriori Flat Mount con staffa. Lo studio anteriore Flat Thru distingue la larghezza totale della cava dalla distanza fra le pareti. Le misure devono essere dichiarate con il relativo intervallo. [Freni a disco](disc-brake-assembly.md)
- **#20.** Un tubo aggiuntivo può usare come riferimento la mezzeria nominale di un fodero basso sinistro dichiarato e diritto. Una fixture con due tubi principali assenti verifica un telaio aperto, con un secondo rinforzo che dipende dal primo. [Fixture](../../examples/open-branched-frame-study.json)
- **#21.** L’installer offline è stato provato su macOS arm64 e Debian 13 ARM64. L’installazione verifica l’artefatto e normalizza una copia di prova del progetto. [Installer locale](../../scripts/install_local_wheel.py)
- **#38.** La matrice della revisione `386a718` raccoglie 530 casi e 264 anteprime, con testimoni nativo/WASM per 51 operazioni e confronti Python per 37 di queste. Il rapporto Worker aggiunge otto scenari Studio, inclusi gli import CSV e BCAD lato host e la riapertura di file precedenti. L’artefatto Worker non contiene il commit. [Matrice e riproduzione](core-native-adapters.md)

- **#7 e #10**. Studio, CLI e MCP studiano tutta la corsa della forcella all’angolo di sterzo scelto. I limiti riguardano gomma–obliquo e gomma–corona per quella posa di sterzo. La scansione di tutta la corsa per un intervallo di angoli resta aperta. [Contratto](steering-study.md#corsa-completa-della-forcella)
- **#8 e #14**. CLI e MCP possono confrontare uno yoke STEP fornito con l’inviluppo esterno dichiarato di una corona, sul CAD di studio. Il disco è nominale. Lo stesso studio confronta lo yoke con lo pneumatico posteriore e le due pedivelle modellate, distinguendo la posa salvata dall’inviluppo nominale sul giro completo. Tasselli, denti reali, geometrie commerciali e tolleranze richiedono prove distinte. [Contratto](../harnesses/project-tasks.md)
- **#11**. Studio espone il calcolo delle guaine campionate già disponibile nel motore. Per ogni percorso riporta punti mobili, pose fattibili e limiti campionati. La continuità tra campioni e le collisioni restano da verificare. [Contratto](cable-routing.md#studio-di-sterzata-campionata)
- **#38**. Il confronto interno nativo/WASM registra le prove per operazione e distingue i confronti che includono il riferimento Python. Import e altre operazioni dell’host richiedono prove separate. [Rapporto di verifica del motore](core-wasm-studio.md)

- **#6**. Un preset generico del guscio parafango si applica davanti o dietro e conserva le regolazioni di montaggio. Un’asta incompatibile con l’arco proposto blocca l’applicazione. [Contratto](component-library.md)
- **#11**. CLI e MCP riportano il verso nominale di inserimento e i limiti di interferenza tra un utensile di studio e le borracce modellate. L’accesso rispetto a telaio, gabbie e attrezzatura reale richiede verifiche ulteriori. [Contratto](accessory-mounts.md)
- **#13**. Un lettore indipendente confronta la scala digitale delle dime e le larghezze di contorno tonde e ovali su A4, A3 e Letter. La verifica su carta resta aperta. [Prove](miter-templates.md#geometria-e-scala)
- **#20**. Una fixture long-john riproduce la chiusura del tirante e il contatto a terra con ruote di raggio diverso. È uno studio cinematico su geometria illustrativa. Il telaio cargo completo e le collisioni richiedono altre prove. [Fixture](bakfiets-study.md)
- **#38**. Il confronto dei lotti di tavole riapre gli ZIP SVG e PDF e verifica ordine, file e manifesto. Una prova separata riapre progetti JSON precedenti in Studio offline dalla wheel installata. [Contratto](core-wasm-studio.md)

- **#6**. Il preset generico del portapacchi conserva la posa della piattaforma e le regolazioni degli attacchi. Il modello rifiuta un sostegno di lunghezza nulla, mentre portata e compatibilità con componenti reali richiedono verifiche ulteriori. [Contratto](component-library.md)
- **#10**. Il core calcola limiti conservativi per tutta la corsa della forcella durante un intervallo di sterzo dichiarato. Il confronto riguarda pneumatico–obliquo e pneumatico–corona nominali. Studio, CLI e MCP espongono il nuovo studio. Il dialogo Studio mantiene separato il calcolo a sterzo fisso. [Contratto](steering-study.md)
- **#18**. Studio raccoglie in Progetto il diametro asse forcella mancante e le sovrapposizioni modellate di parafanghi e portapacchi. Ogni voce porta da tastiera alla relativa impostazione. [Flusso e prove](studio-ux.md#controlli-da-rivedere)
- **#38**. Un test dalla wheel confronta gli import BCAD e CSV del server locale con la CLI e verifica che il documento possa essere confermato, salvato e riaperto in Studio offline dopo il parsing. [Confini dell’importazione](core-wasm-studio.md)

- **#6**. La libreria offre una forma generica di pattino da cerchio. Applicarla conserva montaggio e regolazioni esistenti e rifiuta di sostituire un freno a disco. [Contratto](component-library.md)
- **#14**. CLI e MCP confrontano la profondità di filettatura completa dichiarata su due boss Post Mount posteriori con il limite SRAM della revisione documentata. Il risultato riguarda solo la profondità dichiarata e la sua incertezza. [Contratto](disc-brake-assembly.md)
- **#38**. Il recupero del Worker è ripetibile in Chrome al 200% reale, con un errore di caricamento seguito da recupero, modifica e riapertura JSON offline da tastiera. [Prove UX](studio-ux.md)

- **#11**. Il CAD della posa salvata esporta cilindri e archi pieni per le guaine nominali risolte. Verificati 15 corpi per cinque guaine, riapertura nativa e STEP e aggiornamento del diametro da una revisione CAD. Rimangono separati il movimento campionato, la continuità e le collisioni. [Contratto](cable-routing.md#cad-e-interoperabilit%C3%A0)

- **#3**. Un testimone strettamente interno a due sezioni nominali non locali identifica la sovrapposizione della parete di un fodero circolare 3D. Studio mostra le due stazioni sul fodero selezionato. Spessore minimo e validità del loft CAD generico restano da verificare. [Contratto](rear-triangle.md)
- **#6**. Il preset generico del deragliatore posteriore riusa gabbia e pulegge conservando posa, marcia e passo catena. La verifica geometrica rifiuta le circonferenze primitive che si toccano o si sovrappongono. [Contratto](component-library.md)
- **#11**. L’accesso ai boss può confrontare la capsula utensile dichiarata con orizzontale, obliquo e sterzo nominali. Il tubo che ospita il boss è escluso. [Contratto](accessory-mounts.md#accesso-nominale-ai-boss)
- **#20**. CLI e MCP esportano uno studio CAD tandem con due scatole movimento e tubi separati. Verificati volumi, ingombri e riapertura. Giunzioni, carro reale e costruibilità richiedono verifiche ulteriori. [Contratto](tandem-study.md#studio-cad-nominale)
- **#21**. Studio, CLI e MCP scambiano offline copie cifrate con chiave separata. Il relay facoltativo gestito dall’utente consente via CLI e MCP di distribuire la busta cifrata con scadenza e revocare i download futuri. Un archivio del relay rende ricercabili solo titoli esplicitamente indicizzati, con credenziale di lettura distinta; account individuali, ruoli granulari e archivio pubblico restano aperti. [Contratto](project-archive.md#relay-privato-facoltativo)
- **#6**. Il preset generico del deragliatore anteriore riusa lunghezza e larghezza della gabbia e conserva attacco, posizione e marcia. Il modello descrive un ingombro parametrico. [Contratto](component-library.md)
- **#38**. La verifica CAD locale vincola revisione e binari e riapre i file SolidCraft e STEP prodotti dai due percorsi HTTP. Lo smoke verifica anche il CAD delle guaine. [Procedura](../planning/LOCAL-VERIFICATION.md)
- **#10**. Lo studio di sterzata confronta le sagome di mani e leve con i cilindri nominali della pompa da telaio installata. Il rapporto separa la posa dai limiti sull’intervallo. [Contratto](steering-study.md#mani-leve-e-borracce-sul-telaio)
- **#13**. Misure indipendenti del PDF, DXF e CSV verificano scala digitale, contorni interni ed esterni e riferimenti di attrezzaggio. La misura su carta resta aperta. [Procedura](miter-templates.md#geometria-e-scala)
- **#18**. I controlli da rivedere sono raggiungibili accanto allo stato del progetto. Il riepilogo include la sovrapposizione laterale della ruota posteriore con piantone o scatola movimento. [Flusso e prove](studio-ux.md#controlli-da-rivedere)
- **#14**. CLI e MCP confrontano le misure dichiarate e l’incertezza dei due fori IS della forcella con le quote pubblicate da SRAM. Il controllo riguarda interasse e diametri. Assi, piani di montaggio e compatibilità con adattatore o pinza richiedono verifiche separate. [Contratto](disc-brake-assembly.md#fori-dellattacco-is-della-forcella-secondo-sram)
- **#18**. Studio può scegliere una modifica precedente dalla cronologia della sessione e usarla come riferimento per la vista laterale. La selezione lascia intatti progetto corrente, Annulla e Ripeti. [Flusso](drawing-comparison.md#studio)
- **#20**. CLI e MCP esportano uno studio CAD long-john con secondo tubo sterzo e rinvio alla posa calcolata. Verificati volumi, posizioni e riapertura SolidCraft e STEP. Giunti, costruzione, ruote e struttura sono fuori dal modello nominale. [Contratto](bakfiets-study.md#studio-cad-nominale-long-john)
- **#38**. Il controllo della wheel installata confronta documenti legacy e import CSV/BCAD selezionati su CLI, MCP e Studio, e registra impronte dei binari e limiti delle prove. La copertura completa e la dismissione del riferimento Python rimangono aperte. [Contratto](core-wasm-studio.md)
- **#7**. Il rapporto dell’avantreno confronta la lunghezza assiale nominale del cannotto con misure dichiarate, richiedendo separatamente gli stack superiore e inferiore mancanti. Verificato uno studio basato sulle quote pubblicate SEIDO e su attacco e distanziali generici. [Contratto](parametric-components.md)
- **#11**. CLI e MCP possono confrontare le guaine nominali e le borracce sul telaio a ogni posa calcolata, con limiti e testimone. Il risultato vale per le coppie modellate alla singola posa. [Contratto](cable-routing.md)
- **#20**. Studio avvia i job CAD nominali di tandem e cargo dopo un calcolo valido. Il manifest conserva configurazione e, nel cargo, angolo. Verificati i download e il rigetto di opzioni manomesse. [Flusso](build-jobs.md#job-per-tandem-e-cargo)
- **#3**. Il rapporto CAD misura i raggi interni ed esterni alle estremità dei tubi tondi rettilinei rastremati, anche dopo le riaperture SolidCraft e STEP. L’area misurata della faccia è riportata separatamente dall’area ricavata dai raggi. Lo spessore lungo il tubo resta fuori da questa prova. [Contratto](advanced-tubing.md)
- **#11**. Studio espone il controllo facoltativo guaine–borracce già disponibile via CLI e MCP. Il riepilogo conta gli esiti per guaina e il dettaglio mostra i limiti per posa. [Flusso](cable-routing.md#borracce-fisse-nelle-pose-campionate)
- **#11**. Studio, CLI e MCP espongono un limite esterno per ogni posa fattibile lungo l’intervallo delle cinque guaine. La prova riguarda il contenimento nominale e conserva separati i risultati campionati di fattibilità e interferenza. [Contratto](cable-routing.md#inviluppo-esterno-per-tutti-gli-angoli)
- **#22**. Due benchmark con CalculiX e soluzioni analitiche indipendenti verificano flessione e trazione su un singolo tubo sintetico. I limiti della prova escludono saldature, fatica, instabilità e telai completi. [Prove](structural-benchmark.md)
- **#38**. La verifica locale può anticipare il browser conservando tutti i controlli e la stessa condizione di pubblicazione. [Procedura](../planning/LOCAL-VERIFICATION.md)
- **#14**. CLI e MCP possono verificare nello stesso studio la corona nominale rispetto allo yoke STEP fornito e i giri completi delle pedivelle rispetto ai foderi bassi espliciti nel CAD. Il caso verificato riguarda quote e datumi dichiarati. [Contratto](../harnesses/project-tasks.md)
- **#38**. La wheel installata confronta il PDF A4 della stessa sgolatura su CLI, tool MCP e WASM nel browser offline. Verificato anche il rifiuto della giunzione non valida. [Prove](core-wasm-studio.md)
- **#18**. Il visore CAD misura la distanza fra due vertici estremi della mesh visualizzata e mostra coordinate e differenze X, Y e Z. La misura è approssimata e si riferisce alla revisione indicata. [Flusso](studio-ux.md#misura-approssimata-sulla-mesh-cad)
- **#14**. CLI e MCP confrontano la quota laterale X del Post Mount posteriore con il nominale SRAM relativo al mozzo dichiarato. Il disegno fornisce il nominale e il controllo espone scarto e incertezza. La verifica geometrica completa dei freni resta aperta. [Contratto](disc-brake-assembly.md)
- **#18**. La misura fra estremi della mesh può limitare ciascun punto a un corpo distinto della revisione visualizzata. Verificata anche su un file OBJ prodotto da un job SolidCraft. [Flusso](studio-ux.md#distanze-fra-singoli-corpi-nella-mesh)
- **#38**. La wheel installata offline verifica lo scambio cifrato tra Studio, CLI e MCP, con prove di chiave errata e file alterato. Il rapporto registra gli esiti senza credenziali. [Prove](core-wasm-studio.md)
- **#3**. CLI e MCP verificano una stazione interna dichiarata su copie temporanee di un tubo tondo rettilineo rastremato in SolidCraft e STEP. La prova misura i due lati della sezione e verifica che il fascicolo originale resti invariato. Lo spessore minimo globale resta aperto. [Contratto](advanced-tubing.md)

- **#3**. Per due contorni ellittici concentrici il motore calcola il minimo in una sezione piana. Il minimo sul tratto richiede una sezione costante su un percorso piano. Restano fuori loft CAD e parete normale alla superficie 3D. [Contratto](advanced-tubing.md)
- **#6**. Il preset generico per la forcella sospesa trasferisce corsa e quote e conserva la compressione se valida. La proposta segnala la sostituzione del binding forcella. I cataloghi e i preset di studio hanno rapporti di copertura distinti. [Libreria](component-library.md) · [Catalogo](../CATALOGO.md)
- **#11 e #14**. Il controllo facoltativo della capsula distingue cilindro e calotte sull’accessorio fornito. Il Flat Mount posteriore ha prove CAD separate per quota A e spessore presso le sedi rondella. Sono controlli su modelli e datumi dichiarati. [Accessori](accessory-mounts.md) · [Freni](disc-brake-assembly.md)
- **#18**. Il riepilogo Studio porta agli ingombri del fodero o ponticello interessato da sovrapposizioni con lo pneumatico posteriore. Il controllo usa l’inviluppo nominale già calcolato. [Flusso](studio-ux.md#sovrapposizioni-nominali-tra-gomma-e-carro)

- **#3**. Studio distingue parete nominale, minimo della sezione selezionata e minimo valido per ciascuna sezione del tratto. Il dettaglio mantiene il limite inferiore quando il minimo lungo il tratto non è disponibile. [Interfaccia](studio-ux.md#parete-minima-nel-dettaglio-della-sezione)
- **#20**. L’asse nominale della scatola movimento può ospitare tubi supplementari. Un esempio collega i due lati allo sterzo e verifica datumi, distinta e riapertura CAD. Conserva obliquo e orizzontale. [Topologia](frame-topology.md)
- **#22**. Il decoder indipendente delle prove verifica la foratura indicizzata G94, incluse quote, retrazione e sequenze alterate. Restano distinte le prove di controller e macchina. [Contratto](miter-cnc.md)

- **#6**. Studio consulta i riferimenti commerciali in sola lettura, con quote dichiarate e collegamenti alle fonti. Il catalogo include quattro rotori Shimano da 200 e 220 mm con spessore nominale di 2,2 mm. L’interfaccia distingue 6 fori e Center Lock. [Catalogo](../CATALOGO.md) · [Libreria](component-library.md)
- **#11**. Studio espone la capsula di accesso nominale ai boss già disponibile via CLI e MCP. Direzione e intervalli riguardano la posa e gli ostacoli modellati. [Flusso](studio-ux.md#accesso-nominale-ai-boss)
- **#14**. La quota laterale C è misurata dalla battuta lato freno ai centri delle cave Flat Mount. I datumi CAD e il rapporto MCP concordano sui provini. Il riferimento riguarda il telaio, mentre la posizione del rotore dipende dal mozzo. [Contratto](disc-brake-assembly.md)
- **#38**. Il replay offline di un assieme storico prova blocco, modifica, riapertura ed evidenze. Il caso verifica lo stesso documento in Studio, CLI e MCP. [Flusso](core-wasm-studio.md)

- **#6**. Il catalogo registra l’interasse Growtac EQUAL Flat Mount dichiarato nella scheda del 2022 per la configurazione illustrata da 140 mm senza adattatore. Il riferimento è ricercabile per quota e non deduce un montaggio. [Catalogo](../CATALOGO.md)
- **#11**. La sagoma automatica della borsa può usare una percentuale dell’area laterale disponibile dopo il margine. Studio, CLI e MCP condividono il modello e mantengono larghezza, posa e luce distinte. [Contratto](cargo-envelopes.md#area-della-sagoma-automatica)
- **#22**. Il profilo UCI del 19 ottobre 2026 aggiunge le misure dichiarate dei raggi per ruota. Riguarda il sottoinsieme numerico documentato per strada con partenza in gruppo. [Regole UCI](uci-checks.md)

- **#6**. Il riferimento Hope Pro 5 anteriore conserva diametro dei cerchi dei fori raggi e offset delle flange per lato, con fonte identificata. L’impiego nella ruota richiede quote e dati ulteriori. [Catalogo](../CATALOGO.md)
- **#20**. L’obliquo si può rimuovere conservando il datum teorico sullo sterzo. Geometria, disegno, distinta e CAD omettono il corpo. Un attacco senza ospite viene rifiutato e gli studi che richiedono il tubo restano indisponibili. [Topologia](frame-topology.md)

- **#3**. CLI e MCP possono verificare più sezioni interne dello stesso tubo. Ogni stazione ha un esito locale, con prove CAD native e STEP dove disponibili. Il rapporto non ricava un minimo globale dalle stazioni. [Tubazioni](advanced-tubing.md)
- **#14**. CLI e MCP riportano le quote A e B dell’interfaccia Flat Mount anteriore con staffa per le configurazioni SRAM documentate. Nei provini CAD una variazione della quota B lascia invariati A e l’interasse. Sono scostamenti nominali, separati da tolleranze e montaggio. [Freni](disc-brake-assembly.md)

## Stato per famiglia

Le evidenze BikeCraft nelle righe parziali descrivono capacità interne. I tre casi di equivalenza diretta sono registrati separatamente sopra. La matrice collegata contiene fonti ufficiali e criteri di uscita per ogni ID.

| ID | Famiglia | Stato e limite principale | Evidenza BikeCraft |
| --- | --- | --- | --- |
| BC-001, 012 | Geometria, quote e modalità | **Parziale**: solver, modalità anteriori/posteriori, gap al piantone curvo circolare e blocchi; contatti rider, combinazioni complete e confronto Pro per ciascuna modalità restano aperti. | [Contratto e prove](../../tests/test_core_contract.py) · [Gap ruota–piantone](rear-wheel-gap.md) |
| BC-002 | Interfacce e posizionamento | **Parziale**: trasformazioni e riferimenti; montaggio completo e compatibilità degli standard restano aperti. | [Test posizionamento](../../tests/test_core_contract.py) |
| BC-003, 008 | Tubi, carro, yoke e forcellini | **Parziale**. Tubi principali, due manicotti del piantone, carro generico e ponticelli tondi e ovali. Un [riferimento yoke STEP fornito dall’utente](../harnesses/project-tasks.md) si può posizionare su datumi dichiarati in una copia CAD. Restano yoke integrati nei foderi, innesti su più di un raccordo dei foderi, altre forme di manicotto e verifiche globali. | [Tubazioni](advanced-tubing.md) · [Ponticelli](rear-triangle.md#ponticelli-dei-foderi) · [Matrice](bikecad-coverage.md#matrice-di-copertura) |
| BC-004 | Import e scambio | **Parziale** con caso CSV 20.1 verificato e [import BCAD offline](bcad-import.md) per quote selezionate. Restano varianti e confronto diretto per il BCAD. | [Test CSV](../../tests/test_bikecad_export.py) |
| BC-005 | Build CAD ed export 3D | **Parziale rispetto a Pro**: job persistenti, revisioni native con identità verificate, cancellazione/retry, manifest e riapertura nativa/STEP. BC-005 copre il backend BikeCraft previsto; equivalenza geometrica e di storia con l’export Pro non verificata. | [Integrazione SolidCraft](../../tests/test_solidcraft_integration.py) · [Percorso editor–STEP](../../tests/test_native_studio_build.py) |
| BC-006, 007 | Librerie, forcella e cockpit | **Parziale**. Preset generici riutilizzabili, varianti manubrio e studio statico della forcella sospesa. Restano asset vendor, standard completi, interferenze durante l’intera corsa e confronto Pro. | [Roadmap, seconda tappa](bikecad-pro-roadmap.md#avanzamento-della-seconda-tappa) · [Forcella sospesa](parametric-components.md#forcella-sospesa) |
| BC-009 | Ruote e metriche a terra | **Parziale rispetto a BikeCAD**: ruote generiche, raggi differenti, BB, trail, standover e centri rispetto al terreno; interfaccia nominale mozzo/forcella. Raggiatura, varianti e confronto numerico Pro non verificati. | [Test assieme](../../tests/test_assembly.py) · [Quote a terra](ground-metrics.md) |
| BC-010 | Sterzo e interferenze | **Parziale**. Rotazione rigida, analisi scarpa–gomma, sweep con limiti e posa peggiore osservata. | [Criteri](bikecad-coverage.md#matrice-di-copertura) |
| BC-011 | Accessori e cavi | **Parziale** con [boss, gabbie e borracce](accessory-mounts.md). Include [parafanghi e aste](fenders.md), [pompa da telaio](frame-pump.md) e [portapacchi posteriore](rear-rack.md). Include [guide, asole e percorsi cavo](cable-routing.md), oltre allo [studio campionato in sterzata](cable-routing.md#studio-di-sterzata-campionata) con punti solidali allo sterzo dichiarati per guaina. Include [borse e carichi](cargo-envelopes.md), con appoggio sulla piattaforma e luce da scarpa e gomma. Restano aperti montaggi reali, portapacchi anteriori, interferenze cavi e carichi deformabili. | [Criteri](bikecad-coverage.md#matrice-di-copertura) |
| BC-013 | Sgolature e dime | **Parziale** per quattro giunzioni e il profilo composto dell’obliquo con sorgente circolare o ellittica a sezione costante, dime SVG, PDF e DXF 1:1 e tagli CAD opzionali verificati dopo riapertura STEP. Include quote d’attrezzaggio generiche e distinta con ingombro campionato per l’obliquo e l’orizzontale quando entrambi i tagli sono calcolabili. Restano fixture commerciali e fisiche, altri profili e altre giunzioni. | [Sgolature](miter-templates.md) · [Quote d’officina](workshop-report.md) |
| BC-014 | Trasmissione e freni | **Parziale**: pedivelle, pedali, corone/cassetta, rapporti, freni a disco e a pattino di studio, dimensionamento catena/cinghia e deragliatori di studio con percorso teorico e attacchi anteriori. Include confronti di misure fornite con l’[interasse pubblicato dei perni Shorty Ultimate](disc-brake-assembly.md#interasse-dei-perni-sram-shorty-ultimate) e con la [sporgenza delle viti Flat Mount posteriori SRAM](disc-brake-assembly.md#sporgenza-delle-viti-flat-mount-posteriori-sram). Restano cinematica, montaggio e verifica dei componenti reali. | [Contratto trasmissione](drivetrain-assembly.md) |
| BC-015 | Distinta, massa e baricentro | **Parziale rispetto a Pro**: inventario con fonti, quantità e varianti; masse, COM e reazioni statiche con dati mancanti e limiti espliciti. Nessun confronto numerico diretto Pro; nessun peso automatico da proxy. | [Contratto masse](mass-bom.md) · [Testimoni indipendenti](../../tests/test_mass_bounds.py) |
| BC-016 | Rider e fit | **Parziale**: sella, reggisella rigido/dropper, riferimento configurabile e obiettivi altezza/coordinate, formule affini configurabili e manichino sagittale sui tre appoggi. Restano anatomia completa e confronto diretto. | [Contratto sella](seating-assembly.md) · [Fit assistito](fit-advisor.md) · [Postura](rider-study.md) |
| BC-017, 018 | Quote, tavole e viste | **Parziale**: viste, annotazioni laterali e tavole SVG/PDF in scala anche multiprogetto. Include immagini PNG, JPG e BMP, un archivio ZIP di tavole SVG o PDF separate e CSV di costruzione configurabile. Include [confronto laterale](drawing-comparison.md) con revisioni locali e d’archivio, differenze di provenienza delle quote e foto calibrata. Le [fonti delle quote numeriche del telaio](../SPECIFICATIONS.md#aggiornare-le-fonti-delle-quote) si possono aggiornare senza cambiare geometria e vincoli. Include morph laterale in GIF. Include GIF delle pose di sterzo e della pedalata a busto fisso. La [vista CAD 3D](studio-ux.md#anteprima-di-una-generazione-cad) seziona la mesh della revisione con piani X, Y e Z. Restano sezioni inclinate, misure 3D e animazioni con postura variabile. | [Test Studio](../../tests/test_studio.py) · [roadmap](bikecad-pro-roadmap.md) |
| BC-019 | Automazione MCP | **Automazione BikeCraft**. Cambio attacco, verifica attacchi portaborraccia e import STEP yoke producono prove numeriche. L’archivio conserva progetti, fonti dichiarate, assunzioni e artefatti. Nessuna nuova riga di parità diretta. | [Contratto](../harnesses/project-tasks.md) · [Prove MCP](../../tests/test_project_tasks.py) |
| BC-020 | Topologie speciali | **Parziale** con orizzontale facoltativo, tubi aggiuntivi, sterzo cargo a due assi, studio tandem e studio di gruppo motore e batteria. Restano documenti CAD cargo e tandem completi e interfacce e-bike specifiche. | [Topologia](frame-topology.md) · [Cargo](bakfiets-study.md) · [Tandem](tandem-study.md) · [Motore e batteria](power-unit-study.md) |
| BC-021 | Presentazione, template e archivio | **Parziale**. Livrea e template riutilizzabili, archivio locale, [migrazione JSON](../SPECIFICATIONS.md) e Studio in italiano, inglese, tedesco, spagnolo, francese e portoghese europeo. Restano condivisione con permessi e confronto con i flussi Pro. | [Audit](bikecad-pro-audit.md#operazioni-da-rendere-esplicite-nella-roadmap) |
| BC-022 | Regole, analisi e CNC | **Parziale** con controlli dimensionali UCI per un profilo versionato e backplot LinuxCNC X/A di un’estremità tonda. | [Controlli UCI](uci-checks.md) · [Backplot](miter-cnc.md) |

## Avanzamento tecnico e prossime prove

### P04 · Ponticelli del carro

P04 è parziale. Studio, CLI e MCP configurano ponticelli cavi tondi o ovali, diritti o curvi, tra i foderi alti o bassi. Si può usare lo sviluppo del fodero, la distanza asse–centro o quella alla faccia del foro passante nella vista laterale. Lo slider a telaio bloccato cambia la distanza dall’asse mantenendo il ponticello solidale ai foderi. Il CAD verifica il foro in nativo e STEP. Per i ponticelli diritti, Studio, CLI e MCP calcolano le dime 1:1 dei due capi e possono applicare i tagli al 3D. La distinta misura la distanza fra i contorni completi dei grezzi diritti. Un ponticello curvo restituisce tracce 3D. In entrambi i casi l’innesto può cadere su un tratto diritto, su un arco del fodero o sul raccordo tangente fra i due, quando il taglio continuo è verificabile. SolidCraft verifica i tagli e il foro dopo riapertura. Studio, CLI e MCP configurano anche una sede anulare per il dado su una faccia. Il CAD verifica diametri e profondità del fondo. Il freno posteriore a foro centrale può usare il foro del ponticello come datum. Restano gli innesti su più di un raccordo, le filettature, la compatibilità del freno reale e il confronto diretto con BikeCAD Pro. Il registro resta **1/90**. [Contratto e prove](rear-triangle.md#ponticelli-dei-foderi) · [Flusso BikeCAD](https://bikecad.ca/bridges)

### P04 · Manicotto del piantone

I manicotti superiore e inferiore sono disponibili in Studio, CLI e MCP. Ciascuno segue il diametro del proprio tratto diritto ed è esportato come corpo cavo separato. Restano le sagomature delle estremità, la verifica di montaggio e il confronto diretto. La guida pubblica descrive questa capacità in BikeCAD 20.7. Il registro resta **1/90**. [Contratto e prove](advanced-tubing.md#manicotto-del-piantone) · [Guida BikeCAD](https://bikecad.ca/st_sleeve)

### P15 · Corsa e sag

P15 è parziale in BikeCraft. Studio, CLI e MCP configurano corsa e compressione. Le quote pilotanti usano l’estensione e le quote a terra seguono la posa. Lo studio della corsa riproduce le pose e restituisce limiti di distanza per pneumatico–obliquo e corona–pneumatico a sterzo zero. Le prove includono una sovrapposizione a metà corsa con entrambi gli estremi separati. Restano compressione e sterzo simultanei, ingombri commerciali e confronto diretto con Pro. Il registro resta **1/90**. [Contratto](parametric-components.md#forcella-sospesa) · [Studio della corsa](steering-study.md#corsa-completa-della-forcella) · [Flusso BikeCAD](https://www.bikecad.ca/comment/2794)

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

Sono disponibili baricentri di bici, ciclista, carico e insieme, intervalli conservativi e reazioni statiche sugli assi. Le prove indipendenti usano somme di momenti e campioni di massa/posizione, anche con raggi ruota differenti, limite inferiore della massa nullo e centro fuori dall’appoggio. La qualità del dato resta esplicita: un valore nominale noto può avere intervalli sconosciuti; una posizione assunta non diventa misurata. Le tolleranze dichiarate per gli assi e i raggi si propagano agli appoggi e alle reazioni statiche. La prova ricostruisce indipendentemente la tangente comune e campiona le sei tolleranze con raggi nominali diversi. Il registro delle prove dirette resta invariato.

Studio segue la UX-SOP con un gruppo richiudibile, selezione della riga e dialogo progressivo; gli errori conservano la bozza. CSV/JSON sono legati alla revisione, inclusi gli artefatti CAD verificati dal manifest. La prova browser copre dati misurati/dichiarati/calcolati, rifiuto proxy, invalidazione/riconferma, carichi e quantità, annullamento, riapertura e layout desktop/mobile. Un bug reale di serializzazione JSON fra numeri interi e decimali è stato riprodotto nel browser e corretto: una riapertura senza modifiche non invalida più i record.

Il generatore sella **0.3.0** ha una coda rialzata, una punta arrotondata e rail con tratto di serraggio orizzontale e raccordi curvi segmentati. Le viste interpolano le sezioni condivise senza superare i rettangoli dei segmenti; il CAD usa le stesse sezioni di studio. Lo spessore iniziale è 24 mm per nuove selle; i valori espliciti salvati restano conservati. Rimangono assenti geometria vendor, superfici di serraggio e verifica fit: BC-016 resta parziale.

Prove finali locali: **413 test Python** con integrazioni native/CAD/HTTP/MCP, **22 test Rust**, formattazione e lint; **52 casi WASM e 47 anteprime** confrontati con nativo/riferimento. Smoke Studio desktop/390 px/reflow e recupero Worker passati; il caso zero distanziali è stato verificato anche nel browser con ripristino tramite annulla. La suite include il profilo finale della sella, inclinazione/compressione, riapertura nativa/STEP, integrità JSON/CSV e report della stessa revisione. Zoom reale al 200% e screen reader restano non verificati.

**Nessuna nuova equivalenza numerica BikeCAD dimostrata.** I calcoli e il confronto fra Rust nativo, Python e WASM verificano BikeCraft. L’unico confronto diretto conservato resta il CSV 20.1; la 24.5 rimane documentale. Il flusso COM BikeCAD con posizioni sperimentali e istanze del ciclista non viene dichiarato riprodotto integralmente. [Contratto masse](mass-bom.md) · [Test indipendenti](../../tests/test_mass_bounds.py) · [Contratto sella](seating-assembly.md).

## Incremento BC-005 · Aggiornamenti del modello nativo

Un progetto modificato può aggiornare una copia verificata di una precedente generazione SolidCraft. I cambi dimensionali preservano le feature compatibili; i cambi di struttura dichiarano parti aggiunte, rimosse o sostituite. Gli ID sono quelli delle feature realmente lette nel file nativo, con associazione corpo–produttore, non UUID del kernel dedotti dai nomi. Si confrontano nuovamente dopo la riapertura. La sorgente non viene sovrascritta; ogni job conserva la propria copia con impronte verificate.

Le regressioni reali coprono telaio e aggiornamenti ripetuti, cambio delle stazioni del butting, piantone piegato/dritto e carro tubolare/yoke, ruote, flat/drop e distanziali, sella inclinata e dropper compresso, pedivelle, modifica dimensionale e riordino/quantità di corone e pignoni. Due revisioni concorrenti dalla stessa sorgente mantengono copie indipendenti; corruzione di una copia non invalida l’altra. Sono provati errore del backend, annullamento dopo l’avvio del CAD e retry con la stessa sorgente, senza duplicare il risultato pubblicato. [Regressioni CAD](../../tests/test_cad_updates.py) · [Isolamento e lettura nativa indipendente](../../tests/test_cad_revision_acceptance.py) · [Job](../../tests/test_revision_jobs.py).

Il percorso reale browser→HTTP→SolidCraft ha modificato l’angolo sterzo da 71° a 71,25° nell’assieme generico completo: **87 feature produttrici conservate**, con nativo/STEP riaperti e file originali invariati byte per byte. Il report è stato scaricato e confrontato con lo stato del job. Lo Studio mostra sorgente e risultati precedenti, offre aggiornamento o nuova generazione, conserva la richiesta al retry di trasporto e non attribuisce automaticamente un vecchio job a un nuovo progetto con lo stesso nome.

La prova UX include desktop, 390 px, reflow, quattro casi Worker e **zoom browser reale 200% per il flusso di aggiornamento**: Chrome for Testing 149.0.7827.55, viewport CSS 1440×913 → 720×456, DPR 1 → 2, tastiera/Escape e nessun overflow orizzontale. Questa prova non equivale a una verifica di tutti i percorsi a 200%; screen reader non verificato.

Verifica finale locale: **429 test Python passati** con integrazioni Rust, CAD, HTTP e MCP; **52 casi WASM e 47 anteprime** confrontati con il riferimento nativo. Dopo la revisione incrociata, il flusso sorgente è stato corretto e riprovato: i download leggono la copia privata del job figlio, anche dopo la rigenerazione dell’originale; vecchi URL non servono un nuovo tentativo. La regressione CAD reale, il controllo HTTP delle impronte e l’intero smoke Studio finale sono passati. Un conflitto definitivo all’avvio è recuperabile, mentre gli errori di trasporto ripetono la medesima richiesta. Il core Rust non cambia in questo incremento.

**Nessuna nuova equivalenza BikeCAD dichiarata.** La guida ufficiale descrive un export Python per FreeCAD e forcellini parametrici o STEP, ma non fornisce qui una prova di corrispondenza delle identità native con BikeCraft. BC-005 chiude il proprio flusso di backend; la famiglia di parità resta parziale. I file sono modelli di studio, la geometria intera non diventa automaticamente associativa dentro SolidCraft, gli eseguibili non vengono archiviati nel pacchetto e le chiamate sincrone possono ritardare l’interruzione, pur impedendo la pubblicazione oltre il timeout. [Export FreeCAD](https://www.bikecad.ca/freecad_export) · [Forcellini](https://www.bikecad.ca/dropouts_in_freecad), consultati il 6 novembre 2026.

## Incremento BC-003 · Sezioni e curve dei tubi principali

**Nuove capacità BikeCraft, nessuna nuova equivalenza BikeCAD dimostrata.** Orizzontale, obliquo e piantone hanno override con sezioni tonde, ovali, rettangolari anche arrotondate o a goccia generica; rastremazione e spessori interpolati su stazioni del grezzo, taglio senza riscalare il butting, inversione, orientamento e fino a tre raccordi circolari. Il disegno e l’ispettore delle sezioni derivano dal medesimo risultato del core usato dal CAD. Le quote legacy inattive vengono nascoste e conservate; il ripristino standard e l’annullamento restano disponibili.

Le fonti BikeCAD documentano ovalizzazione, diversi metodi per costruire curve e diagnostica dei raggi; la versione 24 aggiunge tubi rettangolari. Questa implementazione usa un proprio contratto geometrico e non ha un confronto diretto dei risultati con quei controlli Pro. I profili aero sono generici, non geometrie vendor né qualifiche aerodinamiche. [Fonti e convenzioni](advanced-tubing.md#confronto-con-le-fonti).

Le prove indipendenti confrontano lunghezze di archi, taglio/inversione di un grezzo asimmetrico, volumi e sezioni analitiche. Le regressioni SolidCraft coprono un telaio con ovale, rettangolo arrotondato e piantone a due pieghe; modifiche dell’orientamento preservano le feature native e il ripristino standard rimuove le catene sostituite. Rettangolo arrotondato e goccia sono provati anche a 37° con due pieghe. Volume entro lo 0,1%, ingombro e singola shell vengono controllati; nativo e STEP sono riaperti. Questi controlli necessari non costituiscono una prova completa di fabbricabilità. [CAD](../../tests/test_tubing_cad.py) · [Testimoni indipendenti](../../tests/test_advanced_tubing_acceptance.py).

La suite completa passa **464 test Python**, con integrazioni native/CAD/HTTP/MCP; le 18 prove indipendenti sono state ripetute dopo aver aggiunto il controllo del volume dopo revisione. **22 test Rust**, formattazione e clippy passati.

Il percorso reale browser–HTTP–CAD, sul binario finale, ha generato e revisionato i nove corpi dell’[esempio riapribile](../../examples/advanced-tubing.json), preservando le nove feature produttrici e i file sorgente byte per byte. Lo scarto massimo di volume dei tre tubi è stato circa 0,0173%. Il confronto interno finale passa **60 casi WASM e 51 anteprime**, inclusi rimozione dell’ultimo override e rifiuto di un raggio sotto l’ingombro analitico; smoke desktop/390 px/reflow e quattro scenari Worker, compreso offline, passati. Lo zoom browser reale al 200% è stato provato per l’editor dei profili (Chrome for Testing 149.0.7827.55, viewport 1440×913 → 720×456, DPR 1 → 2, tastiera e chiusura Escape); screen reader non verificato.

L’issue #3 resta **aperta e parziale**. Restano offset dedicati, lavorazioni dei ponticelli, altre forme di manicotto e generalizzazione dei profili agli altri tubi. Il controllo continuo ora verifica l’inviluppo analitico piano dei tre tubi principali e restituisce un limite inferiore di parete in sezione. I loft campionati e i percorsi fuori piano richiedono prove separate. L’ovale definisce una riduzione dei semiassi. Il volume integrato resta una stima numerica. Il CSV 20.1 rimane l’unico confronto numerico diretto BikeCAD conservato.

## Incremento BC-020 · Topologia del telaio

P81 passa a parziale nel report di implementazione. Studio, CLI e MCP modificano la topologia, con il caso step-through verificato nei motori BikeCraft. Il disegno e la distinta seguono i membri presenti. SolidCraft ha prodotto e misurato il nuovo corpo cavo e ha aggiornato il file nativo ripristinando l’orizzontale. Restano ospiti e sezioni aggiuntivi, mixte, sgolature dei nuovi membri e confronto diretto con BikeCAD Pro. Il registro resta **1/90**. [Contratto](frame-topology.md) · [Guida BikeCAD](https://www.bikecad.ca/extra_tubes)

## Incremento BC-006 · Libreria di parti e qualità del catalogo

**Nuove capacità BikeCraft, nessuna nuova equivalenza BikeCAD dimostrata.** Undici preset generici coprono dieci famiglie e undici destinazioni. Si possono estrarre, validare, salvare e riapplicare esplicitamente con evidenza per parametro; i documenti conservano una copia della revisione applicata. Studio mostra una proposta prima dell’applicazione, mentre CLI e MCP espongono le stesse operazioni del core. I modelli restano ingombri e le quote di installazione restano nel progetto. [Contratto](component-library.md) · [Test](../../tests/test_component_library.py).

Il catalogo distingue qualità geometrica e provenienza; i record esistenti non sono promossi automaticamente. Il verificatore STEP controlla bytes, unità supportate e datum dichiarato, non geometria o diritti. Export SQLite deterministico e confronto dei bytes con un hash registrato coprono parte della riproducibilità, ma non realizzano un flusso completo di aggiornamento e verifica delle fonti. Nessun asset vendor è stato aggiunto; la fixture STEP provata è generica. L’issue #6 resta aperta per asset autorizzati montabili, ulteriori famiglie e fonti commerciali verificate. Le prove della guida [BikeCAD](https://www.bikecad.ca/standard_parts_library) documentano il flusso di riferimento, non un confronto numerico o di formato.

Prove locali dell’incremento: la suite completa con integrazioni native/CAD/HTTP/MCP ha prodotto **516 test passati e un’aspettativa preesistente da aggiornare**: `document.normalize` ora accetta anche assiemi, mentre `document.compare` resta limitato ai telai. Aggiornata la sola prova, il modulo sella e i controlli del contratto hanno passato **18 test**, senza ulteriori modifiche al codice del prodotto. Passano inoltre **22 test Rust**, formattazione e lint, **99 casi WASM e 53 anteprime**, smoke Studio desktop/390 px/reflow e quattro percorsi di recupero Worker. Zoom browser reale al 200% verificato sul dialogo; screen reader non verificato. Il pacchetto wheel contiene i nuovi preset e il modulo Studio. La build CAD reale della libreria conserva i preset tra progetti e revisioni e riapre gli export con ingombri e identità attesi. Queste prove verificano BikeCraft, non aggiungono equivalenza numerica con Pro.

## Incremento BC-008 · Carro generico e verifiche di studio

**Nuove capacità BikeCraft, nessuna nuova equivalenza BikeCAD dimostrata.** Il carro opzionale espone quattro foderi circolari, piastre generiche e piani di riferimento indipendenti dall’OLD. La regolazione slider distingue telaio bloccato e lunghezza carro pilotante; le verifiche di compatibilità sono circoscritte alle quote disponibili e non dichiarano conformità UDH/T-Type. Il modello legacy conserva la propria semantica. [Contratto e fonti](rear-triangle.md).

Le distanze sono intervalli conservativi riferiti a gomma di studio, anelli al raggio primitivo e box pedivelle alla fase corrente. `unknown` e `inconclusive` non equivalgono a spazio disponibile; `overlap` riguarda inviluppi, non prova contatto della parete reale. Le prove indipendenti disponibili includono geometrie note, minimo fra campioni, fase e casi senza componenti, con confronto interno Python/nativo. Sono prove BikeCraft. I due test CAD dedicati coprono sei corpi, otto controlli delle aperture/sedi, riapertura nativa/STEP e revisioni con conservazione o sostituzione esplicita delle feature; i due test CLI/MCP coprono anche modifica e recupero via stdio. Il confronto interno comprende 110 casi WASM e 58 anteprime; zoom browser reale 200% verificato sul flusso carro. Gli esiti complessivi sono riportati sotto. [Test clearance](../../tests/test_rear_clearance.py) · [CAD](../../tests/test_rear_triangle_cad.py) · [Canali](../../tests/test_rear_triangle_channels.py).

Verifiche finali locali: nella prima esecuzione Python con integrazioni, **428 test passati, 118 saltati e 2 falliti per permesso socket**. I 118 casi Rust/reference saltati sono stati poi coperti da un'esecuzione di 132 test passati, comprendente 14 duplicati; i due test HTTP–CAD bloccati dal permesso sono passati separatamente con accesso autorizzato. Nel complesso risultano coperti 548 casi distinti: non è un'unica esecuzione con 548 passati. Sono passati anche **23 test Rust**, formattazione e Clippy, **110 casi WASM e 58 anteprime**, verifica wheel e prova browser reale al 200% per il carro. Queste prove riguardano BikeCraft.

BC-008 resta **parziale e aperta**: yoke mono/bilaterali, dimples, altre varianti e standard reali, denti, moto completo e clearance di parti misurate non sono verificati. I preset di riferimento BikeCAD per DS/OLD non diventano una regola universale o prova di equivalenza con Pro.

Per P20, BikeCraft verifica l'auto-intersezione dell'inviluppo analitico dei singoli foderi tondi, anche con pieghe su piani diversi. Il caso con distanza insufficiente a dimostrare la separazione restituisce due intervalli da ispezionare. Studio, CLI e MCP condividono l'esito. Restano le altre sezioni, la verifica dei loft campionati e il confronto diretto con Pro. Il registro resta **1/90**. [Contratto e prove](rear-triangle.md#controllo-continuo-del-singolo-fodero) · [Guida BikeCAD](https://www.bikecad.ca/problem_curves)

Per BC-008 e BC-014, il report degli ingombri aggiunge il giro completo della pedivella parametrica contro ciascun fodero basso. Una prova distingue una posa libera da una sovrapposizione dell'inviluppo durante la rotazione. BikeCAD documenta forme e quote aggiuntive di guarnitura dalla versione 21. Restano la verifica con profili misurati, bulloni, denti e il confronto diretto. Il registro resta **1/90**. [Contratto e prove](rear-triangle.md#distanze-di-studio) · [Guida BikeCAD](https://www.bikecad.ca/chainring_bolts)

BC-008 e BC-014 aggiungono il diametro esterno dichiarato di corone e pignoni al controllo di luce dal carro. Il cilindro di studio comprende i denti secondo le misure inserite. Una prova osserva la separazione dal cerchio primitivo e la sovrapposizione con l’inviluppo esterno nello stesso caso. Restano spider, bulloni, catena, profili dettagliati e confronto diretto. Il registro resta **1/90**. [Contratto e prove](drivetrain-assembly.md#diametro-esterno-per-la-luce-dal-carro) · [Riferimento BikeCAD](https://www.bikecad.ca/chainring_bolts)

BC-008 e BC-014 aggiungono le teste cilindriche lato telaio, quotate dalla faccia interna della corona. Studio e CAD seguono la fase della guarnitura. Il controllo sui foderi bassi copre il giro completo. Restano la superficie di montaggio, spider, filettature e il confronto diretto. La guida di BikeCAD documenta il controllo di teste e superfici dalla versione 21. Il registro resta **1/90**. [Contratto e prove](drivetrain-assembly.md#teste-dei-bulloni-della-corona) · [Guida BikeCAD](https://www.bikecad.ca/chainring_bolts)

## Incremento BC-020 · Sterzo remoto cargo

P82 passa a parziale nel report di implementazione. Il modello risolve separatamente asse manubrio e asse forcella, chiusura del tirante, posa della ruota e appoggio neutro delle due gomme. Studio espone pianta, laterale e configurazione scaricabile. CLI e MCP restituiscono lo stesso risultato del core. Restano telaio cargo completo in 3D, cinematica con finecorsa e collisioni e confronto diretto con BikeCAD Pro. Il registro resta **1/90**. [Contratto](bakfiets-study.md) · [Guida BikeCAD](https://www.bikecad.ca/bakfiets)

## Incremento BC-020 · Tandem a due postazioni

P83 passa a parziale nel report di implementazione. Studio, CLI e MCP calcolano due postazioni, assetto delle ruote e circuiti indipendenti di sincronizzazione e trasmissione finale. Studio mostra il profilo, il rapporto di cadenza e le linee fuori piano. Restano documento CAD tandem, più di due postazioni, interferenze e confronto diretto con BikeCAD Pro. Il registro resta **1/90**. [Contratto](tandem-study.md) · [Guida BikeCAD](https://www.bikecad.ca/tandems)

## Incremento BC-020 · Gruppo motore, gearbox e batteria

P84 passa a parziale. Studio, CLI e MCP configurano ingombri, rotazione attorno all’asse pedivelle, uscita e appoggi batteria. I punti di attacco dichiarati hanno scostamenti misurabili. La build ha verificato dimensioni, volume e riapertura dei solidi in formato SolidCraft e STEP. Restano staffe, forature, interfacce di prodotto, verifiche complete di montaggio e confronto diretto con BikeCAD Pro. Il registro resta **1/90**. [Contratto](power-unit-study.md)

## Incremento BC-021 · Colori, decal e loghi

P85 passa a parziale. Studio, CLI e MCP salvano il colore del telaio, le eccezioni per parte e le decal allineate agli assi dei tubi. La vista laterale e i relativi export 2D mostrano scritte e poligoni. Il piano CAD assegna colori ai corpi supportati. Restano effetti di verniciatura, librerie e decal su altre viste e in 3D. Le verifiche sono interne a BikeCraft. Il registro diretto resta **1/90**. [Contratto](frame-appearance.md)

## Incremento BC-021 · Template riutilizzabili

P86 passa a parziale. Studio, CLI e MCP estraggono e riapplicano progetto intero, geometria, componenti, quote del disegno, note o livrea. La geometria rispetta i blocchi e le quote del disegno conservano geometria, configurazione dei componenti e note. Studio aggiunge i template JSON per i filtri di visibilità, inclusi i dettagli delle ruote e i profili per proiezione. Studio, CLI e MCP trasferiscono anche le impostazioni salvate del manichino tra assiemi. Studio salva anche i template di tavola e cartiglio, riusabili da Studio, CLI e MCP. Il confronto laterale salva e riapplica il template fotografico con impronta del file, punti, riferimenti e opacità. Restano le prove su fotografia misurata e il confronto operativo diretto. Il registro diretto resta **1/90**. [Contratto](project-templates.md)

## Incremento BC-021 · Preferenze e tipografia

P87 passa a parziale. Studio conserva vista iniziale, griglia, testo dell’editor e valori di partenza delle tavole. Le preferenze si trasferiscono con un file JSON. Le tavole supportano due caratteri e il cartiglio italiano o inglese anche via CLI e MCP. Restano traduzione completa dell’interfaccia, temi e una scelta di caratteri e impaginazione più ampia. Il registro diretto resta **1/90**. [Contratto](studio-preferences.md)

## Incremento BC-021 · Archivio locale

P88 passa a parziale. Studio, CLI e MCP salvano e riaprono revisioni locali immutabili. La ricerca restituisce i metadati e il download permette di condividere un progetto JSON preciso. Il servizio Studio richiede il token di sessione e la lettura verifica l’impronta del contenuto. Restano pubblicazione online, link remoti, account e permessi di condivisione. Il registro diretto resta **1/90**. [Contratto](project-archive.md)

## Incremento BC-016 · Fit assistito

P65 passa a parziale. Studio, CLI e MCP confrontano e applicano quote di sella, cockpit e pedivella da rilievi o formule affini personalizzate. Il rapporto distingue misure inserite, stimate e mancanti. Le prove coprono stima e sostituzione con una misura, scarti, blocchi, applicazione e riapertura. Restano preset antropometrici e diagrammi di misura, altre quote e il confronto numerico diretto. Il confronto usa la documentazione pubblica e il registro diretto resta **1/90**. [Contratto](fit-advisor.md) · [Guida BikeCAD](https://www.bikecad.ca/fit_advisor)

Studio, CLI e MCP possono anche compilare le misure del manichino da uno schema di rilievo diretto o da formule affini personalizzate. L’anteprima mostra valori parziali e origine degli input. L’applicazione aggiorna le sole misure dello schema. Le prove leggono le lunghezze risultanti nella posa del manichino e confrontano la geometria della bici prima e dopo. P65 resta parziale per il perimetro anatomico, le altre quote e il confronto con BikeCAD Pro. Il registro resta **1/90**. [Contratto](fit-advisor.md#misure-del-manichino) · [Anatomia in BikeCAD](https://www.bikecad.ca/rider_anatomy)

## Incremento BC-016 · Postura e pedalata

P64 passa a parziale. Studio, CLI e MCP risolvono il manichino sagittale sugli appoggi del progetto. La fase e la variazione dell’inclinazione del piede seguono entrambe le pedivelle. Il giro campionato riporta intervalli di angolo e pose fuori portata. I test verificano appoggi contro l’assieme, lunghezze dei segmenti, fase, profilo ciclico e riapertura. Studio riproduce un giro con pausa e inquadratura fissa. Studio, CLI e MCP restituiscono anche le 72 pose ordinate. Restano anatomia completa, asimmetrie, interferenze e confronto diretto con BikeCAD Pro. Il registro diretto resta **1/90**. [Contratto](rider-study.md) · [Anatomia BikeCAD](https://www.bikecad.ca/rider_anatomy) · [Pedalata](https://www.bikecad.ca/pedal_stroke)

## Incremento BC-013 · Dime per tubo ovale

P50 e P51 avanzano con sorgenti diritte a sezione ellittica costante e parete variabile. Studio, CLI e MCP usano la rotazione del tubo, il perimetro dell’ellisse e le posizioni reali dei riferimenti nei file SVG, PDF e DXF. In Studio è possibile combinare la sorgente ovale con uno sterzo conico di prova. Lo sviluppo e il contatto sono verificati con un calcolo indipendente. La distinta accoppia le generatrici dei due tagli per calcolare l’intervallo locale e l’ingombro assiale. Le sgolature CAD a entrambe le estremità dell’orizzontale ovale e dell’obliquo ovale superano i controlli di volume, topologia e riapertura nativa e STEP sui casi verificati. La correzione orienta la cucitura del cilindro sottratto lontano dalla zona di contatto. Restano sorgenti rastremate o curve, altri bersagli e prova fisica. Il registro diretto resta **1/90**. [Contratto](miter-templates.md) · [Dime per tubi ovalizzati e sterzi conici](https://bikecad.ca/mitering_to_tapered_ht)

## Incremento BC-003/013 · Sterzo conico salvato

Studio, JSON e MCP conservano il diametro esterno in sommità. Vista laterale, dime, distinta e modello SolidCraft seguono il profilo salvato. Le prove verificano compatibilità con i progetti cilindrici precedenti, modifica e cancellazione della quota, corrispondenza fra dima di prova e dima da progetto e riapertura dei tagli conici su tubo tondo e ovale. Il foro è cilindrico, le sedi della serie sterzo restano fuori dal modello di studio. P50–P52 restano parziali e il registro diretto resta **1/90**. [Contratto](miter-templates.md#sterzo-conico-nel-progetto) · [Dime per sterzi conici in BikeCAD](https://bikecad.ca/mitering_to_tapered_ht)

## Incremento BC-013 · Riferimenti di pretaglio e misure sui bordi

Le dime allo sterzo indicano il diametro nominale al bordo alto e basso. Su contatto laterale continuo espongono l’angolo acuto fra asse e generatrice e il minimo campionato sulle due tracce. La distinta restituisce le distanze fra tagli sui bordi esterni alto e basso. Sono verificate le geometrie cilindrica, conica nei due versi, ovale ruotata e con contatto alla faccia terminale. P50–P52 restano parziali. Il registro di confronto diretto resta **1/90**. [Contratto](miter-templates.md#riferimenti-per-il-pretaglio-allo-sterzo) · [Funzioni BikeCAD documentate](https://bikecad.ca/mitering_to_tapered_ht)

## Incremento BC-013 · Sorgente tonda a conicità lineare

Studio, CLI e MCP sviluppano le dime 1:1 a settore per una sorgente tonda diritta a conicità lineare. La distinta accoppia le generatrici anche con diametri diversi alle estremità. Il CAD verifica la riapertura di un tubo rastremato con entrambi i tagli. Le prove numeriche coprono sviluppo, inversione del grezzo, parete variabile e scala. P50–P52 restano parziali e il confronto diretto resta **1/90**. [Contratto](miter-templates.md#dima-per-un-tubo-tondo-rastremato)

## Incremento BC-008/013 · Dime dei foderi

Studio, CLI e MCP sviluppano le quattro giunzioni anteriori dei foderi dichiarati e le riportano separatamente in distinta. Le prove verificano orientazione tridimensionale, simmetria, cilindri finiti e tratto rettilineo prima di una curva. I quattro tagli si applicano anche al CAD. Le prove verificano volume, superficie, separazione dei corpi e riapertura nativa e STEP. Restano i tagli ai forcellini. P50–P52 restano parziali e il registro di confronto diretto è **1/90**. [Contratto](miter-templates.md#dime-dei-foderi-del-carro) · [Funzioni BikeCAD documentate](https://www.bikecad.ca/miter_templates_at_motor_mount)

Le quattro estremità lato forcellino hanno ora dime SVG, PDF e DXF se sono dichiarati i cilindri d’innesto misurati. Studio, CLI e MCP condividono il calcolo. La distinta abbina i due tagli per i foderi diritti. Restano settori di flangia reali, taglio CAD e CNC al forcellino, accoppiamento delle dime sui foderi curvi e prova fisica. P50–P52 restano parziali, con **1/90** confronti diretti verificati. [Dime lato forcellino](miter-templates.md#dime-lato-forcellino)

Il settore di flangia si può dichiarare per ogni fodero, con cilindro e orientamento indipendenti. Il controllo angolare continuo blocca il download e le quote fra i tagli se l’impronta supera il settore, anche quando tutti i punti campionati sembrano rientrarvi. Restano la rappresentazione del solido della flangia e dei suoi bordi, taglio CAD e CNC, e verifica fisica. P50–P52 restano parziali e la parità diretta resta **1/90**. [Contratto](miter-templates.md#dime-lato-forcellino) · [Perimetro documentato da BikeCAD](https://www.bikecad.ca/miter_templates_at_motor_mount)

Anche la larghezza della flangia è controllata sull’impronta continua. Il test colloca il limite fra il minimo campionato e un punto del profilo calcolato in modo indipendente. La dima e le quote fra i tagli vengono sospese anche con tutte le generatrici campionate valide. P50–P52 restano parziali e la parità diretta è **1/90**. [Contratto](miter-templates.md#dime-lato-forcellino)

La generazione 3D produce flange a settore e anelli quando lo spessore radiale è dichiarato per il fodero. I solidi restano separati dalle piastre e dai foderi. La verifica controlla volume, ingombro, chiusura e riapertura nativa e STEP. Raccordi, unione, taglio al forcellino, CNC e prova fisica restano aperti. P50–P52 rimangono parziali e il confronto diretto resta **1/90**. [Modello e limiti](miter-templates.md#dime-lato-forcellino)

Le quattro sgolature al forcellino si possono applicare nel modello CAD, anche insieme al taglio anteriore sullo stesso fodero. Il compilatore confronta gli intervalli di taglio e controlla il tratto curvo oltre la zona interessata. La verifica riapre nativo e STEP e confronta volume, superfici e identità dei componenti. Restano unione alla piastra, raccordi, CNC e prova fisica. P50–P52 restano parziali e la parità diretta resta **1/90**. [Contratto e limiti](miter-templates.md#dime-lato-forcellino)

## Incremento BC-022 · Controlli geometrici UCI

P89 passa a parziale. Studio, CLI e MCP confrontano 16 quote con un profilo UCI strada, partenza in gruppo, edizione E0226. Il rapporto distingue il modello, i dati dichiarati e le misure mancanti. Restano altre discipline ed edizioni, dime, deroghe e verifiche di omologazione. Il registro diretto resta **1/90**. [Contratto](uci-checks.md)

## Incremento BC-022 · Sgolature CNC

P90 passa a parziale. Studio, CLI e MCP generano il tracciato compensato e il programma per il backplot LinuxCNC X/A di una singola estremità tonda. Le prove controllano chiusura della traccia, coordinate, avanzamenti, coerenza nativo–WASM e recupero da una corsa insufficiente in Studio. Restano lavorazione di entrambe le estremità, configurazioni macchina più ampie, utensile e forature, prova sul controller e confronto diretto con BikeCAD Pro. Il registro diretto resta **1/90**. [Contratto](miter-cnc.md) · [Guida BikeCAD](https://www.bikecad.ca/cnc)

Il backplot include ora le otto estremità dei foderi dichiarati e può generare due programmi separati sullo stesso riferimento X/A per un tubo diritto. Le prove verificano origini opposte, cucitura, corse, rifiuto dei foderi curvi in coppia ed export dei due file. Configurazione reale, forature, Z e controller restano aperti. P90 resta parziale e il registro diretto è **1/90**. [Contratto](miter-cnc.md#entrambe-le-estremità)

Il backplot P90 include la foratura nominale degli attacchi di un orizzontale o obliquo tondo e diritto. Studio, CLI e MCP esportano X/A nello stesso riferimento delle sgolature e un file separato con Z dichiarata. I controlli coprono sovrapposizione dei fori, distanza dai contorni campionati e profondità per una sola parete. Restano l’attrezzaggio reale, i cicli macchina, il controller e il confronto diretto con BikeCAD Pro. P90 resta parziale e il registro diretto resta **1/90**. [Contratto](miter-cnc.md#foratura-degli-attacchi)

## Incremento BC-012 · Distanza ruota–piantone

**Operazione prima assente, ora implementata nel perimetro descritto; nessuna nuova equivalenza numerica BikeCAD dichiarata.** Il carro può essere pilotato dalla distanza minima laterale fra gomma circolare e piantone/BB, inclusi i raccordi del piantone. Il contorno usa rette, archi concentrici e tappi piani, con testimoni della distanza; il solver conserva un ramo posteriore monotono. La quota è disponibile in Studio, CLI e MCP. [Contratto, fonti e limiti](rear-wheel-gap.md).

P41, P42 e P44 possono ora pilotare insieme distanza ruota–piantone e altezza BB o altezza minima dell’asse pedale. Il calcolo verifica il contorno nominale con raggi ruota disuguali, respinge soluzioni assenti o ambigue e conserva i target negli edit Studio, CLI e MCP. In quell’incremento la prova riguardava i tubi tondi a diametro costante. Il registro diretto resta **1/90**. [Contratto](rear-wheel-gap.md#distanza-e-altezza-da-terra)

Le prove indipendenti coprono piantone rettilineo, BB limitante, minimo interno a un arco, tappi piani, porzione tagliata/invertita, parete variabile, due curve, sovrapposizione, ramo non supportato, target irraggiungibile e blocchi. Il percorso MCP reale verifica scoperta, modifica, errore e recupero, ruota montata e riapertura. [Dominio](../../tests/test_rear_gap_domain.py) · [CLI/MCP](../../tests/test_rear_gap_channels.py).

Verifiche locali: **533 test Python passati, 28 saltati e una vecchia aspettativa da adeguare** nella suite completa con integrazione Rust. L'aspettativa assumeva che tutti i valori di `controls` fossero scalari: il nuovo dettaglio contiene anche i testimoni. Dopo aver confrontato separatamente numeri e dettaglio strutturato, i moduli MCP e gap passano **19 test**. Nessun codice del prodotto è stato modificato per correggere questa aspettativa. Passano inoltre **24 test Rust core e 2 di presentazione**, formattazione e Clippy, **121 casi WASM e 64 anteprime**, smoke Studio desktop/390 px/reflow e zoom browser reale 200% con tastiera (1440×913 → 720×456, DPR 1 → 2). Screen reader e nuova build CAD non sono stati verificati in questo incremento; il compilatore CAD non cambia. La revisione ha uniformato il controllo di diametro costante fra Python e Rust con una regressione sul limite numerico.

P44 estende la distanza laterale ai piantoni ovali e rettangolari e alle sezioni rastremate, anche sulle pieghe. La proiezione usa la rotazione della sezione e la porzione realmente tagliata del grezzo. Le prove includono un ovale curvo confrontato con un campionamento indipendente, e la combinazione con le altezze P41 e P42. Studio espone il limite di 0,01 mm quando il contorno richiede approssimazione. Il registro diretto resta **1/90**. [Contratto e limiti](rear-wheel-gap.md)

P44 include la sezione aero a goccia con proiezioni diverse sui due lati. La transizione fra dorso e punta è verificata con testimoni analitici e il profilo curvo con un campionamento indipendente. Il registro diretto resta **1/90**. [Contratto](rear-wheel-gap.md)

P44 mantiene ora il target anche con BB drop fisso negli edit senza una quota esplicita. Le prove comprendono profilo del piantone in Studio, pneumatico montato da CLI e MCP e rifiuto di uno spostamento diretto dell’asse finché il gap pilota il carro. Il registro diretto resta **1/90**. [Persistenza e limiti](rear-wheel-gap.md)

BC-012 aggiunge il controllo asse–piantone insieme al carro diretto o orizzontale. I test verificano offset di entrambi i segni, persistenza e blocchi. Il riferimento perpendicolare e il piantone standard delimitano l’incremento. La quota asse–piantone convive con l’altezza radiale della sella e con le coordinate XY di sella o morsetto, con test sul riferimento a piena estensione. Con XY la combinazione richiede un riferimento anteriore indipendente dal piantone e dalla sella. Il registro diretto resta **1/90**. [Contratto](rear-wheel-gap.md#asse-posteriorepiantone) · [Documentazione Pro](https://www.bikecad.ca/rear_end_geo)

BC-012 resta **parziale e aperta** per le geometrie fuori dal ramo posteriore e i vincoli associativi generali.

## Incremento BC-012/016 · Posizione sella pilotante

Prima i riferimenti sella e morsetto erano solo risultati. Ora altezza, coordinate sella o coordinate morsetto possono essere obiettivi persistenti; il riferimento sella può essere spostato in coordinate locali. I target a piena estensione, l'angolo di corda derivato nei modi a coordinate e i blocchi sono condivisi da Studio, CLI e MCP. [Contratto](seating-assembly.md#quote-pilotanti-persistenti) · [Test dominio](../../tests/test_saddle_controls.py) · [CLI/MCP](../../tests/test_saddle_control_channels.py).

Sono state viste le tre opzioni in BikeCAD Pro 20.1 (modello mostrato: 718,0 mm in modo altezza, angolo indicato 74°). L'ispezione non ha prodotto una variazione confermata delle quote né una fixture equivalente per confrontare le pose. Le fonti ufficiali descrivono la semantica, con convenzioni del riferimento predefinito e dell'angolo diverse da BikeCraft. [Posizionamento](https://www.bikecad.ca/saddle_position) · [Altezza](https://www.bikecad.ca/saddle_height) · [Riferimento](https://www.bikecad.ca/saddle_reference_point). **Nessuna nuova equivalenza verificata nel registro P45–P48; il 30% resta da raggiungere.**

Verifica interna: **545 test Python passati**, 28 integrazioni opzionali saltate, **25 test core Rust e 2 di presentazione**, formattazione e Clippy, **130 casi WASM e 76 anteprime**. Include tubo custom con due pieghe, altezza persistente, compressione separata, scorrimento su guide, cambio di modalità, blocchi e richieste incompatibili. Smoke desktop/mobile e tastiera con zoom reale 200% passati; screen reader e nuova build CAD non provati in questo incremento. [Prove UX](studio-ux.md#contratto-bc-012--posizione-sella-pilotante). I test numerici interni non sono confronti Pro.

## Incremento BC-012 · Altezza minima asse pedale

Studio, CLI e MCP possono usare l’altezza minima dell’asse pedale per determinare la posizione del BB. La quota si mantiene quando cambiano pneumatici o lunghezza pedivella, considerando l’assetto a terra e i blocchi. [Contratto](ground-metrics.md#altezza-minima-asse-pedale) · [Prove](../../tests/test_pedal_axle_height.py).

Verificati i casi con raggi ruota diversi, cambio pedivella, blocchi e quote concorrenti in Python e Rust, le chiamate MCP reali e il controllo in Studio. Il confronto fra i motori BikeCraft copre 133 casi WASM e 80 anteprime. La funzione è documentata da BikeCAD Pro 23.2. **P42 resta da confrontare direttamente con Pro**. [Definizione](https://www.bikecad.ca/pedal_axle_height) · [Versione 23.2](https://www.bikecad.ca/version_23).

## Incremento BC-012 · Coordinate manubrio dal BB

Studio, CLI e MCP ora pilotano l’avantreno dal centro del morsetto manubrio con X e Z rispetto al BB. Le quote persistono al variare dell’attacco, degli spessori e dell’angolo sterzo. Le prove coprono anche blocchi, riapertura e modifiche concorrenti a sella e altezza minima asse pedale. Il comportamento di mantenimento è descritto nella guida pubblica. Restano da verificare in Pro il riferimento esatto e le misure con gli stessi dati. **P38 resta aperto nel registro dei confronti diretti.** [Guida BikeCAD](https://www.bikecad.ca/toptube_frontcenter) · [Contratto](parametric-components.md#coordinate-pilotanti-del-manubrio) · [Prove](../../tests/test_handlebar_controls.py).

## Incremento BC-012 · Distanze dirette al manubrio

P39 passa da assente a pilotante in BikeCraft, in Studio, CLI e MCP. Le prove usano distanze geometriche indipendenti, cambio dell’attacco e del riferimento sella, piantone con due pieghe, blocchi, riapertura, compressione del reggisella e target incompatibili. Il confronto interno comprende 139 casi WASM e 92 anteprime. BikeCAD documenta il modo dalla versione 16. Restano da confrontare direttamente con Pro i riferimenti, il ramo della soluzione e i risultati numerici. **P39 resta aperto nel registro dei confronti diretti.** [Guida BikeCAD](https://www.bikecad.ca/front_end_6_ways) · [Contratto](parametric-components.md#distanze-pilotanti-sellamanubrio-e-bbmanubrio) · [Prove](../../tests/test_handlebar_controls.py).

## Incremento BC-012 · Distanza e angolo BB–mani

P40 passa da assente a pilotante in Studio, CLI e MCP. La posizione è misurata in vista laterale. Le prese del drop e delle manopole usano il modello generico del manubrio. Le correzioni locali seguono i suoi assi allineati al telaio. Verificati cambio presa e attacco, correzioni, sella pilotante, blocchi, riapertura e input incompatibili. Il confronto interno include 142 casi WASM e 98 anteprime. BikeCAD documenta la funzione dalla versione 16. Restano da confrontare i riferimenti, le correzioni con manubrio ruotato e i risultati numerici. **P40 resta aperto nel registro diretto.** [Guida BikeCAD](https://www.bikecad.ca/hand_position) · [Contratto](parametric-components.md#distanza-e-angolo-bbmani) · [Prove](../../tests/test_handlebar_controls.py).

## Incremento BC-014 · Freni a disco di studio

P57 ha ora rotori, pinze, adattatori di ingombro, interassi nominali e posa parametrica su ciascuna ruota. La prova indipendente verifica le quote e lo spostamento con slider. La prova SolidCraft misura gli 11 corpi freno del caso con due dischi, riapre il progetto nativo e lo STEP. Il confronto fra i motori BikeCraft copre 145 casi WASM e 104 anteprime. La verifica di montaggio completo e il confronto diretto con Pro restano aperti. **P57 resta da verificare nel registro diretto.** [Contratto](disc-brake-assembly.md) · [Guida BikeCAD](https://www.bikecad.ca/disc_brakes).

## Incremento BC-014 · Dimensionamento di catena e cinghia

P56 ha ora conteggio pari di maglie, coppie aggiuntive e inversione dell’interasse per monomarcia e cinghia. Studio, CLI e MCP usano le stesse dentature e la corsa modellata. Le prove indipendenti coprono due dentature uguali, scelta delle maggiori, disallineamento, slider, candidati fuori corsa e salvataggio. Il confronto interno conta 149 casi WASM e 107 anteprime. Restano da confrontare direttamente il percorso del deragliatore, la convenzione delle maglie e i risultati numerici Pro. **P56 resta aperto nel registro diretto.** [Contratto](drivetrain-assembly.md#dimensionamento-di-catena-e-cinghia) · [Guida BikeCAD](https://www.bikecad.ca/chain_or_belt_drive).

## Incremento BC-014 · Deragliatore posteriore di studio

P55 passa da assente a parziale. In Studio, CLI e MCP si configurano due pulegge e una gabbia generica. La posa segue il pignone e l’asse effettivo. Il percorso teorico della marcia è disponibile nelle proiezioni, mentre pulegge e gabbia sono corpi di studio nel CAD. Le prove coprono quote indipendenti, tangenti, selezione, posa non risolvibile, SVG, inventario masse e JSON. Il confronto interno copre 153 casi WASM e 113 anteprime. SolidCraft ha verificato ingombri e volumi dei tre corpi, con riapertura nativa e STEP. Il deragliatore anteriore, la cinematica del cambio, l’interfaccia del forcellino e il montaggio restano aperti. **P55 resta da verificare nel registro diretto.** [Contratto](drivetrain-assembly.md#deragliatore-posteriore-di-studio) · [Guida BikeCAD](https://www.bikecad.ca/chain_or_belt_drive).

## Incremento BC-014 · Deragliatore anteriore di studio

P55 estende la configurazione a tre famiglie di attacco anteriore, con altezza indipendente e gabbia opzionale. In Studio, CLI e MCP la gabbia segue la corona attiva in due modi di posa. Il collarino si basa sul piantone risolto e viene omesso sui profili incompatibili nel modello. Le prove includono cilindro diritto, piega, tubo tondo custom, ovale e rastremato. SolidCraft ha verificato ingombri e volumi nei tre montaggi, con riapertura nativa e STEP. **P55 rimane parziale e da verificare direttamente.** Restano geometrie di prodotto, attuazione e interfacce complete. [Contratto e prove](drivetrain-assembly.md#deragliatore-anteriore-di-studio) · [Guida BikeCAD](https://www.bikecad.ca/front_derailleur).

## Incremento BC-014 · Freni a pattino

P58 comprende attacco a foro centrale o due perni, pattini allineati al profilo generico del cerchio e portata radiale. È possibile avere disco e pattino su ruote diverse. I test indipendenti coprono assi e larghezze, variazione di BSD, perni inclinati, sporgenza, cambio tipo e JSON. SolidCraft ha verificato 11 corpi di studio con riapertura nativa e STEP. Il confronto interno copre 160 casi WASM e 125 anteprime. Il freno posteriore centrale può seguire il foro di uno dei due ponticelli. Con misure dichiarate di perno e dado, lo studio calcola giochi, presa e margine sul fondo cieco. I diametri e le lunghezze dichiarati generano inoltre un perno nominale e un dado passante o cieco come corpi separati. Restano interfacce di forcella, cinematica, filettatura e verifica sul componente reale. **P58 resta parziale e da confrontare direttamente con BikeCAD.** [Contratto e prove](disc-brake-assembly.md#freni-a-pattino) · [Guida ai perni](https://bikecad.ca/canti_bosses).

## Incremento BC-014 · Pedali, scarpe e tacchette

P59 include pose separate del piede, piattaforma o aggancio, quote punta/tallone, inclinazione, rotazione e offset laterale. I datumi seguono la fase delle pedivelle. Verificati Studio, CLI e MCP, geometria Python/nativo/WASM su 163 casi e 129 anteprime, e riapertura SolidCraft e STEP di due scarpe e una tacchetta. Il profilo rappresenta un ingombro generico. Restano ritenzione, geometrie commerciali, toe overlap e confronto diretto. **P59 resta parziale nel confronto con Pro.** [Contratto e prove](drivetrain-assembly.md#pedali-scarpe-e-tacchette) · [Guida BikeCAD](https://www.bikecad.ca/cleat_position).

## Incremento BC-010 · Sterzata e distanza scarpa–pneumatico

P27 e P28 hanno una prima implementazione di studio. Le prove verificano la rotazione rigida e un punto della scarpa dentro il solido di rivoluzione dello pneumatico. La scansione dichiara limiti spaziali e angolari. La classe indeterminata rimane disponibile se i limiti attraversano lo zero. Restano misura ISO, profili reali, parafanghi, variazione della fase, altri componenti e confronto numerico diretto con Pro. Il registro diretto non cambia. [Contratto e prove](steering-study.md) · [Guida BikeCAD](https://www.bikecad.ca/toe_overlap).

## Incremento BC-010 · Corona, pneumatico e tubo obliquo

P29 passa da assente a parziale nell’implementazione BikeCraft. Lo studio calcola intervalli su pose rigide fino a ±110° e distingue una corona generica mancante da un risultato indeterminato. I test controllano la transizione separazione–sovrapposizione sul preset strada e l’invarianza della coppia corona–pneumatico. Restano forma reale della corona, sospensione, altri componenti e confronto diretto con Pro. **Il registro rimane a 1/90.** [Contratto e prove](steering-study.md) · [Guida BikeCAD](https://www.bikecad.ca/fork_crown_clearance).

## Incremento BC-010 · Inclinazione e luce a terra

P30 ha ora una capacità di studio. BikeCraft risolve il piano tangente a entrambe le gomme, anche con profili diversi, e trova il primo contatto delle pedivelle o dei pedali fino a 80°. Le prove verificano la tangenza con pneumatici diversi, la simmetria e il cambio di segno della distanza al contatto. La fase può essere quella del progetto o quella con pedivella interna in basso. L’implementazione usa ingombri generici e il confronto numerico diretto con Pro è ancora da eseguire. **Il registro resta a 1/90.** [Contratto e prove](lean-study.md) · [Guida BikeCAD](https://www.bikecad.ca/lean_angle).

Lo studio della sterzata in CLI e MCP include anche sfere delle mani e capsule delle leve dichiarate, a confronto con le borracce montate su parti fisse del telaio. I risultati separano le pose campionate dai limiti sull'intervallo. La verifica riguarda l'implementazione BikeCraft e lascia invariati P27–P30 e il registro diretto. [Contratto e prove](steering-study.md#mani-leve-e-borracce-sul-telaio)

## Incremento BC-011 · Boss, gabbie e borracce

P31 passa da assente a parziale nella copertura BikeCraft. Gli attacchi da una a tre viti si quotano da entrambe le estremità e seguono la sezione locale del tubo. Una gabbia generica richiede allineamento della serie di boss. Le prove coprono stazioni sui tubi curvi e rastremati, compatibilità geometrica di studio, persistenza e SolidCraft/STEP. I componenti commerciali, gli altri supporti e il confronto diretto con Pro restano aperti. **Il registro resta a 1/90.** [Contratto](accessory-mounts.md) · [Guida BikeCAD](https://bikecad.ca/waterbottles).

## Incremento BC-011 · Parafanghi e aste

P32 è parziale nella copertura BikeCraft. I gusci anteriore e posteriore seguono le rispettive ruote oppure conservano il raggio interno impostato. Il confronto di sezione misura la luce minima dalla gomma e rileva il contatto con i bordi anche con luce positiva sopra il battistrada. Studio, CLI e MCP configurano arco, profilo e aste nominali. Le prove includono ingombro, volume e riapertura SolidCraft/STEP. Restano pompa, portapacchi, verifica del montaggio e confronto numerico diretto. **Il registro resta a 1/90.** [Contratto e prove](fenders.md) · [Guida BikeCAD](https://www.bikecad.ca/fenders).

## Incremento BC-011 · Pompa da telaio

P32 resta parziale e aggiunge la pompa. L’ancoraggio segue orizzontale, obliquo o piantone. Studio, CLI e MCP consentono di scegliere posa e compressione e verificare l’intera corsa contro il tubo. Il modello esporta la posa montata in SolidCraft e STEP. Restano portapacchi, supporti reali, altre interferenze, modelli commerciali e confronto diretto. **Il registro resta a 1/90.** [Contratto e prove](frame-pump.md) · [Guida BikeCAD](https://bikecad.ca/pump).

## Aggiornamento a ogni PR

Per ogni cambiamento funzionale o di migrazione, indicare nella PR gli ID e le operazioni interessate, stato prima/dopo, versione e fonte BikeCAD, interfaccia e classe di bici, prova ripetibile e risultato, limiti e gap rimasti. Aggiornare questo rapporto e la matrice quando cambia lo stato; se la PR non cambia la parità, dichiarare esplicitamente **nessun delta funzionale** e riportare comunque la verifica tecnica pertinente. Non promuovere una famiglia intera sulla base di una singola fixture. Registrare come non verificato ciò che non è stato eseguito; una prova fallita o mancante non è una prova di equivalenza.

## Incremento BC-011 · Portapacchi posteriore

P32 aggiunge un portapacchi posteriore di studio con piattaforma, quattro aste e riferimenti indipendenti per ruota, forcellini e foderi. Studio, CLI e MCP configurano l’assieme e riportano separatamente gli intervalli di luce da gomma e guscio del parafango. Le prove includono il movimento del cursore, il centro nominale dell’attacco nella cava dell’asse e la riapertura SolidCraft/STEP. Restano montaggi reali, altri ingombri, carichi, varianti anteriori e confronto diretto. **Il registro resta a 1/90.** [Contratto e prove](rear-rack.md) · [Riferimento BikeCAD](https://www.bikecad.ca/node/125566)

## Incremento BC-011 · Guide e percorsi cavo

P33 aggiunge guide esterne, fermaguaina, asole e percorsi quotabili in Studio, CLI e MCP. Le curve ai punti liberi usano archi tangenti e indicano quando il raggio non entra. Il CAD comprende guide generiche e aperture su una parete dei tubi tondi standard obliquo e orizzontale. Restano aperture sugli altri tubi, verifica delle interferenze e confronto diretto. **Il registro resta a 1/90.** [Contratto e prove](cable-routing.md) · [Guida BikeCAD](https://www.bikecad.ca/cable_guides)

## Incremento BC-011 · Borse e carichi

P34 aggiunge la borsa nel triangolo e il carico sulla piattaforma posteriore. La borsa può seguire il telaio o conservare una sagoma personalizzata. Il controllo usa intervalli di luce da tubi, borracce, gomma e guscio del parafango secondo l’ingombro scelto. Studio, CLI e MCP condividono il modello, con solidi di studio in SolidCraft e STEP. Restano borse laterali, altre interferenze, deformazione, fissaggio e confronto diretto. **Il registro resta a 1/90.** [Contratto e prove](cargo-envelopes.md)

## Incremento BC-011 · Borse laterali

P34 aggiunge borse indipendenti sui due lati del portapacchi. Il controllo statico distingue gomma, parafango e carico sulla piattaforma. La prova sul giro di pedale usa l’ingombro della scarpa configurata con assetto fisso e un limite per gli intervalli fra pose. Restano fissaggi, tessuti deformabili, movimento effettivo del piede e confronto diretto. **Il registro resta a 1/90.** [Contratto e prove](cargo-envelopes.md)

## Incremento BC-004 · Importazione BCAD offline

P07 è parziale. Studio, CLI e MCP leggono quote telaio selezionate dal BCAD con anteprima, provenienza e assunzioni esplicite. Il campione pubblico elaborato dichiara versione 15.0 e la fixture ridotta attraversa i risolutori. Restano fedeltà del modello completo e confronto riproducibile con un’edizione Pro identificata. **Il registro resta a 1/90.** [Contratto e prove](bcad-import.md)


## Incremento BC-013 · Sgolature e dime

P50 e P51 sono parziali. BikeCraft calcola le tracce interne ed esterne per tre giunzioni con tubo sorgente diritto a diametro costante. Lo studio usa il bersaglio finito e distingue il contatto sul bordo. La dima SVG include il riferimento da 100 mm. Restano le prove di taglio e stampa in officina e un confronto riproducibile con Pro. **Il registro resta a 1/90.** [Contratto](miter-templates.md)


### Tagli CAD verificati

Le tre giunzioni di studio si possono ora applicare come tagli opzionali ai singoli corpi. Il modello nativo e lo STEP riaperti verificano volumi, corpi separati e superfici cilindriche. P50 e P51 restano parziali. Il registro di parità diretta resta a **1/90**. [Prove e limiti](miter-templates.md#tagli-opzionali-nel-modello-cad)


### Export delle dime

PDF vettoriale a fogli sovrapposti e DXF metrico a layer condividono i contorni con l’SVG. La scala dei file è stata verificata con un lettore PDF indipendente e con l’import DXF in SolidCraft. Restano la verifica fisica e il confronto con un caso BikeCAD Pro identificato. P50 e P51 restano parziali nel registro di parità diretta, a **1/90**. [Prove e limiti](miter-templates.md#formati-di-officina)


### Attrezzaggio e distinta

Studio, CLI e MCP esportano coordinate e quote della dima generica, con origine, inclinazione e appoggi configurabili. La distinta distingue grezzi, rifili, corde, lunghezze sviluppate e profili campionati disponibili. Restano prove su fixture fisica, adattatori commerciali e sgolature rimanenti. P50 e P52 sono parziali e il registro della parità diretta resta a **1/90**. [Contratto e prove](workshop-report.md)


## Incremento BC-013 · Giunto dell’orizzontale sul piantone

Il risalto sposta il giunto lungo il tratto rettilineo superiore e conserva il riferimento del reggisella. Studio, CLI e MCP calcolano le dime della quarta giunzione, le relative quote d’attrezzaggio e le lunghezze tra due tagli quando il contatto è completo. L’offset è una misura sulla linea d’asse. Restano il risalto misurato sul bordo, i profili non circolari e le prove fisiche. P50, P51 e P52 restano parziali. Il registro di parità diretta resta a **1/90**. [Contratto e limiti](miter-templates.md#risalto-del-piantone)

## Incremento BC-013 · Sgolatura composta dell’obliquo

BikeCraft sviluppa e può applicare il profilo sul movimento e sul tratto rettilineo inferiore del piantone. Una prova indipendente integra il volume dell’unione, compresa la zona comune che va contata una volta. La distinta usa il profilo composto per l’estremità inferiore. P50, P51 e P52 restano parziali per sezioni, giunzioni e prove fisiche fuori perimetro. Il registro di parità diretta resta a **1/90**. [Contratto e limiti](miter-templates.md#sgolatura-composta-al-movimento-e-al-piantone)

## Incremento BC-017 · Quote e note laterali

P67 e P69 restano parziali. Studio, CLI e MCP supportano quote lineari, angolari e note nella vista laterale, con riferimenti di modello e punti fissi. Il documento conserva i dati e l’SVG laterale include le quote risolte. Sono aperti altre viste, cartigli, scala fisica, PDF e confronti diretti con Pro. Il registro di parità diretta resta a **1/90**. [Contratto e prove](drawing-annotations.md)

## Incremento BC-017 · Cartiglio e scala della tavola SVG

P68 e P69 restano parziali. Studio, CLI e MCP impaginano la vista su A4, A3 o Letter, con scala effettiva, unità delle quote, cartiglio, impronta della revisione e controllo da 50 mm. Le verifiche riguardano le dimensioni fisiche dell’SVG e la concordanza nativo–WebAssembly. Restano PDF, tavole multiprogetto, personalizzazione estesa e stampa fisica. Il registro di parità diretta resta **1/90**. [Contratto](drawing-sheet.md)

## Incremento BC-017 · PDF vettoriale multiprogetto

P70 passa a parziale nel report di implementazione. Studio, CLI e MCP esportano una tavola oppure un PDF con pagine ordinate di progetti diversi. Poppler ha verificato formato misto A4 e Letter, revisioni distinte, testo selezionabile, font incorporato e assenza di immagini raster nel caso provato. Il PDF nativo e quello WASM coincidono sul caso di regressione. Restano stampa fisica e confronto diretto con BikeCAD Pro. Il registro diretto resta a **1/90**. [Contratto](drawing-sheet.md#pdf-vettoriale)

## Incremento BC-017 · Immagini di viste e tavole

P71 passa a parziale nel report di implementazione. Studio offre disegno intero o inquadratura corrente, anche ridimensionata. Studio, CLI e MCP esportano PNG, JPG e BMP del disegno o di una tavola con scala, cartiglio e densità da 72 a 300 dpi. Un lettore indipendente ha aperto tutti e tre i file A3 di prova e verificato 4.961 × 3.508 px a 300 dpi. Il caso di regressione per ogni formato coincide tra nativo e WASM. La verifica diretta con BikeCAD Pro e la stampa fisica restano aperte. Il registro diretto resta a **1/90**. [Contratto](drawing-sheet.md#png-jpg-e-bmp) · [Guida BikeCAD](https://bikecad.ca/saving_bitmaps)

BC-017 include anche il DXF metrico della vista completa in Studio, CLI e MCP. Le prove controllano geometria e scala dai gruppi del file, con riscontro in SolidCraft. Il DXF descrive i contorni del disegno e conserva la revisione. I confronti con BikeCAD Pro rimangono nel registro separato. [Contratto e prove](drawing-sheet.md#dxf-11-per-cad)

## Incremento BC-017 · Esportazione in blocco di tavole separate

P72 passa a parziale nel report di implementazione. Studio e CLI leggono una cartella locale di progetti. Studio, CLI e MCP producono un archivio con una tavola SVG o PDF per elemento, nomi distinti e indice delle revisioni. La selezione è limitata a 20 tavole. BikeCAD Pro documenta la scrittura di file separati nella cartella sorgente. BikeCraft consegna un archivio da estrarre. La prova diretta resta aperta e il registro resta a **1/90**. [Contratto](drawing-sheet.md#esportazione-in-blocco) · [Guida BikeCAD](https://www.bikecad.ca/bulk_export)

## Incremento BC-017 · Tabella di costruzione CSV

P73 passa a parziale nel report di implementazione. Studio, CLI e MCP esportano una riga per progetto con revisione e quote selezionabili. L’interasse e l’angolo sterzo distinguono sistema del telaio e assetto a terra. La tabella BikeCraft espone le quote di geometria, forcella, ruote e assetto elencate nel contratto. Verificati il confronto fra Strada, Gravel e un assieme, le revisioni delle tavole, i documenti precedenti, i valori mancanti, l’ordine delle colonne, la protezione delle formule e un caso nativo da 1.000 progetti. La verifica diretta con Pro e il confronto con il suo catalogo completo di campi restano aperti. Il registro diretto resta a **1/90**. [Contratto](construction-table.md) · [Guida BikeCAD](https://www.bikecad.ca/tabulate)

## Incremento BC-017 · Confronto laterale e fotografia calibrata

P74 passa a parziale nel report di implementazione. Studio fissa o importa una revisione, allinea due viste laterali su un datum comune e mostra differenze di quota e revisioni. Una fotografia locale si allinea con due coppie di punti. CLI e MCP espongono la sovrapposizione di due progetti e la matrice di calibrazione. Le differenze di quota si esportano da Studio, CLI e MCP in un CSV con le due revisioni, il datum e le unità. Verificati allineamento sull’asse posteriore, SVG, coordinate e rotazione su riferimento sintetico, errori recuperabili, riapertura nella scheda e concordanza nativo/WASM. La calibrazione resta una trasformazione uniforme in 2D. Persistenza nel progetto, validazione fotografica in officina e confronto diretto con Pro restano aperti. Il registro resta a **1/90**. [Contratto](drawing-comparison.md) · [Foto in BikeCAD](https://www.bikecad.ca/import_photo)

## Incremento BC-017 · Morph geometrico in GIF

P75 passa a parziale nel report di implementazione. Studio, CLI e MCP esportano la sequenza risolta di due progetti compatibili, a scala e inquadratura comuni. Le prove verificano quote intermedie, dimensioni, tempi, ordine, ciclo e ritorno con un lettore indipendente. Il caso di regressione nativo e WASM genera lo stesso GIF. L’animazione di sterzo e rider e il confronto diretto restano aperti. Il registro BikeCAD Pro resta a **1/90**. [Contratto](drawing-morph.md)

## Incremento BC-017 · GIF delle pose di sterzo

Studio, CLI e MCP esportano le pose sterzate in pianta, con camera comune e revisione del progetto. I campioni usano gli stessi assi e limiti di clearance dello studio della sterzata. Verificati entrambi i canali del motore, file animato, angoli distinti, recupero e interfaccia. P75 resta parziale. Studio, CLI e MCP esportano la pedalata anche in GIF, con un giro a busto fisso, regolazione di tempi e dimensioni e ripetizione facoltativa. I test leggono il file, confrontano le pose con il risolutore e verificano gli stessi byte tra motore nativo e WASM. Restano busto in movimento, traslazione della bici, più giri e confronto diretto. Il registro BikeCAD Pro resta **1/90**. [GIF dello sterzo](drawing-morph.md#gif-dello-sterzo) · [GIF della pedalata](drawing-morph.md#gif-della-pedalata) · [Guida BikeCAD](https://www.bikecad.ca/animated_gif)

## Incremento BC-018 · Inquadratura e scala della vista

P78 passa a parziale nel report di implementazione. Studio adatta, ingrandisce e sposta le tre proiezioni. Il blocco conserva i pixel CSS per millimetro al variare della geometria e durante i cambi di vista, progetto e dimensione della finestra. Le prove leggono la trasformazione SVG effettiva, verificano l’ancoraggio al puntatore e distinguono l’export della vista intera dall’inquadratura corrente. Il confronto diretto con BikeCAD Pro resta aperto. Il registro resta **1/90**. [Contratto](drawing-view.md)

Per P76 e P77 le regressioni Studio coprono apertura, salvataggio JSON e riapertura, annulla/ripeti e ripristino delle quote. Le prove riguardano il formato e la cronologia di BikeCraft. Le due voci restano aperte nel registro diretto. [Prove Studio](../../scripts/studio_ux_smoke.cjs)

## Incremento BC-018 · Visibilità delle parti

P79 resta parziale nel report di implementazione. Studio filtra i componenti disegnati, quote, griglia e maniglie. Il preset Telaio e forcella agisce sul profilo attivo. Ogni ruota può essere nascosta o mostrata con tre livelli di dettaglio, compreso il solo pneumatico documentato in Pro 24. Pianta carro e cockpit possono conservare filtri indipendenti. La visibilità delle ruote è sincronizzata con l’ispettore. I filtri lasciano invariata la revisione, accompagnano l’export del disegno e si azzerano all’apertura di un progetto. Le tavole usano la geometria del progetto. Un template JSON permette di riapplicare i filtri personali in Studio. Restano altri controlli granulari e il confronto diretto con BikeCAD Pro. Il registro resta **1/90**. [Contratto](drawing-view.md#parti-visibili) · [Guida BikeCAD](https://www.bikecad.ca/display_dialog_box) · [Note Pro 24](https://bikecad.ca/version_24)

## Incremento BC-018 · Vista ausiliaria del carro

P80 resta parziale nel report di implementazione. In pianta si possono separare i filtri della proiezione da quelli della laterale. Il riepilogo e le quote sul disegno mostrano le linee catena della marcia attiva o le medie, con scarto firmato. Studio, CLI e MCP esportano lo SVG con il riferimento scelto. Restano altri controlli di posa della vista ausiliaria, la regolazione grafica dei componenti e il confronto diretto con BikeCAD Pro. Il registro resta **1/90**. [Contratto](drawing-view.md#vista-ausiliaria-del-carro) · [Guida BikeCAD](https://www.bikecad.ca/stays_auxiliary_view)

## Incremento BC-011 · Accessori STEP e accesso al piantone

CLI e MCP collocano una gabbia o un adattatore STEP fornito in uno studio CAD
separato con trasformazione rigida. Verificano impronta, unità, solido chiuso e
quote dichiarate e conservano i byte sorgente. Due solidi sintetici e due
modelli STEP pubblicati dagli autori verificano quote e volume nei file
riaperti. La prova sui modelli esistenti è locale. Accoppiamento e diritti di
redistribuzione restano verifiche distinte.
[Fonti, misure e perimetro](../harnesses/project-tasks.md#prova-locale-con-due-modelli-esistenti).

La verifica della bulloneria può includere il piantone non ospite. Sono
supportati il piantone tondo diritto e gli inviluppi conservativi dei profili
personalizzati. Il piantone standard curvo viene indicato come non valutato.
Il rapporto descrive il corridoio nominale nella posa del modello. L’accesso
fisico generale resta aperto. Il registro dei confronti diretti resta a **3/90**.

### P81 · Connettività nominale dei membri

CLI e MCP distinguono corpi modellati, collegamenti dichiarati e datum
astratti. Lo sterzo risulta isolato quando mancano entrambi i tubi principali
e torna connesso con un tubo dichiarato verso il piantone. Un tubo dichiarato
verso il solo asse posteriore lascia i due gruppi separati. Il rapporto
distingue i foderi semplificati dalle geometrie esplicite e gli offset dai
collegamenti. P81 resta parziale per le topologie e gli attacchi ancora
assenti. Il confronto diretto resta **3/90**. [Contratto e limiti](frame-topology.md#connettività-nominale)

### FreeCAD nativo, STEP e tandem step-through

P09 include ora il percorso diretto FreeCAD da Studio, CLI e MCP. Il
file nativo conserva gli elementi modificabili documentati per i profili
supportati. Lo STEP esporta i solidi e il controllo li riapre in FreeCAD
per verificare unità, validità, volume, baricentro e ingombri.
[Formati e perimetro](freecad-export.md)

P83 estende il CAD nominale a un frontale step-through con traverso e
ospiti anteriori supportati. Verificati FCStd e STEP e il download da
Studio. Restano la topologia generale e le interfacce costruttive.
P09 resta disponibile e P83 resta parziale. Il registro delle capacità
resta a **71/90** e quello dei confronti diretti Pro a **3/90**.
[Studio tandem](tandem-study.md)

### Griglie della trasmissione e grafi degli studi salvati

La revisione UX della trasmissione usa due griglie a scala fissa per corone
e pignoni, con preset indipendenti, trascinamento e alternative da tastiera.
Le dentature e la marcia attiva sono sotto il disegno; le altre regolazioni
restano nel pannello avanzato. Il contratto del documento e del server MCP
resta invariato. Le prove includono 50 → 50/42, cronologia, riapertura e
MCP stdio. Il tocco è emulato via CDP; dispositivi fisici e screen reader
non sono stati provati. Questo intervento UX non aggiunge una nuova
operazione alla matrice di parità. [Contratto](drivetrain-assembly.md#uso-da-cli-e-mcp)

I grafi nominali degli studi salvati includono ora il frontale tandem e il
telaio base bakfiets tramite lo stesso costruttore di connettività del
telaio. I membri condivisi con i sottografi precedenti sono espliciti.
Lo step-through include il traverso dichiarato e non un orizzontale assente.
I confronti CAD aggiunti verificano i piani di costruzione, non nuove
riaperture in CAD. Studio mostra il frontale tandem in un dettaglio chiuso;
il nuovo grafo base cargo è disponibile nei dati e via MCP, senza una vista
dedicata. P81, P82 e P83 restano parziali per topologie e interfacce ancora
assenti e per i limiti nominali. [Tandem](tandem-study.md) · [Bakfiets](bakfiets-study.md)

L'audit del catalogo distingue famiglie scoperte e priorità future dalle
referenze consegnate. Il catalogo comprende 26 componenti, 32 tubi e 29
fonti; le quote commerciali non diventano automaticamente modelli CAD o
prove di compatibilità. [Catalogo e limiti](../CATALOGO.md)

Il registro delle capacità resta **71/90**; i confronti diretti verificati
con BikeCAD Pro restano **3/90**. Nessun nuovo confronto BikeCAD è stato
eseguito per queste modifiche.
