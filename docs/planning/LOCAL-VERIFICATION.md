# Verifica locale prima del merge

Il controllo per integrare in `main` si esegue in locale. Su `main` e sui rami con la stessa configurazione, push e pull request non avviano GitHub Actions. Il workflow `Tests` rimane disponibile per una verifica Linux da avviare manualmente.

Prepara in un worktree pulito il commit che vuoi integrare. Per più PR dipendenti, verifica il risultato del merge dei rami insieme. I risultati appartengono al commit e all’albero stampati all’inizio della verifica.

Installa Rust 1.93.0 con Clippy, rustfmt e il target `wasm32-unknown-unknown`. Usa Node 22, Playwright 1.62.1 con Chromium e wasm-bindgen 0.2.106. Prepara due ambienti Python, 3.11 e 3.12, con `pip install -e '.[dev]'` oppure l’equivalente di uv. Usa `NODE_PATH` se Playwright risiede fuori dal checkout e `BIKECRAFT_WASM_BINDGEN` se il binario non è nel PATH o in `build/tools/bin`.

```sh
BIKECRAFT_PY311=/percorso/py311/bin/python \
BIKECRAFT_PY312=/percorso/py312/bin/python \
./scripts/verify-local.sh
```

Per eseguire le prove browser subito dopo la build Rust, prima delle suite Python,
usa `./scripts/verify-local.sh --browser-first`. Entrambi gli ordini eseguono
tutte le stesse verifiche e scrivono `PASSED` solo dopo il controllo finale del
commit e dello stato pulito; un errore interrompe la verifica senza `PASSED`.

Il comando esegue formattazione, Clippy, test e build Rust, compilazione WebAssembly, suite Python su entrambe le versioni, confronto con il riferimento nativo, smoke Studio e recupero del Worker. Registra anche il benchmark descrittivo. La directory `build/local-verification` contiene ambiente, log, schermate e il commit `PASSED` solo se tutte le verifiche sono passate e il checkout è rimasto pulito. Il server e i suoi artefatti usano una cartella locale dedicata. Se la porta 8773 è occupata, scegli un’altra con `BIKECRAFT_VERIFY_PORT`.

Le verifiche locali coprono la piattaforma su cui vengono eseguite. I test CAD che richiedono SolidCraft sono separati e restano opt-in.

## Verifica CAD e HTTP con SolidCraft

Esegui questa prova separatamente dal gate standard, in un worktree
dedicato e pulito sul commit da verificare. Mantieni il checkout
invariato fino alla fine della prova. Servono SolidCraft CLI installata,
Rust 1.93.0, Python 3.12 con le dipendenze di sviluppo e il permesso
di aprire connessioni locali su `127.0.0.1`. Le prove HTTP usano porte
effimere. Per scegliere un eseguibile SolidCraft specifico, imposta
`BIKECRAFT_SOLIDCRAFT_CLI`.

```sh
BIKECRAFT_PY312=/percorso/py312/bin/python \
  ./scripts/verify-cad-local.sh <commit-candidato> --smoke
```

La modalità `--smoke` verifica la generazione sincrona e persistente
via HTTP, i download con impronte, la riapertura SolidCraft e STEP e
le guaine nominali nel CAD. `--full` esegue l’intera suite pytest con
entrambe le integrazioni abilitate. Il tempo dipende dal backend e
dalla macchina.

Ogni prova ricompila il motore Rust con `Cargo.lock` in una directory
Cargo privata. La directory `build/local-cad-verification` conserva
commit e albero, versione e impronta degli eseguibili, prova loopback,
artefatti e log separati. `pytest.log` e `results.xml` identificano
i casi passati, saltati o falliti. `PASSED` identifica il commit
solo se passano i casi CAD e HTTP richiesti, la suite selezionata
termina senza errori e checkout ed eseguibili risultano invariati.
Un caso saltato resta visibile nel rapporto e non costituisce
prova di copertura.
