# Guide, asole e percorsi cavi

Aprire **Tubi e costruzione → Attacchi e accessori → Guide e percorsi cavi**. Aggiungere guide esterne, fermaguaina o asole interne. Ogni guida si può selezionare dall’elenco o dal disegno. Le quattro quote principali scelgono tipo, tubo, riferimento e distanza. Nel dettaglio si regolano orientamento, dimensioni e, per le guide esterne, i canali e la distanza dal tubo.

La distanza segue la lunghezza sviluppata dall’estremità selezionata. Obliquo, piantone e sterzo iniziano dal basso. L’orizzontale inizia dalla giunzione sella e i foderi dal lato telaio. Il clock 0° punta verso la trasmissione, 90° verso l’alto e 180° sul lato opposto. Le guide hanno da uno a quattro canali numerati, con supporto e aperture nominali. Il fermaguaina ha una battuta sul lato verso la fine del tubo. Il montaggio della battuta, la bulloneria e il contatto con il profilo richiedono verifica sul componente reale.

## Percorsi

Ogni percorso rappresenta un circuito distinto. Un punto libero usa le coordinate del telaio in millimetri, con origine al BB, X avanti, Y a sinistra e Z in alto. Un punto associato a una guida segue il centro del canale scelto quando cambia la geometria.

Le curve ai punti liberi sono archi circolari tangenti. Il raggio disponibile considera entrambi gli archi quando condividono un tratto. Una svolta su un canale vincolato o un’inversione esatta richiede di spostare o aggiungere punti. BikeCraft mostra il tracciato tratteggiato e segnala il vincolo che impedisce di risolvere il percorso. Quando il raggio entra, la lunghezza include gli archi. Il risultato riguarda la linea d’asse di studio. Allineamento del cavo nel foro, contatti con pareti, sterzata, accessibilità e lunghezza da tagliare richiedono altre verifiche.

## CAD e interoperabilità

SolidCraft e STEP includono i solidi di studio delle guide esterne e le aperture su una parete dei tubi tondi standard obliquo e orizzontale. Il controllo CAD verifica le superfici delle estremità tonde e il volume residuo del tubo. Le asole sui tubi sagomati, sul piantone, sullo sterzo e sui foderi sono marcatori di posizione nelle viste 2D. Le viste 2D e il rapporto geometrico mantengono la linea d’asse. Per i percorsi risolti, il CAD della posa salvata aggiunge cilindri e archi a sezione piena circolare come corpi separati. Il rapporto CAD verifica dimensioni e volumi dei segmenti e la riapertura nativa e STEP. Nella fixture delle cinque guaine si ottengono 15 corpi, che restano verificabili anche aggiornando il diametro di un percorso nella revisione CAD. Esclude con motivo i percorsi non risolti, gli archi con raggio non adatto alla sezione e i segmenti sotto 0,01 mm. Se i segmenti modellabili superano 64, il CAD mantiene le guide senza costruire le guaine. Questi solidi rappresentano l’ingombro nominale dei segmenti. Rimangono da verificare unione, interferenze, deformazione e lunghezza durante il movimento. Aperture potenzialmente sovrapposte sullo stesso tubo richiedono distanze o angoli diversi per generare il CAD.

Via CLI, usare `bikecraft cables progetto.json --changes '{"guides":[{"id":"obliquo","channels":4}]}'`. Via MCP, `assembly_cables` accetta `document` e `changes`. Le proprietà `guides` e `routes` sostituiscono ciascuna la propria lista. Il valore `null` rimuove l’intera configurazione. Una guida referenziata da un percorso va prima sostituita o rimossa dal percorso.

P33 è parziale nella matrice di copertura. Il registro dei confronti diretti con BikeCAD Pro rimane a **1/90**. [Prove](../../tests/test_cables.py) · [Documentazione BikeCAD](https://www.bikecad.ca/cable_guides) · [Riferimento dalle estremità](https://www.bikecad.ca/version_13) · [Registro](bikecad-parity-ledger-v1.md)

## Studio di sterzata campionata

`project.cable_steering` ricalcola le linee e gli archi delle guaine alle pose dichiarate senza modificare il progetto. Usa l’asse di sterzo del quadro e la convenzione della mano destra rispetto all’asse rivolto verso l’alto. In `configuration.moving_waypoints`, associa l’ID di ogni percorso da studiare agli indici dei punti liberi solidali allo sterzo, contando da **1** anche i punti che fanno riferimento a una guida. Le guide e i punti liberi non elencati restano fissi. I percorsi senza dichiarazione di movimento sono esclusi dallo studio. Cambiando l’ordine dei punti nel progetto, aggiorna gli indici nella configurazione.

`from_deg` e `to_deg` devono definire un intervallo crescente entro ±70°, con valori predefiniti −70° e +70°. `step_deg` è il passo massimo richiesto, da 1° a 35°, con valore predefinito 10°. Il modello divide l’intervallo in passi uniformi, includendo entrambi gli estremi, e restituisce il passo effettivo.

Per ogni percorso il rapporto distingue le pose fattibili da quelle con punti angolosi, lunghezza insufficiente o geometria non risolvibile. L’inviluppo cartesiano contiene solo le pose fattibili campionate, con un margine pari al raggio della guaina e, per i percorsi con archi, alla saetta massima usata per coprire gli archi fra i punti campionati dell’asse della guaina. Se nessuna posa è fattibile, l’inviluppo è assente. La verifica riguarda la possibilità di costruire un percorso alla singola posa. Non impone lunghezza costante, gioco, attrito o continuità tra pose. Il controllo facoltativo delle borracce è descritto sotto.

L'[esempio con cinque guaine](../../examples/cable-steering-study.json) è un assieme illustrativo. I primi due punti di ogni percorso ruotano insieme allo sterzo, il terzo resta su una guida fissa. La guaina del reggisella telescopico usa un raggio di curvatura dichiarato che non è fattibile in due delle nove pose. I valori non provengono da misure di componenti reali.

```sh
bikecraft core-run examples/cable-steering-study.json
bikecraft cable-steering progetto.json --configuration sterzata-cavi.json
```

Su MCP, `project_cable_steering` accetta `document` e `configuration`. In Studio, **Guide e percorsi cavi → Studia sterzata guaine** seleziona temporaneamente i punti liberi che ruotano, quindi analizza l’intervallo senza modificare il progetto. Le guide restano fisse; i percorsi senza punti selezionati sono esclusi. Ogni guaina riporta conteggi, pose e limiti campionati; un inviluppo assente indica che nessuna posa campionata era fattibile. Cambiare impostazioni o progetto invalida il rapporto.

## Borracce fisse nelle pose campionate

In Studio, sotto **Guide e percorsi cavi → Studia sterzata guaine**,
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
