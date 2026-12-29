# Tubazioni avanzate: contratto e verifiche

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

BC-003 / issue #3 è **parziale e aperta**. Il presente documento descrive il modello di studio e le prove disponibili.

Il percorso standard senza override taglia i profili di spessore dei tubi di catalogo senza scalarli e genera i tubi superiore e obliquo circolari; piantone e foderi usano geometrie di studio limitate. I profili di catalogo non attribuiscono automaticamente tubi Columbus a un telaio Nordest. [Catalogo](../../src/bikecraft/catalog.py) · [Compiler](../../src/bikecraft/solidcraft.py)

## Modello di studio e limiti

Gli override dei tubi superiore, obliquo e piantone dichiarano sezione, dimensioni, orientamento, stazioni di spessore, lunghezza e provenienza del grezzo, estremità iniziale e verso. Il taglio conserva le stazioni materiali senza riscalarle, inclusa l'inversione del verso; la coordinata materiale su una curva è misurata lungo la lunghezza del percorso, non lungo la corda. Dimensioni e spessori sono in millimetri e interpolati linearmente tra le stazioni. Una sezione ovale definita da ellissi interne ed esterne concentriche **non garantisce uno spessore costante misurato lungo la normale**: il metodo e la sua limitazione devono essere dichiarati. I profili non misurati o di fantasia restano identificati come geometria di studio.

Le curve del modello sono raccordi circolari tra segmenti: le stazioni materiali seguono la lunghezza dei tratti rettilinei e degli archi, e le sezioni mantengono un orientamento coerente lungo il percorso. Il controllo del raggio locale precede la verifica continua descritta qui sotto. Rifiutare profili interni non validi, pareti nulle o negative e raccordi che non entrano nei tratti disponibili senza pubblicare una revisione non valida. Le sezioni e la traiettoria usate per disegni, CAD e STEP devono riferirsi agli stessi dati del documento.

I quattro profili e le curve multiple sono disponibili nei tre tubi principali. Sono disponibili i manicotti superiore e inferiore del piantone e i [ponticelli cavi diritti e curvi](rear-triangle.md#ponticelli-dei-foderi). Restano offset dedicati, la generalizzazione dei profili agli altri tubi e la convalida continua dei loft CAD e dei percorsi fuori piano. Sgolature e dime rimangono prove di officina distinte.

Pre-bent rear stays can also carry signed plan and elevation headings from
the supplier. They use independent circular fillet planes through consecutive
tangents. [Pair-axis conversion and partial trims](rear-triangle.md#catalogue-bent-stays).

## Authored sections at the tube's nodes (#181)

The top, down and seat tube profiles can be authored at the tube's own nodes
instead of on the stock. Stays keep their own sections and pressings
([#166 and #167](rear-triangle.md#non-round-stay-sections)).

**Presets and orientation.** Each station chooses one preset. Sizes are
outer sizes in millimetres in the section's local axes: `u` across and `v`
up, turned together by `roll_deg`. The editor and the inspector draw both
axes.

| Preset | Stored as | Parameters |
| --- | --- | --- |
| Round | `round`, width = height | diameter, wall |
| Square | `rectangular`, width = height | side, wall, corner radius |
| Rectangular | `rectangular` | width (`u`), height (`v`), wall, corner radius |
| Oval | `oval` | width (`u`), height (`v`), wall |
| Teardrop (study aero) | `aero` | rear diameter (`u`), chord along `+v` from the tail to the tip, wall |

**Stations.** `centreline_stations` places each station at `at`, a fraction of
the developed centreline, including bends:

- `at` runs from the start node (0) to the end node (1), with the middle node at 0.5. The tube's endpoints are named in the editor; the down tube, for instance, runs from the bottom bracket to the lower head tube joint.
- The three nodes are required. Up to 13 further stations can be added, moved and removed, which makes 3 to 16 stations in strictly increasing order.
- A profile uses either centreline stations or stock stations (`stations` with `stock_length_mm`, `trim_start_mm` and `reverse`), never both.
- Stock profiles written before #181 keep their stock reference and open unchanged.
- The workshop cut list gives a centreline profile as `CUSTOM` stock at its developed length, with no trim.

**Join and transitions.** The core reports `join.mode`. It is `sweep` when every
station has the same section, and `loft` otherwise. `join.transitions`
describes each pair of consecutive stations, with its node-relative and stock
positions and its kind:

- `constant`: the same section.
- `taper`: the same preset, with sizes and wall interpolated linearly.
- `blend`: two different presets. Each station's outer and inner outlines become 128-point radial polygons at the same angles, and the outline varies linearly point by point between the two stations. On a straight that is a ruled surface.

A tube that changes preset anywhere resolves every plane as `blend`, so the
2D views, the drawings, the Studio 3D model and every CAD backend read the
same polygons.

**How the wall is measured.** The wall is a nominal thickness per station:

- Round, oval and rectangular: the inner outline is the outer one less the wall on each side. Width and height lose two walls; a corner radius loses one wall, never going below zero.
- Teardrop: the inner outline is the outer one scaled about the centre of the rear circle by (r − wall) / r. The wall is nominal at the rear and grows towards the tip.
- The thickness measured normal to the outline can be smaller than the nominal wall on ovals and on shape transitions. For blend planes the core reports `minimum_wall_sampled_mm`: the smallest vertex-to-edge distance between the outer and inner polygons. For the whole tube it reports `minimum_section_wall_sampled_mm`.

**Refusals.** Studio shows each reason next to the stations, in the user's
language:

- `Invalid tube section at station n: …`, for one of these causes:
  - a wall that leaves no bore, with the largest wall the section allows;
  - a chord no longer than the rear diameter plus 0.1 mm;
  - a corner radius too large for the side;
  - a size outside 0 to 200 mm.
- `The shape change between stations n and n+1 moves the outline … mm over … mm; place them at least … mm apart`. Between two different presets, no outline point may move further than the axial distance between the stations (a slope of 1).
- A teardrop whose bore no longer surrounds the tube axis cannot be blended into another shape.
- The node and order rule, and a material outside the list below.

**Material.** `material` is a simple property of the tube: `steel`,
`aluminium`, `titanium` or `carbon` (a generic composite). It gives an
indicative density (7.85, 2.70, 4.51 and 1.55 g/cm³) and an estimated mass,
`estimated_mass_g`, equal to volume times density. No laminate is computed.

**Volume.** The core integrates the section area along the developed
centreline with Simpson windows, adding the bend correction for an
off-centre centroid:

- Each window is integrated on the path segment that holds its midpoint.
- The Rust core and the Python reference agree to 1e-9.
- Before #181 the ends of a window next to a bend took the bend's curvature correction. A teardrop on a bend, whose centroid is off the axis, came out about 5e-5 too large in volume. Round, oval and rectangular sections were unaffected.

**CAD.** All backends build the resolved planes; none substitutes a round
tube:

- SolidCraft lofts closed line polygons. A two-section SolidCraft loft would pair the outlines by its own matching, so each shape change gets 8 to 48 exact interpolated planes, paired by index.
- OCP STEP and FreeCAD loft a straight shape change between its two end planes only, because the intermediate planes lie on that ruled surface. They loft a shape change on a bend smoothly through its sampled planes, within the 0.1 % volume tolerance (1.4e-5 on the test fixture).
- A section a backend cannot describe is refused explicitly.

Tests: `tests/test_tubing_domain.py`, `tests/test_advanced_tubing_acceptance.py`
and `tests/test_tubing_cad.py`. The CAD tests reopen the STEP files and cut
them at every defined station and midway along the straights, checking the
outer and inner distances along ±u and ±v (orientation, wall and cavity).
The Studio smoke is `scripts/studio_tube_sections_smoke.cjs`.

## Controlli continui sul profilo

`continuous_envelope` riguarda la geometria analitica dei tre tubi principali. Restituisce `separated` quando il percorso è piano, tutti i tratti guida avanzano lungo la corda e il raggio supera l’inviluppo esterno. In assenza di queste premesse restituisce `inconclusive` con il motivo. Il controllo conservativo già esistente sui campioni continua a proteggere il percorso verso il CAD.

Per ogni offset normale nel piano, la coordinata lungo la corda cresce strettamente con la stazione. I raccordi minori conservano la direzione di avanzamento e il fattore locale della curva resta positivo. A una coordinata fissata lungo la corda, gli offset ammissibili formano un intervallo, perché le proiezioni delle sezioni terminali dipendono linearmente dall’offset. La coordinata trasversale cresce strettamente su questo intervallo. Quindi due sezioni distinte del modello analitico non si intersecano. L’ingombro usato per il raggio comprende anche la rotazione. Per l’aero, il dorso circolare e la punta stanno nel disco di raggio pari a metà corda.

`minimum_section_wall_bound_mm` è un limite inferiore della distanza tra contorni in ciascun piano di sezione, lungo il grezzo tagliato e anche tra le stazioni. Su ogni intervallo tondo o ovale moltiplica il minimo della parete nominale per il minore dei rapporti tra asse piccolo e grande calcolati separatamente ai due estremi. I due assi sono lineari e positivi: il loro rapporto è monotono e, se si incrociano, il rapporto minore/maggiore vale 1 nel punto di incrocio; il minimo è quindi a un estremo. L’ellisse interna sta dentro l’ellisse esterna contratta in modo uniforme del rapporto parete su semiasse maggiore. Nei profili rettangolari il limite usa l’offset interno. Nell’aero usa il raggio del cerchio contenuto nel profilo esterno e la contrazione attorno al suo centro. Questo valore riguarda la sezione analitica. Il loft CAD campionato, le pareti normali alla superficie 3D, le giunzioni e la resistenza richiedono prove separate.

Per le sezioni tonde od ovali su un percorso piano, `minimum_wall_exact_mm`
nel singolo oggetto `section` riporta anche la distanza minima tra i due
contorni ellittici analitici. Il calcolo usa aritmetica in virgola mobile.
Per insiemi convessi concentrici, la minima distanza fra i contorni coincide
con il minimo, su tutte le direzioni unitarie, della differenza tra le loro
funzioni di supporto. Per semiassi esterni `a ≥ b` e riduzione `w`, tali funzioni
sono `sqrt(a² cos² θ + b² sin² θ)` e la stessa espressione con `a−w, b−w`.
Ponendo `t=cos² θ`, il punto stazionario è
`[2b(a+b)−w(a+3b)] / [2(a+b)(a+b−2w)]`, per `a>b>w>0`;
il caso circolare restituisce `w`. È
indipendente da rotazione del profilo e orientamento del piano; la curva può
quindi cambiare tangente. Per esempio 36 × 26 mm con `w=0,8` dà circa
**0,78895 mm**, non 0,8 mm.

`minimum_section_wall_exact_mm` riporta questo minimo per tutte le sezioni del
tratto tagliato soltanto se dimensioni e parete del profilo restano costanti e
il percorso è piano; altrimenti è `null`. Le quote puntuali delle singole
sezioni restano disponibili anche per un profilo variabile, quando il piano è
valido. Questi valori riguardano le sezioni analitiche, non la parete normale
alla superficie 3D, il loft CAD o un minimo del solido dopo auto-intersezione.

Per un tubo personalizzato diritto e perfettamente tondo,
`minimum_lateral_wall_mm` riporta la distanza minima 3D fra le pareti
laterali analitiche, esclusi gli anelli terminali. Considera tutto il
tratto tagliato anche con più stazioni di diametro o parete, rifilo e
inversione del grezzo. Le due superfici coassiali raggiungono la distanza
minima alla stessa posizione angolare. Nel piano meridiano diventano due
polilinee disgiunte, la cui minima distanza si trova proiettando i vertici
di ciascuna sui segmenti dell’altra. Il valore è disponibile in Studio e
in `frame.solve` tramite CLI, MCP e WASM. Il calcolo descrive la
geometria analitica prima delle lavorazioni.

Lo stesso campo restituisce il minimo esatto per tubi curvi a sezione
tonda o ovale costante e rotazione costante che superano il controllo
continuo planare, comprese le curve a S. Ogni raggio deve superare
l'ingombro radiale e il taglio deve rientrare nel grezzo. La costanza
viene verificata anche sugli intervalli originali del grezzo che
intersecano il taglio, così l'arrotondamento delle stazioni invertite
non nasconde variazioni.

Nel piano della curva, prolunghiamo la mezzeria con le semirette
tangenti agli estremi. Ogni curva a offset normale `v` avanza lungo
la corda e la sua coordinata longitudinale copre tutta la retta. A
coordinata longitudinale fissa, la coordinata trasversale cresce
strettamente con `v` nella fascia della sezione. La mappa normale
estesa è quindi iniettiva. Il punto della mezzeria estesa più vicino
a un punto della fascia esiste e il segmento che li unisce è normale
alla mezzeria liscia. Il suo offset ha modulo al più `|v|`; per
iniettività la stazione è quella originale. Anche il lato è coerente
con il segno di `v`: per raggiungere il lato opposto la normale dovrebbe
intersecare di nuovo la mezzeria. L'offset `v` è dunque la distanza firmata
dalla mezzeria estesa.

La distanza firmata da questo grafico è 1-Lipschitz. Sullo stesso
lato vale la proprietà della distanza ordinaria e, tra lati opposti,
il segmento attraversa il grafico. Combinando questa proprietà con la
coordinata laterale comune `u`, la distanza 3D tra due punti a stazioni
anche diverse è almeno `√((u₁−u₂)²+(v₁−v₂)²)`. Il minimo in sezione
raggiunge questo limite alla stessa stazione. Il prolungamento serve
solo alla dimostrazione e non aggiunge materiale. Studio mostra la
stessa voce del minimo 3D analitico. Con sezione variabile sulla curva
o controllo planare inconcludente, il minimo 3D resta indeterminato.
Il risultato riguarda le superfici laterali analitiche e lascia
distinta la validità CAD.

Per un tubo ovale diritto nel piano, a rotazione di sezione costante e
interamente ricavato dal grezzo, `frame.solve` espone anche
`minimum_lateral_wall_bound_mm` in CLI, MCP e WASM. Lo stesso campo si
applica ai profili tondi o ovali variabili su curve che superano il
controllo continuo planare, ai tondi diritti con assi quasi uguali ma
distinti e ai profili rettangolari e aero diritti o curvi certificati.
È un limite inferiore continuo della distanza 3D fra le superfici laterali analitiche prima delle lavorazioni,
esclusi gli anelli terminali. Il campo è `null` fuori da questi ambiti o
se non si ottiene un limite positivo e finito. In Studio il limite compare
nel dettaglio **Sezione del tubo** accanto alle misure in sezione,
arrotondato per difetto al millesimo di millimetro.

Sia `b` il limite inferiore in sezione e `L` un limite alla velocità
di variazione del contorno interno. Per le ellissi si usa la maggiore
pendenza assoluta dei semiassi interni. Per il rettangolo si usa la
somma di Minkowski di un rettangolo centrale e un disco, sommando il
limite della variazione dei semiassi centrali e quello del raggio.
Per l'aero si usa l'inviluppo convesso del disco interno e della punta.
La velocità è limitata dal maggiore fra la variazione del disco e
quella della punta interna, quest'ultima ricavata derivando la sua
posizione `c + d·(1 − w/r)` su ogni intervallo del grezzo. Per insiemi
convessi, un limite alla distanza di Hausdorff dei solidi limita anche
quella dei contorni. Un punto esterno al secondo solido ha il punto
più vicino sul contorno. Un punto al suo interno può raggiungere il
contorno seguendo la normale di appoggio del primo solido entro lo
scarto fra le funzioni di supporto.

Esiste quindi un punto interno corrispondente distante nel piano al
più `L·d` fra due stazioni a distanza `d`. Su un tubo diritto, per
qualsiasi punto esterno e interno a quelle stazioni, la distanza nel piano
è quindi almeno `max(0, b − L·d)`. Combinando le componenti ortogonali e
minimizzando rispetto a `d ≥ 0`, si ottiene `b / √(1 + L²)`. Per
un'ellisse costante il limite coincide con il minimo esatto in sezione,
raggiunto alla stessa stazione. Il risultato analitico non valuta la
validità del loft o del file STEP.

Per il tubo curvo variabile, la dimostrazione della distanza firmata
fornisce `|Δv| ≤ D` per una coppia di punti a distanza 3D `D`.
Sia `λ` il minimo prodotto scalare tra tangente e corda unitaria,
moltiplicato per `1 − ingombro radiale massimo / raggio minimo`.
A offset `v` fisso la coordinata lungo la corda avanza almeno di
`λ·|Δs|`, mentre cambiare solo l'offset sposta tale coordinata al più
di `|Δv|`. Quindi `λ·|Δs| ≤ 2D`. Riportando il punto interno alla
sezione esterna tramite la corrispondenza dei contorni, il suo scarto
nelle coordinate di sezione è al più `L·|Δs|`. Da `b ≤ D + L·|Δs|` segue
il limite continuo `b / (1 + 2L/λ)`.

Per i rettangolari, gli aero e i profili curvi, `b` e `L` si basano
sugli intervalli originali interi che toccano il taglio, con un margine
numerico sui confronti agli estremi. Un intervallo
parzialmente tagliato può quindi dare un limite più prudente. Il calcolo
riduce il progresso stimato, aumenta la pendenza e arrotonda per difetto
il risultato a fini di visualizzazione. Il minimo esatto rimane
distinto, così come la verifica della topologia CAD.

Se il rifilo o l'inversione di un tubo tondo od ovale diritto fanno
coincidere stazioni distinte o deformano un intervallo materiale oltre
la tolleranza numerica, il risultato non espone un minimo esatto.
Usa invece i limiti in sezione e 3D ricavati dagli intervalli originali
del grezzo, anche se una stazione sottile è invisibile nel disegno.
Studio mantiene la stessa voce del limite 3D. Un valore positivo sotto
il millesimo compare come `0 mm` per arrotondamento conservativo.

### Perimetro delle verifiche geometriche

| Famiglia | Percorso diritto | Curve planari certificate |
| --- | --- | --- |
| Tondo perfettamente circolare, anche conico | Minimo laterale esatto, anche variabile | Minimo esatto a sezione costante, limite continuo se variabile |
| Ovale e tondo con assi distinti nella tolleranza del modello | Limite laterale continuo, coincidente col minimo esatto per l'ellisse costante | Minimo esatto a sezione costante, limite continuo se variabile |
| Rettangolare a spigoli vivi o arrotondati | Limite laterale continuo | Limite laterale continuo |
| Aero omotetico | Limite laterale continuo | Limite laterale continuo |

Il raggio locale e la separazione continua delle sezioni riguardano
tutte le famiglie nella fascia planare monotona ammessa. Un percorso
inconcludente resta esplicito nel rapporto. I controlli CAD hanno un
perimetro diverso. FreeCAD diretto copre provini tondi e ovali diritti
e provini curvi a sezione costante. I loft e gli STEP generici conservano
prove puntuali e limiti di validità distinti, inclusi i fallimenti BOP
documentati. Non si deduce validità CAD dal limite analitico.

Nella prova sul tubo tondo rastremato con parete variabile, FreeCAD misura
0,699860042 mm fra le superfici coniche dello STEP. I punti più vicini
sono a stazioni diverse, separate da 0,013994 mm, e la misura coincide
con il calcolo analitico a meno di 0,000001 mm. Il solido importato è
chiuso e supera il controllo di validità base. Il controllo esteso BOP
segnala curve sulla superficie non valide su spigoli e facce. La misura
è un riscontro della distanza e non certifica la topologia STEP.
Le prove confrontano il risultato con una minimizzazione numerica indipendente,
inclusi ellisse ruotata, tubo curvo e scambio degli assi. Per una fixture
ovale curva esportata in STEP, una misura indipendente FreeCAD dei due
contorni BRep a metà di ciascuna piega concorda col valore nominale entro
0,000002 mm. Lo stesso STEP supera il controllo esteso BRep/BOP di FreeCAD e
restituisce una distanza tridimensionale tra le pareti laterali di
0,788949961 mm. Una seconda fixture con profilo e parete variabili
supera lo stesso controllo e restituisce 0,739500763 mm tra le pareti.
Sono misure numeriche dei due STEP. Il campo analitico resta distinto.
[Procedura](../harnesses/curved-section-freecad.md#distanza-minima-fra-i-contorni-di-una-sezione-ovale-curva)

In Studio il risultato è visibile sotto **Profili e curve** e il limite di parete in **Sezione del tubo**. I risultati sono disponibili anche in `frame.solve` e `assembly.solve`.

## Manicotto del piantone

In Studio apri **Tubi e costruzione → Piantone → Manicotti del piantone** e scegli superiore o inferiore. Imposta lunghezza e parete. In **Posizione e gioco** puoi spostare il manicotto lungo l’asse del tratto diritto e impostare un gioco radiale. Per il superiore la distanza parte dalla sommità del piantone. Per l’inferiore parte dal centro del movimento centrale. Il disegno laterale mostra gli ingombri e il riepilogo riporta diametri e margine rispetto al disco esterno della gomma in proiezione laterale. Il valore usa la ruota montata quando presente.

Ogni manicotto deve rientrare nel proprio tratto diritto di un piantone tondo. Su un tubo diritto le estensioni dei due manicotti possono toccarsi senza sovrapporsi. Il foro segue i diametri risolti del piantone, inclusi il verso e il taglio del grezzo rastremato. I limiti sono 5–300 mm di lunghezza, 0,2–10 mm di parete radiale, 0–300 mm dal riferimento e 0–5 mm di gioco. Il CAD esporta corpi cavi separati con estremità piane e verifica volume e ingombro. Restano da verificare le interferenze tra corpi e con le giunzioni, le sagomature delle estremità, le asole, le saldature e la resistenza.

In MCP passa a `project_geometry` il progetto con `changes.seat_sleeve` per il superiore o `changes.seat_sleeve_lower` per l’inferiore. In CLI usa `bikecraft geometry progetto.json --changes '{"seat_sleeve_lower":{"length_mm":50,"wall_mm":1.2,"setback_mm":15,"radial_gap_mm":0.2}}'`. Distanza dal riferimento e gioco radiale hanno valore iniziale zero. Imposta il singolo manicotto a `null` per rimuoverlo. Le proprietà risolte sono disponibili in `frame.solve` e `assembly.solve`. [Test dei riferimenti e del foro rastremato](../../tests/test_seat_sleeve.py)

## Seat slot and clamp (#243)

`geometry.seat_slot` declares the slot at the seat tube's open top end: `length_mm` (10–150) down from the top, `width_mm` (0.5–8), `angle_deg` around the tube in the feature placement convention (0 is the top generator, about the front of the seat tube; 180, the default, the rear), `relief_diameter_mm` (0 for none, else from the width to 12 mm) centred at the slot's bottom, and `clamp`: `collar` (a separate collar, drawn as a 14 mm study envelope) or `binder_bosses` (two brazed ears either side of the slot, 9 mm diameter and 8 mm long, nominal). The slot needs a standard round seat tube whose straight top segment is longer than the cut.

`frame.solve` reports `seat_slot` with the slot and relief rows (`seat_slot`, `seat_slot_relief`, in the drilling-row shape with their outline on the wall in `points_mm`), the clamp's primitives and `warnings`. A slot warns `slot_reaches_joint` for every member (top tube, seatstays, extra tubes that meet the seat axis) whose exposed seat-tube length above it, the same measure as the seat-clamp clearance, is shorter than the cut's reach (slot plus half the relief); the check is axial and conservative, whatever side the slot is on. With an upper sleeve that starts above the reach it warns `slot_through_sleeve`: the sleeve must be slotted too.

The same ids are in the workshop's drilling list, the seat-tube [drill wrap](miter-templates.md#feature-holes-and-drill-wraps-230) (datum at the open top end), the drawing's hole table and side view, the 3D view's outlines and the [CAD plan](step-ocp.md). Tubi › Sleeves edits the slot and shows its warnings. [Tests](../../crates/bikecraft-core/src/feature_tests.rs) · [CAD and drawing](../../crates/bikecraft-host/tests/cad_plan.rs)

## Gussets (#244)

`geometry.gussets` is a list of gussets, each with a unique `id`, a `joint` (`top_head`: under the top tube against the head tube; `down_head`: over the down tube against the head tube; `down_bb`: over the down tube against the seat tube at the BB), a `form`, `length_mm` and `height_mm` (10–250), `thickness_mm` (0.5–6) and an `outline`. A `plate` (the default) lies in the frame's centre plane, half its thickness on each side, from the corner where the member's and host's outer surfaces meet: `length_mm` along the member, `height_mm` along the host, closed by a straight edge (`triangle`) or a quadratic edge pulled toward the corner (`concave`). A `wrap` is a sheet on the member's outer wall from the same corner station, `length_mm` along it and `height_mm` around it, developed at mid-thickness and centred on the generator facing the corner.

`frame.solve` reports `gussets.items` (`corner_mm`, the member and host, `flat_mm`, the flat outline, and `flat_area_mm2`) and one `extruded_outline` primitive per gusset, `gusset_<id>`. The bodies are drawn in the side and top views under `data-gusset`, become [CAD and STEP solids](step-ocp.md), and each exports a [flat 1:1 pattern](miter-templates.md#gusset-flat-patterns-244). Tubi › Sleeves edits one gusset per joint. Gussets are not fused to the tubes: the plan keeps them as separate bodies, and a gusset does not change the miters, the mass or the stiffness study. [Tests](../../crates/bikecraft-core/src/feature_tests.rs) · [CAD and drawing](../../crates/bikecraft-host/tests/cad_plan.rs)

## Testimoni indipendenti e prove ancora aperte

| Caso | Risultato indipendente |
| --- | --- |
| Ovale cavo diritto | Sezione esterna con semiassi 25 e 15 mm, interna 23 e 13 mm, lunghezza 100 mm: volume `π × (25×15 − 23×13) × 100 = 23876.104 mm³`. Le due ellissi definiscono un anello, non un offset normale costante. |
| Ovale cavo rastremato | Su 100 mm, semiassi esterni 25×15 → 20×10 e interni 23×13 → 18×8, interpolati linearmente: integrare indipendentemente `π(a(s)b(s)−ai(s)bi(s))`, ottenendo 20734.512 mm³. Misurare anche le sezioni iniziale, intermedia e finale. |
| Arco e stazione materiale | Segmento 100 mm lungo +X, arco planare di raggio 50 mm e 90°, poi segmento 80 mm: lunghezza `180 + 25π` mm e fine `[150,130]` nel piano. Alla stazione 120 mm il punto è `[100+50 sin(0.4), 50(1−cos(0.4))]` mm. Verificare tangenti e stazioni prima, dentro e dopo l'arco. |
| Grezzo e verso | Usare un profilo di spessore **asimmetrico** con stazioni note, tagliarlo attraversando una transizione e confrontare in entrambe le direzioni gli estremi interpolati, tutte le stazioni interne e gli scarti. Verificare che la somma taglio + scarti dia il grezzo. |
| Due pieghe | Usare due raccordi con raggi e deflessioni noti; confrontare punti, tangenti e somma delle lunghezze con un calcolo indipendente. Provare raggi impossibili, curve che si sovrappongono e due tratti lontani che si intersecano. |
| Regressione | Aprire un documento senza override, risalvarlo e confrontare geometria e provenienza; non assegnare automaticamente una marca a un telaio. |

Le sezioni arrotondate usano quattro linee e quattro archi esatti per ogni contorno. Il profilo aero generico usa un arco circolare posteriore e due lati tangenti; la sezione interna è l'offset omotetico dichiarato dal modello. I campioni in anteprima approssimano questi profili analitici. Il modello è geometria di studio, non un profilo di un produttore o una qualifica strutturale.

Il loft conserva i cambi di pendenza dello spessore con intervalli uniti e seleziona esplicitamente la regione anulare. I profili vengono costruiti in coordinate locali e collocati con un unico movimento rigido; le revisioni a topologia invariata conservano e verificano gli identificativi delle feature, incluso il movimento. Le verifiche confrontano volumi e ingombri, richiedono corpo chiuso con una sola shell e riaprono i file nativi e STEP. Una sola shell è una condizione necessaria, non una prova completa della forma interna. Per esempio, un ovale cavo rastremato ha prodotto 20734,342 mm³ nativi e 20734,340 mm³ in STEP, contro 20734,512 mm³ analitici. Un rettangolo arrotondato diritto con spessore variabile ha prodotto 99303,949 mm³ contro 99309,702 mm³ analitici; un profilo aero rastremato ha prodotto 19339,904 mm³ contro 19344,772 mm³ integrati indipendentemente. Questi casi isolati non certificano tutte le curve o la fabbricabilità. Le verifiche automatiche sono in [test indipendenti](../../tests/test_advanced_tubing_acceptance.py) e [test CAD](../../tests/test_tubing_cad.py).

L’esempio [advanced-tubing.json](../../examples/advanced-tubing.json) è riapribile nello Studio. La prova reale browser–HTTP–CAD ha generato e revisionato nove solidi, preservando le nove feature produttrici e i file della sorgente byte per byte; orientamento dell’orizzontale 30°→45° e dell’obliquo 0°→10°. I tre tubi custom hanno superato il controllo di volume entro lo 0,1%, insieme alle riaperture native e STEP.

Per i tubi tondi rettilinei con diametro esterno rastremato linearmente e
senza sgolature o aperture cavo, il fascicolo CAD verifica anche entrambe le
sezioni terminali prima del salvataggio e dopo la riapertura nativa e STEP.
Riconosce la faccia piana e controlla che i bordi interni ed esterni siano
cerchi completi sul centro e asse attesi; misura ogni arco e confronta i raggi
con le stazioni tagliate entro 0,001 mm. Il rapporto registra gli spessori
radiali terminali. Non dimostra la parete fra le estremità, la geometria
normale alla superficie, né la validità di tubi curvi o loft ovali. L'area
faccia restituita dal backend è registrata separatamente e non usata come
prova: in una fixture era 110,306 mm² contro 115,597 mm² calcolati dai raggi.

### Sezione interna CAD su copia

Dopo una generazione verificata, `bikecraft tube-interior-check CARTELLA --tube
top_tube --fraction 0.25` (o MCP `tube_interior_check`) controlla una singola
sezione perpendicolare interna, al 5–95% della lunghezza sviluppata del tubo.
Sono ammessi solo tubi tondi personalizzati rettilinei a rastremazione esterna
lineare, senza tagli o asole; scegliere `top_tube`, `down_tube` o `seat_tube`.
Il fascicolo sorgente, il suo manifesto e i corpi riaperti devono superare i
controlli d'integrità e provenire dallo stesso backend CAD. Le impronte non sono
una firma che attesti chi ha prodotto il fascicolo.

La verifica copia nativo e STEP in una cartella temporanea, apre ogni copia in
un processo CAD isolato e divide il corpo sul piano scelto; non modifica né salva
il fascicolo originale. Entrambe le metà devono essere chiuse e avere una shell.
Su ciascuna, i due bordi circolari della sezione sono controllati su centro,
asse, raggio e copertura completa, con tolleranza 0,001 mm per raggio; lo
spessore radiale nominale riportato è quindi verificato entro 0,002 mm. I due
lati sono controllati con normali opposte. Eventuali errori o avvisi del taglio
rendono la prova non valida. L'area restituita dal backend è riportata solo come
dato diagnostico e non usata come prova, data la discrepanza già osservata.

È una prova alla sola stazione scelta e dopo un taglio temporaneo del kernel:
non certifica la parete minima fra le stazioni, i raccordi curvi o ovali, la
parete normale alla superficie, l'assenza generale di auto-intersezioni o la
resistenza. Se il taglio non è verificabile il controllo fallisce, senza
sostituire un risultato stimato.

Per campionare più sezioni dello stesso tubo, usare `bikecraft tube-interior-check
CARTELLA --tube top_tube --fractions 0.25 0.75` oppure il tool MCP
`tube_interior_check_stations`. Sono ammesse da una a otto frazioni distinte;
preflight e integrità del fascicolo sono obbligatori. Ogni sezione riusa la
prova singola in una sessione isolata: `verified` contiene le misure locali,
`unverified` indica che quella sezione non ha prodotto una misura affidabile.
Non viene calcolato né certificato un minimo globale tra i campioni.
