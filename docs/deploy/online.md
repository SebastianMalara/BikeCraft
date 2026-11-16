# BikeCraft online

BikeCraft esce in tre edizioni. Questa pagina descrive quella online: che cosa
contiene, come si costruisce e si verifica, e come si pubblica su Cloudflare.

| Edizione | Dove gira | Host di Studio | MCP | 3D/CAD |
| --- | --- | --- | --- | --- |
| **Online** | Browser, da un host di file statici | Nella pagina, con il motore WebAssembly | No | No |
| **Self-hosted** | Macchina dell'utente, `bikecraft studio` | Servizio Python locale con motore nativo | Sì | Sì |
| **Desktop** | Applicazione installata | Come self-hosted | Sì | Sì |

L'edizione online è una cartella di file: non ha Python, MCP o catene CAD a
runtime, non ha account e non ha un'API. Self-hosted e desktop restano complete
e non cambiano: il servizio locale non dichiara limiti e Studio offre tutto.

## Confine con l'host

Studio parla con l'host solo attraverso `/api/…`. Nell'edizione online
`static-demo-adapter.js` risponde a quelle richieste dentro la pagina: nessuna
raggiunge la rete. L'inventario completo:

| Richiesta di Studio | Self-hosted / desktop | Online |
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
un host che non dichiara nulla (self-hosted, desktop) offre tutto. Per ogni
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
invia le stesse 131 richieste a entrambi e confronta le risposte: wizard,
nuovo/anteprima/avantreno, CSV tabellare e verticale, BCAD, documenti tandem,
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
bootstrap, e si ferma se non coincidono. `_headers` imposta
`Cache-Control: no-cache` su tutto: dopo una pubblicazione il browser rivalida
ogni file e non mescola moduli di due build.

Il bundle non contiene percorsi locali né segreti: la build fallisce se ne trova.

## Verifica

Con il bundle costruito e Playwright risolvibile da Node:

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
- importa un BCAD e lo applica; rivede un CSV con il suo preset;
- modifica una quota, salva, la cambia ancora e riapre il file salvato;
- calcola lo studio tandem, ne salva il documento, lo riapre e ne rifiuta uno
  non valido; apre e verifica un documento beam;
- controlla che i comandi 3D/CAD non siano disegnati (gli studi sì), che l'id
  della build coincida nei quattro file e che una richiesta CAD sia rifiutata;
- verifica sul registro del server che siano arrivate solo richieste `GET` di
  file, nessuna sotto `/api/` e nessuna verso altri domini.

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

La pubblicazione parte solo a mano e solo dopo questi passi. Nessuno richiede
di scrivere un segreto nel repository o in una chat.

1. **Account Cloudflare con Workers.** Basta il piano gratuito. Se l'account
   non ha mai usato Workers, aprire *Workers & Pages* nella dashboard e
   scegliere il sottodominio `workers.dev`: senza un sottodominio o un dominio
   proprio il Worker non ha un indirizzo pubblico.
2. **Token API per la CI.** Dashboard → *My Profile* → *API Tokens* → *Create
   Token* → token personalizzato con il solo permesso **Account → Workers
   Scripts → Edit**, limitato all'account che pubblica. In alternativa il
   modello *Edit Cloudflare Workers*, più ampio. Che il permesso minimo basti
   per un Worker di soli asset **non è ancora stato provato**: lo conferma il
   primo deploy reale. Se `wrangler deploy` risponde con un errore di
   autorizzazione, rifare il token dal modello.
3. **Ambiente GitHub `online`.** Repository → *Settings* → *Environments* →
   *New environment* `online`. In *Deployment branches and tags* limitare
   l'ambiente al ramo `main`: il workflow pubblica già solo da `main`, e la
   regola dell'ambiente impedisce che un altro workflow o ramo usi i segreti.
   Aggiungere un revisore obbligatorio se la pubblicazione deve essere
   approvata da una persona.
4. **Segreti dell'ambiente `online`.** `CLOUDFLARE_API_TOKEN` (il token del
   passo 2) e `CLOUDFLARE_ACCOUNT_ID` (l'ID mostrato nella dashboard
   dell'account). Da riga di comando, senza che il valore compaia a schermo:

   ```sh
   gh secret set CLOUDFLARE_API_TOKEN --env online   # chiede il valore
   gh secret set CLOUDFLARE_ACCOUNT_ID --env online
   ```

5. **Indirizzo.** Il sito risponde su
   `bikecraft-online.<sottodominio>.workers.dev`: è la scelta predefinita e
   non richiede altro. Un dominio proprio si può collegare in seguito dalla
   dashboard del Worker; non fa parte di questa preparazione.

I passi 3 e 4 si possono automatizzare con `gh` e con il flusso privato dei
segreti: il valore del token non deve passare da una chat o da un file.

**Privacy.** Non è un passo di sblocco. `static_demo/privacy-config.json` ha
`policy.status: "draft"` e i campi del titolare e dell'hosting a `null`; la
pagina pubblicata lo dichiara come informativa provvisoria e mostra «Da
definire» senza inventare nulla. Il requisito esistente del progetto riguarda
solo lo stato `final`: la build fallisce se è dichiarato `final` e manca un
campo obbligatorio. Il job di pubblicazione riporta lo stato come avviso e non
si ferma. Campi e regole: [privacy.md](privacy.md).

| Valore | Dove sta | Nel repository |
| --- | --- | --- |
| Nome del Worker `bikecraft-online` | `wrangler.jsonc` | Sì |
| Cartella pubblicata `dist/bikecraft-static` | `wrangler.jsonc` | Sì (la cartella è prodotta dalla build) |
| `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID` | Segreti dell'ambiente GitHub `online` | No |

Non servono KV, D1, R2, binding, variabili o segreti a runtime. Gli accessi
OAuth in sola lettura usati per esplorare l'account non bastano e non servono
per pubblicare: la CI usa solo il token del passo 2.

La configurazione si controlla senza credenziali e senza pubblicare:

```sh
WRANGLER_SEND_METRICS=false npx wrangler@4 deploy --dry-run --config wrangler.jsonc
```

### Pubblicare

Da GitHub: workflow **Web** → *Run workflow* sul ramo `main` con `deploy`
attivo. Il job `bundle` costruisce e verifica; il job `deploy` scarica quello
stesso artefatto, ricontrolla commit e SHA-256 con `manifest.json`, rifiuta un
bundle costruito da un albero con modifiche non registrate, poi esegue
`wrangler deploy`. È l'unico modo in cui la CI pubblica. Da un altro ramo il
job `deploy` non parte. Una pubblicazione in corso non viene annullata da un
push successivo, e due pubblicazioni non girano insieme.

Da una macchina locale, dopo build e verifica:

```sh
CLOUDFLARE_ACCOUNT_ID=… CLOUDFLARE_API_TOKEN=… npx wrangler@4 deploy
```

### Da controllare alla prima pubblicazione

- Il token con il solo permesso *Workers Scripts → Edit* completa
  `wrangler deploy`, e l'indirizzo `workers.dev` risponde.
- `curl -I https://<sito>/` mostra gli header di `_headers`, e
  `…/wasm/bikecraft_wasm_bg.wasm` ha `Content-Type: application/wasm`.
- `https://<sito>/version.json` riporta l'id della build pubblicata.
- Cloudflare reindirizza `/guide.html` a `/guide` e `/privacy.html` a
  `/privacy` (`html_handling` predefinito). La pagina privacy riceve la lingua
  in `?lang=`: verificare che il parametro sopravviva al reindirizzamento. Se
  non sopravvive la pagina usa comunque la lingua salvata o quella del browser.
- `node scripts/static_bundle_smoke.cjs` prova il bundle con il server incluso;
  una prova contro l'URL pubblicato va fatta a mano la prima volta.

## CI/CD

`.github/workflows/web.yml` parte da solo a ogni push su `main` e a ogni pull
request che tocca l'edizione (motore, asset di Studio, `static_demo/`, script,
esempi, test del bundle, configurazione), e si può avviare a mano.

1. **bundle** (sempre): toolchain fissata (Rust 1.93.0, `wasm-bindgen-cli` 0.2.106),
   build del core nativo, del WebAssembly e del bundle sul commit corrente,
   test Python, prove browser, parità con l'host self-hosted, `wrangler deploy
   --dry-run`. Conserva l'artefatto `bikecraft-online` e le schermate di verifica.
2. **deploy**: solo in un'esecuzione avviata a mano su `main` con l'input
   `deploy`, nell'ambiente `online`. Pubblica l'artefatto verificato, non una nuova
   build.

Push e pull request non pubblicano mai e non usano segreti: il job `deploy`
non esiste in quelle esecuzioni, e una pull request da un fork non riceve
comunque i segreti del repository (il workflow non usa `pull_request_target`). I file dell'edizione desktop e
il suo workflow non sono toccati.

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
  modello 3D: descrivono dati del progetto usati dalle altre edizioni.
- **Studio beam senza i comandi CAD.** L'elenco dei corpi dichiarati usa i
  nomi dei solidi che le edizioni con CAD generano; qui è una verifica del
  documento.
- **Guida e privacy.** La guida è in italiano. L'informativa è provvisoria
  finché `privacy-config.json` non è compilato ([privacy.md](privacy.md)).
- **Nomi interni.** File e chiavi nati con la demo statica (`static_demo/`,
  `static-demo-*.js`, `bikecraft-static-demo-archive-v1`,
  `dist/bikecraft-static`) restano invariati per non rompere archivi locali e
  prove esistenti.
- **Aggiornamento a pagina aperta.** Una pagina aperta durante una
  pubblicazione può caricare in ritardo un modulo della build nuova; un
  ricaricamento riallinea tutto.

Dettagli su build, guida e privacy del bundle: [static-demo.md](static-demo.md).
