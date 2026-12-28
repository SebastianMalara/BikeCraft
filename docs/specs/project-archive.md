# Archivio locale dei progetti

In Studio apri **Progetto → Archivio progetti** e scegli **Archivia revisione corrente**. L’archivio conserva una copia del documento risolto. Ripetere il salvataggio della stessa revisione restituisce la voce esistente. Dopo una modifica puoi archiviare un’altra revisione mantenendo la precedente.

**Cerca per nome** filtra le revisioni. Le più recenti appaiono per prime. Ogni voce mostra nome, tipo, data e le prime dodici cifre dell’identificatore. **Apri** carica la revisione come progetto salvato. **Confronta** usa la revisione selezionata come riferimento rispetto al progetto corrente, senza aprirla né modificare la cronologia di annullamento. L’identificatore di archivio compare nel confronto; alla chiusura si torna alla riga. **Scarica JSON** scarica il documento di quella revisione senza cambiare il progetto aperto. Chi riceve il JSON lo apre dal normale comando **Apri JSON**. Il file contiene il progetto completo.

## Revision notes and changed dimensions

Before **Archive current revision**, an optional **Revision note** (up to 120 characters, no line breaks or control characters) can be typed; Enter in the field archives. Each row shows the note, the kind, the time, the first twelve digits of the fingerprint and a summary of the frame dimensions changed since the previous revision with the same name and kind, for example "Since 0b75c30a2f2c: Reach 385 → 392 mm". The first revision of a name says so. The summary lists up to twelve numeric top-level geometry fields (angles in degrees, other fields in millimetres), counts the rest, and adds "other settings" when anything else differs apart from the evidence records of an edit. Two revisions archived within the same minute under the same name are therefore distinguishable before **Open**. **Compare** on an archived revision opens with **Dimension differences** expanded.

Note and summary are metadata stored beside the document: they do not enter the fingerprint, and saving an already archived revision returns the stored entry unchanged (Studio says that the stored note does not change). Entries returned by Studio, CLI and MCP carry `note` (string or null) and `changes` (`{"against": revision, "fields": [{"field", "before", "after"}], "count", "other"}` or null). `bikecraft archive save bici.json --note "Reach 397"` and `project_archive_save(document, note)` take the note. Archives created by earlier releases gain the two columns on first use; their existing rows have neither. BikeCraft Online keeps the same metadata in the browser archive and computes the same summary. In multi-user Self-hosted mode the summary compares with the previous same-name revision of the same project when saving onto it, and otherwise with the caller's own projects; Studio and the personal-token MCP bridge take the same note. [Tests](../../tests/test_project_archive.py) · [Smoke](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_archive_revisions_smoke.cjs)

## Condividere una revisione archiviata

Nella riga della revisione scegli **Condividi cifrato**. Il dialogo mostra nome
e identificativo completo della revisione e crea una copia cifrata locale; la
chiave resta separata e deve essere copiata prima della chiusura. Chiudendo il
dialogo si torna alla stessa riga dell’archivio. Il progetto aperto e la
cronologia annulla/ripeti non vengono sostituiti.

La copia può essere consegnata offline oppure pubblicata esplicitamente con il
relay facoltativo descritto sotto. Studio non invia la copia a un servizio.
[Prova Studio e interoperabilità CLI](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_archive_share_smoke.cjs)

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

## Relay privato facoltativo

Il relay distribuisce la stessa busta cifrata usata per lo scambio offline. Avvialo in un terminale dopo aver creato il token proprietario. Conserva quel token sulla macchina amministrativa.

```sh
bikecraft share-token owner.token
bikecraft share-serve shares.sqlite --owner-token-file owner.token
```

Il relay ascolta su `127.0.0.1:8775`. Per usarlo da un’altra macchina, esponilo con un reverse proxy HTTPS con limiti su richieste e connessioni e senza registrare l’header di autorizzazione. Il client ammette HTTP solo su un indirizzo IP di loopback e invia i token nell’header `Authorization`. [RFC 6750](https://www.rfc-editor.org/rfc/rfc6750)

```sh
bikecraft share-export bici.json progetto.bikecraft-share --key-file chiave.txt
bikecraft share-publish http://127.0.0.1:8775 progetto.bikecraft-share --owner-token-file owner.token --read-token-file lettura.token --ttl 3600
bikecraft share-fetch URL_RICEVUTO ricevuto.bikecraft-share --read-token-file lettura.token
bikecraft share-open ricevuto.bikecraft-share --key-file chiave.txt --output bici-ricevuta.json
bikecraft share-revoke URL_RICEVUTO --owner-token-file owner.token
```

`share-publish` restituisce l’URL e la scadenza in secondi Unix e salva il token di lettura in un file nuovo. Consegna al destinatario l’URL e il token di lettura. Invia la chiave di decifratura separatamente. Il relay vede soltanto la busta cifrata e conserva l’hash del token di lettura. La durata può essere impostata tra 60 secondi e 7 giorni. Il valore predefinito è 24 ore. Il relay ammette al massimo 1.000 condivisioni e 64 MiB complessivi di buste.

Scadenza e revoca bloccano i download successivi. Una copia già scaricata resta apribile con la chiave. Le righe scadute vengono rimosse al successivo caricamento accettato. La gestione di copie di sicurezza, file di journal e log del proxy dipende da chi opera il relay.

Gli stessi passaggi sono disponibili esplicitamente via MCP tramite
`project_share_publish(origin, share_path, owner_token_path, read_token_path, ttl_seconds)`,
`project_share_fetch(url, read_token_path, destination)` e
`project_share_revoke(url, owner_token_path)`. I percorsi sono sul computer del
server MCP; non contengono i token stessi. Il tool di pubblicazione restituisce
solo URL e scadenza e crea il file del token di lettura senza sovrascrivere un
file esistente. Il download crea un nuovo file e non decifra la busta. La chiave
di decifratura resta separata e non viene inviata al relay. I controlli di formato
e dimensione della busta non ne autenticano il contenuto; l'autenticazione avviene
quando viene aperta con la chiave. Indirizzo e invio sono scelti esplicitamente
dal chiamante; le stesse restrizioni HTTPS e loopback della CLI si applicano a MCP.

## Archivio condiviso facoltativo

Il proprietario può abilitare un archivio di soli titoli esplicitamente
pubblicati. Genera un token **diverso** dal token proprietario e conservalo
separatamente. Il relay respinge un token archivio uguale a quello proprietario
o a un token di lettura già presente. Senza il token archivio il servizio resta
disabilitato e le condivisioni esistenti non diventano visibili.

```sh
bikecraft share-token archivio.token
bikecraft share-serve shares.sqlite --owner-token-file owner.token --archive-token-file archivio.token
bikecraft share-index URL_RICEVUTO --owner-token-file owner.token --title "Telaio urbano"
bikecraft share-search http://127.0.0.1:8775 --archive-token-file archivio.token --query urbano
bikecraft share-fetch URL_DAL_RISULTATO ricevuto.bikecraft-share --read-token-file archivio.token
bikecraft share-unindex URL_RICEVUTO --owner-token-file owner.token
```

L'indicizzazione è una decisione esplicita e modificabile del proprietario per
ciascuna condivisione già pubblicata. Il titolo (massimo 120 caratteri), l'ID e
la scadenza sono visibili **in chiaro** a tutti i possessori del token archivio;
non inserirvi dati riservati. La ricerca filtra i titoli localmente nel client.
Il token archivio consente anche di scaricare tutte e sole le copie indicizzate:
non concede pubblicazione o revoca. La chiave di decifratura resta separata e va
consegnata fuori dal relay. Il proprietario può rimuovere una voce dall'archivio
senza revocare il token individuale, oppure revocare completamente la copia.
Scadenza e revoca impediscono elenco e download successivi; non ritirano file o
chiavi già distribuiti. La rotazione del token archivio richiede il riavvio del
relay con un nuovo file; titoli già indicizzati rimangono visibili al nuovo token.
Il database e i suoi backup contengono i titoli anche dopo la disabilitazione
finché non vengono rimossi; i log del proxy vanno configurati separatamente.

MCP offre `project_share_index`, `project_share_search` e
`project_share_unindex`; `project_share_fetch` accetta il percorso del token
archivio per le voci indicizzate. I percorsi si riferiscono al computer del
server MCP. Nessuna di queste operazioni invia una chiave o rende pubblica una
copia senza l'azione esplicita del proprietario. Gli stessi limiti HTTPS e
loopback del relay si applicano all'archivio.

## Copertura

Sono disponibili archivio locale, condivisione privata
cifrata, permessi di lettura revocabili per copia e un archivio pubblico
facoltativo. Studio può cercare e aprire copie dal relay scelto all’avvio.
Restano gli account individuali e i ruoli di pubblicazione per più
proprietari.

### Apertura nello Studio storico

Questa procedura riguarda l’edizione Self-hosted prima del ritiro. L'operatore può abilitare l'accesso all'archivio scegliendo il relay
all'avvio dello Studio, senza modificare la policy di rete del browser:

```sh
bikecraft studio --shared-archive-relay http://127.0.0.1:8775
```

La destinazione è fissa per quella sessione; per un relay remoto serve HTTPS.
In **Condivisione cifrata → Apri una copia cifrata → Archivio condiviso**,
inserisci il token archivio, cerca, scegli una copia e inserisci la chiave
ricevuta separatamente. L'apertura richiede conferma e un errore lascia invariato
il progetto. Il token viene inviato al relay tramite il servizio Studio locale;
la chiave rimane nel browser. Entrambi i campi sono cancellati alla chiusura.
Senza l'opzione di avvio il comando è nascosto e il servizio rifiuta le richieste
all'archivio remoto. La pubblicazione e la revoca delle copie cifrate private
restano esplicite via CLI o MCP. La gestione degli snapshot pubblici è distinta
ed è disponibile anche in Studio come descritto sotto.

### Permessi individuali di lettura

Il proprietario può emettere fino a 32 credenziali individuali per una copia
cifrata esistente. Ciascuna è valida solo per quella copia e scade insieme a
essa. Il token originale della copia resta indipendente. I file di token sono
creati in modo esclusivo e il relay memorizza soltanto le loro impronte.

```sh
bikecraft share-grant URL_RICEVUTO --owner-token-file owner.token --read-token-file destinatario.token
bikecraft share-grants URL_RICEVUTO --owner-token-file owner.token
bikecraft share-fetch URL_RICEVUTO copia.bikecraft-share --read-token-file destinatario.token
bikecraft share-revoke-grant URL_RICEVUTO ID_PERMESSO --owner-token-file owner.token
```

Consegna il token individuale e, separatamente, la chiave di decifratura. Il
comando di creazione restituisce solo ID e scadenza del permesso: conserva
l'ID per revocarlo; l'elenco non mostra token. I tool MCP equivalenti sono
`project_share_grant`, `project_share_grants` e `project_share_revoke_grant`.
Una revoca individuale blocca quel token nei download successivi, senza
revocare il token originale o gli altri permessi. La revoca della condivisione
o la sua scadenza impediscono l'uso di tutti i token associati. Una copia già
scaricata rimane apribile con la chiave ricevuta. Se la copia è indicizzata
nell'archivio, chi possiede il **token archivio** mantiene l'accesso finché la
voce resta indicizzata: rimuovila anche dall'archivio se necessario. Non sono
account personali né un archivio pubblico; il servizio non identifica la
persona a cui è stato consegnato un token.

## Archivio pubblico facoltativo

L'operatore può abilitare separatamente un archivio pubblico anonimo con
`share-serve --allow-public-archive`. È disattivato per impostazione iniziale.
Nessuna copia cifrata esistente, chiave o token viene pubblicato automaticamente.
Il proprietario sceglie esplicitamente un file di progetto JSON e conferma la
pubblicazione di **tutto il suo contenuto in chiaro**. Controlla il progetto
prima di confermare: chiunque raggiunga il relay potrà scaricarlo senza credenziali.
Il relay deve essere esposto dall'operatore tramite HTTPS; BikeCraft non attiva
alcun servizio esterno.

```sh
bikecraft share-serve shares.sqlite --owner-token-file owner.token --allow-public-archive
bikecraft public-publish http://127.0.0.1:8775 progetto.json --owner-token-file owner.token --title "Telaio pubblico" --confirm-public
bikecraft public-list http://127.0.0.1:8775 --query telaio
bikecraft public-open URL_PUBBLICO progetto-scaricato.json
bikecraft public-unpublish URL_PUBBLICO --owner-token-file owner.token
```

Il relay valida e normalizza il progetto con il motore nativo e salva uno
snapshot JSON canonico separato, con SHA-256 verificato prima della consegna.
Titolo e contenuto sono pubblici. L'archivio ammette al massimo 100 snapshot,
512 kB ciascuno e 32 MiB complessivi. Ripetere la pubblicazione con lo stesso
titolo e contenuto canonico restituisce lo stesso snapshot finché è pubblicato.
Il download controlla il documento e crea
un file nuovo, senza sovrascriverne uno esistente. Revocare la pubblicazione
blocca accesso ed elenco futuri; le copie già scaricate e i backup restano.
Disabilitare la modalità pubblica nasconde le pubblicazioni esistenti senza
cancellarle; riabilitarla le rende nuovamente accessibili. Per rimuoverle
permanentemente usare la revoca quando la modalità è attiva e gestire a parte
backup e log dell'infrastruttura.

I tool MCP `project_public_publish`, `project_public_list`,
`project_public_open` e `project_public_unpublish` offrono le stesse operazioni.
La pubblicazione MCP richiede `confirm_public: true`. Il controllo proprietario
è condiviso con il relay; non sono presenti account individuali, ruoli di
pubblicazione o moderazione. La gestione pubblica da Studio è descritta sotto.
La chiave di una copia cifrata precedente non viene usata da questo percorso.

### Consultazione pubblica da Studio

Avvia Studio con `--shared-archive-relay ORIGINE` per scegliere il relay della
sessione. In **Archivio progetti → Archivio pubblico**, apri il dettaglio,
cerca un titolo e seleziona un risultato. Questi progetti sono pubblici e non
cifrati; non richiedono né usano il token dell'archivio privato. L'apertura
verifica il documento e chiede conferma prima di sostituire modifiche non
salvate. Un risultato rimosso o non raggiungibile lascia il progetto corrente
invariato. La destinazione del relay resta quella scelta all'avvio. Senza
l'opzione il dettaglio non compare. Pubblicazione e revoca pubblica richiedono
un'azione esplicita in Studio, CLI o MCP.

### Gestione pubblica da Studio

Con il relay scelto all'avvio, **Archivio progetti → Archivio pubblico → Gestione
del proprietario** consente di pubblicare il progetto corrente o rimuovere un
risultato pubblico selezionato. La gestione parte chiusa e non invia richieste
quando viene aperta. Inserisci il token proprietario e un titolo, poi scegli
**Rivedi progetto corrente**: il campo mostra l'intero JSON che diventerebbe
pubblico, inclusi nomi, note e metadati. Dopo averlo controllato, spunta la
conferma e digita `PUBLIC`. Se il progetto cambia, occorre rivederlo di nuovo.
Il relay rifiuta la pubblicazione se la normalizzazione cambierebbe il
contenuto revisionato; non elimina dati in silenzio. Un relay precedente che
non supporta questo controllo rifiuta la richiesta: aggiornalo e riprova.

Per rimuovere un progetto, cercalo e selezionalo prima di confermare la
rimozione. Le copie già scaricate rimangono disponibili. Il token proprietario
viene trasmesso al servizio Studio locale e quindi al relay scelto, non viene
salvato né restituito dall'interfaccia e il campo viene cancellato alla
chiusura. La consultazione anonima e la condivisione cifrata privata restano
separate. Verifica e autorizza la pubblicazione di ogni copia: il suo contenuto
è pubblico e non cifrato.
