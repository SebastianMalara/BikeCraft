# BikeCAD come backend opzionale — decisione del 28 ottobre 2026

Il software closed source può essere pilotato tramite MCP se espone operazioni utilizzabili dall’esterno. La questione pratica è la presenza di API, export e modalità di automazione stabili.

Nella documentazione consultata non è emersa un’API pubblica per leggere e modificare il modello. Questo non dimostra che non esista un’interfaccia privata o concordabile con l’autore. La pagina relativa ai batch descrive il lancio dell’applicazione Java ed è marcata obsoleta; non documenta comandi headless di modellazione. [Avvio batch](https://www.bikecad.ca/starting_from_batch).

Sono documentati export CSV configurabili e export verso FreeCAD. Il percorso iniziale sostenibile è dunque un adattatore di dati: BikeCAD esporta, BikeCraft valida, registra le fonti e genera il proprio modello SolidCraft. Un controllo completo della GUI richiederebbe invece gestione di focus, dialoghi, versione dell’app e verifica dopo ogni operazione. [CSV](https://www.bikecad.ca/exporting_csv_file), [FreeCAD](https://www.bikecad.ca/freecad_export).

Il sito afferma che gli acquirenti Pro possono scaricare gli aggiornamenti senza pagare nuovamente: l’età della copia non implica automaticamente una nuova spesa. L’accesso effettivo dipende dall’account dell’utente. [Download](https://www.bikecad.ca/downloading_bikecadpro).

Decisione: mantenere BikeCraft indipendente e predisporre BikeCAD come ingresso opzionale. Non assumere capacità di modifica bidirezionale dei file BCAD; non copiare librerie proprietarie. Un’eventuale API ufficiale consentirebbe di aggiungere in seguito un backend diretto.
