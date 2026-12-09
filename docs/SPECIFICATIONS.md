# Compatibilità dei file di progetto

Studio apre i tre formati JSON BikeCraft elencati di seguito. I numeri di versione del telaio e dell’assieme sono indipendenti dalla versione dell’app e da quella del contratto CLI/MCP.

| File | Come riconoscerlo | Cosa accade all’apertura |
| --- | --- | --- |
| Telaio legacy | Quote nel livello principale, per esempio `reach` e `seat_angle`. | Il risolutore produce un telaio con `schema_version: 1` e registra l’origine legacy. |
| Telaio v1 | `schema_version: 1` nel livello principale. | Il risolutore valida unità, convenzioni, geometria, vincoli ed evidenze. |
| Assieme v1 | `assembly_version: 1` con il telaio v1 in `frame`. | Il risolutore valida l’assieme e conserva le sezioni supportate, come ruote, componenti e configurazioni salvate. |

In Studio scegli **Apri JSON**, controlla il disegno e usa **Salva JSON** per scaricare una copia nel formato corrente. Il file sorgente resta disponibile per confronti o recupero. Il limite di apertura in Studio è 512.000 byte. Per una versione rifiutata usa una versione di BikeCraft che supporta quel file e conserva la copia originale.

Per migrare un telaio e confrontare il risultato dalla CLI:

```sh
.venv/bin/bikecraft normalize examples/albarda-m.json > build/albarda-v1.json
.venv/bin/bikecraft compare examples/albarda-m.json build/albarda-v1.json
.venv/bin/bikecraft build build/albarda-v1.json
.venv/bin/bikecraft schema > build/spec-schema.json
```

`normalize` stampa un telaio o un assieme riutilizzabile e lascia intatto il file originale. `compare` confronta telai e separa cambiamenti geometrici, evidenze e vincoli. Per confrontare due assiemi in Studio usa **Confronta** nella vista laterale. `schema` emette il JSON Schema del telaio v1.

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

## Aggiornare le fonti delle quote

In Studio apri **Progetto → Fonti delle quote**. Seleziona una quota numerica del telaio e aggiorna provenienza, riferimento e nota. Puoi passare a un’altra quota prima di salvare. Le quote misurate, importate e di catalogo richiedono un riferimento. **Salva fonti** applica tutte le modifiche in un solo passaggio di annullamento. Le quote, i vincoli e i componenti conservano i valori precedenti.

`bikecraft frame-evidence progetto.json fonti.json` scrive il progetto aggiornato su stdout. `project_evidence(document, changes)` restituisce il documento aggiornato via MCP. Il motore accetta un oggetto come `{"reach":{"basis":"measured","reference":"Banco 17","note":"Misura tra i riferimenti del telaio"}}`. Ogni voce sostituisce l’intero record per quella quota. Un riferimento omesso diventa nullo e una nota omessa diventa vuota. La transazione respinge campi sconosciuti e valori opzionali non presenti nel progetto.

## MCP e build

- `spec_normalize(payload)` valida telai e assiemi. Restituisce il documento normalizzato, i campi assunti e le avvertenze, e indica se ha migrato un telaio legacy.
- `spec_compare(before, after)`: confronta file legacy o v1.
- `document_build(document)`: genera il CAD conservando l’intero documento.

`frame_build(spec)` resta compatibile e registra un documento derivato dalla richiesta. Ogni build salva sia `document.json` sia il vecchio `spec.json`, oltre a `interfaces.json` e ai rapporti CAD. Per conservare evidenze già curate usare `document_build` o la CLI con il documento v1.

## Formati di scambio e archivio

Per il CSV usa i [preset di importazione](IMPORT_PRESETS.md). Per i file `.bcad` usa l’[importazione offline delle quote supportate](specs/bcad-import.md). Dopo la revisione, salva il risultato come progetto JSON BikeCraft. I riferimenti alla fonte rimangono nelle evidenze del progetto.

L’[archivio locale](specs/project-archive.md) conserva revisioni del JSON risolto. Per trasferire una revisione fra installazioni, scarica il suo JSON e riaprilo con **Apri JSON**. Template, preferenze e tavole hanno formati e comandi separati.
