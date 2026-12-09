# BikeCraft Studio Online — verifica per 1.0

Verifica del 24 novembre 2026. La base di rilascio e il sito pubblico sono due build diverse. Il sito supera il controllo di integrità della propria build. Il titolare deve ancora completare l’informativa. I risultati seguenti riguardano la base e le correzioni indicate, prima dell’integrazione della nuova interfaccia.

## Base e gate locale

`release/1.0`, `origin/main` e il worktree pulito partivano da `8e2760f5b664d45c89bb9a29b55439f26b15834e`, albero `7741bfc28f3ceb3a8cd307f1fd587b86ddcbba0d`. MacBook Pro M1 Pro, 16 GiB, Darwin 25.6.0 arm64. Rust/Clippy 1.93.0, target `wasm32-unknown-unknown`, wasm-bindgen 0.2.106, Python 3.11.13 e 3.12.13 con pytest 9.2.0, Node 22.23.4, Playwright 1.62.1, Chromium 151.0.7922.34, Wrangler 4.86.0. Porta Studio 29773, percorsi di Python, Playwright e wasm-bindgen espliciti. Altri lavori compilavano sulla stessa macchina. Durate di parete, cache Cargo inizialmente vuota nel worktree.

| Prova | Commit | Durata | Esito |
| --- | --- | ---: | --- |
| `./scripts/verify-local.sh` | `8e2760f` | 171,40 s | Rosso. Formattazione passata, Clippy ha fermato il gate prima dei test. |
| `scripts/release_online.py --no-deploy --expect-commit 8e2760f` | `8e2760f` | 944,62 s | Rosso allo smoke della guida. Build nativa 4 min 45 s, WASM 8 min 44 s da cache fredda. |
| Stesso comando ripetuto, cache calda | `8e2760f` | 127,69 s | Verde. 39 test Python, quattro smoke browser, 405 risposte in parità, controlli hash e dry run locale di Wrangler. |
| `--no-deploy` con le correzioni | `25f212e` | 743,68 / 229,38 / 111,36 s | Due arresti nello smoke guida, poi verde con il medesimo build ID `da1a4a7e3fa1b87f6d8a`, 39 test, quattro smoke browser, 405 confronti e dry run. |
| `./scripts/verify-local.sh` dopo le correzioni | `25f212e` | 3.865,73 s (64 min 26 s) | Clippy, 76 test Rust, build nativa e WASM, suite Python e benchmark verdi. Arresto nello smoke Studio UX. Il gate non ha prodotto `PASSED`. |
| Ripetizione diagnostica delle 32 prove della fase browser | `25f212e` | 1.891,01 s (31 min 31 s) | 29 verdi, 3 rosse. Stessi comandi e stesso ordine di `verify_browser`, con prosecuzione dopo ciascun errore e nuovo server. |

**P0 · difetto del sorgente.** Con `cargo clippy --workspace --all-targets --locked -- -D warnings` il log della base riporta sei errori. In `brakes.rs:455` compare «called `unwrap` on `blade` after checking its variant with `is_some`». In `longtail.rs:382,385,389,398` compaiono quattro `needless_borrow`. In `tandem.rs:30` compare «this function has too many arguments (8/7)». Il commit `3859934` usa il pattern `Some(blade)`, passa il riferimento esistente e raggruppa nome del membro e indice della sua estremità. Le soglie e i calcoli restano quelli della base.

**Prova fragile.** La prima esecuzione di `--no-deploy` sulla base ha superato 39 test Python e tre smoke browser, poi `static_guide_smoke.cjs:227` ha riportato «page.waitForFunction: Timeout 5000ms exceeded» durante il ritorno a `scrollY === 0` per la schermata. Carico concorrente elevato. Sullo stesso bundle lo smoke isolato è passato in 41,76 s, compresi navigazione da tastiera, ancore, privacy e reflow.

Sul ramo corretto lo stesso smoke è scaduto alle righe 227 e 209 (posizione finale dell’ancora Trasmissione). In un tentativo supplementare con carico di sistema oltre 500, lo smoke isolato è scaduto all’apertura di Aiuto dopo 30 s. Il comando completo è poi passato senza modifiche al codice, ai timeout o al bundle. Gli hash e la parità sono stati verificati anche separatamente. Le durate dei retry includono la contesa dei lock Cargo.

**Copertura dopo la correzione Clippy.** Python 3.11 ha completato 2.303 test con 337 skip in 1.341,81 s. Python 3.12 con integrazione Rust attiva ha completato 2.426 test con 214 skip in 787,16 s. Entrambe le suite riportano anche 14 sottotest passati. Nel seguito diagnostico la parità WASM è passata su 946 casi e 297 anteprime.

| Prova rossa nel gate o nella ripetizione browser | Classificazione ed evidenza |
| --- | --- |
| `studio-ux` | P1, prova fragile sotto carico. Prima esecuzione: `closeOpenPanels:659, locator.click: Timeout 30000ms`. La palette era visibile e stabile. Seconda esecuzione: `waitUntilReady(gapPage):13006, Timeout 30000ms` all’apertura di uno scenario diverso. Le stesse funzioni `exerciseRearWheelGap` e `exerciseLaunchers` sono passate in un browser nuovo (17,39 s, launcher a 1366, 390 e 720 px). Lo script completo conserva diverse pagine fino alla fine. Per il gate finale ripetere l’intera suite con risorse disponibili e chiudere le pagine al termine dei rispettivi casi se la fragilità persiste. |
| `detached-drawing` | P1, prova fragile con due schede nello stesso contesto. Due esecuzioni hanno dato `startStudio(first):148, page.goto: Timeout 30000ms`. In una copia diagnostica, creando la seconda scheda subito dopo l’avvio della prima, tutte le asserzioni originali su isolamento, aggiornamento e riapertura sono passate in 14,48 s. Applicare questo ordine al runner del gate finale. |
| `worker-recovery` | P1, prova non allineata all’interfaccia. Due ripetizioni hanno superato startup 404 e mismatch, poi `revisionAndInterruption:173, locator.fill: element is not visible`. Il test tenta di compilare `#field-reach` mentre Geometria telaio è chiuso. Aprire la palette prima della modifica e richiuderla prima di trascinare una maniglia coperta. Il normale smoke del bundle verifica già la modifica e la riapertura di una quota attraverso l’interfaccia. In una copia diagnostica con queste azioni, tutti e otto gli scenari hanno superato le asserzioni in 14,65 s. Una ripetizione intermedia era scaduta dopo 30 s nell’attesa del messaggio di errore inglese. Le copie diagnostiche non fanno parte della suite versionata. |

Per la decisione di rilascio il gate generale resta rosso. Gli esiti diagnostici individuano i casi da riallineare sulla Studio integrata. L’ultima verifica completa del solo bundle online è verde sul commit `25f212e`.

Per ripetere la misura usare lo stesso ordine delle prove, con `BIKECRAFT_PY311`, `BIKECRAFT_PY312`, `BIKECRAFT_WASM_BINDGEN` e `NODE_PATH` della toolchain verificata. Registrare se la cache degli artefatti Cargo è fredda e se ci sono altri compilatori in esecuzione. I log di questa verifica sono nel worktree sotto `build/local-verification/8e2760f5b664.b5CiEd/`, `build/local-verification/25f212e5bbf3.OLZk7Y/` e `build/readiness/` (tracce CDP, misure per navigazione e log dei retry). Il gate CAD SolidCraft opt-in è separato dalla verifica standard. [Procedura del gate](../planning/LOCAL-VERIFICATION.md)

## Ripetizione locale sulla barra a 18 schede

Sul ramo integrato fino a `8ff1ba8`, i tre runner segnalati sopra hanno superato le verifiche con le asserzioni di geometria, persistenza e isolamento attive.

| Runner | Percorso verificato |
| --- | --- |
| `studio_ux_smoke.cjs` | Suite completa su desktop, mobile 390 px e reflow 720 px. I percorsi di costruzione aprono la scheda Tubi o Foderi e i dettagli richiesti. Il runner chiude le pagine al termine del relativo scenario. |
| `studio_detached_drawing_smoke.cjs` | Due progetti nello stesso contesto browser. Ogni azione da tastiera porta davanti la finestra interessata. Sono passati aggiornamento della vista, isolamento dei progetti, navigazione, blocco del popup e riapertura, anche su mobile. |
| `studio_worker_recovery.cjs` | Otto scenari, inclusi avvio con risorsa mancante, interruzione durante la modifica e ripresa offline. Lo smoke usa le schede Dimensioni primarie e Reggisella. Passata anche la prova separata a zoom reale 200%. |

I tre smoke delle schede sono passati su entrambe le edizioni a 1366, 390 e 1650 px. Il confronto tra Online e Self-hosted ha restituito 405 risposte identiche. L’audit automatico ha rilevato zero violazioni in 58 stati. Questa ripetizione copre Studio e il bundle locale. L’esito storico di `verify-local.sh` e le verifiche sul sito pubblico restano riferiti alle build indicate nelle rispettive sezioni.

## Sito pubblicato — integro e arretrato

Il 24 novembre il sito serviva il commit `515c229b915adf15078690bfd555a5e7c3adae9b`, creato il 16 novembre alle 16:53:42 UTC, build `9dd8d991585e6cff420d`. È un antenato della base, con 62 commit di differenza (`git rev-list --count 515c229..8e2760f`). [Versione pubblica](https://bikecraft-online.jebysblog.workers.dev/version.json)

- **P0 per la pubblicazione 1.0.** Confrontare il manifest della candidata e il sito dopo il rilascio. Con il manifest locale di `8e2760f`, `--live-only` è rosso come previsto dopo 61,99 s: «version.json does not show build e4c63d1aded461c5592c (last status 200)». La risposta indica il disallineamento della versione.
- **Integrità della versione in servizio, verificata.** Il comando `scripts/release_online.py --live-only` della base ha passato in 52,72 s usando, in una copia isolata, il manifest conservato localmente dalla pubblicazione di `515c229`. Home 200 con i sette header attesi, SHA-256 dei due WASM identici al riferimento indipendente e MIME `application/wasm`, 404 per `/_headers` e `/api/project`, redirect privacy 307 con lingua conservata. Lo smoke ha completato wizard, JSON, archivio, import e studi, senza richieste browser ad altri domini o ad API di rete.
- La verifica ha usato richieste pubbliche in sola lettura. L’unico passaggio di packaging Wrangler del flusso di rilascio locale è il dry run.

## Privacy — P0 risolta, testo 1.0 approvato

La configurazione inclusa dichiara `policy.status: "draft"`. Il comando di rilascio consente questa scelta e la riporta. Il 25 novembre 2026 il titolare ha approvato il testo 1.0 per i visitatori, con le note per chi prepara il sito riservate alla bozza. [Configurazione](../../src/bikecraft/studio_assets/privacy-config.json) · [Procedura](privacy.md)

### Proposta per BikeCraft Online · 24 novembre 2026

La [proposta JSON](privacy-config.proposta.json) riguarda `bikecraft-online.jebysblog.workers.dev`. Il titolare ha fornito nome ed email per la pubblicazione. Il modello usato nelle build ordinarie resta la [configurazione provvisoria](../../src/bikecraft/studio_assets/privacy-config.json). I valori contrattuali proposti si riferiscono a un account Cloudflare self-serve standard.

| Campo | Valore proposto | Fonte | Che cosa deve confermare il titolare |
| --- | --- | --- | --- |
| `controller.name` | Sebastian Sergio Malara | Dato comunicato dal titolare | Nome già fornito come persona fisica. |
| `controller.email` | `jebysblog@gmail.com` | Recapito fornito dal titolare per la pubblicazione | Già fornito. |
| `controller.address` | Omesso, facoltativo | Scelta del titolare e [schema BikeCraft](privacy.md#configurazione-di-titolare-e-provider) | Nessun indirizzo da fornire. |
| `controller.pec`, `controller.privacy_contact` | `null` per entrambi | [Pagina privacy](../../src/bikecraft/studio_assets/privacy.html#L164) | Indicarli solo se pertinenti. |
| `hosting.provider` | Cloudflare, Inc. | [Self-Serve Subscription Agreement, «Contact Information»](https://www.cloudflare.com/terms/) | Verificare che l’account che ospita BikeCraft ricada nei termini self-serve standard. |
| `hosting.role` | Responsabile per i dati trattati per conto del titolare, inclusi gli eventuali *Customer Logs*. Titolare autonomo per i trattamenti per finalità proprie descritti nella sua informativa. | [DPA, «Status of the parties»](https://www.cloudflare.com/cloudflare-customer-dpa/) · [Privacy Policy, §§ 2 e 6](https://www.cloudflare.com/privacypolicy/) | Confermare che BikeCraft è pubblicato per conto del titolare indicato. |
| `hosting.server_location` | Rete globale Cloudflare. Gli asset sono distribuiti e serviti da centri dati vicini ai visitatori. Il trattamento può avvenire anche fuori dal SEE. | [Static Assets, «Caching behavior»](https://developers.cloudflare.com/workers/static-assets/#caching-behavior) · [Trasferimenti internazionali](https://www.cloudflare.com/trust-hub/gdpr/) | Confermare eventuali vincoli territoriali contrattuali. Per i log conservati da Cloudflare, controllare separatamente se l’account dispone di un *Customer Metadata Boundary*. [Localizzazione dei log](https://developers.cloudflare.com/workers/observability/logs/workers-logs/#data-location) |
| `hosting.privacy_url` | `https://www.cloudflare.com/privacypolicy/` | [Informativa Cloudflare, «End Users»](https://www.cloudflare.com/privacypolicy/) | Collegamento pubblico già verificato. |
| `hosting.dpa` | `true` proposto. Il § 6.1 incorpora per rinvio il DPA standard per i trattamenti disciplinati. L’adesione ai termini self-serve avviene anche elettronicamente e non richiede una firma separata del DPA standard. | [Accordo self-serve](https://www.cloudflare.com/terms/) · [DPA v6.4 del 3 aprile 2026](https://www.cloudflare.com/cloudflare-customer-dpa/) · [FAQ Cloudflare per i clienti self-serve](https://www.cloudflare.com/trust-hub/gdpr/) | Verificare l’intestazione e i termini applicabili al proprio account. Il valore indica l’accordo incorporato, senza attestare una firma individuale. |
| `hosting.logs_enabled` | `false` per i log delle richieste disponibili al titolare su questo Worker di soli asset. | Controllo del titolare del 24 novembre 2026, riportato sotto, e [routing degli asset](https://developers.cloudflare.com/workers/static-assets/#routing-behavior). | Riesaminare se cambia il servizio, il dominio o viene aggiunto uno script Worker. |
| `hosting.logs_fields` | `null`, non applicabile. | [Workers Logs, log di invocazione](https://developers.cloudflare.com/workers/observability/logs/workers-logs/#invocation-logs) | Nessun campo da elencare. |
| `hosting.logs_retention` | `null`, non applicabile. | Stessa verifica sul Worker. | Nessuna durata da indicare per log delle richieste del titolare. |
| `policy.status`, `policy.version` | `draft`, versione proposta `1.0`. | [Proposta](privacy-config.proposta.json) | Testo approvato il 25 novembre 2026. Usare `--privacy-final` per il rilascio. |
| `policy.updated_at`, `policy.effective_at` | Entrambe a `null` nel sorgente. Con `--privacy-release-date` il comando scrive in entrambe il giorno UTC di avvio del rilascio. È possibile specificare il giorno in formato `YYYY-MM-DD`. | [Comando di rilascio](online.md#rilascio) | Usare il giorno di pubblicazione per la build destinata al rilascio. |

#### Riscontro sui log del Worker di produzione

Il **24 novembre 2026** il titolare ha aperto **Workers & Pages → bikecraft-online → Settings → Observability**. Per il Worker che serve `bikecraft-online.jebysblog.workers.dev` erano presenti solo questi due riquadri:

- «Logpush cannot be added to a Worker that only has static assets.»
- «Tail Workers cannot be added to a Worker that only has static assets.»

Il titolare non ha trovato un interruttore **Workers Logs**. Il [file Wrangler](../../wrangler.jsonc) conferma una directory di asset statici, senza script Worker né binding. Cloudflare documenta che un file corrispondente viene servito direttamente e che, senza script, una richiesta senza corrispondenza riceve la 404. I log di invocazione presuppongono l’esecuzione di un Worker. Workers Logpush esporta eventi di esecuzione e il gestore di un Tail Worker viene chiamato quando viene invocato il Worker collegato. Da queste proprietà e dal riscontro della dashboard segue `hosting.logs_enabled: false` per i log delle richieste del Worker a disposizione del titolare. [Static Assets](https://developers.cloudflare.com/workers/static-assets/) · [Invocation Logs](https://developers.cloudflare.com/workers/observability/logs/workers-logs/#invocation-logs) · [Workers Logpush](https://developers.cloudflare.com/workers/observability/logs/logpush/) · [Tail handler](https://developers.cloudflare.com/workers/runtime-apis/handlers/tail/)

Cloudflare riceve comunque l’IP per consegnare i file e tratta dati propri di rete per operare il servizio, individuare abusi e proteggere l’infrastruttura. La verifica riguarda questo Worker. Non costituisce un inventario degli altri dataset o job Logpush dell’account, né dei registri interni del fornitore. Riesaminare l’informativa se cambiano architettura o servizi di raccolta. [Informativa Cloudflare, «End Users» e «Network Data»](https://www.cloudflare.com/privacypolicy/)

La conclusione si basa sull’architettura e sul controllo del titolare. Un deploy Wrangler 4.168.0 da solo non certifica lo stato remoto: l’upload dei soli asset omette i campi di osservabilità e, nel percorso Versions, l’aggiornamento separato delle impostazioni può fallire con un avviso. [Upload](https://github.com/cloudflare/workers-sdk/blob/wrangler%404.168.0/packages/deploy-helpers/src/deploy/helpers/create-worker-upload-form.ts#L99-L114) · [Aggiornamento impostazioni](https://github.com/cloudflare/workers-sdk/blob/wrangler%404.168.0/packages/deploy-helpers/src/deploy/deploy.ts#L585-L601)

**Persona fisica.** La pagina presenta il nome del titolare e il collegamento alla sua email. Indirizzo, PEC e contatto aggiuntivo compaiono solo se valorizzati. Questa regola vale anche quando l’informativa è definitiva e per tutte e sei le lingue. [Pagina](../../src/bikecraft/studio_assets/privacy.html#L160) · [Visualizzazione e campi obbligatori](../../src/bikecraft/studio_assets/privacy.js)

Con le date del rilascio la proposta 1.0 ha tutti i campi obbligatori. Al momento della pubblicazione `--privacy-final` imposta lo stato definitivo e scrive in entrambe le date il giorno UTC del rilascio. L’approvazione del titolare è registrata separatamente in `notes`. Per verificare localmente la stessa pagina si usa `--no-deploy --privacy-final`. [Comandi di rilascio](online.md#rilascio)

Una prova sulla base con un file di test ha restituito `complete: True, missing_fields: 0` anche per `logs_enabled: 1` e dettagli dei log assenti. Il commit `25f212e` controlla il tipo per `logs_enabled` e `dpa` sia alla build sia nella pagina, con una prova dedicata per il falso stato finale.

La chiave `notes` è facoltativa. Conservare il formato `bikecraft-privacy-config-v1`. Ricostruire il bundle anche quando si usa un file esterno con `--privacy-config`, affinché impronte e identificativo riflettano i valori approvati. Gli header pubblici e l’assenza di un handler applicativo non documentano la conservazione dei log del provider.

## Caricamento — P1

Tre navigazioni a freddo per origine in contesti Chromium nuovi, ciascuna seguita da un reload con cache attiva. Studio in italiano, viewport 1650 × 962 CSS px, CPU e rete senza limitazione artificiale. Rilevazioni Playwright/CDP con traccia di timeline, observer di paint e layout shift, albero di accessibilità e richieste del contesto inclusi i Worker. Locale sul server Node incluso, build `e4c63d1aded461c5592c`. Remoto sulla build precedente `9dd8d991585e6cff420d`. Le mediane di laboratorio comprendono la contesa della macchina. «Disegno» è il tempo trascorso fino al primo riscontro di `#drawing svg` visibile dopo la navigazione, un limite superiore al momento in cui compare.

| Origine e cache | TTFB | FCP | LCP | CLS | Disegno | Richieste | Trasferimento osservato¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Locale, freddo | 24 ms | 148 ms | 840 ms | 0,011 | 1,21 s | 74 | 8,48 MB |
| Locale, reload | 10 ms | 68 ms | 268 ms | 0,011 | 0,59 s | 74 | 8,48 MB |
| Pubblico, freddo | 397 ms | 856 ms | 1.556 ms | 0,011 | 6,74 s | 72 | 2,11 MB |
| Pubblico, reload | 103 ms | 404 ms | 768 ms | 0,011 | 2,08 s | 72 | 0,040 MB |

¹ MB decimali, somma delle dimensioni riportate da Playwright per le risposte. L’host locale restituisce i file interi anche al reload. Cloudflare comprime e serve ETag per la rivalidazione. LCP e CLS mediani ricadono nella fascia buona in laboratorio. Sul pubblico i singoli LCP a freddo sono stati 1.556, 2.528 e 1.016 ms. L’elemento LCP è la nota di edizione `#static-demo-banner`. La visibilità del disegno permette di distinguere il primo contenuto dipinto dal risultato del calcolo. INP e percentile 75 degli utenti reali restano sconosciuti. Nell’albero di accessibilità compaiono nome del progetto, azioni con nome, regione Disegno e immagine «Profilo del telaio». [Definizione dei Web Vitals](https://web.dev/articles/vitals)

- **Costo iniziale, P1.** La base contiene 74 file JavaScript con 45.257 righe, un motore da 5.494.650 byte e un modulo di esportazione da 6.726.074 byte. All’apertura parte soltanto il motore. Sul pubblico le dimensioni non compresse sono rispettivamente 5.413.455 e 6.717.378 byte. Due GET con `Accept-Encoding: zstd, br, gzip` hanno trasferito 1.315.690 e 2.221.240 byte con Zstandard. Conservare il caricamento differito del modulo di esportazione.
- **Cataloghi lingua, P1, proposta da misurare.** Anche in italiano `i18n.js` importa subito tedesco, spagnolo, francese e portoghese. Differire questi quattro moduli toglierebbe dal percorso iniziale italiano/inglese quattro richieste e circa 290 kB compressi sul sito attuale (1,15 MB locali nella candidata). Risolvere prima la lingua salvata o del browser, attendere il catalogo prima di tradurre, mantenere il cambio lingua e il fallback. Ripetere gli smoke di tutte le lingue e il confronto tra build prima di adottare la modifica.
- **Rivalidazione, P2, proposta subordinata al versionamento.** Conservare `no-cache` su tutti gli URL stabili. Se i tempi di reload restano rilevanti dopo il lavoro sulle lingue, introdurre nomi con hash per l’intero grafo JS/CSS/WASM, compresi worker, glue e import differiti. Solo quegli URL possono avere `immutable`. Lasciare HTML e puntatori a nome stabile rivalidabili, pubblicare atomicamente la cartella, conservare gli asset della build precedente per le schede aperte e verificare con due build successive avvio, export tardivo e rollback. Continuare a confrontare identificativi nei quattro file, hash dei WASM, contratto e catalogo. La riduzione potenziale riguarda le richieste di rivalidazione, senza una stima affidabile dei millisecondi risparmiati. [Header e comportamento degli ETag](https://developers.cloudflare.com/workers/static-assets/headers/)

## Header, pagine e configurazione Cloudflare

Le modifiche agli asset e al routing sono nel commit `547a104`.

| Voce | Priorità ed esito |
| --- | --- |
| Header | P1, corretti nel ramo. La regola globale conserva rivalidazione, CSP con Worker e compilazione WASM, `nosniff`, divieto di embedding, `no-referrer`, CORP same-origin e divieto di camera, microfono e geolocalizzazione. Aggiunto `form-action 'self'` alla CSP per limitare la destinazione degli invii di form allo stesso origin. Il server incluso legge il medesimo `_headers` e ha un fallback allineato. [Header Static Assets](https://developers.cloudflare.com/workers/static-assets/headers/) |
| Pagina mancante | P1, corretta nel ramo. Il sito precedente rispondeva 404 con corpo vuoto. La pagina statica offre il ritorno a Studio anche da percorsi annidati e senza JavaScript. `assets.not_found_handling = "404-page"` conserva lo status HTTP 404, incluso per `/api/project`. [Routing 404](https://developers.cloudflare.com/workers/static-assets/routing/static-site-generation/) |
| Identità della pagina | P2, corretta nel ramo. Icona locale per Studio, guida, privacy e 404. Titolo di Studio e descrizioni identificano l’edizione e il lavoro 2D. La pagina di errore dichiara `noindex`. Evitato un URL canonico finché il nome pubblico definitivo è aperto. |
| Hosting | Verificato sullo schema di Wrangler 4.86.0. `bikecraft-online`, `compatibility_date = "2026-11-01"`, `assets.directory = "./dist/bikecraft-static"`. Workers Static Assets serve l’intera applicazione. Nessun entry point Worker, binding applicativo o runtime Node da configurare. Riesaminare la data di compatibilità con le prove di routing al prossimo aggiornamento. |
| Osservabilità | P2, decisione del titolare. Configurazione senza Logs e Traces espliciti. Il servizio è composto da soli asset, senza handler da strumentare. Chiarire prima quali dati di richiesta raccoglie il provider, campi e durata. |

**P1 · ambiente di emulazione, corretto.** Sulla base, Wrangler 4.86.0 si fermava con «newest date supported by this server binary is 2026-05-03». Il comando di rilascio ora fissa Wrangler 4.168.0. Il suo workerd 1.20261123.1 supporta la data configurata `2026-11-01`. Nella prova locale Studio e icona hanno restituito 200, gli URL mancanti, `/_headers` e `/api/project` hanno restituito la 404 prevista, anche per HEAD senza corpo. CSP e cache concordavano con il bundle. [Procedura di rilascio](online.md)

### Dominio proprio — P2, opzionale

1. Scegliere l’hostname in una zona Cloudflare attiva e di proprietà nello stesso account del Worker. Verificare eventuali CNAME già presenti sul nome scelto e coordinare qualsiasi sostituzione con chi gestisce il DNS.
2. In Workers & Pages aprire **bikecraft-online → Settings → Domains & Routes → Add → Custom Domain**. Inserire il nome approvato. Cloudflare crea il record e rilascia il certificato. Per gestire il dominio da Git, rappresentare lo stesso hostname in `routes` con `custom_domain: true`. Se si conservano entrambi gli indirizzi, esplicitare `workers_dev: true` nella configurazione di rilascio.
3. Dopo l’attivazione verificare HTTPS, `version.json`, MIME e impronte dei WASM, header, 404 e privacy con `scripts/release_online.py --live-only --url https://<hostname>` e il manifest della build pubblicata. Il dominio cambia l’origine di `localStorage`. Prima del passaggio avvisare gli utenti di esportare i progetti JSON dal vecchio indirizzo e riaprirli sul nuovo. [Domini personalizzati](https://developers.cloudflare.com/workers/configuration/routing/custom-domains/) · [Indirizzo workers.dev](https://developers.cloudflare.com/workers/configuration/routing/workers-dev/)

## Promesse dell’interfaccia

- **P1, corretto in sei lingue.** Il dialogo Sgolature in Online invita a scegliere una giunzione per studiare i contorni di taglio. In Self-hosted la seconda frase spiega come applicare la sgolatura al modello 3D. La sua visibilità segue la stessa capacità CAD del comando.
- **Verificati guida, bootstrap e smoke.** Guida e nota di edizione indicano calcolo 2D nel browser e salvataggio JSON. Il bootstrap dichiara CAD indisponibile e studi disponibili. Lo smoke esercita import `.bcad` e CSV, archivio locale e studi. CAD/STEP, MCP e archivi su relay richiedono un host con le relative capacità. Nel flusso provato i controlli CAD restano nascosti.
