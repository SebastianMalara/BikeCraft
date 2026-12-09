# Backlog BikeCraft

Stato aggiornato al 6 novembre 2026. Geometria e vincoli, import CSV, ruote, forcella/cockpit, sella/reggisella, trasmissione, distinta/masse e Studio sono implementati nei rispettivi perimetri documentati. Il backend include job persistenti, revisioni native con identità verificate ed export SolidCraft/STEP.

Il [piano per i componenti 2D/3D](../specs/README.md) dettaglia il percorso dalla prima coppia di ruote parametriche alla libreria di assiemi.

## Sequenza

1. **v0.2 / P0:** convenzioni, datum, tubi, import, build e catalogo.
2. **v0.3 / P1:** forcella/cockpit, carro e ruote; poi sterzo, interferenze e accessori Albarda. Gli harness accompagnano questo percorso.
3. **v0.4 / P2:** trasmissione, massa/BOM, fit, tavole e interfaccia.
4. **Future / P3:** topologie speciali, personalizzazione e moduli avanzati.

Le priorità sono scelte BikeCraft. Le 73 voci qui sotto sono raggruppamenti funzionali, non 73 implementazioni già esistenti.

| Issue | Priorità | Dipendenze | Stato |
|---|---|---|---|
| [BC-001 — Convenzioni geometriche e CI riproducibile](https://github.com/SebastianMalara/BikeCraft/issues/1) | P0 | — | Integrata (#23) |
| [BC-002 — Datum e posizionamento orientato dei componenti](https://github.com/SebastianMalara/BikeCraft/issues/2) | P0 | BC-001 | Integrata (#23) |
| [BC-003 — Tubazioni reali: butting, curve e sezioni](https://github.com/SebastianMalara/BikeCraft/issues/3) | P0 | BC-001 | Validazione analitica dei tre tubi principali planari, manicotti e ponticelli nei casi documentati. Validità generale dei loft CAD e percorsi fuori piano ancora aperti. |
| [BC-004 — CSV import and versioned specifications](https://github.com/SebastianMalara/BikeCraft/issues/4) | P0 | BC-001 | Integrata, issue chiusa |
| [BC-005 — Build SolidCraft affidabili e artefatti riproducibili](https://github.com/SebastianMalara/BikeCraft/issues/5) | P0 | BC-001 | Implementata: job, revisioni isolate, identità native ed export verificati |
| [BC-006 — Catalogo curato e import di asset autorizzati](https://github.com/SebastianMalara/BikeCraft/issues/6) | P0 | BC-001, BC-002 | Consegna tecnica chiusa. Copertura di altre famiglie e asset commerciali nel [follow-up #114](https://github.com/SebastianMalara/BikeCraft/issues/114). |
| [BC-007 — Forcella, headset e cockpit del caso Albarda](https://github.com/SebastianMalara/BikeCraft/issues/7) | P1 | BC-002, BC-006 | Primo assieme generico implementato, copertura parziale |
| [BC-008 — Carro, yoke e forcellini con interfacce reali](https://github.com/SebastianMalara/BikeCraft/issues/8) | P1 | BC-002, BC-003, BC-006 | Parziale: carro e forcellini generici opzionali verificati nel perimetro documentato; yoke e standard aperti |
| [BC-009 — Ruote, pneumatici e assetto a terra](https://github.com/SebastianMalara/BikeCraft/issues/9) | P1 | BC-001, BC-002 | Integrata con #46, issue chiusa |
| [BC-010 — Assieme cinematico e interferenze durante lo sterzo](https://github.com/SebastianMalara/BikeCraft/issues/10) | P1 | BC-005, BC-007, BC-008, BC-009 | Pianificata |
| [BC-011 — Cage, borse, cavi e attacchi accessori](https://github.com/SebastianMalara/BikeCraft/issues/11) | P1 | BC-010 | Parziale. [Boss, gabbie e borracce](../specs/accessory-mounts.md) |
| [BC-012 — Modalità di controllo della geometria e metriche](https://github.com/SebastianMalara/BikeCraft/issues/12) | P1 | BC-001, BC-007, BC-009 | Verificata: modi telaio e componenti, blocchi, gap e variazioni delle quote calcolate |
| [BC-013 — Sgolature, tagli e preparazione del telaio](https://github.com/SebastianMalara/BikeCraft/issues/13) | P1 | BC-003, BC-005, BC-008 | Pianificata |
| [BC-014 — Trasmissione, freni e interfacce funzionali](https://github.com/SebastianMalara/BikeCraft/issues/14) | P2 | BC-002, BC-008, BC-009 | Parziale: trasmissione generica e rapporti; freni/clearance aperti |
| [BC-015 — Distinta, massa e baricentro con incertezza](https://github.com/SebastianMalara/BikeCraft/issues/15) | P2 | BC-003, BC-006, BC-008 | Inventario, baricentro, reazioni statiche con limiti degli appoggi e report di revisione |
| [BC-016 — Posizione rider e fit assistito](https://github.com/SebastianMalara/BikeCraft/issues/16) | P2 | BC-007, BC-012 | Verificata e chiusa. Fit con schemi versionati, quote sella, dropper e manichino sagittale |
| [BC-017 — Tavole, confronti ed export di progetto](https://github.com/SebastianMalara/BikeCraft/issues/17) | P2 | BC-005, BC-012, BC-013 | Verificata: tavole, confronti, foto calibrata, animazioni ed export |
| [BC-018 — Interfaccia moderna per configurazione e revisione](https://github.com/SebastianMalara/BikeCraft/issues/18) | P2 | BC-005, BC-010 | Parziale: Studio, cronologia e job; viste 3D/sezioni aperte |
| [BC-019 — Harness agenti: proposta, verifica e curatela](https://github.com/SebastianMalara/BikeCraft/issues/19) | P1 | BC-001, BC-002, BC-004, BC-005 | Tre task MCP con verifiche geometriche e rapporto archiviabile |
| [BC-020 — Telai speciali, cargo, tandem ed elettriche](https://github.com/SebastianMalara/BikeCraft/issues/20) | P3 | BC-012, BC-014 | Pianificata |
| [BC-021 — Personalizzazione, distribuzione e archivio condiviso](https://github.com/SebastianMalara/BikeCraft/issues/21) | P3 | BC-018 | Pianificata |
| [BC-022 — Analisi avanzate, regole e postprocessor CNC](https://github.com/SebastianMalara/BikeCraft/issues/22) | P3 | BC-003, BC-013, BC-015 | Pianificata |
| BC-023 — UI themes beyond light and dark (no GitHub issue yet) | P3 | BC-018 | Planned (after the egui UI ships light and dark, Q89) |

## Ergonomia e qualità visiva di Studio

- [#68 · Revisione ergonomica e usabilità](https://github.com/SebastianMalara/BikeCraft/issues/68). Percorsi per attività, rientro al campo dal disegno e recupero da validazione. [Prove prima e dopo](../specs/studio-ux.md#navigazione-per-attività-e-recupero).
- [#69 · Wow-ification della GUI](https://github.com/SebastianMalara/BikeCraft/issues/69). Definire la qualità visiva del canvas e dell’interfaccia, con confronto prima e dopo, leggibilità e prove di prestazione.

Entrambe fanno capo a [BC-018](https://github.com/SebastianMalara/BikeCraft/issues/18).

## Localizzazione di Studio

L’inglese ha la priorità P0 e introduce l’infrastruttura comune. Le lingue successive seguono l’ordine indicato.

1. [#106 · Inglese](https://github.com/SebastianMalara/BikeCraft/issues/106)
2. [#107 · Tedesco](https://github.com/SebastianMalara/BikeCraft/issues/107)
3. [#108 · Spagnolo](https://github.com/SebastianMalara/BikeCraft/issues/108)
4. [#109 · Francese](https://github.com/SebastianMalara/BikeCraft/issues/109)
5. [#110 · Portoghese](https://github.com/SebastianMalara/BikeCraft/issues/110)

## Percorso architetturale Rust / WebAssembly

Direzione approvata il 6 novembre 2026; le attività seguenti avanzano per incrementi verificati. La [specifica bikecraft-core](../specs/bikecraft-core.md) definisce un nucleo condiviso per Studio, CLI e MCP, con SolidCraft come backend CAD. Queste attività accompagnano le tappe funzionali senza sostituirle o dichiarare nuova copertura.

| Issue | Dipendenze | Stato |
| --- | --- | --- |
| [Epic #33 — bikecraft-core](https://github.com/SebastianMalara/BikeCraft/issues/33) | #34–#38 | In corso |
| [CORE-01 / #34 — Contratto e baseline](https://github.com/SebastianMalara/BikeCraft/issues/34) | Capacità già integrate | Integrata con #40 |
| [CORE-02 / #35 — Rust nativo](https://github.com/SebastianMalara/BikeCraft/issues/35) | #34 | Integrata con #41 |
| [CORE-03 / #36 — WASM, Worker e Studio](https://github.com/SebastianMalara/BikeCraft/issues/36) | #34, #35 | Integrata con [#42](https://github.com/SebastianMalara/BikeCraft/pull/42) |
| [CORE-04 / #37 — SolidCraft, CLI e MCP](https://github.com/SebastianMalara/BikeCraft/issues/37) | #34, #35; integrazione con #36 | Integrata con [PR #43](https://github.com/SebastianMalara/BikeCraft/pull/43) |
| [CORE-05 / #38 — Adozione e distribuzione](https://github.com/SebastianMalara/BikeCraft/issues/38) | #36, #37 | Pianificata |

Il passaggio al nuovo motore richiede parità, compatibilità dei JSON, prove CAD e UX-SOP. Python resta disponibile durante la transizione e viene dismesso come solver solo dopo le prove del relativo ambito.

## Dettaglio funzionale

### BC-001 — Convenzioni geometriche e CI riproducibile (P0)

- Coordinate, unità e semantica degli angoli esplicite
- Test Python e MCP senza dipendere dal CAD installato; integrazione CAD opt-in
- Dati sconosciuti distinti dai valori verificati

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/1)

### BC-002 — Datum e posizionamento orientato dei componenti (P0)

- Riferimenti BB, tubo sterzo, asse posteriore e reggisella
- Trasformazioni rigide locale→telaio e accoppiamento di datum
- Contratti tipizzati esposti via MCP

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/2)

### BC-003 — Tubazioni reali: butting, curve e sezioni (P0)

- Profili circolari, ovali, conici, aero e rettangolari
- Butting tagliato senza scala; tubi orientati e scarti
- Curve multiple, continuità, raggi, sleeve, offset e ponticelli

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/3)

### BC-004 — CSV import and versioned specifications (P0)

- CSV singolo e multi-modello; input e quote derivate
- Mapping salvabili, unità, campi mancanti e conflitti
- Versioni dello schema, migrazioni e confronto fra spec

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/4)

### BC-005 — Build SolidCraft affidabili e artefatti riproducibili (P0)

- Manifest, versioni del backend e impronte degli input
- Job isolati, timeout, cancellazione e ripresa
- Identità stabili di corpi e feature, aggiornamenti e export

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/5)

### BC-006 — Catalogo curato e import di asset autorizzati (P0)

- Librerie standard/custom per tutte le famiglie
- Provenienza per quota, revisioni e conflitti
- Licenza, hash, unità e datum degli STEP del produttore

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/6)

### BC-007 — Forcella, headset e cockpit del caso Albarda (P1)

- Forcella blade e offset; sterzo e stack headset
- Stem reversibile/quill/integrato, spacer e taglio cannotto
- Manubri flat/drop/flared/aero, leve e cross-top

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/7)

### BC-008 — Carro, yoke e forcellini con interfacce reali (P1)

- Yoke mono/bilaterali e quota di avanzamento
- OLD distinto dalle superfici di riferimento dei forcellini
- Slider/track, UDH/T-type, attacchi foderi e freno
- Foderi curvi, wishbone, loop e scarichi

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/8)

### BC-009 — Ruote, pneumatici e assetto a terra (P1)

- BSD, larghezza/altezza pneumatico, profili e mozzi
- Raggi ruota differenti e contatti a terra
- Quote BB, standover, trail e front/rear center

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/9)

### BC-010 — Assieme cinematico e interferenze durante lo sterzo (P1)

- Rotazione attorno all’asse sterzo
- Collisioni e distanze minime statiche e campionate
- Toe overlap, corona forcella, tubo obliquo e inclinazione

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/10)

### BC-011 — Cage, borse, cavi e attacchi accessori (P1)

- Boss e cage orientabili, rack e carico
- Borsa comprimibile/envelope e trasparenza
- Passaggi guaine, raggi e guide; parafanghi/pompe/batterie

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/11)

### BC-012 — Modalità di controllo della geometria e metriche (P1)

- Reach/stack, top tube, front center, manubrio e mani
- BB drop/altezza/asse pedale; carro da lunghezza o gap
- Sella XY/altezza, frame lock e quote derivate

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/12)

### BC-013 — Sgolature, tagli e preparazione del telaio (P1)

- Sgolature CAD e lunghezze centro-centro/grezzo/taglio
- Dime PDF/DXF 1:1 interne ed esterne
- Offset, sterzo conico, ponticelli, lugs e posaggi
- Quote per fixture e distinta taglio

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/13)

### BC-014 — Trasmissione, freni e interfacce funzionali (P2)

- Crank, corona/cassetta, deragliatori, chainline e Q-factor
- Catena/cinghia, tensionamento e rapporti
- Disco IS/post/flat e caliper/canti; pedali e tacchette

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/14)

### BC-015 — Distinta, massa e baricentro con incertezza (P2)

- Materiali e densità, massa da CAD o scheda
- BOM con quantità e varianti
- Baricentro bici/carico/rider e distribuzione sugli assi

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/15)

### BC-016 — Posizione rider e fit assistito (P2)

- Manichino parametrico, mani/piedi/sella
- Seatpost, setback, dropper/seatmast e corsa
- Formule fit sostituibili e misure mancanti dichiarate
- Confronto postura/pedalata e ingombri

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/16)

### BC-017 — Tavole, confronti ed export di progetto (P2)

- Quote utente/derivate, annotazioni e tabelle
- PDF/SVG/DXF/CSV/bitmap; export multipli
- Snapshot, differenze, morph/GIF e render
- Foto calibrate, cartigli e scala

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/17)

### BC-018 — Interfaccia moderna per configurazione e revisione (P2)

- Editor spec e catalogo con ricerca
- Viewport 3D, sezioni e viste ausiliarie
- Timeline differenze e scelta delle assunzioni
- Template e salvataggio locale

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/18)

### BC-019 — Harness agenti: proposta, verifica e curatela (P1)

- Strumenti di dominio, diff e spiegazioni
- Harness separati per ricerca, generazione e verifica
- Contesto progetto persistente e fonti trattate come dati

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/19)

### BC-020 — Telai speciali, cargo, tandem ed elettriche (P3)

- Tubi aggiuntivi/rimossi, mixte, step-through, beam
- Bakfiets con due assi sterzo e carico
- Tandem, trasmissioni miste e gearbox
- Motori centrali, supporti e batterie

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/20)

### BC-021 — Personalizzazione, distribuzione e archivio condiviso (P3)

- Vernici, palette, decal e loghi autorizzati
- Lingue, preferenze, multi-monitor e template UI
- Archivio progetti, permessi, ricerca e condivisione
- Installer e aggiornamenti

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/21)

### BC-022 — Analisi avanzate, regole e postprocessor CNC (P3)

- Regole geometriche UCI/ISO versionate
- Analisi strutturale validata e surrogati AI
- G-code con compensazione utensile e macchina

[Issue e criteri di accettazione](https://github.com/SebastianMalara/BikeCraft/issues/22)

### BC-023 — UI themes beyond light and dark (P3)

Recorded 9 December 2026 from decision Q89 ([UI plan](ui-solidcraft-style.md)): the new egui UI starts with light and dark following the system plus an accent colour; richer themes come later.

- More built-in themes, including high contrast and colour-vision variants
- Custom accent colours and user theme files (import and export)
- Per-user viewport and drawing background choices
- Drawings and exported sheets stay legible in every theme

## Copertura e fonti

La fonte di verità del backlog strutturato è [backlog.json](backlog.json); lo stato operativo aggiornato resta su GitHub.
