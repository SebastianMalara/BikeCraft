/*
 * BikeCraft online: the in-browser host of Studio.
 *
 * The self-hosted edition runs Studio against a loopback Python
 * service. The online edition is a folder of static files, so this script
 * answers the same host contract inside the page and nothing under /api/ ever
 * reaches the network:
 *
 *   - /api/project            -> static-demo-config.json (generated at build),
 *                                including the edition capabilities
 *   - /api/project-wizard     -> WebAssembly core, same draft/action contract
 *   - /api/archive/*          -> this browser's localStorage
 *   - /api/preview, /api/new, /api/front-end -> WebAssembly core
 *   - /api/import-csv, /api/import-bcad      -> host-imports.js + core
 *   - /api/tandem-document, /api/bakfiets-document, /api/power-unit-document,
 *     /api/beam-document                     -> host-studies.js + core
 *
 * 3D/CAD generation (including the CAD build of a study) and the relay
 * archives, which need a cloud service, are not part of this edition. Studio
 * hides those controls from the capabilities in the bootstrap; the routes
 * still answer 501 so a stale caller fails explicitly.
 *
 * It patches fetch and the Worker URL only. index.html and studio.js remain
 * the source files; the build inserts this script before studio.js.
 */
(() => {
  "use strict";

  const CONTRACT_VERSION = 1;
  const CONFIG_PATH = "static-demo-config.json";
  const runtimeBase = new URL(".", document.currentScript.src);
  const ARCHIVE_KEY = "bikecraft-static-demo-archive-v1";
  const MAX_DOCUMENT_BYTES = 512_000;
  const ARCHIVE_MAX_BYTES = 4_000_000;
  const ARCHIVE_MAX_ENTRIES = 24;
  const TOKEN_HEADER = "X-BikeCraft-Token";

  const nativeFetch = window.fetch.bind(window);
  const NativeWorker = window.Worker;

  const languages = ["it", "en", "de", "es", "fr", "pt"];
  const diagnostics = {
    wizardName: ["Il nome del progetto non è valido.", "The project name is invalid.", "Der Projektname ist ungültig.", "El nombre del proyecto no es válido.", "Le nom du projet est invalide.", "O nome do projeto é inválido."],
    wizardGeometry: ["Geometria iniziale non valida.", "Invalid starting geometry.", "Ungültige Ausgangsgeometrie.", "Geometría inicial no válida.", "Géométrie de départ invalide.", "Geometria inicial inválida."],
    wizardWheels: ["Formato ruote non valido.", "Invalid wheel format.", "Ungültiges Radformat.", "Formato de ruedas no válido.", "Format de roues invalide.", "Formato de rodas inválido."],
    wizardDraft: ["Bozza della procedura non valida.", "Invalid setup draft.", "Ungültiger Einrichtungsentwurf.", "Borrador de configuración no válido.", "Brouillon de configuration invalide.", "Rascunho de configuração inválido."],
    wizardNewDraft: ["Avvia una nuova bozza senza una bozza esistente.", "Start a new draft without providing an existing draft.", "Beginnen Sie einen neuen Entwurf ohne einen vorhandenen Entwurf.", "Inicia un borrador nuevo sin aportar uno existente.", "Créez un nouveau brouillon sans fournir de brouillon existant.", "Inicie um rascunho novo sem fornecer um rascunho existente."],
    wizardReview: ["Rivedi il riepilogo della procedura prima di confermare.", "Review the setup summary before confirming.", "Prüfen Sie vor dem Bestätigen die Zusammenfassung.", "Revisa el resumen de configuración antes de confirmar.", "Vérifiez le récapitulatif avant de confirmer.", "Reveja o resumo da configuração antes de confirmar."],
    wizardUse: ["Uso della bici non valido.", "Invalid use for the bike.", "Ungültiger Einsatzzweck für das Fahrrad.", "Uso de la bicicleta no válido.", "Usage du vélo invalide.", "Utilização da bicicleta inválida."],
    wizardTopology: ["Topologia non valida.", "Invalid frame type.", "Ungültiger Rahmentyp.", "Tipo de cuadro no válido.", "Type de cadre invalide.", "Tipo de quadro inválido."],
    wizardPosture: ["Postura non valida.", "Invalid riding position.", "Ungültige Sitzposition.", "Posición de conducción no válida.", "Position sur le vélo invalide.", "Posição de condução inválida."],
    wizardBodySource: ["Origine delle misure del corpo non valida.", "Invalid source for the body measurements.", "Ungültige Quelle der Körpermaße.", "Origen de las medidas corporales no válido.", "Origine des mesures corporelles invalide.", "Origem das medidas corporais inválida."],
    wizardBodyWho: ["Indica chi ha preso le misure del corpo.", "Specify who took the body measurements.", "Geben Sie an, wer die Körpermaße genommen hat.", "Indica quién tomó las medidas corporales.", "Indiquez qui a pris les mesures corporelles.", "Indique quem tirou as medidas corporais."],
    wizardAvatar: ["Inserisci tutte e cinque le lunghezze dell'avatar oppure lasciale tutte vuote.", "Enter all five rider dimensions or leave them all blank.", "Geben Sie alle fünf Maße der Fahrerfigur ein oder lassen Sie alle frei.", "Introduce las cinco medidas del ciclista o déjalas todas vacías.", "Saisissez les cinq dimensions du cycliste ou laissez-les toutes vides.", "Introduza as cinco medidas do ciclista ou deixe todas em branco."],
    wizardMiniveloOnly: ["Le ruote da 406 e 451 mm sono disponibili solo per il minivelo.", "406 and 451 mm wheels are available only for the minivelo.", "Laufräder mit 406 und 451 mm sind nur für das Minivelo verfügbar.", "Las ruedas de 406 y 451 mm solo están disponibles para el minivelo.", "Les roues de 406 et 451 mm sont réservées au minivelo.", "As rodas de 406 e 451 mm só estão disponíveis para o minivelo."],
    wizardMiniveloWheel: ["Formato ruote del minivelo non valido.", "Invalid minivelo wheel format.", "Ungültiges Laufradformat für das Minivelo.", "Formato de ruedas del minivelo no válido.", "Format de roues du minivelo invalide.", "Formato de rodas do minivelo inválido."],
    wizardSpecialRider: ["Gli studi tandem e long-john partono da un telaio senza impostazioni del ciclista.", "Tandem and long-john studies start from a frame without rider settings.", "Tandem- und Long-John-Studien beginnen mit einem Rahmen ohne Fahrereinstellungen.", "Los estudios de tándem y long-john parten de un cuadro sin ajustes del ciclista.", "Les études tandem et long-john commencent avec un cadre sans réglages du cycliste.", "Os estudos de tandem e long-john partem de um quadro sem definições do ciclista."],
    wizardTopologyChoice: ["Scelta della topologia non valida.", "Invalid frame type selection.", "Ungültige Auswahl des Rahmentyps.", "Selección del tipo de cuadro no válida.", "Choix du type de cadre invalide.", "Seleção inválida do tipo de quadro."],
    wizardRequest: ["Richiesta della procedura guidata non valida.", "Invalid setup request.", "Ungültige Einrichtungsanfrage.", "Solicitud de configuración no válida.", "Requête de configuration invalide.", "Pedido de configuração inválido."],
    wizardAction: ["Azione o direzione della procedura non valida.", "Invalid setup action or direction.", "Ungültige Aktion oder Richtung in der Einrichtung.", "Acción o dirección de configuración no válida.", "Action ou direction de configuration invalide.", "Ação ou direção de configuração inválida."],
    wizardUpdate: ["Solo un aggiornamento può cambiare le risposte o spostarsi tra i passaggi.", "Only an update can change answers or move between steps.", "Nur eine Aktualisierung kann Antworten ändern oder zwischen Schritten wechseln.", "Solo una actualización puede cambiar las respuestas o pasar de un paso a otro.", "Seule une mise à jour permet de modifier les réponses ou de changer d’étape.", "Só uma atualização pode alterar respostas ou mudar de passo."],
    wizardMiniveloClearance: ["Il minivelo di serie non ha luce a terra sufficiente per pedivelle e pedali.", "Minivelo default fails crank and pedal ground clearance", "Beim Minivelo ist die Bodenfreiheit für Kurbeln und Pedale zu gering.", "El minivelo de serie no deja suficiente distancia al suelo para bielas y pedales.", "Le minivelo de série ne laisse pas assez de garde au sol pour les manivelles et les pédales.", "O minivelo de série não tem distância ao solo suficiente para pedaleiros e pedais."],
    wizardTandem: ["Quote del tandem non valide.", "Invalid tandem dimensions.", "Ungültige Tandemmaße.", "Dimensiones del tándem no válidas.", "Dimensions du tandem invalides.", "Dimensões do tandem inválidas."],
    wizardCargo: ["Le quote di carico richiedono un telaio cargo anteriore.", "Cargo inputs require a front cargo frame.", "Lademaße erfordern einen Lastenradrahmen mit Ladefläche vorne.", "Las medidas de carga requieren un cuadro con carga delantera.", "Les dimensions de chargement exigent un cadre cargo à chargement avant.", "As dimensões de carga requerem um quadro cargo com carga à frente."],
    wizardLongtailOnly: ["Queste quote sono disponibili solo per il longtail.", "Longtail inputs are offered only for a longtail.", "Diese Maße sind nur für ein Longtail verfügbar.", "Estas medidas solo están disponibles para un longtail.", "Ces dimensions sont réservées au longtail.", "Estas dimensões estão disponíveis apenas para um longtail."],
    wizardLongtail: ["Quota del longtail non valida.", "Invalid longtail input.", "Ungültiges Longtail-Maß.", "Medida del longtail no válida.", "Dimension du longtail invalide.", "Dimensão do longtail inválida."],
    wizardVersion: ["Versione della procedura non valida.", "Invalid setup version.", "Ungültige Einrichtungsversion.", "Versión de configuración no válida.", "Version de configuration invalide.", "Versão de configuração inválida."],
    wizardSetupAnswers: ["Risposte della procedura guidata", "Setup answers", "Antworten zur Einrichtung", "Respuestas de configuración", "Réponses de configuration", "Respostas de configuração"],
    wizardAnswers: ["Risposte", "Answers", "Antworten", "Respuestas", "Réponses", "Respostas"],
    wizardSetupDraft: ["Bozza della procedura guidata", "Setup draft", "Einrichtungsentwurf", "Borrador de configuración", "Brouillon de configuration", "Rascunho de configuração"],
    wizardDraftLabel: ["Bozza", "Draft", "Entwurf", "Borrador", "Brouillon", "Rascunho"],
    height: ["Altezza", "Height", "Körpergröße", "Estatura", "Taille", "Altura"],
    inseam: ["Cavallo", "Inseam", "Schrittlänge", "Entrepierna", "Entrejambe", "Entreperna"],
    torso: ["Busto", "Torso", "Rumpf", "Torso", "Torse", "Tronco"],
    arm: ["Braccio", "Arm", "Arm", "Brazo", "Bras", "Braço"],
    foot: ["Piede", "Foot", "Fuß", "Pie", "Pied", "Pé"],
    thigh: ["Anca-ginocchio", "Hip to knee", "Hüfte bis Knie", "Cadera a rodilla", "Hanche-genou", "Anca ao joelho"],
    shank: ["Ginocchio-caviglia", "Knee to ankle", "Knie bis Knöchel", "Rodilla a tobillo", "Genou-cheville", "Joelho ao tornozelo"],
    shoulderWidth: ["Larghezza spalle", "Shoulder width", "Schulterbreite", "Anchura de hombros", "Largeur des épaules", "Largura dos ombros"],
    legPair: ["Inserisci entrambi i segmenti oppure cancellali entrambi.", "Enter both leg segments or clear both.", "Beide Beinsegmente eingeben oder beide löschen.", "Introduce ambos segmentos o borra los dos.", "Saisissez les deux segments ou effacez-les ensemble.", "Insira os dois segmentos ou apague ambos."],
    avatarTorso: ["Anca-spalla", "Hip to shoulder", "Hüfte bis Schulter", "Cadera a hombro", "Hanche-épaule", "Anca ao ombro"],
    upperArm: ["Spalla-gomito", "Shoulder to elbow", "Schulter bis Ellbogen", "Hombro a codo", "Épaule-coude", "Ombro ao cotovelo"],
    forearm: ["Gomito-presa", "Elbow to grip", "Ellbogen bis Griff", "Codo a agarre", "Coude-poignée", "Cotovelo à pega"],
    invalidField: ["{label} non valido.", "Invalid {label}.", "Ungültige Eingabe für {label}.", "Valor no válido para {label}.", "Valeur invalide pour {label}.", "Valor inválido para {label}."],
    unknownField: ["{label}: campo non riconosciuto ({key}).", "{label}: unknown field ({key}).", "{label}: unbekanntes Feld ({key}).", "{label}: campo desconocido ({key}).", "{label} : champ inconnu ({key}).", "{label}: campo desconhecido ({key})."],
    bodyInvalid: ["Corpo della richiesta non valido.", "Invalid request body.", "Ungültiger Anfrageinhalt.", "El cuerpo de la solicitud no es válido.", "Le corps de la requête est invalide.", "O corpo do pedido é inválido."],
    notFound: ["Risorsa non trovata.", "Resource not found.", "Ressource nicht gefunden.", "No se encontró el recurso.", "Ressource introuvable.", "Recurso não encontrado."],
    archiveInvalid: ["Richiesta archivio non valida.", "Invalid archive request.", "Ungültige Archivanfrage.", "La solicitud de archivo no es válida.", "Requête d’archivage invalide.", "O pedido de arquivo é inválido."],
    archiveDocumentType: ["Il progetto da archiviare deve essere un oggetto JSON.", "The project to archive must be a JSON object.", "Das zu archivierende Projekt muss ein JSON-Objekt sein.", "El proyecto que se va a archivar debe ser un objeto JSON.", "Le projet à archiver doit être un objet JSON.", "O projeto a arquivar tem de ser um objeto JSON."],
    archiveQuery: ["La ricerca può contenere fino a 120 caratteri.", "The search can contain up to 120 characters.", "Die Suche darf bis zu 120 Zeichen lang sein.", "La búsqueda admite hasta 120 caracteres.", "La recherche peut contenir jusqu’à 120 caractères.", "A pesquisa pode conter até 120 caracteres."],
    archiveLimit: ["La pagina deve contenere da 1 a 50 revisioni.", "Each page must contain between 1 and 50 revisions.", "Jede Seite muss 1 bis 50 Revisionen enthalten.", "Cada página debe contener entre 1 y 50 revisiones.", "Chaque page doit contenir entre 1 et 50 révisions.", "Cada página tem de conter entre 1 e 50 revisões."],
    archivePage: ["Pagina dell'archivio non valida.", "Invalid archive page.", "Ungültige Archivseite.", "La página del archivo no es válida.", "Page d’archives invalide.", "A página do arquivo é inválida."],
    archiveRevision: ["Identificatore di revisione non valido.", "Invalid revision ID.", "Ungültige Revisions-ID.", "El identificador de revisión no es válido.", "Identifiant de révision invalide.", "O identificador da revisão é inválido."],
    archiveMissing: ["Revisione non trovata nell'archivio.", "Revision not found in the archive.", "Revision nicht im Archiv gefunden.", "La revisión no se encontró en el archivo.", "Révision introuvable dans les archives.", "A revisão não foi encontrada no arquivo."],
    archiveUnreadableRevision: ["La revisione archiviata non è leggibile.", "The archived revision could not be read.", "Die archivierte Revision konnte nicht gelesen werden.", "No se pudo leer la revisión archivada.", "La révision archivée est illisible.", "Não foi possível ler a revisão arquivada."],
    archiveUnavailable: ["Archivio locale non disponibile nel browser.", "The local archive is unavailable in this browser.", "Das lokale Archiv ist in diesem Browser nicht verfügbar.", "El archivo local no está disponible en este navegador.", "Les archives locales sont indisponibles dans ce navigateur.", "O arquivo local está indisponível neste navegador."],
    archiveUnreadable: ["Archivio locale illeggibile. Cancella i dati del sito e riprova.", "The local archive could not be read. Clear the site data and try again.", "Das lokale Archiv konnte nicht gelesen werden. Löschen Sie die Websitedaten und versuchen Sie es erneut.", "No se pudo leer el archivo local. Borra los datos del sitio y vuelve a intentarlo.", "Les archives locales sont illisibles. Effacez les données du site puis réessayez.", "Não foi possível ler o arquivo local. Limpe os dados do site e tente novamente."],
    cadUnavailable: ["Generazione 3D e CAD non disponibile in BikeCraft online. Usa l'edizione self-hosted.", "3D and CAD generation are unavailable in BikeCraft Online. Use the self-hosted edition.", "Die 3D- und CAD-Erzeugung ist in BikeCraft Online nicht verfügbar. Verwenden Sie die selbst gehostete Edition.", "La generación 3D y CAD no está disponible en BikeCraft Online. Usa la edición autoalojada.", "La génération 3D et CAO est indisponible dans BikeCraft Online. Utilisez l’édition auto-hébergée.", "A geração 3D e CAD está indisponível no BikeCraft Online. Utilize a edição auto-hospedada."],
    shareUnavailable: ["Archivio condiviso e pubblico non disponibile in BikeCraft online: richiede un servizio relay. L'archivio locale del browser resta disponibile.", "Shared and public archives are unavailable in BikeCraft Online because they require a relay. The local browser archive remains available.", "Gemeinsame und öffentliche Archive benötigen einen Relay-Dienst und sind in BikeCraft Online nicht verfügbar. Das lokale Browserarchiv bleibt verfügbar.", "Los archivos compartidos y públicos requieren un servicio de retransmisión y no están disponibles en BikeCraft Online. El archivo local del navegador sigue disponible.", "Les archives partagées et publiques nécessitent un relais et sont indisponibles dans BikeCraft Online. Les archives locales du navigateur restent disponibles.", "Os arquivos partilhados e públicos precisam de um serviço de retransmissão e estão indisponíveis no BikeCraft Online. O arquivo local do navegador continua disponível."],
    configUnavailable: ["Configurazione di BikeCraft online non disponibile.", "BikeCraft Online configuration is unavailable.", "Die Konfiguration von BikeCraft Online ist nicht verfügbar.", "La configuración de BikeCraft Online no está disponible.", "La configuration de BikeCraft Online est indisponible.", "A configuração do BikeCraft Online está indisponível."],
    configInvalid: ["Configurazione di BikeCraft online non valida.", "BikeCraft Online configuration is invalid.", "Die Konfiguration von BikeCraft Online ist ungültig.", "La configuración de BikeCraft Online no es válida.", "La configuration de BikeCraft Online est invalide.", "A configuração do BikeCraft Online é inválida."],
    engineUnavailable: ["Motore WebAssembly non disponibile. Ricarica la pagina.", "The WebAssembly engine is unavailable. Reload the page.", "Die WebAssembly-Engine ist nicht verfügbar. Laden Sie die Seite neu.", "El motor WebAssembly no está disponible. Vuelve a cargar la página.", "Le moteur WebAssembly est indisponible. Actualisez la page.", "O motor WebAssembly está indisponível. Recarregue a página."],
    moduleUnavailable: ["Modulo di BikeCraft online non disponibile. Ricarica la pagina.", "A BikeCraft Online module is unavailable. Reload the page.", "Ein Modul von BikeCraft Online ist nicht verfügbar. Laden Sie die Seite neu.", "Un módulo de BikeCraft Online no está disponible. Vuelve a cargar la página.", "Un module de BikeCraft Online est indisponible. Actualisez la page.", "Um módulo do BikeCraft Online está indisponível. Recarregue a página."],
    engineFailed: ["Operazione del motore non riuscita.", "The engine operation failed.", "Der Vorgang in der Engine ist fehlgeschlagen.", "La operación del motor ha fallado.", "L’opération du moteur a échoué.", "A operação do motor falhou."],
    engineUnreadable: ["Risposta del motore WebAssembly non leggibile.", "The WebAssembly engine response could not be read.", "Die Antwort der WebAssembly-Engine konnte nicht gelesen werden.", "No se pudo leer la respuesta del motor WebAssembly.", "La réponse du moteur WebAssembly est illisible.", "Não foi possível ler a resposta do motor WebAssembly."],
    engineRejected: ["Operazione rifiutata dal motore.", "The engine rejected the operation.", "Die Engine hat den Vorgang abgelehnt.", "El motor ha rechazado la operación.", "Le moteur a refusé l’opération.", "O motor rejeitou a operação."],
    previewUnavailable: ["Anteprima WebAssembly non disponibile.", "The WebAssembly preview is unavailable.", "Die WebAssembly-Vorschau ist nicht verfügbar.", "La vista previa de WebAssembly no está disponible.", "L’aperçu WebAssembly est indisponible.", "A pré-visualização WebAssembly está indisponível."],
    previewRejected: ["Anteprima rifiutata dal motore.", "The engine rejected the preview.", "Die Engine hat die Vorschau abgelehnt.", "El motor ha rechazado la vista previa.", "Le moteur a refusé l’aperçu.", "O motor rejeitou a pré-visualização."],
    archiveStorage: ["Archivio del browser pieno o non disponibile. Esporta i progetti JSON e cancella i dati del sito.", "Browser storage is full or unavailable. Export your projects as JSON, then clear the site data.", "Der Browserspeicher ist voll oder nicht verfügbar. Exportieren Sie Ihre Projekte als JSON und löschen Sie dann die Websitedaten.", "El almacenamiento del navegador está lleno o no está disponible. Exporta tus proyectos como JSON y luego borra los datos del sitio.", "Le stockage du navigateur est plein ou indisponible. Exportez vos projets en JSON, puis effacez les données du site.", "O armazenamento do navegador está cheio ou indisponível. Exporte os projetos como JSON e depois limpe os dados do site."],
    archiveFull: ["Archivio del browser pieno (24 revisioni o 4 MB). Esporta i progetti JSON e cancella i dati del sito.", "The browser archive is full (24 revisions or 4 MB). Export your projects as JSON, then clear the site data.", "Das Browserarchiv ist voll (24 Revisionen oder 4 MB). Exportieren Sie Ihre Projekte als JSON und löschen Sie dann die Websitedaten.", "El archivo del navegador está lleno (24 revisiones o 4 MB). Exporta tus proyectos como JSON y luego borra los datos del sitio.", "Les archives du navigateur sont pleines (24 révisions ou 4 Mo). Exportez vos projets en JSON, puis effacez les données du site.", "O arquivo do navegador está cheio (24 revisões ou 4 MB). Exporte os projetos como JSON e depois limpe os dados do site."],
    archiveDocumentSize: ["Il progetto supera il limite di 512 kB dell'archivio.", "The project exceeds the archive limit of 512 kB.", "Das Projekt überschreitet die Archivgrenze von 512 kB.", "El proyecto supera el límite del archivo de 512 kB.", "Le projet dépasse la limite d’archivage de 512 ko.", "O projeto excede o limite de 512 kB do arquivo."],
    archiveNote: ["La nota può contenere fino a 120 caratteri, senza a capo né caratteri di controllo.", "An archive note can contain up to 120 characters, without line breaks or control characters.", "Eine Archivnotiz darf bis zu 120 Zeichen ohne Zeilenumbrüche oder Steuerzeichen enthalten.", "Una nota de archivo admite hasta 120 caracteres, sin saltos de línea ni caracteres de control.", "Une note d’archive peut contenir jusqu’à 120 caractères, sans retour à la ligne ni caractère de contrôle.", "Uma nota de arquivo pode conter até 120 caracteres, sem quebras de linha nem caracteres de controlo."],
    archiveDocumentName: ["Il progetto non ha un nome valido.", "The project does not have a valid name.", "Das Projekt hat keinen gültigen Namen.", "El proyecto no tiene un nombre válido.", "Le projet n’a pas de nom valide.", "O projeto não tem um nome válido."],
    badSession: ["Sessione locale non valida. Ricarica l'editor.", "The local session is invalid. Reload the editor.", "Die lokale Sitzung ist ungültig. Laden Sie den Editor neu.", "La sesión local no es válida. Vuelve a cargar el editor.", "La session locale est invalide. Actualisez l’éditeur.", "A sessão local é inválida. Recarregue o editor."],
    error: ["Errore di BikeCraft online. Ricarica la pagina.", "BikeCraft Online encountered an error. Reload the page.", "In BikeCraft Online ist ein Fehler aufgetreten. Laden Sie die Seite neu.", "BikeCraft Online ha encontrado un error. Vuelve a cargar la página.", "BikeCraft Online a rencontré une erreur. Actualisez la page.", "Ocorreu um erro no BikeCraft Online. Recarregue a página."],
  };

  function language() {
    const code = document.documentElement.lang.split("-")[0].toLowerCase();
    return languages.includes(code) ? code : "en";
  }

  function diagnostic(key, values = {}) {
    return diagnostics[key][languages.indexOf(language())].replace(/\{(\w+)\}/g, (_, name) => values[name]);
  }

  class DemoError extends Error {
    constructor(status, message, code, reason) {
      super(message);
      this.status = status;
      this.code = code;
      this.reason = reason;
    }
  }

  // The browser's own words for a failed lazy load (offline, stale deploy).
  // Studio shows them beside its explanation so the cause is not lost (#142).
  function browserReason(error) {
    const text = String(error?.message || error || "").replace(/\s+/g, " ").trim();
    return text.slice(0, 300) || undefined;
  }

  function jsonResponse(status, body) {
    return new Response(JSON.stringify(body), {
      status,
      headers: {
        "Content-Type": "application/json; charset=utf-8",
        "Cache-Control": "no-store",
      },
    });
  }

  function failure(status, message, code, reason, errors) {
    return jsonResponse(status, { error: message, ...(code ? { code } : {}), ...(reason ? { reason } : {}), ...(errors ? {errors} : {}) });
  }

  // A failed dynamic import can stay cached under its URL. The next attempt
  // asks again with a counter so a retry reaches the network.
  const loadAttempts = new Map();
  function lazyUrl(name) {
    const url = new URL(name, runtimeBase);
    const attempt = loadAttempts.get(name) ?? 0;
    if (attempt) url.searchParams.set("retry", String(attempt));
    return url.href;
  }
  function lazyFailed(name) {
    loadAttempts.set(name, (loadAttempts.get(name) ?? 0) + 1);
  }

  function requestPath(input) {
    try {
      return new URL(typeof input === "string" ? input : input.url, document.baseURI).pathname;
    } catch {
      return "";
    }
  }

  async function requestBody(input, init) {
    if (init.body !== undefined && init.body !== null) {
      if (typeof init.body !== "string") throw new DemoError(422, diagnostic("bodyInvalid"));
      try {
        return JSON.parse(init.body);
      } catch {
        throw new DemoError(422, diagnostic("bodyInvalid"));
      }
    }
    if (input instanceof Request) {
      try {
        return await input.json();
      } catch {
        throw new DemoError(422, diagnostic("bodyInvalid"));
      }
    }
    return {};
  }

  // The build writes the bootstrap exactly once. Reuse it for /api/project and
  // for the adapter's own WebAssembly engine.
  let configPromise;
  function config() {
    if (!configPromise) {
      configPromise = nativeFetch(new URL(CONFIG_PATH, document.baseURI), { cache: "no-store" })
        .then(async (response) => {
          if (!response.ok) throw new DemoError(503, diagnostic("configUnavailable"));
          const data = await response.json();
          if (!data || data.format !== "bikecraft-static-demo-v1" || !data.bootstrap) {
            throw new DemoError(503, diagnostic("configInvalid"));
          }
          return data.bootstrap;
        })
        .catch((error) => {
          configPromise = undefined;
          throw error instanceof DemoError ? error : new DemoError(503, diagnostic("configUnavailable"));
        });
    }
    return configPromise;
  }

  let enginePromise;
  function engine() {
    if (!enginePromise) {
      enginePromise = (async () => {
        const bootstrap = await config();
        let module;
        try {
          module = await import(lazyUrl("wasm/bikecraft_wasm.js"));
          await module.default();
        } catch (error) {
          lazyFailed("wasm/bikecraft_wasm.js");
          throw new DemoError(503, diagnostic("engineUnavailable"), "engine_unavailable", browserReason(error));
        }
        return new module.Engine(bootstrap.core_resources_json);
      })().catch((error) => {
        enginePromise = undefined;
        throw error instanceof DemoError
          ? error
          : new DemoError(503, diagnostic("engineUnavailable"), "engine_unavailable", browserReason(error));
      });
    }
    return enginePromise;
  }

  // The import and study ports are ES modules next to this script. They load on
  // first use and receive `execute`, so every decision stays in the core.
  const hostModules = new Map();
  function hostModule(name) {
    if (!hostModules.has(name)) {
      const loading = import(lazyUrl(name)).catch((error) => {
        hostModules.delete(name);
        lazyFailed(name);
        throw error instanceof DemoError
          ? error
          : new DemoError(503, diagnostic("moduleUnavailable"), "module_unavailable", browserReason(error));
      });
      hostModules.set(name, loading);
    }
    return hostModules.get(name);
  }

  let requestSequence = 0;
  async function execute(operation, payload) {
    const core = await engine();
    let raw;
    try {
      raw = core.execute(JSON.stringify({
        contract_version: CONTRACT_VERSION,
        operation,
        payload,
        request_id: `static-${++requestSequence}`,
      }));
    } catch (error) {
      throw new DemoError(422, error?.message || diagnostic("engineFailed"), "static_core");
    }
    let envelope;
    try {
      envelope = JSON.parse(raw);
    } catch {
      throw new DemoError(503, diagnostic("engineUnreadable"), "static_core");
    }
    if (envelope.contract_version !== CONTRACT_VERSION || envelope.ok !== true) {
      const message = (envelope.errors || []).map((item) => item?.message).filter(Boolean).join("\n");
      const error = new DemoError(422, message || diagnostic("engineRejected"), "static_core");
      if (operation.includes("drivetrain_lab") || operation.startsWith("drivetrain.lab.")) error.errors = envelope.errors;
      throw error;
    }
    return envelope.result;
  }

  // Same presentation call as the reference host (studio.preview without a
  // language): Studio localizes the drawings it shows from these answers.
  async function preview(document, view = "side") {
    const core = await engine();
    let envelope;
    try {
      envelope = JSON.parse(core.preview(JSON.stringify(document), view, undefined));
    } catch {
      throw new DemoError(503, diagnostic("previewUnavailable"), "static_preview");
    }
    if (envelope.contract_version !== CONTRACT_VERSION || envelope.ok !== true) {
      const message = (envelope.errors || []).map((item) => item?.message).filter(Boolean).join("\n");
      throw new DemoError(422, message || diagnostic("previewRejected"), "static_preview");
    }
    return envelope.result;
  }

  // --- Portable wizard contract (project_wizard.py, versions 1 and 2) ---------

  const V1_STEPS = ["preset", "wheels", "geometry", "review"];
  const V1_PRESETS = ["blank", "road", "gravel", "rigid_mtb", "minivelo_406", "minivelo_451"];
  const V1_WHEELS = { "700c": 622, "650b": 584, "26": 559 };
  const V1_WHEEL_FORMATS = ["preset", "700c", "650b", "26"];

  const BIKE_STEPS = ["use", "topology", "rider", "posture", "review"];
  let USES = ["road", "gravel", "mtb", "city", "minivelo"];
  const UNAVAILABLE_USES = ["folding"];
  let TOPOLOGIES = [];
  const POSTURES = ["aero", "sport", "endurance", "upright"];
  const PROVENANCES = ["self_measured", "assisted", "fitter"];
  const BODY_PROTOCOL = "bikecraft-body-v1";
  const PREFILL_METHOD = "ansur2-height-quantile-p50-v1";
  const REFERENCE_GROUPS = ["male", "female"];
  const ESTIMATABLE_BODY_FIELDS = ["inseam_mm", "torso_mm", "arm_mm", "foot_mm"];
  const BODY_FIELDS = ["height_mm", ...ESTIMATABLE_BODY_FIELDS, "thigh_mm", "shank_mm", "shoulder_width_mm"];
  const BODY_ANSWERS = BODY_FIELDS.map((key) => "body_" + key);
  const BODY_PREFILL_ANSWERS = ["body_reference_group", "body_prefill_method", "body_estimated_fields"];
  const BODY_LIMITS = {
    height_mm: [900, 2300, "height"],
    inseam_mm: [450, 1100, "inseam"],
    torso_mm: [350, 850, "torso"],
    arm_mm: [450, 950, "arm"],
    foot_mm: [150, 350, "foot"],
    thigh_mm: [150, 700, "thigh"],
    shank_mm: [150, 700, "shank"],
    shoulder_width_mm: [200, 600, "shoulderWidth"],
  };
  const AVATAR_FIELDS = ["thigh_mm", "shank_mm", "torso_mm", "upper_arm_mm", "forearm_mm"];
  const RIDER_ANSWERS = [...BODY_ANSWERS, "body_provenance", "body_leg_provenance", "body_shoulder_provenance", ...BODY_PREFILL_ANSWERS, ...AVATAR_FIELDS, "posture"];
  // Starting preset and proposed topology; posture is a declared preference, not a default.
  const USE_DEFAULTS = {
    road: ["road", "diamond", null],
    gravel: ["gravel", "diamond", null],
    mtb: ["rigid_mtb", "diamond", null],
    city: ["gravel", "step-through", null],
    minivelo: ["minivelo_406", "diamond", null],
  };
  const BIKE_ANSWER_KEYS = ["use", "road_setup", "name", "wheel_format", "topology", "longtail", "front_cargo", "tandem", ...RIDER_ANSWERS];

  function invalid(message) {
    throw new DemoError(422, message, "wizard_invalid");
  }

  function plainObject(value, label) {
    if (!value || typeof value !== "object" || Array.isArray(value)) invalid(diagnostic("invalidField", {label}));
    return value;
  }

  function checkKeys(value, allowed, label) {
    for (const key of Object.keys(value)) {
      if (!allowed.includes(key)) invalid(diagnostic("unknownField", {label, key}));
    }
  }

  function readName(value) {
    if (value === undefined || value === null) return null;
    if (typeof value !== "string" || value.length > 120) invalid(diagnostic("wizardName"));
    return value.trim() || null;
  }

  function readNumber(value, minimum, maximum, label) {
    if (typeof value !== "number" || !Number.isFinite(value) || value < minimum || value > maximum) {
      invalid(diagnostic("invalidField", {label}));
    }
    return value;
  }

  function stripNulls(value) {
    const result = {};
    for (const [key, item] of Object.entries(value)) {
      if (item !== null && item !== undefined) result[key] = item;
    }
    return result;
  }

  function validateV1Answers(raw) {
    const value = plainObject(raw || {}, diagnostic("wizardSetupAnswers"));
    checkKeys(value, ["preset", "name", "wheel_format", "reach_mm", "stack_mm"], diagnostic("wizardAnswers"));
    const answers = {
      preset: value.preset ?? null,
      name: readName(value.name),
      wheel_format: value.wheel_format ?? null,
      reach_mm: value.reach_mm ?? null,
      stack_mm: value.stack_mm ?? null,
    };
    if (answers.preset !== null && !V1_PRESETS.includes(answers.preset)) invalid(diagnostic("wizardGeometry"));
    if (answers.wheel_format !== null && !V1_WHEEL_FORMATS.includes(answers.wheel_format)) invalid(diagnostic("wizardWheels"));
    if (answers.reach_mm !== null) readNumber(answers.reach_mm, 100, 700, "Reach");
    if (answers.stack_mm !== null) readNumber(answers.stack_mm, 200, 1000, "Stack");
    return answers;
  }

  function validateV1Draft(raw) {
    const draft = plainObject(raw, diagnostic("wizardSetupDraft"));
    checkKeys(draft, ["wizard_version", "step", "answers"], diagnostic("wizardDraftLabel"));
    if (draft.wizard_version !== 1 || !V1_STEPS.includes(draft.step)) invalid(diagnostic("wizardDraft"));
    return { wizard_version: 1, step: draft.step, answers: validateV1Answers(draft.answers) };
  }

  async function resolveV1(values, language) {
    const preset = values.preset || "blank";
    let document = (await execute("project.new", { preset, name: values.name, language })).document;
    const changes = {};
    for (const key of ["reach", "stack"]) {
      const value = values[`${key}_mm`];
      if (value !== null) changes[key] = value;
    }
    if (values.wheel_format in V1_WHEELS) {
      const bsd = V1_WHEELS[values.wheel_format];
      changes.front_bsd = bsd;
      changes.rear_bsd = bsd;
    }
    if (Object.keys(changes).length) {
      document = (await execute("project.geometry", { document, changes })).document;
    }
    if (preset.startsWith("minivelo_") && !(await execute("project.crank_sweep", {document})).passes_minimum)
      invalid(diagnostic("wizardMiniveloClearance"));
    const geometry = document.geometry;
    return {
      document,
      summary: {
        preset,
        name: geometry.name,
        front_bsd_mm: geometry.front_bsd,
        rear_bsd_mm: geometry.rear_bsd,
        reach_mm: geometry.reach,
        stack_mm: geometry.stack,
      },
    };
  }

  async function wizardActionV1(action, draft, answers, move, language) {
    let state;
    if (action === "start") {
      if (draft !== undefined && draft !== null) invalid(diagnostic("wizardNewDraft"));
      state = { wizard_version: 1, step: "preset", answers: validateV1Answers({}) };
    } else {
      state = validateV1Draft(draft);
    }
    let values = state.answers;
    let step = V1_STEPS.indexOf(state.step);
    if (action === "update") {
      if (answers !== undefined && answers !== null) {
        values = validateV1Answers({ ...values, ...plainObject(answers, diagnostic("wizardAnswers")) });
      }
      const delta = { stay: 0, next: 1, back: -1 }[move];
      step = Math.min(V1_STEPS.length - 1, Math.max(0, step + delta));
    }
    if (action === "confirm" && step !== V1_STEPS.length - 1) {
      invalid(diagnostic("wizardReview"));
    }
    const { document, summary } = await resolveV1(values, language);
    const result = {
      draft: { wizard_version: 1, step: V1_STEPS[step], answers: stripNulls(values) },
      summary,
      next_step: step + 1 < V1_STEPS.length ? V1_STEPS[step + 1] : null,
      previous_step: step ? V1_STEPS[step - 1] : null,
    };
    if (action === "confirm") result.document = document;
    return result;
  }

  function validateBikeAnswers(raw) {
    const value = plainObject(raw || {}, diagnostic("wizardSetupAnswers"));
    checkKeys(value, BIKE_ANSWER_KEYS, diagnostic("wizardAnswers"));
    const answers = {
      use: value.use ?? null,
      road_setup: value.road_setup ?? null,
      name: readName(value.name),
      wheel_format: value.wheel_format ?? null,
      topology: value.topology ?? null,
      tandem: value.tandem ?? null,
      front_cargo: value.front_cargo ?? null,
      longtail: value.longtail ?? null,
      posture: value.posture ?? null,
      body_provenance: value.body_provenance ?? null,
      body_leg_provenance: value.body_leg_provenance ?? null,
      body_shoulder_provenance: value.body_shoulder_provenance ?? null,
      body_reference_group: value.body_reference_group ?? null,
      body_prefill_method: value.body_prefill_method ?? null,
      body_estimated_fields: value.body_estimated_fields ?? null,
    };
    for (const key of BODY_FIELDS) answers["body_" + key] = value["body_" + key] ?? null;
    for (const key of AVATAR_FIELDS) answers[key] = value[key] ?? null;

    if (answers.use !== null && !USES.includes(answers.use)) invalid(diagnostic("wizardUse"));
    if (answers.road_setup !== null && (answers.use !== "road" || !["frame", "equipped"].includes(answers.road_setup))) {
      invalid(diagnostic("wizardAnswers"));
    }
    if (answers.topology !== null && !TOPOLOGIES.includes(answers.topology)) invalid(diagnostic("wizardTopology"));
    if (answers.posture !== null && !POSTURES.includes(answers.posture)) invalid(diagnostic("wizardPosture"));
    if (answers.body_provenance !== null && !PROVENANCES.includes(answers.body_provenance)) {
      invalid(diagnostic("wizardBodySource"));
    }
    if ((answers.body_thigh_mm === null) !== (answers.body_shank_mm === null)) invalid(diagnostic("legPair"));
    for (const [source, field] of [["body_leg_provenance", "body_thigh_mm"], ["body_shoulder_provenance", "body_shoulder_width_mm"]]) {
      if (answers[source] !== null && (!PROVENANCES.includes(answers[source]) || answers[field] === null)) invalid(diagnostic("wizardBodySource"));
    }
    const bodyGiven = BODY_FIELDS.map((key) => answers["body_" + key] !== null);
    if (bodyGiven.some(Boolean) && answers.body_provenance === null) {
      invalid(diagnostic("wizardBodyWho"));
    }
    for (const [key, [minimum, maximum, label]] of Object.entries(BODY_LIMITS)) {
      if (answers["body_" + key] !== null) readNumber(answers["body_" + key], minimum, maximum, diagnostic(label));
    }
    if (answers.body_reference_group !== null && !REFERENCE_GROUPS.includes(answers.body_reference_group)) {
      invalid(diagnostic("wizardAnswers"));
    }
    if (answers.body_prefill_method !== null && answers.body_prefill_method !== PREFILL_METHOD) {
      invalid(diagnostic("wizardAnswers"));
    }
    if (answers.body_estimated_fields !== null) {
      if (!Array.isArray(answers.body_estimated_fields)
          || answers.body_estimated_fields.some((f) => !ESTIMATABLE_BODY_FIELDS.includes(f))
          || new Set(answers.body_estimated_fields).size !== answers.body_estimated_fields.length) {
        invalid(diagnostic("wizardAnswers"));
      }
      if (answers.body_estimated_fields.length) {
        if (answers.body_reference_group === null || answers.body_prefill_method !== PREFILL_METHOD || answers.body_height_mm === null) {
          invalid(diagnostic("wizardAnswers"));
        }
        for (const field of answers.body_estimated_fields) {
          if (answers["body_" + field] === null) invalid(diagnostic("wizardAnswers"));
        }
      }
    }
    const avatarGiven = AVATAR_FIELDS.map((key) => answers[key] !== null);
    if (avatarGiven.some(Boolean) && !avatarGiven.every(Boolean)) {
      invalid(diagnostic("wizardAvatar"));
    }
    const avatarLimits = {
      thigh_mm: [100, 800, "thigh"],
      shank_mm: [100, 800, "shank"],
      torso_mm: [120, 950, "avatarTorso"],
      upper_arm_mm: [80, 650, "upperArm"],
      forearm_mm: [80, 650, "forearm"],
    };
    for (const [key, [minimum, maximum, label]] of Object.entries(avatarLimits)) {
      if (answers[key] !== null) readNumber(answers[key], minimum, maximum, diagnostic(label));
    }
    if (answers.wheel_format !== null) {
      if (answers.use !== "minivelo") invalid(diagnostic("wizardMiniveloOnly"));
      if (!["406", "451"].includes(answers.wheel_format)) invalid(diagnostic("wizardMiniveloWheel"));
    }
    if (answers.tandem !== null) {
      if (answers.use !== "tandem") invalid(diagnostic("wizardTandem"));
      plainObject(answers.tandem,"Tandem");
      for (const [key,n] of Object.entries(answers.tandem))
        if (!["boom_x_mm","stoker_seat_length_mm","stoker_seat_angle_deg","stoker_bb_z_mm"].includes(key)||!Number.isFinite(n)) invalid(diagnostic("wizardTandem"));
    }
    if (answers.front_cargo !== null) {
      if (!["long_john","wheel_deck"].includes(answers.use)) invalid(diagnostic("wizardCargo"));
      plainObject(answers.front_cargo,"Cargo");
    }
    if (answers.longtail !== null) {
      if (answers.use !== "longtail") invalid(diagnostic("wizardLongtailOnly"));
      plainObject(answers.longtail, "Longtail");
      for (const value of Object.values(answers.longtail)) {
        if (typeof value !== "number" || !Number.isFinite(value)) invalid(diagnostic("wizardLongtail"));
      }
    }
    const special = USE_DEFAULTS[answers.use || "gravel"][2];
    if (special && RIDER_ANSWERS.some((key) => answers[key] !== null)) {
      invalid(diagnostic("wizardSpecialRider"));
    }
    return answers;
  }

  function bodyProfile(values) {
    const measurements = {};
    for (const key of BODY_FIELDS) {
      if (values["body_" + key] !== null) measurements[key] = values["body_" + key];
    }
    if (!Object.keys(measurements).length) return null;
    const profile = { protocol: BODY_PROTOCOL, provenance: values.body_provenance, ...measurements };
    if (measurements.thigh_mm != null || measurements.shoulder_width_mm != null) profile.protocol = "bikecraft-body-v2";
    if (values.body_leg_provenance) profile.leg_provenance = values.body_leg_provenance;
    if (values.body_shoulder_provenance) profile.shoulder_provenance = values.body_shoulder_provenance;
    if (values.body_reference_group !== null) profile.reference_group = values.body_reference_group;
    if (values.body_prefill_method !== null) profile.prefill_method = values.body_prefill_method;
    if (values.body_estimated_fields?.length) profile.estimated_fields = [...values.body_estimated_fields];
    return profile;
  }

  function validateBikeDraft(raw) {
    const draft = plainObject(raw, diagnostic("wizardSetupDraft"));
    checkKeys(draft, ["wizard_version", "step", "answers"], diagnostic("wizardDraftLabel"));
    if (draft.wizard_version !== 2 || !BIKE_STEPS.includes(draft.step)) invalid(diagnostic("wizardDraft"));
    return { wizard_version: 2, step: draft.step, answers: validateBikeAnswers(draft.answers) };
  }

  function bikeSteps(values) {
    return USE_DEFAULTS[values.use || "gravel"][2] ? ["use", "topology", "review"] : BIKE_STEPS;
  }

  let variantDefinitions=[];
  function topologyChanges(choice) {
    const row=variantDefinitions.find(v=>v.id===choice);
    if(!row) invalid(diagnostic("wizardTopologyChoice"));
    return structuredClone(row.ordinary_topology ?? row.topology);
  }

  async function resolveBike(values, language) {
    const use = values.use || "gravel";
    let [preset, topologyDefault, special] = USE_DEFAULTS[use];
    const familyCatalog = await execute("project.special_frame.catalog", {});
    const selectedFamily = familyCatalog.families.find(f=>f.id===use && f.apply);
    if (selectedFamily) {preset=selectedFamily.base_preset; topologyDefault=selectedFamily.default_variant;}
    const topology = values.topology || topologyDefault;
    const wheel = use === "minivelo" ? values.wheel_format || "406" : null;
    if (wheel) preset = "minivelo_" + wheel;
    const specialCatalog = await execute("project.special_frame.catalog", {});
    const family = specialCatalog.families.find(family => family.id === use && family.apply);
    let document, tandem=null, frontCargo=null, longtail = null;
    if (family) {
      const payload = {family:use, variant:topology};
      if (values.name) payload.name = values.name;
      if (use==="tandem") payload.configuration=values.tandem || {};
      if (family.cargo_presets) payload.configuration=values.front_cargo || {};
      if (use === "longtail") {
        const inputs = values.longtail || {};
        const configKeys = ["deck_front_from_axle_mm", "deck_length_mm", "deck_width_mm", "deck_thickness_mm", "deck_top_from_axle_mm", "min_tire_clearance_mm", "load_height_mm", "load_width_mm"];
        payload.configuration = Object.fromEntries(Object.entries(inputs).filter(([key]) => configKeys.includes(key)));
        payload.geometry = Object.fromEntries(Object.entries(inputs).filter(([key]) => !configKeys.includes(key)));
      }
      const result = await execute("project.special_frame.apply", payload);
      tandem=result.tandem;
      frontCargo=result.front_cargo;
      document=result.document; longtail=result.longtail || null;
    } else {
      document = (await execute("project.new", {preset, name:values.name, language})).document;
      // City shares the base dimensions of Gravel and keeps its own stay geometry.
      if (use === "city") {
        delete document.geometry.seat_stay_drop;
        delete document.evidence.seat_stay_drop;
      }
      const changes = topologyChanges(topology);
      if (changes !== null) document=(await execute("project.geometry", {document, changes:{topology:changes}})).document;
    }
    const equipped = values.road_setup === "equipped";
    if (equipped) {
      for (const operation of ["assembly.front_end", "assembly.seating", "assembly.drivetrain"]) {
        document = (await execute(operation, {document})).document;
      }
    }
    const avatar = values.thigh_mm !== null;
    const body = bodyProfile(values);
    const savesRider = avatar || body !== null || values.posture !== null;
    if (avatar) {
      const measurements = {};
      for (const key of AVATAR_FIELDS) measurements[key.slice(0, -3)] = values[key];
      document = (await execute("project.fit.apply", {
        document,
        scheme: "rider-direct",
        measurements,
        target: "rider_anatomy",
      })).document;
    }
    if (savesRider) {
      const configuration = { ...(document.rider || { avatar_basis: "example" }) };
      delete configuration.body_measurements;
      delete configuration.posture_preference;
      if (body !== null) {
        configuration.body_measurements = body;
        if (!avatar) {
          const anthropometry = await hostModule("rider-anthropometry.js");
          const estimate = anthropometry.estimateAvatarFromBody(body);
          if (Object.keys(estimate.values).length) {
            Object.assign(configuration, estimate.values);
            configuration.avatar_basis = "profile_estimated";
          }
        }
      }
      if (values.posture !== null) configuration.posture_preference = values.posture;
      document = (await execute("assembly.rider", { document, configuration })).document;
    }
    const frame = "assembly_version" in document ? document.frame : document;
    const geometry = frame.geometry;
    const rider = savesRider ? document.rider : null;
    const minivelo = wheel ? await execute("project.crank_sweep", {document}) : null;
    if (minivelo && !minivelo.passes_minimum) invalid(diagnostic("wizardMiniveloClearance"));
    const summary = {
      use,
      preset,
      wheel_format: wheel,
      name: geometry.name,
      topology,
      topology_default: topologyDefault,
      body_measurements: body,
      body_protocol: body?.protocol ?? BODY_PROTOCOL,
      posture_preference: values.posture,
      avatar_basis: rider ? (rider.avatar_basis ?? null) : null,
      avatar: rider ? Object.fromEntries(AVATAR_FIELDS.map((key) => [key, rider[key] ?? null])) : null,
      rider_saved: savesRider,
      document_kind: "assembly_version" in document ? "assembly" : "frame",
      special_study: frontCargo || tandem ? null : special,
      ...(use === "road" ? {road_setup: equipped ? "equipped" : "frame"} : {}),
      ...(tandem ? {tandem:{inputs:tandem.inputs,wheelbase_mm:tandem.wheelbase_mm}} : {}),
      ...(frontCargo ? {front_cargo:{inputs:frontCargo.inputs,wheelbase_mm:frontCargo.wheelbase_mm}} : {}),
      ...(longtail === null ? {} : {longtail}),
      ...(minivelo === null ? {} : {minivelo}),
      reach_mm: geometry.reach,
      stack_mm: geometry.stack,
      front_bsd_mm: geometry.front_bsd,
      rear_bsd_mm: geometry.rear_bsd,
    };
    return { document, summary };
  }

  async function wizardActionV2(action, draft, answers, move, language) {
    const catalog=await execute("project.special_frame.catalog", {});
    variantDefinitions=catalog.variants;
    TOPOLOGIES=catalog.variants.map(v=>v.id);
    USES=["road","gravel","mtb","city","minivelo",...catalog.families.filter(f=>f.apply).map(f=>f.id)];
    for(const f of catalog.families.filter(f=>f.apply)) USE_DEFAULTS[f.id]=[f.base_preset,f.default_variant,f.capabilities.supports_rider?null:(f.study_operation?.split('.')[1] ?? f.id)];
    let state;
    if (action === "start") {
      if (draft !== undefined && draft !== null) invalid(diagnostic("wizardNewDraft"));
      state = { wizard_version: 2, step: "use", answers: validateBikeAnswers({}) };
    } else {
      state = validateBikeDraft(draft);
    }
    let values = state.answers;
    let steps = bikeSteps(values);
    let current = steps.includes(state.step) ? state.step : steps[steps.length - 1];
    if (action === "update") {
      if (answers !== undefined && answers !== null) {
        const patch = plainObject(answers, diagnostic("wizardAnswers"));
        checkKeys(patch, BIKE_ANSWER_KEYS, diagnostic("wizardAnswers"));
        // Validate the patch through the merged values below; merge first so
        // null is an explicit clear, just like the Python contract.
        const merged = { ...values, ...patch };
        if (Object.prototype.hasOwnProperty.call(patch, "use") && merged.use !== "minivelo") merged.wheel_format = null;
        if ("use" in patch && !("road_setup" in patch) && merged.use !== "road") merged.road_setup = null;
        if ("use" in patch && merged.use!=="tandem") merged.tandem=null;
        if ("use" in patch && !("front_cargo" in patch)) merged.front_cargo=null;
        if (Object.prototype.hasOwnProperty.call(patch, "use") && merged.use !== "longtail") merged.longtail = null;
        if (Object.prototype.hasOwnProperty.call(patch, "use") && USE_DEFAULTS[merged.use || "gravel"]?.[2]) {
          for (const key of RIDER_ANSWERS) merged[key] = null;
        }
        values = validateBikeAnswers(merged);
      }
      steps = bikeSteps(values);
      const index = steps.includes(current) ? steps.indexOf(current) : steps.length - 1;
      const delta = { stay: 0, next: 1, back: -1 }[move];
      current = steps[Math.min(steps.length - 1, Math.max(0, index + delta))];
    }
    if (action === "confirm" && current !== "review") {
      invalid(diagnostic("wizardReview"));
    }
    const { document, summary } = await resolveBike(values, language);
    const index = steps.indexOf(current);
    const result = {
      draft: { wizard_version: 2, step: current, answers: stripNulls(values) },
      summary,
      steps: [...steps],
      uses: [...USES],
      unavailable_uses: [...UNAVAILABLE_USES, ...(await execute("project.special_frame.catalog", {})).families.filter(f=>!f.apply).map(f=>f.id)],
      special_frames: await execute("project.special_frame.catalog", {}),
      next_step: index + 1 < steps.length ? steps[index + 1] : null,
      previous_step: index ? steps[index - 1] : null,
    };
    if (action === "confirm") result.document = document;
    return result;
  }

  async function projectWizard(payload) {
    if (!payload || typeof payload !== "object" || Array.isArray(payload)) invalid(diagnostic("wizardRequest"));
    const allowed = ["action", "draft", "answers", "move", "version", "language"];
    for (const key of Object.keys(payload)) if (!allowed.includes(key)) invalid(diagnostic("wizardRequest"));
    const action = payload.action;
    const move = payload.move ?? "stay";
    const version = payload.version ?? 1;
    if (!["start", "resume", "update", "confirm"].includes(action) || !["stay", "next", "back"].includes(move)) {
      invalid(diagnostic("wizardAction"));
    }
    if (action !== "update" && (payload.answers !== undefined && payload.answers !== null || move !== "stay")) {
      invalid(diagnostic("wizardUpdate"));
    }
    if (![1, 2].includes(version) || !Number.isInteger(version)) invalid(diagnostic("wizardVersion"));
    const bike = (action === "start" && version === 2)
      || (action !== "start" && payload.draft && payload.draft.wizard_version === 2);
    const language = payload.language ?? null;
    if (language !== null && !["it", "en", "de", "fr", "es", "pt"].includes(language)) invalid(diagnostic("wizardRequest"));
    return bike
      ? wizardActionV2(action, payload.draft, payload.answers, move, language)
      : wizardActionV1(action, payload.draft, payload.answers, move, language);
  }

  // --- Project archive in this browser ---------------------------------------

  function canonicalJson(value) {
    if (value === null || typeof value !== "object") return JSON.stringify(value);
    if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
    return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonicalJson(value[key])}`).join(",")}}`;
  }

  async function sha256Hex(text) {
    const bytes = new TextEncoder().encode(text);
    const digest = await crypto.subtle.digest("SHA-256", bytes);
    return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
  }

  function archiveRead() {
    let raw;
    try {
      raw = localStorage.getItem(ARCHIVE_KEY);
    } catch {
      throw new DemoError(503, diagnostic("archiveUnavailable"), "archive_unavailable");
    }
    if (!raw) return { next_sequence: 1, entries: [] };
    let state;
    try {
      state = JSON.parse(raw);
    } catch {
      throw new DemoError(503, diagnostic("archiveUnreadable"), "archive_unavailable");
    }
    if (!state || !Number.isInteger(state.next_sequence) || !Array.isArray(state.entries)) {
      throw new DemoError(503, diagnostic("archiveUnreadable"), "archive_unavailable");
    }
    return state;
  }

  function archiveWrite(state) {
    try {
      localStorage.setItem(ARCHIVE_KEY, JSON.stringify(state));
    } catch {
      throw new DemoError(507, diagnostic("archiveStorage"), "archive_full");
    }
  }

  function archiveEntry(row) {
    return {
      revision: row.revision,
      name: row.name,
      archived_at: row.archived_at,
      kind: row.kind,
      note: row.note ?? null,
      changes: row.changes ?? null,
    };
  }

  // Same summary as changed_dimensions in src/bikecraft/project_archive.py:
  // numeric top-level frame geometry fields that differ from the previous
  // revision with the same name (at most twelve, count is the total) and
  // whether anything else differs apart from the evidence of an edit.
  const ARCHIVE_NOTE_MAX = 120;
  const ARCHIVE_CHANGED_FIELDS = 12;
  function archiveGeometry(document) {
    const frame = document.frame !== undefined ? document.frame : document;
    const geometry = frame && typeof frame === "object" ? frame.geometry : undefined;
    return geometry && typeof geometry === "object" && !Array.isArray(geometry) ? geometry : {};
  }
  function archiveScalar(value) {
    return value === null || value === undefined || typeof value === "number";
  }
  function archiveChanges(previousRevision, previous, current) {
    const before = archiveGeometry(previous);
    const after = archiveGeometry(current);
    const fields = [];
    for (const key of [...new Set([...Object.keys(before), ...Object.keys(after)])].sort()) {
      const old = before[key] ?? null;
      const value = after[key] ?? null;
      if (archiveScalar(old) && archiveScalar(value) && old !== value) fields.push({ field: key, before: old, after: value });
    }
    const changed = new Set(fields.map((row) => row.field));
    const rest = (document) => {
      const copy = { ...document };
      delete copy.evidence;
      const trimmed = Object.fromEntries(Object.entries(archiveGeometry(document)).filter(([key]) => !changed.has(key)));
      if (copy.frame && typeof copy.frame === "object") {
        copy.frame = { ...copy.frame, geometry: trimmed };
        delete copy.frame.evidence;
      } else {
        copy.geometry = trimmed;
      }
      return canonicalJson(copy);
    };
    return {
      against: previousRevision,
      fields: fields.slice(0, ARCHIVE_CHANGED_FIELDS),
      count: fields.length,
      other: rest(previous) !== rest(current),
    };
  }
  function archiveNote(note) {
    if (note === undefined || note === null) return null;
    // eslint-disable-next-line no-control-regex
    if (typeof note !== "string" || note.length > ARCHIVE_NOTE_MAX || /[\u0000-\u001f\u007f-\u009f]/.test(note)) {
      throw new DemoError(422, diagnostic("archiveNote"), "archive_invalid");
    }
    return note.trim() || null;
  }

  async function archiveSave(payload) {
    if (!payload || !Object.prototype.hasOwnProperty.call(payload, "document")
        || Object.keys(payload).some((key) => key !== "document" && key !== "note")) {
      throw new DemoError(422, diagnostic("archiveInvalid"), "archive_invalid");
    }
    const note = archiveNote(payload.note);
    if (!payload.document || typeof payload.document !== "object" || Array.isArray(payload.document)) {
      throw new DemoError(422, diagnostic("archiveDocumentType"), "archive_invalid");
    }
    const normalized = (await preview(payload.document, "side")).document;
    const raw = new TextEncoder().encode(canonicalJson(normalized));
    if (raw.length > MAX_DOCUMENT_BYTES) {
      throw new DemoError(422, diagnostic("archiveDocumentSize"), "archive_invalid");
    }
    const revision = await sha256Hex(canonicalJson(normalized));
    const state = archiveRead();
    const existing = state.entries.find((row) => row.revision === revision);
    if (existing) return { entry: archiveEntry(existing), created: false };
    const frame = normalized.frame && typeof normalized.frame === "object" ? normalized.frame : normalized;
    const name = frame?.geometry?.name;
    if (typeof name !== "string" || !name) throw new DemoError(422, diagnostic("archiveDocumentName"), "archive_invalid");
    const kind = "assembly_version" in normalized ? "assembly" : "frame";
    const stored = new TextDecoder().decode(raw);
    const bytes = state.entries.reduce((total, row) => total + new TextEncoder().encode(row.document).length, 0);
    if (state.entries.length >= ARCHIVE_MAX_ENTRIES || bytes + raw.length > ARCHIVE_MAX_BYTES) {
      throw new DemoError(507, diagnostic("archiveFull"), "archive_full");
    }
    const previous = state.entries
      .filter((entry) => entry.name_search === name.toLocaleLowerCase() && entry.kind === kind)
      .sort((left, right) => right.sequence - left.sequence)[0];
    let changes = null;
    if (previous) {
      try {
        changes = archiveChanges(previous.revision, JSON.parse(previous.document), JSON.parse(stored));
      } catch {
        changes = null;
      }
    }
    const row = {
      sequence: state.next_sequence,
      revision,
      name,
      name_search: name.toLocaleLowerCase(),
      kind,
      archived_at: new Date().toISOString(),
      document: stored,
      note,
      changes,
    };
    state.next_sequence += 1;
    state.entries.push(row);
    archiveWrite(state);
    return { entry: archiveEntry(row), created: true };
  }

  function archiveList(payload) {
    for (const key of Object.keys(payload)) {
      if (!["query", "limit", "before"].includes(key)) throw new DemoError(422, diagnostic("archiveInvalid"), "archive_invalid");
    }
    const query = payload.query ?? "";
    const before = payload.before ?? null;
    const limit = payload.limit ?? 20;
    if (typeof query !== "string" || query.length > 120) throw new DemoError(422, diagnostic("archiveQuery"), "archive_invalid");
    if (!Number.isInteger(limit) || limit < 1 || limit > 50) throw new DemoError(422, diagnostic("archiveLimit"), "archive_invalid");
    if (before !== null && (!Number.isInteger(before) || before < 1)) throw new DemoError(422, diagnostic("archivePage"), "archive_invalid");
    const needle = query.trim().toLocaleLowerCase();
    const rows = archiveRead().entries
      .filter((row) => (before === null || row.sequence < before) && row.name_search.includes(needle))
      .sort((left, right) => right.sequence - left.sequence);
    return {
      entries: rows.slice(0, limit).map(archiveEntry),
      next_before: rows.length > limit ? rows[limit - 1].sequence : null,
    };
  }

  function archiveGet(payload) {
    if (Object.keys(payload).length !== 1 || !Object.prototype.hasOwnProperty.call(payload, "revision")) {
      throw new DemoError(422, diagnostic("archiveInvalid"), "archive_invalid");
    }
    const revision = payload.revision;
    if (typeof revision !== "string" || !/^[0-9a-f]{64}$/.test(revision)) {
      throw new DemoError(422, diagnostic("archiveRevision"), "archive_invalid");
    }
    const row = archiveRead().entries.find((entry) => entry.revision === revision);
    if (!row) throw new DemoError(404, diagnostic("archiveMissing"), "archive_missing");
    let document;
    try {
      document = JSON.parse(row.document);
    } catch {
      throw new DemoError(503, diagnostic("archiveUnreadableRevision"), "archive_unavailable");
    }
    return { entry: archiveEntry(row), document };
  }

  // --- Not part of the online edition ----------------------------------------
  // Studio hides these controls (bootstrap capabilities); the answers below
  // are the explicit failure for any caller that still reaches a route.

  const DISABLED = {
    "/api/build": "cadUnavailable",
    "/api/build/start": "cadUnavailable",
    "/api/build/status": "cadUnavailable",
    "/api/build/cancel": "cadUnavailable",
    "/api/build/retry": "cadUnavailable",
    "/api/freecad-build": "cadUnavailable",
    "/api/step-build": "cadUnavailable",
    "/api/beam-build": "cadUnavailable",
    "/api/shared-archive/search": "shareUnavailable",
    "/api/shared-archive/fetch": "shareUnavailable",
    "/api/public-archive/search": "shareUnavailable",
    "/api/public-archive/fetch": "shareUnavailable",
    "/api/public-archive/publish": "shareUnavailable",
    "/api/public-archive/unpublish": "shareUnavailable",
  };

  const labOperations = new Map([
      ["/api/drivetrain-lab/analyze", "drivetrain.lab.analyze"],
      ["/api/drivetrain-lab/export", "drivetrain.lab.export"],
      ["/api/drivetrain-lab/save", "project.drivetrain_lab.save"],
    ]);

  async function handleApi(path, method, headers, input, init) {
    const bootstrap = await config();
    if (path === "/api/project") {
      if (method !== "GET") return failure(404, diagnostic("notFound"), "not_found");
      return jsonResponse(200, bootstrap);
    }
    if (new Headers(headers || {}).get(TOKEN_HEADER) !== bootstrap.token) {
      return failure(403, diagnostic("badSession"), "invalid_session");
    }
    if (DISABLED[path]) {
      if (method !== "POST" && path !== "/api/build/status") return failure(404, diagnostic("notFound"), "not_found");
      return failure(501, diagnostic(DISABLED[path]), "static_unavailable");
    }
    if (method !== "POST") return failure(404, diagnostic("notFound"), "not_found");
    const payload = await requestBody(input, init);
    const labOperation = labOperations.get(path);
    if (labOperation) return jsonResponse(200, await execute(labOperation, payload));
    if (path === "/api/project-wizard") return jsonResponse(200, await projectWizard(payload));
    if (path === "/api/archive/save") return jsonResponse(200, await archiveSave(payload));
    if (path === "/api/archive/list") return jsonResponse(200, archiveList(payload));
    if (path === "/api/archive/get") return jsonResponse(200, archiveGet(payload));
    if (path === "/api/import-csv" || path === "/api/import-bcad") {
      const imports = await hostModule("host-imports.js");
      const imported = path === "/api/import-csv"
        ? await imports.importCsv(payload, execute)
        : await imports.importBcad(payload, execute);
      return jsonResponse(200, { ...(await preview(imported.document, payload.view || "side")), import_report: imported.report });
    }
    if (["/api/tandem-document", "/api/bakfiets-document", "/api/power-unit-document", "/api/beam-document"].includes(path)) {
      const studies = await hostModule("host-studies.js");
      const handler = {
        "/api/tandem-document": studies.tandemDocument,
        "/api/bakfiets-document": studies.bakfietsDocument,
        "/api/power-unit-document": studies.powerUnitDocument,
        "/api/beam-document": studies.beamDocument,
      }[path];
      return jsonResponse(200, await handler(payload, execute));
    }
    if (path === "/api/special-frame-catalog") return jsonResponse(200,await execute("project.special_frame.catalog",payload));
    if (path === "/api/special-frame") {
      const {document}=await execute("project.special_frame.apply",payload);
      return jsonResponse(200,await preview(document,"side"));
    }
    if (path === "/api/new") {
      const preset = payload.preset ?? "blank";
      const name = payload.name ?? null;
      const created = await execute("project.new", { preset, name, language: payload.language ?? null });
      return jsonResponse(200, await preview(created.document, payload.view || "side"));
    }
    if (path === "/api/preview") {
      const result = await execute("project.geometry", {
        document: payload.document,
        changes: payload.changes ?? {},
        wheel_changes: payload.wheel_changes ?? {},
        mode: payload.control_mode,
        values: payload.controls,
        constraints: payload.constraints,
        front_end_changes: payload.front_end_changes ?? {},
        brake_changes: payload.brake_changes ?? {},
      });
      return jsonResponse(200, await preview(result.document, payload.view || "side"));
    }
    if (path === "/api/front-end") {
      const result = await execute("assembly.front_end", { document: payload.document });
      return jsonResponse(200, await preview(result.document, payload.view || "side"));
    }
    return failure(404, diagnostic("notFound"), "not_found");
  }

  window.fetch = async (input, init = {}) => {
    const path = requestPath(input);
    if (!path.startsWith("/api/")) return nativeFetch(input, init);
    try {
      return await handleApi(path, (init.method || "GET").toUpperCase(), init.headers, input, init);
    } catch (error) {
      // DemoError and the errors of the host modules carry an HTTP-like status.
      if (Number.isInteger(error?.status)) return failure(error.status, error.message, error.code, error.reason, error.errors);
      return failure(500, diagnostic("error"), "static_error");
    }
  };

  // Studio's core client asks for the absolute /core-worker.js. Resolve the
  // same file next to the adapter in this build's runtime directory.
  function StaticDemoWorker(url, options) {
    const text = String(url);
    if (text === "/core-worker.js" || text.endsWith("/core-worker.js")) {
      url = new URL("core-worker.js", runtimeBase).href;
    }
    return new NativeWorker(url, options);
  }
  StaticDemoWorker.prototype = NativeWorker.prototype;
  Object.setPrototypeOf(StaticDemoWorker, NativeWorker);
  window.Worker = StaticDemoWorker;

  // One compact, dismissible note states what this edition keeps local and
  // what it leaves to the self-hosted edition. It follows Studio's
  // language and stores nothing: closing it lasts for this page view.
  const NOTE = {
    it: ["Calcolo e progetti restano in questo browser: salva il JSON per conservarli. Per il 3D e il CAD, apri il JSON nell’edizione self-hosted. Genera il telaio e scegli «Apri in SolidCraft web».", "Privacy e dati locali", "Chiudi questa nota"],
    en: ["Calculation and projects stay in this browser: save the JSON to keep them. For 3D and CAD, open the JSON in the self-hosted edition. Generate the frame and choose “Open in SolidCraft web”.", "Privacy and local data", "Close this note"],
    fr: ["Le calcul et les projets restent dans ce navigateur : enregistrez le JSON pour les conserver. Pour la 3D et la CAO, ouvrez le JSON dans l’édition auto-hébergée. Générez le cadre et choisissez « Ouvrir dans SolidCraft web ».", "Confidentialité et données locales", "Fermer cette note"],
    de: ["Berechnung und Projekte bleiben in diesem Browser: Speichern Sie die JSON-Datei, um sie zu behalten. Für 3D und CAD öffnen Sie die JSON-Datei in der selbst gehosteten Edition. Erzeugen Sie den Rahmen und wählen Sie „In SolidCraft web öffnen“.", "Datenschutz und lokale Daten", "Diesen Hinweis schließen"],
    es: ["El cálculo y los proyectos permanecen en este navegador: guarda el JSON para conservarlos. Para 3D y CAD, abre el JSON en la edición autoalojada. Genera el cuadro y elige «Abrir en SolidCraft web».", "Privacidad y datos locales", "Cerrar esta nota"],
    pt: ["O cálculo e os projetos ficam neste navegador: guarde o JSON para os conservar. Para 3D e CAD, abra o JSON na edição auto-hospedada. Gere o quadro e escolha «Abrir no SolidCraft web».", "Privacidade e dados locais", "Fechar esta nota"],
  };

  function installBanner() {
    const catalogContact = document.getElementById("catalog-privacy-contact");
    catalogContact.href = new URL("privacy.html#controller", document.baseURI).href;
    catalogContact.parentElement.hidden = false;
    if (document.getElementById("static-demo-banner")) return;
    const banner = document.createElement("aside");
    banner.id = "static-demo-banner";
    banner.className = "static-demo-banner";
    banner.setAttribute("role", "note");
    const title = document.createElement("strong");
    title.textContent = "BikeCraft online";
    const detail = document.createElement("span");
    const privacy = document.createElement("a");
    privacy.href = new URL("privacy.html", document.baseURI).href;
    const close = document.createElement("button");
    close.type = "button";
    close.className = "static-demo-banner-close";
    close.textContent = "\u00d7";
    close.addEventListener("click", () => {
      observer.disconnect();
      banner.remove();
    });
    const translate = () => {
      const lang = language();
      const [text, privacyLabel, closeLabel] = NOTE[lang];
      banner.lang = lang;
      detail.textContent = text;
      privacy.textContent = privacyLabel;
      close.setAttribute("aria-label", closeLabel);
      close.title = closeLabel;
    };
    const observer = new MutationObserver(translate);
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
    translate();
    banner.append(close, title, detail, document.createElement("br"), privacy);
    document.querySelector("#studio > main").before(banner);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", installBanner, { once: true });
  } else {
    installBanner();
  }
})();
