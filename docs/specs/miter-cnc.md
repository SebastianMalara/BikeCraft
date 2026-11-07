# Simulazione CNC della sgolatura

In Studio aprire **Tubi e costruzione → Sgolature → Simula percorso CNC**. Scegliere la giunzione, caricare il profilo macchina JSON e calcolare il percorso. Il grafico affianca la profondità del contorno al percorso del centro utensile. Il rapporto JSON conserva configurazione, coordinate campionate, margine d’interpolazione e G-code. Il file .ngc è destinato al backplot.

```sh
bikecraft miter-cnc progetto.json top_head --machine macchina.json --format gcode
```

Il comando senza `--format gcode` restituisce il rapporto JSON. Il tool MCP `frame_miter_cnc` accetta `document`, `joint`, `machine` e l’override facoltativo `head_diameters_mm`. I tre canali usano lo stesso motore Rust.

## Profilo macchina

Usare il [profilo di esempio](../../src/bikecraft/studio_assets/miter-cnc-example.json) come punto di partenza per il backplot. Tutti i campi sono obbligatori.

| Campo | Convenzione |
| --- | --- |
| `dialect` | `linuxcnc_xa_v1`, assi X lineare e A rotativo continuo, coordinate assolute in G54. |
| `x_origin_mm`, `a_seam_deg` | Origine assiale della dima e angolo corrispondente alla cucitura dello sviluppo. |
| `x_direction`, `a_direction` | `1` o `-1`. X positivo segue la profondità verso l’interno del tubo con valore `1`. A positivo segue lo sviluppo dalla cucitura verso il lato positivo Y del riferimento locale della dima con valore `1`. |
| `x_range_mm`, `a_range_deg` | Coppie ordinate di coordinate ammesse nel sistema G54, comprese le coordinate oltre 360° se richieste dal giro. |
| `surface_feed_mm_min`, `x_max_mm_min`, `a_max_deg_min` | Limiti di avanzamento lineare sullo sviluppo, velocità di X e velocità di A. |
| `tool_diameter_mm` | Diametro del disco equivalente nello sviluppo. Zero restituisce la traccia nominale senza compensazione. |
| `leave_stock_mm` | Sovrametallo assiale verso il lato di scarto. |

## Calcolo e perimetro

Il percorso copre una singola estremità di un tubo tondo rettilineo con 720 segmenti su un giro. La traccia prende la profondità maggiore tra il contorno interno e quello esterno a ogni campione. La compensazione modella l’utensile come un disco sullo sviluppo della superficie esterna. Il margine del rapporto tutela l’interpolazione lineare rispetto al contorno campionato. I profili incompleti, il contatto sul bordo del bersaglio e le corse insufficienti bloccano l’export.

Il programma imposta unità metriche, modo assoluto, G54 e traiettoria esatta G61. Dopo una pausa M0, un rapido X/A raggiunge il primo punto. Ogni segmento G1 usa l’avanzamento a tempo inverso G93, limitato da sviluppo, X e A. La stima riguarda i soli tratti G1, senza accelerazioni, rapido o attese. [Riferimento LinuxCNC](https://linuxcnc.org/docs/stable/html/gcode/g-code.html#sec:G93-G94-G95-Mode)

Il file non imposta gli offset reali, la quota Z, il mandrino o il cambio utensile. Restano l’allineamento di entrambe le estremità, i cicli di ingresso e uscita, le forature, gli altri dialetti macchina e le prove sul controller con attrezzaggio reale. Il confronto con BikeCAD Pro si basa sulla guida pubblica. [Guida CNC di BikeCAD](https://www.bikecad.ca/cnc)
