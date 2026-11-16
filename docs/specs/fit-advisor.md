# Fit assistito

In **Ciclista → Fit assistito**, scegli una quota, inserisci le misure e usa **Confronta quota**. Il risultato mostra valore attuale, obiettivo e scarto obiettivo meno attuale. **Applica quota** modifica il progetto solo dopo una prova con il risolutore. L’applicazione è una singola modifica annullabile. Il file della bici conserva la quota risultante e la sua modalità pilotante. Le misure e lo schema sono di sessione e si azzerano alla chiusura del dialogo. **Scarica schema** esporta le formule senza le misure.

Lo schema iniziale **Rilievo bici di riferimento** trasferisce misure in millimetri da una bici o da un banco di posizione. **Schema e formule personalizzate** apre e scarica gli schemi JSON.

| Quota | Riferimento | Applicazione |
| --- | --- | --- |
| Altezza sella | Distanza diretta BB–riferimento sella a reggisella esteso. | Pilota l’estensione. |
| Riferimento sella X/Z | Riferimento sella a reggisella esteso, con origine al BB. | Può variare l’angolo del piantone e l’estensione. |
| Centro manubrio X/Z | Centro del morsetto manubrio, con origine al BB. | Pilota la geometria anteriore. |
| Presa mani X/Z | Proiezione laterale del punto di presa configurato nel cockpit, con origine al BB. | Usa il modo pilotante distanza e angolo BB–mani. |
| Lunghezza pedivella | Distanza fra asse del BB e asse del pedale. | Aggiorna la trasmissione e conserva le quote pilotanti dipendenti secondo i vincoli del progetto. |

X è positiva verso l’anteriore e Z verso l’alto nel riferimento del telaio. Il progetto deve avere già montato il componente corrispondente. La prova rifiuta le modifiche che violano i vincoli esistenti o non raggiungono l’obiettivo. Per riprodurre più misure, applicare una quota alla volta e ricontrollare gli scarti dopo ogni modifica.

## Misure del manichino

In **Ciclista → Avatar: rilievo articolare** (l'unico editor delle lunghezze dell'avatar, assente da Sella e dal Fit assistito) trovi cinque distanze fra centri articolari del manichino dello studio di postura. Non sono misure del bike fitting e non sono il [profilo del ciclista](rider-study.md#profilo-del-ciclista); applicarle marca l'avatar come `avatar_basis: "entered"` e conserva profilo e preferenza di postura salvati. Inseriscile in millimetri e confronta i valori. **Origine delle quote del manichino** mostra formula, valore di ogni input e se è stato inserito, stimato o manca. Le quote calcolabili compaiono anche quando altre sono incomplete. **Salva misure del manichino** si abilita quando tutto il gruppo è valido e lo salva in una singola modifica annullabile.

Nel progetto vengono aggiornate le sole misure comprese nello schema. Restano disponibili inclinazione del busto, profilo del piede e ogni altro valore già salvato. Al primo utilizzo, i campi fuori dallo schema partono dai valori di esempio del manichino. Puoi salvare le misure anche prima di montare i componenti e ritrovarle in [Studia la postura](rider-study.md) quando ci sono gli appoggi. Se il file contiene solo il telaio, il salvataggio crea un assieme con le ruote generiche ricavate dal progetto.

## Schemi personalizzati

Il valore di ogni formula è `offset_mm + somma(coefficienti × misure)`. Un offset con `terms: {}` esprime una quota fissa. Le formule possono usare misure del corpo, di una bici o di un banco, definite dall’autore dello schema. Una misura può essere stimata da una sola altra misura inserita esplicitamente. Una misura fornita ha precedenza sulla propria stima. Le stime sono visibili nel risultato e non si propagano in catena. Gli obiettivi senza tutti gli input rimangono in sospeso.

Questo schema sintetico illustra il formato. I coefficienti servono come test del calcolo.

```json
{
  "version": 1,
  "name": "Prova sintetica",
  "inputs": [
    {"id": "primary", "label": "Misura primaria"},
    {"id": "secondary", "label": "Misura secondaria",
     "estimate": {"from": "primary", "factor": 0.5}}
  ],
  "targets": {
    "saddle_height": {"distance": {"offset_mm": 50, "terms": {"secondary": 1.75}}}
  }
}
```

Gli ID sono univoci, fino a 40 caratteri fra lettere minuscole ASCII, cifre e underscore. Lo schema accetta fino a 24 misure. Le chiavi in `targets` sono `saddle_height` (campo `distance`), `saddle_xy`, `handlebar_xy`, `hands_xy` (campi `x` e `z`), `crank_length` (campo `length`) e `rider_anatomy`. I coefficienti sono limitati a ±100, le misure e gli offset a ±10.000 mm. I limiti del progetto continuano a valere.

Per `rider_anatomy` scegli uno o più campi in millimetri fra `thigh_mm`, `shank_mm`, `torso_mm`, `upper_arm_mm`, `forearm_mm`, `hip_x_mm`, `hip_z_mm`, `ankle_from_heel_mm`, `ankle_above_sole_mm`, `nominal_foot_mm` e `nominal_heel_to_pedal_mm`. Ogni campo ha la stessa struttura di formula dell’esempio. Con il rilievo diretto gli ID di ingresso sono `thigh`, `shank`, `torso`, `upper_arm` e `forearm`.

## CLI e MCP

```sh
bikecraft fit progetto.json --scheme schema.json --measurements misure.json
bikecraft fit progetto.json --scheme schema.json --measurements misure.json --apply saddle_height > progetto-fit.json
bikecraft fit progetto.json --scheme-preset rider-direct --measurements misure.json --apply rider_anatomy > progetto-rider.json
```

`misure.json` associa gli ID a valori numerici in millimetri. Omettere `--scheme` per usare il rilievo della bici di riferimento. `project_fit` restituisce il rapporto e accetta `scheme="rider-direct"` o un oggetto con formule personalizzate. `project_fit_apply` restituisce il documento aggiornato per una singola `target`. I tre canali usano lo stesso motore.

P65 rimane parziale. Restano preset antropometrici e diagrammi di misura, altre quote e il confronto diretto con BikeCAD Pro. [Riferimento anatomico di BikeCAD](https://www.bikecad.ca/rider_anatomy) [Guida Fit Advisor](https://www.bikecad.ca/fit_advisor) · [Formule personalizzate in BikeCAD](https://www.bikecad.ca/customizing_fit_formulas)
