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
dell'assieme di riferimento non sono costruite.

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
beam** e scegli un documento beam JSON già creato. Il dialogo mostra i corpi
dichiarati e la posizione dell'asse posteriore come datum astratto. Il comando
**Genera CAD dello studio** offre SolidCraft e STEP dopo la verifica del
manifest; il progetto aperto e la cronologia non cambiano. Se si chiude il
dialogo durante la build, il processo locale continua, ma la risposta non
viene associata a un dialogo successivo: riaprilo e riprova dopo la fine.
Un errore lascia disponibile il documento dello studio per un nuovo tentativo.

L'esempio termina i tubi posteriori presso posizioni di riferimento dell'asse,
ma non modella forcellini, asse o ruota posteriore: non prova appoggio ruota,
allineamento, compatibilità o unione. Non sono modellati sgolature, saldature,
giunzioni, supporto sella, collisioni, resistenza o costruibilità. Il corpo del
piantone non è semplicemente nascosto: non compare nei comandi CAD né nei
file nativo e STEP. [Verifiche](../../tests/test_beam_study.py)
