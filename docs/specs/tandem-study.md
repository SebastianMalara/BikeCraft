# Studio tandem

In Studio apri **Forcella e cockpit**, **Tandem** e **Studia due postazioni**. La distanza orizzontale e il dislivello fra i movimenti definiscono la seconda postazione. I dettagli consentono di regolare piantone posteriore, selle, manubrio posteriore e dentature. Il disegno distingue la catena di sincronizzazione dalla trasmissione finale. **Scarica parametri JSON** esporta la configurazione per la CLI.

## Riferimenti

- L’origine è il movimento anteriore. Il movimento posteriore è a X negativo. Si conserva l’avantreno del progetto di riferimento e si trasla l’asse posteriore con il nuovo movimento. Il motore ricalcola l’assetto sulla tangente comune alle gomme, l’interasse e le due altezze da terra.
- L’altezza delle selle si misura dal termine del rispettivo piantone lungo l’asse locale. Il manubrio posteriore è un riferimento X/Z dal termine del piantone anteriore. Su un assieme dotato di cockpit viene riportato anche il centro manubrio anteriore risolto.
- La sincronizzazione corre sul lato sinistro e la trasmissione finale sul lato destro. In ciascun circuito il modello calcola raggi primitivi e lunghezza teorica fra due ruote dentate complanari. Con linee sfalsate o cerchi sovrapposti il risultato identifica il vincolo e omette il percorso del circuito interessato. La cadenza posteriore su quella anteriore è il rapporto fra denti di sincronizzazione anteriori e posteriori.

## CLI e MCP

```sh
bikecraft tandem progetto.json --configuration studio-tandem.json
```

Senza configurazione si usano i parametri di studio. Su MCP, `project_tandem` accetta `document` e `configuration` facoltativa. `core_execute` espone la stessa operazione come `project.tandem`. Studio, CLI e MCP usano il core Rust. Il calcolo legge il progetto come riferimento e mantiene separati i parametri del tandem.

P83 resta parziale. Il modello ha due postazioni, geometria schematica e catene a lunghezza teorica continua. Restano il documento CAD tandem completo, più di due postazioni, fasi e interferenze delle pedivelle, collegamenti e tensionamento reali e confronto diretto con Pro. [Guida tandem BikeCAD](https://www.bikecad.ca/tandems)
