# Tabella di costruzione CSV

In **Esporta disegno → Tabella di costruzione CSV**, il comando **Scarica CSV di costruzione** esporta una riga per il progetto aperto. **Scegli colonne** mostra le quote per telaio, assetto a terra, forcella e ruote. Studio conserva la selezione nel browser. **Ripristina colonne predefinite** torna alla selezione iniziale.

Per confrontare più progetti, apri **Altri progetti** e seleziona file JSON o una cartella locale. La cartella include i JSON al primo livello in ordine alfabetico. Puoi escludere il progetto aperto. I file restano locali e la selezione si svuota chiudendo il dialogo. Un errore indica il file coinvolto e permette di sostituire la selezione mantenendo le colonne. Studio accetta fino a 1.000 progetti, 512 kB per file e 32 MB complessivi per i file scelti.

## Quote, unità e revisione

Ogni riga contiene nome e SHA-256 della revisione normalizzata, uguale a quella della tavola. Gli ID delle colonne terminano in `_mm` o `_deg`. Il CSV usa UTF-8, separatore virgola, punto decimale, fino a sei cifre decimali e terminatori CRLF. Una misura indisponibile produce una cella vuota e `null` nei dati strutturati. Il nome del progetto viene protetto dall’interpretazione come formula nei fogli di calcolo.

**Interasse nel telaio** è la differenza delle coordinate X dei due assi nel sistema del telaio. **Interasse a terra** usa le proiezioni orizzontali nell’assetto con entrambe le ruote appoggiate. Lo stesso criterio distingue le quote dell’avancentro, del carro e dell’angolo sterzo. Il piantone riporta quote nominali. La distinta di taglio e le coordinate della dima restano disponibili nei [CSV d’officina](workshop-report.md).

**Riferimento delle coordinate.** Ogni quota che dipende dal riferimento aggiunge in coda una colonna `<id>_reference`. `frame` indica gli assi nominali del telaio, con il movimento centrale nell’origine. `ground` indica entrambe le gomme appoggiate su un terreno orizzontale con le altezze dichiarate; in un assieme vale l’assetto montato, abbassamento compreso. Per esempio `head_angle_deg` è nel telaio, mentre `reach_mm`, `stack_mm`, `bb_drop_mm` ed `effective_top_tube_mm` sono a terra. Lunghezze dei tubi, larghezze e misure delle ruote non dipendono dal riferimento e non aggiungono colonne. Le colonne esistenti mantengono nome, ordine e valori: chi legge per nome, o per posizione fino all’ultima colonna precedente, non deve cambiare nulla, mentre chi pretende un numero fisso di colonne deve accettare quelle nuove. Il catalogo dei campi riporta `reference` per ogni colonna.

## CLI e MCP

```sh
bikecraft construction --list-fields
bikecraft construction strada.json gravel.json --fields reach_mm,stack_mm,bb_drop_mm > geometrie.csv
bikecraft construction progetti/ --fields head_angle_deg,wheelbase_frame_mm,wheelbase_ground_mm > confronto.csv
```

`--fields` usa gli ID nell’ordine richiesto. Se omesso, usa le colonne predefinite. MCP `construction_fields` restituisce l’elenco con unità, gruppi e selezione predefinita. MCP `construction_table` accetta `documents` e l’elenco facoltativo `fields`. Restituisce il CSV e le righe strutturate nello stesso ordine, con i valori allineati alle definizioni delle colonne. Le operazioni native sono `studio.construction_fields` e `studio.construction`.

La tabella BikeCraft usa un insieme esplicito di quote risolte. Il confronto con i CSV e con le configurazioni di BikeCAD Pro resta aperto. [Test BikeCraft](../../tests/test_construction_table.py) · [CSV singolo BikeCAD](https://www.bikecad.ca/exporting_csv_file) · [CSV multiprogetto BikeCAD](https://www.bikecad.ca/tabulate)
