# Condivisione cifrata nello Studio

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

Nel pannello **Progetto**, apri **Condivisione cifrata**. Ogni download crea una nuova chiave e un nuovo nonce sul dispositivo. Il file `bikecraft.bikecraft-share` non contiene la chiave: copiala dal campo in sola lettura prima di chiudere la finestra e inviala separatamente. Chi possiede file e chiave può aprire il progetto; una chiave già distribuita non può essere revocata. La finestra cancella i campi quando viene chiusa. La cifratura e l'apertura avvengono localmente con Web Crypto, anche senza rete dopo il caricamento dello Studio.

Per aprire una copia, scegli il file e inserisci la chiave ricevuta separatamente. Formato, dimensioni, chiave e autenticazione devono essere validi; il progetto viene poi normalizzato dal motore locale solo dopo una conferma esplicita. Un errore o l'annullamento conserva il progetto corrente. Il limite è 512.000 byte UTF-8 di JSON prima della cifratura. L'importazione non salva automaticamente il progetto.

Il contenitore v1 è l'intestazione ASCII `BikeCraft share v1` seguita da un carattere newline, un nonce di 12 byte e il cifrato AES-256-GCM con tag di 16 byte; l'intestazione è autenticata come AAD. La chiave casuale di 32 byte usa base64url senza padding. La protezione vale per il contenuto del file condiviso, non per copie in chiaro o dispositivi compromessi. [Verifica browser](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_encrypted_share.cjs)
