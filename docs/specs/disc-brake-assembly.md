# Freni a disco dell’assieme

**Trasmissione → Freni a disco** permette di aggiungere, configurare e rimuovere il freno anteriore e quello posteriore indipendentemente. I controlli primari sono diametro del rotore, angolo pinza, famiglia di attacco e presenza di un adattatore di studio. Il dettaglio **Quote disco e attacco** raccoglie spessore, larghezza della pista e posizione del disco e dell’attacco. La selezione dal disegno apre il freno corrispondente. Le due viste 2D e la build SolidCraft/STEP usano le stesse primitive.

## Riferimenti e ingombri

Le quote laterali crescono verso l’interno a partire dalla battuta sinistra nominale del mozzo. Il piano del disco si trova a `hub_old_mm / 2 - rotor_inset_mm` nel riferimento del telaio. La pista è un anello di raggio esterno pari alla metà del diametro e raggio interno ridotto della larghezza della pista. La pinza è rappresentata da due fianchi separati e un ponte esterno. L’angolo parte da +X e cresce verso +Z. L’attacco e l’adattatore generico seguono il riferimento di posa impostato e la posizione dell’asse risolto. Lo slider muove il gruppo di studio posteriore con la ruota.

| Famiglia attacco | Anteriore | Posteriore |
| --- | ---: | ---: |
| Flat mount | 70 mm | 34 mm |
| Flat thru-bolt | 34 mm | |
| Post mount | 74 mm | 74 mm |
| International Standard | 51 mm | 51 mm |

La tabella indica l’interasse nominale dei fori secondo SRAM GEN.0000000005232 Rev V, pagine 6–7. I due riferimenti nel modello sono centrati sull’attacco di studio con separazione tangenziale pari all’interasse. La posizione completa dei fori, gli assi delle viti, i filetti, la scelta di un adattatore reale, la compatibilità con un componente specifico e le interferenze restano da verificare. Il risultato restituisce `fit: "not_evaluated"`. Il modello della pista non include spider, fissaggio al mozzo o dentature. Il CAD contiene solidi di ingombro e verifica geometria, volumi e riapertura. In distinta ogni freno montato compare come voce di massa da compilare. [Specifiche SRAM](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/aftermarket/disc-brake-caliper-mounting-specifications-for-road-and-mtb.pdf)

## CLI e MCP

- `bikecraft brakes progetto.json --changes '{"front":{"rotor_diameter_mm":180,"mount_family":"post_mount"}}'` aggiunge o modifica un lato.
- `assembly_brakes` riceve lo stesso oggetto `changes` con il documento completo. Senza modifiche monta entrambi i freni di studio quando assenti. `null` al posto dell’oggetto di un lato lo rimuove.
- `project_geometry` accetta `brake_changes` con le stesse chiavi per combinarle atomicamente con ruote o geometria. `assembly_solve` espone `brakes.sides` con datumi, interasse e fonte, e `brakes.primitives` per disegno e CAD.
- I campi per lato sono `rotor_diameter_mm`, `rotor_thickness_mm`, `track_width_mm`, `rotor_inset_mm`, `caliper_angle_deg`, `mount_family`, `mount_radius_mm`, `mount_inset_mm` e `adapter`. Le famiglie sono `flat_mount`, `flat_thru`, `post_mount` e `is_mount`.

## Confronto con BikeCAD

La guida descrive attivazione separata, pinza, rotore e adattatore, angolo regolabile e inseguimento dello slider. Questo incremento copre il flusso di studio e l’interasse nominale. Quote complete di interfaccia, catalogo, adattatori vincolati allo standard, freni a pattino e confronto diretto restano aperti. [Guida BikeCAD](https://www.bikecad.ca/disc_brakes) · [Prove](../../tests/test_brakes.py)
