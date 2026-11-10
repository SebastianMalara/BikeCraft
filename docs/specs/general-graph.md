# Grafo nominale generale dichiarato

Questo documento descrive un percorso **additivo** per interrogare membri e
giunzioni senza un triangolo, senza piantone, sterzo o scatola movimento
obbligatori. Non sostituisce il documento telaio; è un formato nominale, non un
formato CAD nativo. I suoi membri possono essere esportati dall'host in
FreeCAD/STEP con il profilo dedicato.

## Documento

Un file `kind: graph` con `graph_version: 1` contiene:

```json
{
  "graph_version": 1,
  "kind": "graph",
  "name": "Grafo nominale generale",
  "datums": [{"id": "bb", "origin_mm": [0, 0, 0]}],
  "joints": [{"id": "knee", "position_mm": [200, 0, 320]}],
  "members": [
    {"id": "lower", "start": {"datum": "bb"}, "end": {"joint": "knee"},
     "diameter_mm": 40, "wall_mm": 1.2}
  ]
}
```

- `datums` sono riferimenti di coordinate con origine e assi, mai membri o
  corpi. Un joint può essere assoluto (`position_mm`) o relativo a un datum
  (`datum` + `offset_mm`).
- Ogni estremo di `members` punta a un `datum` o a un `joint`, non a un ruolo
  telaio fisso. Un member ha sezione circolare uniforme dichiarata.
- `joints` sono punti d'incontro dichiarati. I membri che li condividono sono
  collegati nominalmente fra loro; un datum non collega nulla.

### Attacchi a un altro membro

Un estremo può anche essere `{"member": "<id>", "fraction": 0.45}`: il punto a
`fraction` (0–1) lungo l'asse di un altro membro del documento, senza
`offset_mm`. È additivo: i documenti esistenti non cambiano. L'estremo resta sul
membro ospite, che non viene spezzato né cambia corpo. Il rapporto ha un'ancora
con `host_kind: "member"` e `fraction`, e un collegamento nominale
`declared_member_attachment` fra i due membri (uno per coppia). I membri si
risolvono in più passate, indipendentemente dall'ordine nel file. Sono respinti:
membro mancante, attacco a se stesso, frazione assente o fuori da 0–1, `fraction`
senza `member`, `offset_mm`, più di un riferimento per estremo e cicli («Member
attachments contain a cycle»). L'attacco è dichiarato e nominale: non descrive
contatto, saldatura o sagomatura del giunto.

## Validazione

Il loader rifiuta senza modificare il documento:

- ID duplicati fra datum, joint e member, o non conformi allo slug;
- estremi con zero o più di un riferimento (datum, joint o member), offset su un
  joint, riferimenti a datum, joint o member assenti;
- joint con posizione assoluta e datum insieme;
- estremi coincidenti o parete che chiude la sezione;
- coordinate risolte da datum/offset non finite, o lunghezze risolte non finite;
- assi del datum degeneri, non finiti o non ortogonali.

## Canali

`bikecraft project-connectivity file.json --kind graph` e MCP
`project_connectivity` con `kind: graph` restituiscono lo stesso rapporto.
Un file salvato seleziona il tipo anche senza `--kind`; un tipo diverso, una
configurazione o un angolo vengono rifiutati. Per `kind: graph` il rifiuto
scatta per **presenza della chiave**, quindi anche `configuration: {}`,
`configuration: null` e `handlebar_deg: 0` sono respinti sia dal core sia
dall’host. Il contratto di validazione e
rapporto è implementato in Rust ed è esposto da `project.connectivity kind:
graph`; CLI, MCP e `engine.execute` WASM usano la stessa implementazione. Il
FreeCAD resta un servizio host che consuma il rapporto risolto, senza una
seconda validazione Python.

Il rapporto contiene `members`, `connections`, `anchors`, `declared_joints`,
`datums`, `components` e `status`. `members[].cad_body` è null e
`members[].kind` è `declared_member`: nessun corpo CAD viene inventato. Il
campo `nominal_graph` coincide con `graph`; gli output dei telai e degli studi
esistenti restano invariati. Il target WASM compila e i casi vengono generati
per `engine.execute`; la parità nativo–WASM in Chromium è registrata nella [valutazione di #20](special-topology-connectivity.md#parità-nativowasm-nel-browser).

## Ambito e limiti

Il grafo è **nominale**: non dimostra contatto, saldatura, interferenza,
resistenza, fabbricazione o un telaio completo. L'export FreeCAD/STEP è un
servizio host per i soli membri dichiarati; usa il rapporto core ma non integra
le analisi del telaio. Il documento telaio ordinario continua a usare i
propri ruoli e le proprie guardie.
La fixture di riferimento è
[`examples/general-graph-study.json`](../../examples/general-graph-study.json);
le prove sono in `tests/test_general_graph.py`.

## Criteri #20

Il documento riduce la dipendenza del **nuovo** grafo dai membri fissi e dagli
ospiti enumerati: non assume triangolo, piantone o scatola movimento. Non
sostituisce però il documento telaio esistente: lo deriva solo nel sottoinsieme
descritto sopra, e non
fornisce giunti fisici o fixture costruttive con contatti e resistenza. Il
contratto grafo è ora core/WASM; il criterio del grafo telaio generale resta
**parziale** perché il documento telaio conserva ruoli e ospiti enumerati, e il
criterio delle fixture complete resta aperto. #20 non viene chiusa da questo
percorso nominale.

## Export FreeCAD e STEP

Il profilo host `explicit-general-graph-v1` esporta i soli `members` del
documento, usando gli estremi risolti da datum e joint e la sezione circolare
dichiarata:

```sh
bikecraft freecad-build examples/general-graph-study.json graph.FCStd
bikecraft freecad-step examples/general-graph-study.json graph.step
```

I `datums` diventano sistemi di coordinate FreeCAD, non solidi; i `joints`
restano riferimenti e non producono corpi o collegamenti. La fixture ha sei
membri e viene riaperta con sei corpi FCStd e sei solidi STEP. Il datum `head`
ha assi ruotati e il membro `upper` usa un offset, così la prova verifica gli
assi e gli estremi risolti, non solo le coordinate assolute. Non vengono
creati piantone, scatola movimento, foderi o altri membri telaio. CLI e MCP
`freecad_build`/`freecad_step` usano lo stesso piano.

Restano fuori saldature, contatti, interferenze, resistenza e fabbricazione.
Il profilo CAD è host-only, ma legge il rapporto del core; non trasforma il
documento telaio in un grafo generale.

## Giunto coassiale di testa

Un joint può dichiarare `type: coaxial_butt` con esattamente due `members`:

```json
{"id": "splice", "type": "coaxial_butt",
 "members": ["boom-rear", "boom-front"], "position_mm": [400, 0, 0]}
```

La validazione richiede che entrambi i membri abbiano **un estremo nel joint**,
che i loro altri estremi siano in direzioni opposte (assi coassiali) e che
diametro esterno e parete coincidano. Il rapporto descrive il contatto come
`annular_butt` con area anulare, posizione e asse; non deduce saldatura,
fusione, pressione, resistenza o fabbricabilità.

La fixture [`general-graph-coaxial-joint-study.json`](../../examples/general-graph-coaxial-joint-study.json)
ha quattro tubi e due joint nominali oltre allo splice coassiale. FreeCAD reale
esporta quattro corpi separati: le due facce anulari a `x=400` hanno la stessa
area (`146,2726 mm²`), distanza zero e volume comune zero. Lo STEP viene
riaperto con quattro solidi indipendenti. Il profilo resta
`explicit-general-graph-v1`; nessun solido viene creato per datum o joint.

## Derivazione da un telaio salvato

`bikecraft frame-graph telaio.json` (opzione `--graph-only` per il solo
documento) e il tool MCP `frame_to_graph` derivano un documento `kind: graph` da
un telaio salvato, in modo deterministico. La fixture
[`open-branched-frame-graph.json`](../../examples/open-branched-frame-graph.json) è
la derivazione del [telaio aperto ramificato](../../examples/open-branched-frame-study.json):
cinque membri (`bb-shell`, `head-tube`, `seat-tube`, `montante-ramo`,
`trave-principale`), tutti gli attacchi extra sono interni e usano gli attacchi a
membro, quindi nessun tubo viene spezzato.

- **Preservato:** estremi e sezioni di ogni membro convertito (uguali alla
  geometria del solutore), e tutti i collegamenti nominali del telaio fra i
  membri convertiti. La derivazione verifica da sé entrambe le cose e si ferma se
  differiscono. Lo STEP reale del grafo derivato ha 5 corpi con volumi e bbox
  uguali ai corrispondenti corpi del telaio.
- **Ridotto, dichiarato:** la scatola movimento e il canotto sono tubi uniformi
  (diametro esterno e foro); la scatola è un tubo lungo Y di lunghezza
  `bb_width`.
- **Escluso, elencato in `conversion.excluded`:** i quattro foderi proxy semplificati
  del telaio, che non sono membri dichiarati.
- **Rifiutato, con tutte le cause in `FrameGraphError`:** `rear_triangle`
  dichiarato (piastre, flange, archi), manicotti, override dei tubi, canotto
  rastremato, piantone curvo, tubi a catalogo con parete variabile (i tubi
  superiore e obliquo dei telai ordinari), layout dei foderi non tubolare, giunti
  nominali della topologia, extra tube ancorati ad assi o foderi posteriori e id
  che collidono; i documenti non-telaio (assieme, tandem, cargo, motore, beam,
  grafo) non sono telai. Per questo la derivazione di un telaio ordinario con tubi
  a catalogo viene rifiutata, non approssimata.
- **Fuori:** forcella, ruote e assieme; la derivazione non trasforma il
  documento telaio in un formato di lavoro e non è invertibile. Il collegamento è
  nominale; nessuna saldatura, sagomatura, contatto, resistenza o
  fabbricabilità.

La prova è in [`test_frame_graph.py`](../../tests/test_frame_graph.py) (derivazione,
geometria, relazioni, mutazione della sorgente, rifiuti, STEP reale, CLI/MCP) e
[`test_general_graph_member_anchors.py`](../../tests/test_general_graph_member_anchors.py)
(contratto degli attacchi). I casi nativo/WASM, compresi gli attacchi a membro e il
ciclo rifiutato, sono nel report Chromium su `a262474` ([parità](special-topology-connectivity.md#parità-nativowasm-nel-browser)).

## Topologie ancora senza fixture costruttiva

- I joint generali di tipo `nominal` documentano solo un incontro dichiarato;
  non hanno contatto anulare o prova CAD.
- I carri personalizzati/curvi fuori dal perimetro del profilo frame restano
  rifiutati; le varianti supportate non vengono estese da questo lavoro.
- Il profilo grafo non modella saldature, contatti pressati, superfici non
  anulari, resistenza o fabbricazione.

Questo lavoro non chiude #20: aggiunge una fixture costruttiva verificata per
**un** tipo di giunto, non per tutte le topologie.
