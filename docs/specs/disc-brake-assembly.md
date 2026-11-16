# Freni dell’assieme

## Freni a disco

**Ruote e freni → Freni**, con **Disco** come tipo, permette di aggiungere, configurare e rimuovere il freno anteriore e quello posteriore indipendentemente. I controlli primari sono diametro del rotore, angolo pinza, famiglia di attacco e presenza di un adattatore di studio. Il dettaglio **Quote disco e attacco** raccoglie spessore, larghezza della pista e posizione del disco e dell’attacco. La selezione dal disegno apre il freno corrispondente. Le due viste 2D e la build SolidCraft/STEP usano le stesse primitive.

## Riferimenti e ingombri

Le quote laterali crescono verso l’interno a partire dalla battuta sinistra nominale del mozzo. Il piano del disco si trova a `hub_old_mm / 2 - rotor_inset_mm` nel riferimento del telaio. La pista è un anello di raggio esterno pari alla metà del diametro e raggio interno ridotto della larghezza della pista. La pinza è rappresentata da due fianchi separati, un ponte esterno e due orecchie di fissaggio che raggiungono l’attacco.

**Posa automatica (issue #121).** `caliper_angle_deg: null`, predefinito per nuove pinze, segue la direzione del fodero sinistro risolto della forcella (il corpo inferiore nelle forcelle telescopiche, anche in compressione); senza avantreno modellato usa la corda asse–testa della forcella; dietro segue il fodero basso per flat mount e quello alto per post/IS. La stazione `mount_radius_mm` si misura dall’asse lungo il supporto (dal lato forcellino per i foderi modellati), non lungo un raggio del disco. La coppia di fori segue la tangente locale del supporto proiettata nel piano del disco. I foderi curvi e lo slider ricalcolano punto e direzione. Senza carro modellato si usa la corda asse–BB o asse–sella. Il corpo generico è sul lato seguente del supporto, con raggio polare a +60° dalla direzione locale e lato lungo a 30° dal supporto; i fianchi seguono il raggio del disco e il ponte resta oltre il bordo. Questa scelta orienta un inviluppo di studio: non deriva una posa OEM dalle sole quote d’interasse.

Un valore numerico salvato conserva l’angolo polare manuale da +X verso +Z, anche nei progetti precedenti. In **Trasmissione → Freni → Anteriore/Posteriore**, **Segui attacco su forcella o fodero** attiva l’automatismo; disattivandolo si modifica l’angolo risolto. Il numero disabilitato mostra l’angolo automatico corrente. Il cambio di famiglia o geometria ricalcola l’automatico; non sovrascrive un angolo manuale. `brakes.sides` espone `placement`, `caliper_angle_deg`, `mount_host`, `host_center_mm` e `mount_axis`. Il generatore freni è `0.2.0`, anche negli snapshot di massa.

Riproduzione: `PYTHONPATH=src python scripts/brake_placement_proof.py before` sul codice precedente e `after` su quello corretto generano in `build/issue121/` progetti, SVG laterali completi, ritagli e `placements.json` per quattro preset, quattro famiglie anteriori e tre posteriori, ai diametri 120, 140, 160, 180, 200, 203, 220, 223 e 240 mm. Il thru-bolt è solo anteriore: l’assieme corrispondente ripete un posteriore flat mount. Il modello accetta diametri continui nell’intervallo 120–240 mm, non un elenco finito; i test Python e Rust coprono ogni intero dell’intervallo, più testimoni frazionari in Python.

Esempio gravel / flat mount / 160 mm: [Anteriore prima](../images/issue121-front-before.png), [anteriore dopo](../images/issue121-front-after.png), [posteriore prima](../images/issue121-rear-before.png), [posteriore dopo](../images/issue121-rear-after.png). L’asse lungo anteriore passa da 35° a circa 86° (modulo 180°, da +X verso +Z). I due fianchi continuano ad abbracciare la pista per ciascun diametro.

Controlli ripetibili: `tests/test_brakes.py` verifica stazioni e tangenti dei supporti, interassi, distanza radiale, fianchi sui due lati del disco, ponte esterno, connessione delle orecchie, slider, angolo manuale, reset automatico e snapshot di massa obsoleti. La prova viste/tavole/CAD confronta la posa condivisa, senza un secondo calcolo di montaggio. `scripts/brake_placement_smoke.cjs`, dopo la generazione delle fixture, confronta Python, host nativo e WASM reale nel browser; verifica anche selezione automatica/manuale da tastiera, errore e recupero, disclosure, annulla/ripeti e salvataggio/riapertura a 1366, 390 e 720 px. `BIKECRAFT_BRAKE_ZOOM=1` aggiunge lo zoom Chrome effettivo al 200%. Il controllo automatico è primario in Trasmissione → Freni; gli ingombri restano nel dettaglio esistente. Nessuna verifica di screen reader è implicita in queste prove.

Esito locale del 16 novembre 2026 su macOS arm64 / Python 3.12: 439 test del gruppo di regressione passati, 21 integrazioni opzionali saltate; i 79 testimoni nativi del contratto sono inclusi nel gruppo, e passano anche 59 test Rust. La prova browser confronta 148 assiemi fra Python/nativo/WASM (144 configurazioni standard, tre compressioni della forcella e un fodero curvo) e 40 coppie vista/tavola fra nativo/WASM; passano tastiera, errore/recupero, annulla/ripeti, riapertura a 1366/390/720 px e zoom Chrome reale 200% (720 px CSS, DPR 2). Passa anche lo smoke esistente della libreria pinze. Separatamente passa l’integrazione reale SolidCraft/STEP dell’assieme predefinito: 15 controlli dei solidi freno, con riapertura nativa e STEP. Il rapporto è in `build/issue121/cad-final/`; non è stata ricostruita l’intera matrice nel kernel CAD. `build/issue121/report.html`, `browser-results.json` e `verification.json` raccolgono le prove locali. Nessuna build/installazione wheel o prova screen reader è inclusa.

| Famiglia attacco | Anteriore | Posteriore |
| --- | ---: | ---: |
| Flat mount | 70 mm | 34 mm |
| Flat thru-bolt | 34 mm | |
| Post mount | 74 mm | 74 mm |
| International Standard | 51 mm | 51 mm |

La tabella indica l’interasse nominale dei fori secondo SRAM GEN.0000000005232 Rev V, pagine 6–7. I due riferimenti nel modello sono centrati sull’attacco di studio con separazione lungo il supporto pari all’interasse. La posizione completa dei fori, gli assi delle viti, i filetti, la scelta di un adattatore reale, la compatibilità con un componente specifico e le interferenze restano da verificare. Il risultato restituisce `fit: "not_evaluated"`. Il modello della pista non include spider, fissaggio al mozzo o dentature. Il CAD contiene solidi di ingombro e verifica geometria, volumi e riapertura. In distinta ogni freno montato compare come voce di massa da compilare. [Specifiche SRAM](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/aftermarket/disc-brake-caliper-mounting-specifications-for-road-and-mtb.pdf)

## CLI e MCP

- `bikecraft brakes progetto.json --changes '{"front":{"rotor_diameter_mm":180,"mount_family":"post_mount"}}'` aggiunge o modifica un lato.
- `assembly_brakes` riceve lo stesso oggetto `changes` con il documento completo. Senza modifiche monta entrambi i freni di studio quando assenti. `null` al posto dell’oggetto di un lato lo rimuove.
- `project_geometry` accetta `brake_changes` con le stesse chiavi per combinarle atomicamente con ruote o geometria. `assembly_solve` espone `brakes.sides` con datumi, interasse e fonte, e `brakes.primitives` per disegno e CAD.
- I campi per lato sono `rotor_diameter_mm`, `rotor_thickness_mm`, `track_width_mm`, `rotor_inset_mm`, `caliper_angle_deg`, `mount_family`, `mount_radius_mm`, `mount_inset_mm` e `adapter`. Le famiglie sono `flat_mount`, `flat_thru`, `post_mount` e `is_mount`.

### Sporgenza delle viti Flat Mount posteriori SRAM

`brake-bolt-projection-check` confronta le due misure dichiarate con l’intervallo
**5–7 mm** mostrato nella figura *Flat Mount Frame and Thru Bolt Fork*, a
pagina 3 delle specifiche SRAM GEN.0000000005232 Rev V (2025).
L’impronta SHA-256 del PDF consultato è
`4d5e2aeaab3bb93364ba749e44006d961dbee9fc188479939fe2e379c5bee93e`.
[Documento del produttore](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/aftermarket/disc-brake-caliper-mounting-specifications-for-road-and-mtb.pdf#page=3)

Seleziona esplicitamente `sram_rear_flat_mount_fd0` per una pinza SRAM Flat
Mount montata direttamente sul telaio posteriore, senza adattatore. Con ogni
vite in appoggio nella configurazione dichiarata, misura lungo il suo asse
dalla faccia del telaio a contatto con la pinza alla punta filettata.
Il valore è positivo verso la pinza, zero a filo e negativo se la punta
resta all’interno del telaio. L’incertezza simmetrica dichiarata può
attraversare lo zero. Identifica la vite e la configurazione nell’evidenza. Le due misure non sono
ricavate dai datumi generici del modello.

```sh
bikecraft brake-bolt-projection-check --configuration sram_rear_flat_mount_fd0 \
  --bolt-1 '{"projection_mm":6,"uncertainty_mm":0.2,"evidence":"Vite anteriore, misura al banco"}' \
  --bolt-2 '{"projection_mm":6,"uncertainty_mm":0.2,"evidence":"Vite posteriore, misura al banco"}'
```

Per ciascuna vite, `within` richiede che tutto l’intervallo dichiarato rientri
nei limiti pubblicati. `outside` indica un intervallo completamente esterno.
Con misure incomplete, configurazione non supportata o intervallo che
attraversa un limite, l’esito della vite è `unknown`. Per la configurazione
supportata, l’esito complessivo è `outside` se almeno una vite è certamente
fuori intervallo, anche quando l’altra è indeterminata. È `within` solo se
entrambe rientrano. Negli altri casi è `unknown`. Via MCP
`brake_bolt_projection_check` accetta `configuration`, `bolt_1` e `bolt_2`.

Il controllo riguarda la sola sporgenza. La presa utile dei filetti, la
profondità del foro, il contatto sul fondo, il serraggio e la compatibilità
restano da verificare separatamente. Il controllo non modifica il progetto.

### Altezza delle facce Flat Mount posteriori SRAM

La quota **A** nella vista laterale della tavola SRAM *Flat Mount Thru Bolt
Frame Specification* indica la distanza dall’asse posteriore (riferimento C)
alle facce superiori di appoggio della pinza (riferimento E). I nominali
sono 16, 21, 26, 31 e 36 mm per rotori rispettivamente da 140, 160, 180, 200
e 220 mm. Il controllo usa il disegno GEN.0000000007996 Rev C, pagina 131,
SHA-256 `3653acb46a065a70aba9cacfc12656fd6e75f6133ae5fb29519d55defac7fe8b`.
[Disegno SRAM](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf#page=131)

`bikecraft brake-rear-flat-mount-height --rotor-diameter-mm 160 --datums datums.json`
e il tool MCP `brake_rear_flat_mount_height` ricevono `axle` con `point_mm`
e `direction`, due facce `forward_face` e `rear_face` con `point_mm` e
`outward_normal` verso la pinza, `uncertainty_mm` ed `evidence`. I tre
riferimenti usano lo stesso sistema di coordinate. Il rapporto restituisce
misura, scostamento dal nominale e intervallo per ciascuna faccia. L’esito
`unknown` indica che la proiezione non è definita con la geometria dichiarata.
La tavola non assegna una tolleranza esplicita alla quota A. Il rapporto
non usa come tolleranza di altezza le quote di profilo o parallelismo.

Da CAD locale usa `--cad telaio.step --selection selezione.json`
al posto di `--datums`, con l’alesaggio che rappresenta l’asse ruota
identificato da `body` e `diameter_mm` (eventualmente `face`) e ciascuna
faccia di appoggio identificata da `body` e `face`. Aggiungi
`uncertainty_mm` ed `evidence`. Il comando riusa il controllo
cilindrico IS per l’asse e richiede due distinte facce piane esatte.
SolidCraft lavora su una copia temporanea. I datum estratti si possono
passare al tool MCP. Due provini SolidCraft e STEP conservano lo stesso
interasse di 34 mm e differiscono di 2 mm nell’altezza misurata.
Cave, filetti, profilo, sedi aperte senza alesaggio di riferimento,
interferenze e montaggio reale richiedono verifiche separate.
[Prova CAD, CLI e MCP](../../tests/test_flat_mount_height.py)

### Spessore dei boss Flat Mount posteriori SRAM

La sezione Z–Z della stessa tavola quota lo spessore del supporto
posteriore tra il piano di appoggio pinza e la sede opposta della rondella.
La tavola elenca i nominali 10, 15, 20, 25, 30 e 35 mm con tolleranza
±0,5 mm. La tavola successiva mostra la sede della rondella. Il valore
riguarda il materiale del telaio tra le due superfici di contatto,
anche quando la sede è incassata. [Disegno SRAM Rev C, pp. 131–132](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf#page=131)

`bikecraft brake-rear-flat-mount-thickness --nominal-thickness-mm 10 --datums boss.json`
e il tool MCP `brake_rear_flat_mount_thickness` richiedono il nominale
comune del progetto. Per ciascun `forward_boss` e `rear_boss` dichiara
`caliper_face` e `washer_seat` come piani con `point_mm` e
`outward_normal`, oltre a `uncertainty_mm` ed `evidence`. Le normali
devono essere opposte per definire una distanza univoca tra i piani.
Il confronto riguarda gli intervalli. Un boss interamente fuori quota
determina `outside` anche quando l’altro è indeterminato. `within`
richiede che entrambi rientrino. Misure mancanti o intervalli a cavallo
del limite restano `unknown`.

Con `--cad telaio.step --selection selezione.json` al posto di `--datums`,
ogni piano si indica con `body` e `face`. Per ogni boss le due superfici
devono essere piane, esatte e appartenere allo stesso corpo del telaio.
La CLI misura una copia temporanea e restituisce i datumi riusabili in MCP.
Due provini con lo stesso ingombro da 14 mm e sedi incassate di profondità
diversa danno 10,0 e 10,7 mm, sia in SolidCraft sia in STEP. Il controllo
non verifica appoggio della rondella, tolleranze di forma, cava, scelta
della vite, presa del filetto o sicurezza di montaggio.
[Prova CAD, CLI e MCP](../../tests/test_flat_mount_height.py)

### Offset laterale delle cave Flat Mount posteriori SRAM

La quota **C** della tavola *Flat Mount Thru Bolt Frame Specification*
(SRAM GEN.0000000007996 Rev C, p. 131) va dalla battuta del mozzo sul
forcellino lato freno al centro di ciascuna cava. I nominali sono
3,55 mm con battuta mozzo da 135 mm e 7,05 mm con battuta da 142, 148
o 157 mm. Il verso positivo è dalla faccia di battuta verso il mozzo.
La tavola rimanda alla specifica del mozzo per la posizione del disco
e non indica una tolleranza dimensionale esplicita per C.
[Disegno SRAM](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf#page=131)

`bikecraft brake-rear-flat-mount-lateral --hub-spacing-mm 142 --datums datums.json`
e il tool MCP `brake_rear_flat_mount_lateral` ricevono `dropout_face`
con `point_mm` e `outward_normal` verso il mozzo, `forward_slot` e
`rear_slot` con `point_mm` e `direction` di attraversamento della cava,
`uncertainty_mm` ed `evidence`. Il rapporto mostra distanza con segno,
intervallo e scostamento dal nominale. Una cava mancante o un asse
inclinato rispetto al piano rende incompleta la misura.

Con `--cad telaio.step --selection selezione.json` al posto di `--datums`,
indica `body` e `face` per la battuta e `body` ed `end_faces` per ogni
cava. SolidCraft misura una copia temporanea. Per ogni cava verifica due
estremità semicilindriche esatte con assi paralleli distinti, uguale raggio
ed estensione assiale, collegate da due pareti laterali piane, comuni
e opposte, lungo bordi di tangenza. Il
centro è la mezzeria degli assi dei due cilindri. Le soglie numeriche di
riconoscimento appartengono alla lettura CAD. La misura non verifica le
tolleranze geometriche della tavola, la posizione del rotore, gli spazi o
l’accoppiamento. Nei provini riaperti in SolidCraft e STEP le due cave
misurano 7,05 e 8,05 mm. [Prova CAD, CLI e MCP](../../tests/test_flat_mount_lateral.py)

### Rapporto cumulativo Flat Mount posteriore

`bikecraft brake-rear-flat-mount-report misure.json` e il tool MCP
`brake_rear_flat_mount_report` usano un solo riferimento geometrico e
richiedono il diametro rotore (`rotor_diameter_mm`), la battuta del mozzo
(`hub_spacing_mm`), lo spessore nominale comune (`nominal_thickness_mm`) e
`evidence`. Si possono riutilizzare i datum estratti dai controlli CAD.
L’input ammette `axle`, `dropout_face`, `forward_face`, `rear_face`,
`forward_slot`, `rear_slot`, `forward_washer_seat` e `rear_washer_seat`.
Le due facce di appoggio pinza sono condivise fra quota A e spessore.
Le incertezze si dichiarano con `height_uncertainty_mm`,
`lateral_uncertainty_mm`, `spacing_uncertainty_mm`,
`forward_thickness_uncertainty_mm` e `rear_thickness_uncertainty_mm`.
Il rapporto elenca i campi mancanti per ciascun controllo.

La sezione `nominal_only` mostra A, C e la quota longitudinale di base
di 34 mm tra i centri delle cave. Questa quota è la proiezione lungo
la direzione ortogonale all’asse ruota e alle normali delle facce di
appoggio pinza. Una variazione trasversale di C non modifica l’interasse
longitudinale. Le tolleranze geometriche del disegno rimangono separate
dallo scostamento nominale. La sezione `toleranced` riporta lo spessore
dei due boss con la tolleranza pubblicata. Una misura dello spessore
fuori quota resta visibile anche quando le altre quote coincidono
con i nominali.

Il rapporto non assegna un verdetto complessivo. Il piano del rotore
richiede il mozzo e il disco effettivi. Supporto della rondella,
ingaggio, interferenze e compatibilità richiedono le parti e le misure
del montaggio. Anche la quota B e la geometria completa delle cave
rimangono fuori da questo rapporto.
[Disegno SRAM Rev C, p. 131](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf#page=131) ·
[Prova CLI e MCP](../../tests/test_rear_flat_mount_report.py)

### Quote A e B del Flat Mount anteriore SRAM

La sezione Z–Z di *Flat Mount Fork with Front Bracket Specification*,
SRAM GEN.0000000007844 Rev J, p. 83, identifica la quota **A**
dall’asse ruota alle facce di appoggio della staffa e la quota **B**
fra l’asse ruota e la mezzeria del foro inferiore, proiettata lungo le
facce nella vista laterale. Si sceglie la riga della geometria della
forcella. Il solo diametro del rotore non identifica la riga.

| Riga rotori (mm) | A (mm) | B (mm) |
|---|---:|---:|
| 140/160 | 11 | 23,5 |
| 160/180 | 16,7 | 32 |
| 180/200 | 22,4 | 40,5 |
| 200/220 | 28,1 | 49 |

`bikecraft brake-front-flat-mount-bracket --rotor-pair 160/180 --datums misure.json`
e il tool MCP `brake_front_flat_mount_bracket` condividono i dati
`axle` e `lower_bore` (punto in mm e direzione), `upper_face` e
`lower_face` (punto in mm e normale verso la staffa),
`uncertainty_mm` (incertezza simmetrica di ciascuna distanza) ed
`evidence`. I campi del piano sono `point_mm` e `outward_normal`;
quelli dell’asse sono `point_mm` e `direction`. A è firmata verso
la staffa e viene misurata su entrambe le facce. B è il modulo della
proiezione ortogonale sia all’asse ruota sia alle normali delle facce.
Omettere `lower_bore` se il foro inferiore non è identificabile
univocamente. A resta disponibile e B rimane sconosciuta.
Il rapporto espone gli scostamenti e l’incertezza della misura.
Le tolleranze geometriche della tavola non sono tolleranze scalari di
A e B e non entrano nel confronto.

Con `--cad modello.step --selection selezione.json`, anche per un
file nativo SolidCraft, i quattro ruoli selezionano i corpi e le
superfici nel file. Le facce richiedono `body` e `face`; gli assi
richiedono `body` e `diameter_mm`, con `face` se necessaria per
distinguere cilindri dello stesso diametro. Il diametro è un filtro
di selezione. L’estrazione richiede fori cilindrici e superfici piane
esatte. Per un forcellino aperto fornire un asse ruota misurato con
`--datums`. Se il selettore del foro non è univoco, l’estrazione
segnala l’errore senza scegliere un asse. Il rapporto CAD include
l’hash del file originale e i datum riutilizzabili in MCP.

#### Offset laterale del pattern rispetto alla battuta

La vista frontale di p. 83 indica anche **1,7 mm** di base fra la
battuta del mozzo lato freno, datum D, e la linea comune dei fori della
staffa. Il segno è positivo allontanandosi dal mozzo. La stessa vista
rimanda alla specifica del mozzo per la distanza fra la battuta e la
faccia di montaggio del rotore. L’offset dei fori non determina quella
faccia né il piano mediano della pista frenante.

Per aggiungere la misura allo stesso comando CLI o tool MCP, usare
`lateral` con `dropout_face`, `upper_bore` e `uncertainty_mm`.
`dropout_face.outward_normal` punta dalla battuta verso il mozzo.
Si riutilizzano l’asse ruota e `lower_bore` del rapporto A/B. I due
fori sono misurati separatamente per rendere visibile un disallineamento
della linea comune. Un foro mancante, un asse condiviso fra i due fori
o un orientamento inadatto alla proiezione lascia sconosciuta la misura
interessata. La sezione laterale ha uno stato separato da A/B.
L’incertezza è quella della misura. Il controllo mostra lo scostamento
da 1,7 mm senza usare la tolleranza di posizione GD&T come tolleranza
scalare. In CAD si selezionano la faccia piana della battuta e il foro
superiore come per le altre superfici e assi.

I provini CAD mantengono una proiezione longitudinale di 70 mm e A a 16,7 mm. Uno
sposta entrambi i fori di 2 mm e passa da B = 32 a B = 34 mm, misurati
sui file nativi e STEP riaperti. Un altro mantiene A/B e sposta solo il
foro superiore di 1 mm verso il mozzo, riducendone l’offset da 1,7 a
0,7 mm. Sono provini a fori lisci, senza
filetti né parti commerciali. Il rapporto riguarda la sola forcella
con staffa anteriore di p. 83. Interasse, GD&T, filetti, ingaggio,
piano rotore, accoppiamento e sicurezza restano fuori dalla misura.
[Disegno SRAM Rev J, p. 83](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=83) ·
[Prove CLI, MCP e CAD](../../tests/test_front_flat_mount_bracket.py)

#### Profondità del filetto completo dei fori anteriori

Il richiamo dei due fori nella stessa tavola SRAM Rev J, p. 83,
specifica **M5×0,8–6H** e una profondità minima di filetto completo
di **10,0 mm** per ciascun foro della forcella con staffa anteriore.

Nel JSON dei datum di `brake-front-flat-mount-bracket --datums` o
`brake_front_flat_mount_bracket` in MCP, la sezione facoltativa
`complete_thread_depth` accetta `upper_bore` e `lower_bore`.
Per ciascun foro dichiarare `depth_mm`, `uncertainty_mm` ed `evidence`
che identifichi foro e misura. Misurare assialmente la porzione continua
di filetto interno completo, escludendo invito e uscita incompleti.
Il controllo dà `within` se l’intero intervallo è almeno 10,0 mm e
`outside` se l’intero intervallo è inferiore. Un intervallo che
attraversa la soglia o una misura senza incertezza o evidenza resta
`unknown`. Uno zero misurato con incertezza zero rappresenta un
foro senza filetto completo.

Lo stato della sezione riguarda solo questa quota. Un foro sicuramente
sotto il minimo basta per `outside`, anche se l’altro è sconosciuto.
`within` richiede entrambe le misure. A, B e l’offset laterale restano
separati. Per combinare quote CAD e misure reali, riutilizzare i datum
del rapporto CAD e aggiungere le misure dichiarate. La profondità
del foro liscio CAD non fornisce la profondità del filetto completo.
Il controllo lascia fuori designazione e qualità del filetto effettivo,
ingaggio della vite, prova di coppia e compatibilità di montaggio.
[Disegno SRAM Rev J, p. 83](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=83) ·
[Prove CLI e MCP](../../tests/test_front_flat_mount_bracket.py)

### Dimensioni delle cave Flat Thru anteriori SRAM

La tavola *Flat Mount Thru Bolt Fork Specification*, SRAM
GEN.0000000007844 Rev J, p. 84, distingue due quote per ciascuna
cava a estremità arrotondate. La larghezza complessiva da estremità
a estremità è **7,2–8,7 mm**. La quota minore tra le pareti diritte
è **5,2 ± 0,1 mm**. La tavola è specifica della forcella passante,
distinta dalla forcella con staffa filettata di p. 83.

`bikecraft brake-front-flat-thru-slots --datums misure.json` e il
tool MCP `brake_front_flat_thru_slots` usano le stesse misure.
`upper_slot` e `lower_slot` ammettono `overall_width` e
`minor_dimension`, ciascuno con `value_mm`, `uncertainty_mm`
ed `evidence`. Un intervallo che interseca il limite o una
misura incompleta resta sconosciuto quando non è classificabile
con certezza. Un valore sicuramente fuori limite resta visibile
anche quando un’altra misura manca.

Il percorso locale `--cad modello.step --selection selezione.json`,
anche per file nativi SolidCraft, usa due selettori con `body` e
`end_faces` e richiede `uncertainty_mm` ed `evidence`. Verifica
le estremità cilindriche e le pareti tangenti e riporta l’hash del
file. Nei provini riaperti, entrambe le cave misurano 5,2 mm tra
le pareti, mentre le larghezze complessive di 7,6 e 9,0 mm danno
esiti diversi. Il rapporto riguarda la sola sezione nominale
delle cave. Profondità passante, posizione, orientamento, GD&T,
sostegno della vite, piano rotore e compatibilità restano distinti.
[Disegno SRAM Rev J, p. 84](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=84) ·
[Prove CAD, CLI e MCP](../../tests/test_front_flat_thru_slots.py)

## Confronto con BikeCAD

La guida descrive attivazione separata, pinza, rotore e adattatore, angolo regolabile e inseguimento dello slider. Questo incremento copre il flusso di studio e l’interasse nominale. Quote complete di interfaccia, catalogo, adattatori vincolati allo standard e confronto diretto restano aperti. [Guida BikeCAD](https://www.bikecad.ca/disc_brakes) · [Prove](../../tests/test_brakes.py)


### Profondità di filetto dei supporti Post Mount posteriori SRAM

`brake-post-mount-thread-check` confronta la profondità dichiarata del
filetto interno completo nei due fori dei supporti del telaio posteriore.
La pagina 130 delle specifiche SRAM *2024 MTB Components Frame Fit
Specifications*, GEN.0000000007996 Rev C (2026), indica per ciascun foro
M6×1–6H una profondità minima di 12 mm di filetto completo.
[Disegno del produttore](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf#page=130).
Il PDF consultato ha SHA-256
`3653acb46a065a70aba9cacfc12656fd6e75f6133ae5fb29519d55defac7fe8b`.

Seleziona esplicitamente `sram_rear_post_mount` e misura lungo l’asse di
ciascun foro il tratto continuo di filetto completo, esclusi smusso e
filetti incompleti. Descrivi foro, metodo e condizioni della misura in
`evidence`. `uncertainty_mm` indica l’incertezza simmetrica dichiarata.

```sh
bikecraft brake-post-mount-thread-check --configuration sram_rear_post_mount \
  --boss-1 '{"depth_mm":12.4,"uncertainty_mm":0.2,"evidence":"Foro anteriore, misura al banco"}' \
  --boss-2 '{"depth_mm":12.2,"uncertainty_mm":0.2,"evidence":"Foro posteriore, misura al banco"}'
```

Ogni foro è `within` se il limite inferiore della misura è almeno 12 mm
e `outside` se il limite superiore è minore di 12 mm. Un intervallo a
cavallo di 12 mm o una dichiarazione incompleta dà `unknown`. Il risultato
complessivo è `outside` se almeno un foro è sotto soglia e `within` se
entrambi la rispettano. Con configurazione diversa o assente è `unknown`.
Il tool MCP `brake_post_mount_thread_check` accetta gli stessi campi.
Il controllo riguarda la profondità di filetto completo dichiarata.
Profondità di foratura, forma del filetto, ingaggio della vite, coppia,
posizione dei fori e compatibilità richiedono verifiche distinte.

### Profondità di filetto dei supporti Post Mount anteriori SRAM

Lo stesso comando CLI e tool MCP accettano
`configuration: sram_front_post_mount` per la forcella.
La tavola SRAM GEN.0000000007844 Rev J (2026), pagina 89,
specifica **12 mm minimi di filetto interno completo** per ciascuno
dei due fori M6×1–6H. Il riferimento è la lunghezza assiale del
tratto completo, esclusi invito e uscita incompleti. Si dichiarano
misura, incertezza ed evidenza per foro. Si applicano gli stessi
esiti a intervallo della configurazione posteriore, conservando
fonti distinte per forcella e telaio.
[Disegno SRAM Rev J, p. 89](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=89)

La verifica richiede misure dichiarate. La profondità del foro liscio
CAD non stabilisce quella del filetto completo. Il risultato lascia
separati forma e qualità del filetto, coppia, ingaggio della vite,
tolleranze geometriche e compatibilità del montaggio. Il controllo
non si applica all’IS posteriore.

### Posizione laterale dell’attacco Post Mount posteriore SRAM

`brake-post-mount-lateral-check` confronta la quota X misurata con
il nominale della sezione Y–Y del disegno *Post Mount Frame
Specification*, SRAM GEN.0000000007996 Rev C (2026), pagina 130.
X va dalla faccia del forcellino lato freno alla linea mediana
dei due fori, lungo la normale alla faccia mostrata nella
sezione. Usa segno positivo sul lato mostrato e negativo sul
lato opposto. [Disegno SRAM](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf#page=130)

Seleziona `sram_rear_post_mount` e la riga del mozzo dichiarata.
La tabella pubblica 5,7 mm per `10x135_qr` e 9,2 mm per
`12x142`, `12x148_boost` e `12x157_super_boost`. La selezione
della riga non è inferita dall’OLD del progetto.

```sh
bikecraft brake-post-mount-lateral-check --configuration sram_rear_post_mount \
  --hub-standard 12x148_boost --offset-mm 9.4 --uncertainty-mm 0.05 \
  --evidence 'Quota X misurata rispetto alla faccia del forcellino'
```

Il rapporto restituisce scostamento con segno e indica se
il nominale appartiene all’intervallo di misura. Con dati
mancanti o configurazione fuori campo restituisce `unknown`.
La quota X non riporta una tolleranza lineare separata.
Le tolleranze geometriche della tavola non sono convertite
in una fascia ± per X. Il tool MCP
`brake_post_mount_lateral_check` accetta gli stessi campi.
Piano del rotore, assi dei fori, superfici, adattatore e
compatibilità richiedono verifiche distinte.

### Faccia di appoggio del rotore sui mozzi posteriori Zipp a sei viti

`brake-zipp-rotor-seat-check` confronta la quota D del disegno
*Zipp Hubs with ISO 6 Bolt Disc Brake Mount — Rear Hub Specifications*,
SRAM GEN.0000000007844 Rev J (2026), pagina 121. D è la distanza
lungo l’asse dalla faccia di battuta del mozzo lato disco sul
forcellino alla faccia del mozzo su cui appoggia il rotore,
positiva verso il centro del mozzo.
[Disegno SRAM/Zipp](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=121)
Il PDF consultato ha SHA-256
`1a3b44a34032a82c6810bf60acc847e1814964a483197335f211b151d32da00a`.

Seleziona `zipp_rear_iso_6_bolt` e la riga esatta. La quota
è 15,5 ± 0,2 mm per `10x135_qr`, `12x135_thru_axle` e
`10x135_thru_bolt`, e 19,0 ± 0,2 mm per `12x142`.
Il risultato confronta l’intero intervallo misurato con
i limiti pubblicati. Non deduce il modello o la riga
dall’OLD. In MCP usa `brake_zipp_rotor_seat_check`.

```sh
bikecraft brake-zipp-rotor-seat-check --configuration zipp_rear_iso_6_bolt \
  --hub-standard 12x142 --offset-mm 19.1 --uncertainty-mm 0.1 \
  --evidence 'Distanza assiale tra battuta mozzo e appoggio rotore'
```

La quota è complementare alla posizione laterale
dell’attacco sul telaio. Riguarda la faccia di appoggio
del rotore, non il piano mediano della pista frenante.
Altri mozzi, Center Lock, orientamento delle superfici
e allineamento della pinza restano fuori dal controllo.

### Attacco IS posteriore secondo Shimano

La tavola Shimano C-074 nelle *2020–2021 Technical Information*,
revisione 3.4 del 19 agosto 2020, distingue montaggio sui foderi alti e
sui foderi bassi. Le pagine 7 e 8 sono quelle della raccolta d’archivio
pubblicata da Alex Meade Bikeworks. Il rapporto registra questa provenienza
e l’hash della raccolta consultata. La guida ufficiale Magura conferma
l’interasse nominale di 51 mm e distingue anteriore e posteriore.
[Tavola Shimano](https://alexmeadetools.com/wp-content/uploads/2022/02/Website-Disc-Mount-Fixture-Instructions-with-Shimano-Drawings-2022-.pdf#page=7)
· [Guida Magura](https://api.magura.com/medias/sys_master/maguracom-medias/he4/hc1/9603868917790/magura_mounting_guide_mt6_mt8/magura-mounting-guide-mt6-mt8.pdf)

Per entrambe le configurazioni, la tavola indica interasse 51 ± 0,1 mm,
fori Ø6,2 ± 0,1 mm, spessori 7–8 mm e distanze dall’asse di
78,1 ± 0,1 mm per l’aletta M e 39,9 ± 0,1 mm per l’aletta N.
La quota orientata K→J vale da −0,3 a 1,3 mm per la battuta QR da 135 mm
e da 2,2 a 3,8 mm per E-Thru da 142 o 148 mm. Leggere M/N dalla tavola
scelta e mantenere il verso di K→J mostrato in sezione.

`bikecraft brake-is-rear-mount-report misure.json` e
`brake_is_rear_mount_report` in MCP accettano `mount`
(`seat_stay` o `chainstay`), `hub` (`135_qr`, `142_e_thru` o
`148_e_thru`), `spacing`, `lug_m` e `lug_n`. Ogni aletta accetta
`bore`, `axle_radius`, `thickness` e `hub_face_offset`.
Ogni misura lineare riporta `value_mm`, `uncertainty_mm` ed `evidence`.
Il rapporto distingue intervallo entro i limiti, interamente fuori
oppure incerto. I datumi devono provenire da un rilievo dichiarato.
Il gruppo facoltativo `clocking` confronta l’angolo I della stessa
tavola con il limite unilaterale C-077, **massimo 201°** sui foderi
alti o **minimo 56°** sui foderi bassi, per rotori da 140 a 203 mm.
Il risultato angolare resta distinto da quello delle quote lineari.
Indicare `rotor_diameter_mm`, `angle_i_deg`, `uncertainty_deg` ed
`evidence`. Il rapporto non deduce l’angolo da una vista né esprime
compatibilità con un rotore. Planarità, volumi richiesti da ciascuna pinza,
adattatore e sicurezza del montaggio richiedono prove separate.
[Tavola C-077](https://alexmeadetools.com/wp-content/uploads/2022/02/Website-Disc-Mount-Fixture-Instructions-with-Shimano-Drawings-2022-.pdf#page=10)
Due provini sintetici sono stati riaperti e misurati in FreeCAD da STEP.
Con interasse 51 mm e battute a 3,5 mm, l’aletta N da 7,5 mm rientra
nel disegno e quella da 8,3 mm è fuori quota.

### Fori dell’attacco IS della forcella secondo SRAM

Il disegno SRAM *International Standard Fork Mount* a pagina 129
delle *2024 MTB Components Frame Fit Specifications*,
GEN.0000000007996 Rev C (2026), indica 51 ± 0,10 mm tra i centri e
Ø6,2 ± 0,15 mm per ciascuno dei due fori.
[Disegno del produttore](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf#page=129).
Il PDF consultato ha SHA-256
`3653acb46a065a70aba9cacfc12656fd6e75f6133ae5fb29519d55defac7fe8b`.

Seleziona `sram_is_fork_mount`. Dichiara l’interasse nella vista
laterale dell’attacco e il diametro di ogni foro nella sezione
normale al proprio asse, con incertezza simmetrica ed evidenza.

```sh
bikecraft brake-is-fork-hole-check --configuration sram_is_fork_mount \
  --spacing '{"value_mm":51,"uncertainty_mm":0.05,"evidence":"Interasse al banco"}' \
  --upper-bore '{"value_mm":6.2,"uncertainty_mm":0.05,"evidence":"Calibro foro superiore"}' \
  --lower-bore '{"value_mm":6.2,"uncertainty_mm":0.05,"evidence":"Calibro foro inferiore"}'
```

Il tool MCP `brake_is_fork_hole_check` accetta `configuration`,
`spacing`, `upper_bore` e `lower_bore`. Gli estremi pubblicati sono
inclusi. Una misura è `within` se tutto il suo intervallo rientra
nei limiti, `outside` se l’intervallo è interamente fuori e
`unknown` se attraversa un limite o mancano dati. Il risultato
complessivo è `outside` se almeno una misura è fuori e `within`
se tutte e tre rientrano. Una configurazione diversa resta
`unknown`. Posizione rispetto all’asse ruota, orientamento dei
fori, facce di montaggio, adattatore, spazio della pinza e
compatibilità richiedono verifiche separate.

### Spessore delle alette IS della forcella

Lo stesso disegno SRAM Rev C, pagina 129, indica `2X 4 +1,3/−0,3 mm`:
ciascuna aletta deve avere uno spessore compreso fra **3,7 e 5,3 mm**,
estremi inclusi. Misurare tra le due facce opposte, parallelamente all'asse
del foro, dichiarando separatamente incertezza ed evidenza per ogni aletta.

```sh
bikecraft brake-is-fork-thickness-check --configuration sram_is_fork_mount \
  --upper-lug '{"value_mm":4,"uncertainty_mm":0.1,"evidence":"Calibro aletta superiore"}' \
  --lower-lug '{"value_mm":4,"uncertainty_mm":0.1,"evidence":"Calibro aletta inferiore"}'
```

Il tool MCP `brake_is_fork_thickness_check` riceve `configuration`,
`upper_lug` e `lower_lug` con gli stessi campi. Usa gli stessi stati e
regole d'incertezza del controllo fori; la valutazione è indipendente da
quest'ultimo. Posizione e planarità delle facce, adattatore, rotore, pinza,
compatibilità e sicurezza di montaggio restano da verificare.

### Posizione dei fori IS rispetto all’asse ruota

La vista laterale SRAM a pagina 129 quota i segmenti dal centro dell’asse
ruota ai centri del foro superiore (87,3 ±0,10 mm) e inferiore
(49,7 ±0,10 mm). La tavola SRAM antepone il simbolo Ø, ma le linee di
riferimento terminano sui centri dei fori e dell’asse. La tavola della
forcella FORCE art. 14611 mostra gli stessi segmenti come quote lineari,
senza simbolo Ø. Si usano le tolleranze SRAM per il solo caso IS anteriore
dichiarato. [SRAM Rev C, p. 129](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf#page=129)
· [FORCE 14611, p. 2](https://www.force.bike/ImgGalery/Img1/files/14611_vidlice_pevne_man.pdf#page=2)

`bikecraft brake-is-fork-axle-check --configuration sram_is_fork_mount --datums assi.json`
e il tool MCP `brake_is_fork_axle_check` ricevono tre assi misurati nello
stesso riferimento. Nel JSON specifica `axle`, `upper_hole` e `lower_hole`,
ciascuno con un punto `point_mm` e un vettore non nullo `direction`. Aggiungi
`upper_uncertainty_mm`, `lower_uncertainty_mm` e una descrizione `evidence`.
Le incertezze simmetriche riguardano le distanze proiettate, tenendo conto
della misura dei due assi. Il risultato calcola la distanza normale
dall’asse ruota, anche con assi di verso opposto. Se un foro ha direzione
diversa dall’asse ruota oltre la soglia numerica del calcolo, il suo esito
è `unknown`. La soglia numerica non è una tolleranza di fabbricazione.

Nel CAD generico, `brakes_front_mount` è un volume pieno e i riferimenti
dei due fori sono equidistanti dall’asse ruota per costruzione. Per questo
lo studio non li usa come assi misurati. Due provini CAD separati, ricostruiti
con fori cilindrici, verificano gli assi e le facce piane riaprendo sia
SolidCraft sia STEP. Un provino
mantiene l’interasse di 51 mm e trasla entrambi i fori di 1 mm nel piano
laterale, producendo un esito `outside`. La verifica misura le distanze
radiali. L’orientamento del gruppo attorno all’asse ruota, il piano di
accoppiamento laterale, lo spazio pinza/rotore e la compatibilità sono
oggetto di verifiche distinte. [Prove CAD, CLI e MCP](../../tests/test_is_fork_axle_datum.py)

#### Lettura locale degli assi dal CAD

`bikecraft brake-is-fork-cad-check forcella.step --configuration sram_is_fork_mount --selection selezione.json`
accetta STEP o SolidCraft fino a 32 MiB. Usa una copia temporanea e riporta l’impronta
SHA-256, il backend e le identità CAD misurate. Per ogni ruolo `axle`, `upper_hole`,
`lower_hole`, indica `body` e un `diameter_mm` di selezione, oltre alle due
incertezze e al campo `evidence` del controllo precedente. Il diametro
seleziona il cilindro entro ±0,05 mm e resta separato dal confronto delle
tolleranze SRAM. Se più cilindri hanno lo stesso diametro sullo stesso
corpo, indica anche il nome della faccia CAD in `face`. Se la selezione
rimane ambigua, il comando si ferma senza un verdetto.

SolidCraft deve trovare tre assi distinti con superfici cilindriche esatte
su corpi chiusi. Due sonde temporanee verificano il vuoto interno e il
materiale circostante nella parte centrale di ogni cilindro. Un cilindro
esterno pieno viene respinto. Asole, superfici triangolate, sedi aperte
lateralmente e selezioni che il kernel non può confermare richiedono una
misura separata. La verifica riguarda la sezione centrale. La continuità
del foro fino alle facce terminali resta da verificare. Il risultato
`datums` può essere passato anche al tool MCP di confronto. Il comando
locale lascia intatto il CAD originale.

Le tre distanze pubblicate nel disegno fissano la forma del triangolo
asse–fori. Le quote 70 e 50 localizzano invece il centro della zona di
rispetto pinza Ø60. La tavola non quota un legame angolare fra il triangolo
e quella zona e non identifica esplicitamente la linea di riferimento
della quota laterale 7 +1/−0 rispetto all’asse ruota. Il risultato rimane
circoscritto alle distanze radiali misurate. [SRAM Rev C, p. 129](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf#page=129)

## Freni a pattino

In **Ruote e freni → Freni** scegliere **Pattino** per la ruota interessata. Il **Foro centrale** espone un riferimento di fissaggio, mentre **Due perni (cantilever)** espone due perni simmetrici con interasse regolabile. L’altro freno può rimanere a disco. In entrambi i casi si definiscono distanza radiale dell’attacco dall’asse, angolo e offset tangenziale. Il passaggio fra fissaggi inizializza la distanza radiale a 366 mm per il foro centrale e 280 mm per i due perni, a meno che la stessa modifica specifichi la quota. L’angolo iniziale è 110° davanti e 55° dietro, vicino alla zona della forcella o dei foderi alti nei profili più comuni. Sono quote generiche di studio.

La posa usa l’asse ruota risolto, con angolo crescente da +X verso +Z. Il raggio del centro del pattino è `BSD/2 − pad_drop_mm`. La posizione laterale segue metà della larghezza del cerchio più la luce impostata e metà dello spessore del pattino. L’inviluppo di ogni pattino è lungo la tangente. La fascia radiale del cerchio è `[BSD/2 − profondità, BSD/2]`. Il controllo di sporgenza confronta il bordo radiale interno del pattino e i suoi due angoli esterni con questa fascia. La distanza radiale asse–attacco resta impostata quando cambia il diametro ruota, mentre raggio dei pattini e portata si aggiornano. Il riferimento si sposta con l’asse quando si regola lo slider.

La **portata radiale** è raggio dell’attacco meno raggio del centro del pattino. È negativa per i perni sotto al pattino. I produttori possono indicare la portata con riferimenti diversi, per esempio una misura diagonale fino al bordo del pattino. Il confronto con l’inviluppo del cerchio è geometrico. Restano da verificare pista reale, fori della forcella o dei ponticelli, sede e filettatura dei perni, interferenze con gomma e telaio, cinematica e compatibilità del componente. [Guida BikeCAD al fissaggio centrale](https://www.bikecad.ca/locating_front_caliper_brake) · [Guida BikeCAD ai perni](https://bikecad.ca/canti_bosses) · [Portata Paul Racer](https://www.paulcomp.com/shop/components/brakes/center-pull-brakes/racer/)

Studio, SVG, SolidCraft e STEP condividono due pattini, due bracci e il ponte centrale o i perni. Per aggiungere un lato via MCP inviare `{"rear":{"kind":"rim","mount_family":"cantilever"}}` come `changes` ad `assembly_brakes`. Lo stesso oggetto funziona in `project_geometry.brake_changes` e con `bikecraft brakes --changes`. Una modifica a un freno esistente eredita il tipo se non indicato. `kind: "disc"` passa al disco e il documento usa la forma implicita precedente. Il cambio di tipo riparte dalle quote del nuovo modello.

I campi per il pattino sono `mount_family` (`central` o `cantilever`), `angle_deg`, `mount_radius_mm`, `mount_setback_mm`, `boss_spacing_mm`, `pad_drop_mm`, `pad_gap_mm`, `pad_height_mm` e `pad_length_mm`. `assembly_solve` restituisce centri dei pattini e fissaggi, asse di montaggio, portata radiale con segno e stato rispetto all’inviluppo del cerchio. [Prove](../../tests/test_rim_brakes.py)

### Freno posteriore sul ponticello

Per il freno posteriore **Pattino → Foro centrale**, apri **Montaggio sul ponticello**. Scegli il ponticello dei foderi alti o bassi e la faccia su cui appoggia il freno. Il centro e l’asse del fissaggio seguono il foro risolto. Il disegno e il 3D riposizionano l’ingombro della pinza, mentre i pattini restano riferiti al cerchio. Se manca il ponticello o il foro, Studio indica cosa aggiungere e mostra ancora la posa libera.

**Quote misurate di perno e dado** confronta le misure dichiarate con il foro e la sede anulare. Misura il perno dalla faccia di appoggio del freno e il suo tratto filettato dalla punta. Misura il corpo del dado dal piano sotto la testa verso l’imbocco. Misura la profondità filettata utile e l’eventuale fondo cieco a partire dall’imbocco. Indica la presa minima richiesta per il componente. Lo studio confronta i diametri e calcola la presa come sovrapposizione dei due tratti filettati. Segnala anche se la testa può appoggiare sulla sede e se la punta raggiunge il fondo cieco dichiarato.

In CLI e MCP passa, per esempio, `{"rear":{"kind":"rim","bridge_mount":{"bridge":"seat_bridge","body_side":"positive"}}}` a `brakes --changes` o a `assembly_brakes`. La posa libera si ripristina con `bridge_mount: null`. In `bridge_mount.hardware` usa `stud_diameter_mm`, `stud_length_mm`, `stud_threaded_length_mm`, `nut_head_diameter_mm`, `nut_barrel_diameter_mm`, `nut_barrel_length_mm`, `nut_thread_depth_mm`, `min_engagement_mm` e, se noto, `nut_bore_depth_mm`. Il risultato `brakes.sides.rear.bridge_mount` riporta posa, scostamento laterale, inclinazione del foro rispetto al piano ruota e `hardware_fit`. Restano da verificare passo e profilo dei filetti, superfici di appoggio reali, interferenze in movimento e compatibilità del modello di freno. [Ponticelli e sede del dado](rear-triangle.md#ponticelli-dei-foderi) · [Prove](../../tests/test_rim_brakes.py)


#### Modello 3D di perno e dado

Le quote misurate del perno aggiungono un corpo cilindrico nominale a partire dalla faccia del freno. In **Forma 3D del dado** scegli **Passante** o **Cieco** e indica altezza della testa e diametro interno. Per il dado cieco serve anche la profondità fino al fondo, misurata dall’imbocco. Il dado si appoggia al fondo della sede sulla faccia opposta al freno. Studio mostra testa, corpo e asse del foro. Il CAD esporta perno e dado come due corpi separati.

In `bridge_mount.hardware.nut_shape` usa `head_height_mm`, `bore_diameter_mm` e `bore_kind` (`through` o `blind`). Il dado cieco richiede `nut_bore_depth_mm`; per quello passante il foro attraversa testa e corpo. Il risultato `hardware_geometry` indica quali corpi sono risolti. Il controllo dimensionale segnala anche quando il diametro interno dichiarato raggiunge o supera quello del perno.

Il profilo nominale usa superfici lisce. I solidi possono sovrapporsi dove le filettature reali si accoppiano. Restano da verificare passo e profilo dei filetti, superficie di serraggio e compatibilità del componente. [Prove](../../tests/test_rim_brakes.py)

### Portata del Paul Racer Center Mount

La scheda prodotto Paul Racer Center Mount consultata il 9 novembre 2026
indica 57–72 mm sulla diagonale dal centro del bullone al bordo superiore
del pattino. Il valore di portata radiale mostrato nel modello Studio usa
altri riferimenti. Il disegno nel foglio istruzioni indica 57–67 mm;
il rapporto si riferisce esplicitamente alla scheda prodotto e non risolve
la differenza per unità di produzione non identificate.
[Scheda prodotto Paul](https://www.paulcomp.com/shop/components/brakes/center-pull-brakes/racer/)
· [Foglio istruzioni Paul](https://www.paulcomp.com/wp-content/uploads/2015/08/racer_instructions.pdf)

`bikecraft brake-paul-racer-reach-check --reach-mm 65 --uncertainty-mm 0.2
--evidence 'Rilievo diagonale del pattino'` ed equivalente MCP
`brake_paul_racer_reach_check` confrontano la misura dichiarata.
Fissaggio, varianti Braze-On e Medium, compatibilità con cerchio e leva
e spazio per il pneumatico richiedono verifiche separate.

### Interasse dei perni SRAM Shorty Ultimate

Il controllo esplicito `brake-boss-check` confronta una misura dichiarata tra i
centri dei perni con l'intervallo **79–82 mm** mostrato per **Shorty Ultimate**
a pagina 137 delle specifiche SRAM *2024 MTB Components Frame Fit
Specifications*, GEN.0000000007996 Rev C (2026), [documento del produttore](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf).
L'impronta SHA-256 del PDF consultato è
`3653acb46a065a70aba9cacfc12656fd6e75f6133ae5fb29519d55defac7fe8b`;
l'URL del produttore può essere aggiornato a una revisione successiva. Il
disegno indica un intervallo, non una tolleranza aggiuntiva da applicare.

```sh
bikecraft brake-boss-check --spacing-mm 80 --uncertainty-mm 0.5 --evidence 'Misura tra centri sul telaio'
```

`uncertainty-mm` è l'incertezza simmetrica dichiarata della misura. Il risultato
è `within` solo se l'intero intervallo misurato è compreso nei limiti pubblicati,
`outside` se è completamente esterno, `unknown` se li attraversa o se mancano
misura, incertezza o descrizione dell'evidenza. L'incertezza zero è una
dichiarazione dell'utente, non una precisione verificata dal programma.
Via MCP `brake_boss_spacing_check` accetta gli stessi tre campi. Senza misura
restituisce `unknown`. La sorgente e i limiti sono inclusi nel risultato.

Il controllo non legge l'interasse nominale del modello generico, non modifica
il progetto e non certifica la misura o la compatibilità del freno. La stessa
pagina distingue anche larghezza del cerchio, lunghezza dei perni e distanziali:
questi aspetti, le superfici di montaggio, la cinematica e la sicurezza restano
fuori dal controllo. L'intervallo non è uno standard universale per cantilever.
