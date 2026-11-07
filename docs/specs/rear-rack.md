# Portapacchi posteriore parametrico

La piattaforma ha un ingombro rettangolare e quattro aste cilindriche a lunghezza finita. Altezza e posizione longitudinale si misurano dal centro dell’asse posteriore nel riferimento del suolo. Una posizione negativa arretra la piattaforma. L’inclinazione è relativa al suolo e cresce sollevando l’estremità anteriore. Altezza e posizione individuano il centro dello spessore della piattaforma.

Gli attacchi superiori seguono la lunghezza sviluppata dei foderi, a partire dalla giunzione sella. L’offset si misura verso l’esterno dalla superficie nominale, perpendicolarmente alla tangente locale. Per un progetto senza carro parametrico, si usano i foderi rettilinei di studio. Gli attacchi inferiori usano il porta-forcellino quando modellato e selezionato. Nel modello, la posizione del cursore sposta il porta-forcellino rispetto all’asse. Gli attacchi inferiori seguono la piastra, mentre la piattaforma resta riferita all’asse. In modalità asse, o senza porta-forcellino, il riferimento laterale è metà OLD del mozzo. Il raggio e l’angolo si applicano nel piano del telaio, con 0° in avanti e 90° verso l’alto.

Con il porta-forcellino attivo, il rapporto indica se il centro nominale del fissaggio cade dentro il contorno della piastra, fuori dal contorno o nell’apertura dell’asse. I margini firmati descrivono quel punto rispetto al bordo e alla cava. La verifica di un foro e della bulloneria richiede diametri, forma e ingombri effettivi.

## Ingombri e verifica

Il risultato riporta separatamente le distanze minime firmate dallo pneumatico posteriore e dal guscio del parafango, quando presente. Mostra un intervallo per ogni parte e per l’assieme. Il modello usa il profilo di rivoluzione della gomma, il guscio ad arco finito e un’approssimazione poligonale delle aste con errore incluso nei limiti. Un intervallo tutto positivo prova separazione, uno tutto negativo prova sovrapposizione. Negli altri casi il risultato resta indeterminato. Le aste del parafango, la bulloneria, le interferenze con telaio, freni, talloni o borse e la resistenza al carico sono fuori dal perimetro.

In Studio, aprire **Tubi e costruzione → Attacchi e accessori → Configura portapacchi**. La selezione dal disegno apre lo stesso editor. In CLI, usare `bikecraft rack progetto.json --changes '{"deck_height_mm":380}'`. In MCP, `assembly_rack` accetta `document` e `changes`. Un oggetto aggiorna le quote, `null` rimuove il portapacchi. Il rapporto risolto include riferimenti, ancoraggi, sito nominale, intervalli e cinque solidi di studio esportabili in STEP.

[Prove geometriche e CAD](../../tests/test_rack.py) · [Prove MCP](../../tests/test_mcp.py) · [Riferimento BikeCAD sui punti di montaggio](https://www.bikecad.ca/node/125566)

Il riferimento pubblico BikeCAD descrive la stazione sul fodero, l’offset perpendicolare e l’occhiello inferiore. La famiglia P32 resta parziale e il registro dei confronti diretti resta a **1/90**. [Registro](bikecad-parity-ledger-v1.md)
