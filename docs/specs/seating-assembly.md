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
- Il riferimento sella parte dal punto superiore della sezione centrale della scocca. Gli offset locali `saddle_reference_offset_x_mm` e `saddle_reference_offset_z_mm` lo spostano lungo punta e normale alla sella senza muovere la scocca. `saddle_height_mm` è la distanza diretta BB–riferimento; `saddle_vertical_mm` è la coordinata Z; `saddle_setback_mm` è l’opposto della coordinata X. Sono misure della posa corrente.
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

## Quote pilotanti persistenti

### Riferimento sella indipendente

In **Sella → Riferimento sella indipendente** si può dichiarare un'origine
XYZ in millimetri dal movimento centrale e un asse XZ rivolto verso l'alto.
Gli assi sono quelli del telaio. L'esposizione e gli offset sella determinano
la posa rispetto a tale riferimento; esso non segue i cambi del piantone.
Applicarlo disattiva le quote pilotanti della sella. Il comando di ripristino
torna al riferimento del piantone.

Il campo facoltativo salvato nell'assieme è
`seating.independent_fit_datum`, per esempio
`{"origin_mm":[50,30,600],"axis":[-0.5,0,1]}`. L'asse è normalizzato nel
calcolo. L'origine è limitata a ±10000 mm, Y dell'asse deve essere zero e Z
positivo. CLI `seating --changes` e MCP `assembly_seating` accettano lo stesso
oggetto; `null` ripristina il comportamento precedente. Un datum indipendente
e un `position_control` attivo sono incompatibili e la modifica è atomica.
Il [documento di esempio](../../examples/independent-seat-fit-study.json)
si salva e riapre come assieme esistente, senza alterare il telaio.

Il riferimento è uno studio di posizione, non un montaggio: SVG e CAD omettono
il reggisella, il foro nominale e la lunghezza totale del reggisella sono `null` e l'esito di inserimento è
`unavailable`, anche se il documento conserva quote precedenti. La sella e le
guide restano proxy di studio. Non è una verifica di montaggio, spazio o
resistenza. Una massa del reggisella già dichiarata resta salvata come
componente orfano ed è esclusa dai totali mentre il riferimento è indipendente.
Il tubo piantone del telaio rimane fisicamente presente: questo
incremento non costituisce ancora un telaio beam senza piantone.

In **Sella → Quote pilotanti e riferimento**, scegliere come impostare la posizione. Il cambio di modalità parte dalla posa corrente a piena estensione; è poi possibile cambiare il target. Assenza di `position_control` mantiene la modalità manuale dei documenti esistenti. Gli obiettivi, espressi in mm dal BB, si salvano con il progetto:

| `position_control` | Quote impostate e risolte |
|---|---|
| `{"mode":"height","height_mm":740}` | Mantiene la distanza diretta BB–riferimento regolando l’esposizione; l’angolo corda resta un controllo del telaio. |
| `{"mode":"saddle_xy","x_mm":-230,"z_mm":720}` | Mantiene il riferimento sella, derivando angolo corda del piantone ed esposizione. X avanti, Z alto. |
| `{"mode":"clamp_xy","x_mm":-215,"z_mm":680}` | Mantiene il morsetto, derivando angolo corda ed esposizione. Lo scorrimento sulle guide muove la sella senza spostare il morsetto. |

Tutti i target sono riferiti al reggisella esteso. Le coordinate `extended_saddle_reference` e `extended_clamp` permettono di leggerli anche a reggisella compresso. Blocchi già attivi, quote concorrenti, corsa incompatibile e soluzioni impossibili sono rifiutati nella stessa transazione. I target persistenti vengono verificati alla risoluzione dell’assieme. La tangente superiore governa la posa; la quota angolare salvata dal telaio è la corda BB–sommità.

In MCP chiamare `assembly_seating` con il documento e `changes.position_control`, oppure `project_geometry` con `seating_changes` per modifiche di sella e telaio insieme. In CLI usare `seating --changes` con lo stesso oggetto. Il valore `null` in una modifica cancella il target e conserva la posa, salvo altri cambi richiesti esplicitamente.

## Gap rispetto a BikeCAD

Nella 20.1 sono state osservate le tre voci di selezione nel pannello **Dimensioni primarie**. La documentazione Pro descrive altezza e angolo del reggisella e modi XY sella/morsetto. BikeCraft usa X/Z del telaio, misura di default dal centro superiore della propria scocca, e nel modo altezza conserva la corda del piantone. L’angolo di corda non coincide necessariamente con la tangente del reggisella su un tubo curvo. Non è stato eseguito un confronto numerico con input equivalenti per questi modi. Il [fit assistito](fit-advisor.md) applica quote ricavate da formule affini alla sella e al cockpit. Lo [studio di postura](rider-study.md) usa l’appoggio della sella corrente. Anatomia completa, seatmast, preset commerciali e geometria dettagliata restano aperti. [Altezza](https://www.bikecad.ca/saddle_height) · [Riferimento](https://www.bikecad.ca/saddle_reference_point) · [Posizionamento](https://www.bikecad.ca/saddle_position).

La revisione del generatore 0.3.0 è inclusa nella suite finale di 413 test Python con CAD/HTTP/MCP, 22 Rust e 52 casi WASM/47 anteprime. Il controllo visivo usa il disegno effettivo dello Studio, in laterale e dall’alto; la riapertura nativa/STEP comprende anche il profilo finale. I limiti rispetto a componenti commerciali e fit rimangono invariati.
