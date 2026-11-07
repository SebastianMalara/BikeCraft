# Studio cargo a passo lungo

In Studio apri **Forcella e cockpit**, **Cargo a passo lungo** e **Studia lo sterzo remoto**. Il progetto aperto fornisce carro, movimento e asse del manubrio. Lo studio colloca un secondo sterzo più avanti e calcola la propria forcella e ruota. Cambia l’angolo del manubrio e premi **Calcola posa**. La pianta mostra le due leve e il tirante. La laterale mostra telaio schematico, cassone e ruote. **Scarica parametri JSON** salva la configurazione da riutilizzare in CLI.

## Modello

- L’origine resta il movimento centrale. X punta avanti, Y a sinistra e Z in alto. Gli scostamenti della base dello sterzo anteriore e del cassone sono riferiti alla base dello sterzo centrale.
- Ogni leva parte da una base di sterzo e punta lungo Y positivo nella posa neutra. La lunghezza del tirante è la distanza iniziale fra i suoi due perni. Gli angoli seguono la regola della mano destra rispetto al proprio asse rivolto verso l’alto.
- Il perno anteriore appartiene alla circonferenza descritta dalla leva della forcella. Deve stare anche sulla sfera centrata sul perno del manubrio con raggio uguale al tirante. Il risolutore seleziona la soluzione che a manubrio neutro corrisponde a forcella neutra. Restituisce `solved`, `singular` quando le soluzioni coincidono o `unreachable` quando la chiusura è impossibile per la posa richiesta.
- In posizione neutra le ruote possono avere raggi diversi. La tangente comune dà interasse, altezza del movimento e avancorsa di studio. Il disegno di una posa sterzata mantiene lo stesso assetto neutro per mostrare lo spostamento della forcella.
- Il cassone è un inviluppo rettangolare dichiarato. L’operazione è separata dal progetto principale e lascia invariati il suo JSON, la cronologia e il 3D. La configurazione scaricata contiene le dimensioni dello studio. Il telaio di riferimento e l’angolo si forniscono a parte quando si riapre il calcolo da CLI.

## CLI e MCP

```sh
bikecraft bakfiets progetto.json --configuration studio-bakfiets.json --angle-deg 30
```

Omettendo `--configuration` si usano i valori di studio. Su MCP, `project_bakfiets` riceve `document`, `configuration` facoltativa e `handlebar_deg`. `core_execute` espone la stessa operazione come `project.bakfiets`. I parametri sono validati nel core Rust usato da CLI, MCP e WebAssembly.

P82 resta parziale. Lo studio tratta pose puntuali, tirante rigido, ruote nominali e ingombro del cassone. Restano telaio cargo come documento CAD completo, cerniere e finecorsa reali, interferenze lungo la corsa, verifica strutturale e confronto diretto con Pro. [Guida cargo BikeCAD](https://www.bikecad.ca/bakfiets)
