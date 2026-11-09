# Connettività nominale delle topologie speciali

Questa pagina confronta i criteri di
[#20](https://github.com/SebastianMalara/BikeCraft/issues/20) con i grafi
nominali già integrati per tandem, cargo, gruppo motore e beam. Elenca le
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
| Gruppo motore e batteria | [`examples/power-unit-study-document.json`](../../examples/power-unit-study-document.json) | Riferimenti di posa del gruppo e della batteria | — | CLI, MCP, `project.power_unit`, CAD del gruppo |
| Beam con percorso e piastre | [`examples/beam-plate-path-study.json`](../../examples/beam-plate-path-study.json) | `head_to_bb_path` e collegamenti verificati alle piastre | — | CLI, MCP, `beam-document-solve`, CAD beam |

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
quelle dei quattro studi salvati con un tipo proprio, del gruppo motore e del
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

## Criteri #20

| Criterio | Stato | Evidenza | Residuo |
| --- | --- | --- | --- |
| Grafo telaio generico senza assumere un solo triangolo | Aperto | [Topologia del telaio](frame-topology.md#connettività-nominale) e `crates/bikecraft-core/src/connectivity.rs`: membri fissi per movimento, sterzo e piantone, ospiti enumerati, tubi aggiuntivi dritti e tondi | Non è un grafo arbitrario di membri e giunzioni. Tandem, cargo e beam usano grafi dedicati; un telaio senza piantone materiale resta fuori dal documento ordinario |
| Cinematica cargo separata dal caso bici normale | Soddisfatto nello studio nominale | [Studio cargo](bakfiets-study.md): operazione separata, due assi, tirante e posa risolta; prove CLI, MCP e WASM | Cerniere, finecorsa e interferenze lungo la corsa restano fuori |
| Interfacce motore documentate | Soddisfatto nello studio nominale | [Gruppo motore](power-unit-study.md): asse pedivelle, uscita, batteria e confronto dei punti dichiarati | Staffe, forature e montaggio di prodotto restano fuori |
| Una fixture completa per ciascuna topologia supportata | Aperto | Le fixture nominali coprono tutte le topologie supportate: gli studi salvati e le varianti del documento telaio elencati sopra | «Completa» include assiemi e interfacce costruttive non ancora integrati. Non viene ridefinita come «nominale» per chiudere il criterio |

In sintesi: **non manca una fixture nominale per una topologia già supportata**
e aggiungerne un'altra non chiuderebbe il quarto criterio. Restano aperti il
grafo generale e la completezza costruttiva delle fixture; per questo #20 resta
aperta. I criteri 2 e 3 sono verificati nel perimetro dichiarato.
