# Componenti di marca per BikeCraft

Ricognizione delle fonti ufficiali del 6 novembre 2026. L'audit #114 del 9 novembre 2026 (base `0c99c97`) è in fondo: copertura dichiarata, famiglie scoperte, backlog per caso d'uso e criteri di chiusura. La prima consegna proposta riguarda componenti che cambiano le decisioni su carro, freni e trasmissione. Le schede riportano la variante e le condizioni d'uso delle quote. Il generatore parametrico condiviso produce le viste e i modelli da quelle stesse quote.

## Contratto con catalogo e libreria 3D

Il [catalogo v1](../CATALOGO.md) collega le fonti al record intero e offre campi dimensionali, interfacce testuali e uno stato di geometria. [I datum attuali](../INTERFACES.md) collocano un riferimento locale nel telaio con una trasformazione rigida. L'estensione qui proposta aggiunge evidenze a livello di quota e condizioni di montaggio strutturate. La specifica dei generatori stabilisce lo schema condiviso e i loro parametri.

Ogni modello o combinazione verificata ha un identificatore stabile per produttore, famiglia, modello e variante. Separare diametro, generazione, lato, montaggio, corpetto, tipo di azionamento e configurazione quando cambiano un parametro tecnico. Rappresentare la variante con codice produttore quando disponibile. Lasciare libero un parametro solo se il fabbricante documenta quella combinazione o se l'istanza è esplicitamente un'ipotesi di progetto. Colore e finitura possono restare opzioni descrittive quando le quote sono comuni.

| Dato | Requisito |
|---|---|
| Fonte | URL diretto, produttore, titolo, revisione o data del documento, data di consultazione, pagina/sezione e riferimento preciso a tabella/riga o simbolo. Hash SHA-256 se il file è stato acquisito e può essere conservato. Distinguere pagina del PDF e pagina stampata. |
| Evidenza | Per quota, datum e regola indicare valore originale, unità e tolleranza quando dichiarata, variante, fonte e natura del dato. Usare fonti ufficiali, rilievi tracciati o derivazioni riproducibili. Le assunzioni appartengono all'istanza di progetto e vanno indicate nella vista e nell'export. |
| Riferimento geometrico | Annotare piano, origine, verso e superficie associati alla quota. Una distanza dal piano del disco ha un significato diverso da una distanza dal piano di fissaggio del disco sul mozzo. Identificare il lato del disco e il lato trasmissione per la variante. Applicare la convenzione BikeCraft (Y verso sinistra) nella trasformazione. |
| Condizione | Modellare requisiti e risultato della combinazione. Per una pinza separare posizione anteriore/posteriore, classe dell'attacco su telaio o forcella, diametro disco, variante pinza, adattatore, spessore linguetta e viteria. Aggiungere tipo di tiro oppure fluido e famiglia di leve secondo la fonte pertinente. |
| Conflitti e assenze | Conservare valori discordanti con fonte, variante, revisione e ambito. Risolverli con verifica della riga e della revisione, senza unire varianti. Rendere i valori mancanti espliciti. Una quota non disponibile sospende solo le verifiche che la richiedono. |
| Diritti | Registrare per fonte e asset il diritto noto per consultazione, uso locale e redistribuzione, la licenza o il riferimento all'autorizzazione e le relative condizioni. L'incertezza richiede un record senza allegato redistribuito. |

Rappresentare separatamente la qualità delle evidenze, il tipo di geometria e l'esito della verifica. Una quota ufficiale può alimentare un modello approssimato. Un modello dettagliato può essere posizionato su un datum ancora provvisorio. La classificazione della geometria deve indicare quali test può alimentare.

| Rappresentazione | Dati minimi e uso |
|---|---|
| Scheda | Identità e specifiche rintracciabili. Ricerca e selezione della variante. |
| Interfaccia | Datum, piani e pattern di montaggio documentati. Posizionamento e verifiche puntuali sulle quote disponibili. |
| Proiezione d'ingombro | Ingombro documentato su uno o più piani. Esito limitato alla vista, alla posizione e allo stato di montaggio dichiarati. |
| Ingombro 3D | Volume semplice ottenuto da dimensioni sufficienti in tre assi, con limiti e tolleranze tracciati. Un volume dimostrato conservativo può escludere l'intersezione nella regione coperta. Una sovrapposizione del volume conservativo richiede un controllo più preciso. Un volume illustrativo serve a esplorare il progetto. |
| Asset autorizzato | File identificato per revisione e hash, con diritti verificati, unità e datum di posa controllati. Dichiarare se rappresenta un componente, un assieme di installazione o un volume riservato. |

Lo stesso record alimenta un preset di marca e il generatore generico appropriato. Il manifesto della build conserva revisione del record, parametri risolti con provenienza, revisioni del generatore, posa e classe geometrica. Le proiezioni derivate condividono i datum del solido. Per una proiezione fornita come unica evidenza si mostra la copertura disponibile, lasciando la profondità indeterminata. Una ricerca per interfaccia produce candidati, poi le singole condizioni decidono se la combinazione è documentata, esclusa dalla fonte oppure indeterminata.

## Componenti e fonti da acquisire

Le voci seguenti sono le note di fonte e le priorità della ricognizione del 6 novembre 2026; lo stato aggiornato è nell'audit #114. Hanno già un record: Growtac EQUAL (140/160), Shimano FC-RX820-2, Hope Pro5 front 100/110 e rear 135 e le scatole Paragon T47. Le altre referenze restano nel backlog con la priorità aggiornata.

### Shimano

- **P0 · GRX BR-RX820 Flat Mount.** La scheda identifica il modello. Il manuale DM-GADBR01-08, sezione *Installing the brake calipers*, pp. 31–37, distingue sul posteriore montaggio diretto e con adattatore secondo diametro e attacco. La tabella dei fissaggi associa separatamente le viti C e C2 allo spessore del supporto. Trascrivere la regola e le alternative per la configurazione scelta, con revisione. Serve ancora un inviluppo quotato del corpo, dei raccordi e dell'accesso di servizio per passare dall'interfaccia a un controllo 3D. [Scheda BR-RX820](https://bike.shimano.com/en-UK/products/components/pdp.P-BR-RX820.html), [manuale DM-GADBR01-08](https://si.shimano.com/en/pdfs/dm/GADBR01/DM-GADBR01-08-ENG.pdf#page=31).
- **P0 · RT-CL800 Ø160 Center Lock.** La scheda conferma il tipo di attacco e la disponibilità del diametro scelto, fra quattro diametri. Per il primo record bastano identità e diametro. Prima di generare l'inviluppo specifico di disco e ragno, acquisire spessore nominale della pista, piano della pista rispetto alla battuta, ingombro di ragno e ghiera. Registrare separatamente i dati di usura se utilizzati da un controllo. [Scheda RT-CL800](https://bike.shimano.com/en-SG/products/components/pdp.P-RT-CL800.html).
- **P1 · FC-RX820-2 48/31 e FD-RX820.** Il confronto ufficiale riporta chainline 47 mm, Q-factor 151 mm e PCD 110/80 per questa guarnitura. La scheda del deragliatore riporta un salto di 17 denti e una posizione più esterna di 2,5 mm rispetto al riferimento Shimano. Per la guarnitura questi dati impostano la lunghezza di pedivella della variante, la chainline dichiarata e i diametri di fissaggio. Per verificare un carro 2× servono le posizioni assiali delle singole corone e il profilo interno della pedivella lungo la rotazione. Per il deragliatore servono riferimento della staffa, estremi corsa e ingombri della gabbia. Il salto di denti da solo non basta per abbinare il deragliatore a una doppia 40/24. La pagina prodotto inglese elenca 170/172,5/175 mm mentre il confronto giapponese mostra anche 160 e 165 mm. Conservare ambito e SKU prima di esporre queste opzioni. [Scheda FC-RX820-2](https://bike.shimano.com/products/components/pdp.P-FC-RX820-2.html), [confronto ufficiale FC-RX820-2](https://bike.shimano.com/ja-JP/products/comparison.categorycode_cg4SHICCrankset.series_RX820%2B%E3%82%B7%E3%83%AA%E3%83%BC%E3%82%BA.modelno_P-FC-RX820-2.type_cg2SHICComponent.groupset_GRX.html), [scheda FD-RX820](https://bike.shimano.com/products/components/pdp.P-FD-RX820.html), [esploso FD-RX820](https://si.shimano.com/en/pdfs/ev/FD-RX820-5004/EV-FD-RX820-5004.pdf).

### SRAM

- **P0 · Paceline X Ø160 Center Lock.** Il disegno riporta diametro esterno 160 mm, spessore 1,85 mm, diametro del carrier 115 mm e sezione con quote assiali per fissaggio e rivetti. Il generatore può produrre un anello e un ingombro parametrico del carrier, senza forature decorative o profilo scanalato. Conservare diametro e sporgenze specifici della variante. Il Ø140 di questa famiglia usa un carrier diverso. [Road Frame Fit Specifications 2024, p. 92](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=92).
- **P0 · riferimento Flat Mount per il telaio.** Il documento distingue forcella con staffa, forcella con fissaggio passante e telaio, lega le quote a diametro disco e battuta mozzo e tratta l'accesso per ruota e tubo. L'ingombro pinza di p. 88 è un volume riservato con 1 mm già incluso per le condizioni indicate dal produttore. Registrare questo margine per evitare di sommarlo una seconda volta. La pagina rimanda a SRAM Connect per il file 3D. Disponibilità effettiva e permessi del file sono da verificare prima di importarlo o distribuirlo. Usare il riferimento nel suo ambito SRAM, senza trasferirlo alle pinze di altri produttori. [Road Frame Fit Specifications 2024, pp. 83–90](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=83).
- **P1 · DUB T47 68 e Force 1 Wide FC-FRC-1W-D2.** Distinguere quote della scatola telaio, quote delle calotte e ingombro di corona/pedivella. Il documento contiene sezioni dedicate a ciascuno. Il modello Force 1 Wide specifica DUB Road Wide, fissaggio corona a 8 bulloni e chainline 47,5 mm. Si può preimpostare un volume di ingombro condizionato dalla variante e dall'insieme delle calotte. Conservare i distanziali come parte della combinazione. Una scatola T47 68 può ospitare calotte con interfacce per assi differenti e va abbinata al movimento effettivo. [Scheda di servizio Force 1 Wide](https://www.sram.com/en/service/models/fc-frc-1w-d2), [Road Frame Fit Specifications, pp. 41–43, 58 e 65–67](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf).
- **P1 · UDH AC-DRHG-UDH-A1 e Full Mount.** Il primo è il forcellino per un cambio tradizionale. Full Mount riferisce il cambio direttamente al telaio e all'asse posteriore sul lato trasmissione. Il manuale SRAM rinvia al pacchetto di disegni dedicato per le quote della sede e dei fermi. Il pacchetto non è stato ispezionato durante questa ricognizione. Registrare la famiglia e le dipendenze di montaggio, mantenendo i datum costruttivi in sospeso fino alla verifica della revisione del pacchetto e dei diritti degli asset. [Servizio UDH](https://www.sram.com/en/service/models/ac-drhg-udh-a1), [definizioni UDH e Full Mount](https://www.sram.com/en/learn/understanding-udh-and-full-mount), [rimando ufficiale alle specifiche](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf).

### Hope

- **P0 · Pro 5 Centre Lock Straight Pull, anteriore 100 e posteriore 142×12.** La tabella distingue PCD, offset flangia e offset raggio. Per il posteriore 142×12 rimanda alla riga 135 CL SP per queste quote. In ordine sinistra/destra riporta PCD 46/61 mm, offset flangia 31,5/17,5 mm e offset raggio 2,3/2 mm. Mantenere battuta reale ed end cap come proprietà della variante. Per collocare disco e cassetta servono inoltre le quote assiali specifiche di battuta disco e corpetto. Tenere separate le famiglie Straight Pull, J-bend e Hook Flange. [Tabella Straight Pull](https://www.hopetech.com/_repository/1/documents/Pro5_PCD_Straight_Pull.pdf), [tabella J-bend](https://www.hopetech.com/_repository/1/documents/Pro5_PCD_J_Bend5.pdf), [documenti mozzi](https://www.hopetech.com/product-documents/hubs/).
- **P0 · RX4+ Flat Mount STD, posteriore R140/160.** La tabella per RX4+ associa la variante STD a Ø140 diretto e Ø160 con staffa Y. La vecchia tabella di selezione distingue codici DOT e minerale. La scheda RX4+ SL segnala una variazione dell'ingombro nel 2026. Mantenere distinti RX4+, RX4+ SL, STD, +20 e front direct. La matrice è sufficiente per la regola di selezione e l'attacco quotato, mentre corpo, tappo, raccordo e spazio di servizio richiedono misure per la variante esatta. La pagina Hope *Open Source Tools* offre file 3MF di utensili di servizio, con uno scopo distinto dalle geometrie delle pinze. [Tabella RX4+](https://www.hopetech.com/_repository/1/documents/RX4CaliperSelectionChartV2.pdf), [matrice Flat Mount](https://www.hopetech.com/webtop/modules/_repository/1/documents/FlatMountFitmentChart.pdf), [scheda RX4+ SL](https://www.hopetech.com/dut/products/brakes/gravel-cx/rx4-sl-fm/), [utensili Hope](https://www.hopetech.com/open-source-tools/).

### Growtac

- **P0 · EQUAL Flat Mount posteriore.** Il foglio ufficiale del 28/09/2022 distingue Ø140 senza adattatore e Ø160 con adattatore, riporta interasse fori di 34 mm e indica il riferimento al piano mediano del disco. Raccogliere quote esplicite dal foglio, con pagina e posizione. Il controllo in proiezione deve conservare l'orientamento di posa e le due configurazioni. La pagina del prodotto distingue i manuali per generazione e identifica le leve meccaniche short-pull. Collegare il foglio 2022 a una versione successiva solo dopo conferma delle quote interessate. Per un volume 3D servono copertura trasversale, ingombro di cavo e corsa del braccio. [Scheda EQUAL e versioni dei manuali](https://growtac.com/eng/products/mdcs/), [foglio di verifica p. 1 e p. 2](https://growtac.com/wp/wp-content/uploads/mdbc_fm_clearance_check_en_20220928.pdf), [manuale del 15/11/2023](https://growtac.com/wp/wp-content/uploads/flatpost_usermanual_en_20231115_v5.pdf).

### Paul Component

- **P1 · Flat Mount Klamper, prima la variante Short-Pull.** La scheda distingue short-pull, long-pull e Campagnolo con bracci diversi. Il PDF di installazione tratta l'adattatore anteriore reversibile Ø140/160 e la scheda di adattatore posteriore documenta un aumento di 20 mm sul diametro. La dima indicata dalla pagina ufficiale serve per una verifica in scala 1:1. In questa ricognizione il PDF della dima ha restituito un'estrazione testuale vuota. Registrare il link e lasciare aperta l'estrazione delle quote finché non si dispone di un rilievo o di una lettura quotata verificabile. Acquisire gli ingombri di braccio, registri, uscita cavo e profondità per il 3D. L'avvertenza sui rivetti sporgenti di alcuni rotori flottanti diventa una condizione di verifica del profilo assiale, senza escludere a priori l'intera marca del disco. [Scheda Klamper](https://www.paulcomp.com/shop/components/brakes/disc-brakes/flat-mount-klamper/), [istruzioni PRNTBR18](https://www.paulcomp.com/wp-content/uploads/2018/10/PRNTBR18.pdf), [dima ufficiale](https://www.paulcomp.com/wp-content/uploads/2018/09/PAUL_FM_KLAMPER_CUTOUT.pdf), [adattatore posteriore](https://www.paulcomp.com/shop/components/mounting-solutions/disc-adapter/rear-flat-mount-disc-adapter/).

### Cyber Cycles

- **P0, subordinato all'identificazione · Cyber Cranks e spider della doppia 40/24.** La famiglia ha versioni GR, OR e ST con interfacce distinte. La pagina GR indica perno 24 mm, Q-factor 158 mm e chainline 49 mm nella configurazione dichiarata con corona offset 3 mm. Quella chainline non si può trasferire alla doppia. Lo spider doppio 110/74 è una possibile variante da verificare fisicamente. Prima di un preset di progetto confermare modello e generazione, lunghezza pedivelle, spider, corone, spessori delle calotte e dei distanziali, piano di ciascuna corona rispetto al BB e luce interna delle pedivelle. Il manuale GR documenta le condizioni di larghezza del movimento assemblato e contiene una nota proprietaria sul disegno. Conservare il riferimento, senza incorporare la tavola nella libreria pubblica. [Famiglia Cyber Cranks](https://www.cybercycles.de/en/cranks), [GR](https://www.cybercycles.de/en/cranks/cyber-cranks-gr), [OR](https://www.cybercycles.de/en/cranks/cyber-cranks-or), [spider 110/74](https://www.cybercycles.de/en/product-page/spider-double-bcd-110-74), [manuale GR](https://www.cybercycles.de/en/_files/ugd/55a245_f21dd6ba006d42cfa3e722a0c38bb069.pdf?index=true).

## Ingresso dei dati e redistribuzione

1. Identificare variante e sorgente ufficiale. Preferire disegno quotato o specifica di interfaccia per le dimensioni, manuale per le condizioni di montaggio, scheda prodotto per le opzioni e l'identità commerciale.
2. Leggere la riga e il disegno insieme. Dati estratti via OCR o testo tabellare richiedono il controllo del documento. Conservare riferimenti e termini originali se ambigui. Una proiezione a grandezza naturale è un supporto per riscontro, non la fonte di quote ricavate misurando pixel. Per rilevare un pezzo usare una scheda di misura con variante, metodo, strumento, datum e incertezza.
3. Scrivere record piccoli e verificabili di quote funzionali e descrizioni originali, con link alle fonti. Tenere la licenza del codice distinta dagli asset e dalle fonti. La disponibilità pubblica di PDF, immagini o STEP non prova il permesso di distribuirli. Evitare il ricalco dei contorni e il riuso di grafiche, loghi, PDF, file CAD e interi cataloghi in assenza di un diritto documentato. Per un modello dettagliato del produttore verificare separatamente l'autorizzazione al download, all'uso e alla redistribuzione dell'asset specifico, anche se ottenuto tramite portale.
4. Validare il record, controllare la posa in una build campione e fare una seconda lettura indipendente delle quote che condizionano accoppiamenti o interferenze. Pubblicare i record versionati nel JSON e derivare SQLite con il flusso esistente.

## Prima consegna e criteri di accettazione

Usare una fixture posteriore 142×12 con piano del disco, riferimento Flat Mount e spessore linguetta dichiarati. Costruirla come assieme di prova esplicito, distinto da un preset di progetto. Le parti dei diversi produttori forniscono casi per il generatore e le regole: una combinazione senza verifica documentata resta indeterminata. Il flusso deve consumare lo stesso modello dati dal catalogo, dall'editor e dall'MCP.

- **Ricerca e identità.** La libreria trova Pro 5 Straight Pull 142×12, Paceline X Ø160 CL e una pinza Flat Mount per configurazione. Varianti differenti rimangono distinguibili anche esportando e riaprendo il progetto. Una quota priva di evidenza e un valore incompatibile con la variante emergono nella validazione.
- **Posa.** Il generatore del rotore Paceline X Ø160 mostra in 2D e in SolidCraft diametro esterno e spessore della pista coerenti con la fonte. Il profilo semplificato del carrier è una rappresentazione d'ingombro dichiarata. La battuta del mozzo Hope e i piani dei raggi derivano dalle proprie evidenze. Se manca il piano di appoggio del disco, la posa disco resta indeterminata oppure usa il valore esplicito della fixture, senza attribuirlo a Hope.
- **Regole.** Il passaggio RX4+ STD da Ø140 a Ø160 su R140/160 cambia l'esito documentato da diretto a staffa Y. La verifica della viteria usa la specifica di ciascuna pinza e non una tabella trasversale. Un attacco anteriore al posto di quello posteriore, una variante di fluido incompatibile dichiarata dal produttore o un adattatore assente richiesto dalla fonte devono produrre una motivazione distinta.
- **Copertura delle verifiche.** EQUAL può mostrare le verifiche previste dal foglio d'ingombro nel proprio piano. La mancanza di profondità, corsa o utensile deve risultare come verifica 3D indeterminata. Il risultato geometrico vale per le regioni e le posizioni dichiarate, con la distanza misurata o l'intersezione e la versione della fonte.
- **Tracciabilità e diritti.** Ogni misura usata è rintracciabile dalla scheda e dal manifesto di export. Il bundle pubblico contiene parametri, rappresentazioni originali ammesse e riferimenti. L'assenza di un'autorizzazione per il CAD lascia disponibile la scheda e sospende la distribuzione dell'asset.

Dopo la fixture freni, il nodo BB e la doppia sono il passo successivo del prodotto. Il rilievo Cyber Cycles e il diametro effettivo della gomma sul cerchio scelto sbloccano la verifica della luce tra corone, pedivelle, foderi e pneumatico. Le specifiche SRAM e Shimano restano casi di confronto per il generatore e non sostituiscono le quote del progetto.

## Audit #114 della copertura

Base verificata: `0c99c975310830f1a6181be3e50cbdcfd8913352`, 9 novembre 2026. L'audit riguarda i record commerciali del catalogo, non le famiglie di preset generici: `catalog_coverage` tiene separati i due namespace. I conteggi sono quelli dichiarati dal JSON validato; non verificano i byte delle fonti, la correttezza delle trascrizioni o la compatibilità fisica. Il catalogo di base passa `catalog-validate` con 25 componenti, 32 tubi e 28 fonti. Questo audit non aggiunge quote: usa solo i valori già presenti nelle schede e nel catalogo. I link alle fonti restano nelle voci per produttore sopra e non vengono duplicati qui.

### Copertura dichiarata

Nessuno dei 13 `kind` dello schema è privo di record. Le qualità sono 21 `dimensioned`, 2 `metadata`, 1 `exact_asset` e 1 `unspecified`; non ci sono record `envelope`. Un solo record ha conflitti, l'unico telaio sul diametro del collarino. Undici fonti su 28 hanno un hash dichiarato; le altre 17 no. Solo le due fonti OpenFrame dichiarano MIT; le altre 26 non hanno una licenza di redistribuzione registrata o la escludono. L'unico asset redistribuito è OpenFrame DL0009 (MIT). Il forcellino Paragon DR0079 dichiara esplicitamente che la redistribuzione non è stabilita.

| Tipo | Record | Qualità | Copertura e lacuna |
|---|---:|---|---|
| `frame` | 1 | `unspecified` | telaio di riferimento, una taglia; conflitto collarino irrisolto. |
| `fork` | 1 | `dimensioned` | SEIDO MGV410; una sola forcella. |
| `handlebar` | 1 | `metadata` | Ritchey Beacon 46 cm; una larghezza. |
| `headset` | 1 | `dimensioned` | Cane Creek Hellbender 70 BAA1187R; una variante. |
| `yoke` | 1 | `dimensioned` | BFS JBYPM3019; un kit. |
| `dropout` | 2 | 1 `dimensioned`, 1 `exact_asset` | Paragon DR0079 e OpenFrame DL0009; l'interfaccia UDH/Full Mount è già dichiarata dal Paragon, non come record SRAM. |
| `brake_lever` | 2 | 1 `dimensioned`, 1 `metadata` | Paul Duplex e Tektro RL726; nessuna leva idraulica. |
| `brake_rotor` | 4 | `dimensioned` | Shimano RT-6B750 e RT-CL750, 200/220 mm; nessun 160, nessun SRAM o Hope. |
| `rim_brake_caliper` | 2 | `dimensioned` | Shimano BR-R9200 e BR-R8100; reach e larghezza cerchio. |
| `disc_brake_caliper` | 2 | `dimensioned` | Solo Growtac EQUAL 140/160; mancano Shimano, SRAM, Hope e Paul. |
| `hub` | 3 | `dimensioned` | Hope Pro5 front 100/110 e rear 135; il 142×12 è una nota della riga 135, non un record. |
| `crankset` | 3 | `dimensioned` | Shimano GRX, SRAM Force 1 Wide e SRAM RED; manca Cyber. |
| `bb_shell` | 2 | `dimensioned` | Paragon T47 69/74; solo scatola, non calotte o cuscinetti. |

La scheda [CATALOGO.md](../CATALOGO.md) riporta ancora «26 record, 7 fonti» e «sei fonti senza hash»; i numeri verificati a questa base sono quelli sopra. L'audit non corregge quella scheda perché il perimetro di questo incarico è il solo presente file.

### Famiglie scoperte

Le famiglie scoperte non sono `kind` privi di record: sono sottofamiglie d'uso con zero o una sola referenza, oppure famiglie non rappresentabili senza estendere lo schema. La tabella ordina le referenze successive per caso d'uso; la priorità e il criterio sono nel backlog.

| Caso d'uso | Famiglia scoperta | Tassonomia | Fonti primarie già censite | Referenze successive |
|---|---|---|---|---|
| Freno posteriore 142×12 | pinza Flat Mount: solo Growtac | `disc_brake_caliper` | Shimano BR-RX820 e DM-GADBR01-08; Hope RX4+; Paul Klamper; SRAM Flat Mount pp. 83–90 | RX4+ (B4), BR-RX820 (B5), Klamper (B6) |
| Rotore 160 Center Lock | solo Shimano 200/220 | `brake_rotor` | Shimano RT-CL800; SRAM Paceline X p. 92 | RT-CL800 Ø160 (B3), Paceline X Ø160 (B2) |
| Mozzo posteriore 142×12 | solo la riga 135 con nota | `hub` | Hope Pro5 Straight Pull | variante esplicita 142×12 (B1) |
| Movimento centrale DUB T47 68 | solo scatole T47 | `bb_shell`; calotte non rappresentabili | SRAM Fit pp. 41–43, 58, 65–67; Force 1 Wide service | calotte e cuscinetti (B8); richiede una decisione sullo schema |
| Deragliatore anteriore 2× | assente | nessun `kind` | Shimano FD-RX820 | record `metadata` (B9); richiede una decisione sullo schema |
| Forcellino SRAM UDH/Full Mount | interfaccia già nel Paragon DR0079 | `dropout` | SRAM UDH service e learn; SRAM Fit | identità SRAM (B7); non duplicare la geometria |
| Guarnitura Cyber 40/24 | assente | `crankset` | Cyber family, GR, OR, spider 110/74, manuale GR | identificazione modello (B12); `metadata` |
| Varianti Hope J-bend e Hook Flange | solo Center Lock Straight Pull | `hub` | Hope J-bend e documenti mozzi | varianti separate (B11); P2 |
| Adattatori e spessori Flat Mount | assenti | nessun `kind` | Growtac, Hope, Paul, SRAM Fit | regole di selezione (B10); richiede una decisione sullo schema |

Restano fuori da questo backlog, perché nessuna fonte primaria è stata censita: cerchi, pneumatici, raggi, catena, cassetta, comandi, selle, reggisella, attacchi manubrio e pedali. Non si aggiungono record senza una fonte e un `kind` approvato.

### Classificazione delle referenze

La tabella separa ciò che è già documentato da ciò che manca. «Quote» significa misure dichiarate con pagina o sezione; «envelope» significa un volume d'ingombro dichiarato, non un modello completo. Un PDF o un disegno consultabile non è un asset redistribuibile.

| Referenza | Modello esatto | Quote | Envelope | Metadati | Asset redistribuibile |
|---|---|---|---|---|---|
| Hope RX4+ Flat Mount STD, posteriore R140/160 | sì, variante STD; distinguere SL, +20 e front direct | regola di selezione e attacco dalla matrice; pagina da fissare | no | sì | no; i 3MF Hope sono utensili di servizio, non geometria della pinza |
| Shimano BR-RX820 Flat Mount | sì | regole di montaggio e viteria, DM-GADBR01-08 pp. 31–37; nessuna quota del corpo | no | sì | no; manuale linkato, non allegato |
| SRAM Paceline X Ø160 Center Lock | sì | quote dalla p. 92, comprese sezione assiale e carrier | parziale: sezione 2D, non volume 3D | sì | no; PDF non ridistribuibile, SRAM Connect da autorizzare |
| Shimano RT-CL800 Ø160 | sì | diametro; spessore e carrier non censiti | no | sì | no |
| Paul Klamper Flat Mount short-pull | sì | no: l'estrazione del PDF della dima è vuota; nessun valore verificato | no | sì | no; dima linkata |
| Hope Pro5 rear 142×12 | sì, riga 135 con nota per 142×12 | PCD e offset già nel record 135 | no | sì | no |
| SRAM UDH AC-DRHG-UDH-A1 | sì | no: pacchetto disegni non ispezionato | no | sì | no |
| SRAM DUB T47 68 e Force 1 Wide | sì | quote delle pagine SRAM citate; scatola e calotte separate | da verificare | sì | no |
| Shimano FD-RX820 | sì | metadati del deragliatore; nessun inviluppo | no | sì | no |
| Cyber Cranks 40/24 | no: modello e generazione da identificare | parziali; la catena citata vale per la configurazione GR | no | sì | no; nota proprietaria sul disegno |

Regole di promozione, coerenti con lo schema:

- `metadata`: identità, fonte, revisione e pagina; nessuna quota inventata.
- `dimensioned`: ogni quota in `dimensions_mm` o `angles_deg` ha una voce in `field_sources`; il record non dichiara un envelope.
- `envelope`: `envelope_mm` positivo e `field_sources['envelope_mm']`; un profilo 2D non basta.
- **Documento o scheda PDF.** Identità, revisione/data, pagina, licenza e attribuzione della citazione, se dichiarate, e hash se il file è acquisito. Non è un `exact_asset`: non richiede unità, datum o posa CAD.
- `exact_asset`: solo per un modello CAD redistribuito; `asset` con SHA-256, unità `mm`, licenza, fonte del diritto, attribuzione e datum ortonormale; richiede inoltre la prova di posa nominale. Senza diritto documentato il record resta `metadata` o `dimensioned` e nessun file viene distribuito.

### Backlog ordinato per caso d'uso

Questo backlog è una proposta di lavoro, non un insieme di criteri aggiuntivi per #114: l'issue resta definita dai suoi tre criteri. L'ordine privilegia la prima consegna di prodotto — frenata posteriore e interface di ruota — rispetto a varianti o casi dipendenti. Le priorità sono: **P0** copre la prima consegna e la fixture posteriore 142×12, con le alternative ordinate per prontezza; **P1** completa una famiglia già usata o una dipendenza necessaria; **P2** varianti e casi dipendenti da identificazione o da una decisione sullo schema. Per le voci che si decidono di aggiungere, il record deve entrare con la stessa revisione di fonte; una voce bloccata resta esplicita, non diventa un record incompleto.

| ID | Pri | Caso d'uso | Referenza | Tipo di record | Criterio proposto |
|---|---|---|---|---|---|
| B1 | P0 | Freno posteriore 142×12 | Hope Pro5 rear 142×12 | `hub`, `dimensioned` | record o variante esplicita dalla riga 135 con nota 142×12, senza duplicare le quote; la ricerca per `142 x 12` trova il record; `catalog-validate` passa |
| B2 | P0 | Freno posteriore 142×12 | SRAM Paceline X Ø160 CL | `brake_rotor`, `dimensioned` | quote della p. 92 con `field_sources` per campo; variante 160 distinta; nessun `envelope` o `exact_asset` senza volume e licenza |
| B3 | P0 | Freno posteriore 142×12 | Shimano RT-CL800 Ø160 | `brake_rotor`, `dimensioned` con il solo diametro | identità, attacco Center Lock e diametro dalla scheda con `field_sources`; spessore e carrier restano assenti finché non hanno fonte; nessun valore inventato |
| B4 | P0 | Freno posteriore 142×12 | Hope RX4+ Flat Mount STD rear R140/160 | `disc_brake_caliper`, `metadata` iniziale | variante STD distinta da SL, +20 e front direct; regola Ø140 diretto / Ø160 con staffa Y e condizioni in `compatibility_conditions`; passaggio a `dimensioned` solo quando l'attacco quotato è trascritto con pagina; nessun inviluppo o asset senza fonte |
| B5 | P0 | Freno posteriore 142×12 | Shimano BR-RX820 Flat Mount | `disc_brake_caliper`, `metadata` | revisione del manuale, regola diretto/adattatore e tabella viteria C/C2; nessuna quota del corpo finché non esiste un inviluppo quotato |
| B6 | P1 | Freno posteriore 142×12 | Paul Klamper Flat Mount short-pull | `disc_brake_caliper`, `metadata` | variante short-pull distinta; regole di adattatore annotate; nessuna quota dalla dima finché l'estrazione non è verificata o non c'è un rilievo |
| B7 | P1 | Trasmissione e telaio | SRAM UDH AC-DRHG-UDH-A1 | `dropout`, `metadata` | identità e interfaccia UDH/Full Mount; il Paragon DR0079 resta il riferimento geometrico già dichiarato; pacchetto disegni e diritti restano da verificare |
| B8 | P1 | Movimento centrale | SRAM DUB T47 68 e Force 1 Wide | bloccato: `bb_shell` non rappresenta calotte e cuscinetti | decisione sullo schema prima del record; separare scatola, calotte e cuscinetti; usare le pagine SRAM citate, senza fondere le varianti |
| B9 | P1 | Deragliatore anteriore 2× | Shimano FD-RX820 | bloccato: nessun `kind` deragliatore | decisione sullo schema; poi record `metadata` con salto denti e posizione dichiarata; nessun inviluppo della gabbia senza fonte |
| B10 | P1 | Adattatori Flat Mount | staffa Y Hope, adattatori Growtac/Paul, riferimento SRAM | bloccato: nessun `kind` adattatore | decisione sullo schema; le regole di selezione restano condizioni della pinza, non quote dell'adattatore |
| B11 | P2 | Ruote | Hope Pro5 J-bend e Hook Flange | `hub`, `dimensioned` | varianti separate da Center Lock Straight Pull, ciascuna con la propria tavola; nessuna dipendenza dalla fixture |
| B12 | P2 | Trasmissione | Cyber Cranks 40/24 | `crankset`, `metadata` | identificare modello, generazione, pedivelle, spider e corone; la chainline GR non si trasferisce alla doppia; nessuna tavola proprietaria redistribuita. La priorità dipende dall'identificazione del modello; non sblocca la fixture |
| B13 | P1 | Provenienza delle fonti | hash e revisione delle fonti usate | nessun record: metadati di fonte | per ogni fonte P0/P1, hash SHA-256 verificato se il file è acquisito, oppure assenza dichiarata; revisione o data e pagina; nessun hash inventato |
| B14 | P1 | Tassonomia | calotte/cuscinetti, deragliatore, adattatori | decisione sullo schema | decidere se estendere i `kind` o dichiarare fuori perimetro; la decisione sblocca B8, B9 e B10 e non introduce record provvisori |

### Criteri #114 e verifica proposta

L'issue #114 mantiene i suoi tre criteri; questo audit non ne aggiunge di obbligatori. B1–B14 sono una proposta di backlog: il maintainer può accettarla, ridurla o riordinarla.

1. **Famiglie e ordine (primo criterio).** Questo documento identifica le famiglie scoperte e ordina le referenze per caso d'uso. Il primo criterio è indirizzato da questo audit; l'accettazione dell'ordine resta al maintainer. Le voci fuori perimetro (cerchi, pneumatici, catena, cassetta, comandi, sella, reggisella, attacco manubrio, pedali) restano non pianificate finché mancano fonte e `kind`.
2. **Referenze commerciali (secondo criterio).** Resta aperto finché le referenze scelte non sono nel catalogo. Per le voci che si aggiungono, la verifica proposta è: record validato, modello e variante distinti, revisione/data e pagina della fonte, `field_sources` per ogni quota, nessun valore dedotto da foto o pixel. `metadata`, `dimensioned`, `envelope` e `exact_asset` non si promuovono senza i rispettivi dati. La ricerca CLI/MCP e i test catalogo vanno eseguiti; le voci bloccate non contano come coperte.
3. **Asset e diritti (terzo criterio, condizionale).** Il criterio si applica per ogni asset CAD redistribuito e non obbliga ad aggiungerne uno. Per un PDF o una scheda si registrano URL, revisione/data, pagina, licenza e attribuzione della citazione, se dichiarate, e hash se acquisito; non si applicano unità, datum o posa CAD. Per un modello CAD redistribuito servono licenza, attribuzione, SHA-256, unità `mm`, datum ortonormale e prova di posa. OpenFrame DL0009 è l'unico asset redistribuito e può restare l'unico: nessun asset vendor è necessario per chiudere #114. Senza diritto documentato il documento resta citato e nessun file viene allegato.

La chiusura non richiede un nuovo confronto BikeCAD e non modifica le quote del progetto. Le specifiche SRAM e Shimano restano casi di confronto per il generatore.
