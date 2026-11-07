# Confronto fra revisioni e calibrazione fotografica

Il motore confronta due viste laterali nello stesso sistema metrico. L’allineamento predefinito sovrappone i movimenti centrali. Sono disponibili anche gli assi ruota e la sommità dello sterzo. L’allineamento trasla il riferimento. Le differenze di quota si calcolano dai due progetti risolti prima della traslazione.

```sh
bikecraft drawing-compare corrente.json riferimento.json --anchor rear_axle --format svg > confronto.svg
bikecraft calibrate-photo calibrazione.json
```

Il tool MCP `drawing_compare` accetta `current`, `reference` facoltativo e `anchor` tra `bb`, `rear_axle`, `front_axle` e `head_top`. Restituisce livelli SVG trasparenti, revisioni, punti di riferimento X/Z in millimetri e, quando ci sono due progetti, SVG composto e differenze di quota. Il campo `reference_offset_mm` è la traslazione X/Z del riferimento. Le quote confrontate riguardano telaio e avancorsa. I livelli di confronto omettono griglia, maniglie e annotazioni per lasciare leggibili le sagome. Il comando `compare` continua a esporre le differenze strutturali dei documenti.

## Calibrazione

`photo_calibration` accetta `image_size_px`, `source_points_px` e `target_points_mm`. I primi punti sono misurati in pixel dall’angolo superiore sinistro della foto. I punti di destinazione sono X/Z nel sistema del telaio. La matrice SVG restituita converte i pixel nella vista laterale, il cui asse verticale punta verso il basso. Si ottengono una scala uniforme, una rotazione e una traslazione. I punti devono essere distinti e dentro l’immagine. Prospettiva, distorsione ottica e disallineamento del piano restano fonti di errore.

```json
{
  "image_size_px": [1200, 800],
  "source_points_px": [[220, 480], [850, 505]],
  "target_points_mm": [[-420, 75], [630, 70]]
}
```

Per Studio, il flusso previsto fissa una revisione o apre un progetto di riferimento. Una foto locale si allinea scegliendo due punti e indicando i corrispondenti riferimenti di progetto o coordinate note. Il motore offre già le operazioni native `studio.compare` e `studio.calibrate_photo`. Il dialogo interattivo resta da completare. [Test BikeCraft](../../tests/test_drawing_comparison.py) · [Snapshot in BikeCAD](https://www.bikecad.ca/snapshot) · [Foto in BikeCAD](https://www.bikecad.ca/import_photo)
