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
  // What the app writes today, then what earlier versions left behind.
  const KNOWN_LOCAL = [
    "bikecraft-settings",
    "bikecraft.recent-projects.v1",
    "bikecraft-static-demo-archive-v1",
    "bikecraft:component-library:v1",
    "bikecraft:parts:v1",
    "bikecraft.stock.v1",
    "bikecraft:photo-calibrations:v1",
    "bikecraft:preferences:v1",
    "bikecraft.construction.columns.v1",
    "bikecraft:visibility-defaults:v1",
    "bikecraft:studio-recovery:v1",
    "bikecraft:studio-builds:v1",
    "bikecraft.paletteLayout",
  ];
  const KNOWN_SESSION = ["bikecraft.palettes", "bikecraft:studio-recovery-reload:v1"];
  const KNOWN = new Set([...KNOWN_LOCAL, ...KNOWN_SESSION]);

  const STRINGS = {
    it: {
      back: "Torna a Studio",
      sourceCode: "Codice sorgente su GitHub",
      kicker: "BikeCraft Studio Online",
      title: "Privacy e dati locali",
      lede: "BikeCraft Studio Online funziona interamente nel browser. Non ci sono account, analytics, cookie di profilazione, fingerprinting o geolocalizzazione IP.",
      draftTitle: "Informativa provvisoria",
      draftBody: "Il titolare sta completando questa informativa. I dati disponibili compaiono nelle sezioni seguenti.",
      missingIntro: "Campi da definire prima di considerare completa l'informativa:",
      summaryTitle: "In breve",
      summaryNoTracking: "Nessun tracker, analytics, pixel pubblicitario, profilazione o fingerprinting.",
      summaryNoCookies: "Nessun cookie impostato da BikeCraft online; nessun banner di consenso perché non c'è tracciamento.",
      summaryLocal: "I progetti e il profilo del ciclista restano nel tuo browser. Se esporti una copia, il file viene salvato sul tuo dispositivo.",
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
      settingsPurpose: "Impostazioni dell'app: lingua, tema, colore, unità, scala, disposizione dei pannelli, viste attive e quote nascoste.",
      settingsDuration: "Fino a cancellazione o modifica delle impostazioni.",
      recentPurpose: "Progetti recenti: copie complete di al massimo 8 progetti salvati o aperti, comprese le misure del ciclista, per riaprirli da Inizio.",
      recentDuration: "Fino a quando progetti più nuovi le sostituiscono o svuoti l'elenco dei recenti nelle Impostazioni.",
      libraryPurpose: "Parti e componenti salvati dall'utente nella libreria locale.",
      libraryDuration: "Fino a cancellazione o sostituzione della libreria.",
      partsPurpose: "Le mie parti: tubi e forcelle misurati o copiati dall'utente, con fonti, bozze e note private.",
      partsDuration: "Fino a eliminazione delle parti, importazione che le sostituisce o cancellazione dei dati del sito.",
      stockPurpose: "Magazzino di officina: i tubi che indichi come disponibili, con quantità e lunghezze.",
      stockDuration: "Fino a eliminazione delle righe o cancellazione dei dati del sito.",
      calibrationPurpose: "Calibrazioni foto salvate con un nome: impronta dell'immagine, dimensioni in pixel, due punti di riferimento e opacità. L'immagine non viene conservata.",
      calibrationDuration: "Fino a eliminazione della calibrazione o cancellazione dei dati del sito.",
      archivePurpose: "Revisioni dei progetti archiviate in BikeCraft online, incluso il documento e i dati del ciclista salvati nel progetto.",
      archiveDuration: "Fino a cancellazione; massimo 24 revisioni o 4 MB.",
      retiredDuration: "Scritta da una versione precedente; BikeCraft online non la scrive più. Resta finché non la elimini.",
      retiredSessionDuration: "Scritta da una versione precedente; BikeCraft online non la scrive più. Resta fino alla chiusura della scheda o finché non la elimini.",
      prefsPurpose: "Versione precedente: preferenze dell'interfaccia (lingua, vista iniziale, griglia, carta, unità, font e DPI).",
      columnsPurpose: "Versione precedente: colonne scelte per la tabella di costruzione.",
      visibilityPurpose: "Versione precedente: visibilità delle parti del disegno.",
      recoveryPurpose: "Versione precedente: copia di sicurezza del progetto, comprese le misure del ciclista presenti nel documento.",
      recoveryReloadPurpose: "Versione precedente: indicatore per riaprire la copia di sicurezza. Non contiene il progetto.",
      paletteLayoutPurpose: "Versione precedente: posizioni e dimensioni delle schede.",
      palettesPurpose: "Versione precedente: schede aperte e loro ordine.",
      buildsPurpose: "Versione precedente: stato di vecchie generazioni 3D.",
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
      projectBody1: "Il documento del progetto, le quote e le misure del ciclista restano nel browser. Non vengono inviati a un server: BikeCraft online non ha un'API di salvataggio.",
      projectBody2: "Apri e Salva JSON leggono e scrivono file sul tuo dispositivo. L'archivio progetti usa localStorage e resta su questo browser. La copia cifrata viene creata localmente e il file scaricato resta sotto il tuo controllo.",
      projectBody3: "Se elimini i dati del sito, perdi l'archivio locale e le preferenze non esportate. Scarica i JSON che vuoi conservare.",
      requestsTitle: "Richieste di rete e log dell'hosting",
      requestsLocalTitle: "Dati locali",
      requestsLocalBody: "Restano nel browser: progetto, misure, preferenze, archivio e cronologia della sessione. Non compaiono nei log del server.",
      requestsServerTitle: "Richieste e log del server",
      requestsServerBody: "Le uniche richieste di rete sono GET di file statici (HTML, JavaScript, CSS, JSON di configurazione e WASM). Non ci sono POST, upload o chiamate API.",
      requestsIncludedServer: "BikeCraft online è servito come file statici da Cloudflare, che riceve ogni richiesta (indirizzo IP, data e ora, URL, user-agent e codice di risposta). I log conservati per il titolare sono indicati in Fornitore di hosting.",
      requestsNoGeo: "Il fornitore di hosting tratta il tuo indirizzo IP per rispondere alle richieste dei file del sito. BikeCraft online non usa l’IP per geolocalizzarti o creare un profilo.",
      requestsThirdParty: "Questa pagina non carica risorse da terze parti. I link alle fonti si aprono solo se li clicchi.",
      controllerTitle: "Titolare del trattamento e contatti",
      controllerIntro: "Il titolare è il soggetto che pubblica questa copia.",
      controllerConfigNote: "I valori sono letti da privacy-config.json e non vengono inventati da BikeCraft online.",
      controllerName: "Titolare",
      controllerAddress: "Indirizzo",
      controllerEmail: "Email privacy",
      controllerPec: "PEC",
      controllerContact: "Contatto privacy",
      hostingTitle: "Fornitore di hosting",
      hostingIntro: "I dati qui sotto descrivono chi serve i file del sito e se il titolare riceve log delle richieste.",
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
      rightsContact: "Per esercitare i diritti previsti dagli articoli 15-22 del GDPR, usa i contatti del titolare. Puoi anche rivolgerti al Garante per la protezione dei dati personali.",
      statusTitle: "Stato di questa informativa",
      statusDraft: "Stato: provvisoria. Titolare, hosting o versione non sono definiti.",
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
      completeTitle: "Informativa definitiva",
      missingStatus: "Approvazione finale della policy",
      missingControllerName: "Nome del titolare",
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
      sourceCode: "Source code on GitHub",
      kicker: "BikeCraft Studio Online",
      title: "Privacy and local data",
      lede: "BikeCraft Studio Online runs entirely in your browser. There are no accounts, analytics, profiling cookies, fingerprinting or IP geolocation.",
      draftTitle: "Provisional notice",
      draftBody: "The controller is completing this notice. The sections below show the available details.",
      missingIntro: "Fields to define before the notice can be considered complete:",
      summaryTitle: "At a glance",
      summaryNoTracking: "No trackers, analytics, advertising pixels, profiling or fingerprinting.",
      summaryNoCookies: "No cookies are set by BikeCraft online; no consent banner because there is no tracking.",
      summaryLocal: "Your projects and rider profile stay in your browser. If you export a copy, the file is saved on your device.",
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
      settingsPurpose: "App settings: language, theme, accent colour, units, scale, panel layout, view switches and hidden readings.",
      settingsDuration: "Until deleted or the settings are changed.",
      recentPurpose: "Recent projects: complete copies of up to 8 saved or opened projects, including rider measurements, so they can be reopened from Start.",
      recentDuration: "Until newer projects replace them or you clear the recent list in Settings.",
      libraryPurpose: "Parts and components saved by the user in the local library.",
      libraryDuration: "Until deleted or the library is replaced.",
      partsPurpose: "My parts: tubes and forks the user measured or copied, with sources, drafts and private notes.",
      partsDuration: "Until the parts are deleted, replaced by an import, or the site data is cleared.",
      stockPurpose: "Workshop stock: the tubes you list as available, with quantities and lengths.",
      stockDuration: "Until the rows are deleted or the site data is cleared.",
      calibrationPurpose: "Named photo calibrations: a fingerprint of the picture, its size in pixels, two reference points and the opacity. The picture itself is not stored.",
      calibrationDuration: "Until the calibration is deleted or the site data is cleared.",
      archivePurpose: "Project revisions archived in BikeCraft online, including the document and rider data saved in the project.",
      archiveDuration: "Until deleted; maximum 24 revisions or 4 MB.",
      retiredDuration: "Written by an earlier version; BikeCraft online no longer writes it. It stays until you delete it.",
      retiredSessionDuration: "Written by an earlier version; BikeCraft online no longer writes it. It stays until you close the tab or delete it.",
      prefsPurpose: "Earlier version: interface preferences (language, starting view, grid, paper, units, font and DPI).",
      columnsPurpose: "Earlier version: columns selected for the construction table.",
      visibilityPurpose: "Earlier version: visibility of drawing parts.",
      recoveryPurpose: "Earlier version: safety copy of the project, including any rider measurements in the document.",
      recoveryReloadPurpose: "Earlier version: a flag to reopen the safety copy. It contains no project data.",
      paletteLayoutPurpose: "Earlier version: positions and sizes of the panels.",
      palettesPurpose: "Earlier version: open panels and their order.",
      buildsPurpose: "Earlier version: state of old 3D builds.",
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
      projectBody1: "The project document, dimensions and rider measurements stay in the browser. They are not sent to a server: BikeCraft online has no saving API.",
      projectBody2: "Open and Save JSON read and write files on your device. The project archive uses localStorage and stays in this browser. The encrypted copy is created locally and the downloaded file remains under your control.",
      projectBody3: "If you delete site data, you lose the local archive and preferences that were not exported. Download the JSON files you want to keep.",
      requestsTitle: "Network requests and hosting logs",
      requestsLocalTitle: "Local data",
      requestsLocalBody: "Stays in the browser: project, measurements, preferences, archive and session history. It does not appear in server logs.",
      requestsServerTitle: "Server requests and logs",
      requestsServerBody: "The only network requests are GETs for static files (HTML, JavaScript, CSS, configuration JSON and WASM). There are no POSTs, uploads or API calls.",
      requestsIncludedServer: "BikeCraft online is served as static files by Cloudflare, which receives each request (IP address, date and time, URL, user agent and response code). The logs kept for the controller are stated under Hosting provider.",
      requestsNoGeo: "The hosting provider processes your IP address to serve the files your browser requests. BikeCraft online does not use your IP address for geolocation or profiling.",
      requestsThirdParty: "This page loads no third-party resources. Source links open only when you click them.",
      controllerTitle: "Data controller and contacts",
      controllerIntro: "The controller is the subject publishing this copy.",
      controllerConfigNote: "Values are read from privacy-config.json and are not invented by BikeCraft online.",
      controllerName: "Controller",
      controllerAddress: "Address",
      controllerEmail: "Privacy email",
      controllerPec: "Certified email (PEC)",
      controllerContact: "Privacy contact",
      hostingTitle: "Hosting provider",
      hostingIntro: "The details below identify who serves the site files and whether the controller receives request logs.",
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
      rightsContact: "To exercise the rights under Articles 15-22 GDPR, use the controller's contacts. You may also contact the Italian data protection authority (Garante).",
      statusTitle: "Status of this notice",
      statusDraft: "Status: provisional. Controller, hosting or version are not defined.",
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
      completeTitle: "Final privacy notice",
      missingStatus: "Final approval of the policy",
      missingControllerName: "Controller name",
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
      sourceCode: "Code source sur GitHub",
      kicker: "BikeCraft Studio Online",
      title: "Confidentialité et données locales",
      lede: "BikeCraft Studio Online fonctionne entièrement dans le navigateur. Pas de comptes, d'analytics, de cookies de profilage, d'empreinte numérique ni de géolocalisation IP.",
      draftTitle: "Information provisoire",
      draftBody: "Le responsable du traitement prépare cette notice. Les informations disponibles figurent ci-dessous.",
      missingIntro: "Champs à définir avant de considérer l'information comme complète :",
      summaryTitle: "En bref",
      summaryNoTracking: "Aucun traceur, analytics, pixel publicitaire, profilage ou empreinte numérique.",
      summaryNoCookies: "Aucun cookie posé par BikeCraft online ; aucune bannière de consentement car il n'y a pas de traçage.",
      summaryLocal: "Vos projets et votre profil cycliste restent dans votre navigateur. Si vous exportez une copie, le fichier est enregistré sur votre appareil.",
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
      settingsPurpose: "Réglages de l'application : langue, thème, couleur, unités, échelle, disposition des panneaux, options d'affichage et cotes masquées.",
      settingsDuration: "Jusqu'à suppression ou modification des réglages.",
      recentPurpose: "Projets récents : copies complètes d'au plus 8 projets enregistrés ou ouverts, avec les mesures du cycliste, pour les rouvrir depuis l'accueil.",
      recentDuration: "Jusqu'à leur remplacement par des projets plus récents ou l'effacement de la liste dans les réglages.",
      libraryPurpose: "Pièces et composants enregistrés par l'utilisateur dans la bibliothèque locale.",
      libraryDuration: "Jusqu'à suppression ou remplacement de la bibliothèque.",
      partsPurpose: "Mes pièces : tubes et fourches mesurés ou copiés par l'utilisateur, avec sources, brouillons et notes privées.",
      partsDuration: "Jusqu'à la suppression des pièces, leur remplacement par une importation ou l'effacement des données du site.",
      stockPurpose: "Stock de l'atelier : les tubes que vous indiquez comme disponibles, avec quantités et longueurs.",
      stockDuration: "Jusqu'à la suppression des lignes ou l'effacement des données du site.",
      calibrationPurpose: "Calibrations photo nommées : empreinte de l'image, taille en pixels, deux points de repère et opacité. L'image n'est pas conservée.",
      calibrationDuration: "Jusqu'à la suppression de la calibration ou l'effacement des données du site.",
      archivePurpose: "Révisions de projets archivées dans BikeCraft online, y compris le document et les données du cycliste enregistrées dans le projet.",
      archiveDuration: "Jusqu'à suppression ; maximum 24 révisions ou 4 Mo.",
      retiredDuration: "Écrite par une version précédente ; BikeCraft online ne l'écrit plus. Elle reste jusqu'à ce que vous la supprimiez.",
      retiredSessionDuration: "Écrite par une version précédente ; BikeCraft online ne l'écrit plus. Elle reste jusqu'à la fermeture de l'onglet ou jusqu'à ce que vous la supprimiez.",
      prefsPurpose: "Version précédente : préférences de l'interface (langue, vue initiale, grille, papier, unités, police et DPI).",
      columnsPurpose: "Version précédente : colonnes choisies pour le tableau de construction.",
      visibilityPurpose: "Version précédente : visibilité des parties du dessin.",
      recoveryPurpose: "Version précédente : copie de sécurité du projet, avec les mesures du cycliste présentes dans le document.",
      recoveryReloadPurpose: "Version précédente : indicateur pour rouvrir la copie de sécurité. Il ne contient aucune donnée du projet.",
      paletteLayoutPurpose: "Version précédente : positions et tailles des panneaux.",
      palettesPurpose: "Version précédente : panneaux ouverts et leur ordre.",
      buildsPurpose: "Version précédente : état d'anciennes générations 3D.",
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
      projectBody1: "Le document du projet, les cotes et les mesures du cycliste restent dans le navigateur. Ils ne sont pas envoyés à un serveur : BikeCraft online n'a pas d'API d'enregistrement.",
      projectBody2: "Ouvrir et Enregistrer JSON lisent et écrivent des fichiers sur votre appareil. L'archive utilise localStorage et reste dans ce navigateur. La copie chiffrée est créée localement et le fichier téléchargé reste sous votre contrôle.",
      projectBody3: "Si vous supprimez les données du site, vous perdez l'archive locale et les préférences non exportées. Téléchargez les JSON à conserver.",
      requestsTitle: "Requêtes réseau et journaux de l'hébergeur",
      requestsLocalTitle: "Données locales",
      requestsLocalBody: "Restent dans le navigateur : projet, mesures, préférences, archive et historique de session. Elles n'apparaissent pas dans les journaux du serveur.",
      requestsServerTitle: "Requêtes et journaux du serveur",
      requestsServerBody: "Les seules requêtes réseau sont des GET de fichiers statiques (HTML, JavaScript, CSS, JSON de configuration et WASM). Aucun POST, envoi ou appel API.",
      requestsIncludedServer: "BikeCraft online est servi sous forme de fichiers statiques par Cloudflare, qui reçoit chaque requête (adresse IP, date et heure, URL, agent utilisateur et code de réponse). Les journaux conservés pour le responsable sont indiqués sous Hébergeur.",
      requestsNoGeo: "L’hébergeur traite votre adresse IP pour servir les fichiers demandés par votre navigateur. BikeCraft en ligne ne l’utilise ni pour vous géolocaliser ni pour établir un profil.",
      requestsThirdParty: "Cette page ne charge aucune ressource tierce. Les liens vers les sources ne s'ouvrent qu'au clic.",
      controllerTitle: "Responsable du traitement et contacts",
      controllerIntro: "Le responsable est le sujet qui publie cette copie.",
      controllerConfigNote: "Les valeurs sont lues dans privacy-config.json et ne sont pas inventées par BikeCraft online.",
      controllerName: "Responsable",
      controllerAddress: "Adresse",
      controllerEmail: "E-mail confidentialité",
      controllerPec: "E-mail certifiée (PEC)",
      controllerContact: "Contact confidentialité",
      hostingTitle: "Hébergeur",
      hostingIntro: "Les informations ci-dessous indiquent qui sert les fichiers du site et si le responsable du traitement reçoit des journaux de requêtes.",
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
      rightsContact: "Pour exercer les droits prévus aux articles 15-22 du RGPD, utilisez les contacts du responsable. Vous pouvez aussi saisir le Garante italien.",
      statusTitle: "État de cette information",
      statusDraft: "État : provisoire. Responsable, hébergeur ou version ne sont pas définis.",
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
      completeTitle: "Notice de confidentialité définitive",
      missingStatus: "Approbation finale de la politique",
      missingControllerName: "Nom du responsable",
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
      sourceCode: "Quellcode auf GitHub",
      kicker: "BikeCraft Studio Online",
      title: "Datenschutz und lokale Daten",
      lede: "BikeCraft Studio Online läuft vollständig im Browser. Es gibt keine Konten, Analytics, Profiling-Cookies, Fingerprinting oder IP-Geolokalisierung.",
      draftTitle: "Vorläufige Information",
      draftBody: "Der Verantwortliche erstellt diese Datenschutzerklärung. Die folgenden Abschnitte enthalten die verfügbaren Angaben.",
      missingIntro: "Felder, die vor einer vollständigen Information definiert werden müssen:",
      summaryTitle: "Auf einen Blick",
      summaryNoTracking: "Keine Tracker, Analytics, Werbepixel, Profilbildung oder Fingerprinting.",
      summaryNoCookies: "BikeCraft online setzt keine Cookies; kein Consent-Banner, weil kein Tracking erfolgt.",
      summaryLocal: "Ihre Projekte und Ihr Fahrerprofil bleiben in Ihrem Browser. Wenn Sie eine Kopie exportieren, wird die Datei auf Ihrem Gerät gespeichert.",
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
      settingsPurpose: "App-Einstellungen: Sprache, Design, Akzentfarbe, Einheiten, Skalierung, Panel-Anordnung, Ansichtsschalter und ausgeblendete Maße.",
      settingsDuration: "Bis zur Löschung oder Änderung der Einstellungen.",
      recentPurpose: "Zuletzt verwendete Projekte: vollständige Kopien von höchstens 8 gespeicherten oder geöffneten Projekten, mit den Fahrerdaten, zum erneuten Öffnen von der Startseite.",
      recentDuration: "Bis neuere Projekte sie ersetzen oder Sie die Liste in den Einstellungen leeren.",
      libraryPurpose: "Vom Nutzer in der lokalen Bibliothek gespeicherte Teile und Komponenten.",
      libraryDuration: "Bis zur Löschung oder zum Ersetzen der Bibliothek.",
      partsPurpose: "Meine Teile: vom Nutzer gemessene oder kopierte Rohre und Gabeln, mit Quellen, Entwürfen und privaten Notizen.",
      partsDuration: "Bis die Teile gelöscht, durch einen Import ersetzt oder die Websitedaten gelöscht werden.",
      stockPurpose: "Werkstattbestand: die Rohre, die Sie als verfügbar eintragen, mit Mengen und Längen.",
      stockDuration: "Bis die Zeilen oder die Websitedaten gelöscht werden.",
      calibrationPurpose: "Benannte Foto-Kalibrierungen: Fingerabdruck des Bildes, Größe in Pixeln, zwei Referenzpunkte und Deckkraft. Das Bild selbst wird nicht gespeichert.",
      calibrationDuration: "Bis die Kalibrierung oder die Websitedaten gelöscht werden.",
      archivePurpose: "In BikeCraft online archivierte Projektstände, einschließlich Dokument und im Projekt gespeicherter Fahrerdaten.",
      archiveDuration: "Bis zur Löschung; maximal 24 Stände oder 4 MB.",
      retiredDuration: "Von einer früheren Version geschrieben; BikeCraft online schreibt ihn nicht mehr. Er bleibt, bis Sie ihn löschen.",
      retiredSessionDuration: "Von einer früheren Version geschrieben; BikeCraft online schreibt ihn nicht mehr. Er bleibt, bis Sie den Tab schließen oder ihn löschen.",
      prefsPurpose: "Frühere Version: Oberflächeneinstellungen (Sprache, Startansicht, Raster, Papier, Einheiten, Schrift und DPI).",
      columnsPurpose: "Frühere Version: ausgewählte Spalten der Konstruktionstabelle.",
      visibilityPurpose: "Frühere Version: Sichtbarkeit von Zeichnungsteilen.",
      recoveryPurpose: "Frühere Version: Sicherungskopie des Projekts, mit den im Dokument gespeicherten Fahrerdaten.",
      recoveryReloadPurpose: "Frühere Version: Kennzeichen zum Öffnen der Sicherungskopie. Es enthält keine Projektdaten.",
      paletteLayoutPurpose: "Frühere Version: Positionen und Größen der Panels.",
      palettesPurpose: "Frühere Version: geöffnete Panels und ihre Reihenfolge.",
      buildsPurpose: "Frühere Version: Status alter 3D-Generierungen.",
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
      projectBody1: "Das Projektdokument, die Maße und die Fahrerdaten bleiben im Browser. Sie werden nicht an einen Server gesendet: BikeCraft online hat keine Speicher-API.",
      projectBody2: "JSON öffnen und speichern liest und schreibt Dateien auf dem Gerät. Das Projektarchiv verwendet localStorage und bleibt in diesem Browser. Die verschlüsselte Kopie wird lokal erstellt und die heruntergeladene Datei bleibt unter Ihrer Kontrolle.",
      projectBody3: "Beim Löschen der Websitedaten gehen lokales Archiv und nicht exportierte Einstellungen verloren. Laden Sie die JSON-Dateien herunter, die Sie behalten möchten.",
      requestsTitle: "Netzwerkanfragen und Hosting-Logs",
      requestsLocalTitle: "Lokale Daten",
      requestsLocalBody: "Bleiben im Browser: Projekt, Maße, Einstellungen, Archiv und Sitzungsverlauf. Sie erscheinen nicht in den Server-Logs.",
      requestsServerTitle: "Serveranfragen und Logs",
      requestsServerBody: "Die einzigen Netzwerkanfragen sind GETs für statische Dateien (HTML, JavaScript, CSS, Konfigurations-JSON und WASM). Es gibt keine POSTs, Uploads oder API-Aufrufe.",
      requestsIncludedServer: "BikeCraft online wird als statische Dateien von Cloudflare ausgeliefert; Cloudflare erhält jede Anfrage (IP-Adresse, Datum und Uhrzeit, URL, User-Agent und Antwortcode). Die für den Verantwortlichen gespeicherten Protokolle stehen unter Hosting-Anbieter.",
      requestsNoGeo: "Der Hosting-Anbieter verarbeitet Ihre IP-Adresse, um die angeforderten Dateien auszuliefern. BikeCraft Online verwendet die IP-Adresse weder zur Standortbestimmung noch zur Profilbildung.",
      requestsThirdParty: "Diese Seite lädt keine Ressourcen Dritter. Quellenlinks öffnen sich nur beim Anklicken.",
      controllerTitle: "Verantwortlicher und Kontakte",
      controllerIntro: "Verantwortlicher ist die Person oder Stelle, die diese Kopie veröffentlicht.",
      controllerConfigNote: "Die Werte werden aus privacy-config.json gelesen und nicht von BikeCraft online erfunden.",
      controllerName: "Verantwortlicher",
      controllerAddress: "Anschrift",
      controllerEmail: "Datenschutz-E-Mail",
      controllerPec: "Zertifizierte E-Mail (PEC)",
      controllerContact: "Datenschutzkontakt",
      hostingTitle: "Hosting-Anbieter",
      hostingIntro: "Hier erfahren Sie, wer die Dateien der Website ausliefert und ob der Verantwortliche Anfrageprotokolle erhält.",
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
      rightsContact: "Zur Ausübung der Rechte nach Artikel 15-22 DSGVO nutzen Sie die Kontakte des Verantwortlichen. Sie können sich auch an den italienischen Garante wenden.",
      statusTitle: "Status dieser Information",
      statusDraft: "Status: vorläufig. Verantwortlicher, Hosting oder Version sind nicht definiert.",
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
      completeTitle: "Endgültige Datenschutzerklärung",
      missingStatus: "Abschließende Freigabe der Erklärung",
      missingControllerName: "Name des Verantwortlichen",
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
      sourceCode: "Código fuente en GitHub",
      kicker: "BikeCraft Studio Online",
      title: "Privacidad y datos locales",
      lede: "BikeCraft Studio Online funciona enteramente en el navegador. No hay cuentas, analítica, cookies de perfilado, fingerprinting ni geolocalización por IP.",
      draftTitle: "Información provisional",
      draftBody: "El responsable del tratamiento está completando este aviso. Los apartados siguientes muestran los datos disponibles.",
      missingIntro: "Campos que deben definirse antes de considerar completa la información:",
      summaryTitle: "En resumen",
      summaryNoTracking: "Sin rastreadores, analítica, píxeles publicitarios, perfilado ni fingerprinting.",
      summaryNoCookies: "BikeCraft online no instala cookies; no hay banner de consentimiento porque no hay seguimiento.",
      summaryLocal: "Tus proyectos y tu perfil de ciclista permanecen en tu navegador. Si exportas una copia, el archivo se guarda en tu dispositivo.",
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
      settingsPurpose: "Ajustes de la aplicación: idioma, tema, color, unidades, escala, disposición de los paneles, opciones de vista y cotas ocultas.",
      settingsDuration: "Hasta su eliminación o cambio de los ajustes.",
      recentPurpose: "Proyectos recientes: copias completas de hasta 8 proyectos guardados o abiertos, con las medidas del ciclista, para reabrirlos desde Inicio.",
      recentDuration: "Hasta que proyectos más nuevos las sustituyan o vacíes la lista en Ajustes.",
      libraryPurpose: "Piezas y componentes guardados por el usuario en la biblioteca local.",
      libraryDuration: "Hasta su eliminación o sustitución de la biblioteca.",
      partsPurpose: "Mis piezas: tubos y horquillas medidos o copiados por el usuario, con fuentes, borradores y notas privadas.",
      partsDuration: "Hasta que se eliminan las piezas, una importación las sustituye o se borran los datos del sitio.",
      stockPurpose: "Existencias del taller: los tubos que indicas como disponibles, con cantidades y longitudes.",
      stockDuration: "Hasta que se eliminen las filas o se borren los datos del sitio.",
      calibrationPurpose: "Calibraciones de foto con nombre: huella de la imagen, tamaño en píxeles, dos puntos de referencia y opacidad. La imagen no se guarda.",
      calibrationDuration: "Hasta que se elimine la calibración o se borren los datos del sitio.",
      archivePurpose: "Revisiones de proyectos archivadas en BikeCraft online, incluido el documento y los datos del ciclista guardados en el proyecto.",
      archiveDuration: "Hasta su eliminación; máximo 24 revisiones o 4 MB.",
      retiredDuration: "Escrita por una versión anterior; BikeCraft online ya no la escribe. Permanece hasta que la elimines.",
      retiredSessionDuration: "Escrita por una versión anterior; BikeCraft online ya no la escribe. Permanece hasta que cierres la pestaña o la elimines.",
      prefsPurpose: "Versión anterior: preferencias de la interfaz (idioma, vista inicial, cuadrícula, papel, unidades, fuente y DPI).",
      columnsPurpose: "Versión anterior: columnas elegidas para la tabla de construcción.",
      visibilityPurpose: "Versión anterior: visibilidad de las partes del dibujo.",
      recoveryPurpose: "Versión anterior: copia de seguridad del proyecto, con las medidas del ciclista que figuren en el documento.",
      recoveryReloadPurpose: "Versión anterior: indicador para reabrir la copia de seguridad. No contiene datos del proyecto.",
      paletteLayoutPurpose: "Versión anterior: posiciones y tamaños de los paneles.",
      palettesPurpose: "Versión anterior: paneles abiertos y su orden.",
      buildsPurpose: "Versión anterior: estado de antiguas generaciones 3D.",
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
      projectBody1: "El documento del proyecto, las cotas y las medidas del ciclista permanecen en el navegador. No se envían a un servidor: BikeCraft online no tiene API de guardado.",
      projectBody2: "Abrir y Guardar JSON leen y escriben archivos en tu dispositivo. El archivo de proyectos usa localStorage y permanece en este navegador. La copia cifrada se crea localmente y el archivo descargado queda bajo tu control.",
      projectBody3: "Si eliminas los datos del sitio, pierdes el archivo local y las preferencias no exportadas. Descarga los JSON que quieras conservar.",
      requestsTitle: "Solicitudes de red y registros del alojamiento",
      requestsLocalTitle: "Datos locales",
      requestsLocalBody: "Permanecen en el navegador: proyecto, medidas, preferencias, archivo e historial de sesión. No aparecen en los registros del servidor.",
      requestsServerTitle: "Solicitudes y registros del servidor",
      requestsServerBody: "Las únicas solicitudes de red son GET de archivos estáticos (HTML, JavaScript, CSS, JSON de configuración y WASM). No hay POST, subidas ni llamadas API.",
      requestsIncludedServer: "BikeCraft online se sirve como archivos estáticos desde Cloudflare, que recibe cada solicitud (dirección IP, fecha y hora, URL, user-agent y código de respuesta). Los registros conservados para el responsable se indican en Proveedor de alojamiento.",
      requestsNoGeo: "El proveedor de alojamiento trata tu dirección IP para servir los archivos que solicita tu navegador. BikeCraft en línea no la usa para geolocalizarte ni para crear un perfil.",
      requestsThirdParty: "Esta página no carga recursos de terceros. Los enlaces a las fuentes solo se abren al hacer clic.",
      controllerTitle: "Responsable del tratamiento y contactos",
      controllerIntro: "El responsable es el sujeto que publica esta copia.",
      controllerConfigNote: "Los valores se leen de privacy-config.json y BikeCraft online no los inventa.",
      controllerName: "Responsable",
      controllerAddress: "Dirección",
      controllerEmail: "Email de privacidad",
      controllerPec: "Email certificada (PEC)",
      controllerContact: "Contacto de privacidad",
      hostingTitle: "Proveedor de alojamiento",
      hostingIntro: "Estos datos indican quién sirve los archivos del sitio y si el responsable del tratamiento recibe registros de solicitudes.",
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
      rightsContact: "Para ejercer los derechos de los artículos 15-22 del RGPD, usa los contactos del responsable. También puedes dirigirte al Garante italiano.",
      statusTitle: "Estado de esta información",
      statusDraft: "Estado: provisional. Responsable, alojamiento o versión no están definidos.",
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
      completeTitle: "Aviso de privacidad definitivo",
      missingStatus: "Aprobación final de la política",
      missingControllerName: "Nombre del responsable",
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
      sourceCode: "Código-fonte no GitHub",
      kicker: "BikeCraft Studio Online",
      title: "Privacidade e dados locais",
      lede: "BikeCraft Studio Online funciona inteiramente no navegador. Não há contas, analítica, cookies de perfilagem, fingerprinting ou geolocalização por IP.",
      draftTitle: "Informação provisória",
      draftBody: "O responsável pelo tratamento está a concluir este aviso. As secções seguintes apresentam os dados disponíveis.",
      missingIntro: "Campos a definir antes de considerar a informação completa:",
      summaryTitle: "Em resumo",
      summaryNoTracking: "Sem rastreadores, analítica, píxeis publicitários, perfilagem ou fingerprinting.",
      summaryNoCookies: "O BikeCraft online não define cookies; sem banner de consentimento porque não há rastreamento.",
      summaryLocal: "Os projetos e o perfil do ciclista ficam no seu navegador. Se exportar uma cópia, o ficheiro é guardado no seu dispositivo.",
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
      settingsPurpose: "Definições da aplicação: idioma, tema, cor, unidades, escala, disposição dos painéis, opções de vista e cotas ocultas.",
      settingsDuration: "Até eliminação ou alteração das definições.",
      recentPurpose: "Projetos recentes: cópias completas de até 8 projetos guardados ou abertos, com as medidas do ciclista, para os reabrir a partir de Início.",
      recentDuration: "Até serem substituídas por projetos mais novos ou limpar a lista nas Definições.",
      libraryPurpose: "Peças e componentes guardados pelo utilizador na biblioteca local.",
      libraryDuration: "Até eliminação ou substituição da biblioteca.",
      partsPurpose: "As minhas peças: tubos e forquilhas medidos ou copiados pelo utilizador, com fontes, rascunhos e notas privadas.",
      partsDuration: "Até as peças serem eliminadas, substituídas por uma importação ou os dados do site serem apagados.",
      stockPurpose: "Existências da oficina: os tubos que indica como disponíveis, com quantidades e comprimentos.",
      stockDuration: "Até as linhas serem eliminadas ou os dados do site serem apagados.",
      calibrationPurpose: "Calibrações de foto com nome: impressão digital da imagem, tamanho em píxeis, dois pontos de referência e opacidade. A imagem não é guardada.",
      calibrationDuration: "Até a calibração ser eliminada ou os dados do site serem apagados.",
      archivePurpose: "Revisões de projetos arquivadas no BikeCraft online, incluindo o documento e os dados do ciclista guardados no projeto.",
      archiveDuration: "Até eliminação; máximo 24 revisões ou 4 MB.",
      retiredDuration: "Escrita por uma versão anterior; o BikeCraft online já não a escreve. Permanece até a eliminar.",
      retiredSessionDuration: "Escrita por uma versão anterior; o BikeCraft online já não a escreve. Permanece até fechar o separador ou a eliminar.",
      prefsPurpose: "Versão anterior: preferências da interface (idioma, vista inicial, grelha, papel, unidades, tipo de letra e DPI).",
      columnsPurpose: "Versão anterior: colunas escolhidas para a tabela de construção.",
      visibilityPurpose: "Versão anterior: visibilidade das partes do desenho.",
      recoveryPurpose: "Versão anterior: cópia de segurança do projeto, com as medidas do ciclista que constem do documento.",
      recoveryReloadPurpose: "Versão anterior: indicador para reabrir a cópia de segurança. Não contém dados do projeto.",
      paletteLayoutPurpose: "Versão anterior: posições e tamanhos dos painéis.",
      palettesPurpose: "Versão anterior: painéis abertos e a sua ordem.",
      buildsPurpose: "Versão anterior: estado de antigas gerações 3D.",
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
      projectBody1: "O documento do projeto, as cotas e as medidas do ciclista ficam no navegador. Não são enviados para um servidor: o BikeCraft online não tem API de gravação.",
      projectBody2: "Abrir e Guardar JSON leem e escrevem ficheiros no dispositivo. O arquivo de projetos usa localStorage e fica neste navegador. A cópia cifrada é criada localmente e o ficheiro descarregado fica sob o seu controlo.",
      projectBody3: "Se eliminar os dados do site, perde o arquivo local e as preferências não exportadas. Descarregue os JSON que quiser conservar.",
      requestsTitle: "Pedidos de rede e registos do alojamento",
      requestsLocalTitle: "Dados locais",
      requestsLocalBody: "Ficam no navegador: projeto, medidas, preferências, arquivo e histórico de sessão. Não aparecem nos registos do servidor.",
      requestsServerTitle: "Pedidos e registos do servidor",
      requestsServerBody: "Os únicos pedidos de rede são GET de ficheiros estáticos (HTML, JavaScript, CSS, JSON de configuração e WASM). Não há POST, envios ou chamadas API.",
      requestsIncludedServer: "O BikeCraft online é servido como ficheiros estáticos pela Cloudflare, que recebe cada pedido (endereço IP, data e hora, URL, user-agent e código de resposta). Os registos conservados para o responsável são indicados em Fornecedor de alojamento.",
      requestsNoGeo: "O fornecedor de alojamento trata o seu endereço IP para servir os ficheiros pedidos pelo navegador. O BikeCraft online não utiliza o IP para geolocalização nem para criar um perfil.",
      requestsThirdParty: "Esta página não carrega recursos de terceiros. Os links para as fontes só abrem ao clicar.",
      controllerTitle: "Responsável pelo tratamento e contactos",
      controllerIntro: "O responsável é o sujeito que publica esta cópia.",
      controllerConfigNote: "Os valores são lidos de privacy-config.json e não são inventados pelo BikeCraft online.",
      controllerName: "Responsável",
      controllerAddress: "Endereço",
      controllerEmail: "Email de privacidade",
      controllerPec: "Email certificado (PEC)",
      controllerContact: "Contacto de privacidade",
      hostingTitle: "Fornecedor de alojamento",
      hostingIntro: "Estes dados indicam quem fornece os ficheiros do site e se o responsável pelo tratamento recebe registos dos pedidos.",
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
      rightsContact: "Para exercer os direitos dos artigos 15-22 do RGPD, use os contactos do responsável. Também pode dirigir-se ao Garante italiano.",
      statusTitle: "Estado desta informação",
      statusDraft: "Estado: provisória. Responsável, alojamento ou versão não estão definidos.",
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
      completeTitle: "Aviso de privacidade definitivo",
      missingStatus: "Aprovação final da política",
      missingControllerName: "Nome do responsável",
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
      let value = get(path);
      if (hasValue(value) && (path === "hosting.role" || path === "hosting.server_location")) {
        value = get(`translations.${state.language}.${path}`) || value;
      }
      const cell = node.parentElement;
      if (cell.hasAttribute("data-optional") || cell.hasAttribute("data-when-logs")) {
        const hidden = cell.hasAttribute("data-when-logs") ? get("hosting.logs_enabled") !== true : !hasValue(value);
        cell.hidden = hidden;
        cell.previousElementSibling.hidden = hidden;
        if (hidden) continue;
      }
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
    const missing = requiredFields().map(([, label]) => label);
    const draft = status === "draft";
    const complete = status === "final" && missing.length === 0;
    const notice = document.getElementById("policy-state");
    notice.classList.toggle("notice-complete", complete);
    notice.classList.toggle("notice-draft", !complete);
    notice.querySelector("strong").textContent = t(complete ? "completeTitle" : "draftTitle");
    const body = document.getElementById("notice-body");
    body.hidden = complete;
    body.textContent = t(state.configError ? "configUnavailable" : "draftBody");
    for (const node of document.querySelectorAll("[data-draft-only]")) node.hidden = !draft;
    const list = document.getElementById("missing-fields");
    list.replaceChildren();
    if (draft) {
      missing.unshift("missingStatus");
      document.getElementById("missing-intro").textContent =
        `${t("missingIntro")} ${t("missingCount", { count: missing.length })}`;
      for (const label of missing) {
        const item = document.createElement("li");
        item.textContent = t(label);
        list.append(item);
      }
    }
    notice.hidden = false;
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
    setConfigValues();
    evaluateCompleteness();
  }

  start();
})();
