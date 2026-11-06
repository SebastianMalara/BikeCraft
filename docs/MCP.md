# Collegare un agente a BikeCraft

Il server usa l’SDK Python MCP ufficiale 1.30.0, stdio. Il client deve avviare il processo; non serve un servizio HTTP. Ogni richiesta di build apre il proprio SolidCraft headless: più richieste non condividono un documento CAD.

Esempio per un client che accetta `mcpServers` (adattare i percorsi su un altro computer):

```json
{
  "mcpServers": {
    "bikecraft": {
      "command": "/Volumes/Workspace/Repos/BikeCraft/.venv/bin/bikecraft-mcp",
      "env": {
        "BIKECRAFT_SOLIDCRAFT_CLI": "/opt/homebrew/bin/solidcraft-cli",
        "BIKECRAFT_OUTPUT_DIR": "/Volumes/Workspace/Repos/BikeCraft/build/bikecraft"
      }
    }
  }
}
```

Il file `examples/mcp-server.json` contiene questa configurazione. Non viene applicata automaticamente alle impostazioni personali del client. Il server è stato verificato con un client MCP reale via stdio.

## Strumenti

| Strumento | Input principale | Risultato |
|---|---|---|
| `catalog_search` | query, kind, dimensions, interface, geometry_status opzionali | Record filtrati; compatibilità non valutata |
| `catalog_validate` | payload catalogo | Validazione schema, unità, ID e riferimenti alle fonti; nessuna installazione |
| `catalog_sources` | nessuno | Fonti e criteri di cura |
| `tube_cut` | codice, lunghezza, taglio iniziale, inversione | Stazioni/spessori e volume |
| `geometry_import_csv` | testo CSV, mappa colonne, riga, separatore | Spec, campi importati e default espliciti |
| `frame_solve` | spec | Punti, tubi, assetto, avvertenze |
| `frame_draw` | spec, view: `side` o `top` | Disegno SVG generato dalla stessa geometria del CAD |
| `assembly_mass_properties` | document, changes opzionale | Inventario con masse, fonti, posizioni e incertezza; [convenzioni](specs/mass-bom.md) |
| `assembly_drivetrain` | document, changes opzionale | Trasmissione generica, riferimenti e rapporti; [convenzioni](specs/drivetrain-assembly.md) |
| `assembly_front_end` | document telaio/assieme, changes opzionale | Aggiunta o modifica di forcella e cockpit generici; documento e riferimenti risolti |
| `assembly_solve` | document | Profili delle ruote montate, riferimenti agli assi e assetto a terra |
| `assembly_draw` | document, view: `side`, `top` o `cockpit` (con avantreno) | Disegno SVG dell'assieme |
| `assembly_build` | document | Assieme SolidCraft, STEP e verifiche dimensionali |
| `frame_plan` | spec | Comandi deterministici e limiti |
| `frame_build` | spec | Percorsi dei nuovi artefatti e stato |
| `build_job_start` | document, idempotency_key e source_job_id opzionali | Job persistente nuovo o aggiornamento da una sorgente verificata; [contratto](specs/cad-revision-updates.md) |
| `build_job_status` | job_id | Stato del job e verifica degli artefatti |
| `build_job_cancel` | job_id | Richiesta di annullamento; attendere lo stato terminale |
| `build_job_retry` | job_id | Nuovo tentativo con lo stesso ID, se motore e input coincidono |
| `catalog_export_database` | nessuno | Nuovo SQLite in cartella univoca |
| `frame_interfaces` | spec | Datum del telaio e convenzioni degli assi |
| `component_place` | request con source/target | Trasformazione rigida; compatibilità non valutata |

`spec` è validata tramite Pydantic: i campi sconosciuti e le misure non finite vengono rifiutati. `{}` seleziona il caso dimostrativo Albarda; i default non sono misure universali di biciclette. Usare il JSON completo per una build riproducibile.

Esempio:

```json
{"spec":{"name":"Albarda M, prova reach +20","reach":402}}
```

Per un tubo il lato iniziale corrisponde all’estremità verniciata Columbus; con `reverse=true` è l’estremità opposta. `trim_start` e `trim_end` sono rimozioni dal grezzo orientato, non percentuali di scala.

Il server non espone shell, codice Python libero o comandi CAD arbitrari. I comandi CAD sono prodotti internamente. Una build crea sempre una cartella nuova, ha un timeout di cinque minuti e registra lo stato di fallimento; gli artefatti parziali non sono risultati validati.

## CSV e BikeCAD

BikeCAD permette di configurare le colonne esportate: [documentazione ufficiale CSV](https://www.bikecad.ca/tabulate). Ha anche un [export Python per FreeCAD](https://www.bikecad.ca/freecad_export); questo prototipo non lo esegue né lo converte.

L’importatore BikeCraft accetta **una tabella con intestazioni e una bici per riga**. Il percorso con preset supporta anche l’export verticale italiano BikeCAD Pro 20.1, verificato su una fixture reale: [prova CSV](research/bikecad-csv-validation.md). Numeri senza suffissi, millimetri e gradi, punto decimale; separatore virgola, punto e virgola o tab.

Mappa di esempio per `examples/geometry-table.csv`:

```json
{"Reach":"reach","Stack":"stack","HA":"head_angle","HT":"head_length","SA":"seat_angle","ST":"seat_length","CS":"chainstay","Drop":"bb_drop"}
```

Il risultato elenca i campi completati con default. Non accettarli come quote rilevate dal file.

Il contratto dei nuovi datum e del posizionamento è descritto in [INTERFACES.md](INTERFACES.md). L’elenco aggiornato è disponibile attraverso `tools/list` del server.

Gli strumenti `spec_normalize`, `spec_compare` e `document_build` gestiscono documenti versionati e preservano la provenienza. Vedere [SPECIFICATIONS.md](SPECIFICATIONS.md). I vecchi strumenti che ricevono `FrameSpec` restano disponibili.

`import_preset_save`, `import_preset_list` e `geometry_import_preset` aggiungono preset persistenti, conversioni di unità esplicite e import multi-riga. Formato e limiti: [IMPORT_PRESETS.md](IMPORT_PRESETS.md).

I [job persistenti](specs/build-jobs.md) espongono cancellazione, ripetizione e recupero dopo il riavvio, con i limiti di timeout e piattaforma dichiarati. CLI, Studio e MCP condividono lo stesso gestore.

## Libreria e provenienza

`component_library`, `component_preset_validate`, `component_library_validate`, `component_preset_extract`, `component_preset_apply` e `component_presets_inspect` elencano e riusano preset generici. L’applicazione restituisce documento proposto, differenze e avvisi senza sovrascrivere file; il progetto conserva la revisione applicata. `component_asset_verify` riceve bytes STEP base64 limitati, mai un percorso host arbitrario: controlla hash, unità supportate e datum dichiarato, senza certificare geometria, fedeltà vendor o diritti. `catalog_manifest` e `catalog_source_verify` espongono impronte e confronto con bytes forniti, senza verificare URL online. [Contratto e limiti](specs/component-library.md).
