# Guide, asole e percorsi cavi

Aprire **Tubi e costruzione → Attacchi e accessori → Guide e percorsi cavi**. Aggiungere guide esterne, fermaguaina o asole interne. Ogni guida si può selezionare dall’elenco o dal disegno. Le quattro quote principali scelgono tipo, tubo, riferimento e distanza. Nel dettaglio si regolano orientamento, dimensioni e, per le guide esterne, i canali e la distanza dal tubo.

La distanza segue la lunghezza sviluppata dall’estremità selezionata. Obliquo, piantone e sterzo iniziano dal basso. L’orizzontale inizia dalla giunzione sella e i foderi dal lato telaio. Il clock 0° punta verso la trasmissione, 90° verso l’alto e 180° sul lato opposto. Le guide hanno da uno a quattro canali numerati, con supporto e aperture nominali. Il fermaguaina ha una battuta sul lato verso la fine del tubo. Il montaggio della battuta, la bulloneria e il contatto con il profilo richiedono verifica sul componente reale.

## Percorsi

Ogni percorso rappresenta un circuito distinto. Un punto libero usa le coordinate del telaio in millimetri, con origine al BB, X avanti, Y a sinistra e Z in alto. Un punto associato a una guida segue il centro del canale scelto quando cambia la geometria.

Le curve ai punti liberi sono archi circolari tangenti. Il raggio disponibile considera entrambi gli archi quando condividono un tratto. Una svolta su un canale vincolato o un’inversione esatta richiede di spostare o aggiungere punti. BikeCraft mostra il tracciato tratteggiato e segnala il vincolo che impedisce di risolvere il percorso. Quando il raggio entra, la lunghezza include gli archi. Il risultato riguarda la linea d’asse di studio. Allineamento del cavo nel foro, contatti con pareti, sterzata, accessibilità e lunghezza da tagliare richiedono altre verifiche.

## CAD e interoperabilità

SolidCraft e STEP includono i solidi di studio delle guide esterne e le aperture su una parete dei tubi tondi standard obliquo e orizzontale. Il controllo CAD verifica le superfici delle estremità tonde e il volume residuo del tubo. Le asole sui tubi sagomati, sul piantone, sullo sterzo e sui foderi sono marcatori di posizione nelle viste 2D. I percorsi rimangono linee d’asse nelle viste e nel rapporto del modello. Aperture potenzialmente sovrapposte sullo stesso tubo richiedono distanze o angoli diversi per generare il CAD.

Via CLI, usare `bikecraft cables progetto.json --changes '{"guides":[{"id":"obliquo","channels":4}]}'`. Via MCP, `assembly_cables` accetta `document` e `changes`. Le proprietà `guides` e `routes` sostituiscono ciascuna la propria lista. Il valore `null` rimuove l’intera configurazione. Una guida referenziata da un percorso va prima sostituita o rimossa dal percorso.

P33 è parziale nella matrice di copertura. Il registro dei confronti diretti con BikeCAD Pro rimane a **1/90**. [Prove](../../tests/test_cables.py) · [Documentazione BikeCAD](https://www.bikecad.ca/cable_guides) · [Riferimento dalle estremità](https://www.bikecad.ca/version_13) · [Registro](bikecad-parity-ledger-v1.md)
