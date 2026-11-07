# Boss, gabbie e borracce

In **Tubi e costruzione → Attacchi e accessori**, aggiungi un gruppo oppure selezionalo nel disegno o nell’elenco. Si possono montare da uno a tre boss nominali M5 su obliquo, orizzontale, piantone, tubo sterzo e foderi della forcella generica. La misura parte da una delle due estremità. L’ordine del riferimento va dal movimento centrale verso l’alto per obliquo e piantone, dal piantone allo sterzo per l’orizzontale, dal basso verso l’alto per il tubo sterzo e dalla corona all’asse ruota per i foderi.

La rotazione vale 0° verso sinistra, 180° verso destra e +90° verso il prodotto vettoriale della tangente canonica del tubo con il lato sinistro. L’interasse segue la lunghezza sviluppata della mezzeria. Sui tubi sagomati si valuta la sezione al punto esatto della stazione, con interpolazione delle quote del grezzo e orientamento locale. Per le sezioni rettangolari e aero il contatto segue il contorno poligonale del modello di studio. Gli attacchi seguono le modifiche ai tubi. Una modifica che porta un boss oltre il tratto utile viene rifiutata.

Le facce dei boss sono centrate sulla direzione radiale della sezione. La gabbia rigida viene disegnata quando almeno due facce seguono il passo nominale e hanno scarti massimi entro 0,5 mm e 2° rispetto al binario della prima faccia. In caso contrario rimangono visibili i boss e Studio mostra il problema. La gabbia generica usa un binario e due anelli. La borraccia è opzionale, con diametro, altezza e posizione della base rispetto al primo boss. Le tolleranze riguardano solo il modello di studio. Interferenze fra parti, accesso alla bulloneria, materiali, filetti e portate sono verifiche separate. I boss hanno un foro nominale da 5 mm nel CAD e restano corpi separati dal tubo.

## CLI e MCP

`bikecraft accessories progetto.json attacchi.json` restituisce il documento aggiornato. Il secondo file contiene una lista come `[{"id":"obliquo","tube":"down_tube","count":3,"equipment":"cage"}]`. Via MCP, `assembly_accessories(document, mounts)` restituisce anche le facce dei boss, gli scarti di allineamento e i solidi. Una lista vuota rimuove gli attacchi. La distinta considera il gruppo a massa sconosciuta finché non viene registrata una massa.

## Confronto con BikeCAD Pro

La documentazione pubblica descrive boss e gabbie a due o tre fori, posizionamento su più tubi e misure della borraccia rispetto al primo boss. BikeCraft usa riferimenti sulla mezzeria sviluppata e corpi generici. Adattatori, cataloghi e confronto numerico diretto restano aperti. [Aggiunta di boss e gabbie](https://bikecad.ca/waterbottles) · [Posizionamento](https://www.bikecad.ca/waterbottle_position) · [Prove BikeCraft](../../tests/test_accessories.py)
