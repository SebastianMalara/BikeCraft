# Tavola tecnica in scala

In Studio, **Tavola in scala** impagina la vista corrente su A4, A3 o Letter, in verticale o orizzontale. Imposta **Scala 1:** per una scala fissa oppure lascia il campo vuoto per usare la maggiore scala disponibile che entra nel foglio. La scala effettiva è visibile nell’anteprima e nel cartiglio. Con una scala fissa fuori formato, Studio mostra l’ingombro richiesto e lo spazio disponibile. I campi restano modificabili.

**Cartiglio e griglia** contiene titolo, sottotitolo e griglia facoltativa. Il titolo predefinito è il nome del progetto. Il cartiglio riporta vista, formato, scala, unità delle quote e impronta breve della revisione. Si possono scegliere millimetri o pollici per le quote. Il foglio e il riferimento fisico mantengono le dimensioni metriche. Il testo delle quote ha un’altezza nominale di 3 mm sul foglio.

**Scarica tavola SVG** salva il foglio vettoriale con dimensioni fisiche. Stampa a dimensioni effettive e misura il riferimento da 50 mm. L’SVG della vista corrente resta disponibile dal comando **Esporta SVG**. Le annotazioni laterali risolte compaiono anche sulla tavola. Studio segnala quante annotazioni laterali non hanno una misura nella revisione esportata.

## PDF vettoriale

**Scarica PDF** salva la tavola corrente. Apri **PDF multiprogetto** per aggiungere la tavola preparata o selezionare progetti JSON locali. I JSON usano la vista scelta nel gruppo e le impostazioni correnti del foglio. La raccolta conserva formato, scala e revisione di ciascuna pagina. Puoi cambiare le impostazioni prima di aggiungere altre pagine, riordinarle e rimuoverle. Un file non valido lascia intatta la raccolta.

La raccolta contiene fino a 20 pagine e resta nella scheda del browser. Al primo PDF, Studio carica il convertitore dai propri asset. Il download funziona offline dopo il caricamento, finché il motore resta attivo nella scheda. I progetti selezionati rimangono locali. Il PDF incorpora DejaVu Sans. Se il font non contiene un carattere, Studio indica la pagina e il codice Unicode. Puoi modificare il testo o scaricare l’SVG.

## CLI e MCP

```sh
bikecraft sheet progetto.json --view side --paper a4 --orientation landscape --scale 10 --title "Tavola telaio" > tavola.svg
```

Le opzioni CLI includono `--units mm|in`, `--subtitle` e `--grid`. Per la scala automatica ometti `--scale`. Aggiungi `--format pdf` per una singola tavola PDF. Per più pagine usa `bikecraft sheet-pdf pagine.json > tavole.pdf`.

Il manifest è un array ordinato. Ogni pagina contiene un percorso `project` relativo al manifest o un oggetto `document` inline. Puoi specificare `view` e `settings` per pagina.

```json
[
  {"project":"strada.json","view":"side","settings":{"paper":"a4","scale":10}},
  {"project":"gravel.json","view":"top","settings":{"paper":"letter","orientation":"portrait"}}
]
```

Il tool MCP `drawing_sheet` restituisce l’SVG e i metadati della tavola. Accetta documento, vista, formato, orientamento, denominatore della scala, unità, titolo, sottotitolo e griglia. L’operazione nativa di presentazione è `studio.sheet`. Il SHA-256 completo nei metadati deriva dal documento normalizzato con chiavi ordinate. Le opzioni del foglio possono cambiare sulla stessa revisione del progetto.

Il tool MCP `drawing_pdf` accetta `pages`, con `document`, `view` e `settings` per pagina. Restituisce `content_base64` e i metadati ordinati. L’operazione nativa corrispondente è `studio.pdf`. Un errore di pagina interrompe l’esportazione e identifica la pagina.

## Perimetro

Le tavole supportano vista laterale, pianta carro e pianta cockpit. SVG salva una tavola per file. Il PDF può riunire più viste e progetti. Le dimensioni fisiche sono verificate nel file. Stampa a dimensioni effettive e controlla il riferimento da 50 mm sul foglio. [Test SVG](../../tests/test_drawing_sheet.py) · [Test PDF](../../tests/test_drawing_pdf.py)

Il font incorporato proviene dalla [release DejaVu 2.37](https://github.com/dejavu-fonts/dejavu-fonts/releases/tag/version_2_37). [Licenza inclusa](../../src/bikecraft/data/licenses/DejaVuSans.txt).
