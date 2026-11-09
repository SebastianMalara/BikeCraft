# Sterzata e distanze fra gli ingombri

In **Forcella e cockpit → Studia la sterzata**, il campo numerico e il cursore mostrano la posa. La modalità iniziale **Scarpa e pneumatico** va da −70° a +70°. **Analizza intervallo** calcola le pose in griglia e permette di passare alla posa peggiore osservata per ciascun piede. Si può studiare la rotazione anche senza scarpe. Per l’analisi scarpa–gomma si configurano prima le scarpe in **Trasmissione → Pedali**. L’analisi legge il progetto e la fase corrente della pedivella. La finestra non salva nuove quote e non sposta le parti nel CAD esportato.

## Modello

La rotazione rigida usa il punto superiore e la direzione ascendente dell’asse sterzo del telaio. L’angolo positivo segue la regola della mano destra. Asse ruota, corona forcella, datumi e cilindri di forcella e cockpit seguono la trasformazione. Il telaio, l’asse posteriore e i piedi restano fermi nelle coordinate del progetto. La pianta mostra il contorno proiettato esterno degli ingombri. Una sovrapposizione in pianta non determina da sola il risultato in 3D. [Visualizzazione pubblica BikeCAD](https://www.bikecad.ca/toe_overlap)

Lo pneumatico è il solido di rivoluzione del profilo poligonale risolto. Per ogni punto della scarpa si applica la rotazione inversa, poi si misura la distanza con segno dalla sezione nel piano laterale-radiale `(Y, hypot(X,Z))` centrato sul mozzo. La distanza ha lo stesso valore della distanza dalla superficie di rivoluzione nel modello. La scarpa è il [prisma convesso di studio](drivetrain-assembly.md#pedali-scarpe-e-tacchette).

Per cercare il minimo, si divide la base della scarpa in triangoli e si suddividono i prismi per priorità. La distanza di un punto testimone dà un limite superiore. Sottrarre il raggio che racchiude il prisma attorno a quel punto dà il limite inferiore, poiché la distanza con segno è 1-Lipschitz. Il calcolo si ferma alla tolleranza richiesta o al limite di 1.600 valutazioni per piede e posa. `within_tolerance` dichiara se l’intervallo ha raggiunto la tolleranza. I limiti si riferiscono alla geometria parametrica e includono un margine numerico.

Per la scansione, la griglia include −70°, 0° e +70°. Il passo effettivo è `70 / ceil(70 / passo massimo)`. Fra due campioni, la distanza cambia al più di `R × Δθ`, con `R` pari alla distanza massima di un vertice della scarpa dall’asse sterzo e `Δθ` in radianti. Si intersecano i due limiti da ciascuna coppia di campioni e si prende il minimo sull’intervallo. La posa peggiore osservata è quella del testimone con distanza minore fra i campioni.

- **Separati** indica limite inferiore positivo.
- **Sovrapposizione** indica un testimone all’interno dello pneumatico. Un valore negativo misura la distanza di quel punto dalla superficie, senza stimare la forza o lo spostamento necessario a separare i pezzi.
- **Indeterminato** indica un intervallo che include lo zero. Un passo più fine può stringere il limite angolare.

Il risultato riguarda gli ingombri del progetto. Restano fuori parafango, cinematica della pedalata durante la sterzata, inclinazione della bici, elasticità e interferenze con forcella, manubrio, mani o accessori. Questa analisi non implementa la misura di toe clearance ISO descritta nella guida BikeCAD. [Guida BikeCAD alla misura](https://bikecad.ca/iso_toe_clearance) · [Norme e perimetro](standards-scope.md)

## Corona, pneumatico e tubo obliquo

In **Ingombri da controllare → Forcella, pneumatico e tubo obliquo**, la posa e la scansione si estendono da −110° a +110°. Lo studio misura pneumatico–obliquo e, con forcella e cockpit montati, corona–obliquo e corona–pneumatico. La terza distanza vale per ogni posa perché le due parti ruotano insieme. Gli angoli sono pose matematiche, anche oltre un eventuale fine corsa. La documentazione BikeCAD descrive tre stati di visualizzazione; l’intervallo BikeCraft è una scelta del modello. [Corona forcella in BikeCAD](https://www.bikecad.ca/fork_crown_clearance)

La corona generica è un cilindro finito. L’obliquo diritto circolare o ovale a sezione costante usa un prisma inscritto a 24 lati con un margine sottratto al limite inferiore. Per gli altri obliqui, il limite inferiore combina raggio massimo delle sezioni, deviazione della curva dalla corda e distanza con segno sulla corda. Il limite superiore usa centri e punti delle sezioni realizzate nel modello. La pianta mostra l’inviluppo convesso proiettato dei punti disegnati.

I limiti si riferiscono all’inviluppo esterno pieno del tubo. Sgolature, forma commerciale della corona, foderi della forcella, regolatori, sospensione e parafanghi richiedono verifiche separate. Il controllo può rimanere indeterminato anche con un passo più fine, se domina l’incertezza spaziale.

## CLI e MCP

`bikecraft steering progetto.json --angle-deg 20 --step-deg 5` oppure `project_steering(document, angle_deg=20, step_deg=5)`. Omettere il passo per la sola posa. Il passo massimo accettato è da 1° a 35°. Il parametro facoltativo `tolerance_mm` vale 1 mm per impostazione iniziale e accetta da 0,2 a 5 mm. Il risultato espone posa, assi, vertici, testimoni e intervalli per lato. `sweep` è nullo senza richiesta di scansione. Con una scansione e senza scarpe, campioni di distanza e risultati per piede sono vuoti.

Per l’avantreno usare `bikecraft steering progetto.json --analysis front --angle-deg 90 --step-deg 5` oppure `project_steering(document, analysis="front", angle_deg=90, step_deg=5)`. Le coppie sono in `front_clearances`, i vertici in `front_vertices_mm`, la base dell’obliquo in `down_tube_basis`. La scansione contiene solo le coppie che cambiano con la sterzata. La modalità iniziale `toe` mantiene l’output precedente.

[Prove geometriche e dei limiti](../../tests/test_steering.py)

## Mani, leve e borracce sul telaio

In Studio scegli **Forcella e cockpit → Studia la sterzata → Mani e leve rispetto alle borracce**. Apri **Quote di mani e leve**, inizialmente chiuso. Inserisci un raggio per la mano, attiva la leva per dichiararne le misure, oppure usa entrambe. Le quote restano nel dialogo quando cambi modalità. La posa aggiorna le righe per coppia, mentre **Analizza intervallo** aggiunge i limiti della scansione e permette di tornare alla posa peggiore osservata. I risultati di questa modalità sono testuali.

La modalità `mounted` confronta gli ingombri solidali al cockpit con i cilindri delle borracce risolte su obliquo, orizzontale, piantone o tubo sterzo. Serve un cockpit montato. Ogni mano è una sfera facoltativa centrata sul datum di contatto selezionato. Ogni leva è una capsula facoltativa con le estremità della linea centrale dichiarate rispetto allo stesso datum. Gli offset usano gli assi del telaio a sterzo zero (+X avanti, +Y a sinistra, +Z in alto). Sfera e capsula ruotano rigidamente con il cockpit.

Passa `analysis="mounted"` e `mounted_clearance` a `project_steering`, oppure salva l'oggetto seguente in `ingombri.json` e usa `bikecraft steering progetto.json --analysis mounted --mounted-clearance ingombri.json --step-deg 5`.

```json
{
  "include_frame_tubes": true,
  "left": {
    "hand_radius_mm": 30,
    "lever": {"start_offset_mm": [0, 0, -15], "end_offset_mm": [25, 0, -65], "radius_mm": 8}
  }
}
```

Si può configurare anche `right`. Il raggio mano va da 5 a 100 mm e il raggio leva da 1 a 50 mm. Gli offset devono stare entro ±250 mm e la lunghezza della linea centrale della leva fra 1 e 250 mm. Specifica almeno una forma. Le quote valgono per la richiesta corrente. Le leve sono ingombri di studio dichiarati dall'utente.

Ogni coppia con una borraccia in `mounted_clearances` usa la distanza con segno dal centro del testimone alla superficie del cilindro, meno il raggio della sfera. Un limite superiore negativo identifica una sfera testimone che interseca il cilindro. Il valore negativo esprime la metrica del modello. Per la capsula, i punti testati lungo la linea centrale danno un limite superiore. Il limite inferiore sottrae metà della spaziatura fra i punti, sfruttando il limite di variazione della distanza. La griglia lungo la capsula usa la tolleranza richiesta fino a un massimo di 64 intervalli. Le due quote includono un margine numerico.

In CLI e MCP usa `include_frame_bag: true` dentro `mounted_clearance` per aggiungere la coppia con `frame_bag` se il progetto include una borsa nel triangolo. Usa il prisma estruso risolto e lo stesso limite sulla linea centrale della mano o leva; `fixed_basis` vale `extruded_outline`. La scansione angolare applica lo stesso limite tra pose. La coppia è assente se la borsa non è configurata o l’opzione non è attiva; questo non dimostra che altri accessori siano liberi. Cinghie, deformazione della borsa e movimenti delle dita non sono modellati.

Studio include il tubo sterzo e, quando presenti nel progetto, l’orizzontale e l’obliquo fissi. In CLI e MCP abilitali con `include_frame_tubes: true` dentro `mounted_clearance`. Le richieste precedenti senza la chiave conservano il controllo delle borracce. Le nuove coppie sono identificate con `top_tube`, `down_tube` o `head_tube`. Per ogni tubo il calcolo minimizza la distanza con segno dalla sfera o capsula sull’inviluppo pieno esterno del tubo. `witness_mm` è un punto sull’inviluppo o nel suo volume. Un limite superiore negativo dimostra la sovrapposizione nel modello.

`fixed_basis` indica come si delimita il tubo. Per un tubo tondo od ovale diritto di sezione costante si usa un prisma inscritto a 24 lati, sottraendo al limite inferiore l’errore massimo del contorno. Per un profilo sagomato o variabile si usano testimoni nelle sezioni e un limite esterno conservativo lungo la corda. Un profilo sottile può risultare indeterminato anche con un passo più fine. Lo sterzo cilindrico usa il prisma inscritto; quello rastremato usa intervalli con raggio esterno massimo e testimoni sul cono o sul suo asse, quindi può dare un risultato indeterminato. Il calcolo ignora cavità, sgolature, saldature e superfici reali. Piantone e altri tubi restano fuori da questo studio.

La scansione da −70° a +70° restituisce separatamente le pose campionate e l'intervallo per coppia, con il limite angolare descritto sopra applicato alla linea centrale in rotazione. Campioni tutti separati possono lasciare un esito indeterminato. Se nessuna borraccia fissa è risolta, le coppie con borracce sono assenti. Restano fuori borracce sulla forcella, gabbie, accessori diversi dagli inviluppi montati documentati, dita, azionamento delle leve e forme commerciali. La modalità è disponibile in Studio, CLI e MCP.

## Corsa completa della forcella

In **Forcella e cockpit → Forcella → Tipo e sospensione → Analizza tutta la corsa**, Studio parte dalla compressione salvata. Il cursore, la riproduzione con pausa e i pulsanti dei campioni critici spostano la posa di studio, con inquadratura fissa. Il progetto conserva la compressione impostata. In **Precisione del calcolo** si può scegliere l’angolo di sterzo, che resta fisso durante tutta la corsa. La vista laterale proietta gli ingombri, mentre le distanze usano il modello 3D.

Il motore trasla l’asse anteriore, il pneumatico e i foderi lungo il cannotto. La corona ruota con la forcella e resta alla stessa quota lungo il cannotto durante la compressione. L’obliquo resta solidale al telaio. La griglia include estensione, fine corsa e compressione salvata. Per ciascun intervallo di lunghezza (d), se (a) e (b) sono i limiti inferiori dei due campioni, il limite inferiore è `max(a − d, b − d, (a + b − d)/2)`. La distanza con segno dallo pneumatico è 1-Lipschitz rispetto alla traslazione. Il limite superiore è la minima distanza testimoniata nei campioni. Anche con i due estremi separati, una posa intermedia può avere sovrapposizione. [Prove](../../tests/test_steering.py) · [Flusso documentato in BikeCAD](https://www.bikecad.ca/comment/2794)

Usa `bikecraft fork-travel progetto.json --steering-angle-deg 32 --max-step-mm 5 --tolerance-mm 1` oppure `project_fork_travel(document, steering_angle_deg=32, max_step_mm=5, tolerance_mm=1)` in MCP. L’angolo accetta da −110° a 110° e parte da 0°. Il passo accetta 2,5–25 mm e la tolleranza spaziale richiesta 0,2–5 mm. Il risultato include campioni, intervalli, testimoni e indici delle pose peggiori osservate. Ridurre il passo può stringere i limiti di traslazione. La risoluzione spaziale e l’inviluppo del tubo possono comunque lasciare un esito indeterminato.

Le coppie analizzate sono gomma–obliquo e gomma–corona. I limiti valgono per la corsa all’angolo scelto. Gli ingombri dei parafanghi e delle altre parti e il confronto diretto con Pro restano da verificare. Lo studio congiunto descritto sotto è disponibile in Studio, CLI e MCP.

## Sterzo e compressione congiunti

In Studio apri **Corsa della forcella → Intervallo di sterzo e compressione**. Il dettaglio parte chiuso e il risultato a sterzo fisso rimane separato. Imposta estremi e passi, quindi scegli **Analizza intervallo**. I limiti e la posa campionata peggiore riguardano il modello e l’intervallo dichiarato. Modificare i parametri nasconde il risultato congiunto precedente; se il progetto cambia, il risultato viene invalidato. Un intervallo non valido o una griglia troppo grande indicano come correggere i dati. La chiusura restituisce il focus e non cambia il progetto.

`bikecraft fork-steering-envelope progetto.json --from-deg=-30 --to-deg=30 --max-step-deg=15 --max-step-mm=10` e MCP `project_fork_steering_envelope` restituiscono limiti conservativi su **tutto** il rettangolo formato dall’intervallo di sterzo e dall’intera corsa della forcella telescopica. L’intervallo deve crescere entro ±110°; il passo angolare massimo è 5–35°, quello di compressione 2,5–25 mm e la tolleranza spaziale 0,2–5 mm. La griglia include la compressione salvata. Sono ammesse al massimo 256 pose complessive; una griglia più grande viene rifiutata prima del calcolo. L’output contiene angoli, compressioni, griglia, limiti e posa campionata con il minimo limite superiore. La dimensione del rapporto e il lavoro sono proporzionali al numero di pose. Lo studio non modifica il progetto.

Per la gomma il raggio `R` è la distanza dell’asse ruota dall’asse sterzo più il massimo `hypot(y,r)` dei vertici della sezione: racchiude l’intero solido di rivoluzione del profilo poligonale, non solo i vertici grafici. La compressione è una traslazione parallela all’asse sterzo e non cambia questa distanza radiale. In una cella, ogni posa dista dal vertice più vicino al massimo metà dell’intervallo di compressione e metà di quello angolare. La massima deriva rotazionale è `2 R sin(Δθ/4)`; sottraendo questa quantità e metà passo di compressione al minimo dei quattro limiti inferiori si ottiene un limite inferiore per tutta la cella. Il minimo su tutte le celle è il limite del dominio; il minimo limite superiore campionato è un testimone.

Il limite vale anche per distanze con segno negative. Fuori dai solidi, lo spostamento di Hausdorff della gomma limita la variazione della distanza. Se il punto dell’obliquo è interno a una delle pose, la sua distanza radiale dall’asse sterzo è al massimo `R`; ruotandolo inversamente si ottiene lo stesso limite di spostamento e si applica la proprietà 1-Lipschitz della distanza con segno. La compressione non cambia il raggio dall’asse. `separated` richiede limite inferiore positivo, `overlap` un testimone negativo, altrimenti il risultato è `indeterminate`: campioni tutti separati non bastano. Un limite largo non prova collisione né sicurezza.

Il rapporto include separatamente la coppia corona–gomma sull’intera corsa: entrambe le parti ruotano rigidamente insieme, quindi il suo limite non dipende dall’angolo di sterzo. Le stime riguardano soltanto gli inviluppi modellati di gomma, obliquo e corona; parafanghi, foderi, accessori, deformazione, giochi e contatti reali non sono valutati. [Prove](../../tests/test_fork_steering_envelope.py)

Se è configurata una pompa telaio, Studio include anche la coppia `frame_pump`.
In CLI e MCP abilitala con `include_frame_pump: true` in `mounted_clearance`.
Il controllo usa l'unione dei cinque cilindri nominali della pompa alla compressione
installata; la riga riporta `fixed_basis: installed_cylinders`. Gli stessi limiti
sulla capsula e tra le pose si applicano a ogni cilindro, e il minimo conserva
un testimone di sovrapposizione. L'assenza della riga significa che la pompa non
è configurata o l'opzione è disattivata, non che sia libera. Supporti, fascette,
deformazioni, movimenti delle dita e funzionamento della pompa non sono modellati.

## Prova con la stessa posa per bici, mano, leva e oggetto montato

La [prova riproducibile](../../tests/test_steering.py) usa un assieme
strada sintetico con sterzo a +17°, corsa forcella di 100 mm e
compressione salvata di 23,5 mm. Il manubrio misura 220 mm
nel modello. La pompa fissa è montata a 10 mm dall’estremità
dell’ospite nel riferimento del preset. La mano sinistra
usa una sfera di raggio 5 mm, la leva sinistra una capsula
di raggio 8 mm con estremi dichiarati nel test.

Alla stessa posa, la modalità `front` separa gomma e obliquo.
La riga coincide con la cella campionata a +17° e 23,5 mm nello
studio congiunto. In modalità `mounted` mano e tubo sterzo,
leva e orizzontale, mano e pompa sono separati. La leva
si sovrappone alla pompa. Una proiezione geometrica
indipendente verifica che il centro della capsula ruotata
cade nel cilindro del corpo pompa. CLI e MCP restituiscono
gli stessi rapporti e il progetto resta invariato.

La griglia di sterzo e compressione verifica le coppie
dell’avantreno definite nella sezione precedente. Mano,
leva e pompa sono verificate separatamente nella stessa
posa salvata. Il test non applica il limite della griglia
a queste coppie né rappresenta dita, azionamento delle leve,
profili commerciali o altri oggetti montati.
