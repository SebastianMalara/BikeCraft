# Libreria riutilizzabile e catalogo componenti

Questo incremento di BC-006 permette di salvare, riutilizzare e scambiare parametri di parti generiche. Le forme rimangono **modelli di ingombro**: un preset e il relativo catalogo non certificano tolleranze, compatibilità, forma commerciale o prestazioni. L'issue #6 resta aperta per le famiglie non modellate, asset vendor autorizzati montati nell'assieme e preset commerciali verificati. Nessuna nuova equivalenza numerica BikeCAD è dimostrata.

La [guida BikeCAD Pro](https://www.bikecad.ca/standard_parts_library) descrive il salvataggio e il riuso di componenti personalizzati nelle librerie. È un riferimento per il flusso, non un confronto diretto dei formati o dei risultati.

## Parti e montaggio

Il [registro delle famiglie](../../src/bikecraft/data/component_library.json) è la fonte delle parti supportate, dei campi trasferibili, delle destinazioni fisse e dei modelli di destinazione per ID. Le parti incluse sono inviluppi di studio, con quote generiche o dichiarate da fonti del produttore. Per consultare il numero corrente di famiglie, preset e destinazioni e le rispettive evidenze usare `bikecraft catalog-coverage` oppure il tool MCP `catalog_coverage`: il rapporto è derivato dal registro e non certifica compatibilità o fonti commerciali.

La famiglia `suspension_fork` aggiunge la corsa alle quote della forcella estesa.
Applicandola a una forcella già sospesa si conserva la compressione impostata;
su una forcella rigida o assente la compressione iniziale è zero. Se la corsa o
la lunghezza non consentono la posa esistente, l'applicazione è rifiutata senza
modificare il progetto. Estrazione e riapplicazione conservano la corsa, non la
compressione di installazione. `fork` mantiene il contratto storico e continua
a lasciare invariata l'eventuale sospensione. I due slot rappresentano la stessa
forcella: applicarne uno sostituisce il binding dell'altro e la proposta lo
segnala prima della conferma. Il preset è un
inviluppo generico; comportamento, compatibilità e sicurezza non sono verificati.

Un preset contiene soltanto i parametri della famiglia, non la posa dell'intera bici. Per esempio, corsa e diametro appartengono al reggisella; esposizione, inserimento e compressione installati restano nel progetto. Analogamente, posizione e inclinazione installate della sella non vengono salvate come forma della sella. Applicare un preset produce una proposta con documento, differenze e avvisi; rispetta vincoli e impostazioni di installazione. Le incompatibilità validate rifiutano la transazione. I controlli nominali non dimostrano la compatibilità generale: un asse non specificato resta sconosciuto e il rapporto lo segnala.

La famiglia `disc_rotor` applica soltanto diametro e spessore nominali (`rotor_front` o `rotor_rear`). Configurare prima un freno a disco per fornire pista e montaggio; un attacco o una pista non dichiarati dal produttore non vengono inventati. La proposta conserva queste quote del progetto e sostituisce l'eventuale binding del preset del rotore completo sulla stessa ruota. Le cinque varianti incluse sono quote pubblicate, non una verifica della forma, dell'interfaccia o della compatibilità. La ricerca, l'anteprima esplicita, la conferma e il salvataggio rimangono nel dialogo **Libreria parti**.

Il preset generico per il freno a disco contiene soltanto diametro e spessore del rotore e larghezza della pista, con evidenza assunta. Le destinazioni `brake_front` e `brake_rear` conservano angolo, standard e posizione dell’attacco, offset del rotore e adattatore già installati. Se la destinazione è vuota si usano i valori iniziali del generatore freni; un freno a pattino esistente va rimosso esplicitamente prima di applicare il preset a disco. L’estrazione conserva le evidenze pertinenti ai valori invariati. Il modello 3D resta un inviluppo generico: fissaggio del rotore, compatibilità di pinza e telaio, funzionamento e sicurezza non sono verificati. [Prove di riuso](../../tests/test_component_library.py).

Lo Studio apre «Libreria parti», mostra parti incluse e personali, consente ricerca, anteprima delle modifiche e conferma esplicita. Una parte montata si può estrarre con nome, ID e revisione; import/export JSON scambia la libreria personale. Il browser conserva la raccolta localmente quando disponibile; in caso di errore o conflitto di salvataggio avvisa e consente l'esportazione dalla scheda. Il progetto contiene una copia della revisione applicata: aggiornare la libreria non modifica automaticamente una bici salvata. L'ispettore distingue revisione corrispondente, componente modificato e generatore non supportato.

Il preset `seat_sleeve` salva lunghezza e parete di un manicotto superiore o inferiore già configurato. Conserva arretramento dal riferimento e gioco radiale; il controllo del tratto diritto, del secondo manicotto e dei vincoli avviene prima dell’applicazione. Le quote sono assunte e non garantiscono montaggio o compatibilità. [Prove](../../tests/test_component_library.py)

Il preset `stay_bridge` salva diametro e parete di un ponticello già configurato dei foderi bassi o alti. Posizione, alzata, secondo diametro, foro e sede dado restano quelli della destinazione. La geometria risultante e i vincoli vengono convalidati atomicamente; il preset è una sezione generica, senza garanzia di montaggio o costruzione. [Prove](../../tests/test_component_library.py)

Il preset `rear_dropout` trasferisce solo lunghezza, altezza e spessore delle due piastre generiche. Richiede un carro già configurato e conserva riferimenti, asse, slider, cuffie e attacchi. Il progetto viene convalidato atomicamente: piastre incompatibili con slider, fori o estremità dei foderi sono rifiutate. Il volume è generico e non certifica montaggio o compatibilità. [Prove](../../tests/test_component_library.py)

Il preset generico `frame_bag` trasferisce soltanto larghezza e distanza nominale dal telaio. Conserva sagoma personalizzata, percentuale di area automatica e spostamenti già impostati; su un telaio aperto senza sagoma esplicita viene rifiutato senza modifiche. Le quote sono assunte e descrivono un inviluppo di studio, senza verificare montaggio o compatibilità commerciale. [Prove](../../tests/test_component_library.py)

Il preset generico `frame_pump` conserva lunghezza estesa, corsa e diametro del corpo come valori di studio con evidenza assunta. La destinazione mantiene tubo, riferimento, distanza, orientamento, offset e compressione già installati. Se la corsa proposta non ammette la compressione esistente, l'applicazione viene rifiutata senza modificare il progetto. Per una destinazione vuota vengono dichiarate le ipotesi iniziali di installazione. Il percorso `component.extract` conserva le evidenze dei valori invariati; modificando una quota, la relativa evidenza torna assunta. Le superfici sono inviluppi generici: fissaggio, funzionamento e compatibilità con una pompa reale non sono verificati.

Il preset generico `fender` salva ampiezza dell’arco, larghezza interna, profondità dei bordi e spessore. Le destinazioni `fender_front` e `fender_rear` mantengono inizio dell’arco, luce o raggio fisso, asta e relativi attacchi; il parafango opposto resta invariato. Se l’arco proposto non raggiunge l’asta esistente, l’applicazione viene rifiutata senza modificare il progetto. Una destinazione vuota usa le ipotesi iniziali del generatore. Le quote sono assunte: fissaggio e compatibilità con un componente reale non sono verificati. [Prove](../../tests/test_component_library.py)

Il preset generico `rear_rack` salva lunghezza, larghezza e spessore della piattaforma e diametro delle aste. La destinazione conserva altezza, posizione e inclinazione della piattaforma, riferimenti e quote degli attacchi superiori e inferiori. Una destinazione vuota usa le ipotesi iniziali del generatore. L’applicazione ricalcola l’assieme e rifiuta una geometria non valida, senza modificare il progetto. Le quote sono assunte: montaggio, portata e compatibilità con un componente reale non sono verificati. [Prove](../../tests/test_component_library.py)

Il preset generico `rim_brake_pad` conserva altezza e lunghezza degli inviluppi dei pattini, con evidenza assunta. Le destinazioni `rim_pad_front` e `rim_pad_rear` mantengono famiglia dell’attacco, posizione, interasse, regolazione dei pattini e montaggio sul ponticello già presenti. Un freno a disco esistente va rimosso esplicitamente; su una destinazione vuota si applicano ipotesi generiche per il freno a cerchio. L’esito è un modello di ingombro: montaggio, funzionamento e compatibilità reale non sono verificati. [Prove](../../tests/test_component_library.py)

Il preset generico `pannier` conserva lunghezza, larghezza e altezza dell’inviluppo rigido. Le destinazioni `pannier_left` e `pannier_right` mantengono posizione, discesa e distanza dalla guida già installate, oltre al contenuto opposto e agli altri carichi. Serve un portapacchi già configurato: se manca, l’applicazione è rifiutata senza modificare il progetto. Una destinazione vuota usa ipotesi generiche di montaggio. Il modello non verifica attacchi, carico ammissibile o compatibilità di una borsa reale. [Prove](../../tests/test_component_library.py)

Il preset generico `rear_derailleur` salva lunghezza della gabbia e numero di denti delle due pulegge. La destinazione conserva distanza e angolo della puleggia guida, angolo della gabbia, passo catena, marcia e linea catena. Se, con il passo installato, i cerchi primitivi delle pulegge si toccano o si sovrappongono, l’applicazione è rifiutata senza modificare il progetto. Su una destinazione vuota sono dichiarate le ipotesi generiche di posa e, se necessario, di trasmissione. Gli inviluppi sono generici: fissaggio, funzionamento e compatibilità reali non sono verificati. [Prove](../../tests/test_component_library.py)

Il preset generico `front_derailleur` salva lunghezza e larghezza dell’inviluppo della gabbia. La destinazione conserva attacco e relative quote, posizione, visibilità, movimento, distanza dalla corona e angoli; rimangono invariati marcia e trasmissione. Se la gabbia è nascosta o manca una seconda corona, l’anteprima lo segnala senza modificare tali impostazioni. Su una destinazione vuota si usano ipotesi generiche di posa e, se necessario, di trasmissione. L’inviluppo non verifica fissaggio, funzionamento o compatibilità reali. [Prove](../../tests/test_component_library.py)

La famiglia `battery` condivide formato, convalida, importazione ed
esportazione con la libreria. Trasferisce lunghezza, larghezza e altezza
dell’inviluppo allo slot di studio `power_unit:battery`, raggiungibile
dal dialogo motore e batteria. Supporto, stazione, distacco, impostazioni
del motore e riferimenti dichiarati restano quelli del documento di studio.
Il preset incluso ha quote assunte. Le quote misurate di un preset
personale richiedono il relativo riferimento. [Applicazione al documento
portatile](power-unit-study.md#preset-batteria-della-libreria)

Il preset `tire` conserva etichetta, diametro di calettamento, altezza,
larghezza e riferimento delle misure. Si estrae e si applica allo
pneumatico anteriore o posteriore (`tire_front`, `tire_rear`). Il cerchio,
il mozzo e l’asse restano quelli della ruota destinataria. Il motore
rifiuta un diametro di calettamento incompatibile o una larghezza che
non ammette il cerchio installato. I normali vincoli della bici restano
attivi. Una proposta sulla stessa ruota avvisa quando sostituisce il
collegamento al preset di ruota intera o, applicando una ruota intera,
quello del solo pneumatico. L’estrazione conserva le evidenze
compatibili con le quote e il riferimento misurato anche passando da
un tipo di preset all’altro. Il preset incluso 622 ha quote assunte.
Le verifiche di ingombro e montaggio restano separate.

## Documento e provenienza

La raccolta portabile è un oggetto JSON `{"library_version": 1, "presets": [...]}`. Ogni preset ha `library_version`, `id`, `revision`, `name`, `family`, `generator_version`, `geometry_level`, `parameters` ed `evidence`. Il livello generato oggi è `envelope`. Ogni valore foglia, inclusi i valori nelle liste, ha un percorso JSON e una base `assumed`, `declared`, `measured` o `imported`; misure e import richiedono un riferimento. Le quote pneumatico dichiarate misurate richiedono evidenze misurate coerenti con il riferimento della ruota. L'estrazione conserva evidenze applicabili ai valori invariati e indica come assunti i valori non verificati.

ID e revisione identificano il contenuto: ripetere la stessa revisione con dati diversi è un conflitto; un ID non cambia famiglia tra revisioni della raccolta. La validazione della raccolta è atomica: una voce errata impedisce l'accettazione dell'intero file. Le versioni di generatore sconosciute non vengono applicate silenziosamente. Le fonti indicate dall'utente restano dichiarazioni, non accertamenti indipendenti.

Il core espone `component.library`, `component.validate`, `component.validate_library`, `component.extract`, `component.apply` e `component.inspect`. La CLI offre `component-library`, `component-validate`, `library-validate`, `component-extract`, `component-apply` e `component-inspect`; `component-apply` restituisce una proposta senza sovrascrivere l'input e `--document` emette il solo progetto risultante. Gli equivalenti MCP sono `component_library`, `component_preset_validate`, `component_library_validate`, `component_preset_extract`, `component_preset_apply` e `component_presets_inspect`. [Implementazione](../../src/bikecraft/component_library.py) · [MCP](../MCP.md)

## Qualità del catalogo e STEP dichiarati

Il catalogo curato mantiene le vecchie etichette `geometry_status`. Il nuovo `geometry_quality` opzionale distingue `metadata`, `envelope`, `dimensioned` ed `exact_asset`; i record legacy non vengono promossi automaticamente e senza revisione il nuovo livello resta sconosciuto. Un inviluppo richiede dimensioni positive e fonte; le quote dichiarate `dimensioned` richiedono provenienza per campo. `exact_asset` richiede metadati del file e della fonte dei diritti: indica la rappresentazione del file dichiarato, non una corrispondenza verificata con un componente OEM. [Schema](../../src/bikecraft/catalog_schema.py)

La verifica `asset-verify` in CLI legge un file locale scelto dall'utente; MCP `component_asset_verify` riceve bytes base64 limitati a 16 MiB, senza leggere percorsi arbitrari né scaricare URL. Verifica SHA-256, metadati non vuoti, datum ortonormale destrorso e dichiarazioni di lunghezza STEP in millimetri nel sottoinsieme Part 21 supportato. Unità ambigue, convertite o non risolvibili vengono rifiutate: alcuni STEP validi potrebbero richiedere un importatore più generale. Il risultato mantiene `geometry_verified: false` e `rights_verified: false`: questa scansione non dimostra sintassi CAD completa, topologia, fedeltà vendor o verità della licenza dichiarata. Non installa l'asset nell'assieme e non ne autorizza la ridistribuzione. [Verificatore](../../src/bikecraft/asset_verification.py)

`catalog-manifest` calcola il digest canonico del catalogo e riporta gli hash delle fonti dichiarati; `export-db` produce SQLite da uno snapshot con inserimenti deterministici e manifest incorporato. `catalog-source-verify` confronta bytes forniti con un hash già registrato; MCP `catalog_source_verify` riceve bytes base64. Nessuno dei due controlla automaticamente le pagine online o i diritti.

I test catalogo e asset eseguiti durante lo sviluppo hanno passato 45 casi, inclusi hash alterati, unità ambigue e datum non validi. Una prova separata ha creato un cilindro generico in SolidCraft headless, esportato e riaperto lo STEP e confrontato il volume analitico: è una fixture originale, non un modello vendor. Le verifiche sono nei [test catalogo e asset](../../tests/test_catalog_assets.py) e nei [test della libreria](../../tests/test_component_library.py); i risultati finali e i limiti delle verifiche sono nel [rapporto di parità](bikecad-parity-report.md#incremento-bc-006--libreria-di-parti-e-qualità-del-catalogo).

## Esempio CLI

Con l’ambiente e il core installati, si può creare una bici da strada, aggiungere la seduta, salvare la forma della sella e riapplicarla al progetto:

```sh
bikecraft new --preset road > strada.json
bikecraft seating strada.json > strada-seduta.json
bikecraft component-extract strada-seduta.json --slot saddle --id sella-personale --name "Sella personale" > sella.json
bikecraft component-apply strada-seduta.json sella.json --slot saddle --document > strada-con-sella.json
bikecraft component-inspect strada-con-sella.json
```

L’esempio conserva valori generici assunti; non attesta una misura o un componente commerciale. L’output del comando `component-apply` senza `--document` include anche differenze e avvisi da esaminare.

Nel riquadro dei riferimenti commerciali di Studio, **Filtra per interfaccia
e quota** parte chiuso. La ricerca per marca o modello rimane il primo percorso.
Il filtro dell’interfaccia confronta il testo dichiarato. Il filtro di quota
mostra l’unità e accetta un limite inferiore, uno superiore o entrambi, con
estremi inclusi. Se si seleziona una quota, un riferimento senza quel valore
resta escluso. Cambiare quota azzera i due limiti. I filtri attivi sono
visibili anche a dettaglio chiuso, come l’errore di un intervallo invertito.
Le ricerche funzionano sui dati locali dopo l’avvio e lasciano il progetto
invariato.

### Borraccia associata a un attacco

Il preset generico `bottle` trasferisce diametro e altezza dell'inviluppo a un
attacco già configurato come borraccia. Conserva tubo, posizione, orientamento,
spostamento della borraccia, boss e altri attacchi. Studio richiede di scegliere
l'attacco per ID. In CLI e MCP usa lo slot `accessory_mount:<id>`, ad esempio
`accessory_mount:bottle-a`; l'ID deve corrispondere esattamente. La proposta è
rifiutata senza modifiche se l'attacco non esiste o non è una borraccia.
L'inviluppo è generico e non prova fissaggio o compatibilità.

Il progetto conserva la revisione applicata, senza riapplicarla automaticamente.
Rimuovere un attacco con la versione corrente rimuove il suo collegamento; un
collegamento presente senza destinazione viene indicato come `missing_target`.
Versioni precedenti possono conservare il collegamento senza riconoscerlo: se
una versione precedente elimina e ricrea un attacco con lo stesso ID, la storia
delle due istanze non è ricostruibile e la provenienza può essere attribuita
erroneamente. Non riutilizzare quell'ID dopo un ritorno a una versione precedente.

### Guida cavo esterna associata a un ID

Il preset generico `cable_guide` trasferisce lunghezza e larghezza dell’inviluppo
a una guida cavo esterna già configurata. Conserva ID, tubo, riferimento,
posizione, clock, distacco, numero di canali, altre guide e percorsi. Studio
richiede di scegliere la guida; CLI e MCP usano `cable_guide:<id>`, ad esempio
`cable_guide:main`. Fermaguaina e asole non sono destinazioni di questa famiglia.
L’anteprima evidenzia le quote modificate e l’applicazione è rifiutata senza
modifiche se la guida manca o se un percorso diventa incompatibile, per esempio
per una guaina più larga del canale. La sagoma è generica e non prova montaggio,
funzionamento o compatibilità del componente reale.

La revisione applicata resta nel progetto, senza riapplicazione automatica. La
rimozione di una guida con la versione corrente rimuove il suo collegamento;
se restano percorsi che la richiedono, la rimozione viene rifiutata. Un binding
storico senza guida compatibile mostra `missing_target`. Una versione precedente
non conosce questa famiglia e può conservare un binding senza ripulirlo: se una
guida viene eliminata e ricreata con lo stesso ID in quella versione, l'identità
storica non è ricostruibile. Evita il riuso dell'ID dopo un downgrade.

### Scatola movimento generica

La famiglia `bb_shell` applica esclusivamente larghezza, diametro esterno e foro cilindrico della scatola telaio; `bb_bore: null` conserva il foro automatico (diametro esterno meno 4 mm). È un inviluppo assunto, senza filettatura CAD o dichiarazione di standard e compatibilità. La normale transazione geometrica verifica blocchi e dimensioni prima di applicare la modifica; gli altri parametri del telaio restano quelli del progetto. CLI e MCP usano gli stessi comandi di estrazione e applicazione della Libreria parti.

### Cerchio riutilizzabile

Il preset `rim` contiene BSD, larghezza interna, larghezza esterna e profondità del solo inviluppo cerchio. Le destinazioni `rim_front` e `rim_rear` mantengono pneumatico, relative misure, mozzo e asse. L'applicazione rifiuta quote incompatibili con quelli già presenti e non certifica compatibilità o sicurezza. I preset di cerchio e pneumatico possono coesistere sullo stesso lato; applicare una ruota intera sostituisce entrambi i legami, mentre un cerchio sostituisce l'eventuale legame della ruota intera. L'estrazione conserva le evidenze delle quote rimaste invariate.

### Mozzo riutilizzabile

La famiglia `hub` trasferisce solo OLD, diametro nominale del corpo e diametro asse a `hub_front` o `hub_rear`, conservando cerchio e pneumatico. La transazione confronta l'OLD posteriore con il telaio e, se la forcella è presente, OLD e asse anteriori con le quote dichiarate. Se è dichiarato il foro del forcellino posteriore, rifiuta un asse più grande del foro; altrimenti il confronto non è disponibile. Questi confronti dimensionali non certificano standard, filettatura, terminali, montaggio o compatibilità. I legami separati di mozzo, cerchio e pneumatico coesistono; il preset della ruota completa li sostituisce tutti conservando le evidenze delle quote invariate.

### Passaggio cavo riutilizzabile

La famiglia `cable_port` applica lunghezza e larghezza a un passaggio esistente
identificato da `cable_port:<id>`, conservando tipo, canale, tubo, posa e
percorsi. I parametri incompatibili con la larghezza del cavo o con il dominio
del passaggio vengono rifiutati senza modificare il progetto. Rimuovere il
passaggio tramite il normale editor rimuove il legame; un documento legacy con
destinazione mancante è segnalato come tale. L'inviluppo è generico e non
certifica montaggio o compatibilità; la rappresentazione può essere soltanto un
marcatore se il tubo ospite non supporta il taglio CAD. Studio, CLI e MCP usano
lo stesso preset.

### Fermaguaina riutilizzabile

Il preset `cable_stop` applica lunghezza e larghezza a un fermaguaina esistente
`cable_stop:<id>`, mantenendo tipo, posa, canali e percorsi. Il modello conserva
la battuta nominale e distingue il passaggio del filo interno da quello della
guaina in estremità. Una modifica incompatibile con i percorsi è rifiutata;
rimozione e destinazione mancante seguono le regole degli altri attacchi per
ID. Le quote sono generiche e non certificano montaggio o compatibilità.

### Carico portapacchi riutilizzabile

Il preset `rack_load` trasferisce lunghezza, larghezza e altezza del solo
inviluppo; conserva il portapacchi e gli offset longitudinali e laterali del
carico esistente. Serve un portapacchi; se il carico non esiste, la posizione
iniziale è assunta e segnalata. Il preset viene rifiutato se il carico risultante
sporge o non tocca il piano, usando il controllo geometrico di copertura già
presente. Gli studi ordinari possono continuare a mostrare sporgenze. La
copertura nominale non verifica fissaggio, portata, sicurezza o compatibilità.


Il preset `bottle_cage` usa `accessory_cage:<id>` per una gabbia già
configurata: trasferisce esclusivamente le dimensioni nominali della borraccia
che determinano il proxy generico. Preserva attacchi e posa e richiede boss
allineati nel modello. Non verifica la forma della gabbia reale né la
compatibilità o il montaggio fisico. Un precedente legame borraccia per lo
stesso ID è sostituito esplicitamente; rimuovendo l'attacco si rimuove il legame.


Il preset `accessory_boss:<id>` trasferisce diametro esterno e altezza del
boss a un attacco esistente, indipendentemente dall'accessorio montato.
Conserva posizione, numero e interasse dei boss e convive con il preset della
gabbia o borraccia. Il foro nominale di 5 mm è parte fissa del modello;
filettatura, montaggio e compatibilità fisica non sono verificati. La
risoluzione controlla che i boss rimangano entro il tratto utile del tubo.

Il preset `disc_caliper` trasferisce soltanto l'inviluppo parametrico generico
`caliper_envelope` a un freno a disco già presente, separatamente dal preset
rotore. La posa, le quote e la famiglia dell'attacco, il rotore e l'adattatore
restano invariati. In assenza del gruppo opzionale, i documenti storici usano
le quote implicite 16 × 6 × 34 mm senza aggiungere campi al JSON normalizzato.
Le guance e il ponte sono una semplificazione di studio: non descrivono una
pinza commerciale e non verificano montaggio, interfaccia o compatibilità.

Il preset `crank_arms` trasferisce soltanto lunghezza, Q, inviluppo dei bracci
e diametro nominale del perno a una trasmissione già configurata. Conserva
corone, cassetta, linee catena, rapporto selezionato e fase. Poiché condivide
quote con `crankset`, applicare uno dei due sostituisce il legame dell'altro,
se presente. L'inviluppo è generico e non verifica interfaccia o compatibilità.

Il preset `chainring_set` trasferisce, nell'ordine, denti e spessore delle
corone, soltanto quando il loro numero coincide con la trasmissione installata.
Conserva le linee catena, la selezione, il passo, eventuali diametri esterni e
bulloneria dichiarati e il resto della trasmissione; i vincoli geometrici sono
rivalidati prima dell'applicazione. Può convivere con `crank_arms`; l'applicazione
di un `crankset` sovrapposto sostituisce entrambi i legami con avviso. Quote e
preset generici non verificano interfaccia, foratura o compatibilità.
