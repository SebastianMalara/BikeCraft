# Sviluppare BikeCraft

## Avvio

Richiede Python 3.11+ e `solidcraft-cli` installato per costruire il CAD. Catalogo e calcolo geometrico funzionano anche senza SolidCraft.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -e '.[dev]'
.venv/bin/bikecraft catalog --kind tube
.venv/bin/bikecraft solve examples/albarda-m.json
.venv/bin/bikecraft interfaces examples/albarda-m.json
.venv/bin/bikecraft build examples/albarda-m.json
```

In questo workspace l’ambiente `.venv` è già installato. Con `uv` si può usare `uv pip install --python .venv/bin/python -e '.[dev]'` al posto di pip.

Ogni build salva anche `interfaces.json`, con i riferimenti geometrici e le relative assunzioni.

Ogni build crea una nuova cartella in `build/bikecraft/`, restituita dal comando. Aprire `frame.solidcraft` in SolidCraft. `build/demo-result.json` indica il risultato dimostrativo generato durante lo sviluppo.

Per cambiare geometria modificare il JSON e rigenerare. I profili locali nel file nativo sono fissati geometricamente; il file non contiene ancora un telaio interamente associativo governabile da un unico parametro SolidCraft. `Seat_OD`, `Seat_wall` e `Seat_bend_radius` sono parametri nativi locali. Non cambiare il raggio dopo aver sbloccato/modificato il percorso senza controllarne gli estremi.

Variabili opzionali:

- `BIKECRAFT_SOLIDCRAFT_CLI`: percorso dell’eseguibile, se non è nel PATH.
- `BIKECRAFT_OUTPUT_DIR`: cartella di output. La directory è configurata dall’host, non scelta attraverso un parametro MCP arbitrario.

## MCP

Avvio stdio dal checkout scelto: `PYTHONPATH="$PWD/src" .venv/bin/python -m bikecraft.server`. Per un client configurato, usare lo stesso percorso assoluto per interprete e sorgenti nel [modello MCP](docs/MCP.md); non si modificano configurazioni personali automaticamente.

Gli strumenti si scoprono con `tools/list`; il flusso del carro usa `project_rear_triangle`, `assembly_solve` e, per errori strutturati, `core_execute`. Esempi e limiti sono nella [guida MCP](docs/MCP.md).

Non è una modifica a SolidCraft e non richiede accesso al documento attualmente aperto. Il flusso è:

```text
Agent / CSV geometry table
        ↓
BikeCraft MCP → catalogo e provenienza → geometria e taglio tubi
        ↓
Piano CAD deterministico
        ↓
SolidCraft MCP headless → file nativo + STEP + verifica
```

## Catalogo e database

Fonte modificabile: `src/bikecraft/data/catalog.json`. Snapshot SQLite già pronto: `data/components-v0.2.sqlite`.

```sh
.venv/bin/bikecraft export-db build/components.sqlite
```

Tabelle: `manifest`, `components`, `sources`, `component_sources`, `dimensions`. Le dimensioni hanno unità esplicite; dettagli, condizioni e conflitti restano nei record JSON. Un export non sovrascrive un database esistente.

Esempio SQL:

```sql
SELECT c.id, d.value, d.unit
FROM components c JOIN dimensions d ON d.component_id=c.id
WHERE c.kind='tube' AND d.name='od' AND d.value>=35;
```

Per aggiungere componenti seguire [la procedura di cura del catalogo](docs/CATALOGO.md). Il catalogo Columbus originale non è redistribuito: è identificato da nome, pagina e SHA-256. Le schede web conservano URL e data di revisione.

## Verifiche

```sh
.venv/bin/python -m pytest -q
BIKECRAFT_INTEGRATION=1 .venv/bin/python -m pytest -q
.venv/bin/python scripts/mcp_smoke.py
```

I test controllano tagli e inversione del butting, volumi con un’integrazione indipendente, geometria e assetto, import CSV, protocollo MCP reale e — con l’opzione — due build SolidCraft, una delle quali con reach diverso, tubo invertito e piantone diritto. Il backend confronta i volumi CAD dei due tubi Columbus con quelli analitici, con tolleranza relativa dello 0,1%, e verifica che i corpi siano chiusi.

## Contratto per il core condiviso

Il contratto JSON v1 descrive le operazioni già consegnate. `bikecraft core-schema` esporta gli schemi; `bikecraft core-run request.json` usa il motore nativo e `bikecraft core-run request.json --reference` seleziona esplicitamente il riferimento Python. Le fixture, le prove indipendenti e il benchmark separato di solve, preview e CAD preparano il confronto con Rust e WebAssembly. [Contratto e comandi](docs/specs/core-contract-v1.md) · [Roadmap del core](docs/specs/bikecraft-core.md)

Studio usa il core WASM nel Worker dopo il bootstrap. Per compilare gli asset locali prima di avviare Studio, segui le [istruzioni CORE-03](docs/specs/core-wasm-studio.md)..
