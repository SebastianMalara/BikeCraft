# BikeCraft sul proprio computer o server

Due modi per installare l’edizione completa: Studio web, host Python, core Rust,
WASM, CLI, MCP e STEP diretto OCP. Nessun account o GitHub Actions richiesto.
Le immagini e gli archivi dell’edizione self-hosted si costruiscono
localmente; non esiste ancora un download ufficiale pubblicato.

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

Estrarre l’archivio in una cartella scrivibile ed eseguire:

```sh
./start.sh
```

Aprire **http://127.0.0.1:8769**. Il primo avvio verifica gli hash e installa in
`.runtime/` le dipendenze incluse, **senza download né Rust**. Ctrl-C arresta Studio.
Se la porta è occupata: `./start.sh --port 8879`. Per scegliere Python:
`BIKECRAFT_PYTHON=/percorso/python3.12 ./start.sh`.

Studio resta su loopback e mantiene il token di sessione. Non esporre questo
comando con un proxy: per la rete usare la modalità autenticata sotto.
`data/` contiene archivio e artefatti CAD; conservare anche i JSON scaricati dal
browser. Fare backup a programma fermo. Aggiornare estraendo il nuovo pacchetto
in un’altra cartella, copiando `data/` e conservando il vecchio per rollback.
Non spostare `.runtime/` dopo l’installazione.

`./start.sh --install-only` stampa il Python installato. CLI e MCP:

```sh
.runtime/<id>/bin/python -I -m bikecraft.cli --help
.runtime/<id>/bin/python -I -m bikecraft.server
```

MCP usa **stdio**, senza porte aperte. Configurare il client con quel Python,
argomenti `-I -m bikecraft.server` e `BIKECRAFT_OUTPUT_DIR` uguale al percorso
assoluto di `data/` per condividere l’archivio con Studio.

## Docker sul server

Dalla radice di una copia aggiornata del repository:

```sh
docker compose -f deploy/selfhost/compose.yaml up --build -d
docker compose -f deploy/selfhost/compose.yaml exec studio cat /data/studio.password
```

Aprire **http://127.0.0.1:8769**, utente **bikecraft**, password del secondo comando.
Viene generata al primo avvio, conservata nel volume e mai stampata nei log.
La prima compilazione scarica toolchain e dipendenze; l’immagine finale contiene
solo il runtime. Nessun registry o CI necessario.
La compilazione usa al massimo due job Cargo. Su macchine con poca memoria,
eseguire prima `docker compose -f deploy/selfhost/compose.yaml build
--build-arg CARGO_BUILD_JOBS=1`, poi avviare con `up --no-build -d`.

La porta pubblicata è **solo 127.0.0.1**. Il bind interno `0.0.0.0` del Compose è
protetto da password su tutte le risorse, incluso il rilascio del token; il token
continua a essere richiesto per le operazioni Studio. Il container gira senza
root, con filesystem di base in sola lettura e `/data` e `/tmp` scrivibili.

```sh
docker compose -f deploy/selfhost/compose.yaml ps
docker compose -f deploy/selfhost/compose.yaml logs --tail=30
docker compose -f deploy/selfhost/compose.yaml down
```

`down` conserva il volume; **`down -v` elimina i dati**. Per backup fermare Studio
e copiare tutto `/data`; ripristinare con UID/GID 10001. Per aggiornare: backup,
nuovo sorgente e `up --build -d`. Eliminare solo `/data/studio.password` e
riavviare per generare una nuova password.
CLI: `docker compose -f deploy/selfhost/compose.yaml exec studio bikecraft --help`.
MCP: configurare il client con `docker compose -f /percorso/compose.yaml exec -T
studio bikecraft-mcp`, con container avviato.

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
La versione di riferimento per la Self-hosted 1.0 è **SolidCraft 0.48.1**.
Su macOS riapre entrambi i foderi anche dagli STEP Albarda generati prima
della correzione. Per le sgolature e i componenti STEP esterni, consultare
gli [esiti per versione e i limiti verificati](../specs/solidcraft-web-export.md#versione-di-riferimento-per-la-self-hosted-10).
Il container **non può eseguire le app macOS/Windows dell’host** e non offre un
ponte remoto: per queste integrazioni conviene l’archivio locale. OCP mantiene
i limiti dei profili supportati e non sostituisce tutte le funzioni degli altri CAD.

## Preparare i pacchetti da distribuire

Usare un checkout dedicato, senza modificarlo durante la compilazione, sulla
piattaforma destinataria. Requisiti: Python 3.11+, Rust 1.93+, wasm-bindgen 0.2.106.

```sh
python3.12 -m venv build/package-env
build/package-env/bin/pip install hatchling==1.27.0
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.106 --locked
build/package-env/bin/python scripts/build_selfhost_wheel.py --out-dir build/selfhost/wheels
build/package-env/bin/python scripts/package_selfhost.py \
  --wheel build/selfhost/wheels/bikecraft-0.1.0-py3-none-macosx_11_0_arm64.whl \
  --out-dir dist/selfhost
```

Su Linux sostituire il nome del wheel. Si possono riusare i wheel completi dei
builder esistenti `build_macos_wheel.py` / `build_linux_arm64_wheel.py` e un
wasm-bindgen già disponibile tramite `BIKECRAFT_WASM_BINDGEN`.
Il raccoglitore include OCP e tutte le dipendenze binarie per il Python usato.
Distribuire `.tar.gz` e `.sha256` tramite un canale fidato; il checksum rileva
corruzione, non sostituisce una firma.

Per distribuire Docker senza registry: `docker save bikecraft-selfhost:local |
gzip > bikecraft-selfhost.tar.gz`; sul server `gunzip -c bikecraft-selfhost.tar.gz |
docker load`, poi `docker compose -f deploy/selfhost/compose.yaml up --no-build -d`.
L’immagine vale per l’architettura del builder. Tutto funziona con comandi locali.
