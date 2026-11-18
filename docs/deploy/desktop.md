# BikeCraft desktop

L’edizione desktop è un’applicazione nativa: la finestra è disegnata dal
programma stesso (Rust, [egui](https://github.com/emilk/egui)), senza WebView,
HTML o JavaScript. Non è lo Studio web dentro un contenitore.

Stato: **primo traguardo**. È verificata su macOS Apple Silicon; Linux e
Windows hanno solo la configurazione, non provata. Vedi
[Che cosa è verificato](#che-cosa-è-verificato).

## Le tre edizioni

| Edizione | Interfaccia | MCP, CLI e 3D |
| --- | --- | --- |
| Online | Studio web statico ([demo statica](static-demo.md)) | No |
| Self-hosted | Studio web servito da `bikecraft studio` | Sì |
| Desktop | Editor nativo | Sì, con runtime incluso |

Le impostazioni predefinite dell’edizione self-hosted non cambiano: porta,
cartelle e variabili d’ambiente restano quelle documentate nel
[README](../../README.md). L’applicazione desktop configura solo i propri
processi.

## Architettura

```text
BikeCraft.app
├─ Contents/MacOS/BikeCraft          finestra nativa + modalità mcp / cli
│   ├─ bikecraft-core                collegato nel processo: modifica e calcolo
│   └─ bikecraft-presentation        collegato nel processo: disegno
└─ Contents/Resources/runtime        host incluso, avviato dall’applicazione
    ├─ python/                       CPython 3.12 autonomo
    │   └─ …/site-packages/bikecraft wheel con core nativo, WASM e STEP diretto
    └─ host/bikecraft_desktop_host.py
```

- **Modifica e disegno** usano il core Rust collegato nell’eseguibile: le
  stesse operazioni del contratto v1 (`project.new`, `project.geometry`) e lo
  stesso disegno di CLI, MCP e Worker del browser. Non passano da HTTP e
  funzionano anche se il runtime manca.
- **Esportazione CAD** usa l’host Python incluso, avviato come servizio in
  background su una porta loopback scelta dal sistema. È lo stesso servizio di
  `bikecraft studio`, con le stesse verifiche su STEP, FreeCAD e SolidCraft.
- **Server MCP e riga di comando** sono lo stesso eseguibile in un’altra
  modalità, con lo stesso runtime e le stesse cartelle.

Il disegno prodotto dal core è una descrizione SVG, la stessa da cui partono
PDF, DXF e immagini. L’applicazione la rende in pixel con `resvg`, un renderer
vettoriale Rust: non c’è alcun motore di browser.

## Che cosa fa oggi l’editor

- Nuovo progetto dai preset del core, apertura e salvataggio dello stesso
  JSON usato da Studio, CLI e MCP.
- Dieci quote del telaio modificabili da tastiera o trascinando il valore;
  quote calcolate aggiornate a ogni modifica (interasse, avancorsa, standover
  e altre).
- Vista laterale e pianta carro con zoom (rotella o pinch) e spostamento;
  doppio clic o **Adatta** per ricentrare.
- Due punti trascinabili nella vista laterale: sommità dello sterzo (reach e
  stack) e asse posteriore (carro e BB drop).
- Annulla e Ripeti; un trascinamento è un solo passo. Una modifica rifiutata
  dal core lascia il progetto invariato e mostra il motivo.
- Richiesta di conferma prima di perdere modifiche non salvate.
- **Esporta 3D**: STEP diretto, FreeCAD (`.FCStd`) e SolidCraft
  (`.solidcraft` con lo STEP accanto).
- **Diagnostica**: stato del motore locale, programmi CAD trovati, cartelle e
  configurazione MCP da copiare.

Scorciatoie: Cmd/Ctrl+N, O, S, Maiusc+S, Z, Maiusc+Z.

Rispetto a Studio mancano ancora quasi tutti gli strumenti: ruote, avantreno,
tubi a catalogo, componenti, tavole, procedure guidate, studi speciali,
archivio e condivisione. L’interfaccia è solo in italiano.

## Esportazione CAD

| Voce | Programma necessario | Che cosa scrive |
| --- | --- | --- |
| STEP diretto | Nessuno: Open CASCADE è nel runtime | `.step` |
| FreeCAD | FreeCAD installato | `.FCStd` |
| SolidCraft | SolidCraft con `solidcraft-cli` | `.solidcraft` e `.step` con lo stesso nome |

L’esportazione avviene in background e la finestra resta utilizzabile. Se un
programma manca, l’host lo dice con il proprio messaggio e non viene scritto
alcun file. Il file compare con il nome scelto solo a esportazione riuscita.

## Server MCP e riga di comando

Lo stesso eseguibile, senza aprire la finestra:

```sh
/Applications/BikeCraft.app/Contents/MacOS/BikeCraft mcp
/Applications/BikeCraft.app/Contents/MacOS/BikeCraft cli project-presets
/Applications/BikeCraft.app/Contents/MacOS/BikeCraft cli solve progetto.json
/Applications/BikeCraft.app/Contents/MacOS/BikeCraft probe
```

- `mcp` avvia il server MCP di BikeCraft su standard input e output. La
  finestra **Diagnostica** mostra la voce pronta per la configurazione del
  client:

  ```json
  { "mcpServers": { "bikecraft": {
      "command": "/Applications/BikeCraft.app/Contents/MacOS/BikeCraft",
      "args": ["mcp"] } } }
  ```

- `cli …` esegue il comando `bikecraft` con gli stessi argomenti della
  [guida](../../README.md). I percorsi relativi valgono rispetto alla cartella
  da cui lo lanci.
- `probe` stampa in JSON cartelle e programmi CAD realmente utilizzabili: è
  la stessa verifica della finestra Diagnostica.

Le tre modalità usano le cartelle dell’applicazione: un progetto archiviato
dalla riga di comando è lo stesso che vede il server MCP.

## Programmi CAD esterni

SolidCraft e FreeCAD sono facoltativi e non sono inclusi. L’ordine di ricerca
è: variabile d’ambiente, `settings.json`, rilevamento.

| Programma | Variabile | Rilevamento |
| --- | --- | --- |
| SolidCraft | `BIKECRAFT_SOLIDCRAFT_CLI` | `PATH`, poi su macOS `SolidCraft.app`, `/opt/homebrew/bin`, `/usr/local/bin`, `~/.local/bin` |
| FreeCAD | `BIKECRAFT_FREECAD_PYTHON`, `BIKECRAFT_FREECAD_LIB_DIR` | macOS: `FreeCAD.app`. Linux e Windows: percorsi di installazione comuni, non provati |

Un’applicazione avviata dal Finder non eredita il `PATH` del terminale: per
questo SolidCraft viene cercato anche nelle posizioni note. Il rilevamento
trova un candidato; la Diagnostica dice se il programma risponde davvero
(SolidCraft con `--version`, FreeCAD importando il modulo).

Per un percorso diverso crea `settings.json` nella cartella delle
impostazioni e riavvia il motore locale dalla Diagnostica:

```json
{
  "solidcraft_cli": "/percorso/solidcraft-cli",
  "freecad_python": "/percorso/FreeCAD/bin/python",
  "freecad_lib_dir": "/percorso/FreeCAD/lib",
  "output_dir": "/percorso/output"
}
```

Tutte le chiavi sono facoltative. Un file non valido viene ignorato e
segnalato nella Diagnostica, senza impedire l’avvio.

## Cartelle

Identificatore: `io.github.sebastianmalara.bikecraft`.

| Contenuto | macOS | Linux | Windows |
| --- | --- | --- | --- |
| Dati (output, job, archivio progetti) | `~/Library/Application Support/<id>` | `~/.local/share/<id>` | `%APPDATA%\<id>` |
| Impostazioni (`settings.json`) | `~/Library/Application Support/<id>` | `~/.config/<id>` | `%APPDATA%\<id>` |
| Log (`host.log`) | `~/Library/Logs/<id>` | `~/.local/share/<id>/logs` | `%LOCALAPPDATA%\<id>\logs` |

L’output dell’host è `output/` nella cartella dei dati, salvo
`BIKECRAFT_OUTPUT_DIR` o `output_dir`. Per prove isolate:
`BIKECRAFT_DESKTOP_DATA_DIR`, `BIKECRAFT_DESKTOP_CONFIG_DIR`,
`BIKECRAFT_DESKTOP_LOG_DIR` (percorsi assoluti). Il runtime incluso non viene
mai scritto: Python gira con `-I -B` e con cache precompilate.

## Ciclo di vita del motore locale

L’applicazione avvia l’host alla partenza, senza bloccare l’editor, e lo
ferma in tre livelli:

1. alla chiusura chiude lo standard input dell’host, che si arresta in
   ordine. Lo stesso accade da solo se l’applicazione termina in modo anomalo
   o viene uccisa, perché il canale si chiude con il processo;
2. se dopo 5 s l’host è ancora attivo, il suo gruppo di processi riceve
   SIGTERM (su Windows `taskkill /T /F`);
3. dopo altri 2 s il gruppo viene terminato forzatamente.

I job SolidCraft persistenti restano processi separati con il proprio limite
di tempo, come nell’edizione self-hosted: una generazione avviata continua e
il risultato resta nel job store.

Se l’host non parte o si interrompe, l’editor continua a funzionare; la barra
di stato e la Diagnostica mostrano il motivo e **Riavvia il motore locale**
lo riavvia.

### Porta e autenticazione

- La porta è scelta dal sistema a ogni avvio, solo su `127.0.0.1`.
  L’applicazione accetta dall’host soltanto l’indirizzo loopback con la porta
  appena comunicata.
- A ogni avvio l’host genera un segreto e lo passa all’applicazione sul canale
  privato fra i due processi; non compare negli argomenti, nell’ambiente, sul
  disco o nel log. Ogni richiesta deve presentarlo nell’intestazione
  `X-BikeCraft-Desktop-Session`, altrimenti riceve `403`. Si aggiunge al token
  e al controllo `Host` che l’host applica già.
- Un altro utente o processo locale che raggiunge la porta non può quindi
  usare il servizio. Non protegge da un processo che gira con lo stesso
  utente e può leggere la memoria dell’applicazione.

## Build

Prerequisiti: Rust 1.93 con il target `wasm32-unknown-unknown`, wasm-bindgen
0.2.106 (vedi [core WASM](../specs/core-wasm-studio.md#compilazione-locale)),
[uv](https://docs.astral.sh/uv/) e Python 3.11+ per eseguire gli script. Serve
la rete per scaricare CPython e le dipendenze.

```sh
python3.12 desktop/scripts/build_runtime.py      # build/desktop/runtime
python3.12 desktop/scripts/build_app.py --dmg    # build/desktop/dist/BikeCraft.app e .dmg
python3.12 desktop/scripts/smoke_app.py build/desktop/dist/BikeCraft.app
```

`build_runtime.py` compila core nativo e WASM in una cartella Cargo privata,
costruisce la wheel, scarica un CPython autonomo, installa le dipendenze
fissate da `requirements-dev.lock`, elimina ciò che l’host non usa e verifica
il risultato. `--without-step-ocp` esclude lo STEP diretto (circa 225 MB).
`--launcher-only` ricopia solo il launcher in un runtime già pronto.

`build_app.py` compila l’editor e compone il pacchetto. Su macOS produce
`BikeCraft.app` non firmata; su Linux e Windows una cartella portabile con
l’eseguibile accanto a `runtime/`.

Durante lo sviluppo:

```sh
cd desktop/native
cargo run            # usa build/desktop/runtime se presente
cargo test
```

Senza runtime l’editor si avvia comunque; l’esportazione CAD risulta non
disponibile.

### Integrità dei motori inclusi

Su macOS arm64 e Linux aarch64 il runtime contiene la wheel di piattaforma: il
core nativo e i file WASM sono registrati con i loro hash e l’host li verifica
prima dell’uso, come nella [wheel locale](../specs/core-native-adapters.md).

Sulle altre piattaforme `hatch_build.py` non sa ancora etichettare la wheel.
`build_runtime.py` in quel caso **si ferma**. L’alternativa
`--wheel-mode overlay` copia i motori accanto a una wheel pura, senza quel
controllo: va chiesta esplicitamente, resta scritta in `runtime.json` ed è
mostrata dalla Diagnostica. Non è il percorso consigliato per una
distribuzione.

## Verifiche

| Verifica | Comando | Che cosa copre |
| --- | --- | --- |
| Editor e supervisore | `cargo test` in `desktop/native` | Modifica, trascinamento, annulla, file, disegno, vista, client di esportazione, ciclo di vita dell’host con processi reali |
| Launcher | `pytest tests/test_desktop_host.py` | Handshake, sessione, arresto su chiusura dell’input, SIGTERM, morte dell’applicazione, impostazioni, probe, CLI, MCP |
| Lock dei job | `pytest tests/test_file_lock.py` | Contratto dei lock su POSIX e ramo Windows simulato |
| Builder | `pytest tests/test_desktop_runtime_builder.py` | Scelta della wheel, layout, pulizia del runtime |
| Applicazione | `desktop/scripts/smoke_app.py <app>` | Avvio reale, rifiuto di altri client, esportazione di un progetto modificato, chiusura normale, uccisione |

`smoke_app.py --cad freecad,solidcraft` prova anche le esportazioni con i
programmi installati. L’applicazione viene guidata attraverso una cartella di
prova (`BIKECRAFT_DESKTOP_SMOKE_DIR`) e usa lo stesso codice del menu.

Non si usano GitHub Actions (repository privato, nessun budget CI): il file
`.github/workflows/desktop.yml` resta come elenco di passi e non va usato.
Le build Linux e Windows richiedono una macchina locale. Vedi
[PARITY.md](../../desktop/PARITY.md) per stato e passaggio di consegne.

## Che cosa è verificato

**macOS 26 su Apple Silicon** (16 novembre 2026): build del runtime e
dell’applicazione, `.app` e `.dmg` non firmati, test Rust e Python, smoke con
STEP diretto, FreeCAD 1.1.4 e SolidCraft, chiusura normale e uccisione.
Dal pacchetto `.app` sono state provate le modalità `cli` (anche con percorsi
relativi), `mcp` (elenco degli strumenti e una chiamata) e `probe` con il
`PATH` ridotto di un’applicazione avviata dal Finder. Nella finestra reale
sono stati provati digitazione di una quota, trascinamento di un punto,
annulla e ripeti.

**Non verificato:**

- Apri dalla finestra: il pannello di sistema si apre e mostra il progetto
  salvato, ma la sua scelta non è stata completata nella prova automatica.
  La lettura del file è coperta dai test dell’editor. **Salva con nome** e
  **Nuovo progetto** sono stati provati nella finestra reale: il file scritto
  dal pannello di sistema contiene la quota modificata.
- Zoom, spostamento della vista, pianta carro e conferma delle modifiche non
  salvate: non provati nella finestra reale. La finestra Diagnostica è stata
  aperta e controllata a vista (stato del motore e dei quattro programmi), ma
  i suoi pulsanti non sono stati premuti.
- Linux e Windows: nessuna build e nessuna esecuzione. Il workflow e la
  cartella portabile sono un’impostazione da provare.
- Windows: `build_jobs.py` non dipende più da `fcntl`, ma l’host non è mai
  stato eseguito su Windows e possono esserci altri punti solo POSIX. In
  modalità `cli` un eseguibile senza console non mostra l’output in un
  terminale se non è rediretto.
- macOS Intel: non provato; richiede `--wheel-mode overlay`.
- Firma, notarizzazione e installatori: assenti. Su un altro Mac Gatekeeper
  blocca l’applicazione non firmata. La firma dovrà coprire anche i binari
  del runtime e precedere la costruzione della wheel, perché cambia gli hash
  verificati dall’host.
- Associazione dei file `.json`, aggiornamenti automatici, più finestre: non
  presenti. Ogni processo dell’applicazione avvia il proprio host.
- Icona: provvisoria, ricavata dal simbolo di Studio.
- Lettore di schermo: i controlli sono esposti all’accessibilità di sistema,
  ma non è stata fatta una prova con VoiceOver.
