# Sezione di tubo curvo: testimone FreeCAD indipendente

Questa procedura confronta una sezione del tubo tondo curvo prodotto da
BikeCraft con una nuova divisione dello STEP eseguita da FreeCAD. È un
esperimento ripetibile, non una certificazione. Non modifica `tube_interior_check`.

Dal checkout, con le dipendenze BikeCraft, il core nativo e `solidcraft-cli`
disponibili, generare un fascicolo temporaneo:

```sh
PYTHONPATH=src python docs/harnesses/curved-section-generate.py
```

Lo script stampa la cartella creata sotto `build/curved-witness/`. La fixture
usa un tubo sella tondo Ø32 mm, parete nominale 1,1 mm e due curve di raggio
80 mm. Non è attribuita a un produttore. Su macOS, con FreeCAD 1.1.4 installato
in `/Applications/FreeCAD.app`, sostituire `CARTELLA` con il percorso stampato:

```sh
PYTHONHOME=/Applications/FreeCAD.app/Contents/Resources \
PYTHONPATH=/Applications/FreeCAD.app/Contents/Resources/lib:/Applications/FreeCAD.app/Contents/Resources/Mod \
/Applications/FreeCAD.app/Contents/Resources/bin/python \
  docs/harnesses/curved-section-freecad.py CARTELLA build/curved-witness/freecad-section.json
```

Lo script sceglie l'indice 4 dei solidi e la sezione 3 del piano della **sola
fixture sopra**: l'indice non è un identificatore stabile per altri STEP.
Il piano usa centro e tangente della sezione risolta nel piano originale. Il
risultato JSON riporta validità, volume, facce piane, normali, contorni e 129
campioni per bordo. La suddivisione è effettuata ex novo da FreeCAD; non legge
il risultato della suddivisione SolidCraft.

Nella prova locale, alla stazione 153,92174684695084 mm, FreeCAD ha prodotto
due solidi validi con una faccia piana a due contorni su ciascuno. Il centro è
`(-28,5021319413, 0, 151,2067655614)` mm e le normali sono opposte, parallele
a `(-0,3340789184, 0, 0,9425451057)`. I bordi sono BSpline: sui campioni i
raggi sono 15,9999955–16,0000133 mm e 14,8999958–14,9000123 mm. Area FreeCAD
106,7827246 mm² contro 106,7827343 mm² per l'anello nominale. I campioni non
limitano l'errore tra campioni e l'area non dimostra la circolarità.

Sul medesimo STEP, una divisione distinta in SolidCraft ha prodotto due solidi,
ma l'estrattore non ha esposto una faccia piana corrispondente su una metà.
Il risultato SolidCraft non è stato esportato, quindi il confronto non stabilisce
se quella faccia manchi nella sua topologia o soltanto nell'estrattore. Non
sostituire le verifiche di completezza dei bordi con il solo valore del raggio.
Restano non dimostrati lo spessore minimo globale, il raggio reale dell'intero
pezzo, la validità tra sezioni del loft e la resistenza strutturale.
