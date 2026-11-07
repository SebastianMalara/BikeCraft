# Tavola tecnica in scala

In Studio, **Tavola in scala** impagina la vista corrente su A4, A3 o Letter, in verticale o orizzontale. Imposta **Scala 1:** per una scala fissa oppure lascia il campo vuoto per usare la maggiore scala disponibile che entra nel foglio. La scala effettiva è visibile nell’anteprima e nel cartiglio. Con una scala fissa fuori formato, Studio mostra l’ingombro richiesto e lo spazio disponibile. I campi restano modificabili.

**Cartiglio e griglia** contiene titolo, sottotitolo e griglia facoltativa. Il titolo predefinito è il nome del progetto. Il cartiglio riporta vista, formato, scala, unità delle quote e impronta breve della revisione. Si possono scegliere millimetri o pollici per le quote. Il foglio e il riferimento fisico mantengono le dimensioni metriche. Il testo delle quote ha un’altezza nominale di 3 mm sul foglio.

**Scarica tavola SVG** salva il foglio vettoriale con dimensioni fisiche. Stampa a dimensioni effettive e misura il riferimento da 50 mm. L’SVG della vista corrente resta disponibile dal comando **Esporta SVG**. Le annotazioni laterali risolte compaiono anche sulla tavola. Studio segnala quante annotazioni laterali non hanno una misura nella revisione esportata.

## CLI e MCP

```sh
bikecraft sheet progetto.json --view side --paper a4 --orientation landscape --scale 10 --title "Tavola telaio" > tavola.svg
```

Le opzioni CLI includono `--units mm|in`, `--subtitle` e `--grid`. Per la scala automatica ometti `--scale`.

Il tool MCP `drawing_sheet` restituisce l’SVG e i metadati della tavola. Accetta documento, vista, formato, orientamento, denominatore della scala, unità, titolo, sottotitolo e griglia. L’operazione nativa di presentazione è `studio.sheet`. Il SHA-256 completo nei metadati deriva dal documento normalizzato con chiavi ordinate. Le opzioni del foglio possono cambiare sulla stessa revisione del progetto.

## Perimetro

Le tavole sono SVG a foglio singolo per vista laterale, pianta carro e pianta cockpit. Il PDF vettoriale e il confronto su più fogli sono passaggi separati. La scala è verificata nel file, con il controllo di stampa sul foglio demandato al riferimento da 50 mm. [Prove](../../tests/test_drawing_sheet.py)
