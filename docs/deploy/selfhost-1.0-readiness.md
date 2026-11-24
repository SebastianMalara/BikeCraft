# Verifica dell’edizione Self-hosted per BikeCraft 1.0

24 novembre 2026. Candidata locale **0.1.0**, commit `ee5bb08ebae9b54168afcc7552383924b0ad7650`, da `release/1.0` a `8d9d6bd`. La tabella riporta gli artefatti ottenuti da un singolo gate su albero pulito. L’installazione da archivio, la sessione Studio e il ripristino dei dati sono stati provati prima dell’integrazione della nuova UI. Il titolare deve ancora sciogliere i punti sui diritti prima della distribuzione pubblica. [Procedura di installazione e pubblicazione](self-hosting.md) · [Inventario delle licenze](licenses.md)

## Artefatti consegnati

Directory relativa al worktree: `dist/selfhost-0.1.0-ee5bb08ebae9/`. Le dimensioni sono byte. Per l’immagine si riporta `docker image inspect` (dimensione locale dichiarata dal daemon). Il download da GHCR non è stato misurato.

| Archivio o immagine | Byte | SHA-256 dell’archivio o ID immagine |
| --- | --- | --- |
| bikecraft-selfhost-0.1.0-darwin-arm64-py3.12.tar.gz | 83.439.813 | `6acaa106aed4d5bf77f92f367d8ca6ae384f6fe5645b6991b23fa6fc7abe6cd9` |
| bikecraft-selfhost-0.1.0-linux-aarch64-py3.11.tar.gz | 82.160.194 | `9376ec4be1528d1191f25dace7e4f04ffa4bcaf389768d2228f0d2614e0132cc` |
| bikecraft-selfhost-0.1.0-linux-x86_64-py3.11.tar.gz | 87.844.195 | `6e8a36f83554878a6e6131985c33c4a6bea8ac59eb143768527e6407c955af7b` |
| Immagine linux/arm64 | 717.432.492 | `sha256:c1efa12b39e1ef98a99859c1e15c4195b5eb9491e435e71d3146405f063dd317` |
| Immagine linux/amd64 | 828.476.387 | `sha256:458e53a852aa448f1de0c9c3af363df8c2439d9b02a6dc65e76f123f8089f304` |

`shasum -a 256 -c SHA256SUMS` nella directory di rilascio: 10 voci OK, inclusi i tre archivi offline, i checksum individuali, il manifest, il Compose autonomo e gli avvisi dei pacchetti Debian delle due immagini. `manifest.json` registra i nomi e le versioni di tutti i wheel inclusi, gli ID delle immagini e la toolchain. I tag locali sono `bikecraft-selfhost:0.1.0-ee5bb08ebae9-arm64` e `bikecraft-selfhost:0.1.0-ee5bb08ebae9-amd64`.

Su arm64 è stato provato anche il trasporto offline. `docker save TAG | gzip -1 > ee5-arm-image.tar.gz`: 229.843.540 byte in 55,47 s. `gzip -t ee5-arm-image.tar.gz` e `gzip -dc ee5-arm-image.tar.gz | docker load`: codice 0, tag ricaricato in 70,05 s e identico ID restituito da `docker image inspect`.

## Ambiente e comando di rilascio

`sw_vers -productVersion`, `uname -mr` e `sysctl -n machdep.cpu.brand_string hw.memsize`: macOS 26.6.2, Darwin 25.6.0 arm64, Apple M1 Pro, 16 GiB. `docker version` e `docker compose version`: Docker 29.8.2 e Compose 5.5.0. Il daemon era inizialmente fermo; `orb start` lo ha reso disponibile. `orb config get rosetta` ha restituito `true`, `docker run --rm --platform linux/amd64 debian:13-slim uname -m` ha restituito `x86_64`. Le immagini BikeCraft usano Debian Bookworm, CPython 3.11.18. La prova Linux amd64 gira in traduzione sulla VM arm64, senza hardware Intel o AMD dedicato.

`rustc --version`, `wasm-bindgen --version` e `python --version`: Rust 1.93.0, wasm-bindgen 0.2.106, CPython Mac 3.12.13. `node -p '[process.version,require("playwright/package.json").version]'`: Node 26.3.0 e Playwright 1.61.1. Il gate [Online di base](online-1.0-readiness.md) usa lo stesso tipo di Mac ma una diversa combinazione Node/Playwright. I tempi sono di parete con altre compilazioni in corso e cache Rust riusate.

Dalla radice del worktree, con il venv di build, Chromium e wasm-bindgen preparati come nella guida:

```sh
source build/release-qa/env.sh
export BIKECRAFT_RELEASE_TARGET_DIR="$PWD/build/release-qa/online/target"
/usr/bin/time -p build/package-env/bin/python -u scripts/release_selfhost.py \
  --no-publish --expect-commit ee5bb08ebae9b54168afcc7552383924b0ad7650 \
  --evidence "$HOME/.local/share/ghostex/i/bikecraft-selfhost-ee5bb08"
```

Esito: codice 0 in 810,62 s. Il gate ha compilato da `git archive`, controllato nuovamente HEAD e albero pulito, infine spostato gli artefatti in `dist/`. Sul clone di prova con un file aggiunto, lo stesso entry point con `--no-publish` si è fermato prima della build con `The tree has uncommitted or untracked files`. Nessuna credenziale di pubblicazione richiesta.

| Operazione (secondi) | Mac arm64 | Linux arm64 | Linux amd64 |
| --- | --- | --- | --- |
| Build wheel nativo / Compose build | 158,35 | 131,81 | 127,18 |
| Creazione archivio offline | 4,73 | 8,77 | 24,43 |
| Primo HTTP 200 / Compose healthy | 66,69 | 23,27 | 9,27 |
| Smoke Playwright fino al download STEP | 3,66 | 24,06 | 25,48 |
| CLI --help | 0,72 | 1,69 | 2,44 |
| Seconda installazione Mac / installazione archivio Linux senza rete | 27,04 | 35,77 | 30,79 |
| Riavvio dello stesso volume | — | 16,32 | 6,33 |
| Avvio dal volume ripristinato | — | 7,94 | 5,94 |

I tempi del gate includono la cache BuildKit/Cargo. In una preparazione con cache Cargo vuota, `docker buildx build --platform linux/arm64 --target builder -f deploy/selfhost/Dockerfile .` ha impiegato 14 min 39 s per il core nativo e 13 min 11 s per WASM. In traduzione amd64 i corrispondenti tempi Cargo sono 31 min 29 s e 10 min 12 s. Una misura `docker compose build` arm64 con cache Cargo già popolata ha richiesto 220,06 s. La build Compose della candidata amd64, avviata in parallelo sulla cache Cargo popolata, ha impiegato 271,82 s (`build/release-qa/ee5-prebuild-amd64.log`). BuildKit ha condiviso il lavoro con il comando Compose del gate. Il costo di compilazione riguarda chi produce gli artefatti.

## Prove funzionali eseguite

| Comando o azione nel gate | Criterio osservato |
| --- | --- |
| `tar -xzf ARCHIVIO -C DIRECTORY_VUOTA`, poi `./start.sh --port PORTA` su Mac | Creazione di un venv separato con installazione dal wheelhouse. HTTP 200, Studio aperto da Chromium. Sul pacchetto già installato, anche il comando esatto `./start.sh` senza opzioni ha servito `http://127.0.0.1:8769/` in 1,05 s. |
| `docker compose -p PROGETTO -f deploy/selfhost/compose.yaml build`, poi `up --no-build --wait` su arm64 e amd64 | Immagine con architettura attesa e servizio healthy. Richieste anonime a `/`, `/api/project` e al WASM: HTTP 401. `exec -T studio cat /data/studio.password` ha fornito la password in un file locale privato. L’accesso Basic come `bikecraft` è riuscito su entrambi. |
| `BIKECRAFT_STUDIO_URL=URL BIKECRAFT_UX_ARTIFACTS=DIR node scripts/selfhost_smoke.cjs` per ciascuna delle tre sessioni, con `BIKECRAFT_SMOKE_PASSWORD_FILE` per Compose | Importato `road.json`, cambiato reach 385→390 mm, salvato JSON, cambiato a 395, riaperto il JSON e confermato l’abbandono della modifica. Confronto dell’intero documento superato, reach tornato a 390. Scaricati SVG e STEP con nove BREP. Nessun errore JavaScript in pagina. |
| `bikecraft --help` e sessione MCP stdio con `bikecraft-mcp`; in Compose tramite `docker compose exec -T studio …` | Help con codice 0 per tutti. Client MCP Python: `initialize` e `tools/list` hanno restituito il server BikeCraft e 161 strumenti in ciascun ambiente. |
| `python -m pytest -q tests/test_selfhost.py` con il core estratto dal wheel | 17 passed in 2.20s. |
| `sh build/release-qa/clean-linux/run.sh ARCH ARCHIVIO` su basi Debian private senza BikeCraft e con le sole librerie di sistema documentate | `docker run --rm --network none --platform linux/ARCH`: import assente prima dell’installazione. Estrazione, `./start.sh --install-only`, `bikecraft --help`, `bikecraft-step-ocp /road.json /tmp/clean.step`, poi `./start.sh --port 28769`. HTTP 200 con motore 0.1.0 e STEP con nove solidi. Installazioni e prove in 50,86 s (arm64) e 56,63 s (amd64). |
| `python -I build/release-qa/read_step.py native/model.step arm64/model.step amd64/model.step` con il Python dell’archivio installato e i tre download reali | `STEPControl_Reader.ReadFile`, `TransferRoots` e un’enumerazione `TopAbs_SOLID` hanno aperto e contato nove solidi per ogni file. Dimensioni: macOS 148.942 byte, arm64 148.947 byte, amd64 148.806 byte. |

### Arresto, backup, ripristino e aggiornamento

**Archivio.** A partire dal JSON salvato dal browser, `bikecraft archive save edited.json` ha creato la revisione `9cc1ce25bc3772cd3320490a4c2333cec09b046b2ea44be216374524ef245c3c`. Con Studio fermo, `tar -czf data.tar.gz data`, nuova estrazione del pacchetto, `tar -xzf data.tar.gz` e `./start.sh --install-only` hanno creato una seconda installazione. Con `BIKECRAFT_OUTPUT_DIR` impostato su quella nuova, `bikecraft archive get REVISIONE` ha restituito il documento salvato. Il confronto SHA-256 dello STEP presente nel backup e del download era identico.

**Compose.** Per entrambe le CPU il gate ha salvato la revisione dal container, eseguito `docker compose down` e `docker compose run --rm -T --no-deps studio tar -C /data -cf - . > data.tar`. Dopo `up --no-build --wait` sullo stesso progetto, `bikecraft archive get REVISIONE` ha riaperto il documento. La seconda prova ha eseguito `tar -C /data -xf - < data.tar` in un volume vuoto con un altro nome di progetto, poi `up --wait`. Confronti del JSON completo, dello SHA-256 dello STEP e della password tutti superati in entrambi i cicli. Le password non compaiono nel rapporto. I volumi generati dal gate sono stati eliminati solo dopo le verifiche.

**Aggiornamento reale da una build precedente.** Archivio Mac e immagine arm64 già costruiti per `9bc271c`, prima della nuova procedura di rilascio. Con i vecchi binari: `bikecraft archive save old-project.json`, poi `archive get REVISIONE`. Il progetto “Upgrade novembre”, reach 386 mm, aveva revisione `fb9c9d3773999187bded27cc072ed2e9a3bd2a9036cae345e472ea117adde6d8`. Backup a servizi fermi. Sul Mac: estrazione della candidata in una nuova cartella, `tar -xzf mac-backup.tar.gz`, `./start.sh --install-only`, `archive get`, `cmp` dei due JSON e `bikecraft normalize`: installazione 63,55 s, confronto identico, nome e reach conservati. Nel progetto Compose della vecchia immagine: `BIKECRAFT_IMAGE=TAG_CANDIDATA docker compose up --no-build --pull never -d --wait`, `exec -T studio bikecraft archive get REVISIONE`, confronto del JSON e di `sha256sum /data/studio.password`, poi `down`. Stessi confronti dopo avere ripristinato il backup originale in un altro progetto. Codice 0 in 17,52 s per i due cicli. Il test di migrazione fra build diverse riguarda macOS e Linux arm64. Per amd64 il ripristino è tra due istanze della candidata.

## Versioni, avvisi e bundle Online

- `python -m pytest -q tests/test_selfhost.py tests/test_wheel_build_isolation.py tests/test_release_online.py`: 44 superati in 10,72 s. Il test Studio che confronta la versione del motore con quella del pacchetto è passato anche isolatamente (1,41 s).
- In una copia temporanea è stata modificata soltanto `[workspace.package].version` a `0.1.17`. `cargo metadata --no-deps --format-version 1`, build del wheel Hatch e `PYTHONPATH=src python -c 'import bikecraft; print(bikecraft.__version__)'` hanno restituito 0.1.17 per le sei crate del workspace, il wheel e Python. Nel ramo di consegna resta **0.1.0**.
- Per ciascuno dei tre archivi, `verify_archive` nel comando di rilascio ha confrontato la versione del pacchetto, i METADATA del wheel e l’espressione `MIT OR Apache-2.0`. `LICENSE-MIT`, `LICENSE-APACHE` e `NOTICE` risultano identici byte per byte alla radice sia nel tar che in `*.dist-info/licenses/`. La verifica indipendente `python3.12 build/release-qa/verify-archives.py` ha controllato tutti i 41 hash interni per archivio e confrontato anche il testo integrale dell’inventario e degli avvisi aggregati, sia nel tar che nel wheel. Controllata anche l’assenza dei prefissi di percorso privati del builder nei binari nativi e nei due WASM.
- `scripts/build_static_bundle.py --source build/release-qa/online --build-core --build-wasm` ha compilato i runtime al commit `719c718`. Dopo il solo aggiornamento degli avvisi, `scripts/build_static_bundle.py --source build/release-qa/online --out dist/bikecraft-static` li ha riusati a `ee5bb08`. Bundle Online locale con 103 file, 16.039.445 byte, build ID `216e27f7a2db96ab3225`. `jq` su `version.json` e manifest ha restituito prodotto e motore 0.1.0. `pytest -q tests/test_static_bundle.py`: 9 superati in 1,82 s.
- `sh build/release-qa/verify-images.sh dist/selfhost-0.1.0-ee5bb08ebae9`: per ogni immagine, `sha256sum` su entrambi i testi di licenza, NOTICE, inventario e avvisi aggregati. Confrontati con i file del bundle Online e i tre originali alla radice: identici. `importlib.metadata.distributions()` ha elencato anche i quattro pacchetti Python della base ufficiale. I file `debian-*.txt` allegati sono generati dal contenuto reale di ciascuna immagine.

## Scostamenti corretti e limiti

- La vecchia documentazione indicava la build locale come sola strada. La nuova descrive esattamente cosa deve consegnare il distributore privato, come verificare il checksum e come usare il Compose autonomo con le immagini locali. I comandi GitHub Releases e GHCR sono documentati per il titolare. Nessun push, tag, download pubblico o cambio di visibilità è stato eseguito.
- Il pacchetto ora indica versione, architettura e minor CPython nel nome. Su Linux servono le librerie GL, GLU e OpenMP indicate nella guida. I due JSON longtail richiesti da Rust con `include_str!` mancavano nel contesto del builder Docker. Il Dockerfile ora li copia e le due immagini completano la build.
- `./start.sh` attende richieste sulla porta scelta; aprire l’URL nel browser è un passo esplicito. In Studio, Salva scarica il progetto sul dispositivo del browser. Revisioni archiviate, password del server e STEP sono dati separati. La guida distingue cosa salvare, quando fermare i processi e come mantenere lo stesso volume Compose.
- Nella prima prova Playwright si fermava dopo 60 s: la seconda modifica rendeva necessario confermare la sostituzione del documento. Lo smoke ora accetta quel dialogo e confronta l’intero progetto. Una prima ispezione del wheel macOS aveva inoltre rilevato percorsi assoluti locali. La build usa ora il remapping Rust e il gate ispeziona il risultato. Una candidata intermedia è stata fermata intenzionalmente dopo le prove Mac e arm64 per incorporare l’inventario aggiuntivo dell’immagine di base.
- Restano da provare hardware Linux x86_64 nativo, download GitHub e pull GHCR da una macchina esterna dopo l’apertura. La procedura è stata provata sul commit indicato, con il relativo Studio. Ripetere il gate integrale sul commit che integra la nuova interfaccia prima di promuoverlo.

## Diritti da chiudere prima della pubblicazione

Il modello letto in `/Applications/SolidCraft.app/Contents/Resources/Licenses/` usa MIT OR Apache-2.0 per il codice e tratta a parte il marchio. Per BikeCraft restano da confermare il titolare «BikeCraft contributors» e la scelta su nome, logo e interfaccia. Nell’inventario rimangono visibili le condizioni dei componenti binari di terze parti: i binding OCP sono Apache-2.0, il kernel OCCT è LGPL-2.1 con eccezione. Nel gate storico mancava lo specchio dei sorgenti. L’audit successivo ha identificato le revisioni, raccolto gli avvisi e predisposto la consegna dei sorgenti effettivi per OCCT, FreeImage, LibRaw e la base Docker. Le proposte per le fonti dei cataloghi sono ora nell’inventario. La candidata conserva questi materiali. [Inventario e fonti](licenses.md)

## Evidenze locali

Dal worktree: `build/release-qa/ee5.log` contiene comandi, tempi ed esiti del gate, `build/release-qa/postflight.log`, `clean-linux/ee5-*.log` e `upgrade/ee5-*.log` sotto la stessa directory contengono le prove indipendenti. In `~/.local/share/ghostex/i/bikecraft-selfhost-ee5bb08/` si trovano l’indice HTML delle schermate a 1650×1000 e, separati per piattaforma, `result.json`, il progetto, l’SVG e lo STEP. Questi file restano locali.


## Gate da rieseguire sul commit finale Studio e SolidCraft 0.48.1

Dopo l’integrazione della nuova interfaccia e della compatibilità CAD, usare il checkout pulito di **quel** commit con i prerequisiti della [guida del builder](self-hosting.md). La seguente sequenza fissa la revisione per entrambe le prove. Il gate CAD completo usa l’eseguibile SolidCraft installato sul Mac e conserva gli esiti dei test reali. Il gate Self-hosted genera i tre archivi, due immagini, il tar dei sorgenti e le evidenze browser. Le due edizioni non richiedono SolidCraft per lo STEP OCP.

```sh
set -eu
candidate=$(git rev-parse --verify HEAD)
test -z "$(git status --porcelain --untracked-files=all)"
export BIKECRAFT_PY312="$PWD/build/package-env/bin/python"
export BIKECRAFT_SOLIDCRAFT_CLI=/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli
test "$("$BIKECRAFT_SOLIDCRAFT_CLI" --version)" = "solidcraft-cli 0.48.1"
./scripts/verify-cad-local.sh "$candidate" --full
evidence="$HOME/.local/share/ghostex/i/bikecraft-selfhost-$candidate"
/usr/bin/time -p "$BIKECRAFT_PY312" -u scripts/release_selfhost.py \
  --no-publish --expect-commit "$candidate" --linux arm64 amd64 --evidence "$evidence"
version=$("$BIKECRAFT_PY312" -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["workspace"]["package"]["version"])')
release="dist/selfhost-$version-$(git rev-parse --short=12 "$candidate")"
(cd "$release" && shasum -a 256 -c SHA256SUMS)
jq -e --arg commit "$candidate" '.commit == $commit and (.archives | length == 3) and (.images | length == 2) and (.corresponding_sources.bytes > 0)' "$release/manifest.json"
```

Registrare `BIKECRAFT_WASM_BINDGEN` e `NODE_PATH` se si usano i tool locali condivisi, stato delle cache, versione browser e se amd64 è emulato. Confrontare con `ee5bb08`:

| Controllo | Baseline del 24 novembre | Esito richiesto sulla candidata |
| --- | --- | --- |
| Durata del gate e delle sue fasi | 810,62 s con cache. Primo avvio 66,69 s Mac, 23,27 s Compose arm64, 9,27 s Compose amd64 | Registrare tempi separati per build, installazione, smoke, backup/ripristino e preparazione dei sorgenti. Spiegare gli scostamenti tenendo conto del carico e della cache. |
| Byte degli archivi e immagini locali | Mac 83.439.813, Linux arm64 82.160.194, Linux x86_64 87.844.195. Immagini 717.432.492 e 828.476.387 | Confrontare `.archives[].bytes` e `.images[].bytes`; distinguere l’aumento degli avvisi e il nuovo tar dei sorgenti. Verificare tutti gli hash della nuova release. |
| Studio e MCP | Modifica 385→390 mm, salvataggio e riapertura, SVG, zero errori JS. `initialize` e `tools/list` restituivano 161 strumenti su ciascuna installazione | Ripetere il flusso con la UI integrata e verificare nomi e motivazione di eventuali variazioni nel numero di strumenti nel log. Confrontare anche la revisione e la password dopo ripristino. |
| OCP e SolidCraft | Nove solidi in ciascuno dei tre download OCP | Rileggere i tre `model.step` con `OCP.STEPControl.STEPControl_Reader`, trasferire le radici e contare `TopAbs_SOLID`. Nel gate CAD completo verificare la versione 0.48.1 e i testimoni SolidCraft reali in `build/local-cad-verification/`. Conservare esiti e log di entrambi i gate. |

Con le variabili della stessa shell, questo controllo rilegge i download con l’immagine già verificata. Stampa piattaforma, byte e solidi per il confronto.

```sh
image_tag=$(jq -er '.images[] | select(.platform=="linux/arm64") | .image' "$release/manifest.json")
docker run --rm -i --network none --platform linux/arm64 -v "$evidence:/evidence:ro" "$image_tag" python - <<'PYTHON'
from pathlib import Path
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
for platform in ('native', 'arm64', 'amd64'):
    path = Path('/evidence') / platform / 'model.step'
    reader = STEPControl_Reader()
    assert reader.ReadFile(str(path)) == IFSelect_RetDone
    assert reader.TransferRoots() > 0
    solids = TopExp_Explorer(reader.OneShape(), TopAbs_SOLID)
    count = 0
    while solids.More():
        count += 1
        solids.Next()
    print(platform, path.stat().st_size, count)
    assert count == 9
PYTHON
```

Le cifre della baseline sono misure, non soglie di regressione automatiche. Questa nota prepara la verifica del futuro commit integrato; quel risultato deve essere registrato sulla revisione effettivamente candidata.

## Verifica dell’audit binario e dei cataloghi

Commit `e29a4018172fff5eb27930393bf5b910c8d4d055`, ramo derivato da `release/1.0` a `a668d1b`. Il comando `python scripts/release_selfhost.py --no-publish --expect-commit e29a4018172fff5eb27930393bf5b910c8d4d055 --source-cache "$PWD/build/legal/mirror"` con destinazione evidenze dedicata ha completato il gate in 342,94 s. La matrice comprende tre archivi e due immagini. I tre smoke browser hanno salvato e riaperto il progetto con il reach modificato, scaricato SVG e STEP da nove solidi e completato senza errori JavaScript. La rilettura indipendente con il comando OCP qui sopra ha confermato nove solidi nei file Mac (148.942 byte), Linux arm64 (148.947) e Linux amd64 (148.806). MCP ha restituito 161 strumenti in ciascuna installazione. Il riavvio e il ripristino su Linux hanno conservato progetto, STEP e password. Su macOS `tests/test_selfhost.py` ha superato 17 test.

- Archivio `bikecraft-selfhost-0.1.0-darwin-arm64-py3.12.tar.gz`, 84.211.028 byte.
- Archivio `bikecraft-selfhost-0.1.0-linux-aarch64-py3.11.tar.gz`, 82.927.934 byte.
- Archivio `bikecraft-selfhost-0.1.0-linux-x86_64-py3.11.tar.gz`, 88.613.435 byte.
- Immagine linux/arm64, 720.919.149 byte.
- Immagine linux/amd64, 831.963.044 byte.

Il tar `bikecraft-corresponding-sources-e29a4018172f.tar` misura **1.159.208.960 byte**, SHA-256 `0c16e15b95003d3a3223aa021cd78dfd7df50ca2eebea4c6e95de8181110ee8d`. In `build/legal/verify-delivery.py` è stato riaperto il tar e ricalcolato il digest di ciascuno dei 409 file elencati nel TSV. Il confronto ha incluso l’inventario leggibile, il registro sorgenti e gli avvisi in ogni tar binario, nel wheel al suo interno, in ogni immagine installata e nel bundle Online. `shasum -a 256 -c SHA256SUMS` ha validato tutti gli undici allegati. Per ricostituire una cache anche quando cambia un mirror a monte, estrarre il tar consegnato in una cartella vuota e passarla a `--source-cache`: ogni file viene nuovamente verificato.

- `python3.12 build/legal/uuids.py` ha confrontato gli UUID delle 26 dylib ausiliarie con i 20 pacchetti conda della build ufficiale Mac. `python3.12 build/legal/verify-recipes.py` ha confrontato byte per byte, fra ricetta nel pacchetto e sorgente consegnato, 13 patch/script per FreeImage, due per FreeType e uno per LibRaw.
- `python3.12 build/legal/relink.py` ha caricato librerie OCCT, FreeImage e LibRaw modificate in copie private su Mac e nelle immagini Linux arm64 e amd64. Tutte e tre hanno generato uno STEP con nove solidi. Su amd64 la prova è stata eseguita sotto Rosetta.
- `BIKECRAFT_STATIC_BUNDLE="$PWD/dist/legal-online-e29a401" python -m pytest -q tests/test_static_bundle.py tests/test_release_online.py tests/test_wheel_build_isolation.py tests/test_selfhost.py` ha superato 57 test. Il primo tentativo di audit statico si riferiva al bundle precedente nel percorso predefinito. La ripetizione ha indicato esplicitamente il bundle della revisione corretta.
- Un confronto in Python fra gli URL di `catalog.json`, i riferimenti `evidence` di `component_library.json` e le righe della tabella ha verificato una riga per ciascuno dei 69 URL distinti. Le decisioni proposte e le fonti con accesso limitato sono nell’[inventario](licenses.md).
- `/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli --version` ha restituito `solidcraft-cli 0.48.1`. La compatibilità dell’interfaccia integrata deve essere provata sul commit finale con il gate CAD completo indicato sopra.

Log locali in `build/legal/gate-e29.log` e `build/legal/delivery.log`. Schermate e download in `~/.local/share/ghostex/i/bikecraft-selfhost-e29a401/`. I comandi di pubblicazione rimangono riservati al titolare.
