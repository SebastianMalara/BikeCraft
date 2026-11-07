# Studio di sgolatura e dima SVG

In Studio aprire **Tubi e costruzione → Sgolature → Studia una giunzione**. Scegliere l’orizzontale allo sterzo, l’obliquo allo sterzo o l’obliquo al movimento centrale. **Calcola dima** mostra i due contorni, la circonferenza sviluppata e la profondità del taglio misurata dal centro della giunzione. Lo studio usa il progetto aperto e non lo modifica.

`bikecraft miter progetto.json top_head` restituisce il rapporto JSON. Aggiungere `--svg` per esportare la dima. `--head-diameters 52 44` definisce un tronco di cono con 52 mm alla base e 44 mm alla sommità per il solo studio. In MCP si usa `frame_miter` con il documento, la giunzione e facoltativamente `head_diameters_mm`. MCP restituisce un riepilogo compatto. Con `output=svg` include il file vettoriale, con `output=profile` i punti campionati. Le quote dello sterzo nel progetto restano disponibili come impostazione di partenza.

## Geometria e scala

- Il tubo da tagliare è diritto, circolare e a diametro esterno costante. Può provenire dal catalogo o da un profilo definito nel progetto. La parete interna segue le stazioni di spessore dopo rifilo e inversione del grezzo.
- Il bersaglio è l’inviluppo esterno finito di sterzo o scatola del movimento. Lo sterzo può essere cilindrico o conico. L’intersezione viene risolta per generatrice, limitata alla lunghezza assiale del bersaglio e campionata ogni 0,5°. Il rapporto conserva punti 3D, stazioni dello spessore, riferimenti di orientamento, origine di misura e dati del grezzo.
- Nel foglio il bordo esterno è continuo e quello interno tratteggiato. Il riferimento in alto è la proiezione della verticale del telaio sulla sezione. Il quarto di giro va verso il lato sinistro. Entrambi i contorni usano la larghezza esterna π × diametro, così si leggono sullo stesso avvolgimento.
- L’SVG ha larghezza e altezza in millimetri. Stampare al 100% e misurare il riferimento da 100 mm prima di riportare il contorno sul pezzo. L’avviso di contatto con il bordo va verificato sul tubo reale. Un profilo campionato incompleto o discontinuo disattiva la dima.

## Limiti e verifica

L’inviluppo del bersaglio è pieno ai fini del calcolo. I fori delle facce, la seconda sgolatura dell’obliquo sul piantone, i giochi di montaggio e i margini di lavorazione richiedono un’analisi separata. Restano da fare giunzioni al piantone e al carro, sorgenti ovali o curve, esportazione PDF/DXF, quote dima e distinta di taglio completa. Lo STEP corrente non applica questi tagli.

Un caso ortogonale con estremi noti 16 e 20 mm verifica il calcolo su cilindri. Una bisezione indipendente verifica un bersaglio conico e lo spessore variabile. Altre prove controllano la faccia finita dello sterzo, lo stock personalizzato, la larghezza SVG e il riferimento di stampa. La scala è verificata nel file, con controllo fisico demandato alla stampa. Nessuna equivalenza con una versione di BikeCAD Pro è attestata per P50 o P51. [Prove](../../tests/test_rust_miters.py) · [Registro](bikecad-parity-ledger-v1.md) · [Documentazione pubblica di riferimento](https://www.bikecad.ca/miter_templates)
