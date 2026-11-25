# Topologia del telaio e tubi aggiuntivi

In Studio apri **Tubi e costruzione**, poi **Topologia del telaio**. Puoi togliere o ripristinare i tubi orizzontale e obliquo standard e aggiungere fino a 32 tubi tondi dritti. Ogni tubo collega due ospiti distinti tra piantone, orizzontale, obliquo, sterzo, scatola movimento, foderi dichiarati, riferimento dell’asse posteriore e altri tubi aggiuntivi. L’attacco segue la lunghezza sviluppata dell’asse risolto dell’ospite, inclusi gli archi dei foderi dichiarati. Lo 0% corrisponde al suo inizio e il 100% alla fine. Per un ospite aggiuntivo le percentuali seguono l’asse rettilineo dall’attacco iniziale all’attacco finale. Il diametro e la parete sono uniformi.

I tubi aggiunti dal disegno registrano anche il campo `material` (acciaio, alluminio o titanio). Il core genera per questi membri due sgolature sulle superfici degli ospiti, lunghezza finita e massa. Lo stesso profilo viene sottratto nel modello CAD. I documenti esistenti con membri privi del campo conservano la costruzione precedente. [Comandi sul disegno e limiti degli innesti](direct-editing.md#aggiunta-ed-eliminazione-dei-tubi-dal-disegno-incremento-d)

Il progetto con rinforzo concatenato elenca il rinforzo prima del suo ospite per dimostrare che l’ordine dei membri non governa la risoluzione. [Progetto concatenato](../../examples/chained-reinforcement-study.json)

Il documento step-through di esempio ha l’orizzontale rimosso e un traverso tra piantone e obliquo. La stessa geometria alimenta disegno laterale, pianta, distinta d’officina e modello cavo SolidCraft. In questo esempio storico i membri supplementari privi del campo materiale hanno estremità piane e si intersecano in corrispondenza dei giunti. Restano aperte sgolature del traverso, saldature e verifiche strutturali. [Progetto di esempio](../../examples/step-through-study.json)

Il [diamante con traverso di studio](../../examples/braced-diamond-study.json) conserva orizzontale e obliquo e collega le loro assi rispettivamente al 45% e al 55%. È un esempio sintetico piano: il traverso è un tubo rettilineo cavo a estremità piane, non una verifica di saldatura, resistenza o idoneità alla costruzione. Non rappresenta una mixte né un telaio beam. Dopo l’installazione descritta nel README, dal checkout:

```sh
.venv/bin/bikecraft solve examples/braced-diamond-study.json
.venv/bin/bikecraft draw examples/braced-diamond-study.json --view side > build/diamante.svg
.venv/bin/bikecraft workshop examples/braced-diamond-study.json
.venv/bin/bikecraft build examples/braced-diamond-study.json
```

L’ultimo comando richiede SolidCraft e indica la cartella del risultato, dove `frame.solidcraft` si può riaprire. La verifica opzionale `BIKECRAFT_INTEGRATION=1 .venv/bin/pytest tests/test_frame_topology.py -k braced` costruisce il modello, controlla i corpi conservati e il volume del traverso, verifica la riapertura STEP e, se disponibile `solidcraft-cli`, riapre anche il file nativo. [Test dei riferimenti e della distinta](../../tests/test_frame_topology.py)

L’assenza dell’orizzontale lascia disponibili le quote e i riferimenti teorici usati per risolvere il telaio. Il valore di scavalco a metà dell’orizzontale è assente in quel caso. I componenti fissati a un ospite rimosso devono essere riposizionati. Un telaio aperto può avere una borsa a contorno dichiarato e la verifica considera anche i tubi aggiunti.

## Automazione e salvataggio

Il campo facoltativo `geometry.topology` conserva `omit_top_tube`, `omit_down_tube` facoltativo e `extra_tubes`. Ogni tubo ha un identificatore stabile, due attacchi `{tube, fraction}`, `diameter_mm` e `wall_mm`. Le frazioni del documento vanno da 0 a 1. Su un assieme il campo risiede in `frame.geometry`.

Passa `changes: {topology: …}` a `project_geometry` via MCP. `changes: {topology: null}` ripristina la configurazione standard. Il comando CLI `geometry` usa la stessa operazione. Gli ospiti aggiuntivi si indicano con il loro ID. I nomi degli ospiti standard sono riservati e i membri vengono risolti dopo i loro ospiti. Il documento e i risultati mantengono l’ordine di inserimento. Un attacco a un tubo assente, un ciclo, due punti coincidenti o uno spessore incompatibile fanno fallire la modifica senza sostituire il progetto valido. Il blocco telaio si applica anche alla topologia.

P81 è parziale. Restano tubi aggiunti curvi o a sezione variabile, attacchi fisici ai forcellini, giunzioni mixte, altre rimozioni e confronto diretto con BikeCAD Pro. [Tubi aggiuntivi in BikeCAD](https://www.bikecad.ca/extra_tubes) · [Telaio step-through](https://www.bikecad.ca/step_through_frame) · [Telaio mixte](https://www.bikecad.ca/mixte)

### Mixte nominale con longheroni continui

La [fixture mixte](../../examples/mixte-study.json) omette l'orizzontale
standard e collega con due tubi cavi rettilinei il 45% dell'asse sterzo ai due
estremi dell'asse posteriore nominale. Il nuovo ospite `rear_axle` è il segmento
trasversale centrato sull'asse ruota: frazione 0 a destra (−Y), 0,5 al centro
e 1 a sinistra (+Y), con lunghezza pari a `rear_old`. È un riferimento
geometrico, non la superficie o un attacco misurato dei forcellini.

I due longheroni sono corpi distinti con estremità piane. Sono verificati
centri, lunghezze e volumi nominali, e riapertura del CAD nativo e STEP; non
sono modellati tagli, giunzioni, saldature, collegamento al tubo sella o
verifiche di spazio ruota e resistenza. La fixture è di studio, non una
specifica per costruire il telaio. [Test](../../tests/test_frame_topology.py)

### Ancoraggi sulla scatola movimento

Il nuovo ospite `bb_shell` è il segmento **nominale** lungo l'asse della
scatola movimento, centrato sul punto BB: frazione 0 a destra (−Y), 0,5 al
centro e 1 a sinistra (+Y), con lunghezza `bb_width`. Se si cambia la
larghezza, gli estremi e i tubi collegati si aggiornano. Il riferimento non
rappresenta una superficie di saldatura o un fissaggio fisico.

La [fixture spaziale](../../examples/bb-shell-braced-study.json) collega i due
estremi della scatola a uno stesso riferimento sullo sterzo tramite due tubi
cavi distinti; conserva orizzontale e obliquo. Le due aste possono intersecare
altri corpi e non sono sgolate o saldate. Non è un telaio beam né una verifica
strutturale o di costruibilità. La scatola è un ospite nominale anche nel [rapporto di connettività](#connettività-nominale). [Prove](../../tests/test_frame_topology.py)

### Telaio senza obliquo standard

[Questo studio](../../examples/no-downtube-study.json) rimuove il corpo
standard dell'obliquo e aggiunge due tubi cavi tra scatola movimento e
piantone. In Studio attiva **Rimuovi il tubo obliquo standard** nella
configurazione della topologia. CLI e MCP usano `omit_down_tube: true` in
`geometry.topology`; il valore assente mantiene il comportamento precedente.
La modifica è atomica: un tubo aggiuntivo, accessorio o guida che usa
l'obliquo come ospite deve prima essere riposizionato o rimosso. Il blocco
telaio protegge anche questa modifica.

`down_head_joint` rimane un riferimento **teorico** per le quote salvate ed è
identificato in `theoretical_datums` nei risultati di geometria,
ma l'obliquo non è un tubo risolto, non entra nel CAD, nel disegno o nella
distinta e le sue sgolature sono indisponibili. Una borsa a contorno automatico
richiede i tubi del triangolo; per il telaio aperto serve un contorno esplicito.
Le analisi che richiedono specificamente l'obliquo rifiutano la richiesta.
I rinforzi della fixture sono grezzi che possono intersecare altri corpi;
non sono verificate giunzioni, accessibilità, resistenza o costruibilità.
Non è un telaio beam né un grafo generale completo.

### Telaio senza piantone materiale: connettività e CAD conservativo

Il campo additivo `geometry.topology.omit_seat_tube` dichiara un telaio senza
tubo del piantone materiale. Richiede `omit_top_tube: true` e rifiuta gli
ospiti materiali `seat_tube`, `rear_seat_left` e `rear_seat_drive`, oltre a
manicotti e override del piantone. Un `rear_triangle` dichiarato è invece
ammesso: è l'unico modo di avere un retrotreno, perché non ne viene creato uno
implicito (vedi sotto). La retta di assetto e i
datum `seat_top` restano riferimenti: non vengono creati un tubo, un bordo o
una saldatura.

Sono supportati `frame.connectivity` e `project.connectivity` (CLI, MCP e
core). Per il solo CAD esiste `frame.connectivity_geometry`, che risolve la
geometria con la policy di connettività e la espone al profilo conservativo;
rifiuta i telai ordinari. La guardia resta nel solver geometrico comune:
`frame.solve`, `frame.interfaces`, `frame.workshop`, `frame.miter`,
`project.geometry`, `assembly.solve`, `studio.preview`, `studio.sheet`,
`studio.dxf`, disegno e le altre operazioni di build/FreeCAD non conservative
rifiutano il documento con un errore esplicito. Anche `project.fit` e
`project.fit.apply` sono rifiutati: leggerebbero o applicherebbero quote su una
geometria che il contratto non fornisce.

Sono ammesse le operazioni puramente documentali che non risolvono la
geometria: `document.normalize` e `document.compare` conservano il flag e non
creano un piantone; annotazioni, aspetto ed evidenze restano modifiche del
documento e non producono un corpo. Gli import non introducono un tubo
materiale. `graph` e i campi legacy restano invariati. La fixture
[`seat-tube-less-connectivity-study.json`](../../examples/seat-tube-less-connectivity-study.json)
ha membri reali collegati fra movimento, sterzo e tubi personalizzati; il
grafo resta `nominal_disconnected` per i foderi alti proxy, che non vengono
ricollegati con archi inventati. La prova è in `tests/test_seat_tube_less.py`.
Il contratto è minimo: un documento generale versionato per tutte le operazioni
resta fuori da questa consegna.

Il profilo FreeCAD/STEP conservativo `seat-tube-less-frame-members-v1` esporta
solo i membri materiali risolti: `head_tube`, `bb_shell`, `down_tube` e i due
tubi extra dichiarati. Il piano usa la geometria normalizzata, quindi i campi
facoltativi come `bb_bore` possono essere omessi. Non crea un piantone proxy e
non esporta i foderi semplificati o il retrotreno. L'obliquo è accettato solo
dritto e tondo; override, ovali o profili personalizzati vengono rifiutati
esplicitamente, non ridotti a tondi. La fixture ha cinque corpi e cinque solidi
STEP verificati in FreeCAD reale; `frame.solve`, fit e preview restano rifiutati.

Se il documento dichiara un `rear_triangle`, il profilo diventa
`seat-tube-less-frame-explicit-rear-v1` e aggiunge, con gli stessi corpi del
percorso ordinario con carro esplicito (`rear_chain_*`, `rear_seat_*`,
`rear_dropout_*`), i quattro foderi dritti tondi e le due piastre fisse. Sono
11 corpi e 11 solidi STEP; i cinque corpi del telaio sono identici a quelli del
profilo senza retrotreno. Senza `rear_triangle` non compare nessun fodero, né
proxy né implicito. Piastre mobili (slider), sede mozzo, ponticelli, flange e
curve diverse da un solo arco sono rifiutati con errore, come nel carro
esplicito ordinario; manicotti e override del piantone restano rifiutati.

**Foderi alti e `seat_top`.** I foderi alti partono da un offset del datum
astratto `seat_top`. Nel senza piantone quel datum non è un membro materiale: gli
estremi non arrivano a nessun membro dichiarato. Nella fixture
[`seat-tube-less-rear-study.json`](../../examples/seat-tube-less-rear-study.json)
l'inizio dei foderi alti è a oltre 400 mm dal tubo più vicino e l'altro estremo
è alla piastra del forcellino, senza il flag `end_on_dropout`. I foderi bassi
partono invece da una coordinata che cade dentro l'ingombro della scatola
movimento (distanza dall'asse minore del raggio), ma questo è un fatto di
coordinate: il grafo registra solo l'ancora astratta `bb` e non crea un
collegamento. Il grafo non cambia contratto e resta `nominal_disconnected`:
tutti i membri `rear_*` sono componenti separati, senza connessioni, con ancore
`abstract_datum` (`seat_top`, `bb`, riferimenti del forcellino). Rispetto al
grafo senza retrotreno spariscono solo i quattro proxy dei foderi, sostituiti dai
membri dichiarati. La prova è in
[`test_freecad_seatless_rear.py`](../../tests/test_freecad_seatless_rear.py).

**Attacco anteriore dichiarato dei foderi alti (`start_host`).** Il campo
opzionale `start_host: {"tube": ..., "fraction": ...}` di `seat_left` e
`seat_drive` dichiara che l'inizio del fodero è il punto a `fraction` (0–1) lungo
l'asse di un membro materiale. È additivo: senza il campo l'inizio resta un
offset dal datum `seat_top`, come sopra, e nessun collegamento viene creato. Con
il campo `start_offset_mm` deve essere `[0, 0, 0]` e il punto risolto coincide
con l'asse del membro. Gli ospiti ammessi sono `head_tube`, `down_tube`,
`bb_shell` e gli id degli `extra_tubes` dichiarati. Sono rifiutati: ospiti
mancanti o assenti dalla topologia (`top_tube`, `seat_tube`, `rear_axle`, id
sconosciuti), qualsiasi ospite `rear_*`, un extra tube che dipende da un fodero
dichiarato direttamente o tramite giunti e altri extra tube (dipendenza
circolare), frazioni fuori da 0–1, offset diverso da zero, un fodero basso con
ospite diverso da `bb_shell`, chiavi sconosciute e l'uso fuori da una topologia senza piantone. Il grafo
registra un'ancora `modeled_member` e un collegamento nominale
`declared_stay_start_host` fra fodero e ospite; l'altro estremo, i foderi bassi
e le piastre restano scollegati e lo stato resta `nominal_disconnected`. Il
collegamento è nominale: non descrive saldatura, giunto fisico, sgolatura,
resistenza o costruibilità, e la geometria non è sagomata sull'ospite. La
fixture [`seat-tube-less-rear-hosted-study.json`](../../examples/seat-tube-less-rear-hosted-study.json)
attacca entrambi i foderi al 40 % del tubo `beam-base`; FCStd e STEP hanno 11
corpi e 11 solidi riaperti, senza piantone. Il riferimento Python non risolve
`start_host` e lo rifiuta. La prova è in
[`test_freecad_seatless_rear_host.py`](../../tests/test_freecad_seatless_rear_host.py).

**Foderi bassi alla scatola BB.** `start_host` è ammesso anche su `chain_left` e
`chain_drive`, ma solo con `tube: "bb_shell"`: l'inizio è il punto a `fraction`
lungo l'asse della scatola (da un lato all'altro della larghezza, nel piano del
movimento centrale). Con altri ospiti il fodero basso è rifiutato («A chain stay
can declare a start host only on bb_shell»), in Rust e in Python; gli altri
vincoli (topologia senza piantone, offset zero, frazione 0–1) valgono come per i
foderi alti. Senza il campo i foderi bassi restano sul datum astratto `bb`, come
prima.

**Fixture collegata.** [`seat-tube-less-rear-connected-study.json`](../../examples/seat-tube-less-rear-connected-study.json)
dichiara `end_on_dropout` sulle quattro piastre fisse, `start_host` su `bb_shell`
(frazioni 0,85 e 0,15) per i foderi bassi e su `beam-base` (0,4) per i foderi alti.
Il grafo è `nominal_connected`, un solo componente, con otto collegamenti tutti
dichiarati (`declared_stay_start_host` e `declared_dropout_endpoint`); gli
altri collegamenti sono quelli del telaio senza retrotreno. Ogni dichiarazione è
necessaria al proprio membro: togliendo flag e ospiti di un lato, quel lato esce
dal componente del telaio. La geometria effettiva è provata: gli inizi
coincidono con gli assi di `bb_shell` e `beam-base` e le estremità con le
piastre. FCStd e STEP reale riaperti: 11 corpi e 11 solidi (`geometry_multiset`),
senza piantone; CLI e MCP (`freecad-build`, `freecad-step`, connettività) e i
casi nativo/WASM della connettività e della geometria, compresi nel gate locale e nel report Chromium ([parità](special-topology-connectivity.md#parità-nativowasm-nel-browser)). Il collegamento è
nominale e deriva solo da dichiarazioni, non da contatto o da datum; non
descrive saldature, giunti sagomati, sgolature, resistenza o costruibilità, e
fit e preview restano rifiutati. Senza `end_on_dropout`, o con i soli
`end_on_dropout`, il grafo resta come descritto sopra: la sola sonda dei flag
collega i foderi bassi alle piastre ma non al BB
([prova](../../tests/test_seatless_connectivity_gap.py)). La prova della
fixture collegata è in
[`test_freecad_seatless_rear_connected.py`](../../tests/test_freecad_seatless_rear_connected.py).

### Telaio aperto con asta ramificata

La [fixture aperta ramificata](../../examples/open-branched-frame-study.json)
omette sia l'orizzontale sia l'obliquo. Un'asta diritta collega le assi di
piantone e sterzo; un secondo tubo collega il centro nominale della scatola
movimento al 45% della prima asta. Il progetto elenca il ramo prima del suo
ospite, per verificare la risoluzione delle dipendenze. Il rapporto dichiara
un gruppo nominale con piantone, sterzo e le due aste.

Disegno, distinta, CLI, MCP e Studio usano lo stesso progetto. La prova CAD
riapre nativo e STEP e verifica corpi, centri, ingombri e volumi nominali;
l'assenza di entrambi i tubi standard non genera assegnazioni colore vuote.
Le aste sono grezzi cavi a estremità piane: non sono verificate sgolature,
contatto, saldature, spazio componenti, resistenza o costruibilità. Questo è
uno studio topologico sintetico, non un telaio beam completo. [Prove](../../tests/test_frame_topology.py)

### Connettività nominale

In Studio, apri **Tubi e costruzione → Topologia del telaio → Collegamenti
nominali**, poi scegli **Mostra rapporto**. Il rapporto si calcola su
richiesta e lascia intatto il progetto. Il risultato separa i gruppi nominali
dagli ancoraggi a riferimenti astratti e segnala gli elementi semplificati.
Quando cambia l’anteprima valida, il rapporto precedente viene nascosto.
Durante il calcolo compare uno stato visibile; il comando resta raggiungibile ma non avvia richieste duplicate. In caso di errore, la stessa sezione annuncia lo stato e offre **Riprova**. Il risultato riceve il focus solo se l’utente è rimasto sul comando; chi si è spostato conserva il focus.

La prova browser copre risposte veloci e ritardate, focus mantenuto o spostato, errore annunciato una sola volta, gruppi isolati e riconnessi, errore e riprova, focus
da tastiera, riapertura con una risposta precedente ancora in volo e documento
invariato a 390, 720 e 1366 CSS px e in Chrome al 200%. Resta da provare
il flusso con screen reader.

`bikecraft connectivity progetto.json`, MCP `frame_connectivity` e operazione
condivisa `frame.connectivity` restituiscono un rapporto informativo, senza
modificare o rifiutare un progetto valido solo perché incompleto. Sono ammessi
telai e assiemi. `members` elenca i corpi del telaio modellati e la loro base;
`connections` descrive giunzioni standard, ospiti dei tubi aggiuntivi e
attacchi del carro **nominali**, non contatti fisici accertati. `components`
elenca gruppi connessi secondo queste sole relazioni e `status` dice se il
grafo nominale ha uno o più gruppi. L'assenza di un collegamento nel rapporto
non dimostra che componenti reali siano separati.

Per consultare più topologie attraverso lo stesso comando, usa
`bikecraft project-connectivity progetto.json --kind frame` oppure seleziona
`bakfiets`, `tandem` o `power_unit`. Per gli studi si può passare
`--configuration configurazione.json`. `--angle-deg` è riservato al long-john.
MCP `project_connectivity` e il core nativo/WASM `project.connectivity`
accettano `document`, `kind` e le stesse opzioni (`configuration` e
`handlebar_deg`).

CLI e MCP possono anche aprire direttamente un file portabile. Per esempio,
`bikecraft project-connectivity examples/bakfiets-study-document.json` legge
tipo, configurazione e posa dal file. In MCP passa l'intero studio come
`document`. Un `kind` esplicito deve coincidere con quello salvato e le
opzioni di configurazione o angolo non si sovrappongono al file.
I due canali applicano la stessa validazione dei comandi di risoluzione
portabile. Il core nativo/WASM continua ad accettare documento telaio o
assieme e opzioni separati. Il decoder del file portabile appartiene all'host.

Per tandem e bakfiets il `graph` della topologia conserva anche il telaio
risolto: `front_frame` per il tandem, senza i foderi proxy sostituiti dai
membri delle postazioni, e `base_frame` per il cargo, che conserva l'intera
bicicletta di base. I campi `front_frame_shared_cad_bodies` e
`base_frame_shared_cad_bodies` elencano i corpi CAD condivisi con il
sottografo delle postazioni o dei due sterzi. Sono campi **additivi**:
`members` e `anchors_mm` restano quelli della topologia. Il cassone cargo e
il rinvio non aggiungono membri; il traverso anteriore del tandem e il
traverso basso del cargo compaiono solo nel telaio risolto a cui
appartengono. La [matrice delle topologie speciali](special-topology-connectivity.md)
riepiloga fixture, canali e criteri #20 residui. Un collegamento nominale non
è un giunto fisico né una prova di saldatura o resistenza.

Per `frame`, `tandem`, `bakfiets` e `power_unit`, `project.connectivity`
aggiunge anche `nominal_graph`: una vista comune con membri, collegamenti,
ancoraggi e gruppi di ancoraggio. È composta dai sottografi risolti già
restituiti in `graph`; il telaio conserva i propri ID, mentre tandem e cargo
fondono soltanto i corpi elencati nei rispettivi campi `shared_cad_bodies`.
Nel gruppo motore la vista resta di sola posa: `connections` è vuoto e gli
host restano riferimenti, non montaggi. I datum astratti restano ancoraggi e
non diventano collegamenti. Il campo
`graph` e gli altri campi pubblici non cambiano. Schema, regole e prove sono
nella [matrice delle topologie speciali](special-topology-connectivity.md#formato-comune-nominal_graph).

Lo stesso accesso CLI e MCP legge gli [studi beam portabili](beam-study.md),
ad esempio `bikecraft project-connectivity examples/beam-plate-path-study.json`.
Il tipo `beam` richiede il documento di studio salvato. Il rapporto conserva
il percorso nominale tra canotto e scatola del movimento, i collegamenti
dichiarati e gli eventuali collegamenti validati alle piastre posteriori. Il decoder e
questo rapporto beam sono disponibili nell'host CLI/MCP; l'operazione
`project.connectivity` del core nativo/WASM conserva i suoi quattro tipi.

Il risultato comune contiene `kind`, `state` e `graph`; per `frame`, `tandem`,
`bakfiets`, `power_unit` e per lo studio beam salvato contiene anche la vista
additiva `nominal_graph` descritta sopra. Il beam è composto nell'host perché
il suo documento non è decodificato dal core.
Con `available`,
`graph` conserva integralmente il rapporto della topologia selezionata.
Con `unavailable` e `graph: null`, lo studio si risolve ma non dispone di un
sottografo nominale per quel profilo. Questo succede per il tandem fuori
dal profilo CAD. I grafi descrivono rispettivamente membri del telaio,
mezzerie fisse del long-john o del tandem, oppure riferimenti di posa
e-bike. Ogni rapporto conserva le proprie relazioni e i propri limiti.

Le estremità dei foderi espliciti sono descritte tramite offset da datum BB,
sella e forcellini: questi offset non dichiarano di per sé un collegamento a un
corpo, quindi compaiono in `anchors` come riferimenti astratti e non aggiungono
archi. I ponticelli collegano i foderi loro ospiti. Per dichiarare un
collegamento nominale tra l’estremità di un fodero e la piastra dello stesso
lato, apri **Carro posteriore → Foderi → Offset degli attacchi** in Studio
e seleziona **Collega il fodero alla piastra nel grafo**. Nel documento e in
`project.geometry` l'opzione è `end_on_dropout: true` in `rear_triangle.stays`.
È ammesso per piastre fisse senza incasso mozzo, con l’estremità
entro il profilo e lo spessore della piastra e fuori dal foro asse.
Un’estremità sostenuta solo dalla cuffia non basta. Il rapporto
aggiunge `declared_dropout_endpoint` e conserva l’ancoraggio al
datum. Il valore omesso o falso lascia invariato il grafo precedente.

Nella [fixture mixte con fodero curvo](../../examples/mixte-curved-host-study.json),
la prova attiva la dichiarazione su `chain_left` e `seat_left`. I
due foderi si connettono alla stessa piastra senza cambiare geometria.
La piastra opposta e l’asse astratto restano distinti. Il CAD verifica
i corpi separati, senza attestare contatto dell’intera sezione, sgolatura
o giunzione.

I foderi del modello semplificato sono indicati come
`simplified_rear_stay_proxy`; il proxy di ingombro del vecchio yoke non è un
membro materiale e compare separatamente in `non_material_proxies`. I datum
come `rear_axle` sono astratti: un attacco dichiarato al datum compare in
`anchors`, ma non crea un collegamento materiale fra altri membri. Il grafo
include foderi, forcellini, flange e ponticelli quando configurati, e manicotti;
esclude ruote, forcella, accessori e componenti di un assieme. Non misura
intersezioni o distanze e non certifica saldature, montaggio o resistenza.

Con orizzontale e obliquo assenti, lo sterzo può risultare in un gruppo
separato; un tubo aggiunto dichiarato fra sterzo e piantone li ricongiunge nel
grafo. Una dichiarazione verso il solo asse posteriore non li ricongiunge.
Le prove controllano anche la corrispondenza con i nomi dei corpi nel piano CAD
per la fixture standard; il riferimento Python mantiene il contratto e segnala
che questa nuova operazione richiede il core nativo o WASM.

### Asse di un fodero dichiarato

L'ospite `rear_chain_left` richiede un carro dichiarato con fodero basso
sinistro; 0 è il suo inizio presso il movimento, 1 la sua estremità
presso il forcellino. La frazione segue la centrolinea nominale del corpo
modellato, non la superficie, un contatto fisico o una saldatura. La rimozione
del carro richiede di riassegnare prima l’ospite. Una modifica delle pieghe
sposta l’attacco lungo l’asse sviluppato del fodero.
`rear_axle` resta disponibile come riferimento astratto distinto.

Sono disponibili anche `rear_chain_drive`, `rear_seat_left` e `rear_seat_drive`:
ciascuno richiede il proprio fodero dichiarato. Per i foderi alti,
0 è l'estremità presso il piantone e 1 quella presso il forcellino. Il rapporto
di connettività registra l'attacco nominale al corpo corrispondente. La
[fixture mixte bilaterale](../../examples/mixte-rear-stay-study.json) collega
due aste distinte dallo sterzo ai due foderi bassi dichiarati. CAD nativo e
STEP verificano i corpi nominali; giunzioni, contatto, spazio ruota e resistenza
non sono verificati. Questi ospiti ampliano il grafo specializzato esistente:
non lo rendono un grafo di telaio generale.

### Nodi nominali e circuiti

In **Topologia del telaio → Nodi nominali XYZ** si dichiarano fino a otto
punti, con scostamenti in millimetri rispetto a BB, faccia inferiore o superiore
dello sterzo, sommità piantone oppure asse posteriore. Il valore iniziale è BB.
Gli assi restano quelli del telaio: X avanti, Y a sinistra e Z in alto, anche
quando il riferimento si sposta o lo sterzo è inclinato. Ogni scostamento è
limitato a ±10000 mm.
Un tubo aggiuntivo può partire o terminare su un nodo. La scelta di uno stesso
nodo per più tubi dichiara un collegamento nominale; il rapporto di
connettività li raggruppa, senza attestare contatto, sgolatura o saldatura.
Nodi non collegati sono ammessi; un riferimento a un nodo rimosso deve essere
riassegnato prima di applicare la modifica.

Il JSON facoltativo `geometry.topology.joints` contiene voci come
`{"id":"a","reference":"head_top","position_mm":[-200,0,-250]}`.
Il campo `reference` può essere `bb`, `head_bottom`, `head_top`, `seat_top`
o `rear_axle`; se assente significa `bb`. La posizione risolta è la somma
del datum e dello scostamento. Il datum è astratto: scegliere `head_top`, per
esempio, non collega il nodo al corpo sterzo. Solo tubi che condividono lo
stesso nodo sono collegati nominalmente tra loro. Un estremo richiama il nodo con
`{"tube":"joint:a","fraction":0}`; la frazione dev'essere zero perché il
nodo è un punto. Gli ID sono slug distinti, lunghi al massimo 24 caratteri.
Vecchi documenti senza `joints` mantengono il comportamento precedente.

La [fixture con circuito spaziale](../../examples/nominal-joint-loop-study.json)
omette orizzontale e obliquo, collega tre nodi con tre tubi in anello e usa
altri due tubi per collegare nominalmente il circuito al piantone e allo
sterzo. Le coordinate sono dichiarazioni sintetiche e i cinque tubi sono corpi
cavi diritti indipendenti, con estremità piane. CAD nativo e STEP verificano i
corpi nominali: costruibilità, spazio componenti, giunzioni e resistenza non
sono verificati. Il modello conserva ancora piantone, sterzo e movimento
standard e non è un grafo generale completo.

Il [grafo nominale generale](general-graph.md) è un documento additivo
separato: dichiara membri, giunzioni e datum senza ruoli telaio fissi. Non
estende il documento telaio e non produce corpi o giunti fisici; CLI e MCP lo
interrogano come `kind: graph`; validazione e rapporto sono nel core e il target WASM compila.

La [fixture con giunto su membro personalizzato](../../examples/custom-joint-frame-study.json)
dichiara un giunto ospitato sulla trave personale e due tubi personalizzati che
vi terminano. `frame.connectivity` conserva le connessioni
`declared_hosted_joint`/`declared_nominal_joint`; `nominal_graph` aggiunge
`declared_joints` con membri, host e frazione, senza trasformarlo in un giunto
fisico. La prova è in `tests/test_custom_joint_frame.py`. La fixture
[`datum-joint-single-member-study.json`](../../examples/datum-joint-single-member-study.json)
copre un giunto datum-relative con un solo membro ancorato: il membro compare
in `declared_joints` grazie all'anchor rimappato, senza creare archi. I membri
sono deduplicati fra archi e anchor. Il telaio ordinario senza piantone
materiale resta fuori dal documento: servirebbe un nuovo documento o un
piantone proxy, quindi non è stato forzato.

La [fixture con riferimenti mobili](../../examples/relative-joint-loop-study.json)
assegna i tre nodi rispettivamente a `head_top`, `seat_top` e `rear_axle`.
Modificare le quote sposta i datum e quindi i nodi, mantenendo costanti gli
scostamenti sugli assi del telaio. Il rapporto di connettività espone il
riferimento e lo scostamento nei relativi ancoraggi, senza aggiungere un arco
al corpo scelto come riferimento.

Un telaio beam privo di piantone fisico resta fuori dal documento telaio
ordinario. Uno [studio CAD beam separato](beam-study.md) costruisce invece
solo membri esplicitamente dichiarati. Per integrare l'omissione nel modello
ordinario occorre separare
il datum di posizione sella dal tubo materiale e aggiornare in modo coerente
inserimento e foro del reggisella, manicotti, guide e accessori ospitati,
disegno, distinta, CAD e analisi che richiedono quel tubo. Non basta nascondere
il suo corpo nel disegno.

Il risultato di geometria espone `seat_fit_datum` con origine, asse e fonte
`seat_parameters`; il calcolo della posizione sella legge questo datum senza
leggere il percorso materiale `seat_path`. Per i documenti attuali il datum
è ancora derivato dai parametri del piantone e dal suo profilo personalizzato.
L'assieme sella può dichiarare un [riferimento di fit indipendente](seating-assembly.md#riferimento-sella-indipendente), senza reggisella montato o verifica d'inserimento; questo non consente ancora di rimuovere il tubo del telaio.
L'asse è un riferimento di posizione: non prova inserimento, contatto o tenuta
del reggisella. [Verifica](../../tests/test_seat_fit_datum.py)

### Mixte montata: inventario nominale

La [fixture di assieme mixte](../../examples/mixte-mounted-assembly-study.json)
conserva i due longheroni laterali e i due attacchi nominali ai foderi bassi
rettilinei. Aggiunge ruote generiche, avantreno, sella, trasmissione e freni a
corpi di studio. Le quote sono dichiarate o assunte, non misure di una bici
esistente; i codici di tubi di catalogo sono assegnazioni illustrative, senza
attribuzione a un produttore del telaio. L'assieme è un JSON
riapribile attraverso i normali comandi `assembly-solve` e `assembly-build`.

```sh
bikecraft assembly-solve examples/mixte-mounted-assembly-study.json
bikecraft assembly-build examples/mixte-mounted-assembly-study.json
```

Il modello CAD verificato comprende **81 corpi separati**: tra questi le due
piastre posteriori, cerchi/pneumatici/mozzi, forcella e manubrio, sella,
pedivelle, pedali, corone/pignoni e proxy dei freni. Non compaiono un asse
ruota come corpo separato, raggi, catena fisica, cavi o dispositivi di fissaggio;
corone e pignoni sono anelli senza denti, e forcella e morsetti sono proxy.
Le piastre hanno fori nominali da 12 mm e gli assi dichiarati delle ruote da
10 mm: questa sola differenza non prova la compatibilità dei mozzi.

A partire dalla cartella restituita dalla build, lo script opzionale
[FreeCAD](../harnesses/mixte-mounted-freecad.py) rilegge lo STEP e controlla
validità dei solidi e cilindri interni/esterni dei due longheroni e foderi.
Per questa fixture trova intersezioni grezze longherone/fodero di circa 124,9
mm³ su ciascun lato. Le compenetrazioni dei tubi a estremità piane mostrano
materiale non sgolato, non una saldatura o un giunto realizzabile.

```sh
PYTHONHOME=/Applications/FreeCAD.app/Contents/Resources \
PYTHONPATH=/Applications/FreeCAD.app/Contents/Resources/lib:/Applications/FreeCAD.app/Contents/Resources/Mod \
/Applications/FreeCAD.app/Contents/Resources/bin/python \
  docs/harnesses/mixte-mounted-freecad.py CARTELLA /tmp/mixte-mounted-freecad.json
```

Non sono state dimostrate le connessioni fisiche, la compatibilità dei freni,
le interferenze, la resistenza o la costruibilità. La fixture amplia
l'inventario geometrico, ma non chiude il criterio delle fixture fisiche
complete. [Test](../../tests/test_mixte_mounted_assembly.py)

### Nodo sull'asse di un membro

Un nodo nominale può essere dichiarato sull'asse di un membro modellato,
anziché con XYZ rispetto a un datum astratto. L'oggetto `host` indica il
membro e una frazione da 0 a 1: ad esempio
`{"id":"nodo", "host":{"tube":"rear_chain_left","fraction":0.65}}`.
I tubi che usano `joint:nodo` seguono quella posizione quando cambia l'ospite.
La dichiarazione connette nominalmente il membro e i tubi nel rapporto di
connettività; il nodo resta sulla centrolinea e non prova contatto, taglio o
saldatura. Non è ammesso `rear_axle`, che resta un datum astratto. Gli ospiti
posteriori devono essere foderi dichiarati; ospiti mancanti, omessi
o dipendenze cicliche sono respinti atomicamente.

La [fixture mixte](../../examples/mixte-hosted-joint-study.json) collega due
tubi allo stesso punto di un fodero. La [fixture beam](../../examples/beam-hosted-joint-study.json)
fa seguire due tubi allo stesso nodo sul tubo portante; il controllo del
percorso beam usa quella connessione. Entrambe sono state costruite in CAD e
riaperte in nativo e STEP. Un [testimone FreeCAD](../harnesses/hosted-joint-freecad.py)
misura indipendentemente cilindri e sovrapposizioni grezze; queste non sono
giunti realizzati. La [fixture con fodero curvo](../../examples/mixte-curved-host-study.json)
collega due membri alla metà sviluppata del fodero basso sinistro, in un
raccordo tridimensionale. Le prove misurano il punto con una rotazione
indipendente attorno all’asse dell’arco e verificano il collegamento nel
grafo nominale. La build del provino riapre nativo e STEP e verifica
ingombri e volumi dei membri aggiuntivi. Il grafo resta limitato agli ospiti supportati e non è
ancora un grafo generale di giunzioni fisiche.

Su macOS con FreeCAD installato, dopo la build sostituire `CARTELLA` con la
cartella CAD restituita:

```sh
PYTHONHOME=/Applications/FreeCAD.app/Contents/Resources \
PYTHONPATH=/Applications/FreeCAD.app/Contents/Resources/lib:/Applications/FreeCAD.app/Contents/Resources/Mod \
/Applications/FreeCAD.app/Contents/Resources/bin/python \
  docs/harnesses/hosted-joint-freecad.py CARTELLA /tmp/hosted-joint-freecad.json
```

In Studio, **Topologia del telaio → Nodi nominali XYZ** permette di scegliere
un membro e la posizione percentuale; cambiare l'ospite o la posizione aggiorna
i tubi collegati. Le vecchie dichiarazioni XYZ restano valide. [Test](../../tests/test_hosted_joint.py)
