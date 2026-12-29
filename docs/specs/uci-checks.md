# Controlli geometrici UCI

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

In Studio, apri **Altro → Controlli UCI** dalla barra delle viste. Il profilo predefinito `uci-road-mass-2026-02` usa l’edizione E0226 del 1° febbraio 2026 per una bici singola su strada con partenza in gruppo. Ogni riga riporta articolo, limiti, misura e origine. Il rapporto indica quali quote sono entro i limiti, fuori limite o ancora da misurare. Il profilo resta legato all’edizione dichiarata. [Regolamento UCI E0226](https://assets.ctfassets.net/761l7gh5x5an/MiBPXV3F9Y4jGKqffTUNr/5aae17c36c642105a2806a1e3011f93f/1-GEN-20260201-E.pdf)

## Edizioni, fonti e perimetro

La verifica delle fonti del 9 novembre 2026 riguarda la Parte I UCI e i
profili strada per una bici singola con partenza in gruppo. Il profilo
storico rimane predefinito per riprodurre i risultati precedenti.
L’indice UCI elenca modifiche con effetto dal 19 ottobre 2026 e
separatamente dal 1° gennaio 2027. Il riferimento più recente
verificato per questi controlli è il PDF consolidato del 19 ottobre. La scelta del profilo è esplicita e il
programma non aggiorna i limiti in base alla data di esecuzione.
[Indice ufficiale UCI](https://www.uci.org/regulations/3MyLDDrwJCJJ0BGGOFzOat)

| Profilo | PDF consultato | SHA-256 |
|---|---|---|
| `uci-road-mass-2026-02` | 1 febbraio 2026, E0226, pp. 73–75 e 81–82 | `a3b01b06e4288ec6aa29b09dd5090b778ec7d1b40f9e1fedcb58f0056a7a4824` |
| `uci-road-mass-2026-10-19` | 19 ottobre 2026, E0726, pp. 73–75 e 81–82 | `8da2e0acd1ff5785f0835afaa6f99a833b51c8db80281b405a98245dba521126` |

Il repository conserva identificatori degli articoli, collegamenti,
impronte e confronti numerici con descrizioni proprie. I PDF e le
figure ufficiali restano presso gli editori. L’accesso pubblico UCI
permette di consultare la fonte. Il sito riporta i diritti riservati.
[Condizioni del sito UCI](https://www.uci.org/terms-and-conditions/5TXuZIQvtkSJH1nYwf94FY)

L’art. 1.3.018 rimanda anche a una prova d’impatto ruota di
ISO 4210-2:2023. Il catalogo ISO espone l’ambito, mentre il testo
completo richiede accesso autorizzato. BikeCraft non esegue quella prova,
non incorpora requisiti ISO e non attribuisce conformità ISO.
Una futura implementazione richiede accesso alle clausole applicabili,
verifica dell’ambito e dei metodi e, per eventuale riuso di materiale
protetto, autorizzazione dell’editore.
[ISO 4210-2:2023](https://www.iso.org/standard/78077.html) · [Copyright ISO](https://www.iso.org/copyright.html)
Il perimetro delle norme per sterzo e toe clearance, con edizioni, tipi di bicicletta esclusi e accessi necessari, è in [Norme di riferimento](standards-scope.md).

## Dati di partenza

Le distanze BB–assi ruota e l’altezza dell’asse del movimento sono calcolate nel riferimento a terra con entrambe le gomme nominalmente appoggiate. Se il progetto è un assieme, il calcolo usa le ruote montate. Il diametro modellato include la gomma. Per l’ingombro longitudinale, la somma dell’interasse orizzontale e dei raggi fornisce un limite inferiore. Se supera il massimo ammesso, il solo ingombro delle ruote è già fuori limite. Negli altri casi serve la lunghezza totale misurata.

Le misure reali si inseriscono in **Inserisci misure della bici montata** e si applicano con **Ricalcola controlli**. I valori dichiarati hanno priorità. Il rapporto conserva i valori del modello, quando disponibili, e identifica la provenienza di ogni confronto. Per l’altezza del cerchio usare la misura massima secondo il riferimento tangente illustrato nella fonte, sulla ruota effettiva. La punta della sella si misura orizzontalmente rispetto al BB, positiva verso l’anteriore. L’inclinazione delle leve si dichiara come il maggiore dei valori assoluti misurati sui due lati.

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
Mantiene gli stessi limiti già coperti dal software e aggiunge due
controlli per ciascuna ruota nell’art. 1.3.018, p. 75. I limiti dei
raggi compaiono anche nell’edizione E0226. Il profilo software di
febbraio mantiene le sue sedici righe storiche. Per le gare su strada con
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

Restano altri profili e revisioni, lunghezza sella con tolleranza, dime per telaio e cockpit, verifiche di omologazione, deroghe e prove fisiche.
