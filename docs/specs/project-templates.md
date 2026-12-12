# Template riutilizzabili

In Studio, **Progetto → Template riutilizzabili** apre un file JSON e indica il gruppo che verrà sostituito. Per i dati del progetto, **Applica template** registra una singola modifica annullabile. In **Crea un template dal progetto** puoi scaricare una copia riutilizzabile del gruppo scelto. I file si possono conservare o condividere separatamente dal progetto.

| Tipo | Che cosa si trasferisce |
|---|---|
| Progetto intero | Telaio o assieme con il proprio nome, quote, componenti e impostazioni salvate nel documento. |
| Geometria telaio | Forma e quote del telaio con le rispettive evidenze. Identità, modalità, blocchi e componenti appartengono al progetto di destinazione. Il core rifiuta modifiche a una quota bloccata. |
| Componenti montati | Ruote, configurazioni dei componenti, accessori e associazioni ai preset. Telaio e dati di massa si conservano. Un’incompatibilità di montaggio interrompe l’applicazione. |
| Quote del disegno | Quote associate ai riferimenti e coordinate di disegno, indipendenti dalle note e dalle quote pilotanti. |
| Note del disegno | Note e relativi riferimenti, indipendenti dalle quote. |
| Colori e decal | Livrea, eccezioni per parte, scritte e loghi. |
| Misure e posa del ciclista | Configurazione salvata del manichino sagittale, compresi riferimenti del piede e variazione durante il giro. La posa viene calcolata sugli appoggi della bici di destinazione. |
| Tavola e cartiglio | Formato, orientamento, scala, unità, griglia, lingua, carattere, titolo e sottotitolo. |
| Foto calibrata | Punti, riferimenti e opacità della calibrazione, con un’impronta che identifica la foto locale. Disponibile dal [confronto laterale](drawing-comparison.md#template-della-foto-calibrata). |
| Visibilità del disegno | Filtri di **Parti visibili**, dettagli delle ruote e profili separati di pianta carro e cockpit. Il documento della bici resta intatto. |

L’applicazione sostituisce tutto il gruppo selezionato, anche se è vuoto. Due annotazioni con lo stesso ID nella combinazione finale causano un errore. Le annotazioni trasferite conservano i propri riferimenti. Se un riferimento manca, il disegno lo segnala come per una quota creata nel progetto.

## Misure e posa del ciclista

Il template `rider` trasferisce le impostazioni del manichino salvate nell’assieme. Dopo l’applicazione, **Postura e pedalata** usa sella, manubrio e pedali della bici di destinazione. Il template si applica anche a un assieme ancora privo di uno di questi componenti. Lo studio della postura segnala gli appoggi mancanti. **Applica template** lascia intatti telaio e componenti e si può annullare come un’unica modifica.

Per estrarre e applicare un template `rider` serve un assieme. Un template estratto da un assieme privo di impostazioni salvate ha `data: null` e rimuove le eventuali impostazioni nel progetto di destinazione. Studio lo segnala prima di applicarlo.

## Visibilità del disegno

Configura **Parti visibili**, poi scegli **Visibilità del disegno** in **Crea un template dal progetto**. Il JSON si può riapplicare dopo aver aperto un altro progetto. I filtri per componenti assenti si conservano e diventano visibili nell’ispettore quando quei componenti sono presenti. I profili separati conservano anche le impostazioni disattivate temporaneamente. Inquadratura, studi e quote di linea catena seguono i propri controlli.

Il template di visibilità si applica in Studio. L’export del disegno segue i filtri applicati. **Ripristina visibilità** restituisce i valori iniziali in tutte le proiezioni. La cronologia di progetto riguarda le modifiche al documento.

Il file usa `template_version: 1`, `kind: "visibility"` e `data` con il profilo `shared` obbligatorio e i profili `top` e `cockpit` facoltativi. Ogni profilo ha un elenco `hidden` di identificatori di parti e un oggetto `wheels` con i livelli impostati. I profili separati dichiarano inoltre `enabled`. Studio convalida tutti i profili prima di sostituire i filtri.

## Tavola e cartiglio

Imposta **Tavola in scala**, poi salva **Tavola e cartiglio** dal dettaglio **Crea un template dal progetto**. Applicare il file aggiorna i campi della prossima tavola in Studio. La vista, la revisione e il nome predefinito si ricavano dal progetto di destinazione. Un titolo scritto nel template viene riutilizzato come testo. La risoluzione delle immagini e la raccolta di tavole seguono i loro controlli.

Il JSON usa `template_version: 1`, `kind: "sheet"` e `data` con tutte le impostazioni della tavola. Lo stesso file si usa con `bikecraft sheet assieme.json --template tavola.template.json` per SVG, PDF o raster. `--template` sostituisce le opzioni manuali di impaginazione. Via MCP, `drawing_sheet` accetta il file come oggetto `template`. Negli export multipagina, ogni voce può usare il template come `settings`. Il documento della bici resta intatto.

## CLI, MCP e formato

```sh
bikecraft template export bici-origine.json dimensions > quote.template.json
bikecraft template apply bici-destinazione.json quote.template.json > bici-aggiornata.json
bikecraft template export assieme-origine.json rider > ciclista.template.json
bikecraft template apply assieme-destinazione.json ciclista.template.json > assieme-aggiornato.json
```

Per i dati del progetto, i tool MCP `project_template_extract(document, kind)` e `project_template_apply(document, template)` restituiscono rispettivamente `template` e `document`. Il formato BikeCraft usa `template_version: 1`, `kind` e `data`. Il core normalizza e valida il risultato prima di restituirlo. Per applicare un progetto intero serve un documento BikeCraft versionato, che può essere ottenuto esportando da un progetto normalizzato.

## Copertura

The template can preserve a calibrated photo. Validation against a photograph of a measured bicycle remains open.

## Reuse a project from the archive

In **Reusable templates**, choose **Entire project** and **Save as template in archive**. Online keeps the snapshot in this browser’s revision archive. Self-hosted keeps it in the server’s project archive. The archive’s usual size limits and access rules apply.

Use **Browse archive** in **Reusable templates**, then **Start from template** beside any revision. This opens a new, unsaved project with the archived name and settings. Edits to the new project leave the archived revision available for reuse.

In Online, open **Reusable templates** from Start or choose **Save as template…** in the project menu. Applying an entire-project file opens a new tab. Applying a part template edits the active project and offers **Undo**. The project template chooser accepts project and part files. Self-hosted Studio provides the drawing visibility and sheet templates described above.
