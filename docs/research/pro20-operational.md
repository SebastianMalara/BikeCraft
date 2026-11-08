# Salvataggio, cronologia ed export SVG

Prove P76, P77 e P69 del [registro di parità](../specs/bikecad-parity-ledger-v1.md). Il 7 novembre 2026 BikeCAD Pro 20.1 ha esposto il pannello Ciclista dopo la riapertura del modello di prova. L’accesso alla finestra principale è scaduto in quella sessione. L’audit delle spec ha ritrovato il precedente confronto P05 e le quote di ingresso del modello stradale. [Provenienza CSV](bikecad-csv-validation.md).

Il caso sintetico BikeCraft parte da reach 392 mm, stack 566 mm, carro 405 mm e drop 70 mm. L’edit porta reach a 402 mm. Le rimanenti quote di ingresso e le assunzioni sono nel JSON della prova. Le cifre del modello di prova BikeCraft si confrontano con la stessa operazione in Pro dopo aver verificato la geometria iniziale e i riferimenti pertinenti.

| Operazione | Risultato da registrare in Pro |
|---|---|
| P76 · Salva e riapri | Salvare con nome in un file BCAD di prova, aprire quel file e verificare reach, stack, carro e drop prima e dopo. |
| P77 · Annulla e ripeti | Confermare la modifica del reach nel modello. Leggere reach, stack e interasse dopo modifica, annullamento e ripetizione. Usare i comandi della cronologia del progetto. |
| P69 · Export SVG | Esportare la vista laterale risultante e aprire il file SVG in un visualizzatore indipendente. Annotare centro BB e assi ruota. Identificare origine, direzione degli assi e scala prima di confrontare le coordinate. |

Per l’export, conservare il file originale e il criterio di tolleranza coerente con la sua precisione. La posizione di un datum non è sempre esposta con lo stesso elemento SVG o la stessa unità nei due programmi.

## Confronti diretti dell’8 novembre 2026

BikeCAD Pro 20.1 ha salvato una copia locale BCAD del modello stradale. Il file è stato riaperto dopo una modifica temporanea non salvata. Reach 392,3 mm, stack 565,6 mm, carro 405 mm, drop 70 mm e angolo sterzo 73° sono tornati ai valori salvati. In Studio, la copia JSON si è riaperta con gli stessi valori e il nuovo salvataggio ha riprodotto gli stessi byte. Il criterio P76 riguarda il salvataggio e la riapertura nei rispettivi formati.

Per P77, il controllo dell’angolo sterzo è passato da 73° a 73,5°, poi a 73° con **Annulla** e a 73,5° con **Ripristina**. BikeCraft Studio ha ripetuto la stessa sequenza con **Annulla** e **Ripeti**. Reach e stack concordano durante la sequenza, alla precisione visualizzata da Pro di 0,1 mm. L’interasse è disponibile nell’output BikeCraft e resta fuori dal confronto di questa sessione. La prova riguarda l’operazione di cronologia con un edit di angolo e la persistenza delle quote rilevate. Restano separati il salvataggio nei rispettivi formati e la fedeltà della geometria completa.

[Osservazioni Pro](pro20-operational/pro20-observed.json) · [Riscontro Studio](pro20-operational/bikecraft/head-angle-capture.json). Per ripetere il lato Studio usare le quote in `fixture.overrides` come `BIKECRAFT_COMPARISON_INPUTS` e impostare `BIKECRAFT_COMPARISON_EDITED_FIELD=head_angle` e `BIKECRAFT_COMPARISON_EDITED_VALUE=73.5` nel [programma di acquisizione](pro20-operational/bikecraft/capture.cjs). Il confronto diretto P69 resta aperto.

### Riferimenti nell’SVG di Pro

Il campione ufficiale scaricato il 7 novembre 2026 è un SVG Batik da 1653 × 987 unità con 264 elementi `path`. La radice ha larghezza e altezza e manca `viewBox`. I datum non sono identificati da cerchi o nomi di componenti. Il file e la pagina non riportano versione Pro e BCAD sorgente. Il campione è un riscontro sul formato da ispezionare per P69. SHA-256 `62101e57b70e9eb90bbc884dd623006aafd51d8e2e011ab91d014cf2533463c0`. [Guida Pro](https://www.bikecad.ca/dxf_export) · [Campione SVG ufficiale](https://www.bikecad.ca/faqFiles/sample_svg.svg).

Per un export del modello di prova, misurare nello stesso sistema SVG, dopo le trasformazioni dei gruppi, i centri dei due mozzi, il centro BB e la sommità sterzo. Registrare le coordinate con chiavi `rearHub`, `frontHub`, `bottomBracket`, `headTop`, ciascuna come coppia `[x, y]`, per una vista laterale orientata verso destra. Poi eseguire:

```sh
python3 scripts/pro20_compare.py svg-landmarks /percorso/alle/misure-pro.json
```

Il comando restituisce il riferimento usato nel [resoconto BikeCraft](pro20-operational/bikecraft/bikecraft-capture.json), con mozzo posteriore all’origine, asse X verso il mozzo anteriore, asse Z verso l’alto e distanza fra i mozzi pari a uno. Confrontare BB e sommità sterzo dopo l’allineamento e documentare la precisione delle misure. Verificare separatamente la scala fisica del disegno usando un interasse noto, perché la normalizzazione rimuove la scala.

## Esiti BikeCraft Studio

Chrome 156.0.8078.81, motore WASM. Il [modello iniziale](pro20-operational/bikecraft/bikecraft-before.json) e il [resoconto numerico](pro20-operational/bikecraft/bikecraft-capture.json) sono riproducibili con lo [script Playwright](pro20-operational/bikecraft/capture.cjs). Avviare Studio sulla porta 8799 o impostare `BIKECRAFT_STUDIO_URL`, quindi eseguire lo script con Playwright disponibile in Node. Il percorso di output predefinito è `build/pro20-comparison-capture/bikecraft`.

| Operazione | Esito osservato |
|---|---|
| P76 | Il file JSON si è riaperto in una nuova pagina con reach 392 mm e stack 566 mm. Il nuovo salvataggio ha restituito gli stessi byte. |
| P77 | La sequenza di reach è stata 392 → 402 → 392 → 402 mm, con stack fisso a 566 mm. Annulla e Ripeti hanno ripristinato i documenti attesi e l’interasse rispettivamente a 989,571 e 999,571 mm. |
| P69 | L’[SVG scaricato](pro20-operational/bikecraft/bikecraft-side.svg) coincide con il disegno laterale visualizzato e si apre separatamente in Chrome. Il BB è all’origine e la sommità dello sterzo è a (402, −566) mm nell’SVG con Y verso il basso. La distanza orizzontale fra gli assi concorda con l’interasse entro 0,001 mm. |

Le due esecuzioni mirate di regressione (163 e 26 test passati) confermano sul lato BikeCraft i casi analitici e di transazione di forcella, ruote, assetto, modi geometria, gap, blocco telaio e trasmissione. Il [protocollo numerico](pro20-comparison.md) specifica le ulteriori misure e gli ingressi da allineare in Pro. Per P69 la guida Pro mostra un export riaperto in Inkscape, con una configurazione e una versione da identificare per il confronto. [Guida SVG BikeCAD Pro](https://www.bikecad.ca/dxf_export).
