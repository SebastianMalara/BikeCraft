# Completamento del prodotto

## Candidata 1.0.0 · 24 novembre 2026

La candidata del 24 novembre prevedeva Studio Online e Self-hosted con 18 schede, schemi quotati e modifica sul disegno. La sezione Edizioni riporta il perimetro aggiornato.

- [#122 · Passaggio cavi](https://github.com/SebastianMalara/BikeCraft/issues/122) è la chiusura prevista con il rilascio. Studio conserva passaggio interno, esterno e clip nel progetto. Le prove del modello sono in [test_cable_routing.py](../../tests/test_cable_routing.py).
- [#22 · Analisi avanzate e postprocessor CNC](https://github.com/SebastianMalara/BikeCraft/issues/22) resta fuori dal perimetro 1.0.

## Cronologia del lavoro precedente

Close issues when their implementation and acceptance checks are complete.

## Edizioni di BikeCraft 1.0

BikeCraft Studio è disponibile in [edizione Online](../deploy/online.md), con WebAssembly nel browser, e in [edizione nativa](../../apps/bikecraft-egui/README.md), con export STEP. La distribuzione Self-hosted via archivio e Docker è stata ritirata. CLI e MCP restano disponibili per l’automazione locale.

## Stato verificato all’avvio

6 novembre 2026: PR #45 integrata in `main` (`9ce3937`), issue #44 chiusa. Sella e reggisella, inclusa scocca sagomata e rail schematici, sono integrati. Entrambe le esecuzioni CI della revisione `3ea4381` sono passate. Il repository di lavoro è un clone isolato: le modifiche preesistenti nel checkout principale non fanno parte di questo lavoro.

La precedente attività ha prodotto codice, verifiche e una PR integrata: è progresso verificabile. L’obiettivo complessivo resta aperto. PR #46 integrata (`c88df04`): quote a terra, annulla/ripristina e job CAD verificati; issue #9 chiusa, #5 e #18 ancora parziali.

## Mappa di completamento

Le issue GitHub conservano i criteri dettagliati. Questa tabella serve a mantenere l’intero obiettivo visibile durante gli incrementi.

| Issue | Lavoro ancora da provare o completare |
| --- | --- |
| #3 Tubi | Sezioni ovali/coniche/aero/rettangolari, curve multiple, spessori e auto-intersezioni, fixture richieste. |
| #5 Build | Job, annullamento/ripetizione, integrità, riapertura nativa/STEP e concorrenza implementati. Restano aggiornamenti CAD in situ e identità stabili delle feature; non chiudere per la sola rigenerazione. |
| #6 Libreria | Parti riutilizzabili per le famiglie, asset con permessi/provenienza/unità/datum, livelli geometrici e aggiornamento riproducibile. |
| #7 Avantreno | Varianti e componenti documentati richiesti dall’issue, interfacce complete e quote mancanti esplicite. |
| #8 Carro | Yoke/forcellini con datum, slider, varianti foderi e verifiche gomma/corona/pedivella. |
| #9 Ruote e assetto | Chiusa con PR #46: criteri verificati. |
| #10 Interferenze | Sterzo campionato ±70°, distanza minima e posa, bici/mani/accessori; distinguere campionamento da verifica continua. |
| #11 Accessori | Cage/rack/borse, guide e guaine con movimento, bulloneria e accessibilità. |
| #12 Quote | Modi guidati dai contatti, sella XY/altezza e gap reale al piantone; preservare geometria nei cambi di modo. |
| #13 Officina | Sgolature, dime in scala, profili interni/esterni e orientamento, quote fixture e distinta taglio. |
| #14 Trasmissione/freni | Pedivelle/pedali/corone/cassetta generici e rapporti implementati e verificati. Restano movimento/interfacce reali, deragliatori, catena/cinghia, freni, giochi e slider. |
| #15 Massa e distinta | Masse con provenienza e dati mancanti, BOM, baricentro e carichi sugli assi, aggiornamento dopo sostituzioni. |
| #16 Rider/fit | Manichino e contatti, seatmast, riferimenti e vincoli sella, formule configurabili/versionate e postura. Sella/dropper integrati sono un sottoinsieme. |
| #17 Tavole/confronti | Quote e annotazioni, formati richiesti, confronto/snapshot, animazioni, foto calibrate, cartigli e scala. |
| #18 Studio | Annullamento e flusso build implementati e verificati nel browser. Restano viewport 3D/sezioni, catalogo, differenze/assunzioni e template. |
| #19 Automazione | Task completi con verifiche geometriche, contesto persistente, decisioni e fonti conservate come dati. |
| #20 Topologie | Grafo generico, fixture mixte/step-through/cargo/tandem/e-bike, cinematica e interfacce motore. |
| #21 Personalizzazione | Aspetto separato dalla geometria, lingue/preferenze/template, archivio e condivisione esplicita, installer/aggiornamenti. |
| #22 Analisi avanzate | Regole e loro campo di applicazione, benchmark strutturali, simulazione/validazione postprocessor. Nessuna certificazione implicita. |
| #33, #38 Core/distribuzione | Distribuzione locale riproducibile, prove del pacchetto, prestazioni misurate, rollback, migrazioni e confini residui Python. CORE-01–04 integrati. |

## Sequenza operativa

Il primo blocco completa assetto ruote e affidabilità della generazione, aggiungendo annulla/ripristina nello Studio. Riprende poi l’assieme R2 con trasmissione e freni, seguito da analisi degli ingombri, accessori, libreria e strumenti di officina. Gli incrementi successivi continuano la roadmap, senza considerare il solo primo blocco come completamento del prodotto.

Verify each feature through the applicable domain, interfaces, persistence and export paths. Use the [Studio UX checklist](../specs/studio-ux.md) for user-facing changes.

## Registro delle chiusure

| Issue | Evidenza di chiusura |
| --- | --- |
| #44 | PR #45 integrata: core nativo/WASM, Studio, CLI/MCP, JSON, CAD/STEP; suite locale e CI passate. |
| #9 | PR #46 integrata: ruote diverse, provenienza nominale/misurata, convenzione forcella, quote a terra e interfaccia asse; suite locale e otto controlli CI passati. |

Le altre righe vengono chiuse solo dopo un audit criterio per criterio con riferimenti a test, artefatti e stato integrato. I risultati mancanti, falliti o indiretti rimangono espliciti.
