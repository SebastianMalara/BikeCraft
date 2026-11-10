# Simulazione CNC della sgolatura

In Studio aprire **Tubi e costruzione → Sgolature → Simula percorso CNC**. Scegliere la giunzione, caricare il profilo macchina JSON e calcolare il percorso. Il grafico affianca la profondità del contorno al percorso del centro utensile. Il rapporto JSON conserva configurazione, coordinate campionate, margine d’interpolazione e G-code. Il file .ngc è destinato al backplot.

```sh
bikecraft miter-cnc progetto.json top_head --machine macchina.json --format gcode
```

Il comando senza `--format gcode` restituisce il rapporto JSON. Il tool MCP `frame_miter_cnc` accetta `document`, `joint`, `machine`, l’override facoltativo `head_diameters_mm` e la seconda giunzione facoltativa `end_joint`. I tre canali usano lo stesso motore Rust.

## Profilo macchina

Usare il [profilo di esempio](../../src/bikecraft/studio_assets/miter-cnc-example.json) come punto di partenza per il backplot. I campi della tabella sono obbligatori. La sezione aggiuntiva `drill` è facoltativa.

| Campo | Convenzione |
| --- | --- |
| `dialect` | `linuxcnc_xa_v1`, assi X lineare e A rotativo continuo, coordinate assolute in G54. |
| `x_origin_mm`, `a_seam_deg` | Origine assiale della dima e angolo corrispondente alla cucitura dello sviluppo. |
| `x_direction`, `a_direction` | `1` o `-1`. X positivo segue la profondità verso l’interno del tubo con valore `1`. A positivo segue lo sviluppo dalla cucitura verso il lato positivo Y del riferimento locale della dima con valore `1`. |
| `x_range_mm`, `a_range_deg` | Coppie ordinate di coordinate ammesse nel sistema G54, comprese le coordinate oltre 360° se richieste dal giro. |
| `surface_feed_mm_min`, `x_max_mm_min`, `a_max_deg_min` | Limiti di avanzamento lineare sullo sviluppo, velocità di X e velocità di A. |
| `tool_diameter_mm` | Diametro del disco equivalente nello sviluppo. Zero restituisce la traccia nominale senza compensazione. |
| `leave_stock_mm` | Sovrametallo assiale verso il lato di scarto. |

## Classificazione: solo simulazione

Ogni programma resta di sola simulazione su tutti e tre i canali. Il motore Rust scrive come prima riga del G-code `SIMULATION ONLY - VERIFY FIXTURE AND OFFSETS`, usa nomi file `*-sim.ngc` e imposta `scope: simulation_only` in ogni rapporto: programma singolo, ciascun elemento di `programs` e `drill`. Il profilo macchina rifiuta i campi sconosciuti, quindi non può dichiarare un ambito produttivo. In Studio entrambi i pulsanti di download del G-code dichiarano la simulazione in tutte le lingue. La prova [classificazione](../../tests/test_cnc_simulation_classification.py) legge l’output reale di CLI e MCP e controlla etichette e rifiuti dei campi. Non esiste un percorso produttivo: la validazione di postprocessor e macchina richiesta dall’issue #22 resta da fare e non è dichiarata da questa prova. Prove esistenti e casi ancora aperti sono nella [scheda di qualifica](cnc-qualification.md).

## Calcolo e perimetro

Ogni programma copre un giro di 720 segmenti su un’estremità tonda. Per i foderi lo zero locale parte dall’attacco selezionato, con X lungo il tratto terminale diritto verso l’interno del fodero. Il rapporto conserva gli assi e la cucitura della dima. Una curva fuori dal tratto terminale può essere simulata con questa posa locale, con l’ingombro dell’intero tubo in rotazione da verificare. Le estremità lato forcellino usano l’inviluppo o il settore dichiarato nel progetto.

La traccia prende la profondità maggiore tra il contorno interno e quello esterno a ogni campione. La compensazione modella l’utensile come un disco sullo sviluppo della superficie esterna. Il margine del rapporto tutela l’interpolazione lineare rispetto al contorno campionato. I profili incompleti, il contatto sul bordo del bersaglio e le corse insufficienti bloccano l’export.

Il programma imposta unità metriche, modo assoluto, G54 e traiettoria esatta G61. Dopo una pausa M0, un rapido X/A raggiunge il primo punto. Ogni segmento G1 usa l’avanzamento a tempo inverso G93, limitato da sviluppo, X e A. La stima riguarda i soli tratti G1, senza accelerazioni, rapido o attese. [Riferimento LinuxCNC](https://linuxcnc.org/docs/stable/html/gcode/g-code.html#sec:G93-G94-G95-Mode)

### Entrambe le estremità

In Studio aprire **Entrambe le estremità** e scegliere il giunto opposto dello stesso tubo diritto. Il primo giunto stabilisce zero X, cucitura e versi dal profilo macchina. Il secondo zero X è spostato della distanza fra le origini delle dime, con il verso di profondità opposto. La fase A segue la stessa cucitura fisica. BikeCraft rifiuta profili sovrapposti, assi disallineati e corse insufficienti su una delle due estremità. Per l’esempio del fodero sinistro serve una corsa X che raggiunga anche il capo a circa 392 mm.

```sh
bikecraft miter-cnc progetto.json chain_left_bb --end-joint chain_left_dropout --machine macchina.json
```

Il rapporto contiene due elementi in `programs` e la distanza tra le origini in `datum_span_mm`. Selezionare **Estremità visualizzata** per scaricare il programma corrispondente. In CLI usare `--format gcode` per il primo capo e `--format end-gcode` per il secondo. Ogni file termina con M2 e ha una pausa iniziale. Per un fodero curvo calcolare separatamente i due capi, con riferimenti locali.

La simulazione delle sgolature lascia all’attrezzaggio reale offset, quota Z, mandrino, cambio utensile e riposizionamento. Restano i cicli di ingresso e uscita, gli altri dialetti macchina e le prove sul controller. Il confronto con BikeCAD Pro si basa sulla guida pubblica. [Guida CNC di BikeCAD](https://www.bikecad.ca/cnc)

### Foratura degli attacchi

Per gli attacchi salvati su un orizzontale o obliquo tondo e diritto, scegliere entrambe le estremità e caricare un profilo con `machine.drill`. In Studio il [profilo di esempio](../../src/bikecraft/studio_assets/miter-cnc-drill-example.json) è in **Entrambe le estremità**. **Coordinate di foratura** mostra X/A per foro e le quote Z comuni. **Scarica G-code di foratura** esporta il terzo file. In CLI usare il formato dedicato. Via MCP il programma e le coordinate sono in `drill`.

```sh
bikecraft miter-cnc progetto.json top_seat --end-joint top_head --machine macchina.json --format drill-gcode
```

| Campo in `drill` | Convenzione |
| --- | --- |
| `surface_z_mm` | Quota Z esterna del tubo indicizzato, in G54. |
| `retract_z_mm`, `z_range_mm` | Quota di rientro positiva rispetto alla superficie e coppia ordinata dei limiti Z in G54. |
| `depth_mm`, `feed_mm_min` | Profondità positiva dalla superficie e avanzamento lineare della discesa. |
| `tool_diameter_mm` | Diametro del cilindro usato per simulare la punta. Il valore è indipendente da quello dell’utensile delle sgolature e dalla filettatura riportata nel documento. |

Il centro e la direzione di ogni attacco sono proiettati nel riferimento del primo giunto. Il programma retrae Z prima di ogni posizionamento X/A. Il calcolo rifiuta i fori sovrapposti, quelli che intercettano un contorno campionato e le profondità fuori dai limiti geometrici di una singola parete. La punta reale, il serraggio, gli offset, il mandrino, la filettatura, i cicli macchina e il controller richiedono una verifica separata. [Movimenti G0/G1 di LinuxCNC](https://linuxcnc.org/docs/stable/html/gcode/g-code.html)

### Controllo indipendente del programma X/A

La prova [modal decoder](../../tests/test_cnc_reference_parser.py) legge l'output
reale CLI di due giunzioni e di entrambi i file di una coppia. Un piccolo
interprete di test, separato dal generatore, riconosce soltanto il sottoinsieme
esplicito prodotto qui: impostazioni, pausa, un posizionamento rapido X/A,
`G93`, movimenti `G1` con X/A/F e ripristino `G94` prima di `M2`. Ricostruisce
posizioni e tempo inverso `1/F`. I casi alterati verificano il rifiuto di
rapidi durante il taglio, modo errato, avanzamenti mancanti o invalidi, assi
ulteriori, parole duplicate e programma incompleto.

Per la foratura X/A/Z, lo stesso decoder controlla un ciclo distinto in
`G94`. Verifica la pausa iniziale, la retrazione alla Z dichiarata prima
di ogni indicizzazione X/A, la discesa solo in Z con avanzamento positivo
e la retrazione prima di `M2`. I programmi CLI effettivi vengono confrontati
con stazioni, orientamento, profondità e avanzamento calcolati separatamente
dalla fixture e dal profilo macchina. La prova copre entrambi i riferimenti
delle stazioni con il datum di foratura alle due estremità del tubo.
Le mutazioni di sequenza vengono respinte dal decoder. Le mutazioni di
quote o avanzamento che rispettano la sequenza falliscono il confronto
con i valori indipendenti. [Prova](../../tests/test_cnc_reference_parser.py)

Il decoder copre un sottoinsieme esplicito dei programmi emessi.

### Prova con LinuxCNC RS274

L’interprete autonomo di LinuxCNC 2.9.4, pacchetto Debian arm64
`1:2.9.4-2+deb13u1`, ha interpretato cinque programmi sintetici
generati dalla CLI. La prova copre due sgolature anteriori, le due
estremità del fodero sinistro e la foratura di due attacchi. Confronta
ordine e destinazioni X/Y/Z/A di 2.891 movimenti della traccia canonica
entro 0,00005 mm o gradi, la precisione di stampa della traccia. Verifica
l’arresto iniziale, la fine programma e il rifiuto di un tratto G93
senza avanzamento. Il test usa `rs274` nel percorso di sistema o
`BIKECRAFT_RS274` se impostato. [Interprete autonomo LinuxCNC](https://linuxcnc.org/docs/stable/html/code/rs274.html) · [Pacchetto Debian](https://packages.debian.org/trixie/linuxcnc-uspace)

La prova riguarda l’interpretazione in modalità batch. Accelerazioni,
utensile, attrezzaggio, controller reale e sicurezza restano da verificare.

### Limiti dichiarati sulla traccia canonica

Il controllo indipendente di test legge la traccia RS274 oltre al G-code. Per
le sgolature X/A con spostamento X non nullo confronta la velocità lineare
canonica con `|ΔX| × F` in G93, controlla i limiti X e A dichiarati e ricava un
intervallo per la velocità angolare. Per la foratura controlla solo gli assi
esplicitamente comandati, il rientro Z durante l'indicizzazione e l'avanzamento
canonico G94. La posizione fisica iniziale degli assi non comandati resta
sconosciuta. Test sintetici alterano quote, rientro e avanzamenti per verificare
che il controllo rifiuti gli scostamenti.

LinuxCNC 2.9.4 stampa la traccia canonica con quattro decimali: un intervallo
che attraversa un limite è **indeterminato**, non una misura conforme. I cinque
programmi generati dalla revisione `f4d9c4d` sono byte per byte identici a quelli
interpretati nel run Debian `ca29568` già registrato sopra. Rianalizzando quelle
tracce, le 1.440 tratte delle sgolature anteriori non attraversano i limiti
verificati; le 1.440 tratte dei due lati del fodero hanno velocità A
indeterminata per l'arrotondamento al limite. Le sette mosse di foratura sono
coerenti con le quote e il rientro dichiarati. Questa analisi riusa le tracce
archiviate e non è una nuova esecuzione RS274 né una prova macchina. Il test
RS274 ripete i controlli quando l'interprete è disponibile.

### Controllo dei callback LinuxCNC a doppia precisione

Il test facoltativo `test_linuxcnc_full_precision_xa` usa il modulo Python
`gcode` della stessa distribuzione LinuxCNC. Impostare
`BIKECRAFT_LINUXCNC_PYTHON` su un eseguibile Python con il modulo disponibile.
Il test gli passa il programma su stdin con una tabella parametri nuova e
registra destinazioni e avanzamenti canonici prima della stampa a quattro
decimali. I callback esprimono le lunghezze in pollici e gli angoli in gradi.
La prova riconverte lo scalare di avanzamento del bridge anche per A puro.
[Riferimento del bridge Python LinuxCNC 2.9.4](https://raw.githubusercontent.com/LinuxCNC/linuxcnc/v2.9.4/src/emc/rs274ngc/gcodemodule.cc)

In Debian arm64 con `1:2.9.4-2+deb13u1`, i quattro programmi X/A della CLI
hanno restituito 2.880 segmenti di taglio. I due capi del fodero risultano
entro 900 gradi/min con una tolleranza di 0,00001 gradi/min sulla
ricostruzione della velocità angolare. Il provino aggiuntivo distingue un
tratto misto con avanzamento canonico di 0,018 mm/min da una rotazione
pura di 899,5 gradi/min. Abbassando il limite della prova a 899,9
gradi/min, il tratto misto a 900 gradi/min viene respinto.
La stima usa le destinazioni interpretate, la relazione inversa al tempo
e il solo riferimento G54 con offset nullo. Accelerazioni, attrezzaggio,
utensile e controller reale restano fuori da questa prova.

### Pianificatore LinuxCNC con assi virtuali

La prova facoltativa `test_linuxcnc_virtual_planner_runs_miter_and_drill`
esegue in LinuxCNC entrambi i programmi delle estremità di un fodero
e il programma di foratura, tutti generati dalla CLI, su quattro giunti
virtuali XYZA. Ogni giunto rimanda la posizione comandata al proprio
ingresso virtuale. Il profilo non carica driver hardware e usa una tabella
parametri nuova. La prova verifica l'arresto M0 prima di qualsiasi
spostamento, l'arrivo a destinazione, i limiti dichiarati e la retrazione Z
durante l'indicizzazione X/A. Il campionatore HAL registra X, Z e A nello
stesso ciclo nominale da 1 ms, insieme a Y. La prova respinge lacune nella
traccia e righe senza esattamente X, Y, Z, A, e usa una tolleranza di 0,001 mm
sulla retrazione.

Per tutti e tre i programmi (`chain-start`, `chain-end`, `top-drill`) e per i
due rifiuti, minimo, massimo e velocità di picco di Y su **ogni campione**
della traccia HAL contigua devono essere esattamente 0: non solo nelle posizioni
iniziale, in pausa e finale. Un controllo di sensibilità manuale (programma
`G1 Y5` dopo M0) ha dato Y massimo 5 e velocità di picco 5 mm/s.
Il perimetro è il comando virtuale: il giunto Y è presente ma fermo; la prova
non dice nulla su finecorsa Y, azionamenti o macchina reale.
[Campionatore HAL](https://www.linuxcnc.org/docs/2.9/html/man/man9/sampler.9.html)

Una seconda prova carica un programma generato con un profilo che
consente una corsa X maggiore di quella del controller virtuale. Il primo
rapido supera il limite positivo del controller. La prova richiede il
messaggio di rifiuto sull'asse X e verifica la posizione dei quattro assi
al momento del rifiuto. [Limiti macchina LinuxCNC](https://linuxcnc.org/docs/html/config/ini-config.html)

Una prova distinta genera via CLI un programma di foratura con retrazione
Z a +25 mm, ammessa dal profilo dichiarato ma oltre il limite +20 mm del
controller virtuale. Dopo M0 e la ripresa, LinuxCNC rifiuta il primo rapido Z:
la traccia HAL campionata mostra X, Z e A fermi; Y è fermo nelle posizioni
iniziale, in pausa e al rifiuto, e il programma non comanda Y. Questa è una
controllo del controller virtuale alla ripresa prima del movimento richiesto;
non prova un arresto su finecorsa in movimento, un preflight del generatore né
una garanzia per altri controller o macchine.


Una prova distinta, `test_linuxcnc_virtual_planner_applies_a_nonzero_g54_offset_to_the_drill_program`,
precarica nel file parametri di LinuxCNC un offset G54 non nullo
(X 12,5 mm, Y 4 mm, Z −3,25 mm, A 7°) ed esegue il programma di foratura
generato dalla CLI senza modificarlo. Le pose attese in coordinate macchina
derivano dal decoder indipendente più l'offset e sono confrontate con la
traccia HAL (estremi e posa finale): se l'offset fosse ignorato, il test
fallirebbe, come verificato escludendolo dal testimone. Il controller riporta
inoltre `g5x_index` 1 e l'offset configurato. Y, mai comandato, resta a 0
in ogni campione. La prova riguarda solo l'applicazione dell'offset nel
pianificatore virtuale: il programma resta di sola simulazione e non dice
nulla su offset di officina, attrezzaggio o macchina reale.

Il test statico `test_real_cli_programs_never_command_y_and_decoders_reject_it`
non richiede simulatore né controller. Genera via CLI i programmi `gcode`,
`end-gcode` e `drill-gcode`, verifica che nessuna parola Y compaia e che i
decodificatori indipendenti rifiutino una parola Y aggiunta a ciascun blocco
G0/G1. Prova solo il contratto del postprocessor su X/Z/A; non prova il
rifiuto di Y da parte di un controller né i limiti Y della macchina.

Eseguire in un container Docker dedicato, senza device aggiunti e senza
esporre il controller. Esempio provato su Debian 13 arm64:

```sh
container=bikecraft-linuxcnc-study
scratch=$(mktemp -d)
docker run --rm -d --name "$container" --shm-size=128m debian:13-slim sleep 900
docker exec "$container" sh -ec '
  apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends linuxcnc-uspace=1:2.9.4-2+deb13u1
  chmod u-s /usr/bin/rtapi_app
'
printf '#!/bin/sh\nexec docker exec -i %s runuser -u nobody -- python3 "$@"\n' "$container" > "$scratch/linuxcnc-python"
chmod +x "$scratch/linuxcnc-python"
BIKECRAFT_LINUXCNC_SIMULATOR="$scratch/linuxcnc-python" python -m pytest -q tests/test_cnc_reference_parser.py -k virtual_planner
docker stop "$container"
```

Il tempo reale dipende dall'ambiente di simulazione. Velocità e posizioni
sono misurate sul comando virtuale, con le accelerazioni dichiarate nel
provino. Restano da verificare macchina reale, utensile, fissaggio e offset
di officina. Gli output BikeCraft rimangono marcati come simulazione.
