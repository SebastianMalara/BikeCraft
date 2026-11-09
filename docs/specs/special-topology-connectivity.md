# Connettività nominale delle topologie speciali

Questa pagina confronta i criteri di
[#20](https://github.com/SebastianMalara/BikeCraft/issues/20) con i grafi
nominali integrati per telaio, tandem, cargo, gruppo motore e beam. Elenca le
fixture salvate, il campo restituito da CLI e MCP e le prove che li collegano.

Il rapporto è **nominale**. Descrive membri, collegamenti dichiarati e datum
astratti; non dimostra giunti fisici, contatti, saldature, interferenze,
resistenza o costruibilità. Questi temi restano fuori anche quando una fixture
è completa per il proprio studio geometrico.

## Matrice delle fixture salvate

| Topologia | Fixture | Grafo della topologia | Campo additivo | Canali verificati |
| --- | --- | --- | --- | --- |
| Tandem rigido | [`examples/tandem-study-document.json`](../../examples/tandem-study-document.json) | `members` delle due postazioni e dell'asse posteriore | `front_frame` | `bikecraft project-connectivity`, MCP `project_connectivity`, `project.tandem`, CAD tandem |
| Tandem step-through | [`examples/tandem-step-through-study-document.json`](../../examples/tandem-step-through-study-document.json) | Come sopra, senza tubo orizzontale fantasma | `front_frame` | CLI, MCP, `tandem-document-load`, CAD tandem |
| Bakfiets long-john | [`examples/bakfiets-study-document.json`](../../examples/bakfiets-study-document.json) | Quattro membri fissi fra i due sterzi | `base_frame` | CLI, MCP, `project.bakfiets`, CAD cargo |
| Bakfiets con cassone | [`examples/bakfiets-bucket-study-document.json`](../../examples/bakfiets-bucket-study-document.json) | Come sopra; il cassone non aggiunge membri | `base_frame` | CLI, MCP, `bakfiets-document-load`, CAD cargo |
| Gruppo motore e batteria | [`examples/power-unit-study-document.json`](../../examples/power-unit-study-document.json) | Riferimenti di posa del gruppo e della batteria; batteria assente, su obliquo o su portapacchi | `nominal_graph` di sola posa, senza archi | CLI, MCP, `project.power_unit`, CAD del gruppo |
| Beam con percorso e piastre | [`examples/beam-plate-path-study.json`](../../examples/beam-plate-path-study.json) | `head_to_bb_path` e collegamenti verificati alle piastre | `nominal_graph` con nodi nominali e piastre virtuali espliciti | CLI, MCP, `beam-document-solve`, CAD beam |

Le topologie che restano nel documento telaio non hanno un tipo di studio
separato e usano `frame.connectivity` oppure
`bikecraft project-connectivity --kind frame`:

| Topologia | Fixture | Carattere nominale |
| --- | --- | --- |
| Step-through | [`examples/step-through-study.json`](../../examples/step-through-study.json) | Orizzontale omesso; traverso dichiarato fra piantone e obliquo |
| Mixte | [`examples/mixte-study.json`](../../examples/mixte-study.json) | Due longheroni fra sterzo e asse posteriore astratto |
| Mixte con foderi | [`examples/mixte-rear-stay-study.json`](../../examples/mixte-rear-stay-study.json) | Attacchi ai foderi bassi dichiarati, senza giunti fisici |
| Telaio aperto ramificato | [`examples/open-branched-frame-study.json`](../../examples/open-branched-frame-study.json) | Orizzontale e obliquo assenti, asta e ramo dichiarati |

Le prove delle varianti del documento telaio sono in `tests/test_frame_topology.py`;
quelle degli studi salvati con un tipo proprio, del gruppo motore e del
beam sono in `tests/test_frame_connectivity.py`.

## Cosa dimostrano le prove

`tests/test_frame_connectivity.py` riapre ogni fixture con il loader della
propria topologia e confronta il grafo direttamente con l'output di
`bikecraft project-connectivity` e del tool MCP `project_connectivity`. Il file
salvato sceglie da sé tipo, configurazione e posa; un tipo esplicito diverso o
un override di configurazione o angolo viene rifiutato. Il documento sorgente
non viene modificato.

Per tandem e cargo il campo additivo non è una seconda copia arbitraria:

- `front_frame` è lo stesso grafo di `frame.connectivity` per il frontale
  risolto, senza i foderi proxy sostituiti dai membri tandem;
- `base_frame` è il rapporto completo di `frame.connectivity` del telaio di
  base, perché il cargo conserva l'intera bicicletta di riferimento.

I corpi condivisi sono dichiarati in `front_frame_shared_cad_bodies` e
`base_frame_shared_cad_bodies`. I test confrontano le membership con i corpi
del piano SolidCraft e, dove previsto, con il piano FreeCAD. Il traverso
anteriore del tandem e il traverso basso del cargo compaiono solo nel grafo
del telaio risolto a cui appartengono; il cassone non diventa un membro.

Il gruppo motore conserva riferimenti di posa e host dichiarati, mentre il beam
conserva il percorso fra sterzo e movimento e le connessioni alle piastre solo
dopo la verifica geometrica delle estremità. Anche questi sono collegamenti
nominali, non giunti realizzati.

## Formato comune `nominal_graph`

`project.connectivity` restituisce, per `frame`, `tandem`, `bakfiets`,
`power_unit` e per lo studio beam salvato, il campo additivo `nominal_graph`.
È la vista comune con cui interrogare membri e collegamenti senza assumere un
solo triangolo. Il campo `graph` esistente
resta invariato: la vista comune è una composizione dei sottografi già
risolti, non una seconda geometria.

Il formato ha questi campi:

- `schema_version`: versione dello schema comune;
- `topology`: `frame`, `tandem`, `bakfiets`, `power_unit` o `beam`;
- `members`: elenco di `{id, cad_body, kind, basis, sources}`; `sources` conserva
  il grafo di origine (`frame`, `tandem_front`, `tandem_stations`,
  `bakfiets_base`, `bakfiets_fixed`), l'ID originale e la sua base;
- `connections`: elenco di `{a, b, basis}`; per i punti di ancoraggio
  condivisi aggiunge `anchor`;
- `anchors`: gli ancoraggi dichiarati, compresi quelli verso datum astratti;
- `anchor_groups`: i punti di ancoraggio condivisi e i membri che vi
  concorrono, con `position_mm` quando il sottografo lo espone;
- `paths`: percorsi nominali risolti, come `head_to_bb` nel beam;
- `declared_joints`: giunti dichiarati con `id`, `members`, `basis` e, se ospitato, `host`/`fraction` o `reference`/`position_offset_mm`; `members` è deduplicato e include anche il membro di un solo anchor, senza creare archi;
- `abstract_datums`, `shared_cad_bodies`, `non_material_proxies`, `components` e `status`.

Le regole di composizione sono deliberate:

- Il telaio riusa il rapporto di `frame.connectivity` senza rinominare i
  membri; ogni voce ha `sources` con grafo `frame`.
- Il tandem compone `front_frame` con i membri delle postazioni. Fonde solo i
  corpi elencati in `front_frame_shared_cad_bodies`, cioè `BB_shell_PROXY` e
  `Bent_seat_tube_PROXY`.
- Il cargo compone `base_frame` con i quattro membri fissi dei due sterzi.
  Fonde solo `Head_tube_PROXY`, elencato in `base_frame_shared_cad_bodies`.
- Un corpo non dichiarato condiviso non viene fuso e non viene inventato. Il
  cassone, il rinvio e il traverso restano dove il sottografo risolto li
  colloca, oppure fuori se non sono membri.
- I membri che condividono un `anchor_group` ricevono un collegamento
  nominale con base `shared_nominal_anchor:<anchor>`. È la rappresentazione
  del punto di incontro già dichiarato, non un giunto fisico.
- `rear_axle` e gli altri datum astratti restano in `anchors` e
  `abstract_datums`; non generano collegamenti. Un membro ancorato solo a un
  datum resta separato.
- Nel beam i nodi `joint:*` sono membri con `kind: nominal_joint` e
  `cad_body: null`; le piastre `dropout:*` hanno `kind: virtual_plate` e il
  corpo CAD verificato. Non sono giunti fisici. Il percorso e tutte le
  connessioni sono quelli del rapporto beam, senza archi aggiunti.
- Nel gruppo motore `housing` e `battery` sono membri fisici ma non hanno
  collegamenti materiali. I riferimenti `crank_axis`, `down_tube` e
  `rear_rack` restano ancoraggi di posa con tutti i campi originali
  (`host_datum_mm`, `outward_axis`, `member_datum_mm`, `station_pct`,
  `gap_mm`, `member_face`). Il portapacchi e l'asse non diventano membri o
  corpi fittizi e il gap dichiarato non diventa un montaggio. Lo `status` è
  `nominal_placement_only`; con batteria assente resta solo `housing`.
- Se due fonti usano lo stesso `id` per un corpo **non** condiviso, il secondo
  membro riceve un ID qualificato `<source>:<id>` e resta separato. Gli host
  materiali degli ancoraggi sono rimappati sull'ID canonico; per i tubi extra
  si prova prima l'ID esatto, poi `extra_tube_<host>` e infine l'ID senza
  prefisso. `joint_host.tube` segue la stessa regola. Gli host astratti non
  vengono rimappati.

Le prove sono in `tests/test_frame_connectivity.py`:
`test_common_nominal_graph_reuses_frame_report_without_renaming`,
`test_common_nominal_graph_for_step_through_and_cargo` e
`test_common_nominal_graph_saved_studies_cli_and_mcp` e
`test_common_nominal_graph_beam_and_power_unit_saved_studies`, più le varianti batteria in `tests/test_power_unit.py`. Il caso tandem
step-through conserva il traverso basso e non ricrea il tubo orizzontale; il
caso cargo con cassone non aggiunge il cassone né il rinvio e mantiene
`rear_axle` astratto. La fixture `custom-joint-frame-study.json` dichiara un
giunto su un tubo personalizzato, con due membri personalizzati che vi
terminano; `declared_joints` lo rende esplicito e `tests/test_custom_joint_frame.py`
copre core, CLI e MCP. Il beam conserva percorso, nodi nominali e piastre
virtuali; il gruppo motore resta di sola posa, senza archi. CLI e MCP
restituiscono lo stesso oggetto del core per `project.connectivity`; il beam
salvato è composto nell'host perché il core non decodifica quel documento. La fixture
`examples/open-branched-frame-study.json` verifica l'host
`trave-principale` → `extra_tube_trave-principale`, mentre il tandem
step-through verifica la rimappatura di `seat_tube` → `Bent_seat_tube_PROXY`.
I test Rust `connectivity::common_tests` verificano inoltre che due fonti con
lo stesso `id` e `cad_body` restino separate quando il corpo non è dichiarato
condiviso, che un corpo condiviso venga fuso una sola volta e che gli host
materiali degli ancoraggi siano rimappati mentre i datum astratti restino
invariati.

## Criteri #20

| Criterio | Stato | Evidenza | Residuo |
| --- | --- | --- | --- |
| Grafo telaio generico senza assumere un solo triangolo | Parziale | [Topologia del telaio](frame-topology.md#connettività-nominale) e `crates/bikecraft-core/src/connectivity.rs`: membri fissi per movimento, sterzo e piantone, ospiti enumerati, tubi aggiuntivi dritti e tondi; `nominal_graph` compone i domini senza un triangolo unico | Non è un grafo arbitrario di membri e giunzioni. Tandem, cargo, beam e power_unit usano grafi dedicati; un telaio senza piantone materiale resta fuori dal documento ordinario |
| Cinematica cargo separata dal caso bici normale | Soddisfatto nello studio nominale | [Studio cargo](bakfiets-study.md): operazione separata, due assi, tirante e posa risolta; prove CLI, MCP e WASM | Cerniere, finecorsa e interferenze lungo la corsa restano fuori |
| Interfacce motore documentate | Soddisfatto nello studio nominale | [Gruppo motore](power-unit-study.md): asse pedivelle, uscita, batteria e confronto dei punti dichiarati | Staffe, forature e montaggio di prodotto restano fuori |
| Una fixture completa per ciascuna topologia supportata | Aperto | Le fixture nominali coprono tutte le topologie supportate: gli studi salvati e le varianti del documento telaio elencati sopra | «Completa» include assiemi e interfacce costruttive non ancora integrati. Non viene ridefinita come «nominale» per chiudere il criterio |

Il telaio **senza piantone materiale** ha ora un contratto minimo additivo:
`geometry.topology.omit_seat_tube` con `omit_top_tube: true`, senza ospiti
materiali sul piantone. È supportato solo da `frame.connectivity` e
`project.connectivity`; fit/apply, geometria, viste e build falliscono
esplicitamente, mentre normalize/compare conservano il flag senza creare un
piantone. La
fixture `seat-tube-less-connectivity-study.json` usa membri reali e mantiene
separati la retta di assetto e i datum `seat_top`; non introduce un tubo proxy,
un bordo o una saldatura. Le operazioni ordinarie e il documento generale
versionato restano fuori da questa consegna.

In sintesi: **non manca una fixture nominale per una topologia già supportata**
e aggiungerne un'altra non chiuderebbe il quarto criterio. Restano aperti il
grafo generale e la completezza costruttiva delle fixture; per questo #20 resta
aperta. I criteri 2 e 3 sono verificati nel perimetro dichiarato.
