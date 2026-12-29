# Esportazione nativa FreeCAD

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

BikeCraft usa FreeCAD in un processo Python locale per costruire un documento
`.FCStd` dal progetto salvato. La generazione usa il motore BikeCraft per
risolvere le quote e il kernel di FreeCAD per creare i corpi. Il percorso
nativo usa il progetto JSON come sorgente. SolidCraft e STEP restano percorsi
di esportazione distinti.

## CLI e MCP

```sh
bikecraft freecad-build progetto.json telaio.FCStd
```

Per uno studio long-john salvato è disponibile lo stesso comando:

```sh
bikecraft freecad-build examples/bakfiets-study-document.json long-john.FCStd
bikecraft freecad-build examples/bakfiets-bucket-study-document.json cargo-con-cassone.FCStd
```

Il profilo `nominal-long-john-v1` aggiunge sette tubi cavi separati alle parti
del telaio, sulle mezzerie e con le sezioni nominali già risolte dal percorso
SolidCraft; sono inclusi bracci, tirante e proxy centrale della forcella. Il
profilo `nominal-long-john-bucket-v1` aggiunge inoltre il corpo cavo
`bakfiets_bucket`: pareti e fondo di uguale spessore, aperto superiormente,
collocato nell'inviluppo neutro del cassone. Il corpo è indipendente dalla posa
dello sterzo e non introduce fissaggi o giunti. La posa irraggiungibile viene
rifiutata prima di creare il file. Non sono modellati ruote, giunzioni,
cuscinetti o saldature; il risultato non certifica montaggio, resistenza o
fabbricazione. CLI e MCP accettano il documento portabile dello studio. In
Studio il dialogo cargo esporta lo stesso documento per entrambi i profili.

Per un documento `kind: graph` il profilo host `explicit-general-graph-v1`
esporta soltanto i membri dichiarati:

```sh
bikecraft freecad-build examples/general-graph-study.json graph.FCStd
bikecraft freecad-step examples/general-graph-study.json graph.step
```

Gli estremi sono quelli risolti dal grafo; i datum diventano sistemi di
coordinate e i joint restano riferimenti, senza corpi. La fixture ha sei membri
e viene riaperta con sei corpi e sei solidi STEP. Non è un'operazione
core/WASM e non estende il documento telaio.

Per il joint `coaxial_butt` la fixture
[`general-graph-coaxial-joint-study.json`](../../examples/general-graph-coaxial-joint-study.json)
esporta quattro corpi separati con facce anulari corrispondenti; la verifica
FreeCAD misura distanza zero, volume comune zero e STEP con quattro solidi.
Non viene creato alcun solido per datum o joint e non si deduce saldatura o
resistenza.

Per uno studio beam esplicito senza piantone e senza supporto posteriore è
disponibile un profilo separato:

```sh
bikecraft freecad-build examples/beam-seatless-export-study.json beam-seatless.FCStd
bikecraft freecad-step examples/beam-seatless-export-study.json beam-seatless.step
```

Il profilo `explicit-beam-graph-v1` contiene soltanto i membri dichiarati:
canotto, scatola del movimento e sei tubi beam (base, frontale, due catene e
due posteriori). Non crea un tubo sella, un fodero o una piastra non
dichiarati. Restano fuori ruota, forcella e giunzioni fisiche. La fixture è
riaperta in FreeCAD 1.1.4 con otto corpi e otto solidi STEP.

Per il beam con supporto posteriore dichiarato è disponibile il profilo
`explicit-beam-graph-rear-v1`:

```sh
bikecraft freecad-build examples/beam-plate-path-study.json beam-rear.FCStd
bikecraft freecad-step examples/beam-plate-path-study.json beam-rear.step
```

Il profilo aggiunge le due piastre `rear_dropout_left` e `rear_dropout_drive`
come corpi distinti. L'asse `beam_rear_axle` resta un datum astratto di
`rear_support` e non viene esportato come solido, coerentemente con il
perimetro dei soli membri del telaio. L'inventario atteso è quindi
`modeled_bodies` meno `beam_rear_axle`: nove corpi per questa fixture. Le
piastre usano il centro forcellino, lo spessore e il foro dichiarati e non
creano un ponte fra loro. Il profilo accetta solo forcellini fissi, senza
asola slider o sede mozzo; altre varianti vengono rifiutate. Sono esclusi
mozzo, ruota, perni, filetti, saldature e resistenza. La fixture è riaperta con
nove corpi e nove solidi STEP.

Il telaio ordinario senza piantone resta limitato alla connettività.

Il profilo `frame` può esportare anche un telaio con carro dichiarato composto
da quattro foderi diritti a sezione tonda e due piastre fisse con foro passante.
La fixture `examples/mixte-rear-stay-study.json` verifica i due longheroni
attaccati ai rispettivi foderi bassi. L’inventario include i foderi dichiarati
al posto dei proxy. FCStd e STEP contengono dodici solidi separati, senza
saldature o lavorazioni di giunzione. Gli assiemi con carro dichiarato e i
carri con ponti, flange, curve, slider o sedi mozzo restano fuori da questo
profilo.

Per lo studio tandem salvato a diamante rigido o step-through nel perimetro
[documentato](tandem-study.md), senza tubi personalizzati,
manicotti o carro speciale, è disponibile anche:

```sh
bikecraft freecad-build examples/tandem-study-document.json tandem.FCStd
```

Il profilo `nominal-planar-tandem-v1` contiene i componenti del telaio anteriore,
i cinque tubi nominali tandem e due scatole movimento separate. I foderi
standard del telaio sorgente sono sostituiti dalle due aste mediane tandem;
l'asse posteriore e la seconda scatola usano i datum tandem risolti. Prima della
scrittura l'inventario è confrontato con il piano SolidCraft. Il parametro
`BBOuter.Height` rimane modificabile per la scatola anteriore; la seconda è un
solido di studio, non collegato parametricamente. La fixture step-through contiene
11 corpi separati incluso il traverso; le varianti fuori dal perimetro sono rifiutate. Non sono modellati
saldature, ruote o giunzioni e il file non è una verifica costruttiva.

### STEP tramite FreeCAD

Per esportare soltanto i solidi in STEP senza avviare SolidCraft:

```sh
bikecraft freecad-step progetto.json telaio.step
```

Il tool MCP equivalente è `freecad_step(document)`. Il percorso accetta gli
stessi documenti supportati dalla generazione nativa: telaio, assieme con
ruote/avantreno, studio tandem rigido e studio long-john con o senza cassone.
Crea
un FCStd verificato in una cartella temporanea privata, esporta solo i corpi
espliciti e reimporta lo STEP in FreeCAD. Prima di pubblicare controlla unità
millimetriche dichiarate, numero, validità, volumi, baricentri e ingombri come
insieme di solidi, senza dipendere dai nomi o dall'ordine nello STEP. La
cartella temporanea viene rimossa e un file esistente non è sovrascritto.

Lo STEP contiene geometria di interscambio: non trasferisce i datum, gli sketch,
i vincoli né l'editabilità parametrica del FCStd. Non certifica montaggio,
interferenze, saldature o costruzione; mantenere il documento BikeCraft per
rigenerare il modello. Le prove locali comprendono telaio, assieme, tandem e
long-john con e senza cassone, con FreeCAD 1.1.4; non implicano prova su una
diversa versione.

La cartella di destinazione deve esistere. Un file già presente viene
conservato. MCP `freecad_build(document)` scrive in una nuova sottocartella
dell’output BikeCraft. Entrambi restituiscono profilo, percorso, SHA-256
dell’artefatto e del documento JSON serializzato, versione FreeCAD, volume e
ingombri dei corpi, origine e orientamento dei riferimenti riaperti.

Il percorso verificato usa FreeCAD 1.1.4 su macOS arm64. BikeCraft rileva il
bundle standard oppure usa `BIKECRAFT_FREECAD_PYTHON` per selezionare
l’interprete compatibile. Se serve, `BIKECRAFT_FREECAD_LIB_DIR` indica la
cartella del modulo `FreeCAD`. Una configurazione assente o incompatibile
produce un errore prima di pubblicare un artefatto. Le altre piattaforme
richiedono una prova del proprio runtime.

Una prova di installazione del wheel macOS arm64 ha verificato il comando
CLI, il worker incluso nel pacchetto e il messaggio con un interprete
inesistente. Sono stati riaperti sia il telaio sia l’assieme con avantreno.

## Geometria ed editabilità

- Il profilo telaio include tubi tondi standard, chainstay tubolari, sterzo,
  scatola movimento con foro cilindrico e riferimenti principali. Conserva
  i profili assiali dei tubi butted e usa raccordi analitici per le curve
  standard risolte.
- I profili personalizzati diritti possono essere tondi o ovali, anche con
  diametri e spessori variabili, rifilo, inversione e rotazione di sezione.
  Per un ovale l'asse maggiore resta lo stesso lungo il tubo e le stazioni
  devono rimanere distinte. Il tondo usa una rivoluzione assiale. L'ovale
  usa due loft rigati sulle stazioni risolte con sottrazione della cavità.
  Sono verificati ingombri, volume e topologia dopo la riapertura.
- I profili personalizzati tondi e ovali supportano anche un raccordo
  planare certificato o più raccordi planari certificati tra tratti
  tangenti, con sezione e parete costanti lungo il taglio. L'ovale
  richiede assi distinti di oltre 0,000001 mm. FreeCAD estrude e ruota
  gli anelli sulle sezioni risolte, fonde i solidi in ordine lungo il
  percorso e verifica volume, ingombri alla riapertura e BOP. Le prove
  includono una curva a S e due raccordi nello stesso verso, con assi e
  rotazioni ovali diversi. Profili curvi variabili e percorsi senza
  certificazione planare restano fuori da questo ambito.
- Il profilo assieme aggiunge cerchi, pneumatici e mozzi nominali sulle
  posizioni risolte delle due ruote. Quando presente, l’avantreno comprende
  gli inviluppi cilindrici risolti di forcella, serie sterzo, attacco e manubrio.
  Il telaio, le ruote e i riferimenti usano la geometria effettiva dell’assieme.
  Richieste con sella, trasmissione, freni o altri componenti montati
  vengono rifiutate esplicitamente, come i telai con yoke schematico senza
  carro esplicito o con sezioni personalizzate non supportate.
- Il carro esplicito conserva i foderi risolti e le piastre fisse supportate.
  Il modello parziale esclude le piastre scorrevoli o con incasso per il mozzo
  e i manicotti del piantone. Il campo `omitted` del rapporto e il commento
  del documento FCStd elencano le parti escluse.
- Nella scatola movimento i cilindri e il taglio sono oggetti nativi con
  espressioni. In FreeCAD, modifica **BB outer cylinder (edit width) →
  Height** e ricalcola. Il foro condivide l’altezza e la scatola resta
  centrata su Y. Cambiare questa quota aggiorna la scatola nel file FreeCAD.
  Gli altri solidi nominali sono oggetti `Part::Feature` separati e
  posizionabili. I riferimenti sono sistemi di coordinate nativi.

La verifica riapre il documento, controlla la topologia con FreeCAD e confronta
volumi, ingombri dei corpi di rivoluzione e riferimenti con il piano risolto.
Il caso telaio ha 9 corpi e il caso con ruote e avantreno ne ha 27, entrambi con 6
riferimenti. Il controllo di modifica ricalcola una scatola da 68 a 72 mm.
I corpi restano nominali e separati. Accoppiamenti, sgolature, filettatura e
resistenza richiedono una verifica distinta.

La [prova STEP indipendente](../harnesses/freecad-road-step.md) riguarda
l’esportazione e la riapertura del provino road in FreeCAD, separatamente
dai percorsi di esportazione del prodotto.

```sh
BIKECRAFT_FREECAD_INTEGRATION=1 pytest tests/test_freecad_export.py tests/test_freecad_runtime.py
```

## Studio

**Genera 3D** apre un dialogo con tre scelte, ciascuna sul percorso già esistente:
**SolidCraft** (il lavoro di generazione locale, con avanzamento sotto il titolo
del progetto), **FreeCAD · FCStd** con **Crea FCStd** e **STEP** con **Crea STEP**.
Lo STEP è prodotto oggi da FreeCAD, con lo stesso profilo dell'FCStd, e richiede
FreeCAD configurato; un generatore STEP autonomo non è ancora disponibile e il
dialogo lo dichiara. Un FreeCAD assente emerge come errore al tentativo, non come
disponibilità presunta. Studio usa la revisione corrente e mostra la versione di
FreeCAD e l'impronta breve del documento. **Scarica FCStd** o **Scarica STEP**
recupera il file verificato dell'ultimo formato generato; ogni formato conserva il
proprio risultato. Lo STEP contiene i solidi verificati alla riapertura in FreeCAD.
Se il progetto cambia, l'indicazione passa alla revisione precedente e una nuova
generazione produce un file distinto. Se un tentativo non riesce, il link al
precedente file verificato rimane disponibile insieme all’avviso. Il percorso richiede FreeCAD locale e
rispetta i limiti geometrici indicati sopra. I file sono creati in sottocartelle nuove
dell'output BikeCraft, senza sovrascrivere una destinazione esistente.

Nei dialoghi **Cargo a passo lungo** e **Tandem**, apri **Esporta FreeCAD**
dopo il calcolo e scegli il formato prima di generare il file. L'export usa
lo studio portabile della posa risolta, anche quando caricato da un file
salvato. Il download compare dopo la verifica dell'artefatto. Una modifica
o la chiusura del dialogo invalida il link per quella vista. Sono abilitati
long-john e tandem rigido con grafo nominale disponibile; il cassone aperto è
supportato anche dalla route Studio. La verifica browser del dialogo con
cassone resta da eseguire.
Il progetto principale e la sua cronologia restano distinti dallo studio.

La prova Studio copre tastiera, desktop, 390 px e zoom Chrome 200%, download,
stato dopo modifica e recupero da telaio non supportato o FreeCAD assente. La
suite ordinaria usa un servizio simulato; la prova con FreeCAD locale si avvia
con `BIKECRAFT_FREECAD_REAL=1 node scripts/studio_freecad_smoke.cjs` mentre
Studio è avviato. Resta da verificare con uno screen reader.

Per i dialoghi degli studi, i casi browser sono disponibili con
`node scripts/studio_ux_smoke.cjs --freecad-study-only` e
`node scripts/studio_ux_smoke.cjs --freecad-study-zoom`. Il test
`test_real_freecad_studio_download` riapre i quattro profili con FreeCAD
locale in entrambi i formati e verifica l'impronta dei file scaricati dal
server Studio.
Per il long-john è disponibile anche il profilo opt-in
`nominal-long-john-tie-v1`: riusa il piano cargo e aggiunge due occhi anulari
separati ai centri del tirante, con datum di interfaccia separati. Le fixture
neutra e sterzata a 25° vengono riaperte con 18 corpi/solidi. Non è una verifica
dell'intera corsa né un montaggio commerciale.
Per il gruppo motore è disponibile il profilo opt-in
`power-unit-mount-plate-v1`: una piastra parametrica con due fori derivati
dalle coppie `mount_pairs` risolte. La fixture neutra esporta un corpo e uno
STEP con un solido; assi e interasse dei fori sono verificati in FreeCAD reale.
Non modella motore, viti o resistenza.
Per il tandem è disponibile il profilo opt-in
`nominal-planar-tandem-rear-bb-v1`: scatola posteriore esplicita con larghezza,
diametro esterno e foro indipendenti dall'anteriore, due datum di faccia e
riapertura STEP con 11 solidi. Non modella cuscinetti, filetti o montaggio
commerciale.
Per il telaio senza piantone è disponibile il profilo conservativo
`seat-tube-less-frame-members-v1`: usa la geometria normalizzata, esporta solo
i membri materiali risolti (canotto, scatola movimento, obliquo e tubi extra
dichiarati), senza piantone proxy, foderi semplificati o retrotreno implicito.
`bb_bore` può essere omesso; l'obliquo è accettato solo dritto e tondo e gli override
ovali vengono rifiutati. La fixture ha cinque corpi e cinque solidi STEP. Con un `rear_triangle`
dichiarato il profilo è `seat-tube-less-frame-explicit-rear-v1` e aggiunge i
quattro foderi e le due piastre dichiarati, con gli stessi corpi del carro
esplicito ordinario: 11 corpi e 11 solidi STEP riaperti in FreeCAD
([`seat-tube-less-rear-study.json`](../../examples/seat-tube-less-rear-study.json)).
I foderi alti partono dal datum astratto `seat_top`, che non è un ospite
materiale, salvo `start_host` esplicito su un membro supportato
([`seat-tube-less-rear-hosted-study.json`](../../examples/seat-tube-less-rear-hosted-study.json),
stesso profilo e 11 corpi). Con `start_host` sul `bb_shell` per i foderi bassi e
`end_on_dropout` ([`seat-tube-less-rear-connected-study.json`](../../examples/seat-tube-less-rear-connected-study.json))
il grafo è `nominal_connected`, sempre con 11 corpi e 11 solidi STEP. La guardia di `frame.solve`, fit e preview resta attiva.
Le fixture hosted già dichiarate sono esportabili senza nuove geometrie:
`beam-hosted-joint-study.json` produce 9 corpi con asse astratto come datum,
`mixte-hosted-joint-study.json` produce 13 corpi con foderi dritti e dropout.
Il `mixte-curved-host-study.json` esporta 13 corpi: per `rear_chain_left`
usa la sweep esatta `line/arc/line`, con centro, raggio 60, angolo ed estremi
risolti, senza polilinea o tubo raddrizzato. Per i foderi orizzontali tondi, anche una curva a S esporta ogni arco risolto
e i rettilinei tangenti intermedi. Gli angoli ammessi sono fra 0 e 180 gradi,
estremi esclusi. Il CAD verificato non
dimostra contatti o saldature ai giunti.
