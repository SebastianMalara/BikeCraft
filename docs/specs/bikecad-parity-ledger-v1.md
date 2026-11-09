# Misura della parità BikeCAD Pro · perimetro v1

La [copertura funzionale](bikecad-parity-report.md#copertura-funzionale-per-la-roadmap) guida ora la roadmap. Questo registro conserva il perimetro storico delle equivalenze dirette e i relativi riscontri.

Per fissare il traguardo del 30%, questo registro congela **90 operazioni** selezionate prima dell’esito dei test, distribuite su tutte le famiglie funzionali Pro censite nell’[audit](bikecad-pro-audit.md) e nella [matrice](bikecad-coverage.md). L’ambito comprende i flussi documentati fino alla 24.5, inclusi quelli ancora assenti in BikeCraft. È un perimetro di roadmap esplicito, non un inventario certificato di tutte le sottoschede e combinazioni del prodotto. Convenzioni interne, CI, agenti, installer e funzioni proprie di BikeCraft non contano come equivalenza con Pro.

**Criterio:** una riga conta solo con confronto riproducibile contro una versione Pro identificata, input equivalenti, esito osservato e tolleranza o criterio di accettazione dichiarato. L’evidenza può essere numerica o, per un flusso non numerico, una prova operativa su entrambi i prodotti. Un’opzione vista nell’interfaccia, la sola documentazione, l’esistenza della funzione in BikeCraft e il confronto fra i nostri motori non bastano. I casi parziali o senza prova restano nel denominatore, segnati con «—». Un esempio non certifica tutte le configurazioni: il confronto circoscritto è descritto nella riga o nella prova collegata.

**Stato all’8 novembre 2026:** 3/90 confronti verificati (3,3% nel perimetro). Per il 30% servono almeno **27/90**. Questa cifra misura la prova di equivalenza, non il completamento o la percentuale globale di BikeCAD Pro. La [scheda di avanzamento](progress-scorecard.md) resta la misura separata delle capacità BikeCraft. Il denominatore resta fisso per la v1; aggiunte o accorpamenti richiedono nuova versione e motivazione, con il conteggio v1 ancora confrontabile.

**Sessione del 7 novembre 2026.** L’accesso alla finestra di Pro 20.1 è scaduto con il processo ancora in esecuzione. Restano da acquisire nuovi risultati Pro. Il [protocollo di confronto](../research/pro20-comparison.md) contiene le schede numeriche e la sequenza di acquisizione per le 26 operazioni candidate.

**Ripresa della raccolta.** Dopo la riapertura di Pro 20.1 è stato possibile leggere il pannello Ciclista. I tentativi di raggiungere la finestra principale del modello sono scaduti. La verifica delle spec e degli artefatti disponibili ha ritrovato la prova P05 e quote di ingresso utili a preparare altre prove. Le tre operazioni richieste hanno una [prova separata in BikeCraft](../research/pro20-operational.md). Il conteggio diretto resta **1/90**.

**Sessione dell’8 novembre 2026.** P76 e P77 sono verificati in Pro 20.1 e in BikeCraft Studio su un modello stradale. Riapertura nei rispettivi formati e cronologia della modifica dell’angolo sterzo concordano sulle quote osservate. [Criteri, osservazioni e riscontro](../research/pro20-operational.md#confronti-diretti-dell8-novembre-2026).

**Riscontro SVG.** Il [campione ufficiale](../research/pro20-operational.md#riferimenti-nellsvg-di-pro) permette di preparare la misura per P69. È privo della versione Pro e dell’identificazione del modello sorgente. P69 resta in attesa dell’export dal modello di prova in Pro 20.1.

| ID | Famiglia | Operazione | Equivalenza osservata |
|---|---|---|---|
| P01 | BC-003 | Sagomare la sezione dei tubi principali | — |
| P02 | BC-003 | Tagliare un grezzo a spessore variabile | — |
| P03 | BC-003 | Impostare e controllare le pieghe di un tubo | — |
| P04 | BC-003 | Aggiungere sleeve e ponticelli | — |
| P05 | BC-004 | Riprodurre l’interasse da CSV italiano a modello singolo | 20.1 · [fixture e tolleranza](../research/bikecad-csv-validation.md) |
| P06 | BC-004 | Importare CSV di più modelli | — |
| P07 | BC-004 | Aprire un file BCAD nativo | — |
| P08 | BC-004 | Esportare un BCAD con menu standardizzati | — |
| P09 | BC-005 | Esportare il telaio in CAD modificabile | — |
| P10 | BC-005 | Esportare l’assieme e la bulloneria in 3D | — |
| P11 | BC-006 | Salvare e riapplicare una parte standard personale | — |
| P12 | BC-006 | Montare una parte da disegno del produttore | — |
| P13 | BC-006 | Importare e allineare un forcellino STEP | — |
| P14 | BC-007 | Configurare forcella rigida e riferimenti asse/corona | — |
| P15 | BC-007 | Configurare la corsa di una forcella sospesa | — |
| P16 | BC-007 | Configurare serie sterzo e lunghezza cannotto | — |
| P17 | BC-007 | Configurare attacco manubrio e distanziali | — |
| P18 | BC-007 | Configurare manubrio flat o drop | — |
| P19 | BC-007 | Posizionare leve e appoggi aero | — |
| P20 | BC-008 | Configurare foderi curvi e sezioni | — |
| P21 | BC-008 | Configurare yoke e dimples | — |
| P22 | BC-008 | Scegliere forcellini e riferimenti mozzo | — |
| P23 | BC-008 | Regolare uno slider con telaio libero o bloccato | — |
| P24 | BC-009 | Configurare cerchio e ingombro pneumatico | — |
| P25 | BC-009 | Configurare flange e raggiatura | — |
| P26 | BC-009 | Calcolare assetto e quote a terra con ruote diverse | — |
| P27 | BC-010 | Ruotare l’avantreno intorno all’asse sterzo | — |
| P28 | BC-010 | Verificare toe overlap in movimento | — |
| P29 | BC-010 | Verificare corona forcella e tubo obliquo | — |
| P30 | BC-010 | Analizzare inclinazione e luce da terra | — |
| P31 | BC-011 | Montare boss, portaborracce e gabbia | — |
| P32 | BC-011 | Montare parafanghi, pompa e portapacchi | — |
| P33 | BC-011 | Posizionare guide e percorsi cavi | — |
| P34 | BC-011 | Verificare ingombri di borse e carichi | — |
| P35 | BC-012 | Pilotare l’avantreno con reach e stack | — |
| P36 | BC-012 | Pilotare con orizzontale effettivo e angolo | — |
| P37 | BC-012 | Pilotare con front center e lunghezza sterzo | — |
| P38 | BC-012 | Pilotare da coordinate manubrio dal BB | — |
| P39 | BC-012 | Pilotare con distanze sella–manubrio e BB–manubrio | — |
| P40 | BC-012 | Pilotare con distanza e angolo BB–mani | — |
| P41 | BC-012 | Pilotare il BB con drop o altezza da terra | — |
| P42 | BC-012 | Pilotare il BB con altezza asse pedale | — |
| P43 | BC-012 | Pilotare il carro dalla sua lunghezza | — |
| P44 | BC-012 | Pilotare il carro dal gap al piantone curvo | — |
| P45 | BC-012 | Pilotare con altezza sella e angolo | — |
| P46 | BC-012 | Pilotare con coordinate della sella | — |
| P47 | BC-012 | Pilotare con coordinate del morsetto | — |
| P48 | BC-012 | Cambiare il riferimento della sella | — |
| P49 | BC-012 | Bloccare il telaio durante una modifica di componenti | — |
| P50 | BC-013 | Calcolare sgolature fra tubi e quote di taglio | — |
| P51 | BC-013 | Generare dime di sgolatura in scala 1:1 | — |
| P52 | BC-013 | Produrre quote per dima e attrezzaggio | — |
| P53 | BC-014 | Configurare pedivelle, Q-factor e chainline | — |
| P54 | BC-014 | Configurare corone e cassetta e calcolare rapporti | — |
| P55 | BC-014 | Configurare i deragliatori | — |
| P56 | BC-014 | Calcolare lunghezza di catena o cinghia | — |
| P57 | BC-014 | Configurare freni a disco con interfaccia | — |
| P58 | BC-014 | Configurare freni a pattino | — |
| P59 | BC-014 | Configurare pedali e tacchette | — |
| P60 | BC-015 | Calcolare distinta e massa da dati o materiali | — |
| P61 | BC-015 | Calcolare baricentro e carichi sugli assi | — |
| P62 | BC-016 | Montare e regolare sella e reggisella | — |
| P63 | BC-016 | Impostare corsa e posa di un telescopico | — |
| P64 | BC-016 | Configurare manichino e appoggi | — |
| P65 | BC-016 | Calcolare e applicare quote del Fit Advisor | — |
| P66 | BC-016 | Confrontare postura o pedalata | — |
| P67 | BC-017 | Creare quote e annotazioni da datum | — |
| P68 | BC-017 | Impostare cartiglio, scala e unità | — |
| P69 | BC-017 | Esportare SVG | — |
| P70 | BC-017 | Esportare PDF con uno o più modelli | — |
| P71 | BC-017 | Esportare bitmap | — |
| P72 | BC-017 | Esportare disegni in blocco | — |
| P73 | BC-017 | Esportare tabella di costruzione CSV | — |
| P74 | BC-017 | Confrontare con snapshot o fotografia calibrata | — |
| P75 | BC-017 | Generare morph o GIF | — |
| P76 | BC-018 | Aprire, salvare e riaprire un progetto | 20.1 · [salvataggio e riapertura](../research/pro20-operational.md#confronti-diretti-dell8-novembre-2026) |
| P77 | BC-018 | Annullare e ripetere una modifica | 20.1 · [modifica dell’angolo sterzo](../research/pro20-operational.md#confronti-diretti-dell8-novembre-2026) |
| P78 | BC-018 | Regolare zoom e bloccare scala | — |
| P79 | BC-018 | Configurare la visibilità per parte | — |
| P80 | BC-018 | Ispezionare foderi in vista ausiliaria | — |
| P81 | BC-020 | Aggiungere o rimuovere tubi per topologie speciali | — |
| P82 | BC-020 | Progettare cargo con cinematica dedicata | — |
| P83 | BC-020 | Progettare tandem | — |
| P84 | BC-020 | Configurare gearbox, motore e batteria | — |
| P85 | BC-021 | Applicare colori, decal e loghi | — |
| P86 | BC-021 | Salvare e riapplicare template separati | — |
| P87 | BC-021 | Impostare lingua, font e preferenze | — |
| P88 | BC-021 | Pubblicare o riaprire progetti dall’archivio | — |
| P89 | BC-022 | Controllare regole geometriche UCI | — |
| P90 | BC-022 | Produrre G-code per lavorare i tubi | — |
