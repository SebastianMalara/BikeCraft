# Boss, gabbie e borracce

In **Tubi e costruzione → Attacchi e accessori**, aggiungi un gruppo oppure selezionalo nel disegno o nell’elenco. Si possono montare da uno a tre boss nominali M5 su obliquo, orizzontale, piantone, tubo sterzo e foderi della forcella generica. La misura parte da una delle due estremità. L’ordine del riferimento va dal movimento centrale verso l’alto per obliquo e piantone, dal piantone allo sterzo per l’orizzontale, dal basso verso l’alto per il tubo sterzo e dalla corona all’asse ruota per i foderi.

La rotazione vale 0° verso sinistra, 180° verso destra e +90° verso il prodotto vettoriale della tangente canonica del tubo con il lato sinistro. L’interasse segue la lunghezza sviluppata della mezzeria. Sui tubi sagomati si valuta la sezione al punto esatto della stazione, con interpolazione delle quote del grezzo e orientamento locale. Per le sezioni rettangolari e aero il contatto segue il contorno poligonale del modello di studio. Gli attacchi seguono le modifiche ai tubi. Una modifica che porta un boss oltre il tratto utile viene rifiutata.

Le facce dei boss sono centrate sulla direzione radiale della sezione. La gabbia rigida viene disegnata quando almeno due facce seguono il passo nominale e hanno scarti massimi entro 0,5 mm e 2° rispetto al binario della prima faccia. In caso contrario rimangono visibili i boss e Studio mostra il problema. La gabbia generica usa un binario e due anelli. La borraccia è opzionale, con diametro, altezza e posizione della base rispetto al primo boss. Le tolleranze riguardano solo il modello di studio. Interferenze fra parti, accesso generale alla bulloneria, materiali, filetti e portate sono verifiche separate. I boss hanno un foro nominale da 5 mm nel CAD e restano corpi separati dal tubo.

## CLI e MCP

`bikecraft accessories progetto.json attacchi.json` restituisce il documento aggiornato. Il secondo file contiene una lista come `[{"id":"obliquo","tube":"down_tube","count":3,"equipment":"cage"}]`. Via MCP, `assembly_accessories(document, mounts)` restituisce anche le facce dei boss, gli scarti di allineamento e i solidi. Una lista vuota rimuove gli attacchi. La distinta considera il gruppo a massa sconosciuta finché non viene registrata una massa.

## Model scope

Bosses and cages use positions along the developed tube centreline and generic shapes. Adapters and commercial components need separate models. [Tests](../../tests/test_accessories.py)

## Feature placement, threads and presets (#225, #226)

A mount can carry a `placement` instead of `reference`, `distance_mm` and `clock_deg`: start, end, a named joint centre, the outer miter edge at either end or a percentage of the length, then an angle from the top of the tube, a developed perimeter or a flat face with an offset. The convention, the legacy basis (0° to the left, as above) and the migration are in [feature-placement.md](feature-placement.md). Saved legacy mounts keep their points; the solved mount reports `migrated_placement`, the same point in the new convention.

`thread` is `M5` (default), `M4`, `M5_rivnut` or `plain`. A plain hole takes `bore_diameter_mm` (3–12 mm) and the threads take none. The solved mount reports `thread`, `bore_mm` and `tube_hole_mm`: the nominal hole in the tube, 7 mm for an M5 rivnut, otherwise the bore. Mounts also sit on the stays (`chain_left`, `chain_drive`, `seat_left`, `seat_drive`) for eyelets, and on `bb_shell` for threaded shell holes such as a cable guide bolt (#228); the shell host and its footprint check are in [feature-placement.md](feature-placement.md#bottom-bracket-shell-host-228). `preset` records the library preset a mount came from.

The `feature_boss` library family holds the boss presets: M5 bottle bosses 64 mm apart on the down and seat tubes, an M4 boss, M5 rivnuts, rack eyelets on both seat stays and an M5 boss for a cable guide under the bottom bracket shell. Every value is marked assumed; check the parts used. **Frame features** (Telaio › Forma) lists the features by host tube, adds a preset, duplicates with a fresh ID, deletes, and edits the placement, thread and boss sizes with their ranges. Markers on the side sheet and in 3D open the same editor. [Tests](../../tests/test_frame_features.py)

## Accesso nominale ai boss

`project.boss_access` studia il verso nominale di inserimento e una capsula utensile dichiarata, alla posa salvata. Richiede `configuration` con `tool_radius_mm` fra 1 e 30 e `approach_length_mm` fra 5 e 300. La linea centrale parte dal centro della faccia del boss e si estende verso l’esterno lungo l’asse del boss per la lunghezza dichiarata; la direzione di inserimento punta verso l’interno. La capsula include due semisfere: quella alla faccia si estende all’interno del boss nominale per il raggio dichiarato. È un inviluppo di studio, non una forma verificata di utensile.

Per ogni boss il rapporto confronta la capsula con i cilindri delle borracce modellate, inclusa l’eventuale borraccia sullo stesso attacco. Il primo dei 129 campioni della linea centrale entro 0,0000001 mm dal minimo campionato dà il testimone e il limite superiore con margine. Il limite inferiore parte dal minimo campionato e sottrae metà del passo e il margine numerico. `separated` dimostra la separazione solo per quella coppia di inviluppi; `overlap` dimostra un’intersezione dei modelli; `indeterminate` comprende lo zero. Senza borracce lo stato del confronto con le borracce è `not_evaluated`. Altri oggetti, utensili reali, viti, dita e il percorso di un utensile non assiale restano fuori dal controllo predefinito. Nessuna assenza di sovrapposizione prova montaggio o sicurezza.

Usa `bikecraft boss-access progetto.json --configuration utensile.json` oppure MCP `project_boss_access(document, configuration)`. La richiesta non modifica il progetto. [Prove](../../tests/test_boss_access.py)

Imposta `include_frame_tubes: true` in configurazione per aggiungere `frame_tube_pairs`. Il motore confronta la stessa capsula con gli inviluppi pieni di orizzontale, obliquo e sterzo presenti. Il tubo che ospita il boss è escluso perché il contatto con l’attacco è previsto. Il rapporto distingue forma analitica e profilo con limiti conservativi e conserva il punto testimone. Una sovrapposizione riguarda gli inviluppi alla posa salvata. La prova contiene un punto all’interno sia dell’orizzontale sia dell’ingombro utensile, con lo sterzo separato. Il piantone richiede l’opzione distinta descritta sotto; foderi, altri componenti e accessibilità complessiva richiedono verifiche separate.

Con `include_seat_tube: true` il rapporto aggiunge la coppia con il piantone,
tranne quando ospita il boss. Per il piantone standard rettilineo usa l'inviluppo
circolare pieno; un piantone personalizzato usa il suo profilo risolto e i
limiti conservativi esistenti. La parete e il foro non sono considerati. Se il
piantone standard è piegato, la riga indica `not_evaluated` e
`standard_bent_seat_not_supported`: non implica separazione. L'opzione è
indipendente da `include_frame_tubes` e parte disattivata, così i risultati delle
richieste precedenti rimangono invariati. Il controllo riguarda soltanto la
capsula e il piantone nominali alla posa salvata, non la compatibilità fisica
della vite o l'accesso a componenti e utensili non modellati.

### Orientamento dichiarato dell’utensile

Nel JSON della configurazione CLI o MCP, `tool_approach` seleziona un
solo boss esistente (indice da uno) e dichiara il verso uscente della
capsula nelle coordinate XYZ del telaio.

```json
{"tool_radius_mm":2,"approach_length_mm":80,"include_rear_rack":true,
 "tool_approach":{"mount_id":"seat","boss_index":1,
                  "outward_direction":[0.8660254037844386,0.5,0]}}
```

Il vettore deve avere norma uno entro 0,000001. Il motore lo normalizza
e richiede una proiezione sul verso uscente del boss maggiore di
0,000001. Una destinazione assente o una direzione tangente o entrante
rifiuta la richiesta. La riga scelta riporta l’angolo fra i due assi e
la capsula inclinata con origine sulla faccia. `insertion_direction`
continua a descrivere l’asse nominale della vite. Gli altri boss
mantengono la capsula coassiale. Le stesse distanze limitate si
applicano a tutti gli ostacoli richiesti.

Il risultato riguarda un solo ingombro statico. Per stabilire se
l’utensile può raggiungere quella posa, ruotare o serrare la vite
servono geometria reale, percorso e spazio operativo. In Studio, apri
**Accesso ai boss → Orientamento utensile** e attiva la casella per
scegliere un boss e inserire il vettore. La casella parte disattivata.
[Prove](../../tests/test_boss_access.py)

### Ostacoli del portapacchi

Con `include_rear_rack: true`, `rear_rack_pairs` confronta la capsula del
boss con il parallelepipedo orientato della piattaforma e i quattro cilindri
finiti delle aste del portapacchi alla posa salvata. Gli stessi limiti dei
confronti con le borracce valgono per ciascuna coppia. Senza portapacchi il
rapporto restituisce `rear_rack_status: not_evaluated` e nessuna coppia.
Le prove geometriche includono un centro utensile interno alla piattaforma
e un centro utensile interno a un’asta, in due configurazioni separate.
Il portapacchi è un ostacolo per la bulloneria dei boss accessori. I suoi
punti di ancoraggio descrivono posizioni di studio, mentre assi dei fori,
ingombri dei propri fissaggi e accessibilità fisica richiedono altre quote.
In Studio, seleziona l’attacco in **Accesso ai boss**, attiva **Includi il
portapacchi come ostacolo** e ricalcola. La spunta parte disattivata.
L’opzione è disponibile anche via CLI e MCP.

### Anelli della gabbia nominale

Con `include_cage_rings: true`, lo stesso comando CLI e tool MCP
aggiungono `cage_ring_pairs` per ogni boss. Ogni confronto usa il
solido anulare risolto, con asse, raggi interno ed esterno e
spessore. La distanza firmata dal solido si calcola nella sezione
radiale–assiale. La capsula usa gli stessi campioni e limiti
conservativi del confronto con la borraccia, con un testimone
nella posizione misurata. Anche gli anelli della gabbia del boss
entrano nel confronto. Gli anelli che rappresentano i boss restano
separati dai corpi della gabbia.

Il binario pieno del modello non rappresenta i fori per la bulloneria.
`cage_rail_pairs` lo elenca come `not_evaluated`. Un anello separato
dall’inviluppo non basta a dimostrare l’accesso all’attacco.
La prova distingue la sovrapposizione con un anello e la separazione
dal secondo con distanze indipendenti. L’opzione è disattivata per
impostazione predefinita. Foderi, viti, utensile reale e
accessibilità di montaggio restano verifiche separate.

### Esperimento CAD: gabbia e corridoio cilindrico

La prova opzionale `BIKECRAFT_INTEGRATION=1 pytest tests/test_cage_corridor_study.py`
genera una gabbia a U sintetica, la esporta in STEP e la colloca con il normale
percorso di accessorio fornito. Dopo la riapertura identifica il corpo e verifica
la sua posizione; confronta poi due cilindri nominali dichiarati con quel solo
corpo mediante `inspect.clearance`. Per un cilindro dimostra sovrapposizione con
volume prossimo a `16π` mm³ (tolleranza 0,02 mm³); per l'altro verifica una luce
di 9 mm con un calcolo indipendente. I cilindri esistono solo nella sessione
di prova e non modificano i file pubblicati.

Il job di posizionamento di un accessorio STEP può eseguire facoltativamente
un controllo dello stesso tipo su un boss del progetto. Per la CLI aggiungi
`--boss-cylinder controllo.json` a `mount-accessory`; in MCP passa lo stesso
oggetto come `corridor_check` a `project_task_mount_supplied_accessory`:

```json
{"mount_id":"water", "boss_index":1, "tool_radius_mm":2, "approach_length_mm":40}
```

L'identificativo e l'indice individuano esattamente un boss esistente; la sua
faccia e il suo verso sono risolti da `project.boss_access`. Un boss assente o
una posa non valida bloccano la richiesta. Il rapporto `boss_cylinder_clearance`
confronta il solo solido STEP posizionato con un cilindro finito dalla faccia
verso l'esterno; indica i datum usati e la direzione di inserimento opposta.
Il cilindro non include le semisfere della capsula di `project.boss_access`.
Un'interrogazione CAD non verificabile restituisce `unknown`; contatto o quasi
contatto non vengono dichiarati separati. Il controllo è facoltativo e il
cilindro temporaneo non entra nei file CAD. Non verifica accessibilità fisica,
altri ostacoli, forma reale dell'utensile, fissaggi o resistenza.

Il controllo completo della capsula è un'opzione distinta: in CLI usare
`--boss-capsule controllo.json`; in MCP passare lo stesso oggetto come
`capsule_check` a `project_task_mount_supplied_accessory`. Non si possono
richiedere insieme i due controlli. In assenza dell'opzione il comportamento
preesistente non cambia.

Il rapporto `boss_capsule_clearance` confronta il solo STEP con tre solidi
CAD temporanei: cilindro finito e sfere centrate alle due estremità. I tre
risultati `parts` sono conservati separatamente: le loro compenetrazioni non
vengono sommate, perché i solidi si sovrappongono. Se tutte le parti sono
separate, `distance_mm` è la minore delle distanze; una parte non verificabile
rende il risultato complessivo `unknown`. Contatti e quasi contatti non sono
separazione. I corpi temporanei non entrano nei file nativo e STEP pubblicati.
La geometria è un inviluppo nominale: altri ostacoli, attrezzo e accesso fisico
restano da verificare. La prova CAD usa una lastra che manca il cilindro ma
interseca una calotta e confronta il volume con la formula della calotta,
entro una tolleranza numerica dichiarata nei test.

### Inserimento assiale di una vite dichiarata

Per verificare l'inviluppo di una vite contro una gabbia o un adattatore STEP,
passa `--boss-fastener vite.json` a `mount-accessory` oppure
`fastener_check` a `project_task_mount_supplied_accessory`. Puoi richiederlo
da solo o insieme a un controllo utensile (cilindro oppure capsula). Nella
richiesta combinata, `mount_id` e `boss_index` devono coincidere. Il boss
deve esistere nel progetto. I due confronti usano la stessa faccia e lo
stesso asse nominale e un solo STEP posizionato. Il rapporto conserva
separati `boss_fastener_clearance` e l'esito dell'utensile.

```json
{"mount_id":"water","boss_index":1,"seated_head_offset_mm":2,
 "head_diameter_mm":4,"head_height_mm":4,"shank_diameter_mm":2,
 "shank_length_mm":10,"insertion_travel_mm":20}
```

La distanza tra faccia del boss e sottotesta seduto si misura verso
l'esterno. La testa si estende da quel piano verso l'esterno e il gambo
verso l'interno. All'inizio dell'inserimento entrambi sono traslati verso
l'esterno della corsa dichiarata. La direzione d'inserimento riportata
punta lungo l'asse verso la faccia del boss. Per ciascun cilindro, l'unione
delle pose durante quella traslazione è un cilindro coassiale della stessa
sezione, prolungato verso l'esterno della corsa.

`boss_fastener_clearance` distingue la posa seduta da tutto il tratto
d'inserimento e conserva gli esiti separati di testa e gambo. Le
compenetrazioni delle due parti non vengono sommate. Se un'interrogazione
CAD è indeterminata, il rispettivo esito aggregato è `unknown`. I solidi
temporanei sono creati dopo il salvataggio e non entrano nei file nativo e
STEP. Nel provino la posa seduta ha 12 mm di luce, ma durante l'inserimento
la testa interseca un fianco della gabbia mentre il gambo e un utensile di
raggio 1 mm mantengono 0,5 mm di luce. Ogni confronto riguarda il proprio
inviluppo dichiarato e il solo solido STEP posizionato. Geometria reale di
vite e filetti, serraggio, attrezzo, altri ostacoli e accessibilità fisica
richiedono verifiche distinte.
[Prova CAD, CLI e MCP](../../tests/test_cage_corridor_study.py)
