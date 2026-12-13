# Collegare un agente a BikeCraft

Il server usa l’SDK Python MCP ufficiale 1.30.0, stdio. Il client deve avviare il processo; non serve un servizio HTTP. Ogni richiesta di build apre il proprio SolidCraft headless: più richieste non condividono un documento CAD.

Esempio per un client che accetta `mcpServers`: sostituire **entrambi** i percorsi `/PERCORSO/AL/CHECKOUT` con lo stesso checkout assoluto, dopo aver installato l’ambiente e compilato il core nativo:

```json
{
  "mcpServers": {
    "bikecraft": {
      "command": "/PERCORSO/AL/CHECKOUT/.venv/bin/python",
      "args": [
        "-m",
        "bikecraft.server"
      ],
      "env": {
        "PYTHONPATH": "/PERCORSO/AL/CHECKOUT/src"
      }
    }
  }
}
```

Il file `examples/mcp-server.json` contiene questo modello da adattare. `PYTHONPATH` lega il processo a quel checkout anche se la venv è stata installata in modalità editable da un’altra copia. Non viene applicata automaticamente alle impostazioni personali del client. Il server è stato verificato con un client MCP reale via stdio.

## Local parts library (Rust CLI and MCP)

Build the Rust CLI with `cargo build --release --locked -p bikecraft-cli`.
Configure the client to launch the resulting `bikecraft` binary over stdio,
with arguments `["--parts-dir", "/path/to/library", "mcp"]`. The library
directory is selected by `--parts-dir`, then `BIKECRAFT_PARTS_DIR`, then
`~/Documents/BikeCraft/Parts`. CLI and MCP use the same directory and keep
one `<id>.bcpart.json` per record. MCP clients exchange JSON values and
references. The launch configuration controls the directory.

### Review a datasheet draft

1. Use `parts_kinds` with `kind: "fork"` or `"tube"` to get units, datums,
   required fields and project mappings. Create a [v1 part envelope](specs/parts-format-v1.md)
   with the printed reading in `record.printed`, the parsed value and its
   citation in `record.field_sources`. Attach the document title, page or
   section, URL or bare filename, official status and hash if available.
   Use separate source entries for fields on different pages. Document URLs
   use HTTP or HTTPS and carry no credentials. For a measurement, use
   `measurement.covers` to list measured values present in the record,
   such as `thickness.1`. Unknown fields are warnings while drafting and
   block confirmation. Leave missing facts absent; only a measured value
   in mm may be null while it is unknown.
2. Run `parts_validate` with the `local` profile to find readiness errors.
   Call `parts_draft_create` or run
   `bikecraft parts new --kind fork --file draft.bcpart.json`. A draft may
   retain missing values. Use `parts_draft_update` with the current
   revision to repair it from MCP.
3. Find it with `bikecraft parts list --status draft` and inspect it with
   `bikecraft parts show user:my-fork`. To edit, save the envelope with
   `show user:my-fork --json`, then run
   `bikecraft parts update user:my-fork --revision 1 --file repaired.bcpart.json`
   using the actual revision. Add `--convert-axial` when the supplied
   envelope marks axle-to-crown as axial and records its offset.
4. Run `bikecraft parts confirm user:my-fork` in a terminal. The review
   groups values by their cited sources and shows the original text, parsed
   value, units, page and any recorded conversion or conflict. Acknowledge
   each geometry driver, conversion and conflict individually. Acknowledgements
   for other fields are grouped by source. Missing required facts block
   confirmation. For a script operated by the reviewer, `show --json --review`
   returns the current revision and check tokens. Pass the revision and
   each reviewed token as a separate `--check` to `confirm --json`.
   Changed evidence invalidates the affected tokens.
5. Filter by `status: "ready"` when choosing user parts for a project. The
   CLI `bikecraft parts apply project.json user:my-fork fork` and MCP
   `part_apply` both return a proposed `document`, `changes` and
   `warnings`. Review the proposal before saving it. A reference can
   also be `catalog:<id>` or a bare catalog ID. Choose `variant` when
   a curated component has several project variants. Project tool schemas
   accept the `geometry.parts_used` snapshots and tube assignment revisions
   carried by proposals. A pinned tube keeps its digest as part of its stock
   key and uses its declared material. Pass the full key as `stock.pieces[].spec`
   in `frame_workshop` to match stock in hand. A stock tube can be applied to
   an existing slot after removing any custom profile for that slot. A
   pinned preset carries its `part` link and the corresponding project
   copy. Use `part_apply` to mount the part in another project and pin its
   copy there.

### Transfer and storage

Export with `bikecraft parts export user:my-fork -o my-parts.bcparts.json`
or supply `--all`. Download the MCP export's `bundle` as JSON with the
returned filename, then import that file into Studio's My parts library.
Export a file from Studio to move it back. Browser profiles keep separate
libraries. Use `--backup` only for personal backups that carry private notes
and draft inputs. Ordinary sharing leaves those fields out.

Use `bikecraft parts import my-parts.bcparts.json --dry-run` to preview
validation, local and incoming records, and conflicts. The CLI keeps identical
facts and their local notes. Pass `--on-conflict keep|replace|both` for changed
facts and `--skip-invalid` to import the valid entries from a structurally
valid bundle. Without it, invalid entries stop the batch. MCP imports create
drafts and protect ready records from replacement. A CLI delete moves a
record to `.deleted/`, which also keeps the previous revision after an
import replacement. Projects retain their pinned copies.

`parts kinds --json-schema` prints the envelope schema.
`parts validate --json` returns the core validation report.
CLI exit codes are `0` for success, `1` for validation or incomplete review,
`2` for usage or I/O errors, and `3` for conflicts or stale revisions.
An unreadable or invalid library file is skipped and reported by filename on
standard error (the MCP server log). Operations on other parts keep their
usual exit codes. A command that targets the unreadable file exits with
`2` and preserves the file for repair.
For details on fields and bundle format, see [Parts format v1](specs/parts-format-v1.md).

| Rust MCP tool | Input | Result |
| --- | --- | --- |
| `parts_kinds` | `kind?` | Fields, units and datums |
| `parts_list` | `kind?`, `status?`, `query?` | Summaries with references, revisions and digests |
| `parts_get` | `ref` | Part envelope |
| `parts_validate` | One of `part`, `bundle`, `ref`, with optional `profile` | Validation report |
| `parts_draft_create` | `part` | New draft reference, revision and validation |
| `parts_draft_update` | `ref`, `revision`, `part` | Updated draft or conflict |
| `parts_export` | `refs`, `purpose?` (`share` or `contribution`) | Bundle, filename and optional contribution validation |
| `parts_import_preview` | `bundle`, `on_conflict?` | Proposed action for each entry |
| `parts_import` | `bundle`, `on_conflict?` | Import result; saved records are drafts |
| `part_apply` | `document`, `ref`, `slot`, `variant?`, `trim_start?`, `reverse?`, `gear_rows?` | Proposed project and diff |

MCP contribution exports are unsigned previews. The CLI's
`parts export --contribution` validates the public copy and asks the person
running it to accept the contributor declaration before writing the file.
The Rust MCP tool list contains draft and transfer operations. Confirmation,
deletion and declaration acceptance are local CLI actions. Publication is a
separate workflow.

## Strumenti

| Strumento | Input principale | Risultato |
|---|---|---|
| `catalog_search` | query, kind, dimensions, interface, geometry_status opzionali | Record filtrati; compatibilità non valutata |
| `catalog_coverage` | nessuno | Conteggi dichiarati per tipo, famiglia e provenienza; fonti e compatibilità non verificate |
| `catalog_validate` | payload catalogo | Validazione schema, unità, ID e riferimenti alle fonti; nessuna installazione |
| `catalog_sources` | nessuno | Fonti e criteri di cura |
| `tube_cut` | codice, lunghezza, taglio iniziale, inversione | Stazioni/spessori e volume |
| `geometry_import_csv` | testo CSV, mappa colonne, riga, separatore | Spec, campi importati e default espliciti |
| `project_review` | document | Elenca gli stessi controlli da rivedere mostrati in Studio, con codici e riferimenti stabili. [Perimetro](specs/studio-ux.md#controlli-di-studio-da-cli-e-mcp) |
| `project_archive_save` | document | Archiviazione locale idempotente, con nome, tipo, data e identificatore della revisione. [Contratto](specs/project-archive.md) |
| `project_archive_list` | query, limit, before facoltativi | Metadati filtrati per nome, dal più recente, con cursore per la pagina successiva. |
| `project_archive_get` | revision | Progetto archiviato completo dopo verifica dell’impronta. |
| `project_share_export` | document | Cifra un progetto per la consegna offline. Restituisce file Base64 e chiave sensibile separati. [Contratto](specs/project-archive.md#condivisione-privata-offline) |
| `project_share_open` | file_base64, key | Autentica e riapre un progetto cifrato. [Contratto](specs/project-archive.md#condivisione-privata-offline) |
| `project_share_publish` | origin, share_path, owner_token_path, read_token_path, ttl_seconds facoltativo | Pubblica esplicitamente una busta locale; restituisce URL e scadenza, salva il token di lettura in un nuovo file privato. |
| `project_share_fetch` | url, read_token_path, destination | Scarica la busta in un nuovo file locale senza decifrarla. |
| `project_share_revoke` | url, owner_token_path | Revoca i download futuri della condivisione. |
| `project_task_change_stem` | document, parameters, context, archive facoltativo | Propone il cambio di attacco manubrio e verifica lunghezza, angolo e spostamento del morsetto. |
| `project_task_check_cage` | document, parameters, context, archive facoltativo | Verifica l’allineamento nominale di un portaborraccia rispetto agli attacchi. |
| `project_task_import_yoke` | document, parameters, step_base64, context, archive facoltativo | Importa e misura uno yoke STEP in SolidCraft isolato. |
| `project_task_mount_supplied_accessory` | document, kind, parameters, target, step_base64, corridor_check o capsule_check facoltativo | Verifica quote e hash di una gabbia o di un adattatore STEP fornito, lo posiziona in uno studio CAD separato e conserva il file sorgente. Può verificare il cilindro o la capsula di approccio nominale di un boss dichiarato. [Contratto](harnesses/project-tasks.md#gabbia-o-adattatore-step-fornito-dallutente) |
| `project_task_mount_supplied_yoke` | document, parameters, target, step_base64, chainring_id, check_rear_tire, check_crank_arms, check_crank_sweep e check_chainstay_crank_sweep facoltativi | Verifica e posiziona uno STEP fornito. Può confrontarlo con la corona dichiarata, lo pneumatico posteriore e le pedivelle modellate nella posa salvata o sul giro completo. Il giro può essere confrontato anche con i foderi bassi espliciti. [Contratto](harnesses/project-tasks.md#yoke-step-fornito-dallutente) |
| `project_task_mount_catalog_reference` | document, component_id, target facoltativo | Inserisce uno STEP del catalogo in una copia CAD allineata al datum. Restituisce STEP, SolidCraft, rapporto e licenza. [Contratto](harnesses/project-tasks.md#riferimento-step-del-catalogo) |
| `project_task_get` | revision, include_step facoltativo | Riapre un rapporto di task e può restituire lo STEP originale. [Contratto](harnesses/project-tasks.md) |
| `project_template_extract` | document, kind | Template versionato per progetto, geometria, componenti, quote, note, livrea o impostazioni del ciclista. [Contratto](specs/project-templates.md) |
| `project_evidence` | document, changes | Sostituisce le evidenze delle quote numeriche di telaio indicate, con modifica atomica. [Contratto](SPECIFICATIONS.md#aggiornare-le-fonti-delle-quote) |
| `project_template_apply` | document, template | Progetto aggiornato con un solo gruppo sostituito e convalidato. |
| `project_rider` | document, configuration, phase_deg e include_frames opzionali | Calcola la postura sagittale e gli intervalli angolari campionati. Con `include_frames=true` restituisce anche le 72 pose ordinate del giro. [Studio](specs/rider-study.md) |
| `assembly_rider` | document, configuration | Salva le impostazioni del manichino nel documento, oppure le rimuove con `null`. [Studio](specs/rider-study.md) |
| `project_fit` | document, scheme e measurements opzionali | Confronta quote di sella, cockpit, pedivella e manichino, con misure mancanti o stimate, scarti e applicabilità. `scheme="rider-direct"` seleziona il rilievo del ciclista. [Fit](specs/fit-advisor.md) |
| `project_fit_apply` | document, target, scheme e measurements opzionali | Applica un obiettivo con i vincoli del progetto. `rider_anatomy` aggiorna le sole misure indicate nello schema. [Fit](specs/fit-advisor.md) |
| `project_uci` | document, profile e measurements facoltativi | Controllo dimensionale UCI parziale, con limiti e origine delle misure. [Contratto](specs/uci-checks.md) |
| `frame_solve` | spec | Punti, tubi, assetto, avvertenze |
| `frame_workshop` | document, origine, inclinazione e prolunghe opzionali | Quote d’attrezzaggio e distinta di taglio, anche come CSV. [Convenzioni](specs/workshop-report.md) |
| `frame_miter_cnc` | document, joint, machine, end_joint e head_diameters_mm opzionali | Traccia e G-code LinuxCNC X/A di sola simulazione (`scope` `simulation_only`) per un’estremità tonda. Con `end_joint` restituisce due programmi in `programs` per un tubo diritto. Con `machine.drill` aggiunge `drill` con coordinate degli attacchi e programma di foratura separato per il backplot. [Profilo e limiti](specs/miter-cnc.md) |
| `frame_miter` | document, joint, head_diameters_mm, output e paper opzionali | Riepilogo per sorgente diritta circolare o ovale a sezione costante. `top_seat` studia il giunto dell’orizzontale sul piantone e usa `seat_joint_inset` dal progetto. `seat_bb` sviluppa la sgolatura del piantone sul movimento, con la linea del piano del telaio e la tangente inferiore per un piantone piegato. `down_bb_seat` combina movimento e tratto inferiore del piantone. `svg`, `pdf` o `dxf` per la dima 1:1. `profile` per i punti campionati. [Convenzioni](specs/miter-templates.md) |
| `project_annotations` | document, annotations | Sostituisce quote e note della vista laterale. [Contratto](specs/drawing-annotations.md) |
| `drawing_sheet` | document e impostazioni facoltative | Tavola SVG fisica con scala, revisione, carattere e lingua del cartiglio. Accetta anche un template di tavola da Studio. [Contratto](specs/drawing-sheet.md) |
| `drawing_dxf` | document, view opzionale | Vista DXF 1:1 in millimetri con revisione e livelli di linework |
| `drawing_pdf` | pages (document, vista e impostazioni per pagina) | PDF vettoriale in Base64 e metadati ordinati per pagina. [Contratto](specs/drawing-sheet.md#pdf-vettoriale) |
| `drawing_image` | documento, vista, formato e larghezza oppure impostazioni tavola e dpi | PNG, JPG o BMP in Base64 con dimensioni e revisione. [Contratto](specs/drawing-sheet.md#png-jpg-e-bmp) |
| `drawing_batch` | pages e formato SVG o PDF | Archivio ZIP con una tavola per elemento e indice con revisioni. [Contratto](specs/drawing-sheet.md#esportazione-in-blocco) |
| `construction_fields` | — | Quote di costruzione, unità e colonne predefinite. [Contratto](specs/construction-table.md) |
| `construction_table` | documents, fields facoltativo | CSV configurabile e righe strutturate con revisione per 1–1000 progetti. [Contratto](specs/construction-table.md) |
| `drawing_compare` | current, reference, anchor e language facoltativi | Livelli laterali, revisioni, allineamento e differenze di quota. Con un riferimento include il CSV delle differenze. [Contratto](specs/drawing-comparison.md) |
| `photo_calibration` | dimensioni, due punti in pixel, due punti X/Z e language facoltativa | Matrice di similarità per sovrapporre la foto. [Contratto](specs/drawing-comparison.md#calibrazione) |
| `morph_gif` | start, end, language e impostazioni facoltative | GIF geometrico in Base64 con revisioni e quote campionate. [Contratto](specs/drawing-morph.md) |
| `rider_gif` | document, configuration, phase_deg, frame_count, width_px, delay_ms e repeat facoltativi | GIF laterale di un giro con revisione, configurazione effettiva, camera e fasi campionate. [Contratto](specs/drawing-morph.md#gif-della-pedalata) |
| `steering_gif` | documento, angoli e opzioni facoltative | GIF in pianta con revisione, camera e pose campionate. [Contratto](specs/drawing-morph.md#gif-dello-sterzo) |
| `project_drawing` | document, view e chainline opzionali | SVG con annotazioni laterali o quote di linea catena in pianta (`active` o `mean`) |
| `frame_draw` | spec, view: `side` o `top` | Disegno SVG generato dalla stessa geometria del CAD |
| `assembly_mass_properties` | document, changes opzionale | Inventario e baricentro con incertezze di massa, posizione e appoggi. [Convenzioni](specs/mass-bom.md) |
| `assembly_drivetrain` | document, changes opzionale | Trasmissione generica, riferimenti e rapporti; [convenzioni](specs/drivetrain-assembly.md) |
| `assembly_front_end` | document telaio/assieme, changes opzionale | Aggiunta o modifica di forcella e cockpit generici. `changes.suspension` accetta corsa e compressione in mm. [Convenzioni](specs/parametric-components.md#forcella-sospesa) |
| `front_stack_check` | document assieme, measurements facoltative | Riporta lo sviluppo assiale nominale fino alla sommità dell’attacco e identifica le misure mancanti. [Riferimento](specs/parametric-components.md#sviluppo-assiale-fino-alla-sommità-dellattacco) |
| `project_boss_access` | document, configuration | Capsula utensile dichiarata per boss e limiti rispetto a borracce, tubi del telaio e anelli gabbia opzionali; piantone standard curvo esplicitamente non valutato. [Contratto](specs/accessory-mounts.md#accesso-nominale-ai-boss) |
| `project_cable_steering` | document, configuration | Campiona i percorsi delle guaine dichiarati intorno all’asse di sterzo. Restituisce stati per posa e inviluppi dei campioni fattibili. [Contratto](specs/cable-routing.md#studio-di-sterzata-campionata) |
| `brake_bolt_projection_check` | configuration, bolt_1 e bolt_2 facoltativi | Confronta le due sporgenze dichiarate delle viti del Flat Mount posteriore SRAM diretto. [Riferimento](specs/disc-brake-assembly.md#sporgenza-delle-viti-flat-mount-posteriori-sram) |
| `brake_post_mount_thread_check` | configuration, boss_1 e boss_2 facoltativi | Confronta le profondità dichiarate di filetto completo nei due supporti Post Mount SRAM della forcella o del telaio selezionato. [Riferimento](specs/disc-brake-assembly.md#profondità-di-filetto-dei-supporti-post-mount-posteriori-sram) |
| `brake_post_mount_lateral_check` | configuration, hub_standard, offset_mm, uncertainty_mm, evidence facoltativi | Confronta la quota laterale X dichiarata del Post Mount posteriore con il nominale SRAM per il mozzo selezionato. [Riferimento](specs/disc-brake-assembly.md#posizione-laterale-dellattacco-post-mount-posteriore-sram) |
| `brake_zipp_rotor_seat_check` | configuration, hub_standard, offset_mm, uncertainty_mm, evidence facoltativi | Confronta la faccia di appoggio del rotore dei mozzi posteriori Zipp a sei viti con la quota D di fonte. [Riferimento](specs/disc-brake-assembly.md#faccia-di-appoggio-del-rotore-sui-mozzi-posteriori-zipp-a-sei-viti) |
| `brake_rear_flat_mount_height` | rotor_diameter_mm, datums | Misura la quota A dall’asse posteriore alle facce di appoggio Flat Mount e confronta il nominale SRAM. [Riferimento](specs/disc-brake-assembly.md#altezza-delle-facce-flat-mount-posteriori-sram) |
| `brake_rear_flat_mount_thickness` | nominal_thickness_mm, datums | Confronta lo spessore dei due boss Flat Mount posteriori tra sede rondella e appoggio pinza. [Riferimento](specs/disc-brake-assembly.md#spessore-dei-boss-flat-mount-posteriori-sram) |
| `brake_rear_flat_mount_lateral` | hub_spacing_mm, datums | Misura la quota C dalla battuta lato freno al centro delle cave Flat Mount posteriori secondo SRAM. [Riferimento](specs/disc-brake-assembly.md#offset-laterale-delle-cave-flat-mount-posteriori-sram) |
| `brake_front_flat_mount_bracket` | rotor_pair, datums | Misura A e B della forcella SRAM Flat Mount con staffa anteriore. Confronta anche l’offset laterale e la profondità del filetto completo se dichiarati. [Riferimento](specs/disc-brake-assembly.md#quote-a-e-b-del-flat-mount-anteriore-sram) |
| `brake_front_flat_thru_slots` | datums | Confronta le due quote di sezione delle cave della forcella SRAM Flat Thru. [Riferimento](specs/disc-brake-assembly.md#dimensioni-delle-cave-flat-thru-anteriori-sram) |
| `brake_rear_flat_mount_report` | request | Raccoglie A, C, interasse e spessore boss su datumi condivisi, separando nominali, tolleranze e verifiche mancanti. [Riferimento](specs/disc-brake-assembly.md#rapporto-cumulativo-flat-mount-posteriore) |
| `brake_is_fork_hole_check` | configuration, spacing, upper_bore e lower_bore facoltativi | Confronta interasse e diametri dei due fori dell’attacco IS della forcella secondo SRAM. [Riferimento](specs/disc-brake-assembly.md#fori-dellattacco-is-della-forcella-secondo-sram) |
| `brake_is_rear_mount_report` | request | Confronta interasse, fori, distanze dall’asse, spessori e battute di un attacco IS posteriore con la tavola Shimano C-074. [Riferimento](specs/disc-brake-assembly.md#attacco-is-posteriore-secondo-shimano) |
| `brake_paul_racer_reach_check` | reach_mm, uncertainty_mm, evidence | Confronta la portata diagonale dichiarata del Paul Racer Center Mount con la scheda prodotto. [Riferimento](specs/disc-brake-assembly.md#portata-del-paul-racer-center-mount) |
| `brake_is_fork_axle_check` | configuration, datums facoltativi | Confronta le distanze degli assi misurati dei due fori dall’asse ruota con il disegno SRAM IS anteriore. [Riferimento](specs/disc-brake-assembly.md#posizione-dei-fori-is-rispetto-allasse-ruota) |
| `brake_is_fork_thickness_check` | configuration, upper_lug e lower_lug facoltativi | Confronta gli spessori dichiarati delle alette IS della forcella secondo SRAM. [Riferimento](specs/disc-brake-assembly.md#spessore-delle-alette-is-della-forcella) |
| `project_steering` | document, analysis, angle_deg, step_deg, tolerance_mm e mounted_clearance facoltativi | Posa e limiti di sterzata per scarpe o avantreno. `mounted` confronta sfere delle mani e capsule delle leve dichiarate con borracce fisse, con `include_frame_bag` la borsa modellata se presente e, con `include_frame_tubes`, con sterzo, orizzontale e obliquo. [Contratto](specs/steering-study.md#mani-leve-e-borracce-sul-telaio) |
| `project_fork_steering_envelope` | document, from_deg, to_deg, max_step_deg, max_step_mm e tolerance_mm facoltativi | Limiti continui conservativi gomma–obliquo su sterzo e compressione, con limite di 256 pose. [Contratto](specs/steering-study.md#sterzo-e-compressione-congiunti) |
| `project_fork_travel` | document, max_step_mm, tolerance_mm e steering_angle_deg facoltativi | Campioni e intervalli lungo tutta la corsa, a un angolo di sterzo fisso (0° per default), per gomma–obliquo e gomma–corona. [Contratto](specs/steering-study.md#corsa-completa-della-forcella) |
| `project_rear_triangle` | document, configuration completa opzionale | Carro generico, OLD e riferimenti distinti, [ponticelli opzionali](specs/rear-triangle.md#ponticelli-dei-foderi) |
| `assembly_solve` | document | Profili delle ruote montate, riferimenti agli assi e assetto a terra |
| `assembly_draw` | document, view: `side`, `top` o `cockpit` (con avantreno) | Disegno SVG dell'assieme |
| `assembly_build` | document | Assieme SolidCraft, STEP e verifiche dimensionali |
| `freecad_build` | document | File nativo `.FCStd` verificato per i profili supportati. [Perimetro e runtime](specs/freecad-export.md) |
| `freecad_step` | document | STEP dei solidi, riaperto in FreeCAD e verificato in millimetri. Il rapporto include SHA-256 e numero di corpi verificati. [Perimetro e runtime](specs/freecad-export.md) |
| `freecad_build` / `freecad_step` | document grafo `kind: graph` | Profilo host `explicit-general-graph-v1`: solo i membri dichiarati; datum e joint restano riferimenti. Con `coaxial_butt`, facce anulari corrispondenti in corpi separati, senza saldatura. [Contratto](specs/general-graph.md#giunto-coassiale-di-testa) |
| `freecad_build` / `freecad_step` | document beam salvato | Profilo `explicit-beam-graph-v1`: otto membri dichiarati senza piantone. Con supporto posteriore, `explicit-beam-graph-rear-v1`: due piastre del telaio, nove corpi; l’asse resta un datum. [Perimetro](specs/beam-study.md#export-freecad-e-step-del-beam-esplicito) |
| `freecad_build` / `freecad_step` | document long-john salvato con profilo tie | `nominal-long-john-tie-v1`: due occhi anulari ai centri solver, datum separati e 18 corpi/solidi. Due pose campione, non l’intera corsa. [Contratto](specs/bakfiets-study.md#interfacce-del-tirante-profilo-opt-in) |
| `freecad_build` / `freecad_step` | documento power-unit con `mounting_support` | `power-unit-mount-plate-v1`: piastra parametrica e due fori derivati dalle coppie solver; un corpo/solido. [Contratto](specs/power-unit-study.md#supporto-di-montaggio-opt-in) |
| `freecad_build` / `freecad_step` | documento tandem con `rear_bb` | `nominal-planar-tandem-rear-bb-v1`: scatola posteriore indipendente, due facce e 11 corpi/solidi. [Contratto](specs/tandem-study.md#movimento-posteriore-opt-in) |
| `freecad_build` / `freecad_step` | telaio salvato senza piantone | `seat-tube-less-frame-members-v1`: cinque membri materiali, nessun piantone proxy; con `rear_triangle` dichiarato `seat-tube-less-frame-explicit-rear-v1`, 11 corpi e nessun retrotreno implicito (fixture collegata con `start_host` e `end_on_dropout`: `frame_connectivity` restituisce `nominal_connected`); fit/preview restano rifiutati. [Contratto](specs/frame-topology.md#telaio-senza-piantone-materiale-connettività-e-cad-conservativo) |
| `project_wizard` | action, draft, answers, move e version facoltativi | Avvio, ripresa, modifica e conferma della [bozza portabile](specs/project-wizard.md); `version: 2` avvia il wizard bici (uso, topologia, profilo del ciclista, preferenza di postura) |
| `frame_plan` | spec | Comandi deterministici e limiti |
| `frame_build` | spec | Percorsi dei nuovi artefatti e stato |
| `tube_interior_check` | bundle, role, fraction opzionale | Sezione interna di un tubo tondo rastremato su copie temporanee del nativo e STEP; prova limitata alla stazione scelta. [Contratto](specs/advanced-tubing.md#sezione-interna-cad-su-copia) |
| `tube_interior_check_stations` | bundle, role, fractions | Fino a otto sezioni indipendenti, con esito locale o non verificabile; nessuna prova del minimo globale. |
| `build_job_start` | document, idempotency_key, source_job_id e miter_joints opzionali | Job persistente nuovo o aggiornamento da una sorgente verificata, con [tagli opzionali](specs/miter-templates.md#tagli-opzionali-nel-modello-cad); [contratto](specs/cad-revision-updates.md) |
| `build_job_status` | job_id | Stato del job e verifica degli artefatti |
| `build_job_cancel` | job_id | Richiesta di annullamento; attendere lo stato terminale |
| `build_job_retry` | job_id | Nuovo tentativo con lo stesso ID, se motore e input coincidono |
| `catalog_export_database` | nessuno | Nuovo SQLite in cartella univoca |
| `frame_interfaces` | spec | Datum del telaio e convenzioni degli assi |
| `frame_connectivity` | document | Componenti del grafo nominale dei membri, attacchi dichiarati e datum astratti; non verifica contatti o resistenza. [Contratto](specs/frame-topology.md#connettività-nominale) |
| `frame_to_graph` | document | Deriva un documento grafo generale da un telaio salvato con tubi rettilinei uniformi; elenca i membri rappresentati e i proxy esclusi, rifiuta con tutte le cause la geometria non rappresentabile. Nominale. [Contratto](specs/general-graph.md#derivazione-da-un-telaio-salvato) |
| `project_connectivity` | document, kind, configuration e handlebar_deg facoltativi | Grafo nominale di telaio, assieme o studio salvato; gli studi scelgono tipo e opzioni. Per frame, tandem, cargo, power_unit e beam include la vista comune `nominal_graph`; tandem e cargo conservano anche `front_frame` e `base_frame`. Il tipo `graph` accetta un documento generale di membri, giunzioni e datum ed è un’operazione core/WASM. [Formato](specs/special-topology-connectivity.md#formato-comune-nominal_graph) |
| `component_place` | request con source/target | Trasformazione rigida; compatibilità non valutata |

`spec` è validata tramite Pydantic: i campi sconosciuti e le misure non finite vengono rifiutati. `{}` seleziona il caso dimostrativo Albarda; i default non sono misure universali di biciclette. Usare il JSON completo per una build riproducibile.

Esempio:

```json
{"spec":{"name":"Albarda M, prova reach +20","reach":402}}
```

Per un tubo il lato iniziale corrisponde all’estremità verniciata Columbus; con `reverse=true` è l’estremità opposta. `trim_start` e `trim_end` sono rimozioni dal grezzo orientato, non percentuali di scala.

Il server non espone shell, codice Python libero o comandi CAD arbitrari. I comandi CAD sono prodotti internamente. Una build crea sempre una cartella nuova, ha un timeout di cinque minuti e registra lo stato di fallimento; gli artefatti parziali non sono risultati validati.

## CSV imports

BikeCraft accepts tables with headers and one bicycle per row. Mapping presets also support vertical tables keyed by measurement label. Use millimetres and degrees, a decimal point, and comma, semicolon or tab delimiters. Enter numeric values without unit suffixes.

Mappa di esempio per `examples/geometry-table.csv`:

```json
{"Reach":"reach","Stack":"stack","HA":"head_angle","HT":"head_length","SA":"seat_angle","ST":"seat_length","CS":"chainstay","Drop":"bb_drop"}
```

Il risultato elenca i campi completati con default. Non accettarli come quote rilevate dal file.

Il contratto dei nuovi datum e del posizionamento è descritto in [INTERFACES.md](INTERFACES.md). L’elenco aggiornato è disponibile attraverso `tools/list` del server.

Gli strumenti `spec_normalize`, `spec_compare` e `document_build` gestiscono documenti versionati e preservano la provenienza. Vedere [SPECIFICATIONS.md](SPECIFICATIONS.md). I vecchi strumenti che ricevono `FrameSpec` restano disponibili.

`geometry_import_bikegeocalc(source, kind)` previews a new project from a geometry calculator JSON export (`kind: "file"`) or a complete share link (`kind: "link"`), decoded locally, with the measurements read, derived and assumed. It is a single-user tool: see [Multi-user Self-hosted](#multi-user-self-hosted). [Import contract](specs/geometry-calculator-import.md)

`import_preset_save`, `import_preset_list` e `geometry_import_preset` aggiungono preset persistenti, conversioni di unità esplicite e import multi-riga. Formato e limiti: [IMPORT_PRESETS.md](IMPORT_PRESETS.md).

I [job persistenti](specs/build-jobs.md) espongono cancellazione, ripetizione e recupero dopo il riavvio, con i limiti di timeout e piattaforma dichiarati. CLI, Studio e MCP condividono lo stesso gestore.

## Multi-user Self-hosted

In a multi-user installation (`--multi-user`, [#126](specs/selfhost-multiuser.md)) the `bikecraft-mcp` stdio process is a bridge to the server. It authenticates with the account's personal token (`BIKECRAFT_MCP_ORIGIN`, `BIKECRAFT_MCP_TOKEN_FILE`) and exposes **only the project archive**: `project_archive_list`, `project_archive_get` and `project_archive_save(document, revision, note)`, with the same grants as Studio. Saving a document the account already keeps in one of its own projects without `revision` returns that revision (`created: false`). The other tools in this page, including `geometry_import_bikegeocalc`, the CSV and `.bcad` imports, drawings and CAD builds, are available only in a single-user installation. In multi-user Studio, **Import geometry** runs in the browser and then saves to the account archive.

## Libreria e provenienza

`component_library`, `component_preset_validate`, `component_library_validate`, `component_preset_extract`, `component_preset_apply` e `component_presets_inspect` elencano e riusano preset generici. L’applicazione restituisce documento proposto, differenze e avvisi senza sovrascrivere file; il progetto conserva la revisione applicata. `component_asset_verify` riceve bytes STEP base64 limitati, mai un percorso host arbitrario: controlla hash, unità supportate e datum dichiarato, senza certificare geometria, fedeltà vendor o diritti. `catalog_manifest` e `catalog_source_verify` espongono impronte e confronto con bytes forniti, senza verificare URL online. [Contratto e limiti](specs/component-library.md).

## Carro posteriore per un agente

`project_rear_triangle` riceve `document` e, facoltativamente, una `configuration` **completa**. Senza configurazione crea una proposta generica modificabile a partire dal progetto; restituisce `{"document": ...}` e non salva file. Un assieme risolto con `assembly_solve` espone carro, piani dei forcellini e report in `geometry.rear_triangle`; le righe di distanza sono in `geometry.rear_triangle.clearance.rows`. Le piastre e i foderi sono geometrie di studio, non pezzi OEM o verifiche di conformità UDH/T-Type.

Different stays per side (#136, #137): the four stays are always resolved independently. `configuration.chain_stays_per_side` and `configuration.seat_stays_per_side` (also accepted in `project_geometry` `changes.rear_triangle`) declare that a family differs per side; they are written only when true and change no geometry. Without them Studio keeps the two stays mirrored, unless they already differ. Each side has its own rows in `clearance.rows`, cut list member and STEP solid. [Contract](specs/rear-triangle.md#different-stays-per-side)

Per il giro completo delle pedivelle, filtrare le righe con `target_kind: "crank_sweep"`. Le righe `"crank_proxy"` mantengono la posizione attuale. Il report riguarda gli ingombri parametrici e restituisce intervalli per ciascun fodero basso. [Contratto](specs/rear-triangle.md#distanze-di-studio)

Una voce di `changes.chainrings` o `changes.cassette` in `assembly_drivetrain` può dichiarare `outer_diameter_mm`. `assembly_solve` restituisce le verifiche del cilindro esterno con `target_kind: "sprocket_outer_envelope"`. Lo spessore della voce è centrato sulla linea catena. [Contratto](specs/drivetrain-assembly.md#diametro-esterno-per-la-luce-dal-carro)

Una corona può dichiarare `bolt_heads` in `changes.chainrings`. `assembly_solve` distingue i cilindri nella fase corrente in `drivetrain.primitives` dalle righe di distanza `chainring_bolt_sweep` sull’intero giro. [Contratto](specs/drivetrain-assembly.md#teste-dei-bulloni-della-corona)

Per una dima lato forcellino, dichiarare il cilindro misurato in `configuration.dropouts.hoods.left` o `drive`. Poi chiamare, ad esempio, `frame_miter(document, joint="chain_left_dropout", output="pdf")`. `frame_workshop` riporta anche il taglio posteriore e, su un fodero diritto con due profili utilizzabili, le distanze fra i tagli. [Campi e limiti](specs/miter-templates.md#dime-lato-forcellino)

Se la flangia occupa un settore, impostare `configuration.stays.<fodero>.dropout_flange` con `cylinder`, `center_angle_deg` e `sweep_deg`. Il settore prevale sul cilindro comune. `frame_miter` restituisce `target.flange_sector` e rende disponibile la dima solo con un profilo compatibile. `frame_workshop` restituisce l’esito in `flange_status` e sospende le quote fra i tagli se il profilo supera il settore. [Contratto del settore](specs/miter-templates.md#dime-lato-forcellino)

`target.flange_sector` include gli intervalli di stazione `stock_start_station_range_mm` e `contact_station_range_mm`, riferiti a `target.start_mm`. Lo stato `axial_edge` sospende la dima e la distanza fra i tagli anche se il superamento del bordo cade fra due campioni. [Convenzione delle stazioni](specs/miter-templates.md#dime-lato-forcellino)

Per includere il solido della flangia nei file CAD, dichiarare `configuration.stays.<fodero>.dropout_flange.wall_mm`. Il piano `frame_plan` genera il corpo `rear_flange_<fodero>`. Il solido resta separato dalla piastra e dal tubo. [Generazione delle flange](specs/miter-templates.md#dime-lato-forcellino)

Con lo spessore presente, `frame_plan` e `frame_build` accettano ad esempio `miter_joints=["chain_left_bb","chain_left_dropout"]`. Il piano rifiuta un profilo incompleto o un utensile che può raggiungere il percorso oltre il tratto terminale. [Taglio CAD](specs/miter-templates.md#dime-lato-forcellino)

Esempio Python con un client MCP reale: legge l'assieme fornito nel repository, attiva il carro generico, imposta uno slider e legge il rapporto. Eseguire dalla radice del repository nell’ambiente Python del progetto: il server parte dalla sorgente di questo checkout.

```python
import asyncio
import copy
import json
import sys
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from bikecraft.solidcraft import decode_result

async def main():
    document = json.loads(Path("examples/albarda-custom-assembly.json").read_text())
    server = StdioServerParameters(
        command=sys.executable, args=["-m", "bikecraft.server"],
        env={"PYTHONPATH": str(Path("src").resolve())},
    )
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            # Omettere configuration inizializza le ipotesi generiche esplicite.
            created = decode_result(await session.call_tool(
                "project_rear_triangle", {"document": document}
            ))
            document = created["document"]
            config = copy.deepcopy(document["frame"]["geometry"]["rear_triangle"])
            config["dropouts"].update(
                mode="slider", slider_min_mm=0, slider_max_mm=10,
                slider_position_mm=5,
            )
            changed = decode_result(await session.call_tool(
                "project_rear_triangle", {"document": document, "configuration": config}
            ))
            solved = decode_result(await session.call_tool(
                "assembly_solve", {"document": changed["document"]}
            ))
            rear = solved["geometry"]["rear_triangle"]
            print(rear["dropouts"]["reference_spacing_mm"])
            for row in rear["clearance"]["rows"]:
                print(row["stay_id"], row["target_id"], row["status"],
                      row["lower_mm"], row["upper_mm"])

asyncio.run(main())
```

Il valore OLD del mozzo e i piani dei forcellini sono distinti; i valori iniziali del carro generico sono ipotesi, non misure. A telaio libero la regolazione mantiene la quota carro pilotante e sposta il carrier; con telaio bloccato sposta asse, ruota e cassetta mantenendo i foderi fermi, salvo un blocco esplicito della quota carro. Le righe `unknown` e `inconclusive` non attestano spazio sufficiente; `overlap` riguarda l'inviluppo conservativo della geometria dichiarata, non prova il contatto di componenti reali. Le corone sono anelli al raggio primitivo senza denti e le pedivelle sono box alla fase corrente. [Contratto e limiti](specs/rear-triangle.md).

Per un protocollo versionato con errori strutturati, `core_execute` riceve l'oggetto `{"request": {"contract_version": 1, "request_id": "rear-1", "operation": "project.rear_triangle", "payload": {"document": document}}}`; `document` è l'oggetto JSON del progetto, non una stringa o un percorso. Il risultato mantiene ID richiesta, motore ed errori nell'envelope. `tools/list` rimane la fonte degli schemi effettivi.

`project_geometry` accetta sia un documento telaio sia un assieme; l’agente può usare `changes` per aggiornare il carro esistente e `constraints` per i blocchi. La regressione CLI e stdio di scoperta, modifica e recupero ha passato 2 test in [test_rear_triangle_channels.py](../tests/test_rear_triangle_channels.py).

Per mantenere insieme distanza ruota–piantone e altezza da terra, passa `values.rear_wheel_gap` e `values.bb_height` a `project_geometry`. Con trasmissione montata puoi usare `values.pedal_axle_height` al posto di `values.bb_height`. Negli edit successivi puoi omettere i target per mantenere quelli del documento, anche con BB drop. Usa `wheel_changes.rear.tire_height_mm` per modificare lo pneumatico montato. [Geometria, esempio e limiti](specs/rear-wheel-gap.md)

Per togliere l’orizzontale o aggiungere tubi a un telaio, passa `changes.topology` a `project_geometry`. Gli attacchi seguono una frazione della lunghezza sviluppata dei tubi ospiti. Passa `topology: null` per ripristinare la configurazione standard. [Campi, esempio e limiti](specs/frame-topology.md#automazione-e-salvataggio)

`project_bakfiets` usa il progetto come riferimento per carro e asse manubrio. Risolve il tirante fra i due assi, la posa della forcella e l’assetto neutro. Accetta `handlebar_deg` e `configuration` e lascia invariato il progetto. [Parametri, CLI e limiti](specs/bakfiets-study.md#cli-e-mcp)

`project_longtail` legge un telaio e due ruote dichiarate e risolve il piano posteriore longtail: assetto a terra con raggi diversi, interasse, sbalzo, quota del piano, distanza ruota-piano e vista laterale in polilinee. La configurazione dichiara il piano; non aggiunge membri al telaio e non verifica il carico. Un piano davanti al movimento centrale viene rifiutato come long john e rimanda a `project_bakfiets`. `bikecraft longtail ... --svg` esporta la vista 2D. [Contratto, fonti e limiti](specs/cargo-longtail.md)

`bakfiets_document_create` riunisce telaio, configurazione risolta e posa esplicita in un documento di studio versionato distinto. L'opzione `bucket_wall_mm` aggiunge un cassone aperto nominale separato; non verifica i fissaggi. `bakfiets_document_load` e `bakfiets_document_solve` lo validano e risolvono; `bakfiets_document_build` avvia un job CAD persistente, consultabile con `build_job_status`. [Formato e limiti](specs/bakfiets-study.md#documento-portabile-dello-studio-cad)

`project_tandem` risolve due postazioni e i circuiti di sincronizzazione e trasmissione finale. Accetta il progetto di riferimento e una configurazione facoltativa separata. [Parametri, CLI e limiti](specs/tandem-study.md#cli-e-mcp)

`tandem_build` usa lo stesso progetto e la stessa configurazione per creare un modello CAD nominale dei tubi. Restituisce gli artefatti SolidCraft e STEP separati dal progetto. [Contratto e limiti](specs/tandem-study.md#studio-cad-nominale)

`tandem_document_create` raccoglie telaio e configurazione risolta in un documento di studio versionato distinto; `tandem_document_load` e `tandem_document_solve` lo validano e lo risolvono. `tandem_document_build` avvia un job CAD persistente verificato, consultabile con `build_job_status`. [Formato e limiti](specs/tandem-study.md#documento-portabile-dello-studio-cad)

`beam_document_create`, `beam_document_load`, `beam_document_solve` e `beam_document_build` operano su uno studio beam distinto con tubi dichiarati e datum sella indipendente. `beam_document_create` accetta facoltativamente `rear_support` con piastre, asse e attacchi nominali dichiarati. La build sincrona omette il piantone e gli altri corpi non dichiarati. [Contratto e limiti](specs/beam-study.md)

`project_power_unit` calcola ingombri, riferimenti e scostamenti dei punti dichiarati. `power_unit_build` genera il modello di studio in SolidCraft e STEP. Entrambi accettano il progetto e una configurazione facoltativa. [Parametri ed esempio](specs/power-unit-study.md#cli-mcp-e-cad)

`project_connectivity` è l'accesso comune ai rapporti nominali: per un telaio o assieme richiede `kind`, mentre un documento di studio salvato seleziona da sé tipo, configurazione e posa e rifiuta override o un `kind` diverso. Per frame, tandem, cargo, power_unit e beam la risposta include `nominal_graph`, la vista comune composta dai sottografi risolti; il tipo `graph` restituisce un grafo dichiarato indipendente dai ruoli telaio, con datum separati e nessun corpo CAD, validate dal core; il telaio conserva i propri ID, tandem e cargo fondono solo i corpi dichiarati condivisi e i datum astratti restano ancoraggi. Nel power_unit la vista è di sola posa, senza archi; nel beam i nodi nominali e le piastre virtuali sono espliciti. Un telaio con
`topology.omit_seat_tube` è supportato solo da `frame_connectivity` e
`project_connectivity`; gli altri tool che richiedono la geometria ordinaria
restituiscono un errore esplicito. Per bakfiets e tandem il grafo conserva anche i campi additivi `base_frame` e `front_frame`. La [matrice delle topologie speciali](specs/special-topology-connectivity.md#formato-comune-nominal_graph) elenca fixture, canali e limiti; i collegamenti restano nominali e non sono giunti fisici.

### Tolleranze degli appoggi

In `assembly_mass_properties` passa `ground_uncertainty` dentro `changes`. Le coppie degli assi sono scostamenti simmetrici X/Z in millimetri nel riferimento del telaio. Usa zero per fissare una quota. `ground_uncertainty: null` rimuove le tolleranze.

```json
{
  "ground_uncertainty": {
    "front_axle_xz_mm": [1, 1],
    "rear_axle_xz_mm": [1, 1],
    "front_radius_mm": 2,
    "rear_radius_mm": 2,
    "source": "Tolleranze di montaggio e misure gomme"
  }
}
```
