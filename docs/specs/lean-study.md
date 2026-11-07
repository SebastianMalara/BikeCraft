# Inclinazione e luce a terra

In **Quote a terra → Studia l’inclinazione**, scegli lato interno, posa delle pedivelle e angolo da 0° a 80°. **Interna in basso** porta l’asse del pedale interno al punto più basso nella posa dritta e conserva quella fase mentre la bici si inclina. **Fase del progetto** conserva la fase del documento. Lo studio restituisce l’altezza del movimento centrale, la distanza firmata dal suolo per ciascun pedale e ciascuna pedivella e il primo contatto lungo l’intervallo. Il risultato distingue una trasmissione mancante dall’assenza di contatto nell’intervallo. [Definizione pubblica di BikeCAD Pro](https://www.bikecad.ca/lean_angle)

## Modello

Le ruote restano dritte. La bici è rigida e appoggia su un piano. Per un angolo di rollio α, si pone `t = tan(α)`. Il segno σ vale +1 per il lato sinistro e −1 per il destro, in coordinate telaio. Per ogni pneumatico si trova `R(t) = max(r + σ y t)` sui vertici laterali-radiali `(y,r)` del profilo risolto. Il massimo è esatto per il solido di rivoluzione del profilo poligonale. Per gli assi ruota distanti `d` nel piano XZ, la componente della normale lungo la loro congiungente vale `k = (R_anteriore(t) - R_posteriore(t)) / d`. La componente perpendicolare nel piano XZ vale `sqrt(1 - k²)`. Questa relazione risolve la tangenza a entrambi i pneumatici anche con larghezze e raggi diversi. Il campo `pitch_deg` riporta l’assetto longitudinale risultante.

La distanza dal piano per ogni parallelepipedo è il minimo delle quote dei suoi vertici. A fase fissata, si suddivide l’intervallo nei cambi della funzione di appoggio degli pneumatici. In ciascun intervallo la quota di ogni vertice divisa per `cos(α)` è una funzione affine di `t` più un multiplo di `sqrt(1 - k²)`. È convessa, concava o lineare. Per trovare il primo zero il solutore controlla gli estremi e l’eventuale minimo interno, poi restringe il tratto con bisezione. Un contatto già presente in posa dritta restituisce 0°. La posa disegnata e la ricerca del primo contatto usano la stessa geometria.

La vista frontale proietta i profili di contatto delle gomme e gli ingombri di pedivelle e pedali. Le quote negative indicano che l’ingombro supera il piano del suolo. La geometria include i parallelepipedi di studio, con pedali orientati secondo il modello dell’assieme. Altre parti, scarpe, deformazione degli pneumatici, sterzata combinata e dinamica della bici restano fuori da questo controllo. L’angolo è un limite del modello geometrico.

## CLI e MCP

`bikecraft lean progetto.json --side left --angle-deg 30 --phase lowest` oppure `project_lean(document, side="left", angle_deg=30, phase="lowest")`. I risultati includono `part_clearances_mm`, `part_vertices_yz_mm`, `tire_sections_yz_mm`, `has_drivetrain` e `first_contact`. L’operazione legge il progetto senza salvare la posa. [Prove geometriche](../../tests/test_lean.py)
