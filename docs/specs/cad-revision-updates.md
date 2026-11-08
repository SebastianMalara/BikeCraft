# Aggiornare una revisione CAD

BC-005 aggiunge un percorso per aggiornare il modello nativo di un job già verificato. La nuova revisione conserva una copia privata della sorgente: non sovrascrive il file precedente e non confonde aggiornamento e generazione da zero. È una capacità del backend BikeCraft, non una nuova equivalenza numerica con BikeCAD.

## Contratto e provenienza

`BuildJobs.start(document, idempotency_key=None, source_job_id=None)` avvia una nuova build oppure, con `source_job_id`, un aggiornamento. CLI, MCP e Studio espongono la stessa scelta. Il documento nuovo rimane la fonte delle quote; il job sorgente fornisce storia e riferimenti nativi.

La sorgente deve essere completa, verificata e compatibile con core, generatori, catalogo, adapter e backend della revisione richiesta. Si controllano manifest, documento, artefatti e mappa delle identità. Il job copia la sorgente nella propria directory e fissa le impronte della copia. Una modifica successiva al file originale non modifica questa copia. Il retry usa la medesima sorgente congelata; la chiave di idempotenza identifica anche la sorgente, non soltanto il documento di destinazione.

I job precedenti senza mappa delle identità restano consultabili e scaricabili secondo il loro manifest. Non sono sorgenti aggiornabili: occorre scegliere esplicitamente una nuova generazione. Una sorgente danneggiata o incompatibile non produce un ripiego silenzioso su una build nuova.

I download dell'origine leggono la copia privata del job figlio. Se il job originale viene danneggiato e ripetuto, la revisione figlia continua a identificare e scaricare la sorgente precedente. Anche le capacità HTTP dei risultati sono vincolate a tentativo e manifest: un vecchio URL non viene riassegnato a un nuovo tentativo. Una richiesta identica già ammessa restituisce il medesimo job figlio e la sua copia congelata.

## Cosa significa conservare un'identità

La mappa associa chiavi semantiche ai numeri delle feature realmente presenti nel documento nativo, agli sketch e alle entità dello sketch. Per i corpi si verifica l'associazione fra nome semantico e feature produttrice. Il backend non espone qui una prova di UUID persistente del corpo; nomi uguali, soli ingombri o uno STEP equivalente non bastano a dimostrare continuità della storia nativa.

Un aggiornamento modifica feature e sketch della copia aperta. Dopo il salvataggio e la riapertura si confrontano nuovamente le identità, oltre alla geometria. Gli ID delle entità interne di uno sketch possono cambiare e devono essere rimappati; ciò non implica automaticamente la sostituzione della feature che lo contiene.

Il rapporto distingue elementi **conservati**, **aggiunti**, **rimossi** e **sostituiti**. Un cambiamento strutturale può richiedere la sostituzione di una parte e delle sue dipendenze; il rapporto deve dichiararlo e verificare i nuovi identificatori. Le liste di corone e pignoni usano slot indicizzati: quando un riordino o un cambio della lista rende ambigua l'identità fisica, non si attribuisce continuità sulla sola coincidenza dell'indice.

Il rilevamento del riordino riconosce elementi invariati spostati e cambi di quantità. Se tutte le righe vengono contemporaneamente modificate e riordinate, non può ricostruire la loro identità fisica: la continuità eventualmente riportata riguarda gli slot e le feature native, non i componenti fisici.

## Verifica dell'aggiornamento

Le prove richieste coprono tutte le famiglie già modellate: telaio con profili di rivoluzione e tubi curvi, ruote, forcella/cockpit, sella con sezioni e loft, reggisella e trasmissione. Per ciascuna si controllano cambi dimensionali e, ove presenti, cambi di struttura. Fra i casi di confine: cambio del numero di stazioni nel taglio del butting, carro tubolare/yoke di studio, manubrio flat/drop, dropper a completa compressione, quantità e ordine di corone/pignoni.

La pubblicazione richiede feature sane, sketch vincolati, corpi chiusi e le verifiche analitiche già usate nelle build nuove. Si salvano e riaprono nativo e STEP; il rapporto delle identità viene verificato sulla riapertura nativa. Sorgente e risultato sono legati ai rispettivi documenti e manifest. Un fallimento, un annullamento o un timeout non pubblicano un risultato valido e non alterano gli artefatti sorgente.

Per i foderi alti dritti di sezione circolare costante, uno scarto di volume alla riapertura STEP può attivare una verifica geometrica. BikeCraft confronta assi, raggi, estremità piane e bordi circolari completi del singolo solido chiuso. Calcola il volume da quelle misure e registra in `validation.json` sia la verifica analitica sia i volumi riportati dal kernel. Il limite di scarto relativo resta 0,1%. I foderi personalizzati e lavorati seguono i propri controlli di riapertura.

## UX

Il primo percorso resta «Genera 3D». Con una generazione verificata associata al progetto, «Aggiorna 3D» mostra la revisione sorgente e permette di scegliere l'aggiornamento oppure una generazione da zero. Si applica la [UX-SOP](studio-ux.md): dettagli su richiesta, focus e tastiera, errori recuperabili, annulla/ripeti del job e separazione tra documento in modifica e revisione esportata. Il rapporto presenta la continuità effettiva; le copie precedenti restano raggiungibili. Aprire un progetto diverso non gli attribuisce automaticamente la sorgente del progetto precedente.

Questo documento descrive il contratto dell'incremento. Gli esiti effettivamente provati e i limiti residui sono registrati nel [parity report](bikecad-parity-report.md) e nella PR, senza estendere una prova di un singolo primitivo all'intero assieme.

## Confronto documentale BikeCAD

La guida BikeCAD descrive l’export verso FreeCAD come uno script Python, con quote costruttive aggiuntive richieste nel dialogo. Per i forcellini distingue estrusioni parametriche e importazione di file STEP associati. Queste fonti non dimostrano che il presente aggiornamento SolidCraft conservi identità o geometrie equivalenti a quelle di BikeCAD: tale confronto non è stato eseguito. [Export FreeCAD](https://www.bikecad.ca/freecad_export) · [Forcellini in FreeCAD](https://www.bikecad.ca/dropouts_in_freecad), consultati il 6 novembre 2026.

## Prove ripetibili nel repository

- `tests/test_cad_updates.py`: edit ripetuti, butting, carro e piantone, ruote/cockpit, sella/dropper e trasmissione; errore reale del backend e sorgente invariata.
- `tests/test_cad_revision_acceptance.py`: due revisioni realmente concorrenti, lettura del file nativo in un’altra sessione, confronto identità e isolamento delle copie in caso di corruzione.
- `tests/test_revision_jobs.py`: ammissione/integrità, idempotenza, compatibilità dei job precedenti, risultati tardivi, annullamento dopo l’avvio del CAD e retry sulla stessa sorgente.
- `scripts/studio_ux_smoke.cjs`: scelta aggiornamento/nuovo, focus, origine, errore/recupero, retry di trasporto, riapertura, progetto diverso con stesso nome e vecchio formato non aggiornabile. Le build qui sono simulate; le prove native separate non lo sono.

Le integrazioni CAD richiedono `BIKECRAFT_INTEGRATION=1` e SolidCraft installato. Il [parity report](bikecad-parity-report.md) registra i risultati della suite completa e della prova reale browser→HTTP→CAD, distinguendoli dagli scenari di trasporto simulati.
