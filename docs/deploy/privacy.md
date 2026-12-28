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

Il test `tests/test_privacy_bundle.py` legge le scritture nello storage dal
codice dell'app: una chiave nuova senza riga nell'informativa lo fa fallire.

| Chiave | Area | Finalità | Durata |
| --- | --- | --- | --- |
| `bikecraft-settings` | localStorage | Impostazioni: lingua, tema, colore, unità, scala, pannelli, viste e quote nascoste. | Fino a cancellazione o modifica. |
| `bikecraft.recent-projects.v1` | localStorage | Copie complete di al massimo 8 progetti recenti, con le misure del ciclista. | Fino a sostituzione o svuotamento dalle Impostazioni. |
| `bikecraft-static-demo-archive-v1` | localStorage | Revisioni di progetto, incluso il documento e i dati rider salvati nel progetto. Massimo 24 revisioni/4 MB. | Fino a cancellazione. |
| `bikecraft:component-library:v1` | localStorage | Parti e componenti salvati dall'utente. | Fino a cancellazione/sostituzione. |
| `bikecraft:parts:v1` | localStorage | My parts: the user's own tubes and forks (values, sources, private notes, drafts), the date of the last export and the number of changes since. At most 1 MB. Native editions keep the same data in a file on the computer. Exports for sharing leave the private notes out. | Until deleted or replaced. |
| `bikecraft.stock.v1` | localStorage | Magazzino di officina: tubi disponibili, quantità e lunghezze. | Fino a cancellazione. |
| `bikecraft:photo-calibrations:v1` | localStorage | Calibrazioni foto con nome: impronta e dimensioni dell'immagine, due punti, opacità. L'immagine non è conservata. | Fino a cancellazione. |

Le chiavi delle versioni precedenti non vengono più scritte; restano finché non
si cancellano: `bikecraft:preferences:v1`, `bikecraft.construction.columns.v1`,
`bikecraft:visibility-defaults:v1`, `bikecraft:studio-recovery:v1`,
`bikecraft:studio-builds:v1`, `bikecraft.paletteLayout` (localStorage),
`bikecraft:studio-recovery-reload:v1` e `bikecraft.palettes` (sessionStorage).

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

- BikeCraft online è servito come file statici da Cloudflare.
- Le richieste di rete sono GET di file statici (HTML, JS, CSS, JSON di
  configurazione, WASM). Non ci sono POST, upload o chiamate API.
- Cloudflare riceve ogni richiesta (IP, data/ora, URL, user-agent e codice di
  risposta). Questi dati sono distinti da quelli locali del browser; i log
  conservati si dichiarano nella configurazione del fornitore.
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

The release driver reads the draft template by default. To preview the
final notice from the configured proposal, run:

```sh
python3 scripts/release_online.py --no-deploy --privacy-final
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

## Verification

Run the Online release driver with `--no-deploy` to verify the privacy route
and the rest of the production stage through local Wrangler and Chromium.
Once the bundle is built, run the source and staged privacy checks:

```sh
python3 -m pytest tests/test_privacy_bundle.py -q
```

For a staged notice built with a custom configuration, set
`BIKECRAFT_EXPECT_PRIVACY_CONFIG` to its JSON input.

## Limiti

- La policy resta provvisoria finché titolare, hosting, versione e date non sono
  compilati e approvati.
- Le traduzioni non sostituiscono la versione italiana.
- L'edizione online non gestisce cookie o consenso perché non introduce tracciamento.
- I log di un hosting esterno non sono controllati da questo bundle: vanno
  descritti dal fornitore scelto.
