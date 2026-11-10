# Grafo nominale generale dichiarato

Questo documento descrive un percorso **additivo** per interrogare membri e
giunzioni senza un triangolo, senza piantone, sterzo o scatola movimento
obbligatori. Non sostituisce il documento telaio e non è un formato CAD.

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

## Validazione

Il loader rifiuta senza modificare il documento:

- ID duplicati fra datum, joint e member, o non conformi allo slug;
- estremi con zero o due riferimenti, offset su un joint, riferimenti a datum
  o joint assenti;
- joint con posizione assoluta e datum insieme;
- estremi coincidenti o parete che chiude la sezione;
- assi del datum degeneri o non ortogonali.

## Canali

`bikecraft project-connectivity file.json --kind graph` e MCP
`project_connectivity` con `kind: graph` restituiscono lo stesso rapporto.
Un file salvato seleziona il tipo anche senza `--kind`; un tipo diverso, una
configurazione o un angolo vengono rifiutati. Il percorso è nell'host Python:
non è un'operazione core/WASM.

Il rapporto contiene `members`, `connections`, `anchors`, `declared_joints`,
`datums`, `components` e `status`. `members[].cad_body` è null e
`members[].kind` è `declared_member`: nessun corpo CAD viene inventato. Il
campo `nominal_graph` coincide con `graph`; gli output dei telai e degli studi
esistenti restano invariati.

## Ambito e limiti

Il grafo è **nominale**: non dimostra contatto, saldatura, interferenza,
resistenza, fabbricazione o un telaio completo. Non ha ancora build/CAD,
FreeCAD, STEP, WASM o integrazione con le analisi del telaio. Il documento
telaio ordinario continua a usare i propri ruoli e le proprie guardie.
La fixture di riferimento è
[`examples/general-graph-study.json`](../../examples/general-graph-study.json);
le prove sono in `tests/test_general_graph.py`.

## Criteri #20

Il documento riduce la dipendenza del **nuovo** grafo dai membri fissi e dagli
ospiti enumerati: non assume triangolo, piantone o scatola movimento. Non
trasforma però il documento telaio esistente in un grafo generale e non
fornisce ancora build/CAD/WASM o fixture costruttive. Il criterio del grafo
generale resta quindi **parziale**, e il criterio delle fixture complete resta
aperto. #20 non viene chiusa da questo percorso nominale.
