# Archivio locale dei progetti

In Studio apri **Progetto → Archivio progetti** e scegli **Archivia revisione corrente**. L’archivio conserva una copia del documento risolto. Ripetere il salvataggio della stessa revisione restituisce la voce esistente. Dopo una modifica puoi archiviare un’altra revisione mantenendo la precedente.

**Cerca per nome** filtra le revisioni. Le più recenti appaiono per prime. Ogni voce mostra nome, tipo, data e le prime dodici cifre dell’identificatore. **Apri** carica la revisione come progetto salvato. **Confronta** usa la revisione selezionata come riferimento rispetto al progetto corrente, senza aprirla né modificare la cronologia di annullamento. L’identificatore di archivio compare nel confronto; alla chiusura si torna alla riga. **Scarica JSON** scarica il documento di quella revisione senza cambiare il progetto aperto. Chi riceve il JSON lo apre dal normale comando **Apri JSON**. Il file contiene il progetto completo.

## CLI e MCP

```sh
bikecraft archive save bici.json
bikecraft archive list --query officina
bikecraft archive get REVISIONE > bici-da-condividere.json
```

I tool MCP `project_archive_save(document)`, `project_archive_list(query, limit, before)` e `project_archive_get(revision)` usano lo stesso archivio locale. La lista restituisce solo metadati. Per la pagina successiva usa `next_before` con la stessa ricerca. Per leggere il progetto passa l’identificatore completo della revisione.

## Persistenza e accesso

Studio, CLI e MCP condividono `project-archive-v1.sqlite` quando usano la stessa cartella di output. La cartella predefinita è `build/bikecraft` nella directory di avvio. Impostando `BIKECRAFT_OUTPUT_DIR` su un percorso assoluto comune, l’archivio si ritrova anche avviando i comandi da directory diverse.

L’identificatore è il SHA-256 del JSON normalizzato, con chiavi ordinate, codifica UTF-8 e separatori compatti. L’archivio verifica l’impronta in lettura e respinge una revisione con contenuto alterato. L’ID dell’archivio identifica il JSON conservato. Il cartiglio usa l’identificatore già previsto dal renderer delle tavole. Su sistemi POSIX un nuovo file dell’archivio viene creato con permessi 0600. Le richieste HTTP dell’archivio passano dal servizio loopback e richiedono l’host valido e il token della sessione Studio.

## Condivisione privata offline

L’esportazione genera un file `.bikecraft-share` e una chiave casuale separata. Il file contiene il progetto JSON autenticato e cifrato, senza titolo o chiave in chiaro. Conserva la chiave separatamente dal file. Chi ha entrambi può aprire il progetto, anche in seguito. Il flusso non offre account o revoca di una chiave già distribuita.

```sh
bikecraft share-export bici.json progetto.bikecraft-share --key-file chiave.txt
bikecraft share-open progetto.bikecraft-share --key-file chiave.txt --output bici-ricevuta.json
```

L’esportazione e l’apertura con `--output` creano file con permessi 0600 su POSIX e rifiutano destinazioni esistenti. L’apertura scrive solo dopo autenticazione e convalida. Omettendo `--output`, il JSON in chiaro va allo standard output. MCP offre `project_share_export` e `project_share_open` con file Base64 e chiave come valori distinti. Il client MCP riceve la chiave come dato sensibile nel risultato. Usa un client locale di fiducia e tieni separati file e chiave nella consegna.

Il formato v1 contiene i byte ASCII `BikeCraft share v1\n`, con LF finale, 12 byte casuali di nonce e il cifrato AES-256-GCM con tag da 16 byte. L’intestazione è autenticata come dato associato. La chiave è generata da 32 byte casuali e rappresentata in base64url senza padding. Il JSON UTF-8 è limitato a 512.000 byte. Prima di passare il contenuto al parser del progetto, l’apertura autentica tutto il cifrato. Sono verificati file alterati, chiave errata, output esistenti, interscambio CLI/MCP e WebCrypto in entrambi i sensi. [API AES-GCM](https://cryptography.io/en/stable/hazmat/primitives/aead/) · [Web Cryptography API](https://www.w3.org/TR/webcrypto-1/#aes-gcm)

## Copertura

P88 è parziale. Sono disponibili archiviazione privata locale, ricerca, riapertura e condivisione del JSON per revisione e scambio cifrato offline. Restano un archivio pubblico online, collegamenti remoti, account e permessi di pubblicazione. Il registro dei confronti diretti rimane a 1/90. [Archivio online di BikeCAD Pro](https://www.bikecad.ca/opening_and_saving_online)
