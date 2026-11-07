# Controlli geometrici UCI

In Studio, apri **Controlli UCI** sotto il disegno. Il profilo `uci-road-mass-2026-02` usa l’edizione E0226 del 1° febbraio 2026 per una bici singola su strada con partenza in gruppo. Ogni riga riporta articolo, limiti, misura e origine. Il rapporto indica quali quote sono entro i limiti, fuori limite o ancora da misurare. Il profilo resta legato all’edizione dichiarata. [Regolamento UCI E0226](https://assets.ctfassets.net/761l7gh5x5an/MiBPXV3F9Y4jGKqffTUNr/5aae17c36c642105a2806a1e3011f93f/1-GEN-20260201-E.pdf)

## Dati di partenza

Le distanze BB–assi ruota e l’altezza dell’asse del movimento sono calcolate nel riferimento a terra con entrambe le gomme nominalmente appoggiate. Se il progetto è un assieme, il calcolo usa le ruote montate. Il diametro modellato include la gomma. Per l’ingombro longitudinale, la somma dell’interasse orizzontale e dei raggi fornisce un limite inferiore. Se supera il massimo ammesso, il solo ingombro delle ruote è già fuori limite. Negli altri casi serve la lunghezza totale misurata.

Le misure reali si inseriscono in **Inserisci misure della bici montata** e si applicano con **Ricalcola controlli**. I valori dichiarati hanno priorità. Il rapporto conserva i valori del modello, quando disponibili, e identifica la provenienza di ogni confronto. La punta della sella si misura orizzontalmente rispetto al BB, positiva verso l’anteriore. L’inclinazione delle leve si dichiara come il maggiore dei valori assoluti misurati sui due lati.

| Articolo | Controlli |
|---|---|
| 1.3.012 | Lunghezza e larghezza totali. |
| 1.3.013–014 | Posizione della punta sella e inclinazione del piano di misura. |
| 1.3.015–017 | Altezza BB, distanze orizzontali dagli assi e distanze interne massime di forcella e carro. |
| 1.3.018 | Diametri esterni delle ruote e altezze radiali esterne dei cerchi dichiarate. |
| 1.3.022 | Larghezza del manubrio, distanza interna dei comandi e inclinazione delle leve. |

## CLI e MCP

```sh
bikecraft uci-check bici.json --measurements misure.json
```

Il tool MCP `project_uci(document, profile, measurements)` restituisce lo stesso rapporto. Il profilo e le misure sono facoltativi. Il JSON delle misure usa gli identificatori riportati nelle righe. Per esempio `{"overall_width":480,"saddle_tip_x":-12,"bar_width":420}`. Le lunghezze sono in millimetri e gli angoli in gradi. **Scarica rapporto JSON** salva profilo, esiti e origine delle misure senza modificare il progetto.

## Copertura

P89 è parziale. Restano altri profili e revisioni, lunghezza sella con tolleranza, dime per telaio e cockpit, verifiche di omologazione, deroghe e prove fisiche. I confronti diretti con BikeCAD Pro restano a 1/90. [Controlli in BikeCAD Pro](https://www.bikecad.ca/uci_regulations)
