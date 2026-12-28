# Job di generazione SolidCraft

I job salvano una copia del documento e avviano una generazione CAD isolata in un processo separato. Il processo può continuare dopo la chiusura della CLI o il riavvio dello Studio; lo stato si consulta tramite l'identificatore restituito. Questa consegna migliora l'affidabilità della build BikeCraft. Gli [aggiornamenti di revisione](cad-revision-updates.md) estendono il percorso a copie verificate dei modelli nativi, con evidenza delle identità conservate o sostituite.

## Identità e ciclo di vita

La directory predefinita è `build/bikecraft/jobs` sotto la directory corrente; `BIKECRAFT_OUTPUT_DIR` cambia la radice degli output. Ogni job ha un ID stabile e conserva input, stato e tentativi separati. Una chiave di idempotenza esplicita, lunga 1–200 caratteri, identifica lo stesso job: ripeterla con documento, opzioni CAD, sorgente della revisione, timeout e identità del motore identici restituisce il job esistente; un conflitto viene rifiutato. Senza chiave viene creato un nuovo job. La chiave non avvia automaticamente un nuovo tentativo per un job fallito.

Gli stati sono `queued`, `running`, `cancelling`, `complete`, `failed`, `cancelled` e `interrupted`. La cancellazione è una richiesta: attendere lo stato terminale `cancelled`, che arriva dopo la chiusura del processo CAD. Un worker che non detiene più il proprio lock viene segnalato come `interrupted`; non viene ripreso automaticamente. `retry` avvia esplicitamente un nuovo tentativo con lo stesso ID e numero incrementato, mantenendo i diagnostici dei tentativi precedenti e rimuovendo i loro eventuali file CAD/STEP e manifest. Se il motore, il catalogo, l'adapter o il backend sono cambiati, il retry è rifiutato: occorre creare un nuovo job. Un job già completo viene restituito senza generare una seconda copia.

Il tempo massimo predefinito è 300 secondi; `BIKECRAFT_BUILD_TIMEOUT_SECONDS` può ridurlo a un valore positivo non superiore a 300. La scadenza annulla il processo CAD e riporta `timeout`. La preparazione sincrona può ritardare la scadenza finché la propria chiamata nativa, limitata separatamente, non termina: non è una garanzia di tempo totale rigido. Controlli monotoni dopo la preparazione e dopo la validazione impediscono comunque di pubblicare un risultato arrivato oltre la scadenza. I lock tra processi usano `fcntl.flock`; questo percorso è destinato a macOS e Linux, non è stato portato a Windows.

## Interfacce

La CLI avvia e interroga job persistenti:

```text
bikecraft job-start progetto.json --key revisione-1
bikecraft job-start modificato.json --from-job JOB_SORGENTE --key revisione-2
bikecraft job-status JOB_ID
bikecraft job-cancel JOB_ID
bikecraft job-retry JOB_ID
```

`--key` è facoltativa. I comandi restituiscono JSON; la CLI può terminare mentre il worker continua. I tool MCP corrispondenti sono `build_job_start(document, idempotency_key?, source_job_id?, study?)`, `build_job_status(job_id)`, `build_job_cancel(job_id)` e `build_job_retry(job_id)`.

Lo Studio usa gli endpoint locali seguenti, con host `127.0.0.1` e header `X-BikeCraft-Token` della sessione:

| Metodo e percorso | Corpo / risultato |
| --- | --- |
| `POST /api/build/start` | `{document, core, idempotency_key?, source_job_id?, study?}`; `core` deve corrispondere ai metadati della sessione. |
| `GET /api/build/status?id=JOB_ID` | Stato corrente e, quando completo e verificato, link di download. |
| `POST /api/build/cancel` | `{job_id}`; può restituire `cancelling`. |
| `POST /api/build/retry` | `{job_id}`; conserva l'ID. |

La risposta pubblica contiene `job_id`, `status`, `input_sha256`, `attempt` ed `error` (`null` oppure `{code, message}`). Quando disponibile include `body_count` e `download` con `native`, `step`, `manifest`, `validation` e `report` (alias della validazione). I link sono capacità di download della sessione Studio, vincolate a tentativo e impronta del manifest; vengono ricreati dopo il riavvio e non si riassegnano a un successivo tentativo. Una build con mappa nativa ha `update_eligible:true`; un aggiornamento completato include `source`, `update_summary` e `download.update_report`. I link `source_native`, `source_step`, `source_manifest` e `source_report` leggono la copia privata della sorgente conservata dal job figlio, anche se il job originale viene rigenerato. I report massa/distinta aggiungono `mass_report` e `bom` quando presenti, con varianti `source_` per la copia sorgente. Il precedente `POST /api/build` sincrono resta disponibile per build nuove.

## Job per tandem e cargo

Da un documento telaio, in **Forcella e cockpit**, apri lo studio tandem o cargo e calcola. **Genera CAD di studio** diventa disponibile per il risultato aggiornato e, nel cargo, per una posa risolta. Il comando chiude lo studio e porta il focus allo stato della generazione. I download SolidCraft e STEP indicano il tipo di studio e l’angolo del cargo. Il file del progetto resta invariato.

`study` contiene `kind` (`tandem` o `bakfiets`), la `configuration` dello studio e, per `bakfiets`, `handlebar_deg`. CLI accetta lo stesso oggetto in un file con `job-start progetto.json --study opzioni.json`. Il worker conserva le opzioni normalizzate insieme al documento e le lega a piano, manifest e tentativo. I job di studio generano corpi nominali nuovi e hanno un perimetro separato dagli aggiornamenti CAD e dalle sgolature. Per cambiare una posa, ricalcola e genera un nuovo job. [Tandem](tandem-study.md#studio-cad-nominale) · [Cargo](bakfiets-study.md#studio-cad-nominale-long-john)

## Integrità e prove

Il job registra hash dell'input originale e normalizzato, identità e versioni del core e dei generatori, hash dell'eseguibile nativo, del catalogo e del codice Python, versione e hash del backend SolidCraft. Il manifest lega il tentativo e questi riferimenti agli hash e alle dimensioni degli artefatti; il suo hash è conservato separatamente nel record del job. Prima di dichiarare la build completa, il processo controlla le quote e i volumi previsti, salva e riapre il file SolidCraft, esporta e riapre lo STEP e confronta chiusura, volumi e ingombri dei corpi. I controlli e i limiti del modello sono in `validation.json` e `manifest.json`.

Lo stato completo e i download vengono riverificati contro gli hash e i risultati di validazione. Se un file o il manifest non corrisponde, il job passa a `failed` con `artifact_corrupt` e i download non sono disponibili. Questi controlli individuano modifiche o danni agli artefatti conservati; non sono una firma crittografica contro chi possa modificare anche il record del job.

[Test del ciclo di vita](../../tests/test_build_jobs.py) coprono avvio dalla CLI, idempotenza, conflitti, cancellazione e timeout con chiusura del processo, retry, rilevamento di worker interrotto e recupero dell'inizializzazione. Il test opt-in con SolidCraft avvia **due job contemporanei**, verifica l'isolamento e la riapertura di entrambi i formati e rileva artefatti o manifest alterati. Le verifiche CAD richiedono `BIKECRAFT_INTEGRATION=1` e il backend installato.

Senza sorgente ogni tentativo genera un nuovo documento CAD. Con `source_job_id` modifica una copia privata del documento nativo verificato: la mappa e il rapporto distinguono identità conservate, aggiunte, rimosse e sostituite, con confronto dopo la riapertura. I vecchi job privi di mappa restano scaricabili ma non aggiornabili. La riproducibilità richiede inoltre la disponibilità delle stesse versioni e risorse registrate; il manifest non conserva automaticamente una copia degli eseguibili o del catalogo.

### Individual STEP bodies

For a completed verified SolidCraft job, `bikecraft job-bodies JOB_ID` lists the
exportable native body names. `bikecraft job-body-step JOB_ID BODY > body.step`
exports one body in assembly coordinates, in millimetres. The equivalent MCP
tools are `build_job_bodies` and `build_job_body_step`. The latter returns the
STEP as Base64. Studio lists the same bodies in **3D results**. A download
uses a temporary SolidCraft export from the verified native file and pins the
job attempt and manifest across the conversion.

For component BOM and drawing exports in the CLI, repeat `--component` with
each component ID or group on `component-bom`, `draw` or `sheet`. Groups are
`group:wheels`, `group:front` (front end and seating), `group:drive`
(drivetrain and brakes), and `group:accessories`. For example,
`bikecraft sheet project.json --component front_wheel --component stem --scale 12`.
The corresponding MCP drawing tools accept `components` and
`component_bom` returns the filtered inventory as CSV.

### Rust MCP jobs

The Rust MCP server runs the same tools with a native STEP worker, `bikecraft-cli cad-worker`, and the shared build of `bikecraft-host`. It keeps the job states, idempotency keys, cancellation, retry, interrupted-worker detection and hash checks described above. It does not keep a SolidCraft native model, so `source_job_id` is retired there. Its folder layout and limits are in [MCP](../MCP.md#persistent-cad-jobs).
