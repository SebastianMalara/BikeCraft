# Carro posteriore: riferimenti e verifiche

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

This specification documents the generic rear triangle and its CAD, MCP and Studio checks.

Il telaio usa BB all'origine, X avanti, Y a sinistra e Z in alto; il lato trasmissione è Y negativo. Il percorso legacy usa `rear_old` anche come distanza tra gli estremi dei foderi e mantiene il cilindro di ingombro dello yoke. Il nuovo carro opzionale distingue i piani di riferimento dei due forcellini dall’OLD e modella quattro foderi circolari e due piastre generiche; non attribuisce un pezzo a catalogo né certifica uno standard. [Geometria](../../src/bikecraft/geometry.py) · [Compiler](../../src/bikecraft/solidcraft.py)

La nuova operazione `project.rear_triangle` abilita o configura il carro opzionale; CLI `rear-triangle` e MCP `project_rear_triangle` usano lo stesso dominio. Il contratto elenca 22 operazioni: 21 del core, inclusa questa, più `import.csv` gestita dall’host. Senza `geometry.rear_triangle`, i documenti mantengono i percorsi `legacy_yoke` o `tubular` precedenti.

## Riferimenti distinti

- **OLD** è la quota tra le battute del mozzo; **DS** indica qui la distanza fra le superfici interne dei forcellini adottate come riferimento telaio. I riferimenti per l'attacco dei foderi alti e bassi devono dichiarare separatamente i propri offset e lati.
- Una distanza sconosciuta o un'interfaccia non verificata deve restare tale; non dedurre automaticamente DS, filetti o standard dal solo OLD. L'apertura di un vecchio progetto conserva il percorso precedente; attivando il carro generico, i piani iniziali a ±OLD/2 sono ipotesi modificabili, non misure né regole universali.
- Un forcellino generico parametrico può rappresentare ingombro, foro e datum noti, con una qualità dichiarata. Geometria generica e dimensioni di studio non certificano un montaggio reale. Disegni pubblici non sono automaticamente ridistribuibili: il [disegno Paragon DR0044](https://paragonmachineworks.com/files/public-docs/DR0044.PDF) vieta la riproduzione senza permesso scritto.

## Yoke e regolazione

This rear-triangle model leaves single-sided and double-sided yokes outside its scope.

Nel modello BikeCraft, aumentando la posizione slider si muove il carrier verso +X se la lunghezza carro resta pilotante; con telaio bloccato il carrier resta fermo e asse, ruota e cassetta si spostano verso −X. Un blocco esplicito della quota carro impedisce quella variazione. La lunghezza di catena o cinghia non è implicita in questo movimento.

## Controllo continuo del singolo fodero

Il risolutore controlla l'inviluppo del fodero tondo su tutto il percorso analitico, anche con pieghe su piani diversi. La curvatura limita il rischio di sovrapposizione tra sezioni vicine lungo il tubo. Per le sezioni più lontane, il risolutore suddivide il percorso e confronta un limite inferiore della distanza tra gli assi con il diametro esterno.

Il campo `continuous_envelope` del fodero, disponibile in CLI con `solve` e in MCP con `frame_solve`, restituisce `separated` quando la separazione è dimostrata. Se gli inviluppi possono sovrapporsi o si raggiunge il limite di suddivisione, restituisce `inconclusive` e due intervalli misurati in mm dall'inizio del percorso. In Studio, apri **Tubi e costruzione → Carro e forcellini** e seleziona il fodero in **Parte del carro** per leggere l'esito. Il controllo riguarda il singolo fodero analitico. Le interferenze tra parti e i loft campionati richiedono verifiche distinte. [Prove](../../tests/test_rear_triangle.py)

### Testimone di auto-intersezione della parete

Se il controllo continuo è inconcludente, il risolutore esamina fino a 49 stazioni interne del singolo fodero circolare analitico. Per due stazioni non locali con tangenti non parallele interseca i piani di sezione, quindi gli intervalli della loro retta comuni a entrambi gli anelli di parete. Solo un punto strettamente interno a entrambi gli anelli, con margine numerico e controllo dei residui dei piani, produce `self_intersection_status: overlap` e `self_intersection_witness` con stazioni, punto e raggi. Poiché ogni raggio di piega supera quello esterno, entrambe le parametrizzazioni sono localmente regolari; il testimone interno dimostra sovrapposizione volumica delle due porzioni analitiche. Il progetto resta leggibile e non viene modificato o respinto da questo rapporto.

Il numero finito di stazioni cerca soltanto testimoni positivi: nessun punto trovato lascia `not_certified`, anche in casi quasi tangenti o con piani quasi paralleli. `continuous_envelope` mantiene il proprio esito indipendente. Il controllo riguarda la parete circolare nominale del fodero, non certifica il loft CAD campionato, altre parti o la parete minima tridimensionale. In Studio, selezionando il fodero, il testimone positivo mostra le due stazioni accanto all’esito separato dell’inviluppo continuo. Se non c’è un testimone, non compare una dichiarazione di sicurezza. Il punto completo è nel risultato di dominio, CLI e MCP. [Prove indipendenti e parità](../../tests/test_stay_wall_intersection.py)

## Ponticelli dei foderi

In Studio apri **Tubi e costruzione → Configura carro → Ponticelli del carro** e attiva il ponticello dei foderi bassi, alti o entrambi. Scegli se misurare lungo il fodero sinistro o dall’asse posteriore, quindi indica distanza, diametro e parete. In **Curvatura e asimmetria** puoi impostare una freccia e spostare l’attacco lato trasmissione. Entrambe le viste del telaio mostrano il risultato. Selezionando il ponticello puoi leggere lunghezza sviluppata, distanza asse–centro nella vista laterale e, con ruota montata, l’intervallo di luce dell’ingombro rispetto allo pneumatico.

Apri **Sezione tonda** e attiva **Usa sezione ovale** per impostare il secondo diametro. Sul ponticello curvo il primo diametro è radiale e il secondo è normale al piano dell’arco. Sul ponticello diritto il primo asse segue la direzione dal riferimento dei forcellini al centro del ponticello, proiettata sulla sezione. Il foro interno sottrae la parete da ciascun semiasse. La parete è quindi una quota sui due assi. Il calcolo della luce usa i raggi del cerchio inscritto e di quello circoscritto alla sezione, quindi può dare un intervallo più ampio rispetto alla sezione tonda.

La misura lungo il fodero parte dall’estremità al forcellino. Il lato trasmissione usa lo stesso sviluppo più l’eventuale correzione. La misura dall’asse usa il centro del ponticello nel piano XZ. Il calcolo cerca, partendo dai forcellini, il primo attraversamento della quota sul tratto di foderi utilizzabile. Su geometrie ripiegate o in un punto di tangenza isolato può essere necessario scegliere direttamente lo sviluppo. Gli attacchi sono risolti sui segmenti e sugli archi effettivi. Zero dà un tubo diritto. La freccia curva misura lo scostamento a metà corda. Una freccia positiva allontana il centro dal carrier.

Con lo slider e il telaio libero la quota dall’asse resta pilotante. Con il telaio bloccato il ponticello resta solidale ai foderi, mentre cambia la distanza dal vero asse. Lo sblocco riprende la quota impostata. Se lo sblocco segnala che la quota è irraggiungibile, riporta lo slider verso la posizione di partenza.

Apri **Foro del ponticello** e attiva **Aggiungi foro passante** per forare entrambe le pareti. Il foro parte a metà sviluppo del ponticello, con asse perpendicolare al piano dell’arco. Sul ponticello diritto usa il secondo asse della sezione. **Asse–faccia foro** misura in laterale fino al centro dell’apertura esterna sul verso positivo del secondo asse locale. Le viste mostrano il centro e l’asse del foro. Il diametro resta sotto la larghezza interna del tubo in direzione radiale.

Dentro **Foro passante**, apri **Sede per il dado** e scegli faccia, diametro e profondità. Il diametro della sede deve superare quello del foro. La profondità si misura dalla superficie esterna del grezzo lungo l’asse del foro. Il fondo deve formare un anello piano interamente nella parete. Se diametro, profilo e spessore non lo consentono, Studio riapre i campi della sede per correggerli. La quota **Asse–faccia del foro** conserva il riferimento alla faccia positiva del grezzo. Il risultato riporta separatamente il centro del fondo e la distanza asse–fondo.

In CLI usa `bikecraft rear-triangle progetto.json --configuration carro.json` con una configurazione completa. In MCP usa `project_rear_triangle` con lo stesso oggetto `configuration`. Esempio del campo opzionale da aggiungere a `geometry.rear_triangle`:

```json
{
  "bridges": {
    "chain_bridge": {"from_dropout_mm": 340, "diameter_mm": 14, "wall_mm": 1},
    "seat_bridge": {"axle_to_hole_face_xz_mm": 330, "brake_hole_diameter_mm": 6, "diameter_mm": 16, "normal_diameter_mm": 10, "wall_mm": 1.5, "rise_mm": 8, "drive_offset_mm": 3,
                    "brake_nut_recess": {"diameter_mm": 8.2, "depth_mm": 1.15, "side": "negative"}}
  }
}
```

Usa un solo riferimento per ponticello. Il CAD esporta tubi cavi diritti e curvi come corpi separati, anche con sezione ovale. La verifica confronta il volume asportato, i diametri e gli assi cilindrici in nativo e STEP. Per la sede controlla anche il piano del fondo e i due bordi circolari. Le estremità del grezzo arrivano agli assi dei foderi. Si possono applicare le sgolature ai due capi anche sui [ponticelli curvi](miter-templates.md#sgolature-3d-dei-ponticelli-curvi), se il taglio continuo è verificabile entro un tratto diritto, un arco o [un raccordo fra i due](miter-templates.md#innesti-su-una-curva-del-fodero). Restano gli innesti che attraversano più di un raccordo, le filettature e la compatibilità del freno.

## Standard e compatibilità

La presenza del cambio e quella di una piastrina sono indipendenti. SRAM distingue la piastrina UDH dal montaggio Full Mount sulla specifica interfaccia del telaio attorno all'asse. Un foro generico non dimostra conformità UDH, T-Type o di un prodotto; occorrono dati applicabili, versione della specifica, geometria e verifiche pertinenti. I modelli senza tali dati devono riportare compatibilità `unknown` o `not_evaluated`. [SRAM: UDH e Full Mount](https://www.sram.com/en/learn/understanding-udh-and-full-mount) · [SRAM: frame fit](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf)

## Distanze di studio

Il report confronta ciascun fodero con il profilo di studio della gomma e i due foderi bassi con le corone primitive e gli ingombri delle pedivelle sia nella posizione corrente sia durante il giro completo. La distanza è valutata sul centro del fodero, meno il suo raggio esterno: costituisce un inviluppo conservativo, non la distanza esatta fra pareti lavorate. Campioni distanti al massimo 2 mm lungo l’arco forniscono un limite superiore campionato; il limite inferiore sottrae metà dell’intervallo massimo, usando la proprietà 1-Lipschitz della distanza firmata. `clear` richiede limite inferiore maggiore di 1e−9 mm; `overlap` richiede limite superiore minore di −1e−9 mm; in mezzo è `inconclusive`. Un componente assente dà `unknown`. Ogni riga conserva coppia, posa, ipotesi, intervallo e punto campionato.

In Studio, **Carro e forcellini → Parte del carro → Ingombri di studio** mostra separatamente **Posizione attuale** e **Giro completo** per ciascuna pedivella quando selezioni un fodero basso. Il giro completo è esatto per il box parametrico: ruotando attorno al movimento centrale, il box riempie un cilindro il cui raggio è la distanza dallo spigolo esterno e la cui larghezza è lo spessore della pedivella. Il calcolo della distanza lungo il fodero conserva i limiti campionati descritti sopra. Le righe aggiuntive hanno `target_kind: "crank_sweep"` e sono esposte in `geometry.rear_triangle.clearance.rows` dal comando CLI `assembly-solve` e da MCP `assembly_solve`.

Le corone e i pignoni con diametro esterno dichiarato aggiungono una verifica cilindrica separata. L’inviluppo comprende i denti secondo le quote inserite. Le teste lato telaio dichiarate sulla corona sono verificate separatamente sul giro completo. Restano i profili dettagliati delle ruote dentate, le sedi, lo spider, le pedivelle misurate, i pedali e le deformazioni sotto carico. [Misure della trasmissione](drivetrain-assembly.md#diametro-esterno-per-la-luce-dal-carro) [Calcolo](../../src/bikecraft/rear_clearance.py) · [Test indipendenti](../../tests/test_rear_clearance.py).

## Testimoni di accettazione

- OLD 142 mm e DS esplicitamente 135 mm con telaio simmetrico: superfici di riferimento Y=±67,5 mm e battute mozzo Y=±71 mm; applicare e verificare offset dei foderi alti e bassi indipendentemente su ciascun lato. Con OLD=DS=135 mm, le due coppie sono ±67,5 mm. Nessuno dei due esempi autorizza a inferire la quota assente.
- Per una corsa consentita di 10 mm, verificare il vettore di traslazione secondo la convenzione effettivamente scelta: nel modo telaio fisso ruota e cassetta si spostano insieme, foderi e riferimenti telaio rimangono fermi e le quote derivate cambiano coerentemente. Fuori corsa o input non valido devono fallire senza modifiche parziali; documentare separatamente un eventuale modo con asse fisso.
- Se un modello fornisce misure di distanza, usare geometrie dichiarate e casi indipendenti di separazione positiva, contatto e sovrapposizione; senza dati sufficienti restituire `unknown`, non un gioco di sicurezza. La corona attuale è un anello al raggio primitivo: non prova l'ingombro dei denti. La pedivella è un box generico; un risultato vale solo per quella forma e posa, non per tutte le rotazioni o il tallone.
- Applicare verifiche a viste e datum condivisi, persistenza JSON, vincoli e transazioni, apertura legacy, nativo/STEP riaperti, e revisioni CAD senza alterare la sorgente. Una singola fixture non completa BC-008: rimangono standard, altri tipi di forcellini, yoke, varianti foderi e controlli per moto e componenti reali finché non provati.

## Prove circoscritte dell’incremento

I [due test CAD dedicati](../../tests/test_rear_triangle_cad.py) comprendono il confronto di sei corpi di carro e otto controlli degli assi delle aperture e sedi, la riapertura dei file nativi e STEP, una revisione di curve/slider con ID produttori conservati, il passaggio da asola a foro fisso con sostituzione esplicita e il ritorno al legacy. Il controllo negativo rifiuta un asse spostato e una sede mancante. I [due test CLI/MCP](../../tests/test_rear_triangle_channels.py) coprono scoperta via stdio, editing di un assieme con `project_geometry`, blocco, slider e recupero da errore. Queste sono prove sul modello generico, non misure di parti reali.

Il confronto interno browser passa 110 casi WASM e 58 anteprime; lo zoom browser reale al 200% è stato verificato sul flusso del carro.

### Assieme di studio riproducibile

La [fixture salvata](../../tests/fixtures/rear_clearance_assumed_29.json) usa un progetto gravel generico senza attribuzione a un telaio commerciale. La geometria del carro è **assunta**, non misurata; la ruota posteriore dichiara pneumatico di studio 29×2,2 con BSD 622 mm, altezza e larghezza 55,88 mm, `tire_basis: assumed`. La corona generica ha 40 denti, diametro esterno dichiarato 180 mm, spessore 3 mm e linea catena 47,5 mm. La pedivella è un box parametrico di lunghezza 170 mm, larghezza 25 mm e spessore 15 mm. Le dimensioni sono esempi scelti per il modello: nessuna corrisponde a una misura verificata su componenti fisici. I foderi bassi sono diritti, diametro 19 mm; i riferimenti dei forcellini sono ±71 mm, con OLD 142 mm come ipotesi del caso, non regola generale.

Per il fodero basso lato trasmissione, nella posa salvata il report indica **overlap** con la gomma (circa −3,35 a −2,35 mm), **clear** con l'inviluppo esterno della corona (circa 1,05 a 2,05 mm) e **clear** sul giro completo della pedivella destra (circa 6,02 a 7,02 mm). La prova confronta i testimoni e i limiti con distanze indipendenti e un campionamento più fitto; verifica anche il cambio di fase e la riapertura dello stesso documento. CLI `assembly-solve` e MCP `assembly_solve` restituiscono le stesse righe. [Prova](../../tests/test_rear_clearance_fixture.py)

I valori descrivono esclusivamente gli inviluppi dichiarati e non certificano spazio fisico o idoneità alla costruzione. Mancano profili e tolleranze misurati, deformazioni, catena, pedali e geometria reale dello yoke; il contatto fra inviluppi conservativi non prova da solo il contatto tra pareti reali. L’issue #8 resta aperta per questi limiti e per gli altri obiettivi non ancora modellati.

La stessa fixture è stata usata in una copia CAD con uno yoke
sintetico e un datum dichiarato. La prova congiunta verifica
gomma–yoke e corona–yoke nella posa montata e pedivelle–foderi
bassi sul giro nominale completo.
[Condizioni, distanze e limiti](../harnesses/project-tasks.md#verifica-congiunta-di-gomma-corona-e-pedivelle)

## Dropout plate profile and DXF

The two generic dropout plates share one 2D profile (`crates/bikecraft-core/src/dropout_plate.rs`). Its outline is the axle-centred `plate_length_mm` × `plate_height_mm` rectangle that the 3D plates, drawings, clearance checks and the Python adapters already read. Holes use axle-relative plate coordinates: `x` along the plate x axis (forward on an unrotated plate), `z` up.

Optional `dropouts.fittings` adds, on a fixed plate without a hub recess:

- `hanger`: a rectangular area of the drive plate kept for a derailleur hanger (`x_mm`, `z_mm`, `length_mm`, `height_mm`), with an optional bolt hole at its centre (`hole_diameter_mm`, 0 = none);
- `eyelets`: up to four holes on both plates (`x_mm`, `z_mm`, `diameter_mm`).

The hanger area must lie on the plate. Every fitting hole keeps a 2 mm web from the plate edges, the axle hole and the other holes. Without `fittings` the plates are the legacy generic plates, unchanged in the resolved geometry and the CAD bodies.

In the egui rear editor (**Tubes → Rear triangle**), **Hanger area** and **Eyelet hole** add a generic default and grow the plate to cover it; editing their numbers grows it again when needed. **Fit outline to axle, stays and fittings** sets the plate to the smallest axle-centred size that covers the axle hole (and slider travel), every stay end with its radius, the hanger area and the eyelets, keeping 6 mm of material. **Export plates DXF (1:1, mm)** downloads both plates in one file: millimetre units, seen from the drive side with forward to the right, the left plate at the origin and the drive plate to its right. The outlines are closed polylines on `OUTLINE`, the holes circles on `HOLES`, and the side names, plate thickness and the generic note on `TEXT`.

The 3D plate is a `dropout_plate` body (axle hole only) or a `mounting_plate` body with the same holes, built from the same profile by the Rust CAD plan, the FreeCAD plan and the SolidCraft commands. The plate is generic study geometry: it does not certify any axle, hanger or dropout standard, and the DXF says so. [Profile and DXF tests](../../crates/bikecraft-core/src/dropout_plate.rs) · [Python and CAD adapters](../../tests/test_dropout_plate_profile.py)

## Kickstand plate

`rear_triangle.kickstand_plate` declares a generic flat plate between the chain stays, behind the bottom bracket (`crates/bikecraft-core/src/kickstand_plate.rs`):

- `front_edge_mm`: arc length along each chain stay, from its start at the bottom bracket, to the plate's front edge. Both stays use the same station.
- `hole_spacing_mm`: the bolt-hole pair spacing (10–80 mm; the editor offers the common 18 mm and 40 mm);
- `hole_diameter_mm` (3–12 mm) and `thickness_mm` (1–12 mm);
- `length_mm`, optional: the plate length along the stays, at least the spacing plus a hole plus 2 mm of web at each end. Without it the plate is the spacing plus a hole plus 6 mm at each end, rounded up to whole millimetres (36 mm for 18 mm, 58 mm for 40 mm).

The plate spans the two chain stay centrelines at its centre station, so its edges lie inside the stays. Its x axis points forward along the stays' mean direction, its y axis across from the drive stay to the left stay and its normal up. The mid-plane passes through both centrelines, and the two holes sit on the plate centreline at ±spacing/2. When the two stay points differ by more than 0.5 mm in x or z (stays declared per side), the resolved plate is flagged `asymmetric` and the rear triangle adds a warning. A plate that runs past the shorter stay, or that leaves less than a 2 mm web beside the holes, is refused.

The resolved plate (`rear_triangle.kickstand_plate`) also carries `clearance.rows`, one row per target: the mounted rear tyre, each fitted chainring (pitch-circle annulus or declared outer envelope) and the rear disc rotor. Each row samples the plate's surface at most 2 mm apart and reports `clear` (lower bound above zero), `overlap` (a surface sample inside the solid) or `inconclusive`. A target with no fitted geometry (a frame without an assembly, no chainring, a rim brake) stays `unevaluated`. The holes are not subtracted, which keeps the check conservative.

The same resolved plate feeds the `rear_kickstand_plate` mounting-plate body in the Rust CAD plan, the FreeCAD plan and the SolidCraft commands, and the side, top and seat-plan drawings, which draw the outline with both holes cut out and each hole axis dashed. In the egui rear editor (**Tubes → Rear triangle**), **Kickstand plate between the chain stays** adds the 18 mm default 8 mm along the stays; changing the spacing drops a declared length so the plate takes the derived length. The plate is generic study geometry and does not certify any kickstand standard. [Core tests](../../crates/bikecraft-core/src/kickstand_plate.rs) · [Python and CAD adapters](../../tests/test_kickstand_plate.py)

## Catalogue bent stays

A declared stay may carry `catalog_tube`, a snapshot of one
[catalogue bent stay](../CATALOGO.md#pre-bent-stays-bent_stays-issue-135):
`code`, `source`, `stock_length_mm` and its `bends` (`from_tip_mm`,
`radius_mm`, `angle_deg`, `turn`, optional `angle_label`), plus the two free
values `tip_cut_mm` and `plane_deg`. The document is self-contained, so a
project reopens identically even if the catalogue changes. A stay with
`catalog_tube` keeps `bends` empty; documents without the field are unchanged.

**Fit.** The shape is rigid. The tip sits at the dropout end point, `tip_cut_mm`
from the uncut tip. The printed vertices follow from the distances and
deflections; the far straight closes on the stay chord in closed form and the
shape rotates in its plane to meet the joint end. The bend plane contains the
chord and is rolled about it by `plane_deg`: 0 lateral (plan view, first bend
outward), 180 inward, 90 upward and -90 downward in the side view. The left and
drive fits mirror each other. The vertices become ordinary stay bends, so the
drawing, clearances, miters, mass, cut list and CAD use the existing path.
Increasing `tip_cut_mm` slides the shape towards the joint.

**Pair-axis snapshots (#165).** A snapshot can carry `pair_axis` in place of
`bends`. The store keeps the source readings. Each of `headings_deg` is
`[plan, elevation]` in the drawing datum, ordered dropout to joint. Positive
means outwards in plan or upwards in elevation. A heading vector is
`unit(1, tan(plan), tan(elevation))`. The turn at consecutive vectors `u`, `v`
is `atan2(|u × v|, u · v)`. Its bend plane is the span of `u` and `v`, and
its tangent run is `radius × tan(turn/2)`. The model places each virtual
vertex at the projected station by advancing on the preceding vector. A first
station marked `along_tip` is a distance along that straight, so the core
projects it by the straight's longitudinal component.

For MPV160B207 the angular datum is the middle straight, inclined to the
horizontal station axis. Its plan supplies a 557 mm span and 142 mm tip gap.
Let `α` be the datum inclination. The three headings in the dimensioning
frame are `α − 6°`, `α`, `α − 12°`. The first projected station is
`x₁ = 185 cos(α − 6°)` and the second is 325 mm. Seek the zero of
`71 + 185 sin(α − 6°) + (325 − x₁) tan(α) + 232 tan(α − 12°)` by bisection.
Each term is a published dimension or its projection. For MPV160B208 both
end headings point inwards. The three headings `−8°, 0°, −21°` give turns
`+8°` and `−21°` and a first vertex at `(220, −220 tan(8°), 0)` mm.

The bridge from the stock chord to the frame chord is a rigid rotation of
the chord and its projected lateral/up axes. The drive side mirrors that
basis. Consequently a bend in elevation and one in plan keep their relative
planes in the drawing, plan views, inspector length, workshop and STEP.

With no `stock_length_mm`, the shape is anchored at the printed tip, the
snapshot accepts only the default zero slide, and stock, both trims and both
slide ranges are `null` in the fit report. The joint straight is sized to the
frame to show the installed shape and its developed length. Geometric joint
miters remain available. Studio hides stock trims and slide controls, labels
the source as partial dimensions, and keeps shape rotation and unlocking.
The cut list retains the supplier code and the developed path length.

**Report.** `rear_triangle.stays.<role>.catalog_tube` in `frame.solve` gives
both cuts (`tip_cut_mm`, `far_cut_mm`), the developed length, the stock, the
straight lengths before the first and after the last bend, the fitted vertex
bends, the slide range that keeps the geometry valid (`tip_cut_range_mm`) and
the narrower range where the stock reaches both ends (`stock_range_mm`).
`issues` lists `stock_short_tip`, `stock_short_far`, `bend_in_dropout` (a bend
starts inside the dropout plate outline) and `bend_in_joint` (inside the BB
shell for chain stays, the seat tube radius for seat stays). Short stock and
zone conflicts are reported, not rejected. A cut that falls inside a bend, or a
shape that cannot span the stay, is rejected and the previous document stays.

**Studio.** The chain and seat stay cards offer **Bent tube from catalog**,
filtered by family and diameter. Applying a tube sets both stays of the family
through `studio.tube_bend` with `set_catalog`; the transaction chooses the
smallest tip cut that keeps both cuts in stock, or the slide nearest an uncut
tip when the stock cannot reach both ends. The diameter and wall become the
catalogue outside diameter and central wall; the oval section, butting and taper
are not modelled and the card says so. While locked, bend handles are hidden and
bend edits are refused; the card changes only the slide and the plane, shows
both cuts and the warnings. **Unlock from catalog** (`unlock_catalog`) writes the
fitted vertices back as custom bends with identical geometry.

**Exports.** The workshop cut list fills the stock code, source, length and
both trims of each catalogue stay (stock origin at the dropout end). The
construction table offers `chain_stay_tip_cut_mm`, `chain_stay_far_cut_mm`,
`seat_stay_tip_cut_mm` and `seat_stay_far_cut_mm`, empty for other stays.

Verification: [catalogue and engine agreement tests](../../tests/test_catalog_bent_stays.py),
Rust `catalog_stay::tests` and `tube_bend::rear_tests`, and
`scripts/studio_catalog_stays_smoke.cjs` with `BIKECRAFT_STUDIO_URL` on each
edition at 1366 × 768 and 390 × 844.

## Different stays per side

Issues #136 (chain stays) and #137 (seat stays). The declared rear triangle has
always resolved four independent stays (`chain_left`, `chain_drive`,
`seat_left`, `seat_drive`): solve, clearances, miters, cut list, mass, drawing,
sheets and CAD read each role on its own. What was missing is the declared
intent and the edits that keep the two sides of a family equal, or let them
differ on purpose. There is no second stay model.

**Document.** `geometry.rear_triangle` gains two optional booleans,
`chain_stays_per_side` and `seat_stays_per_side`. They are written only when
true, so documents saved before keep their bytes, and the solver does not read
them: geometry, reports and exports come from the four stays as declared.

**Mirror relation.** The left stay of a family mirrors the drive stay when every
field is equal except the transverse coordinate, which changes sign:
`start_offset_mm[1]`, `end_offset_mm[1]` and every `bends[].offset_y_mm`.
Diameter, wall, `start_host`, `start_at_seat_stay_joint`, `end_on_dropout`,
`dropout_flange` (expressed inward/outward per side) and `catalog_tube`
(whose fit already mirrors by side) are compared as they are; a `section`
mirrors with the opposite `clock_deg`. Numbers match
within 1e-9 mm. The relation concerns the stay declarations; the two dropout
reference planes stay separately declared, so mirrored stays on asymmetric
dropouts remain the same shape at different positions.

**Effective state.** A family is *per side* when its flag is true or its two
stays do not mirror each other. A project saved before this change with
different sides therefore opens per side with its geometry untouched, and a
project whose sides mirror opens with the option off. Off always means the two
sides mirror. The Studio preview reports the state as
`stay_sides.<chain|seat>` with `per_side`, `declared` and `mirrored`.

**Edits.** The `studio.tube_bend` transaction applies stay edits to the member
side and, when the family is not per side, mirrors the result onto the other
side in the same revision:

| Input | Effect |
| --- | --- |
| `set_per_side: true` | Sets the family flag. Geometry is unchanged. |
| `set_per_side: false` | Copies the member stay, mirrored, onto the other side and removes the flag. |
| `set_section` | `diameter_mm`, `wall_mm`, and optionally `profile`: a stay section (see [Non-round stay sections](#non-round-stay-sections)), or `null` to return to round. |
| `set_deformations` | A list of local crimps and dimples (see [Stay crimps and dimples](#stay-crimps-and-dimples)), or an empty list to remove them. |
| `set_attachment` | `start_offset_mm` (BB or seat cluster) and `end_offset_mm` (dropout), in frame coordinates for the member side. |
| `set_bends`, bend add and remove, bend drags | Bends (position, offsets, radius). |
| `set_catalog`, `unlock_catalog` | A catalogue bent stay, or its unlocking, for one side or both. With `published` (the catalogue record) the core applies the record's section. |
| `set_catalog_fit` | `tip_cut_mm` and `plane_deg` of the catalogue stay. |

An explicit `link_stays` boolean still overrides the derived linking for one
edit. The full rear-triangle editor and `project.rear_triangle` keep writing
the four stays as given: a configuration whose sides differ is simply per side.
When a catalogue tube is applied to one side only, the slide is chosen for that
side alone; the other side keeps its own tube, bends or straight path.

**Clearances.** The rows of `rear_triangle.clearance` already carry `stay_id`.
The preview adds `stay_brake_clearance.<role>` for the four stays against the
modelled rear brake (disc rotor and caliper, or rim caliper), with the same
bounds as `seat_brake_clearance`, so the non-drive chain stay reports its gap
to the disc and caliper.

**Exports.** The cut list, miters and CAD already emit one member per role.
The construction table keeps `chain_stay_tip_cut_mm`, `chain_stay_far_cut_mm`,
`seat_stay_tip_cut_mm` and `seat_stay_far_cut_mm` for the non-drive side, as
before, and adds the drive side (`chain_stay_drive_tip_cut_mm`, …) and the
developed length of each of the four stays. None is selected by default, so
existing tables are unchanged.

**MCP and CLI.** `project_rear_triangle` / `bikecraft rear-triangle` and
`project_geometry` with `changes.rear_triangle` accept the two flags with the
rest of the configuration.

Verification: Rust `rear_triangle::tests` and `tube_bend::rear_tests`,
[per-side tests](../../tests/test_asymmetric_stays.py) with Python, native and
real OCP STEP, WASM comparison cases `asymmetric-stays-*`, and
`scripts/studio_asymmetric_stays_smoke.cjs` on each edition at 1366 × 768 and
390 × 844.

## Non-round stay sections

Issue #166. A stay without `section` keeps its round `diameter_mm` along the
developed centreline. `section` declares an elliptic outer shape, dimensioned
as a catalogue drawing prints it:

- `stations`: one to eight `{from_tip_mm, side_mm, plan_mm}`, strictly
  increasing from the uncut tip at the dropout end (0–2000 mm). `side_mm`
  lies in the side view, normal to the centreline; `plan_mm` across it. Both
  lie in (2, 80) mm and exceed twice the stay wall. Between stations the axes
  vary linearly; beyond the first and last they are held.
- `clock_deg` (±90°): rotation of the side axis about the centreline towards
  the plan axis. The drive stay of a mirrored pair carries the opposite sign.
- `source` and `assumed` (`orientation`, `transition`, `extent`): where the
  section comes from and which of its properties the source does not publish.

The wall is the stay's `wall_mm`. With a catalogue tube, stations are offset by
its `tip_cut_mm`. The section frame at each plane is `u = unit(ref × t)` with
`ref = y` (or `z` when `|t_y| ≥ 0.9`), `v = t × u`, then rotated by
`clock_deg`; `u` carries `side_mm`. The resolved stay keeps its envelope
(the largest axis) in `diameter_mm` and adds:

- `sections[].section` on every drawing plane, with `width_mm` along `axis_u`
  and `height_mm` along `axis_v`. The side, chain-plane and seat-plane views,
  and the tyre, chainring, crank and brake clearances read these per-plane
  axes; the seat-cluster clearance uses the envelope, which is conservative;
- `section_profile`: the stations at their developed position, the start
  (joint) and end (tip) sections, the envelope, the exact material volume
  (Simpson on each interval between path joints and stations, exact for the
  linear elliptic annulus of a centred section) and `loft`, a sparse set of
  planes at the path joints, stations and every 5° of each arc (at most 150).

**CAD.** SolidCraft lofts the stay through `loft` in pieces split at path
joints and stations. OCP STEP and FreeCAD build a `section_loft` body: each
plane has explicit outer and inner outlines in its own `(u, v)` (ellipse,
line, arc or spline, seam at `+u`, counter-clockwise), and each piece is
`ruled` (straight, exact), `revolve` (constant section on an arc, exact) or
`smooth` (a varying section on an arc, a sampled approximation). The body
declares the core volume and analytic bounds; both backends validate within
1e-3 relative volume and 0.25 mm bounds, and the OCP plan validator checks an
independent polygon estimate. The same body describes custom tube profiles the
exact sweeps cannot (rectangular and teardrop sections, ovals whose larger axis
changes, tapers along a bend) and round or oval bridges without a brake hole.

**Limits.** Butting is not modelled. A miter at a profiled stay end requires a
constant section along the terminal straight. The wall self-intersection
witness is skipped for profiled stays. FreeCAD and OCP still refuse bridges
with a brake hole and stays with a dropout flange.

## Stay crimps and dimples

Issue #167. `deformations` on a chain or seat stay lists up to four local
pressings, applied together and not overlapping:

- `from_tip_mm` (0–2000): the centre, measured along the developed centreline
  from the uncut tip, like a section station;
- `length_mm` (4–600): the full length, transitions included;
- `depth_mm` (0.05–30): how far the face moves in at full depth;
- `shape`: `flat`, a plane die (a crimp), or `dimple`, a round die of
  `radius_mm` (1–500) whose axis lies across the stay;
- `transition_mm` (0.5 to half the length, default a quarter of it): the
  depth ramps in with a cosine at each end and is held in between;
- `face_deg` (±180°, default 0): the pressed face. 0° presses towards the
  wheel (the stay's inboard side), 90° upwards, 180° outwards, −90° downwards.
  Because the face is relative to the stay's side, a mirrored pair carries the
  same declaration.

A round stay with deformations is resolved as a one-station section of its own
diameter. Each zone must lie inside the tube, one section envelope from either
end; a stay closer than 1 mm to the frame plane cannot tell inboard from
outboard and is refused.

**Outline.** At each plane in a zone the undeformed ellipse is sampled at 96
points from `+u`, counter-clockwise; points beyond the die surface move along
the pressing direction onto it, with a smooth 1.5 mm blend (or the depth, if
smaller). The inner outline is pressed by a die offset by the wall, so the wall
keeps its thickness under the die. The plane's `section` becomes
`kind: "outline"` with `outer`, `inner`, `direction`, `depth_mm`, `area_mm2`
and the undeformed axes; the bore left along the pressing direction must stay
at least 1 mm and the two outlines must not fold or cross, otherwise the edit
is refused.

**Resolved stay.** `section_profile.deformations` gives each declaration with
its developed start, centre and end, the centre point, the world pressing
direction and the minimum bore. Zone edges become stations of the profile; the
loft gains six planes per transition and a plane every 10 mm or less of held
depth (at most 300 planes). The volume integrates the exact pressed areas,
with the centroid correction on arcs.

**Views and clearances.** The side, chain-plane and seat-plane views draw the
pressed outlines and mark each deformation at its deepest point with a short
leader and a title (shape, depth, length) in six languages. Tyre, chainring,
crank and brake clearances measure every non-round or pressed plane on its
outline points, so a dimple facing the tyre increases that side's clearance by
up to its depth.

**CAD.** SolidCraft lofts closed periodic splines through each pressed plane.
OCP STEP and FreeCAD build the `section_loft` with spline outlines and `smooth`
pieces across zones, sewing the outer, inner and end faces into one shell
instead of Boolean cuts and fuses. OCP measures the volume adaptively when a
body has smooth pieces. All three validate against the core volume and bounds.

**Edits.** `set_deformations` on `studio.tube_bend` replaces the list on the
member stay and mirrors it with the rest of the stay when the family is linked.
In Studio the stay card offers **Crimps and dimples**: one row per deformation,
Add, Remove and Apply, keyboard ordered, with the core's refusal shown in the
card.

**Limits.** The pressing keeps neither the perimeter nor the wall cross-section
area: the tube does not bulge sideways. The blend radius is assumed, not taken
from a die. Deformations apply to stays only, and the seat-cluster clearance
still uses the envelope.
