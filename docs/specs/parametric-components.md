# Libreria di componenti parametrici

Specifiche di implementazione per BikeCraft, 6 novembre 2026. Per il contratto implementato, le famiglie disponibili e i limiti attuali vedere [Libreria riutilizzabile e catalogo componenti](component-library.md); il resto di questa pagina conserva obiettivi e proposte non ancora interamente consegnati. Il primo rilascio collega ruote, forcella e cockpit al telaio Albarda Custom M. Ciascun componente generico si può creare inserendo le quote o scegliendo un preset, quindi montare nell'assieme, ispezionare nelle viste 2D ed esportare come solido. I dati di un produttore possono alimentare gli stessi generatori quando le quote richieste sono disponibili.

## Base di partenza

`FrameSpec` descrive il telaio e contiene già ipotesi dimensionali su gomme, forcella e stack inferiore. `geometry.solve()` ne ricava i punti principali e l'assetto a terra. `draw_frame()` visualizza ruote e forcella in modo schematico. `frame_interfaces()` espone riferimenti orientati e `component_place()` calcola una trasformazione rigida. `build_frame()` genera il telaio in una sessione SolidCraft isolata. La libreria estende questo percorso aggiungendo componenti risolvibili e posizionati. [Interfacce](../INTERFACES.md) · [MCP](../MCP.md) · [Preset Albarda](../../examples/albarda-custom-m.json)

## Dati da salvare

| Entità proposta | Contenuto minimo | Identità e comportamento |
|---|---|---|
| Definizione di famiglia | `family`, `generator_version`, schema tipizzato delle quote, interfacce, regole geometriche e datum | Versione indipendente dallo schema del progetto. Millimetri e gradi. Enumerazioni per varianti che cambiano il profilo o il montaggio. |
| Preset | ID, revisione, famiglia, versione del generatore, parametri e provenienza per quota | Il preset generico usa valori dichiarati o assunti. Un preset legato a uno SKU può usare valori pubblicati o misurati con riferimento. |
| Istanza | ID stabile, famiglia, versione del generatore, copia dei parametri risolti e delle relative evidenze, riferimento opzionale a preset e revisione | Una nuova revisione del preset si applica con un'azione esplicita. L'utente può modificare i singoli parametri. |
| Assieme | `AssemblySpec` versionato con documento telaio `SpecDocument` v1, istanze, associazioni tra datum e configurazione di posa | Il formato attuale del telaio resta leggibile dai comandi esistenti. Il nuovo caricatore può aprirlo come assieme con zero istanze. |
| Componente risolto | Solidi locali, datum, interfacce, eventuali inviluppi e limiti di rappresentazione | Ricalcolato da parametri validi. Le viste e l'export usano la stessa definizione geometrica e la stessa posa. |

Riutilizzare le convenzioni e i tipi di [INTERFACES.md](../INTERFACES.md) e la tassonomia di provenienza di [SPECIFICATIONS.md](../SPECIFICATIONS.md). La libreria generica può partire da un registro interno di generatori e preset JSON versionati. Un'associazione a una scheda del catalogo estende l'evidenza di un'istanza. L'ID catalogo e l'ID istanza svolgono ruoli distinti.

L'utente modifica quote configurabili. Il generatore ricava raggi, sezioni, piani e centri. I campi facoltativi sconosciuti sono `null` e i generatori espongono quali operazioni dipendono da quei dati. Un valore assunto compare nell'ispettore, negli export dei parametri e nel rapporto di verifica. Un modello generico basato su poche quote del produttore resta una rappresentazione semplificata, con le quote verificate individuabili per campo.

## Geometria, viste e SolidCraft

La prima rappresentazione geometrica neutra può limitarsi a solidi di rivoluzione e di estrusione, con profilo chiuso e posa locale. La forcella e il manubrio richiedono poi uno sweep lungo un asse continuo. Le ricette sono costruite internamente da funzioni tipizzate di famiglia. Gli ID dei solidi dipendono dall'ID dell'istanza e dal ruolo del corpo, per esempio `wheel.front/tire`.

Il generatore restituisce tre risultati distinti:

- **Geometria del componente.** Corpi 3D chiusi con grado di rappresentazione dichiarato. Per esempio una gomma assialsimmetrica ha un profilo continuo e quote verificabili. Raggi, tasselli e deformazioni possono essere aggiunti in incrementi separati.
- **Datum e interfacce.** I datum identificano il riferimento di posa e orientamento. Le interfacce contengono il tipo di accoppiamento, il lato, le superfici o gli assi interessati, le quote nominali con provenienza e le eventuali tolleranze documentate. Due datum allineati possono avere interfacce discordanti.
- **Inviluppi.** Zone nominali, limiti misurati o volumi spazzati da un moto esplicito. Ogni inviluppo indica scopo, ipotesi e range. Un inviluppo nominale descrive uno scenario di studio. Una distanza calcolata su uno scenario resta riferita a quello scenario.

Studio proietta i solidi e i datum montati in pianta, di lato, di fronte o su un piano di sezione. Può usare sagome analitiche per le rivoluzioni e una tessellazione controllata per sweep e sezioni. Il riferimento per scala, quota, selezione e clearance rimane il modello. Lo stile del layer distingue solidi, assi e inviluppi. Le quote che accompagnano la vista si calcolano dalle coordinate risolte. Il preview può aggiornarsi senza una sessione SolidCraft e l'export CAD può essere richiesto a parte.

Per il primo assieme, estendere l'isolamento e le verifiche già presenti nel runner SolidCraft. Generare i solidi nel sistema di telaio con una trasformazione applicata una sola volta, compilando le primitive direttamente in quella posa se il backend non dispone ancora di occurrence. Conservare il mapping dei corpi per istanza, il file nativo, lo STEP, la specifica risolta, le versioni dei generatori, il rapporto di chiusura dei solidi e i limiti noti. Il formato di partenza modificabile in BikeCraft è il documento parametrico. Lo STEP conserva la geometria risolta e la rigenerazione riparte dal documento.

## Posa e verifica

Il telaio usa BB come origine, X avanti, Y a sinistra del ciclista e Z in alto. Si riutilizzano `Datum`, `RigidTransform` e `component_place()`. L'assieme iniziale è un albero con radice telaio e un datum primario di montaggio per istanza. Le interfacce secondarie si verificano dopo la posa. Si rifiutano riferimenti inesistenti, cicli, assi degeneri, riflessioni e doppie trasformazioni. Ruote, dischi e pedivelle condividono la convenzione Z locale lungo l'asse e X locale verso un riferimento di fase. Lato trasmissione corrisponde a Y negativo nel telaio. Nei rapporti, dichiarare sempre origine e segno delle distanze assiali.

Le verifiche producono esiti per regola, con percorso delle quote e fonti:

| Tipo | Stati e condizioni |
|---|---|
| Validità geometrica | `valid` o `invalid`. Numeri finiti, quote positive dove richiesto, conteggi interi, profili chiusi, raggi non degeneri, sezioni e spessori fisicamente costruibili dal generatore. |
| Accoppiamento | `match`, `mismatch`, `unknown`, `not_evaluated`. Una regola confronta soltanto i dati dichiarati e disponibili, per esempio BSD o diametri di clamp. Mancano tolleranze o varianti specifiche quando le fonti documentano solo valori nominali. Una corrispondenza è sempre relativa a quella regola. |
| Interferenza | `clear_in_model`, `interference`, `unknown`, `not_evaluated`. Specificare coppia, posa o moto campionato, geometria usata, distanza con unità e limite di rappresentazione. Distinguere contatti previsti dalle interferenze usando interfacce o regioni ammesse. |
| Verifica export | `passed`, `failed`. Controlli di timeline, identità e numero di corpi, corpi chiusi, unità, quote campione e presenza dei file. Un esito positivo riguarda l'artefatto generato. |

Usare verifiche analitiche per regole di montaggio semplici e per dimensioni dei solidi. Gli inviluppi accelerano la selezione delle coppie da verificare. La distanza di precisione, quando disponibile, opera sulle superfici. Una forma approssimata o la mancanza di un profilo misurato deve rimanere visibile nel risultato.

### Dipendenze fra quote telaio e parti

Nella prima PR gli assi e la posa del telaio provengono da `geometry.solve()`. L'aggiunta di due ruote a un telaio v1 può inizializzare BSD e altezza da `FrameSpec`. Da quel momento le ruote montate governano quei valori: il risolutore li legge dalle istanze e li applica alla geometria effettiva del telaio prima del solve. I campi telaio originari non diventano un secondo insieme di quote editabili nell'assieme. I preset forniscono quote mancanti, per esempio larghezza anteriore, canale e flange, con evidenza `assumed` o `declared`. Per la forcella e l'headset adottare lo stesso principio per asse-corona, offset e stack, passando per un unico passaggio di normalizzazione.

A valle della posa in coordinate telaio, si calcola l'assetto a terra dalle due circonferenze esterne risolte. Si applica l'assetto all'intero assieme e si registra il sistema di coordinate della vista o dell'export. Per la prima PR usare la posa telaio come default CAD, conservando la possibilità di una vista a terra. Le viste tecniche con BB come origine e le quote a terra devono essere identificabili.

### Sviluppo assiale fino alla sommità dell’attacco

Con forcella e cockpit montati, `bikecraft front-stack-check progetto.json`
e MCP `front_stack_check` riportano la distanza assiale nominale
dalla sede della pista inferiore alla sommità del morsetto
dell’attacco. Il rapporto usa i datum e i solidi risolti. Tiene
separati i valori del modello dalle misure reali.

```sh
bikecraft front-stack-check progetto.json \
  --measurements '{"lower_headset_stack_mm":11,"upper_headset_stack_mm":8,"available_steerer_mm":239}'
```

Misura lungo l’asse sterzo. Lo stack inferiore va dalla sede
della pista alla faccia inferiore del tubo sterzo, quello
superiore dalla faccia superiore del tubo alla sommità del
coperchio montato. La lunghezza disponibile va dalla stessa sede
inferiore alla punta del cannotto reale. Le misure di esempio
sono sintetiche. Se manca una misura, `measurements_requested`
la identifica e l’esito resta `unknown`. I valori del modello
possono essere ipotesi, anche se numerici. Lo studio confronta
la lunghezza disponibile con gli stack misurati e le lunghezze
del tubo sterzo, dei distanziali sotto l’attacco e del morsetto
prese dal progetto. Non modifica il progetto.

La prova geometrica usa un assieme gravel generico con i
valori 410 mm asse-corona e 53 mm di offset pubblicati per
SEIDO MGV 410. Il modello interpreta 410 mm come distanza
rettilinea. Aggiunge attacco generico da 40 mm a +6° e
30 mm di distanziali sotto l’attacco. L’anteprima risolve
242 mm fino alla sommità del morsetto con gli stack nominali
12 e 10 mm. La prova CAD riapre il nativo e lo STEP. Dalla faccia
superiore del tubo sterzo, i volumi e i baricentri misurati
collocano il coperchio nominale tra 0 e 10 mm, i distanziali
tra 10 e 40 mm e il morsetto del cannotto tra 40 e 80 mm.
La misura CAD dell’estensione conferma 40 mm a +6°. Gli stack
di un Cane Creek ZS specifico rimangono misure richieste.
La lunghezza cannotto pubblicata da SEIDO non entra nel
calcolo senza un datum di misura dichiarato. Il rapporto
non fornisce una quota di taglio né verifica serraggio, precarico,
profilo rastremato, compatibilità o confronto fotografico.
[Scheda SEIDO](https://www.seido-components.com/products/mgv-fork) ·
[Prova](../../tests/test_front_stack.py)

### Qualità geometrica di Comp Beacon 46 e RL726

Il catalogo BikeCraft classifica il Ritchey Comp Beacon 46 cm come
`published_dimensions_only` con qualità geometrica `metadata` e fonte per
ogni quota. Ritchey pubblica larghezza 460 mm, drop
80 mm, reach 65 mm, flare 36°, flare out 6°, backsweep 4,5° e diametro
31,8 mm per attacco e zona accessori. Il disegno riporta anche 586 mm
alla larghezza delle estremità dei drop. Queste quote identificano la
variante e alcune dimensioni di riferimento. Non definiscono il profilo
3D completo né il diametro locale della sezione scelta per una leva
cross-top. [Scheda Ritchey](https://ritcheylogic.com/bike/handlebars/comp-beacon-handlebar) ·
[Disegno Ritchey](https://cdn.sanity.io/files/pbcwwn3b/production/c219fe70604c31e208185c7196d140ff65f5f519.pdf)

Tektro pubblica per la RL726 il diametro esterno nominale del manubrio
al morsetto, 26,0 mm. Il manuale della famiglia mostra la leva top-mount
con morsetto incernierato e passaggio del cavo. La geometria della
RL726 è registrata nel catalogo come `brake_lever` con qualità
`metadata` e la sola quota d’interfaccia. Il record è ricercabile da
CLI e MCP e non crea una leva nell’assieme. Ingombro, posizione del
perno, profilo e corsa richiedono altre misure. L’accoppiamento con il
Beacon richiede una misura alla stazione effettiva della leva.
[Catalogo Tektro CY2026, p. 50](https://www.tektro.com/upload/Product/CY2026%20-%20Tektro.pdf#page=50) ·
[Manuale Tektro](https://www.tektro.com/upload/Product/RL720%20%E8%AA%AA%E6%98%8E%E6%9B%B8%28%E8%8B%B1%E6%97%A5%E6%96%87%29p1%262_251230.pdf)

### Coordinate pilotanti del manubrio

Con forcella e cockpit montati, **Geometria telaio → Posizione → Modalità e quote calcolate → Manubrio dal BB** usa il centro del morsetto manubrio come riferimento. X è verso l’anteriore, Z verso l’alto nel riferimento telaio, con origine al centro del BB. Le due quote restano fisse al variare dell’angolo sterzo, dell’altezza della serie sterzo superiore, degli spessori e della posa dell’attacco. Il core sottrae l’offset del morsetto dalle coordinate impostate e ricava reach e stack.

Entrare o uscire dalla modalità conserva la posa corrente. Il JSON salva il modo e le quote risolte, dalle quali viene ricavato il target corrente con i componenti montati. I blocchi di reach, stack e telaio si applicano all’intera transazione. La misura è nelle coordinate del telaio e il suo riferimento resta identico con manubrio flat o drop.

In MCP, passare l’assieme completo a `project_geometry` con `mode: "handlebar_xy"` e `values: {"handlebar_x": 465.25, "handlebar_z": 638.75}` in millimetri. In seguito, omettere la coppia per mantenerla. `front_end_changes` permette di variare l’attacco nella stessa transazione. In CLI, `geometry --mode handlebar_xy --values …` imposta le quote e `front-end --changes …` aggiorna il componente. La preview espone entrambe le quote anche negli altri modi, quando è presente il cockpit. Per imporre simultaneamente un’altezza del BB da terra in MCP, inviare anche `values.bb_height`; le regole già documentate per i modi posteriori e BB continuano ad applicarsi.

Le quote dirette sella–manubrio e BB–manubrio sono trattate separatamente qui sotto. La guida pubblica descrive il mantenimento delle coordinate del manubrio quando cambiano attacco o angolo sterzo. Il riferimento esatto e l’equivalenza numerica in BikeCAD Pro restano da confrontare. [Guida BikeCAD](https://www.bikecad.ca/toptube_frontcenter) · [Prove del core](../../tests/test_handlebar_controls.py).

### Distanze pilotanti sella–manubrio e BB–manubrio

Con sella e cockpit montati, scegliere **Distanze sella e BB** in **Geometria telaio → Posizione → Modalità e quote calcolate**. Si impostano due distanze dirette nel piano laterale al centro del morsetto manubrio, una dal centro BB e l’altra dal riferimento configurato della sella a reggisella completamente esteso. La compressione del telescopico modifica la posa disegnata della sella, mantenendo il punto di misura per le quote pilotanti.

L’intersezione dei due cerchi determina il punto del manubrio. Fra le soluzioni speculari il core mantiene il lato occupato prima della modifica rispetto alla retta BB–sella. Coppie irrealizzabili, tangenze e configurazioni prive di un lato stabile vengono rifiutate. Reach e stack sono derivati e i blocchi governano l’intera transazione. Il modo si salva insieme alla geometria risolta. Riaprendo si ricavano da questa le due distanze e il lato corrente.

In MCP, usare `project_geometry` con `mode: "handlebar_distances"` e i campi `values.bb_to_handlebar` e `values.saddle_to_handlebar` in mm. Passare il documento aggiornato e omettere la coppia negli edit successivi per conservare i valori. In CLI usare `geometry --mode handlebar_distances --values …` e poi `front-end` o `seating`. Le normali regole delle quote BB e carro continuano ad applicarsi. La preview include le distanze quando sono montati entrambi i componenti.

Il modo è descritto a partire da BikeCAD Pro 16. La scelta della soluzione speculare e il riferimento a piena estensione sono convenzioni BikeCraft da confrontare con Pro. La posizione delle mani ha il proprio modo, descritto nella sezione seguente. [Guida BikeCAD](https://www.bikecad.ca/front_end_6_ways) · [Riferimento sella](https://www.bikecad.ca/rider_compartment).

### Distanza e angolo BB–mani

Con il cockpit montato, scegliere **Posizione mani dal BB** in **Geometria telaio → Posizione → Modalità e quote calcolate**. Distanza e angolo determinano il punto di presa nella vista laterale. L’origine è al centro del BB. L’angolo è misurato dall’asse X rivolto verso l’anteriore, positivo verso l’alto. La distanza deve essere positiva e l’angolo è espresso in gradi in `(-180, 180]`. Reach e stack si adattano per mantenere la posizione, nel rispetto dei blocchi.

Il manubrio piatto usa le estremità del modello generico come riferimento per le manopole. Per il drop si può scegliere **Presa alta**, **Sulle leve** o **Presa bassa**, rispettivamente spalla, inizio della curva superiore e inizio della presa bassa del profilo generico. Le correzioni X e Z, da −150 a +150 mm, si sommano a quel riferimento. I due punti sono speculari in Y e la distanza usa solo X e Z. Le correzioni seguono gli assi dei profili generici, allineati al telaio. Il riferimento sulle leve è un punto di studio sul manubrio.

Via MCP, passare l’assieme a `project_geometry` con `mode: "hand_polar"` e `values.bb_to_hands` e `values.bb_to_hands_angle`. La preview espone la coppia e i datumi `front_end.datums.hand_left` e `hand_right`. Omettere la coppia negli edit successivi per mantenere la posizione. `front_end_changes` accetta `drop_hand_position` (`tops`, `hoods`, `drops`) e `hand_offset_x_mm` / `hand_offset_z_mm`. In CLI usare `geometry --mode hand_polar --values …` e `front-end --changes …`. Il modo, il cockpit e la geometria risolta si salvano nel JSON. Il valore predefinito sul drop è `hoods` e le correzioni predefinite sono zero, anche nei file precedenti.

BikeCAD Pro 16 documenta un modo polare con prese selezionabili e correzioni relative all’angolo del manubrio. I riferimenti di contatto generici, gli assi di correzione e le misure BikeCraft restano da confrontare direttamente con Pro. [Modo BB–mani](https://www.bikecad.ca/front_end_6_ways) · [Correzioni di presa](https://www.bikecad.ca/hand_position).

## Forcella sospesa

In Studio, apri **Forcella e cockpit → Forcella → Tipo e sospensione**. Seleziona **Sospesa** e imposta corsa totale e compressione. Zero mostra l’estensione. Un valore pari alla corsa mostra il fine corsa. Il riepilogo riporta la percentuale e le distanze dirette asse–corona in estensione, nella posa scelta e a fine corsa. Il JSON conserva i valori. Passare a **Rigida** rimuove la configurazione della sospensione.

La quota `frame.geometry.fork_length` è la distanza diretta asse–corona a forcella estesa. Con distanza estesa (L), offset perpendicolare (O) e compressione (C), la distanza lungo il cannotto nella posa è `sqrt(L² − O²) − C`. Il motore usa la sua ipotenusa con l’offset per posizionare la ruota. La corsa deve essere positiva, la compressione rientrare nella corsa e la distanza diretta a fine corsa superare 200 mm, limite inferiore del modello telaio. Le quote pilotanti restano riferite all’estensione. Le misure a terra, lo sterzo, i freni e il disegno seguono la posa. [Convenzioni BikeCAD](https://www.bikecad.ca/fork_length) · [Sag in BikeCAD](https://www.bikecad.ca/sag)

In MCP usa `assembly_front_end` con `changes.suspension = {"travel_mm": 100, "compression_mm": 25}`. In CLI usa `bikecraft front-end progetto.json --changes '{"suspension":{"travel_mm":100,"compression_mm":25}}'`. Trasmetti l’oggetto intero a ogni modifica. Omettere la compressione significa estensione. Invia `null` per tornare a rigida. Il report `assembly_solve` espone la posa in `front_end.suspension`.

L’assieme usa ingombri cilindrici generici per steli, foderi e attacchi asse, anche nel piano CAD. Lo [studio della corsa](steering-study.md#corsa-completa-della-forcella) riproduce la traslazione e verifica le distanze gomma–obliquo e gomma–corona con la ruota dritta. I profili commerciali e il confronto diretto con Pro restano aperti.

## Famiglie e campi minimi

Le quote qui sotto definiscono il livello necessario per layout e ingombri iniziali. Le varianti avanzate possono aggiungere campi o sostituire la ricetta mantenendo i datum compatibili. La priorità separa le famiglie necessarie per il primo assieme dai lotti di fit e trasmissione.

| Famiglia e lotto | Parametri configurabili | Datum, interfacce e forma iniziale |
|---|---|---|
| **Gomma, R1A** | BSD; larghezza nominale, larghezza montata, altezza radiale dal bead seat; profilo semplificato e larghezza canale di riferimento; condizioni della misura se disponibili | `axle_center`, piano di simmetria della gomma. Rivoluzione del profilo; raggio esterno = BSD/2 + altezza. La designazione nominale conserva il valore di etichetta; larghezza e altezza montate governano gli ingombri. |
| **Cerchio, R1A** | BSD, larghezza interna ed esterna, profondità radiale, offset laterale dichiarato; hooked/hookless se documentato | Piano cerchio, asse ruota, bead seat. Profilo anulare chiuso. La prima regola confronta il BSD. Larghezza, profilo tallone e configurazione tubeless richiedono controlli separati con dati specifici. |
| **Mozzo, R1A** | Ruolo anteriore/posteriore, OLD, tipo e diametro asse, diametri e posizioni flange, profilo semplificato del corpo | Asse e centro tra battute, facce sinistra/destra, datum rotore e cassetta opzionali. Il piano cerchio può essere traslato rispetto al centro mozzo. La distanza tra flange e l'OLD sono quote distinte. Corpi torniti, raggi opzionali in seguito. |
| **Forcella rigida, R1B** | Asse-corona e convenzione di misura, offset perpendicolare allo sterzo, lunghezza cannotto, diametri alto e sede pista, OLD/diametro asse, ingombro corona e percorso dei due steli | Sede pista corona, asse cannotto, sommità cannotto, asse e battute ruota. Corona e steli semplificati; supporto freno e sag di sospensione in lotti dedicati. La geometria risolta e l'asse anteriore del telaio devono concordare. |
| **Forcella sospesa** | Estensione asse–corona, offset, corsa e compressione lungo il cannotto | Corona e parte alta solidali al telaio. Foderi e asse ruota traslano lungo il cannotto. Misure a terra e ingombri alla posa selezionata. |
| **Headset, R1B** | Coppia superiore/inferiore, famiglia EC/ZS/IS, diametri nominali lato tubo e lato cannotto o pista, stack esterno superiore/inferiore, profondità inserimento dove applicabile | Datum di ingresso tubo, sede cuscinetto, riferimento uscita superiore e pista forcella. Anelli di ingombro. Superfici di appoggio distinte dagli estremi del tubo sterzo; diametri e stack di studio espliciti se le sedi sono sconosciute. |
| **Spacer e attacco manubrio, R1B** | Spacer con altezza, diametro interno/esterno. Stem ahead con distanza centro-centro, angolo firmato rispetto al piano perpendicolare al cannotto, altezze di clamp e diametri cannotto/manubrio; orientamento flip esplicito | Asse e centro morsetto cannotto, base morsetto, centro e asse del manubrio. Due collari più raccordo; lo stack ricava la posizione del collare. Una regola di ingaggio usa la lunghezza utile del cannotto se nota. |
| **Manubrio, R1B** | Variante flat/drop, diametro e larghezza clamp centrale, larghezza con posizione di misura, rise o reach/drop, sweep o flare secondo variante, diametro impugnatura | `stem_clamp`, assi e punti di presa simmetrici nel preset, datum leve opzionali. Sweep circolare segmentato con raggi controllati. Leve e comandi hanno un ingombro separato in seguito. |
| **Reggisella e dropper, R2** | Diametro, lunghezza utile, inserimento minimo, setback, geometria morsetto rail, corsa e posizione nel caso dropper | Asse inserimento verso l'alto, datum morsetto rail. Si usa la tangente superiore del piantone. Il controllo di inserimento richiede profondità libera misurata lungo la linea di inserzione e si distingue dal limite di tubo nominale. Corpi cilindrici, collare e corsa. |
| **Sella, R2** | Lunghezza, larghezza, profilo superiore semplificato, altezza sopra i rail, sezione e distanza rail, lunghezza utile di clamp; riferimento fit dichiarato | Datum rail e piano mediano, punto fit scelto con convenzione. Scocca e rail approssimati, orientamento mediante inclinazione e regolazione avanti/indietro. Le sezioni circolari e ovali sono accoppiamenti distinti. |
| **BB, pedivelle e pedali, R2** | Famiglia e larghezza scatola, stack e spessori, standard/diametro e lunghezza utile perno, lunghezze pedivella, offset laterali, distanza fra facce pedale, dimensioni delle sezioni, fase; ingombro corpo pedale | Asse BB, facce di appoggio calotte e perno, attacchi pedali, piano corona. Solidi semplici e volume spazzato. Verifiche di perno/BB e clearance con foderi indipendenti; Q-factor e chainline esposti con convenzione di misura. |
| **Corone e cassetta, R2** | Denti, spessore e offset per corona/pignone, ingombro esterno, profilo di attacco e posizioni assiali; diametro reale se verificato | Asse trasmissione, piano mediano per ogni disco, datum di attacco e lato. Anelli di layout; inviluppo esterno e percorso della catena modellati separatamente. Un doppio 40/24 richiede due piani risolti e evidenza sulla distanza. |
| **Rotore, R2** | Diametro, spessore, diametri pista, interfaccia 6-bolt/Center Lock, posizione assiale della pista dal datum del mozzo | Asse e piano montaggio, piano pista. Anelli di spessore reale nel modello. La scelta del diametro e la compatibilità con mozzo/pinza sono controlli distinti. |
| **Pinza e adattatore, R2** | Famiglia di attacco, variante anteriore/posteriore, posizione e orientamento fori, inviluppo corpo, piano e canale rotore, range di diametro e spessore se documentati; offset adattatore | Datum attacco telaio/forcella, datum pinza, piano mediano disco. Volumi esterni e canale. Verificare catena di appoggi e posizione relativa al disco. In assenza del datum documentato, visualizzare una pinza di studio e lasciare il fit `unknown`. |
| **Forcellini, comandi e accessori, R3** | Famiglia e quote di interfaccia, inviluppi, gradi di libertà ammessi; attacchi opzionali misurati | Forcellini con battute e attacchi reali, leve con presa, cage/borse con datum boss e inviluppo di carico. Collegamento alle verifiche di sterzo, accessori e spazio d'uso. |

I preset iniziali possono chiamarsi `wheel.gravel_622`, `fork.rigid_gravel`, `headset.pressfit_study`, `stem.ahead_80`, `bar.drop_gravel`, `seatpost.round`, `crank.double_40_24` e `rotor.disc_160`. Gli ID sono proposte per la libreria, senza legame con uno SKU. Per i vincoli meccanici si usano fonti tecniche e quote del caso specifico. [Dimensioni pneumatico e cerchio, Schwalbe](https://www.schwalbe.com/en/technology-faq/tire-dimensions/) · [Headset e stack, Cane Creek](https://support.canecreek.com/support/solutions/articles/62000202657-full-article-everything-you-need-to-know-about-headsets-) · [Geometria freni e trasmissione, SRAM](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf) · [Adattatori freno, Shimano](https://productinfo.shimano.com/index.html/spec/general-disc-brake-mount-adapter) · [Varianti morsetto sella, ENVE](https://support.enve.com/hc/en-us/articles/360039697791-Twin-Bolt-Seatpost-Installation-Instructions)

## Primo incremento e criteri di accettazione

1. **R1A, prima PR.** Aggiungere il documento di assieme e un generatore per ruota composta da gomma, cerchio e mozzo. Derivare il riferimento `front_axle` dal solve esistente e usare il datum `rear_axle`. Aggiungere al preset Albarda due ruote 622 con larghezza/altezza di studio 55,88 mm e riportare l'origine di ciascuna quota. L'OLD posteriore di 142 mm viene dalla spec Albarda. Per l'anteriore usare un valore dimostrativo con provenienza `assumed` finché il componente reale non è identificato.
2. **R1B.** Montare forcella rigida, headset, spacer, stem e manubrio. Il cambio di stack trasla il riferimento corona secondo l'asse sterzo, il cambio di stem modifica la posizione del datum manubrio, l'asse ruota anteriore deriva dalla forcella. L'ispettore indica i datum di studio e le verifiche ancora `unknown`. [BC-007, BC-009, BC-012](../planning/BACKLOG.md)
3. **R2.** Estendere con reggisella/sella e poi pedivelle, corone, cassetta, disco, pinza e adattatore. Per il caso Albarda verificare i riferimenti di dropper e doppia 40/24 quando sono disponibili quote reali di inserimento, chainline e superfici. Integrare le misure nelle viste di sezione e nel rapporto. [BC-014, BC-016](../planning/BACKLOG.md)
4. **R3.** Introdurre forcellini e accessori documentati, manubri avanzati, leve e trasmissione completa. Usare movimenti campionati e sweep espliciti dove il confronto statico è insufficiente. [BC-008, BC-010, BC-011](../planning/BACKLOG.md)

R1A è completa quando:

- Da Studio si seleziona un preset, si cambia almeno una quota, si salva e si riapre il progetto conservando le istanze, le quote e la provenienza. CLI e MCP accettano lo stesso documento. Proposta di operazioni `assembly_resolve`, `assembly_draw`, `assembly_build` con i corrispondenti comandi CLI. `frame_build` mantiene il contratto per il telaio.
- Entrambe le ruote usano i datum attesi, con residuo di posa inferiore a 0,01 mm nella fixture. Le battute del mozzo sono a ±OLD/2 rispetto al suo centro. Un asse spostato nel documento sposta solidi, assi e sagome in modo coerente.
- I due inviluppi gomma del preset misurano Ø733,76 mm per le quote di studio. Modificando l'altezza di una sola gomma, cambiano il diametro esterno e l'assetto a terra mentre il BSD della stessa ruota rimane quello configurato. La circonferenza esterna di entrambe le ruote risulta tangente allo stesso piano a terra nel caso di prova.
- Cambiando il BSD di una parte senza aggiornare quella accoppiata, la verifica segnala `mismatch` e indica entrambi i valori. La geometria della ruota in preview usa parametri validati e l'export dell'assieme montato rifiuta l'accoppiamento dichiarato incompatibile. Per mozzi o facce di appoggio sconosciuti compare `unknown`, separato dall'esito geometricamente valido della build.
- Per la fixture si verificano con tolleranza di 0,1 mm diametro, larghezza massima e posizioni degli assi in SVG e nel CAD esportato. Il file nativo e lo STEP si aprono, mantengono i corpi ruota distinti dal telaio e il rapporto identifica esattamente quali solidi sono stati generati.
- Due risoluzioni dello stesso documento producono gli stessi ID, parametri e trasformazioni. La pipeline scrive un rapporto di verifica. L'identità geometrica è riproducibile; timestamp e ordine di serializzazione del backend possono cambiare i byte del file STEP.
