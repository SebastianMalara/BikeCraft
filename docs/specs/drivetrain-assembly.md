# Trasmissione generica parametrica

Incremento R2 di BC-014: corone e cassetta configurabili, pedivelle e pedali generici, rapporti e linee catena. Lo schema `drivetrain` è facoltativo nell’assieme v1; i documenti precedenti rimangono leggibili. La funzione non completa l’issue #14: deragliatori, catena articolata, cinghia, freni, slider e distanze di compatibilità restano da implementare e verificare.

## Parametri e riferimenti

`chainrings` contiene da una a tre corone e `cassette` da uno a quattordici pignoni. Ogni voce conserva `teeth`, `chainline_mm` e `thickness_mm`; l’ordine inserito è significativo e non viene riordinato automaticamente. `selected_chainring` e `selected_cog` sono indici a partire da zero. Il limite della lista è una scelta del generatore, non una dichiarazione su uno standard commerciale.

Il sistema telaio ha BB all’origine, X avanti, Y a sinistra del ciclista e Z in alto. Il lato trasmissione è −Y: una linea catena positiva `c` pone la corona a `[0, −c, 0]` e il pignone al centro dell’asse posteriore più `[0, −c, 0]`. Cambiare la geometria che muove l’asse posteriore muove la cassetta. Questo non equivale a modellare un forcellino scorrevole, ancora assente.

`crank_length_mm` misura BB–asse pedale. `q_factor_mm` separa le facce esterne di montaggio dei pedali, a Y = ±Q/2; non comprende l’intera larghezza delle piattaforme. La fase delle pedivelle è esplicita, le due posizioni sono opposte di 180°. Dimensioni di bracci, perno e piattaforme sono regolabili. La lunghezza del perno è una stima derivata dalla distanza fra i centri dei bracci, così da collegarli nel modello; non descrive una specifica guarnitura o le sue battute sui cuscinetti. Non vengono verificati cuscinetti, filettature, tacchette, BCD, innesti o interfacce di marca. Le piattaforme sono solidi di studio, non una simulazione del piede o della rotazione del pedale.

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

La linea catena selezionata usa i due elementi effettivamente scelti; quella media è la media aritmetica dei piani dichiarati di ciascun gruppo. L’offset firmato è `linea anteriore − linea posteriore`, in mm. Le definizioni sono dichiarate per evitare di confondere la linea media di una doppia con il piano della singola corona. [BikeCAD: chainline](https://www.bikecad.ca/chainline) · [BikeCAD: rapporti](https://www.bikecad.ca/gearing_data), consultati il 6 novembre 2026.

## Lunghezza ideale e limiti

Solo per piani selezionati coincidenti e tangenti geometricamente definite, il modello può fornire la lunghezza continua di un anello ideale attorno a due circonferenze primitive. Con distanza fra centri `C` e raggi `r₁`, `r₂`:

```text
L = 2 sqrt(C² − (r₁−r₂)²) + π(r₁+r₂)
    + 2(r₁−r₂) asin((r₁−r₂)/C)
```

Questa misura non dimensiona una catena reale: mancano articolazioni discrete, pulegge, gabbia, tensionamento, maglie aggiuntive e condizioni del produttore. Non è una lunghezza cinghia. Con linee catena diverse il valore è sconosciuto (`null`), non una falsa soluzione planare. Il metodo BikeCAD documentato include anche il percorso del deragliatore e la gestione delle maglie: non si dichiara equivalenza. [BikeCAD: catena e cinghia](https://www.bikecad.ca/chain_or_belt_drive).

## Canali e UX

`assembly.drivetrain` monta o modifica il componente; `project.geometry` accetta `drivetrain_changes` nella stessa transazione degli altri componenti. Gli errori conservano la revisione precedente; il blocco telaio permette una modifica della trasmissione che non cambia il telaio. CLI e MCP usano il core nativo; Studio usa lo stesso dominio in WASM. Salvare il JSON conserva parametri e selezione della marcia.

Nel gruppo «Trasmissione» i comandi principali governano marcia, lunghezza pedivelle, Q-factor e cadenza. Corone, cassetta, dimensioni costruttive e tabella completa dei rapporti si aprono su richiesta. Lo stato non valido e il recupero restano raggiungibili; annulla/ripristina e salvataggio seguono le regole generali dello Studio.

## Prove richieste e stato

La consegna deve dimostrare: riferimenti e fasi con testimoni indipendenti; sviluppo/rapporti su valori noti; spostamento della cassetta con l’asse; conservazione dei file precedenti e rifiuto atomico di input invalidi; coerenza Python/nativo/WASM; SVG e CAD con posizioni e dimensioni comuni; riapertura nativa/STEP; uso desktop/mobile, tastiera, errori e salvataggio. L’esito viene registrato nel parity report dopo l’esecuzione. Nessun nuovo confronto numerico diretto con BikeCAD è ancora disponibile.


### Uso da CLI e MCP

```text
bikecraft drivetrain progetto.json
bikecraft drivetrain progetto.json --changes '{"selected_chainring":1,"selected_cog":8,"crank_phase_deg":37}'
```

La CLI restituisce il documento JSON aggiornato. Il tool MCP `assembly_drivetrain(document, changes?)` aggiunge anche i dati risolti. Lo strumento `core_execute` espone l’operazione versionata `assembly.drivetrain`; `assembly.solve` risolve poi l’assieme completo. [Esempio](../../examples/gravel-drivetrain.json).
