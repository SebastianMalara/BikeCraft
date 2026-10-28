# Preset CSV riutilizzabili

Un preset è un JSON versionato che collega le intestazioni CSV ai campi di FrameSpec. Ogni colonna ha un’unità esplicita: `mm`, `cm`, `m`, `in` per lunghezze; `deg` o `rad` per angoli. Il risultato è sempre un documento v1 in millimetri e gradi.

L’esempio [geometry-table-v1.json](../examples/import-presets/geometry-table-v1.json) corrisponde alle fixture **sintetiche** del repository. Non è un preset ufficiale o già verificato su un export BikeCAD reale.

## Convenzioni e numeri

Il preset richiede `seat_angle_reference=bb_to_seat_top_chord`. BikeCAD può mostrare l’angolo del tratto superiore del piantone: quella colonna non va associata alla corda BB–sommità senza un’altra quota o una conversione geometrica documentata. Il preset rifiuta una convenzione non supportata.

`delimiter` può essere virgola, punto e virgola o tab; `decimal_mark` punto oppure virgola. Sono accettati segno e notazione scientifica; non suffissi di unità o separatori delle migliaia. Nessun formato viene indovinato. Numeri non finiti, celle mancanti, unità dimensionalmente errate e più colonne assegnate allo stesso campo sono rifiutati.

Le intestazioni devono coincidere esattamente, a parte l’eventuale BOM UTF-8 iniziale. Le colonne non mappate vengono elencate nel risultato. Un’eventuale `name_column` fornisce il nome della bici e deve essere separata dalle colonne numeriche.

## CLI

```sh
# Importare tutte le righe e ricevere il report con i documenti
.venv/bin/bikecraft import-csv examples/geometry-table-multi.csv \
  --preset examples/import-presets/geometry-table-v1.json

# Estrarre una sola bici in un documento direttamente costruibile
.venv/bin/bikecraft import-csv examples/geometry-table-multi.csv \
  --preset examples/import-presets/geometry-table-v1.json \
  --row 1 --document > build/imported-v1.json
.venv/bin/bikecraft build build/imported-v1.json

# Salvare e consultare la libreria locale di preset
.venv/bin/bikecraft preset-save examples/import-presets/geometry-table-v1.json
.venv/bin/bikecraft preset-list
.venv/bin/bikecraft preset-schema > build/import-preset-schema.json
```

`--row` è ripetibile e conserva l’ordine richiesto. L’indice è zero-based sulle righe dati logiche dopo l’intestazione; non è il numero di linea fisica del file. `--document` richiede un solo risultato. Senza selezione vengono importate tutte le righe, entro il limite di 100. Sono ammessi al massimo 1 MB di testo UTF-8 per chiamata.

Un errore in una riga selezionata fa fallire l’intera chiamata: nessun documento parziale viene restituito e il CAD non è modificato. La selezione non valida i valori delle righe escluse. La lettura termina quando tutte le righe richieste sono state trovate: non è una certificazione dell’intero file.

## MCP

1. `import_preset_save(preset)` valida e salva la ricetta; restituisce ID e percorso.
2. `import_preset_list()` restituisce ricette valide ed eventuali file corrotti separatamente.
3. `geometry_import_preset(csv_text, preset_id, rows)` converte le righe selezionate.
4. `document_build(document)` costruisce il documento scelto conservandone l’evidenza.

Il vecchio `geometry_import_csv` resta disponibile per importazioni semplici in mm/gradi. Non viene cambiata silenziosamente la sua interpretazione dei numeri.

## Persistenza e riproducibilità

La cartella è configurata dall’host con `BIKECRAFT_PRESET_DIR`; in sua assenza è `presets/` sotto `BIKECRAFT_OUTPUT_DIR` (default `build/bikecraft`). I tool MCP non accettano percorsi arbitrari.

L’ID è lo SHA-256 della rappresentazione JSON canonica del preset. Salvataggi identici riutilizzano lo stesso ID; modifiche producono un altro ID. La pubblicazione del file è atomica, anche con chiamate concorrenti. File corrotti, symlink e contenuti che non corrispondono all’ID sono rifiutati, mai sostituiti silenziosamente.

L’evidenza di ogni quota importata conserva hash del CSV originale, riga, colonna, hash del preset, valore originale e conversione. I campi non presenti restano `assumed`, anche dopo riapertura. Una conversione corretta non conferma l’accuratezza della misura o la correttezza del mapping scelto dall’utente.
