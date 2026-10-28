# Specifiche versionate — schema 1

Un progetto ora può essere salvato come documento contenente `schema_version`, `units`, `conventions`, `geometry`, `evidence` e `origin_format`. I vecchi JSON piatti restano accettati da CLI e strumenti esistenti.

```sh
.venv/bin/bikecraft normalize examples/albarda-m.json > build/albarda-v1.json
.venv/bin/bikecraft compare examples/albarda-m.json build/albarda-v1.json
.venv/bin/bikecraft build build/albarda-v1.json
.venv/bin/bikecraft schema > build/spec-schema.json
```

`normalize` stampa un documento direttamente riutilizzabile, non modifica il file originale. `compare` distingue cambiamenti della geometria da quelli dell’evidenza. `schema` emette JSON Schema per validatori e client.

## Migrazione esplicita

La versione 1 usa millimetri e gradi, sistema destrorso BB/X avanti/Y sinistra/Z alto. Conserva l’interpretazione della vecchia `seat_angle` come corda BB–sommità del piantone. Non converte silenziosamente in angolo della tangente superiore. Versioni, unità e convenzioni non supportate vengono rifiutate.

Per i file legacy: valori presenti → `declared`; campi mancanti completati dal prototipo → `assumed`. Non si può ricostruire retroattivamente la provenienza di un valore da un file piatto. In particolare una vecchia spec completa non diventa un insieme di misure certificate.

## Evidenza per campo

- `declared`: valore fornito, senza verifica indipendente.
- `assumed`: default o scelta provvisoria.
- `imported`: valore importato, con riferimento al documento di origine.
- `measured`: dichiarato misurato; richiede riferimento della misura.
- `catalog`: dichiarato da catalogo; richiede riferimento della fonte.

Il riferimento è una dichiarazione, non una validazione automatica della fonte. L’evidenza è al livello dei campi di FrameSpec: per un’assegnazione tubo copre l’oggetto completo, non ciascun suo sottocampo. Chi modifica una quota deve aggiornare anche l’evidenza pertinente.

L’importatore CSV conserva il suo vecchio risultato `spec` e aggiunge `document`. Le quote importate registrano hash SHA-256 del testo, indice riga (zero-based dopo l’intestazione) e colonna. I default rimangono `assumed` anche dopo salvataggio e riapertura.

## MCP e build

- `spec_normalize(payload)`: valida o migra; restituisce documento, campi assunti e avvertenze.
- `spec_compare(before, after)`: confronta file legacy o v1.
- `document_build(document)`: genera il CAD conservando l’intero documento.

`frame_build(spec)` resta compatibile e registra un documento derivato dalla richiesta. Ogni build salva sia `document.json` sia il vecchio `spec.json`, oltre a `interfaces.json` e ai rapporti CAD. Per conservare evidenze già curate usare `document_build` o la CLI con il documento v1.

## Ambito di BC-004

Questo incremento completa schema, migrazione, confronto e conservazione della provenienza. I [preset salvabili](IMPORT_PRESETS.md) aggiungono unità convertibili e import multi-riga. L’issue BC-004 resta aperta per una prova con un **CSV realmente esportato da BikeCAD**. La fixture presente nel repository è ancora sintetica. Non viene letto il formato proprietario BCAD e non vengono eseguiti script FreeCAD.
