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

# Testimone indipendente: sezione ovale diritta

Questa procedura osserva una sezione, senza modificare `tube_interior_check`.
La fixture usa un tubo orizzontale ovale diritto 36 × 26 mm, parametro parete
0,8 mm e rollio 15°, senza attribuzione a un produttore. Il modello costruisce
due ellissi nominali con semiassi rispettivamente 18 e 13 mm, 17,2 e 12,2 mm.
La differenza fra semiassi non è lo spessore minimo normale dell'anello.

Dal checkout, con dipendenze BikeCraft, core nativo e `solidcraft-cli`:

```sh
PYTHONPATH=src python docs/harnesses/curved-section-generate.py --oval
PYTHONPATH=src python docs/harnesses/oval-section-solidcraft.py CARTELLA
```

Sostituire `CARTELLA` con quella stampata dal primo comando. Il secondo apre
il CAD nativo e lo STEP, divide ciascuna copia in memoria a metà lunghezza e
salva risposte e misure in `build/oval-witness/solidcraft.json`; non salva i
modelli dopo il taglio. Nella prova locale ogni metà esponeva otto bordi del
piano. Per ognuno il tool `measure` ha restituito soltanto `length_mm`: non ha
esposto tipo ellisse, centro, semiassi o orientamento. Di conseguenza non è
possibile riusare il controllo rigoroso delle sezioni circolari.

Per una prova distinta dello STEP con FreeCAD 1.1.4 su macOS:

```sh
PYTHONHOME=/Applications/FreeCAD.app/Contents/Resources \
PYTHONPATH=/Applications/FreeCAD.app/Contents/Resources/lib:/Applications/FreeCAD.app/Contents/Resources/Mod \
/Applications/FreeCAD.app/Contents/Resources/bin/python \
  docs/harnesses/curved-section-freecad.py CARTELLA build/oval-witness/freecad.json --oval
```

Lo script verifica forma e dimensioni della fixture, seleziona il solido 4
(non è un identificatore generale STEP) e divide ex novo il modello importato.
Riporta facce, normali e 129 campioni per bordo. Nella prova locale entrambe le
metà erano valide, ciascuna con una faccia piana e due contorni. I bordi erano
**BSpline**, non ellissi esatte. Nei campioni gli estremi lungo gli assi della
sezione erano ±18 e ±13 mm all'esterno, ±17,2 e ±12,2 mm all'interno. Il massimo
residuo dell'equazione ellittica nominale era circa 1,66 × 10⁻⁶; l'area FreeCAD
era 75,900894 mm² contro 75,900879 mm² nominali.

I campioni non costituiscono un limite tra punti né provano l'esattezza delle
curve o la parete minima del solido. Per mostrare la differenza tra misure,
una ricerca numerica campionata dal punto esterno a parametro 45° alla curva
ellittica interna nominale dà circa 0,78922 mm, pur essendo la differenza fra
semiassi 0,8 mm. Non è una certificazione dello spessore minimo normale o globale.

## Distanza minima fra i contorni di una sezione ovale curva

La fixture aggiunge al tubo sella ovale 36 × 26 mm due raccordi da
80 mm, parete parametrica 0,8 mm e rollio 15°. Generarla con:

```sh
PYTHONPATH=src python docs/harnesses/curved-section-generate.py --curved-oval
```

Con FreeCAD 1.1.4 su macOS, sostituire `CARTELLA` con la cartella stampata:

```sh
PYTHONHOME=/Applications/FreeCAD.app/Contents/Resources \
PYTHONPATH=/Applications/FreeCAD.app/Contents/Resources/lib:/Applications/FreeCAD.app/Contents/Resources/Mod \
/Applications/FreeCAD.app/Contents/Resources/bin/python \
  docs/harnesses/curved-oval-wall-freecad.py CARTELLA build/curved-oval-witness/wall-freecad.json
```

FreeCAD riapre lo STEP e seziona indipendentemente il corpo a metà di
ciascun arco, in due piani tra le sezioni usate per costruire il loft.
Verifica due metà solide valide e chiuse con facce piane opposte. Per
ciascuna faccia ordina i due contorni chiusi per area racchiusa e usa
la distanza numerica del kernel fra i contorni BRep completi. Verifica
che le coppie di punti restituite giacciano sul piano e riproducano la
distanza. Il file JSON include punti, stazioni e hash dello STEP.

| Stazione (mm) | Distanza fra i contorni STEP (mm) |
| ---: | ---: |
| 150,700871 | 0,788949892 |
| 327,403938 | 0,788950235 |

Il valore nominale calcolato indipendentemente dal risultato BikeCraft è
0,788951577 mm. Entrambe le facce di ogni taglio concordano. Lo scarto
massimo è stato 0,000001685 mm nella prova locale. La procedura usa una
soglia di verifica di 0,002 mm per queste due sezioni. L’indice del
solido è specifico della fixture.

Nello stesso rapporto, `lateral_wall` misura anche la distanza tridimensionale
tra le pareti dell’intero STEP. Tolte le due facce anulari terminali, le facce
laterali si separano per spigoli condivisi in due gruppi da 20. I due contorni
delle facce terminali identificano la parete interna e quella esterna.
Il controllo esteso BRep/BOP di FreeCAD termina senza errori per questo
solido chiuso. La distanza numerica restituita dal kernel è
**0,788949961 mm**. Le due coppie di punti appartengono alle rispettive
pareti e riproducono la distanza. Due esecuzioni hanno generato lo stesso
JSON, incluso l’hash dello STEP.

La distanza riguarda le due superfici laterali di un solo modello, con
profilo e parete costanti. È un risultato numerico del kernel. Restano
aperte una garanzia formale del minimo, la validazione di loft con sezione
variabile o fuori piano, il confronto sistematico dei raggi CAD e la
resistenza strutturale. La verifica non è integrata in Studio o MCP.

### Riscontro della misura SolidCraft

Con lo stesso STEP e il rapporto appena generato, eseguire:

```sh
PYTHONPATH=src python docs/harnesses/curved-oval-wall-solidcraft.py \
  CARTELLA build/curved-oval-witness/wall-freecad.json build/curved-oval-witness/wall-solidcraft.json
```

Ripetere il comando FreeCAD con un percorso di output diverso e con
`build/curved-oval-witness/wall-solidcraft.json` come terzo argomento.
L’operazione SolidCraft seleziona facce mediante le coordinate delle coppie
FreeCAD e registra la distanza e i punti restituiti, prima sul nativo e poi
sullo STEP. FreeCAD misura quanto distano i punti SolidCraft sullo STEP
dalle rispettive superfici BRep. I due passaggi verificano l’hash dello STEP.

SolidCraft CLI 0.30.1 ha riportato **0,753420018 mm** sia sul nativo sia
sullo STEP. Sullo STEP lo scostamento dal risultato FreeCAD è circa
0,035530 mm. Il punto interno SolidCraft giace sulla parete interna
entro 10⁻⁶ mm. Il punto esterno dista circa **0,046912 mm** dalla parete
esterna del BRep importato in FreeCAD. Questa coppia SolidCraft non
fornisce una misura concorde della distanza fra le due superfici.
Il confronto non identifica la causa dello scostamento.

### Campione ovale curvo con sezione e parete variabili

Generare un secondo fascicolo con:

```sh
PYTHONPATH=src python docs/harnesses/curved-section-generate.py --curved-oval-variable
```

Usare la cartella stampata nel comando FreeCAD precedente. Il modello ha
gli stessi due raccordi e quattro stazioni di grezzo. La parete parametrica
scende da 0,90 a 0,75 mm alla stazione di grezzo 300 mm, dove il profilo
è 37,5 × 27 mm, poi risale a 0,85 mm. Il taglio iniziale è di 20 mm.
La verifica ricalcola per interpolazione del grezzo il profilo nominale
nelle due sezioni misurate, senza usare il calcolo di parete di BikeCraft.

| Sezione sviluppata (mm) | Distanza STEP (mm) | Distanza nominale in sezione (mm) |
| ---: | ---: | ---: |
| 150,700871 | 0,803277592 | 0,803279334 |
| 327,403938 | 0,758218175 | 0,758219497 |

Il solido chiuso supera il controllo BRep/BOP. La misura tridimensionale
tra i due gruppi da 24 facce è **0,739500763 mm**. Come riferimento
indipendente, la distanza nominale nel solo piano della stazione di
grezzo 300 mm è 0,739503981 mm. Due letture dello stesso STEP producono
lo stesso JSON. La vicinanza fra i risultati riguarda questo campione.
La distanza nominale in sezione non è un limite dimostrato per la
distanza tridimensionale. Gli altri profili, i percorsi fuori piano,
le tolleranze fisiche e il controllo in Studio e MCP restano separati.
