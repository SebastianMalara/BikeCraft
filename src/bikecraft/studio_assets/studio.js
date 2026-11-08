import {CoreClient, CoreUnavailableError} from "./core-client.js";
import {bindComponentLibrary} from "./component-library.js";
import {bindDriveSizing} from "./drive-sizing.js";
import {bindRearDerailleur} from "./rear-derailleur.js";
import {bindFrontDerailleur} from "./front-derailleur.js";
import {bindPedalFit} from "./pedal-fit.js";
import {bindBrakes} from "./brakes.js";
import {bindCargo} from "./cargo.js";
import {bindCables} from "./cables.js";
import {bindRack} from "./rack.js";
import {bindPump} from "./pump.js";
import {bindFenders} from "./fenders.js";
import {bindAccessories} from "./accessories.js";
import {bindRider} from "./rider.js";
import {bindFit} from "./fit.js";
import {bindUci} from "./uci.js";
import {bindLean} from "./lean.js";
import {bindPowerUnit} from "./power-unit.js";
import {bindTandem} from "./tandem.js";
import {bindBakfiets} from "./bakfiets.js";
import {bindSteering} from "./steering.js";
import {bindForkTravel} from "./fork-travel.js";
import {bindMiterCnc} from "./miter-cnc.js";
import {bindWorkshop} from "./workshop.js";
import {bindConstructionExport} from "./construction-export.js";
import {bindDrawingComparison} from "./drawing-comparison.js";
import {bindDrawingParts} from "./drawing-parts.js";
import {bindDrawingView} from "./drawing-view.js";
import {bindDrawingExport} from "./drawing-export.js";
import {bindPreferences} from "./preferences.js";
import {bindDrawingSheet} from "./drawing-sheet.js";
import {bindAnnotations} from "./annotations.js";
import {bindRearTriangle} from "./rear-triangle.js";
import {bindSeatSleeve} from "./seat-sleeve.js";
import {bindProjectArchive} from "./project-archive.js";
import {bindProjectTemplates} from "./project-templates.js";
import {bindFrameAppearance} from "./frame-appearance.js";
import {bindFrameTopology} from "./frame-topology.js";
import {bindMassSupport} from "./mass-support.js";

const $ = (selector) => document.querySelector(selector);
const drawing = $("#drawing");
const drawingView = bindDrawingView(drawing, $("#drawing-view-tools"));
const fields = $("#fields");
const preferences = bindPreferences({
  entry: $("#open-preferences"), dialog: $("#preferences-dialog"), drawing, download,
  onChange: values => drawingParts.setDefaultGrid(values.canvas_grid),
});
const onExportCoreError = error => { if (error instanceof CoreUnavailableError) coreFailed(error); };
let drawingRequestPending = false;
async function drawingRequest(operation, payload) {
  if (drawingRequestPending) throw new Error("Un’altra operazione sul disegno è in preparazione. Riprova tra poco.");
  drawingRequestPending = true;
  try {
    return await core.request(++revision, {operation, payload});
  } finally {
    drawingRequestPending = false;
  }
}
const makeRaster = (svg, settings) => drawingRequest("studio.raster", {svg, settings});
const drawingExport = bindDrawingExport({
  entry: $("#open-drawing-export"), dialog: $("#drawing-export-dialog"),
  download, makeRaster, current: currentDrawingExport, onCoreError: onExportCoreError,
  makeDxf: (document, view) => drawingRequest("studio.dxf", {document, view}),
});
bindConstructionExport({
  dialog: $("#drawing-export-dialog"), current: () => documentState, download,
  request: drawingRequest,
  onCoreError: onExportCoreError,
});
const drawingComparison = bindDrawingComparison({
  entry: $("#open-comparison"), dialog: $("#comparison-dialog"), current: () => documentState,
  request: drawingRequest, download, onCoreError: onExportCoreError,
});
const drawingSheet = bindDrawingSheet({
  entry: $("#open-sheet"), dialog: $("#sheet-dialog"), download, defaults: preferences.current,
  current: () => ({document: documentState, view: renderedView, name: lastResult.effective_geometry.name}),
  render: (document, view, settings) => core.request(++revision, {
    operation: "studio.sheet", view, payload: {document, settings},
  }),
  makePdf: pages => core.request(++revision, {operation: "studio.pdf", payload: {pages}}),
  makeBatch: (entries, format) => core.request(++revision, {operation: "studio.batch", payload: {entries, format}}),
  makeRaster, onCoreError: onExportCoreError,
});
const drawingAnnotations = bindAnnotations({
  entry: $("#open-annotations"), dialog: $("#annotation-dialog"), board: drawing,
  getResult: () => lastResult,
  commit: (annotations, success, failure) => commitProjectEdit(
    "project.annotations", {annotations}, "Quote e note aggiornate.", success, failure),
});
const nameInput = $("#field-name");
const newDialog = $("#new-project");
const newForm = $("#new-project-form");
const newName = $("#new-name");
const newPreset = $("#new-preset");
const presetCopy = {
  blank: ["Personalizzato", "Una base neutra da adattare al tuo telaio."],
  road: ["Strada", "Geometria indicativa per un telaio da strada con forcella rigida."],
  gravel: ["Gravel", "Geometria indicativa per pneumatici più larghi."],
  rigid_mtb: ["MTB rigida", "Geometria indicativa da mountain bike con forcella rigida."],
};
const groups = [
  ["Posizione", [["reach", "Reach"], ["stack", "Stack"], ["handlebar_x", "Manubrio dal BB · X"], ["handlebar_z", "Manubrio dal BB · Z"], ["bb_to_handlebar", "Distanza BB–manubrio"], ["saddle_to_handlebar", "Distanza sella–manubrio"], ["bb_to_hands", "Distanza BB–mani"], ["bb_to_hands_angle", "Angolo BB–mani"], ["effective_top_tube", "Orizzontale effettivo"], ["top_tube_angle", "Inclinazione orizzontale"], ["front_center", "Avancentro orizzontale"], ["head_angle", "Angolo sterzo"], ["head_length", "Tubo sterzo"], ["seat_angle", "Angolo sella (corda)"], ["seat_length", "Lunghezza piantone"]]],
  ["Carro e movimento", [["chainstay", "Carro diretto"], ["rear_horizontal", "Carro orizzontale"], ["rear_wheel_gap", "Distanza ruota–piantone"], ["rear_axle_to_seat_tube", "Asse posteriore–piantone"], ["bb_drop", "BB drop"], ["bb_height", "Altezza BB da terra"], ["pedal_axle_height", "Altezza minima asse pedale"], ["rear_old", "Battuta mozzo (OLD)"], ["rear_tire_width", "Larghezza gomma"], ["bb_width", "Larghezza BB"], ["bb_bore", "Foro BB"], ["bb_od", "Ø esterno BB"], ["chainstay_layout", "Tipo di carro"]]],
  ["Piantone", [["seat_bend_height", "Altezza piega"], ["seat_bend_offset", "Offset piega"], ["seat_od", "Ø esterno"], ["seat_wall", "Parete"]]],
  ["Ruote e forcella", [["front_bsd", "BSD anteriore"], ["rear_bsd", "BSD posteriore"], ["front_tire_height", "Gomma ant. (h)"], ["rear_tire_height", "Gomma post. (h)"], ["fork_length", "Asse-corona"], ["fork_offset", "Offset forcella"], ["lower_headset_stack", "Stack serie sterzo inferiore"]]],
  ["Sterzo e giunzioni", [["head_od", "Ø esterno alla base"], ["head_id", "Ø foro interno"], ["head_upper_od", "Ø esterno in sommità"], ["top_joint_inset", "Arretramento giunzione alta"], ["down_joint_inset", "Arretramento giunzione bassa"], ["seat_joint_inset", "Risalto del piantone"]]],
  ["Catalogo tubi", [["top_tube", "Orizzontale"], ["down_tube", "Obliquo"]]],
];
const fieldLabels = new Map(groups.flatMap(([, entries]) => entries));
const angleFields = new Set(["head_angle", "seat_angle", "top_tube_angle", "bb_to_hands_angle"]);
const rearGapKey = "rear_wheel_gap";
const axleSeatKey = "rear_axle_to_seat_tube";
const axleSeatModes = new Map([["rear_axle_seat_direct", "chainstay"], ["rear_axle_seat_horizontal", "rear_horizontal"]]);
const pedalHeightKey = "pedal_axle_height";
const handlebarMode = "handlebar_xy";
const barDistancesMode = "handlebar_distances";
const handMode = "hand_polar";
const handFields = new Set(["bb_to_hands", "bb_to_hands_angle"]);
const barDistanceFields = new Set(["bb_to_handlebar", "saddle_to_handlebar"]);
const handlebarFields = new Map([["handlebar_x", "reach"], ["handlebar_z", "stack"]]);
const rearControlFields = new Set(["chainstay", "rear_horizontal", rearGapKey, axleSeatKey, "bb_drop", "bb_height", pedalHeightKey]);
const derivedFields = new Set(["effective_top_tube", "top_tube_angle", "front_center", "rear_horizontal", rearGapKey, axleSeatKey, "bb_height", pedalHeightKey, ...handlebarFields.keys(), ...barDistanceFields, ...handFields]);
const pairedFields = new Set(["reach", "stack", "chainstay", "bb_drop", ...derivedFields]);
const modeOptions = {
  reach_stack: ["Reach + stack", ["reach", "stack"], "Coordinate orizzontale e verticale dal BB alla sommità dello sterzo."],
  effective_top_tube_stack: ["Orizzontale effettivo + stack", ["effective_top_tube", "stack"], "L’orizzontale effettivo va dalla sommità dello sterzo alla proiezione della corda del piantone."],
  effective_top_tube_angle: ["Orizzontale effettivo + inclinazione", ["effective_top_tube", "top_tube_angle"], "L’inclinazione segue la linea fra i due giunti del tubo orizzontale."],
  front_center_head_length: ["Avancentro + lunghezza sterzo", ["front_center", "head_length"], "Distanza orizzontale dal BB all’asse anteriore nelle coordinate del telaio, a stack fisso."],
  [handlebarMode]: ["Manubrio dal BB", [...handlebarFields.keys()], "Centro del morsetto rispetto al BB, in avanti (X) e in alto (Z) nel telaio. Reach e stack si adattano quando cambi attacco o spessori."],
  [barDistancesMode]: ["Distanze sella e BB", [...barDistanceFields], "Distanze dirette dal BB e dal riferimento della sella estesa al centro del morsetto manubrio."],
  [handMode]: ["Posizione mani dal BB", [...handFields], "Distanza e angolo dal BB al punto di presa in vista laterale. L’angolo parte dall’asse del telaio rivolto in avanti."],
};
const defaultConstraints = {mode: "reach_stack", rear_mode: "chainstay", bb_mode: "bb_drop", locked_fields: [], frame_locked: false};
let documentState, token, drag, geometryControls, lastResult, coreResources, retryCoreAction;
let constraints = defaultConstraints;
let view = preferences.current().start_view;
let renderedView = view;
let revision = 0;
let timer;
let replacing = false;
let dirty = false;
let lastValidDirty = false;
let documentKey, savedDocumentKey, projectKey;
const undoHistory = [];
const redoHistory = [];
const historyLimit = 50;
const undoEdit = $("#undo-edit");
const redoEdit = $("#redo-edit");
let buildJob, completedBuild, buildTimer, buildError;
let unavailableUpdateSource;
let buildRequestInFlight = false;
let buildPollGeneration = 0;
let documentFingerprint, projectFingerprint;
let projectGeneration = 0;
let reuseLoadedProjectSource = true;
let restoredBuilds = false;
const buildStorageKey = "bikecraft:studio-builds:v1";
const buildOptions = $("#build-options");
let previewState = "loading";
let coreState = "loading";
const retryCore = $("#retry-core");
const core = new CoreClient((error) => {
  // If an edit is debouncing, its request will pick up the failure.
  if (coreState === "ready" && previewState !== "pending") coreFailed(error);
});
const inputs = new Map();
const displayedGeometryValues = new Map();
const lockButtons = new Map();
const modeSelectors = new Map();
const tubeFields = new Set(["top_tube", "down_tube"]);
const wheelDriven = new Set(["front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "rear_tire_width"]);
const frameLockExceptions = new Set([...wheelDriven, "fork_length", "fork_offset", "lower_headset_stack"]);

function studioIcon(name) {
  const namespace = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(namespace, "svg");
  svg.classList.add("icon");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("focusable", "false");
  const use = document.createElementNS(namespace, "use");
  use.setAttribute("href", "#icon-" + name);
  svg.append(use);
  return svg;
}

// Native disclosures keep keyboard operation and expanded state in the browser.
// Opening a group never replaces controls or changes the project document.
const inspectorPanels = new Map();
function disclosure(id, title, hint, icon, open = false) {
  const panel = document.createElement("details");
  panel.id = id;
  panel.className = "inspector-section";
  panel.name = "inspector";
  panel.open = open;
  const summary = document.createElement("summary");
  const label = document.createElement("span");
  label.textContent = title;
  const description = document.createElement("small");
  description.textContent = hint;
  label.append(description);
  summary.append(studioIcon(icon), label);
  const content = document.createElement("div");
  content.className = "section-content";
  panel.append(summary, content);
  fields.append(panel);
  inspectorPanels.set(id, {panel, content, summary});
  return content;
}
const geometryPanel = disclosure("panel-geometry", "Geometria telaio", "Posizione, carro e altezza del movimento", "geometry", true);
const tubesPanel = disclosure("panel-tubes", "Tubi e costruzione", "Catalogo, piantone, giunzioni e movimento", "tubes");
const wheelsPanel = disclosure("panel-wheels", "Ruote", "Pneumatici, cerchi e mozzi", "wheel");
const cockpitPanel = disclosure("panel-cockpit", "Forcella e cockpit", "Forcella, serie sterzo, attacco e manubrio", "cockpit");
const steeringEntry = document.createElement("button");
steeringEntry.id = "open-steering";
steeringEntry.type = "button";
steeringEntry.textContent = "Studia la sterzata";
steeringEntry.disabled = true;
cockpitPanel.append(steeringEntry);
const steering = bindSteering({
  entry: steeringEntry,
  dialog: $("#steering-dialog"),
  currentDocument: () => documentState,
  requestAnimation: drawingRequest,
  download, onCoreError: onExportCoreError,
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation: "project.steering", payload, resultOnly: true});
    } catch (error) {
      if (error instanceof CoreUnavailableError) coreFailed(error);
      throw error;
    }
  },
  openShoes: () => {
    openInspector("panel-drivetrain");
    if (documentState.drivetrain) selectDrivetrain("pedals", true);
    else attachDrivetrain.focus();
  },
});
const bakfietsEntry = document.createElement("details");
bakfietsEntry.className = "advanced-controls";
bakfietsEntry.innerHTML = '<summary>Cargo a passo lungo</summary><button type="button" id="open-bakfiets" disabled>Studia lo sterzo remoto</button>';
cockpitPanel.append(bakfietsEntry);
const bakfiets = bindBakfiets({
  entry: $("#open-bakfiets"), dialog: $("#bakfiets-dialog"), currentDocument: () => documentState, download,
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation: "project.bakfiets", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
});
const tandemEntry = document.createElement("details");
tandemEntry.className = "advanced-controls";
tandemEntry.innerHTML = '<summary>Tandem</summary><button type="button" id="open-tandem" disabled>Studia due postazioni</button>';
cockpitPanel.append(tandemEntry);
const tandem = bindTandem({
  entry: $("#open-tandem"), dialog: $("#tandem-dialog"), currentDocument: () => documentState, download,
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation:"project.tandem", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
});
const powerUnitEntry = document.createElement("details");
powerUnitEntry.className = "advanced-controls";
powerUnitEntry.innerHTML = '<summary>Motore e gearbox</summary><button type="button" id="open-power-unit" disabled>Studia gruppo e batteria</button>';
cockpitPanel.append(powerUnitEntry);
const powerUnit = bindPowerUnit({
  entry: $("#open-power-unit"), dialog: $("#power-unit-dialog"), currentDocument: () => documentState, download,
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation:"project.power_unit", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
});
const rider = bindRider({
  entry: $("#open-rider"), dialog: $("#rider-dialog"), current: () => documentState, download,
  request: async payload => {
    try {
      return await core.request(++revision, {operation:"project.rider", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
  requestAnimation: async (operation, payload) => {
    try {
      return await core.request(++revision, {operation, payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
  save: (configuration, onError) => commitProjectEdit(
    "assembly.rider", {configuration}, "Impostazioni del manichino aggiornate.", undefined, onError),
});
const fit = bindFit({
  entry: $("#open-fit"), dialog: $("#fit-dialog"), current: () => documentState, download,
  request: async payload => {
    try {
      return await core.request(++revision, {operation:"project.fit", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
  apply: (payload, onError) => commitProjectEdit(
    "project.fit.apply", payload, "Quota fit applicata al progetto.", undefined, onError),
});
const uci = bindUci({
  entry: $("#open-uci"), dialog: $("#uci-dialog"), current: () => documentState, download,
  request: async payload => {
    try {
      return await core.request(++revision, {operation:"project.uci", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
});
const lean = bindLean({
  entry: $("#open-lean"),
  dialog: $("#lean-dialog"),
  currentDocument: () => documentState,
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation: "project.lean", payload, resultOnly: true});
    } catch (error) {
      if (error instanceof CoreUnavailableError) coreFailed(error);
      throw error;
    }
  },
  openDrivetrain: () => {
    openInspector("panel-drivetrain");
    attachDrivetrain.focus();
  },
});
const seatingInspector = disclosure("panel-seating", "Sella", "Posizione, reggisella e inserimento", "saddle");
const drivetrainInspector = disclosure("panel-drivetrain", "Trasmissione", "Guarnitura, rapporti e freni", "drivetrain");
const massInspector = disclosure("panel-mass", "Masse e carichi", "Distinta, baricentri e appoggi", "mass");
const projectPanel = disclosure("panel-project", "Progetto", "Nome del progetto", "file");
projectPanel.append($("label[for='field-name']"), nameInput, $("#component-library-entry"));
projectPanel.append($("#open-frame-appearance"), $("#open-project-templates"), $("#open-project-archive"));
const projectArchive = bindProjectArchive({
  entry: $("#open-project-archive"), dialog: $("#project-archive-dialog"),
  current: () => documentState,
  request: (action, payload) => api("/api/archive/" + action, payload),
  saved: document => {
    if (document !== documentState) return;
    savedDocumentKey = documentKey;
    syncDocumentDirty();
    syncControls();
    status("Revisione archiviata.");
  },
  openRevision: async (revision, reportError) => {
    if (dirty && !window.confirm("Scartare le modifiche e aprire la revisione archiviata?")) return;
    await replaceProject(async (view, ticket) => {
      const {document} = await api("/api/archive/get", {revision});
      return core.request(ticket, {payload: {document}, view: viewForProject(view, document)});
    }, {unsaved: false, message: "Revisione aperta dall’archivio.", dialog: projectArchive.dialog, reportError});
    if (coreState === "ready" && !projectArchive.dialog.open) $("#panel-geometry > summary").focus();
  },
  download,
});
const projectTemplates = bindProjectTemplates({
  entry: $("#open-project-templates"), dialog: $("#project-templates-dialog"),
  isAssembly: () => Boolean(documentState?.assembly_version),
  extract: async (kind) => {
    if (kind === "visibility" || kind === "sheet") {
      const settings = kind === "visibility" ? drawingParts : drawingSheet;
      return {template: {template_version: 1, kind, data: settings.snapshot()}};
    }
    try {
      return await core.request(++revision, {operation: "project.template.extract",
        payload: {document: documentState, kind}, resultOnly: true});
    } catch (error) {
      if (error instanceof CoreUnavailableError) coreFailed(error);
      throw error;
    }
  },
  apply: (template, success, failure) => {
    if (template.kind !== "visibility" && template.kind !== "sheet") {
      return commitProjectEdit("project.template.apply", {template}, "Template applicato.", success, failure);
    }
    try {
      const settings = template.kind === "visibility" ? drawingParts : drawingSheet;
      settings.restore(template.data);
    } catch (error) {
      failure(error);
      return;
    }
    success();
    status(template.kind === "visibility" ? "Template di visibilità applicato." : "Template applicato a Tavola in scala.");
  },
  download,
});
const frameAppearance = bindFrameAppearance({
  entry: $("#open-frame-appearance"), dialog: $("#appearance-dialog"),
  current: () => (documentState?.frame ?? documentState)?.appearance,
  apply: (appearance, success, failure) => commitProjectEdit(
    "project.appearance", {appearance}, "Livrea aggiornata.", success, failure),
});
const componentLibrary = bindComponentLibrary({
  currentDocument: () => documentState,
  request: async (operation, payload) => {
    try {
      return await core.request(++revision, {operation, payload, resultOnly: true});
    } catch (error) {
      if (error instanceof CoreUnavailableError) coreFailed(error);
      throw error;
    }
  },
  applyDocument: (document, onSuccess, onError) =>
    commitProjectEdit(undefined, {document}, "Parte applicata al progetto.", onSuccess, onError),
  download,
});
const frameTopology = bindFrameTopology({
  entry: $("#open-topology"),
  dialog: $("#topology-dialog"),
  current: () => lastResult?.effective_geometry.topology,
  apply: (topology, success, failure) => commitProjectEdit(
    "project.geometry", {changes: {topology}}, "Topologia aggiornata.", success, failure),
  reveal: () => {
    openInspector("panel-tubes");
    $("#topology-details").open = true;
  },
});
let rearContext = false;
const rearTriangle = bindRearTriangle({
  drawing,
  currentDocument: () => documentState,
  currentConstraints: () => constraints,
  seed: async (document, retry) => {
    try {
      return await core.request(++revision, {operation: "project.rear_triangle", view, payload: {document}});
    } catch (error) {
      if (error instanceof CoreUnavailableError) coreFailed(error, retry);
      throw error;
    }
  },
  apply: (configuration, existing, onSuccess, onError) => commitProjectEdit(
    existing ? "project.geometry" : "project.rear_triangle",
    existing ? {changes: {rear_triangle: configuration}} : {configuration},
    "Carro aggiornato.", onSuccess, onError,
  ),
  reveal: revealControl,
  cancel: () => status("Configurazione del carro invariata."),
  active: () => rearContext,
  activate: () => {
    rearContext = true;
    syncTubeInspector();
  },
  refresh: syncControls,
  formatError: geometryErrorMessage,
});
const seatSleeve = bindSeatSleeve({
  commit: (key, sleeve, success, error) => commitProjectEdit("project.geometry",
    {changes: {[key]: sleeve}}, "Manicotto del piantone aggiornato.", success, error),
});
tubesPanel.append($("#rear-triangle-panel"));
inspectorPanels.get("panel-tubes").panel.addEventListener("toggle", rearTriangle.syncSelection);

function revealControl(control, focus = false) {
  if (!control) return;
  // Reveal outer panels first; an input may also belong to a component selector.
  const panels = [];
  for (let parent = control.parentElement; parent; parent = parent.parentElement) {
    if (parent.tagName === "DETAILS") panels.unshift(parent);
  }
  for (const panel of panels) panel.open = true;
  const component = control.closest("[data-front-end-details]");
  if (component) selectComponent(component.dataset.frontEndDetails);
  const wheel = control.closest("[data-wheel-details]");
  if (wheel) { selectedWheel = wheel.dataset.wheelDetails; applyWheelView(); }
  const seating = control.closest("[data-seating-details]");
  if (seating) selectSeatingComponent(seating.dataset.seatingDetails);
  const part = control.closest("[data-drivetrain-part]");
  if (part) selectDrivetrain(part.dataset.drivetrainPart);
  if (focus) control.focus();
}
function openInspector(id) {
  inspectorPanels.get(id).panel.open = true;
}

const accessoryPanel = $("#accessories-panel");
tubesPanel.append(accessoryPanel);
const accessories = bindAccessories({
  panel: accessoryPanel,
  dialog: $("#accessory-dialog"),
  apply: (mounts, onSuccess, onError) => commitProjectEdit(
    "assembly.accessories", {mounts}, "Attacchi aggiornati.", onSuccess, onError),
});

const fenders = bindFenders({
  panel: accessoryPanel,
  dialog: $("#fender-dialog"),
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.fenders", {changes}, "Parafanghi aggiornati.", onSuccess, onError),
});

const pump = bindPump({
  panel: accessoryPanel,
  dialog: $("#pump-dialog"),
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.pump", {changes}, "Pompa aggiornata.", onSuccess, onError),
});

const cargo = bindCargo({
  panel: $("#cargo-panel"),
  dialogs: {frame_bag: $("#frame-bag-dialog"), rack_load: $("#rack-load-dialog")},
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.cargo", {changes}, "Borse e carichi aggiornati.", onSuccess, onError),
});

const cables = bindCables({
  panel: $("#cable-panel"),
  guideDialog: $("#cable-guide-dialog"),
  routeDialog: $("#cable-route-dialog"),
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.cables", {changes}, "Passaggi cavi aggiornati.", onSuccess, onError),
});

const rack = bindRack({
  panel: accessoryPanel,
  dialog: $("#rack-dialog"),
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.rack", {changes}, "Portapacchi aggiornato.", onSuccess, onError),
});

const frontEndPanel = $("#front-end-panel");
steeringEntry.before(frontEndPanel);
const seatingPanel = $("#seating-panel");
seatingInspector.append(seatingPanel);
const seatingDetails = $("#seating-details");
const attachSeating = $("#attach-seating");
const seatingInputs = new Map();
const seatingPosition = $("#seating-position");
const seatingPositionMode = $("#seating-position-mode");
const seatingPositionTargets = {
  height_mm: $("#seating-position-height"),
  x_mm: $("#seating-position-x"),
  z_mm: $("#seating-position-z"),
};
const seatingReferenceDefaults = {saddle_reference_offset_x_mm: 0, saddle_reference_offset_z_mm: 0};
let selectedSeating = "post";
let lastDropperSettings;
const drivetrainPanel = $("#drivetrain-panel");
drivetrainInspector.append(drivetrainPanel);
const brakes = bindBrakes(drivetrainInspector, (side, changes) => {
  brakes.setError();
  commitProjectEdit("assembly.brakes", {changes: {[side]: changes}},
    changes === null ? "Freno rimosso." : Object.hasOwn(changes, "bridge_mount") ? "Montaggio del freno aggiornato." : "Freno aggiunto.",
    undefined, (error) => brakes.setError(error.message));
});
const drivetrainDetails = $("#drivetrain-details");
const rearDerailleur = bindRearDerailleur($("#drivetrain-rear-derailleur"));
const frontDerailleur = bindFrontDerailleur($("#drivetrain-front-derailleur"));
const pedalFit = bindPedalFit($("#drivetrain-pedals"));
const driveSizing = bindDriveSizing(drivetrainDetails, $("#drivetrain-advanced"));
const attachDrivetrain = $("#attach-drivetrain");
const drivetrainInputs = new Map();
let selectedDrivetrain = "crankset";
const massPanel = $("#mass-panel");
massInspector.append(massPanel);
const massEditor = $("#mass-editor");
const massSupport = bindMassSupport({
  entry: $("#open-mass-support"), status: $("#mass-support-status"), dialog: $("#mass-support-editor"),
  apply: (ground_uncertainty, success, failure) => commitMassChanges({ground_uncertainty},
    ground_uncertainty ? "Tolleranze degli appoggi applicate." : "Tolleranze degli appoggi rimosse.",
    success, failure),
});
const tubeEditor = $("#tube-editor");
const tubeEditorForm = $("#tube-editor-form");
const tubeMember = $("#tube-member");
const tubeKind = $("#tube-kind");
const tubeEditButton = $("#edit-tube");
const tubeSection = $("#tube-section-inspector");
const tubeSectionStation = $("#tube-section-station");
const tubeSectionPositions = new Map();
const tubeKinds = {round: "Circolare", oval: "Ovale", rectangular: "Rettangolare", aero: "Aero di studio"};
let tubeEditRole;
tubesPanel.append($("#tube-profiles"), $("#miter-entry"), $("#workshop-entry"));
const workshop = bindWorkshop({
  entry: $("#open-workshop"), dialog: $("#workshop-dialog"),
  document: () => documentState,
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation:"frame.workshop", payload, resultOnly:true});
    } catch (error) {
      if (error instanceof CoreUnavailableError) coreFailed(error);
      throw error;
    }
  },
  download: (csv, filename) => download(csv, "text/csv;charset=utf-8", filename),
});
const miterCnc = bindMiterCnc({
  entry: $("#open-miter-cnc"), dialog: $("#miter-cnc-dialog"), current: () => documentState, download,
  rearTriangle: () => lastResult?.rear_triangle,
  request: async payload => {
    try {
      return await core.request(++revision, {operation:"frame.miter_cnc", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
});
const miterEntry = $("#open-miter");
const miterDialog = $("#miter-dialog");
const miterJoint = $("#miter-joint");
const miterButton = $("#compute-miter");
const miterHeadOptions = $("#miter-head-options");
const miterRearJoints = $("#miter-rear-joints");
const miterBridgeJoints = $("#miter-bridge-joints");
const isBridgeMiter = () => miterBridgeJoints.contains(miterJoint.selectedOptions[0]);
const isCurvedBridgeMiter = () => miterJoint.selectedOptions[0]?.hasAttribute("data-curved");
const isRearMiter = () => isBridgeMiter() || miterRearJoints.contains(miterJoint.selectedOptions[0]);
const isDropoutMiter = () => miterJoint.value.endsWith("_dropout");
const miterHeadOverride = $("#miter-head-override");
const miterHeadDiameters = [$("#miter-head-lower"), $("#miter-head-upper")];
function syncMiterHeadOptions() {
  miterHeadOptions.hidden = !miterJoint.value.endsWith("_head");
  $("#miter-head-diameters").disabled = miterHeadOptions.hidden || !miterHeadOverride.checked;
}
const miterDownload = $("#download-miter");
const miterFormat = $("#miter-format");
const miterPaper = $("#miter-paper");
const miterExportStatus = $("#miter-export-status");
const miterExportHelp = {
  svg: "L’SVG è in millimetri. Stampa al 100% e misura il riferimento da 100 mm sul foglio.",
  pdf: "Stampa a dimensioni effettive. Se la dima occupa più fogli, allinea le croci. Controlla il riferimento da 100 mm.",
  dxf: "Unità in millimetri. Contorni, riferimenti di orientamento e controllo scala sono su layer separati.",
};
function syncMiterExport() {
  $("#miter-paper-field").hidden = miterFormat.value !== "pdf";
  $("#miter-scale").textContent = miterExportHelp[miterFormat.value];
  miterDownload.textContent = `Scarica ${miterFormat.value.toUpperCase()} 1:1`;
  miterDownload.hidden = isCurvedBridgeMiter();
  miterDownload.disabled = !currentMiter?.template_svg || miterExportPending;
}
for (const control of [miterFormat, miterPaper]) {
  control.addEventListener("change", () => {
    miterExportRevision++;
    miterExportPending = false;
    miterExportStatus.textContent = "";
    syncMiterExport();
  });
}
const miterStatus = $("#miter-status");
const miterResult = $("#miter-result");
const miterPreview = $("#miter-preview");
const miterHeadSetup = $("#miter-head-setup");
const miterBuildOptions = $("#miter-build-options");
const miterBuild = $("#start-miter-build");
const miterRearBuildChoices = $("#miter-rear-build-choices");
const miterChoices = [...$("#miter-build-selection").querySelectorAll("input")];
const selectedMiters = () => miterChoices.filter(choice => !choice.disabled && choice.checked).map(choice => choice.value);
function syncMiterBuild() {
  const hoodNote = $("#miter-hood-note");
  hoodNote.hidden = !isDropoutMiter();
  const choice = miterChoices.find(item => item.value === miterJoint.value);
  const dropoutStudyOnly = isDropoutMiter() && choice?.disabled !== false;
  hoodNote.textContent = miterJoint.selectedOptions[0]?.hasAttribute("data-flange")
    ? (dropoutStudyOnly ? "Per applicare la sgolatura al 3D, indica lo spessore radiale della flangia in Modifica carro."
      : "Il calcolo usa il settore impostato per questo fodero in Modifica carro.")
    : "La dima usa il cilindro dichiarato. Verifica l’estensione reale della flangia prima di tagliare.";
  miterBuildOptions.hidden = dropoutStudyOnly || currentMiter?.target.diameter_basis === "explicit_analysis_input";
  miterBuild.disabled = miterBuildOptions.hidden || !currentMiter
    || $("#build").disabled || selectedMiters().length === 0;
}
const lowerMiterChoices = miterChoices.filter(choice => ["down_bb", "down_bb_seat"].includes(choice.value));
function enforceLowerMiterChoice(choice) {
  if (choice.checked && lowerMiterChoices.includes(choice)) {
    for (const alternative of lowerMiterChoices) {
      if (alternative !== choice) alternative.checked = false;
    }
  }
}
$("#miter-build-selection").addEventListener("change", ({target}) => {
  enforceLowerMiterChoice(target);
  syncMiterBuild();
});
miterBuild.addEventListener("click", () => {
  if (miterBuild.disabled) return;
  const joints = selectedMiters();
  miterDialog.close();
  startBuild(null, joints);
});
let miterRevision = 0;
let currentMiter;
let currentMiterPayload;
let miterExportRevision = 0;
let miterExportPending = false;

function clearMiter() {
  miterRevision++;
  currentMiter = undefined;
  currentMiterPayload = undefined;
  miterExportRevision++;
  miterExportPending = false;
  miterExportStatus.textContent = "";
  miterStatus.textContent = "";
  miterResult.hidden = true;
  miterPreview.replaceChildren();
  miterHeadSetup.hidden = true;
  miterButton.disabled = false;
  miterButton.textContent = isCurvedBridgeMiter() ? "Calcola taglio 3D" : "Calcola dima";
  $("#miter-hood-hint").hidden = isBridgeMiter() || miterRearJoints.disabled
    || !miterRearJoints.querySelector("[data-hood-side][disabled]");
  syncMiterExport();
  syncMiterBuild();
}
miterEntry.addEventListener("click", () => {
  miterBuildOptions.open = false;
  miterHeadOptions.open = false;
  miterHeadSetup.open = false;
  miterHeadOverride.checked = false;
  const hasRear = Boolean(lastResult.rear_triangle);
  const rear = lastResult.rear_triangle;
  const hoods = rear?.dropouts.hood_envelopes;
  const dropoutOptions = [...miterRearJoints.querySelectorAll("[data-hood-side]")];
  for (const option of dropoutOptions) {
    const role = option.value.slice(0, -"_dropout".length);
    const hasFlange = Boolean(rear?.stays[role]?.dropout_flange);
    option.toggleAttribute("data-flange", hasFlange);
    option.hidden = option.disabled = !(hasFlange || hoods?.[option.dataset.hoodSide]);
  }
  const bridgeSegment = role => rear?.bridges?.[role]?.segments[0];
  const bridgeOptions = [...miterBridgeJoints.querySelectorAll("[data-bridge]")];
  for (const option of bridgeOptions) {
    const segment = bridgeSegment(option.dataset.bridge);
    option.hidden = option.disabled = !segment;
    option.toggleAttribute("data-curved", segment?.kind === "arc");
  }
  miterBridgeJoints.hidden = miterBridgeJoints.disabled = bridgeOptions.every(option => option.disabled);
  if ((!hasRear && isRearMiter()) || miterJoint.selectedOptions[0]?.disabled) miterJoint.value = "top_head";
  miterRearJoints.hidden = miterRearJoints.disabled = !hasRear;
  miterRearBuildChoices.hidden = !hasRear;
  for (const choice of miterRearBuildChoices.querySelectorAll("input")) {
    const atDropout = choice.value.endsWith("_dropout");
    const bridge = choice.dataset.bridge;
    const role = choice.value.slice(0, -"_dropout".length);
    choice.disabled = !hasRear || (bridge ? !bridgeSegment(bridge) : atDropout && rear.stays[role]?.dropout_flange?.wall_mm == null);
    if (atDropout || bridge) choice.closest("label").hidden = choice.disabled;
  }
  $("#miter-rear-hint").hidden = hasRear;
  const {head_od, head_upper_od} = lastResult.effective_geometry;
  miterHeadDiameters[0].value = head_od;
  miterHeadDiameters[1].value = head_upper_od ?? head_od;
  syncMiterHeadOptions();
  for (const choice of miterChoices) choice.checked = false;
  clearMiter();
  miterDialog.showModal();
});
$("#close-miter").addEventListener("click", () => miterDialog.close());
miterDialog.addEventListener("close", () => {
  clearMiter();
  if (!miterEntry.disabled && (document.activeElement === document.body || miterDialog.contains(document.activeElement))) {
    miterEntry.focus();
  }
});
for (const control of [miterJoint, miterHeadOverride]) {
  control.addEventListener("change", () => {
    syncMiterHeadOptions();
    clearMiter();
  });
}
for (const field of miterHeadDiameters) field.addEventListener("input", clearMiter);
const miterErrors = [
  ["Miter development requires", "Per questa dima serve un tubo diritto a sezione esterna circolare o ovale costante, oppure un tondo a conicità lineare."],
  ["round seat target", "Per questa dima serve un piantone circolare a diametro esterno costante."],
  ["straight mating stay segment", "Il tratto del fodero non è risolto. Controlla la posizione dell’attacco."],
  ["curved mating stay segment end", "Il taglio può raggiungere il bordo della curva. Sposta il ponticello su un tratto con più spazio per l’innesto."],
  ["may reach a mating stay segment end", "Il taglio può raggiungere il bordo del tratto diritto. Sposta il ponticello più lontano dalla curva o dal capo del fodero."],
  ["cannot prove one continuous cut", "Il taglio continuo non è verificabile. Controlla la sezione, il raggio e la posizione del ponticello."],
];
$("#miter-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  clearMiter();
  const requestId = miterRevision;
  const payload = {document:documentState, joint:miterJoint.value};
  if (!miterHeadOptions.hidden && miterHeadOverride.checked) {
    payload.head_diameters_mm = miterHeadDiameters.map(field => field.valueAsNumber);
  }
  miterButton.disabled = true;
  miterStatus.textContent = "Calcolo del profilo…";
  try {
    const result = await core.request(++revision, {operation:"frame.miter", payload, resultOnly:true});
    if (!miterDialog.open || requestId !== miterRevision) return;
    const sector = result.target.flange_sector;
    const curvedBridge = result.source.path_kind === "arc" && result.status === "lateral_contact";
    if (!result.template_svg && !curvedBridge) {
      miterStatus.textContent = sector?.status === "outside_sector"
        ? "Il profilo supera il settore dichiarato. Controlla l’angolo centrale, l’ampiezza e l’attacco del fodero."
        : sector?.status === "axial_edge"
        ? "L’impronta tocca o supera un limite laterale della flangia. Controlla i limiti Y e l’attacco del fodero."
        : sector?.status === "unresolved_footprint"
        ? "Il calcolo non riesce a delimitare l’impronta. Controlla il diametro della flangia e l’attacco del fodero."
        : isDropoutMiter()
        ? "La sgolatura è incompleta. Controlla il cilindro d’innesto e che il taglio rientri nel tratto rettilineo finale."
        : isBridgeMiter()
        ? "Il contorno non si chiude sul fodero. Controlla diametri e posizione del ponticello sul tratto diritto."
        : isRearMiter()
        ? "La sgolatura è incompleta. Controlla l’attacco del fodero e che il taglio rientri nel tratto rettilineo iniziale."
        : "Il contatto è discontinuo o incompleto. Verifica diametri e posizione della giunzione.";
      return;
    }
    currentMiter = result;
    currentMiterPayload = payload;
    const choice = miterChoices.find(item => item.value === result.joint);
    if (choice && (!selectedMiters().length || (lowerMiterChoices.includes(choice) && lowerMiterChoices.some(item => item.checked)))) {
      choice.checked = true;
      enforceLowerMiterChoice(choice);
    }
    syncMiterBuild();
    miterStatus.textContent = curvedBridge
      ? "Contorni calcolati per il modello 3D. Un ponticello curvo non ha una dima piana 1:1."
      : result.status === "target_end_contact"
      ? "La sgolatura raggiunge il bordo del tubo bersaglio. Verifica la giunzione sul pezzo reale."
      : sector?.status === "within_sector"
      ? "I profili rientrano nel settore dichiarato. Verifica la giunzione sul pezzo reale."
      : "Profili interno ed esterno calcolati. Verifica la giunzione sul pezzo reale.";
    const mm = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});
    const [low, high] = result.outer_depth_range_mm.map(mm.format);
    const resultTitle = $("#miter-result-title");
    resultTitle.textContent = curvedBridge ? "Taglio del ponticello curvo" : "Anteprima dima";
    $("#miter-export-options").hidden = curvedBridge;
    $("#miter-scale").hidden = curvedBridge;
    miterPreview.hidden = curvedBridge;
    const host = result.target.path_kind === "blend" ? "Raccordo rettilineo–curva del fodero"
      : result.target.path_kind === "arc" ? `Fodero curvo R ${mm.format(result.target.radius_mm)} mm` : "";
    if (curvedBridge) {
      const radius = mm.format(result.source.bend_radius_mm);
      const hostDetail = host ? ` · ${host}` : "";
      $("#miter-measurements").textContent = `Raggio ${radius} mm${hostDetail} · profondità esterna ${low}–${high} mm lungo l’asse curvo dal capo selezionato.`;
      miterResult.hidden = false;
      syncMiterExport();
      resultTitle.focus();
      return;
    }
    const section = result.source.outside_section;
    const conicalSource = section?.kind === "round_taper";
    const source = isBridgeMiter() && section?.kind === "oval"
      ? `Ponticello ovale ${mm.format(section.width_mm)} × ${mm.format(section.height_mm)} mm · `
      : isRearMiter() ? `Tratto rettilineo dal giunto ${mm.format(result.source.straight_span_mm)} mm · ` : conicalSource
      ? `Tondo rastremato ${mm.format(section.joint_diameter_mm)} → ${mm.format(section.far_diameter_mm)} mm · `
      : section ? `Ovale ${mm.format(section.width_mm)} × ${mm.format(section.height_mm)} mm · ` : "";
    const diameters = result.target.outside_diameters_mm;
    const taperLabel = payload.head_diameters_mm ? "Sterzo di studio" : "Sterzo del progetto";
    const target = host ? `${host} · `
      : payload.head_diameters_mm || diameters[0] !== diameters[1]
        ? `${taperLabel} ${diameters.map(mm.format).join(" / ")} mm · ` : "";
    const development = conicalSource ? `Settore conico ${mm.format(section.sector_angle_deg)}°`
      : `Sviluppo ${mm.format(result.wrap_mm)} mm`;
    $("#miter-measurements").textContent = `${source}${target}${development} · profondità esterna ${low}–${high} mm dal centro della giunzione.`;
    const setup = result.head_setup;
    miterHeadSetup.hidden = !setup;
    if (setup) {
      const edgeLabel = edge => mm.format(edge.target_diameter_mm) + " mm" + (edge.on_target_end ? " (faccia terminale)" : "");
      $("#miter-head-edges").textContent = `Ø sterzo al bordo esterno alto ${edgeLabel(setup.outer_top)}, basso ${edgeLabel(setup.outer_bottom)}.`;
      const precut = setup.precut_reference;
      $("#miter-precut-reference").textContent = precut
        ? `Angolo geometrico di ${mm.format(precut.angle_to_source_axis_deg)}° fra asse del tubo e generatrice dello sterzo. Ø minimo campionato ${mm.format(precut.sampled_target_diameter_range_mm[0])} mm. La dima guida la finitura.`
        : "Riferimento di pretaglio non disponibile per questo contatto. Usa i contorni della dima per lo studio.";
    }
    // This SVG is generated by the core from fixed labels and finite dimensions.
    miterPreview.innerHTML = result.template_svg;
    miterResult.hidden = false;
    syncMiterExport();
    resultTitle.focus();
  } catch (error) {
    if (!miterDialog.open || requestId !== miterRevision) return;
    if (error instanceof CoreUnavailableError) coreFailed(error);
    miterStatus.textContent = miterErrors.find(([match]) => error.message.includes(match))?.[1] ?? error.message;
  } finally {
    if (requestId === miterRevision) {
      miterButton.disabled = false;
      if (!currentMiter) miterButton.focus();
    }
  }
});
miterDownload.addEventListener("click", async () => {
  if (!currentMiter?.template_svg || miterExportPending) return;
  const {joint, template_svg: svg} = currentMiter;
  const format = miterFormat.value;
  if (format === "svg") {
    download(svg, "image/svg+xml", `sgolatura-${joint}.svg`);
    return;
  }
  const requestId = ++miterExportRevision;
  const payload = {
    ...currentMiterPayload, template_format: format,
    ...(format === "pdf" && {paper: miterPaper.value}),
  };
  miterExportPending = true;
  syncMiterExport();
  miterExportStatus.textContent = "Preparazione del file…";
  try {
    const result = await core.request(++revision, {operation:"frame.miter", payload, resultOnly:true});
    if (!miterDialog.open || requestId !== miterExportRevision) return;
    const file = result.template_export;
    if (!file) throw new Error("Il profilo non può essere esportato.");
    const bytes = Uint8Array.from(atob(file.content_base64), char => char.charCodeAt(0));
    download(bytes, file.media_type, file.filename);
    miterExportStatus.textContent = file.pages > 1
      ? `PDF su ${file.pages} fogli. Sovrapposizione ${file.overlap_mm} mm.`
      : `Dima ${format.toUpperCase()} pronta per il download.`;
  } catch (error) {
    if (!miterDialog.open || requestId !== miterExportRevision) return;
    if (error instanceof CoreUnavailableError) coreFailed(error);
    miterExportStatus.textContent = error.message;
  } finally {
    if (requestId === miterExportRevision) {
      miterExportPending = false;
      syncMiterExport();
      if (document.activeElement === document.body) miterDownload.focus();
    }
  }
});
for (const [kind, label] of Object.entries(tubeKinds)) tubeKind.add(new Option(label, kind));
const massItem = $("#mass-item");
const attachMass = $("#attach-mass");
let massReport, massEdit;
let massRows = new Map();
const frontEndDetails = $("#front-end-details");
const attachFrontEnd = $("#attach-front-end");
const frontEndError = $("#front-end-error");
const frontEndInputs = new Map();
const forkType = document.createElement("select");
forkType.id = "front-end-fork-type";
forkType.add(new Option("Rigida", "rigid"));
forkType.add(new Option("Sospesa", "suspension"));
const forkSuspensionInputs = new Map();
const forkSuspensionGrid = document.createElement("div");
forkSuspensionGrid.className = "input-grid";
const forkSuspensionResult = document.createElement("p");
forkSuspensionResult.className = "front-end-datum";
const forkTravelEntry = document.createElement("button");
forkTravelEntry.id = "open-fork-travel";
forkTravelEntry.type = "button";
forkTravelEntry.textContent = "Analizza tutta la corsa";
const forkTravel = bindForkTravel({
  entry: forkTravelEntry, dialog: $("#fork-travel-dialog"), current: () => documentState,
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation: "project.fork_travel", payload, resultOnly: true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
});
const handDefaults = {drop_hand_position: "hoods", hand_offset_x_mm: 0, hand_offset_z_mm: 0};
const dropHandLabels = {tops: "Presa alta", hoods: "Sulle leve", drops: "Presa bassa"};
const dropHandPosition = document.createElement("select");
dropHandPosition.id = "front-end-drop_hand_position";
for (const [value, title] of Object.entries(dropHandLabels)) dropHandPosition.add(new Option(title, value));
const handlebarType = document.createElement("select");
handlebarType.id = "front-end-handlebar_kind";
handlebarType.add(new Option("Piatto", "flat"));
handlebarType.add(new Option("Drop (da corsa)", "drop"));
const handlebarHelp = document.createElement("p");
handlebarHelp.className = "front-end-datum";
const handlebarKinds = new Map([
  ["handlebar_width_mm", "flat"], ["handlebar_sweep_deg", "flat"], ["handlebar_rise_mm", "flat"],
  ["drop_width_mm", "drop"], ["drop_reach_mm", "drop"], ["drop_depth_mm", "drop"],
  ["drop_flare_deg", "drop"], ["drop_tail_mm", "drop"],
]);
let selectedComponent = "stem";
const frontEndGroups = [
  ["fork", "Forcella", [
    ["steerer_diameter_mm", "Ø cannotto (mm)"], ["fork_blade_diameter_mm", "Ø steli (mm)"],
    ["fork_hub_old_mm", "Battuta mozzo (mm)"],
  ], "Asse-corona, offset e stack inferiore seguono le quote in Dimensioni forcella."],
  ["headset", "Serie sterzo", [
    ["upper_headset_stack_mm", "Stack superiore (mm)"], ["spacer_stack_mm", "Distanziali (mm)"],
  ], "Stack superiore e distanziali sono misurati lungo l’asse sterzo."],
  ["stem", "Attacco", [
    ["stem_length_mm", "Lunghezza centro-centro (mm)"], ["stem_angle_deg", "Angolo (°)"],
    ["stem_clamp_height_mm", "Altezza morsetto cannotto (mm)"], ["stem_steerer_clamp_diameter_mm", "Ø morsetto cannotto (mm)"],
    ["stem_bar_clamp_diameter_mm", "Ø morsetto manubrio (mm)"],
  ], "L’angolo parte dalla perpendicolare al cannotto ed è positivo verso l’alto."],
  ["handlebar", "Manubrio", [
    ["handlebar_width_mm", "Larghezza (mm)"], ["handlebar_sweep_deg", "Inclinazione all’indietro (°)"],
    ["handlebar_rise_mm", "Rialzo (mm)"], ["drop_width_mm", "Larghezza superiore (mm)"],
    ["drop_reach_mm", "Reach dal morsetto (mm)"], ["drop_depth_mm", "Drop dal morsetto (mm)"],
    ["drop_flare_deg", "Flare delle prese basse (°)"], ["drop_tail_mm", "Estensione posteriore (mm)"],
    ["handlebar_clamp_diameter_mm", "Ø zona di serraggio (mm)"],
  ]],
];
const wheelPanel = document.createElement("section");
wheelPanel.className = "group wheel-panel";
wheelPanel.hidden = true;
const wheelInputs = {};
const wheelVisibility = {};
const drawingParts = bindDrawingParts(drawing, $("#drawing-parts"), visibility => {
  for (const [position, visible] of Object.entries(visibility)) {
    wheelVisibility[position].checked = visible;
  }
  applyWheelView();
});
let selectedWheel = "rear";

for (const [component, title, entries, helpText] of frontEndGroups) {
  const select = document.createElement("button");
  select.type = "button";
  select.dataset.selectFrontEnd = component;
  select.setAttribute("aria-controls", "front-end-" + component);
  select.textContent = title;
  select.addEventListener("click", () => selectComponent(component));
  $("#front-end-components").append(select);

  const details = document.createElement("div");
  details.id = "front-end-" + component;
  details.dataset.frontEndDetails = component;
  details.hidden = true;
  const grid = document.createElement("div");
  grid.className = "input-grid";
  if (component === "handlebar") {
    const label = document.createElement("label");
    label.className = "wide";
    label.textContent = "Tipo di manubrio";
    label.append(handlebarType);
    grid.append(label);
    frontEndInputs.set("handlebar_kind", handlebarType);
  }
  for (const [key, title] of entries) {
    const label = document.createElement("label");
    label.textContent = title;
    const input = document.createElement("input");
    input.id = "front-end-" + key;
    input.type = "number";
    input.step = "any";
    input.required = true;
    input.disabled = true;
    frontEndInputs.set(key, input);
    label.append(input);
    grid.append(label);
  }
  const help = component === "handlebar" ? handlebarHelp : document.createElement("p");
  help.className = "front-end-datum";
  if (helpText) help.textContent = helpText;
  const datum = document.createElement("p");
  datum.className = "front-end-datum";
  datum.dataset.frontEndDatum = component;
  datum.hidden = true;
  details.append(grid, help, datum);
  if (component === "fork") {
    const fit = document.createElement("p");
    fit.id = "front-hub-fit";
    fit.className = "front-end-datum";
    const advanced = document.createElement("details");
    advanced.className = "advanced-controls";
    const summary = document.createElement("summary");
    summary.textContent = "Accoppiamento asse e mozzo";
    const axleGrid = document.createElement("div");
    axleGrid.className = "input-grid";
    const label = document.createElement("label");
    label.textContent = "Ø asse forcella (mm)";
    const axle = document.createElement("input");
    axle.id = "front-end-fork_axle_diameter_mm";
    axle.type = "number";
    axle.step = "any";
    axle.disabled = true;
    axle.setAttribute("aria-describedby", "front-axle-help");
    const axleHelp = document.createElement("p");
    axleHelp.id = "front-axle-help";
    axleHelp.textContent = "Lascia vuoto se il diametro è sconosciuto. La verifica confronta battuta e diametro dichiarati; filettatura e minuteria richiedono una verifica separata.";
    frontEndInputs.set("fork_axle_diameter_mm", axle);
    label.append(axle);
    axleGrid.append(label);
    advanced.append(summary, axleGrid, axleHelp);
    const suspension = document.createElement("details");
    suspension.className = "advanced-controls";
    const suspensionSummary = document.createElement("summary");
    suspensionSummary.textContent = "Tipo e sospensione";
    const forkTypeLabel = document.createElement("label");
    forkTypeLabel.textContent = "Tipo di forcella";
    forkTypeLabel.append(forkType);
    for (const [key, title] of [["travel_mm", "Corsa totale (mm)"], ["compression_mm", "Compressione / sag (mm)"]]) {
      const field = document.createElement("label");
      field.textContent = title;
      const input = document.createElement("input");
      input.id = "front-end-fork-" + key;
      input.type = "number";
      input.step = "any";
      input.required = true;
      input.setAttribute("aria-describedby", "front-end-fork-suspension-help");
      field.append(input);
      forkSuspensionInputs.set(key, input);
      forkSuspensionGrid.append(field);
    }
    const suspensionHelp = document.createElement("p");
    suspensionHelp.id = "front-end-fork-suspension-help";
    suspensionHelp.textContent = "Le quote pilotanti usano la forcella estesa. Il disegno e le misure a terra seguono la compressione lungo il cannotto. Usa 0 per l’estensione e il valore della corsa per il fine corsa.";
    suspension.append(suspensionSummary, forkTypeLabel, forkSuspensionGrid, suspensionHelp, forkSuspensionResult, forkTravelEntry);
    details.append(fit, advanced, suspension);
  }
  if (component === "handlebar") {
    const contact = document.createElement("details");
    contact.id = "hand-contact";
    contact.className = "advanced-controls";
    const summary = document.createElement("summary");
    summary.textContent = "Punto di presa delle mani";
    const contactGrid = document.createElement("div");
    contactGrid.className = "input-grid";
    const label = document.createElement("label");
    label.className = "wide";
    const contactLabel = document.createElement("span");
    contactLabel.id = "drop-hand-contact-label";
    contactLabel.textContent = "Presa sul manubrio";
    dropHandPosition.setAttribute("aria-labelledby", contactLabel.id);
    label.append(contactLabel, dropHandPosition);
    contactGrid.append(label);
    frontEndInputs.set("drop_hand_position", dropHandPosition);
    for (const [key, title] of [
      ["hand_offset_x_mm", "Correzione in avanti (mm)"],
      ["hand_offset_z_mm", "Correzione in alto (mm)"],
    ]) {
      const field = document.createElement("label");
      field.textContent = title;
      const input = document.createElement("input");
      input.id = "front-end-" + key;
      input.type = "number";
      input.step = "any";
      input.required = true;
      input.min = "-150";
      input.max = "150";
      input.disabled = true;
      field.append(input);
      contactGrid.append(field);
      frontEndInputs.set(key, input);
    }
    const help = document.createElement("p");
    help.textContent = "Il manubrio piatto usa il riferimento delle manopole. Con Mani dal BB attivo, cambiare presa adatta il telaio alla posizione impostata.";
    contact.append(summary, contactGrid, help);
    details.append(contact);
  }
  frontEndDetails.append(details);
}

function selectComponent(component) {
  selectedComponent = component;
  for (const button of frontEndDetails.querySelectorAll("[data-select-front-end]")) {
    button.setAttribute("aria-pressed", String(button.dataset.selectFrontEnd === component));
  }
  for (const details of frontEndDetails.querySelectorAll("[data-front-end-details]")) {
    details.hidden = details.dataset.frontEndDetails !== component;
  }
  for (const element of drawing.querySelectorAll("[data-component]")) {
    element.classList.toggle("selected-component", element.dataset.component === component);
  }
}

function setFrontEndError(message = "") {
  frontEndError.textContent = message;
  frontEndError.hidden = !message;
}

function syncHandlebarKind(mounted) {
  const kind = handlebarType.value;
  for (const [key, activeKind] of handlebarKinds) {
    const input = frontEndInputs.get(key);
    const active = mounted && kind === activeKind;
    input.disabled = !active;
    input.parentElement.hidden = !active;
  }
  dropHandPosition.disabled = !mounted || kind !== "drop";
  dropHandPosition.parentElement.hidden = kind !== "drop";
  handlebarHelp.textContent = kind === "drop"
    ? "Larghezza tra le spalle superiori. Reach e drop seguono gli assi del telaio, dal centro del morsetto."
    : "Manubrio piatto simmetrico con punti di presa di studio.";
}

function syncFrontEnd(resolved, hubFit) {
  const frontEnd = documentState.front_end;
  attachFrontEnd.hidden = Boolean(frontEnd);
  frontEndDetails.hidden = !frontEnd;
  for (const [key, input] of frontEndInputs) {
    input.disabled = !frontEnd;
    const value = frontEnd?.[key] ?? (key === "handlebar_kind" ? "flat" : handDefaults[key]);
    const current = input.type === "number" ? input.valueAsNumber : input.value;
    if (current !== value || input.validity.badInput) input.value = value ?? "";
  }
  syncHandlebarKind(Boolean(frontEnd));
  forkType.disabled = !frontEnd;
  forkType.value = frontEnd?.suspension ? "suspension" : "rigid";
  for (const [key, input] of forkSuspensionInputs) {
    const value = frontEnd?.suspension?.[key] ?? (key === "travel_mm" ? 40 : 0);
    if (input.valueAsNumber !== value || input.validity.badInput) input.value = value;
  }
  syncForkType();
  const suspension = resolved?.suspension;
  forkSuspensionResult.hidden = !suspension;
  forkSuspensionResult.textContent = suspension
    ? `Compressione ${suspension.compression_percent.toFixed(1)}% · Asse–corona ${suspension.crown_to_axle_mm.toFixed(1)} mm · Estesa ${suspension.extended_crown_to_axle_mm.toFixed(1)} mm · A fine corsa ${suspension.bottomed_crown_to_axle_mm.toFixed(1)} mm`
    : "";
  const datums = {
    fork: ["Sede corona", resolved?.datums.fork_crown],
    stem: ["Centro morsetto manubrio", resolved?.datums.handlebar_center],
    handlebar: [frontEnd?.handlebar_kind === "drop"
      ? dropHandLabels[frontEnd?.drop_hand_position ?? handDefaults.drop_hand_position] : "Manopola sinistra",
    resolved?.datums.hand_left],
  };
  for (const output of frontEndDetails.querySelectorAll("[data-front-end-datum]")) {
    const [label, point] = datums[output.dataset.frontEndDatum] ?? [];
    output.hidden = !point;
    output.textContent = point ? `${label} · X ${point[0].toFixed(1)}, Y ${point[1].toFixed(1)}, Z ${point[2].toFixed(1)} mm` : "";
  }
  $("#front-hub-fit").textContent = {
    matched_old_only: "Battuta mozzo compatibile. Diametro asse forcella sconosciuto.",
    matched_old_and_axle: "Battuta mozzo e diametro asse compatibili.",
  }[hubFit] ?? "";
  setFrontEndError();
  selectComponent(selectedComponent);
}

function syncForkType() {
  const active = !forkType.disabled && forkType.value === "suspension";
  forkSuspensionGrid.hidden = !active;
  for (const input of forkSuspensionInputs.values()) input.disabled = !active;
}

function frontEndChanges(frontEnd) {
  const changes = inputChanges(frontEndInputs, {...handDefaults, ...frontEnd});
  if (forkType.value === "suspension") {
    const previous = frontEnd.suspension ?? {};
    const edits = inputChanges(forkSuspensionInputs, previous);
    if (Object.keys(edits).length) changes.suspension = {...previous, ...edits};
  } else if (frontEnd.suspension) {
    changes.suspension = null;
  }
  return changes;
}

const seatingGroups = [
  {
    component: "post",
    fields: [
      ["post_kind", "Tipo di reggisella"], ["exposed_length_mm", "Lunghezza esposta (mm)"],
      ["post_setback_mm", "Arretramento morsetto (mm)"], ["dropper_compression_mm", "Compressione (mm)"],
    ],
    help: "Misura la lunghezza esposta lungo l’asse, dalla sommità del piantone al livello delle rotaie a piena estensione. L’arretramento del morsetto è orizzontale.",
    advancedTitle: "Inserimento e dimensioni del reggisella",
    advanced: [
      ["post_diameter_mm", "Ø reggisella (mm)"], ["dropper_travel_mm", "Corsa (mm)"],
      ["insertion_mm", "Inserimento (mm)"], ["minimum_insertion_mm", "Inserimento minimo (mm)"],
      ["free_insertion_depth_mm", "Profondità libera (mm)"],
    ],
  },
  {
    component: "saddle",
    fields: [["saddle_fore_aft_mm", "Posizione longitudinale (mm)"], ["saddle_tilt_deg", "Inclinazione (°)"]],
    help: "La posizione è positiva verso l’anteriore lungo l’asse della sella. L’inclinazione è positiva con la punta verso l’alto.",
    advancedTitle: "Dimensioni e rotaie della sella",
    advanced: [
      ["saddle_length_mm", "Lunghezza sella (mm)"], ["saddle_width_mm", "Larghezza sella (mm)"],
      ["saddle_thickness_mm", "Spessore sella (mm)"], ["rail_to_top_mm", "Distanza rotaie–sommità (mm)"],
    ],
  },
];
const dropperFields = ["dropper_travel_mm", "dropper_compression_mm"];

function seatingInputGrid(entries) {
  const grid = document.createElement("div");
  grid.className = "input-grid";
  for (const [key, title] of entries) {
    const label = document.createElement("label");
    label.textContent = title;
    let input;
    if (key === "post_kind") {
      label.className = "wide";
      input = document.createElement("select");
      input.add(new Option("Rigido", "rigid"));
      input.add(new Option("Telescopico (dropper)", "dropper"));
      input.setAttribute("aria-describedby", "seating-kind-help");
    } else {
      input = document.createElement("input");
      input.type = "number";
      input.step = "any";
      input.required = key !== "free_insertion_depth_mm";
      if (!input.required) input.setAttribute("aria-describedby", "seating-depth-help");
    }
    input.id = "seating-" + key;
    input.disabled = true;
    seatingInputs.set(key, input);
    label.append(input);
    grid.append(label);
  }
  return grid;
}

$("#seating-reference-details").append(seatingInputGrid([
  ["saddle_reference_offset_x_mm", "Offset X locale (mm)"],
  ["saddle_reference_offset_z_mm", "Offset Z locale (mm)"],
]));
for (const key of Object.keys(seatingReferenceDefaults)) {
  seatingInputs.get(key).setAttribute("aria-describedby", "seating-reference-help");
}

for (const {component, fields: entries, help, advancedTitle, advanced: extra} of seatingGroups) {
  const section = document.createElement("div");
  section.id = "seating-" + component;
  section.dataset.seatingDetails = component;
  section.hidden = true;
  const note = document.createElement("p");
  note.textContent = help;
  const advanced = document.createElement("details");
  advanced.className = "advanced-controls";
  const summary = document.createElement("summary");
  summary.textContent = advancedTitle;
  advanced.append(summary, seatingInputGrid(extra));
  if (component === "post") {
    const depthHelp = document.createElement("p");
    depthHelp.id = "seating-depth-help";
    depthHelp.textContent = "Lascia vuoto se la profondità libera è sconosciuta.";
    const totalLength = document.createElement("p");
    totalLength.id = "seating-total-length";
    advanced.append(depthHelp, totalLength);
  }
  section.append(seatingInputGrid(entries), note);
  if (component === "post") {
    const kindHelp = document.createElement("p");
    kindHelp.id = "seating-kind-help";
    kindHelp.textContent = "Il progetto salva corsa e compressione a zero per il reggisella rigido. Tornando al telescopico in questa sessione ritrovi gli ultimi valori validi.";
    section.append(kindHelp);
  }
  section.append(advanced);
  seatingDetails.insertBefore(section, seatingPosition);
}

function selectSeatingComponent(component) {
  selectedSeating = component;
  for (const button of seatingDetails.querySelectorAll("[data-select-seating]")) {
    button.setAttribute("aria-pressed", String(button.dataset.selectSeating === component));
  }
  for (const section of seatingDetails.querySelectorAll("[data-seating-details]")) {
    section.hidden = section.dataset.seatingDetails !== component;
  }
  for (const element of drawing.querySelectorAll("[data-seating]")) {
    element.classList.toggle("selected-seating", element.dataset.seating === component);
  }
}
for (const button of seatingDetails.querySelectorAll("[data-select-seating]")) {
  button.addEventListener("click", () => selectSeatingComponent(button.dataset.selectSeating));
}

const seatingPositionErrors = new Map([
  ["Saddle position has no unique valid solution", "Le quote richieste non individuano una posizione valida univoca. Prova un valore più vicino all’ultimo valido."],
  ["Saddle position control does not match resolved geometry", "La quota impostata è incompatibile con la geometria risolta."],
  ["Cannot edit exposed length while saddle position control is active", "La lunghezza esposta è calcolata. Scegli Lunghezza esposta per modificarla direttamente."],
  ["Cannot edit seat angle while saddle XY control is active", "L’angolo del piantone è calcolato dalla posizione X/Z. Cambia il riferimento per modificarlo direttamente."],
]);

function seatingErrorMessage(error) {
  if (/Locked geometry fields cannot change: .*seat_angle/.test(error.message)) {
    return constraints.frame_locked ? "Il telaio è bloccato. Sbloccalo per cambiare l’angolo del piantone con la posizione X/Z."
      : "L’angolo del piantone è bloccato. Sblocca la quota in Geometria telaio per cambiare la posizione X/Z.";
  }
  return seatingPositionErrors.get(error.message) ?? error.message;
}

function setSeatingError(message = "") {
  const error = $("#seating-error");
  error.textContent = message;
  error.hidden = !message;
}

function syncSeatingKind(mounted) {
  const dropper = mounted && seatingInputs.get("post_kind").value === "dropper";
  for (const key of dropperFields) {
    const input = seatingInputs.get(key);
    input.disabled = !dropper;
    input.parentElement.hidden = !dropper;
  }
}

function seatingControlsSeatAngle() {
  const mode = documentState?.seating?.position_control?.mode;
  return mode === "saddle_xy" || mode === "clamp_xy";
}

function seatingTargetValue(value) {
  return Number(value.toFixed(3));
}

function syncSeatingPosition(seating) {
  const control = seating?.position_control;
  const before = control ? $("#seating-post") : null;
  if (seatingPosition.nextElementSibling !== before) seatingDetails.insertBefore(seatingPosition, before);
  seatingPositionMode.value = control?.mode ?? "manual";
  $("#seating-position-target").hidden = !control;
  for (const [key, input] of Object.entries(seatingPositionTargets)) {
    const active = control && Object.hasOwn(control, key);
    input.disabled = !active;
    input.parentElement.hidden = !active;
    const value = active ? seatingTargetValue(control[key]) : "";
    if (input.valueAsNumber !== value || input.validity.badInput) input.value = value;
  }
  $("#seating-position-help").textContent = {
    height: "Distanza radiale dal movimento centrale al riferimento sulla sella. La lunghezza esposta è calcolata.",
    saddle_xy: "Coordinate del riferimento sulla sella. X è positivo in avanti, Z verso l’alto. Lunghezza esposta e angolo del piantone sono calcolati.",
    clamp_xy: "Coordinate del centro del morsetto. X è positivo in avanti, Z verso l’alto. Lunghezza esposta e angolo del piantone sono calcolati.",
  }[control?.mode] ?? "";
  const exposure = seatingInputs.get("exposed_length_mm");
  exposure.readOnly = Boolean(control);
  exposure.parentElement.firstChild.textContent = control ? "Lunghezza esposta (mm) · calcolata" : "Lunghezza esposta (mm)";
}

seatingPositionMode.addEventListener("change", () => {
  const mode = seatingPositionMode.value;
  seatingPositionMode.value = documentState.seating.position_control?.mode ?? "manual";
  const {extended_saddle_reference, extended_clamp} = lastResult.seating.datums;
  const [x, , z] = mode === "clamp_xy" ? extended_clamp : extended_saddle_reference;
  const position_control = mode === "manual" ? null
    : mode === "height" ? {mode, height_mm: Math.hypot(...extended_saddle_reference)}
    : {mode, x_mm: x, z_mm: z};
  setSeatingError();
  commitProjectEdit("project.geometry", {seating_changes: {position_control}}, "Riferimento della sella aggiornato.",
    () => seatingPositionMode.focus());
});

function syncSeating(resolved, resetInputs) {
  const seating = documentState.seating;
  attachSeating.hidden = Boolean(seating);
  seatingDetails.hidden = !seating;
  if (resetInputs || !seating) lastDropperSettings = undefined;
  if (resetInputs) {
    for (const advanced of seatingDetails.querySelectorAll("details")) advanced.open = false;
  }
  if (seating?.post_kind === "dropper") {
    lastDropperSettings = {travel: seating.dropper_travel_mm, compression: seating.dropper_compression_mm};
  }
  for (const [key, input] of seatingInputs) {
    input.disabled = !seating;
    const value = seating?.[key] ?? seatingReferenceDefaults[key] ?? "";
    const derivedExposure = key === "exposed_length_mm" && seating?.position_control;
    const displayed = derivedExposure ? seatingTargetValue(value) : value;
    if (key === "exposed_length_mm") input.title = displayed !== value ? `Valore completo: ${value}` : "";
    const current = input.type === "number" && input.value !== "" ? input.valueAsNumber : input.value;
    if (current !== displayed || input.validity.badInput) input.value = displayed;
  }
  syncSeatingKind(Boolean(seating));
  syncSeatingPosition(seating);
  if (resolved) {
    const metrics = resolved.metrics;
    for (const [id, key] of [["height", "saddle_height_mm"], ["vertical", "saddle_vertical_mm"], ["setback", "saddle_setback_mm"]]) {
      $("#seating-" + id).textContent = metrics[key].toFixed(1) + " mm";
    }
    const insertionStatus = $("#seating-insertion-status");
    insertionStatus.dataset.fit = metrics.available_insertion;
    insertionStatus.textContent = {
      unknown: "Profondità libera sconosciuta.",
      fits: "Inserimento entro la profondità libera dichiarata.",
      exceeds: "Inserimento oltre la profondità libera dichiarata.",
    }[metrics.available_insertion];
    $("#seating-total-length").textContent =
      "Lunghezza assiale totale a piena estensione · " + metrics.total_length_mm.toFixed(1) + " mm";
  }
  setSeatingError();
  selectSeatingComponent(selectedSeating);
}

const drivetrainParts = {
  chainrings: {component: "crankset", title: "Corona", selection: "selected_chainring", limit: 3, thickness: 3, rows: []},
  cassette: {component: "cassette", title: "Pignone", selection: "selected_cog", limit: 14, thickness: 2, rows: []},
};

function drivetrainField(key, title, input) {
  const label = document.createElement("label");
  input.id = "drivetrain-" + key;
  input.required = true;
  if (input.type === "number") input.step = "any";
  label.textContent = title;
  label.append(input);
  return label;
}

for (const [container, entries] of [
  ["primary", [
    ["selected_chainring", "Corona attiva"], ["selected_cog", "Pignone attivo"],
    ["crank_length_mm", "Lunghezza pedivella (mm)"], ["q_factor_mm", "Fattore Q (mm)"],
    ["cadence_rpm", "Cadenza (giri/min)"],
  ]],
  ["dimensions", [
    ["crank_phase_deg", "Fase pedivella destra (°)"],
    ["crank_arm_width_mm", "Larghezza braccio (mm)"], ["crank_arm_thickness_mm", "Spessore braccio (mm)"],
    ["spindle_diameter_mm", "Ø perno (mm)"], ["chain_pitch_mm", "Passo catena (mm)"],
  ]],
  ["pedal-dimensions", [
    ["pedal_length_mm", "Lunghezza pedale (mm)"], ["pedal_width_mm", "Larghezza pedale (mm)"],
    ["pedal_thickness_mm", "Spessore pedale (mm)"],
  ]],
]) {
  for (const [key, title] of entries) {
    const input = document.createElement(key.startsWith("selected_") ? "select" : "input");
    if (input.tagName === "INPUT") input.type = "number";
    input.disabled = true;
    drivetrainInputs.set(key, input);
    $("#drivetrain-" + container).append(drivetrainField(key, title, input));
  }
}

function setDrivetrainError(message = "") {
  const error = $("#drivetrain-error");
  error.textContent = message;
  error.hidden = !message;
}

function selectDrivetrain(component, reveal = false) {
  selectedDrivetrain = component;
  for (const button of drivetrainDetails.querySelectorAll("[data-select-drivetrain]")) {
    button.setAttribute("aria-pressed", String(button.dataset.selectDrivetrain === component));
  }
  for (const element of drawing.querySelectorAll("[data-drivetrain]")) {
    element.classList.toggle("selected-drivetrain", element.dataset.drivetrain === component);
  }
  if (reveal) {
    openInspector("panel-drivetrain");
    const part = component === "crankset" ? "chainrings" : component;
    const section = $("#drivetrain-" + part);
    section.open = true;
    if (component.endsWith("-derailleur") || component === "pedals") section.querySelector(":scope > summary").focus();
  }
}

for (const component of ["rear-derailleur", "front-derailleur", "pedals"]) {
  $("#drivetrain-" + component).addEventListener("toggle", (event) => {
    if (event.target.open) selectDrivetrain(component);
  });
}
for (const button of drivetrainDetails.querySelectorAll("[data-select-drivetrain]")) {
  button.addEventListener("click", () => selectDrivetrain(button.dataset.selectDrivetrain, true));
}

function adjustDrivetrainRows(key, removed) {
  const part = drivetrainParts[key];
  const current = documentState.drivetrain;
  const rows = [...current[key]];
  let selected = current[part.selection];
  if (removed === undefined) {
    const last = rows.at(-1);
    const thickness = part.thickness;
    const candidates = [
      last.chainline_mm - (last.thickness_mm + thickness) / 2 - 1,
      0,
      ...rows.map((row) => row.chainline_mm + (row.thickness_mm + thickness) / 2 + 0.001),
    ];
    const chainline = candidates.find((value) => value >= 0 && value < 150 && rows.every((row) =>
      Math.abs(row.chainline_mm - value) >= (row.thickness_mm + thickness) / 2));
    if (chainline === undefined) {
      const message = "Serve spazio sulla linea catena per aggiungere un elemento. Regola posizione o spessore degli elementi esistenti.";
      setDrivetrainError(message);
      status(message, true);
      return;
    }
    rows.push({teeth: last.teeth <= 98 ? last.teeth + 2 : last.teeth - 2, chainline_mm: chainline, thickness_mm: thickness});
  } else {
    rows.splice(removed, 1);
    selected = Math.min(selected - Number(removed < selected), rows.length - 1);
  }
  const nextRow = removed === undefined ? rows.length - 1 : Math.min(removed, rows.length - 1);
  const change = {[key]: rows, [part.selection]: selected};
  commitProjectEdit("project.geometry", {drivetrain_changes: change}, "Trasmissione aggiornata.", () => {
    selectDrivetrain(part.component, true);
    part.rows[nextRow].controls.teeth.focus();
  });
}

for (const [key, part] of Object.entries(drivetrainParts)) {
  const section = $("#drivetrain-" + key);
  section.dataset.drivetrainPart = part.component;
  section.addEventListener("toggle", () => {
    if (section.open) selectDrivetrain(part.component);
  });
  section.querySelector("[data-add-drivetrain]").addEventListener("click", () => adjustDrivetrainRows(key));
}

function chainringBoltFields(index) {
  const panel = document.createElement("details");
  panel.className = "advanced-controls";
  panel.dataset.chainringBolts = index;
  const summary = document.createElement("summary");
  summary.textContent = "Teste dei bulloni";
  const toggle = document.createElement("label");
  const enabled = document.createElement("input");
  enabled.type = "checkbox";
  toggle.append(enabled, " Modella teste lato telaio");
  const help = document.createElement("p");
  help.textContent = "Le teste partono dalla faccia interna della corona. Sostituisci i valori di studio con le misure della tua guarnitura.";
  const grid = document.createElement("div");
  grid.className = "input-grid";
  const defaults = {count: 4, bolt_circle_mm: 64, head_diameter_mm: 10, inward_projection_mm: 3, phase_offset_deg: 0};
  const inputs = Object.fromEntries([
    ["count", "Numero di teste", 2, 8],
    ["bolt_circle_mm", "Ø giro bulloni (mm)", .1, 200],
    ["head_diameter_mm", "Ø testa (mm)", .1, 30],
    ["inward_projection_mm", "Sporgenza verso il telaio (mm)", .1, 30],
    ["phase_offset_deg", "Angolo dalla pedivella destra (°)", -360, 360],
  ].map(([key, title, min, max]) => {
    const input = document.createElement("input");
    input.type = "number";
    grid.append(drivetrainField(`drivetrain-ring-${index}-bolt-${key}`, title, input));
    input.min = min;
    input.max = max;
    if (key === "count") input.step = "1";
    return [key, input];
  }));
  function availability() {
    help.hidden = grid.hidden = !enabled.checked;
    for (const input of Object.values(inputs)) input.disabled = !enabled.checked;
  }
  enabled.addEventListener("input", () => {
    availability();
    scheduleUpdate(true, enabled);
  });
  panel.append(summary, toggle, help, grid);
  return {
    panel,
    sync(saved) {
      enabled.checked = Boolean(saved);
      for (const [key, input] of Object.entries(inputs)) {
        const value = (saved ?? defaults)[key];
        if (input.valueAsNumber !== value || input.validity.badInput) input.value = value;
      }
      availability();
    },
    read() {
      return enabled.checked
        ? Object.fromEntries(Object.entries(inputs).map(([key, input]) => [key, input.valueAsNumber]))
        : undefined;
    },
  };
}

function syncDrivetrainRows(key, items) {
  const part = drivetrainParts[key];
  const container = $("#drivetrain-" + key + " .drivetrain-rows");
  if (part.rows.length !== items.length) {
    container.replaceChildren();
    part.rows = items.map((_, index) => {
      const group = document.createElement("fieldset");
      group.className = "drivetrain-row";
      const legend = document.createElement("legend");
      legend.textContent = part.title + " " + (index + 1);
      const grid = document.createElement("div");
      grid.className = "input-grid";
      const controls = {};
      for (const [field, title] of [["teeth", "Denti"], ["chainline_mm", "Linea catena (mm)"], ["thickness_mm", "Spessore (mm)"]]) {
        const input = document.createElement("input");
        input.type = "number";
        grid.append(drivetrainField(key + "-" + index + "-" + field, title, input));
        if (field === "teeth") {
          input.min = "8";
          input.max = "100";
          input.step = "1";
        }
        controls[field] = input;
      }
      const envelope = document.createElement("details");
      envelope.className = "advanced-controls";
      const summary = document.createElement("summary");
      summary.textContent = "Ingombro esterno";
      const help = document.createElement("p");
      help.textContent = "Per verificare la luce dal carro, inserisci il diametro massimo sui denti. Usa lo spessore massimo simmetrico rispetto alla linea catena.";
      const diameter = document.createElement("input");
      diameter.type = "number";
      const field = drivetrainField(key + "-" + index + "-outer_diameter_mm", "Diametro esterno (mm, se noto)", diameter);
      diameter.required = false;
      diameter.max = "1200";
      controls.outer_diameter_mm = diameter;
      envelope.append(summary, help, field);
      const remove = document.createElement("button");
      remove.type = "button";
      remove.textContent = "Rimuovi";
      remove.dataset.removeDrivetrain = key;
      remove.setAttribute("aria-label", "Rimuovi " + legend.textContent.toLowerCase());
      remove.addEventListener("click", () => adjustDrivetrainRows(key, index));
      const bolts = key === "chainrings" ? chainringBoltFields(index) : null;
      group.append(legend, grid, envelope);
      if (bolts) group.append(bolts.panel);
      group.append(remove);
      container.append(group);
      return {controls, bolts};
    });
  }
  for (const [index, item] of items.entries()) {
    const {controls, bolts} = part.rows[index];
    bolts?.sync(item.bolt_heads);
    for (const [key, input] of Object.entries(controls)) {
      const value = input.value === "" ? undefined : input.valueAsNumber;
      if (value !== item[key] || input.validity.badInput) input.value = item[key] ?? "";
    }
  }
}

function showDrivetrainGears(drivetrain, metrics) {
  const head = $("#drivetrain-gears thead");
  const body = $("#drivetrain-gears tbody");
  const labels = document.createElement("tr");
  for (const text of ["Pignone", ...drivetrain.chainrings.map((ring) => ring.teeth + " d")]) {
    const label = document.createElement("th");
    label.scope = "col";
    label.textContent = text;
    labels.append(label);
  }
  head.replaceChildren(labels);
  const ratios = new Map(metrics.combinations.map((gear) => [gear.chainring_index + ":" + gear.cog_index, gear]));
  body.replaceChildren(...drivetrain.cassette.map((cog, cogIndex) => {
    const row = document.createElement("tr");
    const label = document.createElement("th");
    label.scope = "row";
    label.textContent = cog.teeth + " d";
    row.append(label);
    for (const ringIndex of drivetrain.chainrings.keys()) {
      const gear = ratios.get(ringIndex + ":" + cogIndex);
      const cell = document.createElement("td");
      cell.textContent = gear.ratio.toFixed(2);
      const rollout = document.createElement("small");
      rollout.textContent = (gear.rollout_mm / 1000).toFixed(2) + " m";
      cell.append(rollout);
      if (ringIndex === drivetrain.selected_chainring && cogIndex === drivetrain.selected_cog) {
        cell.dataset.selected = "true";
        cell.setAttribute("aria-current", "true");
      }
      row.append(cell);
    }
    return row;
  }));
}

function syncDrivetrain(resolved, resetInputs) {
  const drivetrain = documentState.drivetrain;
  attachDrivetrain.hidden = Boolean(drivetrain);
  drivetrainDetails.hidden = !drivetrain;
  if (resetInputs || !drivetrain) {
    for (const details of drivetrainDetails.querySelectorAll("details")) details.open = false;
  }
  for (const [key, part] of Object.entries(drivetrainParts)) {
    const items = drivetrain?.[key] ?? [];
    const select = drivetrainInputs.get(part.selection);
    const labels = items.map((item, index) => (index + 1) + " · " + item.teeth + " denti");
    if (select.options.length !== labels.length || labels.some((label, index) => label !== select.options[index].text)) {
      select.replaceChildren(...labels.map((label, index) => new Option(label, index)));
    }
    syncDrivetrainRows(key, items);
  }
  for (const [key, input] of drivetrainInputs) {
    input.disabled = !drivetrain;
    const value = drivetrain?.[key] ?? "";
    if (input.value !== String(value) || input.validity.badInput) input.value = value;
  }
  if (resolved) {
    const {metrics} = resolved;
    const gear = metrics.selected;
    $("#drivetrain-ratio").textContent = gear.ratio.toFixed(2);
    $("#drivetrain-rollout").textContent = (gear.rollout_mm / 1000).toFixed(2) + " m";
    $("#drivetrain-gear-inches").textContent = gear.gear_inches.toFixed(1) + "″";
    $("#drivetrain-gain").textContent = gear.gain_ratio.toFixed(2);
    $("#drivetrain-speed-label").textContent = "Velocità a " + drivetrain.cadence_rpm + " giri/min";
    $("#drivetrain-speed").textContent = gear.speed_kph.toFixed(1) + " km/h";
    $("#drivetrain-chainline").textContent = "Linea catena selezionata · ant. " +
      metrics.front_chainline_selected_mm.toFixed(1) + " · post. " + metrics.rear_chainline_selected_mm.toFixed(1) +
      " · scarto " + metrics.chainline_offset_mm.toFixed(1) + " mm";
    $("#drivetrain-chainline-mean").textContent = "Linea media · ant. " +
      metrics.front_chainline_mean_mm.toFixed(1) + " · post. " + metrics.rear_chainline_mean_mm.toFixed(1) + " mm";
    $("#drivetrain-loop").textContent = metrics.ideal_loop_length_mm === null
      ? "Anello ideale disponibile con linee selezionate coincidenti."
      : "Anello ideale · " + metrics.ideal_loop_length_mm.toFixed(1) + " mm";
    showDrivetrainGears(drivetrain, metrics);
  }
  setDrivetrainError();
  selectDrivetrain(selectedDrivetrain);
}

function drivetrainChanges() {
  const current = documentState.drivetrain;
  if (!current) return {};
  const changes = Object.fromEntries([...drivetrainInputs]
    .map(([key, input]) => [key, Number(input.value)])
    .filter(([key, value]) => value !== current[key]));
  for (const [key, part] of Object.entries(drivetrainParts)) {
    const rows = part.rows.map(({controls, bolts}) => {
      const row = Object.fromEntries(Object.entries(controls)
        .filter(([, input]) => input.required || input.value !== "")
        .map(([name, input]) => [name, input.valueAsNumber]));
      const heads = bolts?.read();
      if (heads) row.bolt_heads = heads;
      return row;
    });
    if (rows.some((row, index) => {
      const saved = current[key][index];
      const heads = row.bolt_heads;
      return Object.keys(part.rows[index].controls).some((name) => row[name] !== saved[name])
        || Boolean(heads) !== Boolean(saved.bolt_heads)
        || Object.keys(heads ?? {}).some((name) => heads[name] !== saved.bolt_heads?.[name]);
    })) {
      changes[key] = rows;
    }
  }
  const sizing = driveSizing.changes(current.sizing);
  if (sizing !== undefined) changes.sizing = sizing;
  const derailleur = rearDerailleur.changes(current.rear_derailleur);
  if (derailleur !== undefined) changes.rear_derailleur = derailleur;
  const front = frontDerailleur.changes(current.front_derailleur);
  if (front !== undefined) changes.front_derailleur = front;
  const shoes = pedalFit.changes(current.pedal_fit);
  if (shoes !== undefined) changes.pedal_fit = shoes;
  return changes;
}

const massStates = {current: "Registrata", missing: "Sconosciuta", stale: "Da rivedere", orphan: "Elemento assente"};
const massGroups = {bike: "Bici", rider: "Ciclista", cargo: "Carico", combined: "Insieme"};
const massLabels = {
  frame: "Telaio", front_wheel: "Ruota anteriore", rear_wheel: "Ruota posteriore",
  accessory_mounts: "Attacchi e accessori", fender_set: "Parafanghi e aste", frame_pump: "Pompa da telaio", rear_rack: "Portapacchi posteriore",
  front_brake: "Freno anteriore", rear_brake: "Freno posteriore", rear_derailleur: "Deragliatore posteriore",
  fork: "Forcella", headset: "Serie sterzo", spacers: "Distanziali", stem: "Attacco", handlebar: "Manubrio",
  seatpost: "Reggisella", saddle: "Sella", crankset: "Guarnitura", cassette: "Cassetta",
  front_derailleur: "Deragliatore anteriore e attacco",
  pedal_left: "Pedale sinistro", pedal_right: "Pedale destro",
};

function massRowLabel(row) {
  return row.type === "load" ? row.label : massLabels[row.id] ?? row.label;
}

function massDisplayStatus(row) {
  return row.status === "current" && row.unit_mass_g === null ? "missing" : row.status;
}

function kg(grams) {
  return (grams / 1000).toFixed(3) + " kg";
}

function massDefinitionList(container, rows) {
  container.replaceChildren();
  for (const [title, text] of rows) {
    const term = document.createElement("dt");
    const description = document.createElement("dd");
    term.textContent = title;
    description.textContent = text;
    container.append(term, description);
  }
}

function setMassError(message = "", dialog = false) {
  const error = $(dialog ? "#mass-editor-error" : "#mass-error");
  error.textContent = message;
  error.hidden = !message;
}

function selectMassItem(key = massItem.value) {
  massItem.value = massRows.has(key) ? key : massRows.keys().next().value ?? "";
  const row = massRows.get(massItem.value);
  const selected = $("#mass-item-status");
  selected.dataset.status = row ? massDisplayStatus(row) : "";
  const basis = {measured: "Misurata", declared: "Dichiarata", calculated: "Calcolata"}[row?.record?.basis];
  const grams = row?.unit_mass_g ?? row?.record?.mass_g;
  selected.textContent = row ? [
    massStates[massDisplayStatus(row)], basis, Number.isFinite(grams) ? grams.toFixed(1) + " g per unità" : null,
    row.quantity > 1 ? "Quantità " + row.quantity : null, row.variant,
    row.record?.source ? "Fonte " + row.record.source : null,
  ].filter(Boolean).join(" · ") : "Distinta vuota.";
  $("#reconfirm-mass").hidden = row?.status !== "stale" || row.type !== "inventory";
  $("#remove-mass-item").hidden = row?.type !== "load";
}

function syncMassReport(report, resetInputs) {
  massReport = report;
  attachMass.hidden = Boolean(report);
  $("#mass-details").hidden = !report;
  setMassError();
  if (resetInputs || !report) {
    massRows = new Map();
    massItem.replaceChildren();
    for (const details of massPanel.querySelectorAll("details")) details.open = false;
  }
  if (!report) return;
  const previous = massItem.value;
  massRows = new Map();
  massItem.replaceChildren();
  for (const [type, title, rows] of [
    ["inventory", "Componenti modellati", report.inventory],
    ["orphan", "Componenti assenti", report.orphan_components],
    ["load", "Componenti extra, ciclista e carico", report.loads],
  ]) {
    if (!rows.length) continue;
    const group = document.createElement("optgroup");
    group.label = title;
    for (const row of rows) {
      const key = type + ":" + row.id;
      const item = {...row, type};
      massRows.set(key, item);
      group.append(new Option(massRowLabel(item) + " · " + massStates[massDisplayStatus(row)], key));
    }
    massItem.append(group);
  }
  selectMassItem(previous);
  const hasEntries = (key) => key === "bike" || key === "combined" || report.loads.some((row) => row.category === key);
  massDefinitionList($("#mass-summary"), Object.entries(massGroups).map(([key, label]) => {
    if (!hasEntries(key)) return [label, "Nessuna voce"];
    const group = report.groups[key];
    if (group.mass_g !== null) return [label, kg(group.mass_g)];
    const missingCount = group.missing_count - group.stale_count;
    const missing = missingCount ? missingCount + " mancanti" : "";
    const stale = group.stale_count ? group.stale_count + " da rivedere" : "";
    return [label, [kg(group.known_mass_g) + " noti", "totale sconosciuto", missing, stale].filter(Boolean).join(" · ")];
  }));
  const center = (group) => group.center_of_mass_mm
    ? group.center_of_mass_mm.map((value, index) => ["X", "Y", "Z"][index] + " " + value.toFixed(1)).join(" · ") + " mm"
    : "Dati insufficienti";
  const loads = report.ground_loads;
  massSupport.sync(report.ground_support);
  const reaction = (side) => {
    if (!loads) return "Dati insufficienti";
    const nominal = loads[side + "_load_N"].toFixed(1) + " N";
    const interval = loads[side + "_load_interval_N"];
    return interval ? nominal + " · da " + interval[0].toFixed(1) + " a " + interval[1].toFixed(1) + " N"
      : nominal + " · intervallo non disponibile";
  };
  massDefinitionList($("#mass-load-results"), [
    ...Object.entries(massGroups).map(([key, label]) => [label, hasEntries(key) ? center(report.groups[key]) : "Nessuna voce"]),
    ["Reazione anteriore", reaction("front")],
    ["Reazione posteriore", reaction("rear")],
  ]);
  const warning = $("#mass-load-warning");
  warning.hidden = !loads?.outside_support;
  warning.textContent = loads?.outside_support
    ? "Baricentro fuori dal tratto tra i contatti. Una reazione negativa indica perdita dell’equilibrio a due appoggi."
    : "";
}

function syncMassControls(ready) {
  const item = massRows.get(massItem.value);
  attachMass.disabled = !ready;
  massSupport.setReady(ready && Boolean(massReport));
  massItem.disabled = !massReport;
  $("#edit-mass").disabled = !ready || !item || item.type === "orphan";
  $("#reconfirm-mass").disabled = !ready;
  $("#remove-mass-item").disabled = !ready;
  for (const id of ["add-mass-item", "mass-report-json", "mass-report-csv"]) $("#" + id).disabled = !ready || !massReport;
  for (const id of ["mass-edit-controls", "cancel-mass-edit", "apply-mass-edit"]) $("#" + id).disabled = replacing;
}

function syncMassEditorFields() {
  const calculated = $("#mass-basis").value === "calculated";
  $("#mass-measured-field").hidden = calculated;
  $("#mass-uncertainty-field").hidden = calculated;
  $("#mass-calculated-details").hidden = !calculated;
  $("#mass-center-fields").hidden = !$("#mass-center-basis").value;
}

function openMassEditor(row = null) {
  massEdit = {key: massItem.value, row};
  const record = row?.record;
  const load = !row || row.type === "load";
  $("#mass-editor-title").textContent = row ? "Dati di massa · " + massRowLabel(row) : "Aggiungi elemento";
  $("#mass-extra-fields").hidden = !load;
  $("#mass-quantity-field").hidden = !load;
  for (const [id, value] of Object.entries({
    label: load ? row?.label : null, category: load ? row?.category ?? "extra_component" : null,
    basis: record?.basis ?? "declared", value: record?.mass_g, source: record?.source,
    quantity: record?.quantity ?? 1, variant: record?.variant, uncertainty: record?.mass_uncertainty_g,
    "center-basis": record?.center_basis, "center-source": record?.center_source,
    "center-x": record?.center_mm?.[0], "center-y": record?.center_mm?.[1], "center-z": record?.center_mm?.[2],
    "center-uncertainty-x": record?.center_uncertainty_mm?.[0],
    "center-uncertainty-y": record?.center_uncertainty_mm?.[1],
    "center-uncertainty-z": record?.center_uncertainty_mm?.[2],
    material: record?.material?.name, density: record?.material?.density_g_cm3,
    "density-uncertainty": record?.material?.density_uncertainty_g_cm3, "material-source": record?.material?.source,
    volume: record?.volume_mm3, "volume-uncertainty": record?.volume_uncertainty_mm3, "volume-source": record?.volume_source,
  })) $("#mass-" + id).value = value ?? "";
  $("#mass-physical-volume").checked = record?.volume_basis === "qualified_physical";
  for (const details of massEditor.querySelectorAll("details")) details.open = false;
  syncMassEditorFields();
  setMassError("", true);
  massEditor.showModal();
  $(load ? "#mass-label" : "#mass-basis").focus();
}

function massValue(id, required = false) {
  const input = $("#mass-" + id);
  input.removeAttribute("aria-invalid");
  const raw = input.value.trim();
  if (!input.validity.valid || (required && !raw)) {
    input.setAttribute("aria-invalid", "true");
    revealControl(input, true);
    throw new Error("Compila il campo evidenziato con un valore valido.");
  }
  if (!raw) return null;
  return input.type === "number" ? input.valueAsNumber : raw;
}

function massRecordFromEditor() {
  const basis = massValue("basis", true);
  const calculated = basis === "calculated";
  const mass = calculated ? null : massValue("value");
  const centerBasis = massValue("center-basis");
  const record = {
    basis, source: massValue("source", calculated || mass !== null) ?? "Da rilevare",
    quantity: massValue("quantity", true), variant: massValue("variant"),
    mass_g: mass, mass_uncertainty_g: calculated ? null : massValue("uncertainty"),
    center_basis: centerBasis,
  };
  if (centerBasis) {
    record.center_mm = ["x", "y", "z"].map((axis) => massValue("center-" + axis, true));
    record.center_source = massValue("center-source", true);
    const uncertainty = ["x", "y", "z"].map((axis) => "center-uncertainty-" + axis);
    if (uncertainty.some((id) => $("#mass-" + id).value || $("#mass-" + id).validity.badInput)) {
      record.center_uncertainty_mm = uncertainty.map((id) => massValue(id, true));
    }
  }
  if (calculated) {
    const qualified = $("#mass-physical-volume");
    if (!qualified.checked) {
      qualified.setAttribute("aria-invalid", "true");
      revealControl(qualified, true);
      throw new Error("Conferma che il volume è un dato fisico qualificato.");
    }
    record.volume_basis = "qualified_physical";
    record.volume_mm3 = massValue("volume", true);
    record.volume_source = massValue("volume-source", true);
    record.volume_uncertainty_mm3 = massValue("volume-uncertainty");
    record.material = {
      name: massValue("material", true), density_g_cm3: massValue("density", true),
      density_uncertainty_g_cm3: massValue("density-uncertainty"), source: massValue("material-source", true),
    };
  }
  return record;
}

function commitMassChanges(changes, message, onSuccess, onError) {
  setMassError();
  if (documentState.mass_properties) {
    return commitProjectEdit("project.geometry", {mass_properties_changes: changes}, message, onSuccess, onError);
  }
  return commitProjectEdit("assembly.mass_properties", {changes}, message, onSuccess, onError);
}

function massCsv(report) {
  const columns = [
    "row_type", "id", "label", "category", "variant", "quantity", "status", "unit_mass_g", "known_mass_g",
    "mass_min_g", "mass_max_g", "center_x_mm", "center_y_mm", "center_z_mm", "record_json",
  ];
  const quote = (value) => {
    let text = value == null ? "" : String(value);
    if (typeof value === "string" && (/[\t\r\n]/.test(text.match(/^\s*/u)[0]) || /^[=+\-@−]/u.test(text.trimStart()))) {
      text = "'" + text;
    }
    return '"' + text.replaceAll('"', '""') + '"';
  };
  const lines = [columns.map(quote).join(",")];
  for (const [type, rows] of [["inventory", report.inventory], ["orphan", report.orphan_components], ["load", report.loads]]) {
    for (const row of rows) {
      lines.push([
        type, row.id, row.label, row.category, row.variant, row.quantity, row.status, row.unit_mass_g, row.known_mass_g,
        ...(row.mass_interval_g ?? [null, null]), ...(row.center_mm ?? [null, null, null]), row.record && JSON.stringify(row.record),
      ].map(quote).join(","));
    }
  }
  return lines.join("\r\n") + "\r\n";
}

for (const [position, title] of [["front", "Ruota anteriore"], ["rear", "Ruota posteriore"]]) {
  const select = document.createElement("button");
  select.type = "button";
  select.dataset.selectWheel = position;
  select.textContent = title;
  select.addEventListener("click", () => {
    selectedWheel = position;
    applyWheelView();
  });
  wheelPanel.append(select);
}
for (const position of ["front", "rear"]) {
  const details = document.createElement("div");
  details.dataset.wheelDetails = position;
  const grid = document.createElement("div");
  grid.className = "input-grid";
  wheelInputs[position] = {};
  for (const [key, title] of [
    ["tire_bsd_mm", "BSD gomma"], ["rim_bsd_mm", "BSD cerchio"],
    ["tire_height_mm", "Altezza gomma"], ["tire_width_mm", "Larghezza gomma"],
    ["rim_internal_width_mm", "Canale cerchio"], ["rim_width_mm", "Larghezza cerchio"],
    ["rim_depth_mm", "Altezza profilo cerchio"], ["hub_old_mm", "OLD mozzo"],
    ["hub_diameter_mm", "Diametro mozzo"], ["axle_diameter_mm", "Diametro asse"],
  ]) {
    const label = document.createElement("label");
    label.textContent = title;
    const control = document.createElement("input");
    control.type = "number";
    control.step = "any";
    control.required = true;
    wheelInputs[position][key] = control;
    label.append(control);
    grid.append(label);
  }
  const visibility = document.createElement("label");
  const checkbox = document.createElement("input");
  checkbox.type = "checkbox";
  checkbox.checked = true;
  checkbox.addEventListener("input", () => drawingParts.setWheelVisible(position, checkbox.checked));
  wheelVisibility[position] = checkbox;
  visibility.append(checkbox, " Mostra nel disegno");
  details.append(visibility, grid);
  wheelPanel.append(details);
}
const groundInfo = document.createElement("p");
wheelPanel.append(groundInfo);
wheelsPanel.append(wheelPanel);

function applyWheelView() {
  for (const button of wheelPanel.querySelectorAll("[data-select-wheel]")) {
    button.setAttribute("aria-pressed", String(button.dataset.selectWheel === selectedWheel));
  }
  for (const details of wheelPanel.querySelectorAll("[data-wheel-details]")) {
    details.hidden = details.dataset.wheelDetails !== selectedWheel;
  }
  for (const element of drawing.querySelectorAll("[data-wheel]")) {
    const position = element.dataset.wheel.split(".")[1];
    element.setAttribute("visibility", wheelVisibility[position].checked ? "visible" : "hidden");
    element.classList.toggle("selected-wheel", Boolean(documentState?.wheels) && position === selectedWheel);
  }
}

const planChainlineMode = $("#plan-chainline-mode");
const planChainlineShow = $("#plan-chainline-show");

function syncPlanChainline(metrics, resetInputs) {
  const detail = $("#plan-chainline");
  if (resetInputs) {
    detail.open = false;
    planChainlineMode.value = "active";
    planChainlineShow.checked = false;
  }
  detail.hidden = renderedView !== "top" || !metrics;
  if (detail.hidden) return;
  const mean = planChainlineMode.value === "mean";
  const front = mean ? metrics.front_chainline_mean_mm : metrics.front_chainline_selected_mm;
  const rear = mean ? metrics.rear_chainline_mean_mm : metrics.rear_chainline_selected_mm;
  $("#plan-chainline-front-label").textContent = mean ? "Media corone" : "Corona attiva";
  $("#plan-chainline-rear-label").textContent = mean ? "Media pignoni" : "Pignone attivo";
  $("#plan-chainline-front").textContent = front.toFixed(1) + " mm";
  $("#plan-chainline-rear").textContent = rear.toFixed(1) + " mm";
  const offset = Math.abs(front - rear) < 0.05 ? 0 : front - rear;
  $("#plan-chainline-offset").textContent = (offset > 0 ? "+" : "") + offset.toFixed(1) + " mm";
  $("#plan-chainline-help").textContent = mean
    ? "Medie delle distanze di tutte le corone e di tutti i pignoni dal piano mediano, verso il lato trasmissione."
    : "Distanze dal piano mediano alla corona e al pignone attivi, verso il lato trasmissione.";
  for (const layer of drawing.querySelectorAll("[data-plan-chainline]")) {
    if (planChainlineShow.checked && layer.dataset.planChainline === planChainlineMode.value) {
      layer.removeAttribute("display");
    } else {
      layer.setAttribute("display", "none");
    }
  }
}

for (const control of [planChainlineMode, planChainlineShow]) {
  control.addEventListener("change", () => syncPlanChainline(lastResult?.drivetrain?.metrics, false));
}

function addModeSelector(section, key, id, labelText, choices, helpText) {
  const container = document.createElement("div");
  container.className = "control-mode";
  const label = document.createElement("label");
  label.className = "editor-label";
  label.htmlFor = id;
  label.textContent = labelText;
  const select = document.createElement("select");
  select.id = id;
  const help = document.createElement("p");
  help.id = id + "-help";
  select.setAttribute("aria-describedby", help.id);
  for (const [value, text] of choices) select.add(new Option(text, value));
  select.addEventListener("change", () => {
    const value = select.value;
    select.value = constraints[key];
    editConstraints({[key]: value});
  });
  modeSelectors.set(key, {select, help, helpText});
  container.append(label, select, help);
  section.append(container);
}

const rearGapHint = document.createElement("p");
rearGapHint.id = "rear-wheel-gap-hint";
rearGapHint.className = "dimension-hint";
const rearGapStudy = "Distanza minima in vista laterale tra la gomma circolare di studio e il piantone o la scatola del movimento centrale.";
const rearGapBodies = new Map([["seat_tube", "piantone"], ["bb_shell", "scatola del movimento centrale"]]);
const rearGapReasons = new Map([
  ["Seat tube outline exceeds the rear gap resolution limit", "La variazione di sezione è troppo rapida per calcolare la distanza con la precisione prevista."],
  ["Seat tube bend radius must exceed its radius", "Il raggio di piega del piantone deve superare il raggio della sua sezione."],
  ["Rear axle must remain behind the complete seat tube and BB", "L’asse posteriore deve trovarsi dietro l’intero profilo del piantone e del movimento centrale."],
  ["Rear axle is inside modeled seat tube or BB", "L’asse posteriore si trova all’interno del profilo di studio del piantone o del movimento centrale."],
  ["Rear wheel gap and ground height have no unique valid solution", "Nessuna posizione univoca per questa distanza e altezza. Prova quote più vicine a quelle precedenti."],
  ["Chainstay and BB drop are derived from rear gap and ground height", "Carro diretto e BB drop sono calcolati dalla distanza ruota–piantone e dall’altezza. Scegli Carro diretto per spostare l’asse."],
  ["Axle-to-seat control requires an available reference on a standard seat tube", "Usa il piantone standard per impostare la distanza asse–piantone."],
  ["Axle-to-seat control requires the standard seat tube", "Scegli una quota diretta del carro prima di applicare un profilo personalizzato al piantone."],
  ["Axle-to-seat control conflicts with top tube angle when the seat joint is inset", "Con il giunto arretrato, scegli un riferimento anteriore diverso dall’inclinazione dell’orizzontale per pilotare anche la piega."],
  ["Combined axle-to-seat and saddle XY require an independent front control", "Per pilotare insieme piega e coordinate sella, scegli un riferimento anteriore indipendente, per esempio Reach + stack."],
  ["Axle-to-seat and saddle XY have no unique valid solution", "Le quote asse–piantone e sella non individuano una piega univoca. Prova valori più vicini a quelli precedenti."],
  ["Changing the seat bend conflicts with saddle-to-handlebar distance control", "Per cambiare la piega, scegli un riferimento anteriore diverso dalle distanze sella–manubrio."],
  ["Axle-to-seat distance has no unique offset in the supported range", "Queste quote non individuano una piega univoca. Prova una distanza o un carro più vicini al valore precedente."],
  ["Seat bend offset is derived when axle-to-seat distance drives the geometry", "L’offset della piega è calcolato. Scegli Carro diretto o Carro orizzontale per modificarlo indipendentemente."],
  ["Chainstay is derived when rear wheel gap drives the geometry", "La distanza ruota–piantone governa l’asse posteriore. Scegli Carro diretto prima di spostare l’asse."],
  ["Pedal axle height requires a mounted drivetrain", "Aggiungi la trasmissione per impostare l’altezza minima dell’asse pedale."],
  ["Rear wheel gap must be finite", "Inserisci una distanza ruota–piantone valida."],
  ["Rear wheel gap is outside the supported branch", "Distanza fuori dal campo calcolabile. Inserisci un valore più vicino alla quota precedente."],
  ["Rear wheel gap has no solution on the supported branch", "Nessuna posizione dell’asse calcolabile per questa distanza. Prova un altro valore."],
]);

function geometryErrorMessage(error) {
  const message = error.message;
  if (message === "Adjacent chainring bolt heads overlap or touch") {
    return "Le teste dei bulloni si toccano. Controlla il diametro delle teste, il giro bulloni e il loro numero.";
  }
  if (message === "Sprocket outer diameter must cover its pitch circle") {
    return "Il diametro esterno deve coprire la circonferenza primitiva. Controlla diametro, denti e passo della catena.";
  }
  if (message.includes("Bridge axle distance is unreachable on these stays")) {
    return constraints.frame_locked
      ? "Il ponticello non può riprendere la quota dall’asse in questa posizione. Riporta lo slider verso la posizione precedente e riprova."
      : "La distanza dall’asse al centro del ponticello non è raggiungibile. Controlla la quota in Tubi e costruzione.";
  }
  if (message.startsWith("Fork travel must be positive")) {
    return "Inserisci una corsa positiva e una compressione compresa tra zero e la corsa.";
  }
  if (message.startsWith("Fork travel exceeds")) {
    return "Riduci la corsa o aumenta la lunghezza asse–corona a forcella estesa nelle quote del telaio.";
  }
  if (message.startsWith("Seat joint inset must keep")) {
    return "Riduci il risalto. Il giunto deve restare sul tratto diritto superiore del piantone.";
  }
  if (axleSeatModes.has(constraints.rear_mode) && seatingControlsSeatAngle() && /Locked geometry fields cannot change: .*seat_angle/.test(message)) {
    return "L’angolo del piantone è bloccato. Sbloccalo per aggiornare insieme la piega e le coordinate sella.";
  }
  if (axleSeatModes.has(constraints.rear_mode) && /Locked geometry fields cannot change: .*seat_bend_offset/.test(message)) {
    return "L’offset della piega è bloccato. Sbloccalo in Tubi e costruzione per cambiare la distanza asse–piantone.";
  }
  if (constraints.rear_mode === rearGapKey && /Locked geometry fields cannot change: .*bb_drop/.test(message)) {
    return "Il BB drop è bloccato. Sbloccalo nelle quote calcolate per modificare la distanza o l’altezza.";
  }
  if (constraints.rear_mode === rearGapKey && /Locked geometry fields cannot change: .*chainstay/.test(message)) {
    return "Il carro diretto è bloccato. Sbloccalo nelle quote calcolate per impostare la distanza.";
  }
  if (message === "Handlebar distances have no stable solution on the current side of the saddle line") {
    return "Le due distanze non individuano una posizione stabile del manubrio. Prova valori più vicini alle quote precedenti.";
  }
  if (/^Hand distance must be positive|^Hand position must be away/.test(message)) {
    return "Imposta una distanza BB–mani positiva e un angolo maggiore di −180° e al massimo 180°.";
  }
  if ([handlebarMode, barDistancesMode, handMode].includes(constraints.mode) && /Locked geometry fields cannot change: .*(reach|stack)/.test(message)) {
    return "La posizione del manubrio richiede di spostare lo sterzo. Sblocca il telaio o le quote reach e stack interessate.";
  }
  return rearGapReasons.get(message) ?? seatingPositionErrors.get(message) ?? message;
}
const handContactLink = document.createElement("button");
handContactLink.type = "button";
handContactLink.className = "hand-contact-link";
handContactLink.textContent = "Modifica il punto di presa";
handContactLink.hidden = true;
handContactLink.addEventListener("click", () => {
  const control = documentState.front_end.handlebar_kind === "drop"
    ? dropHandPosition : frontEndInputs.get("hand_offset_x_mm");
  revealControl(control, true);
});
const geometrySections = new Map();
const geometryDelta = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 3, signDisplay: "always"});
let lastDerivedDeltas = new Map();
const legacyTubeSections = [];
for (const [title, entries] of groups) {
  const section = document.createElement("section");
  section.className = "group";
  const heading = document.createElement("h3");
  heading.textContent = title;
  section.append(heading);
  if (title === "Piantone" || title === "Catalogo tubi") legacyTubeSections.push(section);
  if (title === "Posizione") {
    addModeSelector(section, "mode", "control-mode", "Quote di riferimento anteriori",
      Object.entries(modeOptions).map(([key, [label]]) => [key, label]),
      (value) => [
        modeOptions[value][2],
        !documentState?.front_end ? "Aggiungi forcella e cockpit per pilotare dal manubrio." : null,
        value !== handMode && !documentState?.seating ? "Per le due distanze monta anche una sella." : null,
      ].filter(Boolean).join(" "));
  }
  if (title === "Carro e movimento") {
    addModeSelector(section, "rear_mode", "rear-mode", "Quota di riferimento del carro",
      [["chainstay", "Carro diretto"], ["rear_horizontal", "Carro orizzontale"], [rearGapKey, "Distanza ruota–piantone"],
        ["rear_axle_seat_direct", "Asse–piantone + carro diretto"], ["rear_axle_seat_horizontal", "Asse–piantone + carro orizzontale"]],
      (value) => axleSeatModes.has(value)
        ? "Perpendicolare dall’asse al prolungamento del bordo posteriore del tratto superiore. BikeCraft calcola l’offset della piega."
        : value === rearGapKey
        ? "La distanza resta fissa quando cambiano piantone, pneumatico o BB drop."
        : "Distanza dal BB all’asse posteriore, diretta o proiettata in orizzontale sul telaio."
          + (documentState && !Number.isFinite(geometryControls[axleSeatKey]) ? " La quota asse–piantone richiede un piantone standard con riferimento disponibile." : ""));
    modeSelectors.get("rear_mode").select.setAttribute("aria-describedby", "rear-mode-help " + rearGapHint.id);
    addModeSelector(section, "bb_mode", "bb-mode", "Quota di riferimento del BB",
      [["bb_drop", "BB drop"], ["bb_height", "Altezza da terra"], [pedalHeightKey, "Pedale al punto più basso"]],
      (value) => {
        if (value === pedalHeightKey) return "Altezza da terra dell’asse pedale nel punto più basso della rotazione. Rimane fissa cambiando ruote o lunghezza pedivella.";
        return "Il drop è riferito all’asse posteriore. L’altezza da terra considera ruote e assetto."
          + (documentState?.drivetrain ? "" : " Aggiungi una trasmissione per usare l’altezza dell’asse pedale.");
      });
  }
  const advanced = document.createElement("details");
  advanced.className = "advanced-controls";
  const advancedSummary = document.createElement("summary");
  advancedSummary.textContent = "Modalità e quote calcolate";
  advanced.append(advancedSummary);
  for (const mode of [...section.querySelectorAll(".control-mode")]) advanced.append(mode);
  const derivedGrid = document.createElement("div");
  derivedGrid.className = "input-grid";
  advanced.append(derivedGrid);
  const grid = document.createElement("div");
  grid.className = "input-grid";
  if (["Posizione", "Carro e movimento"].includes(title)) {
    const deltas = document.createElement("ul");
    deltas.className = "geometry-deltas";
    deltas.hidden = true;
    deltas.setAttribute("aria-label", "Variazioni delle quote calcolate");
    advanced.append(deltas);
    geometrySections.set(title, {grid, derivedGrid, deltas});
  }
  for (const [key, title] of entries) {
    const field = document.createElement("div");
    field.className = "geometry-field";
    const label = document.createElement("label");
    label.id = "label-" + key;
    label.htmlFor = "field-" + key;
    label.textContent = title;
    let control;
    if (tubeFields.has(key)) {
      field.classList.add("wide");
      control = document.createElement("select");
    } else if (key === "chainstay_layout") {
      field.classList.add("wide");
      control = document.createElement("select");
      control.add(new Option("Due foderi tubolari", "tubular"));
      control.add(new Option("Yoke schematico", "legacy_yoke"));
    } else {
      control = document.createElement("input");
      control.type = "number";
      control.step = "any";
      control.required = !["rear_tire_width", "bb_bore", "head_upper_od"].includes(key);
    }
    control.id = "field-" + key;
    inputs.set(key, control);
    field.append(label);
    if (control.type === "number" && !derivedFields.has(key)) {
      const row = document.createElement("div");
      row.className = "dimension-control";
      const button = document.createElement("button");
      button.type = "button";
      button.className = "dimension-lock";
      button.dataset.lockField = key;
      button.setAttribute("aria-label", "Blocca " + title);
      const icon = document.createElement("span");
      icon.className = "lock-icon";
      icon.setAttribute("aria-hidden", "true");
      button.append(icon);
      button.addEventListener("click", () => {
        const locked = constraints.locked_fields;
        editConstraints({locked_fields: locked.includes(key) ? locked.filter((field) => field !== key) : [...locked, key]});
      });
      lockButtons.set(key, button);
      row.append(control, button);
      field.append(row);
    } else {
      field.append(control);
    }
    if (key === "head_upper_od") {
      field.classList.add("wide");
      const help = document.createElement("small");
      help.id = "head-taper-help";
      help.textContent = "Lascia vuoto per uno sterzo cilindrico. Con due diametri diversi, l’esterno varia linearmente. Il foro interno resta cilindrico.";
      field.append(help);
      control.setAttribute("aria-describedby", help.id);
    }
    if (key === "seat_joint_inset") {
      field.classList.add("wide");
      control.min = "0";
      const help = document.createElement("small");
      help.id = "seat-joint-inset-help";
      help.textContent = "Distanza dalla sommità al giunto con l’orizzontale, lungo il tratto diritto del piantone.";
      field.append(help);
      control.setAttribute("aria-describedby", help.id);
    }
    if (key === rearGapKey) {
      field.classList.add("wide");
      control.setAttribute("aria-describedby", rearGapHint.id);
      field.append(rearGapHint);
    }
    grid.append(field);
  }
  section.append(grid);
  if (title === "Sterzo e giunzioni") {
    const taper = document.createElement("details");
    taper.className = "advanced-controls";
    const summary = document.createElement("summary");
    summary.textContent = "Conicità dello sterzo";
    taper.append(summary, inputs.get("head_upper_od").closest(".geometry-field"));
    section.append(taper);
  }
  if (title === "Posizione") section.append(handContactLink);
  if (geometrySections.has(title)) {
    section.append(advanced);
    geometryPanel.append(section);
  } else if (title === "Ruote e forcella") {
    heading.textContent = "Dimensioni forcella";
    cockpitPanel.append(section);
  } else tubesPanel.append(section);
}
// Construction and wheel dimensions have one canonical home in the inspector.
const construction = document.createElement("section");
construction.className = "group";
construction.innerHTML = '<h3>Movimento centrale</h3><div class="input-grid"></div>';
for (const key of ["bb_width", "bb_bore", "bb_od"]) {
  construction.lastChild.append(inputs.get(key).closest(".geometry-field"));
}
$("#rear-stock-controls").prepend(inputs.get("rear_old").closest(".geometry-field"));
$("#rear-stock-controls").append(inputs.get("chainstay_layout").closest(".geometry-field"));
tubesPanel.append(construction);
const frameWheels = document.createElement("div");
frameWheels.className = "input-grid";
for (const key of wheelDriven) frameWheels.append(inputs.get(key).closest(".geometry-field"));
wheelsPanel.prepend(frameWheels);
const mountedWheelHint = document.createElement("p");
mountedWheelHint.textContent = "Modifica le gomme montate scegliendo la ruota qui sotto.";
wheelsPanel.prepend(mountedWheelHint);

function tubeOverride(role) {
  return lastResult?.effective_geometry.tube_overrides?.[role];
}

function customizedTubeRole(key) {
  const role = key.startsWith("seat_") && ["seat_od", "seat_wall", "seat_bend_height", "seat_bend_offset"].includes(key)
    ? "seat_tube" : key;
  return Boolean(tubeOverride(role));
}

function selectedTube() {
  return lastResult?.tubing?.[tubeMember.value];
}

function formatTubeLength(value) {
  return Number(value.toFixed(2)).toLocaleString("it-IT") + " mm";
}

function drawTubeSection() {
  const tube = selectedTube();
  const sample = tube?.stations?.[tubeSectionStation.value];
  if (!sample) return;
  const svg = $("#tube-section-diagram");
  const section = sample.section;
  const points = section.outer;
  const x = points.map(([u]) => u);
  const y = points.map(([, v]) => -v);
  const margin = Math.max(Math.max(...x) - Math.min(...x), Math.max(...y) - Math.min(...y)) / 8;
  svg.setAttribute("viewBox", [Math.min(...x) - margin, Math.min(...y) - margin,
    Math.max(...x) - Math.min(...x) + 2 * margin, Math.max(...y) - Math.min(...y) + 2 * margin].join(" "));
  const contour = document.createElementNS("http://www.w3.org/2000/svg", "path");
  const path = (outline) => "M " + outline.map(([u, v]) => u + " " + (-v)).join(" L ") + " Z";
  contour.setAttribute("d", path(section.outer) + " " + path(section.inner));
  contour.setAttribute("fill-rule", "evenodd");
  contour.setAttribute("fill", "#395e4d");
  svg.replaceChildren(contour);
  const dimensions = section.kind === "aero"
    ? "Diametro posteriore " + formatTubeLength(section.width_mm) + " · Corda " + formatTubeLength(section.height_mm)
    : "Sezione " + formatTubeLength(section.width_mm) + " × " + formatTubeLength(section.height_mm);
  $("#tube-section-size").textContent = [
    dimensions,
    "Parete nominale " + formatTubeLength(section.wall_mm),
    "Dal riferimento del grezzo " + formatTubeLength(sample.stock_s_mm),
  ].join(" · ");
  $("#tube-section-stock").textContent = "Scarto iniziale " + formatTubeLength(tube.trim_start_mm) +
    " · Scarto finale " + formatTubeLength(Math.max(0, tube.trim_end_mm));
}

function syncTubeInspector(reset = false) {
  if (reset) {
    tubeMember.value = "top_tube";
    tubeSection.open = false;
    tubeSectionPositions.clear();
  }
  const top = tubeMember.querySelector('option[value="top_tube"]');
  top.disabled = Boolean(lastResult?.effective_geometry.topology?.omit_top_tube);
  if (top.disabled && tubeMember.value === "top_tube") tubeMember.value = "down_tube";
  const role = tubeMember.value;
  seatSleeve.sync(role === "seat_tube", lastResult, reset);
  const override = tubeOverride(role);
  const resolved = selectedTube();
  const samples = resolved?.stations ?? [];
  $("#tube-profile-state").textContent = override
    ? [tubeKinds[override.stations[0].kind], "Profilo personalizzato",
      resolved && "Lunghezza sviluppata " + formatTubeLength(resolved.path.length_mm)].filter(Boolean).join(" · ")
    : role === "seat_tube" ? "Profilo standard del piantone" : ["Profilo di catalogo", lastResult?.effective_geometry[role].code].filter(Boolean).join(" · ");
  const envelope = $("#tube-envelope-status");
  envelope.hidden = !resolved?.continuous_envelope;
  envelope.textContent = resolved?.continuous_envelope?.status === "separated"
    ? "Modello analitico senza auto-intersezioni."
    : "Controllo delle auto-intersezioni inconcludente.";
  const wall = $("#tube-wall-bound");
  const bound = resolved?.minimum_section_wall_bound_mm;
  wall.hidden = !Number.isFinite(bound);
  wall.textContent = wall.hidden ? "" : "Limite inferiore della parete in sezione · " +
    (bound < 0.001 ? "< 0,001 mm" : (Math.floor(bound * 1000) / 1000).toLocaleString("it-IT", {maximumFractionDigits:3}) + " mm");
  tubeSection.hidden = !samples.length;
  tubeSectionStation.replaceChildren(...samples.map((sample, index) => {
    const label = index === 0 ? "Inizio" : index === samples.length - 1 ? "Fine" : "Stazione " + (index + 1);
    return new Option(label + " · " + formatTubeLength(sample.s_mm), index);
  }));
  if (samples.length) {
    tubeSectionStation.value = Math.min(tubeSectionPositions.get(role) ?? 0, samples.length - 1);
    drawTubeSection();
  }
  const isSelected = !rearContext && inspectorPanels.get("panel-tubes").panel.open;
  for (const member of drawing.querySelectorAll("[data-tube]")) {
    member.classList.toggle("selected-tube", isSelected && member.dataset.tube === role);
  }
}

function tubeNumber(key, label, value, minimum, maximum) {
  const field = document.createElement("label");
  field.textContent = label;
  const control = document.createElement("input");
  control.type = "number";
  control.step = "any";
  control.required = true;
  control.min = minimum;
  control.max = maximum;
  control.dataset.tubeValue = key;
  control.value = value;
  field.append(control);
  return field;
}

function sectionFields(station) {
  return [
    tubeNumber("width_mm", "Larghezza (mm)", station.width_mm, 0, 200),
    tubeNumber("height_mm", "Altezza (mm)", station.height_mm, 0, 200),
    tubeNumber("wall_mm", "Parete (mm)", station.wall_mm, 0, 100),
    tubeNumber("corner_radius_mm", "Raggio angoli (mm)", station.corner_radius_mm ?? 0, 0, 100),
  ];
}

function tubeDraftRow(fields, removable) {
  const row = document.createElement("fieldset");
  row.className = "tube-row";
  const legend = document.createElement("legend");
  const grid = document.createElement("div");
  grid.className = "input-grid tube-edit-grid";
  grid.append(...fields);
  row.append(legend, grid);
  if (removable) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = "Rimuovi";
    button.addEventListener("click", () => {
      const target = row.nextElementSibling ?? row.previousElementSibling;
      row.remove();
      syncTubeDraft();
      (target?.querySelector("input") ?? $(removable)).focus();
    });
    row.append(button);
  }
  return row;
}

const stationRows = $("#tube-station-rows");
const bendRows = $("#tube-bend-rows");
const stockLength = $("#tube-stock-length");

function tubeStationRow(station, end = false) {
  const fields = sectionFields(station);
  if (!end) fields.unshift(tubeNumber("s_mm", "Posizione sul grezzo (mm)", station.s_mm, 0, 5000));
  return tubeDraftRow(fields, end ? null : "#add-tube-station");
}

function tubeBendRow(bend) {
  return tubeDraftRow([
    tubeNumber("fraction", "Posizione sulla corda (%)", bend.fraction * 100, 0, 100),
    tubeNumber("offset_mm", "Scostamento (mm)", bend.offset_mm, -200, 200),
    tubeNumber("radius_mm", "Raggio (mm)", bend.radius_mm, 0, 2000),
  ], "#add-tube-bend");
}

function tubeValue(scope, key) {
  return scope.querySelector('[data-tube-value="' + key + '"]').valueAsNumber;
}

function syncTubeDraft() {
  const uniform = $("#tube-uniform").checked;
  const kind = tubeKind.value;
  $("#tube-variable-stations").hidden = uniform;
  $("#tube-first-section-note").hidden = uniform;
  $("#tube-aero-note").hidden = kind !== "aero";
  if (kind === "aero") tubeKind.setAttribute("aria-describedby", "tube-aero-note");
  else tubeKind.removeAttribute("aria-describedby");
  for (const input of tubeEditor.querySelectorAll("[data-tube-value]")) {
    const key = input.dataset.tubeValue;
    const hidden = (key === "height_mm" && kind === "round") ||
      (key === "corner_radius_mm" && kind !== "rectangular");
    if (key === "width_mm") input.parentElement.firstChild.data = {
      round: "Diametro (mm)", aero: "Diametro posteriore (mm)",
    }[kind] ?? "Larghezza (mm)";
    if (key === "height_mm") input.parentElement.firstChild.data = kind === "aero" ? "Corda (mm)" : "Altezza (mm)";
    input.parentElement.hidden = hidden;
    input.disabled = hidden || (uniform && stationRows.contains(input));
  }
  for (const [rows, title] of [[stationRows, "Stazione"], [bendRows, "Piega"]]) {
    [...rows.children].forEach((row, index) => {
      const label = rows === stationRows && row === rows.lastElementChild ? "Stazione finale" : title + " " + (index + (rows === stationRows ? 2 : 1));
      row.querySelector("legend").textContent = label;
      row.querySelector("button")?.setAttribute("aria-label", "Rimuovi " + label.toLowerCase());
    });
  }
  $("#add-tube-station").disabled = stationRows.children.length >= 15;
  $("#add-tube-bend").disabled = bendRows.children.length >= 3;
}

function tubeSectionValues(row, s_mm) {
  const kind = tubeKind.value;
  const width_mm = tubeValue(row, "width_mm");
  return {
    s_mm, kind, width_mm,
    height_mm: kind === "round" ? width_mm : tubeValue(row, "height_mm"),
    wall_mm: tubeValue(row, "wall_mm"),
    corner_radius_mm: kind === "rectangular" ? tubeValue(row, "corner_radius_mm") : 0,
  };
}

function defaultTubeDraft(role) {
  const spec = lastResult.effective_geometry;
  const catalogTube = coreResources.tubes.find(({code}) => code === spec[role]?.code);
  const diameter = role === "seat_tube" ? spec.seat_od : catalogTube?.od ?? 35;
  const wall = role === "seat_tube" ? spec.seat_wall : catalogTube?.thickness?.[1] ?? 0.8;
  const section = {kind: "round", width_mm: diameter, height_mm: diameter, wall_mm: wall};
  return {
    stock_length_mm: 1000, trim_start_mm: 0, roll_deg: 0, reverse: false, source: "Quote iniziali di studio",
    stations: [{...section, s_mm: 0}, {...section, s_mm: 1000}], bends: [],
  };
}

function setTubeEditorError(message = "") {
  const error = $("#tube-editor-error");
  error.hidden = !message;
  error.textContent = message;
}

function openTubeEditor() {
  tubeEditRole = tubeMember.value;
  const existing = tubeOverride(tubeEditRole);
  const draft = existing ?? defaultTubeDraft(tubeEditRole);
  const first = draft.stations[0];
  tubeKind.value = first.kind;
  $("#tube-editor-title").textContent = "Profilo · " + tubeMember.selectedOptions[0].textContent;
  $("#tube-first-section").replaceChildren(...sectionFields(first));
  stockLength.value = draft.stock_length_mm;
  $("#tube-trim-start").value = draft.trim_start_mm;
  $("#tube-roll").value = draft.roll_deg;
  $("#tube-reverse").checked = draft.reverse;
  $("#tube-source").value = draft.source;
  $("#tube-uniform").checked = draft.stations.length === 2 &&
    ["width_mm", "height_mm", "wall_mm", "corner_radius_mm"].every((key) => first[key] === draft.stations[1][key]);
  stationRows.replaceChildren(...draft.stations.slice(1).map((station, index) => tubeStationRow(station, index === draft.stations.length - 2)));
  bendRows.replaceChildren(...draft.bends.map(tubeBendRow));
  const endpoints = {
    top_tube: "dal giunto sul piantone al giunto alto dello sterzo",
    down_tube: "dal movimento centrale al giunto basso dello sterzo",
    seat_tube: "dal movimento centrale alla sommità del piantone",
  };
  $("#tube-bend-reference").textContent = "La posizione segue la corda " + endpoints[tubeEditRole] +
    ". Nel disegno laterale, uno scostamento positivo è a destra guardando dalla partenza verso l’arrivo.";
  for (const details of tubeEditor.querySelectorAll("details")) details.open = false;
  const reset = $("#reset-tube-profile");
  reset.hidden = !existing;
  reset.textContent = tubeEditRole === "seat_tube" ? "Usa profilo standard" : "Usa profilo di catalogo";
  setTubeEditorError();
  syncTubeDraft();
  tubeEditor.showModal();
  tubeKind.focus();
}

function tubeDraft() {
  const stock_length_mm = stockLength.valueAsNumber;
  const first = tubeSectionValues($("#tube-first-section"), 0);
  return {
    stock_length_mm, trim_start_mm: $("#tube-trim-start").valueAsNumber, roll_deg: $("#tube-roll").valueAsNumber,
    reverse: $("#tube-reverse").checked, source: $("#tube-source").value.trim(),
    stations: [first, ...($("#tube-uniform").checked ? [{...first, s_mm: stock_length_mm}]
      : [...stationRows.children].map((row) => tubeSectionValues(row, row === stationRows.lastElementChild
        ? stock_length_mm : tubeValue(row, "s_mm"))))],
    bends: [...bendRows.children].map((row) => ({
      fraction: tubeValue(row, "fraction") / 100, offset_mm: tubeValue(row, "offset_mm"), radius_mm: tubeValue(row, "radius_mm"),
    })),
  };
}

function applyTubeDraft(draft) {
  const overrides = {...lastResult.effective_geometry.tube_overrides};
  if (draft) overrides[tubeEditRole] = draft;
  else delete overrides[tubeEditRole];
  setTubeEditorError();
  const message = draft ? "Profilo del tubo aggiornato."
    : tubeEditRole === "seat_tube" ? "Profilo standard ripristinato." : "Profilo di catalogo ripristinato.";
  return commitProjectEdit("project.geometry", {changes: {tube_overrides: overrides}}, message, () => {
      tubeEditor.close();
      tubeEditButton.focus();
    }, (error) => {
      if (!tubeEditor.open) tubeEditor.showModal();
      const aeroStation = draft?.stations.findIndex(({kind, width_mm, height_mm}) =>
        kind === "aero" && height_mm <= width_mm + 0.1) ?? -1;
      if (aeroStation !== -1) {
        const row = aeroStation === 0 || $("#tube-uniform").checked ? $("#tube-first-section") : stationRows.children[aeroStation - 1];
        setTubeEditorError("In ogni stazione aero, la corda deve superare il diametro posteriore di oltre 0,1 mm.");
        revealControl(row.querySelector("[data-tube-value='height_mm']"), true);
        return;
      }
      const details = /bend|fillet|self-intersect/i.test(error.message)
        ? $("#tube-bend-details") : $("#tube-stock-details");
      details.open = true;
      const translation = {
        "Tube stock is too short for the curved cut": "Il grezzo è troppo corto per il percorso e il taglio richiesti.",
        "Bend radius is too small for section envelope": "Aumenta il raggio della piega per contenere la sezione.",
      }[error.message];
      setTubeEditorError(translation ?? geometryErrorMessage(error));
      details.querySelector("summary").focus();
    });
}

function widestTubeInterval(values) {
  return values.slice(1).reduce((best, right, index) =>
    right - values[index] > best.width ? {index, width: right - values[index], middle: (right + values[index]) / 2} : best,
  {index: 0, width: 0, middle: 0});
}

tubeMember.addEventListener("change", () => {
  rearContext = false;
  syncTubeInspector();
  rearTriangle.syncSelection();
});
tubeSectionStation.addEventListener("change", () => {
  tubeSectionPositions.set(tubeMember.value, Number(tubeSectionStation.value));
  drawTubeSection();
});
inspectorPanels.get("panel-tubes").panel.addEventListener("toggle", () => syncTubeInspector());
tubeEditButton.addEventListener("click", () => {
  rearContext = false;
  syncTubeInspector();
  rearTriangle.syncSelection();
  openTubeEditor();
});
tubeKind.addEventListener("change", syncTubeDraft);
$("#tube-uniform").addEventListener("change", syncTubeDraft);
$("#add-tube-station").addEventListener("click", () => {
  const positions = [0, ...[...stationRows.children].slice(0, -1).map((row) => tubeValue(row, "s_mm")), stockLength.valueAsNumber];
  const interval = widestTubeInterval(positions);
  if (!interval.width) return;
  const rows = [$("#tube-first-section"), ...stationRows.children];
  const left = tubeSectionValues(rows[interval.index], positions[interval.index]);
  const right = tubeSectionValues(rows[interval.index + 1], positions[interval.index + 1]);
  const midpoint = {...left, s_mm: interval.middle};
  for (const key of ["width_mm", "height_mm", "wall_mm", "corner_radius_mm"]) midpoint[key] = (left[key] + right[key]) / 2;
  const row = tubeStationRow(midpoint);
  stationRows.insertBefore(row, stationRows.children[interval.index]);
  syncTubeDraft();
  row.querySelector("input").focus();
});
$("#add-tube-bend").addEventListener("click", () => {
  const interval = widestTubeInterval([0, ...[...bendRows.children].map((row) => tubeValue(row, "fraction")), 100]);
  if (!interval.width) return;
  const row = tubeBendRow({fraction: interval.middle / 100, offset_mm: bendRows.children.length % 2 ? -15 : 15, radius_mm: 40});
  bendRows.insertBefore(row, bendRows.children[interval.index] ?? null);
  syncTubeDraft();
  row.querySelector("input").focus();
});
$("#cancel-tube-edit").addEventListener("click", () => tubeEditor.close());
$("#reset-tube-profile").addEventListener("click", () => applyTubeDraft(null));
tubeEditor.addEventListener("cancel", (event) => { if (replacing) event.preventDefault(); });
tubeEditor.addEventListener("close", () => {
  if (coreState === "ready" && !$("#tube-editor-error").hidden) {
    setTubeEditorError();
    status("Profilo del tubo invariato.");
  }
});
tubeEditorForm.addEventListener("submit", (event) => {
  event.preventDefault();
  if (replacing) return;
  const invalid = [...tubeEditorForm.elements].find((input) => input.willValidate && !input.validity.valid);
  if (invalid) {
    revealControl(invalid, true);
    invalid.reportValidity();
    return;
  }
  applyTubeDraft(tubeDraft());
});

function status(message, error = false) {
  $("#status").textContent = message;
  $("#status").classList.toggle("error", error);
}

function frameFieldLocked(key) {
  return constraints.frame_locked && !frameLockExceptions.has(key);
}

function canDrag(handle) {
  const keys = handle === "head" ? ["reach", "stack"] : ["chainstay", "bb_drop",
    ...(axleSeatModes.has(constraints.rear_mode) ? ["seat_bend_offset"] : [])];
  const supported = handle === "head"
    ? ["reach_stack", "effective_top_tube_stack"].includes(constraints.mode)
    : constraints.bb_mode === "bb_drop" && constraints.rear_mode !== rearGapKey;
  return supported && !keys.some((key) => frameFieldLocked(key) || constraints.locked_fields.includes(key));
}

function syncControls() {
  const locked = replacing || coreState !== "ready" || !documentState;
  const ready = !locked && !drag && previewState === "ready";
  const canReplace = !locked && !drag && previewState !== "pending";
  fields.disabled = locked || Boolean(drag);
  retryCore.hidden = !retryCoreAction;
  retryCore.disabled = coreState === "loading";
  attachFrontEnd.disabled = !ready;
  attachSeating.disabled = !ready;
  seatingPositionMode.disabled = !ready || !documentState.seating;
  attachDrivetrain.disabled = !ready;
  brakes.setReady(ready);
  accessories.setReady(ready);
  fenders.setReady(ready);
  pump.setReady(ready);
  rack.setReady(ready);
  cables.setReady(ready);
  cargo.setReady(ready);
  steering.setReady(ready);
  forkTravel.setReady(ready);
  bakfiets.setReady(ready);
  tandem.setReady(ready);
  powerUnit.setReady(ready);
  workshop.setReady(ready);
  miterCnc.setReady(ready);
  drawingAnnotations.setReady(ready && renderedView === "side");
  drawingComparison.setReady(ready && renderedView === "side");
  drawingSheet.setReady(ready);
  drawingExport.setReady(ready);
  drawingView.setReady(ready);
  drawingParts.setReady(ready);
  lean.setReady(ready);
  uci.setReady(ready);
  fit.setReady(ready);
  rider.setReady(ready);
  componentLibrary.setReady(ready);
  rearTriangle.setReady(ready);
  frameAppearance.setReady(ready);
  projectTemplates.setReady(ready);
  projectArchive.setReady(ready);
  frameTopology.setReady(ready && !frameFieldLocked("topology"));
  seatSleeve.setReady(key => ready && !frameFieldLocked(key));
  tubeEditButton.disabled = !ready || frameFieldLocked("tube_overrides") || constraints.locked_fields.includes("tube_overrides");
  $("#tube-edit-controls").disabled = replacing || coreState !== "ready";
  syncMassControls(ready);
  for (const [key, part] of Object.entries(drivetrainParts)) {
    const count = documentState?.drivetrain?.[key]?.length ?? 0;
    $("[data-add-drivetrain='" + key + "']").disabled = !ready || !count || count >= part.limit;
    for (const button of drivetrainDetails.querySelectorAll("[data-remove-drivetrain='" + key + "']")) {
      button.disabled = !ready || count <= 1;
    }
  }
  undoEdit.disabled = !ready || undoHistory.length === 0;
  redoEdit.disabled = !ready || redoHistory.length === 0;
  for (const {select} of modeSelectors.values()) select.disabled = !ready;
  handContactLink.disabled = !ready;
  const frameLock = $("#lock-frame");
  frameLock.disabled = !ready;
  frameLock.setAttribute("aria-pressed", String(constraints.frame_locked));
  frameLock.title = constraints.frame_locked ? "Sblocca telaio" : "Blocca telaio";
  $("#frame-lock-label").textContent = frameLock.title;
  for (const [key, button] of lockButtons) {
    const pressed = constraints.locked_fields.includes(key);
    button.disabled = !ready || frameFieldLocked(key) || customizedTubeRole(key);
    button.setAttribute("aria-pressed", String(pressed));
    button.title = (pressed ? "Sblocca " : "Blocca ") + fieldLabels.get(key);
  }
  $("#restore-geometry").hidden = previewState !== "invalid";
  $("#restore-geometry").disabled = locked;
  $("#new").disabled = !canReplace;
  $("#open").disabled = !canReplace;
  $("#open-csv").disabled = !canReplace;
  $("#save").disabled = !ready;
  syncBuild(ready);
  miterEntry.disabled = !ready;
  for (const tab of document.querySelectorAll("[data-view]")) {
    tab.disabled = locked || Boolean(drag) || (tab.dataset.view === "cockpit" && !documentState?.front_end);
    tab.setAttribute("aria-pressed", String(tab.dataset.view === renderedView));
  }
  const handles = [...drawing.querySelectorAll("[data-drag]")];
  for (const handle of handles) handle.setAttribute("aria-disabled", String(!ready || !canDrag(handle.dataset.drag)));
  const sideCaption = handles.every((handle) => canDrag(handle.dataset.drag))
    ? "Trascina i punti verdi per spostare sterzo o asse posteriore."
    : "Le maniglie disponibili seguono le quote di riferimento e i blocchi attivi.";
  const topCaption = !lastResult?.rear_triangle ? "Proiezione del carro. L’inviluppo nominale della gomma serve a orientare il progetto."
    : drawing.dataset.rearClearPlan === "true"
      ? "Pianta del carro. Componenti sovrapposti nascosti. Gli ingombri restano calcolati sulla posa corrente."
      : "Pianta del carro. OLD è la battuta del mozzo e DS è l’interasse dei riferimenti dei forcellini.";
  $("#project-state").hidden = !dirty;
  const caption = {
    pending: "Aggiornamento in corso. Il disegno mostra l’ultima geometria valida.",
    invalid: "Il disegno mostra l’ultima geometria valida. Correggi le quote per aggiornare la vista.",
  }[previewState] ?? {
    side: sideCaption,
    top: topCaption,
    cockpit: "Pianta nominale del cockpit nelle coordinate del telaio. X verso l’anteriore, Y verso sinistra.",
  }[renderedView];
  $("#caption").textContent = coreState === "ready" ? caption : lastResult
    ? "Il disegno mostra l’ultima geometria valida."
    : "Il disegno sarà disponibile quando il motore di calcolo è pronto.";
}

async function api(path, payload) {
  const options = {headers: {}};
  if (token) options.headers["X-BikeCraft-Token"] = token;
  if (payload !== undefined) {
    options.method = "POST";
    options.headers["Content-Type"] = "application/json";
    options.body = JSON.stringify(payload);
  }
  if (path.startsWith("/api/archive/")) options.signal = AbortSignal.timeout(25_000);
  else if (payload === undefined || path.startsWith("/api/build/")) options.signal = AbortSignal.timeout(15_000);
  const response = await fetch(path, options);
  const result = await response.json();
  if (!response.ok) {
    const error = new Error(result.error || "La richiesta non è riuscita.");
    error.status = response.status;
    error.code = result.code;
    throw error;
  }
  return result;
}

function coreFailed(error, resume) {
  const dialog = [newDialog, csvDialog, tubeEditor, massEditor, massSupport.dialog, buildOptions, componentLibrary.dialog, rearTriangle.dialog, frameAppearance.dialog, projectTemplates.dialog, projectArchive.dialog, uci.dialog, miterCnc.dialog, fit.dialog, rider.dialog]
    .find((candidate) => candidate.open);
  if (dialog) dialog.close();
  if (!resume) {
    const previousStatus = $("#status").textContent;
    const wasError = $("#status").classList.contains("error");
    resume = () => {
      status(previousStatus, wasError);
      if (dialog) dialog.showModal();
    };
  }
  retryCoreAction = resume;
  coreState = "unavailable";
  if (drag) restoreHandle();
  status(error.message + " Seleziona Riprova per riavviare il calcolo.", true);
  syncControls();
  if (dialog) retryCore.focus();
}

function activeControls() {
  const rear = axleSeatModes.get(constraints.rear_mode);
  return new Set([...modeOptions[constraints.mode][1], ...(rear ? [rear, axleSeatKey] : [constraints.rear_mode]), constraints.bb_mode]);
}

function syncGeometry(spec, wheels) {
  const active = activeControls();
  const gapAvailable = Number.isFinite(geometryControls[rearGapKey]);
  const gapDrives = constraints.rear_mode === rearGapKey;
  const axleSeatDrives = axleSeatModes.has(constraints.rear_mode);
  const axleSeatAvailable = Number.isFinite(geometryControls[axleSeatKey]);
  for (const [key, {select, help, helpText}] of modeSelectors) {
    select.value = constraints[key];
    help.textContent = helpText(constraints[key]);
  }
  const barAvailable = Number.isFinite(geometryControls.handlebar_x) && Number.isFinite(geometryControls.handlebar_z);
  const distancesAvailable = Number.isFinite(geometryControls.bb_to_handlebar)
    && Number.isFinite(geometryControls.saddle_to_handlebar);
  const frontSelector = modeSelectors.get("mode").select;
  frontSelector.querySelector(`option[value="${handlebarMode}"]`).disabled = !barAvailable;
  frontSelector.querySelector(`option[value="${barDistancesMode}"]`).disabled = !distancesAvailable;
  const handsAvailable = geometryControls.bb_to_hands > 1e-8 && Number.isFinite(geometryControls.bb_to_hands_angle);
  frontSelector.querySelector(`option[value="${handMode}"]`).disabled = !handsAvailable;
  handContactLink.hidden = !handsAvailable || constraints.mode !== handMode;
  modeSelectors.get("rear_mode").select.querySelector('option[value="rear_wheel_gap"]').disabled =
    !gapDrives && !gapAvailable;
  for (const mode of axleSeatModes.keys()) {
    modeSelectors.get("rear_mode").select.querySelector(`option[value="${mode}"]`).disabled = !axleSeatDrives && !axleSeatAvailable;
  }
  const pedalAvailable = Number.isFinite(geometryControls[pedalHeightKey]);
  modeSelectors.get("bb_mode").select.querySelector(`option[value="${pedalHeightKey}"]`).disabled = !pedalAvailable;
  const gapDetail = geometryControls.rear_wheel_gap_detail;
  const gapBody = rearGapBodies.get(gapDetail?.limiting_body);
  const gapReason = rearGapReasons.get(gapDetail?.reason) ?? "Misura non disponibile per questa geometria.";
  rearGapHint.textContent = [
    rearGapStudy,
    gapAvailable && gapBody ? "Profilo più vicino: " + gapBody + "." : null,
    gapDetail?.outline_error_bound_mm > 0 ? "Approssimazione del contorno entro 0,01 mm." : null,
    gapAvailable && geometryControls[rearGapKey] < 0 ? "Il valore negativo indica sovrapposizione nel modello." : null,
    !gapAvailable ? gapReason : null,
    gapDrives && gapAvailable && constraints.bb_mode !== "bb_drop" ? "Distanza e altezza pilotano insieme carro e BB drop." : null,
    gapDrives && gapAvailable ? "Per trascinare l’asse posteriore, scegli Carro diretto." : null,
    gapDrives && !gapAvailable ? "Per modificare il carro, scegli Carro diretto o Carro orizzontale." : null,
  ].filter(Boolean).join(" ");
  for (const [key, input] of inputs) {
    const mountedWheel = Boolean(wheels) && wheelDriven.has(key);
    const drivenField = handlebarFields.get(key) ?? (key === pedalHeightKey ? "bb_drop" : key === axleSeatKey ? "seat_bend_offset" : key);
    const locked = frameFieldLocked(drivenField) || constraints.locked_fields.includes(drivenField)
      || ((barDistanceFields.has(key) || handFields.has(key)) && ["reach", "stack"].some((field) => constraints.locked_fields.includes(field)));
    const customized = customizedTubeRole(key) || (key === "chainstay_layout" && Boolean(spec.rear_triangle));
    const field = input.closest(".geometry-field");
    const missingComponent = (key === pedalHeightKey && !pedalAvailable) || (handlebarFields.has(key) && !barAvailable)
      || (barDistanceFields.has(key) && !distancesAvailable) || (handFields.has(key) && !handsAvailable);
    field.hidden = customized || missingComponent;
    if (input.type !== "number") {
      input.value = tubeFields.has(key) ? spec[key].code : spec[key];
      input.disabled = locked || customized;
      continue;
    }
    const unavailable = missingComponent || (key === rearGapKey && !gapAvailable)
      || (key === axleSeatKey && !axleSeatAvailable);
    input.disabled = customized || unavailable;
    input.hidden = unavailable;
    const derived = pairedFields.has(key) && !active.has(key);
    if (pairedFields.has(key)) {
      const target = geometrySections.get(rearControlFields.has(key) ? "Carro e movimento" : "Posizione");
      const parent = derived ? target.derivedGrid : target.grid;
      if (field.parentElement !== parent) parent.append(field);
    }
    const fixedStack = derived && key === "stack" && constraints.mode === "front_center_head_length";
    const seatDriven = (key === "seat_angle" && seatingControlsSeatAngle())
      || (key === "seat_bend_offset" && axleSeatDrives);
    const unit = angleFields.has(key) ? "°" : "mm";
    const indicator = unavailable ? " · non disponibile" : locked ? " · bloccato" : mountedWheel ? " · ruota"
      : fixedStack ? " · fisso" : derived || seatDriven ? " · calcolato" : key === rearGapKey ? " · impostata" : "";
    const nominalForkLength = key === "fork_length" && documentState.front_end?.suspension
      ? documentState.frame.geometry.fork_length : undefined;
    const label = nominalForkLength ? "Asse-corona estesa" : fieldLabels.get(key);
    $("#label-" + key).textContent = `${label} (${unit})${indicator}`;
    input.readOnly = locked || derived || mountedWheel || seatDriven;
    const value = geometryControls[key] ?? nominalForkLength ?? geometryFieldValue(spec, key);
    const displayed = value != null && (input.readOnly || derivedFields.has(key)) ? Number(value.toFixed(3)) : value;
    displayedGeometryValues.set(key, displayed);
    input.title = displayed !== value && value != null ? `Valore completo: ${value}` : "";
    if (input.valueAsNumber !== displayed || input.validity.badInput) input.value = displayed ?? "";
  }
  for (const section of legacyTubeSections) section.hidden = !section.querySelector(".geometry-field:not([hidden])");
}

function syncDerivedDeltas(previous, reset) {
  if (reset) lastDerivedDeltas.clear();
  else if (previous) {
    const changed = [...pairedFields].flatMap((key) => {
      const before = previous[key];
      const after = geometryControls[key];
      return Number.isFinite(before) && Number.isFinite(after) && Math.abs(after - before) >= .0005
        ? [[key, after - before]] : [];
    });
    if (changed.length) lastDerivedDeltas = new Map(changed);
  }
  const active = activeControls();
  for (const [group, {deltas}] of geometrySections) {
    const rows = [...lastDerivedDeltas].flatMap(([key, delta]) => {
      const belongs = rearControlFields.has(key) ? group === "Carro e movimento" : group === "Posizione";
      if (!belongs || active.has(key) || !Number.isFinite(geometryControls[key])) return [];
      const row = document.createElement("li");
      row.dataset.derivedChange = key;
      const unit = angleFields.has(key) ? "°" : " mm";
      row.textContent = `${fieldLabels.get(key)} ${geometryDelta.format(delta)}${unit}`;
      return [row];
    });
    deltas.replaceChildren(...rows);
    deltas.hidden = !rows.length;
  }
}

function render(result, resetInputs) {
  const previousControls = lastResult?.controls;
  for (const input of fields.querySelectorAll("[aria-invalid]")) input.removeAttribute("aria-invalid");
  documentState = result.document;
  lastResult = result;
  constraints = result.constraints ?? (documentState.frame ?? documentState).constraints ?? defaultConstraints;
  geometryControls = result.controls;
  renderedView = view;
  const spec = result.effective_geometry;
  const wheels = documentState.wheels;
  wheelPanel.hidden = !wheels;
  frameWheels.hidden = Boolean(wheels);
  mountedWheelHint.hidden = !wheels;
  if (resetInputs) nameInput.value = spec.name;
  for (const [position, controls] of Object.entries(wheelInputs)) {
    for (const [key, input] of Object.entries(controls)) {
      input.disabled = !wheels;
      const value = wheels?.[position][key];
      if (input.valueAsNumber !== value || input.validity.badInput) input.value = value ?? "";
    }
    if (wheels) wheelPanel.querySelector(`[data-select-wheel="${position}"]`).title =
      wheels[position].tire_label + (wheels[position].tire_basis === "measured" ? " · misurata" : " · studio");
  }
  const suspension = result.front_end?.suspension;
  const pose = suspension ? ` · Compressione forcella ${suspension.compression_mm} mm` : "";
  groundInfo.textContent = result.ground ? `Altezza BB a terra ${result.ground.bb_height_mm.toFixed(1)} mm${pose}` : "";
  drawing.innerHTML = result.svg; // Produced by the local SVG renderer, which escapes document text.
  drawingView.render(renderedView, resetInputs);
  if (resetInputs) rearContext = Boolean(result.rear_triangle);
  syncTubeInspector(resetInputs);
  frameTopology.sync(spec.topology);
  rearTriangle.sync(result, resetInputs, renderedView);
  drawingParts.render(renderedView, resetInputs);
  syncFrontEnd(result.front_end, result.front_hub_fit);
  syncSeating(result.seating, resetInputs);
  syncDrivetrain(result.drivetrain, resetInputs);
  syncPlanChainline(result.drivetrain?.metrics, resetInputs);
  driveSizing.sync(documentState.drivetrain, result.drivetrain?.metrics.sizing);
  rearDerailleur.sync(documentState.drivetrain, result.drivetrain?.rear_derailleur);
  frontDerailleur.sync(documentState.drivetrain, result.drivetrain?.front_derailleur);
  pedalFit.sync(documentState.drivetrain?.pedal_fit, result.drivetrain?.pedal_fit);
  brakes.sync(documentState.brakes, result.brakes, resetInputs);
  accessories.sync(documentState, result.accessories);
  fenders.sync(documentState, result.fenders);
  pump.sync(documentState, result.pump);
  rack.sync(documentState, result.rack);
  cables.sync(documentState, result.cables);
  cargo.sync(documentState, result.cargo);
  syncMassReport(result.mass_properties, resetInputs);
  $("#project-name").textContent = spec.name;
  $("#wheelbase").textContent = result.metrics.wheelbase.toFixed(1) + " mm";
  $("#drop").textContent = spec.bb_drop.toFixed(1) + " mm";
  $("#stay").textContent = spec.chainstay.toFixed(1) + " mm";
  for (const [id, key] of [["front-center", "front_center"], ["rear-horizontal", "rear_horizontal"], ["bb-height", "bb_height"]]) {
    const value = key === "bb_height" ? result.metrics.bb_height_mm ?? geometryControls[key]
      : key === "front_center" ? result.metrics.front_center_frame_mm ?? geometryControls[key] : geometryControls[key];
    $("#" + id).textContent = value.toFixed(1) + " mm";
  }
  for (const [id, key, unit] of [
    ["trail", "trail_mm", " mm"], ["standover", "standover_mm", " mm"],
    ["head-angle", "effective_head_angle_deg", "°"], ["front-center", "front_center_ground_mm", " mm"],
    ["rear-center", "rear_center_ground_mm", " mm"],
  ]) {
    const value = result.metrics[key];
    $("#ground-" + id).textContent = Number.isFinite(value) ? value.toFixed(1) + unit : "—";
  }
  syncGeometry(spec, wheels);
  syncDerivedDeltas(previousControls, resetInputs);
  document.dispatchEvent(new CustomEvent("bikecraft:preview", {detail: result}));
}

function geometryFieldValue(spec, key) {
  if (key === "seat_joint_inset") return spec[key] ?? 0;
  if (key === "head_upper_od") return spec[key] ?? null;
  return spec[key];
}

function editValue(input) {
  if (input.type !== "number") return input.value;
  return input.value === "" ? null : input.valueAsNumber;
}

function inputChanges(controls, current) {
  return Object.fromEntries([...controls]
    .filter(([, input]) => !input.disabled)
    .map(([key, input]) => [key, editValue(input)])
    .filter(([key, value]) => value !== current[key]));
}

function previewPayload() {
  const invalid = [...$("#geometry").elements].find((input) => input.willValidate && !input.validity.valid);
  if (invalid) {
    revealControl(invalid);
    invalid.setAttribute("aria-invalid", "true");
    const message = invalid.validity.customError ? invalid.validationMessage
      : "Completa la quota evidenziata oppure ripristina le ultime quote valide.";
    const error = new Error(message);
    error.control = invalid;
    throw error;
  }
  const upperControl = inputs.get("head_upper_od");
  const upperDiameter = editValue(upperControl);
  if (upperDiameter !== null && (upperDiameter <= 30 || upperDiameter >= 90 ||
      upperDiameter <= inputs.get("head_id").valueAsNumber)) {
    const error = new Error("Il diametro in sommità deve essere maggiore del foro interno e compreso tra 30 e 90 mm, estremi esclusi.");
    error.control = upperControl;
    throw error;
  }
  const frame = (documentState.frame ?? documentState).geometry;
  const changes = {};
  if (nameInput.value !== frame.name) {
    const name = nameInput.value.trim();
    if (!name) throw new Error("Inserisci un nome per il progetto.");
    changes.name = name;
  }
  const active = activeControls();
  for (const [key, input] of inputs) {
    if (input.disabled || input.readOnly || active.has(key)) continue;
    if (tubeFields.has(key)) {
      if (input.value !== frame[key].code) changes[key] = {code: input.value, trim_start: 0, reverse: false};
    } else {
      const value = editValue(input);
      if (value !== geometryFieldValue(frame, key)) changes[key] = value;
    }
  }
  const controls = Object.fromEntries([...active].map((key) => {
    const input = inputs.get(key);
    const unchanged = input.valueAsNumber === displayedGeometryValues.get(key);
    return [key, input.readOnly || unchanged ? geometryControls[key] : input.valueAsNumber];
  }));
  const wheelChanges = {};
  if (documentState.wheels) {
    for (const [position, inputs] of Object.entries(wheelInputs)) {
      const edits = inputChanges(Object.entries(inputs), documentState.wheels[position]);
      if (Object.keys(edits).length) wheelChanges[position] = edits;
    }
  }
  const solveControls = !constraints.frame_locked && (
    Object.keys(changes).some((key) => key !== "name") || Object.keys(wheelChanges).length ||
    Object.entries(controls).some(([key, value]) => value !== geometryControls[key])
  );
  const seating = documentState.seating;
  const seatingChanges = seating ? inputChanges(seatingInputs, {...seatingReferenceDefaults, ...seating}) : {};
  if (seating?.position_control) {
    delete seatingChanges.exposed_length_mm;
    const control = seating.position_control;
    const target = {...control};
    for (const [key, input] of Object.entries(seatingPositionTargets)) {
      if (!input.disabled && input.valueAsNumber !== seatingTargetValue(control[key])) target[key] = input.valueAsNumber;
    }
    if (Object.keys(target).some((key) => target[key] !== control[key])) seatingChanges.position_control = target;
  }
  if (seatingChanges.post_kind === "rigid") {
    Object.assign(seatingChanges, {dropper_travel_mm: 0, dropper_compression_mm: 0});
  }
  const gearChanges = drivetrainChanges();
  const brakeChanges = brakes.changes();
  return {
    document: documentState,
    changes,
    ...(solveControls && {mode: constraints.mode, values: controls}),
    wheel_changes: wheelChanges,
    ...(documentState.front_end && {
      front_end_changes: frontEndChanges(documentState.front_end),
    }),
    ...(Object.keys(seatingChanges).length && {seating_changes: seatingChanges}),
    ...(Object.keys(gearChanges).length && {drivetrain_changes: gearChanges}),
    ...(Object.keys(brakeChanges).length && {brake_changes: brakeChanges}),
    view,
  };
}

function syncDocumentDirty() {
  dirty = lastValidDirty = documentKey !== savedDocumentKey;
}

function setDocumentKey(key) {
  documentKey = key;
  documentFingerprint = undefined;
  if ((buildJob && !buildJob.key) || (completedBuild && !completedBuild.key)) updateDocumentFingerprint();
}

function resetHistory(document, unsaved) {
  undoHistory.length = redoHistory.length = 0;
  projectGeneration++;
  reuseLoadedProjectSource = !unsaved;
  projectKey = JSON.stringify(document);
  projectFingerprint = undefined;
  setDocumentKey(projectKey);
  savedDocumentKey = unsaved ? undefined : documentKey;
  syncDocumentDirty();
}

function recordEdit(document) {
  const nextKey = JSON.stringify(document);
  if (nextKey !== documentKey) {
    undoHistory.push({document: documentState, key: documentKey});
    if (undoHistory.length > historyLimit) undoHistory.shift();
    redoHistory.length = 0;
    setDocumentKey(nextKey);
  }
  syncDocumentDirty();
}

async function restoreHistory(from, to, message, trigger) {
  const target = from.at(-1);
  replacing = true;
  syncControls();
  try {
    const targetView = viewForProject(renderedView, target.document);
    const result = await core.request(++revision, {payload: {document: target.document}, view: targetView});
    from.pop();
    to.push({document: documentState, key: documentKey});
    setDocumentKey(target.key);
    syncDocumentDirty();
    view = targetView;
    nameInput.value = result.effective_geometry.name;
    render(result, false);
    status(message);
  } catch (error) {
    if (error instanceof CoreUnavailableError) {
      coreFailed(error, () => restoreHistory(from, to, message, trigger));
    } else {
      status(error.message, true);
    }
  } finally {
    replacing = false;
    syncControls();
    if (trigger && coreState === "ready") {
      const opposite = trigger === undoEdit ? redoEdit : undoEdit;
      (trigger.disabled ? opposite : trigger).focus();
    }
  }
}

undoEdit.addEventListener("click", () => restoreHistory(undoHistory, redoHistory, "Ultima modifica annullata.", undoEdit));
redoEdit.addEventListener("click", () => restoreHistory(redoHistory, undoHistory, "Modifica ripetuta.", redoEdit));
document.addEventListener("keydown", (event) => {
  if (newDialog.open || csvDialog.open || tubeEditor.open || massEditor.open || massSupport.dialog.open || buildOptions.open || rearTriangle.dialog.open ||
      event.defaultPrevented || event.isComposing || event.altKey ||
      (!event.ctrlKey && !event.metaKey) ||
      event.key.toLowerCase() !== "z" || event.target.closest?.("input, textarea, select, [contenteditable], dialog")) return;
  const action = event.shiftKey ? redoEdit : undoEdit;
  if (action.disabled) return;
  event.preventDefault();
  if (event.shiftKey) restoreHistory(redoHistory, undoHistory, "Modifica ripetuta.");
  else restoreHistory(undoHistory, redoHistory, "Ultima modifica annullata.");
});

function invalidPreview(error, editPanel, control) {
  control = error.control ?? control;
  revealControl(control);
  if (control?.matches("input, select")) control.setAttribute("aria-invalid", "true");
  previewState = "invalid";
  view = renderedView;
  syncControls();
  const panel = control?.closest("#front-end-panel, #seating-panel, #drivetrain-panel, #brake-panel") ?? editPanel;
  const message = panel === seatingPanel ? seatingErrorMessage(error) : geometryErrorMessage(error);
  status(message, true);
  if (panel === frontEndPanel) setFrontEndError(message);
  if (panel === seatingPanel) setSeatingError(message);
  if (panel === drivetrainPanel) setDrivetrainError(message);
  if (panel === brakes.panel) brakes.setError(message);
}

async function update(ticket, payload, editPanel, control) {
  try {
    const {view: projectView, ...edits} = payload;
    const operation = "changes" in edits ? "project.geometry" : undefined;
    const result = await core.request(ticket, {operation, view: projectView, payload: edits});
    if (ticket !== revision) return;
    recordEdit(result.document);
    render(result, false);
    previewState = "ready";
    syncControls();
    status("Progetto aggiornato.");
  } catch (error) {
    if (ticket !== revision) return;
    if (error instanceof CoreUnavailableError) {
      coreFailed(error, () => {
        status("Aggiornamento delle quote…");
        return update(++revision, payload, editPanel, control);
      });
    } else {
      invalidPreview(error, editPanel, control);
    }
  }
}

function scheduleUpdate(changed, control = null) {
  clearTimeout(timer);
  const ticket = ++revision;
  core.discardPending();
  if (changed) {
    dirty = true;
  }
  setFrontEndError();
  setSeatingError();
  setDrivetrainError();
  brakes.setError();
  for (const input of fields.querySelectorAll("[aria-invalid]")) input.removeAttribute("aria-invalid");
  const editPanel = control?.closest("#front-end-panel, #seating-panel, #drivetrain-panel, #brake-panel");
  try {
    const payload = !changed && previewState === "ready" ? {document: documentState, view} : previewPayload();
    const hasFrontEndChanges = Object.keys(payload.front_end_changes ?? {}).length > 0;
    const draftPanel = payload.brake_changes ? brakes.panel : payload.drivetrain_changes ? drivetrainPanel
      : payload.seating_changes ? seatingPanel : hasFrontEndChanges ? frontEndPanel : null;
    previewState = "pending";
    syncControls();
    status("Aggiornamento delle quote…");
    timer = setTimeout(() => update(ticket, payload, editPanel ?? draftPanel, control), 100);
  } catch (error) {
    invalidPreview(error, editPanel, control);
  }
}

async function commitProjectEdit(operation, changes, message, onSuccess, onError) {
  replacing = true;
  syncControls();
  status("Aggiornamento del progetto…");
  let succeeded = false;
  try {
    const result = await core.request(++revision, {operation, view, payload: {document: documentState, ...changes}});
    recordEdit(result.document);
    if (operation === "project.template.apply") {
      view = viewForProject(view, result.document);
      nameInput.value = result.effective_geometry.name;
    }
    render(result, false);
    status(message);
    succeeded = true;
  } catch (error) {
    if (error instanceof CoreUnavailableError) {
      coreFailed(error, () => commitProjectEdit(operation, changes, message, onSuccess, onError));
    } else {
      const seatingEdit = operation === "assembly.seating" || changes.seating_changes;
      const message = seatingEdit ? seatingErrorMessage(error)
        : operation === "project.geometry" ? geometryErrorMessage(error) : error.message;
      status(message, true);
      if (operation === "assembly.front_end") setFrontEndError(error.message);
      if (seatingEdit) setSeatingError(message);
      if (operation === "assembly.drivetrain" || changes.drivetrain_changes) setDrivetrainError(error.message);
      if (operation === "assembly.mass_properties" || changes.mass_properties_changes) setMassError(error.message);
      onError?.(error);
    }
  } finally {
    replacing = false;
    syncControls();
  }
  if (succeeded) onSuccess?.();
  return succeeded;
}

function editConstraints(changes) {
  return commitProjectEdit("project.geometry", {constraints: changes}, "Vincoli geometrici aggiornati.");
}

attachFrontEnd.addEventListener("click", () => {
  setFrontEndError();
  commitProjectEdit("assembly.front_end", {}, "Forcella e cockpit aggiunti al progetto.", () => {
    openInspector("panel-cockpit");
    $("[data-select-front-end='stem']").focus();
  });
});
attachSeating.addEventListener("click", () => {
  setSeatingError();
  commitProjectEdit("assembly.seating", {}, "Sella e reggisella aggiunti al progetto.", () => {
    openInspector("panel-seating");
    $("[data-select-seating='post']").focus();
  });
});
attachDrivetrain.addEventListener("click", () => {
  setDrivetrainError();
  commitProjectEdit("assembly.drivetrain", {}, "Trasmissione aggiunta al progetto.", () => {
    openInspector("panel-drivetrain");
    selectDrivetrain("crankset");
    $("[data-select-drivetrain='crankset']").focus();
  });
});
attachMass.addEventListener("click", () => {
  commitMassChanges({}, "Distinta delle masse attivata.", () => {
    openInspector("panel-mass");
    massItem.focus();
  });
});
massItem.addEventListener("change", () => {
  selectMassItem();
  setMassError();
  syncControls();
});
$("#edit-mass").addEventListener("click", () => openMassEditor(massRows.get(massItem.value)));
$("#add-mass-item").addEventListener("click", () => openMassEditor());
$("#reconfirm-mass").addEventListener("click", () => {
  const row = massRows.get(massItem.value);
  commitMassChanges({reconfirm_components: [row.id]}, "Dati di massa riconfermati per questa revisione.", () => massItem.focus());
});
$("#remove-mass-item").addEventListener("click", () => {
  const row = massRows.get(massItem.value);
  const loads = documentState.mass_properties.loads.filter(({id}) => id !== row.id);
  commitMassChanges({loads}, "Elemento rimosso dalla distinta.", () => massItem.focus());
});
$("#mass-basis").addEventListener("change", () => {
  syncMassEditorFields();
  if ($("#mass-basis").value === "calculated") $("#mass-calculated-details").open = true;
});
$("#mass-center-basis").addEventListener("change", syncMassEditorFields);
$("#cancel-mass-edit").addEventListener("click", () => massEditor.close());
massEditor.addEventListener("cancel", (event) => {
  if (replacing) event.preventDefault();
});
$("#mass-editor-form").addEventListener("input", (event) => {
  event.target.removeAttribute("aria-invalid");
  setMassError("", true);
});
$("#mass-editor-form").addEventListener("submit", (event) => {
  event.preventDefault();
  if (replacing) return;
  const {row, key} = massEdit;
  let changes;
  let selection = key;
  try {
    const record = massRecordFromEditor();
    if (row?.type === "inventory") {
      changes = {components: {[row.id]: record}};
    } else {
      const load = {
        id: row?.id ?? "load_" + crypto.randomUUID(), label: massValue("label", true),
        category: massValue("category", true), record,
      };
      const existing = documentState.mass_properties?.loads ?? [];
      changes = {loads: row ? existing.map((item) => item.id === row.id ? load : item) : [...existing, load]};
      selection = "load:" + load.id;
    }
  } catch (error) {
    setMassError(error.message, true);
    return;
  }
  setMassError("", true);
  commitMassChanges(changes, row ? "Dati di massa applicati." : "Elemento aggiunto alla distinta.", () => {
    if (massEditor.open) massEditor.close();
    selectMassItem(selection);
    syncControls();
    massItem.focus();
  }, (error) => {
    if (!massEditor.open) massEditor.showModal();
    setMassError(error.message, true);
  });
});
$("#mass-report-json").addEventListener("click", () => {
  const report = {schema_version: 1, document: documentState, core: coreResources.core, mass_properties: massReport};
  download(JSON.stringify(report, null, 2) + "\n", "application/json", "bikecraft-masse.json");
});
$("#mass-report-csv").addEventListener("click", () => {
  download(massCsv(massReport), "text/csv;charset=utf-8", "bikecraft-distinta.csv");
});
$("#lock-frame").addEventListener("click", () => editConstraints({frame_locked: !constraints.frame_locked}));
$("#restore-geometry").addEventListener("click", () => {
  nameInput.value = lastResult.effective_geometry.name;
  render(lastResult, false);
  previewState = "ready";
  dirty = lastValidDirty;
  syncControls();
  status("Ultime quote valide ripristinate.");
});
$("#geometry").addEventListener("submit", (event) => event.preventDefault());
fields.addEventListener("input", event => {
  if (event.target === seatingPositionMode || event.target.closest("#mass-panel, #tube-profiles, #rear-triangle-selection")) return;
  if (event.target === handlebarType) syncHandlebarKind(true);
  if (event.target === forkType) syncForkType();
  if (event.target === seatingInputs.get("post_kind")) {
    const travel = seatingInputs.get("dropper_travel_mm");
    if (event.target.value === "dropper" && documentState.seating.post_kind === "rigid") {
      const exposed = documentState.seating.position_control
        ? documentState.seating.exposed_length_mm : Number(seatingInputs.get("exposed_length_mm").value);
      travel.value = lastDropperSettings?.travel ?? Math.max(0, Math.min(100, exposed - 10));
      seatingInputs.get("dropper_compression_mm").value = lastDropperSettings?.compression ?? 0;
    }
    syncSeatingKind(true);
  }
  if (!event.target.closest(".control-mode") && event.target.type !== "checkbox") {
    scheduleUpdate(true, event.target);
  }
});
drawing.addEventListener("click", event => {
  const load = event.target.closest("[data-cargo]");
  if (load) {
    openInspector("panel-tubes");
    cargo.open(load.dataset.cargo);
    return;
  }
  const cable = event.target.closest("[data-cable-guide], [data-cable-route]");
  if (cable) {
    openInspector("panel-tubes");
    const {cableGuide, cableRoute} = cable.dataset;
    cables.open(cableGuide ? "guides" : "routes", cableGuide || cableRoute);
    return;
  }
  if (event.target.closest("[data-rack]")) {
    openInspector("panel-tubes");
    rack.open();
    return;
  }
  if (event.target.closest("[data-pump]")) {
    openInspector("panel-tubes");
    pump.open();
    return;
  }
  const fender = event.target.closest("[data-fender]");
  if (fender) {
    openInspector("panel-tubes");
    fenders.open(fender.dataset.fender);
    return;
  }
  const mount = event.target.closest("[data-accessory]");
  if (mount) {
    openInspector("panel-tubes");
    accessories.open(mount.dataset.accessory);
    return;
  }
  const rear = event.target.closest("[data-rear-part]");
  if (rear) {
    openInspector("panel-tubes");
    rearTriangle.select(rear.dataset.rearPart);
    return;
  }
  const extra = event.target.closest("[data-extra-tube]");
  if (extra) {
    frameTopology.open(extra.dataset.extraTube);
    return;
  }
  const tube = event.target.closest("[data-tube]");
  if (tube) {
    rearContext = false;
    tubeMember.value = tube.dataset.tube;
    openInspector("panel-tubes");
    syncTubeInspector();
    rearTriangle.syncSelection();
    return;
  }
  const brake = event.target.closest("[data-brake]");
  if (brake) {
    openInspector("panel-drivetrain");
    brakes.select(brake.dataset.brake);
    return;
  }
  const drivetrain = event.target.closest("[data-drivetrain]");
  if (drivetrain) {
    selectDrivetrain(drivetrain.dataset.drivetrain, true);
    if (drivetrain.dataset.drivetrain === "pedals") {
      pedalFit.select(drivetrain.dataset.drivetrainPart.endsWith("_left") ? "left" : "right");
    }
    return;
  }
  const seating = event.target.closest("[data-seating]");
  if (seating) {
    selectSeatingComponent(seating.dataset.seating);
    openInspector("panel-seating");
    return;
  }
  const component = event.target.closest("[data-component]");
  if (component) {
    selectComponent(component.dataset.component);
    openInspector("panel-cockpit");
    return;
  }
  const wheel = event.target.closest("[data-wheel]");
  if (!wheel || !documentState?.wheels) return;
  openInspector("panel-wheels");
  selectedWheel = wheel.dataset.wheel.split(".")[1];
  applyWheelView();
});
for (const button of document.querySelectorAll("[data-view]")) {
  button.addEventListener("click", () => {
    view = button.dataset.view;
    scheduleUpdate(false);
  });
}

function viewForProject(requestedView, document) {
  return requestedView === "cockpit" && !document?.front_end ? "side" : requestedView;
}

async function replaceProject(load, options) {
  const {unsaved, message, dialog, reportError, projectView = renderedView} = options;
  replacing = true;
  syncControls();
  if (!dialog?.open) status("Caricamento del progetto…");
  try {
    const result = await load(projectView, ++revision);
    view = viewForProject(projectView, result.document);
    selectedWheel = "rear";
    selectedComponent = "stem";
    selectedSeating = "post";
    selectedDrivetrain = "crankset";
    openInspector("panel-geometry");
    resetHistory(result.document, unsaved);
    render(result, true);
    previewState = "ready";
    if (dialog?.open) dialog.close();
    status(message);
  } catch (error) {
    if (error instanceof CoreUnavailableError) {
      coreFailed(error, () => replaceProject(load, options));
    } else {
      status(error.message, true);
      if (dialog) {
        if (!dialog.open) dialog.showModal();
        reportError(error.message);
      }
    }
  } finally {
    replacing = false;
    syncControls();
  }
}

function showPresetDescription() {
  $("#preset-description").textContent = newPreset.selectedOptions[0]?.dataset.description ?? "";
}

function newProjectError(message = "") {
  const error = $("#new-project-error");
  error.textContent = message;
  error.hidden = !message;
}

$("#new").addEventListener("click", () => {
  newForm.reset();
  showPresetDescription();
  newProjectError();
  $("#discard-notice").hidden = !dirty;
  $("#create-project").textContent = dirty ? "Scarta e crea" : "Crea progetto";
  newDialog.showModal();
  newName.select();
});
newPreset.addEventListener("change", showPresetDescription);
$("#cancel-new").addEventListener("click", () => newDialog.close());
newDialog.addEventListener("cancel", (event) => {
  if (replacing) event.preventDefault();
});
newForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (replacing) return;
  const name = newName.value.trim();
  if (!name) {
    newProjectError("Inserisci un nome per il progetto.");
    newName.focus();
    return;
  }
  const preset = newPreset.value;
  const controls = [newName, newPreset, $("#cancel-new"), $("#create-project")];
  for (const control of controls) control.disabled = true;
  newForm.setAttribute("aria-busy", "true");
  newProjectError();
  try {
    await replaceProject(
      (view, ticket) => core.request(ticket, {operation: "project.new", payload: {preset, name}, view: viewForProject(view)}),
      {unsaved: true, message: "Nuovo progetto creato.", dialog: newDialog, reportError: newProjectError},
    );
  } finally {
    for (const control of controls) control.disabled = false;
    newForm.removeAttribute("aria-busy");
    if (newDialog.open) newName.focus();
  }
});

$("#open").addEventListener("click", () => $("#file").click());
$("#file").addEventListener("change", async (event) => {
  const file = event.target.files[0];
  event.target.value = "";
  if (!file || $("#open").disabled) return;
  if (dirty && !window.confirm("Scartare le modifiche al progetto attuale e aprire il file JSON?")) return;
  await replaceProject(async (view, ticket) => {
    if (file.size > 512_000) throw new Error("Il file supera 512 kB.");
    const documentJson = await file.text();
    const imported = JSON.parse(documentJson);
    if (!imported || typeof imported !== "object" || Array.isArray(imported)) {
      throw new Error("Il progetto deve essere un oggetto JSON.");
    }
    // Keep the source text so invalid numbers and nesting reach the core validator intact.
    return core.request(ticket, {documentJson, view: viewForProject(view, imported)});
  }, {unsaved: false, message: "Progetto aperto."});
});

const csvDialog = $("#csv-dialog");
const csvForm = $("#csv-form");
const csvFile = $("#csv-file");
const csvPreset = $("#csv-preset");
const csvRow = $("#csv-row");
const importFormat = $("#import-format");
const bcadPreset = $("#bcad-preset");
const MAX_BCAD_BYTES = 500_000;
const csvReview = $("#csv-review");
const csvAccept = $("#accept-csv");
const csvError = $("#csv-error");
let csvCandidate;
let csvLoading = false;

function clearCsvReview() {
  csvCandidate = undefined;
  csvReview.hidden = true;
  csvAccept.hidden = true;
  setCsvError();
}

function setCsvError(message = "") {
  csvError.textContent = message;
  csvError.hidden = !message;
}

function syncImportFormat() {
  const bcad = importFormat.value === "bcad";
  $("#csv-options").hidden = bcad;
  $("#bcad-options").hidden = !bcad;
  csvPreset.disabled = csvRow.disabled = bcad;
  bcadPreset.disabled = !bcad;
  csvFile.accept = bcad ? ".bcad,application/xml,text/xml" : ".csv,text/csv";
  $("#import-file-label").textContent = bcad ? "File BCAD" : "Tabella CSV";
}

function showImportReview(result, format, preset) {
  const report = result.import_report;
  const bcad = format === "bcad";
  const source = preset?.layout === "vertical" ? "Modello" : "Riga";
  $("#csv-project-name").textContent = bcad
    ? "BCAD " + (report.source_version ?? "· versione non dichiarata") + " · " + result.effective_geometry.name
    : `${source} ${report.row + 1} · ${result.effective_geometry.name}`;
  const graphic = $("#bcad-preview");
  graphic.hidden = !bcad;
  graphic.innerHTML = bcad ? result.svg : "";
  const mapped = $("#csv-mapped-fields");
  mapped.replaceChildren();
  const rows = bcad ? report.mapped_fields : Object.entries(preset.columns).map(([key, binding]) => ({
    key, field: binding.field, value: result.effective_geometry[binding.field], unit: angleFields.has(binding.field) ? "deg" : "mm",
  }));
  const importLabels = {
    front_outer_diameter: "Diametro esterno anteriore", rear_outer_diameter: "Diametro esterno posteriore",
    effective_top_tube: "Orizzontale effettivo", top_tube_angle: "Angolo orizzontale",
    front_center: "Avancentro", bb_height: "Altezza BB da terra",
  };
  for (const {key, field, value, unit} of rows) {
    const title = document.createElement("dt");
    title.textContent = `${fieldLabels.get(field) ?? importLabels[field] ?? field} · ${key}`;
    const number = document.createElement("dd");
    number.textContent = `${value} ${unit === "deg" ? "°" : unit}`;
    mapped.append(title, number);
  }
  const notes = $("#csv-notes");
  const translatedWarnings = {
    "Tabular import only; this is not a BCAD parser.": "L’importazione legge le quote tabellari del CSV.",
    "Vertical CSV import only; this is not a BCAD parser.": "L’export verticale contiene le quote di un solo modello.",
    "Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent.": "L’angolo sella è riferito alla corda dal movimento centrale alla sommità del piantone.",
    "Assumed fields remain demonstration defaults and require review.": "Verifica i valori di esempio usati per le quote mancanti.",
  };
  const warnings = report.warnings.map((warning) => translatedWarnings[warning] ?? warning);
  if (bcad) {
    warnings.unshift(`Preset · ${bcadPreset.selectedOptions[0].textContent}. Proprietà non convertite · ${report.ignored_count}.`);
  } else if (report.ignored_columns.length) {
    warnings.push("Colonne ignorate · " + report.ignored_columns.join(", "));
  }
  const assumptions = $("#bcad-assumptions");
  assumptions.open = false;
  assumptions.hidden = !bcad || !report.assumed_fields.length;
  if (report.assumed_fields.length) {
    const labels = report.assumed_fields.map((key) => fieldLabels.get(key) ?? (key === "name" ? "Nome" : key));
    if (bcad) {
      assumptions.querySelector("summary").textContent = `Quote del preset e derivate (${labels.length})`;
      assumptions.querySelector("ul").replaceChildren(...report.assumed_fields.map((field, index) => {
        const item = document.createElement("li");
        const value = result.effective_geometry[field];
        const display = typeof value === "number" ? `${value} ${angleFields.has(field) ? "°" : "mm"}`
          : typeof value === "string" ? value : value?.code ?? "—";
        item.textContent = `${labels[index]} · ${display}`;
        return item;
      }));
    } else {
      warnings.push("Valori di esempio · " + labels.join(", "));
    }
  }
  notes.replaceChildren(...warnings.map((warning) => {
    const item = document.createElement("li");
    item.textContent = warning;
    return item;
  }));
  $("#csv-discard-notice").hidden = !dirty;
  csvAccept.textContent = dirty ? "Scarta e importa" : "Usa progetto importato";
  csvReview.hidden = false;
  csvAccept.hidden = false;
  $("#csv-review-title").focus();
}

$("#open-csv").addEventListener("click", () => {
  csvForm.reset();
  syncImportFormat();
  clearCsvReview();
  csvDialog.showModal();
});
$("#cancel-csv").addEventListener("click", () => {
  if (!replacing) csvDialog.close();
});
csvDialog.addEventListener("cancel", (event) => {
  if (csvLoading || replacing) event.preventDefault();
});
csvForm.addEventListener("input", clearCsvReview);
importFormat.addEventListener("change", () => {
  csvFile.value = "";
  syncImportFormat();
  clearCsvReview();
});
csvForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (csvLoading || replacing) return;
  clearCsvReview();
  const file = csvFile.files[0];
  const format = importFormat.value;
  const projectView = viewForProject(renderedView);
  const controls = [...csvForm.elements].filter(control => !control.disabled);
  csvLoading = true;
  for (const control of controls) control.disabled = true;
  try {
    let preset, result;
    if (format === "bcad") {
      if (file.size > MAX_BCAD_BYTES) throw new Error("Il file BCAD supera 500 kB.");
      let bcad_text;
      try {
        bcad_text = new TextDecoder("utf-8", {fatal: true, ignoreBOM: true}).decode(await file.arrayBuffer());
      } catch {
        throw new Error("Il file BCAD deve essere codificato in UTF-8.");
      }
      result = await api("/api/import-bcad", {bcad_text, preset: bcadPreset.value, view: "side"});
    } else {
      const mapping = csvPreset.files[0];
      if (file.size + mapping.size > 512_000) throw new Error("I file di importazione superano 512 kB.");
      const [csv_text, presetText] = await Promise.all([file.text(), mapping.text()]);
      try {
        preset = JSON.parse(presetText);
      } catch {
        throw new Error("Il preset di mappatura deve essere un file JSON valido.");
      }
      result = await api("/api/import-csv", {csv_text, preset, row: csvRow.valueAsNumber - 1, view: projectView});
    }
    showImportReview(result, format, preset);
    csvCandidate = {result, projectView, format};
  } catch (error) {
    setCsvError(error.message);
  } finally {
    csvLoading = false;
    for (const control of controls) control.disabled = false;
  }
});
csvAccept.addEventListener("click", async () => {
  if (!csvCandidate || replacing) return;
  const {result: {document}, projectView, format} = csvCandidate;
  const controls = [...csvForm.elements].filter(control => !control.disabled);
  for (const control of controls) control.disabled = true;
  csvForm.setAttribute("aria-busy", "true");
  setCsvError();
  try {
    await replaceProject(
      (view, ticket) => core.request(ticket, {payload: {document}, view}),
      {unsaved: true, message: format === "bcad" ? "Progetto importato dal BCAD." : "Progetto importato dal CSV.", projectView, dialog: csvDialog, reportError: setCsvError},
    );
  } finally {
    for (const control of controls) control.disabled = false;
    csvForm.removeAttribute("aria-busy");
    if (csvDialog.open) csvAccept.focus();
  }
});

function download(contents, type, filename) {
  const href = URL.createObjectURL(new Blob([contents], {type}));
  const link = document.createElement("a");
  link.href = href;
  link.download = filename;
  link.click();
  // The browser may start reading a large Blob after the click returns.
  setTimeout(() => URL.revokeObjectURL(href), 10_000);
}

$("#save").addEventListener("click", () => {
  download(JSON.stringify(documentState, null, 2) + "\n", "application/json", "bikecraft.json");
  savedDocumentKey = documentKey;
  syncDocumentDirty();
  syncControls();
  status("File JSON pronto per il download.");
});
function currentDrawingExport() {
  const original = drawing.querySelector("svg");
  const svg = original.cloneNode(true);
  for (const layer of svg.querySelectorAll('[data-plan-chainline][display="none"]')) layer.remove();
  const grid = svg.querySelector('rect[fill="url(#bike-grid)"]');
  if (drawing.dataset.grid === "hide" && grid?.getAttribute("display") === "none") {
    grid.remove();
    svg.querySelector("#bike-grid")?.remove();
  }
  if (drawing.dataset.rearClearPlan === "true") {
    for (const overlay of svg.querySelectorAll("[data-seating], [data-drivetrain]")) overlay.remove();
  }
  const {width, height} = original.getBoundingClientRect();
  const viewportSvg = svg.outerHTML;
  const box = drawingView.baseBox();
  svg.setAttribute("viewBox", drawingView.baseAttribute());
  return {svg:svg.outerHTML, viewportSvg, document:documentState, view:renderedView, ratio:box[3] / box[2],
    viewport:{width:Math.round(width), height:Math.round(height)}};
}
const buildMessages = {
  queued: "Generazione in coda.",
  running: "SolidCraft sta generando il modello…",
  cancelling: "Annullamento della generazione…",
  complete: "Generazione completata.",
  failed: "Generazione non riuscita.",
  cancelled: "Generazione annullata.",
  interrupted: "Generazione interrotta.",
};
const updateMessages = {
  queued: "Aggiornamento in coda.",
  running: "SolidCraft sta aggiornando il modello…",
  cancelling: "Annullamento dell’aggiornamento…",
  complete: "Aggiornamento completato.",
  failed: "Aggiornamento non riuscito.",
  cancelled: "Aggiornamento annullato.",
  interrupted: "Aggiornamento interrotto.",
};

function buildIsActive(record) {
  return ["queued", "running", "cancelling"].includes(record?.status);
}

async function fingerprint(key) {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(key));
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

async function updateDocumentFingerprint() {
  const key = documentKey;
  const origin = projectKey;
  const [currentHash, originHash] = await Promise.all([
    fingerprint(key), origin === key ? null : projectFingerprint ?? fingerprint(origin),
  ]);
  if (origin === projectKey) projectFingerprint = originHash ?? currentHash;
  if (key === documentKey) documentFingerprint = currentHash;
  syncControls();
}

function buildIsStale(build) {
  return build.key ? build.key !== documentKey : Boolean(documentFingerprint && build.fingerprint !== documentFingerprint);
}

function updateSource() {
  const result = completedBuild?.record;
  if (!result?.update_eligible || completedBuild.id === unavailableUpdateSource ||
      !buildIsStale(completedBuild)) return null;
  const sameProject = completedBuild.projectGeneration === projectGeneration ||
    (reuseLoadedProjectSource && (completedBuild.projectKey
      ? completedBuild.projectKey === projectKey || completedBuild.key === projectKey
      : projectFingerprint && [completedBuild.projectFingerprint, completedBuild.fingerprint].includes(projectFingerprint)));
  return sameProject ? completedBuild : null;
}

function buildOrigin(job) {
  return job?.record?.source ?? job?.source;
}

async function persistBuilds() {
  const active = buildJob;
  const completed = completedBuild;
  const reference = async (job) => job?.id ? {
    id: job.id, name: job.name, fingerprint: job.fingerprint ?? await fingerprint(job.key),
    projectFingerprint: job.projectFingerprint ?? (job.projectKey ? await fingerprint(job.projectKey) : null),
  } : null;
  try {
    const [current, lastComplete] = await Promise.all([reference(active), reference(completed)]);
    if (active === buildJob && completed === completedBuild) {
      localStorage.setItem(buildStorageKey, JSON.stringify({current, lastComplete}));
    }
  } catch {
    // Session controls and downloads still work when browser storage is unavailable.
  }
}

function syncBuild(ready) {
  const record = buildJob?.record;
  const active = buildIsActive(record);
  const canStart = ready && !buildRequestInFlight && !active && (!buildJob || record);
  $("#build").disabled = !canStart;
  syncMiterBuild();
  $("#build-action-label").textContent = updateSource() ? "Aggiorna 3D" : "Genera 3D";
  $("#build-feedback").hidden = !buildJob;
  if (!buildJob) return;
  const feedback = $("#build-status");
  const origin = buildOrigin(buildJob);
  const unavailable = Boolean(origin && unavailableUpdateSource === origin.job_id);
  const messages = origin ? updateMessages : buildMessages;
  const headline = messages[record?.status] ?? (buildJob.id
    ? "Recupero dello stato della generazione…" : origin ? "Avvio dell’aggiornamento 3D…" : "Avvio della generazione 3D…");
  const detail = record?.error?.message;
  const message = buildError ? "Stato della generazione non disponibile. " + buildError
    : [headline, detail !== headline && detail].filter(Boolean).join(" ");
  const currentMessage = [
    message,
    origin?.input_sha256 ? "Revisione di origine " + origin.input_sha256.slice(0, 12) + "." : null,
    (record?.miter_joints?.length || buildJob.payload?.miter_joints?.length)
      ? "Sgolature selezionate: " + (record?.miter_joints?.length || buildJob.payload.miter_joints.length) + "." : null,
    buildIsStale(buildJob) ? "Operazione riferita a una revisione precedente." : null,
  ].filter(Boolean).join(" ");
  if (feedback.textContent !== currentMessage) feedback.textContent = currentMessage;
  feedback.classList.toggle("error", Boolean(buildError || record?.status === "failed" || record?.status === "interrupted"));
  const cancel = $("#cancel-build");
  cancel.hidden = !active || record.status === "cancelling";
  cancel.disabled = buildRequestInFlight;
  const retry = $("#retry-build");
  retry.hidden = unavailable || !(buildJob.id || buildJob.payload) ||
    (!buildError && !["failed", "cancelled", "interrupted"].includes(record?.status));
  retry.disabled = buildRequestInFlight;
  const freshRecovery = $("#fresh-build-recovery");
  freshRecovery.hidden = !origin || !["failed", "interrupted"].includes(record?.status);
  freshRecovery.disabled = !canStart;
  $("#review-build").hidden = !completedBuild;
  if (completedBuild) {
    const result = completedBuild.record;
    const stale = buildIsStale(completedBuild);
    $("#downloads").hidden = false;
    $("#build-revision").textContent = [
      completedBuild.name, result.input_sha256?.slice(0, 12),
      Number.isInteger(result.body_count) ? result.body_count + " solidi verificati" : null,
      result.miter_joints?.length ? result.miter_joints.length + " sgolature" : null,
    ].filter(Boolean).join(" · ");
    $("#build-artifact-state").textContent = stale
      ? "Risultati di una revisione precedente." : "Risultati dell’ultima revisione valida.";
    $("#build-artifact-state").dataset.stale = String(stale);
  }
}

function updateArtifactLink(id, href) {
  const link = $("#" + id);
  link.hidden = !href;
  if (href) link.href = href;
  else link.removeAttribute("href");
}

function showBuildArtifacts(job, record) {
  const origin = $("#build-source-artifacts");
  if (record.job_id !== completedBuild?.id) origin.open = false;
  origin.hidden = !record.download.source_native;
  completedBuild = {
    id: record.job_id, key: job.key, name: job.name, fingerprint: job.fingerprint,
    projectKey: job.projectKey, projectFingerprint: job.projectFingerprint, projectGeneration: job.projectGeneration, record,
  };
  for (const [id, key] of [
    ["native", "native"], ["step", "step"], ["build-report", "validation"], ["build-manifest", "manifest"],
    ["build-mass-report", "mass_report"], ["build-bom", "bom"], ["build-update-report", "update_report"],
    ["build-source-native", "source_native"], ["build-source-step", "source_step"], ["build-source-manifest", "source_manifest"],
  ]) {
    updateArtifactLink(id, record.download[key]);
  }
  const source = $("#build-update-source");
  source.hidden = !record.source?.input_sha256;
  source.textContent = source.hidden ? "" : "Revisione di origine · " + record.source.input_sha256.slice(0, 12);
  const summary = $("#build-update-summary");
  const changes = record.update_summary;
  summary.hidden = !changes;
  summary.textContent = changes ? [
    "Parti CAD", changes.preserved.length + " conservate", changes.added.length + " aggiunte",
    changes.removed.length + " rimosse", changes.replaced.length + " sostituite",
  ].join(" · ") : "";
}

function acceptBuildRecord(record) {
  const newJob = !buildJob.id;
  buildJob.id = record.job_id;
  buildJob.record = record;
  if (record.error?.code === "source_unavailable" && buildOrigin(buildJob)) {
    unavailableUpdateSource = buildOrigin(buildJob).job_id;
  }
  const complete = record.status === "complete" && record.download;
  if (complete) showBuildArtifacts(buildJob, record);
  if (newJob || complete) persistBuilds();
}

function buildStatusPath(id) {
  return "/api/build/status?id=" + encodeURIComponent(id);
}

function buildRequestFailed(error) {
  const origin = buildOrigin(buildJob);
  if ((error.code === "source_unavailable" && origin) || (error.code === "job_conflict" && !buildJob.id)) {
    if (error.code === "source_unavailable") unavailableUpdateSource = origin.job_id;
    buildJob.record = {status: "failed", source: origin, error: {code: error.code, message: error.message}};
    buildJob.payload = undefined;
    return;
  }
  buildError = error.message;
  if (error.status === 404 && buildJob.id) {
    buildJob.id = undefined;
    buildJob.record = {status: "interrupted"};
    buildJob.payload = undefined;
    persistBuilds();
  }
}

async function restoreBuilds() {
  let stored;
  try {
    stored = JSON.parse(localStorage.getItem(buildStorageKey));
  } catch {
    return;
  }
  const current = stored?.current ?? stored?.lastComplete;
  if (!current?.id || !current.name || !current.fingerprint) return;
  buildJob = current;
  buildRequestInFlight = true;
  syncControls();
  try {
    await updateDocumentFingerprint();
    const previous = stored.lastComplete;
    if (previous?.id && previous.id !== current.id) {
      try {
        const record = await api(buildStatusPath(previous.id));
        if (record.status === "complete" && record.download) showBuildArtifacts(previous, record);
      } catch {
        // A previous result can disappear independently of the active job.
      }
    }
    acceptBuildRecord(await api(buildStatusPath(current.id)));
  } catch (error) {
    buildRequestFailed(error);
  } finally {
    buildRequestInFlight = false;
    syncControls();
    scheduleBuildPoll();
  }
}

function scheduleBuildPoll(delay = 500) {
  if (!buildIsActive(buildJob?.record) || buildError || buildRequestInFlight) return;
  const generation = buildPollGeneration;
  buildTimer = setTimeout(async () => {
    try {
      const record = await api(buildStatusPath(buildJob.id));
      if (generation !== buildPollGeneration) return;
      acceptBuildRecord(record);
    } catch (error) {
      if (generation !== buildPollGeneration) return;
      buildRequestFailed(error);
    }
    syncControls();
    scheduleBuildPoll();
  }, delay);
}

async function runBuildCommand(path, payload) {
  clearTimeout(buildTimer);
  ++buildPollGeneration;
  buildError = undefined;
  buildRequestInFlight = true;
  syncControls();
  $("#build-status").focus();
  try {
    acceptBuildRecord(await api(path, payload));
  } catch (error) {
    buildRequestFailed(error);
  } finally {
    buildRequestInFlight = false;
    syncControls();
    scheduleBuildPoll();
  }
}

function startBuild(source = null, joints = source?.record.miter_joints ?? []) {
  buildJob = {
    key: documentKey, projectKey, projectGeneration, name: lastResult.effective_geometry.name,
    source: source ? {job_id: source.id, input_sha256: source.record.input_sha256} : null,
    payload: {
      document: documentState, core: coreResources.core, idempotency_key: crypto.randomUUID(),
      ...(source && {source_job_id: source.id}),
      ...(joints.length && {miter_joints: joints}),
    },
  };
  runBuildCommand("/api/build/start", buildJob.payload);
}

$("#build").addEventListener("click", () => {
  const source = updateSource();
  if (!source) {
    startBuild();
    return;
  }
  $("#build-source-description").textContent = [
    "Modello di origine", source.name, source.record.input_sha256?.slice(0, 12),
    source.record.miter_joints?.length ? source.record.miter_joints.length + " sgolature da mantenere" : null,
  ].filter(Boolean).join(" · ");
  $("#start-fresh-build").textContent = source.record.miter_joints?.length ? "Genera da zero senza sgolature" : "Genera da zero";
  buildOptions.showModal();
});
$("#close-build-options").addEventListener("click", () => buildOptions.close());
$("#start-fresh-build").addEventListener("click", () => {
  buildOptions.close();
  startBuild();
});
$("#start-update-build").addEventListener("click", () => {
  const source = updateSource();
  if (!source) return;
  buildOptions.close();
  startBuild(source);
});
$("#fresh-build-recovery").addEventListener("click", () =>
  startBuild(null, buildJob?.record?.miter_joints ?? buildJob?.payload?.miter_joints ?? []));
$("#cancel-build").addEventListener("click", () =>
  runBuildCommand("/api/build/cancel", {job_id: buildJob.record.job_id}));
$("#retry-build").addEventListener("click", () => {
  if (!buildJob.record) {
    if (buildJob.id) runBuildCommand(buildStatusPath(buildJob.id));
    else runBuildCommand("/api/build/start", buildJob.payload);
  } else if (buildIsActive(buildJob.record)) {
    buildError = undefined;
    syncControls();
    $("#build-status").focus();
    scheduleBuildPoll(0);
  } else {
    runBuildCommand("/api/build/retry", {job_id: buildJob.record.job_id});
  }
});

function position(event) {
  return new DOMPoint(event.clientX, event.clientY).matrixTransform(drag.transform);
}

drawing.addEventListener("pointerdown", (event) => {
  const handle = event.target.closest("[data-drag]");
  if (!handle || !canDrag(handle.dataset.drag) || $("#save").disabled || event.button !== 0) return;
  event.preventDefault();
  openInspector("panel-geometry");
  drag = {id: event.pointerId, handle, transform: handle.ownerSVGElement.getScreenCTM().inverse(),
          x: handle.getAttribute("cx"), y: handle.getAttribute("cy")};
  drawing.setPointerCapture(event.pointerId);
  syncControls();
});
drawing.addEventListener("pointermove", (event) => {
  if (drag?.id !== event.pointerId) return;
  const {x, y} = position(event);
  drag.handle.setAttribute("cx", x);
  drag.handle.setAttribute("cy", y);
});
function restoreHandle() {
  drag.handle.setAttribute("cx", drag.x);
  drag.handle.setAttribute("cy", drag.y);
  drag = undefined;
  syncControls();
}
drawing.addEventListener("pointerup", (event) => {
  if (drag?.id !== event.pointerId) return;
  const {x, y} = position(event);
  const handle = drag.handle.dataset.drag;
  restoreHandle();
  const [driving] = modeOptions[constraints.mode][1];
  const stack = Number((-y).toFixed(1));
  const seatAngle = inputs.get("seat_angle").valueAsNumber * Math.PI / 180;
  const horizontal = driving === "reach" ? x : x + stack / Math.tan(seatAngle);
  const rear = axleSeatModes.get(constraints.rear_mode) ?? constraints.rear_mode;
  const change = handle === "head"
    ? {[driving]: horizontal, stack}
    : {[rear]: rear === "chainstay" ? Math.hypot(x, y) : -x, bb_drop: -y};
  if (handle === "rear" && x >= 0) return;
  for (const [key, value] of Object.entries(change)) inputs.get(key).value = value.toFixed(1);
  scheduleUpdate(true);
});
drawing.addEventListener("lostpointercapture", (event) => {
  if (drag?.id === event.pointerId) restoreHandle();
});

function loadProjectOptions(bootstrap) {
  for (const preset of bootstrap.presets) {
    const [label, description] = presetCopy[preset.id] ?? [preset.label, preset.description];
    const option = new Option(label, preset.id);
    option.dataset.description = description;
    newPreset.add(option);
    bcadPreset.add(new Option(label, preset.id, preset.id === "road", preset.id === "road"));
  }
  for (const field of tubeFields) {
    for (const tube of bootstrap.tubes) {
      inputs.get(field).add(new Option(tube.code + " · " + tube.family + " · Ø" + tube.od, tube.code));
    }
  }
}

async function startCore(resume) {
  coreState = "loading";
  status("Caricamento del motore di calcolo…");
  syncControls();
  try {
    const bootstrap = coreResources ?? await api("/api/project");
    const {core: config, core_resources_json, core_resources_sha256} = bootstrap;
    await core.start(++revision, {core: config, core_resources_json, core_resources_sha256});
    if (!documentState) {
      const result = await core.request(++revision, {payload: {document: bootstrap.document}, view});
      token = bootstrap.token;
      loadProjectOptions(bootstrap);
      resetHistory(result.document, false);
      render(result, true);
      previewState = "ready";
    }
    coreResources = bootstrap;
    coreState = "ready";
    retryCoreAction = undefined;
    syncControls();
    if (!restoredBuilds) {
      restoredBuilds = true;
      restoreBuilds();
    }
  } catch (error) {
    coreFailed(error, resume ?? (() => status("Quote di studio. Verifica gli ingombri con i componenti reali.")));
    return;
  }
  if (resume) await resume();
  else status("Quote di studio. Verifica gli ingombri con i componenti reali.");
}

retryCore.addEventListener("click", () => {
  $("#status").focus();
  startCore(retryCoreAction);
});
startCore();
