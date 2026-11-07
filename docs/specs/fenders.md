# Parafanghi e luce dalla gomma

In **Tubi e costruzione → Attacchi e accessori**, scegli il parafango anteriore o posteriore. Si può riaprire anche dal disegno. Imposta luce sopra il battistrada, larghezza interna, angolo iniziale e ampiezza. Nel riferimento del telaio 0° punta avanti e 90° verso l’alto. Gli angoli crescono da 0° a 90° e oltre, anche attraverso ±180°. In **Profilo e aste** si regolano bordi, spessore e sostegni. Il raggio interno facoltativo mantiene la dimensione del guscio quando si cambia gomma. Con il raggio vuoto, il guscio segue il raggio risolto della gomma più la luce impostata.

## Modello e verifica

Il guscio è una rivoluzione parziale di una sezione con fascia superiore e due bordi. La luce minima confronta il poligono del pneumatico risolto con le tre regioni del guscio nel piano laterale-radiale. L’intersezione con area positiva indica sovrapposizione. Il contatto senza area dà luce zero e la distanza fra i contorni disgiunti dà luce positiva. Il confronto di sezione vale lungo tutto l’arco perché guscio e pneumatico sono concentrici nel modello. `crown_clearance_mm` è la differenza radiale sopra il battistrada. Può essere positiva mentre un bordo interseca la gomma.

Le aste generiche collegano due occhielli simmetrici a una stazione del guscio interna all’arco. Gli occhielli sono riferiti al centro dell’asse e ai lati del mozzo. La geometria comprende posizioni nominali e corpi separati. Il montaggio effettivo richiede verifiche sul telaio, sugli occhielli, sui freni e sui collegamenti. Il rapporto esclude i contatti delle aste e le pose sterzate o sotto carico. La massa resta esplicitamente sconosciuta finché non viene registrata.

La vista laterale approssima la sagoma del guscio con stazioni angolari a passo massimo di 3°. La pianta mostra l’inviluppo convesso proiettato. Il CAD e lo STEP usano la rivoluzione parziale della sezione. Le prove verificano volume, ingombro e riapertura di due gusci e due aste. [Prove](../../tests/test_fenders.py)

## CLI e MCP

`bikecraft fenders progetto.json --changes '{"front":{"gap_mm":10,"inner_width_mm":64,"stay":{}}}'` restituisce il documento aggiornato. Via MCP, `assembly_fenders(document, changes)` restituisce anche le misure e i solidi. Una modifica parziale conserva gli altri campi e l’altro lato. `stay` sostituisce la configurazione delle aste, `stay: null` le rimuove. `front: null` o `rear: null` rimuove il parafango corrispondente.

La guida BikeCAD documenta angoli di inizio e fine, luce sopra gomma, copertura laterale e occhielli. BikeCraft adotta le proprie convenzioni angolari e un proprio profilo di studio. Il confronto numerico diretto resta aperto. [Geometria dei parafanghi in BikeCAD](https://www.bikecad.ca/fenders)
