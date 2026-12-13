# Privacy e archiviazione locale — BikeCraft online

Questa pagina descrive l'edizione online di BikeCraft Studio (il bundle
statico): nessun
account, nessun tracker, nessun analytics, nessun cookie di profilazione,
nessun fingerprinting e nessuna geolocalizzazione IP. Non è una policy
completa finché il titolare e il fornitore di hosting non sono configurati.

## Pagina sempre raggiungibile

La pagina è `privacy.html`, inclusa nel bundle. Il link statico
`Privacy e dati locali` è inserito nell'header dell'`index.html` generato, non
nell'`index.html` sorgente: resta raggiungibile anche se lo script di Studio non
parte. La nota dell'edizione include lo stesso link. La guida utente
`guide.html` rimanda alla pagina Privacy dalla testata, dalla sezione dedicata
e dal footer. Non serve alcuna modifica a `index.html`, `studio.js`,
`studio.py`, `messages.js` o allo schema `project_wizard`/`rider` (file di
G4wp2).

La lingua segue la stessa regola di Studio concordata con G4wp2:

1. `?lang=it|en|de|es|fr|pt` è solo un hook di prova della pagina.
2. Una preferenza salvata in `bikecraft:preferences:v1.ui_language` ha la
   precedenza (una preferenza salvata è una scelta esplicita).
3. Altrimenti si usa `navigator.languages` in ordine, normalizzando `it-IT` a
   `it`, ignorando le lingue non supportate e usando `en` come fallback.
4. La pagina non scrive nuove preferenze e non crea storage per la lingua.

Le traduzioni sono di cortesia; la versione italiana è quella di riferimento.

## Dati locali reali

L'inventario è verificato dal test `tests/test_privacy_bundle.py` contro le
chiavi usate dal codice e dallo smoke browser contro lo storage osservato.

| Chiave | Area | Finalità | Durata |
| --- | --- | --- | --- |
| `bikecraft:preferences:v1` | localStorage | Preferenze UI: lingua, vista, griglia, carta, unità, font, DPI. | Fino a cancellazione o modifica. |
| `bikecraft:component-library:v1` | localStorage | Parti e componenti salvati dall'utente. | Fino a cancellazione/sostituzione. |
| `bikecraft:parts:v1` | localStorage | My parts: the user's own tubes and forks (values, sources, private notes, drafts), the date of the last export and the number of changes since. At most 1 MB. Native editions keep the same data in a file on the computer. Exports for sharing leave the private notes out. | Until deleted or replaced. |
| `bikecraft.construction.columns.v1` | localStorage | Colonne scelte per l'export costruzione. | Fino a cancellazione/nuova scelta. |
| `bikecraft:visibility-defaults:v1` | localStorage | Visibilità predefinita delle parti del disegno. | Fino a cancellazione/ripristino. |
| `bikecraft-static-demo-archive-v1` | localStorage | Revisioni di progetto, incluso il documento e i dati rider salvati nel progetto. Massimo 24 revisioni/4 MB. | Fino a cancellazione. |
| `bikecraft:studio-recovery:v1` | localStorage | One safety copy of the project, including any rider measurements in the document. Studio creates it on Save JSON or Keep the project and reload. | Until replaced or deleted. |
| `bikecraft:studio-recovery-reload:v1` | sessionStorage | Flag to restore the safety copy after a requested reload. It contains no project data. | Until Studio next opens in the tab or the tab closes. |
| `bikecraft.palettes` | sessionStorage | Posizione e pannelli aperti delle palette (solo layout). | Fino alla chiusura della scheda. |
| `bikecraft:studio-builds:v1` | localStorage | Stato di vecchie build 3D. L'edizione online non lo scrive e non ha generazione 3D; può restare da una versione precedente. | Fino a cancellazione. |

Non vengono usati cookie, IndexedDB, Cache Storage o Service Worker. La cache
HTTP del browser può conservare i file statici secondo le proprie impostazioni;
non contiene dati di progetto e non è gestita dall'app. La pagina Privacy legge
le sole chiavi con prefisso BikeCraft, mostra nomi e dimensioni (non i valori) e
offre la cancellazione esplicita per chiave o totale. Il
pulsante di cancellazione totale elimina solo le chiavi BikeCraft elencate; non
tocca dati di altre applicazioni sullo stesso origin.

Il progetto e il profilo del ciclista restano nel browser. Se l’utente esporta un JSON
o una copia cifrata, il file viene salvato sul suo dispositivo. BikeCraft Online
conserva le revisioni nell’archivio locale del browser.

## Richieste e log dell'hosting

- Il server statico incluso (`serve-static.mjs`) non registra le richieste:
  stampa solo l'indirizzo di avvio.
- Le richieste di rete sono GET di file statici (HTML, JS, CSS, JSON di
  configurazione, WASM). Non ci sono POST, upload o chiamate API: il client
  intercetta `/api/*` nell'adattatore e non le manda in rete.
- Un hosting esterno può registrare IP, data/ora, URL, user-agent e codice di
  risposta secondo la propria configurazione. Questi log sono distinti dai dati
  locali del browser e vanno descritti dal fornitore.
- L’edizione online non esegue lookup geo-IP né usa l’IP per profilazione.
  Il fornitore di hosting tratta l’indirizzo IP per servire i file del sito.

## Configurazione di titolare e provider

Il modello incluso ha lo stato `draft`. La pagina indica «Da definire» per
i dati obbligatori mancanti. La proposta per questa installazione si trova in
[privacy-config.proposta.json](privacy-config.proposta.json).

- `controller.name` e `controller.email` sono i due dati obbligatori del titolare.
- `controller.address`, `controller.pec` e `controller.privacy_contact` sono facoltativi.
  Se omessi, nulli o vuoti, le loro righe restano nascoste in tutte le lingue.
- Per l’hosting servono `hosting.provider`, `hosting.role`, `hosting.server_location`,
  `hosting.logs_enabled`, `hosting.privacy_url` e `hosting.dpa`.
- Se `hosting.logs_enabled` è `true`, la pagina mostra anche `hosting.logs_fields`
  e `hosting.logs_retention`, entrambi obbligatori.
- Per la versione definitiva servono `policy.version`, `policy.updated_at`,
  `policy.effective_at` e `policy.status: "final"`.

La build accetta una configurazione esterna:

```sh
python3 scripts/build_static_bundle.py \
  --privacy-config /percorso/privacy-config.json
```

Se modifichi `privacy-config.json` dopo la build, ricostruisci il bundle per
aggiornare `manifest.json`; i valori non vengono copiati nel manifest.

Se `policy.status` è `"final"` ma manca un campo obbligatorio, la build fallisce.
La pagina calcola comunque lo stato dal file: non si fida del solo flag. Anche
con tutti i campi definiti, la pagina non dichiara conformità legale: ricorda di
fare una revisione.

Questo è l'unico vincolo automatico: uno stato `final` incompleto ferma la
build. Uno stato `draft` non ferma né la build né la pubblicazione; la pagina
lo mostra come informativa provvisoria e il comando locale
`scripts/release_online.py` lo riporta come nota ([online.md](online.md#preparazione-dellaccount)). Decidere quando
l'informativa è definitiva resta al titolare.

## Perché nessun banner

La modalità usa archiviazione tecnica/funzionale e non introduce tracciamento.
Secondo la FAQ Cookie del Garante (punto 12), per i soli cookie tecnici non è
obbligatorio il banner; l'informativa può essere resa nelle modalità ritenute
idonee, qui tramite questa pagina. Analytics e profilazione non sono presenti e
non sono stati aggiunti. Qualsiasi futura introduzione di tracciamento sarebbe
fuori da questa modalità e richiederebbe una valutazione e, se necessario, un
consenso preventivo.

Fonti:

- <https://www.garanteprivacy.it/faq/Cookie>
- <https://www.garanteprivacy.it/home/docweb/-/docweb-display/docweb/9677876>

## Verifica

```sh
python3 -m pytest tests/test_privacy_bundle.py tests/test_static_bundle.py -q
NODE_PATH=/percorso/node_modules node scripts/static_privacy_smoke.cjs \
  --bundle dist/bikecraft-static
```

Il test browser usa un contesto nuovo, senza storage, e verifica:

- nessuna richiesta di terze parti, nessun `POST`/upload, nessun `Set-Cookie`;
- nessuna chiamata `/api/*` in rete e nessun uso di geolocalizzazione;
- nessun Service Worker, Cache Storage o IndexedDB;
- solo le chiavi BikeCraft documentate, con l'archivio creato dal flusso reale;
- pagina Privacy raggiungibile dall'header, stato provvisorio, campi titolare e
  hosting non inventati, inventario reale e cancellazione;
- lingua `en`, `de`, `es`, `fr`, `pt` dal browser e precedenza della preferenza
  salvata.

## Limiti

- La policy resta provvisoria finché titolare, hosting, versione e date non sono
  compilati e approvati.
- Le traduzioni non sostituiscono la versione italiana.
- L'edizione online non gestisce cookie o consenso perché non introduce tracciamento.
- I log di un hosting esterno non sono controllati da questo bundle: vanno
  descritti dal fornitore scelto.
