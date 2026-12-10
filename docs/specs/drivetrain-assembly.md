# Trasmissione generica parametrica

Incremento R2 di BC-014: corone e cassetta configurabili, pedivelle e pedali generici, rapporti e linee catena. Lo schema `drivetrain` è facoltativo nell’assieme v1; i documenti precedenti rimangono leggibili. I paragrafi successivi documentano gli incrementi su deragliatori, catena, cinghia e posizione del piede. Le verifiche di compatibilità restano aperte nella issue #14.

## Parametri e riferimenti

`chainrings` contiene da una a tre corone e `cassette` da uno a quattordici pignoni. Ogni voce conserva `teeth`, `chainline_mm` e `thickness_mm`; l’ordine inserito è significativo e non viene riordinato automaticamente. `selected_chainring` e `selected_cog` sono indici a partire da zero. Il limite della lista è una scelta del generatore, non una dichiarazione su uno standard commerciale.

Il sistema telaio ha BB all’origine, X avanti, Y a sinistra del ciclista e Z in alto. Il lato trasmissione è −Y: una linea catena positiva `c` pone la corona a `[0, −c, 0]` e il pignone al centro dell’asse posteriore più `[0, −c, 0]`. Cambiare la geometria che muove l’asse posteriore muove la cassetta. Questo non equivale a modellare un forcellino scorrevole, ancora assente.

`crank_length_mm` misura BB–asse pedale. `q_factor_mm` separa le facce esterne di montaggio dei pedali, a Y = ±Q/2; non comprende l’intera larghezza delle piattaforme. La fase delle pedivelle è esplicita, le due posizioni sono opposte di 180°. Dimensioni di bracci, perno e piattaforme sono regolabili. La lunghezza del perno è una stima derivata dalla distanza fra i centri dei bracci, così da collegarli nel modello; non descrive una specifica guarnitura o le sue battute sui cuscinetti. Cuscinetti, filettature, ritenzione, BCD, innesti e interfacce di marca restano fuori dal modello. Il corpo di studio del pedale rimane orizzontale al cambiare della fase.

I valori iniziali 40/24 e 11–36 sono assunzioni generiche. Non ricostruiscono la guarnitura Cybercranc o una cassetta commerciale; le linee catena e gli spessori richiedono dati del componente reale per un progetto specifico.

## Calcoli

Per passo `p` e `N` denti, il raggio primitivo è `p / (2 sin(π/N))`. Le rappresentazioni delle corone e dei pignoni sono anelli al raggio primitivo: **non comprendono il profilo o l’ingombro esterno dei denti**. Non possono dimostrare da sole la luce corona–fodero/yoke. CAD e viste proiettano le medesime primitive.

Con raggio posteriore modellato `R`, denti anteriori `F`, posteriori `B`, lunghezza pedivella `l` e cadenza `n` in rpm:

| Risultato | Formula |
| --- | --- |
| Rapporto | `F / B` |
| Sviluppo in mm/giro | `2πR × F/B` |
| Gear inches | `(2R / 25,4) × F/B` |
| Gain ratio | `(R/l) × F/B` |
| Velocità in km/h | `sviluppo_mm × n × 60 / 1 000 000` |

I risultati sono disponibili per la marcia scelta e per tutte le combinazioni. Il raggio deriva dalla ruota posteriore montata; larghezza e altezza pneumatico restano quote distinte. La circonferenza modellata non include deformazione sotto carico o slittamento. La velocità è una conversione cinematica a cadenza costante, non una previsione di prestazione.

Gain ratio after Sheldon Brown (sheldonbrown.com/gain.html): the distance the bike travels over the distance the pedal travels in one crank turn. `R` includes the tyre height (bead seat diameter / 2 + tyre height); with an internal hub, a two-speed drive or a gearbox, `F/B` is multiplied by every active internal ratio. A longer crank lowers the gain ratio for the same gears. The egui drivetrain configurator shows it as the **Gain ratio** chart scale and as a **Gain** column in both speed table layouts, computed from the draft crank length before **Apply**; the installed drivetrain reports the same value per combination (`gain_ratio`). Both use `drive_config::gain_ratio`.

La linea catena selezionata usa i due elementi effettivamente scelti; quella media è la media aritmetica dei piani dichiarati di ciascun gruppo. L’offset firmato è `linea anteriore − linea posteriore`, in mm. Le definizioni sono dichiarate per evitare di confondere la linea media di una doppia con il piano della singola corona.

## Diametro esterno per la luce dal carro

In **Pedivelle e trasmissione → Corone e pacco pignoni → Avanzate**, apri **Ingombro esterno** sulla corona o sul pignone attivo (le griglie scelgono quale). Inserisci il diametro massimo attorno al suo asse, includendo i denti. Per l’ingombro assiale, lo spessore della stessa voce deve coprire entrambe le facce rispetto al piano di linea catena. Il risolutore controlla che il diametro copra la circonferenza primitiva. Lascia il campo vuoto per usare la sola rappresentazione primitiva.

Il diametro facoltativo `outer_diameter_mm` vive nella voce di `chainrings` o `cassette`. L’analisi crea un cilindro pieno separato attorno al relativo asse. Per una corona verifica i foderi bassi. Per un pignone verifica anche i foderi alti. I risultati compaiono in **Carro e forcellini → Ingombri di studio**, accanto alla verifica primitiva dove disponibile. Una sovrapposizione può comprendere zone vuote della ruota dentata. Per una stima di separazione contano la qualità delle quote inserite e il profilo del fodero. Catena, spider, bulloni e deformazioni richiedono verifiche dedicate. Rapporti e disegni mantengono la geometria primitiva.

La CLI accetta il campo in `drivetrain --changes` e restituisce il report con `assembly-solve`. Via MCP si usa lo stesso campo in `assembly_drivetrain`, seguito da `assembly_solve`. Le righe `sprocket_outer_envelope` riportano gli intervalli e il punto campionato. [Prove](../../tests/test_rear_clearance.py) · [Contratto carro](rear-triangle.md#distanze-di-studio)

## Teste dei bulloni della corona

In **Pedivelle e trasmissione → Corone e pacco pignoni → Avanzate**, apri **Teste dei bulloni** sulla corona attiva che porta le teste e attiva **Modella teste lato telaio**. Sostituisci i valori di studio con le quote del componente. Il giro bulloni è il diametro fra i centri delle teste. Il modello dispone da due a otto teste identiche ed equidistanti. La prima testa segue la pedivella destra più l’angolo impostato, positivo verso l’alto quando la pedivella punta in avanti. La sporgenza parte dalla faccia interna della corona, a `Y = −chainline_mm + thickness_mm/2`, e procede verso +Y.

Studio e il CAD mostrano cilindri separati nella fase corrente. In **Carro e forcellini → Ingombri di studio** l’anello percorso dalle teste in un giro completo è valutato contro ciascun fodero basso. Il risultato è indipendente dalla fase. L’anello ha raggio interno pari a metà della differenza tra diametro del giro e diametro testa e raggio esterno pari a metà della somma. Le teste a contatto o sovrapposte sono rifiutate. Restano sedi, spider, filetti e geometrie con posizioni non equidistanti. [Prove geometriche](../../tests/test_rear_clearance.py) · [Prova CAD](../../tests/test_solidcraft_integration.py)

In una voce di `chainrings`, `bolt_heads` accetta `count`, `bolt_circle_mm`, `head_diameter_mm`, `inward_projection_mm` e `phase_offset_deg` facoltativo. Si usa con `drivetrain --changes` oppure `assembly_drivetrain`. La soluzione espone l’anello in `drivetrain.chainring_bolt_sweeps` e le righe `chainring_bolt_sweep` in `geometry.rear_triangle.clearance.rows`.

## Lunghezza ideale e limiti

Solo per piani selezionati coincidenti e tangenti geometricamente definite, il modello può fornire la lunghezza continua di un anello ideale attorno a due circonferenze primitive. Con distanza fra centri `C` e raggi `r₁`, `r₂`:

```text
L = 2 sqrt(C² − (r₁−r₂)²) + π(r₁+r₂)
    + 2(r₁−r₂) asin((r₁−r₂)/C)
```

Il valore precedente descrive solo l’anello continuo della marcia selezionata. Con linee catena diverse resta `null`. Il dimensionamento discreto usa il calcolo separato descritto qui sotto.

## Dimensionamento di catena e cinghia

Aprire **Trasmissione → Catena e cinghia** con la trasmissione montata. **Catena con deragliatore** usa le dentature maggiori a prescindere dalla marcia visualizzata. **Catena monomarcia** e **Cinghia** usano la coppia selezionata. Il risultato riporta le dentature, la distanza diretta fra BB e asse posteriore e lo scarto laterale della coppia calcolata.

Per la catena, il modello usa il raggio primitivo a corde `p/(2 sin(π/N))`. Stima i passi sommando i due tratti rettilinei, allungati per lo scarto laterale, e il numero di denti corrispondente agli angoli di avvolgimento. Nella formula seguente, `δ = r₁−r₂`, `o` è lo scarto laterale e `p` è il passo.

```text
t = sqrt(C² − δ²)
passi = 2 hypot(t, o) / p + (N₁ + N₂) / 2 + (N₁ − N₂) asin(δ/C) / π
```

Il minimo è la prima quantità pari di passi che raggiunge la stima, entro `10⁻¹⁰` passi per arrotondamento numerico. Una coppia aggiunge due passi. Il valore implicito è una coppia per il deragliatore e zero per la monomarcia. Un valore negativo permette di esplorare una catena più corta e viene segnalato. Per una monomarcia con piani coincidenti, il calcolo inverso stima l’interasse richiesto dal numero di maglie scelto. Il metodo stima l’avvolgimento su due ruote dentate. Restano da verificare il percorso della gabbia, la fase delle articolazioni, la compatibilità e le indicazioni del produttore. [Metodo Renold, p. 29](https://www.renold.com/media/165418/transmission-i-and-m-ren12-eng-10-10.pdf) · [Manuale Shimano](https://si.shimano.com/en/pdfs/dm/RARD010/DM-RARD010-06-ENG.pdf)

Per la cinghia, il passo predefinito è 11 mm. I raggi della linea primitiva sono `N p/(2π)`. Il calcolo richiede due piani coincidenti entro `10⁻⁶` mm e ruote dentate separate. Si possono inserire i conteggi effettivamente disponibili, oppure leggere i due conteggi teorici a cavallo della stima. Ogni riga riporta lunghezza nominale e interasse richiesto, trovato invertendo la funzione con bisezione. Il valore teorico è distinto dalle lunghezze dichiarate disponibili. [Manuale tecnico Gates](https://www.gatescarbondrive.com/~/media/files/gcd/gates-tech-manual-en.pdf?la=en)

Con uno slider modellato, l’interasse minimo e massimo derivano dalla sua corsa orizzontale e dal BB drop. Per ogni soluzione risolvibile, il risultato espone la differenza dall’interasse corrente e la corsa residua verso l’interasse più corto e quello più lungo. I valori possono essere negativi quando la soluzione è fuori corsa. Senza slider l’interasse è fisso. Rientrare nella corsa misura la raggiungibilità geometrica. Montaggio, tensione, tolleranze e disponibilità commerciale richiedono verifiche specifiche.

Via MCP, passare `changes.sizing` a `assembly_drivetrain` oppure `drivetrain_changes.sizing` a `project_geometry`. Il valore è un oggetto con `mode` (`derailleur`, `single_speed` o `belt`), `extra_pairs`, `belt_pitch_mm` e `belt_teeth`. Sostituire l’oggetto per cambiare le impostazioni. `null` ripristina il comportamento implicito dei documenti precedenti. `assembly_solve` espone `drivetrain.metrics.sizing`, e la CLI usa `bikecraft drivetrain --changes …` e `assembly-solve`. [Prove](../../tests/test_drive_sizing.py)

## Deragliatore posteriore di studio

In **Trasmissione → Deragliatore posteriore**, scegliere **Modello di studio**. La distanza fra cerchi primitivi, l’interasse delle pulegge e l’inclinazione della gabbia sono in primo piano. Nel dettaglio si possono regolare l’angolo della puleggia superiore e le dentature. La puleggia superiore segue la posizione laterale del pignone attivo e l’asse posteriore effettivo. Le quote valgono per la posa selezionata.

Con `g` pari alla distanza fra i cerchi primitivi, `R` raggio primitivo del pignone e `r` raggio primitivo della puleggia, la distanza fra i due centri è `R + r + g`. L’angolo della puleggia superiore è misurato dalla verticale verso il basso e positivo verso il retro. L’angolo della gabbia parte dalla stessa verticale ed è positivo verso la guarnitura. Il valore di 8 mm iniziale è una quota di studio ai cerchi primitivi. Le misure di B-gap reali dipendono dalle dentature, dal modello e dal metodo del produttore. [Manuale Shimano GRX](https://si.shimano.com/en/pdfs/dm/GARD011/DM-GARD011-03-ENG.pdf) · [Regolazione SRAM](https://www.sram.com/en/service/articles/rear-gear-adjustment)

Il tratteggio segue corona, pignone, puleggia guida e tendicatena. Calcola quattro tangenti in vista laterale, con verso di avvolgimento invertito sulla puleggia guida. I tratti rettilinei includono lo scarto laterale fra i piani in 3D. La lunghezza teorica somma questi tratti e gli archi ai raggi primitivi. Gli archi sono campionati per il disegno. A contatto o sovrapposizione dei cerchi, o se un tratto attraversa un altro cerchio primitivo, il tratteggio e la lunghezza vengono omessi e Studio indica la ragione. La stima di maglie di **Catena e cinghia** resta un calcolo separato. Questo percorso è una rappresentazione geometrica della marcia, senza articolazione delle maglie, tensione, regolazione automatica della gabbia, collisioni con telaio/ruota o verifica del passaggio fra pignoni.

Il CAD contiene due pulegge ad anello e una piastra di ingombro della gabbia. Il corpo del cambio, l’attacco al forcellino e la catena restano fuori dal CAD. La distinta può registrare la massa dichiarata del cambio.

In CLI e MCP, passare `rear_derailleur` come oggetto nelle modifiche di `assembly_drivetrain` o in `drivetrain_changes` di `project_geometry`. `{}` installa la posa di studio predefinita, `null` la rimuove. I campi sono `pitch_gap_mm`, `cage_length_mm`, `cage_angle_deg`, `guide_angle_deg`, `guide_teeth` e `tension_teeth`. L’oggetto sostituisce la posa precedente. `assembly_solve` restituisce centri, quote e `route` in `drivetrain.rear_derailleur`. I documenti precedenti continuano ad aprirsi senza il componente. [Prove](../../tests/test_rear_derailleur.py)

## Deragliatore anteriore di studio

Aprire **Trasmissione → Cambio anteriore** e scegliere **A saldare (braze-on)**, **A collarino** o **Diretto**. L’altezza dell’attacco è la coordinata Z rispetto al BB. La posizione si ricava dalla linea del piantone risolta, compresi i profili custom. L’attacco resta fisso quando si cambia corona, mentre **Solo attacco** nasconde la gabbia. Anche con una sola corona si può studiare l’attacco.

Il collarino è un anello coassiale al tratto locale del tubo, lungo 12 mm e con parete di studio da 3 mm. Il calcolo usa il diametro locale del tubo tondo. Verifica la deviazione dalla retta e la variazione di raggio sui campioni della geometria nella fascia del collarino, inclusi i due estremi interpolati. Se il tubo è curvo, rastremato o ha un profilo diverso dal tondo, il pannello spiega perché l’anello è stato omesso. Gli attacchi a saldare e diretti sono rispettivamente uno e due ingombri sulla faccia lato trasmissione, a partire dalla larghezza locale campionata. L’interasse dei due appoggi diretti è verticale e impostabile. Ingombri e interasse generico non definiscono un’interfaccia commerciale.

La gabbia ha due piastre e un traversino. In modo **Radiale e laterale** segue il raggio primitivo e la linea catena della corona attiva. In modo **Solo laterale** mantiene il riferimento radiale della corona maggiore e cambia la linea catena. La distanza riportata è la differenza radiale fra il centro del bordo inferiore nel piano mediano della gabbia e il cerchio primitivo attivo. L’angolo radiale parte dall’alto ed è positivo verso il retro. La rotazione laterale è intorno all’asse radiale, positiva dal davanti verso sinistra. Il valore iniziale di 4 mm è una quota ai cerchi primitivi. Le quote del produttore sono riferite ai denti reali e alla geometria della sua gabbia. [Manuale Shimano 105 e GRX Di2](https://si.shimano.com/en/pdfs/dm/RAFD011/DM-RAFD011-02-ENG.pdf)

Studio, SVG, SolidCraft e STEP usano gli stessi ingombri. L’attuatore, il collegamento alla gabbia, il taglio del collarino, i fori e le filettature non sono modellati. Le verifiche di contatto, corsa, montaggio e compatibilità restano specifiche del componente.

Per CLI e MCP, impostare `front_derailleur` nelle modifiche di `assembly_drivetrain` o in `drivetrain_changes` di `project_geometry`. L’oggetto sostituisce le impostazioni precedenti. `{}` usa l’attacco a saldare di studio, `null` rimuove il gruppo. Campi attacco: `mount_family` (`braze_on`, `clamp`, `direct`), `mount_height_mm` e `direct_spacing_mm`. Campi gabbia: `show_cage`, `swing` (`radial_and_lateral` o `lateral`), `pitch_gap_mm`, `cage_length_mm`, `cage_width_mm`, `cage_angle_deg` e `cage_yaw_deg`. `assembly_solve` restituisce datumi, stati di attacco/gabbia e distanza in `drivetrain.front_derailleur`. [Prove](../../tests/test_front_derailleur.py)

## Pedali, scarpe e tacchette

In **Trasmissione → Pedali** si trovano le dimensioni delle piattaforme; i pannelli **Piede sinistro** e **Piede destro** sono dati del ciclista e stanno in **Ciclista → Scarpe e tacchette**. Ogni lato può essere senza scarpa, su piattaforma o con tacchetta. Le scarpe seguono la posa della rispettiva pedivella. Per ciascuna si impostano lunghezza, larghezza e distanza lungo la suola dal riferimento del pedale alla punta o al tallone. Le due distanze sommano alla lunghezza. Cambiare il riferimento in Studio converte la quota senza spostare la scarpa. Se poi si modifica la lunghezza, la quota del riferimento selezionato rimane pilotante.

Il punto di partenza sull’asse pedale è il centro laterale del corpo pedale, corretto dell’offset verso l’esterno di ciascun lato. La proiezione di quel punto sul piano superiore della piattaforma dà il contatto. Il riferimento della suola è sul contatto per una piattaforma e sale dello spessore della tacchetta lungo la normale locale per un pedale ad aggancio. L’inclinazione positiva porta la punta verso l’alto. La rotazione positiva porta la punta verso l’esterno su entrambi i lati. Inclinazione e rotazione restano impostate al variare della fase. La suola è un profilo convesso generico estruso lungo la propria normale. La tacchetta è un solido d’ingombro senza fori o accoppiamento. Il modello non valuta la compatibilità della scarpa, il cinematismo di sgancio o il toe overlap. Le scarpe sono attrezzatura del ciclista e la loro configurazione non modifica le voci di massa della bici. [Manuale Shimano SPD](https://si.shimano.com/en/pdfs/dm/MAPD001/DM-MAPD001-05-ENG.pdf)

`assembly_drivetrain` e `project_geometry` accettano `pedal_fit` nelle modifiche della trasmissione. Passare un oggetto con `left` e/o `right`, ciascuno oggetto o `null`. L’oggetto sostituisce l’intero gruppo. `pedal_fit: null` rimuove entrambi. I campi della scarpa sono `mounting` (`platform` o `clipless`), `length_mm`, `width_mm`, `height_mm`, `fore_aft_reference` (`toe` o `heel`), `fore_aft_mm`, `lateral_offset_mm`, `pitch_deg`, `yaw_deg`, `cleat_length_mm`, `cleat_width_mm` e `cleat_stack_mm`. Studio e SolidCraft usano il contorno risolto. `assembly_solve` espone i datumi e le due distanze per lato in `drivetrain.pedal_fit.feet`. [Prove](../../tests/test_pedal_fit.py)

## Canali e UX

`assembly.drivetrain` monta o modifica il componente; `project.geometry` accetta `drivetrain_changes` nella stessa transazione degli altri componenti. Gli errori conservano la revisione precedente; il blocco telaio permette una modifica della trasmissione che non cambia il telaio. CLI e MCP usano il core nativo; Studio usa lo stesso dominio in WASM. Salvare il JSON conserva parametri e selezione della marcia.

Nel gruppo «Trasmissione» i comandi principali governano marcia, lunghezza pedivelle, Q-factor e cadenza. Corone, cassetta, dimensioni costruttive e tabella completa dei rapporti si aprono su richiesta. Lo stato non valido e il recupero restano raggiungibili; annulla/ripristina e salvataggio seguono le regole generali dello Studio.

## Prove richieste e stato

La consegna deve dimostrare: riferimenti e fasi con testimoni indipendenti; sviluppo/rapporti su valori noti; spostamento della cassetta con l’asse; conservazione dei file precedenti e rifiuto atomico di input invalidi; coerenza Python/nativo/WASM; SVG e CAD con posizioni e dimensioni comuni; riapertura nativa/STEP; uso desktop/mobile, tastiera, errori e salvataggio.


### Uso da CLI e MCP

```text
bikecraft drivetrain progetto.json
bikecraft drivetrain progetto.json --changes '{"selected_chainring":1,"selected_cog":8,"crank_phase_deg":37}'
```

La CLI restituisce il documento JSON aggiornato. Il tool MCP `assembly_drivetrain(document, changes?)` aggiunge anche i dati risolti. Lo strumento `core_execute` espone l’operazione versionata `assembly.drivetrain`; `assembly.solve` risolve poi l’assieme completo. [Esempio](../../examples/gravel-drivetrain.json).

## Griglie di corone e pignoni

Le dentature si compongono nella scheda Pedivelle e trasmissione con due barre a griglia fissa (issue #115). Il contratto è nel client e non cambia il modello: ogni gesto produce una sola operazione `assembly.drivetrain` con `changes.chainrings` o `changes.cassette` e l’indice attivo, quindi lo stesso Worker, le stesse validazioni e lo stesso annulla/ripristina delle altre modifiche. L’accesso MCP non cambia.

- Scala: una cella per ogni numero intero di denti da 8 a 100, 24 px per cella. La scala non dipende dai pezzi presenti; la barra scorre dentro se stessa. Pulsanti ‹ ›, indicatori dei pezzi fuori vista e scorrimento automatico durante il trascinamento portano alle celle non visibili.
- Il conteggio (`1× 50`, `2× 50/42`) deriva dai pezzi posizionati. Limiti del modello: da 1 a 3 corone e da 1 a 14 pignoni. L’ultimo elemento non si rimuove; **Svuota** azzera solo la barra (nessun cambio al documento) e il primo elemento posizionato sostituisce l’intera lista in un unico passo.
- Posizioni uniche: una cella occupata rifiuta il gesto e lascia il documento intatto.
- Aggiunta: una corona o un pignone nuovo prende una linea catena libera che mantiene l’ordine fisico (corona più grande verso l’esterno, pignone più piccolo verso l’esterno), con spessori 3 mm e 2 mm. Un elemento spostato conserva linea catena, spessore e bulloni; il diametro esterno si cancella solo se non copre più la circonferenza primitiva. Le liste si riordinano per denti (corone decrescenti, cassetta crescente) e l’indice attivo segue l’elemento. Se non c’è spazio, il gesto è rifiutato con un messaggio e il documento non cambia.
- Progetti esistenti: restano invariati finché non si compie un gesto; un gesto riscrive solo la barra interessata. Linee catena, spessori, ingombri esterni, bulloni, pedivelle, deragliatori e dimensionamento si conservano. Un elenco non ordinato viene ordinato al primo gesto sulla sua barra.
- Preset: cinque per le corone e quattro per la cassetta, separati. Un preset sostituisce i denti per rango e li conserva modificabili; gli elementi in più ottengono una linea catena libera.
