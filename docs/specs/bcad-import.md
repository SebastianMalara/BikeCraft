# Importazione offline di quote da file .bcad

In Studio, open **Import**, choose **.bcad file** and select a preset for missing dimensions. **Check import** shows the candidate side view, declared version, recognised dimensions, assumptions and count of properties that could not be converted. Confirm to replace the open project. Save and reopen the imported project as BikeCraft JSON.

Run `bikecraft import-bcad model.bcad --preset road` to print the import report, or add `--document` for the project alone. The MCP tool `geometry_import_bcad` accepts UTF-8 text, a preset and an optional name. The adapter parses XML locally and sends a normalised document to the solver.

## Quote e modalità

| Gruppo | Perimetro |
| --- | --- |
| Avantreno | Le modalità .bcad 0, 1 e 3 mappano rispettivamente orizzontale effettivo e angolo, avancentro e lunghezza sterzo, reach e stack. Le coppie devono essere complete. I modi basati sul cockpit conservano il preset e generano un avviso. |
| Movimento centrale | Il valore è interpretato come BB drop o altezza da terra solo con il selettore corrispondente. Il risolutore conserva il modo scelto. |
| Carro e piantone | Lunghezza carro solo in modalità lunghezza. Lunghezza piantone solo in modalità centro–sommità. Angolo del piantone, estensione e forme speciali restano assunzioni. |
| Forcella e serie sterzo | Con `Fork type` 0, 1 o 2 e `ForkLengthMeasurement{tipo}` 1, `FORK{tipo}L` (lungo il cannotto, maggiore di zero) e `FORK{tipo}R` diventano lunghezza forcella `sqrt(L² + R²)` e offset `R`. Il rapporto non mostra mai L. `Lower stack height` e `Head tube length textfield` sono letti in ogni modalità. Un valore assente o fuori dai limiti del risolutore lascia quello del preset, con un avviso; il file non è mai rifiutato per questo. Per il tipo 1 (ammortizzata) il sag non viene sottratto, e un avviso lo dice: non è provato se BikeCAD lo includa in L. |
| Avancentro | L’avancentro di BikeCAD è la distanza in linea retta fino al mozzo anteriore; BikeCraft tiene quella orizzontale. Con ruote di pari raggio e movimento centrale noto il file è convertito con `sqrt(FC² − drop²)`, e il rapporto mostra il valore convertito. Altrimenti il numero passa com’è, con un avviso che lo dice. In modalità 1 lo stack viene calcolato per tenere la bici in piano solo se le ruote hanno lo stesso raggio, il file dà il movimento centrale, e forcella, serie sterzo e tubo sterzo vengono dal file, l’avancentro in linea retta supera il BB drop e il risultato sta nei limiti del risolutore. Altrimenti resta lo stack del preset, con un avviso sullo stack (in aggiunta a quello sulle parti, se ne manca una). La modalità 0 calcola lo stack dall’orizzontale del file e può restare inclinata, senza un avviso proprio. |
| Ruote | Diametri esterni e larghezza posteriore dal file quando presenti. Il diametro interno di riferimento del cerchio rimane quello del preset. |
| Altre proprietà | Angolo sterzo diretto. Tubi sagomati, componenti, grafiche e informazioni personali restano fuori dall’importazione. |

Lengths in the file are read as millimetres and angles as degrees; there is no unit selector. Imported dimensions include a SHA-256 reference to the source file. The report marks dimensions derived from both source data and preset values as assumptions. This includes tyre height and bottom bracket drop derived from height. A property with multiple meanings requires a supported mode selector.

The parser accepts UTF-8 Java XML properties up to 500 kB. It recognises the standard Java DTD declaration without loading it and rejects other document types, custom entities, duplicate properties and nested content.

## Evidenza

The reduced fixture exercises numeric dimensions and mode selectors. [Parser tests](../../tests/test_bcad.py) · [Studio fixture](../../tests/fixtures/core_contract/v1/bcad_geometry.bcad)
