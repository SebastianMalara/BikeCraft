# Studio tandem

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

In Studio apri **Forcella e cockpit**, **Tandem** e **Studia due postazioni**. La distanza orizzontale e il dislivello fra i movimenti definiscono la seconda postazione. I dettagli consentono di regolare piantone posteriore, selle, manubrio posteriore e dentature. Il disegno distingue la catena di sincronizzazione dalla trasmissione finale. **Scarica parametri JSON** esporta la configurazione per la CLI.

## Riferimenti

- L’origine è il movimento anteriore. Il movimento posteriore è a X negativo. Si conserva l’avantreno del progetto di riferimento e si trasla l’asse posteriore con il nuovo movimento. Il motore ricalcola l’assetto sulla tangente comune alle gomme, l’interasse e le due altezze da terra.
- L’altezza delle selle si misura dal termine del rispettivo piantone lungo l’asse locale. Il manubrio posteriore è un riferimento X/Z dal termine del piantone anteriore. Su un assieme dotato di cockpit viene riportato anche il centro manubrio anteriore risolto.
- La sincronizzazione corre sul lato sinistro e la trasmissione finale sul lato destro. In ciascun circuito il modello calcola raggi primitivi e lunghezza teorica fra due ruote dentate complanari. Con linee sfalsate o cerchi sovrapposti il risultato identifica il vincolo e omette il percorso del circuito interessato. La cadenza posteriore su quella anteriore è il rapporto fra denti di sincronizzazione anteriori e posteriori.

## CLI e MCP

```sh
bikecraft tandem progetto.json --configuration studio-tandem.json
```

Senza configurazione si usano i parametri di studio. Su MCP, `project_tandem` accetta `document` e `configuration` facoltativa. `core_execute` espone la stessa operazione come `project.tandem`. Studio, CLI e MCP usano il core Rust. Il calcolo legge il progetto come riferimento e mantiene separati i parametri del tandem.

### Esempio riproducibile a due postazioni

Il [telaio di riferimento sintetico](../../examples/tandem-reference-frame.json) è un
normale documento telaio; la [configurazione tandem](../../examples/tandem-two-station-study.json)
è un file separato con tutti i parametri espliciti. Non è un documento tandem completo.
Dal checkout, con BikeCraft installato:

```sh
bikecraft tandem examples/tandem-reference-frame.json --configuration examples/tandem-two-station-study.json
bikecraft tandem examples/tandem-reference-frame.json --configuration examples/tandem-two-station-study.json --build
```

Il primo comando risolve le due postazioni e i circuiti; il secondo richiede
SolidCraft e genera lo studio CAD nominale descritto sotto. Il movimento posteriore
è a `[-805, 0, 0]` mm rispetto a quello anteriore, e la distanza tra movimenti
è `805` mm. Entrambe le catene sono studi geometrici teorici, non
componenti CAD montati. Le prove `tests/test_tandem.py` confrontano CLI e MCP;
la prova opzionale `BIKECRAFT_INTEGRATION=1 pytest tests/test_tandem_cad.py -k real_tandem`
costruisce e riapre nativo e STEP, verificando corpi, sezioni e volumi nominali.
La fixture non dimostra giunzioni, compatibilità fisica o resistenza strutturale.

Il modello ha due postazioni, geometria schematica e catene a lunghezza teorica continua. Restano il documento CAD tandem completo, più di due postazioni, fasi e interferenze delle pedivelle, collegamenti e tensionamento reali.

### Studio CAD nominale

`bikecraft tandem progetto.json --configuration configurazione.json --build` e il tool MCP
`tandem_build` generano uno studio SolidCraft e STEP in millimetri. I riferimenti dei due
movimenti e dei tubi posteriori derivano da `project.tandem`; il triangolo anteriore conserva
la geometria risolta del progetto. Il secondo movimento assume diametro, larghezza e parete
del primo; boom 38 × 1 mm, tubo sella posteriore 28,6 × 0,8 mm, orizzontale posteriore
31,8 × 0,9 mm, foderi 16 × 0,8 e 19 × 0,9 mm sono sezioni circolari ipotizzate.
I foderi sono singoli elementi nel piano centrale, non una coppia destra/sinistra.

I corpi restano separati e sovrapposti, senza sgolature o saldature: non sono specificati
forcellini, ruote, forcella, catene, giunzioni o idoneità strutturale. Il file CAD è uno
studio fisso: per cambiare le dimensioni occorre rigenerarlo dal progetto. Sono accettati
telai diamond standard oppure step-through con tubo superiore omesso, tubo diagonale presente
e almeno un tubo aggiuntivo rettilineo. Gli estremi aggiuntivi devono essere ospitati da
tubo sella, diagonale, sterzo o scatola movimento. Entrambi richiedono tubo sella rettilineo,
senza sezioni personalizzate, giunti nominali, manicotti o carro esplicito; le altre forme
vengono rifiutate prima della scrittura. Il fascicolo
verifica dimensioni e volumi nominali e la riapertura dei corpi nativi e STEP; non dimostra
la costruibilità né la compatibilità fisica.

Il campo `tandem_frame_connectivity` in `plan.json` descrive il sottografo
nominale tra le due postazioni e l'asse posteriore. Gli attacchi coincidono
con le mezzerie dei tubi e, per le due scatole del movimento, con il centro
assiale del corpo. I foderi condividono il riferimento astratto
`rear_axle`, senza un corpo asse o forcellino. I nomi dei corpi in
`members` corrispondono alle verifiche di riapertura in `validation.json`.
Gli innesti ribassati lungo i due piantoni sono indicati in `interior_anchors`
e partecipano al grafo nominale. Gli estremi dei corpi restano in `members`.
Il sottografo di postazioni non estende la prova ai giunti fisici.

Il campo **additivo** `front_frame` (con `front_frame_shared_cad_bodies`) è il grafo
nominale del frontale effettivamente risolto, prodotto dallo stesso codice di
`frame_connectivity`/`bikecraft connectivity`, senza i foderi proxy sostituiti dai
membri tandem. Vale per il diamante e per lo step-through con tubi aggiuntivi
ancorati a `seat_tube`, `down_tube`, `head_tube`, `bb_shell` (e `top_tube` solo se
presente), senza giunti né `omit_down_tube`. Nello step-through il tubo orizzontale
non compare: nessun top tube fantasma. I campi esistenti (`basis`, `anchors_mm`,
`abstract_anchors`, `members`) sono invariati. `BB_shell_PROXY` e `Bent_seat_tube_PROXY`
sono i corpi condivisi tra frontale e postazioni; i datum come `rear_axle` restano
astratti e un ospite `rear_axle` o un telaio con giunti restituisce `null`, mentre
ospiti non validi sono rifiutati dal core. Un collegamento nominale non è un giunto
fisico né una prova di saldatura o resistenza. `tests/test_tandem_front_frame.py`
confronta le membership del grafo con quelle dei corpi SolidCraft e FreeCAD.
La stessa risposta include `nominal_graph`, la vista comune composta dai
sottografi risolti e dai soli corpi condivisi; la
[matrice delle topologie speciali](special-topology-connectivity.md#formato-comune-nominal_graph)
elenca fixture, canali, formato e criteri #20 ancora aperti.

Il file salvato `examples/tandem-step-through-study-document.json` è letto anche da `bikecraft project-connectivity` e da MCP `project_connectivity`: la prova `tests/test_tandem_step_through.py` confronta CLI, MCP, core nativo e file riaperto con `tandem-document-load`, e rifiuta un `kind` diverso. I membri di postazione coincidono con lo scheletro tandem nominale; il traverso basso e il resto del frontale sono nel campo additivo `front_frame`, senza top tube.

Lo stesso sottografo è restituito come `frame_connectivity` da
`bikecraft tandem` senza `--build`, da MCP `project_tandem` e dal core WASM.
Il CAD usa i riferimenti del sottografo per posizionare i tubi tra le postazioni,
i foderi e il movimento posteriore. Gli studi basati su assiemi o su telai fuori
dal profilo CAD nominale restano risolvibili e riportano `null` in questo campo.

In Studio, apri **Collegamenti nominali** nel risultato tandem per leggere i
membri e i relativi riferimenti. Il dettaglio parte chiuso. Al suo interno,
**Telaio anteriore nominale** (anch'esso chiuso all'inizio, con lo stato di apertura
conservato dopo un ricalcolo) elenca i membri del frontale risolto, i collegamenti
dichiarati e gli attacchi dei tubi aggiuntivi con la frazione sul tubo ospite; un tubo
omesso, come il top tube dello step-through, non compare, e il testo ricorda che
contatti, saldature e resistenza non sono verificati. Prova senza browser:
`tests/test_studio_tandem_front_frame_ui.py`; la prova nel browser è `scripts/studio_tandem_front_frame_smoke.cjs`
(tastiera, stato aperto conservato, assenza del top tube nello step-through, stato
obsoleto, 1366 e 390 px; `--zoom200` per Chrome al 200%). Richiede un Studio con core WASM
ricostruito da `351d831` o successivo. Eseguita su Chrome con core WASM costruito
da `351d831`: 1366 px, 390 px e zoom reale al 200% superati, senza errori di pagina.
Screen reader non provato. Il test con DOM minimale non è una prova browser. Se il tandem si
risolve senza grafo, il dettaglio lo indica e gli altri risultati restano
consultabili. Durante una modifica conserva apertura e focus sul riepilogo
e mostra un avviso fino al ricalcolo. Il percorso è stato verificato sul
telaio tandem di riferimento e sullo step-through, con tastiera, recupero,
desktop, 390 px, reflow a 720 px e zoom reale Chrome al 200%. Screen reader
non provato.

### Documento portabile dello studio CAD

Lo studio tandem salvato a diamante rigido o step-through nel perimetro sopra è esportabile come documento
FreeCAD nativo con `bikecraft freecad-build examples/tandem-study-document.json tandem.FCStd`
o con il tool MCP `freecad_build`. Include due scatole movimento e i tubi
nominali risolti, come corpi separati. La fixture `examples/tandem-step-through-study-document.json`
include un traverso anteriore e può essere esportata anche con `bikecraft freecad-step`. [Ambito, datum e verifica](freecad-export.md).

Il [documento tandem di esempio](../../examples/tandem-study-document.json)
contiene in un solo JSON il telaio v1 normalizzato e tutte le 17 impostazioni
dello studio. Il formato è distinto dai documenti telaio e assieme: usa
`study_document_version: 1`, `kind: tandem` e il profilo esplicito
`cad_profile: nominal-planar-v1`. Questo profilo identifica le sezioni
ipotizzate descritte sopra; non è un componente commerciale né un progetto
costruttivo. Il creatore risolve anche i valori predefiniti prima di salvarli;
un documento riaperto con campi mancanti, sconosciuti o versioni non supportate
viene rifiutato. I dati, le evidenze e i vincoli del telaio sono conservati.

```sh
bikecraft tandem-document-create examples/tandem-reference-frame.json \
  --configuration examples/tandem-two-station-study.json > studio-tandem.json
bikecraft tandem-document-load studio-tandem.json
bikecraft tandem-document-solve studio-tandem.json
bikecraft tandem-document-build studio-tandem.json
```

L'ultimo comando avvia un job CAD persistente; consultarne lo stato con
`bikecraft job-status JOB_ID`. I tool MCP corrispondenti sono
`tandem_document_create`, `tandem_document_load`, `tandem_document_solve` e `tandem_document_build`;
`build_job_status` verifica l'integrità del job. Il job conserva e verifica
separatamente il telaio e la configurazione normalizzati insieme all'identità
del motore; il JSON portabile originale va conservato per riaprire lo studio.
Non si garantisce identità binaria del CAD generato con motori futuri.

In Studio, nel dialogo **Studio tandem → Documento dello studio**, si può
salvare il documento completo o aprirne uno salvato. Il telaio importato resta
uno snapshot separato: il progetto principale e la sua cronologia non
cambiano. Il comando CAD usa lo snapshot dello studio, che può quindi essere
diverso dal progetto corrente; i risultati sono indicati come riferiti a una
revisione diversa quando i telai differiscono. L'apertura e il salvataggio del
documento richiedono il servizio locale per la stessa validazione della CLI;
con servizio non disponibile il progetto e lo studio precedente restano
invariati. Il salvataggio JSON principale e l'esportazione dei soli parametri
mantengono il loro comportamento.

Provati apertura e salvataggio da tastiera, file non valido, errore del servizio
e riprova, risposta tardiva dopo chiusura e riapertura, job con lo snapshot
importato, annulla/ripeti e progetto invariato a 390, 720 e 1366 CSS px e con
zoom Chrome reale al 200%. Il test browser riproduce anche un job SolidCraft
reale dallo snapshot importato; le prove CLI/MCP verificano riapertura nativa e
STEP. Screen reader non provato. I limiti nominali del CAD, inclusi foderi semplificati e assenza di
forcellini, giunzioni, ruote e trasmissione montata, restano invariati.

### Movimento posteriore opt-in

Il profilo `nominal-planar-tandem-rear-bb-v1` permette di dichiarare una
scatola movimento posteriore indipendente da quella anteriore:

```json
{"width_mm": 74, "outer_diameter_mm": 46, "bore_diameter_mm": 36}
```

Il piano riusa il centro e l'asse `stoker_bb_axis` già risolti dal solver e
sostituisce il tubo nominale `tandem_stoker_bb` con il corpo cavo
`tandem_stoker_bb_shell`. Le due facce di interfaccia sono i datum
`stoker_bb_interface_left` e `stoker_bb_interface_drive`, separati dalla
larghezza dichiarata; il foro passante ha il diametro del bore. L'interasse fra
i centri anteriore e posteriore resta esposto separatamente.

La fixture [`tandem-rear-bb-study.json`](../../examples/tandem-rear-bb-study.json)
usa 74×Ø46 con foro Ø36, mentre la scatola anteriore resta 68×Ø40. FreeCAD
1.1.4 riapre FCStd e STEP con 11 corpi/solidi; il guscio posteriore ha bbox
Y±37, superfici cilindriche di raggio 18 e 23, centro `[-805,0,27]` e asse
`[0,1,0]`. Non vengono modellati cuscinetti, filettature, calotte, perni,
saldature, resistenza o compatibilità commerciale. La separazione delle facce
è geometrica e nominale, non un montaggio verificato.

Il profilo precedente `nominal-planar-v1` e i documenti senza `rear_bb` restano
invariati. CLI e MCP usano lo stesso piano; il percorso è host/FreeCAD, non
core/WASM.
