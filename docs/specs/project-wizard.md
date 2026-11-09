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
