# Curare il catalogo componenti

Il database iniziale è piccolo e verificabile: 26 record, 7 fonti. Il JSON versionabile è la fonte di verità, SQLite è una vista esportata per ricerca e query. Non conviene iniziare con uno scraping massivo di schede eterogenee.

## Livelli di affidabilità

- **Tubo circolare documentato:** diametro, lunghezza e zone di spessore trascritte dal catalogo. Il generatore supporta questa geometria; la transizione dello spessore resta un’interpolazione lineare esplicitamente assunta.
- **Dimensioni pubblicate:** dati sufficienti per una scheda o alcuni riferimenti d’installazione, non per ricostruire tutta la superficie del componente. Esempi: forcella SEIDO e manubrio Ritchey.
- **Solo metadati:** identità, fonte e informazioni disponibili; non si genera una forma esatta. Esempi iniziali: yoke BFS e disegno forcellini Paragon.
- **Proxy di progetto:** appartiene alla specifica o al generatore, non diventa un componente di marca perché gli assomiglia.

## Procedura per un nuovo componente

1. Identificare produttore, modello, variante, codice, revisione e unità. Preferire disegno tecnico o catalogo ufficiale alla descrizione di un rivenditore; una fonte commerciale va identificata come tale.
2. Registrare URL, data, pagina/revisione e impronta del file quando disponibile. Conservare il file solo se i diritti o l’uso privato lo consentono; pubblicare un link non equivale ad avere una licenza CAD.
3. Trascrivere misure e condizioni: un massimo pneumatico dipende anche da lunghezza carro, chainline, corona, cerchio e tolleranze. Non trasformare una combinazione pubblicata in una compatibilità universale.
4. Controllare le somme e le unità, rileggere il disegno. Non riempire le quote mancanti con zero. Le misure dedotte da foto vanno in un proxy separato.
5. Conservare eventuali contraddizioni. Nel record Albarda il diametro collare differisce fra pagina inglese e spagnola: è ancora irrisolto.
6. Se si acquisisce un STEP autorizzato, registrare licenza, hash, assi e riferimenti d’installazione. Solo dopo questa verifica assegnare uno stato di geometria riutilizzabile.
7. Eseguire test catalogo e build di prova, esportare un nuovo snapshot SQLite con un nuovo nome/versione.

L’agente può occuparsi di ricerca, estrazione, confronto e preparazione del record. Le dimensioni mancanti o contraddittorie restano visibili, invece di essere inventate per completare il modello.

## Yoke e forcellini

Per uno yoke servono almeno: famiglia/materiale/processo, interfaccia scatola BB, estremi dei foderi, sezioni e spessori, posizione rispetto al BB, spazio pneumatico/corona e condizioni di chainline/Q-factor. Il kit JBYPM3019 è una prima scheda; non è lo yoke della Nordest.

Per i forcellini: lato, OLD, asse/filetto, piano di appoggio mozzo, coordinate degli attacchi foderi, standard cambio e pinza, eventuale inserto e regolazione. Il record Paragon DR0079 punta al disegno: non è ancora una distinta acquistabile né una geometria certificata.

L’evoluzione utile del formato è un insieme di **interfacce con sistemi di riferimento** (`rear_axle`, `bb_axis`, `stay_socket_left`, ecc.), insieme a regole di compatibilità con condizioni. Questo permetterà a un agente di proporre una sostituzione senza confondere somiglianza visiva e accoppiamento corretto.

## Fonti del seed

- Columbus Steel Catalogue 2021, PDF fornito dall’utente, pagina PDF 14. 21 righe circolari 29’r/Zona/Cromor; varianti ovalizzate, coniche e piegate escluse da questo seed. Estremità verniciata = origine delle stazioni.
- [Nordest Albarda 3, EN](https://nordestcycles.com/en/product/albarda-3-frame) e [ES](https://nordestcycles.com/producto/cuadro-albarda-3).
- [SEIDO MGV 410](https://www.seido-components.com/products/mgv-fork).
- [Ritchey Comp Beacon](https://ritcheylogic.com/bike/handlebars/comp-beacon-handlebar).
- [Bicycle Fabrication Supply JBYPM3019](https://www.bikefabsupply.com/yokes-mtbgravel/p/jbypm3019-plate-yoke-kit-mtb-29x26275x28-tire-for-19mm-stays-any-bb-shell).
- [Paragon DR0079](https://paragonmachineworks.com/files/public-docs/DR0079.pdf).

Le masse e le quote non costituiscono approvazione del produttore. Il database non contiene né prezzi né disponibilità corrente.
