# Borsa nel triangolo e carico sulla piattaforma

In **Tubi e costruzione → Attacchi e accessori → Borse e carichi**, configura la borsa oppure il carico. Entrambi gli ingombri sono selezionabili nelle viste laterale e in pianta. L’editor del carico si attiva quando il progetto ha un portapacchi posteriore.

## Borsa nel triangolo

La sagoma automatica arretra dai quattro lati del riferimento formato da movimento centrale, giunzioni allo sterzo e innesto dell’orizzontale sul piantone. Ogni lato usa il raggio esterno nominale o l’ingombro della sezione sagomata, più il margine impostato. La sagoma si rigenera quando cambia il telaio. Il piantone curvo e le sezioni variabili vengono verificati separatamente dalla generazione del contorno.

Per una borsa già definita, si può usare un poligono convesso da 3 a 12 vertici in coordinate del telaio `[X,Z]` rispetto al movimento centrale. Il contorno si estrude simmetricamente a sinistra e a destra. Gli spostamenti avanti e in alto si applicano a entrambe le modalità. Il rapporto segnala anche una sagoma che esce dal riferimento del triangolo.

Il controllo copre obliquo, orizzontale, sterzo, piantone e borracce generiche presenti. Per i cilindri rettilinei il modello usa la distanza firmata al cilindro finito e suddivide il volume della borsa. Sui tubi curvi o sagomati usa punti di riscontro sulle sezioni e un limite conservativo derivato dall’arco di centrolinea e dagli ingombri delle sezioni. I due approcci possono restituire intervalli di ampiezza diversa. Un intervallo interamente positivo indica separazione, uno interamente negativo indica sovrapposizione. Un intervallo che contiene zero lascia il risultato indeterminato.

## Carico sul portapacchi

Il carico è un parallelepipedo rigido appoggiato alla piattaforma, con quote locali di lunghezza, larghezza, altezza e spostamento. Segue posizione e inclinazione del portapacchi. Il rapporto indica la frazione della base sopra la piattaforma e distingue appoggio completo, sbalzo e base fuori dalla piattaforma. Controlla anche la luce da gomma e guscio del parafango posteriore. La frazione di base è un dato geometrico di studio.

## Borse laterali

Configura il lato sinistro, il lato destro o entrambi. Ogni borsa ha un ingombro rigido con lunghezza, profondità laterale e altezza. La faccia interna si quota dal bordo della piattaforma, l’abbassamento dal piano superiore e lo spostamento longitudinale dal centro. Una distanza negativa dal bordo sposta la faccia interna verso la ruota. La borsa segue posizione e orientamento del portapacchi. In Studio si possono copiare le misure dall’altro lato e poi modificare le due borse indipendentemente.

Il rapporto verifica gomma, guscio del parafango e carico sulla piattaforma quando presente. Se c’è una scarpa configurata sullo stesso lato, BikeCraft trasla il suo ingombro rigido per un giro di pedale, con inclinazione e rotazione della scarpa costanti nel telaio. Le pose partono da 24 e si raffinano fino a 96 quando l’esito è incerto. La lunghezza d’arco fra le pose permette di limitare la luce anche tra i campioni. Una sovrapposizione include una posa che la dimostra, riferita alla fase della pedivella destra. In assenza della scarpa del lato selezionato, questa verifica è indicata come non valutata.

SolidCraft e STEP includono borsa nel triangolo, carico sulla piattaforma e borse laterali configurate come solidi di ingombro distinti. Restano aperti deformazione del tessuto, fissaggi, accessibilità, movimento reale di caviglia e piede, contatto con sella e resistenza strutturale. I dati di massa e baricentro si dichiarano separatamente.

Via CLI, `bikecraft cargo progetto.json --changes '{"frame_bag":{"width_mm":68}}'`. Il tool MCP `assembly_cargo` accetta `document` e `changes`. Le chiavi `frame_bag`, `rack_load`, `pannier_left` e `pannier_right` aggiornano la rispettiva parte. Le borse laterali usano anche `rail_gap_mm` e `drop_mm`. `outline_mm: null` ripristina la sagoma automatica. Il valore `null` rimuove la parte o, a livello di `changes`, tutti gli ingombri. Rimuovere carico e borse laterali prima di rimuovere il portapacchi.

P34 resta parziale. La guida pubblica BikeCAD descrive un caso distinto di verifica del volume esterno di una valigia da viaggio. Il registro dei confronti diretti resta a **1/90**. [Prove](../../tests/test_cargo.py) · [Guida BikeCAD sulle valigie](https://www.bikecad.ca/boxes) · [Registro](bikecad-parity-ledger-v1.md)

### Area della sagoma automatica

Per una borsa con contorno automatico, `area_percent` è facoltativo e va da
1 a 100. Il riferimento è l’area laterale della sagoma generata **dopo** il
margine rispetto al telaio. Il motore riduce il contorno con un fattore
lineare pari alla radice quadrata della frazione, attorno alla media dei
vertici. Larghezza e spostamenti restano indipendenti. Per esempio,
`area_percent: 75` genera il 75% di quell’area, non il 75% di ciascuna
dimensione. Impostare `null` ripristina la sagoma automatica intera.

Studio mostra il campo in **Posizione e sagoma** e lo disattiva quando si
usa una sagoma personalizzata. Il rapporto fornisce `side_area_mm2`,
`available_side_area_mm2` e `generated_side_area_percent`; per una
sagoma personalizzata gli ultimi due valori non sono disponibili. Il
controllo di posizione e interferenze resta separato. L’area descrive
il contorno nominale e non misura un volume o una borsa commerciale.

### Riferimento commerciale Kicking Donkey Standard

La scheda **Frame Bag Standard** collega un PDF di una pagina e
mostra una tabella PNG. Per Half Frame Adventure XS entrambe le
figure indicano le cifre `0.39` e `0.08`. Il PDF non esplicita l’unità
e la didascalia della PNG indica centimetri. La lettura di quelle
cifre come metri sarebbe un’interpretazione. Le figure non
forniscono larghezza, contorno completamente quotato o tolleranze.
Le fonti sono identificabili dalle impronte del PDF
`da1a337160cfacc0763fef3da6875c7b00a39c01344ab13cdaad83be27421c7b`
e della PNG
`896c10f3f6e4b798be27d3ff88040819bac74fabeb631c03b91949d345e39c34`.
[Prodotto](https://kickingdonkeybags.com/shop/frame-bag-standard/) ·
[PDF](https://kickingdonkeybags.com/wp-content/uploads/2022/11/framebag-kicking-standard-misure.pdf) ·
[Tabella PNG](https://kickingdonkeybags.com/wp-content/uploads/2022/04/Tabella-misure.png)

La linea Standard è distinta dalle borse su misura. Per la borsa
personalizzata al 75–80% servono le quote e la sagoma del campione
o della dima concordata con il produttore, oltre alla convenzione di
area del telaio. [Borse su misura](https://kickingdonkeybags.com/borsa-telaio-su-misura/)

### Sagoma salvata in scala 1:1

Dopo aver salvato la borsa, **Borse e carichi → Scarica sagoma SVG 1:1**
esporta il contorno risolto, inclusi gli spostamenti. Il file usa millimetri
sia nelle dimensioni fisiche sia nelle coordinate SVG, mostra l'origine BB,
la larghezza laterale Y e un segmento di controllo da 100 mm. In stampa
selezionare il 100% e misurare il segmento. Una sagoma più grande del foglio
richiede carta più grande o un programma di stampa a mosaico. Il file è
l'ingombro nominale e serve a rilevare e confrontare le misure della borsa.

Lo stesso export è disponibile con
`bikecraft frame-bag-template progetto.json > sagoma.svg` e con il tool
MCP `frame_bag_template`. Il documento resta invariato.

La stessa sagoma è disponibile anche come **PDF 1:1** vettoriale: una pagina
personalizzata fino a 2000 mm per lato, con lo stesso contorno SVG e riferimento
da 100 mm. Stampare a dimensioni effettive e misurare il riferimento; per
stampanti A4 scegliere l'impaginazione descritta qui sotto. Se il limite
della pagina unica viene superato, usare i fogli A4 o esportare l'SVG. Sono dimensioni nominali della borsa, non una
misurazione fisica né una verifica della stampa su carta.

Da terminale usare `bikecraft frame-bag-template progetto.json --format pdf > sagoma.pdf`;
in MCP usare `frame_bag_template_pdf`. L'esportazione non modifica il progetto.

Per una stampante A4, in Studio seleziona **Fogli A4 da unire** nel formato
PDF. Le pagine sono numerate per riga e colonna, con un margine da 12 mm
intorno al disegno e 10 mm di sovrapposizione. Stampa al 100% e misura
il segmento da 100 mm su ogni foglio. Rifila i margini che coprono
l'area utile e fai coincidere le croci dei fogli adiacenti. L'impaginazione
si ferma a 20 fogli. Oltre questo limite puoi usare il PDF a pagina unica,
nei suoi limiti di dimensione, oppure l'SVG.

Da terminale usa `bikecraft frame-bag-template progetto.json --format pdf-a4`.
Nel tool MCP `frame_bag_template_pdf` passa `paper: "a4"` per ottenere anche
numero di fogli, righe, colonne e sovrapposizione. L'opzione predefinita
rimane la pagina unica.
