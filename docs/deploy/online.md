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

## Build and verification

Run the release driver from a clean checkout with Python 3.11+ and pytest,
Node.js with Playwright, the pinned egui Rust toolchain, wasm-bindgen 0.2.130
on PATH, wasm-opt and Brotli.

```sh
python3 scripts/release_online.py --no-deploy --expect-commit HEAD_COMMIT
```

The driver builds the egui Studio into `dist/bikecraft-online/`. The entry,
`version.json` and `manifest.json` carry one build ID. The manifest checks each
file by size and SHA-256. The main and export WASM modules, JavaScript and
fonts live under `a/<hash>/`. The catalog has its own fingerprint under
`c/<hash>.json`. The Online Studio runs in the browser and stores revisions
locally. The Self-hosted service provides account, server archive and CAD
endpoints.

The driver serves the actual production folder with local Wrangler. Chromium
opens the editor, edits a dimension, saves and reopens the project, downloads
a PDF from the cold export worker and recovers from a failed startup. HTTP
checks cover the build stamp, WASM MIME type, bytes and cache policy, and the
privacy route. Only then does the driver run Wrangler's dry run.

## Cloudflare

Il bundle si pubblica com'è, alla radice del sito, con **Workers static
assets**: nessun codice Worker. La configurazione è `wrangler.jsonc` alla radice
del repository:

```jsonc
{
  "name": "bikecraft-online",
  "compatibility_date": "2026-11-01",
  "assets": {
    "directory": "./dist/bikecraft-online",
    "html_handling": "none",
    "not_found_handling": "404-page"
  }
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
| Cartella pubblicata `dist/bikecraft-online` | `wrangler.jsonc` | Sì (la cartella è prodotta dalla build) |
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

The deployment flow snapshots the active Worker version for rollback,
publishes the verified folder, and repeats the HTTP and Chromium checks
against the live address. It prints the Worker version and rollback command
immediately after deployment.

```sh
# Tutte le verifiche locali: nessuna pubblicazione o richiesta al sito live
NODE_PATH=/percorso/node_modules PATH=/percorso/wasm-bindgen-bin:$PATH \
  python3 scripts/release_online.py --no-deploy

# Rilascio
NODE_PATH=… python3 scripts/release_online.py \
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
`PATH` anche per i sottoprocessi degli smoke; `PYTHONPATH` è vincolato a questo checkout.

Il token arriva da `--token-file` o da `CLOUDFLARE_API_TOKEN`. Il comando lo
passa a wrangler solo nell'ambiente di quel processo, non lo stampa e non lo
salva nel repository; i log diagnostici di wrangler stanno in una cartella
temporanea privata, rimossa alla fine. Build e test non ricevono le credenziali.
Se l'uscita di wrangler lo contenesse, il rilascio si fermerebbe senza
mostrarla. `--python` indica un Python con pytest (serve 3.11 o
successivo; predefinito: quello che esegue il comando).

**Tornare indietro.** `npx wrangler@4.168.0 rollback <id della versione
precedente> --config wrangler.jsonc`, con le stesse variabili del token e
dell'account; il comando stampa la riga esatta subito dopo il deploy.
Il target è la versione attiva prima del rilascio, letta in JSON. Se il
traffico è diviso tra più versioni il comando si ferma prima del deploy. La prima
versione (`72d07f94-55ae-4412-87d2-ecc2583ef2fd`) non ha una versione
precedente a cui tornare.

### Retired web Studio and egui preview

Online serves only the egui Studio. The web Studio of Online 1.6.1 and
earlier is retired. Its paths answer 301 to the start page `/`. The list is
`RETIRED_STUDIO` in `scripts/stage_egui_online.py`: `/index.html`, `/index`,
`/favicon.svg`, `/README.txt`, `/serve-static.mjs`,
`/static-demo-config.json`, `/bikecraft-static-manifest.json`,
`/miter-cnc-example.json`, `/miter-cnc-drill-example.json` and everything
under `/_studio/`. The other files that 1.6.1 served (guides, privacy page,
licences, `version.json`) are also part of the egui bundle. Cloudflare
keeps the request's own query string on the `Location` header. No rule adds
one, and `/` itself answers 200 through the internal rewrite, so a redirect
never leads to another redirect. The release driver checks every path, both
locally and on the live address.

The old Studio's project archive (`localStorage` key
`bikecraft-static-demo-archive-v1`) opens in the egui Studio on the same
address. The egui Studio reads that key in the same format and never deletes
it.

The egui preview Worker (`bikecraft-egui-preview`,
`apps/bikecraft-egui/deploy/wrangler.preview.jsonc`) publishes only
`apps/bikecraft-egui/deploy/preview-redirect/`. Every path there answers 301
to `https://bikecraft-online.jebysblog.workers.dev/`. Deploy it from
`apps/bikecraft-egui` with
`npx --yes wrangler@4.168.0 deploy --config deploy/wrangler.preview.jsonc`.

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
  `dist/bikecraft-online`) restano invariati per non rompere archivi locali e
  prove esistenti.
- **Rilascio da una macchina sola.** Senza CI, la verifica dipende dagli
  strumenti della macchina che pubblica (Node, Playwright, Rust, wasm-bindgen);
  `manifest.json` ne registra le versioni.
- **Aggiornamento a pagina aperta.** Una pagina aperta durante una
  pubblicazione può caricare in ritardo un modulo della build nuova; un
  ricaricamento riallinea tutto.

Dettagli su build, guida e privacy del bundle: [static-demo.md](static-demo.md).
