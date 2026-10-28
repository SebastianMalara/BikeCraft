# BikeCAD: analisi funzionale e priorità per BikeCraft

Revisione del **28 ottobre 2026**. La home ufficiale indica **BikeCAD Pro 24.5**; le note della serie 24 riportano l’aggiornamento del 9 ottobre 2026. Non assumiamo che le vecchie FAQ descrivano sempre l’ultima interfaccia. [Home](https://www.bikecad.ca/), [note 24–24.5](https://www.bikecad.ca/version_24).

## Metodo e copertura

Abbiamo censito **271 collegamenti tematici dell’indice FAQ**, assegnandoli tutti a un’area e a una priorità. L’[inventario JSON](bikecad-inventory.json) conserva URL, issue e livello di evidenza. Sono stati letti nel dettaglio 27 articoli di approfondimento, oltre a home, presentazione Pro, guida completa e note delle versioni 17–24.5. L’indice è stato letto integralmente; i video e ogni singola pagina storica non sono stati tutti esaminati.

`article_reviewed` significa lettura dell’articolo; `indexed_topic` significa funzionalità censita dall’indice/guida, con dettagli da verificare prima dell’implementazione. Non sono due livelli equivalenti di verifica. Alcune pagine (ovalizzazione, quota F dello yoke, forcelle e seatpost da disegno) non erano leggibili nel browser di ricerca: restano censite, ma non risultano approfondite.

Il backlog raggruppa le funzionalità in **22 issue e 73 voci funzionali**. Non sono 271 feature indipendenti: molte FAQ descrivono lo stesso strumento, una preferenza dell’interfaccia o un problema d’installazione. La matrice e l’inventario evitano che queste voci spariscano dalla valutazione.

Fonti di orientamento: [guida](https://www.bikecad.ca/user_guide), [FAQ](https://www.bikecad.ca/faq), [presentazione Pro](https://www.bikecad.ca/bikecadpro). Il sito e le descrizioni sono fonti informative; non vengono copiati software, disegni o librerie proprietarie.

## Cosa cambia la strategia

**BikeCAD non è semplicemente un disegnatore 2D.** Ha un modello parametrico ricco, viste ausiliarie ed esportazione verso FreeCAD; per alcuni componenti può utilizzare modelli STEP. La differenza proposta da BikeCraft è un dominio accessibile agli agenti, con fonti e qualità dei dati esplicite e un backend SolidCraft verificabile. [FreeCAD](https://www.bikecad.ca/freecad_export), [forcellini nell’export](https://www.bikecad.ca/dropouts_in_freecad).

**Ha già una funzione AI**, distinta dall’assistenza operativa tramite agenti: stima massa e risposta a carichi, con ipotesi dichiarate su materiale e forma dei tubi. Non la prendiamo come certificazione strutturale, né come una funzione da riprodurre prima di avere geometrie affidabili. [AI](https://www.bikecad.ca/ai).

**Il controllo delle quote è una parte centrale del prodotto.** Cambiando modalità si decide quali valori restano imposti e quali vengono ricalcolati. BikeCraft deve rendere esplicite queste scelte, anziché accettare contemporaneamente input incompatibili. [Controllo avantreno](https://www.bikecad.ca/front_end_6_ways), [quote imposte e derivate](https://www.bikecad.ca/driving_vs_driven).

**Le convenzioni contano quanto le quote.** BikeCAD distingue l’angolo del tratto superiore di un piantone curvo dalla linea BB–sommità; distingue inoltre OLD e riferimenti dei forcellini. Per BikeCraft questi diventano contratti e test, evitando assiemi apparentemente corretti ma orientati male. [Piantone curvo](https://www.bikecad.ca/angle_from_bb_to_top_of_seat_tube), [interasse forcellini](https://www.bikecad.ca/dropout_spacing_new).

## Priorità

La priorità è una scelta di prodotto BikeCraft, non un giudizio sulla qualità di BikeCAD. Dipende da: sblocco delle dipendenze; utilità per il caso Albarda/cage; rischio di errore geometrico; costo di verifica.

| Livello | Obiettivo | Cosa rimane fuori da questo livello |
|---|---|---|
| P0 | Dati, convenzioni, tubi, import e build affidabili | Replica completa della UI |
| P1 | Bici assemblata e confronto degli ingombri, accessori inclusi | Fit professionale e CAM completo |
| P2 | Trasmissione, fit, massa, tavole, confronto e UI | Topologie molto speciali |
| P3 | Estensioni cargo/tandem/e-bike, cosmetica, norme, AI strutturale e CNC | Nessuna promessa di certificazione automatica |

Il primo incremento implementa BC-001 e BC-002. Il percorso successivo è catalogo/import/build → cockpit, carro e ruote → sterzo/interferenze → cage e bagagli. Le dipendenze precise sono nel [backlog](../planning/BACKLOG.md).

## Matrice funzionale

Le righe seguenti descrivono famiglie documentate e la traduzione proposta per BikeCraft. Datum, manifest e harness MCP sono scelte nuove di BikeCraft, non funzioni MCP attribuite a BikeCAD.

| ID / priorità | Confronto BikeCAD e destinazione BikeCraft | Evidenza principale |
|---|---|---|
| BC-001 / P0 | Quote imposte/derivate; semantica angoli e unità → contratti e CI | [quote](https://www.bikecad.ca/driving_vs_driven) |
| BC-002 / P0 | Librerie e punti di attacco → datum 3D e trasformazioni orientate | [librerie](https://www.bikecad.ca/standard_parts_library), [yoke](https://www.bikecad.ca/yokes) |
| BC-003 / P0 | Sezioni costanti/variabili, aero, ovali, rettangolari; curve, offset, rinforzi → tubi cavi e butting non scalato | [sezioni](https://www.bikecad.ca/tubing_profiles), [curve](https://www.bikecad.ca/curved_tubes_new_method), [rettangolari](https://www.bikecad.ca/rectangular) |
| BC-004 / P0 | CSV configurabile e multi-modello → import con mapping, unità e migrazioni | [CSV](https://www.bikecad.ca/exporting_csv_file), [batch](https://www.bikecad.ca/tabulate) |
| BC-005 / P0 | Export 3D → build isolate, manifest, identità e controlli degli artefatti | [FreeCAD](https://www.bikecad.ca/freecad_export) |
| BC-006 / P0 | Parti standard/custom e disegni commerciali → catalogo con provenienza e asset autorizzati | [librerie](https://www.bikecad.ca/standard_parts_library), [stem](https://www.bikecad.ca/stems) |
| BC-007 / P1 | Forcelle, headset/spacer, stem, manubri e comandi → cockpit Albarda completo | [stem](https://www.bikecad.ca/stems), [barre](https://www.bikecad.ca/ENVE_handlebars), [v24](https://www.bikecad.ca/version_24) |
| BC-008 / P1 | Yoke mono/bilaterali, dropout, slider, carro e scarichi → interfacce reali | [yoke](https://www.bikecad.ca/yokes), [varianti](https://www.bikecad.ca/yokes_single_sided), [OLD](https://www.bikecad.ca/dropout_spacing_new) |
| BC-009 / P1 | Ruote, sezioni gomme, altezza BB e standover → assetto con pneumatici diversi | [gomme](https://www.bikecad.ca/tire_profile), [diametri](https://www.bikecad.ca/tire_diameters), [v23](https://www.bikecad.ca/version_23) |
| BC-010 / P1 | Controlli piede/ruota, corona forcella e inclinazione → collisioni 3D durante sterzo | [toe overlap](https://www.bikecad.ca/toe_overlap), [forcella](https://www.bikecad.ca/fork_crown_clearance) |
| BC-011 / P1 | Boss, cage, guide, parafanghi, rack/carico e batterie → accessori e guaine del caso reale | [guide](https://www.bikecad.ca/cable_guides), [cargo](https://www.bikecad.ca/bakfiets), [v20](https://www.bikecad.ca/version_20) |
| BC-012 / P1 | Modalità di controllo avantreno/carro/sella → solver con input alternativi | [avantreno](https://www.bikecad.ca/front_end_6_ways), [carro curvo](https://www.bikecad.ca/rear_wheel_gap_with_bent_seat_tube) |
| BC-013 / P1 | Dime, lunghezze di taglio, sgolature, lugs e fixture → preparazione CAD verificabile | [dime](https://www.bikecad.ca/miter_templates), [quote grezzo](https://www.bikecad.ca/minimum_tube_length) |
| BC-014 / P2 | Catena/cinghia, guarnitura, rapporti, cambio, pedali e freni → ingombri e accoppiamenti | [trasmissione](https://www.bikecad.ca/chain_or_belt_drive), [freni](https://www.bikecad.ca/disc_brakes), [v21](https://www.bikecad.ca/version_21) |
| BC-015 / P2 | Massa e posizioni del baricentro → BOM e valori con qualità del dato | [baricentro](https://www.bikecad.ca/COM), [AI](https://www.bikecad.ca/ai) |
| BC-016 / P2 | Anatomia, postura, contatti, sella/dropper e formule → fit assistito spiegabile | [fit](https://www.bikecad.ca/fit_advisor), [v19](https://www.bikecad.ca/version_19) |
| BC-017 / P2 | Quote, foto, annotazioni, tavole, PDF/SVG/DXF/CSV, snapshot e GIF → report riproducibili | [Pro](https://www.bikecad.ca/bikecadpro), [v18](https://www.bikecad.ca/version_18), [v20](https://www.bikecad.ca/version_20) |
| BC-018 / P2 | Viste e template → editor moderno che usa gli stessi contratti MCP | [guida](https://www.bikecad.ca/user_guide) |
| BC-019 / P1 | Confronto con AI e template → nuovi harness operativi e di verifica | [AI esistente](https://www.bikecad.ca/ai), [template](https://www.bikecad.ca/templates_in_bikecadpro) |
| BC-020 / P3 | Tubi liberi, mixte, beam, tandem, cargo, gearbox e motori → topologie estensibili | [cargo](https://www.bikecad.ca/bakfiets), [tandem](https://www.bikecad.ca/tandems), [v24](https://www.bikecad.ca/version_24) |
| BC-021 / P3 | Aspetto, loghi, lingue, configurazione, archivio e distribuzione → personalizzazione e condivisione | [guida](https://www.bikecad.ca/user_guide) |
| BC-022 / P3 | Regole UCI/ISO, AI di risposta strutturale, lavorazione CNC → moduli separati e validati | [AI](https://www.bikecad.ca/ai), [CNC](https://www.bikecad.ca/cnc), [UCI](https://www.bikecad.ca/uci_regulations) |

## Confini e decisioni

- **Niente copia delle librerie BikeCAD.** Sono un riferimento funzionale; le librerie BikeCraft vengono dai produttori o da geometrie proprie, con licenze e fonti.
- **Il CAD rimane il motore geometrico.** BikeCraft gestisce semantica bici, componenti e verifica; non serve riscrivere un kernel CAD.
- **Nessuna promessa di parità totale nella v0.2.** La prima release deve costruire un caso reale con dati controllabili. Il resto ha issue e dipendenze esplicite.
- **La preferenza non equivale a feature di dominio.** Splash screen, icone, installer e menu storici sono censiti in P3; non diventano 40 issue separate.
- **Dati pubblicati non equivalgono a geometria esatta.** Anche BikeCAD descrive approssimazioni dei manubri parametrici. In BikeCraft questa qualità sarà interrogabile dagli agenti. [Manubri](https://www.bikecad.ca/ENVE_handlebars).
