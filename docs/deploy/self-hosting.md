# BikeCraft sul proprio computer o server

Due modi per installare l’edizione completa: Studio web, host Python, core Rust,
WASM, CLI, MCP e STEP diretto OCP. Nessun account o GitHub Actions richiesto.
Il repository è privato e gli archivi e le immagini Docker si preparano
localmente. Dal checkout si può costruire un archivio o un’immagine con i
comandi riportati sotto. Quando i pacchetti saranno distribuiti, procurarsi
l’archivio per la propria piattaforma e il relativo checksum, oppure
l’immagine Docker e il file Compose della stessa versione. Il distributore
consegna anche il tar dei sorgenti corrispondenti indicato dal manifest.

| Scelta | Requisiti e piattaforme |
| --- | --- |
| Archivio con `start.sh` | Python con `venv`/pip della versione in `PYTHON_VERSION`; macOS Apple Silicon oppure Linux arm64/x86_64 |
| Docker Compose | Docker e Compose; server/NAS Linux arm64/x86_64 oppure Docker su Mac |

I wheel Linux non sono `manylinux`: usare la distribuzione del builder (Debian 12
nel container) o costruire sulla destinazione. Windows nativo e Mac Intel non
sono coperti. Ogni archivio vale per la piattaforma e versione Python indicate.
Su Linux il pacchetto locale richiede anche le librerie OCP di sistema:
su Debian/Ubuntu `sudo apt-get install libgl1 libglu1-mesa libgomp1`.

## Computer personale

Nel nome dell’archivio, `darwin-arm64` identifica Apple Silicon,
`linux-aarch64` e `linux-x86_64` le due architetture Linux. Il suffisso
`pyX.Y` indica la versione minore **CPython** richiesta, con `venv` ed
`ensurepip` (su Debian installare `python3-venv`). Il pacchetto estratto
riporta piattaforma e versione in `package.json` e la sola versione Python
in `PYTHON_VERSION`. Il file
`manifest.json` accompagna l’insieme degli artefatti della matrice di rilascio.
Conservare l’archivio e il suo file `.tar.gz.sha256` nella stessa directory.
Verificare il checksum e scegliere una directory di estrazione vuota. Nel
comando seguente, sostituire il nome con quello dell’archivio da installare.

```sh
archive=bikecraft-selfhost-1.3.2-darwin-arm64-py3.12.tar.gz
shasum -a 256 -c "$archive.sha256"  # Linux: sha256sum -c "$archive.sha256"
mkdir bikecraft-install
tar -xzf "$archive" -C bikecraft-install
cd "bikecraft-install/${archive%.tar.gz}"
```

Da qui avviare Studio:

```sh
./start.sh
```

Aprire **http://127.0.0.1:8769**. Il primo avvio verifica gli hash e installa in
`.runtime/` le dipendenze incluse, **senza download né Rust**. Aprire l’indirizzo manualmente nel browser. Ctrl-C arresta Studio.
Se la porta è occupata: `./start.sh --port 8879`. Per scegliere Python:
`BIKECRAFT_PYTHON=/percorso/python3.12 ./start.sh`.

Studio resta su loopback e mantiene il token di sessione. Non esporre questo
comando con un proxy: per la rete usare la modalità autenticata sotto.
`data/` contiene archivio e artefatti CAD; conservare anche i JSON scaricati dal
browser. Il pulsante Salva scarica un JSON sul computer del browser. L’archivio delle
revisioni e gli STEP generati dall’host sono invece in `data/`.

```sh
./start.sh --install-only
export BIKECRAFT_OUTPUT_DIR="$PWD/data"
.runtime/*/bin/bikecraft --help
.runtime/*/bin/bikecraft-mcp
```

MCP usa **stdio**. Avviato a mano attende messaggi JSON-RPC e resta silenzioso.
Nel client usare il percorso assoluto del comando restituito da
`./start.sh --install-only` (il Python del venv), argomenti
`-I -m bikecraft.server` e `BIKECRAFT_OUTPUT_DIR` assoluto per condividere
l’archivio con Studio.

### Backup, ripristino e aggiornamento dell’archivio

Fermare Studio e gli altri processi CLI/MCP che scrivono nella stessa cartella.
Dalla directory del vecchio pacchetto:

```sh
tar -czf ../bikecraft-data.tar.gz data
```

Salvare separatamente i JSON scaricati dal browser. In una directory nuova,
verificare ed estrarre l’archivio della versione desiderata come sopra.
Dall’interno del nuovo pacchetto:

```sh
tar -xzf /percorso/bikecraft-data.tar.gz
./start.sh --install-only
BIKECRAFT_OUTPUT_DIR="$PWD/data" .runtime/*/bin/bikecraft archive list
./start.sh
```

Riaprire una revisione e controllare gli STEP in `data/step-studio/`.
Conservare vecchio pacchetto e backup per il rollback. Ogni directory deve
creare il proprio venv. La verifica di rilascio reinstalla la stessa versione
in una seconda directory e confronta il progetto riaperto e l’hash dello STEP.

## Docker sul server

Quando le immagini saranno pubblicate, scaricare `compose.yaml` dalla stessa release.
Nella directory che lo contiene:

```sh
docker compose -p bikecraft pull
docker compose -p bikecraft up -d --wait
docker compose -p bikecraft exec studio cat /data/studio.password
```

Per usare un’immagine locale verificata dal distributore, procurarsi anche
il `compose.yaml` autonomo prodotto dalla stessa build. Per trasferire
l’immagine offline, sul builder eseguire
`docker save "$BIKECRAFT_IMAGE" | gzip > bikecraft-image.tar.gz` con il tag
per la CPU del server indicato nel manifest. Sul server:

```sh
gzip -dc bikecraft-image.tar.gz | docker load
# Impostare il tag esatto mostrato da docker load, anche per i comandi successivi
export BIKECRAFT_IMAGE='TAG_LOCALE_DAL_MANIFEST'
docker compose -p bikecraft up --no-build --pull never -d --wait
docker compose -p bikecraft exec studio cat /data/studio.password
```

Per compilare dai sorgenti, dalla radice del checkout:

```sh
export COMPOSE_FILE=deploy/selfhost/compose.yaml
docker compose -p bikecraft build
docker compose -p bikecraft up --no-build -d --wait
docker compose -p bikecraft exec studio cat /data/studio.password
```

Aprire **http://127.0.0.1:8769**, utente **bikecraft**, password letta da
`/data/studio.password`. Viene generata al primo avvio e conservata in
`/data/studio.password`; i log del servizio non la mostrano. Il build scarica
toolchain e dipendenze. Su macchine con poca memoria usare
`docker compose -p bikecraft build --build-arg CARGO_BUILD_JOBS=1`.

La porta pubblicata è **solo 127.0.0.1**. Il bind interno `0.0.0.0` del Compose è
protetto da password su tutte le risorse, incluso il rilascio del token; il token
continua a essere richiesto per le operazioni Studio. Il container gira come
UID/GID 10001, con filesystem di base in sola lettura e `/data` e `/tmp` scrivibili.

```sh
docker compose -p bikecraft ps
docker compose -p bikecraft logs --tail=30
docker compose -p bikecraft exec studio bikecraft --help
docker compose -p bikecraft down
docker compose -p bikecraft up --no-build -d --wait
```

Conservare il nome di progetto `-p bikecraft` per ritrovare lo stesso volume.
Per MCP configurare il client con `docker compose -p bikecraft -f
/percorso/compose.yaml exec -T studio bikecraft-mcp`, con container avviato.

### Backup, ripristino e aggiornamento Docker

I seguenti comandi usano la configurazione Compose scelta sopra e una directory
privata del server. Il backup contiene anche la password. Chiudere i client MCP
e fermare Studio prima della copia.

```sh
umask 077
docker compose -p bikecraft down
docker compose -p bikecraft run --rm -T --no-deps studio tar -C /data -cf - . > bikecraft-data.tar
```

Per aggiornare, conservare vecchia configurazione, riferimento immagine e
backup. Scaricare il Compose della nuova versione, eseguire `pull` (o caricare
la nuova immagine offline e impostare `BIKECRAFT_IMAGE`), quindi
`docker compose -p bikecraft up --no-build -d --wait`. Dal checkout, usare
la nuova revisione, `build` e lo stesso `up`. Riaprire le revisioni salvate.
Per provare il ripristino senza sovrascrivere il volume originale, usare un
nome di progetto nuovo, con Studio fermo oppure su un’altra porta:

```sh
docker compose -p bikecraft-ripristino run --rm -T --no-deps studio tar -C /data -xf - < bikecraft-data.tar
docker compose -p bikecraft-ripristino up --no-build -d --wait
docker compose -p bikecraft-ripristino exec studio bikecraft archive list
```

Usare la password originale. Il processo estrae come UID/GID 10001 e conserva
il modo 0600 del file. `down` conserva il volume. **`down -v` cancella i dati.**
Per il rollback usare il backup precedente all’aggiornamento con la sua
immagine. Per ruotare la password, a servizio fermo rimuovere soltanto il
file `studio.password` dal volume, poi riavviare.

## Accesso da un altro computer: opt-in

Preferire un tunnel SSH, lasciando il Compose invariato:

```sh
ssh -N -L 8769:127.0.0.1:8769 utente@server
```

Aprire http://127.0.0.1:8769 sul client e usare la password di Studio. Per un
reverse proxy HTTPS sul server lasciare il publish su loopback e impostare
`BIKECRAFT_PUBLIC_ORIGIN=https://bici.example` prima di `docker compose … up -d`.
Il proxy deve preservare **Host**, `Authorization` e `Origin`; timeout almeno
180 secondi per CAD. Studio non si fida di `X-Forwarded-*`.

L’accesso remoto supportato usa un tunnel SSH oppure un reverse proxy HTTPS.
**Impostare un’origine `https://` non abilita TLS in Studio**: il certificato e la
cifratura devono essere gestiti dal proxy. Non pubblicare direttamente la porta
HTTP del container su Internet. Per prove controllate in LAN, HTTP diretto è
rifiutato salvo l’override esplicito `BIKECRAFT_ALLOW_INSECURE_HTTP=1` (oppure
`--allow-insecure-http` senza Docker): trasmette password e progetti in chiaro.
L’override richiede anche un bind pubblicato e un’origine corrispondente; non è
una configurazione remota supportata. Se si cambia `BIKECRAFT_PORT`, aggiornare
anche `BIKECRAFT_PUBLIC_ORIGIN`. Host e origine devono corrispondere esattamente.
Senza Docker usare il Python del pacchetto con `-I -m bikecraft.selfhost
--listen 127.0.0.1 --origin https://bici.example --password-file /percorso/data/studio.password`
dietro al proxy locale, impostando anche `BIKECRAFT_OUTPUT_DIR`.
`bikecraft studio` conserva il comportamento locale.

Conservare la password generata (32 byte casuali), oppure usarne una di casualità
comparabile: lunghezza e varietà di caratteri non garantiscono da sole entropia.
Il file deve appartenere all’utente del processo, avere permessi **0600** ed essere
un file regolare senza link; Studio rifiuta file non conformi prima di servire.
Dopo 20 accessi falliti in 60 secondi risponde 429 per il resto della finestra,
anche agli accessi corretti e al healthcheck. Il limite è globale, valido anche
dietro proxy; non memorizza indirizzi client. Attendere 60 secondi e riprovare.

È un ambiente condiviso fra persone fidate: una password, un archivio, nessuna
separazione fra utenti. La modalità server ammette al massimo 16 connessioni
contemporanee, con scadenze assolute di 10 s per gli header e 15 s per il corpo.
Compose limita il processo a 2 GiB e 128 PID; gli export CAD possono richiedere
più memoria su progetti grandi: adeguare il limite alla macchina, se necessario.

## Multi-user mode

Enable this mode to give each member a named account and a private project archive.
A local operator initializes the data folder and chooses the first administrator's password.
Pause Studio and any local CLI or MCP writers, then back up the existing data folder
before the first migration. The old archive stays on disk. Browser-downloaded JSON
can be opened and archived from the new account, and a personal parts library can
be exported from the old browser and imported by an administrator.

For the extracted archive, run these commands from its directory:

```sh
runtime="$(./start.sh --install-only)"
export BIKECRAFT_OUTPUT_DIR="$PWD/data"
"$runtime" -I -m bikecraft.cli users init workshop-admin
./start.sh --multi-user --origin https://bikes.example
```

For Compose, keep the same project name to reuse the existing volume. Run the
initialization once at a terminal. The Compose port publication stays on loopback.

```sh
export BIKECRAFT_MULTI_USER=1
export BIKECRAFT_PUBLIC_ORIGIN=https://bikes.example
docker compose -p bikecraft stop studio
docker compose -p bikecraft run --rm --no-deps studio bikecraft users init workshop-admin
docker compose -p bikecraft up --no-build -d --wait
```

Put a reverse proxy with a valid TLS certificate in front of Studio. Use a
dedicated hostname and forward to `http://127.0.0.1:8769` on the same host.
Preserve the exact public `Host`, `Origin`, `Cookie`, `Authorization`,
`Content-Type` and `X-BikeCraft-*` request headers. Forward `Set-Cookie`,
leave API responses out of shared caches, and allow up to 315 seconds for
an interactive CAD export. Keep the app's HTTP port private. The public
origin sets the host policy and Secure cookie attribute. TLS terminates at the
proxy. For an isolated local trial, omit `--origin` with the archive or set
`BIKECRAFT_PUBLIC_ORIGIN=http://127.0.0.1:8769` in Compose.

The **Account** page manages credentials and membership. Sessions end after 12
hours. A password reset code works once within 30 minutes and should be
delivered privately. From the service's OS account, with the same
`BIKECRAFT_OUTPUT_DIR`, local administrators can use:

```sh
bikecraft users create mechanic
bikecraft users reset mechanic --code-file ./mechanic-reset.txt
bikecraft users backup /private/backup/studio-multiuser.sqlite
```

The reset file is mode 0600. Delete it after delivering the code.
Run `bikecraft users create another-admin --admin` to add an administrator.
The backup subcommand uses SQLite's consistent snapshot and clears all login,
reset and MCP credentials in the copy. The database backup contains user password
verifiers, projects and rider profiles. Restrict its permissions and keep it in
encrypted backup storage.

A full backup also includes `data/accounts/` with CAD files and the untouched
legacy records. Stop Studio and wait for CAD workers to finish before copying the
data directory. For a full recovery, restore that directory to an empty data
volume with the original service ownership. To restore a database-only backup,
install the file as `studio-multiuser.sqlite` in an empty data directory with
mode 0600 and the service's ownership. Restart in multi-user mode and verify
sign-in, the project archive and an expected sharing grant. A full backup can
carry previously issued credentials. Use the sanitized database snapshot in
place of its database file when the restore should invalidate old credentials.
Keep the pre-migration copy and matching earlier package for rollback to
single-user mode.

For MCP, generate a personal token from **Account** and save it on the machine
running the MCP client in a file owned by that user with mode 0600. Configure
the `bikecraft-mcp` stdio command with `BIKECRAFT_MCP_ORIGIN=https://bikes.example`
and `BIKECRAFT_MCP_TOKEN_FILE=/absolute/path/to/file`. The bridge works without
mounting the data directory. Rotate or revoke the token from Account. It expires
after 90 days and can access projects through the same permissions as Studio.

The operator manages server, proxy and backup access, retention and deletion
requests. The built-in notice is linked from **Account** and available in six
languages. Tell participants who to contact and how long their files and backups
are retained. Named grants include prior revisions and any rider measurements
embedded in them. Review project contents before granting access. Configure the
proxy to omit credentials and request bodies from logs. See the
[multi-user design decisions](../specs/selfhost-multiuser.md).

## Integrazioni CAD

| Funzione | Archivio locale | Container fornito |
| --- | --- | --- |
| Studio, export 2D, CLI, MCP | Inclusi | Inclusi |
| STEP diretto OCP | Incluso, senza app CAD | Incluso, senza display |
| FreeCAD / FCStd | Richiede FreeCAD locale | Non incluso; richiede FreeCAD Linux e il suo Python in un’immagine estesa |
| SolidCraft, file nativo e mesh | Richiede `solidcraft-cli` locale | Non incluso; richiede un runtime Linux compatibile |

FreeCAD usa il suo Python headless; su macOS rileva il bundle standard, altrimenti
impostare `BIKECRAFT_FREECAD_PYTHON` e, se necessario, `BIKECRAFT_FREECAD_LIB_DIR`.
SolidCraft usa `BIKECRAFT_SOLIDCRAFT_CLI` o cerca `solidcraft-cli` nel PATH.
La versione minima supportata è **SolidCraft 0.48.1**.
Su macOS riapre entrambi i foderi anche dagli STEP Albarda generati prima
della correzione. Per le sgolature e i componenti STEP esterni, consultare
le [prove di import, sgolatura e revisione con la 0.48.1](../specs/solidcraft-web-export.md#chiusura-dei-18-fallimenti-sulla-0481).
Il container **non può eseguire le app macOS/Windows dell’host** e non offre un
ponte remoto: per queste integrazioni conviene l’archivio locale. OCP mantiene
i limiti dei profili supportati e non sostituisce tutte le funzioni degli altri CAD.

## Preparare i pacchetti da distribuire

Per costruire solo un archivio locale su Apple Silicon, predisporre CPython
3.12, Rust 1.93 o più recente con il target `wasm32-unknown-unknown` e
`wasm-bindgen` 0.2.106 nel PATH o indicato da `BIKECRAFT_WASM_BINDGEN`. Eseguire
i comandi dalla radice del checkout.

```sh
python3.12 -m venv build/package-env
build/package-env/bin/python -m pip install hatchling==1.27.0
build/package-env/bin/python scripts/build_selfhost_wheel.py --out-dir build/selfhost/wheels
build/package-env/bin/python scripts/package_selfhost.py \
  --wheel build/selfhost/wheels/bikecraft-*.whl --out-dir build/selfhost
```

L’archivio e il checksum sono in `build/selfhost/`. Da quella directory
seguire i passi di installazione della sezione Computer personale.

La matrice completa parte da macOS arm64 con CPython 3.12, Rust 1.93 o più
recente, target wasm32, wasm-bindgen 0.2.106, Docker con Buildx/Compose e
supporto a linux/arm64 e linux/amd64, Node 20.3+ con Playwright e Chromium.
Usare un checkout pulito. Esempio di preparazione del builder:

```sh
python3.12 -m venv build/package-env
build/package-env/bin/pip install hatchling==1.27.0 -r requirements-dev.lock
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.106 --locked
npm install --prefix build/browser playwright
export NODE_PATH="$PWD/build/browser/node_modules"
build/browser/node_modules/.bin/playwright install chromium
build/package-env/bin/python scripts/release_selfhost.py --no-publish
```

In alternativa usare un binario già installato con `BIKECRAFT_WASM_BINDGEN`.
Tutti i sorgenti di build provengono da `git archive HEAD`. Il comando verifica
il tree, produce wheel completi e archivi offline, prova l’installazione nativa
e le immagini per le architetture richieste, poi completa atomicamente
`dist/selfhost-<versione>-<commit>/`. Il manifest include commit, versioni, nomi
dei wheel, ID e dimensioni delle immagini locali. `SHA256SUMS` copre archivi,
checksum individuali, manifest, inventari Debian, Compose autonomo e tar dei sorgenti corrispondenti. La prima compilazione scarica anche i sorgenti dal registro `docs/deploy/selfhost-sources.tsv`. `--source-cache DIR` consente di riusare una cache verificata. Per controllare solo il materiale sorgente usare `python3.12 scripts/package_selfhost_sources.py --cache DIR --out sorgenti.tar`. Ogni input viene verificato con SHA-256.
`--linux arm64` limita Linux ad arm64, `--linux` da solo produce soltanto il
pacchetto Mac. `--evidence DIR` conserva schermate, JSON, SVG e STEP.
Il comando non effettua pubblicazioni.

La versione di prodotto si cambia in `[workspace.package].version` del solo
`Cargo.toml` radice. Aggiornare il lock Cargo conseguente prima di committare.
Le revisioni dei generatori geometrici, del protocollo e del pilot sperimentale
hanno cicli propri. I vincoli Python del runtime si aggiornano insieme
all’inventario delle licenze in `docs/deploy/licenses.md`.

### Pubblicazione manuale dopo l’apertura del repository

Riservata al titolare, dopo la verifica della visibilità di
repository **e package GHCR**. Verificare SHA256SUMS nel percorso di release
con `shasum -a 256 -c SHA256SUMS`. Il tag Git approvato deve puntare al
commit integrale del manifest. Rendere il tar dei sorgenti disponibile nella release prima di distribuire le immagini. Indicare il collegamento alla release nella descrizione del package GHCR. Pubblicare le **immagini già provate**, senza
ricompilare. Esempio dalla cartella di release, con `jq`, Docker autenticato
a GHCR e GitHub CLI con accesso al repository:

```sh
set -eu
version=$(jq -r .version manifest.json)
registry=ghcr.io/sebastianmalara/bikecraft
gh release create "v$version" --repo SebastianMalara/BikeCraft --verify-tag \
  --title "BikeCraft $version" --generate-notes ./*.tar.gz ./bikecraft-corresponding-sources-*.tar ./*.sha256 SHA256SUMS manifest.json compose.yaml debian-*.txt
for arch in arm64 amd64; do
  image=$(jq -er --arg p "linux/$arch" '.images[] | select(.platform==$p) | .id' manifest.json)
  docker tag "$image" "$registry:$version-$arch"
  docker push "$registry:$version-$arch"
done
docker buildx imagetools create -t "$registry:$version" "$registry:$version-arm64" "$registry:$version-amd64"
docker buildx imagetools inspect "$registry:$version"

```

Per una matrice più piccola pubblicare solo le architetture presenti nel
manifest e nominare la limitazione nelle note. Provare infine download con hash
e `docker compose pull` da un host esterno senza credenziali. [GitHub Releases](https://cli.github.com/manual/gh_release_create) · [GHCR](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry)
