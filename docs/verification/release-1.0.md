# Verifica della candidata BikeCraft 1.0.0

Commit del prodotto `dce3f4cb5bbc6e55dfcbafb5195aacbe1adfeab7`, albero `6706171e6ad4df6b66fada01c411afc2b3b27a91`, derivato da `release/1.0` a `5fd9eaa`. Il ramo locale `review/bikecraft-1.0.0-candidata` identifica il commit su cui sono passate tutte le prove di accettazione. Il commit successivo del ramo di lavoro aggiunge questo rapporto. Il pacchetto locale raccoglie schermate, GIF, log e comandi per aprire le due edizioni. [Indice di revisione](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/indice.md)

## Ripetizione della fase 1 · smoke del worker · 25 novembre 2026

**Blocco prima del gate generale.** Sul ramo di revisione, `93f9ac6374ed2576243d2e1d056396147fa99a1b` cambia soltanto `scripts/studio_worker_recovery.cjs`. Il controllo mirato ha eseguito il nuovo script contro i medesimi asset di prodotto di `bfe9721`. I primi sei scenari sono passati, compresi risposta superata, recupero dopo interruzione, modifica offline, salvataggio e riapertura. Il reach a terra coincide con quello inserito entro 0,000001 mm. Il reach di costruzione coincide con quello del JSON scaricato. La riapertura attende una nuova anteprima e l’intero messaggio italiano di successo con l’inclinazione ricavata da quella anteprima.

Il settimo scenario, `legacyAssemblyEditReplay`, ha esposto un rifiuto del prodotto. La [specifica Studio/WASM](../specs/core-wasm-studio.md) prevede esplicitamente che il documento storico Albarda permetta di bloccare il reach, modificare lo stack e salvare. La [specifica delle quote a terra](../specs/ground-metrics.md) distingue i valori mostrati nei campi dalle quote di costruzione conservate nel JSON.

1. Aprire [Albarda assieme](../../examples/albarda-custom-assembly.json) e bloccare il reach. I campi mostrano 378,2 mm di reach e 602,4 mm di stack. Il JSON conserva rispettivamente 382 e 600 mm.
2. Inserire 605 mm di stack, come fa lo smoke. Studio risponde `Locked geometry fields cannot change: reach`. Il conteggio delle anteprime rimane a tre e il documento conserva lo stack di 600 mm. Il runner scade dopo 30 s, con una durata totale di 44,41 s. La ripetizione isolata restituisce lo stesso errore.
3. Ripetere aumentando di 5 mm lo stack **visibile**, da 602,4 a 607,4 mm. Studio rifiuta anche questo valore. La stessa transazione eseguita direttamente nel WASM restituisce `geometry_error` con il reach bloccato e riesce a blocco rimosso. Con il blocco rimosso lo stack di costruzione risultante è 607,814623 mm. [Schermata del rifiuto](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/worker-ground/diagnosi-quota-visibile/stack-reach-bloccato.png) · [Log della prova mirata e delle ripetizioni](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/worker-ground)

È stato eseguito `node scripts/studio_worker_recovery.cjs` con Playwright 1.62.1 e un server Studio locale dedicato, sull’albero di prodotto della fase 1. La verifica si è fermata alla riproduzione del rifiuto come richiesto. Sul nuovo SHA il gate generale e i due dry-run Online restano da eseguire. Sulla porta 39880 è ancora disponibile la build definitiva provata di `bfe9721`, ID `151ec52f6d2bd0c879e8`. La fase 2 attende il via del coordinatore.

## Fase 1 · Online con ruote a terra · 25 novembre 2026

**Esito della fase 1.** Entrambi i dry-run Online e gli otto smoke dedicati sono verdi. Il gate generale è rosso nello smoke del worker. La diagnosi e le prove successive sono riportate sotto.

La revisione in prova è `bfe97213104da1e064589ef036f39dcaa15a772f`, albero `4509629e72c8aee045b23ea479b29cb2115d52d8`. Riunisce l’informativa approvata, le attribuzioni del catalogo e la posa comune di solver, disegno ed esportazioni. Il ramo di lavoro ha raggiunto `release/1.0` con `git merge --ff-only release/1.0`. La prova generale della revisione precedente è stata interrotta al cambio di commit.

| Gate Online | Durata | Evidenza |
| --- | ---: | --- |
| Ordinaria | 81,14 s | Build `b1b09f2e341e26e46fad`, informativa provvisoria. |
| Informativa definitiva | 38,88 s | Build `151ec52f6d2bd0c879e8`, informativa 1.0 completa, aggiornata e in vigore il 25 novembre 2026. |

Entrambe le esecuzioni hanno superato 43 test, i quattro smoke browser, la parità su 406 risposte e il dry-run di Wrangler. Il controllo di pubblicazione ha verificato l’inventario di 137 file e gli SHA-256. La porta 39880 serve la seconda build con un processo indipendente. Il server ha annunciato l’ascolto alle 11:21:14 CET, circa 0,10 s dopo l’uscita del dry-run finale secondo i timestamp dei log. Via HTTP sono stati confrontati il manifest e tutti i 135 file servibili. [Anteprima locale](http://127.0.0.1:39880/) · [Informativa italiana](http://127.0.0.1:39880/privacy.html?lang=it) · [Log dei dry-run e verifica HTTP](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/prove)

### Apertura e trascinamento

Playwright ha riaperto il JSON della segnalazione nella build servita sulla porta 39880. Studio segnala un’inclinazione di 2,5° e un drop a terra di 103,9 mm. Nei 15 fotogrammi del trascinamento dell’asse posteriore i punti inferiori delle gomme coincidono. La linea di contatto si sposta sullo schermo di meno di 0,001 px. Al rilascio il drop è 45,4 mm. [Apertura su desktop](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/posa/1728-progetto.png) · [Apertura su telefono](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/posa/390-progetto.png) · [GIF del gesto](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/posa/trascinamento-asse.gif) · [Coordinate dei fotogrammi](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/posa/contatti.json)

### Otto smoke sul bundle definitivo

La serie completa ha impiegato 205,97 s. Ogni smoke ha interrogato la porta 39880. [Log, schermate e audit](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/online)

| Smoke | Esito | Durata |
| --- | --- | ---: |
| Schede telaio | Superato | 23,61 s |
| Schede componenti montati | Superato | 27,94 s |
| Schede equipaggiamento | Superato | 21,47 s |
| Modifica diretta | Superato su desktop e telefono, inclusi trascinamento e ruote di raggio diverso | 34,04 s |
| Passaggio cavi | Superato su desktop e telefono | 23,96 s |
| SolidCraft web | Superato il percorso previsto su Online. Il JSON si scarica, le istruzioni rimandano alla Self-hosted e i comandi CAD sono nascosti. Zero richieste esterne. | 1,26 s |
| Accessibilità | Zero violazioni axe sui 60 stati esaminati | 59,39 s |
| Lingue | Superate le sei lingue, la selezione al primo avvio e la persistenza della preferenza | 14,19 s |

### Caricamento del WASM

Tre contesti Chromium puliti a 1650 × 962, ciascuno seguito da un reload, sull’host locale senza limitazioni artificiali. La misura iniziale ha impiegato 8,82 s. La seconda serie, di 8,26 s, aggiunge i tempi della richiesta WASM partita dal worker. I valori in tabella sono le mediane della seconda serie. Il trasferimento WASM va dall’invio della richiesta alla fine della risposta. La colonna del disegno misura il tempo dalla navigazione alla prima vista SVG.

| Cache | TTFB | FCP | LCP | CLS | Trasferimento WASM | Disegno visibile |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Fredda | 2,6 ms | 60 ms | 184 ms | 0,014 | 6,8 ms | 293 ms |
| Reload | 1,6 ms | 28 ms | 140 ms | 0,014 | 6,1 ms | 244 ms |

Il motore pesa 5.987.179 byte, 90.988 in più rispetto a `dce3f4c`. Il caricamento iniziale richiede 104 risposte e 9.158.170 byte, con 101.509 byte in più a parità di richieste. Nella misura locale precedente il disegno appariva in 341 ms a freddo e 285 ms al reload. Il riferimento storico della readiness era rispettivamente 1,21 s e 0,59 s. Il WASM PDF resta su richiesta. Sono misure locali sul bundle non compresso. [Campioni, traccia CDP e albero di accessibilità](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/prove) · [Misure di riferimento](../deploy/online-1.0-readiness.md)

### Gate generale e diagnosi

`./scripts/verify-local.sh --browser-first` si è fermato dopo 483,48 s nello smoke di recupero del worker. Formattazione, Clippy, test e build Rust, WASM e gli smoke browser fino al disegno separato erano passati. Il recupero dopo un 404 e dopo una versione incompatibile è passato. Lo scenario `revisionAndInterruption` si è fermato alla [riga 182 dello smoke](../../scripts/studio_worker_recovery.cjs#L182). La ripetizione isolata sul medesimo SHA ha restituito gli stessi due numeri in 2,86 s.

Il campo di Studio esprime il reach nella posa a terra. Lo smoke prende il valore visibile, aggiunge 2 mm e lo confronta con `controls.reach`, il parametro di costruzione. Nel browser, dopo il rilascio della risposta più recente, il campo mostra **396,1 mm**, `ground_controls.reach` vale **396,1000000000001 mm** e `controls.reach` vale **392,03716213773174 mm**, come il JSON. Il successivo rilascio della risposta superata lascia invariati tutti e tre i valori. Lo smoke predatava il cambio di riferimento e conserva l’asserzione precedente. Il gate rimane rosso. [Contratto delle quote a terra](../specs/ground-metrics.md) · [Valori letti dal browser](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/prove/diagnosi-worker.log) · [Log ufficiale](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/prove/general.log)

Per localizzare anche le asserzioni successive, una copia diagnostica del runner ha eseguito separatamente gli otto scenari, con le stesse asserzioni. Tre scenari passano. `offlineEditing` confronta il reach di costruzione del JSON (**394,0450041724756 mm**) con quello inserito a terra (**398,1 mm**) alla [riga 266](../../scripts/studio_worker_recovery.cjs#L266). Gli altri tre scenari di riapertura attendono esattamente «Progetto aperto.» alla [riga 341](../../scripts/studio_worker_recovery.cjs#L341). Alla scadenza la nuova anteprima è già arrivata e il messaggio include la posa e l’inclinazione, rispettivamente −0,1°, +0,4° e −0,7°. Tutte e tre le attese si sono ripetute a 30 s. Non sono timeout isolati sotto carico. [Ripetizione e testo osservato](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/prove/scenari-ripetuti.log)

I comandi rimasti dopo l’arresto sono stati eseguiti sullo stesso worktree pulito, nello stesso ordine e con le opzioni del gate ufficiale. Transazioni, condivisione cifrata e archivi condivisi e pubblici sono passati. La parità WASM è passata su **955 casi e 299 anteprime** in 45,08 s. Il marcatore ufficiale `PASSED` è assente.

| Prova generale completata separatamente | Esito | Tempo reale |
| --- | --- | ---: |
| Python 3.11.13 | 2.285 superati, 346 saltati, 14 sottotest superati | 420,03 s |
| Python 3.12.13 con integrazione Rust | 2.408 superati, 223 saltati, 14 sottotest superati | 475,81 s |
| Benchmark Rust | Completate le 100 iterazioni | 2,09 s |

La ripetizione del worker e i controlli successivi hanno richiesto complessivamente 963,15 s. [Log delle prove successive](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/bfe9721/prove/complementi)

### Ambiente e comandi della fase 1

macOS arm64, Rust 1.93.0, wasm-bindgen 0.2.106, Python 3.11.13 e 3.12.13, Node 22.23.4, Playwright 1.62.1, Chromium 151.0.7922.34 e Wrangler 4.168.0. SolidCraft CLI e MCP hanno riportato 0.48.1, il server MCP ha riportato il commit `e5bc9288aab2f6f1d8661afc6d9702d75a6e171e`. Il generale ha usato la sua porta privata 39773. Il server Self-hosted di prova sulla porta 39881 è quello della revisione precedente. Il gate di pacchetto e la suite CAD completa attendono la fase 2.

```sh
cd /Volumes/Workspace/Repos/BikeCraft-e1ae55d8
source build/review/env.sh
candidate=bfe97213104da1e064589ef036f39dcaa15a772f
"$BIKECRAFT_PY312" scripts/release_online.py --no-deploy --expect-commit "$candidate"
"$BIKECRAFT_PY312" scripts/release_online.py --no-deploy --expect-commit "$candidate" --privacy-final
bash build/review/smokes.sh online http://127.0.0.1:39880 bfe9721
node build/review/bfe9721/perf.cjs bfe9721-wasm http://127.0.0.1:39880/
(cd build/review/general && ./scripts/verify-local.sh --browser-first)
bash build/review/bfe9721/complementi.sh
```

### Pubblicazione Online dopo il via libera

Il checkout di prova `build/review/general` è disponibile con HEAD staccato sul commit verificato. Il comando locale accetta qualunque ramo o HEAD staccato, controlla che HEAD coincida con `--expect-commit` e richiede un albero pulito, inclusi i file non tracciati e non ignorati. Non richiede il passaggio su `main`, un push su `origin` o un tag. Il vincolo su `main` riguarda il workflow GitHub Actions opzionale. [Procedura locale e workflow](../deploy/online.md#rilascio)

Impostare nella shell del coordinatore `CLOUDFLARE_TOKEN_FILE` al percorso assoluto del file privato del token e `CLOUDFLARE_ACCOUNT_ID` all’ID dell’account del Worker. Il blocco conserva l’ID prima di caricare l’ambiente di test, che rimuove le credenziali Cloudflare. I dry-run hanno eseguito Wrangler senza autenticazione. Con l’autorizzazione alla pubblicazione, il comando seguente ricostruisce e verifica la candidata, imposta le date della privacy al giorno UTC del rilascio, pubblica e verifica il sito live.

```sh
(
  set -e
  token_file="${CLOUDFLARE_TOKEN_FILE:?Impostare il percorso del file privato del token}"
  account_id="${CLOUDFLARE_ACCOUNT_ID:?Impostare l’ID account del Worker}"
  cd /Volumes/Workspace/Repos/BikeCraft-e1ae55d8
  source build/review/env.sh
  cd build/review/general
  "$BIKECRAFT_PY312" scripts/release_online.py \
    --privacy-final \
    --expect-commit bfe97213104da1e064589ef036f39dcaa15a772f \
    --token-file "$token_file" --account-id "$account_id"
)
```

## Ambiente e comandi

macOS arm64, Darwin 25.6.0. Rust e Cargo 1.93.0, wasm-bindgen 0.2.106, Python 3.11.13 e 3.12.13, Node 22.23.4, Playwright 1.62.1, Chromium 151.0.7922.34, Chrome 158.0.8127.38 per lo zoom. Wrangler 4.168.0, Docker 29.8.2, Compose 5.5.0 e Buildx 0.37.2. Il tool MCP `solidcraft.version` ha restituito 0.48.1, commit `e5bc9288aab2f6f1d8661afc6d9702d75a6e171e`, modalità headless. La CLI installata ha restituito `solidcraft-cli 0.48.1`, SHA-256 `391d9125f9f7f8b0e7c6d1a11b9788285efbf65a0ff8ae030809a9d7071852ab`. Entrambe le versioni sono state interrogate prima delle serie.

```sh
cd /Volumes/Workspace/Repos/BikeCraft-e1ae55d8
source build/review/env.sh
candidate=dce3f4cb5bbc6e55dfcbafb5195aacbe1adfeab7
"$BIKECRAFT_SOLIDCRAFT_CLI" --version
(cd build/review/general && ./scripts/verify-local.sh --browser-first)
(cd build/review/cad-final && PATH="/Applications/SolidCraft.app/Contents/MacOS:$PATH" BIKECRAFT_SOLIDCRAFT_INTEGRATION=1 ./scripts/verify-cad-local.sh "$candidate" --full)
"$BIKECRAFT_PY312" scripts/release_online.py --no-deploy --expect-commit "$candidate"
"$BIKECRAFT_PY312" scripts/release_online.py --no-deploy --privacy-final --expect-commit "$candidate"
/Volumes/Workspace/Repos/BikeCraft-f3babc8d/build/package-env/bin/python scripts/release_selfhost.py --no-publish --expect-commit "$candidate" --source-cache "$PWD/build/review/source-cache" --evidence "$EVID/dce3f4c/pacchetti"
```

Nel worktree CAD la fixture di parità Rust usa il percorso fisso `target/release/bikecraft-core-cli`. Un collegamento locale in quel percorso punta all’eseguibile Cargo privato generato dal gate. Le tre prove mirate su CSV, capacità e stream binario confermano che viene eseguito lo stesso file. Nei worktree preparati a mano si può anche eseguire `cargo build --release --locked -p bikecraft-core-cli` prima del comando CAD, come previsto dalla fixture.

Le due copie per i gate generale e CAD sono worktree detached puliti. L’ordine `--browser-first` comprende anche le suite Python e il benchmark. Il gate Self-hosted richiede una nuova destinazione di rilascio per ogni esecuzione. Il pacchetto per la prova utente è estratto in una directory distinta dai dati dei test.

| Gate | Esito | Durata reale |
| --- | --- | ---: |
| Generale | PASSED. Rust, WASM, interfaccia, archivi, recupero worker, due Python, parità e benchmark | 1528,57 s |
| Online ordinaria | 43 test, 406 risposte identiche, controlli del bundle e dry-run Wrangler. Build `ac576f2ae02321ae5ca3` | 168,41 s |
| Online con informativa finale | Stessi controlli, configurazione finale e date della prova. Build `acf7b3d195764f6b6878` | 43,80 s |
| Self-hosted | Tre archivi, due immagini, installazione offline, aggiornamento e ripristino | 358,80 s |
| Suite completa con opt-in CAD | 2531 passati, 94 saltati, 0 falliti. Inclusi i testimoni CAD/HTTP obbligatori | 1435,12 s |

Il gate generale ha registrato per Python 3.11 `2283 passed, 346 skipped, 14 subtests passed in 446.57s (0:07:26)` e per Python 3.12 `2406 passed, 223 skipped, 14 subtests passed in 495.33s (0:08:15)`. Parità WASM su 951 casi e 299 anteprime. Le due versioni Python controllano il medesimo checkout. La modalità opzionale del pilota Leptos è separata dalle due edizioni della 1.0. [Log del gate generale](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/dce3f4c/prove/generale.log)

Il totale CAD comprende tutta la suite pytest con `BIKECRAFT_INTEGRATION=1`, `BIKECRAFT_SOLIDCRAFT_INTEGRATION=1` e `BIKECRAFT_RUST_INTEGRATION=1`. Per il confronto storico abbiamo filtrato il JUnit sugli stessi criteri di selezione dei moduli. Sui 53 moduli CAD attuali risultano **735 superati, zero falliti, 4 saltati per FreeCAD Longtail**. Tutti i 729 identificatori di riferimento conservano il proprio esito. Il nuovo modulo del passaggio cavi aggiunge dieci casi. Il resto dei salti della suite estesa appartiene ad altre integrazioni e fixture opt-in, come documentato dal JUnit. [Confronto per identificatore](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/dce3f4c/prove/cad-confronto.json) · [JUnit completo](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/dce3f4c/prove/cad.xml)

## Studio e guida

A 1366 × 768 le 18 colonne tengono conto della larghezza effettiva delle singole etichette. Per ciascuna lingua abbiamo aperto a turno ognuna delle 18 schede e confrontato i rettangoli dei caratteri di tutte le voci con i margini della rispettiva cella. Abbiamo controllato anche il caso con tutte le voci chiuse. Italiano, inglese, tedesco, spagnolo, francese e portoghese sono passati. A 390 × 844, dopo l’apertura del progetto mixte e con lo scorrimento a zero, l’SVG ha 296,39 px effettivamente visibili in tutte le lingue, pari al 35,1% dello schermo. Il minimo richiesto era 281,33 px. I tre punti controllati sull’asse verticale del disegno ricevono gli eventi del disegno. [Misure delle schede](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/dce3f4c/schede/audit.json)

Le 36 viste italiane sono state rilette anche per immagini. Le 17 schede geometriche hanno sagome piene e richiami associati ai campi. L’inventario distingue quota primaria, quota in Avanzate e variante attiva. I test dei moduli verificano ordine alfabetico dei campi, richiamo → campo, cambi di variante e riapertura. Nel progetto mixte ci sono da zero a dieci campi o selettori esposti per scheda e nessuno scorrimento orizzontale. [Inventario delle quote](../specs/studio-panels.md)

- **Progetto e libreria** contiene nome, controlli del documento e azioni. Manca un pezzo fisico da quotare e quindi uno schema sarebbe fuorviante.
- **Forcella** presenta vista laterale e frontale con un solo ordine alfabetico. **Foderi** e **Ruote** mostrano nella singola proiezione solo le lettere applicabili. La continuità si legge nell’ordine dei campi delle diverse proiezioni.
- **Reggisella**, **Freni**, **Trasmissione** e **Masse** mantengono rispettivamente un avviso sulla profondità, lo stato di compatibilità, lo scarto di linea catena e il risultato noto o mancante. Sono dati per decidere se modificare il progetto. Nella prima vista della scheda Ciclista compaiono profilo corporeo e misure. Scorrendo si raggiungono anche la legenda e le istruzioni proprie degli studi di postura e scarpe.
- **Online** mantiene il riepilogo dell’edizione e il collegamento alla privacy. Sul telefono seguono il disegno nel flusso della pagina. Le schede aperte hanno la precedenza sui due livelli di visualizzazione.
- La guida italiana completa e le cinque guide rapide localizzate descrivono barra, schemi, lettere, trascinamento, piega, lettura del tubo, cavi e passaggio al CAD della Self-hosted. La lingua della guida segue quella di Studio, inclusa una preferenza risalvata.

## Smoke dedicati sulle due edizioni

Gli smoke Playwright hanno utilizzato il bundle statico identificato dal manifest e l’archivio macOS installato offline, su origini distinte. `build/review/smokes.sh online http://127.0.0.1:39775` e `build/review/smokes.sh selfhost http://127.0.0.1:39772` lanciano i seguenti script dalla cartella `scripts`. Per SolidCraft web Online il driver è `build/review/online-handoff.cjs`. Per axe Online il comando include `--online`. [Driver e log delle prove](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/dce3f4c/prove)

| Smoke | Online | Self-hosted |
| --- | ---: | ---: |
| `studio_frame_panels_smoke.cjs` | 29,23 s | 27,20 s |
| `studio_mounted_panels_smoke.cjs` | 36,78 s | 33,56 s |
| `studio_equipment_panels_smoke.cjs` | 28,42 s | 22,15 s |
| `studio_direct_edit_smoke.cjs` | 33,29 s | 27,38 s |
| `studio_cable_routing_smoke.cjs` | 32,97 s | 23,82 s |
| `studio_solidcraft_web_smoke.cjs` | 1,59 s | 6,82 s |
| `studio_accessibility_audit.cjs` | 65,90 s | 56,21 s |
| `studio_language_smoke.cjs` | 19,34 s | 13,79 s |

Axe-core 4.12.1, regole WCAG A/AA fino alla 2.2. Zero violazioni automatiche in 58 stati Online e 60 Self-hosted su telefono e desktop. Il rapporto conserva i nodi per i quali axe richiede un giudizio sul contrasto. Non equivale a certificazione WCAG. Con Chrome al 200%, la finestra da 1750 CSS px passa a 875 e il rapporto pixel passa da 1 a 2. In entrambe le edizioni tutte le 18 schede restano entro i bordi, con i richiami da tastiera funzionanti. Tempi di `node build/review/zoom.cjs` con URL e directory di artefatti delle rispettive edizioni: 19,15 s Online e 6,14 s Self-hosted. La matrice per le sei lingue ha richiesto 62,51 s, la galleria a due risoluzioni 23,21 s e la prova della prima schermata nelle sei lingue 13,71 s.

Lo smoke Web della Self-hosted genera e scarica il progetto Albarda, controlla il suo SHA-256 e riapre nove corpi chiusi con volume positivo tramite la CLI reale. Dal browser verifica tre aperture verso l’URL dell’editor, senza referrer o contenuto del progetto. La risposta HTML dell’editor esterno è sostituita localmente durante lo smoke. In Online si verificano il download del JSON, la nota di passaggio alla Self-hosted, i comandi disponibili e l’assenza di richieste esterne. Una prova supplementare ha caricato il vero editor web ufficiale, versione `0.47.0-7268c4484220d686`. Dopo il caricamento è stata disattivata la rete del browser. Il file nativo appena generato, trascinato nella finestra con eventi di drop di Chromium, ha restituito nove corpi chiusi in `solidcraft.inspect`. Tempo 16,93 s. L’editor pubblico avverte che il nativo usa il formato 66 e che questa versione legge fino al 65. Il telaio campione si è aperto con nove corpi, ma l’avviso resta pertinente per documenti diversi. [Modello aperto nell’editor](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/dce3f4c/solidcraft-web-offline/B3-file-nativo.png)

## Confronto Self-hosted

| Artefatto | Baseline `e29a401` (byte) | Candidata (byte) |
| --- | ---: | ---: |
| Archivio macOS arm64, Python 3.12 | 84.211.028 | 84.443.490 |
| Archivio Linux arm64, Python 3.11 | 82.927.934 | 83.164.144 |
| Archivio Linux amd64, Python 3.11 | 88.613.435 | 88.853.296 |
| Immagine Linux arm64 | 720.919.149 | 721.551.302 |
| Immagine Linux amd64 | 831.963.044 | 832.652.595 |
| Sorgenti corrispondenti | 1.159.208.960 | 1.159.208.960 |

Reach modificato da 385 a 390 mm, JSON riaperto, SVG esportato, zero errori JS e 161 strumenti MCP su ciascuna installazione. Riavvio e ripristino Linux hanno conservato revisione, STEP e password. Tutti gli undici allegati di `SHA256SUMS` sono passati. Ricalcolati i 409 hash dei sorgenti. L’impronta del tar coincide con la baseline, `0c16e15b95003d3a3223aa021cd78dfd7df50ca2eebea4c6e95de8181110ee8d`. Inventari e avvisi sono stati confrontati in ogni archivio, nel suo wheel, in entrambe le immagini e nel bundle Online. La distribuzione Python di BikeCraft riporta 1.0.0 nei wheel e negli ambienti delle due immagini. Le sei crate, la versione dell’engine, i manifest e gli artefatti riportano 1.0.0. [Manifest degli artefatti](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/dce3f4c/pacchetti/manifest.json)

Verifica supplementare della consegna con `"$BIKECRAFT_PY312" build/review/verify-delivery.py dist/selfhost-1.0.0-dce3f4cb5bbc` in 15,90 s. Rilettura dei download STEP nell’immagine arm64 tramite `docker run --rm -i --network none --platform linux/arm64 -v "$EVID/dce3f4c/pacchetti:/evidence:ro" bikecraft-selfhost:1.0.0-dce3f4cb5bbc-arm64 python - < build/review/verify-step.py` in 3,05 s. Mac 148.942 byte, Linux arm64 148.947, Linux amd64 148.806. OCP ha trasferito le radici e contato nove solidi per ciascun file, come nella [baseline](../deploy/selfhost-1.0-readiness.md).

## Caricamento Online

Stesso server locale incluso nel bundle e protocollo della [readiness Online](../deploy/online-1.0-readiness.md). Tre contesti puliti a 1650 × 962, seguiti da tre reload con cache attiva, senza limitazione artificiale di CPU o rete. `node build/readiness/perf.cjs base-confronto http://127.0.0.1:39778/` ha rimisurato il bundle originale archiviato `e4c63d1aded461c5592c`. `node build/readiness/perf.cjs dce3f4c http://127.0.0.1:39775/` ha misurato la candidata finale privacy. Mediane, trasferimento locale non compresso.

| Build e cache | TTFB | FCP | LCP | CLS | Disegno visibile | Richieste | MB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Riferimento documentato, freddo | 24 ms | 148 ms | 840 ms | 0,011 | 1,21 s | 74 | 8,48 |
| Riferimento documentato, reload | 10 ms | 68 ms | 268 ms | 0,011 | 0,59 s | 74 | 8,48 |
| Stesso bundle di riferimento rimisurato, freddo | 3,5 ms | 68 ms | 160 ms | 0,011 | 0,280 s | 74 | 8,48 |
| Stesso bundle di riferimento rimisurato, reload | 1,3 ms | 32 ms | 92 ms | 0,011 | 0,199 s | 74 | 8,48 |
| Candidata, freddo | 2,0 ms | 60 ms | 220 ms | 0,014 | 0,341 s | 104 | 9,06 |
| Candidata, reload | 1,9 ms | 40 ms | 180 ms | 0,014 | 0,285 s | 104 | 9,06 |

LCP e CLS sono nella fascia buona in laboratorio. Il confronto con i tempi pubblicati mostra un primo disegno più rapido. Il confronto affiancato sullo stesso computer rileva invece **+60 ms a freddo e +87 ms al reload** per il disegno, con **30 richieste e 576.907 byte in più**. Il bundle comprende anche un motore WASM più grande di 401.541 byte. Una parte del costo appartiene alla nuova struttura modulare delle schede. Questa prova non isola il costo di ogni singola funzione. L’elemento LCP è la nota di edizione. INP e tempi sul campo richiedono sessioni reali dopo la pubblicazione. [Traccia CDP e campioni grezzi](/Users/Jeby/.local/share/ghostex/i/bikecraft-1.0-revisione/dce3f4c/prove)

La pagina usa moduli ES nativi. I quattro cataloghi aggiuntivi vengono ancora richiesti anche in italiano, circa 1,16 MB complessivi. Il loro caricamento su richiesta resta il primo intervento misurabile per ridurre il trasferimento iniziale. Il WASM per l’esportazione PDF continua a caricarsi su richiesta.

## Correzioni e ripetizioni

Le prime prove hanno rilevato due rilievi Rust di fmt e Clippy, un’attesa della vecchia nota CAD e una differenza di maiuscole nella guida tedesca. Le modifiche sono in `8617c97` e `d31ff4f`. Il ritorno del focus in Ciclista è scaduto dopo 30 s nel gate generale e nella ripetizione isolata. Il focus era realmente sul launcher dopo la chiusura dal comando della vista. La correzione `1ac279c` ha superato la ripetizione isolata e il gate finale. Il test della nota Online falliva sul bundle precedente poiché la nota intercettava il tocco alla sovrapposizione con la scheda. La correzione `fd84cab` è stata prima provata sullo stesso caso e poi sul bundle di rilascio.

Una cattura esplorativa della prima scheda è scaduta sotto carico a `1ac279c`. La ripetizione con lo stesso codice è passata in 79,78 s in tutte le lingue. I tentativi interrotti per cambio di revisione sono esclusi dai risultati. Nella prova precedente sullo stesso codice di prodotto (`fd84cab`) un processo Chromium dello smoke Equipaggiamento Self-hosted è rimasto fermo prima della prima schermata. È stato interrotto dopo circa tre minuti. Le due ripetizioni sullo stesso archivio, motore e porta sono passate alle tre risoluzioni in 25,05 e 31,77 s.

Il primo gate generale su `fd84cab` ha completato tutti gli smoke browser e ha poi riportato cinque fallimenti su Python 3.11 dopo 1.114,23 s. Nella suite CAD esplorativa sullo stesso commit, 122 casi Rust si erano fermati nella preparazione della fixture per il percorso locale mancante dell’eseguibile. La preparazione descritta all’inizio e la ripetizione completa sulla candidata li hanno risolti. Il DOM simulato del tandem non implementava `classList.contains`. Le quattro varianti del test sull’ordine delle verifiche omettevano i due nuovi smoke. Il commit `dce3f4c` ha modificato esclusivamente quei due file di test. I sei casi mirati sono passati in 27,83 s prima della ripetizione completa.

## Licenze e approvazione della privacy

Il 25 novembre 2026 il titolare ha confermato «BikeCraft contributors», la licenza MIT OR Apache-2.0 anche per nome, logo e interfaccia, e il mantenimento dei dati dei produttori con attribuzione. Le condizioni di ogni fonte restano nell’[inventario](../deploy/licenses.md). L’approvazione dell’informativa riguarda [la proposta](../deploy/privacy-config.proposta.json) e la data effettiva del rilascio. Il testo visibile nell’anteprima finale usa la data della verifica. La configurazione ordinaria conserva lo stato provvisorio. La chiusura di #122 è prevista al rilascio. #22 rimane fuori dal perimetro. [Piano del prodotto](../planning/PRODUCT-COMPLETION.md)

### Verifica mirata delle attribuzioni, 25 novembre 2026

Sul commit di prodotto `f1940cb`, Playwright ha confrontato le fonti visibili con i cataloghi distribuiti, sia nel bundle Online sia nell’archivio macOS installato offline. Il confronto copre 26 componenti commerciali, 64 preset con fonte esterna e 48 tubi in ciascuno dei due selettori. La nota è raggiungibile da **Progetto → Libreria parti → Fonti e attribuzione** in tutte e sei le lingue. Gli smoke lingue sono passati in entrambe le edizioni. L’audit axe ha registrato zero violazioni automatiche in 60 stati Online e 62 Self-hosted. [Schermata Online](/Users/Jeby/.local/share/ghostex/i/bikecraft-licenze-finali/online/it-04-nota.png) · [Schermata Self-hosted](/Users/Jeby/.local/share/ghostex/i/bikecraft-licenze-finali/selfhosted/it-04-nota.png)

La suite mirata ha superato 73 test. Il confronto byte per byte degli avvisi è passato per il bundle Online, i tre archivi, i wheel al loro interno e le due immagini Docker. La build e l’ispezione Linux amd64 sono state eseguite in emulazione sul Mac. Lo smoke sull’archivio macOS ha riaperto il progetto modificato ed esportato uno STEP con nove solidi. [Comandi, risultati e schermate](/Users/Jeby/.local/share/ghostex/i/bikecraft-licenze-finali/indice.md)

Prima della pubblicazione, sul commit di integrazione ripetere il **gate generale** con `--browser-first` per l’interfaccia condivisa, **Online ordinaria** e **Online con informativa finale** per i bundle e i relativi manifest, e **Self-hosted** per i pacchetti, le immagini e i checksum. Usare i comandi della sezione Ambiente e comandi con il nuovo commit. La variante `--privacy-final` richiede l’approvazione separata dell’informativa. Le modifiche alle attribuzioni non toccano i calcoli CAD o il collegamento a SolidCraft.
