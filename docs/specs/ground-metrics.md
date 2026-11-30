# Ruote e quote a terra

Le quote di [#9](https://github.com/SebastianMalara/BikeCraft/issues/9) derivano dalla geometria condivisa del core: `frame.solve` restituisce `ground_metrics`, `assembly.solve` le include in `ground` e la preview le espone in `metrics`. Le lunghezze sono in millimetri e gli angoli in gradi. `wheelbase_frame_coordinates` e i controlli di geometria nel riferimento telaio restano distinti dalle proiezioni a terra.

## Pneumatici e posa

Nel riferimento telaio il centro del movimento centrale (BB) è l'origine, X è verso l'anteriore e Z verso l'alto. Per ogni ruota il raggio esterno modellato è `BSD / 2 + tire_height_mm`. Nell'assieme, le quote della ruota montata prevalgono su quelle salvate nel telaio senza riscriverle. Il profilo radiale include gomma, cerchio e mozzo semplificati; larghezza e altezza sono quote distinte. Una misura `measured` richiede un riferimento; modificare BSD, altezza o larghezza di una gomma misurata riporta la base ad `assumed` e rimuove il riferimento precedente.

Siano `(x_r, z_r)` e `(x_f, z_f)` gli assi nel riferimento telaio, `R_r` e `R_f` i rispettivi raggi e `d = hypot(x_f-x_r, z_f-z_r)`. L'assetto rigido che porta entrambi i contatti sulla stessa orizzontale è:

```text
θ = asin((R_f - R_r) / d) - atan2(z_f - z_r, x_f - x_r)
(x', z') = (x cos θ - z sin θ, x sin θ + z cos θ)
z_suolo = z'_r - R_r
```

La soluzione usa il ramo mostrato; inviluppi che non possono condividere un piano sono rifiutati. `ground.pitch_deg` è θ, `contacts_xz_mm` riporta i contatti traslati con Z del suolo pari a zero, e `wheelbase_mm` è la distanza orizzontale tra i due. `bb_height_mm = -z_suolo`. Le quote `front_center_ground_mm = x'_f` e `rear_center_ground_mm = -x'_r` sono distanze orizzontali firmate dagli assi alla verticale del BB: la loro somma è l'interasse a terra. Queste proiezioni possono differire dalle quote telaio dopo la rotazione.

## Modifica diretta e riapertura

### Enter a frame-reference schedule in Studio

1. Open **Primary dimensions** and choose **Frame reference** under **Entry reference**. In the two **Advanced** disclosures, choose **Reach + stack** as the front drivers, **Direct chainstay** as the rear driver and **BB drop** as the bottom-bracket driver. These are the starter settings. The fields identify the reference, driving dimensions, calculated values and locks.
2. Enter the Albarda M review schedule below. Use the **Fork** and **Headset** shortcuts under **Compare references and targets** to reach the last three fields.

   | Dimension | Target |
   | --- | ---: |
   | Reach | 382 mm |
   | Stack | 600 mm |
   | Head angle | 69.5° |
   | Head tube length | 155 mm |
   | Seat angle | 74° |
   | Seat tube length | 500 mm |
   | Direct chainstay | 420 mm |
   | BB drop | 85 mm |
   | Fork axle to crown | 410 mm |
   | Fork offset | 53 mm |
   | Lower headset stack | 12 mm |

3. Use **Compare references and targets** to see frame and ground readings together. The side drawing's projected dimensions use the ground reference. The comparison identifies the tyre heights used in the model, fork compression when configured and an unset fork axle diameter. Supply the actual parts and tyre dimensions before treating the pose-dependent values as build targets. This workflow reproduces the schedule from the review on the starter project.
4. If a later edit moves a previously entered target beyond the display precision, **Review geometry targets** appears in project feedback and in the drawing and scaled-sheet export dialogs. Open it to see the field, its reference, the original target, the current result and the signed change. Return to the field to adjust it or accept its current value. The review follows Undo and Redo during the open project session. JSON saves the solved frame and parts, and an opened project starts a fresh target review.

Lengths measured directly on a part use the same value in either entry reference. Ground height and pedal height continue to use ground. The entry setting does not change the document, existing ground locks or the side view.

Studio usa il movimento centrale come origine e il suolo come orizzontale. Il drop è la distanza verticale firmata fra l’asse posteriore e il movimento centrale, anche quando le ruote hanno diametri diversi. Reach e stack sono le coordinate della testa del tubo sterzo in questi assi. Le schede, le maniglie e la tavola in scala leggono la stessa posa. Il solutore cerca il valore delle quote di costruzione che produce la misura richiesta a terra e valida la transazione prima di restituirla.

Quando una quota è bloccata, il solver usa il suo valore a terra a piena precisione insieme al valore inserito. Le coordinate di costruzione possono variare entrambe. Nell’assieme storico Albarda, per esempio, il reach bloccato resta a 378,174633 mm mentre lo stack passa a 605 mm. Il JSON risultante ha reach di costruzione 379,691798 mm e stack di costruzione 604,048997 mm. Alla riapertura si ritrovano le due quote a terra. Se le quote richieste e i blocchi sono incompatibili con la modalità pilotante, la transazione segnala il conflitto e conserva il documento precedente.

Il JSON conserva le misure di costruzione e i riferimenti originali. All’apertura Studio ricava la posa dai raggi montati e dalla forcella, segnala nel messaggio di apertura le inclinazioni che raggiungono 0,05° in valore assoluto (il primo decimo visualizzabile) e conserva il documento per la cronologia. La posa è deterministica anche per i file precedenti alla 1.0.

Nel contratto v1, `frame.solve`, `assembly.solve` e `frame.interfaces` accettano `space: "ground"` per i punti di montaggio a terra. Lo spazio di costruzione si ottiene con `space: "frame"`, valore predefinito per i client v1. Il risultato di `frame.solve` include sempre i punti principali in `ground_points`. SolidCraft e il piano condiviso da FreeCAD e STEP chiedono esplicitamente lo spazio a terra. Le sezioni locali, gli spessori e le lunghezze di taglio conservano le loro unità e i loro riferimenti al tubo.

## Altezza minima asse pedale

Con una trasmissione montata, `assembly.solve` restituisce `ground.pedal_axle_height_mm`. È l’altezza del BB meno la lunghezza della pedivella. La quota considera il punto più basso dell’intera rotazione e resta indipendente dalla fase disegnata. La misura riguarda il centro dell’asse e non include il profilo del corpo pedale.

In **Geometria telaio → Carro e movimento → Modalità e quote calcolate**, scegliere **Pedale al punto più basso** come riferimento del BB. La scelta conserva la posa iniziale. Il target resta visibile quando il dettaglio si richiude. Il solver usa la quota per determinare il drop anche quando cambiano la ruota montata o la lunghezza della pedivella. La transazione rispetta il blocco del telaio e delle quote. La distanza ruota–piantone continua a richiedere il BB drop.

In MCP usare `project_geometry` con un assieme e `values.pedal_axle_height` in mm, insieme alla coppia di quote del `mode` anteriore scelto. Per esempio, con `mode: "reach_stack"` inviare `reach`, `stack` e `pedal_axle_height`. I successivi edit di `drivetrain_changes.crank_length_mm` mantengono la quota attiva anche se il valore è omesso. In CLI usare `geometry --mode` e `--values` con lo stesso contratto. Il documento salva il modo e il telaio risolto, dai quali ricava il target corrente insieme alla pedivella montata.

Il comportamento è documentato in BikeCAD Pro 23.2. Il registro P42 attende un confronto diretto. [Definizione BikeCAD](https://www.bikecad.ca/pedal_axle_height) · [Note di versione](https://www.bikecad.ca/version_23).

Lo [studio dell’inclinazione](lean-study.md) usa la geometria del corpo pedale e delle pedivelle per misurare la luce a terra durante il rollio.

## Sterzo e scavalco

L'asse sterzo nel telaio è `u = (-cos h, sin h)` nel piano XZ, con `h` angolo sterzo dichiarato. Dopo la rotazione si ottiene `u'`. `effective_head_angle_deg = atan2(u'_z, -u'_x)` è riferito al suolo. L'avancorsa `trail_mm` è la coordinata X dell'intersezione tra asse sterzo e suolo meno la X del contatto anteriore: è positiva quando l'intersezione è davanti al contatto. Se l'asse è parallelo al suolo entro `|u'_z| < 1e-12`, l'intersezione non è definita e `trail_mm` è `null`. La lunghezza forcella resta la distanza rettilinea **crown-to-axle**, mentre l'offset è perpendicolare all'asse sterzo; non va confusa con la componente assiale della forcella. [BikeCAD: fork offset](https://www.bikecad.ca/fork_offset) · [BikeCAD: lock frame e ruote](https://www.bikecad.ca/lock_frame).

BikeCAD descrive lo scavalco come distanza dal suolo alla parte superiore del tubo orizzontale a metà lunghezza ([fonte](https://www.bikecad.ca/standover_height)). Per il tubo standard senza override, `standover_mm` usa una convenzione specifica e riproducibile: il punto più alto della **sezione circolare normale** al segmento rettilineo modellato tra l’innesto dell’orizzontale sul piantone e `top_head_joint`, nel suo punto medio assiale. Dopo aver ruotato gli estremi nel riferimento a terra, con `Δx` e `Δz` differenze degli estremi e `r` raggio esterno del tubo:

```text
standover = (z'_inizio + z'_fine)/2 - z_suolo
            + r |Δx| / hypot(Δx, Δz)
```

Con un [orizzontale personalizzato](advanced-tubing.md), il riferimento è invece la sezione a metà della **lunghezza sviluppata** del percorso, includendo gli archi. Il risultato usa il più alto dei campioni del contorno esterno di quella sezione, trasformati nel riferimento a terra con l’orientamento impostato. È quindi una quota campionata, non l’estremo analitico continuo del profilo né il massimo lungo tutto il tubo; non certifica il confronto con ogni convenzione BikeCAD.

Per un tubo inclinato l'apice della sezione è spostato anche in X: non è necessariamente l'intersezione della superficie con la verticale passante per la X del centro della sezione. Il segmento termina alla giunzione modellata con inset e può differire da una linea nominale tra assi dei tubi. Questa definizione non sostiene equivalenza numerica completa con BikeCAD, né verifica la luce per il ciclista.

## Interfaccia mozzo–forcella

`front_hub_fit` distingue `not_evaluated` senza forcella, `matched_old_only` quando l'OLD coincide ma `fork_axle_diameter_mm` è assente, e `matched_old_and_axle` quando coincidono sia OLD sia diametro asse. Quote dichiarate incompatibili sono rifiutate nella transazione, senza modificare il documento precedente. I file precedenti senza diametro forcella rimangono validi con valore `null`. Questi confronti non certificano filettature, fissaggio, freni o compatibilità meccanica complessiva.

## Prove e limiti

[Le prove indipendenti](../../tests/test_ground_metrics.py) usano una Albarda di studio con 29×2,2 anteriore assunto (raggio 366,88 mm) e 700×48 posteriore misurato nell'esempio (raggio 359 mm); verificano assetto, contatti, BB, scavalco, centri, percorrenza crown-to-axle e invalidazione della provenienza dopo modifica. La misura nel test è un dato di prova, non una misura reale verificata. Con telaio orizzontale, raggio anteriore 350 mm, angolo 72° e offset 45 mm, una prova indipendente calcola `(350 cos 72° - 45) / sin 72° ≈ 66,4 mm` di avancorsa positiva; sono inclusi casi ad angolo elevato e avancorsa negativa. Le prove Rust/Python confrontano il modello completo con tolleranze del [contratto v1](core-contract-v1.md); le prove browser e CAD verificano i rispettivi percorsi integrati. Non è disponibile un confronto numerico certificato con BikeCAD per tutte le convenzioni o per tutte le varianti di forcella.
