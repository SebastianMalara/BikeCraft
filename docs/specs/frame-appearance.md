# Livrea del telaio

In Studio, apri **Progetto → Colori e decal**. Attiva un colore base per il telaio. Apri **Colori per parte** per personalizzare i singoli elementi o la forcella. In **Scritte e loghi** puoi aggiungere una scritta o importare un logo composto da poligoni. **Applica livrea** aggiorna il progetto in una sola modifica, che puoi annullare o ripetere.

## Documento e posizionamento

Il campo facoltativo `appearance` del telaio contiene `base`, le eccezioni `colors` e fino a dodici `marks`. In un assieme vive in `frame.appearance`. I colori RGB hanno formato `#rrggbb`. Le decal possono seguire orizzontale, obliquo, piantone e sterzo. La posizione percentuale segue la lunghezza sviluppata dell’asse del tubo. Lo scostamento è trasversale alla tangente proiettata nella vista laterale. La rotazione è relativa alla direzione del tubo nel disegno. Se il progetto non ha un orizzontale, la relativa decal resta nel documento e riappare quando il tubo torna disponibile.

Una scritta può contenere fino a 40 caratteri su una riga. Un logo JSON usa il campo `polygons`, con 1–24 poligoni di 3–64 punti ciascuno. Le coordinate sono coppie numeriche normalizzate fra −0,5 e +0,5 e vengono moltiplicate per la dimensione scelta. Per esempio `{"polygons":[[[-0.45,0.25],[0,-0.3],[0.45,0.25]]]}`. Il motore genera l’SVG dai dati validati.

```sh
bikecraft appearance progetto.json examples/appearance-study.json > progetto-con-livrea.json
```

Il tool MCP `project_appearance(document, appearance)` restituisce il documento aggiornato. Passa `{}` per rimuovere la livrea. Cambiare la livrea conserva geometria, vincoli e componenti.

## Viste e copertura

Colori e decal compaiono nel disegno laterale e nei relativi export 2D. La pianta usa i colori delle parti visibili. Il confronto geometrico usa contorni neutri. Il piano SolidCraft applica i colori ai corpi CAD supportati. Le decal restano in 2D. Il renderer Python di riferimento conserva il campo nel documento e usa la resa precedente.

P85 è parziale. Restano effetti di verniciatura, decal su altre viste o superfici 3D e librerie di loghi e stili. Il confronto diretto con BikeCAD Pro è fermo a 1/90. [Colori in BikeCAD](https://www.bikecad.ca/paint) · [Loghi in BikeCAD](https://www.bikecad.ca/changing_logos)
