# Guide, asole e percorsi cavi

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

## Contratto 1.0 e uso in Studio

In **Borracce e accessori → Passaggio cavi e tubi**, aggiungere una guida o una linea. La stessa voce in **Tubi e costruzione**, **Freni** e **Pedivelle e trasmissione** apre il dettaglio in **Borracce e accessori** e porta il focus al titolo. La posa e la funzione (incluso motore) si scelgono nel dettaglio della linea. Le modifiche di un dettaglio si confermano insieme. Il riepilogo elenca i raccordi e segnala i percorsi irrisolti.

- `routing` ammette `unspecified`, `external`, `internal` e `mixed`. L’assenza del campo equivale a `unspecified`; il salvataggio conserva la forma precedente.
- Per `mixed`, `internal_spans` è un elenco ordinato di coppie come `{"entry":"asola-a","exit":"asola-b"}`. Ciascuna estremità deve essere un waypoint che riferisce un’asola una sola volta nella linea. Fra intervalli deve restare un tratto esterno. Le associazioni seguono gli ID anche inserendo altri waypoint. Rimozioni, duplicati o inversioni di una transizione rendono la modifica non valida.
- Una `clip` ha diametro utile `width_mm` e luce all’imbocco `opening_mm` positiva e inferiore al diametro. L’ingombro generico è un profilo a C sfaccettato con basetta. La funzione e la posa non generano automaticamente asole o raccordi. Il materiale della linea resta indeterminato.
- I disegni laterali, in pianta e le relative tavole riportano gli ID, i tratti interni a punto e tratto blu e i percorsi irrisolti a tratteggio rosso. La tabella forature riporta le asole esplicitamente dichiarate, incluse quelle ancora senza linea. Il taglio previsto è soggetto alle verifiche CAD esistenti di sovrapposizione e topologia.
- Le chiavi di distinta sono `cable_guide:<id>`, `cable_stop:<id>`, `cable_clip:<id>` e `cable_route:<id>`. Un raccordo ha quantità uno anche con più linee. La famiglia di libreria `cable_clip` permette di applicare ed estrarre lunghezza, diametro utile e apertura preservando la posa. I preset montati conservano ID e revisione. La lunghezza nominale di una linea irrisolta è nulla. Una massa misurata diventa obsoleta al cambiamento del componente o delle guide referenziate.
- CLI `bikecraft cables progetto.json --changes …`, MCP `assembly_cables` e WASM `assembly.cables` condividono il contratto. `assembly.solve` restituisce `cables.drillings` e la distinta in `mass_properties.inventory`.

## Clip-on routing and the routing choice per line (1.4)

`routing` also accepts `clip_on`: the line runs outside the tubes on bolt-on clips. A clip-on line may reference only `clip` fittings; a `port`, `guide` or `stop` waypoint is refused with "A clip-on line can reference only clips.", and internal spans are refused as for every routing other than `mixed`. Free waypoints are allowed, so a line can be classified before its clips are placed. Choosing a routing never creates ports, clips or waypoints.

In Studio each line's row in **Passaggio cavi e tubi** has a routing choice (unspecified, external, internal, clip-on, mixed); a change is one undoable edit and keeps focus on the choice. **Mixed** opens the line editor so the internal sections can be chosen. A refusal is reported in the status line and the row returns to its previous value.

Solved classified routes report `fittings`, the guide IDs they pass through once each in waypoint order; unspecified routes keep their previous shape. Drawings and sheets draw clip-on lines dotted in green (`stroke-dasharray="3 3"`) with the legend "Clip-on line", and add a table of the classified lines (line, purpose, routing, fittings, nominal length) after the port schedule. Inventory rows `cable_route:<id>` carry `routing` (`unspecified` when absent), exported as the last cable column of Studio’s BOM CSV. [Tests](../../tests/test_cable_routing.py) · [Smoke](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_cable_clip_on_smoke.cjs)

## Feature placement, port fittings and presets (#225, #226)

Guides, stops, clips and ports take the shared `placement` of [feature-placement.md](feature-placement.md) instead of `reference`, `distance_mm` and `clock_deg`. Saved guides keep their points in the legacy basis (0° toward the drive side) and the solved guide reports `migrated_placement`. A port's `fitting` is `cable` (default), `grommet`, `electronic`, `vent` or `drain`; only ports take a fitting other than `cable`. A route cannot pass through a vent or drain hole ("A cable route cannot pass through a vent or drain hole."). Drillings report `fitting`, `preset` and `angle_deg`.

The `feature_port` library family holds the port presets: guided entry and exit ports on the down tube, electronic ports, a battery port on the seat tube, a stop, a top-tube guide, a 2 mm vent and a 4 mm drain, all marked assumed. **Frame features** edits them with the bosses; the Cable routing panel keeps a placed guide's placement, fitting and preset when it edits the rest, and routes keep their guide IDs. [Tests](../../tests/test_frame_features.py)

## Indagine iniziale dell’issue #122 (16 novembre 2026)

La funzione non è stata rimossa: è nel percorso **Tubi e costruzione → Attacchi e accessori → Guide e percorsi cavi**, con due dettagli inizialmente chiusi. **Aggiungi guida → Tipo** offre già guida esterna, fermaguaina e asola interna; **Aggiungi percorso → Funzione** distingue freno anteriore/posteriore, cambio anteriore/posteriore, dropper e altro. È un editor geometrico manuale, non una scelta immediata di installazione per linea. Non c’è un tipo motore, una clip distinta dalla guida generica o una proprietà interno/esterno del percorso.

Evidenze nel checkout `9a4d838`:

- Modello: `src/bikecraft/cables.py` e `crates/bikecraft-core/src/cables.rs`, con `cables.guides[]` (`guide`, `stop`, `port`) e `cables.routes[]` (`purpose`, diametro, raggio minimo, waypoint liberi o riferimenti a canali). Limiti: 32 guide, 12 percorsi, 32 punti per percorso. Nessun enum di posa interno/esterno o identificazione dei tratti interni; più percorsi possono condividere un raccordo multicanale.
- Nello Studio dell’epoca, `index.html` definiva il pannello e i dialoghi, `cables.js` li gestiva e `studio.js` chiamava `assembly.cables` nella stessa transazione annullabile delle altre modifiche. Sei lingue, selezione dal disegno e studio di sterzata già presenti. Il problema di reperibilità non prova una perdita dei dati.
- Libreria riutilizzabile: `data/component_library.json` contiene le famiglie `cable_guide`, `cable_port`, `cable_stop`, con un preset generico per famiglia. Applicazione/estrazione avvengono per ID della guida montata e preservano la posa. Il catalogo commerciale `data/catalog.json` non contiene componenti di queste famiglie; i preset non costituiscono una distinta di hardware commerciale verificato.
- Disegni: `drawing.py` e il crate presentation proiettano guide, marcatori delle asole e linee di tutti i percorsi; una linea tratteggiata indica un percorso non risolto, non un tratto interno. Non generano una tabella di posa/foratura per linea.
- CAD: `cables_cad.py` produce solidi delle guide, guaine nominali risolte e tagli su una parete solo su orizzontale e obliquo standard tondi diritti. Asole su piantone, sterzo, foderi e tubi sagomati restano marcatori. Il rapporto CAD distingue i tagli reali dai marcatori. Attivare una modalità interna non può quindi promettere automaticamente forature su tutti i tubi.
- Distinta: `mass_properties.py` e il corrispondente Rust non aggiungono guide, fermaguaina, asole o guaine a `modeled_ids`; `solidcraft.mass_bom_csv` esporta l’inventario di massa esistente. Si possono inserire manualmente componenti extra, ma manca una distinta cavi generata da questi dati. Le masse non vanno ricavate dagli inviluppi pieni di studio.

Storia verificata con `git log --all` e lettura GitHub via `gh`:

- [Issue #11, chiusa](https://github.com/SebastianMalara/BikeCraft/issues/11) e [PR #76, integrata](https://github.com/SebastianMalara/BikeCraft/pull/76) descrivono esplicitamente guide esterne, fermaguaina, asole, percorsi e tagli limitati. Il commit iniziale è `16e475a` (7 novembre); `44a1d43` localizza l’editor (8 novembre).
- `7973533`, `f1ae407`, `1d75b26` (9 novembre) aggiungono preset riutilizzabili di guide, asole e fermaguaina. `8f3b12b` aggiunge i solidi delle guaine; `6077e9c`, `8dfa684`, `8bad110`, `767ec47` sviluppano lo studio di sterzata e le prove CAD. Nel log consultato non emerge una precedente modalità per linea poi eliminata.

### Proposta approvata (testo storico)

Riutilizzare `cables`, senza un secondo sistema di percorsi. Aggiungere `motor` a `purpose` e una proprietà opzionale `routing` a ogni percorso: `unspecified` (compatibilità con tutti i progetti precedenti), `external`, `internal`, `mixed`. Per i percorsi misti, dichiarare intervalli fra waypoint di ingresso/uscita con modalità interna; i riferimenti ai `port` già esistenti identificano le transizioni. Una scelta di modalità non deve creare fori nascosti o inventare waypoint. La rimozione/il riordino di un punto invalida esplicitamente gli intervalli che lo usano oppure li aggiorna nella stessa transazione.

Le guide e i fermaguaina restano i raccordi condivisi già referenziati dai waypoint. Per le clip, estendere `guides.kind` con `clip` e aggiungere apertura e diametro utile all’ingombro nominale; riusare ID montato e preset, senza convertire automaticamente una guida esistente in una clip. I componenti commerciali richiedono quote e fonti proprie. Il tipo di supporto è indipendente dalla modalità interno/esterno e si sceglie per ogni raccordo, evitando una proprietà duplicata nel percorso. Se serve distinguere cavo nudo, guaina, tubo idraulico e filo elettrico, aggiungere anche `medium`, opzionale nei file precedenti; il fermaguaina non è applicabile a un tubo idraulico.

In Studio, portare **Passaggio cavi e tubi** a un ingresso diretto in **Tubi e costruzione**, con collegamento da **Freni** e **Trasmissione**. Una riga per linea mostra funzione, modalità e supporti; il dettaglio conserva l’editor attuale di waypoint e raccordi. Offrire linee freno anteriore/posteriore, cambio anteriore/posteriore e motore quando richieste, senza materializzarle tutte nel progetto. Impostazione iniziale «non specificato» sui progetti esistenti, un’azione annullabile per modifica, anteprima di raccordi/fori prima di confermare, errori e limiti visibili anche col dettaglio chiuso. Localizzare le sei lingue e mantenere lo stesso contratto CLI/MCP/WASM.

Nei disegni e nelle tavole: distinguere graficamente i tratti interni con una legenda propria (separata dal rosso/tratteggio di errore), etichettare linee e raccordi e aggiungere una tabella con ID, funzione, modalità, tubo, stazione, clock, dimensioni dell’asola e stato «taglio CAD»/«marcatore». I tagli riusano il compilatore attuale e le sue verifiche di sovrapposizione e topologia; nessun nuovo taglio sugli altri ospiti nel lotto minimo. Non dedurre forature dai soli incroci della linea col telaio.

Nella distinta: una riga per raccordo fisico unico (nessun doppio conteggio se condiviso), con ID/preset/revisione/quantità; una riga per guaina/tubo con lunghezza nominale del percorso risolto e stato, senza chiamarla lunghezza di taglio. Asole e relative lavorazioni nella tabella forature; gommini, liner, clip e viti entrano come hardware solo se dichiarati. Masse e lunghezze sconosciute restano tali; riusare snapshot/versioni per segnalare record di massa obsoleti.

Stima progettuale, non impegno: **4–7 giornate** per modello retrocompatibile Python/Rust, modalità e media, UI essenziale in sei lingue, disegni/tabelle/BOM, prove di parità e flussi tastiera/390 px/200%/salvataggio. Una sola miglioria di accesso al pannello esistente richiede circa **mezza giornata–una giornata**, ma non soddisfa classificazione per linea, forature e distinta. Fori su tubi curvi/sagomati, clip commerciali e verifica fisica sono lotti separati, da stimare sulle famiglie richieste. L’implementazione successiva è descritta nel contratto 1.0 in apertura.

## Editor geometrico

Aprire **Borracce e accessori → Passaggio cavi e tubi**. Aggiungere guide esterne, fermaguaina, clip o asole interne. Ogni guida si può selezionare dall’elenco o dal disegno. Le quattro quote principali scelgono tipo, tubo, riferimento e distanza. Nel dettaglio si regolano orientamento, dimensioni e, per le guide esterne, i canali e la distanza dal tubo.

La distanza segue la lunghezza sviluppata dall’estremità selezionata. Obliquo, piantone e sterzo iniziano dal basso. L’orizzontale inizia dalla giunzione sella e i foderi dal lato telaio. Il clock 0° punta verso la trasmissione, 90° verso l’alto e 180° sul lato opposto. Le guide hanno da uno a quattro canali numerati, con supporto e aperture nominali. Il fermaguaina ha una battuta sul lato verso la fine del tubo. Il montaggio della battuta, la bulloneria e il contatto con il profilo richiedono verifica sul componente reale.

## Percorsi

Ogni percorso rappresenta un circuito distinto. Un punto libero usa le coordinate del telaio in millimetri, con origine al BB, X avanti, Y a sinistra e Z in alto. Un punto associato a una guida segue il centro del canale scelto quando cambia la geometria.

Le curve ai punti liberi sono archi circolari tangenti. Il raggio disponibile considera entrambi gli archi quando condividono un tratto. Una svolta su un canale vincolato o un’inversione esatta richiede di spostare o aggiungere punti. BikeCraft mostra il tracciato tratteggiato e segnala il vincolo che impedisce di risolvere il percorso. Quando il raggio entra, la lunghezza include gli archi. Il risultato riguarda la linea d’asse di studio. Allineamento del cavo nel foro, contatti con pareti, sterzata, accessibilità e lunghezza da tagliare richiedono altre verifiche.

## CAD e interoperabilità

SolidCraft e STEP includono i solidi di studio delle guide esterne e le aperture su una parete dei tubi tondi standard obliquo e orizzontale. Il controllo CAD verifica le superfici delle estremità tonde e il volume residuo del tubo. Le asole sui tubi sagomati, sul piantone, sullo sterzo e sui foderi sono marcatori di posizione nelle viste 2D. Le viste 2D e il rapporto geometrico mantengono la linea d’asse. Per i percorsi risolti, il CAD della posa salvata aggiunge cilindri e archi a sezione piena circolare come corpi separati. Il rapporto CAD verifica dimensioni e volumi dei segmenti e la riapertura nativa e STEP. Nella fixture delle cinque guaine si ottengono 15 corpi, che restano verificabili anche aggiornando il diametro di un percorso nella revisione CAD. Esclude con motivo i percorsi non risolti, gli archi con raggio non adatto alla sezione e i segmenti sotto 0,01 mm. Se i segmenti modellabili superano 64, il CAD mantiene le guide senza costruire le guaine. Questi solidi rappresentano l’ingombro nominale dei segmenti. Rimangono da verificare unione, interferenze, deformazione e lunghezza durante il movimento. Aperture potenzialmente sovrapposte sullo stesso tubo richiedono distanze o angoli diversi per generare il CAD.

Via CLI, usare `bikecraft cables progetto.json --changes '{"guides":[{"id":"obliquo","channels":4}]}'`. Via MCP, `assembly_cables` accetta `document` e `changes`. Le proprietà `guides` e `routes` sostituiscono ciascuna la propria lista. Il valore `null` rimuove l’intera configurazione. Una guida referenziata da un percorso va prima sostituita o rimossa dal percorso.

[Routing geometry and CAD tests](../../tests/test_cables.py)

## Studio di sterzata campionata

`project.cable_steering` ricalcola le linee e gli archi delle guaine alle pose dichiarate senza modificare il progetto. Usa l’asse di sterzo del quadro e la convenzione della mano destra rispetto all’asse rivolto verso l’alto. In `configuration.moving_waypoints`, associa l’ID di ogni percorso da studiare agli indici dei punti liberi solidali allo sterzo, contando da **1** anche i punti che fanno riferimento a una guida. Le guide e i punti liberi non elencati restano fissi. I percorsi senza dichiarazione di movimento sono esclusi dallo studio. Cambiando l’ordine dei punti nel progetto, aggiorna gli indici nella configurazione.

`from_deg` e `to_deg` devono definire un intervallo crescente entro ±70°, con valori predefiniti −70° e +70°. `step_deg` è il passo massimo richiesto, da 1° a 35°, con valore predefinito 10°. Il modello divide l’intervallo in passi uniformi, includendo entrambi gli estremi, e restituisce il passo effettivo.

Per ogni percorso il rapporto distingue le pose fattibili da quelle con punti angolosi, lunghezza insufficiente o geometria non risolvibile. L’inviluppo cartesiano contiene solo le pose fattibili campionate, con un margine pari al raggio della guaina e, per i percorsi con archi, alla saetta massima usata per coprire gli archi fra i punti campionati dell’asse della guaina. Se nessuna posa è fattibile, l’inviluppo è assente. La verifica riguarda la possibilità di costruire un percorso alla singola posa. Non impone lunghezza costante, gioco, attrito o continuità tra pose. Il controllo facoltativo delle borracce è descritto sotto.

L'[esempio con cinque guaine](../../examples/cable-steering-study.json) è un assieme illustrativo. I primi due punti di ogni percorso ruotano insieme allo sterzo, il terzo resta su una guida fissa. La guaina del reggisella telescopico usa un raggio di curvatura dichiarato che non è fattibile in due delle nove pose. I valori non provengono da misure di componenti reali.

```sh
bikecraft core-run examples/cable-steering-study.json
bikecraft cable-steering progetto.json --configuration sterzata-cavi.json
```

Su MCP, `project_cable_steering` accetta `document` e `configuration`. In Studio, **Passaggio cavi e tubi → Studia sterzata guaine** seleziona temporaneamente i punti liberi che ruotano, quindi analizza l’intervallo senza modificare il progetto. Le guide restano fisse; i percorsi senza punti selezionati sono esclusi. Ogni guaina riporta conteggi, pose e limiti campionati; un inviluppo assente indica che nessuna posa campionata era fattibile. Cambiare impostazioni o progetto invalida il rapporto.

## Borracce fisse nelle pose campionate

In Studio, sotto **Passaggio cavi e tubi → Studia sterzata guaine**,
apri **Controllo borracce** e attiva la verifica. Il riepilogo di ciascuna
guaina conta le coppie posa–borraccia sovrapposte e indeterminate. Apri
la guaina per leggere identificatore, esito e intervallo di luce della
singola coppia. Se il telaio non ha borracce fisse, il rapporto lo indica
per le guaine con pose fattibili.

CLI e MCP accettano `include_frame_bottles: true` nella configurazione. Per ogni
posa fattibile, `bottle_clearances` contiene una riga per ciascuna borraccia
cilindrica risolta e montata su obliquo, orizzontale, piantone o sterzo. Ogni
tratto rettilineo e arco della linea d'asse è suddiviso in intervalli lunghi
circa 5 mm, con al massimo 32 suddivisioni per tratto. La distanza con segno
dal centro alla superficie della borraccia meno il raggio della guaina dà un
limite superiore e un centro testimone; sottraendo metà della lunghezza del
maggiore intervallo per tratto si ottiene un limite inferiore conservativo,
per la proprietà 1-Lipschitz della distanza. Un limite superiore negativo
mostra una sovrapposizione nei solidi nominali; `separated` richiede un limite
inferiore positivo, altrimenti il risultato è `indeterminate`.

Le righe riguardano solo le pose calcolate, non gli angoli intermedi: anche
se tutte separate, l'intervallo può contenere un'interferenza. Per una posa
non fattibile il campo è null; senza borracce fisse è un oggetto vuoto. Gabbie,
guide, telaio, mani, deformazione e attrito restano esclusi. La richiesta è
respinta prima del calcolo se il limite conservativo di lavoro supera un
milione di valutazioni; ridurre percorsi, pose o borracce. Lo studio non cambia
il progetto e il nuovo controllo parte disattivato.

## Inviluppo esterno per tutti gli angoli

Ogni percorso studiato include anche `continuous_outer_envelope_mm`, un
parallelepipedo conservativo che contiene la guaina nominale di **ogni posa
geometricamente fattibile** nell'intervallo dichiarato, inclusi gli angoli
intermedi non campionati. È distinto da `sampled_envelope_mm` e può essere
molto più ampio. Se un riferimento guida non è disponibile, il limite è
assente oppure la richiesta viene respinta durante la risoluzione.

Ogni punto solidale allo sterzo descrive una rotazione rigida: ciascuna
coordinata è `c + a cos(θ) + b sin(θ)`. Si valutano estremi dell'intervallo
e punti stazionari interni; i waypoint fissi restano invariati. L'inviluppo
convesso dei waypoint contiene tutti i rettilinei. Per ogni arco tangente
ammesso, minore di 180°, le due tangenti agli estremi e la loro corda formano
un triangolo che contiene l'arco; i due punti di tangenza appartengono ai
segmenti adiacenti, quindi anche il triangolo è nell'inviluppo dei waypoint.
Allargando il parallelepipedo dei waypoint del raggio della guaina e di un
margine numerico si ottiene il limite esterno, senza interpolare pose. Il margine
in più copre anche la tolleranza del risolutore sul raggio: usando la diagonale
del parallelepipedo dei waypoint come limite della lunghezza fra due punti,
limita la possibile eccedenza dei punti di tangenza oltre i segmenti.

È una garanzia di contenimento condizionata alla posa fattibile, non dimostra
che esista una soluzione per ogni angolo o che la guaina mantenga lunghezza
costante. Non è un volume occupato esatto e non dimostra assenza di collisioni,
deformazioni o attrito. Gli esiti di fattibilità e interferenza delle singole
pose rimangono campionati. [Prove](../../tests/test_cable_steering.py)

In Studio il limite continuo compare sotto il riepilogo di ciascuna guaina,
separato dall’inviluppo campionato. I minimi e i massimi sono arrotondati
verso l’esterno al decimo di millimetro. I limiti restano visibili anche
quando nessuna posa campionata è fattibile.

La prova CAD opzionale ricrea la posa a 17,25° con una rotazione quaternionica
dei waypoint. Verifica che i limiti misurati di tutti i 15 corpi delle cinque
guaine, dopo riapertura SolidCraft e STEP, rientrino nel parallelepipedo continuo.
[Prova CAD fuori griglia](../../tests/test_cables.py)

## Angled ports and slots (#227)

A port may carry a drilling `tool`. Without one it is drilled along its saved facing, as before.

```json
"tool": {"axis": "normal", "tilt_along_deg": 30, "tilt_side_deg": 0, "slot_angle_deg": 0, "end_radius_mm": 2}
```

| Field | Meaning | Default | Limits |
| --- | --- | --- | --- |
| `axis` | Starting direction: the true surface `normal` or the `radial` direction from the section centre | `normal` | |
| `tilt_along_deg` | Leans the tool's outward axis toward the member end (negative: toward the start). The tool drills inward, toward the start for a positive tilt | 0 | ±60° |
| `tilt_side_deg` | Then leans it in the positive angular sense of [feature-placement.md](feature-placement.md) | 0 | ±60° |
| `slot_angle_deg` | Turns the slot's long side from the member direction about the tool axis, in the positive angular sense | 0 | ±90° |
| `end_radius_mm` | Corner radius of the slot ends. Half the width is a full round end | `width_mm / 2` | 0 to `width_mm / 2` |

The slot is the port's `length_mm` × `width_mm`, measured in the plane normal to the tool axis. Only ports take a tool. The Python reference engine refuses documents that use one, so these need the native core.

The solved guide and its drilling report `tool`:

- `tool_axis`: the outward tool axis. `tool_angle_deg`: its angle from the surface normal. `slot_axis`: the slot's long side.
- `opening`: where the tool, swept along its axis, meets the outer wall. `points_mm` holds 48 wall points. `developed_mm` holds the same points as [along, around] millimetres from the feature: along the member from its station, and around the outline from its perimeter position in the positive sense. `along_mm` and `around_mm` give the opening's extent. Each point is solved on the section at its own station. That is exact on straight round and oval tubes. On curved or tapered hosts it follows the local section, and on aero sections the sampled outline.
- `cut_limits`: why the port is a marker and not a CAD cut. Since the CAD feature adapter (#231) cuts any tool angle and slot shape, the only limit is `host`: the port is not on the top, down, seat or head tube or the BB shell, or its section is not round or oval (other section shapes are tracked in #248). With no limits, `port_status` is `cad_cut`: the native plan and STEP cut the opening through one wall ([step-ocp.md](step-ocp.md#frame-features-in-the-native-plan-231)). The Python reference engine, which takes no tool, still reports `straight_round_host` for its radial stadium cut on the round down and top tubes.

Routes through a port with a tool pass it along the tool axis. The housing comes from outside, bends onto the axis, passes the port, and bends again inside. On each side a corner on the axis line carries a tangent arc of the route's bend radius that ends exactly at the port. If no corner fits, the port is reported as a sharp waypoint. If neighbouring bends need more length than the segments have, the route is `insufficient_length`. Each route reports `port_entries` with the waypoint number, the direction (`in` or `out`) and the bend before and after, in degrees. A port without a tool keeps the old rule: the route must pass straight through it.

The port schedule adds a **Tool** column with the tool angle. **Size** adds the end radius when it is not a full round end (`R1`) and the slot turn (`∠15°`). **Operation** lists the cut limits after **Marker**. In **Frame features**, a port shows the tool axis, both tilts, the slot rotation and the end radius. The resolved part shows the tool angle, the wall opening and the operation with its limits. [Tests](../../crates/bikecraft-core/src/feature_tests.rs) · [CLI and MCP tests](../../tests/test_frame_features.py) · [Handoff fixture](../../tests/fixtures/feature_placement/handoff.json) (`tilted_slot_port`)

## Vents and drains (#229)

Vents and drains are ports with `fitting: vent` or `drain`, placed with the shared placement like any other hole. They may be 2 mm long and wide (other ports start at 3 mm); the `vent-2` preset is a 2 mm hole, `drain-4` a 4 mm one. A route never passes through them.

**Sealed tubes.** `frame.workshop` and the preview report `venting`. Sealing is inferred only where it is clear: the top and down tubes end on other tubes at both ends, so they are sealed; the seat tube (open at the seat post) and the head tube are open. The stays depend on their dropouts and caps, so they stay `uncertain` until marked. The cable layout's `sealed_tubes` holds the marks (`{"chain_left": true, "top_tube": false}`, true for sealed); a mark overrides the inference for that tube, and removing it infers again. Any hole into a tube vents it: a port of any fitting on the tube, the hole under a boss, or a shell hole inside the tube's footprint (the shell is open at both ends).

**Proposals.** For each sealed tube with no vent, `venting.tubes[].proposal` holds one 2 mm vent (`guide`, a full port record) and where it hides: the down tube's vent goes in the shell, inside the down tube's footprint, so the tube covers it; the others sit underneath just past the joint at the tube's start, at `R / sin θ + r / tan θ + 6 mm` (R the host radius, r the tube radius, θ the angle between them), without a miter study. `proposed_vents` lists them all, `unvented` the sealed tubes still without a vent and `uncertain` the unmarked stays without one. Adding `proposed_vents` to the guides is one edit; afterwards nothing is proposed again.

**Low points.** `low_points` names where water collects: under the shell on its centre plane, at the foot of the seat tube, and at each chainstay's lower end, underneath. Each lists its station, surface point and existing drains; a low point with none has a 4 mm drain in `proposed_drains`. The drain keeps 3 mm of wall from every other hole on the tube: under the shell it moves 12 or 20 mm along the shell axis (a cable-guide boss usually sits on the centre plane), at the seat tube's foot up the tube. When every candidate meets a hole the low point is listed with `blocked_by_hole` and no proposal.

**Heat advisory.** `venting.warnings` names each sealed tube with no vent when one of its joints is TIG welded, fillet brazed or lug brazed, read from the effective joining method ([joining.md](joining.md)). Bonded joints and joints with no method add no heat. The warning is advice and does not block anything.

In the app, **Frame › Vents and drains** shows each tube's sealing and what vents it, lets you mark a tube sealed, open or automatic, previews the proposed vents and drains, and adds them with one button each (one undo step). [Tests](../../crates/bikecraft-core/src/feature_tests.rs)
