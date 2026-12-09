# BikeCraft online

BikeCraft ha due edizioni. Questa pagina descrive come costruire, verificare
e pubblicare l’edizione online su Cloudflare.

| Online | [Self-hosted](self-hosting.md) |
| --- | --- |
| Studio nel browser, da un host di file statici | Studio nel browser, da archivio con `start.sh` o Docker Compose |
| Motore WebAssembly nella pagina | Servizio Python locale con core Rust nativo |
| Calcolo e disegno 2D | Calcolo e disegno 2D, CLI, MCP e generazione 3D/CAD |

L'edizione online è una cartella di file: non ha Python, MCP o catene CAD a
runtime, non ha account e non ha un'API. L’edizione self-hosted offre anche MCP e la generazione CAD tramite il servizio locale.

## Confine con l'host

Studio parla con l'host solo attraverso `/api/…`. Nell'edizione online
`static-demo-adapter.js` risponde a quelle richieste dentro la pagina: nessuna
raggiunge la rete. L'inventario completo:

| Richiesta di Studio | Self-hosted | Online |
| --- | --- | --- |
| `GET /api/project` (catalogo, preset, documento iniziale, identità del motore) | Servizio Python | `static-demo-config.json`, generato alla build dal core nativo |
| `/api/new`, `/api/preview`, `/api/front-end` | Core nativo | Core WebAssembly |
| `/api/project-wizard` (procedura classica e wizard bici) | `project_wizard.py` | Stesso contratto nella pagina, calcolo nel core |
| `/api/archive/save`, `list`, `get` | Archivio su disco | `localStorage` del browser: 24 revisioni, 4 MB |
| `/api/import-csv` | `presets.py` | `host-imports.js`: lettura CSV nella pagina, documento dal core |
| `/api/import-bcad` | `bcad.py` | `host-imports.js`: lettura XML nella pagina, quote dal core |
| `/api/tandem-document` | `tandem_document.py` | `host-studies.js` con `project.tandem` |
| `/api/bakfiets-document` | `bakfiets_document.py` | `host-studies.js` con `project.bakfiets` |
| `/api/power-unit-document` | `power_unit_document.py` | `host-studies.js` con `project.power_unit` |
| `/api/beam-document` (apertura e verifica dello studio beam) | `beam_study.py` | `host-studies.js` con `assembly.solve` |
| `/api/build`, `/api/build/*`, `/api/freecad-build`, `/api/step-build`, `/api/beam-build`, anteprima 3D | SolidCraft, FreeCAD, OCP | **Non incluso**: controlli assenti |
| `/api/shared-archive/*`, `/api/public-archive/*` | Servizio relay esterno, solo se configurato all'avvio | **Non disponibile**: nessun relay; controlli assenti come in uno Studio locale senza relay |

L'esclusione riguarda MCP e integrazione 3D/CAD, non le funzioni 2D. Ogni
studio resta utilizzabile; di ciascuno manca solo il comando che genera CAD.
L'archivio dei progetti e la copia cifrata funzionano in locale nel browser;
ricerca, apertura e pubblicazione su archivi condivisi o pubblici passano da
un servizio relay in rete, che questa edizione non possiede. Non è una
funzione ridotta: è un servizio assente, e l'interfaccia non lo propone.

Il resto di Studio (modifica, viste, disegni, export SVG/PDF/DXF/immagini,
libreria parti, template, copia cifrata locale, studio longtail, UCI, sterzo,
sgolature e dime) usa già il Worker WebAssembly in tutte le edizioni.

Una rotta non inclusa risponde comunque `501` con codice `static_unavailable`:
serve a far fallire in modo esplicito un chiamante rimasto indietro, non è il
comportamento che l'utente incontra.

### Capacità dichiarate

Il bootstrap dell'edizione online contiene:

```json
"edition": "online",
"capabilities": {"cad": false, "study_documents": true}
```

`studio.js` legge `capabilities` all'avvio. Una chiave assente vale `true`, quindi
l’host self-hosted offre tutte le capacità quando omette questa chiave. Per ogni
capacità mancante Studio imposta `data-host-…="unavailable"` su `<html>` e
`studio.css` non disegna i punti di ingresso: **Genera 3D**, stato e risultati
3D, anteprima CAD, **Applica sgolature al modello 3D**, **Genera CAD di studio**
ed **Esporta FreeCAD** negli studi tandem e long john, **Genera CAD dello
studio** nello studio beam. `study_documents` dice che l'host convalida e salva
i documenti di studio; un host che non lo fa mostra Tandem e Long John
disattivati con il motivo scritto.
L'`index.html` generato porta gli stessi attributi, così i controlli non
compaiono nemmeno durante il caricamento.

### Parità con l'host di riferimento

Importazioni e documenti di studio sono port nel browser del codice Python.
`scripts/online_host_parity.cjs` avvia il servizio self-hosted e il bundle,
esegue 141 confronti tra i due host: bootstrap, wizard,
nuovo/anteprima/avantreno, CSV tabellare e verticale, file `.bcad`, documenti tandem,
long john, motore/batteria e beam, rifiuti compresi. I numeri sono confrontati entro
una parte su 10⁹ (motore nativo e WebAssembly differiscono negli ultimi bit di
alcune funzioni); disegni, documenti, riferimenti delle evidenze e messaggi
tradotti da Studio devono essere identici.

## Build

Prerequisiti: Python 3.11+, Node.js 18+, Rust 1.93.0 con target
`wasm32-unknown-unknown`, `wasm-bindgen` 0.2.106 (in `build/tools/bin`, nel
`PATH` o indicato con `--wasm-bindgen`).

```sh
python3 scripts/build_static_bundle.py --build-core --build-wasm
```

L'artefatto è `dist/bikecraft-static/`. Contiene gli asset di Studio dichiarati
in `bikecraft.studio.ASSETS`, i due moduli WebAssembly, l'host nella pagina
(`static-demo-adapter.js`, `host-imports.js`, `host-studies.js`), guida e pagina
privacy, più i file che descrivono la build:

| File | Contenuto |
| --- | --- |
| `static-demo-config.json` | Bootstrap: catalogo dei tubi, riferimenti, preset, documento iniziale, identità del motore, capacità |
| `version.json` | Edizione, id della build, commit, versioni del motore, impronta del catalogo |
| `manifest.json` | Commit, strumenti, SHA-256 e dimensione di ogni file, header, limiti |
| `_headers` | Header di risposta per ogni file |
| `serve-static.mjs` | Server statico Node senza dipendenze, per provare la cartella in locale |

**Coerenza.** L'id della build è calcolato dagli input (commit, file, bootstrap)
ed è lo stesso in `index.html` (`<meta name="bikecraft-build">`),
`static-demo-config.json`, `version.json` e `manifest.json`. All'avvio il
Worker verifica inoltre che il motore WebAssembly caricato abbia versione del
contratto, versioni dei generatori e impronta del catalogo scritte nel
bootstrap, e si ferma se non coincidono.

The entry page, bootstrap and other stable URLs revalidate. Studio loads
its CSS, JavaScript modules and WebAssembly under the content
fingerprint recorded as `runtime_path` in the manifest. `_headers` lets the
browser reuse these immutable assets for one year. A change anywhere in the
runtime graph gives it a new path.

Il bundle non contiene percorsi locali né segreti: la build fallisce se ne trova.

## Verifica

Il modo previsto di verificare (e di pubblicare) è il comando locale
`scripts/release_online.py`, descritto in [Rilascio](#rilascio). Le prove che
esegue si lanciano anche una per una, con il bundle costruito e Playwright
risolvibile da Node:

```sh
python3 -m pytest tests/test_static_bundle.py tests/test_privacy_bundle.py tests/test_guide_bundle.py -q
NODE_PATH=/percorso/node_modules node scripts/static_bundle_smoke.cjs
NODE_PATH=/percorso/node_modules BIKECRAFT_PYTHON=python3 node scripts/online_host_parity.cjs
```

`static_bundle_smoke.cjs` avvia solo il server statico incluso, con il registro
delle richieste, e usa l'interfaccia reale in Chromium:

- crea una bici con il wizard, salva e riapre il JSON, archivia una revisione,
  riusa il profilo del ciclista;
- esporta il disegno in SVG e DXF;
- importa un file `.bcad` e lo applica; rivede un CSV con il suo preset;
- modifica una quota, salva, la cambia ancora e riapre il file salvato;
- calcola lo studio tandem, ne salva il documento, lo riapre e ne rifiuta uno
  non valido; apre e verifica un documento beam;
- controlla che i comandi 3D/CAD non siano disegnati (gli studi sì), che l'id
  della build coincida nei quattro file e che una richiesta CAD sia rifiutata;
- verifica sul registro del server che siano arrivate solo richieste `GET` di
  file, nessuna sotto `/api/` e nessuna verso altri domini.

Con `--url <indirizzo> --expect-build <id>` la stessa prova gira contro il
sito pubblicato. Lì non c'è il registro del server: la prova di rete si basa su
ciò che il browser invia (niente sotto `/api/`, niente verso altri domini).

Le prove esistenti per lingua, privacy, guida e studio longtail
(`static_language_smoke.cjs`, `static_privacy_smoke.cjs`,
`static_guide_smoke.cjs`, `studio_longtail_smoke.cjs --static`) restano valide
sul bundle.

## Cloudflare

Il bundle si pubblica com'è, alla radice del sito, con **Workers static
assets**: nessun codice Worker. La configurazione è `wrangler.jsonc` alla radice
del repository:

```jsonc
{
  "name": "bikecraft-online",
  "compatibility_date": "2026-11-01",
  "assets": { "directory": "./dist/bikecraft-static" }
}
```

Cloudflare legge `_headers` dalla cartella degli asset e non lo serve come
file. Il limite per file è 25 MiB (i due `.wasm` sono circa 5 e 6,5 MB) e il
bundle ha meno di 100 file.

### Preparazione dell'account

Fatta una volta, il 16 novembre 2026, per il primo rilascio:

1. **Account Cloudflare con Workers** e sottodominio `workers.dev`
   (`jebysblog`). Il sito risponde su
   <https://bikecraft-online.jebysblog.workers.dev>. Un dominio proprio si può
   collegare in seguito dalla dashboard del Worker.
2. **Token API** con il solo permesso **Account → Workers Scripts → Edit**,
   limitato all'account. È bastato per creare il Worker e caricarne gli asset.
   Il token sta in un file privato della macchina che pubblica, mai nel
   repository o in una chat.

**Privacy.** Non è un passo di sblocco. `src/bikecraft/studio_assets/privacy-config.json` ha
`policy.status: "draft"` e i campi del titolare e dell'hosting a `null`; la
pagina pubblicata lo dichiara come informativa provvisoria e mostra «Da
definire» senza inventare nulla. Il requisito esistente del progetto riguarda
solo lo stato `final`: la build fallisce se è dichiarato `final` e manca un
campo obbligatorio. Il controllo di pubblicazione riporta lo stato come nota e
non si ferma. Campi e regole: [privacy.md](privacy.md).

| Valore | Dove sta | Nel repository |
| --- | --- | --- |
| Nome del Worker `bikecraft-online` | `wrangler.jsonc` | Sì |
| Cartella pubblicata `dist/bikecraft-static` | `wrangler.jsonc` | Sì (la cartella è prodotta dalla build) |
| Versione di Wrangler `4.168.0` | `scripts/release_online.py` | Sì |
| Token API | File privato o `CLOUDFLARE_API_TOKEN` sulla macchina che pubblica | No |
| ID dell'account | `--account-id` o `CLOUDFLARE_ACCOUNT_ID` | No |

Non servono KV, D1, R2, binding, variabili o segreti a runtime. Gli accessi
OAuth in sola lettura usati per esplorare l'account non servono per
pubblicare.

### Rilascio

Il rilascio è il comando locale `scripts/release_online.py`. È la CI/CD
dell'edizione online (vedi [CI/CD](#cicd)): esegue in ordine i controlli che
una CI farebbe e si ferma al primo errore. Per il rilascio serve Node.js
22.12.0 o successivo (requisito di Wrangler 4.168.0), oltre agli strumenti della
build e a Playwright risolvibile da Node. La versione fissata include workerd
1.20261123.1 e supporta anche in locale la data configurata `2026-11-01`.
[Pacchetto Wrangler](https://registry.npmjs.org/wrangler/4.168.0) ·
[Date di compatibilità Workers](https://developers.cloudflare.com/workers/configuration/compatibility-dates/)

1. Albero pulito, inclusi i file non tracciati (esclusi quelli ignorati), e
   `HEAD` registrato (`--expect-commit` lo vincola).
2. Build del core nativo, del WebAssembly e del bundle da quel commit.
3. Test del bundle (manifest, header, identità della build, configurazione)
   e regressioni del comando di rilascio.
4. Prove browser sul server statico incluso: smoke principale, lingua,
   privacy, guida.
5. Parità dell'host nella pagina con il servizio self-hosted.
6. Controllo di pubblicazione: commit, albero pulito, SHA-256 di ogni file
   contro il manifest, un solo id di build ovunque, bundle non cambiato
   durante le prove.
7. `wrangler deploy --dry-run` senza credenziali; nuovo controllo di albero e bundle.
8. Lettura della versione attiva per il rollback e ultimo controllo di albero
   e bundle, poi `wrangler deploy` (non con `--no-deploy`).
9. Indirizzo pubblicato: pagina di Studio, header di `_headers`, `.wasm` come
   `application/wasm` e identico al bundle, `version.json` con la stessa
   build, reindirizzamento di `/privacy.html?lang=` che conserva la lingua,
   smoke browser contro il sito.
10. Risultato della verifica. Id della versione pubblicata e comando di rollback
    sono stampati subito dopo il deploy, anche se la verifica live fallisce.

```sh
# Tutte le verifiche locali: nessuna pubblicazione o richiesta al sito live
NODE_PATH=/percorso/node_modules BIKECRAFT_WASM_BINDGEN=/percorso/wasm-bindgen \
  python3 scripts/release_online.py --no-deploy

# Rilascio
NODE_PATH=… BIKECRAFT_WASM_BINDGEN=… python3 scripts/release_online.py \
  --token-file /percorso/privato/token --account-id <id dell'account>

# Solo il controllo del sito pubblicato
NODE_PATH=… python3 scripts/release_online.py --live-only
```

**Informativa 1.0.** Per revisionare in locale la [proposta](privacy-config.proposta.json)
nello stato finale usare il comando seguente con i prerequisiti di rilascio già
nell’ambiente. La data esplicita consente di riprodurre le schermate del 24 novembre.

```sh
python3 scripts/release_online.py --no-deploy --privacy-final --privacy-release-date 2026-11-24
```

Dopo l’approvazione del titolare, con le credenziali di rilascio già predisposte
nell’ambiente come descritto sopra, il comando di pubblicazione è:

```sh
python3 scripts/release_online.py --privacy-final
```

Il solo parametro `--privacy-final` seleziona la proposta 1.0, imposta
`policy.status` a `final` nella copia di build e usa il giorno UTC di avvio per
`updated_at` ed `effective_at`. Per fissare una data specifica si aggiunge
`--privacy-release-date YYYY-MM-DD`. Le date entrano nel calcolo dell’identificativo
del bundle. Usato da solo, `--privacy-release-date` continua a preparare la proposta
in bozza. Senza opzioni privacy viene utilizzato il modello ordinario in bozza.
Il comando riporta `hosting.logs_enabled` dalla copia effettivamente verificata.

Il comando ricostruisce sempre il bundle; non offre un'opzione per riusare una
build precedente. Ricontrolla `HEAD` e albero prima della pubblicazione, e
confronta l'impronta del bundle dopo le prove e dopo il dry run di wrangler.
Le prove scelgono porte locali libere. Il Python indicato viene anteposto al
`PATH` anche per i sottoprocessi degli smoke; `PYTHONPATH` e il core nativo
sono vincolati a questo checkout.

Il token arriva da `--token-file` o da `CLOUDFLARE_API_TOKEN`. Il comando lo
passa a wrangler solo nell'ambiente di quel processo, non lo stampa e non lo
salva nel repository; i log diagnostici di wrangler stanno in una cartella
temporanea privata, rimossa alla fine. Build e test non ricevono le credenziali.
Se l'uscita di wrangler lo contenesse, il rilascio si fermerebbe senza
mostrarla. `--python` indica un Python che importa `bikecraft` (serve 3.11 o
successivo; predefinito: quello che esegue il comando).

**Tornare indietro.** `npx wrangler@4.168.0 rollback <id della versione
precedente> --config wrangler.jsonc`, con le stesse variabili del token e
dell'account; il comando stampa la riga esatta subito dopo il deploy.
Il target è la versione attiva prima del rilascio, letta in JSON. Se il
traffico è diviso tra più versioni il comando si ferma prima del deploy. La prima
versione (`72d07f94-55ae-4412-87d2-ecc2583ef2fd`) non ha una versione
precedente a cui tornare.

### Primo rilascio

16 novembre 2026: build `9dd8d991585e6cff420d` del commit `515c229`, versione
Worker `72d07f94-55ae-4412-87d2-ecc2583ef2fd`, wrangler 4.86.0. Controllato
sull'indirizzo pubblicato:

- 200 sulla pagina di Studio, con tutti gli header di `_headers`; i due
  `.wasm` come `application/wasm`, byte identici al bundle; `/_headers` e
  `/api/project` rispondono 404.
- `version.json` riporta la build del bundle.
- Cloudflare reindirizza `/privacy.html?lang=de` a `/privacy?lang=de` con
  307: la lingua resta, e la pagina si apre in tedesco, francese e inglese.
- Lo smoke browser completo (`--url`) passa sul sito pubblicato; console
  pulita, nessuna richiesta sotto `/api/` o verso altri domini.

## CI/CD

La CI/CD dell'edizione online è il comando locale `scripts/release_online.py`
([Rilascio](#rilascio)).

GitHub Actions non si usa: il repository è privato, i minuti di Actions sono a
pagamento e non c'è budget. Per questo `.github/workflows/web.yml` è
**dormiente**: non ha trigger `push`, `pull_request` o pianificati, quindi
nessuna esecuzione parte o fallisce da sola. Resta solo come ricetta
di riferimento per un runner, avviabile a mano se un giorno Actions sarà
finanziato:

1. **bundle**: toolchain fissata (Rust 1.93.0, `wasm-bindgen-cli` 0.2.106),
   build sul commit corrente, test Python, prove browser, parità,
   `wrangler deploy --dry-run`, artefatto `bikecraft-online`.
2. **deploy**: solo con l'input `deploy` su `main`, nell'ambiente `online`
   (da creare e limitare a `main`, con i segreti `CLOUDFLARE_API_TOKEN` e
   `CLOUDFLARE_ACCOUNT_ID`). Pubblica l'artefatto verificato, rifiuta un
   bundle da un albero non pulito, non viene annullato da altre esecuzioni.

## Limiti

- **Niente 3D/CAD e niente MCP.** Sono le differenze volute dell'edizione.
- **Niente archivi su relay.** Serve un servizio in rete che l'edizione non ha.
- **Archivio nel browser.** `localStorage`, 24 revisioni o 4 MB. Cancellare i
  dati del sito lo svuota: il JSON salvato è la copia da conservare.
- **Documenti di studio senza preflight CAD.** Tandem e long john salvano il
  documento dopo la convalida del core (configurazione risolta, collegamenti
  del telaio, posa dello sterzo, parete del cassone). La compilazione CAD
  completa avviene nell'edizione che genera il modello, alla riapertura.
- **Testi che citano il 3D.** Alcuni aiuti (carro, sgolature) nominano il
  modello 3D: descrivono dati del progetto usati dall’edizione self-hosted.
- **Studio beam senza i comandi CAD.** L'elenco dei corpi dichiarati usa i
  nomi dei solidi generati dall’edizione self-hosted; qui è una verifica del
  documento.
- **Guida e privacy.** La guida è in italiano. L'informativa è provvisoria
  finché `privacy-config.json` non è compilato ([privacy.md](privacy.md)).
- **Nomi interni.** File e chiavi nati con la demo statica (`static_demo/`,
  `static-demo-*.js`, `bikecraft-static-demo-archive-v1`,
  `dist/bikecraft-static`) restano invariati per non rompere archivi locali e
  prove esistenti.
- **Rilascio da una macchina sola.** Senza CI, la verifica dipende dagli
  strumenti della macchina che pubblica (Node, Playwright, Rust, wasm-bindgen);
  `manifest.json` ne registra le versioni.
- **Aggiornamento a pagina aperta.** Una pagina aperta durante una
  pubblicazione può caricare in ritardo un modulo della build nuova; un
  ricaricamento riallinea tutto.

Dettagli su build, guida e privacy del bundle: [static-demo.md](static-demo.md).
