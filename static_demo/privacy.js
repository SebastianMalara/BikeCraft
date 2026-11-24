/* Privacy and local-storage page for the static BikeCraft bundle.
 *
 * No analytics, no cookies, no fingerprinting, no network calls other than the
 * same-origin privacy-config.json and manifest.json files. The only writes are
 * explicit deletions requested by the user.
 */
(() => {
  "use strict";

  const CONFIG_PATH = "privacy-config.json";
  const SUPPORTED = ["it", "en", "de", "es", "fr", "pt"];
  const KNOWN_LOCAL = [
    "bikecraft:preferences:v1",
    "bikecraft:component-library:v1",
    "bikecraft.construction.columns.v1",
    "bikecraft:visibility-defaults:v1",
    "bikecraft-static-demo-archive-v1",
    "bikecraft:studio-builds:v1",
  ];
  const KNOWN_SESSION = ["bikecraft.palettes"];
  const KNOWN = new Set([...KNOWN_LOCAL, ...KNOWN_SESSION]);

  const STRINGS = {
    it: {
      back: "Torna a Studio",
      kicker: "BikeCraft Studio · modalità web statica",
      title: "Privacy e dati locali",
      lede: "Questa copia di BikeCraft Studio funziona interamente nel browser. Non ci sono account, analytics, cookie di profilazione, fingerprinting o geolocalizzazione IP.",
      draftTitle: "Informativa provvisoria",
      draftBody: "I dati del titolare del trattamento e del fornitore di hosting non sono ancora configurati. Questa pagina descrive il funzionamento tecnico di BikeCraft online, ma non è una privacy policy completa.",
      missingIntro: "Campi da definire prima di considerare completa l'informativa:",
      summaryTitle: "In breve",
      summaryNoTracking: "Nessun tracker, analytics, pixel pubblicitario, profilazione o fingerprinting.",
      summaryNoCookies: "Nessun cookie impostato da BikeCraft online; nessun banner di consenso perché non c'è tracciamento.",
      summaryLocal: "Progetti, misure e preferenze restano nel browser o nei file JSON che scarichi.",
      summaryNoUpload: "Nessun upload di progetti o misure: le richieste di rete sono solo file statici in GET.",
      summaryNoGeo: "Nessuna geolocalizzazione e nessuna lookup geo-IP.",
      storageTitle: "Dati salvati sul dispositivo",
      storageIntro: "Queste chiavi sono usate dal codice di BikeCraft online. La tabella descrive finalità, durata e come eliminarle. I nomi delle chiavi sono tecnici; i valori non vengono mostrati qui.",
      thKey: "Chiave",
      thArea: "Area",
      thPurpose: "Finalità",
      thDuration: "Durata",
      thRemove: "Come eliminare",
      areaLocal: "localStorage",
      areaSession: "sessionStorage",
      prefsPurpose: "Preferenze dell'interfaccia: lingua, vista iniziale, griglia, carta, unità, font e DPI.",
      prefsDuration: "Fino a cancellazione o modifica delle preferenze.",
      libraryPurpose: "Parti e componenti salvati dall'utente nella libreria locale.",
      libraryDuration: "Fino a cancellazione o sostituzione della libreria.",
      columnsPurpose: "Colonne scelte per l'esportazione della tabella di costruzione.",
      columnsDuration: "Fino a cancellazione o nuova scelta delle colonne.",
      visibilityPurpose: "Preferenze di visibilità delle parti del disegno.",
      visibilityDuration: "Fino a cancellazione o ripristino dei valori predefiniti.",
      archivePurpose: "Revisioni dei progetti archiviate in BikeCraft online, incluso il documento e i dati del ciclista salvati nel progetto.",
      archiveDuration: "Fino a cancellazione; massimo 24 revisioni o 4 MB.",
      palettesPurpose: "Posizione e pannelli aperti delle palette, solo per mantenere il layout durante la sessione.",
      palettesDuration: "Fino alla chiusura della scheda o del browser.",
      buildsPurpose: "Stato di vecchie generazioni 3D. BikeCraft online non include la generazione 3D e la chiave non viene usata.",
      buildsDuration: "Solo se presente da una versione precedente; non viene scritta da BikeCraft online.",
      removePage: "Da questa pagina o dai dati del sito nel browser.",
      removeSession: "Chiudendo la scheda, da questa pagina o dai dati del sito.",
      removeUnused: "Può essere eliminata da questa pagina; non serve al funzionamento.",
      removeKey: "Elimina",
      actualTitle: "Rilevato ora in questo browser",
      actualIntro: "Lettura delle sole chiavi con prefisso BikeCraft. Vengono mostrati nomi e dimensioni, non i contenuti.",
      actualEmpty: "Nessun dato BikeCraft rilevato in questo browser.",
      actualSummary: "Chiavi BikeCraft presenti: {count} · {bytes} byte.",
      actualUnknown: "Non documentata",
      actualDocumented: "Documentata",
      actualArea: "Area",
      clearAll: "Elimina tutti i dati BikeCraft di questo sito",
      clearConfirm: "Eliminare {count} chiavi BikeCraft da questo browser? L'operazione non può essere annullata.",
      cleared: "{count} chiavi eliminate.",
      storageUnavailable: "Lo storage del browser non è accessibile in questa modalità.",
      storageNoOther: "Non vengono usati cookie, IndexedDB, Cache Storage o Service Worker. Il controllo qui sopra elenca anche eventuali cache o Service Worker presenti nell'origine.",
      storageHttpCache: "La cache HTTP del browser può conservare i file statici secondo le impostazioni del browser; non contiene dati di progetto e non è gestita dall'app.",
      storageBrowser: "Per eliminare tutto, usa anche i controlli del browser: Impostazioni → Privacy e sicurezza → Cookie e dati dei siti. La rimozione dei dati del sito elimina anche l'archivio e le preferenze di Studio per questa origine.",
      projectTitle: "Progetti, misure e file",
      projectBody1: "Il documento del progetto, le quote e le misure del ciclista restano nella memoria della scheda. Non vengono inviati a un server: BikeCraft online non ha un'API di salvataggio.",
      projectBody2: "Apri e Salva JSON leggono e scrivono file sul tuo dispositivo. L'archivio progetti usa localStorage e resta su questo browser. La copia cifrata viene creata localmente e il file scaricato resta sotto il tuo controllo.",
      projectBody3: "Se elimini i dati del sito, perdi l'archivio locale e le preferenze non esportate. Scarica i JSON che vuoi conservare.",
      requestsTitle: "Richieste di rete e log dell'hosting",
      requestsLocalTitle: "Dati locali",
      requestsLocalBody: "Restano nel browser: progetto, misure, preferenze, archivio e cronologia della sessione. Non compaiono nei log del server.",
      requestsServerTitle: "Richieste e log del server",
      requestsServerBody: "Le uniche richieste di rete sono GET di file statici (HTML, JavaScript, CSS, JSON di configurazione e WASM). Non ci sono POST, upload o chiamate API.",
      requestsIncludedServer: "Il server statico incluso non registra le richieste. Un hosting esterno può registrare IP, data e ora, URL, user-agent e codice di risposta secondo la propria configurazione.",
      requestsNoGeo: "BikeCraft online non fa lookup geo-IP e non usa l'IP per profilazione. L'hosting può comunque vedere l'IP nella normale richiesta HTTP.",
      requestsThirdParty: "Questa pagina non carica risorse da terze parti. I link alle fonti si aprono solo se li clicchi.",
      requestsSolidCraft: "BikeCraft Online non contatta SolidCraft. Nella Self-hosted il comando «Apri in SolidCraft web» apre il sito su richiesta e lascia a te la scelta del file dal computer.",
      controllerTitle: "Titolare del trattamento e contatti",
      controllerIntro: "Il titolare è il soggetto che pubblica questa copia. I valori sono letti da privacy-config.json e non vengono inventati da BikeCraft online.",
      controllerName: "Titolare",
      controllerAddress: "Indirizzo",
      controllerEmail: "Email privacy",
      controllerPec: "PEC",
      controllerContact: "Contatto privacy",
      hostingTitle: "Fornitore di hosting",
      hostingIntro: "Il fornitore che serve questa cartella statica può trattare i log delle richieste. Compila i campi in privacy-config.json prima di pubblicare una policy completa.",
      hostingProvider: "Fornitore",
      hostingRole: "Ruolo",
      hostingLocation: "Sede o regione del server",
      hostingLogs: "Log delle richieste",
      hostingLogFields: "Campi registrati",
      hostingRetention: "Conservazione dei log",
      hostingPrivacy: "Informativa del fornitore",
      hostingDpa: "Accordo sul trattamento",
      rightsTitle: "Perché, consenso e diritti",
      rightsBody: "L'archiviazione locale è usata per fornire le funzioni richieste (preferenze, archivio, libreria e layout di sessione) o per conservare dati che restano sul tuo dispositivo. Non viene usata per analytics, profilazione o pubblicità.",
      rightsNoBanner: "Poiché non ci sono cookie di profilazione, tracker o altri strumenti di tracciamento, questa modalità non mostra un banner di consenso. L'informativa è questa pagina, raggiungibile anche dal link fisso in Studio.",
      rightsFuture: "Qualsiasi futura introduzione di analytics o tracciamento non sarebbe coperta da questa modalità e richiederebbe una valutazione e, se necessario, un consenso preventivo.",
      rightsContact: "Per esercitare i diritti previsti dagli articoli 15-22 del GDPR, usa i contatti del titolare quando configurati. Puoi anche rivolgerti al Garante per la protezione dei dati personali.",
      statusTitle: "Stato di questa informativa",
      statusDraft: "Stato: provvisoria. Titolare, hosting o versione non sono definiti.",
      statusIncomplete: "Configurazione incompleta: la policy resta provvisoria.",
      statusConfigured: "Dati del titolare e dell'hosting definiti. La policy è configurata; resta consigliata una verifica legale.",
      statusVersion: "Versione",
      statusUpdated: "Ultimo aggiornamento",
      statusEffective: "Decorrenza",
      statusNote: "La presenza dei campi non sostituisce una verifica legale. La policy è completa solo quando titolare, hosting e date sono definiti e la versione è approvata.",
      sourcesTitle: "Fonti",
      sourceFaq: "Garante Privacy — FAQ Cookie",
      sourceGuidelines: "Garante Privacy — Linee guida cookie e altri strumenti di tracciamento (10 giugno 2021)",
      sourcesNote: "Riferimenti informativi, non un parere legale. Le traduzioni di cortesia non sostituiscono la versione italiana.",
      footer: "BikeCraft Studio · edizione online · nessun tracker, nessun cookie di profilazione.",
      toDefine: "Da definire",
      yes: "Sì",
      no: "No",
      notApplicable: "Non applicabile",
      completeTitle: "Informativa configurata",
      completeBody: "I campi richiesti di titolare, hosting, versione e date sono definiti. Verifica comunque la revisione legale prima della pubblicazione.",
      missingStatus: "Approvazione finale della policy",
      missingControllerName: "Nome del titolare",
      missingControllerAddress: "Indirizzo del titolare",
      missingControllerEmail: "Email o contatto privacy",
      missingHostingProvider: "Nome del fornitore di hosting",
      missingHostingRole: "Ruolo del fornitore (titolare o responsabile)",
      missingHostingLocation: "Sede o regione del server",
      missingHostingLogs: "Presenza dei log delle richieste",
      missingHostingLogFields: "Campi registrati nei log",
      missingHostingRetention: "Durata di conservazione dei log",
      missingHostingPrivacy: "Informativa privacy del fornitore",
      missingHostingDpa: "Accordo sul trattamento (DPA)",
      missingPolicyVersion: "Versione della policy",
      missingPolicyUpdated: "Data di aggiornamento",
      missingPolicyEffective: "Data di decorrenza",
      configUnavailable: "Configurazione privacy non disponibile: l'informativa resta provvisoria.",
      configMissing: "File privacy-config.json non trovato o non leggibile.",
      otherNone: "Nessuna cache, Service Worker o IndexedDB rilevati.",
      otherCaches: "Cache Storage: {count}.",
      otherWorkers: "Service Worker: {count}.",
      otherIndexed: "IndexedDB: {count}.",
      otherCookies: "Cookie leggibili da JavaScript: {count}.",
      otherCookieNone: "Nessun cookie leggibile da JavaScript.",
      languageNote: "Questa informativa è disponibile in italiano, inglese e francese. Per questa lingua viene mostrata la versione inglese.",
      missingCount: "{count} campi da definire.",
    },
    en: {
      back: "Back to Studio",
      kicker: "BikeCraft Studio · static web mode",
      title: "Privacy and local data",
      lede: "This copy of BikeCraft Studio runs entirely in your browser. There are no accounts, analytics, profiling cookies, fingerprinting or IP geolocation.",
      draftTitle: "Provisional notice",
      draftBody: "The controller and hosting provider details are not configured yet. This page describes the technical behaviour of BikeCraft online, but it is not a complete privacy policy.",
      missingIntro: "Fields to define before the notice can be considered complete:",
      summaryTitle: "At a glance",
      summaryNoTracking: "No trackers, analytics, advertising pixels, profiling or fingerprinting.",
      summaryNoCookies: "No cookies are set by BikeCraft online; no consent banner because there is no tracking.",
      summaryLocal: "Projects, measurements and preferences stay in your browser or in JSON files you download.",
      summaryNoUpload: "No project or measurement uploads: network requests are static GETs only.",
      summaryNoGeo: "No geolocation and no geo-IP lookup.",
      storageTitle: "Data stored on this device",
      storageIntro: "These keys are used by the BikeCraft online code. The table describes purpose, duration and how to delete them. Key names are technical; values are not shown here.",
      thKey: "Key",
      thArea: "Area",
      thPurpose: "Purpose",
      thDuration: "Duration",
      thRemove: "How to delete",
      areaLocal: "localStorage",
      areaSession: "sessionStorage",
      prefsPurpose: "Interface preferences: language, starting view, grid, paper, units, font and DPI.",
      prefsDuration: "Until deleted or the preferences are changed.",
      libraryPurpose: "Parts and components saved by the user in the local library.",
      libraryDuration: "Until deleted or the library is replaced.",
      columnsPurpose: "Columns selected for the construction table export.",
      columnsDuration: "Until deleted or the columns are selected again.",
      visibilityPurpose: "Visibility preferences for drawing parts.",
      visibilityDuration: "Until deleted or the defaults are restored.",
      archivePurpose: "Project revisions archived in BikeCraft online, including the document and rider data saved in the project.",
      archiveDuration: "Until deleted; maximum 24 revisions or 4 MB.",
      palettesPurpose: "Palette positions and open panels, only to keep the layout during the session.",
      palettesDuration: "Until the tab or browser is closed.",
      buildsPurpose: "State of old 3D builds. BikeCraft online has no 3D generation and this key is not used.",
      buildsDuration: "Only if left by a previous version; BikeCraft online does not write it.",
      removePage: "From this page or from the browser's site data.",
      removeSession: "By closing the tab, from this page or from the browser's site data.",
      removeUnused: "It can be deleted from this page; it is not needed.",
      removeKey: "Delete",
      actualTitle: "Detected now in this browser",
      actualIntro: "Reads only keys with the BikeCraft prefix. Names and sizes are shown, not contents.",
      actualEmpty: "No BikeCraft data detected in this browser.",
      actualSummary: "BikeCraft keys present: {count} · {bytes} bytes.",
      actualUnknown: "Not documented",
      actualDocumented: "Documented",
      actualArea: "Area",
      clearAll: "Delete all BikeCraft data for this site",
      clearConfirm: "Delete {count} BikeCraft keys from this browser? This cannot be undone.",
      cleared: "{count} keys deleted.",
      storageUnavailable: "Browser storage is not accessible in this mode.",
      storageNoOther: "No cookies, IndexedDB, Cache Storage or Service Worker are used. The check above also lists any cache or Service Worker present on this origin.",
      storageHttpCache: "The browser's HTTP cache may keep static files according to browser settings; it contains no project data and is not managed by the app.",
      storageBrowser: "To delete everything, also use the browser controls: Settings → Privacy and security → Cookies and site data. Removing site data also removes the Studio archive and preferences for this origin.",
      projectTitle: "Projects, measurements and files",
      projectBody1: "The project document, dimensions and rider measurements stay in the tab's memory. They are not sent to a server: BikeCraft online has no saving API.",
      projectBody2: "Open and Save JSON read and write files on your device. The project archive uses localStorage and stays in this browser. The encrypted copy is created locally and the downloaded file remains under your control.",
      projectBody3: "If you delete site data, you lose the local archive and preferences that were not exported. Download the JSON files you want to keep.",
      requestsTitle: "Network requests and hosting logs",
      requestsLocalTitle: "Local data",
      requestsLocalBody: "Stays in the browser: project, measurements, preferences, archive and session history. It does not appear in server logs.",
      requestsServerTitle: "Server requests and logs",
      requestsServerBody: "The only network requests are GETs for static files (HTML, JavaScript, CSS, configuration JSON and WASM). There are no POSTs, uploads or API calls.",
      requestsIncludedServer: "The included static server does not log requests. An external hosting provider may log IP, date and time, URL, user agent and response code according to its configuration.",
      requestsNoGeo: "BikeCraft online does not perform geo-IP lookups or use the IP for profiling. The hosting provider can still see the IP in the normal HTTP request.",
      requestsThirdParty: "This page loads no third-party resources. Source links open only when you click them.",
      requestsSolidCraft: "BikeCraft Online does not contact SolidCraft. In the self-hosted edition, “Open in SolidCraft web” opens the site on request and lets you choose the file from your computer.",
      controllerTitle: "Data controller and contacts",
      controllerIntro: "The controller is the subject publishing this copy. Values are read from privacy-config.json and are not invented by BikeCraft online.",
      controllerName: "Controller",
      controllerAddress: "Address",
      controllerEmail: "Privacy email",
      controllerPec: "Certified email (PEC)",
      controllerContact: "Privacy contact",
      hostingTitle: "Hosting provider",
      hostingIntro: "The provider serving this static folder may process request logs. Fill in privacy-config.json before publishing a complete policy.",
      hostingProvider: "Provider",
      hostingRole: "Role",
      hostingLocation: "Server location or region",
      hostingLogs: "Request logs",
      hostingLogFields: "Logged fields",
      hostingRetention: "Log retention",
      hostingPrivacy: "Provider privacy notice",
      hostingDpa: "Data processing agreement",
      rightsTitle: "Purpose, consent and rights",
      rightsBody: "Local storage is used to provide requested features (preferences, archive, library and session layout) or to keep data on your device. It is not used for analytics, profiling or advertising.",
      rightsNoBanner: "Because there are no profiling cookies, trackers or other tracking tools, this mode shows no consent banner. This page is the notice, also reachable from the fixed link in Studio.",
      rightsFuture: "Any future analytics or tracking would not be covered by this mode and would require an assessment and, where necessary, prior consent.",
      rightsContact: "To exercise the rights under Articles 15-22 GDPR, use the controller's contacts when configured. You may also contact the Italian data protection authority (Garante).",
      statusTitle: "Status of this notice",
      statusDraft: "Status: provisional. Controller, hosting or version are not defined.",
      statusIncomplete: "Incomplete configuration: the policy remains provisional.",
      statusConfigured: "Controller and hosting details are defined. The policy is configured; legal review is still recommended.",
      statusVersion: "Version",
      statusUpdated: "Last updated",
      statusEffective: "Effective date",
      statusNote: "Having fields filled in does not replace legal review. The policy is complete only when controller, hosting and dates are defined and the version is approved.",
      sourcesTitle: "Sources",
      sourceFaq: "Italian Data Protection Authority — Cookie FAQ",
      sourceGuidelines: "Italian Data Protection Authority — Guidelines on cookies and other tracking tools (10 June 2021)",
      sourcesNote: "Informational references, not legal advice. Courtesy translations do not replace the Italian version.",
      footer: "BikeCraft Studio · online edition · no trackers, no profiling cookies.",
      toDefine: "Not defined",
      yes: "Yes",
      no: "No",
      notApplicable: "Not applicable",
      completeTitle: "Notice configured",
      completeBody: "The required controller, hosting, version and date fields are defined. Legal review is still recommended before publication.",
      missingStatus: "Final approval of the policy",
      missingControllerName: "Controller name",
      missingControllerAddress: "Controller address",
      missingControllerEmail: "Privacy email or contact",
      missingHostingProvider: "Hosting provider name",
      missingHostingRole: "Provider role (controller or processor)",
      missingHostingLocation: "Server location or region",
      missingHostingLogs: "Whether request logs exist",
      missingHostingLogFields: "Fields recorded in logs",
      missingHostingRetention: "Log retention period",
      missingHostingPrivacy: "Provider privacy notice",
      missingHostingDpa: "Data processing agreement (DPA)",
      missingPolicyVersion: "Policy version",
      missingPolicyUpdated: "Last updated date",
      missingPolicyEffective: "Effective date",
      configUnavailable: "Privacy configuration unavailable: the notice remains provisional.",
      configMissing: "privacy-config.json is missing or unreadable.",
      otherNone: "No cache, Service Worker or IndexedDB detected.",
      otherCaches: "Cache Storage: {count}.",
      otherWorkers: "Service Worker: {count}.",
      otherIndexed: "IndexedDB: {count}.",
      otherCookies: "Cookies readable by JavaScript: {count}.",
      otherCookieNone: "No cookies readable by JavaScript.",
      languageNote: "This notice is available in Italian, English and French. For this language, the English version is shown.",
      missingCount: "{count} fields to define.",
    },
    fr: {
      back: "Retour à Studio",
      kicker: "BikeCraft Studio · mode web statique",
      title: "Confidentialité et données locales",
      lede: "Cette copie de BikeCraft Studio fonctionne entièrement dans le navigateur. Pas de comptes, d'analytics, de cookies de profilage, d'empreinte numérique ni de géolocalisation IP.",
      draftTitle: "Information provisoire",
      draftBody: "Les coordonnées du responsable du traitement et de l'hébergeur ne sont pas encore configurées. Cette page décrit le fonctionnement technique de BikeCraft online, mais ce n'est pas une politique de confidentialité complète.",
      missingIntro: "Champs à définir avant de considérer l'information comme complète :",
      summaryTitle: "En bref",
      summaryNoTracking: "Aucun traceur, analytics, pixel publicitaire, profilage ou empreinte numérique.",
      summaryNoCookies: "Aucun cookie posé par BikeCraft online ; aucune bannière de consentement car il n'y a pas de traçage.",
      summaryLocal: "Les projets, mesures et préférences restent dans le navigateur ou dans les fichiers JSON téléchargés.",
      summaryNoUpload: "Aucun envoi de projets ou de mesures : les requêtes réseau sont uniquement des GET de fichiers statiques.",
      summaryNoGeo: "Aucune géolocalisation et aucune recherche géo-IP.",
      storageTitle: "Données enregistrées sur l'appareil",
      storageIntro: "Ces clés sont utilisées par le code de BikeCraft online. Le tableau décrit la finalité, la durée et la suppression. Les noms sont techniques ; les valeurs ne sont pas affichées ici.",
      thKey: "Clé",
      thArea: "Zone",
      thPurpose: "Finalité",
      thDuration: "Durée",
      thRemove: "Suppression",
      areaLocal: "localStorage",
      areaSession: "sessionStorage",
      prefsPurpose: "Préférences de l'interface : langue, vue initiale, grille, papier, unités, police et DPI.",
      prefsDuration: "Jusqu'à suppression ou modification des préférences.",
      libraryPurpose: "Pièces et composants enregistrés par l'utilisateur dans la bibliothèque locale.",
      libraryDuration: "Jusqu'à suppression ou remplacement de la bibliothèque.",
      columnsPurpose: "Colonnes choisies pour l'export du tableau de construction.",
      columnsDuration: "Jusqu'à suppression ou nouveau choix des colonnes.",
      visibilityPurpose: "Préférences de visibilité des parties du dessin.",
      visibilityDuration: "Jusqu'à suppression ou restauration des valeurs par défaut.",
      archivePurpose: "Révisions de projets archivées dans BikeCraft online, y compris le document et les données du cycliste enregistrées dans le projet.",
      archiveDuration: "Jusqu'à suppression ; maximum 24 révisions ou 4 Mo.",
      palettesPurpose: "Position et panneaux ouverts des palettes, uniquement pour conserver la disposition pendant la session.",
      palettesDuration: "Jusqu'à la fermeture de l'onglet ou du navigateur.",
      buildsPurpose: "État d'anciennes générations 3D. BikeCraft online n'a pas de génération 3D et cette clé n'est pas utilisée.",
      buildsDuration: "Uniquement si elle provient d'une version précédente ; BikeCraft online ne l'écrit pas.",
      removePage: "Depuis cette page ou les données du site dans le navigateur.",
      removeSession: "En fermant l'onglet, depuis cette page ou les données du site.",
      removeUnused: "Peut être supprimée depuis cette page ; elle n'est pas nécessaire.",
      removeKey: "Supprimer",
      actualTitle: "Détecté maintenant dans ce navigateur",
      actualIntro: "Lecture des seules clés préfixées BikeCraft. Les noms et tailles sont affichés, pas les contenus.",
      actualEmpty: "Aucune donnée BikeCraft détectée dans ce navigateur.",
      actualSummary: "Clés BikeCraft présentes : {count} · {bytes} octets.",
      actualUnknown: "Non documentée",
      actualDocumented: "Documentée",
      actualArea: "Zone",
      clearAll: "Supprimer toutes les données BikeCraft de ce site",
      clearConfirm: "Supprimer {count} clés BikeCraft de ce navigateur ? Cette action est irréversible.",
      cleared: "{count} clés supprimées.",
      storageUnavailable: "Le stockage du navigateur n'est pas accessible dans ce mode.",
      storageNoOther: "Aucun cookie, IndexedDB, Cache Storage ou Service Worker n'est utilisé. Le contrôle ci-dessus liste aussi les caches ou Service Workers présents sur cette origine.",
      storageHttpCache: "Le cache HTTP du navigateur peut conserver des fichiers statiques selon les réglages du navigateur ; il ne contient pas de données de projet et n'est pas géré par l'application.",
      storageBrowser: "Pour tout supprimer, utilisez aussi les réglages du navigateur : Paramètres → Confidentialité et sécurité → Cookies et données de sites. La suppression des données du site supprime aussi l'archive et les préférences de Studio pour cette origine.",
      projectTitle: "Projets, mesures et fichiers",
      projectBody1: "Le document du projet, les cotes et les mesures du cycliste restent dans la mémoire de l'onglet. Ils ne sont pas envoyés à un serveur : BikeCraft online n'a pas d'API d'enregistrement.",
      projectBody2: "Ouvrir et Enregistrer JSON lisent et écrivent des fichiers sur votre appareil. L'archive utilise localStorage et reste dans ce navigateur. La copie chiffrée est créée localement et le fichier téléchargé reste sous votre contrôle.",
      projectBody3: "Si vous supprimez les données du site, vous perdez l'archive locale et les préférences non exportées. Téléchargez les JSON à conserver.",
      requestsTitle: "Requêtes réseau et journaux de l'hébergeur",
      requestsLocalTitle: "Données locales",
      requestsLocalBody: "Restent dans le navigateur : projet, mesures, préférences, archive et historique de session. Elles n'apparaissent pas dans les journaux du serveur.",
      requestsServerTitle: "Requêtes et journaux du serveur",
      requestsServerBody: "Les seules requêtes réseau sont des GET de fichiers statiques (HTML, JavaScript, CSS, JSON de configuration et WASM). Aucun POST, envoi ou appel API.",
      requestsIncludedServer: "Le serveur statique inclus ne journalise pas les requêtes. Un hébergeur externe peut journaliser l'IP, la date et l'heure, l'URL, l'agent utilisateur et le code de réponse selon sa configuration.",
      requestsNoGeo: "BikeCraft online ne fait pas de recherche géo-IP et n'utilise pas l'IP pour le profilage. L'hébergeur peut néanmoins voir l'IP dans la requête HTTP normale.",
      requestsThirdParty: "Cette page ne charge aucune ressource tierce. Les liens vers les sources ne s'ouvrent qu'au clic.",
      requestsSolidCraft: "BikeCraft Online ne contacte pas SolidCraft. Dans l’édition auto-hébergée, « Ouvrir dans SolidCraft web » ouvre le site à votre demande et vous laisse choisir le fichier sur votre ordinateur.",
      controllerTitle: "Responsable du traitement et contacts",
      controllerIntro: "Le responsable est le sujet qui publie cette copie. Les valeurs sont lues dans privacy-config.json et ne sont pas inventées par BikeCraft online.",
      controllerName: "Responsable",
      controllerAddress: "Adresse",
      controllerEmail: "E-mail confidentialité",
      controllerPec: "E-mail certifiée (PEC)",
      controllerContact: "Contact confidentialité",
      hostingTitle: "Hébergeur",
      hostingIntro: "L'hébergeur qui sert ce dossier statique peut traiter les journaux de requêtes. Renseignez privacy-config.json avant de publier une politique complète.",
      hostingProvider: "Hébergeur",
      hostingRole: "Rôle",
      hostingLocation: "Emplacement ou région du serveur",
      hostingLogs: "Journaux des requêtes",
      hostingLogFields: "Champs journalisés",
      hostingRetention: "Conservation des journaux",
      hostingPrivacy: "Politique de confidentialité de l'hébergeur",
      hostingDpa: "Accord de traitement des données",
      rightsTitle: "Finalité, consentement et droits",
      rightsBody: "Le stockage local sert à fournir les fonctions demandées (préférences, archive, bibliothèque et disposition de session) ou à conserver des données sur votre appareil. Il n'est pas utilisé pour l'analytics, le profilage ou la publicité.",
      rightsNoBanner: "Comme il n'y a pas de cookies de profilage, de traceurs ou d'autres outils de traçage, ce mode n'affiche pas de bannière de consentement. Cette page constitue l'information, également accessible depuis le lien fixe dans Studio.",
      rightsFuture: "Toute introduction future d'analytics ou de traçage ne serait pas couverte par ce mode et exigerait une évaluation et, si nécessaire, un consentement préalable.",
      rightsContact: "Pour exercer les droits prévus aux articles 15-22 du RGPD, utilisez les contacts du responsable lorsqu'ils sont configurés. Vous pouvez aussi saisir le Garante italien.",
      statusTitle: "État de cette information",
      statusDraft: "État : provisoire. Responsable, hébergeur ou version ne sont pas définis.",
      statusIncomplete: "Configuration incomplète : la politique reste provisoire.",
      statusConfigured: "Les données du responsable et de l'hébergeur sont définies. La politique est configurée ; une revue juridique reste recommandée.",
      statusVersion: "Version",
      statusUpdated: "Dernière mise à jour",
      statusEffective: "Date d'effet",
      statusNote: "La présence des champs ne remplace pas une revue juridique. La politique n'est complète que lorsque responsable, hébergeur et dates sont définis et la version approuvée.",
      sourcesTitle: "Sources",
      sourceFaq: "Autorité italienne de protection des données — FAQ Cookies",
      sourceGuidelines: "Autorité italienne de protection des données — Lignes directrices cookies et autres outils de traçage (10 juin 2021)",
      sourcesNote: "Références informatives, pas un avis juridique. Les traductions de courtoisie ne remplacent pas la version italienne.",
      footer: "BikeCraft Studio · édition en ligne · aucun traceur, aucun cookie de profilage.",
      toDefine: "Non défini",
      yes: "Oui",
      no: "Non",
      notApplicable: "Non applicable",
      completeTitle: "Information configurée",
      completeBody: "Les champs requis du responsable, de l'hébergeur, de la version et des dates sont définis. Une revue juridique reste recommandée avant publication.",
      missingStatus: "Approbation finale de la politique",
      missingControllerName: "Nom du responsable",
      missingControllerAddress: "Adresse du responsable",
      missingControllerEmail: "E-mail ou contact confidentialité",
      missingHostingProvider: "Nom de l'hébergeur",
      missingHostingRole: "Rôle de l'hébergeur (responsable ou sous-traitant)",
      missingHostingLocation: "Emplacement ou région du serveur",
      missingHostingLogs: "Présence de journaux de requêtes",
      missingHostingLogFields: "Champs journalisés",
      missingHostingRetention: "Durée de conservation des journaux",
      missingHostingPrivacy: "Politique de confidentialité de l'hébergeur",
      missingHostingDpa: "Accord de traitement des données (DPA)",
      missingPolicyVersion: "Version de la politique",
      missingPolicyUpdated: "Date de mise à jour",
      missingPolicyEffective: "Date d'effet",
      configUnavailable: "Configuration de confidentialité indisponible : l'information reste provisoire.",
      configMissing: "privacy-config.json est absent ou illisible.",
      otherNone: "Aucun cache, Service Worker ou IndexedDB détecté.",
      otherCaches: "Cache Storage : {count}.",
      otherWorkers: "Service Worker : {count}.",
      otherIndexed: "IndexedDB : {count}.",
      otherCookies: "Cookies lisibles par JavaScript : {count}.",
      otherCookieNone: "Aucun cookie lisible par JavaScript.",
      languageNote: "Cette information est disponible en italien, anglais et français. Pour cette langue, la version anglaise est affichée.",
      missingCount: "{count} champs à définir.",
    },
    de: {
      back: "Zurück zu Studio",
      kicker: "BikeCraft Studio · statischer Webmodus",
      title: "Datenschutz und lokale Daten",
      lede: "Diese Kopie von BikeCraft Studio läuft vollständig im Browser. Es gibt keine Konten, Analytics, Profiling-Cookies, Fingerprinting oder IP-Geolokalisierung.",
      draftTitle: "Vorläufige Information",
      draftBody: "Die Angaben zum Verantwortlichen und zum Hosting-Anbieter sind noch nicht konfiguriert. Diese Seite beschreibt das technische Verhalten von BikeCraft online, ist aber keine vollständige Datenschutzerklärung.",
      missingIntro: "Felder, die vor einer vollständigen Information definiert werden müssen:",
      summaryTitle: "Auf einen Blick",
      summaryNoTracking: "Keine Tracker, Analytics, Werbepixel, Profilbildung oder Fingerprinting.",
      summaryNoCookies: "BikeCraft online setzt keine Cookies; kein Consent-Banner, weil kein Tracking erfolgt.",
      summaryLocal: "Projekte, Maße und Einstellungen bleiben im Browser oder in heruntergeladenen JSON-Dateien.",
      summaryNoUpload: "Kein Upload von Projekten oder Maßen: Netzwerkanfragen sind ausschließlich statische GETs.",
      summaryNoGeo: "Keine Geolokalisierung und keine Geo-IP-Abfrage.",
      storageTitle: "Auf diesem Gerät gespeicherte Daten",
      storageIntro: "Diese Schlüssel werden vom Code von BikeCraft online verwendet. Die Tabelle beschreibt Zweck, Dauer und Löschung. Schlüsselnamen sind technisch; Werte werden hier nicht angezeigt.",
      thKey: "Schlüssel",
      thArea: "Bereich",
      thPurpose: "Zweck",
      thDuration: "Dauer",
      thRemove: "Löschen",
      areaLocal: "localStorage",
      areaSession: "sessionStorage",
      prefsPurpose: "Oberflächeneinstellungen: Sprache, Startansicht, Raster, Papier, Einheiten, Schrift und DPI.",
      prefsDuration: "Bis zur Löschung oder Änderung der Einstellungen.",
      libraryPurpose: "Vom Nutzer in der lokalen Bibliothek gespeicherte Teile und Komponenten.",
      libraryDuration: "Bis zur Löschung oder zum Ersetzen der Bibliothek.",
      columnsPurpose: "Ausgewählte Spalten für den Export der Konstruktionstabelle.",
      columnsDuration: "Bis zur Löschung oder erneuten Spaltenauswahl.",
      visibilityPurpose: "Sichtbarkeitseinstellungen für Zeichnungsteile.",
      visibilityDuration: "Bis zur Löschung oder Wiederherstellung der Standardwerte.",
      archivePurpose: "In BikeCraft online archivierte Projektstände, einschließlich Dokument und im Projekt gespeicherter Fahrerdaten.",
      archiveDuration: "Bis zur Löschung; maximal 24 Stände oder 4 MB.",
      palettesPurpose: "Positionen und geöffnete Panels der Paletten, nur zur Beibehaltung des Layouts während der Sitzung.",
      palettesDuration: "Bis zum Schließen des Tabs oder Browsers.",
      buildsPurpose: "Status alter 3D-Generierungen. BikeCraft online hat keine 3D-Generierung und der Schlüssel wird nicht verwendet.",
      buildsDuration: "Nur falls aus einer früheren Version vorhanden; BikeCraft online schreibt ihn nicht.",
      removePage: "Über diese Seite oder die Websitedaten im Browser.",
      removeSession: "Beim Schließen des Tabs, über diese Seite oder die Websitedaten.",
      removeUnused: "Kann über diese Seite gelöscht werden; er ist nicht erforderlich.",
      removeKey: "Löschen",
      actualTitle: "Jetzt in diesem Browser erkannt",
      actualIntro: "Nur Schlüssel mit BikeCraft-Präfix werden gelesen. Namen und Größen werden angezeigt, keine Inhalte.",
      actualEmpty: "Keine BikeCraft-Daten in diesem Browser erkannt.",
      actualSummary: "Vorhandene BikeCraft-Schlüssel: {count} · {bytes} Bytes.",
      actualUnknown: "Nicht dokumentiert",
      actualDocumented: "Dokumentiert",
      actualArea: "Bereich",
      clearAll: "Alle BikeCraft-Daten dieser Website löschen",
      clearConfirm: "{count} BikeCraft-Schlüssel aus diesem Browser löschen? Dies kann nicht rückgängig gemacht werden.",
      cleared: "{count} Schlüssel gelöscht.",
      storageUnavailable: "Der Browserspeicher ist in diesem Modus nicht zugänglich.",
      storageNoOther: "Es werden keine Cookies, IndexedDB, Cache Storage oder Service Worker verwendet. Die Prüfung oben listet auch vorhandene Caches oder Service Worker dieser Origin auf.",
      storageHttpCache: "Der HTTP-Cache des Browsers kann statische Dateien gemäß den Browsereinstellungen speichern; er enthält keine Projektdaten und wird nicht von der App verwaltet.",
      storageBrowser: "Zum vollständigen Löschen auch die Browsereinstellungen verwenden: Einstellungen → Datenschutz und Sicherheit → Cookies und Websitedaten. Das Löschen der Websitedaten entfernt auch Archiv und Einstellungen von Studio für diese Origin.",
      projectTitle: "Projekte, Maße und Dateien",
      projectBody1: "Das Projektdokument, die Maße und die Fahrerdaten bleiben im Speicher des Tabs. Sie werden nicht an einen Server gesendet: BikeCraft online hat keine Speicher-API.",
      projectBody2: "JSON öffnen und speichern liest und schreibt Dateien auf dem Gerät. Das Projektarchiv verwendet localStorage und bleibt in diesem Browser. Die verschlüsselte Kopie wird lokal erstellt und die heruntergeladene Datei bleibt unter Ihrer Kontrolle.",
      projectBody3: "Beim Löschen der Websitedaten gehen lokales Archiv und nicht exportierte Einstellungen verloren. Laden Sie die JSON-Dateien herunter, die Sie behalten möchten.",
      requestsTitle: "Netzwerkanfragen und Hosting-Logs",
      requestsLocalTitle: "Lokale Daten",
      requestsLocalBody: "Bleiben im Browser: Projekt, Maße, Einstellungen, Archiv und Sitzungsverlauf. Sie erscheinen nicht in den Server-Logs.",
      requestsServerTitle: "Serveranfragen und Logs",
      requestsServerBody: "Die einzigen Netzwerkanfragen sind GETs für statische Dateien (HTML, JavaScript, CSS, Konfigurations-JSON und WASM). Es gibt keine POSTs, Uploads oder API-Aufrufe.",
      requestsIncludedServer: "Der enthaltene statische Server protokolliert keine Anfragen. Ein externer Hosting-Anbieter kann IP, Datum und Uhrzeit, URL, User-Agent und Antwortcode gemäß seiner Konfiguration protokollieren.",
      requestsNoGeo: "BikeCraft online führt keine Geo-IP-Abfragen durch und nutzt die IP nicht zur Profilbildung. Der Hosting-Anbieter kann die IP in der normalen HTTP-Anfrage dennoch sehen.",
      requestsThirdParty: "Diese Seite lädt keine Ressourcen Dritter. Quellenlinks öffnen sich nur beim Anklicken.",
      requestsSolidCraft: "BikeCraft Online stellt keine Verbindung zu SolidCraft her. In der selbst gehosteten Edition öffnet „In SolidCraft web öffnen“ die Website auf Ihren Wunsch. Sie wählen die Datei auf Ihrem Computer aus.",
      controllerTitle: "Verantwortlicher und Kontakte",
      controllerIntro: "Verantwortlicher ist die Person oder Stelle, die diese Kopie veröffentlicht. Die Werte werden aus privacy-config.json gelesen und nicht von BikeCraft online erfunden.",
      controllerName: "Verantwortlicher",
      controllerAddress: "Anschrift",
      controllerEmail: "Datenschutz-E-Mail",
      controllerPec: "Zertifizierte E-Mail (PEC)",
      controllerContact: "Datenschutzkontakt",
      hostingTitle: "Hosting-Anbieter",
      hostingIntro: "Der Anbieter, der diesen statischen Ordner bereitstellt, kann Anfrage-Logs verarbeiten. Füllen Sie privacy-config.json aus, bevor Sie eine vollständige Erklärung veröffentlichen.",
      hostingProvider: "Anbieter",
      hostingRole: "Rolle",
      hostingLocation: "Standort oder Region des Servers",
      hostingLogs: "Anfrage-Logs",
      hostingLogFields: "Protokollierte Felder",
      hostingRetention: "Aufbewahrung der Logs",
      hostingPrivacy: "Datenschutzerklärung des Anbieters",
      hostingDpa: "Auftragsverarbeitungsvertrag",
      rightsTitle: "Zweck, Einwilligung und Rechte",
      rightsBody: "Der lokale Speicher dient den angeforderten Funktionen (Einstellungen, Archiv, Bibliothek und Sitzungslayout) oder der Aufbewahrung von Daten auf Ihrem Gerät. Er wird nicht für Analytics, Profilbildung oder Werbung verwendet.",
      rightsNoBanner: "Da es keine Profiling-Cookies, Tracker oder anderen Tracking-Tools gibt, zeigt dieser Modus kein Consent-Banner. Diese Seite ist die Information und über den festen Link in Studio erreichbar.",
      rightsFuture: "Jede künftige Einführung von Analytics oder Tracking wäre von diesem Modus nicht abgedeckt und würde eine Prüfung und gegebenenfalls vorherige Einwilligung erfordern.",
      rightsContact: "Zur Ausübung der Rechte nach Artikel 15-22 DSGVO nutzen Sie die Kontakte des Verantwortlichen, sofern konfiguriert. Sie können sich auch an den italienischen Garante wenden.",
      statusTitle: "Status dieser Information",
      statusDraft: "Status: vorläufig. Verantwortlicher, Hosting oder Version sind nicht definiert.",
      statusIncomplete: "Unvollständige Konfiguration: Die Erklärung bleibt vorläufig.",
      statusConfigured: "Angaben zu Verantwortlichem und Hosting sind definiert. Die Erklärung ist konfiguriert; eine rechtliche Prüfung bleibt empfohlen.",
      statusVersion: "Version",
      statusUpdated: "Letzte Aktualisierung",
      statusEffective: "Gültig ab",
      statusNote: "Ausgefüllte Felder ersetzen keine rechtliche Prüfung. Die Erklärung ist erst vollständig, wenn Verantwortlicher, Hosting und Daten definiert und die Version freigegeben ist.",
      sourcesTitle: "Quellen",
      sourceFaq: "Italienische Datenschutzbehörde — Cookie-FAQ",
      sourceGuidelines: "Italienische Datenschutzbehörde — Leitlinien zu Cookies und anderen Tracking-Tools (10. Juni 2021)",
      sourcesNote: "Informative Hinweise, keine Rechtsberatung. Übersetzungen ersetzen nicht die italienische Fassung.",
      footer: "BikeCraft Studio · Online-Edition · keine Tracker, keine Profiling-Cookies.",
      toDefine: "Nicht definiert",
      yes: "Ja",
      no: "Nein",
      notApplicable: "Nicht anwendbar",
      completeTitle: "Information konfiguriert",
      completeBody: "Die erforderlichen Felder zu Verantwortlichem, Hosting, Version und Daten sind definiert. Eine rechtliche Prüfung vor der Veröffentlichung bleibt empfohlen.",
      missingStatus: "Abschließende Freigabe der Erklärung",
      missingControllerName: "Name des Verantwortlichen",
      missingControllerAddress: "Anschrift des Verantwortlichen",
      missingControllerEmail: "Datenschutz-E-Mail oder Kontakt",
      missingHostingProvider: "Name des Hosting-Anbieters",
      missingHostingRole: "Rolle des Anbieters (Verantwortlicher oder Auftragsverarbeiter)",
      missingHostingLocation: "Standort oder Region des Servers",
      missingHostingLogs: "Vorhandensein von Anfrage-Logs",
      missingHostingLogFields: "Protokollierte Felder",
      missingHostingRetention: "Aufbewahrungsdauer der Logs",
      missingHostingPrivacy: "Datenschutzerklärung des Anbieters",
      missingHostingDpa: "Auftragsverarbeitungsvertrag (DPA)",
      missingPolicyVersion: "Version der Erklärung",
      missingPolicyUpdated: "Datum der Aktualisierung",
      missingPolicyEffective: "Gültigkeitsdatum",
      configUnavailable: "Datenschutzkonfiguration nicht verfügbar: Die Information bleibt vorläufig.",
      configMissing: "privacy-config.json fehlt oder ist nicht lesbar.",
      otherNone: "Kein Cache, Service Worker oder IndexedDB erkannt.",
      otherCaches: "Cache Storage: {count}.",
      otherWorkers: "Service Worker: {count}.",
      otherIndexed: "IndexedDB: {count}.",
      otherCookies: "Durch JavaScript lesbare Cookies: {count}.",
      otherCookieNone: "Keine durch JavaScript lesbaren Cookies.",
      languageNote: "Diese Information ist auf Italienisch, Englisch, Französisch, Deutsch, Spanisch und Portugiesisch verfügbar.",
      missingCount: "{count} Felder zu definieren.",
    },
    es: {
      back: "Volver a Studio",
      kicker: "BikeCraft Studio · modo web estático",
      title: "Privacidad y datos locales",
      lede: "Esta copia de BikeCraft Studio funciona enteramente en el navegador. No hay cuentas, analítica, cookies de perfilado, fingerprinting ni geolocalización por IP.",
      draftTitle: "Información provisional",
      draftBody: "Los datos del responsable del tratamiento y del proveedor de alojamiento aún no están configurados. Esta página describe el funcionamiento técnico de BikeCraft online, pero no es una política de privacidad completa.",
      missingIntro: "Campos que deben definirse antes de considerar completa la información:",
      summaryTitle: "En resumen",
      summaryNoTracking: "Sin rastreadores, analítica, píxeles publicitarios, perfilado ni fingerprinting.",
      summaryNoCookies: "BikeCraft online no instala cookies; no hay banner de consentimiento porque no hay seguimiento.",
      summaryLocal: "Proyectos, medidas y preferencias permanecen en el navegador o en los archivos JSON que descargas.",
      summaryNoUpload: "Sin subida de proyectos o medidas: las solicitudes de red son solo GET de archivos estáticos.",
      summaryNoGeo: "Sin geolocalización y sin consulta geo-IP.",
      storageTitle: "Datos guardados en el dispositivo",
      storageIntro: "Estas claves las usa el código de BikeCraft online. La tabla describe finalidad, duración y cómo eliminarlas. Los nombres son técnicos; aquí no se muestran los valores.",
      thKey: "Clave",
      thArea: "Área",
      thPurpose: "Finalidad",
      thDuration: "Duración",
      thRemove: "Cómo eliminar",
      areaLocal: "localStorage",
      areaSession: "sessionStorage",
      prefsPurpose: "Preferencias de la interfaz: idioma, vista inicial, cuadrícula, papel, unidades, fuente y DPI.",
      prefsDuration: "Hasta su eliminación o cambio de preferencias.",
      libraryPurpose: "Piezas y componentes guardados por el usuario en la biblioteca local.",
      libraryDuration: "Hasta su eliminación o sustitución de la biblioteca.",
      columnsPurpose: "Columnas elegidas para exportar la tabla de construcción.",
      columnsDuration: "Hasta su eliminación o nueva elección de columnas.",
      visibilityPurpose: "Preferencias de visibilidad de las partes del dibujo.",
      visibilityDuration: "Hasta su eliminación o restauración de los valores predeterminados.",
      archivePurpose: "Revisiones de proyectos archivadas en BikeCraft online, incluido el documento y los datos del ciclista guardados en el proyecto.",
      archiveDuration: "Hasta su eliminación; máximo 24 revisiones o 4 MB.",
      palettesPurpose: "Posición y paneles abiertos de las paletas, solo para mantener el diseño durante la sesión.",
      palettesDuration: "Hasta cerrar la pestaña o el navegador.",
      buildsPurpose: "Estado de antiguas generaciones 3D. BikeCraft online no incluye la generación 3D y la clave no se usa.",
      buildsDuration: "Solo si procede de una versión anterior; BikeCraft online no la escribe.",
      removePage: "Desde esta página o desde los datos del sitio en el navegador.",
      removeSession: "Al cerrar la pestaña, desde esta página o desde los datos del sitio.",
      removeUnused: "Se puede eliminar desde esta página; no es necesaria.",
      removeKey: "Eliminar",
      actualTitle: "Detectado ahora en este navegador",
      actualIntro: "Se leen solo las claves con prefijo BikeCraft. Se muestran nombres y tamaños, no contenidos.",
      actualEmpty: "No se han detectado datos BikeCraft en este navegador.",
      actualSummary: "Claves BikeCraft presentes: {count} · {bytes} bytes.",
      actualUnknown: "No documentada",
      actualDocumented: "Documentada",
      actualArea: "Área",
      clearAll: "Eliminar todos los datos BikeCraft de este sitio",
      clearConfirm: "¿Eliminar {count} claves BikeCraft de este navegador? No se puede deshacer.",
      cleared: "{count} claves eliminadas.",
      storageUnavailable: "El almacenamiento del navegador no es accesible en este modo.",
      storageNoOther: "No se usan cookies, IndexedDB, Cache Storage ni Service Worker. La comprobación anterior también enumera las cachés o Service Workers presentes en este origen.",
      storageHttpCache: "La caché HTTP del navegador puede conservar archivos estáticos según la configuración del navegador; no contiene datos de proyecto y no la gestiona la app.",
      storageBrowser: "Para eliminarlo todo, usa también los controles del navegador: Configuración → Privacidad y seguridad → Cookies y datos de sitios. Eliminar los datos del sitio también borra el archivo y las preferencias de Studio para este origen.",
      projectTitle: "Proyectos, medidas y archivos",
      projectBody1: "El documento del proyecto, las cotas y las medidas del ciclista permanecen en la memoria de la pestaña. No se envían a un servidor: BikeCraft online no tiene API de guardado.",
      projectBody2: "Abrir y Guardar JSON leen y escriben archivos en tu dispositivo. El archivo de proyectos usa localStorage y permanece en este navegador. La copia cifrada se crea localmente y el archivo descargado queda bajo tu control.",
      projectBody3: "Si eliminas los datos del sitio, pierdes el archivo local y las preferencias no exportadas. Descarga los JSON que quieras conservar.",
      requestsTitle: "Solicitudes de red y registros del alojamiento",
      requestsLocalTitle: "Datos locales",
      requestsLocalBody: "Permanecen en el navegador: proyecto, medidas, preferencias, archivo e historial de sesión. No aparecen en los registros del servidor.",
      requestsServerTitle: "Solicitudes y registros del servidor",
      requestsServerBody: "Las únicas solicitudes de red son GET de archivos estáticos (HTML, JavaScript, CSS, JSON de configuración y WASM). No hay POST, subidas ni llamadas API.",
      requestsIncludedServer: "El servidor estático incluido no registra las solicitudes. Un alojamiento externo puede registrar IP, fecha y hora, URL, user-agent y código de respuesta según su configuración.",
      requestsNoGeo: "BikeCraft online no hace consultas geo-IP ni usa la IP para perfilado. El alojamiento puede ver la IP en la solicitud HTTP normal.",
      requestsThirdParty: "Esta página no carga recursos de terceros. Los enlaces a las fuentes solo se abren al hacer clic.",
      requestsSolidCraft: "BikeCraft Online no se conecta a SolidCraft. En la edición autoalojada, «Abrir en SolidCraft web» abre el sitio cuando lo solicitas y te permite elegir el archivo en tu equipo.",
      controllerTitle: "Responsable del tratamiento y contactos",
      controllerIntro: "El responsable es el sujeto que publica esta copia. Los valores se leen de privacy-config.json y BikeCraft online no los inventa.",
      controllerName: "Responsable",
      controllerAddress: "Dirección",
      controllerEmail: "Email de privacidad",
      controllerPec: "Email certificada (PEC)",
      controllerContact: "Contacto de privacidad",
      hostingTitle: "Proveedor de alojamiento",
      hostingIntro: "El proveedor que sirve esta carpeta estática puede tratar los registros de solicitudes. Complete privacy-config.json antes de publicar una política completa.",
      hostingProvider: "Proveedor",
      hostingRole: "Rol",
      hostingLocation: "Ubicación o región del servidor",
      hostingLogs: "Registros de solicitudes",
      hostingLogFields: "Campos registrados",
      hostingRetention: "Conservación de los registros",
      hostingPrivacy: "Política de privacidad del proveedor",
      hostingDpa: "Acuerdo de tratamiento de datos",
      rightsTitle: "Finalidad, consentimiento y derechos",
      rightsBody: "El almacenamiento local se usa para prestar las funciones solicitadas (preferencias, archivo, biblioteca y diseño de sesión) o para conservar datos en tu dispositivo. No se usa para analítica, perfilado ni publicidad.",
      rightsNoBanner: "Como no hay cookies de perfilado, rastreadores ni otras herramientas de seguimiento, este modo no muestra un banner de consentimiento. Esta página es la información, también accesible desde el enlace fijo de Studio.",
      rightsFuture: "Cualquier introducción futura de analítica o seguimiento no estaría cubierta por este modo y requeriría una evaluación y, si procede, consentimiento previo.",
      rightsContact: "Para ejercer los derechos de los artículos 15-22 del RGPD, usa los contactos del responsable cuando estén configurados. También puedes dirigirte al Garante italiano.",
      statusTitle: "Estado de esta información",
      statusDraft: "Estado: provisional. Responsable, alojamiento o versión no están definidos.",
      statusIncomplete: "Configuración incompleta: la política sigue siendo provisional.",
      statusConfigured: "Los datos del responsable y del alojamiento están definidos. La política está configurada; se recomienda una revisión legal.",
      statusVersion: "Versión",
      statusUpdated: "Última actualización",
      statusEffective: "Fecha de entrada en vigor",
      statusNote: "Tener los campos completados no sustituye una revisión legal. La política solo está completa cuando responsable, alojamiento y fechas están definidos y la versión aprobada.",
      sourcesTitle: "Fuentes",
      sourceFaq: "Autoridad italiana de protección de datos — FAQ Cookies",
      sourceGuidelines: "Autoridad italiana de protección de datos — Directrices sobre cookies y otras herramientas de seguimiento (10 de junio de 2021)",
      sourcesNote: "Referencias informativas, no asesoramiento legal. Las traducciones de cortesía no sustituyen la versión italiana.",
      footer: "BikeCraft Studio · edición online · sin rastreadores, sin cookies de perfilado.",
      toDefine: "Por definir",
      yes: "Sí",
      no: "No",
      notApplicable: "No aplicable",
      completeTitle: "Información configurada",
      completeBody: "Los campos requeridos de responsable, alojamiento, versión y fechas están definidos. Se recomienda una revisión legal antes de publicar.",
      missingStatus: "Aprobación final de la política",
      missingControllerName: "Nombre del responsable",
      missingControllerAddress: "Dirección del responsable",
      missingControllerEmail: "Email o contacto de privacidad",
      missingHostingProvider: "Nombre del proveedor de alojamiento",
      missingHostingRole: "Rol del proveedor (responsable o encargado)",
      missingHostingLocation: "Ubicación o región del servidor",
      missingHostingLogs: "Presencia de registros de solicitudes",
      missingHostingLogFields: "Campos registrados",
      missingHostingRetention: "Duración de conservación de los registros",
      missingHostingPrivacy: "Política de privacidad del proveedor",
      missingHostingDpa: "Acuerdo de tratamiento de datos (DPA)",
      missingPolicyVersion: "Versión de la política",
      missingPolicyUpdated: "Fecha de actualización",
      missingPolicyEffective: "Fecha de entrada en vigor",
      configUnavailable: "Configuración de privacidad no disponible: la información sigue siendo provisional.",
      configMissing: "privacy-config.json no está o no se puede leer.",
      otherNone: "No se han detectado caché, Service Worker o IndexedDB.",
      otherCaches: "Cache Storage: {count}.",
      otherWorkers: "Service Worker: {count}.",
      otherIndexed: "IndexedDB: {count}.",
      otherCookies: "Cookies legibles por JavaScript: {count}.",
      otherCookieNone: "Ninguna cookie legible por JavaScript.",
      languageNote: "Esta información está disponible en italiano, inglés, francés, alemán, español y portugués.",
      missingCount: "{count} campos por definir.",
    },
    pt: {
      back: "Voltar ao Studio",
      kicker: "BikeCraft Studio · modo web estático",
      title: "Privacidade e dados locais",
      lede: "Esta cópia do BikeCraft Studio funciona inteiramente no navegador. Não há contas, analítica, cookies de perfilagem, fingerprinting ou geolocalização por IP.",
      draftTitle: "Informação provisória",
      draftBody: "Os dados do responsável pelo tratamento e do fornecedor de alojamento ainda não estão configurados. Esta página descreve o funcionamento técnico do BikeCraft online, mas não é uma política de privacidade completa.",
      missingIntro: "Campos a definir antes de considerar a informação completa:",
      summaryTitle: "Em resumo",
      summaryNoTracking: "Sem rastreadores, analítica, píxeis publicitários, perfilagem ou fingerprinting.",
      summaryNoCookies: "O BikeCraft online não define cookies; sem banner de consentimento porque não há rastreamento.",
      summaryLocal: "Projetos, medidas e preferências ficam no navegador ou nos ficheiros JSON que descarrega.",
      summaryNoUpload: "Sem envio de projetos ou medidas: os pedidos de rede são apenas GET de ficheiros estáticos.",
      summaryNoGeo: "Sem geolocalização e sem consulta geo-IP.",
      storageTitle: "Dados guardados no dispositivo",
      storageIntro: "Estas chaves são usadas pelo código do BikeCraft online. A tabela descreve finalidade, duração e como eliminar. Os nomes são técnicos; os valores não são mostrados aqui.",
      thKey: "Chave",
      thArea: "Área",
      thPurpose: "Finalidade",
      thDuration: "Duração",
      thRemove: "Como eliminar",
      areaLocal: "localStorage",
      areaSession: "sessionStorage",
      prefsPurpose: "Preferências da interface: idioma, vista inicial, grelha, papel, unidades, tipo de letra e DPI.",
      prefsDuration: "Até eliminação ou alteração das preferências.",
      libraryPurpose: "Peças e componentes guardados pelo utilizador na biblioteca local.",
      libraryDuration: "Até eliminação ou substituição da biblioteca.",
      columnsPurpose: "Colunas escolhidas para exportar a tabela de construção.",
      columnsDuration: "Até eliminação ou nova escolha das colunas.",
      visibilityPurpose: "Preferências de visibilidade das partes do desenho.",
      visibilityDuration: "Até eliminação ou reposição dos valores predefinidos.",
      archivePurpose: "Revisões de projetos arquivadas no BikeCraft online, incluindo o documento e os dados do ciclista guardados no projeto.",
      archiveDuration: "Até eliminação; máximo 24 revisões ou 4 MB.",
      palettesPurpose: "Posição e painéis abertos das paletas, apenas para manter o layout durante a sessão.",
      palettesDuration: "Até fechar o separador ou o navegador.",
      buildsPurpose: "Estado de antigas gerações 3D. O BikeCraft online não inclui a geração 3D e a chave não é usada.",
      buildsDuration: "Apenas se vier de uma versão anterior; o BikeCraft online não a escreve.",
      removePage: "A partir desta página ou dos dados do site no navegador.",
      removeSession: "Fechando o separador, a partir desta página ou dos dados do site.",
      removeUnused: "Pode ser eliminada a partir desta página; não é necessária.",
      removeKey: "Eliminar",
      actualTitle: "Detetado agora neste navegador",
      actualIntro: "São lidas apenas chaves com prefixo BikeCraft. São mostrados nomes e tamanhos, não conteúdos.",
      actualEmpty: "Nenhum dado BikeCraft detetado neste navegador.",
      actualSummary: "Chaves BikeCraft presentes: {count} · {bytes} bytes.",
      actualUnknown: "Não documentada",
      actualDocumented: "Documentada",
      actualArea: "Área",
      clearAll: "Eliminar todos os dados BikeCraft deste site",
      clearConfirm: "Eliminar {count} chaves BikeCraft deste navegador? Não pode ser anulado.",
      cleared: "{count} chaves eliminadas.",
      storageUnavailable: "O armazenamento do navegador não está acessível neste modo.",
      storageNoOther: "Não são usados cookies, IndexedDB, Cache Storage ou Service Worker. A verificação acima também lista eventuais caches ou Service Workers presentes nesta origem.",
      storageHttpCache: "A cache HTTP do navegador pode conservar ficheiros estáticos conforme as definições do navegador; não contém dados de projeto e não é gerida pela aplicação.",
      storageBrowser: "Para eliminar tudo, use também os controlos do navegador: Definições → Privacidade e segurança → Cookies e dados de sites. Remover os dados do site também elimina o arquivo e as preferências do Studio para esta origem.",
      projectTitle: "Projetos, medidas e ficheiros",
      projectBody1: "O documento do projeto, as cotas e as medidas do ciclista ficam na memória do separador. Não são enviados para um servidor: o BikeCraft online não tem API de gravação.",
      projectBody2: "Abrir e Guardar JSON leem e escrevem ficheiros no dispositivo. O arquivo de projetos usa localStorage e fica neste navegador. A cópia cifrada é criada localmente e o ficheiro descarregado fica sob o seu controlo.",
      projectBody3: "Se eliminar os dados do site, perde o arquivo local e as preferências não exportadas. Descarregue os JSON que quiser conservar.",
      requestsTitle: "Pedidos de rede e registos do alojamento",
      requestsLocalTitle: "Dados locais",
      requestsLocalBody: "Ficam no navegador: projeto, medidas, preferências, arquivo e histórico de sessão. Não aparecem nos registos do servidor.",
      requestsServerTitle: "Pedidos e registos do servidor",
      requestsServerBody: "Os únicos pedidos de rede são GET de ficheiros estáticos (HTML, JavaScript, CSS, JSON de configuração e WASM). Não há POST, envios ou chamadas API.",
      requestsIncludedServer: "O servidor estático incluído não registra os pedidos. Um alojamento externo pode registar IP, data e hora, URL, user-agent e código de resposta conforme a sua configuração.",
      requestsNoGeo: "O BikeCraft online não faz consultas geo-IP nem usa o IP para perfilagem. O alojamento pode ver o IP no pedido HTTP normal.",
      requestsThirdParty: "Esta página não carrega recursos de terceiros. Os links para as fontes só abrem ao clicar.",
      requestsSolidCraft: "O BikeCraft Online não contacta o SolidCraft. Na edição auto-hospedada, «Abrir no SolidCraft web» abre o site a seu pedido e permite-lhe escolher o ficheiro no seu computador.",
      controllerTitle: "Responsável pelo tratamento e contactos",
      controllerIntro: "O responsável é o sujeito que publica esta cópia. Os valores são lidos de privacy-config.json e não são inventados pelo BikeCraft online.",
      controllerName: "Responsável",
      controllerAddress: "Endereço",
      controllerEmail: "Email de privacidade",
      controllerPec: "Email certificado (PEC)",
      controllerContact: "Contacto de privacidade",
      hostingTitle: "Fornecedor de alojamento",
      hostingIntro: "O fornecedor que serve esta pasta estática pode tratar os registos de pedidos. Preencha privacy-config.json antes de publicar uma política completa.",
      hostingProvider: "Fornecedor",
      hostingRole: "Função",
      hostingLocation: "Localização ou região do servidor",
      hostingLogs: "Registos de pedidos",
      hostingLogFields: "Campos registados",
      hostingRetention: "Conservação dos registos",
      hostingPrivacy: "Política de privacidade do fornecedor",
      hostingDpa: "Acordo de tratamento de dados",
      rightsTitle: "Finalidade, consentimento e direitos",
      rightsBody: "O armazenamento local é usado para fornecer as funções pedidas (preferências, arquivo, biblioteca e layout de sessão) ou para conservar dados no dispositivo. Não é usado para analítica, perfilagem ou publicidade.",
      rightsNoBanner: "Como não há cookies de perfilagem, rastreadores ou outras ferramentas de rastreamento, este modo não mostra banner de consentimento. Esta página é a informação, também acessível pelo link fixo no Studio.",
      rightsFuture: "Qualquer introdução futura de analítica ou rastreamento não estaria coberta por este modo e exigiria avaliação e, se necessário, consentimento prévio.",
      rightsContact: "Para exercer os direitos dos artigos 15-22 do RGPD, use os contactos do responsável quando configurados. Também pode dirigir-se ao Garante italiano.",
      statusTitle: "Estado desta informação",
      statusDraft: "Estado: provisória. Responsável, alojamento ou versão não estão definidos.",
      statusIncomplete: "Configuração incompleta: a política continua provisória.",
      statusConfigured: "Os dados do responsável e do alojamento estão definidos. A política está configurada; recomenda-se revisão jurídica.",
      statusVersion: "Versão",
      statusUpdated: "Última atualização",
      statusEffective: "Data de entrada em vigor",
      statusNote: "Ter os campos preenchidos não substitui uma revisão jurídica. A política só está completa quando responsável, alojamento e datas estão definidos e a versão aprovada.",
      sourcesTitle: "Fontes",
      sourceFaq: "Autoridade italiana de proteção de dados — FAQ Cookies",
      sourceGuidelines: "Autoridade italiana de proteção de dados — Orientações sobre cookies e outros instrumentos de rastreamento (10 de junho de 2021)",
      sourcesNote: "Referências informativas, não aconselhamento jurídico. As traduções de cortesia não substituem a versão italiana.",
      footer: "BikeCraft Studio · edição online · sem rastreadores, sem cookies de perfilagem.",
      toDefine: "Por definir",
      yes: "Sim",
      no: "Não",
      notApplicable: "Não aplicável",
      completeTitle: "Informação configurada",
      completeBody: "Os campos exigidos de responsável, alojamento, versão e datas estão definidos. Recomenda-se revisão jurídica antes da publicação.",
      missingStatus: "Aprovação final da política",
      missingControllerName: "Nome do responsável",
      missingControllerAddress: "Endereço do responsável",
      missingControllerEmail: "Email ou contacto de privacidade",
      missingHostingProvider: "Nome do fornecedor de alojamento",
      missingHostingRole: "Função do fornecedor (responsável ou subcontratante)",
      missingHostingLocation: "Localização ou região do servidor",
      missingHostingLogs: "Presença de registos de pedidos",
      missingHostingLogFields: "Campos registados",
      missingHostingRetention: "Duração de conservação dos registos",
      missingHostingPrivacy: "Política de privacidade do fornecedor",
      missingHostingDpa: "Acordo de tratamento de dados (DPA)",
      missingPolicyVersion: "Versão da política",
      missingPolicyUpdated: "Data de atualização",
      missingPolicyEffective: "Data de entrada em vigor",
      configUnavailable: "Configuração de privacidade indisponível: a informação continua provisória.",
      configMissing: "privacy-config.json está ausente ou ilegível.",
      otherNone: "Nenhuma cache, Service Worker ou IndexedDB detetados.",
      otherCaches: "Cache Storage: {count}.",
      otherWorkers: "Service Worker: {count}.",
      otherIndexed: "IndexedDB: {count}.",
      otherCookies: "Cookies legíveis por JavaScript: {count}.",
      otherCookieNone: "Nenhum cookie legível por JavaScript.",
      languageNote: "Esta informação está disponível em italiano, inglês, francês, alemão, espanhol e português.",
      missingCount: "{count} campos a definir.",
    },
  };

  const t = (key, values = {}) => {
    const template = STRINGS[state.language]?.[key] ?? STRINGS.en[key] ?? key;
    return template.replace(/\{([a-zA-Z]+)\}/g, (_, name) => String(values[name] ?? ""));
  };

  const state = { language: "en", config: null, configError: null };

  function normalize(tag) {
    return String(tag || "").toLowerCase().split("-")[0];
  }

  function savedLanguage() {
    try {
      const raw = localStorage.getItem("bikecraft:preferences:v1");
      if (!raw) return null;
      const value = JSON.parse(raw);
      const language = normalize(value?.ui_language);
      return SUPPORTED.includes(language) ? language : null;
    } catch {
      return null;
    }
  }

  function browserLanguage() {
    const tags = Array.isArray(navigator.languages) && navigator.languages.length
      ? navigator.languages
      : [navigator.language];
    for (const tag of tags) {
      const language = normalize(tag);
      if (SUPPORTED.includes(language)) return language;
    }
    return null;
  }

  function resolveLanguage() {
    const requested = normalize(new URLSearchParams(location.search).get("lang"));
    if (SUPPORTED.includes(requested)) return { language: requested, fallback: false };
    const saved = savedLanguage();
    if (saved) return { language: saved, fallback: false };
    const browser = browserLanguage();
    if (browser) return { language: browser, fallback: false };
    return { language: "en", fallback: true };
  }

  function applyLanguage(language) {
    state.language = language;
    document.documentElement.lang = language === "pt" ? "pt-PT" : language;
    document.title = `${t("title")} · BikeCraft Studio`;
    for (const node of document.querySelectorAll("[data-i18n]")) {
      node.textContent = t(node.dataset.i18n);
    }
    for (const link of document.querySelectorAll("[data-lang-link]")) {
      link.setAttribute("aria-current", String(link.dataset.langLink === language));
    }
    const note = document.getElementById("language-note");
    if (note) {
      note.hidden = !state.fallback;
      if (state.fallback) note.textContent = t("languageNote");
    }
  }

  function formatBytes(bytes) {
    if (!Number.isFinite(bytes) || bytes < 0) return "0";
    if (bytes < 1024) return `${bytes}`;
    return `${(bytes / 1024).toFixed(1)} kB`;
  }

  function byteLength(value) {
    try {
      return new Blob([value]).size;
    } catch {
      try {
        return encodeURIComponent(value).replace(/%[0-9A-F]{2}/gi, "x").length;
      } catch {
        return 0;
      }
    }
  }

  function readEntries(area) {
    const store = area === "local" ? localStorage : sessionStorage;
    const entries = [];
    for (let index = 0; index < store.length; index += 1) {
      const key = store.key(index);
      if (!key || !/^bikecraft/i.test(key)) continue;
      const value = store.getItem(key);
      entries.push({ key, area, bytes: byteLength(value ?? "") });
    }
    return entries;
  }

  function allEntries() {
    try {
      return [...readEntries("local"), ...readEntries("session")].sort((left, right) => left.key.localeCompare(right.key));
    } catch {
      return null;
    }
  }

  function makeButton(label, key, area) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "clear-key";
    button.dataset.key = key;
    button.dataset.area = area;
    button.textContent = label;
    return button;
  }

  function refreshInventory() {
    const entries = allEntries();
    const list = document.getElementById("actual-list");
    const empty = document.getElementById("actual-empty");
    const summary = document.getElementById("actual-summary");
    const clearAll = document.getElementById("clear-all");
    if (!list || !empty || !summary || !clearAll) return;
    list.replaceChildren();
    if (entries === null) {
      empty.hidden = false;
      empty.textContent = t("storageUnavailable");
      summary.textContent = "";
      clearAll.hidden = true;
      return;
    }
    const totalBytes = entries.reduce((total, item) => total + item.bytes, 0);
    summary.textContent = t("actualSummary", { count: entries.length, bytes: totalBytes });
    empty.hidden = entries.length > 0;
    empty.textContent = t("actualEmpty");
    clearAll.hidden = entries.length === 0;
    for (const item of entries) {
      const row = document.createElement("li");
      const key = document.createElement("code");
      key.textContent = item.key;
      const area = document.createElement("span");
      area.textContent = item.area === "local" ? t("areaLocal") : t("areaSession");
      const size = document.createElement("span");
      size.textContent = `${formatBytes(item.bytes)} (${item.bytes} B)`;
      const badge = document.createElement("span");
      badge.className = KNOWN.has(item.key) ? "muted" : "unknown";
      badge.textContent = KNOWN.has(item.key) ? t("actualDocumented") : t("actualUnknown");
      row.append(key, area, size, badge, makeButton(t("removeKey"), item.key, item.area));
      list.append(row);
    }
    for (const button of document.querySelectorAll("table .clear-key")) {
      const present = entries.some((item) => item.key === button.dataset.key && item.area === button.dataset.area);
      button.hidden = !present;
    }
  }

  async function refreshOtherStorage() {
    const list = document.getElementById("other-storage");
    if (!list) return;
    list.replaceChildren();
    const add = (text) => {
      const item = document.createElement("li");
      item.textContent = text;
      list.append(item);
    };
    let found = false;
    try {
      if ("caches" in window) {
        const keys = await caches.keys();
        if (keys.length) {
          found = true;
          add(t("otherCaches", { count: keys.length }));
        }
      }
    } catch {
      // The API can be unavailable in private modes.
    }
    try {
      if ("serviceWorker" in navigator) {
        const registrations = await navigator.serviceWorker.getRegistrations();
        if (registrations.length) {
          found = true;
          add(t("otherWorkers", { count: registrations.length }));
        }
      }
    } catch {
      // Same as above.
    }
    try {
      if ("indexedDB" in window && typeof indexedDB.databases === "function") {
        const databases = await indexedDB.databases();
        if (databases.length) {
          found = true;
          add(t("otherIndexed", { count: databases.length }));
        }
      }
    } catch {
      // Same as above.
    }
    const cookies = document.cookie ? document.cookie.split(";").filter((item) => item.trim()).length : 0;
    add(cookies ? t("otherCookies", { count: cookies }) : t("otherCookieNone"));
    if (!found) add(t("otherNone"));
  }

  function hasValue(value) {
    return value !== null && value !== undefined && (typeof value !== "string" || value.trim() !== "");
  }

  function get(path) {
    return path.split(".").reduce((value, key) => (value && typeof value === "object" ? value[key] : undefined), state.config);
  }

  function setConfigValues() {
    for (const node of document.querySelectorAll("[data-config]")) {
      const path = node.dataset.config;
      if (["hosting.logs_fields", "hosting.logs_retention"].includes(path) && get("hosting.logs_enabled") === false) {
        node.textContent = t("notApplicable");
        node.removeAttribute("href");
        continue;
      }
      let value = get(path);
      if (path === "hosting.logs_enabled" || path === "hosting.dpa") {
        if (value === true) value = t("yes");
        else if (value === false) value = t("no");
        else value = null;
      }
      if (!hasValue(value)) {
        value = t("toDefine");
        node.removeAttribute("href");
      } else if (node.tagName === "A") {
        const text = String(value);
        if (/^[^@\s]+@[^@\s]+$/.test(text)) node.href = `mailto:${text}`;
        else if (/^https?:\/\//i.test(text)) node.href = text;
        else node.removeAttribute("href");
      }
      node.textContent = String(value);
    }
    const version = get("policy.version");
    const updated = get("policy.updated_at");
    const effective = get("policy.effective_at");
    const versionNode = document.getElementById("policy-version");
    const updatedNode = document.getElementById("policy-updated");
    const effectiveNode = document.getElementById("policy-effective");
    if (versionNode) versionNode.textContent = hasValue(version) ? String(version) : t("toDefine");
    if (updatedNode) updatedNode.textContent = hasValue(updated) ? String(updated) : t("toDefine");
    if (effectiveNode) effectiveNode.textContent = hasValue(effective) ? String(effective) : t("toDefine");
  }

  function requiredFields() {
    const fields = [
      ["controller.name", "missingControllerName"],
      ["controller.address", "missingControllerAddress"],
      ["controller.email", "missingControllerEmail"],
      ["hosting.provider", "missingHostingProvider"],
      ["hosting.role", "missingHostingRole"],
      ["hosting.server_location", "missingHostingLocation"],
      ["hosting.logs_enabled", "missingHostingLogs"],
      ["hosting.privacy_url", "missingHostingPrivacy"],
      ["hosting.dpa", "missingHostingDpa"],
      ["policy.version", "missingPolicyVersion"],
      ["policy.updated_at", "missingPolicyUpdated"],
      ["policy.effective_at", "missingPolicyEffective"],
    ];
    if (get("hosting.logs_enabled") === true) {
      fields.push(["hosting.logs_fields", "missingHostingLogFields"], ["hosting.logs_retention", "missingHostingRetention"]);
    }
    return fields.filter(([path]) => {
      const value = get(path);
      if (path === "hosting.logs_enabled" || path === "hosting.dpa") return typeof value !== "boolean";
      return !hasValue(value);
    });
  }

  function evaluateCompleteness() {
    const status = get("policy.status");
    const missing = [];
    if (status !== "final") missing.push("missingStatus");
    for (const [, label] of requiredFields()) missing.push(label);
    const complete = status === "final" && missing.length === 0;
    const notice = document.getElementById("policy-state");
    const title = notice?.querySelector("strong");
    const body = notice?.querySelector("p[data-i18n]");
    const missingList = document.getElementById("missing-fields");
    const missingIntro = document.getElementById("missing-intro");
    const statusLine = document.getElementById("status-line");
    if (notice) {
      notice.classList.toggle("notice-complete", complete);
      notice.classList.toggle("notice-draft", !complete);
    }
    if (title) title.textContent = t(complete ? "completeTitle" : "draftTitle");
    if (body) body.textContent = t(complete ? "completeBody" : (state.configError ? "configUnavailable" : "draftBody"));
    if (missingList) {
      missingList.replaceChildren();
      for (const label of missing) {
        const item = document.createElement("li");
        item.textContent = t(label);
        missingList.append(item);
      }
    }
    if (missingIntro) {
      missingIntro.hidden = complete || missing.length === 0;
      missingIntro.textContent = `${t("missingIntro")} ${t("missingCount", { count: missing.length })}`;
    }
    if (statusLine) statusLine.textContent = t(complete ? "statusConfigured" : (state.configError ? "configUnavailable" : "statusIncomplete"));
    if (!complete && status !== "final" && !state.configError) {
      // Keep the short draft sentence when the only missing item is final approval.
      if (statusLine) statusLine.textContent = t("statusDraft");
    }
  }

  async function loadConfig() {
    try {
      const response = await fetch(CONFIG_PATH, { cache: "no-store" });
      if (!response.ok) throw new Error("config");
      const data = await response.json();
      if (!data || data.format !== "bikecraft-privacy-config-v1") throw new Error("format");
      state.config = data;
      state.configError = null;
    } catch {
      state.config = null;
      state.configError = "config";
    }
    setConfigValues();
    evaluateCompleteness();
  }

  function clearKeys(keys) {
    let removed = 0;
    for (const { key, area } of keys) {
      try {
        const store = area === "local" ? localStorage : sessionStorage;
        if (store.getItem(key) !== null) {
          store.removeItem(key);
          removed += 1;
        }
      } catch {
        // Continue with the other keys.
      }
    }
    refreshInventory();
    refreshOtherStorage();
    const status = document.getElementById("storage-status");
    if (status) status.textContent = t("cleared", { count: removed });
  }

  function bindActions() {
    document.addEventListener("click", (event) => {
      const clearAll = event.target.closest("#clear-all");
      if (clearAll) {
        const entries = allEntries() || [];
        if (!entries.length) return;
        if (window.confirm(t("clearConfirm", { count: entries.length }))) clearKeys(entries);
        return;
      }
      const button = event.target.closest(".clear-key");
      if (!button) return;
      const key = button.dataset.key;
      const area = button.dataset.area;
      if (!key || !area) return;
      if (window.confirm(t("clearConfirm", { count: 1 }))) clearKeys([{ key, area }]);
    });
  }

  async function start() {
    const resolved = resolveLanguage();
    applyLanguage(resolved.language);
    bindActions();
    refreshInventory();
    refreshOtherStorage();
    await loadConfig();
    applyLanguage(state.language);
    setConfigValues();
    evaluateCompleteness();
  }

  start();
})();
