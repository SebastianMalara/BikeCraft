# Tavola tecnica in scala

In Studio, **Tavola in scala** impagina la vista corrente su A4, A3 o Letter, in verticale o orizzontale. Imposta **Scala 1:** per una scala fissa oppure lascia il campo vuoto per usare la maggiore scala disponibile che entra nel foglio. La scala effettiva è visibile nell’anteprima e nel cartiglio. Con una scala fissa fuori formato, Studio mostra l’ingombro richiesto e lo spazio disponibile. I campi restano modificabili.

**Cartiglio e griglia** contiene titolo, sottotitolo, griglia facoltativa, lingua del cartiglio e carattere della tavola. I valori iniziali si impostano nelle [Preferenze di Studio](studio-preferences.md). Il titolo predefinito è il nome del progetto. Puoi riusare la configurazione con un [template di tavola e cartiglio](project-templates.md#tavola-e-cartiglio). Il cartiglio riporta vista, formato, scala, unità delle quote e impronta breve della revisione. Si possono scegliere millimetri o pollici per le quote. Il foglio e il riferimento fisico mantengono le dimensioni metriche. Il testo delle quote ha un’altezza nominale di 3 mm sul foglio.

**Scarica tavola SVG** salva il foglio vettoriale con dimensioni fisiche. Stampa a dimensioni effettive e misura il riferimento da 50 mm. L’SVG della vista corrente resta disponibile da **Esporta disegno** → **Scarica SVG**. Le annotazioni laterali risolte compaiono anche sulla tavola. Studio segnala quante annotazioni laterali non hanno una misura nella revisione esportata.

**Joint table (#236).** On the side view of a project that sets joining methods, a table beside the drawing lists each joint: its stable id, method, gap (or bondline), fillet radius and socket depth (or overlap), in the sheet's units without a suffix, from the same resolution as the joint sheet ([Joint sheet](joining.md#joint-sheet-236)). The scale is chosen for the narrower drawing area. Other views, and projects without joining, are unchanged.

## PDF vettoriale

**Scarica PDF** salva la tavola corrente. Apri **Raccolta di tavole** per aggiungere la tavola preparata o selezionare progetti JSON locali. I JSON usano la vista scelta nel gruppo e le impostazioni correnti del foglio. La raccolta conserva formato, scala e revisione di ciascuna pagina. Puoi cambiare le impostazioni prima di aggiungere altre pagine, riordinarle e rimuoverle. Un file non valido lascia intatta la raccolta.

La raccolta contiene fino a 20 pagine e resta nella scheda del browser. Al primo PDF, Studio carica il convertitore dai propri asset. Il download funziona offline dopo il caricamento, finché il motore resta attivo nella scheda. I progetti selezionati rimangono locali. Il PDF incorpora DejaVu Sans o DejaVu Sans Mono secondo la scelta di ciascuna pagina. Se il font non contiene un carattere, Studio indica la pagina e il codice Unicode. Puoi modificare il testo o scaricare l’SVG.

## Esportazione in blocco

In **Raccolta di tavole** puoi aggiungere file JSON o scegliere una cartella locale. Studio legge i progetti JSON direttamente contenuti nella cartella, in ordine alfabetico. Puoi rivedere e riordinare le tavole prima dell’export. Apri **File separati in ZIP**, scegli SVG o PDF e scarica l’archivio. Lo ZIP contiene un file per tavola e un `manifest.json` con l’elenco dei file, le revisioni, le viste e le impostazioni. Per un PDF unico usa **Scarica PDF multiprogetto**.

La selezione della cartella è disponibile nei browser che supportano il relativo selettore. Il limite è di 20 tavole per raccolta. L’esportazione produce un archivio locale da estrarre e un errore identifica la tavola interessata.

## DXF 1:1 per CAD

Apri **Esporta disegno → DXF per CAD** e scarica la vista laterale, la pianta carro o la pianta cockpit. L’esportazione usa la vista completa del progetto in millimetri, a scala 1:1, con origine e assi del disegno e impronta della revisione. Il DXF contiene polilinee nei livelli `CONTOURS`, `STROKES` e `LABELS`. Sono rispettivamente contorni, tratti centrali e testi convertiti in contorni. Le curve normalizzate sono suddivise con una tolleranza di approssimazione alla corda di 0,025 mm. Il DXF rappresenta il disegno risolto. Colori, riempimenti, filtri del canvas, griglia e maniglie rimangono propri delle viste Studio.

CLI e MCP esportano lo stesso modello. In Studio il modulo di esportazione è caricato al primo uso e può essere riusato offline nella stessa scheda.

```sh
bikecraft draw progetto.json --view side --format dxf > telaio.dxf
```

`drawing_dxf` accetta documento e vista e restituisce il testo DXF, il nome, l’unità, la scala e la revisione. [Prove di scala, geometria e canali](../../tests/test_drawing_dxf.py) · [Specifiche dei gruppi DXF](https://help.autodesk.com/cloudhelp/2020/ENU/AutoCAD-DXF/files/GUID-748FC305-F3F2-4F74-825A-61F04D757A50.htm)

## Hole table (#230)

The side and chainstay-plane drawings of a project with frame features list every hole to drill under the drawing and the port schedule: feature, type (boss, port, vent, drain), host, station from the host's start, angle from the top, size (Ø or length × width), thread and tool angle, in the drawing's language. The rows are the workshop's `drilling.holes`; the same holes are drawn on the [miter templates and drill wraps](miter-templates.md#feature-holes-and-drill-wraps-230). When a feature is selected in the Features panel, the drawing dimensions its station along the host from the host's start.

## PNG, JPG e BMP

In **Esporta disegno** puoi scaricare l’SVG o aprire **Immagine PNG, JPG o BMP**. **Disegno intero** usa la proporzione del disegno. **Come in Studio** mantiene l’inquadratura dell’area di disegno, inclusi i margini, e propone la larghezza corrente. Puoi modificarla per ingrandire o ridurre l’immagine. L’export include griglia e quote visibili e rimuove le maniglie di modifica. Gli effetti di selezione dell’editor possono differire.

Per il cartiglio e la scala, prepara una **Tavola in scala** e apri **Immagine della tavola**. La risoluzione va da 72 a 300 dpi. Studio mostra le dimensioni in pixel. PNG e BMP registrano la densità in pixel per metro, JPG in dpi. Il limite è 6.000 pixel per lato e 20 megapixel. Per stampare a dimensioni effettive verifica che il programma di stampa rispetti la densità del file e controlla il riferimento da 50 mm.

Le immagini e il PDF condividono il convertitore locale caricato al primo utilizzo. Se il caricamento non riesce, puoi riprovare dal dialogo. Una volta caricato, il convertitore funziona offline finché il motore resta attivo nella scheda.

## CLI e MCP

```sh
bikecraft sheet progetto.json --view side --paper a4 --orientation landscape --scale 10 --title "Tavola telaio" > tavola.svg
```

Le opzioni CLI includono `--units mm|in`, `--subtitle`, `--grid`, `--font sans|mono` e `--language it|en`. Per la scala automatica ometti `--scale`. Aggiungi `--format pdf` per una singola tavola PDF. Per più pagine usa `bikecraft sheet-pdf pagine.json > tavole.pdf`.

Il manifest è un array ordinato. Ogni pagina contiene un percorso `project` relativo al manifest o un oggetto `document` inline. Puoi specificare `view` e `settings` per pagina.

```json
[
  {"project":"strada.json","view":"side","settings":{"paper":"a4","scale":10}},
  {"project":"gravel.json","view":"top","settings":{"paper":"letter","orientation":"portrait"}}
]
```

Il tool MCP `drawing_sheet` restituisce l’SVG e i metadati della tavola. Accetta documento, vista, formato, orientamento, denominatore della scala, unità, titolo, sottotitolo, griglia, carattere e lingua del cartiglio. L’operazione nativa di presentazione è `studio.sheet`. Il SHA-256 completo nei metadati deriva dal documento normalizzato con chiavi ordinate. Le opzioni del foglio possono cambiare sulla stessa revisione del progetto.

Il tool MCP `drawing_pdf` accetta `pages`, con `document`, `view` e `settings` per pagina. Restituisce `content_base64` e i metadati ordinati. L’operazione nativa corrispondente è `studio.pdf`. Un errore di pagina interrompe l’esportazione e identifica la pagina.

Per un archivio di tavole usa lo stesso manifest o indica una cartella di progetti JSON:

```sh
bikecraft sheet-batch pagine.json --format pdf > tavole.zip
bikecraft sheet-batch progetti/ --view top --paper a3 --format svg > carro.zip
```

MCP `drawing_batch` accetta `pages`, con gli stessi campi del PDF e un `label` facoltativo, più `format` (`svg` o `pdf`). Restituisce lo ZIP in Base64 e il suo indice. L’operazione nativa è `studio.batch`.

Per esportare immagini dalla CLI usa, per esempio:

```sh
bikecraft draw progetto.json --view top --format png --width-px 1600 > carro.png
bikecraft sheet progetto.json --paper a3 --scale 10 --format jpg --dpi 300 > tavola.jpg
```

MCP `drawing_image` restituisce il file in Base64 con tipo, dimensioni e revisione. Per il disegno intero passa `view`, `format` e `width_px` (1600 predefiniti). Per una tavola passa `settings` come per `drawing_sheet`, anche vuoto, e `dpi` (150 predefiniti). L’operazione nativa è `studio.raster`. L’inquadratura del canvas è disponibile in Studio.

<<<<<<< HEAD
## Gussets (#244)

The side and top views draw each gusset under `data-gusset="<id>"`: a plate with its own outline in the side view (a concave edge stays concave), a wrap and the top view as the outline of its solid.
=======
**Joint fillets (#234).** In native builds the side view of a project that sets joining outlines each brazed fillet in the drawing plane, above and below its joint, with its radius beside it. The part **Joint fillets** in Visible parts shows or hides them. The web drawing has none (Q170). [Fillet and filler](joining.md#fillet-and-filler-234)
>>>>>>> c93704bc

## Perimetro

Le tavole supportano vista laterale, pianta carro e pianta cockpit. SVG salva una tavola per file. Il PDF può riunire più viste e progetti. Le dimensioni fisiche sono verificate nel file. Stampa a dimensioni effettive e controlla il riferimento da 50 mm sul foglio. [Test SVG](../../tests/test_drawing_sheet.py) · [Test PDF](../../tests/test_drawing_pdf.py) · [Test immagini](../../tests/test_drawing_image.py) · [Test export in blocco](../../tests/test_drawing_batch.py)

I caratteri incorporati provengono dalla [release DejaVu 2.37](https://github.com/dejavu-fonts/dejavu-fonts/releases/tag/version_2_37). [Licenza inclusa](../../src/bikecraft/data/licenses/DejaVuSans.txt).
