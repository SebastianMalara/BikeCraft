# BC-012 · Carro pilotato dalla distanza ruota–piantone

## Compito e riferimento

Il progettista sceglie la distanza minima fra pneumatico posteriore e piantone/scatola movimento, anziché procedere per tentativi sulla lunghezza del carro. La funzione risolve la lunghezza BB–asse posteriore e rende visibile il profilo limitante. Riguarda una bici convenzionale rigida nelle coordinate del telaio.

BikeCAD documenta questo modo di controllo e, dalla versione 16, considera anche il piantone curvo e la scatola movimento. La fonte pubblica definisce il comportamento atteso; non è una prova numerica fra i due programmi. La convenzione BikeCraft dell'angolo piantone resta la corda BB–sommità, distinta dall'angolo del reggisella usato da BikeCAD. [Gap con piantone curvo](https://www.bikecad.ca/rear_wheel_gap_with_bent_seat_tube) · [Convenzioni sella](https://www.bikecad.ca/saddle_position), consultati il 6 novembre 2026.

## Contratto geometrico

La misura usa la vista laterale X/Z: gomma circolare di raggio BSD/2 + altezza dichiarata, contorno esterno del piantone e cerchio esterno della scatola BB. Le ruote montate governano le dimensioni effettive del pneumatico. Il modello non include tasselli, deformazione, fango, flessione o tolleranze di produzione e non verifica i foderi né tutta la bici in 3D.

Sono previsti piantoni circolari di diametro costante: linea/piega legacy e override con linee e raccordi circolari. La parete può variare; conta il diametro esterno. Il contorno comprende rette parallele, archi concentrici e i due tappi piani globali. Non si aggiungono tappi sferici alle estremità né tappi artificiali ai raccordi. I candidati di minima distanza si ricavano analiticamente, senza affidarsi ai soli vertici del disegno.

Il ramo ammesso tiene l'asse posteriore a sinistra dell'intero contorno piantone/BB. Su questo ramo la distanza cresce arretrando l'asse; l'inversione è limitata all'intervallo di chainstay ammesso dal modello. Una geometria fuori dal dominio, un profilo non supportato o una richiesta irraggiungibile produce un risultato indisponibile o un errore esplicito. Non viene usato un piantone rettilineo sostitutivo. La distanza riguarda l'unione delle sagome: non certifica assenza di auto-intersezioni del tubo né fabbricabilità. Restano le validazioni già presenti sul profilo.

Il target e la misura possono essere negativi e indicano sovrapposizione delle sagome; non significano spazio disponibile. La distanza dal centro ruota al contorno, raggio gomma più target, deve restare positiva e la soluzione nel ramo ammesso. Gap e altezza BB da terra non sono risolti simultaneamente in questo incremento: usare BB drop. Le altre quote pilotanti del carro sono alternative al gap, non ulteriori vincoli simultanei. I blocchi delle quote e del telaio valgono anche per i cambiamenti indiretti di chainstay.

## Studio, CLI e MCP

In **Geometria telaio → Carro e movimento → Modalità e quote calcolate**, scegliere **Distanza ruota–piantone**. La quota pilotante compare nel gruppo principale; le lunghezze del carro diventano derivate. La spiegazione dichiara il modello laterale, il profilo limitante e le condizioni non supportate. Per trascinare l'asse scegliere esplicitamente **Carro diretto**; la selezione del gap disabilita quella maniglia.

CLI `geometry` e MCP `project_geometry` usano la stessa transazione `project.geometry`. Esempio di parametri, da completare con il documento più recente:

```json
{
  "mode": "reach_stack",
  "values": {
    "reach": 382,
    "stack": 600,
    "bb_drop": 75,
    "rear_wheel_gap": 12
  }
}
```

Reach, stack e drop sono valori di esempio, non quote da imporre a ogni progetto. `constraints.rear_mode = "rear_wheel_gap"` conserva la scelta dell'interfaccia; non memorizza un target indipendente né costituisce da solo un vincolo associativo. Il client MCP deve inviare nuovamente il target in `values` se vuole mantenerlo durante altre modifiche. Studio invia le quote pilotanti nelle transazioni del suo editor. Questo limite resta parte del delta verso BikeCAD Pro.

## Prove e stato di parità

La nuova operazione non chiude BC-012. Restano le modalità sella XY/altezza, manubrio/mani, asse pedale, vincoli associativi completi, profili non circolari/rastremazione, combinazione gap–altezza BB e un confronto numerico diretto con Pro per questa operazione. Il CSV italiano 20.1 resta il solo confronto numerico Pro conservato in precedenza.

Le prove da conservare comprendono distanza analitica da un tubo dritto, minimi interni agli archi, BB limitante, tappi piani, diametro esterno costante con parete variabile, profili rifiutati, limite del ramo e richieste irraggiungibili; anche blocchi, riapertura, ruota montata e coerenza Python/nativo/WASM. I test pubblici CLI e MCP usano una formula indipendente per il caso rettilineo. Gli esiti effettivamente eseguiti sono riportati nel rapporto di parità della PR.
