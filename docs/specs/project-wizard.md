# Bozza del nuovo progetto

Il wizard è un percorso facoltativo accanto all’avvio diretto. La bozza
`wizard_version: 1` conserva il passo corrente e le sole risposte
esplicite. Le quattro tappe sono preset, ruote, geometria e riepilogo.
Le risposte assenti usano i valori del preset, da verificare sul progetto.
I formati ruota 700C, 650B e 26 pollici impostano il diametro ETRTO di
calettamento del cerchio a 622, 584 o 559 mm. Reach e stack sono in mm.

The portable draft format defines four legacy actions. For project creation
over Rust MCP, see the [migration guide](../MCP.md#moving-from-the-python-server).

- `start` crea una bozza alla prima tappa.
- `resume` ricalcola lo stato della bozza salvata e restituisce le tappe
  precedente e successiva, se disponibili.
- `update` applica le nuove risposte e può muovere il passo con
  `move: "next"` o `"back"`. Una risposta `null` ripristina il default.
- `confirm` dal riepilogo restituisce un documento BikeCraft. L’applicazione
  al progetto aperto avviene nel client.

Le risposte passano per `project.new` e per la transazione geometrica
ordinaria. Un dato invalido lascia utilizzabile l’ultima bozza valida. Il
file JSON della bozza si può salvare e riaprire in Studio.

## Studio

Da **Nuovo progetto**, **Procedura guidata** apre quattro passaggi: preset e
nome, formato ruote, reach e stack facoltativi, riepilogo. **Salta** avanza
con i valori già proposti; **Indietro** conserva le risposte già registrate.
**Avanti** o **Salva bozza** registra i valori del passaggio corrente; tornare
indietro senza farlo lascia invariati i valori registrati. Il dettaglio
**Bozza della procedura** salva o riapre il JSON della bozza.
Un file non valido lascia disponibile la bozza corrente.

La procedura non cambia il progetto finché non si conferma il riepilogo.
Se il progetto corrente ha modifiche non salvate, la conferma chiede
esplicitamente se scartarle; annullare conserva progetto e cronologia.
La creazione diretta resta disponibile nel dialogo iniziale.

## Wizard bici (versione 2)

Nel formato precedente, `action: "start"` e `version: 2` creano una bozza
`wizard_version: 2`; le altre azioni seguono la versione della bozza. Lo
schema di azioni, passi e conferma è lo stesso della versione 1: nessun
documento viene restituito prima di `confirm` dal riepilogo.

| Uso (`use`) | Geometria di partenza | Topologia proposta | Dopo la conferma |
| --- | --- | --- | --- |
| `road` | Strada | Diamante | Progetto |
| `gravel` (default) | Gravel | Diamante | Progetto |
| `mtb` | MTB rigida | Diamante | Progetto |
| `city` | Gravel | Step-through | Progetto |
| `minivelo` | `minivelo_406` o `minivelo_451`, geometria dedicata | Diamante | Progetto |
| `tandem` | Riferimento Gravel | Diamante | Progetto tandem completo e controlli della famiglia |
| `long_john` | Riferimento Gravel | Step-through | Progetto long john completo e controlli della famiglia |
| `longtail` | Fixture longtail 559/406 | Diamante | Progetto con configurazione longtail e membri posteriori dichiarati |

- **Topologia** (`topology`): `diamond`, `step-through`, `mixte`, `branched`.
  Per le famiglie speciali, varianti e modifiche provengono dal catalogo comune
  `data/special_frames.json`, usato anche da Topologia. I riferimenti tandem
  usano gli attacchi dedicati della famiglia.
- **Misure del corpo**: `body_height_mm`, `body_inseam_mm`, `body_torso_mm`,
  `body_arm_mm`, `body_foot_mm`, tutte facoltative, con `body_provenance`
  obbligatoria se ce n'è almeno una, più i metadati facoltativi di
  precompilazione `body_reference_group` (`male` / `female`),
  `body_prefill_method` (`ansur2-height-quantile-p50-v1`) e
  `body_estimated_fields`. Diventano `rider.body_measurements` con protocollo
  `bikecraft-body-v1`; senza lunghezze avatar esplicite, guidano le stime
  ANSUR II dell'avatar (`avatar_basis: "profile_estimated"`) senza modificare
  la geometria del telaio ([Profilo del ciclista](rider-study.md#profilo-del-ciclista)).
- **Avatar (avanzato)**: `thigh_mm`, `shank_mm`, `torso_mm`, `upper_arm_mm`,
  `forearm_mm`, tutte o nessuna: lunghezze fra centri articolari dello studio di
  postura, applicate con il rilievo diretto del [Fit assistito](fit-advisor.md)
  e protette da sostituzioni silenziose (`avatar_basis: "entered"`). Senza
  misure corporee né avatar esplicito l'avatar resta l'esempio del manichino,
  marcato `avatar_basis: "example"`.
- **Postura** (`posture`): `aero`, `sport`, `endurance`, `upright` o assente.
  È salvata come `rider.posture_preference`; non imposta angoli né modifica la
  bici. Nessuna postura è proposta o assegnata in automatico.
- Il ciclista viene salvato, e il progetto diventa un assieme con ruote
  generiche, solo se c'è almeno una misura del corpo, l'avatar o una postura.
  Sella, cockpit e trasmissione non vengono aggiunti. Altrimenti il progetto
  resta un telaio.
- Il nuovo progetto non eredita il profilo del progetto aperto. In Studio
  **Usa profilo ciclista corrente** lo copia nei campi solo su richiesta.
- **Minivelo** (`wheel_format`): `406` (default) o `451` mm di BSD su entrambe
  le ruote, accettati solo con `use: "minivelo"`. I preset `minivelo_406` e
  `minivelo_451` sono disponibili anche da `project.new`, nell'elenco preset e
  nel wizard v1. Sono telai rigidi, senza meccanismo pieghevole. La geometria
  non deriva dalla sola sostituzione delle ruote sul telaio neutro: ogni ruota
  ha BB rise, forcella e tubo sterzo dedicati. Le quote comuni sono reach 390,
  stack 560, angolo sterzo 72°, carro 430, piantone 480 e gomme da 35 mm.
  La definizione unica è `src/bikecraft/data/minivelo_presets.json`, inclusa
  anche nel core Rust nativo/WASM.

  | BSD | BB drop (negativo = rise) | Forcella | Offset | Tubo sterzo | Altezza BB risolta |
  | --- | --- | --- | --- | --- | --- |
  | 406 | −35 mm | 300 mm | 35 mm | 327 mm | 272,98 mm |
  | 451 | −15 mm | 325 mm | 35 mm | 280,9 mm | 275,52 mm |

  Prima di elencare o restituire un default, il core monta temporaneamente
  la trasmissione generica (pedivelle 170 mm, bracci 25 × 15 mm, pedali
  90 × 90 × 18 mm) e richiede almeno **50 mm** di luce minima da terra.
  `project.crank_sweep` calcola analiticamente il minimo sull'intero giro
  delle pedivelle e sulla rotazione indipendente del pedale attorno al perno;
  include tutti gli spigoli dei bracci e del corpo pedale. Non è una griglia
  campionata. Il pedale completamente ruotabile dà rispettivamente **57,09**
  e **59,63 mm**; con pedale tenuto piano, **93,98** e **96,52 mm**.
  Il margine di 50 mm è una politica per questi valori iniziali, non una norma
  né una certificazione. Il controllo è a bici verticale su terreno piano,
  senza scarpa, carico o deformazione della gomma.

  La trasmissione usata per il controllo non viene aggiunta al progetto
  confermato. `summary.minivelo` conserva il rapporto e il riepilogo Studio
  mostra altezza BB e luce minima, con testo nelle sei lingue. Tutte le quattro
  topologie anteriori sono controllate. Modifiche alle quote nel wizard v1
  ripetono il controllo e un errore conserva la bozza/progetto precedenti;
  componenti reali e inclinazione vanno verificati dopo le modifiche.
  Prove: [minivelo defaults](../verification/minivelo-defaults-2026-11-16.md).
- **Tandem** apre i controlli della famiglia dopo la conferma. Configurazione e variante sono salvate nel progetto.
- **Long-john a pianale basso** e **cargo con pianale sopra la ruota** hanno ciascuna due preset e quattro quote di avvio. Il passo si aggiorna nella maschera. La conferma apre il telaio modificabile in laterale. I dati della bozza sono in `answers.front_cargo`. [Modello e riferimenti](front-cargo.md)
- Tandem e cargo anteriori saltano i passi ciclista e postura.
- **Pieghevole**, **Beam** e **Power unit** sono in `unavailable_uses`:
  il primo non ha un modello; gli altri due sono studi con salvataggio e CAD
  dedicati, senza un preset bici completo applicabile.

Contratto e limiti dei progetti speciali: [Telai speciali](special-frames.md).

In Studio, **Wizard** nella barra del progetto, accanto a **Nuovo**, apre il
dialogo; il dock non ha una voce per il wizard. **Avanti**
registra il passaggio, **Indietro** conserva le risposte registrate,
**Annulla** ed Esc chiudono senza modificare documento, cronologia o stato di
salvataggio. Con modifiche non salvate la conferma chiede di scartarle. La
bozza JSON della versione 2 è trasferibile via MCP; il dialogo di Studio non
offre ancora il salvataggio o la riapertura della bozza.


### Longtail nel progetto

`use: "longtail"` crea un vero documento telaio, non apre lo studio separato.
Il dizionario facoltativo `answers.longtail` contiene le sole quote inserite;
i valori assenti usano la fixture documentata 559/406. Il core condiviso
`project.longtail.apply` genera il documento usato dall'host Python e dall'host
online: configurazione in `geometry.longtail`, quattro foderi e due piastre
posteriori dichiarati, quattro nodi del piano, due longheroni, due traverse e
due sostegni sui foderi bassi. Le quattro topologie anteriori restano disponibili;
con mixte/ramificato il totale è otto tubi aggiuntivi. I longheroni mixte
terminano sui foderi dichiarati, non sul solo datum astratto dell'asse.

Nel passo **Uso**, ruote e piano sono primari; geometria e inviluppo di carico
sono dettagli inizialmente chiusi. Sono disponibili gli stessi campi e limiti
dello studio longtail, con spessore del piano minimo 6 mm per i membri tubolari.
Le ruote accettano BSD 406, 451, 507, 559, 584 e 622. Le quote di geometria sono
reach, stack, angolo sterzo, carro, BB drop, lunghezza e offset forcella;
le quote del piano sono posizione, lunghezza, larghezza, spessore, altezza e
luce minima. Altezza e larghezza del carico sono facoltative.

Un piano davanti al BB o senza luce richiesta dalla gomma è rifiutato prima
della conferma. Il progetto aperto rimane invariato; il campo interessato torna
raggiungibile. Indietro conserva i valori. Un nuovo wizard riparte dalla fixture.
Il riepilogo espone il numero dei membri e la luce ruota-piano; la conferma
mostra i membri nella vista del progetto. JSON e relativa riapertura conservano
configurazione e attacchi. Il core respinge dichiarazioni salvate private dei
membri generati. Restano geometrie nominali: non qualificano saldature o resistenza.

### Road starter assembly

In Studio the first step offers a choice between a frame and basic equipment when
Road is selected. The equipped choice mounts the standard nominal fork and cockpit,
saddle and seatpost, wheels and drivetrain using the same operations as the
component panels. The review identifies the project content and whether it includes
a rider profile. Braking and clearances need checking against the intended parts.
No branded part is assigned.

The optional v2 draft answer is `road_setup: "equipped"` or `"frame"` and applies
to `use: "road"`. Studio selects equipped initially. Existing drafts and MCP
callers that omit `road_setup` retain the frame default. The project is created
only on confirmation.

### Gravel and touring variants

From an ordinary open project, use **Create a Gravel or touring variant** in
the first Wizard step or in **Project and library**. Gravel initially proposes
the tyre width and heights from the existing Gravel geometry preset. Deselect
the option to keep the current tyres. The option requires matching rim bead
seat diameters. Touring initially keeps the current tyres and offers separate
choices for each missing mudguard and the rear rack using existing generic
editor defaults. Existing mudguards and rack retain their settings.

The review compares tyre dimensions, BB height, rear wheel gap in side view
and nominal clearance estimates where the model provides them. It lists any
tyre or whole-wheel preset links replaced by the generic tyre dimensions.
Rim, hub and axle dimensions, declared frame geometry and the rest of the
equipment are preserved. Ground readings and the drawn shape of implicit
stays can depend on tyre dimensions. The review covers nominal envelopes and
the real fork, brakes and mounts need their own checks.

**Archive original and apply** first stores the source revision in the
edition's private Project archive. A failure to archive leaves the current
project open and allows a retry. The applied variant is one undoable edit.
Use **Undo** to restore the prior document in Studio, or reopen or compare the
archived revision later. The variant can be saved as its own JSON file.

MCP `project_use_variant` and CLI `bikecraft core-run` with
`project.use_variant` return the candidate, before-and-after values and
replaced preset slots. Pass `document` and `options` for the core operation.
The options are `target` (`gravel` or `touring`) and optional booleans
`gravel_tires`, `front_fender`, `rear_fender`, `rear_rack`. Save the candidate
to a separate file to keep both versions outside Studio.

### Optional assisted measurements in the bike wizard

The existing wizard accepts `body_thigh_mm` and `body_shank_mm` together,
and `body_shoulder_width_mm` independently. Either group selects
[`bikecraft-body-v2`](rider-study.md#optional-assisted-measurements).
Use `body_leg_provenance` or `body_shoulder_provenance` to override
`body_provenance` for a supplied group. Neither group is prefilled.
The unprefixed avatar fields retain their existing all-or-none rule.
