# R2 · Sella e reggisella

Incremento funzionale della seconda tappa, 6 novembre 2026. Parti generiche di studio, senza riferimento a un prodotto commerciale. BC-006 e BC-016 restano parziali.

## Percorso e modello

In Studio si apre **Sella** e si aggiunge l’assieme. I controlli principali governano esposizione, setback, inclinazione e scorrimento. Le quote del componente e l’inserimento sono in dettagli apribili. La variante telescopica espone corsa e compressione. Selezione nel disegno e controlli condividono lo stesso documento; un errore conserva l’ultima geometria valida e i valori da correggere.

Il documento `assembly_version:1` accetta `seating:null` oppure i parametri di `SeatingSpec`. I file senza campo restano apribili. `assembly.seating` accetta `{document, changes?}` e aggiunge il gruppo anche a un telaio semplice, creando le ruote generiche necessarie all’assieme. Gli edit successivi passano da `project.geometry` con `seating_changes`, oppure dalla stessa operazione di montaggio.

Esempio CLI, da eseguire con il core nativo compilato:

```sh
bikecraft seating progetto.json --changes '{"post_kind":"dropper","dropper_travel_mm":150}' > con-sella.json
bikecraft seating con-sella.json --changes '{"dropper_compression_mm":150}' > sella-abbassata.json
bikecraft assembly-solve sella-abbassata.json
```

MCP espone `assembly_seating` con documento, parti risolte e metriche; `core_execute` espone anche l’envelope completo. Il disegno SVG e il CAD consumano le primitive risolte dal medesimo core Rust, compilato nativamente o in WASM per Studio.

## Convenzioni geometriche

- Coordinate del telaio: origine BB, X avanti, Y trasversale, Z in alto. Le quote sella non includono la rotazione dell’assetto a terra.
- Il reggisella segue la tangente superiore del percorso del piantone. La lunghezza inserita parte dall’estremità superiore del tubo e va verso il basso lungo quella retta.
- `exposed_length_mm` è la distanza lungo l’asse dal tubo al riferimento del morsetto prima del setback, a completa estensione. La compressione la riduce lungo lo stesso asse. `total_length_mm` somma inserimento ed esposizione: è una lunghezza geometrica di studio, senza attuatore o dettagli costruttivi.
- `post_setback_mm` sposta il morsetto orizzontalmente verso il retro. `saddle_fore_aft_mm` sposta la sella lungo il proprio asse inclinato, positivo verso il naso. L’inclinazione positiva alza il naso.
- Il riferimento sella è il punto superiore della sezione centrale della scocca. `saddle_height_mm` è la distanza diretta BB–riferimento; `saddle_vertical_mm` è la coordinata Z; `saddle_setback_mm` è l’opposto della coordinata X. Non è un riferimento anatomico né un punto selezionabile del profilo reale.
- `rail_to_top_mm` colloca la superficie superiore rispetto al datum del morsetto lungo la normale della sella. Rail e collegamenti al morsetto sono aste schematiche; le loro superfici di accoppiamento non sono modellate.

## Validazione e limiti

Inserimento inferiore al minimo dichiarato, compressione oltre corsa e corsa che lascia meno di 10 mm di esposizione sono rifiutati. Questi 10 mm sono un limite del modello generico, non un dato vendor. Un reggisella rigido richiede corsa e compressione nulle.

La profondità libera `free_insertion_depth_mm` è opzionale e deve essere misurata lungo la linea di inserimento. Il confronto restituisce `unknown`, `fits` o `exceeds`: `fits` significa soltanto che l’inserimento richiesto non supera il dato fornito. Non controlla curve, viti, cavi, attuatori, tolleranze o tenuta del morsetto. Il diametro interno nominale calcolato dalle pareti del tubo è informativo: non certifica il diametro di montaggio.

Reggisella e connessione del setback sono cilindri. La scocca della sella usa 49 sezioni trasversali ellittiche: coda larga e leggermente rialzata, restringimento centrale e naso sottile. Lunghezza, massima larghezza e massimo spessore di sezione rispettano i parametri; l’altezza totale può includere anche il rialzo della coda. Il riferimento superiore della sezione centrale rimane invariato rispetto alla prima versione. Una coppia di rail ha un tratto orizzontale di serraggio e raccordi curvi approssimati da aste cilindriche, simmetrici e collegati alla scocca. La nuova sella generica parte da 24 mm di spessore massimo; i valori espliciti dei documenti esistenti, inclusi i 40 mm precedenti, vengono conservati. I tre esempi gravel aggiornati scelgono esplicitamente 24 mm.

Viste e CAD consumano le stesse sezioni risolte e gli stessi rail, senza una sagoma decorativa separata. Le sezioni sono interpolate con cubiche che preservano forma ed estremi. Il loft CAD ha estremità chiuse piane; il controllo dell’ingombro rispetto alle sezioni usa 0,5 mm per la scocca e 0,1 mm per le aste. Questo confronto non misura l’errore sull’intera superficie. Il modello rimane generico: collare dettagliato, superfici di contatto, interferenze, carichi, comfort e compatibilità meccanica restano fuori da questo incremento. A completa compressione il tratto telescopico di lunghezza nulla non produce un solido degenere. La forma aggiornata è identificata dalla versione generatrice `seating:rust-0.3.0` (`legacy-python-0.3.0` nel riferimento); i parametri dei documenti esistenti restano leggibili.


## Verifica

Le prove coprono asse del piantone piegato, movimento lungo la corsa, convenzioni di altezza e setback, stato della profondità, rigetto di input impossibili, conservazione del telaio, normalizzazione e riapertura. Il confronto fra Python, Rust nativo e WASM verifica la coerenza interna; non dimostra parità BikeCAD.

Per la GUI si applica la [UX-SOP](studio-ux.md): gruppo dedicato, dettagli progressivi, campi dropper condizionali, icona con testo, errori recuperabili, tastiera, layout stretto e persistenza. Risultati effettivamente eseguiti e limiti vengono registrati nella PR e nel [parity report](bikecad-parity-report.md).

Prove finali locali: **357 test Python** con Rust nativo, MCP reale, SolidCraft e percorso HTTP editor–STEP; **21 test Rust**, formattazione e lint; **32 casi WASM e 20 anteprime** contro i riferimenti nativo/Python. Le prove CAD includono sella inclinata, dropper completamente compresso e un inviluppo estremo 499 × 31 × 149 mm a 44°. STEP riaperto e misurato; corpi chiusi e ingombri verificati con le tolleranze dichiarate sopra.

Chrome ha superato percorso sella, errori, ripristino, salvataggio/riapertura, tastiera, desktop, 390 px e reflow a 720 × 500. Lo scenario offline aggiunge e modifica la sella senza richieste HTTP dopo il caricamento. Il reflow è una prova equivalente di spazio disponibile: zoom browser reale al 200% e screen reader non sono stati verificati.

La fixture [gravel-seating.json](../../examples/gravel-seating.json) apre l’assieme generico completo delle famiglie disponibili. `document.normalize` e `document.compare` restano operazioni per documenti telaio; non confrontano assiemi. La lettura/scrittura degli assiemi usa `load_project` e le operazioni `assembly.*`.

## Gap rispetto a BikeCAD

BikeCAD permette riferimento sella configurabile, altezza pilotante e posizione XY. Qui altezza e posizione sono derivate e il riferimento è fisso. Manichino, contatti mani/piedi, formule fit, seatmast, preset commerciali e geometria dettagliata restano aperti. Nessuna nuova equivalenza Pro è dichiarata. [Altezza](https://www.bikecad.ca/saddle_height) · [Riferimento](https://www.bikecad.ca/saddle_reference_point) · [Posizionamento](https://www.bikecad.ca/saddle_position).

La revisione del generatore 0.3.0 è inclusa nella suite finale di 413 test Python con CAD/HTTP/MCP, 22 Rust e 52 casi WASM/47 anteprime. Il controllo visivo usa il disegno effettivo dello Studio, in laterale e dall’alto; la riapertura nativa/STEP comprende anche il profilo finale. I limiti rispetto a componenti commerciali e fit rimangono invariati.
