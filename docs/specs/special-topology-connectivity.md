# Accettazione delle topologie speciali

Questa pagina aggiorna la matrice di accettazione di
[#20](https://github.com/SebastianMalara/BikeCraft/issues/20) alla base
`7a4bb17`. Distingue:

- **nominale**: grafo di membri, collegamenti e datum dichiarati o risolti;
- **costruttivo**: almeno un artefatto CAD/STEP reale, riaperto, con inventario
  verificato;
- **completo per il criterio 4**: fixture salvata, prova nominale effettiva e
  almeno una prova costruttiva per la topologia. Non significa prodotto
  commerciabile, saldabile o verificato a resistenza.

I criteri espliciti della issue sono quattro: grafo telaio generico senza un
solo triangolo, cinematica cargo separata, interfacce motore documentate e una
fixture completa per ciascuna topologia supportata. Resistenza, saldature,
fabbricabilità, filettature, gioco, compatibilità commerciale, corsa completa
e assiemi di produzione sono **idee future**, non criteri espliciti: restano
limiti dichiarati e non vengono usati per promuovere o chiudere #20.

## Matrice delle topologie supportate

### Telaio e varianti

| Topologia | Fixture salvata | Prova effettiva | Canale | Copertura costruttiva | Lacuna per «completa» |
| --- | --- | --- | --- | --- | --- |
| Step-through | [`step-through-study.json`](../../examples/step-through-study.json) | [`test_frame_topology.py`](../../tests/test_frame_topology.py), [`test_freecad_step.py`](../../tests/test_freecad_step.py) | Core/CLI/MCP per connettività; FreeCAD reale per STEP | Profilo `frame`: 9 solidi riaperti e confrontati | Nessuna lacuna nella prova di export di questa fixture |
| Mixte base | [`mixte-study.json`](../../examples/mixte-study.json) | [`test_mixte_rails_real_cad_and_step_roundtrip`](../../tests/test_frame_topology.py) | `frame.connectivity`, CLI/MCP; SolidCraft/STEP | SolidCraft + STEP reali dei due longheroni (2 corpi verificati) | No per il criterio 4; FreeCAD dedicato non necessario |
| Mixte hosted/giunto | [`mixte-hosted-joint-study.json`](../../examples/mixte-hosted-joint-study.json) | [`test_frame_topology.py`](../../tests/test_frame_topology.py), [`test_freecad_hosted_fixtures.py`](../../tests/test_freecad_hosted_fixtures.py) | `frame.connectivity`, CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 13 corpi, estremi risolti e dropout verificati | CAD verificato; il giunto dichiarato non prova contatto fisico |
| Mixte con host curvo | [`mixte-curved-host-study.json`](../../examples/mixte-curved-host-study.json) | [`test_frame_topology.py`](../../tests/test_frame_topology.py), [`test_freecad_hosted_fixtures.py`](../../tests/test_freecad_hosted_fixtures.py) | `frame.connectivity`, CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 13 corpi; `rear_chain_left` usa la sweep esatta line/arc/line, raggio 60 e arco risolto | CAD verificato; il collegamento nominale non prova contatto fisico o saldatura |
| Guardia per pattern rear fuori profilo (non topologia supportata) | Mutazione sintetica dentro [`test_unsupported_rear_arc_patterns_are_rejected_clearly`](../../tests/test_freecad_hosted_fixtures.py); nessun file salvato rifiutato | [`test_freecad_hosted_fixtures.py`](../../tests/test_freecad_hosted_fixtures.py) | Piano FreeCAD; nessun export | Rifiuto chiaro per più archi o angolo ≥ π; nessun fallback a polilinea | **Non è una topologia CAD supportata**: è una guardia di regressione e non costituisce da sola un criterio di chiusura #20 |
| Mixte con foderi dichiarati | [`mixte-rear-stay-study.json`](../../examples/mixte-rear-stay-study.json) | [`test_freecad_mixte_rear.py`](../../tests/test_freecad_mixte_rear.py) | CLI/MCP FreeCAD | FreeCAD + STEP: 12 corpi, inventario e volumi verificati | No per il criterio 4; giunti e prodotto restano fuori perimetro |
| Telaio aperto ramificato | [`open-branched-frame-study.json`](../../examples/open-branched-frame-study.json) | [`test_open_branched_fixture_cad_native_and_step`](../../tests/test_frame_topology.py) | `frame.connectivity`, CLI/MCP; SolidCraft/STEP | SolidCraft + STEP dei membri dichiarati | No per il criterio 4; FreeCAD dedicato assente |
| Senza piantone | [`seat-tube-less-connectivity-study.json`](../../examples/seat-tube-less-connectivity-study.json) | [`test_seat_tube_less.py`](../../tests/test_seat_tube_less.py), [`test_freecad_seatless_frame.py`](../../tests/test_freecad_seatless_frame.py), [`test_freecad_seatless_rear.py`](../../tests/test_freecad_seatless_rear.py), [`test_freecad_seatless_rear_host.py`](../../tests/test_freecad_seatless_rear_host.py), [`test_freecad_seatless_rear_connected.py`](../../tests/test_freecad_seatless_rear_connected.py), [`test_seatless_connectivity_gap.py`](../../tests/test_seatless_connectivity_gap.py) | `frame.connectivity`, `project.connectivity` core/CLI/MCP; `frame.connectivity_geometry` per il CAD; FreeCAD CLI/MCP | FreeCAD + STEP: 5 membri materiali (`head_tube`, `bb_shell`, `down_tube`, due extra); niente piantone proxy. Con `rear_triangle` dichiarato ([`seat-tube-less-rear-study.json`](../../examples/seat-tube-less-rear-study.json)): 11 corpi e 11 solidi, foderi e piastre dichiarati. Fixture collegata ([`seat-tube-less-rear-connected-study.json`](../../examples/seat-tube-less-rear-connected-study.json)): grafo `nominal_connected` per dichiarazioni esplicite (`start_host` su `bb_shell` e `beam-base`, `end_on_dropout` sulle quattro piastre), geometria effettiva verificata, FCStd + STEP riaperti con 11 corpi e 11 solidi, CLI/MCP e casi nativo/WASM | **Soddisfatto nel perimetro dichiarato, criterio 4**: nessun retrotreno implicito né piantone proxy; i casi datum-only restano `nominal_disconnected` (`seat_top` e `bb` astratti); `start_host` dei foderi bassi solo su `bb_shell`; giunti sagomati, saldature, resistenza e costruibilità non sono modellati; fit/preview restano rifiutati |
| Giunto su membri personalizzati | [`custom-joint-frame-study.json`](../../examples/custom-joint-frame-study.json) | [`test_custom_joint_frame.py`](../../tests/test_custom_joint_frame.py), [`test_freecad_step.py`](../../tests/test_freecad_step.py) | Core/CLI/MCP nominale; FreeCAD reale per STEP | Profilo `frame`: 11 solidi riaperti e confrontati | La prova non verifica il contatto fisico al giunto |

La riga «pattern fuori profilo» è una **guardia di test con mutazione**, non una
topologia supportata. `mixte-curved-host-study.json` è ora esportato; la
mutazione verifica solo che pattern non rappresentabili vengano rifiutati senza
fallback. Non conta quindi come fixture costruttiva né come criterio autonomo
di chiusura #20.

### Tandem, cargo, motore

| Topologia | Fixture salvata | Prova effettiva | Canale | Copertura costruttiva | Lacuna per «completa» |
| --- | --- | --- | --- | --- | --- |
| Tandem rigido | [`tandem-study-document.json`](../../examples/tandem-study-document.json) | [`test_freecad_tandem.py`](../../tests/test_freecad_tandem.py), [`test_frame_connectivity.py`](../../tests/test_frame_connectivity.py) | Host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 11 corpi, datumi e inventario verificati | No per il criterio 4; prodotto e trasmissione reale restano fuori |
| Tandem step-through | [`tandem-step-through-study-document.json`](../../examples/tandem-step-through-study-document.json) | [`test_real_freecad_and_step_reopen_preserve_step_through`](../../tests/test_tandem_step_through.py) | Host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 11 corpi, senza tubo orizzontale ricreato | No per il criterio 4; il frontale è ancora nominale |
| Tandem con scatola posteriore dichiarata | [`tandem-rear-bb-study.json`](../../examples/tandem-rear-bb-study.json) | [`test_tandem_rear_bb.py`](../../tests/test_tandem_rear_bb.py) | Host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 11 corpi; guscio 74×Ø46, foro Ø36, due facce a ±37 | No per il criterio 4; nessun cuscinetto, filetto o montaggio reale |
| Cargo long-john base | [`bakfiets-study-document.json`](../../examples/bakfiets-study-document.json) | [`test_real_freecad_long_john_cli_mcp_and_independent_bodies`](../../tests/test_freecad_export.py) | Host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 16 corpi, due assi e tirante | No per il criterio 4; carro/collisioni/prodotto restano fuori |
| Cargo con cassone | [`bakfiets-bucket-study-document.json`](../../examples/bakfiets-bucket-study-document.json) | [`test_real_freecad_bucket_two_poses_fcstd_step_and_open_body`](../../tests/test_freecad_export.py) | Host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 17 corpi, cassone cavo | No per il criterio 4; cassone e accessori non sono prodotto |
| Cargo con interfacce tirante | [`bakfiets-tie-interface-study.json`](../../examples/bakfiets-tie-interface-study.json), [`bakfiets-tie-interface-steered-study.json`](../../examples/bakfiets-tie-interface-steered-study.json) | [`test_real_freecad_tie_interface_two_poses_fcstd_and_step`](../../tests/test_bakfiets_tie_interfaces.py) | Host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 18 corpi; occhi ai centri solver in 0° e 25° | No per il criterio 4; due pose campione, non tutta la corsa |
| Gruppo motore standard | [`power-unit-study-document.json`](../../examples/power-unit-study-document.json) | [`test_power_unit_native_and_step_roundtrip`](../../tests/test_power_unit.py), [`test_frame_connectivity.py`](../../tests/test_frame_connectivity.py) | `project.power_unit`, host CLI/MCP; SolidCraft/STEP | SolidCraft + STEP del gruppo e degli inviluppi | No per il criterio 4; FreeCAD non copre il gruppo standard |
| Gruppo motore con supporto | [`power-unit-mount-interface-study.json`](../../examples/power-unit-mount-interface-study.json) | [`test_power_unit_mount_interface.py`](../../tests/test_power_unit_mount_interface.py) | Host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: piastra 120×30×6, due fori Ø8 | No per il criterio 4; niente motore, staffa telaio, viti o resistenza |

### Beam e grafo dichiarativo

| Topologia | Fixture salvata | Prova effettiva | Canale | Copertura costruttiva | Lacuna per «completa» |
| --- | --- | --- | --- | --- | --- |
| Beam esplicito senza piantone | [`beam-seatless-export-study.json`](../../examples/beam-seatless-export-study.json) | [`test_freecad_beam_seatless.py`](../../tests/test_freecad_beam_seatless.py) | Beam host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 8 membri dichiarati | No per il criterio 4; senza supporto posteriore |
| Beam con supporto posteriore | [`beam-plate-path-study.json`](../../examples/beam-plate-path-study.json) | [`test_freecad_beam_rear.py`](../../tests/test_freecad_beam_rear.py) | Beam host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 9 membri del telaio; asse astratto come datum | No per il criterio 4; piastre generiche, niente mozzo/ruota |
| Beam con giunto dichiarato | [`beam-hosted-joint-study.json`](../../examples/beam-hosted-joint-study.json) | [`test_frame_connectivity.py`](../../tests/test_frame_connectivity.py), [`test_freecad_hosted_fixtures.py`](../../tests/test_freecad_hosted_fixtures.py) | Beam host CLI/MCP; FreeCAD CLI/MCP | FreeCAD + STEP: 9 corpi, estremi risolti; asse astratto come datum | CAD verificato; il nodo dichiarato non prova contatto fisico |
| Grafo standalone nominale | [`general-graph-study.json`](../../examples/general-graph-study.json) | [`test_general_graph.py`](../../tests/test_general_graph.py), [`test_freecad_general_graph.py`](../../tests/test_freecad_general_graph.py) | Core/CLI/MCP/WASM; FreeCAD CLI/MCP | FreeCAD + STEP: 6 membri; datum separati, nessun solido per giunti | Il rapporto è esposto anche come `nominal_graph`, ma non è derivato da un documento telaio; parità nativo–WASM in Chromium eseguita (vedi sotto) |
| Grafo standalone con giunto coassiale | [`general-graph-coaxial-joint-study.json`](../../examples/general-graph-coaxial-joint-study.json) | [`test_general_graph_coaxial.py`](../../tests/test_general_graph_coaxial.py), [`test_freecad_general_graph_coaxial.py`](../../tests/test_freecad_general_graph_coaxial.py) | Core/CLI/MCP/WASM; FreeCAD CLI/MCP | FreeCAD + STEP: 4 corpi; facce anulari a contatto, volume comune zero | Il rapporto è esposto anche come `nominal_graph`, ma non è derivato da un documento telaio; un solo tipo di giunto; parità nativo–WASM in Chromium eseguita (vedi sotto) |
| Grafo derivato dal telaio aperto ramificato | [`open-branched-frame-graph.json`](../../examples/open-branched-frame-graph.json), derivato da [`open-branched-frame-study.json`](../../examples/open-branched-frame-study.json) | [`test_frame_graph.py`](../../tests/test_frame_graph.py), [`test_general_graph_member_anchors.py`](../../tests/test_general_graph_member_anchors.py) | `frame-graph` CLI, `frame_to_graph` MCP, `project_connectivity kind: graph` core/CLI/MCP/WASM; FreeCAD CLI/MCP | FreeCAD + STEP: 5 corpi con volumi e bbox uguali ai corpi del telaio; attacchi interni senza spezzare i tubi | Derivazione solo per tubi rettilinei uniformi; proxy dei foderi esclusi, `rear_triangle`, tubi a catalogo, piantone curvo e giunti rifiutati; parità nativo–WASM in Chromium eseguita (vedi sotto) |

### CAD e contatti fisici

La colonna «Copertura costruttiva» descrive **solo** corpi e solidi CAD
riaperti. Per beam hosted, mixte hosted e custom-joint il giunto dichiarato
collega nominalmente i membri, ma nessuna prova CAD dimostra contatto,
saldatura, interferenza, precarico o resistenza. Il contact check esplicito
esiste solo per il giunto coassiale del grafo standalone.

## Grafo standalone e composizione `nominal_graph`

Sono due contratti distinti:

- `nominal_graph` è il campo comune restituito da `project.connectivity`.
  Rust/WASM compone frame, tandem, bakfiets e power_unit. Per il beam salvato
  `project_connectivity` chiama `nominal_graph.beam_nominal_graph` nell'host:
  il beam non è una composizione nativa Rust/WASM. Il campo non è un documento
  modificabile e non accetta membri arbitrari.
- `kind: graph` è un **documento standalone**, con `graph_version: 1`,
  `datums`, `joints` e `members` propri. La validazione e il rapporto vivono
  nel core Rust; CLI, MCP e WASM lo selezionano con `kind: graph`. Il suo export
  FreeCAD è `explicit-general-graph-v1` e consuma il rapporto core.

Nessuna prova del grafo standalone viene promossa a `nominal_graph` nativo, e
nessuna fixture nativa viene presentata come grafo generale. La matrice
mantiene le due righe separate.

## Criteri espliciti e stato

| Criterio esplicito | Stato | Evidenza | Residuo reale |
| --- | --- | --- | --- |
| Grafo telaio generico senza assumere un solo triangolo | **Soddisfatto nel perimetro dichiarato** (lettura letterale; la casella GitHub non è modificata da questa pagina) | [`general-graph.md`](general-graph.md); [`frame-topology.md`](frame-topology.md); [`test_general_graph.py`](../../tests/test_general_graph.py); [`test_frame_graph.py`](../../tests/test_frame_graph.py) | Il documento `kind: graph` non richiede triangolo, piantone, sterzo né scatola movimento: membri circolari rettilinei, datum, giunti nominali e coassiali, attacchi a membro; core, WASM, CLI, MCP e FreeCAD/STEP. Il testo non richiede di convertire ogni telaio: `frame-graph` deriva il telaio aperto ramificato e rifiuta, con la causa, tubi a catalogo con parete variabile, piantone curvo, rastremazioni, `rear_triangle` e giunti. Vedi [valutazione](#valutazione-contro-il-testo-della-issue) |
| Cinematica cargo separata dal caso bici normale | **Soddisfatto nel perimetro nominale** | [`bakfiets-study.md`](bakfiets-study.md); [`test_bakfiets.py`](../../tests/test_bakfiets.py); [`test_bakfiets_cad.py`](../../tests/test_bakfiets_cad.py) | Cerniere, finecorsa, collisioni e corsa completa restano fuori, ma non sono criteri espliciti |
| Interfacce motore documentate | **Soddisfatto nel perimetro dichiarato** | [`power-unit-study.md`](power-unit-study.md); [`test_power_unit_mount_interface.py`](../../tests/test_power_unit_mount_interface.py) | Supporto reale, viti, filetti, motore e compatibilità commerciale non sono modellati; sono idee future, non criteri espliciti |
| Una fixture completa per ciascuna topologia supportata | **Soddisfatto nel perimetro dichiarato** (la casella GitHub non è modificata da questa pagina) | Matrice sopra; gate completo locale su `e7c5a1e` e report Chromium su `a262474` ([parità](#parità-nativowasm-nel-browser)) | Ogni riga della matrice ha fixture salvata, prova nominale effettiva e una prova costruttiva riaperta; il seatless ha la fixture collegata e il grafo derivato dal telaio aperto ramificato. Limiti dichiarati, non criteri: contatti fisici, saldature, resistenza, giunti sagomati. Vedi [valutazione](#valutazione-contro-il-testo-della-issue) |

### Parità nativo–WASM nel browser

- **Gate completo locale su `e7c5a1e`:** 687 casi nativo–WASM e 282 anteprime, inclusa la fixture seatless collegata. Il gate ha superato.
- **Report Chromium su `a262474`:** `build/wasm/parity-report.json` (generato da `scripts/wasm_parity.cjs`, non versionato), con il checkout `a2624748f8996b24504136f902c34ae795d0543e` non modificato, Chromium 151.0.7922.34 via Playwright 1.62.1, Node 22.23.4, macOS arm64. Registra 689 casi e 282 anteprime, SHA-256 dei casi `79e1e49a165fc7c67a01340eb32eda805904cc852804b6b7b148cf924e391ff9` e del modulo `bikecraft_wasm_bg.wasm` `ce2977a2afc9ca7b6885a8f1e3aca74869385a772a926f464664b5b676298356`. I due casi in più rispetto al gate sono quelli dei nuovi attacchi a membro: `project-connectivity-general-graph-member-anchors` e `project-connectivity-general-graph-member-anchor-cycle-rejected`. Il report contiene anche i casi seatless (`…seatless-connected-rear`, `…seatless-chain-host-rejected`, `…seatless-circular-host-rejected`).
- **Cosa prova:** che lo stesso core, compilato per WASM, dà in Chromium gli stessi risultati del nativo per quei casi, entro le tolleranze del confronto. **Non prova** prestazioni oltre le misure registrate né rendering o latenza percepita nello Studio.

### Valutazione contro il testo della issue

Testo originale di [#20](https://github.com/SebastianMalara/BikeCraft/issues/20): criteri «Grafo telaio generico senza assumere un solo triangolo» e «Una fixture completa per ciascuna topologia supportata»; obiettivi «Tubi aggiuntivi/rimossi, mixte, step-through, beam», «Bakfiets con due assi sterzo e carico», «Tandem, trasmissioni miste e gearbox», «Motori centrali, supporti e batterie».

- **Criterio 1.** La frase chiede un grafo generico che non assuma un solo triangolo. Il documento `kind: graph` lo fornisce senza ruoli fissi. La frase non chiede che ogni telaio salvato diventi un grafo né che il grafo sostituisca il documento telaio: dedurlo dal supporto di un grafo generico sarebbe una lettura più forte del testo. Due commenti della issue lo lasciavano aperto («Restano aperti il grafo generale di membri e giunzioni e la completezza costruttiva delle fixture»; i grafi «non esauriscono i criteri del grafo generale e delle fixture complete»): sono anteriori al documento grafo in core/WASM, ai giunti dichiarati e agli attacchi a membro, che ora esistono. Sotto la lettura più forte («il documento telaio stesso è il grafo generico») resterebbe non soddisfatto, e la fixture concreta che manca sarebbe un telaio ordinario a diamante con tubi a catalogo a parete variabile espresso come documento grafo: oggi il membro del grafo ha parete uniforme e la derivazione lo rifiuta.
- **Criterio 4.** Ogni obiettivo ha una riga con fixture salvata, prova nominale e prova costruttiva riaperta: tubi aggiuntivi/rimossi, step-through, mixte, beam (matrice «Telaio e varianti» e «Beam»); bakfiets con due assi e carico, tirante e cassone; tandem (rigido, step-through, scatola posteriore, con sincronizzazione e trasmissione finale nello [studio tandem](tandem-study.md)); gruppo motore, gearbox e batteria ([studio](power-unit-study.md)). Non ho trovato un obiettivo senza fixture. Le righe «Parziale» del [registro delle capacità](bikecad-capability-ledger-v1.md) per cargo (P82, «telaio cargo configurabile generale») e tandem (P83, «assieme tandem integrato generale») sono confronti con BikeCAD, non criteri della issue; se il titolare li importasse come requisito, le fixture mancanti sarebbero un cargo con telaio configurabile generale e un assieme tandem integrato.
- **Resta fuori da entrambi,** e non è dedotto dal testo: contatti fisici, saldature, sagomatura dei giunti, resistenza, fabbricabilità e la derivazione di topologie diverse dal telaio aperto ramificato.

## Formato comune `nominal_graph`

La composizione comune mantiene i sottografi esistenti e aggiunge il campo
`nominal_graph` senza rinominare i membri del telaio. Le regole principali restano:

- tandem e cargo fondono solo i corpi dichiarati in
  `front_frame_shared_cad_bodies`/`base_frame_shared_cad_bodies`;
- gli `anchor_group` condivisi producono collegamenti nominali
  `shared_nominal_anchor:<anchor>`, non giunti fisici;
- i datum astratti (`rear_axle`, `stoker_bb` in `frame_connectivity.anchors_mm`, ecc.) restano ancoraggi e non
  creano archi;
- il beam conserva percorso, nodi nominali e piastre virtuali;
- nel power_unit `housing`/`battery` restano membri di sola posa e lo stato è
  `nominal_placement_only`.

Le prove nominali sono concentrate in
[`test_frame_connectivity.py`](../../tests/test_frame_connectivity.py),
[`test_power_unit.py`](../../tests/test_power_unit.py) e
[`test_beam_plate_path.py`](../../tests/test_beam_plate_path.py). Le prove
costruttive sono quelle elencate nella matrice, con `BIKECRAFT_FREECAD_INTEGRATION=1`
per FreeCAD e `BIKECRAFT_INTEGRATION=1` per SolidCraft.

## Prossimo cambiamento unico proposto

Nessuno per il telaio seatless, che è coperto nel perimetro dichiarato dalla
fixture collegata. I contatti fisici (giunti sagomati, saldature, sgolature
dei foderi) restano un gap separato e non sono criteri espliciti di #20.

## Fuori perimetro (idee future, non criteri #20)

Resistenza, fatica, saldature, fabbricazione, filettature, cuscinetti,
interferenze, corsa completa, compatibilità commerciale e assiemi di produzione
non sono criteri espliciti della issue. Non vengono usati per dichiarare una
topologia completa o incompleta: la matrice distingue la copertura costruttiva
geometrica dai limiti di prodotto.
