# BC-012 · Carro pilotato dalla distanza ruota–piantone

## Compito e riferimento

Il progettista sceglie la distanza minima fra pneumatico posteriore e piantone/scatola movimento, anziché procedere per tentativi sulla lunghezza del carro. La funzione risolve la lunghezza BB–asse posteriore e rende visibile il profilo limitante. Riguarda una bici convenzionale rigida nelle coordinate del telaio.

BikeCAD documenta questo modo di controllo e, dalla versione 16, considera anche il piantone curvo e la scatola movimento. La fonte pubblica definisce il comportamento atteso; non è una prova numerica fra i due programmi. La convenzione BikeCraft dell'angolo piantone resta la corda BB–sommità, distinta dall'angolo del reggisella usato da BikeCAD. [Gap con piantone curvo](https://www.bikecad.ca/rear_wheel_gap_with_bent_seat_tube) · [Convenzioni sella](https://www.bikecad.ca/saddle_position), consultati il 6 novembre 2026.

## Contratto geometrico

La misura usa la vista laterale X/Z: gomma circolare di raggio BSD/2 + altezza dichiarata, contorno esterno del piantone e cerchio esterno della scatola BB. Le ruote montate governano le dimensioni effettive del pneumatico. Il modello non include tasselli, deformazione, fango, flessione o tolleranze di produzione e non verifica i foderi né tutta la bici in 3D.

Il piantone può essere tondo, ovale, rettangolare anche con spigoli raccordati oppure aero a goccia. Per i tubi sagomati il calcolo segue il tratto tagliato del grezzo, il suo verso, l’interpolazione tra stazioni, la rotazione della sezione e le pieghe. Conta la sagoma esterna. Per un ovale la semiampiezza proiettata è `hypot(a · sin(roll), b · cos(roll))`, dove `a` e `b` sono i semiassi lungo larghezza e altezza locali. [Tubazioni ovalizzate nella guida BikeCAD](https://www.bikecad.ca/ovalized)

Per la sezione aero generica, il contorno della goccia è l’inviluppo convesso di un disco e della punta. Ogni lato prende la maggiore tra le due proiezioni, con il segno della rotazione. Se tra due stazioni cambia l’elemento sporgente, il contorno si divide nel punto di transizione. Questo conserva i tratti rettilinei esatti anche con una rastremazione aero.

Il modello conserva segmenti e archi analitici quando possibile e i due tappi piani terminali. Sulle transizioni che richiedono una polilinea, il limite geometrico di scostamento del contorno nominale è 0,01 mm. Il rapporto lo espone in `outline_error_bound_mm` e Studio lo mostra accanto alla misura. La distanza e i testimoni sono calcolati sul contorno usato dal solver. Raggi e tolleranze effettivi del prodotto restano misure separate.

Il ramo ammesso tiene l'asse posteriore a sinistra dell'intero contorno piantone/BB. Su questo ramo la distanza cresce arretrando l'asse; l'inversione è limitata all'intervallo di chainstay ammesso dal modello. Una geometria fuori dal dominio, un profilo non supportato o una richiesta irraggiungibile produce un risultato indisponibile o un errore esplicito. Non viene usato un piantone rettilineo sostitutivo. La distanza riguarda l'unione delle sagome: non certifica assenza di auto-intersezioni del tubo né fabbricabilità. Restano le validazioni già presenti sul profilo.

Il target e la misura possono essere negativi e indicano sovrapposizione delle sagome; non significano spazio disponibile. La distanza dal centro ruota al contorno, raggio gomma più target, deve restare positiva e la soluzione nel ramo ammesso. Le altre quote pilotanti del carro sono alternative al gap, non ulteriori vincoli simultanei. I blocchi delle quote e del telaio valgono anche per i cambiamenti indiretti di chainstay.

### Distanza e altezza da terra

La distanza ruota–piantone può essere combinata con l’altezza BB da terra o, con una trasmissione montata, con l’altezza minima dell’asse pedale. Il solver ricava il piano tangente alla ruota anteriore alla quota scelta. Nelle coordinate del telaio il centro della ruota posteriore giace su una retta parallela al piano, alla distanza del suo raggio. Le intersezioni con gli offset di segmenti, archi, estremi e scatola BB generano le posizioni candidate. Si verifica la distanza dall’intero contorno, il ramo posteriore, l’assetto con entrambi i raggi e i limiti del modello. Il risultato è accettato se la posizione è univoca. Il drop e la lunghezza diretta del carro diventano quote calcolate. [Controlli principali documentati da BikeCAD](https://www.bikecad.ca/primary_dims)

## Studio, CLI e MCP

In **Geometria telaio → Carro e movimento → Modalità e quote calcolate**, scegliere **Distanza ruota–piantone**. La quota pilotante compare nel gruppo principale e le lunghezze del carro diventano derivate. Con **Altezza da terra** o **Pedale al punto più basso** anche l’altezza resta in primo piano. Se la coppia è irraggiungibile o ambigua, Studio conserva l’ultimo modello valido e consente di correggere le quote o ripristinarle. La spiegazione dichiara il modello laterale, il profilo limitante e le condizioni non supportate. Per trascinare l'asse scegliere esplicitamente **Carro diretto**; la selezione del gap disabilita quella maniglia.

CLI `geometry` e MCP `project_geometry` usano la stessa transazione `project.geometry`. Esempio di parametri, da completare con il documento più recente:

```json
{
  "mode": "reach_stack",
  "values": {
    "reach": 382,
    "stack": 600,
    "bb_height": 300,
    "rear_wheel_gap": 12
  }
}
```

Le quote dell’esempio sono illustrative. Quando il gap è pilotante, il motore usa la distanza risolta nel documento precedente se ometti il target. Vale anche con BB drop fisso e negli edit di profilo, pneumatico o BB drop. Con altezza BB o asse pedale conserva anche l’altezza selezionata. I selettori e la geometria salvata bastano per riprendere il calcolo alla riapertura. Un vecchio progetto a drop fisso con distanza indisponibile può essere riparato al carro esistente fino a ottenere una distanza da mantenere. [Comportamento documentato da BikeCAD](https://www.bikecad.ca/rear_wheel_gap_chainstay_length)

Per cambiare uno pneumatico montato, usa `wheel_changes` nel tool MCP o `--wheel-changes '{"rear":{"tire_height_mm":58}}'` in CLI. Per spostare l’asse direttamente, cambia prima la quota del carro. A telaio bloccato vale anche per lo slider, perché in quel caso la regolazione muove l’asse.

## Asse posteriore–piantone

Questo controllo usa il centro dell’asse posteriore e la retta che prolunga il bordo posteriore del tratto superiore del piantone. BikeCraft misura la perpendicolare in vista laterale. In **Carro e movimento → Modalità e quote calcolate**, scegli **Asse–piantone + carro diretto** o **Asse–piantone + carro orizzontale**. Le due quote determinano l’offset della piega, che può cambiare segno, mentre altezza della piega, sommità del piantone e diametro rimangono i dati dichiarati. [Controllo in BikeCAD](https://www.bikecad.ca/rear_end_geo) · [Carro orizzontale in Pro 23.2](https://www.bikecad.ca/version_23)

In CLI e MCP passa `values.rear_axle_to_seat_tube` insieme a `chainstay` oppure `rear_horizontal`. Il documento conserva `rear_axle_seat_direct` o `rear_axle_seat_horizontal`. Negli edit successivi può mantenere la distanza ricavata dalla geometria salvata. Il solutore lavora con il piantone tondo standard, offset compreso tra −70 e +70 mm esclusi, e posizione sella manuale, radiale o XY. Con un giunto arretrato, il riferimento anteriore deve essere diverso dall’inclinazione dell’orizzontale. La perpendicolare è una convenzione BikeCraft in attesa di confronto numerico diretto con Pro.
Con altezza radiale attiva, il reggisella si adatta dopo aver risolto la piega per mantenere la distanza tra BB e riferimento sella a piena estensione. Con coordinate sella o morsetto attive, il punto del reggisella a piena estensione e la distanza dall’asse fissano l’orientamento del tratto superiore. La lunghezza del piantone ne individua la sommità. BikeCraft ricava quindi angolo del piantone, offset ed esposizione rispettando i blocchi. In questa combinazione usa un riferimento anteriore indipendente dall’angolo del piantone e dalla posizione della sella, per esempio **Reach + stack**. Per cambiare l’offset della piega mentre le distanze sella–manubrio pilotano l’avantreno, scegli prima un riferimento anteriore indipendente. [Altezza sella in BikeCAD](https://www.bikecad.ca/saddle_height)

## Prove e stato di parità

P41, P42 e P44 avanzano nel motore Rust usato da Studio, CLI e MCP. Le prove indipendenti recuperano posizioni note con tubo diritto, arco e scatola BB limitante, anche con raggi ruota diversi. Le prove di canale controllano blocchi, rigetto di quote irraggiungibili, salvataggio e mantenimento dei target dopo la modifica di ruota e pedivella. Il motore Python di riferimento copre il precedente caso a drop fissato con piantone tondo a diametro costante. I test nativi–WebAssembly e le prove analitiche verificano ovali, rettangoli raccordati, aero e rastremazioni. Restano le variazioni che superano il limite di risoluzione e il confronto numerico diretto con Pro. Il registro diretto resta **1/90**.

Le prove da conservare comprendono distanza analitica da un tubo dritto, minimi interni agli archi, BB limitante, tappi piani, diametro esterno costante con parete variabile, profili rifiutati, limite del ramo e richieste irraggiungibili; anche blocchi, riapertura, ruota montata e coerenza Python/nativo/WASM. I test pubblici CLI e MCP usano una formula indipendente per il caso rettilineo. Gli esiti effettivamente eseguiti sono riportati nel rapporto di parità della PR.
