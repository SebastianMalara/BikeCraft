# Bozza del nuovo progetto

Il wizard è un percorso facoltativo accanto all’avvio diretto. La bozza
`wizard_version: 1` conserva il passo corrente e le sole risposte
esplicite. Le quattro tappe sono preset, ruote, geometria e riepilogo.
Le risposte assenti usano i valori del preset, da verificare sul progetto.
I formati ruota 700C, 650B e 26 pollici impostano il diametro ETRTO di
calettamento del cerchio a 622, 584 o 559 mm. Reach e stack sono in mm.

MCP espone `project_wizard` con quattro azioni:

- `start` crea una bozza alla prima tappa.
- `resume` ricalcola lo stato della bozza salvata e restituisce le tappe
  precedente e successiva, se disponibili.
- `update` applica le nuove risposte e può muovere il passo con
  `move: "next"` o `"back"`. Una risposta `null` ripristina il default.
- `confirm` dal riepilogo restituisce un documento BikeCraft. L’applicazione
  al progetto aperto avviene nel client.

Le risposte passano per `project.new` e per la transazione geometrica
ordinaria. Un dato invalido lascia utilizzabile l’ultima bozza valida. Il
file JSON della bozza si può trasferire fra client e server MCP.

## Studio

Da **Nuovo progetto**, **Procedura guidata** apre quattro passaggi: preset e
nome, formato ruote, reach e stack facoltativi, riepilogo. **Salta** avanza
con i valori già proposti; **Indietro** conserva le risposte già registrate.
**Avanti** o **Salva bozza** registra i valori del passaggio corrente; tornare
indietro senza farlo lascia invariati i valori registrati. Il dettaglio
**Bozza della procedura** salva o riapre lo stesso JSON accettato da MCP.
Un file non valido lascia disponibile la bozza corrente.

La procedura non cambia il progetto finché non si conferma il riepilogo.
Se il progetto corrente ha modifiche non salvate, la conferma chiede
esplicitamente se scartarle; annullare conserva progetto e cronologia.
La creazione diretta resta disponibile nel dialogo iniziale.

## Wizard bici (versione 2)

`project_wizard` con `action: "start"` e `version: 2` crea una bozza
`wizard_version: 2`; le altre azioni seguono la versione della bozza. Lo
schema di azioni, passi e conferma è lo stesso della versione 1: nessun
documento viene restituito prima di `confirm` dal riepilogo.

| Uso (`use`) | Geometria di partenza | Topologia proposta | Dopo la conferma |
| --- | --- | --- | --- |
| `road` | Strada | Diamante | Progetto |
| `gravel` (default) | Gravel | Diamante | Progetto |
| `mtb` | MTB rigida | Diamante | Progetto |
| `city` | Gravel | Step-through | Progetto |
| `minivelo` | Personalizzato con ruote 406 o 451 mm | Diamante | Progetto |
| `tandem` | Gravel | Diamante | Studio Tandem separato |
| `long_john` | Gravel | Diamante | Studio Cargo a passo lungo separato |

- **Topologia** (`topology`): `diamond`, `step-through`, `mixte`, `branched`.
  Le modifiche sono le stesse dei preset di Topologia di Studio
  (`topology-presets.js`, invariato); un test ne verifica la parità.
- **Misure del corpo**: `body_height_mm`, `body_inseam_mm`, `body_torso_mm`,
  `body_arm_mm`, `body_foot_mm`, tutte facoltative, con `body_provenance`
  obbligatoria se ce n'è almeno una. Diventano `rider.body_measurements` con
  protocollo `bikecraft-body-v1`, senza conversioni
  ([Profilo del ciclista](rider-study.md#profilo-del-ciclista)).
- **Avatar (avanzato)**: `thigh_mm`, `shank_mm`, `torso_mm`, `upper_arm_mm`,
  `forearm_mm`, tutte o nessuna: lunghezze fra centri articolari dello studio di
  postura, applicate con il rilievo diretto del [Fit assistito](fit-advisor.md).
  Non sono misure del fit. Senza di esse l'avatar resta l'esempio del manichino,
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
  le ruote, accettati solo con `use: "minivelo"`. È un telaio rigido: nessun
  meccanismo pieghevole è modellato. Le ruote ridotte abbassano il movimento
  centrale rispetto alla geometria di partenza; quote e forcella vanno
  verificate nel progetto.
- **Tandem e long john**: la conferma restituisce il telaio base e
  `summary.special_study` (`tandem` o `bakfiets`). Studio apre lo studio
  corrispondente, che si salva come documento separato dal progetto. Misure
  e postura non sono accettate: lo studio salva e genera il 3D solo da un
  progetto telaio e regola da sé le postazioni.
- **Longtail e pieghevole** compaiono in `unavailable_uses` e in Studio come
  scelte disattivate con il motivo: BikeCraft non ha un modello di questi
  telai. Il contratto li rifiuta.

In Studio, **Wizard** nella barra del progetto, accanto a **Nuovo**, apre il
dialogo; il dock non ha una voce per il wizard. **Avanti**
registra il passaggio, **Indietro** conserva le risposte registrate,
**Annulla** ed Esc chiudono senza modificare documento, cronologia o stato di
salvataggio. Con modifiche non salvate la conferma chiede di scartarle. La
bozza JSON della versione 2 è trasferibile via MCP; il dialogo di Studio non
offre ancora il salvataggio o la riapertura della bozza.
