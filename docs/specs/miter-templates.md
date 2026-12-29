# Studio di sgolatura e dime in scala

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

In Studio aprire **Tubi e costruzione → Sgolature → Studia una giunzione**. Scegliere l’orizzontale allo sterzo o al piantone, oppure l’obliquo allo sterzo, al solo movimento centrale o a movimento e piantone insieme. **Calcola dima** mostra i due contorni, la circonferenza sviluppata e la profondità dal centro della giunzione. Nell’anteprima scegliere **Formato dima**. Il formato carta compare solo per il PDF. Lo studio e il download usano il progetto aperto senza modificarlo. Per una giunzione allo sterzo, **Diametri dello sterzo per la dima** apre due quote di studio facoltative. Il valore inferiore si riferisce alla base e quello superiore alla sommità. I due valori seguono la stessa dima in tutti i formati. Per produrre un modello CAD si usano i diametri del progetto.

`bikecraft miter progetto.json top_head` restituisce il rapporto JSON. Usare `--format svg|pdf|dxf` per scrivere il file su stdout. `--svg` resta disponibile. Per il PDF, `--paper a4|a3|letter` seleziona il foglio e A4 è il valore predefinito. `--head-diameters 52 44` definisce un tronco di cono con 52 mm alla base e 44 mm alla sommità per il solo studio.

In MCP, `frame_miter` restituisce un riepilogo compatto. Con `output=svg` include la dima vettoriale, con `output=pdf` o `output=dxf` include il file codificato in Base64 con tipo e nome. `paper` è facoltativo per il PDF. `output=profile` include i punti campionati. Le quote dello sterzo nel progetto sono l’impostazione di partenza.

## Sterzo conico nel progetto

In Studio aprire **Tubi e costruzione → Sterzo e giunzioni → Conicità dello sterzo**. Il campo facoltativo **Ø esterno in sommità** si salva nel progetto. Il **Ø esterno alla base** conserva il significato dei documenti esistenti quando il nuovo campo è vuoto. In JSON, `head_od` è il diametro alla base, `head_upper_od` quello in sommità e `head_id` il foro cilindrico. Entrambi i diametri esterni devono superare il foro. Fra le facce, l’esterno varia linearmente. Le quote rappresentano un guscio di studio. Sedi, spallamenti e lavorazioni della serie sterzo richiedono quote separate.

La vista laterale, le dime, la distinta e il 3D usano il profilo salvato. Il comando MCP `project_geometry` accetta `changes={"head_upper_od":48}`; `null` ripristina il cilindro. I diametri di prova rimangono locali alla dima. L’analisi di contatto per gli attacchi sullo sterzo usa il raggio alla stazione dell’attacco. La sagoma di studio per la borsa usa il raggio massimo dello sterzo come ingombro conservativo.

## Riferimenti per il pretaglio allo sterzo

Dopo il calcolo di una dima allo sterzo, aprire **Quote per il pretaglio allo sterzo**. Le due quote sono i diametri nominali dello sterzo alla posizione in cui il bordo esterno alto e quello basso del tubo incontrano il profilo nel piano laterale del telaio. I riferimenti sono quelli di alto e basso della dima. Per un ovale ruotato possono differire dagli estremi della sagoma proiettata. La faccia terminale è indicata quando uno di questi due punti la raggiunge.

Per un contatto laterale continuo sullo stesso lato, il rapporto indica l’angolo acuto fra l’asse del tubo da sgolare e la generatrice dello sterzo che passa per i due punti. Il diametro minimo è il minore campionato lungo le tracce interna ed esterna e può cadere fuori dai due bordi laterali. Il riferimento non comprende posizione della sega, zero della macchina o margine di finitura. Controllare la dima sul pezzo. Un contatto con la faccia terminale o un taglio che inizia all’interno del tubo lascia il riferimento vuoto.

La CLI e MCP restituiscono gli stessi dati in `head_setup`, con stazioni misurate dalla base dello sterzo, diametri locali e `precut_reference`. I profili incompleti e le giunzioni ad altri bersagli non hanno questo blocco.

## Dima per un tubo tondo rastremato

La dima accetta anche tubi tondi diritti il cui diametro esterno varia linearmente lungo il tratto installato. Lo spessore può cambiare per stazioni. Rifilo e inversione del grezzo determinano il diametro effettivo all’estremità da tagliare. Lo sviluppo a settore conserva la lunghezza lungo ciascuna generatrice e lungo le circonferenze esterne. Il tratteggio interno riporta la posizione assiale del taglio interno sulla stessa dima esterna. Le cinque linee di orientamento seguono il settore.

Studio mostra i diametri da un’estremità all’altra e l’angolo del settore. Il rapporto JSON indica `source.outside_section.kind = "round_taper"` e i diametri lato giunto e lato opposto. `wrap_mm` e `samples[].wrap_mm` si riferiscono alla circonferenza teorica del tubo all’origine lato giunto. La sagoma di stampa usa le coordinate del settore. SVG, PDF e DXF condividono i contorni e il righello da 100 mm.

La distinta accoppia i tagli per generatrice e riporta distanze assiali. In SolidCraft il grezzo usa una rivoluzione della sezione assiale con spessori alle stazioni. Restano da sviluppare conicità a tratti, sezioni ovali variabili e sorgenti curve. Il postprocessore CNC X/A richiede una sorgente tonda a diametro costante. [Sviluppo geometrico del tronco di cono](https://undergroundmathematics.org/circles/cones/solution)

## Risalto del piantone

In **Tubi → Piantone**, il **Risalto del piantone** è la distanza dalla sommità al centro del giunto con l’orizzontale, misurata lungo il tratto rettilineo superiore. Il campo `seat_joint_inset` è in mm, da zero incluso a 100 escluso, e il giunto deve rimanere sul tratto rettilineo. Se manca, vale 40 mm, limitati al tratto rettilineo disponibile se è presente una piega personalizzata. Quando il risalto viene introdotto o modificato, gli innesti dei foderi sul piantone che occupano lo spazio richiesto vengono abbassati. I nuovi offset o le frazioni di attacco sono salvati nel documento. Uno zero esplicito o riconoscibile dalla provenienza dichiarata viene conservato. Studio segnala meno di 15 mm stimati liberi sopra gli innesti, tenendo conto del diametro e dell’inclinazione dei tubi. Verificare sul collarino scelto. La sommità, l’asse del reggisella e il riferimento dell’orizzontale effettivo conservano le rispettive definizioni. L’inclinazione e la lunghezza dell’orizzontale seguono i due centri di giunzione. Il risalto visibile sul bordo del tubo dipende anche dai diametri e dall’angolo di incontro.

`bikecraft miter progetto.json top_seat --format pdf` sviluppa il taglio sul piantone. Se il diametro dell’orizzontale o la vicinanza alla sommità impedisce un profilo continuo, Studio mostra il motivo e sospende il download. Per il piantone personalizzato si usa un profilo circolare a diametro esterno costante e il bersaglio termina alla piega più alta. In MCP si può impostare il campo con `project_geometry` e calcolare la dima con `frame_miter(joint="top_seat")`.

## Print a complete set in Online

Open **Miter templates**, choose A4, A3 or Letter, and select **Download all templates (PDF 1:1)**. The first page lists the joints in build order, the page ranges and the reasons for any skipped cuts. Tube shop sheets follow the contents, then the joint templates, drilling patterns and gussets. Custom head diameters apply to the head joints. The pack omits the shop sheets in that case because they use the project diameters.

Print at actual size with scaling disabled. Measure the 100 mm bar and match the crosses on overlapping tiles before transferring a cut. **Cancel** stops preparation without changing the project.

## Seat tube to bottom bracket

**Seat tube → bottom bracket** is the first joint in **Miter templates**. Use the front and back marks on the SVG, full-size PDF or DXF to align the tube with the frame plane. The front mark faces the front wheel. A bent tube uses its tangent at the bottom bracket. A bend above the joint can still leave the cut symmetric. The template flags asymmetry only when the front and back profiles differ.

The cut list measures the seat tube along its path to the longest point left after the cut. For a lugged joint, the finished length excludes the part inside the socket. Fit the seat tube before cutting the down tube against both the bottom bracket shell and the seat tube.

Use `bikecraft miter project.json seat_bb --format pdf` from the command line or `frame_miter(joint="seat_bb")` in MCP.

## Sgolatura composta al movimento e al piantone

Per l’estremità inferiore dell’obliquo, **Movimento e piantone** usa la scatola e il tratto rettilineo inferiore del piantone come bersagli finiti. La dima segue il contorno dell’unione dei due tagli. Se gli intervalli su una generatrice sono separati, il profilo risulta incompleto. Nel calcolo del volume la zona comune si conta una sola volta. Il piantone deve avere sezione circolare a diametro esterno costante. Se è curvo, il bersaglio si ferma prima della prima curva.

`bikecraft miter progetto.json down_bb_seat --format dxf` e `frame_miter(joint="down_bb_seat")` espongono entrambi i bersagli. Nel rapporto JSON, `target` identifica la scatola e `additional_target` il piantone. **Solo movimento centrale** conserva il profilo della scatola. La distinta usa la variante composta e lascia vuota la misura tra i tagli quando questa è incompleta o fuori perimetro.

In SolidCraft la variante composta sottrae i due inviluppi dallo stesso obliquo. Nel piano CAD è una sola sgolatura, con un solo volume atteso. Studio, CLI e MCP consentono un solo profilo per quell’estremità. Il taglio composto e quello allo sterzo possono essere selezionati insieme.

## Geometria e scala

- Il tubo da tagliare è diritto e ha sezione esterna circolare o ellittica costante, oppure tonda a conicità lineare. Può provenire dal catalogo o da un profilo definito nel progetto. L’ovale segue i due assi e la rotazione del profilo risolto. La parete interna segue le stazioni di spessore dopo rifilo e inversione del grezzo. Per un ovale, ciascun semiasse interno si ottiene sottraendo lo spessore al semiasse esterno.
- Il bersaglio è l’inviluppo esterno finito di sterzo, scatola del movimento o tratto rettilineo superiore del piantone. Lo sterzo può essere cilindrico o conico. L’intersezione viene risolta per generatrice, limitata alla lunghezza assiale del bersaglio. Per la sezione tonda il campionamento è ogni 0,5°. Per l’ovale ci sono 180 intervalli di parametro dell’ellisse per quadrante fra i riferimenti fisici alto, sinistra, basso e destra. Il rapporto conserva punti 3D, stazioni dello spessore, riferimenti di orientamento, origine di misura e dati del grezzo.
- Nel foglio il bordo esterno è continuo e quello interno tratteggiato. Il riferimento in alto è la proiezione della verticale del telaio sulla sezione. Il quarto di giro va verso il lato sinistro. Entrambi i contorni usano la stessa posizione lungo lo sviluppo esterno. La sezione tonda usa π × diametro. L’ovale integra la lunghezza dell’arco dell’ellisse fra generatrici adiacenti, così le linee di orientamento seguono la rotazione reale. Il contorno interno è accoppiato allo stesso parametro ellittico. Nel rapporto JSON, `source.outside_section` contiene i due diametri principali e i loro assi, e `clock_wrap_mm` contiene le posizioni dei cinque riferimenti sulla dima.
- L’SVG ha larghezza e altezza in millimetri. Stampare al 100% e misurare il riferimento da 100 mm prima di riportare il contorno sul pezzo. L’avviso di contatto con il bordo va verificato sul tubo reale. Un profilo campionato incompleto o discontinuo disattiva la dima.

## Dime dei foderi del carro

Con un carro dichiarato, **Studia una giunzione** mostra quattro opzioni distinte. I foderi alti incontrano il tratto rettilineo superiore di un piantone circolare a diametro costante. I foderi bassi incontrano il cilindro finito della scatola del movimento. Il calcolo usa gli attacchi e gli assi tridimensionali dichiarati per ciascun lato. Il riferimento alto è la verticale proiettata sulla sezione del fodero e il quarto di giro si orienta verso la sinistra della bici quando la geometria lo permette.

Si sviluppa il tratto diritto dall’attacco alla prima curva o all’altra estremità. Una curva a valle del taglio è ammessa. Se una generatrice richiede un taglio oltre il tratto rettilineo o entra nel bersaglio solo dopo l’estremo del fodero, la dima risulta incompleta e il download viene sospeso. La modifica dell’attacco si fa nel pannello del carro. Le sagome illustrative del carro dei progetti precedenti non producono queste dime.

CLI e MCP usano `seat_left_seat`, `seat_drive_seat`, `chain_left_bb` e `chain_drive_bb`. Il rapporto distingue lunghezza del tratto studiato, corda e lunghezza sviluppata dell’intero fodero. Studio, CLI e MCP esportano SVG, PDF e DXF. La distinta riporta il taglio anteriore per lato. Il CNC X/A dei foderi resta fuori dal flusso.

Dopo aver calcolato una dima del carro, aprire **Applica sgolature al modello 3D** e selezionare i foderi da tagliare. CLI e MCP accettano gli stessi identificativi nei comandi di build. Il cilindro viene sottratto solo al fodero selezionato. Il compilatore rifiuta un bersaglio che potrebbe raggiungere il percorso dopo il primo tratto rettilineo, anche se la dima locale è calcolabile. I controlli confrontano volume rimosso, superficie di taglio, inviluppo e porzioni intatte. Le prove riaprono nativo e STEP e verificano la revisione con una selezione diversa.

### Sgolature dei ponticelli diritti

In **Tubi e costruzione → Sgolature → Studia una giunzione**, il gruppo **Ponticelli** mostra i capi disponibili. Seleziona il lato, calcola la dima e scaricala in SVG, PDF o DXF. La sezione può essere tonda o ovale. La dima usa la superficie del tratto rettilineo effettivo del fodero e si ferma ai suoi limiti. Entrambi i capi usano lo stesso riferimento di orientamento. **Quote d’officina → Distinta di taglio** riporta la lunghezza del ponticello e, quando entrambi i profili sono completi, la distanza fra i tagli lungo le generatrici.

In CLI usa `bikecraft miter progetto.json seat_bridge_left --format dxf`. In MCP usa `frame_miter(joint="seat_bridge_left", output="dxf")`. Gli altri capi sono `seat_bridge_drive`, `chain_bridge_left` e `chain_bridge_drive`. Per esportare la lavorazione 3D, seleziona i capi in **Applica sgolature al modello 3D**, usa `--miter-joint` in CLI o passa `miter_joints` a `document_build` via MCP. Il piano 3D rifiuta i tagli se i loro intervalli possono sovrapporsi o raggiungere il foro passante. Rifiuta anche l’innesto se il ponticello può toccare il fodero oltre il tratto dichiarato. Se l’attacco cade su una curva, si usa il tratto circolare effettivo del fodero.

### Sgolature 3D dei ponticelli curvi

Se il ponticello è curvo, scegli un capo e premi **Calcola taglio 3D**. Studio mostra il raggio di piega e l’intervallo di profondità lungo l’asse curvo. Puoi selezionare entrambi i capi in **Applica sgolature al modello 3D**. La distinta riporta le profondità per ciascun taglio e la lunghezza sviluppata del grezzo. Le profondità si misurano sulla linea mediana del tubo a partire dal capo. La superficie curva richiede un profilo spaziale. Dime piane 1:1 e simulazione CNC X/A si applicano ai casi rettilinei.

`bikecraft miter progetto.json seat_bridge_left` e `frame_miter(joint="seat_bridge_left", output="profile")` restituiscono le tracce interne ed esterne come punti 3D. Il campo `section_parameter_deg` parte dalla direzione radiale esterna della curva, con il quarto di giro lungo la normale al suo piano. I due capi usano gli stessi riferimenti fisici. Il piano CAD verifica che i tagli stiano sul tratto selezionato del fodero, restino continui e separati dal foro e fra loro. Il controllo usa limiti conservativi e può rifiutare raggi stretti, sezioni grandi o angoli poco trasversali. Il modello risultante viene verificato per volume, inviluppo, guscio unico e presenza delle superfici di taglio dopo riapertura.

### Innesti su una curva del fodero

Lo **Studio di sgolatura** identifica la curva d’innesto e ne mostra il raggio. Il ponticello diritto mantiene le dime SVG, PDF e DXF in scala 1:1. Per il ponticello curvo il calcolo restituisce il contorno 3D. Il rapporto CLI e MCP indica `target.path_kind = "arc"` e conserva centro, normale, raggio e angolo del segmento. Nel modello CAD la superficie di taglio segue lo stesso arco.

Il calcolo controlla che il contatto attraversi la parete una sola volta. Quando l’innesto attraversa un raccordo tangente tra arco e rettilineo, Studio mostra **Raccordo rettilineo–curva del fodero**. Il rapporto CLI e MCP identifica entrambi i segmenti in `target.segments`. I contorni seguono le due superfici e il CAD sottrae un solo utensile che le comprende entrambe. Le dime restano in scala 1:1 per il ponticello diritto.

Il taglio deve restare entro i capi esterni dei tratti selezionati. Se raggiunge un secondo raccordo o una faccia terminale del fodero, sposta l’attacco su un tratto con più spazio. I controlli in SolidCraft confrontano volume e superfici del taglio dopo riapertura del nativo e dello STEP.

### Dime lato forcellino

In **Modifica carro → Forcellini e riferimenti → Superfici d’innesto per le dime** dichiarare un cilindro misurato per ciascun lato interessato. In JSON e MCP, `rear_triangle.dropouts.hoods` accetta le chiavi indipendenti `left` e `drive`. Ogni cilindro richiede `diameter_mm`, `center_x_mm`, `center_z_mm`, `inward_limit_mm` e `outward_limit_mm`. X e Z partono dal portaforcellino, avanti e in alto. I limiti partono dal piano Y dello stesso lato e sono positivi verso l’esterno su entrambi i lati. Il cilindro segue il portaforcellino durante la regolazione dello slider.

Le giunzioni `seat_left_dropout`, `seat_drive_dropout`, `chain_left_dropout` e `chain_drive_dropout` sviluppano il tratto terminale dal forcellino verso il telaio. L’export richiede un profilo continuo sul bersaglio finito, entro il tratto rettilineo. Il cilindro comune del lato assume la circonferenza completa.

Per una flangia ad arco, selezionare il fodero in **Modifica carro → Foderi e percorso → Flangia al forcellino**. In JSON, `rear_triangle.stays.<fodero>.dropout_flange` ha `cylinder` con i cinque campi metrici del cilindro, `center_angle_deg` tra −180° e +180° e `sweep_deg` maggiore di 0° e fino a 360°. L’angolo centrale è 0° in avanti e +90° in alto su entrambi i lati. Il cilindro e il settore del singolo fodero prevalgono sul cilindro comune del lato. Questo permette flange alte e basse con centri e diametri diversi.

Il rapporto `target.flange_sector` indica l’intervallo angolare rispetto al centro della flangia e l’esito del controllo. Il calcolo proietta le generatrici nel piano XZ e ricava gli estremi angolari dell’intera parete sul cilindro, anche tra campioni. `stock_start_station_range_mm` e `contact_station_range_mm` delimitano l’impronta all’estremo del fodero e al contatto con il cilindro. Si misurano lungo l’asse a partire da `target.start_mm`, verso il limite esterno su ciascun lato. Il limite assiale del contatto usa un intervallo numerico conservativo sull’intera parete. La suddivisione racchiude ciascun estremo del contatto entro 0,000002 mm di margine numerico, con ulteriore protezione contro l’arrotondamento.

Un’impronta che supera il settore, tocca il bordo laterale di uscita o esce dalla larghezza dichiarata blocca l’export e l’abbinamento delle lunghezze. Se il calcolo non riesce a delimitare l’impronta, lo stato `unresolved_footprint` sospende l’export. Le tracce della dima rimangono campionate. Il rapporto del settore usa la superficie esterna e non stima un volume di asportazione. [Esempio di flangia parziale](https://stratocycles.com/products/strato-dso-22-dropouts)

Con **Spessore radiale 3D** (campo `wall_mm`), **Genera 3D** aggiunge un corpo anulare a sezione costante. Lo spessore deve essere maggiore di zero e minore del raggio esterno. Il corpo segue centro, angolo e limiti Y del settore. Un settore di 360° genera un anello chiuso. Senza spessore resta disponibile la sola superficie di studio per le dime. Ogni flangia è esportata come corpo separato nel file nativo e nello STEP. Il modello mantiene la piastra generica. Raccordi reali, unione alla piastra, CNC e verifica delle distanze dalla flangia restano fuori dal modello.

Con una flangia 3D dichiarata e una dima valida, **Applica sgolature al modello 3D** può tagliare anche l’estremità lato forcellino. CLI e MCP accettano gli stessi identificativi delle dime nei comandi di build. Il cilindro utensile finito usa diametro e larghezza della flangia e agisce sul solo fodero. Il compilatore verifica che l’utensile resti fuori dal percorso oltre il tratto rettilineo terminale. Per due tagli sullo stesso fodero confronta gli intervalli sulla sua lunghezza sviluppata. Il calcolo del volume usa l’inviluppo pieno dell’utensile, esposto come `cutter_overlap` nel rapporto motore, e conserva il volume della flangia. Nativo e STEP riaperti verificano i corpi, il volume rimanente e le superfici dei tagli. Le dime e le quote di officina rimangono legate al progetto salvato.

## Formati di officina

- **PDF.** A4, A3 e Letter. I contorni mantengono la scala 1:1 e il PDF richiede al lettore di evitare la riscalatura. Oltre il foglio, le aree utili dei fogli si sovrappongono di 15 mm in orizzontale e in verticale. Numero di foglio, riga, colonna e croci permettono di ricomporre il profilo. Ogni foglio ha il riferimento da 100 mm. Selezionare «Dimensioni effettive» anche nella finestra di stampa.
- **DXF.** Unità dichiarate in millimetri. `OUTER` e `INNER` sono polilinee aperte sui punti campionati. `CLOCK` contiene i riferimenti di orientamento, `SCALE` il controllo da 100 mm. L’origine dello sviluppo corrisponde alla cucitura in alto e la profondità corre lungo la Y negativa. Si possono isolare i layer dei contorni nel CAD.
- **SVG.** Gli stessi punti alimentano l’anteprima e il file vettoriale con dimensioni fisiche.

Un lettore PDF indipendente ha verificato due fogli A4 della stessa dima, il riferimento da 100 mm su ciascuno e la traslazione di 171 mm fra le croci corrispondenti. SolidCraft ha riaperto il DXF in uno sketch e misurato 109,955743 mm di sviluppo. Il controllo strutturale con ezdxf 1.4.5 si è concluso con zero errori e zero correzioni. Una prova raster Poppler a 254 dpi misura le croci su entrambe le pagine: 171 mm di traslazione orizzontale, 15 mm di sovrapposizione delle aree utili e 39 mm fra i fogli A4 interi. Le prove verificano la scala dei file. Il comportamento della stampante va controllato sul foglio. [Test](../../tests/test_miter_exports.py) · [Specifica PDF](https://opensource.adobe.com/dc-acrobat-sdk-docs/standards/pdfstandards/pdf/PDF32000_2008.pdf) · [Polilinee DXF](https://help.autodesk.com/cloudhelp/2020/ENU/AutoCAD-DXF/files/GUID-748FC305-F3F2-4F74-825A-61F04D757A50.htm)

Una prova riproducibile usa Poppler per rasterizzare il riferimento su A4, A3 e Letter a 254 dpi (10 pixel/mm), e per confrontare lo sviluppo dei due contorni PDF con il righello. Per un tubo tondo da 35 mm misura 109,95599 mm contro π × 35 = 109,95574 mm; per un’ellisse 26 × 34 mm misura 94,66742 mm contro 94,66713 mm da integrazione numerica indipendente. La stessa prova controlla le unità fisiche e gli sviluppi SVG. Un test browser confronta il PDF ovale generato in Studio con CLI; MCP è confrontato con CLI sullo stesso caso. Si tratta di controlli digitali sui casi indicati, non di una misura su carta né di una verifica dell’intero contorno. [Prova indipendente](../../tests/test_miter_independent_export.py) · [Test browser](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_ux_smoke.cjs)

Per una verifica indipendente del contorno, un grezzo di prova tondo Ø35 × 1 mm incontra lo sterzo cilindrico Ø52 mm del progetto Strada. Un test legge il DXF metrico esportato e il PDF reso da Poppler, poi confronta quattro posizioni delle tracce interna ed esterna con l’intersezione analitica dei due cilindri ricavata dalle quote del progetto. Controlla anche sviluppo π × 35 mm e righello da 100 mm; quando disponibile, ezdxf riapre e controlla separatamente il DXF. Un’altra prova confronta le coordinate del CSV di attrezzaggio con formule indipendenti per asse posteriore, movimento e supporti dello sterzo. [Prove e calcolo](../../tests/test_miter_independent_cad_geometry.py)

Su macOS è disponibile anche un [controllo facoltativo della catena CUPS](../../scripts/check_cups_miter_scale.py), eseguibile dopo l’installazione e la compilazione del core:

```sh
PYTHONPATH=src .venv/bin/python scripts/check_cups_miter_scale.py
```

Richiede `cupsfilter`, il filtro macOS `cgpdftops` e Ghostscript (`gs`). Genera il PDF A4 dello studio Strada, lo passa **solo al filtro locale** senza code, driver o stampanti, quindi rasterizza il PostScript a 254 dpi. Confronta il righello nominale da 100 mm con dimensioni effettive e con il controllo negativo `fit-to-page`. In una prova il tratto scuro, inclusi i bordi, misura 1004 pixel (100,4 mm) con scala 1,000 e 946 pixel (94,6 mm) con scala 0,943. I log, le immagini raster e il JSON vengono salvati in una cartella temporanea nuova; `--output-parent` permette di scegliere una cartella esistente in cui crearla. Filtri diversi o mancanti danno errore esplicito: questi valori riguardano la catena software osservata, non una stampante reale. La misura del righello su carta rimane aperta.

Per controllare una stampante, esporta la dima PDF, stampa sul formato scelto usando **dimensioni effettive / 100%**, disattiva «adatta alla pagina» e misura il righello da 100 mm su ogni foglio con uno strumento adatto. Registra formato, stampante, impostazione di scala, strumento, lunghezza misurata e scarto rispetto a 100 mm. Per dime su più fogli allinea le croci: i 15 mm indicano la sovrapposizione delle aree utili, non dei fogli interi. In orizzontale i margini laterali di 12 mm portano a 39 mm la sovrapposizione dei fogli interi; in verticale entrano anche i margini superiore e inferiore. Controlla la sovrapposizione e le croci di allineamento; ripeti la verifica dopo ogni cambio di stampante o impostazioni. Se la misura non è adeguata alle tolleranze richieste, correggi la stampa e ripeti la misura prima dell’uso. I controlli digitali non sono una misura su carta né una qualifica dell’attrezzaggio fisico.

## Joint method cuts (#233)

The [joining method](joining.md) of a joint changes its cut. A joint without a method, or with a TIG or fillet-brazed method and a zero gap, keeps the full-contact miter above: the samples, SVG, PDF, DXF and CNC program are byte-identical to a project without `joining`.

| Method | Cut | Template |
| --- | --- | --- |
| TIG, fillet brazing | Full miter against the mating envelope grown by `gap_mm` on its radius. Every cut point lies on the host's outside surface plus the gap. | Outer and inner traces of the offset cut. |
| Lugged brazing, bonded lugs (`socket_cut` `square`, the default) | Square cut at the deepest station of the zero-gap miter (outer and inner walls, every mating tube), so the end clears the host. | One straight trace at that station and a dash-dot socket mark at the cut plus `socket_depth_mm` (layer `SOCKET` in the DXF). |
| Lugged brazing, bonded lugs (`socket_cut` `partial`) | Square at the deepest station against the main host, mitered with the gap against a second tube inside the lug. Only `down_bb_seat` has one (the seat tube in the BB lug); elsewhere the cut stays square and `partial_without_internal_target` is true. | The square part, the partial miter and the socket mark. |
| Sleeve or overlap | Square, as the lugged default. The sleeve bore is the tube's outside diameter plus twice `gap_mm`. | Straight trace and an overlap mark at the cut plus `overlap_mm`. |

The radial gap of lugs and sleeves (`gap_mm`, `adhesive_gap_mm`) is the bore clearance of the socket; it does not move the square cut. The mark is drawn at the lug mouth, where the visible tube begins: the tube is cut `socket_depth_mm` (or `overlap_mm`) longer than its visible length, as the cut list shows (#235).

### Cut profile

Every straight study reports `cut_profile`, the single resolved cut that templates, the CNC backplot, the fitted-tube CAD end cuts, the optional CAD miters, miter-edge feature placement (#225) and the cut list (#235) read:

- `joint`: the joining id (`down_bb` reads `down_bb_seat`); `method`: the effective method or `null`;
- `kind`: `miter`, `square` or `partial`; `gap_mm`; `depth_mm` and `depth_kind` (`socket` or `overlap`) for socket ends;
- `end_station_mm`: the square cut's station from the joint centre along the inward axis; `socket_mark_mm`: the mark's station; both `null` for a miter or when the zero-gap miter is incomplete;
- `cutters`: the finite solids that remove the tube end, each with `start_mm`, `end_mm`, `outside_diameters_mm` and `diameter_basis` (`project` and the other target bases, `fit_up_gap`, or `socket_square_cut` for the coaxial cylinder that makes the square cut). In `space: ground` they are placed like `target`.

The samples' `axial_mm`, the depth ranges and `solid_overlap` are those of the method's cut. Curved bridge ends keep the zero-gap miter and report no `cut_profile`.

[Tests](../../crates/bikecraft-core/src/miters/method_tests.rs): the gap cut against an independent offset cylinder, zero-gap byte equality for SVG, PDF, DXF and CNC, the lugged square cut and socket mark, the partial cut in the BB lug, the sleeve overlap mark and the fitted-tube CAD cutter.

## Feature holes and drill wraps (#230)

`frame.miter` on an assembly document with accessories or cables draws the holes the workshop drills (the rows of the workshop's `drilling.holes`: every boss and port) on the templates of their member:

- A hole goes on the template of the **nearer end** of its tube, so each hole is drawn once across the two ends of the top or down tube. Its centre is a cross, its outline is the developed wall cut: a boss is a circle of the tube hole on the round wall, a port is its resolved opening (a tilted tool or turned slot gives its true developed slot). The caption names the feature, its size or diameter, thread and tool angle.
- x is the wrap position from the template's top seam in its quarter-turn sense, the same convention as the cut; y is the axial distance from the joint origin along the inward axis. A hole across the seam is drawn on both edges. The template grows to the farthest hole, so PDF tiling, the 15 mm overlap, the registration crosses and the 100 mm print check keep working; the cut, the samples and `cut_profile` do not change.
- The report lists the drawn holes in `holes` (`id`, `wrap_mm` as [x, y], `radius_mm`, `spans_seam`, `caption`). DXF adds a `HOLES` layer with the outlines, centre crosses and ASCII captions; the SVG puts each caption under `data-feature`.
- A round template draws only holes on the same round wall. An oval or tapered member, the seat and head tubes and the BB shell have no template to draw on: `joint: "drill:<host>"` returns a **drill-only wrap** (`status: "drill_only"`) for `top_tube`, `down_tube`, `seat_tube`, `head_tube` or `bb_shell`. Its datum line is the host's start (the seat tube's top end, the end that stays open), x runs from the wall top at angle 0 in the positive angle sense along the actual section outline, and y is the distance from the datum. Holes where the section's outline length differs by more than 0.5 mm from the wrap (a tapered head tube) are listed in `skipped_holes`. Officina offers the drill wraps next to the miter templates.

[Tests](../../crates/bikecraft-core/src/feature_tests.rs): centres on round templates and on an oval 40 × 28 drill wrap measured independently to within 0.1 mm, the seam-spanning bottle boss, the tilted slot's outline against its developed opening on the DXF `HOLES` layer, PDF tiling and print check, an unchanged fish-mouth with and without holes, and the BB shell drill wrap. The drawing's hole table is described in [drawing-sheet.md](drawing-sheet.md).

## Gusset flat patterns (#244)

`frame.miter` with `joint: "gusset:<id>"` returns the [gusset's](advanced-tubing.md#gussets-244) flat pattern (`status: "flat_pattern"`): a plate's outline, or a wrap's developed rectangle, at 1:1 with no clock lines. The PDF header names the extent, the DXF outline is on the `OUTER` layer with the datum `flat pattern`, and the 100 mm print check and PDF tiling work as for the cut templates. Officina lists the patterns next to the drill wraps. [Test](../../crates/bikecraft-core/src/feature_tests.rs): the DXF outline is closed and its length and height edges measure the declared sizes within 0.001 mm.

## Limiti e verifica

L’inviluppo del bersaglio è pieno ai fini del calcolo. I fori delle facce, i giochi di montaggio e i margini di lavorazione richiedono un’analisi separata. Restano da fare le giunzioni ai forcellini, sorgenti con conicità a tratti, ovali variabili o curve, altre quote e una distinta di taglio completa. Le [quote d’officina e la distinta attuale](workshop-report.md) coprono il perimetro geometrico disponibile. Le build CAD ordinarie non applicano questi tagli. Le build con sgolature sono descritte sotto.

Un caso ortogonale con estremi noti 16 e 20 mm verifica il calcolo su cilindri. Un tubo ovale 26 × 34 mm ruotato di 35° verifica sviluppo, riferimenti e superfici di contatto con uno sterzo conico. L’integrazione indipendente misura 94,667 mm di sviluppo e verifica che il riferimento sinistro non cada a un quarto della larghezza. Una bisezione indipendente verifica un bersaglio conico e lo spessore variabile. Altre prove controllano la faccia finita dello sterzo, lo stock personalizzato, la larghezza SVG e il riferimento di stampa. La scala è verificata nel file, con controllo fisico demandato alla stampa. [Prove](../../tests/test_rust_miters.py)

## Tagli opzionali nel modello CAD

In Studio, dopo aver calcolato la dima, aprire **Applica sgolature al modello 3D**, scegliere le giunzioni e premere **Genera 3D con sgolature**. La selezione è salvata nel job e nel manifest, insieme alla revisione del progetto. Il comando ordinario **Genera 3D** continua a produrre il modello di studio senza tagli. Se Studio propone di aggiornare un modello che contiene già sgolature, mostra quante ne conserva.

Dalla CLI, ripetere `--miter-joint` con `plan`, `build`, `assembly-build` o `job-start`. In MCP, `frame_plan`, `frame_build`, `document_build`, `assembly_build` e `build_job_start` accettano `miter_joints`. Una revisione da CLI/MCP usa la selezione esplicitamente inviata. Una chiave di idempotenza già usata rifiuta una selezione diversa.

```sh
bikecraft job-start telaio.json --miter-joint top_head --miter-joint down_head --miter-joint down_bb_seat
```

Ogni estrusione sottrattiva usa l’inviluppo esterno finito dello sterzo salvato, della scatola del movimento centrale o del tratto cilindrico del piantone e ha come bersaglio il singolo tubo. With a joining method the cutters are the study's `cut_profile.cutters` instead: the envelope grown by the gap, or the coaxial square cutter of a socket end (#233). Lo sterzo salvato può essere cilindrico o conico. I diametri di prova del dialogo agiscono solo sulla dima. I tagli rifiutano profili incompleti, volume non convergente o sovrapposizioni possibili con altri tagli sullo stesso tubo. Il volume è integrato attraverso lo spessore e confrontato dopo un raffinamento numerico. La differenza tra i due passi è un indicatore di convergenza.

La verifica confronta i volumi, controlla che i corpi di accoppiamento mantengano volume e separazione e cerca sulle parti tagliate le superfici con l’asse e il raggio del bersaglio. Per i coni controlla il raggio alla posizione assiale del punto di superficie. Il controllo si ripete sui file nativo e STEP riaperti. Ai bordi tagliati l’inviluppo deve rientrare nel grezzo; gli estremi che il taglio non raggiunge devono coincidere con il grezzo entro 0,1 mm. L’offset dell’estremo tagliato tra nativo e STEP è registrato nel rapporto. L’inventario di massa segue il progetto salvato e non include i tagli opzionali del CAD. [Prove](../../tests/test_cad_miters.py)

Per la sorgente ovale, il controllo dei volumi integra l’area della parete ellittica e usa l’inviluppo della sezione ruotata. La cucitura parametrica del cilindro sottratto è orientata lontano dalla zona di contatto, senza cambiare l’inviluppo. Sul nativo e sullo STEP riaperti passano i due tagli dell’orizzontale ovale, sia a spessore costante sia variabile, e i due tagli dell’obliquo ovale a spessore variabile. Le prove con sterzo conico salvato riaprono il guscio e i tagli dell’orizzontale tondo o ovale e dell’obliquo tondo in nativo e STEP. [Prove CAD](../../tests/test_cad_miters.py)

Per simulare il percorso del centro utensile a partire da un contorno completo, usare il [backplot CNC X/A](miter-cnc.md).
