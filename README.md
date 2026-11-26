# BikeCraft Studio

BikeCraft è uno studio parametrico per progettare biciclette. Parti da un telaio, monta ruote e componenti e verifica come cambiano quote e ingombri sul disegno. Le 18 schede affiancano i parametri a schemi quotati. Puoi anche trascinare un nodo o selezionare un tubo per leggerne le misure. Salva il progetto in JSON per riaprirlo in entrambe le edizioni.

## Online

[Apri BikeCraft Online](https://bikecraft-online.jebysblog.workers.dev/). Il motore WebAssembly calcola nel browser. Puoi lavorare in 2D, importare un progetto e scaricare disegni e tavole senza creare un account. Per conservare una copia indipendente dai dati del browser, usa **Salva JSON**. Per generare il modello 3D, apri quel file nella Self-hosted. [Guida utente](src/bikecraft/studio_assets/guide.html) · [Edizione Online e privacy](docs/deploy/online.md)

## Self-hosted

Studio usa il tuo computer o server per archiviare revisioni e produrre file CAD. La distribuzione include il motore Rust, l’host Python, la CLI e il server MCP.

1. Scegli l’archivio per Apple Silicon o Linux arm64/x86_64 e la versione CPython indicata nel nome. Verifica il checksum ed estrailo in una cartella vuota.
2. Dalla cartella estratta esegui `./start.sh` e apri `http://127.0.0.1:8769`. Il primo avvio installa le dipendenze incluse. Con Docker puoi caricare l’immagine per la tua architettura e avviare il servizio autenticato con il Compose fornito.
3. Per lo STEP usa il backend OCP incluso. Per i risultati nativi installa **SolidCraft CLI 0.48.1 o successiva** sull’host. Dopo la generazione, **Apri in SolidCraft web** scarica il file nativo e apre l’editor. Seleziona il download da **File → Open from computer**.

[Installazione, Docker, backup e ripristino](docs/deploy/self-hosting.md) · [Integrazione SolidCraft](docs/specs/solidcraft-web-export.md) · [MCP](docs/MCP.md)

## Licenza e sviluppo

L’intero progetto originale BikeCraft, compresi nome, logo e interfaccia, è disponibile con licenza MIT OR Apache-2.0, senza condizioni di marchio separate. La distribuzione identifica separatamente componenti di terze parti, sorgenti corrispondenti e provenienza dei dati di catalogo. [MIT](LICENSE-MIT) · [Apache-2.0](LICENSE-APACHE) · [Avvisi](NOTICE) · [Inventario](docs/deploy/licenses.md)

[Novità della 1.0](CHANGELOG.md) · [Sviluppo dal sorgente](README-BIKECRAFT.md) · [Verifiche locali](docs/planning/LOCAL-VERIFICATION.md)
