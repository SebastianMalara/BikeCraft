# Inquadratura e scala della vista

Apri **Inquadratura** nella barra delle viste. **+** e **−** cambiano l’ingrandimento dal centro. Sul disegno, Alt + rotella o scorrimento del trackpad cambia lo zoom intorno al puntatore. Alt + trascinamento sposta subito la vista anche da una maniglia o da un tubo. Sul touch, pizzica per lo zoom o trascina con due dita. Nell’angolo superiore del disegno un promemoria indica i gesti disponibili. Con **Sposta vista** attivo, trascina il disegno con mouse o tocco. Quando il disegno ha il focus, usa **+**, **−**, le frecce, **0** per adattare o **Esc** per terminare lo spostamento.

Gli stessi gesti e tasti funzionano nelle piante, nel disegno del ciclista, nella finestra separata e nell’anteprima della tavola. La finestra separata segue un nuovo inquadramento dalla finestra di origine. Puoi esplorare localmente la tavola mantenendo la scala impostata per la stampa.

**Blocca scala vista** mantiene il rapporto fra pixel CSS e millimetri del modello mentre cambi quote, proiezione, progetto o dimensioni della finestra. Ogni proiezione mantiene la propria inquadratura durante il lavoro. L’apertura di un altro progetto centra di nuovo il disegno. Il blocco resta attivo e si regola con i comandi di zoom. **Adatta** centra la proiezione e, se il blocco è attivo, fissa la nuova scala.

La percentuale è relativa all’adattamento della vista. Il valore in px/mm indica la scala della viewport di Studio. Inquadratura e blocco sono impostazioni della scheda e lasciano intatte quote, revisione e cronologia del progetto. La scala per la stampa si imposta in [Tavola in scala](drawing-sheet.md).

**Esporta disegno** usa la vista completa per SVG e **Disegno intero**. **Come in Studio** riprende la finestra di vista, compresi ingrandimento e spostamento. [Guida zoom BikeCAD](https://www.bikecad.ca/zooming) · [Guida BikeCAD](https://www.bikecad.ca/user_guide)

Prova browser: `node scripts/studio_zoom_pan_smoke.cjs`, con `BIKECRAFT_STUDIO_URL` impostato sull’edizione in prova. `BIKECRAFT_UX_ARTIFACTS` raccoglie le schermate di ogni gesto.

## Parti visibili

Apri **Parti visibili** nella barra delle viste. Le spunte sono raggruppate per famiglia e disponibili per gli elementi presenti nella proiezione corrente. Per le ruote la spunta coincide con **Mostra nel disegno** nell’ispettore. In pianta, l’opzione del carro **Mostra sella e trasmissione in pianta** abilita anche i relativi controlli individuali.

**Telaio e forcella** mostra i tubi e la forcella, nasconde le altre famiglie di componenti e conserva le scelte per griglia, quote, note e maniglie. Compare dove la proiezione contiene parti del telaio o della forcella. Le spunte rimangono modificabili dopo l’applicazione.

La spunta di ogni ruota la nasconde o la ripristina al livello scelto. **Dettaglio anteriore** e **Dettaglio posteriore** offrono **Completa** (pneumatico, cerchio e mozzo disegnati), **Gomma e cerchio** e **Solo pneumatico**. I controlli di dettaglio appaiono nelle viste che disegnano più del solo pneumatico. Le ruote dei progetti senza assieme usano i cerchi nominali e il riferimento del mozzo già presenti nella laterale.

Le scelte seguono il disegno mentre modifichi le quote. In pianta carro e pianta cockpit puoi attivare i filtri separati. Ogni proiezione parte dai filtri comuni al primo uso e conserva le proprie scelte quando cambi vista o torni temporaneamente ai filtri comuni. **Ripristina visibilità** riporta ai valori iniziali tutte le proiezioni, mantenendo le separazioni attive. All’apertura di un progetto Studio usa i filtri standard oppure la predefinita salvata nel browser. Nascondere una parte conserva l’inquadratura e lascia intatti progetto e cronologia.

**Esporta disegno** include i filtri della vista in SVG e negli export raster. **Tavola in scala**, rapporti, confronto e generazione 3D usano il progetto. Alcune famiglie, come cavi e attacchi, si gestiscono insieme. Le modifiche ai filtri valgono per la sessione. Puoi trasferire la configurazione con un [template di visibilità](project-templates.md#visibilità-del-disegno).

Apri **Visibilità predefinita** per salvare la configurazione corrente delle tre viste. Studio la carica all’avvio e quando apri o crei un progetto allo stesso indirizzo, nello stesso profilo del browser. **Ripristina visibilità** applica i valori standard alla sessione. **Rimuovi la predefinita** riporta le prossime aperture ai valori standard e mantiene la vista corrente. Un profilo illeggibile riporta la vista ai valori standard e puoi sostituirlo salvando di nuovo. [Guida alla visibilità in BikeCAD](https://www.bikecad.ca/display_dialog_box) · [Modalità solo pneumatico in Pro 24](https://bikecad.ca/version_24)

## Vista ausiliaria del carro

In **Pianta carro**, apri **Parti visibili** e attiva **Filtri separati per la pianta**. Per la pianta cockpit usa **Filtri separati per il cockpit**. Quest’ultima proiezione consente anche di nascondere insieme le due quote del cockpit.

Se il progetto include una trasmissione, apri **Linea catena in pianta** nella scheda Pedivelle e trasmissione. **Marcia attiva** misura le distanze dal piano mediano verso il lato trasmissione per la corona e il pignone inseriti. **Media delle linee catena** usa la media aritmetica delle distanze delle corone e quella dei pignoni. In entrambi i casi lo scarto è anteriore meno posteriore.

**Mostra quote nel disegno** aggiunge il piano mediano tratteggiato e le distanze lungo gli assi del movimento e del mozzo posteriore. Le quote restano leggibili anche con i componenti della trasmissione nascosti. L’export del disegno segue la scelta attiva. L’opzione e il riferimento restano nella scheda durante le modifiche e ripartono dai valori iniziali quando si apre un progetto.

Da CLI, `bikecraft draw progetto.json --view top --chainline active` esporta lo SVG con le quote della marcia attiva. Usa `--chainline mean` per le medie. MCP espone le stesse opzioni in `project_drawing` con `view: "top"` e `chainline: "active"` o `"mean"`. Serve una trasmissione montata. Le tavole in scala seguono le proprie impostazioni. Restano la regolazione grafica dei componenti e il confronto diretto con Pro. [Vista ausiliaria di BikeCAD](https://www.bikecad.ca/stays_auxiliary_view) · [Linee catena di BikeCAD](https://www.bikecad.ca/chainline)
