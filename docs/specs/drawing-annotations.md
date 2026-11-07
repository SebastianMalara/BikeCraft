# Quote e note della vista laterale

In Studio, nella vista **Laterale**, apri **Quote e note** accanto a **Esporta disegno**. Scegli il tipo, i riferimenti e lo scostamento, poi premi **Applica alla vista**. Puoi riaprire una quota dal menu **Annotazione**, modificarla o rimuoverla. Le quote partecipano ad Annulla e Ripeti. Il JSON conserva anche le quote che non possono essere disegnate nella revisione corrente.

- **Riferimento del telaio o dell’assieme.** La quota segue il punto dopo una modifica della geometria. Sono disponibili assi ruota, movimento centrale, sterzo, piantone, giunti dell’orizzontale e dell’obliquo, testa forcella e, se montati, manubrio e sella.
- **Punto fisso.** X in avanti e Z verso l’alto, in mm dal centro del movimento centrale. Si può digitare la coppia X/Z oppure impostarla da **Scegli sul disegno**. I riferimenti si possono selezionare anche dal disegno.
- **Tipi.** Distanza diretta, orizzontale e verticale nel piano della vista. Angolo tra due raggi con vertice intermedio da 0° a 180°. Inclinazione da X positivo, con segno e Z positivo verso l’alto. Nota con un solo riferimento.
- **Posizione.** Lo scostamento è relativo ai riferimenti. Per quote orizzontali e note, positivo verso l’alto. Per quote verticali, positivo verso X. Per la distanza diretta, positivo a sinistra della direzione dal primo punto al secondo nel piano X/Z. Le quote angolari usano il raggio dell’arco.

L’SVG laterale include le annotazioni risolte e amplia l’inquadratura quando necessario. Nella pianta, le annotazioni laterali restano nel documento e la vista non le mostra. Quando un componente manca o i punti coincidono nella misura scelta, l’editor mostra lo stato e permette di correggere i riferimenti.

## CLI e MCP

```sh
bikecraft annotations progetto.json quote.json > progetto-quotato.json
bikecraft draw progetto-quotato.json --view side > tavola.svg
```

`quote.json` contiene l’intero elenco ordinato. Nel progetto telaio si salva in `drawing_annotations`, nel progetto assieme in `frame.drawing_annotations`. Un elenco vuoto rimuove il campo. In MCP, `project_annotations(document, annotations)` sostituisce l’elenco e restituisce il progetto aggiornato. `project_drawing(document, view)` restituisce SVG e, nella vista laterale, i riferimenti disponibili e lo stato e valore di ciascuna quota. L’operazione del core è `project.annotations`.

```json
[
  {
    "id": "reach-dal-bb",
    "kind": "horizontal",
    "label": "Reach",
    "anchors": [
      {"kind": "datum", "datum": "bb"},
      {"kind": "datum", "datum": "head_top"}
    ],
    "offset_mm": 90
  }
]
```

`document.compare` indica il cambiamento delle annotazioni come modifica di presentazione. La funzione copre la vista laterale, con quote e note in mm e gradi. Restano da fare quote nelle altre viste, posizionamento automatico per evitare sovrapposizioni, cartigli, scala fisica del foglio ed export PDF delle tavole. [Prove geometriche](../../tests/test_drawing_annotations.py) · [Documentazione BikeCAD sulle quote utente](https://www.bikecad.ca/user_dimensions)
