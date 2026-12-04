# Importazione offline di quote BCAD

In Studio, open **Import**, choose **.bcad file** and select a preset for missing dimensions. **Check import** shows the candidate side view, declared version, recognised dimensions, assumptions and count of properties that could not be converted. Confirm to replace the open project. Save and reopen the imported project as BikeCraft JSON.

Run `bikecraft import-bcad model.bcad --preset road` to print the import report, or add `--document` for the project alone. The MCP tool `geometry_import_bcad` accepts UTF-8 text, a preset and an optional name. The adapter parses XML locally and sends a normalised document to the solver.

## Quote e modalità

| Gruppo | Perimetro |
| --- | --- |
| Avantreno | Le modalità BCAD 0, 1 e 3 mappano rispettivamente orizzontale effettivo e angolo, avancentro e lunghezza sterzo, reach e stack. Le coppie devono essere complete. I modi basati sul cockpit conservano il preset e generano un avviso. |
| Movimento centrale | Il valore è interpretato come BB drop o altezza da terra solo con il selettore corrispondente. Il risolutore conserva il modo scelto. |
| Carro e piantone | Lunghezza carro solo in modalità lunghezza. Lunghezza piantone solo in modalità centro–sommità. Angolo del piantone, estensione e forme speciali restano assunzioni. |
| Ruote | Diametri esterni e larghezza posteriore dal file quando presenti. Il diametro interno di riferimento del cerchio rimane quello del preset. |
| Altre proprietà | Angolo sterzo diretto. Tubi sagomati, componenti, grafiche e informazioni personali restano fuori dall’importazione. |

Imported dimensions include a SHA-256 reference to the source file. The report marks dimensions derived from both source data and preset values as assumptions. This includes tyre height and bottom bracket drop derived from height. A property with multiple meanings requires a supported mode selector.

BikeCAD originally used this format. The parser accepts UTF-8 Java XML properties up to 500 kB. It recognises the standard Java DTD declaration without loading it and rejects other document types, custom entities, duplicate properties and nested content.

## Evidenza

The reduced fixture exercises numeric dimensions and mode selectors. [Parser tests](../../tests/test_bcad.py) · [Studio fixture](../../tests/fixtures/core_contract/v1/bcad_geometry.bcad)
