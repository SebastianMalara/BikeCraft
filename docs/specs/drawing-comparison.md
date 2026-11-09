# Confronto fra revisioni e calibrazione fotografica

Il motore confronta due viste laterali nello stesso sistema metrico. L’allineamento predefinito sovrappone i movimenti centrali. Sono disponibili anche gli assi ruota e la sommità dello sterzo. L’allineamento trasla il riferimento. Le differenze di quota si calcolano dai due progetti risolti prima della traslazione.

```sh
bikecraft drawing-compare corrente.json riferimento.json --anchor rear_axle --format svg > confronto.svg
bikecraft calibrate-photo calibrazione.json
```

Il tool MCP `drawing_compare` accetta `current`, `reference` facoltativo e `anchor` tra `bb`, `rear_axle`, `front_axle` e `head_top`. Restituisce livelli SVG trasparenti, revisioni, punti di riferimento X/Z in millimetri e, quando ci sono due progetti, SVG composto e differenze di quota. Il campo `reference_offset_mm` è la traslazione X/Z del riferimento. Le quote confrontate riguardano telaio e avancorsa. I livelli di confronto omettono griglia, maniglie e annotazioni per lasciare leggibili le sagome. Il comando `compare` continua a esporre le differenze strutturali dei documenti.

## Studio

Apri **Confronta** dalla vista **Laterale**. **Fissa revisione corrente** conserva il progetto risolto come riferimento. Chiudi il dialogo, modifica o apri un progetto e riapri il confronto. Il nome e l’impronta breve identificano entrambe le revisioni. In **Apri un progetto o cambia allineamento** puoi scegliere un JSON locale e il punto comune. **Quote a confronto** mostra riferimento, valore corrente e differenza. L’opacità agisce sul riferimento. **Scarica confronto SVG** esporta la sovrapposizione dei due disegni. [Morph in GIF](drawing-morph.md) anima il passaggio fra revisioni compatibili.

Dopo una o più modifiche, apri **Cronologia della sessione** sotto il riferimento di progetto. Le modifiche precedenti sono elencate dalla più recente. Selezionane una e scegli **Usa come riferimento**. La legenda identifica l’origine del riferimento e la tabella mostra lo scarto rispetto al documento corrente. Il confronto lascia intatti il documento, Annulla e Ripeti. I punti selezionabili seguono la cronologia di Annulla, fino alle 50 modifiche della sessione, e si azzerano all’apertura di un progetto. La revisione già fissata resta disponibile nel dialogo fino a quando scegli un altro riferimento o la rimuovi. CLI e MCP confrontano gli stessi documenti tramite `studio.compare`.

Scegli **Foto calibrata** e apri un JPG, PNG o WebP locale. Nel dettaglio **Allinea con due punti** scegli A e B sulla foto oppure digita i pixel. Per ogni punto puoi scegliere un datum del progetto o inserire coordinate X/Z note. **Applica calibrazione** posiziona la foto dietro al disegno. Modificare i punti conserva visibile l’ultimo allineamento valido finché applichi il nuovo. La scala resta indicata accanto al nome della foto. Il limite è di 12 MB, 16.000 pixel per lato e 40 megapixel.

Riferimento, foto, opacità e calibrazione restano nella scheda di Studio. Il file JSON del progetto conserva la propria geometria. Lo SVG del confronto è disponibile per due revisioni. La foto viene letta e mostrata localmente in Studio.

## Fonti a confronto

Quando entrambe le revisioni sono presenti e differiscono per provenienza di almeno una quota del telaio, **Fonti a confronto** compare chiuso. Per ogni quota mostra l’evidenza del riferimento e quella corrente, con tipo, riferimento e nota se presenti; l’assenza di evidenza è esplicita. Il confronto riguarda l’evidenza registrata nel telaio, anche nei progetti assemblati. Fonti e note rimangono testo dell’autore. Questa vista non modifica le assunzioni o i progetti.

L’output JSON di `drawing-compare` e di MCP `drawing_compare` include `evidence_changes`. Ogni riga indica il campo e i record `before` (riferimento) e `after` (progetto corrente). La provenienza compare solo nel rapporto JSON e nella vista Studio.

## Esportare le differenze

In **Quote a confronto**, **Scarica differenze CSV** esporta le stesse righe del riepilogo quando sono presenti entrambe le revisioni. Ogni riga include i nomi e le impronte complete delle revisioni, il datum di allineamento, la quota, l’unità, i due valori e lo scarto corrente meno riferimento. Il datum indica come sono sovrapposti i disegni. I valori vengono misurati sui due progetti nei riferimenti indicati dalle rispettive quote.

Il CSV è UTF-8 con virgola come separatore, punto decimale e sei decimali. Le etichette sono in italiano. I nomi che potrebbero essere interpretati come formule sono protetti. Il CSV riguarda le revisioni del progetto. La calibrazione fotografica ha il proprio template.

```sh
bikecraft drawing-compare corrente.json riferimento.json --anchor rear_axle --format csv > differenze.csv
```

Via MCP, `drawing_compare` restituisce la stringa `csv` quando riceve anche `reference`.

## Template della foto calibrata

In **Confronta → Foto calibrata → Template di calibrazione**, scarica la configurazione dopo aver applicato la calibrazione. Il JSON contiene i due punti applicati, i riferimenti X/Z o i datum della bici, l’opacità, la risoluzione e l’impronta SHA-256 del file. Conserva anche la foto. Una copia rinominata funziona se ha gli stessi byte.

Per riusare il template, apri la foto originale nel progetto di destinazione e poi il JSON. Studio ricalcola le coordinate dei datum sulla bici aperta. Le coordinate X/Z esplicite mantengono il loro valore. Una foto diversa, un riferimento non valido o punti coincidenti lasciano intatto l’ultimo allineamento valido. Il template applicato resta nella sessione di Studio e il documento della bici conserva la propria revisione.

## Calibrazione

`photo_calibration` accetta `image_size_px`, `source_points_px` e `target_points_mm`. I primi punti sono misurati in pixel dall’angolo superiore sinistro della foto. I punti di destinazione sono X/Z nel sistema del telaio. La matrice SVG restituita converte i pixel nella vista laterale, il cui asse verticale punta verso il basso. Si ottengono una scala uniforme, una rotazione e una traslazione. I punti devono essere distinti e dentro l’immagine. Prospettiva, distorsione ottica e disallineamento del piano restano fonti di errore.

```json
{
  "image_size_px": [1200, 800],
  "source_points_px": [[220, 480], [850, 505]],
  "target_points_mm": [[-420, 75], [630, 70]]
}
```

Le operazioni native sono `studio.compare` e `studio.calibrate_photo`. La calibrazione è verificata su un caso sintetico con scala e rotazione note. Il confronto diretto con BikeCAD Pro e le prove su una fotografia misurata restano aperti. [Test BikeCraft](../../tests/test_drawing_comparison.py) · [Snapshot in BikeCAD](https://www.bikecad.ca/snapshot) · [Foto in BikeCAD](https://www.bikecad.ca/import_photo)
