# Salvataggio, cronologia ed export SVG

Prove P76, P77 e P69 del [registro di parità](../specs/bikecad-parity-ledger-v1.md). Il 7 novembre 2026 BikeCAD Pro 20.1 ha esposto il pannello Ciclista dopo la riapertura del modello di prova. L’accesso alla finestra principale è scaduto e i risultati operativi Pro sono da acquisire. L’audit delle spec ha ritrovato il precedente confronto P05 e le quote di ingresso del modello stradale. [Provenienza CSV](bikecad-csv-validation.md).

Il caso sintetico BikeCraft parte da reach 392 mm, stack 566 mm, carro 405 mm e drop 70 mm. L’edit porta reach a 402 mm. Le rimanenti quote di ingresso e le assunzioni sono nel JSON della prova. Le cifre del modello di prova BikeCraft si confrontano con la stessa operazione in Pro dopo aver verificato la geometria iniziale e i riferimenti pertinenti.

| Operazione | Risultato da registrare in Pro |
|---|---|
| P76 · Salva e riapri | Salvare con nome in un file BCAD di prova, aprire quel file e verificare reach, stack, carro e drop prima e dopo. |
| P77 · Annulla e ripeti | Confermare la modifica del reach nel modello. Leggere reach, stack e interasse dopo modifica, annullamento e ripetizione. Usare i comandi della cronologia del progetto. |
| P69 · Export SVG | Esportare la vista laterale risultante e aprire il file SVG in un visualizzatore indipendente. Annotare centro BB e assi ruota. Identificare origine, direzione degli assi e scala prima di confrontare le coordinate. |

Per l’export, conservare il file originale e il criterio di tolleranza coerente con la sua precisione. La posizione di un datum non è sempre esposta con lo stesso elemento SVG o la stessa unità nei due programmi.

## Esiti BikeCraft Studio

Chrome 156.0.8078.81, motore WASM. Il [modello iniziale](pro20-operational/bikecraft/bikecraft-before.json) e il [resoconto numerico](pro20-operational/bikecraft/bikecraft-capture.json) sono riproducibili con lo [script Playwright](pro20-operational/bikecraft/capture.cjs). Avviare Studio sulla porta 8799 o impostare `BIKECRAFT_STUDIO_URL`, quindi eseguire lo script con Playwright disponibile in Node. Il percorso di output predefinito è `build/pro20-comparison-capture/bikecraft`.

| Operazione | Esito osservato |
|---|---|
| P76 | Il file JSON si è riaperto in una nuova pagina con reach 392 mm e stack 566 mm. Il nuovo salvataggio ha restituito gli stessi byte. |
| P77 | La sequenza di reach è stata 392 → 402 → 392 → 402 mm, con stack fisso a 566 mm. Annulla e Ripeti hanno ripristinato i documenti attesi e l’interasse rispettivamente a 989,571 e 999,571 mm. |
| P69 | L’[SVG scaricato](pro20-operational/bikecraft/bikecraft-side.svg) coincide con il disegno laterale visualizzato e si apre separatamente in Chrome. Il BB è all’origine e la sommità dello sterzo è a (402, −566) mm nell’SVG con Y verso il basso. La distanza orizzontale fra gli assi concorda con l’interasse entro 0,001 mm. |

Le due esecuzioni mirate di regressione (163 e 26 test passati) confermano sul lato BikeCraft i casi analitici e di transazione di forcella, ruote, assetto, modi geometria, gap, blocco telaio e trasmissione. Il [protocollo numerico](pro20-comparison.md) specifica le ulteriori misure e gli ingressi da allineare in Pro. Per P69 la guida Pro mostra un export riaperto in Inkscape, con una configurazione e una versione da identificare per il confronto. [Guida SVG BikeCAD Pro](https://www.bikecad.ca/dxf_export).
