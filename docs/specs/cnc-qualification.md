# Scheda locale di qualifica CNC

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

**Stato: nessuna qualifica produttiva.** Tutti gli output CNC di BikeCraft restano `simulation_only`: l’intestazione del G-code, i nomi `*-sim.ngc` e il campo `scope` lo dichiarano su Studio, CLI e MCP. Questa scheda raccoglie le prove esistenti sul commit `1cc0b00` (10 novembre 2026) e fissa una checklist per i casi non provati. Non autorizza output produttivo, non registra prove su macchina e non chiude #22.

Le prove sono quelle già presenti nel repository. La scheda non aggiunge né esegue prove su controller o macchina. Contratto e limiti del generatore: [Simulazione CNC](miter-cnc.md). Norme: [Norme di riferimento](standards-scope.md).

## Evidenze esistenti

Ambiente: **statico** gira con Python e il core Rust; **LinuxCNC** richiede un interprete o un container Docker senza device, e il test si salta se manca.

| ID | Cosa si afferma | Prova | Ambiente | Non dimostra |
|---|---|---|---|---|
| E1 | Ogni programma resta di sola simulazione: intestazione, nome file e `scope` su CLI e MCP; i profili non possono dichiarare un ambito produttivo; i due pulsanti Studio dicono «simulazione». | [`test_cnc_simulation_classification.py`](../../tests/test_cnc_simulation_classification.py) (`acc10e4`) | statico | La resa visiva in Studio: lo script browser non è parte di questa scheda. |
| E2 | Mappa sviluppo → X/A, compensazione utensile, formato G-code, limiti di corsa e avanzamento. | [`test_miter_cnc.py`](../../tests/test_miter_cnc.py): mapping, postprocessor, rifiuti | statico | Utensile e macchina reali. |
| E3 | Coppia di estremità con datum comune, riferimento locale dei foderi, rifiuti per tubo incompatibile o corsa insufficiente. | `test_miter_cnc.py`: casi di coppia e foderi | statico | Ingombro in rotazione di un fodero curvo. |
| E4 | Foratura degli attacchi: coordinate, rientro prima dell’indicizzazione, rifiuto per profondità, sovrapposizione o sgolatura adiacente. | `test_miter_cnc.py`: foratura | statico | Punta reale, filettatura, cicli di foratura. |
| E5 | Un decoder modale indipendente rilegge l’output reale della CLI (sgolature, due capi, foratura) e rifiuta programmi alterati. | [`test_cnc_reference_parser.py`](../../tests/test_cnc_reference_parser.py): decoder e fixture indipendente | statico | Solo il sottoinsieme di G-code emesso. |
| E6 | Nessuna parola Y nei programmi, e i decoder rifiutano una Y iniettata. | `test_real_cli_programs_never_command_y_and_decoders_reject_it` | statico | Come reagisce un controller o i limiti Y della macchina. |
| E7 | Limiti sulla traccia canonica, con incertezza di arrotondamento dichiarata e non nascosta. | `test_canonical_limits_*`, `test_canonical_drill_limits_*` | statico (logica); traccia reale con E8 | Una misura: un intervallo che attraversa un limite è *indeterminato*. |
| E8 | L’interprete autonomo LinuxCNC 2.9.4 interpreta in batch cinque programmi della CLI e le destinazioni coincidono con la traccia canonica. | `test_linuxcnc_rs274_interprets_real_cli_programs` | LinuxCNC (`rs274`) | Accelerazioni, utensile, attrezzaggio, controller reale. |
| E9 | I callback a doppia precisione confermano la velocità angolare dei capi dei foderi entro il limite dichiarato. | `test_linuxcnc_full_precision_xa` | LinuxCNC (modulo Python `gcode`) | Dinamica della macchina. |
| E10 | Il pianificatore LinuxCNC con assi virtuali esegue i programmi dei foderi e della foratura, si ferma su M0, rispetta i limiti e rifiuta le corse oltre il controller virtuale. Y resta fermo in ogni campione. | `test_linuxcnc_virtual_planner_*` | LinuxCNC in Docker, senza device | Finecorsa in movimento, azionamenti, macchina reale. |
| E11 | Un offset G54 non nullo (X 12,5, Y 4, Z −3,25, A 7°) sposta la posa in coordinate macchina come atteso, sulla sola foratura. | `test_linuxcnc_virtual_planner_applies_a_nonzero_g54_offset_to_the_drill_program` (`763943c`) | LinuxCNC in Docker | Offset di officina; i programmi X/A delle sgolature. |

**Esito locale a `1cc0b00`.** `test_miter_cnc.py`, `test_cnc_reference_parser.py` e `test_cnc_simulation_classification.py` passano con 50 test su 56: i 6 saltati sono quelli LinuxCNC e Docker (E8–E11), non rieseguiti per questa scheda. Le esecuzioni LinuxCNC registrate in [miter-cnc.md](miter-cnc.md) sono memoria documentale: i riferimenti di revisione che vi compaiono non sono presenti in questo clone e non sono stati ricontrollati qui.

## Evidenza sperimentale G54 su sgolatura X/A

Nel candidato di prova locale `8a06326`, separato dalla suite di rilascio,
LinuxCNC virtuale è partito in G55 e ha riportato G54 dopo M0 per entrambi i
programmi. La traccia HAL ha confermato le pose finali con offset: foratura
`[256.5, 0, 1.75, 97]` e sgolatura `top_head` `[40.793272, 0, 0, 365]`.
Il giro ha dato due esiti positivi. Dimostra la selezione di G54 nel giro
osservato; non risolve la precedente lettura intermittente dell’indice zero.
Il test sperimentale resta separato e la qualifica produttiva non cambia.

## Checklist di accettazione per i casi non provati

Nessuna casella è spuntata. La colonna *Serve* dice che cosa manca prima di poter spuntare; *locale* indica che un test senza macchina può bastare.

### Verificabili con prove locali (senza macchina)

- [ ] **Offset G54 non nullo sui programmi X/A delle sgolature** (E11 copre solo la foratura). Serve: stesso witness, un caso breve per un capo del fodero, posa attesa dal decoder indipendente.
- [ ] **Tempo stimato contro tempo del pianificatore virtuale.** La stima di `contour_feed_minutes` conta solo i tratti G1. Serve: confronto dichiarato con la durata misurata dal witness, con differenze spiegate; resta senza valore per la macchina reale.
- [ ] **Offset G54 su Y e sui limiti Y.** Serve: caso virtuale con limite Y ristretto; non prova alcun azionamento reale.
- [ ] **Controlli di regressione Studio sulle etichette dei download**, già in `scripts/studio_ux_smoke.cjs`, ripetuti dopo ogni modifica dell’interfaccia. Serve: esecuzione dello script nel browser (non eseguito per questa scheda); non ho verificato un selettore dedicato al solo percorso CNC.

### Richiedono macchina, utensile e attrezzaggio reali

- [ ] **Taglio a vuoto sul controller reale** con lo stesso profilo macchina, pausa M0 e corse. Serve: controller, assi X/A, procedura di sicurezza dell’officina.
- [ ] **Offset di officina**: G54 reale, quota Z, lunghezza utensile, zero del pezzo. Serve: misure sull’attrezzaggio.
- [ ] **Utensile e mandrino**: avvio, cambio utensile, riposizionamento e cicli di ingresso/uscita, che il generatore non emette.
- [ ] **Serraggio e ingombro in rotazione** dell’intero tubo, in particolare per un fodero curvo.
- [ ] **Foratura reale**: punta, filettatura, profondità sul pezzo, cicli di foratura.
- [ ] **Pezzo prodotto e misurato** contro la dima, con scarto dichiarato. Serve: lavorazione e misura reali.

### Richiedono clausole o specifiche autorizzate

- [ ] **Qualsiasi requisito di sicurezza della macchina o della lavorazione.** Nessuna norma di questo tipo è stata consultata: non si deduce nulla. Serve: elenco dei documenti applicabili e accesso autorizzato.
- [ ] **Altri dialetti o controller** (diversi da `linuxcnc_xa_v1`): non esiste un postprocessor. Serve: specifica del controller e un decoder indipendente.

### Fuori perimetro attuale

- [ ] **Sezioni non tonde e profili senza cucitura**: il generatore li rifiuta (E2) e non li supporta.

## Regola di uscita

Un output produttivo non esiste e non si introduce da questa scheda. Per cambiare la classificazione servono tutte le caselle pertinenti, un nuovo contratto con prove proprie e una revisione umana distinta. Fino ad allora `simulation_only` resta invariato.
