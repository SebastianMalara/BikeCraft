# Inquadratura e scala della vista

Apri **Inquadratura** sopra il disegno. **+** e **−** cambiano l’ingrandimento dal centro. Alt + rotella lo cambia intorno al puntatore. Con **Sposta vista** attivo, trascina il disegno con mouse o tocco. Quando il disegno ha il focus, usa **+**, **−**, le frecce, **0** per adattare o **Esc** per terminare lo spostamento.

**Blocca scala vista** mantiene il rapporto fra pixel CSS e millimetri del modello mentre cambi quote, proiezione, progetto o dimensioni della finestra. Ogni proiezione mantiene la propria inquadratura durante il lavoro. L’apertura di un altro progetto centra di nuovo il disegno. Il blocco resta attivo e si regola con i comandi di zoom. **Adatta** centra la proiezione e, se il blocco è attivo, fissa la nuova scala.

La percentuale è relativa all’adattamento della vista. Il valore in px/mm indica la scala della viewport di Studio. Inquadratura e blocco sono impostazioni della scheda e lasciano intatte quote, revisione e cronologia del progetto. La scala per la stampa si imposta in [Tavola in scala](drawing-sheet.md).

**Esporta disegno** usa la vista completa per SVG e **Disegno intero**. **Come in Studio** riprende la finestra di vista, compresi ingrandimento e spostamento. [Guida zoom BikeCAD](https://www.bikecad.ca/zooming) · [Guida BikeCAD](https://www.bikecad.ca/user_guide)

## Parti visibili

Apri **Parti visibili** sopra il disegno. Le spunte sono raggruppate per famiglia e disponibili per gli elementi presenti nella proiezione corrente. Per le ruote la spunta coincide con **Mostra nel disegno** nell’ispettore. In pianta, l’opzione del carro **Mostra sella e trasmissione in pianta** abilita anche i relativi controlli individuali.

Le scelte seguono il disegno mentre modifichi le quote o passi a un’altra proiezione. **Ripristina visibilità** azzera i filtri delle parti anche nelle altre proiezioni. Aprire un progetto riparte con la visibilità predefinita. Nascondere una parte conserva l’inquadratura e lascia intatti progetto e cronologia.

**Esporta disegno** include i filtri della vista in SVG e negli export raster. **Tavola in scala**, rapporti, confronto e generazione 3D usano il progetto. Alcune famiglie, come cavi e attacchi, si gestiscono insieme. Restano da coprire i livelli di dettaglio delle ruote, i preset di visibilità e profili distinti per tutte le proiezioni. [Guida alla visibilità in BikeCAD](https://bikecad.ca/display_dialog_box)

## Vista ausiliaria del carro

In **Pianta carro**, apri **Parti visibili** e attiva **Filtri separati per la pianta**. Al primo uso la pianta parte dalle spunte comuni. Le modifiche successive valgono solo in pianta e si ritrovano tornando a questa vista. Disattiva l’opzione per tornare alle spunte comuni. **Ripristina visibilità** azzera entrambi gli insiemi e l’apertura di un progetto disattiva la separazione.

Se il progetto include una trasmissione, apri **Linea catena in pianta** sotto il disegno. Le distanze della corona e del pignone attivi sono misurate dal piano mediano verso il lato trasmissione. Lo scarto è anteriore meno posteriore. I tre valori seguono la combinazione attiva e sono disponibili in Studio come riepilogo. La quotatura sovrapposta al disegno, la regolazione grafica e il confronto diretto con Pro restano aperti. [Guida alla vista ausiliaria di BikeCAD](https://www.bikecad.ca/stays_auxiliary_view)
