# Pompa da telaio

In **Tubi e costruzione → Attacchi e accessori → Configura pompa**, scegli orizzontale, obliquo o piantone. L’ancoraggio segue la superficie del tubo, anche su una curva o una sezione ovale ruotata. La distanza si misura lungo la mezzeria sviluppata dall’estremità scelta. A 0° la pompa è sul lato sinistro del tubo. L’offset sposta l’asse della pompa verso l’esterno rispetto all’inviluppo radiale nominale. L’inclinazione positiva allontana l’estremità opposta dall’asse del tubo. Si possono invertire testa e manico e ruotare la testa attorno all’asse.

La posa montata sottrae la compressione impostata alla lunghezza estesa. Il limite della corsa è la differenza fra lunghezza estesa e lunghezza minima. Il modello generico usa cinque cilindri per testa, corpo, stelo, manico e beccuccio. SVG, SolidCraft e STEP mostrano la posa montata. La distinta registra una massa mancante finché non viene inserita una misura.

## Luce durante la corsa

Il report distingue posa montata, posa estesa e intera corsa. Durante la compressione, ogni cilindro del modello conserva orientamento e diametro. I suoi estremi traslano in modo affine lungo l’asse. Il suo volume spazzato è quindi il cilindro fra la posizione iniziale minima e quella finale massima. La verifica usa l’unione di questi cilindri per trovare contatti a qualsiasi compressione ammessa.

Per ciascun cilindro il motore calcola la distanza firmata dai campioni sulla mezzeria del tubo e da punti sulle sue sezioni. La distanza è 1-Lipschitz. Per due campioni a distanza sviluppata `h` e valori `a, b`, un limite inferiore sulla mezzeria è `max(a-h, b-h, (a+b-h)/2)`. Il passo è al massimo 4 mm. Sottraendo il raggio massimo dell’inviluppo del tubo e un margine numerico, si ottiene un limite inferiore per il tubo pieno. Un punto effettivo della mezzeria o della sezione fornisce un limite superiore. Un limite inferiore positivo dimostra separazione. Un limite superiore negativo indica sovrapposizione con l’inviluppo del tubo. Se l’intervallo contiene zero, l’esito è indeterminato.

La verifica riguarda l’inviluppo pieno del tubo scelto e le primitive di studio. Tubi vicini, giunzioni, supporti, cavi e accessibilità richiedono verifiche separate. Un risultato sulla corsa non certifica il montaggio o la compatibilità di un prodotto commerciale.

## CLI e MCP

`bikecraft pump progetto.json --changes '{"reference":"end","compression_mm":15}'` aggiorna il progetto. Via MCP, `assembly_pump(document, changes)` restituisce anche quote, solidi e limiti. Passare `changes: null` per rimuovere la pompa. Le modifiche parziali conservano le altre quote.

La documentazione BikeCAD descrive pompa comprimibile, riferimenti ai tubi principali e orientamento di testa e manico. BikeCraft usa una pompa generica e riferimenti alla mezzeria sviluppata. Le varianti commerciali e il confronto numerico diretto restano aperti. [Riferimento BikeCAD](https://bikecad.ca/pump) · [Prove BikeCraft](../../tests/test_pump.py)
