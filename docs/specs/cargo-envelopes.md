# Borsa nel triangolo e carico sulla piattaforma

In **Tubi e costruzione → Attacchi e accessori → Borse e carichi**, configura la borsa oppure il carico. Entrambi gli ingombri sono selezionabili nelle viste laterale e in pianta. L’editor del carico si attiva quando il progetto ha un portapacchi posteriore.

## Borsa nel triangolo

La sagoma automatica arretra dai quattro lati del riferimento formato da movimento centrale, giunzioni allo sterzo e sommità del piantone. Ogni lato usa il raggio esterno nominale o l’ingombro della sezione sagomata, più il margine impostato. La sagoma si rigenera quando cambia il telaio. Il piantone curvo e le sezioni variabili vengono verificati separatamente dalla generazione del contorno.

Per una borsa già definita, si può usare un poligono convesso da 3 a 12 vertici in coordinate del telaio `[X,Z]` rispetto al movimento centrale. Il contorno si estrude simmetricamente a sinistra e a destra. Gli spostamenti avanti e in alto si applicano a entrambe le modalità. Il rapporto segnala anche una sagoma che esce dal riferimento del triangolo.

Il controllo copre obliquo, orizzontale, sterzo, piantone e borracce generiche presenti. Per i cilindri rettilinei il modello usa la distanza firmata al cilindro finito e suddivide il volume della borsa. Sui tubi curvi o sagomati usa punti di riscontro sulle sezioni e un limite conservativo derivato dall’arco di centrolinea e dagli ingombri delle sezioni. I due approcci possono restituire intervalli di ampiezza diversa. Un intervallo interamente positivo indica separazione, uno interamente negativo indica sovrapposizione. Un intervallo che contiene zero lascia il risultato indeterminato.

## Carico sul portapacchi

Il carico è un parallelepipedo rigido appoggiato alla piattaforma, con quote locali di lunghezza, larghezza, altezza e spostamento. Segue posizione e inclinazione del portapacchi. Il rapporto indica la frazione della base sopra la piattaforma e distingue appoggio completo, sbalzo e base fuori dalla piattaforma. Controlla anche la luce da gomma e guscio del parafango posteriore. La frazione di base è un dato geometrico di studio.

SolidCraft e STEP includono i due solidi di ingombro. Restano aperti deformazione del tessuto, fissaggi, accessibilità, borse laterali, contatto con talloni o sella e verifica della resistenza. I dati di massa e baricentro si dichiarano separatamente.

Via CLI, `bikecraft cargo progetto.json --changes '{"frame_bag":{"width_mm":68}}'`. Il tool MCP `assembly_cargo` accetta `document` e `changes`. Le chiavi `frame_bag` e `rack_load` aggiornano i campi della rispettiva parte. `outline_mm: null` ripristina la sagoma automatica. Il valore `null` rimuove la parte o, a livello di `changes`, tutti gli ingombri. Rimuovere il carico prima di rimuovere il portapacchi.

P34 resta parziale. La guida pubblica BikeCAD descrive un caso distinto di verifica del volume esterno di una valigia da viaggio. Il registro dei confronti diretti resta a **1/90**. [Prove](../../tests/test_cargo.py) · [Guida BikeCAD sulle valigie](https://www.bikecad.ca/boxes) · [Registro](bikecad-parity-ledger-v1.md)
