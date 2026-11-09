# Controlli geometrici UCI

In Studio, apri **Controlli UCI** sotto il disegno. Il profilo predefinito `uci-road-mass-2026-02` usa l’edizione E0226 del 1° febbraio 2026 per una bici singola su strada con partenza in gruppo. Ogni riga riporta articolo, limiti, misura e origine. Il rapporto indica quali quote sono entro i limiti, fuori limite o ancora da misurare. Il profilo resta legato all’edizione dichiarata. [Regolamento UCI E0226](https://assets.ctfassets.net/761l7gh5x5an/MiBPXV3F9Y4jGKqffTUNr/5aae17c36c642105a2806a1e3011f93f/1-GEN-20260201-E.pdf)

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

## Profilo del 19 ottobre 2026

In Studio, scegli **19 ottobre 2026** in **Edizione del regolamento**.
Il dialogo aggiorna la fonte e ricalcola i controlli. Le quattro misure
dei raggi si trovano in **Inserisci misure della bici montata → Ruote**.
Cambiando edizione i valori inseriti restano disponibili nella stessa
apertura del dialogo. I campi dei raggi compaiono e concorrono al calcolo
solo nel profilo di ottobre. Il download è disponibile dopo un calcolo
valido per l’edizione e le misure correnti. Le misure del dialogo non
entrano nel JSON del progetto.

Il profilo `uci-road-mass-2026-10-19` usa il testo consolidato della
Parte I datato 19 ottobre 2026 (footer E0726), SHA-256
`8da2e0acd1ff5785f0835afaa6f99a833b51c8db80281b405a98245dba521126`.
Mantiene gli stessi limiti già coperti e aggiunge due controlli per
ciascuna ruota nell’art. 1.3.018, p. 75. Per le gare su strada con
partenza in gruppo, si dichiarano almeno 12 raggi per ruota e la
dimensione massima della sezione di qualsiasi raggio, al più 10 mm.
Per un raggio appiattito od ovale vale la dimensione più grande,
non un diametro equivalente. I campi sono `front_spoke_count`,
`rear_spoke_count`, `front_spoke_section_max` e
`rear_spoke_section_max`. Un conteggio è intero e si possono lasciare
vuote le misure non disponibili. Il rapporto resta parziale e
separato dall’omologazione delle ruote, dalle prove ISO e
dall’idoneità complessiva. [Regolamento UCI consolidato, p. 75](https://assets.ctfassets.net/761l7gh5x5an/MiBPXV3F9Y4jGKqffTUNr/5d3842a851946a9d416273b67bd50ae5/1-GEN-20261019-E.pdf#page=75)

## CLI e MCP

```sh
bikecraft uci-check bici.json --profile uci-road-mass-2026-10-19 --measurements misure.json
```

Il tool MCP `project_uci(document, profile, measurements)` restituisce lo stesso rapporto. Il profilo di ottobre è disponibile tramite CLI, MCP e operazione
WASM `project.uci`. Febbraio resta il predefinito per Studio, CLI e
MCP. Il profilo e le misure
sono facoltativi. Il JSON delle misure usa gli identificatori riportati nelle righe. Per esempio `{"overall_width":480,"saddle_tip_x":-12,"bar_width":420}`. Le lunghezze sono in millimetri e gli angoli in gradi. **Scarica rapporto JSON** salva profilo, esiti e origine delle misure senza modificare il progetto.

## Prova in Studio

Con il server locale attivo, `node scripts/studio_ux_smoke.cjs --uci-only`
prova entrambe le edizioni con tastiera, la correzione del conteggio
frazionario, i limiti di ottobre, la conservazione delle misure al cambio
di edizione e le risposte del Worker consegnate in ordine inverso. Verifica
anche profilo e fonte nel rapporto e l’identità del progetto prima e dopo
salvataggio e riapertura. Il percorso copre 1366 × 768, 390 × 844 e
720 × 500 CSS px e salva uno screenshot per viewport. La prova locale
con Chrome 156 a zoom browser reale 200% ha ripetuto lo stesso percorso.
Il viewport è passato da 1440 × 857 a 720 × 428 CSS px e il DPR da 2 a 4.
Lo screen reader resta da provare.

## Copertura

P89 è parziale. Restano altri profili e revisioni, lunghezza sella con tolleranza, dime per telaio e cockpit, verifiche di omologazione, deroghe e prove fisiche. I confronti diretti con BikeCAD Pro restano a 1/90. [Controlli in BikeCAD Pro](https://www.bikecad.ca/uci_regulations)
