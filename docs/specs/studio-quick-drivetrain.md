# Trasmissione sotto il disegno

Il blocco **Trasmissione** mostra corona e pignone correnti con cursori
orizzontali, denti e rapporto. Con una sola corona il cursore è disabilitato e
l'etichetta indica 1×. Se non esiste una trasmissione si può aggiungerla o
applicare direttamente un preset. **Regolazioni avanzate** apre il pannello
esistente.

Il dettaglio **Preset generici** presenta i denti di corone e cassetta per
1× gravel, 1× MTB e 2× strada prima della conferma. L'applicazione usa un'unica
transazione annullabile, limita la selezione alle marce disponibili e conserva
le altre impostazioni della trasmissione. Le linee catena e gli spessori delle
righe esistenti restano quando possibile; nuove righe usano posizioni assunte
non sovrapposte. Cambiando il numero di denti si rimuovono diametro esterno e
teste bullone della riga precedente, perché non descrivono il nuovo componente.
Se una configurazione non consente le nuove righe, il progetto resta invariato
e si può rivedere la trasmissione avanzata. Le dentature sono generiche e non
attestano prodotti, cambiata o compatibilità.

La prova `scripts/studio_quick_drivetrain_smoke.cjs` copre preset e anteprima,
selezione marcia da tastiera, annulla/ripeti, salvataggio e riapertura, errore e
recupero su desktop, 390 px e zoom Chrome 200%. Screen reader da verificare.
