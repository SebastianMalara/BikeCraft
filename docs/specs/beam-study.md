# Studio CAD beam esplicito

Il [documento portabile di esempio](../../examples/explicit-beam-study.json)
rappresenta uno studio beam sintetico con otto corpi: canotto sterzo, scatola
movimento e sei tubi cavi rettilinei dichiarati. Non contiene il piantone,
l'orizzontale o l'obliquo standard né foderi standard o un reggisella. La
sella è un riferimento indipendente salvato: non è un corpo montato nel CAD.

Il documento è un envelope distinto, `study_document_version: 1`, `kind:
"beam"`, `cad_profile: "explicit-tube-graph-v1"`, con `reference_assembly`.
L'assieme di riferimento serve solo a risolvere quote e datum; le sue ruote e
il piantone standard non sono materiale dello studio. Il costruttore CAD usa
solo canotto, scatola e `topology.extra_tubes` dichiarati. Il fascicolo salva
`document.json`, il piano esplicito, `interfaces.json` con soli datum astratti,
file nativo, STEP e verifiche; non esporta le interfacce di un telaio ordinario
come se il piantone esistesse nel modello.

La topologia richiede l'omissione dei due tubi standard e almeno due tubi
aggiuntivi, con un percorso **nominale dichiarato** tra sterzo e scatola. Sono
ammessi ospiti `head_tube`, `bb_shell`, `rear_axle`, nodi `joint:` e altri
tubi aggiuntivi. `rear_axle` è un riferimento astratto: non connette i membri.
Nodi riferiti alla vecchia sommità del piantone restano datum teorici. Un
ospite su piantone o su foderi non modellati, manicotti, profili dei tubi
standard personalizzati, carro dichiarato e altri componenti montati sono
respinti; anche livree e decalcomanie non sono supportate. Non vengono
sostituiti con proxy. Le ruote necessarie al formato
dell'assieme di riferimento non sono costruite. Il profilo originale senza
retrotreno fisico resta leggibile e invariato.

```sh
bikecraft beam-document-create riferimento-assieme.json > beam.json
bikecraft beam-document-load beam.json
bikecraft beam-document-solve beam.json
bikecraft beam-document-build beam.json
```

I corrispondenti strumenti MCP sono `beam_document_create`,
`beam_document_load`, `beam_document_solve` e `beam_document_build`.
La build è sincrona, usa il backend SolidCraft locale e riporta i percorsi
ai file prodotti. Non usa il sistema di job persistenti.

In Studio, apri **Tubi e costruzione → Topologia del telaio → Apri studio
beam** e scegli un documento beam JSON già creato. Il dialogo distingue il
datum astratto del profilo originale dai solidi del profilo con supporto
posteriore. Il comando
**Genera CAD dello studio** offre SolidCraft e STEP dopo la verifica del
manifest; il progetto aperto e la cronologia non cambiano. Se si chiude il
dialogo durante la build, il processo locale continua, ma la risposta non
viene associata a un dialogo successivo: riaprilo e riprova dopo la fine.
Un errore lascia disponibile il documento dello studio per un nuovo tentativo.

L'esempio originale termina i tubi posteriori presso posizioni di riferimento dell'asse,
ma non modella forcellini, asse o ruota posteriore: non prova appoggio ruota,
allineamento, compatibilità o unione. Non sono modellati sgolature, saldature,
giunzioni, supporto sella, collisioni, resistenza o costruibilità. Il corpo del
piantone non è semplicemente nascosto: non compare nei comandi CAD né nei
file nativo e STEP. [Verifiche](../../tests/test_beam_study.py)

## Piastre-forcellino e asse dichiarati

Il [secondo documento portabile](../../examples/beam-rear-support-study.json)
usa `cad_profile: "explicit-tube-graph-rear-v1"` e contiene `rear_support`.
Le due piastre forate generiche e l'asse cilindrico sono corpi separati: il
modello contiene 11 solidi, senza piantone, reggisella, mozzo o ruota. Le facce
interne delle piastre coincidono con le quote laterali OLD dichiarate;
l'asse deve attraversare entrambe e avere almeno 0,2 mm di gioco diametrale
nei fori. Queste quote sono ipotesi geometriche, non una norma o una verifica
di compatibilità.

Ogni voce di `rear_support.connections` dichiara un'estremità di tubo e una
piastra. Il controllo richiede che il centro dell'estremità giaccia sulla
faccia interna e che il suo raggio nominale sia entro il rettangolo e fuori
dal foro. È richiesta almeno una dichiarazione per lato. Il controllo non
dimostra l'accoppiamento della superficie completa, il taglio né la saldatura.
Per costruire un nuovo documento, passare lo stesso oggetto `rear_support`
al tool MCP `beam_document_create` oppure a `beam-document-create
--rear-support supporto.json`. Il profilo astratto senza il campo conserva
il comportamento precedente. [Test CLI/MCP e CAD](../../tests/test_beam_rear_support.py)

Nella fixture le piastre misurano 45 × 30 × 8 mm, i fori hanno diametro
12 mm e l'asse dichiarato Ø11,8 × 162 mm. SolidCraft verifica corpi, volumi,
assi dei fori e riapertura nativo/STEP. Una lettura indipendente FreeCAD dello
STEP ha trovato 11 solidi validi, gioco radiale 0,1 mm fra asse e ciascuna
piastra, e intersezioni grezze tubo–piastra di circa 138 e 143 mm³ per lato.
Quelle compenetrazioni indicano corpi non sgolati, non un giunto realizzato.
Non sono modellati mozzo, ruota, filetti, serraggio, saldature o resistenza.

La prova FreeCAD è opzionale, su macOS con l'app installata. Dopo la build,
sostituire `CARTELLA` con la directory restituita:

```sh
PYTHONHOME=/Applications/FreeCAD.app/Contents/Resources \
PYTHONPATH=/Applications/FreeCAD.app/Contents/Resources/lib:/Applications/FreeCAD.app/Contents/Resources/Mod \
/Applications/FreeCAD.app/Contents/Resources/bin/python \
  docs/harnesses/beam-rear-freecad.py CARTELLA /tmp/beam-rear-freecad.json
```

Lo script rilegge lo STEP e identifica i corpi da volume e centro; non usa le
misure SolidCraft come risultato. Se l'identificazione non è univoca fallisce.

## Percorso nominale attraverso una piastra

La [fixture con percorso su piastra](../../examples/beam-plate-path-study.json)
usa il profilo posteriore esistente e cinque tubi aggiuntivi. Non ha un tubo
che colleghi direttamente la scatola allo sterzo: il percorso dichiarato passa
da una delle piastre e dalle due estremità assegnate a quella stessa piastra.
I nodi nominali coincidenti dei due tubi sono distinti: è la dichiarazione
verificata sulla piastra a permettere il percorso. Se si elimina il supporto
posteriore, lo studio è respinto.

Il controllo `connectivity` restituito da `beam-document-solve` contiene il
percorso `head_to_bb_path` e le connessioni con la loro origine. Usa lo stesso
grafo che decide se accettare la costruzione: le connessioni tubo–piastra vi
entrano soltanto dopo la verifica geometrica delle estremità. La piastra
sinistra e quella destra restano distinte; il datum dell'asse e il cilindro
con gioco non sono trattati come collegamenti fra le piastre. Un percorso
che richiederebbe l'asse per unirle viene respinto. Il percorso è nominale,
non una verifica di giunzione, contatto completo o resistenza. `project.connectivity`
restituisce anche `nominal_graph`: conserva percorso e connessioni del rapporto,
rappresenta i nodi `joint:*` come `nominal_joint` senza corpo CAD e le piastre
come `virtual_plate`; l'asse resta un datum astratto e non un collegamento.
La composizione avviene nell'host CLI/MCP, perché il documento beam non è
decodificato dal core.

La build di questa fixture contiene dieci corpi. Native e STEP sono stati
riaperti; lo stesso [testimone FreeCAD](../harnesses/beam-rear-freecad.py)
controlla fori, asse e intersezioni grezze tubo–piastra. Restano fuori ruota,
mozzo, saldature, sgolature e verifiche costruttive. Il controllo è specifico
dello studio beam: il grafo telaio generale resta limitato ai membri e datum
supportati. [Test](../../tests/test_beam_plate_path.py)
### Export FreeCAD e STEP del beam esplicito

Il profilo `explicit-beam-graph-v1` esporta i membri dichiarati dello studio
beam senza piantone: canotto, scatola movimento e tubi beam. La fixture
[`beam-seatless-export-study.json`](../../examples/beam-seatless-export-study.json)
è riaperta in FreeCAD 1.1.4 con otto corpi e otto solidi STEP.

Il profilo `explicit-beam-graph-rear-v1` aggiunge il supporto posteriore
dichiarato di [`beam-plate-path-study.json`](../../examples/beam-plate-path-study.json):
due piastre forcellino come corpi separati, senza ponti fra loro e senza ruota
o mozzo. L'asse resta un datum di `rear_support`, non un solido del profilo:
l'inventario atteso è `modeled_bodies` meno `beam_rear_axle`, nove corpi per
questa fixture. La fixture è riaperta con nove corpi e nove solidi STEP; il
telaio ordinario senza piantone resta un contratto di sola connettività.

La risoluzione dei membri usa il core nativo; la validazione del percorso e
il costruttore beam restano nell'adattatore Python host, non in WebAssembly.
