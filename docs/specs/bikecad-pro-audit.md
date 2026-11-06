# Audit della copertura di BikeCAD Pro

Verifica del 6 novembre 2026. L’inventario e la roadmap coprono le famiglie principali. La parità per singola operazione resta da verificare.

## Fonti e riscontro

| Evidenza | Esito |
| --- | --- |
| App macOS | BikeCAD Pro **20.1**. Ho letto i menu File, Vista e Aiuto, aperto tutti i **25 pannelli** della barra componenti e altri **6** pannelli, per visualizzazione, quote, fit, vernice, cartiglio e rapporti. Ho ispezionato i controlli esposti e ripristinato il pannello iniziale. I comandi sono stati censiti; gli export, i calcoli e tutte le combinazioni delle sottoschede richiedono prove separate. |
| Guida ufficiale | Dei **241** URL interni distinti nel corpo della [guida](https://www.bikecad.ca/user_guide), **235** corrispondono a voci dell’[inventario FAQ](../research/bikecad-inventory.json). I quattro rimandi operativi mancanti sono elencati qui sotto. Gli altri due rimandano all’introduzione e alla pagina Pro. Il confronto normalizza dominio, percorso, barra finale, query e frammenti. |
| Presentazione Pro | **41 dei 43** URL interni distinti nel corpo della [pagina Pro](https://www.bikecad.ca/bikecadpro) sono nell’inventario. Gli altri due sono download della vecchia versione gratuita. L’inventario preesistente ha **271** link, di cui **27** con approfondimento e **244** censiti per argomento. Questi contatori descrivono le fonti, non la parità funzionale. |
| Versione corrente | La [home](https://bikecad.ca/) indica **24.5**. La copertura successiva alla 20.1 qui deriva dalle note ufficiali. Ho distinto le funzionalità aggiunte dalle correzioni, dai nuovi record di libreria e dagli aggiornamenti di localizzazione. [20.1–20.6](https://www.bikecad.ca/version_20) · [21](https://www.bikecad.ca/version_21) · [22](https://www.bikecad.ca/version_22) · [23](https://www.bikecad.ca/version_23) · [24–24.5](https://bikecad.ca/version_24) |

I rimandi operativi assenti dall’inventario sono [angoli interni e di sgolatura](https://www.bikecad.ca/interior_vs_miter_angles) (BC-013/017), [chiave per l’archivio online](https://www.bikecad.ca/bikecad_pro_key) (BC-021), [font standard](https://www.bikecad.ca/standard_fonts) e [glifi per il disegno](https://www.bikecad.ca/cycling_dingbats) (BC-017/021). Per l’archivio il risultato da verificare è il controllo dell’accesso nel flusso BikeCraft. Per i font e i glifi è la resa coerente nelle tavole esportate.

## Operazioni da rendere esplicite nella roadmap

Le righe distinguono funzioni omesse da casi che avevano già un’issue generica ma nessuna prova dedicata. Sono voci di pianificazione. Lo stato di implementazione e il relativo test vanno aggiornati quando il flusso BikeCraft viene eseguito. Gli ID rimandano al [backlog GitHub](../planning/BACKLOG.md).

| Area e riscontro | Operazioni da tracciare e verifica | Issue |
| --- | --- | --- |
| File e compatibilità, menu 20.1 | Apertura nativa BCAD, apertura tramite trascinamento, file recenti ed export BCAD con valori di menu standardizzati sono operazioni distinte dall’import CSV. Specificare direzione e versioni supportate. Verificare su file esportati con varianti di lingua e controllare il report dei campi persi. | BC-004, BC-018 |
| Template, menu 20.1 | Salvare e applicare separatamente bici intera, geometria, quote, vernice, visibilità, note, rider, fotografia e cartiglio. Applicare un template quote e verificare che il progetto conservi geometria e rider. | BC-021, BC-017, BC-018 |
| Disegni in blocco, menu 20.1 | Distinguere un file PDF con più modelli, un PDF o SVG per modello generato in blocco, e una tabella CSV multi-modello. Verificare quantità, nomi, scale e revisione su una cartella di fixture. | BC-017, BC-004 |
| Quote e tavole, pannello 20.1 e guida | Quote lineari, proiettate e angolari con riferimenti espliciti. Unità doppie, precisione per lunghezze e angoli, etichette, stile delle linee e selezione delle quote per vista. Includere angolo interno e angolo di sgolatura come metriche distinte. | BC-012, BC-013, BC-017 |
| Metadati, pannello 20.1 e guida | Cartiglio con dati del modello e del cliente, impaginazione e import di una tabella CSV. Verificare separatamente campi esportati, scala carta e tabella importata. | BC-017, BC-021 |
| Ispezione, barra e pannello 20.1 | Scala bloccata, zoom e visibilità per parti e viste ausiliarie, livelli di dettaglio e segnalazione delle curve problematiche. Controllare che cambiare vista o visibilità conservi quote e scala impostate. | BC-018, BC-003, BC-010 |
| Ruote, pannello 20.1 | ERD distinto da BSD, offset, quote flange, numero raggi e schema di incrocio. Verificare che ruote con stesso BSD e mozzi o incroci diversi abbiano gli stessi riferimenti per lo pneumatico e geometrie di raggiatura differenti. | BC-009 |
| Forcella e cockpit, pannelli 20.1 e guida | Modellare anche configurazioni mono-stelo e invertite, quote del cannotto e serie sterzo, leve e appoggi aero. Separare quote di posa da quote di contatto. Verificare ruota, stelo, distanziali e riferimenti dei poggiagomiti dopo una modifica. | BC-007, BC-010, BC-016 |
| Trasmissione e freni, pannelli 20.1 | Selezionare catena o cinghia, configurare cassette e corone, lunghezza, chainline e rapporti per cadenza. Separare quote di rotore, supporto e pinza, includendo freni a pattino. Verificare rapporti attesi e attacchi selezionati. | BC-014 |
| Telaio e accessori, pannelli 20.1 | Modellare collarino, accoppiamenti, tubi aggiuntivi, ponticelli e forcellini con proprie quote. Distinguere stazione e orientamento di guide, attacchi, pompa, parafanghi e carico anteriore/posteriore. Verificare almeno un attacco quotato da ciascuna estremità del tubo. | BC-003, BC-008, BC-011, BC-020 |
| Fit, pannello 20.1 e guida | Profili per disciplina, misure antropometriche parziali, stima delle misure mancanti, posizione di mani e tacchette. Anteprima e applicazione delle quote consigliate come azioni distinte. Verificare una stima con provenienza e un’applicazione che modifica soltanto le quote scelte. | BC-016 |
| Presentazione e archivio, menu e pannelli 20.1 | Colori per parte, grafica posizionabile, loghi, stampa, sequenza animata del rider e transizione fra progetti. Separare inoltre preferenze, archivio privato e pubblicazione. Verificare persistenza del tema, fotogrammi esportati e permessi del progetto. | BC-017, BC-021 |

## Differenze documentate dopo la 20.1

| Serie | Voci da conservare come criteri distinti |
| --- | --- |
| **20.5–20.6** | Orientamento indipendente dei portaborraccia e battute per perni passanti, Boost e Super Boost. Registrare i nuovi dropout e yoke come dati di catalogo. BC-011, BC-008 e BC-006. |
| **21–22** | Controllo con front e rear center orizzontali, dettagli guarnitura, G-code per il triangolo principale, larghezza campi e nuovi profili di configurazione. Le note 22 citano nuove quote senza elencarle individualmente. Il dettaglio resta da verificare nella versione aggiornata. BC-012, BC-014, BC-017, BC-021 e BC-022. |
| **23** | Altezza asse pedale come input per la posizione BB, distanza asse posteriore–piantone abbinabile al carro orizzontale, Cx/Cy/Sx/Sy per slider, riferimenti manubrio X/Y, ISCG-05, gearbox e attacchi motore. Verificare anche la selezione di forcelle da disegni produttore e la loro presenza nell’export. BC-006, BC-007, BC-008, BC-011, BC-012, BC-017 e BC-020. |
| **24–24.5** | Tubi rettangolari, disegni produttore per cockpit e reggisella, vista solo pneumatico, extra lunghezza di taglio del cannotto, bulloneria esportata, accoppiamento attacco/distanziali In-Route e attacco dei tubi extra ai foderi. Distinguere nuove funzioni da record UDH/motori aggiornati e aggiungere una prova di riapertura 3D per il cargo. BC-003, BC-005, BC-006, BC-007, BC-008, BC-009, BC-013, BC-016, BC-018 e BC-020. |

Prima di dichiarare una tappa coperta, ogni operazione pertinente deve avere una riga con fonte, versione, issue, input, esito atteso e stato. Le funzioni visibili nella 20.1 e quelle documentate fino alla 24.5 vanno marcate separatamente. Restano da ispezionare la 24.5 in esecuzione, le sottoschede e le configurazioni condizionali, e da verificare i comportamenti che richiedono export, calcoli, configurazione esterna o account.
