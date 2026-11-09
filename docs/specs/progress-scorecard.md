# Avanzamento verificabile e perimetro

Questa scheda separa **stato delle issue**, **capacità BikeCraft** e **confronti diretti con BikeCAD Pro**. Non esiste ancora un denominatore atomico completo per tutte le funzionalità Pro: una percentuale globale di parità o una stima della percentuale di tempo rimanente non sarebbe sostenuta dalle prove. Il [rapporto di parità](bikecad-parity-report.md) rimane il riferimento per versioni, fonti e limiti.

## Snapshot delle issue

Snapshot GitHub del 9 novembre 2026, dopo la chiusura delle issue #3, #112 e #113.
**40 issue**, **35 chiuse** e **5 aperte**. Restano #6, #11, #20, #22 e #53.
Il conteggio riguarda lo stato amministrativo del backlog e comprende soltanto
le issue. [Issue del repository](https://github.com/SebastianMalara/BikeCraft/issues)

La #21 copre personalizzazione, distribuzione e archivio nel perimetro
verificato. La voce funzionale P88 rimane parziale per account individuali
e ruoli granulari. [Issue #21](https://github.com/SebastianMalara/BikeCraft/issues/21)

Il rapporto raggruppa 22 famiglie BC. In ciascuna è presente almeno una capacità parziale, compresa BC-019 per l’automazione BikeCraft. BC-020 include i tubi aggiuntivi, l’orizzontale facoltativo, studi di sterzo cargo e tandem e uno studio per motore, gearbox e batteria. BC-022 include i controlli dimensionali UCI e la simulazione CNC X/A. BC-013 comprende sgolature, dime in scala e quote d’officina generiche. [Rapporto di parità](bikecad-parity-report.md)

## Come leggere la tabella

Per la roadmap la capacità BikeCraft è la misura primaria. Il [registro
funzionale delle 90 operazioni](bikecad-capability-ledger-v1.md) contiene
**71 disponibili, 17 parziali e 2 pianificate**. Il campione per canale
riportato sotto resta una misura separata. La colonna
**Dominio BikeCraft** contiene **41 V e 5 P**. Le prove Studio e MCP si
leggono per canale. Il registro dei confronti diretti rimane un indicatore
separato.

Il campione comprende **46 operazioni selezionate** dai criteri delle issue e dalla roadmap, elencate qui sotto. È un campione di verifica BikeCraft, distinto dal [registro di parità Pro](bikecad-parity-ledger-v1.md). Le operazioni possono avere costi e importanza diversi.

- **V**: la capacità circoscritta è implementata e ha la prova BikeCraft collegata; non significa che tutte le varianti della famiglia siano complete.
- **P**: esiste una parte o un prerequisito, ma il criterio formulato non è completo.
- **N**: l'operazione specificata non è disponibile nel perimetro documentato.
- **?**: questa scheda non ha individuato una prova sufficiente per il canale o confronto indicato; non afferma che il codice sia assente.
- **—**: confronto Pro non applicabile all'infrastruttura propria di BikeCraft.

Le colonne Studio e MCP riguardano **il caso descritto nella riga**, non l'intera famiglia. Il confronto fra Python, Rust e WASM verifica la coerenza interna di BikeCraft; non è un confronto con BikeCAD. I link indicano prove e contratti, non sottintendono l'esecuzione automatica di ogni test in ogni installazione.

| ID | Capacità atomica o scenario selezionato | Dominio BikeCraft | Studio | MCP | Confronto Pro | Evidenza e limite |
|---|---|:---:|:---:|:---:|:---:|---|
| S01 · BC-004 | Importare valori selezionati dal CSV italiano Pro 20.1 e confrontare l'interasse | V | ? | ? | V | [Prova CSV](../research/bikecad-csv-validation.md): 990 mm visualizzati, circa 989,57 mm risolti; un solo file e convenzioni dichiarate. |
| S02 · BC-003 | Tagliare e invertire un grezzo conservando le stazioni di spessore | V | V | ? | ? | [Testimoni indipendenti](../../tests/test_advanced_tubing_acceptance.py) · [editor](advanced-tubing.md); non certifica tutta la gamma di profili Pro. |
| S03 · BC-003 | Validare continuamente auto-intersezione e spessore minimo di qualsiasi tubo curvo | P | ? | ? | ? | [Limiti](advanced-tubing.md): prova continua per l’inviluppo analitico piano dei tre tubi principali e limite inferiore in sezione; restano loft e percorsi fuori piano. |
| S04 · BC-003 | Risolvere un piantone con due pieghe e conservare le stazioni | V | V | ? | ? | [Dominio](../../tests/test_tubing_domain.py) · [CAD](../../tests/test_tubing_cad.py); non prova ogni giunzione o profilo vendor. |
| S05 · BC-005 | Revisionare un CAD da sorgente verificata mantenendola immutata | V | V | V | ? | [Revisioni](cad-revision-updates.md) · [job](../../tests/test_revision_jobs.py); identità e storia Pro non confrontate. |
| S06 · BC-006 | Salvare e riapplicare un preset generico senza copiare la posa installata | V | V | V | ? | [Libreria](component-library.md) · [test](../../tests/test_component_library.py); non è una libreria vendor completa. |
| S07 · BC-006 | Distinguere livelli di qualità del catalogo e verificare hash/unità STEP dichiarati | V | ? | V | — | [Schema e limiti](component-library.md) · [test](../../tests/test_catalog_assets.py); hash e metadati non certificano diritti o forma OEM. |
| S08 · BC-008 | Dichiarare OLD e piani forcellini indipendenti per un carro generico | V | V | V | ? | [Test](../../tests/test_rear_triangle.py) · [canali](../../tests/test_rear_triangle_channels.py); nessuna regola universale DS=OLD. |
| S09 · BC-008 | Regolare slider a telaio bloccato mantenendo fermi i foderi | V | V | V | ? | [Test](../../tests/test_rear_triangle.py) · [canali](../../tests/test_rear_triangle_channels.py); non prova uno slider commerciale. |
| S10 · BC-008/014 | Valutare distanze conservative verso gomma, anello primitivo e pedivella nella posa indicata e durante un giro completo | V | V | V | ? | [Clearance](../../tests/test_rear_clearance.py): intervalli per modelli di studio, con giro della pedivella parametrica. Restano profili misurati e denti. |
| S11 · BC-009 | Risolvere due ruote generiche e quote a terra con raggi diversi | V | V | ? | ? | [Quote a terra](ground-metrics.md) · [test](../../tests/test_assembly.py); i pneumatici sono profili di studio. |
| S12 · BC-012 | Cambiare modalità di geometria e applicare blocchi nel caso telaio | V | V | V | ? | [Test geometrici e blocchi](../../tests/test_core_contract.py); i modi basati sui contatti rider restano aperti. |
| S13 · BC-013 | Studiare un giunto circolare e generare dime SVG, PDF e DXF 1:1 | V | V | V | ? | [Sgolature e prove](miter-templates.md). Studio campionato, tagli CAD opzionali verificati per i tre casi. Stampa fisica da verificare. |
| S14 · BC-014 | Configurare corone/pignoni generici e calcolare rapporti | V | V | V | ? | [Trasmissione](drivetrain-assembly.md); freni, denti e catena reale restano aperti. |
| S15 · BC-015 | Calcolare massa e baricentro con basi, mancanti e limiti dichiarati | V | V | V | ? | [Testimoni](../../tests/test_mass_bounds.py) · [contratto](mass-bom.md) · tolleranze dichiarabili per coordinate degli assi e raggi effettivi. |
| S16 · BC-016 | Applicare formule Fit Advisor e modello completo del rider | P | P | P | ? | [Fit assistito](fit-advisor.md): formule affini, stime dichiarate e quote di sella, cockpit e pedivella. Lo [studio sagittale](rider-study.md) verifica appoggi e movimento delle gambe. Resta l’anatomia completa. |
| S17 · BC-010 | Trovare il minimo delle interferenze lungo uno sweep di sterzo | P | P | P | ? | [Contratto](steering-study.md). Disponibili le coppie per scarpa, pneumatico, corona e obliquo; restano gli altri componenti. |
| S18 · BC-017 | Confrontare due configurazioni e quote cambiate | V | V | V | ? | [Confronto revisioni](drawing-comparison.md): sovrapposizione laterale, differenze numeriche e CSV. |
| S19 · BC-020 | Progettare e verificare una topologia cargo o tandem dedicata | P | P | P | ? | [Cargo](bakfiets-study.md) · [Tandem](tandem-study.md): studi nominali e fixture, con assiemi speciali completi ancora da integrare. |
| S20 · BC-022 | Validare un postprocessor e generare CNC di produzione | P | P | P | ? | [Simulazione CNC](miter-cnc.md) di un’estremità tonda. Per la produzione restano il ciclo macchina e la verifica dell’attrezzaggio. |
| S21 · BC-012 | Calcolare il carro da gap laterale con piantone curvo, anche a sezione variabile | V | V | V | ? | [Contratto](rear-wheel-gap.md) · [CLI/MCP](../../tests/test_rear_gap_channels.py); ramo posteriore, profili tondi, ovali, rettangolari e aero. Confronto numerico Pro ancora da verificare. |
| S22 · BC-012/016 | Mantenere altezza radiale sella al variare delle regolazioni | V | V | V | ? | [Contratto](seating-assembly.md#quote-pilotanti-persistenti); riferimento dichiarato e target a piena estensione. |
| S23 · BC-012/016 | Pilotare coordinate sella o morsetto e rispettare il blocco telaio | V | V | V | ? | [CLI/MCP](../../tests/test_saddle_control_channels.py) · [UX](studio-ux.md#contratto-bc-012--posizione-sella-pilotante); convenzioni Pro non confrontate numericamente. |
| S24 · BC-012 | Pilotare il BB dall’altezza minima dell’asse pedale e mantenerla cambiando la pedivella | V | V | V | ? | [Contratto](ground-metrics.md#altezza-minima-asse-pedale) · [Prove di transazione](../../tests/test_pedal_axle_height.py) · [MCP](../../tests/test_mcp.py). |
| S25 · BC-012 | Pilotare X e Z del manubrio dal BB e mantenerle cambiando l’attacco | V | V | V | ? | [Contratto](parametric-components.md#coordinate-pilotanti-del-manubrio) · [Prove di transazione](../../tests/test_handlebar_controls.py) · [MCP](../../tests/test_mcp.py). |
| S26 · BC-012 | Pilotare le due distanze dirette al manubrio dal BB e dal riferimento sella | V | V | V | ? | [Contratto](parametric-components.md#distanze-pilotanti-sellamanubrio-e-bbmanubrio) · [Prove](../../tests/test_handlebar_controls.py) · [MCP](../../tests/test_mcp.py). |
| S27 · BC-012 | Pilotare distanza e angolo BB–mani conservando il punto di presa laterale | V | V | V | ? | [Contratto](parametric-components.md#distanza-e-angolo-bbmani) · [Prove](../../tests/test_handlebar_controls.py) · [MCP](../../tests/test_mcp.py). |
| S28 · BC-014 | Configurare un freno a disco di studio su ciascuna ruota con interasse nominale e pose legate agli assi | V | V | V | ? | [Contratto](disc-brake-assembly.md) · [Prove e CAD](../../tests/test_brakes.py). |
| S29 · BC-014 | Stimare maglie pari di catena e interasse di una cinghia con confronto alla corsa slider | V | V | V | ? | [Contratto](drivetrain-assembly.md#dimensionamento-di-catena-e-cinghia) · [Prove](../../tests/test_drive_sizing.py). |
| S30 · BC-014 | Configurare la posa del cambio posteriore e leggere il percorso teorico nella marcia selezionata | V | V | V | ? | [Contratto](drivetrain-assembly.md#deragliatore-posteriore-di-studio) · [Prove](../../tests/test_rear_derailleur.py). Interfaccia del forcellino e montaggio restano aperti. |
| S31 · BC-014 | Configurare attacco e gabbia del cambio anteriore e seguire la corona attiva | V | V | V | ? | [Contratto](drivetrain-assembly.md#deragliatore-anteriore-di-studio) · [Prove](../../tests/test_front_derailleur.py). Il modello rappresenta ingombri e pose generiche. |
| S32 · BC-014 | Configurare il freno a pattino a foro centrale o due perni e misurare portata e sporgenza | V | V | V | ? | [Contratto](disc-brake-assembly.md#freni-a-pattino) · [Prove](../../tests/test_rim_brakes.py). Pista frenante e accoppiamento reale da verificare. |
| S33 · BC-014 | Configurare piede e tacchetta per lato e misurare punta e tallone dal pedale | V | V | V | ? | [Contratto](drivetrain-assembly.md#pedali-scarpe-e-tacchette) · [Prove](../../tests/test_pedal_fit.py). Ritenzione e interferenze in movimento restano aperte. |
| S34 · BC-010 | Ruotare l’avantreno e misurare i limiti scarpa–pneumatico da −70° a +70° | V | V | V | ? | [Contratto](steering-study.md) · [Prove](../../tests/test_steering.py). Profilo parametrico alla fase impostata. |
| S35 · BC-010 | Verificare la corona generica e il pneumatico rispetto all’obliquo lungo la sterzata | V | V | V | ? | [Contratto](steering-study.md) · [Prove](../../tests/test_steering.py). Corona cilindrica, forcella rigida e ingombro esterno del tubo. |
| S36 · BC-010 | Inclinare la bici mantenendo entrambe le gomme tangenti e trovare il primo contatto di pedale o pedivella | V | V | V | ? | [Contratto](lean-study.md) · [Prove](../../tests/test_lean.py). Sterzo dritto e componenti rigidi di studio. |
| S37 · BC-011 | Posizionare boss e una gabbia generica su tubi o forcella e verificare l’allineamento | V | V | V | ? | [Contratto](accessory-mounts.md) · [Prove e CAD](../../tests/test_accessories.py). Supporti e materiali di studio. |
| S38 · BC-011 | Posizionare i parafanghi e misurare la luce fra guscio e pneumatico | V | V | V | ? | [Contratto](fenders.md) · [Prove e CAD](../../tests/test_fenders.py). Gusci e aste di studio. |
| S39 · BC-011 | Posizionare una pompa comprimibile e verificare la luce sul tubo lungo la corsa | V | V | V | ? | [Contratto](frame-pump.md) · [Prove e CAD](../../tests/test_pump.py). Pompa e tubo di studio. |
| S40 · BC-011 | Posizionare il portapacchi posteriore e verificare separatamente la luce da gomma e guscio del parafango | V | V | V | ? | [Contratto](rear-rack.md) · [Prove e CAD](../../tests/test_rack.py). Attacchi nominali e cinque solidi di studio. |
| S41 · BC-011 | Posizionare le guide, riferire un percorso ai canali e verificare il raggio geometrico disponibile | V | V | V | ? | [Contratto](cable-routing.md) · [Prove e CAD](../../tests/test_cables.py). Verifica di linea d’asse. |
| S42 · BC-011 | Studiare una borsa nel triangolo e l’appoggio di un carico sulla piattaforma con intervalli di luce | V | V | V | ? | [Contratto](cargo-envelopes.md) · [Prove e CAD](../../tests/test_cargo.py). Ingombri rigidi e bersagli selezionati. |
| S43 · BC-011 | Studiare l’ingombro delle borse laterali e la luce dalla scarpa durante il giro di pedale | V | V | V | ? | [Contratto](cargo-envelopes.md) · [Prove e CAD](../../tests/test_cargo.py). Assetto della scarpa fisso. |
| S44 · BC-004 | Importare quote telaio BCAD offline con provenienza e preset espliciti | V | V | V | ? | [Contratto](bcad-import.md) · [Prove](../../tests/test_bcad.py). Perimetro di quote selezionato. |
| S45 · BC-013 | Ricavare coordinate per la dima con origine, inclinazione e prolunghe impostabili | V | V | V | ? | [Prove](workshop-report.md#riferimenti-di-attrezzaggio). Riferimenti generici e battute nominali. |
| S46 · BC-013 | Distinguere grezzo, corda, lunghezza sviluppata e ingombro dell’obliquo fra i tagli | V | V | V | ? | [Prove](workshop-report.md#lunghezze-e-perimetro). Tagli campionati e perimetro parziale del telaio. |

## Maturità e prossima rilevazione

Per comunicare l'uso pratico, **alpha** significa qui che percorsi reali di progettazione ed export sono utilizzabili localmente con limiti espliciti, ma distribuzione, standard commerciali, numerosi flussi e confronto Pro non sono completi. È una classificazione descrittiva del progetto, non una scala ufficiale, una percentuale o una promessa di stabilità. La tranche BC-008 è descritta secondo i test locali nel checkout corrente; va distinta dalla versione già distribuita finché non è integrata.

Per ampliare la rilevazione: scomporre i restanti criteri delle 22 issue in operazioni verificabili, indicare il caso, i dati mancanti, il test del dominio e quelli dei singoli canali; per Pro conservare versione, input, convenzioni, tolleranza e risultato diretto. Registrare inoltre `non applicabile` per le capacità esclusivamente BikeCraft e mantenere separati esiti falliti, non eseguiti e non disponibili. Non sommare l'avanzamento di una riga agli altri denominatori o trasformarlo automaticamente in durata residua.
