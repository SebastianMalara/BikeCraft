# Datum e posizionamento dei componenti

Il primo incremento aggiunge due strumenti MCP, `frame_interfaces` e `component_place`, e il comando CLI `bikecraft interfaces spec.json`. Ogni build salva `interfaces.json` accanto a spec, STEP e file nativo.

## Convenzioni

Coordinate destrorse, millimetri: X avanti, Y alla sinistra del ciclista, Z verso l’alto. Origine telaio al centro BB. Angoli in gradi. Un datum specifica origine, X locale e Z locale; Y è `Z × X`. Gli assi devono essere unitari e perpendicolari: niente scale, shear o riflessioni.

La matrice restituita usa vettori colonna: `p_parent = R × p_local + t`. L’inversa annulla il posizionamento; `A.compose(B)` applica prima B e poi A.

## Riferimenti del telaio

| Nome | Origine | Z locale | Limite |
|---|---|---|---|
| `bb_axis` | Centro BB | Verso sinistra | Non rappresenta filetti o spallamenti |
| `head_top` | Estremo superiore tubo sterzo | Asse sterzo verso l’alto | Non è la sede del cuscinetto |
| `head_bottom` | Estremo inferiore tubo sterzo | Asse sterzo verso l’alto | Non è la sede corona forcella |
| `rear_axle` | Centro asse posteriore | Verso sinistra | Non individua attacchi foderi o facce dropout |
| `front_axle` | Centro asse anteriore ricavato dalla forcella parametrica | Verso sinistra | Riferimento di posa, senza battute di montaggio o verifica del mozzo |
| `seatpost_axis` | Sommità piantone | Tangente superiore | Deriva dalla piega provvisoria |

Per il piantone curvo la vecchia `FrameSpec.seat_angle` governa la corda dal BB alla sommità. Non la rinominiamo silenziosamente: il risultato espone sia quell’angolo sia quello effettivo della tangente superiore. La futura migrazione dello schema è in BC-004/BC-012.

## Accoppiare due riferimenti

`component_place` prende un datum nel sistema locale del componente e un datum nel sistema di destinazione. `facing=same` allinea le Z; `opposed` le oppone mantenendo X coincidente a rotazione nulla. `roll_deg` ruota attorno alla Z del target. `offset_mm` trasla lungo la Z del target, anche nel caso `opposed`.

Un’origine locale non nulla viene trasformata correttamente: la traslazione include la rotazione di quell’origine. Il risultato contiene matrice 4×4, rotazione, traslazione e residuo di allineamento.

```json
{
  "request": {
    "source": {
      "name": "asset_reference",
      "origin_mm": [10, 0, 0],
      "basis": "proxy"
    },
    "target": {
      "name": "test_target",
      "origin_mm": [100, 20, 300],
      "basis": "proxy"
    },
    "facing": "same",
    "roll_deg": 90,
    "offset_mm": 5
  }
}
```

L’esempio produce una trasformazione geometrica; non inserisce un componente nel documento aperto. L’applicazione a occurrence CAD è nel backend/assiemi delle prossime issue.

## Provenienza e verifica

`basis` può essere `derived`, `proxy` o `measured`. Un dato dichiarato misurato richiede almeno un riferimento di misura; il server non certifica automaticamente quel riferimento. I datum del telaio sono derivati dalla spec, con le sue assunzioni.

Il risultato riporta sempre `compatibility=not_evaluated`. Far coincidere gli assi non dimostra che diametri, standard, tolleranze o superfici di contatto siano compatibili.
