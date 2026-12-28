import {bindComponentCatalog, catalogErrorMessage} from "./component-catalog.js";
import {bindAriaLabel, bindMessage, decimal, fileName, localizedOption, number, serverErrorCopy, signedDecimal, text, translateDrawing} from "./i18n.js";
import {bindDrivetrainGrid} from "./drivetrain-grid.js";
import {bindDrivetrainLab} from "./drivetrain-lab.js";
import {bindDrivetrainWizard} from "./drivetrain-wizard.js";
import {acceptDecimalComma} from "./decimal-input.js";
import {limitFor, withinLimit} from "./geometry-limits.js";
import {CoreClient, CoreUnavailableError} from "./core-client.js";
import {bindComponentLibrary, renderCatalogEvidence, unofficialMark} from "./component-library.js";
import {bindDriveSizing} from "./drive-sizing.js";
import {bindProjectWizard} from "./project-wizard.js";
import {bindBikeWizard} from "./bike-wizard.js";
import {bindUseVariant} from "./use-variant.js";
import {bindRiderProfile, withAvatar} from "./rider-profile.js";
import {bindRearDerailleur} from "./rear-derailleur.js";
import {bindFrontDerailleur} from "./front-derailleur.js";
import {bindPedalFit} from "./pedal-fit.js";
import {panelGroups, panels, primary} from "./panels/index.js";
import {bindStepThrough} from "./step-through.js";
import {mountDiagrams, mountEditorDiagrams} from "./panels/diagram.js";
import {bindPalettes} from "./palettes.js";
import {bindBrakes} from "./brakes.js";
import {bindCargo} from "./cargo.js";
import {bindCables} from "./cables.js";
import {bindCableSteering} from "./cable-steering.js";
import {bindRack} from "./rack.js";
import {bindPump} from "./pump.js";
import {bindFenders} from "./fenders.js";
import {bindAccessories} from "./accessories.js";
import {bindBossAccess} from "./boss-access.js";
import {bindRider} from "./rider.js";
import {bindFit} from "./fit.js";
import {bindUci} from "./uci.js";
import {bindLean} from "./lean.js";
import {bindPowerUnit} from "./power-unit.js";
import {bindStationLaunch} from "./station-launch.js";
import {bindTandem} from "./tandem.js";
import {bindLongtail} from "./longtail.js";
import {LONGTAIL_PRESET} from "./longtail-preset.js";
import {bindBeamStudy} from "./beam-study.js";
import {bindBakfiets} from "./bakfiets.js";
import {bindSteering} from "./steering.js";
import {bindForkTravel} from "./fork-travel.js";
import {bindMiterCnc} from "./miter-cnc.js";
import {bindWorkshop} from "./workshop.js";
import {bindConstructionExport} from "./construction-export.js";
import {bindDrawingComparison} from "./drawing-comparison.js";
import {bindCadPreview} from "./cad-preview.js";
import {bindDrawingParts} from "./drawing-parts.js";
import {bindDetachedDrawing} from "./detached-drawing.js";
import {directText} from "./direct-edit-messages.js";
import {bindTubeBend} from "./tube-bend.js";
import {componentInspector, componentControl, positionHeadsetTarget} from "./component-inspector.js";
import {bindDrawingTubes} from "./drawing-tubes.js";
import {bindDrawingHandles} from "./drawing-handles.js";
import {bindSideDimensions} from "./side-dimensions.js";
import {bindDrawingOverlays} from "./drawing-overlays.js";
import {bindTubeInspector} from "./tube-inspector.js";
import {SECTION_PRESETS, TUBE_MATERIALS, presetOf, storedSection, overrideStations, shapesLabel, stationName,
  drawCrossSection, drawLongitudinal, describeJoin, sectionErrorMessage} from "./tube-sections.js";
import {bindTubeCatalogPicker} from "./tube-catalog-picker.js";
import {bindStandardDimensions, standardCode, withStandardAnnotations} from "./standard-dimensions.js";
import {applyTubeShades} from "./tube-shades.js";
import {bindDrawingView} from "./drawing-view.js";
import {bindDrawingExport} from "./drawing-export.js";
import {bindOrientation} from "./orientation.js";
import {bindPreferences} from "./preferences.js";
import {bindDrawingSheet} from "./drawing-sheet.js";
import {annotationErrorId, bindAnnotations} from "./annotations.js";
import {bindRearTriangle} from "./rear-triangle.js";
import {bindSeatSleeve} from "./seat-sleeve.js";
import {bindProjectArchive} from "./project-archive.js";
import {bindFabrication} from "./fabrication.js";
import {bindProjectTemplates} from "./project-templates.js";
import {bindFrameAppearance} from "./frame-appearance.js";
import {bindFrameEvidence} from "./frame-evidence.js";
import {bindFrameTopology} from "./frame-topology.js";
import {bindFrontCargo} from "./front-cargo.js";
import {bindSpecialFrames} from "./special-frames.js";
import {bindTopologyPresets, confirmFrameType} from "./topology-preset-ui.js";
import {bindFrameConnectivity} from "./frame-connectivity.js";
import {bindMassSupport} from "./mass-support.js";
import {clearCopy, keepCopy, markCopy, markReload, readCopy, takeReload} from "./project-recovery.js";

const $ = (selector) => document.querySelector(selector);
const multiUser = $('meta[name="bikecraft-mode"]')?.content === "multi-user";
let workspace, workspaceModule, accountName, activeArchive;

const drawing = $("#drawing");
const standardDimensions = bindStandardDimensions(drawing, $("#drawing-standard-dimensions"),
  $("#open-drawing-settings"), $("#drawing-settings"), {
    apply: (document, before) => commitProjectEdit(undefined, {document},
      {id:"drawing.layout.updated"}, undefined, undefined, before),
    canEdit: () => !replacing && !drag && coreState === "ready" && previewState === "ready",
  });
const centerlines = $("#drawing-centerlines");
const centerlinePreference = "bikecraft.drawing.centerlines";
try { centerlines.checked = localStorage.getItem(centerlinePreference) !== "off"; } catch {}
function applyCenterlines() {
  for (const axis of drawing.querySelectorAll("[data-tube-centerline]")) {
    if (centerlines.checked) axis.removeAttribute("display");
    else axis.setAttribute("display", "none");
  }
}
centerlines.addEventListener("change", () => {
  applyCenterlines();
  try { localStorage.setItem(centerlinePreference, centerlines.checked ? "on" : "off"); } catch {}
});
const drawingView = bindDrawingView(drawing, $("#drawing-view-tools"), () => { drawingHandles.cancel(); standardDimensions.cancel(); }, positionHeadsetTarget);
bindDetachedDrawing({entry:$("#open-detached-drawing"), status:$("#detached-status"), drawing,
  paint:svg => applyTubeShades(svg, lastResult?.document)});
const fields = $("#fields");
const preferences = bindPreferences({
  entry: $("#open-preferences"), dialog: $("#preferences-dialog"), drawing, download,
  resetPaletteLayout: () => palettes.resetLayout(),
  onChange: values => {
    workspace?.refreshLanguage();
    drawingParts.setDefaultGrid(values.canvas_grid);
    translateDrawing(drawing.querySelector("svg"));
    standardDimensions.refresh();
    rearTriangle.refreshLanguage();
    for (const controller of panelControllers.values()) controller.refreshLanguage?.();
    fillPanelChooser();
    syncMountedWheelTitles(documentState?.wheels);
    syncControls();
    if (lastResult) {
      syncBoardMetrics(lastResult);
      syncDerivedDeltas(undefined, false);
      if (lastResult.mass_properties) renderMassReport(lastResult.mass_properties);
    }
  },
});
bindOrientation($("#studio-rotate-device"));
// Every numeric field takes the decimal separator Studio displays.
acceptDecimalComma(document, {
  language: () => preferences.current().ui_language,
  reject: () => status(text("input.decimalPoint"), true),
});
const onExportCoreError = error => { if (error instanceof CoreUnavailableError) coreFailed(error); };
let drawingRequestPending = false;
async function drawingRequest(operation, payload) {
  if (drawingRequestPending) throw new Error(text("construction.busy"));
  drawingRequestPending = true;
  try {
    return await core.request(++revision, {operation, payload});
  } finally {
    drawingRequestPending = false;
  }
}
const makeRaster = (svg, settings) => drawingRequest("studio.raster", {svg, settings});
const componentSelection = {only:false, chosen:new Set()};
const componentRequest = (operation, payload) => core.request(++revision, {operation, payload});
const drawingExport = bindDrawingExport({
  entry: $("#open-drawing-export"), dialog: $("#drawing-export-dialog"),
  download, makeRaster, current: currentDrawingExport, onCoreError: onExportCoreError,
  componentSelection, componentRequest, massCsv,
  makeDxf: (project, view, components) => drawingRequest("studio.dxf", {
    document:project, view, components, language:preferences.current().ui_language,
  }),
});
bindConstructionExport({
  dialog: $("#drawing-export-dialog"), current: () => documentState, download,
  request: drawingRequest,
  onCoreError: onExportCoreError,
});
const drawingComparison = bindDrawingComparison({
  entry: $("#open-comparison"), dialog: $("#comparison-dialog"), current: () => documentState,
  history: () => undoHistory.slice().reverse().map(({document}) => document),
  language: () => preferences.current().ui_language, fieldLabel: key => fieldLabel(key) ?? key,
  request: drawingRequest, download, onCoreError: onExportCoreError,
});
const drawingSheet = bindDrawingSheet({
  entry: $("#open-sheet"), dialog: $("#sheet-dialog"), download, defaults: preferences.current,
  componentSelection,
  current: () => ({document:documentState, view:renderedView, name:lastResult.effective_geometry.name,
    standards:exportStandards(), mass:massReport, svg:lastResult.svg}),
  render: (document, view, settings, components) => core.request(++revision, {
    operation: "studio.sheet", view, payload: {document, settings, components, centerlines:centerlines.checked,
      ui_language:preferences.current().ui_language},
  }),
  makePdf: pages => core.request(++revision, {operation: "studio.pdf", payload: {pages}}),
  makeBatch: (entries, format) => core.request(++revision, {operation: "studio.batch", payload: {entries, format}}),
  makeRaster, onCoreError: onExportCoreError,
});
const drawingAnnotations = bindAnnotations({
  entry: $("#open-annotations"), dialog: $("#annotation-dialog"), board: drawing,
  getResult: () => lastResult,
  commit: (annotations, success, failure) => commitProjectEdit(
    "project.annotations", {annotations}, {id:"annotation.updated"}, success, failure),
});
const nameInput = $("#field-name");
const newDialog = $("#new-project");
const newForm = $("#new-project-form");
const newName = $("#new-name");
const newPreset = $("#new-preset");
const metalControls = $("#metal-starter-controls");
const metalPurpose = $("#metal-purpose");
const metalArchetype = $("#metal-archetype");
const metalSize = $("#metal-size");
const metalStarters = [];
const metalChoice = "metal-starters";
const localizedPresets = new Set(["blank", "road", "gravel", "rigid_mtb", "minivelo_406", "minivelo_451"]);
const groups = [
  ...primary.sections,
  ["seat", ["seat_bend_height", "seat_bend_offset", "seat_od", "seat_wall"]],
  ["wheels", ["front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "fork_length", "fork_offset", "lower_headset_stack"]],
  ["head", ["head_od", "head_id", "head_upper_od", "top_joint_inset", "down_joint_inset", "seat_joint_inset"]],
  ["tubes", ["top_tube", "down_tube", "seat_stay_drop"]],
];
const geometryFieldKeys = new Set(groups.flatMap(([, keys]) => keys));
const fieldLabel = key => geometryFieldKeys.has(key) ? text("geometry.field." + key) : undefined;
const angleFields = new Set(["head_angle", "seat_angle", "top_tube_angle", "bb_to_hands_angle"]);
const referenceFields = new Set(["reach", "stack", "head_angle", "seat_angle", "bb_drop",
  "effective_top_tube", "top_tube_angle", "front_center", "rear_horizontal"]);
const scheduleFields = new Set([...referenceFields, "head_length", "seat_length", "chainstay",
  "fork_length", "fork_offset", "lower_headset_stack"]);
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
  reach_stack: ["reach", "stack"],
  effective_top_tube_stack: ["effective_top_tube", "stack"],
  effective_top_tube_angle: ["effective_top_tube", "top_tube_angle"],
  front_center_head_length: ["front_center", "head_length"],
  [handlebarMode]: [...handlebarFields.keys()],
  [barDistancesMode]: [...barDistanceFields],
  [handMode]: [...handFields],
};
const defaultConstraints = {mode: "reach_stack", rear_mode: "chainstay", bb_mode: "bb_drop", locked_fields: [], frame_locked: false};
let documentState, token, drag, geometryControls, lastResult, coreResources, retryCoreAction;
let constraints = defaultConstraints;
let view = preferences.current().start_view;
let renderedView = view;
let revision = 0;
let timer;
let replacing = 0;
let experimentalSleeve;
let dirty = false;
let lastValidDirty = false;
let documentKey, savedDocumentKey, projectKey;
// A browser download cannot report whether the file reached the disk (#138).
// Each save keeps a safety copy in the browser (project-recovery.js), offered
// after a restart or another project. failedDownloadKey is a save the browser
// refused to start, uncopiedKey a save without the copy: both stay unsaved.
let failedDownloadKey, uncopiedKey;
let recoveryCopy = multiUser ? undefined : readCopy();
// A start offers a copy once: after a crash, not at every visit.
let recoveryOffered = Boolean(recoveryCopy && !recoveryCopy.reopened && !recoveryCopy.start_offered);
if (recoveryOffered) recoveryCopy = markCopy({start_offered:true}) ?? recoveryCopy;
let lazyFailure = false;
const undoHistory = [];
const redoHistory = [];
const historyLimit = 50;
const undoEdit = $("#undo-edit");
const redoEdit = $("#redo-edit");
let buildJob, completedBuild, buildTimer, buildError;
let unavailableUpdateSource;
let buildRequestInFlight = false;
let freecadBusy = false;
let freecadFormat = "fcstd";
const buildDialog = $("#build-dialog");
const freecadResults = new Map();
let buildPollGeneration = 0;
let documentFingerprint, projectFingerprint;
let projectGeneration = 0;
let reuseLoadedProjectSource = true;
let restoredBuilds = false;
const buildStorageKey = "bikecraft:studio-builds:v1";
const buildOptions = $("#build-options");
const cadPreviewEntry = $("#open-cad-preview");
bindCadPreview({
  entry: cadPreviewEntry, dialog: $("#cad-preview-dialog"), download,
  current: () => completedBuild && {
    mesh: completedBuild.record.download.mesh,
    name: completedBuild.name,
    revision: completedBuild.record.input_sha256?.slice(0, 12),
    stale: buildIsStale(completedBuild),
  },
});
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
const tubePickers = new Map();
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
// Each category is a launcher tile in the dock; opening one shows it as a floating panel.
// The palette controller keeps open categories independent; disclosure never replaces their controls.
const launchers = document.createElement("div");
launchers.id = "inspector-launchers";
launchers.className = "launcher-grid";
launchers.setAttribute("role", "group");
bindAriaLabel(launchers, "panel.launchers");
fields.append(launchers);
const inspectorPanels = new Map();
const palettes = bindPalettes({dock: launchers, drawing});
function disclosure(group, {id, copy, icon, hint = copy + "Hint", caption = copy, format = "tall"}) {
  const panel = document.createElement("details");
  panel.id = id;
  panel.className = "inspector-section";
  panel.dataset.panelFormat = format;

  const summary = document.createElement("summary");
  const label = document.createElement("span");
  bindMessage(label, copy);
  if (hint) {
    const description = document.createElement("small");
    bindMessage(description, hint);
    label.append(description);
  }
  if (caption !== copy) {
    const short = document.createElement("span");
    short.className = "strip-caption";
    bindMessage(short, caption);
    label.className = "palette-title";
    summary.append(short);
  }
  summary.append(studioIcon(icon), label);
  summary.dataset.l10nTitle = copy;
  summary.title = text(copy);
  const content = document.createElement("div");
  content.className = "section-content";
  panel.append(summary, content);
  // The slot keeps the tile's place in the dock while the open panel floats above the page.
  const slot = document.createElement("div");
  slot.className = "launcher-slot";
  slot.append(panel);
  group.append(slot);
  inspectorPanels.set(id, {panel, content, summary});
  palettes.register(panel, copy, caption);

}
// Topologia is the first category: the frame family is chosen before its dimensions.
// The bike wizard opens from the project toolbar, not from the dock.
for (const [index, {copy, panels: members}] of panelGroups.entries()) {
  const group = document.createElement("div");
  group.className = "launcher-group";
  group.setAttribute("role", "group");
  group.style.setProperty("--members", members.length);
  const title = document.createElement("span");
  title.id = "component-group-" + index;
  title.className = "launcher-group-name";
  bindMessage(title, copy);
  group.setAttribute("aria-labelledby", title.id);
  group.append(title);
  launchers.append(group);
  for (const member of members) disclosure(group, member);
}
// On narrow touch screens the strip shows icons without captions: this chooser names every
// panel, by family, before it opens. Wider screens show the captions and hide it.
const panelChooser = document.createElement("select");
panelChooser.id = "panel-chooser";
panelChooser.className = "panel-chooser";
bindAriaLabel(panelChooser, "panel.chooser");
function fillPanelChooser() {
  const prompt = localizedOption("panel.chooserPrompt", "");
  prompt.disabled = true;
  prompt.selected = true;
  panelChooser.replaceChildren(prompt, ...panelGroups.map(({copy, panels: members}) => {
    const family = document.createElement("optgroup");
    family.label = text(copy);
    family.append(...members.map(member => localizedOption(member.copy, member.id)));
    return family;
  }));
}
fillPanelChooser();
// Palette navigation, not an edit of the surrounding geometry form.
for (const type of ["input", "change"]) panelChooser.addEventListener(type, event => event.stopPropagation());
panelChooser.addEventListener("change", () => {
  const id = panelChooser.value;
  panelChooser.selectedIndex = 0;
  if (!inspectorPanels.has(id)) return;
  openInspector(id);
  inspectorPanels.get(id).summary.focus();
});
$("#focus-drawing").before(panelChooser);
const topologyPanel = inspectorPanels.get("panel-topology").content;
const geometryPanel = inspectorPanels.get("panel-geometry").content;
const geometryReference = $("#geometry-reference");
const geometryReferenceEntry = $("#geometry-reference-entry");
const geometryReferenceReview = $("#geometry-reference-review");
const geometryReviewSummary = geometryReferenceReview.querySelector("summary");
const geometryReviewLinks = document.querySelectorAll("[data-review-geometry-targets]");
let geometryTargets = new Map();
geometryReference.addEventListener("input", event => event.stopPropagation());
geometryReference.addEventListener("change", () => syncGeometry(lastResult.effective_geometry, documentState.wheels));
for (const button of geometryReviewLinks) {
  button.addEventListener("click", () => {
    button.closest("dialog")?.close();
    revealControl(geometryReviewSummary, true);
  });
}
for (const button of geometryReferenceReview.querySelectorAll("[data-geometry-field]")) {
  button.addEventListener("click", () => {
    const key = button.dataset.geometryField;
    const control = key === "front_tire_height" && documentState.wheels
      ? wheelInputs.front.tire_height_mm : inputs.get(key);
    revealControl(control, true);
  });
}
const tubesPanel = inspectorPanels.get("panel-tubes").content;
// Topologia is its own palette; its controls (and their transactions) are the ones that used to sit in a disclosure.
topologyPanel.append(...$("#topology-staging").children);
$("#topology-staging").remove();
const wheelsPanel = inspectorPanels.get("panel-wheels").content;
const cockpitPanel = inspectorPanels.get("panel-cockpit").content;
const steeringEntry = document.createElement("button");
steeringEntry.id = "open-steering";
steeringEntry.type = "button";
bindMessage(steeringEntry, "steering.entry");
steeringEntry.disabled = true;
cockpitPanel.append(steeringEntry);
const steering = bindSteering({
  entry: steeringEntry,
  dialog: $("#steering-dialog"),
  language: () => preferences.current().ui_language,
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
    if (documentState.drivetrain) {
      openInspector("panel-rider");
      pedalFit.select("left");
    } else {
      openDriveGrid();
    }
  },
});
function freecadRequest(document, format) {
  return {document, core:coreResources.core, ...(format === "step" && {format})};
}

function profileLabel(profile) {
  try {
    return text("freecad.profile." + profile);
  } catch {
    return profile;  // A profile without copy still names the exported scope.
  }
}

function freecadStatusValues(result) {
  return {
    version:result.freecad_version, revision:result.document_sha256.slice(0,12),
    scope:profileLabel(result.profile),
  };
}

function exportRequest(document, format) {
  // STEP always uses the direct OCP backend; FCStd stays on FreeCAD.
  return format === "step"
    ? api("/api/step-build", {document, core:coreResources.core})
    : api("/api/freecad-build", freecadRequest(document, format));
}

function exportStatus(format, state) {
  return (format === "step" ? "step." : "freecad.") + state;
}

function exportStatusValues(format, result) {
  return () => (format === "step" ? directStepStatusValues : freecadStatusValues)(result);
}

function exportErrorMessage(format, error) {
  return format === "step" ? directStepErrorMessage(error) : [freecadErrorMessage(error)];
}

function showFreecadDownload(link, result, format) {
  link.hidden = !result;
  if (result) link.href = result.download;
  else link.removeAttribute("href");
  bindMessage(link, format === "step" ? "freecad.downloadStep" : "freecad.download");
}

function bindStudyFreecad({dialog, get, current, validateStudy}) {
  const group = get("freecad");
  const button = get("freecad-build");
  const format = get("freecad-format");
  const status = get("freecad-status");
  const alert = get("freecad-error");
  const link = get("freecad-download");
  const files = new Map();
  let selected, pending = false, generation = 0;

  function clearError() {
    alert.hidden = true;
    bindMessage(alert, "");
  }

  function sync() {
    const candidate = dialog.open ? current() : null;
    if (candidate?.result !== selected) {
      selected = candidate?.result;
      ++generation;
      pending = false;
      files.clear();
      if (document.activeElement === link || (!selected && document.activeElement === button)) {
        group.querySelector("summary").focus();
      }
      clearError();
    }
    button.disabled = !candidate || (candidate.blocked && !pending);
    button.setAttribute("aria-disabled", String(button.disabled || pending));
    format.disabled = pending;
    const file = files.get(format.value);
    showFreecadDownload(link, file, format.value);
    bindMessage(status, pending ? exportStatus(format.value, "pending") : file ? exportStatus(format.value, "ready") : "",
      file ? exportStatusValues(format.value, file) : undefined);
  }

  format.addEventListener("change", () => {
    clearError();
    sync();
  });
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    format.value = "fcstd";
    sync();
  });
  button.addEventListener("click", async () => {
    const candidate = current();
    if (button.disabled || pending || !dialog.open || !candidate) return;
    clearError();
    const mine = ++generation, outputFormat = format.value;
    const active = () => mine === generation && dialog.open && current()?.result === candidate.result;
    pending = true;
    sync();
    try {
      const {study} = await validateStudy(candidate.payload);
      if (!active()) return;
      const result = await exportRequest(study, outputFormat);
      if (active()) files.set(outputFormat, result);
    } catch (error) {
      if (!active()) return;
      bindMessage(alert, ...exportErrorMessage(outputFormat, error));
      alert.hidden = false;
    } finally {
      if (active()) {
        pending = false;
        sync();
      }
    }
  });
  return sync;
}

const bakfietsEntry = document.createElement("details");
bakfietsEntry.className = "advanced-controls";
bakfietsEntry.innerHTML = '<summary data-l10n="special.bakfiets.entry">Cargo a passo lungo</summary><button type="button" id="open-bakfiets" data-l10n="special.bakfiets.open" disabled>Studia lo sterzo remoto</button>';
cockpitPanel.append(bakfietsEntry);
bindMessage(bakfietsEntry.querySelector("summary"), "cargo.linkage");
bindMessage(bakfietsEntry.querySelector("button"), "special.bakfiets.open");
const bakfiets = bindBakfiets({
  entry: $("#open-bakfiets"), dialog: $("#bakfiets-dialog"), currentDocument: () => documentState, download,
  build: (options, snapshot) => startBuild(null, [], {kind:"bakfiets", ...options}, snapshot),
  validateStudy: payload => api("/api/bakfiets-document", payload),
  bindFreecad: bindStudyFreecad,
  applyProject:(snapshot,configuration)=>commitProjectEdit("project.special_frame.apply",{family:snapshot.special_frame.family,variant:snapshot.special_frame.variant,name:snapshot.geometry.name,geometry:Object.fromEntries(Object.entries(snapshot.geometry).filter(([,v])=>typeof v==="number")),configuration},{id:"special.catalog.applied"},undefined,undefined,snapshot),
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
tandemEntry.innerHTML = '<summary data-l10n="special.tandem.entry">Tandem</summary><button type="button" id="open-tandem" data-l10n="special.tandem.open" disabled>Studia due postazioni</button>';
cockpitPanel.append(tandemEntry);
bindMessage(tandemEntry.querySelector("summary"), "special.tandem.entry");
bindMessage(tandemEntry.querySelector("button"), "special.tandem.open");
const tandem = bindTandem({
  entry: $("#open-tandem"), dialog: $("#tandem-dialog"), currentDocument: () => documentState, download,
  build: (options, snapshot) => startBuild(null, [], {kind:"tandem", ...options}, snapshot),
  validateStudy: payload => api("/api/tandem-document", payload),
  bindFreecad: bindStudyFreecad,
  applyProject:(snapshot,configuration)=>commitProjectEdit("project.special_frame.apply",{family:snapshot.special_frame.family,variant:snapshot.special_frame.variant,name:snapshot.geometry.name,geometry:Object.fromEntries(Object.entries(snapshot.geometry).filter(([,v])=>typeof v==="number")),configuration},{id:"special.catalog.applied"},undefined,undefined,snapshot),
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation:"project.tandem", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
});
// Longtail (rear cargo) study: its own frame and deck, computed by the core (native or WASM).
const longtail = bindLongtail({
  entry: $("#topology-study-longtail"), dialog: $("#longtail-dialog"),
  currentDocument: () => documentState, download, preset: () => LONGTAIL_PRESET,
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation:"project.longtail", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
  geometry: async (payload) => {
    try {
      // A transforming operation returns a preview of the edited study frame; only its document is used.
      return await core.request(++revision, {operation:"project.geometry", payload, view:"side"});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
});
// What the host behind /api/ provides. A host that declares nothing is the complete local service
// (self-hosted). BikeCraft online declares in its bootstrap what it leaves out; those
// controls are removed (studio.css, [data-host-*]) instead of failing after a click.
const hostCapabilities = {cad: true, study_documents: true};
function applyHostCapabilities(declared) {
  for (const key of Object.keys(hostCapabilities)) {
    hostCapabilities[key] = declared?.[key] !== false;
    const attribute = "host" + key.replace(/(^|_)([a-z])/g, (match, separator, letter) => letter.toUpperCase());
    if (hostCapabilities[key]) delete document.documentElement.dataset[attribute];
    else document.documentElement.dataset[attribute] = "unavailable";
  }
}
// Topologia lists the special-frame studies next to (not among) the frame presets. Tandem and long
// john reuse their real dialogs; a host that cannot validate and save their study documents shows
// them as unavailable, with the reason, instead of pretending to work.
const topologyStudies = [
  [$("#topology-study-tandem"), $("#open-tandem"), $("#tandem-dialog"), $("#topology-study-tandem-local")],
  [$("#topology-study-longjohn"), $("#open-bakfiets"), $("#bakfiets-dialog"), $("#topology-study-longjohn-local")],
];
let topologyStudyOpener;
for (const [button, entry, dialog] of topologyStudies) {
  button.addEventListener("click", () => {
    if (button.disabled || entry.disabled) return;
    topologyStudyOpener = button;
    entry.click();
  });
  // The study's own close handler focuses its cockpit entry; hand focus back to Topologia instead.
  dialog.addEventListener("close", () => {
    if (topologyStudyOpener !== button) return;
    topologyStudyOpener = undefined;
    setTimeout(() => { if (!dialog.open && button.isConnected) button.focus(); });
  });
}
function syncTopologyStudies() {
  for (const [button, entry, , note] of topologyStudies) {
    button.disabled = !hostCapabilities.study_documents || entry.disabled;
    note.hidden = hostCapabilities.study_documents;
  }
}
const powerUnitEntry = document.createElement("details");
powerUnitEntry.className = "advanced-controls";
powerUnitEntry.innerHTML = '<summary data-l10n="special.power.entry">Motore e gearbox</summary><button type="button" id="open-power-unit" data-l10n="special.power.open" disabled>Studia gruppo e batteria</button>';
bindMessage(powerUnitEntry.querySelector("summary"), "special.power.entry");
bindMessage(powerUnitEntry.querySelector("button"), "special.power.open");
const powerUnit = bindPowerUnit({
  entry: powerUnitEntry.querySelector("#open-power-unit"), dialog: $("#power-unit-dialog"), currentDocument: () => documentState, download,
  validateStudy: payload => api("/api/power-unit-document", payload),
  batteryPresets: () => componentLibrary.studyPresets("battery"),
  housingPresets: () => componentLibrary.studyPresets("power_housing"),
  request: async (payload) => {
    try {
      return await core.request(++revision, {operation:"project.power_unit", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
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
    openDriveGrid();
  },
});
const seatingInspector = inspectorPanels.get("panel-seating").content;
const drivetrainInspector = inspectorPanels.get("panel-drivetrain").content;
const massInspector = inspectorPanels.get("panel-mass").content;
const riderInspector = inspectorPanels.get("panel-rider").content;
riderInspector.append($("#rider-panel"));
const openRiderComponent = part => {
  const target = {seating: "panel-seating", front_end: "panel-cockpit", drivetrain: "panel-drivetrain"}[part];
  if (target) openInspector(target);
};
const rider = bindRider({
  openPalette: () => openInspector("panel-rider"),
  openComponent: openRiderComponent,
  panel: inspectorPanels.get("panel-rider").panel, viewEntry: $("#open-rider-view"), dialog: $("#rider-dialog"),
  current: () => documentState, download,
  language: () => preferences.current().ui_language,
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
  // The posture study edits the avatar; the saved body profile and posture preference travel with it.
  save: (configuration, onError) => commitProjectEdit(
    "assembly.rider", {configuration: withAvatar(documentState.rider ?? null, configuration)},
    {id:"rider.projectUpdated"}, undefined, onError),
});
const riderProfile = bindRiderProfile({
  root: $("#rider-panel"), current: () => documentState,
  currentView: () => view,
  switchToSide: () => document.querySelector('[data-view="side"]')?.click(),
  isRiderHidden: () => drawingParts.isPartHidden("rider"),
  showRiderLayer: () => drawingParts.setPartVisibleById("rider", true),
  openComponent: openRiderComponent,
  onSaved: () => rider.refresh(),
  save: (configuration, onError) => commitProjectEdit(
    "assembly.rider", {configuration}, {id:"riderProfile.projectUpdated"}, undefined, onError),
});
const fit = bindFit({
  entry: $("#open-fit"), riderEntry: $("#fit-rider-direct"), dialog: $("#fit-dialog"), current: () => documentState, download,
  riderSaved: () => rider.refresh(),
  request: async payload => {
    try {
      return await core.request(++revision, {operation:"project.fit", payload, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
  apply: (payload, onError) => commitProjectEdit(
    "project.fit.apply", payload, {id:"fit.projectApplied"}, undefined, onError),
});
const projectPanel = inspectorPanels.get("panel-project").content;
const projectChecks = $("#project-checks");
const projectChecksTitle = $("#project-checks-title");
const reviewProjectChecks = $("#review-project-checks");
reviewProjectChecks.addEventListener("click", () => revealControl(projectChecksTitle, true));
projectPanel.append($("label[for='field-name']"), nameInput, projectChecks, $("#component-library-entry"));
projectPanel.append($("#open-frame-appearance"), $("#open-project-templates"), $("#project-use-variant-entry"), $("#open-project-archive"), $("#open-encrypted-share"), $("#open-frame-evidence"));
const archiveRequest = (action, payload) => api("/api/archive/" + action, payload);
const projectArchive = bindProjectArchive({
  entry: $("#open-project-archive"), dialog: $("#project-archive-dialog"),
  current: () => documentState, fieldLabel,
  request: archiveRequest,
  workspace: multiUser ? {
    local: key => workspace?.local(key),
    sharing: (entry, button) => workspace.sharing(entry, button),
    active: () => activeArchive,
  } : undefined,
  publicRequest: (action, payload) => api("/api/public-archive/" + action, payload),
  openPublic: async (documentJson, reportError) => {
    const imported = JSON.parse(documentJson);
    if (!imported || typeof imported !== "object" || Array.isArray(imported)) throw new Error("invalid project");
    if (dirty && !window.confirm(text("archive.discard"))) return;
    await replaceProject((view, ticket) => core.request(ticket, {documentJson, view:viewForProject(view, imported)}),
      {unsaved:false, message:{id:"archive.opened"}, dialog:projectArchive.dialog, reportError, opened:true});
    if (coreState === "ready" && !projectArchive.dialog.open) $("#panel-geometry > summary").focus();
  },
  saved: (document, entry) => {
    if (document !== documentState) return;
    if (multiUser) activeArchive = entry;
    savedDocumentKey = documentKey;
    // The archive keeps this revision: a failed download of it no longer threatens the design.
    if (failedDownloadKey === documentKey) failedDownloadKey = undefined;
    if (uncopiedKey === documentKey) uncopiedKey = undefined;
    syncDocumentDirty();
    syncControls();
    status({id:"archive.saved"});
  },
  compareRevision: (document, revision, restore) => drawingComparison.openArchive(document, revision, restore),
  shareRevision: (document, entry, restore) => openArchiveShare(document, entry, restore),
  openRevision: async (revision, reportError, asTemplate = false) => {
    if (dirty && !window.confirm(text("archive.discard"))) return;
    let archived;
    const opened = await replaceProject(async (view, ticket) => {
      archived = await archiveRequest("get", {revision});
      const {document} = archived;
      return core.request(ticket, {payload: {document}, view: viewForProject(view, document)});
    }, {unsaved: asTemplate, message: {id:asTemplate ? "project.created" : "archive.opened"},
      dialog: projectArchive.dialog, reportError, opened: !asTemplate});
    if (opened && multiUser && !asTemplate) activeArchive = archived.entry;
    if (coreState === "ready" && !projectArchive.dialog.open) $("#panel-geometry > summary").focus();
  },
  download,
});
const projectTemplates = bindProjectTemplates({
  entry: $("#open-project-templates"), dialog: $("#project-templates-dialog"),
  isAssembly: () => Boolean(documentState?.assembly_version),
  browseArchive: () => $("#open-project-archive").click(),
  saveArchive: () => archiveRequest("save", {document:documentState}),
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
      return commitProjectEdit("project.template.apply", {template}, {id:"template.applied"}, success, failure);
    }
    try {
      const settings = template.kind === "visibility" ? drawingParts : drawingSheet;
      settings.restore(template.data);
    } catch (error) {
      failure(error);
      return;
    }
    success();
    status({id:template.kind === "visibility" ? "template.visibilityApplied" : "template.sheetApplied"});
  },
  download,
});
const frameEvidence = bindFrameEvidence({
  entry: $("#open-frame-evidence"), dialog: $("#frame-evidence-dialog"),
  current: () => documentState, fieldLabel,
  apply: (base, changes, success, failure) => commitProjectEdit(
    "project.evidence", {changes}, {id:"frameEvidence.saved"}, success, failure, base),
});
const frameAppearance = bindFrameAppearance({
  entry: $("#open-frame-appearance"), dialog: $("#appearance-dialog"),
  current: () => (documentState?.frame ?? documentState)?.appearance,
  apply: (appearance, success, failure) => commitProjectEdit(
    "project.appearance", {appearance}, {id:"appearance.saved"}, success, failure),
});
const componentLibrary = bindComponentLibrary({
  currentDocument: () => documentState,
  reloadReferences: async () => (await api("/api/project")).catalog_references,
  sharedStorage: multiUser ? (update, version) =>
    api("/api/tenant/library", update === undefined ? {} : {update, version}) : undefined,
  sharedLabel: key => workspace.local(key),
  request: async (operation, payload) => {
    try {
      return await core.request(++revision, {operation, payload, resultOnly: true});
    } catch (error) {
      if (error instanceof CoreUnavailableError) coreFailed(error);
      throw error;
    }
  },
  applyDocument: (document, onSuccess, onError) =>
    commitProjectEdit(undefined, {document}, {id:"library.applied"}, onSuccess, onError),
  download,
});
const componentCatalog = bindComponentCatalog({
  current: () => documentState,
  commit: (document, payload, onError) => commitProjectEdit("component.catalog_apply", payload,
    {id:"library.applied"}, undefined, onError, document),
});
const beamStudy = bindBeamStudy({
  entry: $("#open-beam-study"), dialog: $("#beam-study-dialog"),
  currentDocument: () => documentState,
  solve: payload => api("/api/beam-document", payload),
  build: study => api("/api/beam-build", {study, core:coreResources.core}),
});
async function changeFrameType(destination, snapshot, onError) {
  const operation = "project.special_frame.apply";
  const changes = {...destination, change_type:true};
  const plan = await core.request(++revision, {operation, payload:{document:snapshot,...changes},resultOnly:true});
  if (plan.reset.length && !await confirmFrameType(plan, destination)) return false;
  return commitProjectEdit(operation, changes, {id:"topology.preset.applied"}, undefined, onError, snapshot);
}
const topologyPresetUI = bindTopologyPresets({
  root: $("#topology-presets"), current: () => documentState,
  commit: changeFrameType,
});
const stepThroughUI = bindStepThrough($("#step-through-layout"), (topology, snapshot, failure) =>
  commitProjectEdit("project.geometry", {changes: {topology}}, {id:"topology.updated"},
    undefined, failure, snapshot));
const cargoPreview = payload => core.request(++revision,{operation:"project.special_frame.apply",payload,resultOnly:true});
const cargoDialog = $("#front-cargo-dialog");
const stationFields = bindStationLaunch($("#station-fields"),cargoPreview);
const cargoFields = bindFrontCargo($("#front-cargo-fields"),cargoPreview);
let cargoLaunch;
function openCargo(family, variant, apply) {
  cargoLaunch={apply,fields:family.launch_fields?stationFields:cargoFields,family,variant};
  $("#front-cargo-error").hidden=true;
  bindMessage($("#front-cargo-title"),family.label_key);
  cargoDialog.showModal();
  cargoFields.show(family.cargo_presets?family:null,variant);
  stationFields.show(family.launch_fields?family:null,variant);
  $("#launch-cargo-cad").hidden=!family.cargo_presets;
  (family.launch_fields?$("#station-fields > fieldset:not([hidden]) input"):$("#front-cargo-fields select")).focus();
}
cargoDialog.querySelector("form").addEventListener("submit",async event=>{
  event.preventDefault();
  const launch=cargoLaunch, submit=$("#front-cargo-apply");
  if(!launch || submit.disabled) return;
  submit.disabled=true;
  try {
    if(!(await launch.fields.valid()) || cargoLaunch!==launch) return;
    const configuration=launch.fields.read();
    let failure=null;
    cargoDialog.close();
    const applied=await launch.apply(configuration,error=>{failure=error;});
    if(!applied && failure) {
      cargoLaunch=launch;
      launch.fields.show(launch.family.launch_fields?launch.family:null,launch.variant);
      cargoDialog.showModal();
      const alert=$("#front-cargo-error");
      alert.textContent=failure.message; alert.hidden=false; alert.focus();
    }
  }
  catch (error) {
    cargoLaunch=launch;
    launch.fields.show(launch.family.launch_fields?launch.family:null,launch.variant);
    cargoDialog.showModal();
    const alert=$("#front-cargo-error");
    alert.textContent=error.message; alert.hidden=false; alert.focus();
  }
  finally { submit.disabled=false; }
});
$("#front-cargo-cancel").addEventListener("click",()=>cargoDialog.close());
cargoDialog.addEventListener("close",()=>{cargoLaunch=null;cargoFields.show(null);stationFields.show(null);});
const specialFrames = bindSpecialFrames({
  openCargo,
  root:$("#special-frames"),current:()=>documentState,
  load:()=>core.request(++revision,{operation:"project.special_frame.catalog",payload:{},resultOnly:true}),
  commit:changeFrameType,
  edit:family=>{const entry={beam:"#open-beam-study",power_unit:"#open-power-unit",tandem:"#open-tandem",long_john:"#open-bakfiets"}[family];if(entry)$(entry).click();},
});
const frameTopology = bindFrameTopology({
  entry: $("#open-topology"),
  dialog: $("#topology-dialog"),
  current: () => lastResult?.effective_geometry.topology,
  rearHostAvailable: host => {
    const stay = lastResult?.effective_geometry.rear_triangle?.stays?.[host.slice(5)];
    return Boolean(stay);
  },
  apply: (topology, success, failure) => commitProjectEdit(
    "project.geometry", {changes: {topology}}, {id:"topology.updated"}, success,
    error => failure({message: geometryErrorMessage(error)})),
  reveal: () => {
    openInspector("panel-topology");
  },
});
const frameConnectivity = bindFrameConnectivity({
  details: $("#connectivity-details"), button: $("#connectivity-run"),
  status: $("#connectivity-status"), progress: $("#connectivity-progress"), result: $("#connectivity-result"),
  heading: $("#connectivity-heading"), groups: $("#connectivity-groups"),
  anchors: $("#connectivity-anchors"), envelopes: $("#connectivity-envelopes"),
  current: () => documentState,
  request: document => core.request(++revision, {operation:"frame.connectivity", payload:{document}, resultOnly:true}),
  onError: onExportCoreError,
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
    {id:"rear.status.updated"}, onSuccess, onError,
  ),
  setPerSide: (family, value) => editTubeBends(family + "stay_drive", {set_per_side:value}),
  reveal: revealControl,
  cancel: () => status({id:"rear.status.unchanged"}),
  active: () => rearContext,
  activate: () => {
    rearContext = true;
    syncTubeInspector();
  },
  refresh: syncControls,
  formatError: geometryErrorMessage,
  reportFailure: error => status(error, true),
});
const seatSleeve = bindSeatSleeve({
  commit: (key, sleeve, success, error) => commitProjectEdit("project.geometry",
    {changes: {[key]: sleeve}}, {id:"sleeve.updated"}, success, error),
});
tubesPanel.append($("#rear-triangle-panel"));
for (const id of ["panel-seat-stays", "panel-chain-stays"]) {
  inspectorPanels.get(id).panel.addEventListener("toggle", rearTriangle.syncSelection);
}

function revealControl(control, focus = false) {
  if (!control) return;
  // Reveal outer panels first; an input may also belong to a component selector.
  const panels = [];
  for (let parent = control.parentElement; parent; parent = parent.parentElement) {
    if (parent.tagName === "DETAILS") panels.unshift(parent);
  }
  for (const panel of panels) panel.open = true;
  // The palette that holds the control comes forward (and is the one shown on narrow screens).
  const palette = control.closest(".inspector-section");
  if (palette) palettes.show(palette.id);
  const component = control.closest("[data-front-end-details]");
  if (component) selectComponent(component.dataset.frontEndDetails);
  const wheel = control.closest("[data-wheel-details], [data-frame-wheel]");
  if (wheel) { selectedWheel = wheel.dataset.wheelDetails ?? wheel.dataset.frameWheel; applyWheelView(); }
  const seating = control.closest("[data-seating-details]");
  if (seating) selectSeatingComponent(seating.dataset.seatingDetails);
  const part = control.closest("[data-drivetrain-part]");
  if (part) selectDrivetrain(part.dataset.drivetrainPart);
  if (focus) control.focus();
}
function openInspector(id) {
  palettes.show(id);
}

const studioTasks = $("#studio-tasks-dialog");
const openStudioTasks = $("#open-studio-tasks");
for (const panel of panels.filter(panel => panel.prepare || panel.copy.startsWith("mounted.") && panel.id !== "panel-wheels")) {
  if (studioTasks.querySelector('[data-studio-task="' + panel.id + '"]')) continue;
  const entry = document.createElement("button");
  entry.type = "button";
  entry.dataset.studioTask = panel.id;
  bindMessage(entry, panel.copy);
  studioTasks.querySelector(".studio-task-list").append(entry);
}
const taskButtons = [...studioTasks.querySelectorAll("[data-studio-task]")];
let lastEditorControl;
let invalidGeometryControl;

// The drivetrain study dimensions sit under the grids, outside the sidebar form, and follow the same rules.
const driveDimensions = $("#drive-dimension-fields");
for (const root of [fields, driveDimensions]) {
  root.addEventListener("focusin", ({target}) => {
    if (target.matches("input, select, textarea")) lastEditorControl = target;
  });
}
const clearInvalidControls = () => {
  for (const input of [...fields.querySelectorAll("[aria-invalid]"), ...driveDimensions.querySelectorAll("[aria-invalid]")]) {
    input.removeAttribute("aria-invalid");
  }
  for (const input of inputs.values()) if (input.validity?.customError) input.setCustomValidity("");
  for (const note of document.querySelectorAll(".geometry-field > .field-error")) {
    const control = document.getElementById(note.dataset.control);
    const described = control?.getAttribute("aria-describedby")?.split(/\s+/).filter(id => id && id !== note.id).join(" ");
    if (described) control.setAttribute("aria-describedby", described);
    else control?.removeAttribute("aria-describedby");
    note.remove();
  }
};
// The reason a geometry value was refused stays next to its field as well as in the status.
function showFieldError(control, message) {
  const field = control?.closest(".geometry-field");
  if (!field || !message) return;
  const note = document.createElement("small");
  note.className = "field-error";
  note.id = "error-" + control.id;
  note.dataset.control = control.id;
  note.textContent = message;
  field.append(note);
  const described = (control.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(Boolean);
  control.setAttribute("aria-describedby", [...described, note.id].join(" "));
}
$("#focus-drawing").addEventListener("click", () => drawing.focus());
const drawingStage = $(".drawing-stage");
const gestureNote = $("#drawing-gestures");
new ResizeObserver(() => {
  drawingStage.style.setProperty("--gesture-space", (gestureNote.offsetHeight + 6) + "px");
}).observe(gestureNote);
const drawingToolButtons = $(".drawing-tool-buttons");
const detailsToggle = $("#drawing-details-toggle");
const drawingDetails = $("#drawing-details-content");
function setDrawingDetails(open) {
  if (!open && drawingDetails.contains(document.activeElement)) detailsToggle.focus();
  detailsToggle.setAttribute("aria-expanded", String(open));
  drawingDetails.hidden = !open;
}
detailsToggle.addEventListener("click", () => setDrawingDetails(drawingDetails.hidden));
document.addEventListener("keydown", event => {
  if (event.defaultPrevented || event.isComposing || event.repeat || !event.altKey || !event.shiftKey ||
      event.ctrlKey || event.metaKey || event.code !== "KeyD" || $("dialog:modal") ||
      event.target.closest("input, textarea, select, [contenteditable]")) return;
  event.preventDefault();
  setDrawingDetails(drawingDetails.hidden);
  detailsToggle.focus({preventScroll:true});
});
$("#review-build").addEventListener("click", event => {
  event.preventDefault();
  setDrawingDetails(true);
  $("#downloads").focus();
});
drawingToolButtons.addEventListener("keydown", event => {
  const tool = event.target.closest(".drawing-tool-buttons > details[open]");
  if (event.key !== "Escape" || !tool || event.defaultPrevented) return;
  event.preventDefault();
  tool.open = false;
  tool.querySelector("summary").focus();
});
const moreViews = $("#view-more-actions");
const moreViewsButton = $("#view-more");
function positionViewActions() {
  if (!moreViews.matches(":popover-open")) return;
  const margin = 8;
  const gap = 4;
  const anchor = moreViewsButton.getBoundingClientRect();
  const below = Math.max(margin, anchor.bottom + gap);
  const above = Math.min(innerHeight - margin, anchor.top - gap);
  const spaceBelow = innerHeight - margin - below;
  const spaceAbove = above - margin;
  const border = moreViews.offsetHeight - moreViews.clientHeight;
  const contentHeight = moreViews.scrollHeight + border;
  const placeBelow = contentHeight <= spaceBelow || spaceBelow >= spaceAbove;
  const maxHeight = Math.max(0, placeBelow ? spaceBelow : spaceAbove);
  moreViews.style.maxHeight = maxHeight + "px";
  const {width, height} = moreViews.getBoundingClientRect();
  const left = Math.min(anchor.right, innerWidth - margin) - width;
  moreViews.style.left = Math.max(margin, left) + "px";
  moreViews.style.top = (placeBelow ? below : above - height) + "px";
}
moreViews.addEventListener("beforetoggle", event => {
  if (event.newState === "open") moreViews.style.removeProperty("max-height");
});
moreViews.addEventListener("toggle", positionViewActions);
const viewActionsResize = new ResizeObserver(positionViewActions);
viewActionsResize.observe(moreViews);
viewActionsResize.observe(moreViewsButton);
window.addEventListener("resize", positionViewActions);
window.addEventListener("scroll", positionViewActions, {passive: true});
// The dialog or editor takes focus from its visible launcher and can return it there.
moreViews.addEventListener("click", event => {
  if (!event.target.closest("button")) return;
  moreViews.hidePopover();
  moreViewsButton.focus({preventScroll: true});
}, true);
// "Back to <field>" names the last edited field it returns to; with no such
// field there is nothing to return to and the command is hidden.
const resumeEditor = $("#resume-editor");
const resumableControl = () => lastEditorControl?.isConnected && !lastEditorControl.matches(":disabled") ? lastEditorControl : undefined;
function controlName(control) {
  const labelled = control.getAttribute("aria-labelledby")?.split(/\s+/).map(id => document.getElementById(id)?.textContent).filter(Boolean).join(" ");
  const label = control.getAttribute("aria-label") || labelled || control.labels?.[0]?.textContent || "";
  return label.replace(/\s+/g, " ").trim();
}
function syncResumeEditor() {
  const control = resumableControl(), name = control && controlName(control);
  resumeEditor.hidden = !name;
  if (name) bindMessage(resumeEditor, "tasks.resumeField", {field: name});
}
moreViews.addEventListener("beforetoggle", event => {
  if (event.newState === "open") syncResumeEditor();
});
resumeEditor.addEventListener("click", () => {
  const control = resumableControl();
  if (control) revealControl(control, true);
});
$("#focus-invalid-geometry").addEventListener("click", () => revealControl(invalidGeometryControl, true));
openStudioTasks.addEventListener("click", () => studioTasks.showModal());
$("#close-studio-tasks").addEventListener("click", () => studioTasks.close());

for (const button of taskButtons) {
  button.addEventListener("click", () => {
    studioTasks.close();
    if (inspectorPanels.has(button.dataset.studioTask)) {
      const id = button.dataset.studioTask;
      openInspector(id);
      inspectorPanels.get(id).summary.focus();
      return;
    }
    switch (button.dataset.studioTask) {
      case "geometry": {
        const mode = modeSelectors.get("mode").select;
        revealControl(mode.disabled ? inspectorPanels.get("panel-geometry").summary : mode, true);
        break;
      }
      case "wheels": {
        const control = wheelPanel.querySelector(`[data-select-wheel="${selectedWheel}"]`);
        revealControl(control, true);
        break;
      }
      case "steering":
        revealControl(steeringEntry, true);
        steeringEntry.click();
        break;
      case "export": {
        const entry = $("#open-drawing-export");
        entry.focus();
        entry.click();
        break;
      }
      case "fabrication":
        fabrication.open(openStudioTasks);
        break;
    }
  });
}

const accessoryPanel = $("#accessories-panel");
tubesPanel.append(accessoryPanel);
const accessories = bindAccessories({
  panel: accessoryPanel,
  dialog: $("#accessory-dialog"),
  apply: (mounts, onSuccess, onError) => commitProjectEdit(
    "assembly.accessories", {mounts}, {id:"attachment.updated"}, onSuccess, onError),
});

const bossAccess = bindBossAccess({
  panel: $("#boss-access"), current: () => documentState,
  request: payload => core.request(++revision, {operation:"project.boss_access", payload, resultOnly:true}),
  onCoreError: onExportCoreError,
});

const fenders = bindFenders({
  panel: accessoryPanel,
  dialog: $("#fender-dialog"),
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.fenders", {changes}, {id:"fender.updated"}, onSuccess, onError),
});

const pump = bindPump({
  panel: accessoryPanel,
  dialog: $("#pump-dialog"),
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.pump", {changes}, {id:"pump.updated"}, onSuccess, onError),
});

const cargo = bindCargo({
  panel: $("#cargo-panel"),
  dialogs: {frame_bag: $("#frame-bag-dialog"), rack_load: $("#rack-load-dialog")},
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.cargo", {changes}, {id:"cargo.updated"}, onSuccess, onError),
  exportBag: async (format, a4) => {
    const document = documentState;
    try {
      const result = await core.request(++revision, {
        operation:"project.frame_bag_template", payload:{document}, resultOnly:true,
      });
      if (document !== documentState) throw new Error(text("frameEvidence.projectChanged"));
      if (format === "pdf") {
        if (!a4 && [result.width_mm, result.height_mm].some(value => value < 100 || value > 2000)) throw new Error(text("cargo.bag.pdfTooLarge"));
        const pdf = await core.request(++revision, {operation:"studio.frame_bag_pdf", payload:{a4,page:{svg:result.svg,page_mm:[Number(result.width_mm.toFixed(6)),Number(result.height_mm.toFixed(6))]}}, resultOnly:true});
        if (document !== documentState) throw new Error(text("frameEvidence.projectChanged"));
        download(pdf, "application/pdf", fileName("file.bagTemplate", {}, "pdf").replace(/\.pdf$/, a4 ? "-a4.pdf" : ".pdf"));
      } else download(result.svg, "image/svg+xml", fileName("file.bagTemplate", {}, "svg"));
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
  reportFailure: error => status(error, true),
});

const cableSteering = bindCableSteering({
  entry: $("#cable-steering-open"), dialog: $("#cable-steering-dialog"),
  unavailable: $("#cable-steering-unavailable"), current: () => documentState,
  request: payload => core.request(++revision, {operation:"project.cable_steering", payload, resultOnly:true}),
  onCoreError: onExportCoreError,
});
const cables = bindCables({
  panel: $("#cable-panel"),
  guideDialog: $("#cable-guide-dialog"),
  routeDialog: $("#cable-route-dialog"),
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.cables", {changes}, {id:"cables.updated"}, onSuccess, onError),
  reportFailure: error => status(error, true),
});

const rack = bindRack({
  panel: accessoryPanel,
  dialog: $("#rack-dialog"),
  apply: (changes, onSuccess, onError) => commitProjectEdit(
    "assembly.rack", {changes}, {id:"rack.updated"}, onSuccess, onError),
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
function openDriveGrid(part = "chainrings", index) {
  openInspector("panel-drivetrain");
  if (documentState?.drivetrain) {
    $("#drive-grid").open = true;
    driveGrid.focusBar(part, index);
  } else $("#attach-drivetrain").focus();
}
const driveGrid = bindDrivetrainGrid({
  root: $("#drive-grid"),
  commit: (changes) => commitProjectEdit("assembly.drivetrain", {changes}, {id:"drive.updated"}),
  advanced: () => {
    $("#drive-grid").open = false;
    revealControl($("#drivetrain-crank_length_mm"), true);
  },
});
const drivetrainPanel = $("#drivetrain-panel");
drivetrainInspector.append(drivetrainPanel);
const brakes = bindBrakes(inspectorPanels.get("panel-brakes").content, (side, changes) => {
  brakes.setError();
  commitProjectEdit("assembly.brakes", {changes: {[side]: changes}},
    {id:changes === null ? "brake.removed" : Object.hasOwn(changes, "bridge_mount") ? "brake.mountUpdated" : "brake.added"},
    undefined, (error) => brakes.setError(error.message));
});
const drivetrainDetails = $("#drivetrain-details");
const rearDerailleur = bindRearDerailleur($("#drivetrain-rear-derailleur"));
const frontDerailleur = bindFrontDerailleur($("#drivetrain-front-derailleur"));
const pedalFit = bindPedalFit($("#drivetrain-pedals"));
// The shoe editors belong to the rider; they keep one state and the same live edit pipeline, now in the Ciclista panel.
$("#rider-shoes-slot").append($("#drivetrain-shoe-controls"));
const driveSizing = bindDriveSizing(drivetrainDetails, $("#drivetrain-advanced"));
const attachDrivetrain = $("#attach-drivetrain");
const driveLabTask = document.createElement("button");
driveLabTask.id = "task-drivetrain-lab";
driveLabTask.type = "button";
driveLabTask.disabled = true;
bindMessage(driveLabTask, "drivetrainLab.title");
studioTasks.querySelector(".studio-task-list").append(driveLabTask);
const driveLab = bindDrivetrainLab({
  entry: $("#open-drivetrain-lab"), task: driveLabTask, current: () => documentState,
  request: (operation, payload) => api("/api/drivetrain-lab/" + operation, payload),
  commit: (source, study, onError) => commitProjectEdit("project.drivetrain_lab.save", {study},
    {id:"drivetrainLab.saved"}, undefined, onError, source),
  download,
});
const driveWizard = bindDrivetrainWizard({
  attach: attachDrivetrain, grid: $("#drive-grid"), catalog: componentCatalog,
  current: () => documentState,
  request: async (operation, payload, resultOnly) => {
    try {
      return await core.request(++revision, {operation, payload, view: "side", resultOnly});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
  commit: (source, document, onError) => commitProjectEdit(undefined, {document},
    {id: source.drivetrain ? "drive.updated" : "drive.added"}, undefined, onError, source),
  focusGrid: () => openDriveGrid(),
  exploreLab: (source, resume, candidate) => driveLab.open(source, undefined, resume, candidate),
  setError: setDrivetrainError,
});
$("#topology-studies").append(powerUnitEntry);
const drivetrainInputs = new Map();
let selectedDrivetrain = "crankset";
const massPanel = $("#mass-panel");
massInspector.append(massPanel);
const massEditor = $("#mass-editor");
const massSupport = bindMassSupport({
  entry: $("#open-mass-support"), status: $("#mass-support-status"), dialog: $("#mass-support-editor"),
  apply: (ground_uncertainty, success, failure) => commitMassChanges({ground_uncertainty},
    {id:ground_uncertainty ? "massSupport.applied" : "massSupport.removed"},
    success, error => { status({id:"massSupport.failure"}, true); failure(error); }),
});
const tubeEditor = $("#tube-editor");
const tubeEditorForm = $("#tube-editor-form");
const tubeMember = $("#tube-member");
const tubeKind = $("#tube-kind");
const tubeEditButton = $("#edit-tube");
const tubeSection = $("#tube-section-inspector");
const tubeSectionStation = $("#tube-section-station");
const tubeSectionPositions = new Map();
const tubeKinds = SECTION_PRESETS;
const tubeMaterial = $("#tube-material");
const tubeReference = $("#tube-reference");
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
const fabrication = bindFabrication({
  dialog: $("#fabrication-dialog"), entries: [...document.querySelectorAll("[data-open-fabrication]")],
  exportSheetLink: $("#export-open-sheet"),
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
  const disabled = miterHeadOptions.hidden || !miterHeadOverride.checked;
  $("#miter-head-diameters").disabled = disabled;
  if (disabled) for (const field of miterHeadDiameters) field.removeAttribute("aria-invalid");
}
const miterDownload = $("#download-miter");
const miterFormat = $("#miter-format");
const miterPaper = $("#miter-paper");
const miterExportStatus = $("#miter-export-status");
function syncMiterExport() {
  $("#miter-paper-field").hidden = miterFormat.value !== "pdf";
  bindMessage($("#miter-scale"), "miter.export." + miterFormat.value + "Help");
  bindMessage(miterDownload, "miter.export.download", {format:miterFormat.value.toUpperCase()});
  miterDownload.hidden = isCurvedBridgeMiter();
  miterDownload.disabled = !currentMiter?.template_svg || miterExportPending;
}
for (const control of [miterFormat, miterPaper]) {
  control.addEventListener("change", () => {
    miterExportRevision++;
    miterExportPending = false;
    bindMessage(miterExportStatus);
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
  bindMessage(hoodNote, miterJoint.selectedOptions[0]?.hasAttribute("data-flange")
    ? (dropoutStudyOnly ? "miter.hood.thickness" : "miter.hood.sector")
    : "miter.hood.cylinder");
  miterBuildOptions.hidden = dropoutStudyOnly || currentMiter?.target.diameter_basis === "explicit_analysis_input";
  miterBuild.disabled = miterBuildOptions.hidden || !currentMiter
    || $("#build-solidcraft").disabled || selectedMiters().length === 0;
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
  bindMessage(miterExportStatus);
  bindMessage(miterStatus);
  miterResult.hidden = true;
  miterPreview.replaceChildren();
  miterHeadSetup.hidden = true;
  miterButton.disabled = false;
  bindMessage(miterButton, isCurvedBridgeMiter() ? "miter.compute.cut" : "miter.compute.template");
  $("#miter-hood-hint").hidden = isBridgeMiter() || miterRearJoints.disabled
    || !miterRearJoints.querySelector("[data-hood-side][disabled]");
  syncMiterExport();
  syncMiterBuild();
}
miterEntry.addEventListener("click", () => {
  miterRearJoints.label = text("miter.group.rear");
  miterBridgeJoints.label = text("miter.group.bridge");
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
  const topology = lastResult.effective_geometry.topology;
  for (const old of miterJoint.querySelectorAll("[data-fitted]")) old.remove();
  for (const tube of topology?.extra_tubes ?? []) if (tube.material) {
    for(const end of ["start","end"]) {
      const option=new Option(tube.id+" · "+text("cables.guide."+end),"extra:"+tube.id+":"+end);
      option.dataset.fitted="";
      miterJoint.add(option);
    }
  }
  for (const option of miterJoint.querySelectorAll('option[value^="top_"]')) option.disabled = Boolean(topology?.omit_top_tube);
  for (const option of miterJoint.querySelectorAll('option[value^="down_"]')) option.disabled = Boolean(topology?.omit_down_tube);
  for (const choice of miterChoices.filter(choice => /^(top|down)_/.test(choice.value))) {
    choice.disabled = choice.value.startsWith("top_") ? Boolean(topology?.omit_top_tube) : Boolean(topology?.omit_down_tube);
  }
  miterRearJoints.hidden = miterRearJoints.disabled = !hasRear;
  if ((!hasRear && isRearMiter()) || miterJoint.selectedOptions[0]?.disabled) {
    const available = [...miterJoint.options].find(option => !option.disabled && !option.parentElement.disabled);
    miterJoint.value = available?.value ?? "";
  }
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
for (const field of miterHeadDiameters) {
  field.addEventListener("input", () => {
    if (field.validity.valid) field.removeAttribute("aria-invalid");
    clearMiter();
  });
}
$("#miter-form").addEventListener("invalid", ({target}) => {
  miterHeadOptions.open = true;
  target.setAttribute("aria-invalid", "true");
  bindMessage(miterStatus, "miter.error.headRange");
}, true);
const miterErrors = [
  ["Miter development requires", "miter.error.development"],
  ["round seat target", "miter.error.seat"],
  ["straight mating stay segment", "miter.error.stay"],
  ["curved mating stay segment end", "miter.error.curvedEdge"],
  ["may reach a mating stay segment end", "miter.error.straightEdge"],
  ["cannot prove one continuous cut", "miter.error.continuity"],
];
$("#miter-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  clearMiter();
  const requestId = miterRevision;
  const payload = {document:documentState, joint:miterJoint.value, template_language:preferences.current().ui_language};
  if (!miterHeadOptions.hidden && miterHeadOverride.checked) {
    payload.head_diameters_mm = miterHeadDiameters.map(field => field.valueAsNumber);
  }
  miterButton.disabled = true;
  bindMessage(miterStatus, "miter.status.calculating");
  try {
    const result = await core.request(++revision, {operation:"frame.miter", payload, resultOnly:true});
    if (!miterDialog.open || requestId !== miterRevision) return;
    if (result.template_unavailable) throw new Error(result.template_unavailable.message);
    const sector = result.target.flange_sector;
    const curvedBridge = result.source.path_kind === "arc" && result.status === "lateral_contact";
    if (!result.template_svg && !curvedBridge) {
      bindMessage(miterStatus, sector?.status === "outside_sector"
        ? "miter.status.outsideSector"
        : sector?.status === "axial_edge"
        ? "miter.status.axialEdge"
        : sector?.status === "unresolved_footprint"
        ? "miter.status.unresolvedFootprint"
        : isDropoutMiter()
        ? "miter.status.incompleteDropout"
        : isBridgeMiter()
        ? "miter.status.incompleteBridge"
        : isRearMiter()
        ? "miter.status.incompleteRear"
        : "miter.status.incomplete");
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
    bindMessage(miterStatus, curvedBridge
      ? "miter.status.curved"
      : result.status === "target_end_contact"
      ? "miter.status.targetEdge"
      : sector?.status === "within_sector"
      ? "miter.status.withinSector"
      : "miter.status.calculated");
    const [low, high] = result.outer_depth_range_mm.map(value => number(value));
    const resultTitle = $("#miter-result-title");
    bindMessage(resultTitle, curvedBridge ? "miter.preview.curvedTitle" : "miter.preview.title");
    $("#miter-export-options").hidden = curvedBridge;
    $("#miter-scale").hidden = curvedBridge;
    miterPreview.hidden = curvedBridge;
    const host = result.target.path_kind === "blend" ? text("miter.measure.blend")
      : result.target.path_kind === "arc" ? text("miter.measure.curvedStay", {radius:number(result.target.radius_mm)}) : "";
    if (curvedBridge) {
      const source = text("miter.measure.curvedSource", {radius:number(result.source.bend_radius_mm)});
      $("#miter-measurements").textContent = [source, host, text("miter.measure.curvedDepth", {low, high})]
        .filter(Boolean).join(" · ");
      miterResult.hidden = false;
      syncMiterExport();
      resultTitle.focus();
      return;
    }
    const section = result.source.outside_section;
    const conicalSource = section?.kind === "round_taper";
    const dimensions = section ? {width:number(section.width_mm), height:number(section.height_mm)} : {};
    const source = isBridgeMiter() && section?.kind === "oval"
      ? text("miter.measure.ovalBridge", dimensions)
      : isRearMiter() ? text("miter.measure.straightSpan", {span:number(result.source.straight_span_mm)}) : conicalSource
      ? text("miter.measure.taper", {from:number(section.joint_diameter_mm), to:number(section.far_diameter_mm)})
      : section ? text("miter.measure.oval", dimensions) : "";
    const diameters = result.target.outside_diameters_mm;
    const taperLabel = payload.head_diameters_mm ? "miter.measure.studyHead" : "miter.measure.projectHead";
    const target = host || ((payload.head_diameters_mm || diameters[0] !== diameters[1])
      ? text(taperLabel, {diameters:diameters.map(value => number(value)).join(" / ")}) : "");
    const development = conicalSource ? text("miter.measure.sector", {angle:number(section.sector_angle_deg)})
      : text("miter.measure.wrap", {wrap:number(result.wrap_mm)});
    $("#miter-measurements").textContent = [source, target, development, text("miter.measure.depth", {low, high})]
      .filter(Boolean).join(" · ");
    const setup = result.head_setup;
    miterHeadSetup.hidden = !setup;
    if (setup) {
      const edgeLabel = edge => {
        const size = number(edge.target_diameter_mm);
        return edge.on_target_end ? text("miter.head.endFace", {size}) : size + " mm";
      };
      bindMessage($("#miter-head-edges"), "miter.head.edges", {top:edgeLabel(setup.outer_top), bottom:edgeLabel(setup.outer_bottom)});
      const precut = setup.precut_reference;
      bindMessage($("#miter-precut-reference"), precut ? "miter.head.precutReference" : "miter.head.precutUnavailable",
        precut ? {angle:number(precut.angle_to_source_axis_deg), diameter:number(precut.sampled_target_diameter_range_mm[0])} : {});
    }
    // This SVG is generated by the core from fixed labels and finite dimensions.
    miterPreview.innerHTML = result.template_svg;
    miterResult.hidden = false;
    syncMiterExport();
    resultTitle.focus();
  } catch (error) {
    if (!miterDialog.open || requestId !== miterRevision) return;
    if (error instanceof CoreUnavailableError) coreFailed(error);
    const key = miterErrors.find(([match]) => error.message.includes(match))?.[1];
    bindMessage(miterStatus, key);
    if (!key) miterStatus.textContent = error.message;
  } finally {
    if (requestId === miterRevision) {
      miterButton.disabled = false;
      if (!currentMiter) miterButton.focus();
    }
  }
});
// The template file names its joint (and paper) in the interface language.
function miterFileName(joint, extension, paper) {
  const label = [...miterJoint.options].find(option => option.value === joint)?.textContent.trim() || joint;
  return fileName("file.miterName", {joint: paper ? label + " " + paper : label}, extension);
}
miterDownload.addEventListener("click", async () => {
  if (!currentMiter?.template_svg || miterExportPending) return;
  const {joint, template_svg: svg} = currentMiter;
  const format = miterFormat.value;
  if (format === "svg") {
    download(svg, "image/svg+xml", miterFileName(joint, "svg"));
    return;
  }
  const requestId = ++miterExportRevision;
  const payload = {
    ...currentMiterPayload, template_format: format,
    ...(format === "pdf" && {paper: miterPaper.value}),
  };
  miterExportPending = true;
  syncMiterExport();
  bindMessage(miterExportStatus, "miter.export.preparing");
  try {
    const result = await core.request(++revision, {operation:"frame.miter", payload, resultOnly:true});
    if (!miterDialog.open || requestId !== miterExportRevision) return;
    const file = result.template_export;
    if (!file) throw new Error(text("miter.export.unavailable"));
    const bytes = Uint8Array.from(atob(file.content_base64), char => char.charCodeAt(0));
    download(bytes, file.media_type, miterFileName(joint, file.format, file.paper));
    if (file.pages > 1) bindMessage(miterExportStatus, "miter.export.tiled", {pages:number(file.pages), overlap:number(file.overlap_mm)});
    else bindMessage(miterExportStatus, "miter.export.ready", {format:format.toUpperCase()});
  } catch (error) {
    if (!miterDialog.open || requestId !== miterExportRevision) return;
    if (error instanceof CoreUnavailableError) coreFailed(error);
    bindMessage(miterExportStatus);
    miterExportStatus.textContent = error.message;
  } finally {
    if (requestId === miterExportRevision) {
      miterExportPending = false;
      syncMiterExport();
      if (document.activeElement === document.body) miterDownload.focus();
    }
  }
});
for (const kind of tubeKinds) tubeKind.add(localizedOption("tube.kind." + kind, kind));
tubeMaterial.add(localizedOption("tube.authored.materialNone", ""));
for (const material of TUBE_MATERIALS) tubeMaterial.add(localizedOption("tube.authored.material." + material, material));
const massItem = $("#mass-item");
const attachMass = $("#attach-mass");
const riderMassItem = $("#rider-mass-item");
let massReport, massEdit;
let massRows = new Map();
const frontEndDetails = $("#front-end-details");
const attachFrontEnd = $("#attach-front-end");
const frontEndError = $("#front-end-error");
const frontEndInputs = new Map();
const forkType = document.createElement("select");
forkType.id = "front-end-fork-type";
forkType.add(localizedOption("front.rigid", "rigid"));
forkType.add(localizedOption("front.suspension", "suspension"));
const forkSuspensionInputs = new Map();
const forkSuspensionGrid = document.createElement("div");
forkSuspensionGrid.className = "input-grid";
forkSuspensionGrid.id = "fork-suspension-measures";
const forkSuspensionResult = document.createElement("p");
forkSuspensionResult.className = "front-end-datum";
const forkTravelEntry = document.createElement("button");
forkTravelEntry.id = "open-fork-travel";
forkTravelEntry.type = "button";
bindMessage(forkTravelEntry, "front.travelStudy");
const forkTravel = bindForkTravel({
  entry: forkTravelEntry, dialog: $("#fork-travel-dialog"), current: () => documentState,
  requestDomain: async (payload) => {
    try {
      return await core.request(++revision, {operation: "project.fork_steering_envelope", payload, resultOnly: true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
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
const dropHandPositions = ["tops", "hoods", "drops"];
const dropHandPosition = document.createElement("select");
dropHandPosition.id = "front-end-drop_hand_position";
for (const value of dropHandPositions) dropHandPosition.add(localizedOption("front." + value, value));
const handlebarType = document.createElement("select");
handlebarType.id = "front-end-handlebar_kind";
handlebarType.add(localizedOption("front.flat", "flat"));
handlebarType.add(localizedOption("front.drop", "drop"));
const handlebarHelp = document.createElement("p");
handlebarHelp.className = "front-end-datum";
const handlebarKinds = new Map([
  ["handlebar_width_mm", "flat"], ["handlebar_sweep_deg", "flat"], ["handlebar_rise_mm", "flat"],
  ["drop_width_mm", "drop"], ["drop_reach_mm", "drop"], ["drop_depth_mm", "drop"],
  ["drop_flare_deg", "drop"], ["drop_tail_mm", "drop"],
]);
let selectedComponent = "handlebar";
const frontEndPanels = new Map(panels.flatMap(panel =>
  (panel.components ?? []).map(([part]) => [part, inspectorPanels.get(panel.id)])));
const frontEndGroups = panels.flatMap(panel => panel.components ?? []);
const wheelPanel = document.createElement("section");
wheelPanel.className = "group wheel-panel";
const wheelInputs = {};
const wheelVisibility = {};
const drawingParts = bindDrawingParts(drawing, $("#drawing-parts"), visibility => {
  for (const [position, visible] of Object.entries(visibility)) {
    wheelVisibility[position].checked = visible;
  }
  applyWheelView();
}, () => riderProfile.sync(false));
let selectedWheel = "rear";

for (const [component, entries] of frontEndGroups) {
  const details = document.createElement("div");
  details.id = "front-end-" + component;
  details.dataset.frontEndDetails = component;
  details.hidden = true;
  const grid = document.createElement("div");
  grid.className = "input-grid";
  if (component === "handlebar") {
    const label = document.createElement("label");
    label.className = "wide";
    bindMessage(label, "front.barType");
    label.append(handlebarType);
    grid.append(label);
    frontEndInputs.set("handlebar_kind", handlebarType);
  }
  for (const key of entries) {
    const label = document.createElement("label");
    bindMessage(label, "front." + key);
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
  if (component !== "handlebar") bindMessage(help, "front." + component + "Help");
  const datum = document.createElement("p");
  datum.className = "front-end-datum";
  datum.dataset.frontEndDatum = component;
  datum.hidden = true;
  const notes = document.createElement("div");
  notes.className = "component-notes";
  const intro = document.createElement("p");
  bindMessage(intro, "equipment.frontIntro");
  notes.append(help, datum, intro);
  details.append(grid, notes);
  if (component === "fork") {
    const fit = document.createElement("p");
    fit.id = "front-hub-fit";
    fit.className = "front-end-datum";
    const advanced = document.createElement("details");
    advanced.className = "advanced-controls";
    const summary = document.createElement("summary");
    bindMessage(summary, "front.axleFit");
    advanced.id = "fork-axle-fit";
    const axleGrid = document.createElement("div");
    axleGrid.className = "input-grid";
    const label = document.createElement("label");
    bindMessage(label, "front.axleDiameter");
    const axle = document.createElement("input");
    axle.id = "front-end-fork_axle_diameter_mm";
    axle.type = "number";
    axle.step = "any";
    axle.disabled = true;
    axle.setAttribute("aria-describedby", "front-axle-help");
    const axleHelp = document.createElement("p");
    axleHelp.id = "front-axle-help";
    bindMessage(axleHelp, "front.axleHelp");
    frontEndInputs.set("fork_axle_diameter_mm", axle);
    label.append(axle);
    axleGrid.append(label);
    advanced.append(summary, axleGrid, fit, axleHelp);
    const suspension = document.createElement("details");
    suspension.className = "advanced-controls";
    const suspensionSummary = document.createElement("summary");
    bindMessage(suspensionSummary, "front.suspensionSummary");
    const forkTypeLabel = document.createElement("label");
    bindMessage(forkTypeLabel, "front.forkType");
    forkTypeLabel.append(forkType);
    for (const key of ["travel_mm", "compression_mm"]) {
      const field = document.createElement("label");
      bindMessage(field, "front." + key);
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
    bindMessage(suspensionHelp, "front.suspensionHelp");
    suspension.append(suspensionSummary, forkTypeLabel, forkSuspensionGrid, suspensionHelp, forkSuspensionResult, forkTravelEntry, forkTravel.unavailable);
    details.append(advanced, suspension);
  }
  if (component === "handlebar") {
    const contact = document.createElement("details");
    contact.id = "hand-contact";
    contact.className = "advanced-controls";
    const summary = document.createElement("summary");
    bindMessage(summary, "front.handContact");
    const contactGrid = document.createElement("div");
    contactGrid.className = "input-grid";
    const label = document.createElement("label");
    label.className = "wide";
    const contactLabel = document.createElement("span");
    contactLabel.id = "drop-hand-contact-label";
    bindMessage(contactLabel, "front.handPosition");
    dropHandPosition.setAttribute("aria-labelledby", contactLabel.id);
    label.append(contactLabel, dropHandPosition);
    contactGrid.append(label);
    frontEndInputs.set("drop_hand_position", dropHandPosition);
    for (const key of [
      "hand_offset_x_mm",
      "hand_offset_z_mm",
    ]) {
      const field = document.createElement("label");
      bindMessage(field, "front." + key);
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
    bindMessage(help, "front.handHelp");
    contact.append(summary, contactGrid, help);
    details.append(contact);
  }
  const host = frontEndPanels.get(component);
  (component === "handlebar" ? frontEndDetails : host.content).append(details);
  host.panel.addEventListener("toggle", event => {
    if (event.target === host.panel && host.panel.open) selectComponent(component);
  });
}

function selectComponent(component) {
  selectedComponent = component;
  for (const element of drawing.querySelectorAll("[data-component]")) {
    element.classList.toggle("selected-component", element.dataset.component === component);
  }
  syncDiagrams(handlebarType.value);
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
  bindMessage(handlebarHelp, kind === "drop" ? "front.dropHelp" : "front.flatHelp");
}

function syncFrontEnd(resolved, hubFit) {
  const frontEnd = documentState.front_end;
  attachFrontEnd.hidden = Boolean(frontEnd);
  frontEndDetails.hidden = !frontEnd;
  for (const [part] of frontEndGroups) $("#front-end-" + part).hidden = !frontEnd;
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
  bindMessage(forkSuspensionResult, suspension && "front.compressionResult", () => ({
    compression:decimal(suspension.compression_percent),
    length:decimal(suspension.crown_to_axle_mm),
    extended:decimal(suspension.extended_crown_to_axle_mm),
    bottomed:decimal(suspension.bottomed_crown_to_axle_mm),
  }));
  const datums = {
    fork: ["front.forkDatum", resolved?.datums.fork_crown],
    stem: ["front.stemDatum", resolved?.datums.handlebar_center],
    handlebar: [frontEnd?.handlebar_kind === "drop"
      ? "front." + (frontEnd.drop_hand_position ?? handDefaults.drop_hand_position) : "front.gripDatum",
    resolved?.datums.hand_left],
  };
  for (const output of fields.querySelectorAll("[data-front-end-datum]")) {
    const [label, point] = datums[output.dataset.frontEndDatum] ?? [];
    output.hidden = !point;
    bindMessage(output, point && "front.xyz", () => ({
      label:text(label), x:decimal(point[0]), y:decimal(point[1]), z:decimal(point[2]),
    }));
  }
  bindMessage($("#front-hub-fit"), {
    matched_old_only: "front.hubSpacing",
    matched_old_and_axle: "front.hubAndAxle",
  }[hubFit]);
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
      "post_kind", "exposed_length_mm",
      "post_setback_mm", "dropper_compression_mm", "post_diameter_mm",
    ],
    advanced: [
      "dropper_travel_mm",
      "insertion_mm", "minimum_insertion_mm",
      "free_insertion_depth_mm",
    ],
  },
  {
    component: "saddle",
    fields: ["saddle_fore_aft_mm", "saddle_tilt_deg"],
    advanced: [
      "saddle_length_mm", "saddle_width_mm",
      "saddle_thickness_mm", "rail_to_top_mm",
    ],
  },
];
const dropperFields = ["dropper_travel_mm", "dropper_compression_mm"];

function seatingInputGrid(entries) {
  const grid = document.createElement("div");
  grid.className = "input-grid";
  for (const key of entries) {
    const label = document.createElement("label");
    bindMessage(label, "seat." + key);
    let input;
    if (key === "post_kind") {
      label.className = "wide";
      input = document.createElement("select");
      input.add(localizedOption("seat.rigid", "rigid"));
      input.add(localizedOption("seat.dropper", "dropper"));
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
  "saddle_reference_offset_x_mm",
  "saddle_reference_offset_z_mm",
]));
for (const key of Object.keys(seatingReferenceDefaults)) {
  seatingInputs.get(key).setAttribute("aria-describedby", "seating-reference-help");
}

for (const {component, fields: entries, advanced: extra} of seatingGroups) {
  const section = document.createElement("div");
  section.id = "seating-" + component;
  section.dataset.seatingDetails = component;
  section.hidden = true;
  const note = document.createElement("p");
  bindMessage(note, "seat." + component + "Help");
  const advanced = document.createElement("details");
  advanced.className = "advanced-controls";
  const summary = document.createElement("summary");
  bindMessage(summary, "seat." + component + "Advanced");
  advanced.append(summary, seatingInputGrid(extra));
  if (component === "post") {
    const depthHelp = document.createElement("p");
    depthHelp.id = "seating-depth-help";
    bindMessage(depthHelp, "seat.depthHelp");
    const totalLength = document.createElement("p");
    totalLength.id = "seating-total-length";
    advanced.append(depthHelp, totalLength);
  }
  section.append(seatingInputGrid(entries), note);
  if (component === "post") {
    const kindHelp = document.createElement("p");
    kindHelp.id = "seating-kind-help";
    bindMessage(kindHelp, "seat.kindHelp");
    note.dataset.postHelp = "";
    advanced.append(note, kindHelp);
  }
  section.append(advanced);
  if (component === "post") {
    section.append($("#seating-insertion-status"));
    inspectorPanels.get("panel-seatpost").content.append(section);
  }
  else seatingDetails.prepend(section);
}

function selectSeatingComponent(component) {
  selectedSeating = component;
  for (const element of drawing.querySelectorAll("[data-seating]")) {
    element.classList.toggle("selected-seating", element.dataset.seating === component);
  }
}
for (const [part, id] of [["post", "panel-seatpost"], ["saddle", "panel-seating"]]) {
  const card = inspectorPanels.get(id).panel;
  card.addEventListener("toggle", event => {
    if (event.target === card && card.open) selectSeatingComponent(part);
  });
}

const seatingPositionErrors = new Map([
  ["Independent seat fit datum requires bounded coordinates and an upward XZ axis", "seat.independentInvalid"],
  ["Saddle position control is unavailable with an independent fit datum", "seat.independentControl"],
  ["Saddle position has no unique valid solution", "seat.noSolution"],
  ["Saddle position control does not match resolved geometry", "seat.incompatible"],
  ["Cannot edit exposed length while saddle position control is active", "seat.exposureLocked"],
  ["Cannot edit seat angle while saddle XY control is active", "seat.angleCalculated"],
]);

function seatingErrorMessage(error) {
  if (/Locked geometry fields cannot change: .*seat_angle/.test(error.message)) {
    return constraints.frame_locked ? text("seat.frameLocked")
      : text("seat.angleLocked");
  }
  if (/ground dimension (saddle|clamp)_[xz]/i.test(error.message))
    return constraints.frame_locked ? text("seat.frameLocked") : text("seat.noSolution");
  const copy = seatingPositionErrors.get(error.message);
  return copy ? text(copy) : geometryErrorMessage(error);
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

function seatingTargetReadings(control) {
  if (!control || control.mode === "height") return control;
  const prefix = control.mode === "clamp_xy" ? "clamp" : "saddle";
  const values = lastResult.ground_controls;
  return {...control, x_mm:values[prefix + "_x"], z_mm:values[prefix + "_z"]};
}

function syncSeatingPosition(seating) {
  const control = seating?.position_control;
  seatingPositionMode.value = control?.mode ?? "manual";
  $("#seating-position-target").hidden = !control;
  for (const [key, input] of Object.entries(seatingPositionTargets)) {
    const active = control && Object.hasOwn(control, key);
    input.disabled = !active;
    input.parentElement.hidden = !active;
    const value = active ? seatingTargetValue(seatingTargetReadings(control)[key]) : "";
    if (input.valueAsNumber !== value || input.validity.badInput) input.value = value;
  }
  bindMessage($("#seating-position-help"), {
    height: "seat.heightHelp",
    saddle_xy: "seat.saddleXyHelp",
    clamp_xy: "seat.clampXyHelp",
  }[control?.mode]);
  const exposure = seatingInputs.get("exposed_length_mm");
  exposure.readOnly = Boolean(control);
  const exposureCopy = control ? "seat.exposureDerived" : "seat.exposed_length_mm";
  bindAriaLabel(exposure, exposureCopy);
  bindMessage(exposure.parentElement, "diagram.label", () => ({label:text(exposureCopy).replace(/\s*\(mm\)$/, "")}));
}

seatingPositionMode.addEventListener("change", () => {
  const mode = seatingPositionMode.value;
  seatingPositionMode.value = documentState.seating.position_control?.mode ?? "manual";
  const {extended_saddle_reference, extended_clamp} = lastResult.seating_setup_datums;
  const [x, , z] = mode === "clamp_xy" ? extended_clamp : extended_saddle_reference;
  const position_control = mode === "manual" ? null
    : mode === "height" ? {mode, height_mm: Math.hypot(...extended_saddle_reference)}
    : {mode, x_mm: x, z_mm: z};
  setSeatingError();
  commitProjectEdit("project.geometry", {seating_changes: {position_control}}, {id: "seat.referenceUpdated"},
    () => seatingPositionMode.focus());
});

function syncSeating(resolved, resetInputs) {
  const seating = documentState.seating;
  attachSeating.hidden = Boolean(seating);
  seatingDetails.hidden = !seating;
  $("#seating-saddle").hidden = $("#seating-post").hidden = !seating;
  if (resetInputs || !seating) lastDropperSettings = undefined;
  if (resetInputs) {
    for (const advanced of fields.querySelectorAll("#seating-details details, #seating-post details")) advanced.open = false;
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
  const detached = Boolean(seating?.independent_fit_datum);
  bindMessage($("#seating-post [data-post-help]"), detached ? "seat.independentPostHelp" : "seat.postHelp");
  bindMessage($("#seating-post > details > summary"), detached ? "seat.independentAdvanced" : "seat.postAdvanced");
  for (const key of ["insertion_mm", "minimum_insertion_mm", "free_insertion_depth_mm"]) {
    if (detached) seatingInputs.get(key).disabled = true;
  }
  $("#seating-fit-restore").hidden = !detached;
  $("#seating-total-length").hidden = detached;
  if (resolved) {
    const metrics = resolved.metrics;
    for (const [id, key] of [["height", "saddle_height_mm"], ["vertical", "saddle_vertical_mm"], ["setback", "saddle_setback_mm"]]) {
      bindMessage($("#seating-" + id), "equipment.measurement", () => ({value:decimal(metrics[key])}));
    }
    const insertionStatus = $("#seating-insertion-status");
    insertionStatus.dataset.fit = metrics.available_insertion;
    bindMessage(insertionStatus, "seat." + metrics.available_insertion);
    if (!detached) bindMessage($("#seating-total-length"), "seat.totalLength", () => ({length:decimal(metrics.total_length_mm)}));
  }
  setSeatingError();
  selectSeatingComponent(selectedSeating);
}

const independentDetails = $("#seating-independent-details");
const independentInputs = ["x", "y", "z", "ax", "az"].map(id => $("#seating-fit-" + id));
independentInputs.forEach(input => input.addEventListener("input", () => input.setCustomValidity("")));
independentDetails.addEventListener("toggle", () => {
  independentInputs.forEach(input => { input.disabled = !independentDetails.open || !documentState?.seating; });
  syncDiagrams(handlebarType.value);
  if (!independentDetails.open || !documentState?.seating || !lastResult?.seating) return;
  const saved = documentState.seating.independent_fit_datum;
  const origin = saved?.origin_mm ?? lastResult.seating_setup_datums.seat_axis_origin;
  const axis = saved?.axis ?? lastResult.seating_setup_datums.seat_axis;
  [origin[0], origin[1], origin[2], axis[0], axis[2]].forEach((value, i) => {
    independentInputs[i].value = value;
    independentInputs[i].setCustomValidity("");
  });
});
$("#seating-fit-apply").addEventListener("click", () => {
  if (independentInputs[4].valueAsNumber === 0) independentInputs[4].setCustomValidity(text("seat.independentInvalid"));
  for (const input of independentInputs) if (!input.reportValidity()) { input.focus(); return; }
  const [x, y, z, ax, az] = independentInputs.map(input => input.valueAsNumber);
  commitProjectEdit("project.geometry", {seating_changes: {independent_fit_datum:{origin_mm:[x,y,z], axis:[ax,0,az]}, position_control:null}},
    {id:"seat.independentUpdated"}, () => $("#seating-fit-apply").focus());
});
$("#seating-fit-restore").addEventListener("click", () => {
  commitProjectEdit("project.geometry", {seating_changes:{independent_fit_datum:null}},
    {id:"seat.independentRestored"}, () => $("#seating-fit-apply").focus());
});

// Tooth counts and the active gear are edited only on the drivetrain grids; these
// rows keep the optional study dimensions of the active ring and sprocket.
const drivetrainParts = {
  chainrings: {component: "crankset", title: "drive.ring", selection: "selected_chainring", rows: []},
  cassette: {component: "cassette", title: "drive.cog", selection: "selected_cog", rows: []},
};

function drivetrainField(key, copy, input) {
  const label = document.createElement("label");
  input.id = "drivetrain-" + key;
  input.required = true;
  if (input.type === "number") input.step = "any";
  bindMessage(label, copy);
  label.append(input);
  return label;
}

for (const [container, entries] of [
  ["primary", [
    "crank_length_mm", "q_factor_mm",
    "cadence_rpm", "crank_phase_deg",
  ]],
  ["dimensions", [
    "crank_arm_width_mm", "crank_arm_thickness_mm",
    "spindle_diameter_mm", "chain_pitch_mm",
  ]],
  ["pedal-dimensions", [
    "pedal_length_mm", "pedal_width_mm",
    "pedal_thickness_mm",
  ]],
]) {
  for (const key of entries) {
    const input = document.createElement("input");
    input.type = "number";
    input.disabled = true;
    drivetrainInputs.set(key, input);
    $("#drivetrain-" + container).append(drivetrainField(key, "drive." + key, input));
  }
}

function setDrivetrainError(message = "") {
  const error = $("#drivetrain-error");
  error.textContent = message;
  error.hidden = !message;
}

function selectDrivetrain(component, reveal = false, index) {
  selectedDrivetrain = component;
  for (const button of drivetrainDetails.querySelectorAll("[data-select-drivetrain]")) {
    button.setAttribute("aria-pressed", String(button.dataset.selectDrivetrain === component));
  }
  for (const element of drawing.querySelectorAll("[data-drivetrain]")) {
    element.classList.toggle("selected-drivetrain", element.dataset.drivetrain === component);
  }
  if (!reveal) return;
  if (component === "crankset" || component === "cassette") {
    openDriveGrid(component === "crankset" ? "chainrings" : "cassette", index);
    return;
  }
  openInspector("panel-drivetrain");
  const section = $("#drivetrain-" + component);
  section.open = true;
  section.querySelector(":scope > summary").focus();
}

for (const component of ["rear-derailleur", "front-derailleur", "pedals"]) {
  $("#drivetrain-" + component).addEventListener("toggle", (event) => {
    if (event.target.open) selectDrivetrain(component);
  });
}
for (const button of drivetrainDetails.querySelectorAll("[data-select-drivetrain]")) {
  button.addEventListener("click", () => selectDrivetrain(button.dataset.selectDrivetrain, true));
}

function chainringBoltFields(index) {
  const panel = document.createElement("details");
  panel.className = "advanced-controls";
  panel.dataset.chainringBolts = index;
  const summary = document.createElement("summary");
  bindMessage(summary, "drive.boltHeads");
  const toggle = document.createElement("label");
  const enabled = document.createElement("input");
  enabled.type = "checkbox";
  const toggleCopy = document.createElement("span");
  bindMessage(toggleCopy, "drive.boltEnable");
  toggle.append(enabled, " ", toggleCopy);
  const help = document.createElement("p");
  bindMessage(help, "drive.boltHelp");
  const grid = document.createElement("div");
  grid.className = "input-grid";
  const defaults = {count: 4, bolt_circle_mm: 64, head_diameter_mm: 10, inward_projection_mm: 3, phase_offset_deg: 0};
  const inputs = Object.fromEntries([
    ["count", 2, 8],
    ["bolt_circle_mm", .1, 200],
    ["head_diameter_mm", .1, 30],
    ["inward_projection_mm", .1, 30],
    ["phase_offset_deg", -360, 360],
  ].map(([key, min, max]) => {
    const input = document.createElement("input");
    input.type = "number";
    grid.append(drivetrainField(`drivetrain-ring-${index}-bolt-${key}`, "drive." + key, input));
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
      const grid = document.createElement("div");
      grid.className = "input-grid";
      const controls = {};
      for (const field of ["chainline_mm", "thickness_mm"]) {
        const input = document.createElement("input");
        input.type = "number";
        grid.append(drivetrainField(key + "-" + index + "-" + field, "drive." + field, input));
        controls[field] = input;
      }
      const envelope = document.createElement("details");
      envelope.className = "advanced-controls";
      const summary = document.createElement("summary");
      bindMessage(summary, "drive.envelope");
      const help = document.createElement("p");
      bindMessage(help, "drive.envelopeHelp");
      const diameter = document.createElement("input");
      diameter.type = "number";
      const field = drivetrainField(key + "-" + index + "-outer_diameter_mm", "drive.outerDiameter", diameter);
      diameter.required = false;
      diameter.max = "1200";
      controls.outer_diameter_mm = diameter;
      envelope.append(summary, help, field);
      const bolts = key === "chainrings" ? chainringBoltFields(index) : null;
      group.append(legend, grid, envelope);
      if (bolts) group.append(bolts.panel);
      container.append(group);
      return {controls, bolts, group, legend};
    });
  }
  for (const [index, item] of items.entries()) {
    const {controls, bolts, group, legend} = part.rows[index];
    group.hidden = index !== documentState.drivetrain[part.selection];
    // Rebound on every sync: the tooth count can change while the row count stays the same.
    bindMessage(legend, "driveGrid.rowLegend", () => ({part:text(part.title), count:item.teeth}));
    bolts?.sync(item.bolt_heads);
    for (const [key, input] of Object.entries(controls)) {
      const value = input.value === "" ? undefined : input.valueAsNumber;
      if (value !== item[key] || input.validity.badInput) input.value = item[key] ?? "";
    }
  }
}

function showDrivetrainGears(drivetrain, metrics, ratioEvidence) {
  const head = $("#drivetrain-gears thead");
  const body = $("#drivetrain-gears tbody");
  const labels = document.createElement("tr");
  const cogLabel = document.createElement("th");
  cogLabel.scope = "col";
  bindMessage(cogLabel, "drive.cog");
  labels.append(cogLabel);
  for (const ring of drivetrain.chainrings) {
    const label = document.createElement("th");
    label.scope = "col";
    bindMessage(label, "drive.gearTeeth", {count:ring.teeth});
    labels.append(label);
  }
  head.replaceChildren(labels);
  const selectedInternalGear = metrics.selected?.internal_gear_index;
  const ratios = new Map(metrics.combinations
    .filter((gear) => gear.internal_gear_index === selectedInternalGear)
    .map((gear) => [gear.chainring_index + ":" + gear.cog_index, gear]));
  body.replaceChildren(...drivetrain.cassette.map((cog, cogIndex) => {
    const row = document.createElement("tr");
    const label = document.createElement("th");
    label.scope = "row";
    bindMessage(label, "drive.gearTeeth", {count:cog.teeth});
    row.append(label);
    for (const ringIndex of drivetrain.chainrings.keys()) {
      const gear = ratios.get(ringIndex + ":" + cogIndex);
      const cell = document.createElement("td");
      if (gear) {
        bindMessage(cell, "equipment.decimal", () => ({value:decimal(gear.ratio, 2), unit:""}));
        const rollout = document.createElement("small");
        bindMessage(rollout, "equipment.decimal", () => ({value:decimal(gear.rollout_mm / 1000, 2), unit:" m"}));
        cell.append(rollout);
        if (gear.internal_ratio_provenance === "third_party") unofficialMark(cell, ratioEvidence);
      } else {
        cell.textContent = "—";
      }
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
  drivetrainDetails.hidden = !drivetrain;
  driveWizard.sync(documentState, resetInputs, resolved);
  if (resetInputs || !drivetrain) {
    for (const details of [...drivetrainDetails.querySelectorAll("details"), $(".drive-dimensions")]) details.open = false;
  }
  for (const [key, part] of Object.entries(drivetrainParts)) {
    const items = drivetrain?.[key] ?? [];
    syncDrivetrainRows(key, items);
    const line = chainlineControls.get(key);
    line.disabled = !drivetrain;
    const value = items[drivetrain?.[part.selection]]?.chainline_mm ?? "";
    if (line.valueAsNumber !== value || line.validity.badInput) line.value = value;
  }
  for (const [key, input] of drivetrainInputs) {
    input.disabled = !drivetrain;
    const value = drivetrain?.[key] ?? "";
    if (input.value !== String(value) || input.validity.badInput) input.value = value;
  }
  if (resolved) {
    const {metrics} = resolved;
    const gear = metrics.selected;
    const ratioEvidence = resolved.catalog?.internal_drive?.unofficial_values?.["drivetrain.ratios"];
    for (const [id, value, digits, unit] of [
      ["ratio", gear?.ratio, 2, ""], ["rollout", gear && gear.rollout_mm / 1000, 2, " m"],
      ["gear-inches", gear?.gear_inches, 1, "″"], ["gain", gear?.gain_ratio, 2, ""],
      ["speed", gear?.speed_kph, 1, " km/h"],
    ]) {
      const output = $("#drivetrain-" + id);
      bindMessage(output, "equipment.decimal", () => (
        gear ? {value:decimal(value, digits), unit} : {value:"—", unit:""}
      ));
      unofficialMark(output, gear?.internal_ratio_provenance === "third_party" ? ratioEvidence : null);
    }
    bindMessage($("#drivetrain-speed-label"), "drive.speedAt", {cadence:drivetrain.cadence_rpm});
    bindMessage($("#drivetrain-chainline"), "drive.selectedChainline", () => ({
      front:decimal(metrics.front_chainline_selected_mm), rear:decimal(metrics.rear_chainline_selected_mm),
      offset:decimal(metrics.chainline_offset_mm),
    }));
    bindMessage($("#drivetrain-chainline-mean"), "drive.meanChainline", () => ({
      front:decimal(metrics.front_chainline_mean_mm), rear:decimal(metrics.rear_chainline_mean_mm),
    }));
    bindMessage($("#drivetrain-loop"), metrics.ideal_loop_length_mm === null ? "drive.loopUnavailable" : "drive.loop",
      () => ({length:decimal(metrics.ideal_loop_length_mm)}));
    showDrivetrainGears(drivetrain, metrics, ratioEvidence);
  }
  renderCatalogEvidence($("#drivetrain-catalog-evidence"), Object.values(resolved?.catalog ?? {}));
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
    const rows = part.rows.map(({controls, bolts}, index) => {
      const row = Object.fromEntries(Object.entries(controls)
        .filter(([, input]) => input.required || input.value !== "")
        .map(([name, input]) => [name, input.valueAsNumber]));
      row.teeth = current[key][index].teeth;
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

const massGroups = ["bike", "rider", "cargo", "combined"];
const massParts = new Set([
  "frame", "front_wheel", "rear_wheel", "accessory_mounts", "fender_set", "frame_pump", "rear_rack",
  "front_brake", "rear_brake", "rear_derailleur", "fork", "headset", "spacers", "stem",
  "handlebar", "seatpost", "saddle", "crankset", "cassette", "front_derailleur", "pedal_left",
  "pedal_right",
]);

function massRowLabel(row) {
  return row.type !== "load" && massParts.has(row.id) ? text("mass.part." + row.id) : row.label;
}

function massDisplayStatus(row) {
  return row.status === "current" && row.unit_mass_g === null ? "missing" : row.status;
}

function kg(grams) {
  return decimal(grams / 1000, 3) + " kg";
}

function massDefinitionList(container, rows) {
  const outputs = container.querySelectorAll("output");
  if (outputs.length) {
    rows.forEach(([, value], index) => { outputs[index].value = value; });
    return;
  }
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

const isRiderLoad = (row) => row?.type === "load" && row.category === "rider";
const massSelectable = (key) => massRows.has(key) && !isRiderLoad(massRows.get(key));

function massItemSummary(row) {
  const basis = row?.record?.basis;
  const grams = row?.unit_mass_g ?? row?.record?.mass_g;
  return [
    text("mass.state." + massDisplayStatus(row)),
    basis ? text("mass.basis." + basis) : null,
    Number.isFinite(grams) ? text("mass.perUnit", {grams:decimal(grams, 1)}) : null,
    row.quantity > 1 ? text("mass.quantitySummary", {quantity:number(row.quantity, 0)}) : null, row.variant,
    row.record?.source ? text("mass.sourceSummary", {source:row.record.source}) : null,
  ].filter(Boolean).join(" · ");
}

// The rider's mass entries are the same bill-of-materials loads; Ciclista is their only editor.
function selectRiderMass(key = riderMassItem.value) {
  const options = [...riderMassItem.options].map(({value}) => value);
  riderMassItem.value = options.includes(key) ? key : options[0] ?? "";
  const row = massRows.get(riderMassItem.value);
  const selected = $("#rider-mass-item-status");
  selected.dataset.status = row ? massDisplayStatus(row) : "";
  selected.textContent = row ? massItemSummary(row) : text("rider.mass.empty");
}

function selectMassItem(key = massItem.value) {
  massItem.value = massSelectable(key) ? key : [...massItem.options][0]?.value ?? "";
  const row = massRows.get(massItem.value);
  const selected = $("#mass-item-status");
  selected.dataset.status = row ? massDisplayStatus(row) : "";
  selected.textContent = row ? massItemSummary(row) : text("mass.empty");
  $("#reconfirm-mass").hidden = row?.status !== "stale" || row.type !== "inventory";
  $("#remove-mass-item").hidden = row?.type !== "load";
}

function syncMassReport(report, resetInputs) {
  massReport = report;
  attachMass.hidden = Boolean(report);
  $("#mass-details").hidden = !report;
  $("#rider-mass-setup").hidden = Boolean(report);
  $("#rider-mass-body").hidden = !report;
  setMassError();
  if (resetInputs || !report) {
    massRows = new Map();
    massItem.replaceChildren();
    riderMassItem.replaceChildren();
    for (const details of massPanel.querySelectorAll("details")) details.open = false;
  }
  if (report) renderMassReport(report);
}

function renderMassReport(report) {
  const previous = massItem.value;
  const previousRider = riderMassItem.value;
  massRows = new Map();
  massItem.replaceChildren();
  riderMassItem.replaceChildren();
  for (const [type, title, rows] of [
    ["inventory", "mass.inventory", report.inventory],
    ["orphan", "mass.orphans", report.orphan_components],
    ["load", "mass.loads", report.loads],
  ]) {
    if (!rows.length) continue;
    const group = document.createElement("optgroup");
    group.label = text(title);
    for (const row of rows) {
      const key = type + ":" + row.id;
      const item = {...row, type};
      massRows.set(key, item);
      const option = new Option(massRowLabel(item) + " · " + text("mass.state." + massDisplayStatus(row)), key);
      if (isRiderLoad(item)) riderMassItem.append(option);
      else group.append(option);
    }
    if (group.children.length) massItem.append(group);
  }
  selectMassItem(previous);
  selectRiderMass(previousRider);
  const hasEntries = (key) => key === "bike" || key === "combined" || report.loads.some((row) => row.category === key);
  const groupSummary = key => {
    const label = text("mass.group." + key);
    if (!hasEntries(key)) return [label, text("mass.noEntries")];
    const group = report.groups[key];
    if (group.mass_g !== null) return [label, kg(group.mass_g)];
    const missingCount = group.missing_count - group.stale_count;
    const missing = missingCount ? text("mass.missingCount", {count:number(missingCount, 0)}) : "";
    const stale = group.stale_count ? text("mass.staleCount", {count:number(group.stale_count, 0)}) : "";
    return [label, [text("mass.known", {mass:kg(group.known_mass_g)}), text("mass.unknownTotal"), missing, stale]
      .filter(Boolean).join(" · ")];
  };
  massDefinitionList($("#mass-summary"), massGroups.map(groupSummary));
  massDefinitionList($("#rider-mass-summary"), [groupSummary("rider")]);
  const center = (group) => group.center_of_mass_mm
    ? group.center_of_mass_mm.map((value, index) => ["X", "Y", "Z"][index] + " " + decimal(value, 1)).join(" · ") + " mm"
    : text("mass.insufficient");
  const loads = report.ground_loads;
  massSupport.sync(report.ground_support);
  const reaction = (side) => {
    if (!loads) return text("mass.insufficient");
    const nominal = decimal(loads[side + "_load_N"], 1) + " N";
    const interval = loads[side + "_load_interval_N"];
    return interval ? text("mass.interval", {nominal, min:decimal(interval[0], 1), max:decimal(interval[1], 1)})
      : text("mass.noInterval", {nominal});
  };
  massDefinitionList($("#mass-load-results"), [
    ...massGroups.map(key => [text("mass.group." + key), hasEntries(key) ? center(report.groups[key]) : text("mass.noEntries")]),
    [text("mass.frontReaction"), reaction("front")],
    [text("mass.rearReaction"), reaction("rear")],
  ]);
  const warning = $("#mass-load-warning");
  warning.hidden = !loads?.outside_support;
  warning.textContent = loads?.outside_support ? text("mass.outside") : "";
}

function syncMassControls(ready) {
  const item = massRows.get(massItem.value);
  attachMass.disabled = !ready;
  massSupport.setReady(ready && Boolean(massReport));
  massItem.disabled = !massReport;
  $("#edit-mass").disabled = !ready || !item || item.type === "orphan";
  const riderItem = massRows.get(riderMassItem.value);
  $("#rider-mass-enable").disabled = !ready;
  riderMassItem.disabled = !massReport || !riderMassItem.options.length;
  $("#rider-mass-add").disabled = !ready || !massReport;
  $("#rider-mass-edit").disabled = !ready || !riderItem;
  $("#rider-mass-remove").disabled = !ready || !riderItem;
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

function openMassEditor(row = null, rider = false) {
  massEdit = {key: rider ? riderMassItem.value : massItem.value, row, rider};
  const record = row?.record;
  const load = !row || row.type === "load";
  bindMessage($("#mass-editor-title"), row ? "mass.editTitle" : rider ? "rider.mass.add" : "mass.add", () => ({
    item:row ? massRowLabel(row) : "",
  }));
  $("#mass-extra-fields").hidden = !load;
  // A rider entry keeps its category; the picker is only for the other loads.
  $("#mass-category-field").hidden = rider;
  $("#mass-quantity-field").hidden = !load;
  for (const [id, value] of Object.entries({
    label: load ? row?.label : null, category: load ? (rider ? "extra_component" : row?.category ?? "extra_component") : null,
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
    throw new Error(text("mass.invalid"));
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
      throw new Error(text("mass.volumeRequired"));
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

function massCatalogEvidence() {
  const catalog = lastResult?.drivetrain?.catalog ?? {};
  return Object.values(catalog).flatMap(row => Object.entries(row.unofficial_values ?? {}).map(([field, evidence]) => ({
    component_id: row.id, component_name: row.name, field,
    provenance: "third_party", label: text("catalogEvidence.unofficial"), ...evidence,
  })));
}

function massCsv(report, evidence) {
  const columns = [
    "row_type", "id", "label", "category", "variant", "quantity", "status", "unit_mass_g", "known_mass_g",
    "mass_min_g", "mass_max_g", "center_x_mm", "center_y_mm", "center_z_mm", "record_json",
  ];
  // Cable fittings and lines add the same columns as the Self-hosted BOM.csv.
  const cableColumns = report.inventory.some(row => "preset_id" in row)
    ? ["preset_id", "preset_revision", "nominal_length_mm", "route_status", "routing"] : [];
  const catalogColumns = evidence.length
    ? ["catalog_field", "catalog_value", "catalog_notice", "catalog_citations_json"] : [];
  columns.push(...cableColumns, ...catalogColumns);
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
        ...cableColumns.map(key => row[key]),
        ...catalogColumns.map(() => undefined),
      ].map(quote).join(","));
    }
  }
  for (const entry of evidence) {
    const row = {
      row_type: "catalog", id: entry.component_id, label: entry.component_name,
      status: entry.note_only ? "reference_only" : "active", catalog_field: entry.field,
      catalog_value: entry.citations[0].printed, catalog_notice: entry.label,
      catalog_citations_json: JSON.stringify(entry.citations),
    };
    lines.push(columns.map(column => quote(row[column])).join(","));
  }
  return lines.join("\r\n") + "\r\n";
}

for (const position of ["front", "rear"]) {
  const select = document.createElement("button");
  select.type = "button";
  select.dataset.selectWheel = position;
  bindMessage(select, "wheel." + position);
  select.addEventListener("click", () => {
    selectedWheel = position;
    applyWheelView();
    const first = documentState?.wheels ? wheelInputs[position].rim_bsd_mm : inputs.get(position + "_bsd");
    first.focus();
  });
  wheelPanel.append(select);
}
for (const position of ["front", "rear"]) {
  const details = document.createElement("div");
  details.dataset.wheelDetails = position;
  const grid = document.createElement("div");
  grid.className = "input-grid";
  wheelInputs[position] = {};
  for (const key of [
    "tire_bsd_mm", "rim_bsd_mm",
    "tire_height_mm", "tire_width_mm",
    "rim_internal_width_mm", "rim_width_mm",
    "rim_depth_mm", "hub_old_mm",
    "hub_diameter_mm", "axle_diameter_mm",
  ]) {
    const label = document.createElement("label");
    bindMessage(label, "wheel." + key);
    const control = document.createElement("input");
    control.type = "number";
    control.step = "any";
    control.required = true;
    control.id = `wheel-${position}-${key}`;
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
  const visibilityCopy = document.createElement("span");
  bindMessage(visibilityCopy, "wheel.visibility");
  visibility.append(checkbox, " ", visibilityCopy);
  details.append(visibility, grid);
  wheelPanel.append(details);
}
const groundInfo = document.createElement("p");

wheelsPanel.append(wheelPanel);
function syncMountedWheelTitles(wheels) {
  for (const button of wheelPanel.querySelectorAll("[data-select-wheel]")) {
    const wheel = wheels?.[button.dataset.selectWheel];
    const key = wheel?.tire_basis === "measured" ? "wheel.measuredTitle" : "wheel.studyTitle";
    button.title = wheel ? text(key, {label:wheel.tire_label}) : "";
  }
}

function applyWheelView() {
  for (const button of wheelPanel.querySelectorAll("[data-select-wheel]")) {
    button.setAttribute("aria-pressed", String(button.dataset.selectWheel === selectedWheel));
  }
  for (const details of wheelPanel.querySelectorAll("[data-wheel-details]")) {
    details.hidden = !documentState?.wheels || details.dataset.wheelDetails !== selectedWheel;
    if (!details.hidden) details.querySelector("details").append(groundInfo);
  }
  for (const group of frameWheels.children) group.hidden = group.dataset.frameWheel !== selectedWheel;
  syncDiagrams(handlebarType.value);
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
  bindMessage($("#plan-chainline-front-label"), mean ? "planChainline.meanFront" : "planChainline.activeFront");
  bindMessage($("#plan-chainline-rear-label"), mean ? "planChainline.meanRear" : "planChainline.activeRear");
  bindMessage($("#plan-chainline-front"), "planChainline.dimension", () => ({value:decimal(front)}));
  bindMessage($("#plan-chainline-rear"), "planChainline.dimension", () => ({value:decimal(rear)}));
  const offset = Math.abs(front - rear) < 0.05 ? 0 : front - rear;
  bindMessage($("#plan-chainline-offset"), "planChainline.dimension", () => ({
    value:(offset > 0 ? "+" : "") + decimal(offset),
  }));
  bindMessage($("#plan-chainline-help"), mean ? "planChainline.meanHelp" : "planChainline.activeHelp");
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

function addModeSelector(section, key, id, labelId, choices, helpText) {
  const container = document.createElement("div");
  container.className = "control-mode";
  const label = document.createElement("label");
  label.className = "editor-label";
  label.htmlFor = id;
  bindMessage(label, labelId);
  const select = document.createElement("select");
  select.id = id;
  const help = document.createElement("p");
  help.id = id + "-help";
  select.setAttribute("aria-describedby", help.id);
  for (const [value, copy] of choices) {
    const option = new Option(text(copy), value);
    bindMessage(option, copy);
    select.add(option);
  }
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
const rearGapBodies = new Map([
  ["seat_tube", "geometry.clearance.seatTube"], ["bb_shell", "geometry.clearance.bbShell"],
]);
const rearGapReasons = new Map([
  ["Seat tube outline exceeds the rear gap resolution limit", "geometry.clearance.resolution"],
  ["Seat tube bend radius must exceed its radius", "geometry.clearance.bendRadius"],
  ["Rear axle must remain behind the complete seat tube and BB", "geometry.clearance.axleBehind"],
  ["Rear axle is inside modeled seat tube or BB", "geometry.clearance.axleInside"],
  ["Rear wheel gap and ground height have no unique valid solution", "geometry.clearance.noUniqueGap"],
  ["Chainstay and BB drop are derived from rear gap and ground height", "geometry.clearance.coupledGap"],
  ["Axle-to-seat control requires an available reference on a standard seat tube", "geometry.clearance.standardReference"],
  ["Axle-to-seat control requires the standard seat tube", "geometry.clearance.standardTube"],
  ["Axle-to-seat control conflicts with top tube angle when the seat joint is inset", "geometry.clearance.topAngleConflict"],
  ["Combined axle-to-seat and saddle XY require an independent front control", "geometry.clearance.frontControl"],
  ["Axle-to-seat and saddle XY have no unique valid solution", "geometry.clearance.noUniqueBend"],
  ["Changing the seat bend conflicts with saddle-to-handlebar distance control", "geometry.clearance.barControl"],
  ["Axle-to-seat distance has no unique offset in the supported range", "geometry.clearance.noUniqueOffset"],
  ["Seat bend offset is derived when axle-to-seat distance drives the geometry", "geometry.clearance.derivedOffset"],
  ["Chainstay is derived when rear wheel gap drives the geometry", "geometry.clearance.derivedChainstay"],
  ["Pedal axle height requires a mounted drivetrain", "geometry.clearance.pedalDrivetrain"],
  ["Rear wheel gap must be finite", "geometry.clearance.finiteGap"],
  ["Rear wheel gap is outside the supported branch", "geometry.clearance.gapBranch"],
  ["Rear wheel gap has no solution on the supported branch", "geometry.clearance.noGapSolution"],
]);

// Locks are named only when some are engaged.
function groundLimitMessage() {
  const locked = [...(constraints.frame_locked ? [text("geometry.lockedFrame")] : []),
    ...(constraints.locked_fields ?? []).map(key => fieldLabel(key) || key)];
  return locked.length ? text("geometry.groundLocked", {locked:locked.join(", ")}) : text("geometry.groundUnreachable");
}

function geometryErrorMessage(error) {
  const message = error.message;
  if (message === "Tube stock is too short for this cut") return text("tube.stockError");
  const groundFailure = /^(?:Cannot satisfy ground dimension|Ground dimension) (\w+)/.exec(message);
  const coupledFailure = /^Cannot satisfy ground dimensions with the active driving mode or locks: (.+)$/.exec(message);
  const fields = coupledFailure?.[1].split(", ") ?? (groundFailure ? [groundFailure[1]] : []);
  if (fields.length) {
    if (constraints.rear_mode === rearGapKey && fields.some(key => ["bb_height", "pedal_axle_height"].includes(key)))
      return text("geometry.clearance.noUniqueGap");
    return groundLimitMessage() + " · " + fields.map(key => fieldLabel(key) || key).join(", ");
  }
  if (message === "Ground dimensions conflict with the active driving mode or locks") return groundLimitMessage();
  if (message === "Longtail deck does not provide the requested rear tyre clearance") return text("longtail.edit.clearance");
  if (message === "A deck ahead of the bottom bracket is a long-john layout; use project.bakfiets") return text("longtail.edit.position");
  if (message === "The deck underside must stay above the frame origin") return text("longtail.edit.position");
  if (message.includes("Step-through joints must lie") || message.startsWith("Cannot satisfy the top tube angle with these step-through joints")) return text("stepThrough.invalid");
  if (message === "Extra tube attachments contain a cycle") return text("topology.cycle");
  if (/^rear_(chain|seat)_(drive|left) requires a declared stay$/.test(message)) return text("topology.rearStayRequired");
  if (message === "An open frame requires a custom frame bag outline.") return text("topology.customBagRequired");
  if (message === "Adjacent chainring bolt heads overlap or touch") {
    return text("geometry.error.boltHeads");
  }
  if (message === "Sprocket outer diameter must cover its pitch circle") {
    return text("geometry.error.sprocketDiameter");
  }
  if (message.includes("Bridge axle distance is unreachable on these stays")) {
    return constraints.frame_locked
      ? text("geometry.error.lockedBridge")
      : text("geometry.error.bridgeDistance");
  }
  if (message.startsWith("Fork travel must be positive")) {
    return text("geometry.error.forkCompression");
  }
  if (message.startsWith("Fork travel exceeds")) {
    return text("geometry.error.forkTravel");
  }
  if (message === "The top tube joint cannot move below the seat stay joint") return text("geometry.seatStayOrder");
  if (message === "Seat stay drop cannot be negative") return text("geometry.seatStayOrder");
  if (message.startsWith("Seat stay drop must keep") || message.includes("Seat stay drop leaves")
      || message === "Seat stay attachment enters the seat tube clamp allowance") return text("geometry.seatStayLimit");
  if (message.startsWith("Seat joint inset must keep")) {
    return text("geometry.error.seatInset");
  }
  if (axleSeatModes.has(constraints.rear_mode) && seatingControlsSeatAngle() && /Locked geometry fields cannot change: .*seat_angle/.test(message)) {
    return text("geometry.error.lockedSeatAngle");
  }
  if (axleSeatModes.has(constraints.rear_mode) && /Locked geometry fields cannot change: .*seat_bend_offset/.test(message)) {
    return text("geometry.error.lockedBendOffset");
  }
  if (constraints.rear_mode === rearGapKey && /Locked geometry fields cannot change: .*bb_drop/.test(message)) {
    return text("geometry.error.lockedDrop");
  }
  if (constraints.rear_mode === rearGapKey && /Locked geometry fields cannot change: .*chainstay/.test(message)) {
    return text("geometry.error.lockedChainstay");
  }
  if (message === "Handlebar distances have no stable solution on the current side of the saddle line") {
    return text("geometry.error.barDistances");
  }
  if (/^Hand distance must be positive|^Hand position must be away/.test(message)) {
    return text("geometry.error.handDistance");
  }
  if ([handlebarMode, barDistancesMode, handMode].includes(constraints.mode) && /Locked geometry fields cannot change: .*(reach|stack)/.test(message)) {
    return text("geometry.error.lockedBar");
  }
  const copy = rearGapReasons.get(message) ?? seatingPositionErrors.get(message);
  return copy ? text(copy) : message;
}
const handContactLink = document.createElement("button");
handContactLink.type = "button";
handContactLink.className = "hand-contact-link";
bindMessage(handContactLink, "geometry.review.handContact");
handContactLink.hidden = true;
handContactLink.addEventListener("click", () => {
  const control = documentState.front_end.handlebar_kind === "drop"
    ? dropHandPosition : frontEndInputs.get("hand_offset_x_mm");
  revealControl(control, true);
});
const geometrySections = new Map();
let lastDerivedDeltas = new Map();
const legacyTubeSections = [];
for (const [group, entries] of groups) {
  const section = document.createElement("section");
  section.className = "group";
  const heading = document.createElement("h3");
  bindMessage(heading, "geometry.group." + group);
  section.append(heading);
  if (group === "seat" || group === "tubes") legacyTubeSections.push(section);
  if (group === "position") {
    addModeSelector(section, "mode", "control-mode", "geometry.frontMode",
      Object.keys(modeOptions).map(key => [key, "geometry.mode." + key]),
      (value) => [
        text("geometry.modeHelp." + value),
        !documentState?.front_end ? text("geometry.needsCockpit") : null,
        value !== handMode && !documentState?.seating ? text("geometry.needsSaddle") : null,
      ].filter(Boolean).join(" "));
  }
  if (group === "rear") {
    addModeSelector(section, "rear_mode", "rear-mode", "geometry.rearMode",
      [["chainstay", "metrics.chainstay"], ["rear_horizontal", "metrics.rearHorizontal"], [rearGapKey, "geometry.field.rear_wheel_gap"],
        ["rear_axle_seat_direct", "geometry.axleSeatDirect"], ["rear_axle_seat_horizontal", "geometry.axleSeatHorizontal"]],
      (value) => axleSeatModes.has(value)
        ? text("geometry.axleSeatHelp")
        : value === rearGapKey
        ? text("geometry.rearGapHelp")
        : text("geometry.rearModeHelp")
          + (documentState && !Number.isFinite(geometryControls[axleSeatKey]) ? " " + text("geometry.needsSeatReference") : ""));
    modeSelectors.get("rear_mode").select.setAttribute("aria-describedby", "rear-mode-help " + rearGapHint.id);
    addModeSelector(section, "bb_mode", "bb-mode", "geometry.bbMode",
      [["bb_drop", "geometry.field.bb_drop"], ["bb_height", "geometry.groundHeight"], [pedalHeightKey, "geometry.pedalLowest"]],
      (value) => {
        if (value === pedalHeightKey) return text("geometry.pedalHeightHelp");
        return text("geometry.bbModeHelp") + (documentState?.drivetrain ? "" : " " + text("geometry.needsDrivetrain"));
      });
  }
  const advanced = document.createElement("details");
  advanced.className = "advanced-controls";
  const advancedSummary = document.createElement("summary");
  bindMessage(advancedSummary, "diagram.advanced");
  advanced.append(advancedSummary);
  for (const mode of [...section.querySelectorAll(".control-mode")]) advanced.append(mode);
  const derivedGrid = document.createElement("div");
  derivedGrid.className = "input-grid";
  advanced.append(derivedGrid);
  const grid = document.createElement("div");
  grid.className = "input-grid";
  if (["position", "rear"].includes(group)) {
    const deltas = document.createElement("ul");
    deltas.className = "geometry-deltas";
    deltas.hidden = true;
    deltas.setAttribute("data-l10n-aria-label", "geometry.changes");
    deltas.setAttribute("aria-label", text("geometry.changes"));
    advanced.append(deltas);
    advanced.id = "dimensions-" + group + "-advanced";
    geometrySections.set(group, {grid, derivedGrid, deltas, advanced, entries});
  }
  for (const key of entries) {
    const field = document.createElement("div");
    field.className = "geometry-field";
    const label = document.createElement("label");
    label.id = "label-" + key;
    label.htmlFor = "field-" + key;
    bindMessage(label, "geometry.field." + key);
    let control;
    if (tubeFields.has(key)) {
      field.classList.add("wide");
      control = document.createElement("select");
    } else if (key === "chainstay_layout") {
      field.classList.add("wide");
      control = document.createElement("select");
      for (const [value, id] of [["tubular", "geometry.tubular"], ["legacy_yoke", "geometry.yoke"]]) {
        const option = new Option(text(id), value);
        bindMessage(option, id);
        control.add(option);
      }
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
      button.setAttribute("aria-label", text("geometry.lock", {field: fieldLabel(key)}));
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
    if (tubeFields.has(key)) {
      tubePickers.set(key, bindTubeCatalogPicker(field, label, control));
    }
    if (key === "head_upper_od") {
      field.classList.add("wide");
      const help = document.createElement("small");
      help.id = "head-taper-help";
      bindMessage(help, "geometry.review.headTaperHelp");
      field.append(help);
      control.setAttribute("aria-describedby", help.id);
    }
    if (key === "seat_stay_drop") control.min = "0";
    if (key === "seat_joint_inset") {
      field.classList.add("wide");
      control.min = "0";
      const help = document.createElement("small");
      help.id = "seat-joint-inset-help";
      bindMessage(help, "geometry.review.seatInsetHelp");
      field.append(help);
      control.setAttribute("aria-describedby", help.id);
    }
    if (key === rearGapKey) {
      field.classList.add("wide");
      control.setAttribute("aria-describedby", rearGapHint.id);
      advanced.append(rearGapHint);
    }
    grid.append(field);
  }
  section.append(grid);
  if (group === "head") {
    const taper = document.createElement("details");
    taper.className = "advanced-controls";
    const summary = document.createElement("summary");
    bindMessage(summary, "geometry.review.headTaper");
    taper.append(summary, inputs.get("head_upper_od").closest(".geometry-field"));
    section.append(taper);
  }
  if (group === "position") section.append(handContactLink);
  if (geometrySections.has(group)) {
    geometryPanel.append(section);
  } else if (group === "wheels") {
    section.id = "fork-dimensions";
    bindMessage(heading, "geometry.group.fork");
    inspectorPanels.get("panel-fork").content.prepend(section);
  } else tubesPanel.append(section);
}
for (const [group, {advanced}] of geometrySections) {
  const context = document.createElement("span");
  context.className = "disclosure-context";
  bindMessage(context, "geometry.group." + group);
  advanced.querySelector("summary").append(context);
  geometryPanel.append(advanced);
}
// Construction and wheel dimensions have one canonical home in the inspector.
const construction = document.createElement("section");
construction.className = "group";
construction.innerHTML = '<h3></h3><div class="input-grid"></div>';
bindMessage(construction.firstChild, "geometry.review.bbShell");
for (const key of ["bb_width", "bb_bore", "bb_od"]) {
  construction.lastChild.append(inputs.get(key).closest(".geometry-field"));
}
const stayJointFields = document.createElement("div");
stayJointFields.className = "input-grid";
stayJointFields.append(inputs.get("seat_stay_drop").closest(".geometry-field"));
inspectorPanels.get("panel-seat-stays").content.prepend(stayJointFields);
$("#rear-stock-controls").prepend(inputs.get("rear_old").closest(".geometry-field"));
$("#rear-stock-controls").append(inputs.get("chainstay_layout").closest(".geometry-field"));
tubesPanel.append(construction);
const frameWheels = document.createElement("div");
frameWheels.className = "frame-wheels";
for (const side of ["front", "rear"]) {
  const group = document.createElement("div");
  group.id = "frame-wheel-" + side;
  group.dataset.frameWheel = side;
  const grid = document.createElement("div");
  grid.className = "input-grid";
  for (const key of wheelDriven) {
    if (key.startsWith(side + "_")) grid.append(inputs.get(key).closest(".geometry-field"));
  }
  group.append(grid);
  frameWheels.append(group);
}
wheelPanel.querySelector("[data-wheel-details]").before(frameWheels);
const chainlineControls = new Map();
for (const key of Object.keys(drivetrainParts)) {
  const control = document.createElement("input");
  control.type = "number";
  control.step = "any";
  control.required = true;
  chainlineControls.set(key, control);
  $("#mounted-chainlines").append(drivetrainField("line-" + key, "mounted." + key, control));
  $("#drivetrain-" + key).addEventListener("input", event => {
    const part = drivetrainParts[key];
    const active = part.rows[documentState.drivetrain[part.selection]];
    if (event.target === active.controls.chainline_mm) control.value = event.target.value;
  });
  control.addEventListener("input", () => {
    const part = drivetrainParts[key];
    const row = part.rows[documentState.drivetrain[part.selection]];
    row.controls.chainline_mm.value = control.value;
  });
}
const lowerStack = inputs.get("lower_headset_stack").closest(".geometry-field");
const headsetRows = document.createElement("div");
headsetRows.className = "input-grid";
headsetRows.append(lowerStack);
inspectorPanels.get("panel-headset").content.append(headsetRows);

const attachLinks = [];
for (const [ids, canonical] of [[["panel-fork", "panel-stem", "panel-headset"], attachFrontEnd],
                                [["panel-seatpost"], attachSeating]]) {
  for (const id of ids) {
    const link = document.createElement("button");
    link.type = "button";
    bindMessage(link, canonical.dataset.l10n);
    link.addEventListener("click", () => mountParts(canonical, inspectorPanels.get(id)));
    inspectorPanels.get(id).content.append(link);
    attachLinks.push({link, canonical});
  }
}
$("#drivetrain-advanced").append($("#drivetrain-details > p[data-l10n='drive.intro']"));
// Pre-bent catalogue stays and source titles reach the stay cards from the
// bootstrap of either edition.
let bentStayCatalog = [], catalogSourceMap = new Map();
const panelControllers = new Map();
for (const panel of panels) {
  const controller = panel.prepare?.({
    content: inspectorPanels.get(panel.id).content, rearTriangle,
    refreshDiagrams: () => syncDiagrams(handlebarType.value),
    mountDraftDiagram: (id, spec) => mountDiagrams([{id, diagrams:[spec]}], revealControl, drawing),
    applyBends: editTubeBends,
    bentStays: () => bentStayCatalog,
    catalogSources: () => catalogSourceMap,
  });
  if (controller) panelControllers.set(panel.id, controller);
}
function selectRearPart(role) {
  const id = role.startsWith("seat_") ? "panel-seat-stays" : "panel-chain-stays";
  openInspector(id);
  rearTriangle.select(role);
  panelControllers.get(id)?.select(role);
}
for (const id of ["panel-tubes", "panel-brakes", "panel-drivetrain"]) {
  const link = document.createElement("button");
  link.type = "button";
  bindMessage(link, "cables.routing.title");
  link.addEventListener("click", () => revealControl($("#cable-routing-heading"), true));
  (id === "panel-drivetrain" ? $("#drivetrain-advanced") : inspectorPanels.get(id).content).append(link);
}
const syncDiagrams = mountDiagrams(panels, revealControl, drawing);
geometryPanel.prepend(geometryReferenceEntry);
geometryPanel.append(geometryReferenceReview);
// Independent studies retain their own documents. Bind their primary dimensions
// to the same keyboard-accessible letters used in component cards.
const studyDiagrams = [
  {id:"tandem-primary", description:"special.launch.tandem",
    parts:["M70 90L60 45L64 44L75 86L192 86L180 38L184 37L198 92Z","M62 47L180 40L181 44L64 52Z"],
    fields:[["#tandem-layout label:nth-child(1) input","M73 97V112H194V97",132,112],["#tandem-layout label:nth-child(2) input","M195 89H218V78L232 65",233,65]]},
  {id:"bakfiets-primary",description:"cargo.linkage",
    parts:["M60 62L66 60L85 106L80 108Z","M210 87L216 85L230 118L224 120Z","M78 107L81 102L216 85L218 89Z"],
    fields:[["#bakfiets-angle","M59 58L46 48M59 58L68 44M49 50Q58 42 66 47",47,34],["#bakfiets-geometry label:nth-child(1) input","M83 113V129H214V96",148,129],["#bakfiets-geometry label:nth-child(2) input","M216 88H252V106H224",252,98]]},
  {id:"power-unit-primary",description:"power.plot",
    parts:["M99 85Q89 66 102 52L141 42Q154 40 166 49L190 76Q198 92 178 98L129 99Q110 98 99 85Z","M118 78a7 7 0 1 0 14 0a7 7 0 1 0 -14 0Z"],
    fields:[['[data-power-field="rotation_deg"]',"M125 78H206M125 78L199 49M185 78Q185 65 181 56",199,61]]},
  {id:"longtail-primary",description:"special.launch.longtail",
    parts:["M50 58H190V64H50Z","M95 107L128 62L134 62L101 111Z","M205 45H264V59H205Z"],
    fields:[["#longtail-field-deck_front_from_axle_mm","M99 108V123H188V69",146,123],["#longtail-field-deck_length_mm","M50 54V36H190V54",120,36],["#longtail-field-deck_width_mm","M265 45H278V59H265",279,52],["#longtail-field-deck_top_from_axle_mm","M92 108H75V58",75,81]]}
];
mountEditorDiagrams(studyDiagrams.map(({id,...diagram})=>({id,diagrams:[diagram]})),control=>control.focus(),drawing);
mountEditorDiagrams(panels.flatMap(panel => panel.editorDiagrams ?? []), revealControl, drawing);
for (const side of ["front", "rear"]) {
  const hint = document.createElement("p");
  bindMessage(hint, "geometry.review.mountedWheelHint");
  wheelPanel.querySelector(`[data-wheel-details="${side}"] details`).append(hint);
}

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
  return number(value) + " mm";
}

function formatTubeWallMinimum(value) {
  return value < 0.001 ? "< " + number(0.001, 3) + " mm" : "≈ " + number(value, 3) + " mm";
}

function formatTubeLateralWallBound(value) {
  const thousandths = Math.floor(value * 1000);
  // Multiplication can round up to an integer at the display threshold.
  const roundedDown = thousandths / 1000 > value ? thousandths - 1 : thousandths;
  return number(roundedDown / 1000, 3) + " mm";
}

function drawTubeSection() {
  const tube = selectedTube();
  const sample = tube?.stations?.[tubeSectionStation.value];
  if (!sample) return;
  const section = sample.section;
  drawCrossSection($("#tube-section-diagram"), section);
  const blend = section.kind === "blend";
  const centreline = sample.node !== undefined;
  // At a station of a shape change the authored preset and sizes read better than the blend (#181).
  const declared = overrideStations(tubeOverride(tubeMember.value));
  const authored = centreline && declared.length === tube.stations.length ? declared[Number(tubeSectionStation.value)] : null;
  const shown = authored ?? section;
  bindMessage($("#tube-section-size"), centreline ? "tube.authored.sectionReport" : "tube.sectionReport", () => ({
    dimensions: blend && !authored ? text("tube.authored.blendDims", {
      from:text("tube.kind." + section.from_kind), to:text("tube.kind." + section.to_kind),
      share:number(section.blend * 100, 0), width:formatTubeLength(section.width_mm), height:formatTubeLength(section.height_mm),
    }) : (authored ? text("tube.kind." + presetOf(authored)) + " · " : "") +
      text(shown.kind === "aero" ? "tube.aeroDims" : "tube.sectionDims", {
        width:formatTubeLength(shown.width_mm), height:formatTubeLength(shown.height_mm),
      }),
    wall:formatTubeLength(shown.wall_mm), station:formatTubeLength(sample.stock_s_mm),
    name:stationName(sample, Number(tubeSectionStation.value)),
  }));
  const wall = $("#tube-section-wall");
  const minimum = blend ? section.minimum_wall_sampled_mm : section.minimum_wall_exact_mm;
  wall.hidden = !Number.isFinite(minimum) || (!blend && Number.isFinite(tube.minimum_section_wall_exact_mm));
  bindMessage(wall, wall.hidden ? null : blend ? "tube.authored.wallSampled" : "tube.wallStation", () => ({wall:formatTubeWallMinimum(minimum)}));
  const stock = $("#tube-section-stock");
  stock.hidden = centreline;
  bindMessage(stock, centreline ? null : "tube.stockReport", () => ({
    start:formatTubeLength(tube.trim_start_mm), end:formatTubeLength(Math.max(0, tube.trim_end_mm)),
  }));
}

function drawTubeProfile(resolved) {
  drawLongitudinal($("#tube-long-section"), resolved, $("#tube-long-caption"));
  describeJoin($("#tube-join-report"), null, resolved);
  const material = $("#tube-material-report");
  material.hidden = !resolved.material;
  bindMessage(material, material.hidden ? null : "tube.authored.materialReport", () => ({
    material:text("tube.authored.material." + resolved.material),
    density:number(resolved.assumed_density_g_cm3, 2), mass:number(resolved.estimated_mass_g, 0) + " g",
  }));
}

function syncTubeInspector(reset = false) {
  if (reset) {
    tubeMember.value = "top_tube";
    tubeSection.open = false;
    tubeSectionPositions.clear();
  }
  const top = tubeMember.querySelector('option[value="top_tube"]');
  top.disabled = Boolean(lastResult?.effective_geometry.topology?.omit_top_tube);
  const down = tubeMember.querySelector('option[value="down_tube"]');
  down.disabled = Boolean(lastResult?.effective_geometry.topology?.omit_down_tube);
  if (tubeMember.selectedOptions[0]?.disabled) tubeMember.value = !down.disabled ? "down_tube" : "seat_tube";
  const role = tubeMember.value;
  seatSleeve.sync(role === "seat_tube", lastResult, reset);
  experimentalSleeve?.notify();
  const override = tubeOverride(role);
  const resolved = selectedTube();
  const samples = resolved?.stations ?? [];
  const profile = $("#tube-profile-state");
  if (override) {
    bindMessage(profile, resolved ? "tube.profileResolved" : "tube.profileCustom", () => ({
      kind:shapesLabel(override),
      length:resolved ? formatTubeLength(resolved.path.length_mm) : "",
    }));
  } else {
    const code = lastResult?.effective_geometry[role]?.code;
    bindMessage(profile, role === "seat_tube" ? "tube.profileSeat" : code ? "tube.profileWithCode" : "tube.profileCatalogue",
      () => ({code: tubePickers.get(role)?.profileLabel(code) ?? code}));
  }
  const envelope = $("#tube-envelope-status");
  envelope.hidden = !resolved?.continuous_envelope;
  bindMessage(envelope, resolved?.continuous_envelope?.status === "separated"
    ? "tube.envelopeSeparated" : "tube.envelopeUncertain");
  const wall = $("#tube-wall-bound");
  const lateralWall = resolved?.minimum_lateral_wall_mm;
  const minimum = resolved?.minimum_section_wall_exact_mm;
  const bound = resolved?.minimum_section_wall_bound_mm;
  const sampled = resolved?.minimum_section_wall_sampled_mm;
  if (Number.isFinite(lateralWall)) {
    wall.hidden = false;
    bindMessage(wall, "tube.wallLateral", () => ({wall:formatTubeWallMinimum(lateralWall)}));
  } else if (Number.isFinite(minimum)) {
    wall.hidden = false;
    bindMessage(wall, "tube.wallConstant", () => ({wall:formatTubeWallMinimum(minimum)}));
  } else if (Number.isFinite(sampled)) {
    wall.hidden = false;
    bindMessage(wall, "tube.authored.wallSampledTube", () => ({wall:formatTubeWallMinimum(sampled)}));
  } else {
    wall.hidden = !Number.isFinite(bound);
    bindMessage(wall, wall.hidden ? null : "tube.wallBound", () => ({
      bound:bound < 0.001 ? "< " + number(0.001, 3) + " mm" : number(Math.floor(bound * 1000) / 1000, 3) + " mm",
    }));
  }
  const lateralWallBound = $("#tube-lateral-wall-bound");
  const lateralBound = resolved?.minimum_lateral_wall_bound_mm;
  lateralWallBound.hidden = !Number.isFinite(lateralBound);
  bindMessage(lateralWallBound, lateralWallBound.hidden ? null : "tube.wallLateralBound", () => ({
    bound:formatTubeLateralWallBound(lateralBound),
  }));
  tubeSection.hidden = !samples.length;
  tubeSectionStation.replaceChildren(...samples.map((sample, index) => {
    if (sample.node !== undefined) {
      return localizedOption("tube.authored.stationOption", index, () => ({
        name:stationName(sample, index), length:formatTubeLength(sample.s_mm),
      }));
    }
    const id = index === 0 ? "tube.stationStart" : index === samples.length - 1 ? "tube.stationEnd" : "tube.stationOption";
    return localizedOption(id, index, () => ({index:index + 1, length:formatTubeLength(sample.s_mm)}));
  }));
  if (samples.length) {
    tubeSectionStation.value = Math.min(tubeSectionPositions.get(role) ?? 0, samples.length - 1);
    drawTubeSection();
    drawTubeProfile(resolved);
  }
  const isSelected = !rearContext && inspectorPanels.get("panel-tubes").panel.open;
  for (const member of drawing.querySelectorAll("[data-tube]")) {
    member.classList.toggle("selected-tube", isSelected && member.dataset.tube === role);
  }
}

function tubeNumber(key, label, value, minimum, maximum) {
  const field = document.createElement("label");
  bindMessage(field, label);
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
    tubeNumber("width_mm", "tube.width", station.width_mm, 0, 200),
    tubeNumber("height_mm", "tube.height", station.height_mm, 0, 200),
    tubeNumber("wall_mm", "tube.wall", station.wall_mm, 0, 100),
    tubeNumber("corner_radius_mm", "tube.cornerRadius", station.corner_radius_mm ?? 0, 0, 100),
  ];
}

// Each station row chooses its own shape preset (#181).
function shapeField(preset) {
  const field = document.createElement("label");
  field.className = "tube-row-shape";
  bindMessage(field, "tube.authored.rowShape");
  const control = document.createElement("select");
  control.dataset.tubeKind = "";
  for (const kind of tubeKinds) control.add(localizedOption("tube.kind." + kind, kind));
  control.value = preset;
  field.append(control);
  return field;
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
    bindMessage(button, "tube.remove");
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

function referenceMode() {
  return tubeReference.value;
}

// node: "station" (removable, with its position), or the fixed "middle" and "end" nodes.
function tubeStationRow(station, node = "station") {
  const fields = sectionFields(station);
  if (node === "station") fields.unshift(referenceMode() === "nodes"
    ? tubeNumber("at_pct", "tube.authored.position", Number((station.at * 100).toFixed(3)), 0, 100)
    : tubeNumber("s_mm", "tube.stockPosition", station.s_mm, 0, 5000));
  const row = tubeDraftRow([shapeField(presetOf(station)), ...fields], node === "station" ? "#add-tube-station" : null);
  row.dataset.node = node;
  return row;
}

function tubeBendRow(bend) {
  return tubeDraftRow([
    tubeNumber("fraction", "tube.chordPosition", bend.fraction * 100, 0, 100),
    tubeNumber("offset_mm", "tube.offset", bend.offset_mm, -200, 200),
    tubeNumber("radius_mm", "tube.radius", bend.radius_mm, 0, 2000),
  ], "#add-tube-bend");
}

function tubeValue(scope, key) {
  return scope.querySelector('[data-tube-value="' + key + '"]').valueAsNumber;
}

// Bend rows share the row layout but carry no section, so they follow the first section.
function rowPreset(row) {
  return $("#tube-uniform").checked || !row.classList.contains("tube-row")
    ? tubeKind.value : row.querySelector("[data-tube-kind]")?.value ?? tubeKind.value;
}

// Position of a station row: % along the tube from the start node, or mm on the stock.
function rowPosition(row) {
  if (row.dataset.node === "middle") return 50;
  if (row.dataset.node === "end") return referenceMode() === "nodes" ? 100 : stockLength.valueAsNumber;
  return tubeValue(row, referenceMode() === "nodes" ? "at_pct" : "s_mm");
}

// Rows follow their positions, so the order read is the order along the tube.
function sortStationRows() {
  const rows = [...stationRows.children];
  const positions = new Map(rows.map((row) => [row, rowPosition(row)]));
  if ([...positions.values()].some((value) => !Number.isFinite(value))) return;
  const sorted = [...rows].sort((a, b) => positions.get(a) - positions.get(b));
  if (sorted.every((row, index) => row === rows[index])) return;
  const focused = document.activeElement;
  stationRows.append(...sorted);
  if (focused && stationRows.contains(focused)) focused.focus();
}

function syncTubeDraft() {
  const uniform = $("#tube-uniform").checked;
  const nodes = referenceMode() === "nodes";
  $("#tube-variable-stations").hidden = uniform;
  const firstNote = $("#tube-first-section-note");
  firstNote.hidden = uniform;
  bindMessage(firstNote, nodes ? "tube.authored.firstNode" : "tube.firstNote");
  bindMessage($("#tube-reference-help"), nodes ? "tube.authored.referenceHelpNodes" : "tube.authored.referenceHelpStock");
  for (const label of tubeEditor.querySelectorAll("[data-stock-only]")) {
    label.hidden = nodes;
    for (const input of label.querySelectorAll("input")) input.disabled = nodes;
  }
  const presets = new Set([tubeKind.value]);
  for (const input of tubeEditor.querySelectorAll("[data-tube-value]")) {
    const key = input.dataset.tubeValue;
    const row = input.closest(".tube-row") ?? input.closest(".input-grid");
    const preset = rowPreset(row);
    if (!uniform && stationRows.contains(input)) presets.add(preset);
    const hidden = (key === "height_mm" && (preset === "round" || preset === "square")) ||
      (key === "corner_radius_mm" && preset !== "rectangular" && preset !== "square");
    if (key === "width_mm") bindMessage(input.parentElement, {
      round:"tube.diameter", aero:"tube.rearDiameter", square:"tube.authored.side",
    }[preset] ?? "tube.width");
    if (key === "height_mm") bindMessage(input.parentElement, preset === "aero" ? "tube.chord" : "tube.height");
    input.parentElement.hidden = hidden;
    input.disabled = hidden || (uniform && stationRows.contains(input));
  }
  for (const select of stationRows.querySelectorAll("[data-tube-kind]")) select.disabled = uniform;
  $("#tube-aero-note").hidden = !presets.has("aero");
  if (tubeKind.value === "aero") tubeKind.setAttribute("aria-describedby", "tube-aero-note");
  else tubeKind.removeAttribute("aria-describedby");
  for (const grid of tubeEditor.querySelectorAll(".input-grid:has([data-tube-value=width_mm])")) {
    panelControllers.get("panel-tubes")?.syncProfile(grid, rowPreset(grid.closest(".tube-row") ?? grid));
  }
  [...stationRows.children].forEach((row, index) => {
    const node = row.dataset.node;
    const id = nodes
      ? {middle:"tube.authored.middleNode", end:"tube.authored.endNode"}[node] ?? "tube.authored.station"
      : node === "end" ? "tube.finalStation" : "tube.station";
    const position = rowPosition(row);
    const values = {index:index + 2, position:Number.isFinite(position) ? number(position, 1) : "–"};
    bindMessage(row.querySelector("legend"), id, values);
    const button = row.querySelector(":scope > button");
    if (button) bindAriaLabel(button, "tube.removeRow", () => ({label:text(id, values).toLowerCase()}));
  });
  [...bendRows.children].forEach((row, index) => {
    const values = {index:index + 1};
    bindMessage(row.querySelector("legend"), "tube.bend", values);
    const button = row.querySelector(":scope > button");
    if (button) bindAriaLabel(button, "tube.removeRow", () => ({label:text("tube.bend", values).toLowerCase()}));
  });
  $("#add-tube-station").disabled = stationRows.children.length >= 15;
  $("#add-tube-bend").disabled = bendRows.children.length >= 3;
  scheduleTubePreview();
}

function tubeSectionValues(row, position) {
  return {...position, ...storedSection(rowPreset(row), tubeValue(row, "width_mm"), tubeValue(row, "height_mm"),
    tubeValue(row, "wall_mm"), tubeValue(row, "corner_radius_mm"))};
}

function defaultTubeDraft(role) {
  const spec = lastResult.effective_geometry;
  const catalogTube = coreResources.tubes.find(({code}) => code === spec[role]?.code);
  const diameter = role === "seat_tube" ? spec.seat_od : catalogTube?.od ?? 35;
  const wall = role === "seat_tube" ? spec.seat_wall : catalogTube?.thickness?.[1] ?? 0.8;
  const section = {kind: "round", width_mm: diameter, height_mm: diameter, wall_mm: wall, corner_radius_mm: 0};
  // A new profile is authored at the tube's own nodes (#181); the stock reference stays one choice away.
  return {
    roll_deg: 0, source: "Quote iniziali di studio", bends: [],
    centreline_stations: [0, 0.5, 1].map((at) => ({...section, at})),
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
  const stations = overrideStations(draft);
  const nodes = Boolean(draft.centreline_stations?.length);
  tubeReference.value = nodes ? "nodes" : "stock";
  const first = stations[0];
  tubeKind.value = presetOf(first);
  bindMessage($("#tube-editor-title"), "tube.profileTitle", () => ({role:text("tube.role." + tubeEditRole)}));
  $("#tube-first-section").replaceChildren(...sectionFields(first));
  stockLength.value = draft.stock_length_mm ?? 1000;
  $("#tube-trim-start").value = draft.trim_start_mm ?? 0;
  $("#tube-roll").value = draft.roll_deg;
  $("#tube-reverse").checked = Boolean(draft.reverse);
  $("#tube-source").value = draft.source;
  tubeMaterial.value = draft.material ?? "";
  const keys = ["kind", "width_mm", "height_mm", "wall_mm", "corner_radius_mm"];
  $("#tube-uniform").checked = stations.length === (nodes ? 3 : 2) &&
    stations.slice(1).every((station) => keys.every((key) => (first[key] ?? 0) === (station[key] ?? 0)));
  stationRows.replaceChildren(...stations.slice(1).map((station, index) => tubeStationRow(station,
    index === stations.length - 2 ? "end" : nodes && station.at === 0.5 ? "middle" : "station")));
  bendRows.replaceChildren(...draft.bends.map(tubeBendRow));
  bindMessage($("#tube-bend-reference"), "tube.bendReference", () => ({
    endpoints:text("tube.endpoints." + tubeEditRole),
  }));
  for (const details of tubeEditor.querySelectorAll("details")) details.open = false;
  const reset = $("#reset-tube-profile");
  reset.hidden = !existing;
  bindMessage(reset, tubeEditRole === "seat_tube" ? "tube.resetStandard" : "tube.resetCatalogue");
  setTubeEditorError();
  clearTubePreview();
  tubeEditor.showModal();
  syncTubeDraft();
  tubeKind.focus();
}

function tubeDraft() {
  const uniform = $("#tube-uniform").checked;
  const rows = [...stationRows.children];
  const common = {
    roll_deg: $("#tube-roll").valueAsNumber, source: $("#tube-source").value.trim(),
    bends: [...bendRows.children].map((row) => ({
      fraction: tubeValue(row, "fraction") / 100, offset_mm: tubeValue(row, "offset_mm"), radius_mm: tubeValue(row, "radius_mm"),
    })),
    ...(tubeMaterial.value ? {material: tubeMaterial.value} : {}),
  };
  if (referenceMode() === "nodes") {
    const first = tubeSectionValues($("#tube-first-section"), {at: 0});
    const at = (row) => row.dataset.node === "middle" ? 0.5 : row.dataset.node === "end" ? 1 : tubeValue(row, "at_pct") / 100;
    return {...common, centreline_stations: [first, ...(uniform ? [{...first, at: 0.5}, {...first, at: 1}]
      : rows.map((row) => tubeSectionValues(row, {at: at(row)})))]};
  }
  const stock_length_mm = stockLength.valueAsNumber;
  const first = tubeSectionValues($("#tube-first-section"), {s_mm: 0});
  return {
    stock_length_mm, trim_start_mm: $("#tube-trim-start").valueAsNumber, reverse: $("#tube-reverse").checked, ...common,
    stations: [first, ...(uniform ? [{...first, s_mm: stock_length_mm}]
      : rows.map((row) => tubeSectionValues(row, {s_mm: row.dataset.node === "end" ? stock_length_mm : tubeValue(row, "s_mm")})))],
  };
}

function tubeErrorText(error) {
  const translation = {
    "Tube stock is too short for the curved cut": "tube.stockError",
    "Bend radius is too small for section envelope": "tube.bendError",
  }[error.message];
  return sectionErrorMessage(error.message) ?? (translation ? text(translation) : geometryErrorMessage(error));
}

// Live preview of the join (#181): the core resolves the draft without committing it.
let tubePreviewTimer, tubePreviewSerial = 0;
function clearTubePreview() {
  clearTimeout(tubePreviewTimer);
  ++tubePreviewSerial;
  $("#tube-join-summary").textContent = "";
  $("#tube-join-transitions").replaceChildren();
  $("#tube-preview-long").setAttribute("hidden", "");
  $("#tube-preview-long-caption").hidden = true;
  $("#tube-preview-error").hidden = true;
}

function scheduleTubePreview() {
  clearTimeout(tubePreviewTimer);
  if (tubeEditor.open) tubePreviewTimer = setTimeout(runTubePreview, 300);
}

async function runTubePreview() {
  const serial = ++tubePreviewSerial;
  const summary = $("#tube-join-summary");
  const failure = $("#tube-preview-error");
  if (replacing || coreState !== "ready") return;
  const invalid = [...tubeEditorForm.elements].find((input) => input.willValidate && !input.validity.valid);
  if (invalid || !$("#tube-source").value.trim()) {
    clearTubePreview();
    bindMessage(summary, "tube.authored.previewIncomplete");
    return;
  }
  bindMessage(summary, "tube.authored.previewPending");
  const overrides = {...lastResult.effective_geometry.tube_overrides, [tubeEditRole]: tubeDraft()};
  try {
    const preview = await core.request(++revision, {operation: "project.geometry",
      payload: {document: documentState, changes: {tube_overrides: overrides}}, view: "side"});
    if (serial !== tubePreviewSerial || !tubeEditor.open) return;
    const tube = preview.tubing?.[tubeEditRole];
    failure.hidden = true;
    if (!tube) return;
    describeJoin(summary, $("#tube-join-transitions"), tube);
    drawLongitudinal($("#tube-preview-long"), tube, $("#tube-preview-long-caption"));
  } catch (error) {
    if (serial !== tubePreviewSerial || !tubeEditor.open) return;
    const message = tubeErrorText(error);
    clearTubePreview();
    bindMessage(summary, "tube.authored.previewRefused");
    failure.hidden = false;
    failure.textContent = message;
  }
}

function applyTubeDraft(draft) {
  clearTimeout(tubePreviewTimer);
  ++tubePreviewSerial;
  const overrides = {...lastResult.effective_geometry.tube_overrides};
  if (draft) overrides[tubeEditRole] = draft;
  else delete overrides[tubeEditRole];
  setTubeEditorError();
  const message = {id:draft ? "tube.updated"
    : tubeEditRole === "seat_tube" ? "tube.standardRestored" : "tube.catalogueRestored"};
  return commitProjectEdit("project.geometry", {changes: {tube_overrides: overrides}}, message, () => {
      tubeEditor.close();
      tubeEditButton.focus();
    }, (error) => {
      if (!tubeEditor.open) tubeEditor.showModal();
      const stations = overrideStations(draft);
      const aeroStation = stations.findIndex(({kind, width_mm, height_mm}) =>
        kind === "aero" && height_mm <= width_mm + 0.1);
      if (aeroStation !== -1) {
        const row = aeroStation === 0 || $("#tube-uniform").checked ? $("#tube-first-section") : stationRows.children[aeroStation - 1];
        setTubeEditorError(text("tube.aeroError"));
        revealControl(row.querySelector("[data-tube-value='height_mm']"), true);
        return;
      }
      const details = /bend|fillet|self-intersect/i.test(error.message)
        ? $("#tube-bend-details") : $("#tube-stock-details");
      details.open = true;
      setTubeEditorError(tubeErrorText(error));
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
stationRows.addEventListener("change", (event) => {
  if (event.target.matches?.('[data-tube-value="at_pct"], [data-tube-value="s_mm"]')) sortStationRows();
  syncTubeDraft();
});
// A refused apply describes the draft it saw; the live preview reports the edited one.
tubeEditorForm.addEventListener("input", () => { setTubeEditorError(); scheduleTubePreview(); });
tubeEditorForm.addEventListener("change", (event) => { if (!stationRows.contains(event.target)) scheduleTubePreview(); });
// Switching the reference keeps the start and end sections and the middle node's shape.
tubeReference.addEventListener("change", () => {
  const nodes = referenceMode() === "nodes";
  const end = [...stationRows.children].find((row) => row.dataset.node === "end");
  const first = tubeSectionValues($("#tube-first-section"), {});
  const last = end ? tubeSectionValues(end, {}) : first;
  const replacement = [];
  if (nodes) {
    const middle = {...first, at: 0.5};
    if (last.kind === first.kind) {
      for (const key of ["width_mm", "height_mm", "wall_mm", "corner_radius_mm"]) middle[key] = (first[key] + last[key]) / 2;
    }
    replacement.push(tubeStationRow(middle, "middle"));
  }
  replacement.push(tubeStationRow({...last, at: 1, s_mm: stockLength.valueAsNumber}, "end"));
  stationRows.replaceChildren(...replacement);
  syncTubeDraft();
});
$("#add-tube-station").addEventListener("click", () => {
  const nodes = referenceMode() === "nodes";
  const rows = [...stationRows.children];
  const positions = [0, ...rows.map(rowPosition)];
  const interval = widestTubeInterval(positions);
  if (!interval.width) return;
  const all = [$("#tube-first-section"), ...rows];
  const left = tubeSectionValues(all[interval.index], {});
  const right = tubeSectionValues(all[interval.index + 1], {});
  const midpoint = {...left, ...(nodes ? {at: interval.middle / 100} : {s_mm: interval.middle})};
  if (left.kind === right.kind) {
    for (const key of ["width_mm", "height_mm", "wall_mm", "corner_radius_mm"]) midpoint[key] = (left[key] + right[key]) / 2;
  }
  const row = tubeStationRow(midpoint);
  stationRows.insertBefore(row, rows[interval.index]);
  syncTubeDraft();
  row.querySelector('[data-tube-value="s_mm"], [data-tube-value="at_pct"]').focus();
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
  clearTubePreview();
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

let lastStatus;
function status(message, error = false) {
  lastStatus = message;
  const node = $("#status");
  if (typeof message === "string") {
    node.removeAttribute("data-l10n");
    node.textContent = message;
  } else {
    bindMessage(node, message.id, message.values);
  }
  node.scrollTop = 0;
  node.classList.toggle("error", error);
}

function frameFieldLocked(key) {
  const topology = lastResult?.effective_geometry.topology;
  return (key === "top_joint_inset" && Boolean(topology?.step_through)) ||
    (Boolean(documentState?.special_frame) && key !== "seat_joint_inset") ||
    (constraints.frame_locked && !frameLockExceptions.has(key));
}

function syncControls() {
  const locked = replacing || coreState !== "ready" || !documentState;
  const ready = !locked && !drag && previewState === "ready";
  const canReplace = !locked && !drag && previewState !== "pending";
  fields.disabled = driveDimensions.disabled = locked || Boolean(drag);
  retryCore.hidden = !retryCoreAction;
  retryCore.disabled = coreState === "loading";
  const appliedSpecial=Boolean(documentState?.special_frame);
  $("#applied-special-help").hidden=!appliedSpecial;
  specialFrames.setReady(ready);
  attachFrontEnd.disabled = !ready || appliedSpecial;
  attachSeating.disabled = !ready || appliedSpecial;
  $("#seating-fit-apply").disabled = !ready || !documentState.seating;
  $("#seating-fit-restore").disabled = !ready || !documentState.seating;
  seatingPositionMode.disabled = !ready || !documentState.seating || Boolean(documentState.seating.independent_fit_datum);
  for (const {link, canonical} of attachLinks) {
    link.hidden = canonical.hidden;
    link.disabled = canonical.disabled;
  }
  $("#drive-attach-reason").hidden = !appliedSpecial;
  if (appliedSpecial) attachDrivetrain.setAttribute("aria-describedby", "drive-attach-reason");
  else attachDrivetrain.removeAttribute("aria-describedby");
  driveGrid.setReady(ready && !appliedSpecial);
  driveWizard.setReady(ready && !appliedSpecial);
  driveLab.setReady(ready);
  brakes.setReady(ready && !appliedSpecial);
  accessories.setReady(ready && !appliedSpecial);
  bossAccess.setReady(ready && !appliedSpecial);
  fenders.setReady(ready && !appliedSpecial);
  pump.setReady(ready && !appliedSpecial);
  rack.setReady(ready && !appliedSpecial);
  cables.setReady(ready && !appliedSpecial);
  cableSteering.setReady(ready && !appliedSpecial);
  cargo.setReady(ready && !appliedSpecial);
  steering.setReady(ready && !appliedSpecial);
  forkTravel.setReady(ready && !appliedSpecial);
  bakfietsEntry.hidden = Boolean((documentState?.frame??documentState)?.geometry?.front_cargo);
  $("#topology-study-longjohn").parentElement.hidden=bakfietsEntry.hidden;
  bakfiets.setReady(ready && (!appliedSpecial || documentState.special_frame.family === "long_john"));
  tandem.setReady(ready && (!appliedSpecial || documentState.special_frame.family === "tandem"));
  longtail.setReady(ready && !appliedSpecial);
  syncTopologyStudies();
  beamStudy.setReady(ready && !appliedSpecial);
  powerUnit.setReady(ready && !appliedSpecial);
  workshop.setReady(ready && !appliedSpecial);
  miterCnc.setReady(ready && !appliedSpecial);
  drawingAnnotations.setReady(ready && !appliedSpecial && renderedView === "side");
  drawingComparison.setReady(ready && !appliedSpecial && renderedView === "side");
  drawingSheet.setReady(ready && !appliedSpecial);
  drawingExport.setReady(ready);
  drawingView.setReady(ready);
  drawingParts.setReady(ready && !appliedSpecial);
  lean.setReady(ready && !appliedSpecial);
  uci.setReady(ready && !appliedSpecial);
  fit.setReady(ready && !appliedSpecial);
  rider.setReady(ready && !appliedSpecial);
  riderProfile.setReady(ready && !appliedSpecial);
  componentLibrary.setReady(ready && !appliedSpecial);
  componentCatalog.sync(ready && !appliedSpecial);
  rearTriangle.setReady(ready && !appliedSpecial);
  for (const controller of panelControllers.values()) controller.setReady?.(ready && !appliedSpecial);
  frameAppearance.setReady(ready && !appliedSpecial);
  frameEvidence.setReady(ready);
  projectTemplates.setReady(ready && !appliedSpecial);
  projectArchive.setReady(ready);
  $("#open-encrypted-share").disabled = !ready;
  frameTopology.setReady(ready && !frameFieldLocked("topology"));
  topologyPresetUI.setReady(ready);
  stepThroughUI.sync(documentState, ready && !constraints.frame_locked);
  frameConnectivity.setReady(ready && !appliedSpecial);
  seatSleeve.setReady(key => ready && !frameFieldLocked(key));
  experimentalSleeve?.notify();
  tubeEditButton.disabled = !ready || frameFieldLocked("tube_overrides") || constraints.locked_fields.includes("tube_overrides");
  $("#tube-edit-controls").disabled = replacing || coreState !== "ready";
  syncMassControls(ready && !appliedSpecial);
  undoEdit.disabled = !ready || undoHistory.length === 0;
  redoEdit.disabled = !ready || redoHistory.length === 0;
  for (const {select} of modeSelectors.values()) select.disabled = !ready || appliedSpecial;
  geometryReference.disabled = !ready || appliedSpecial;
  for (const button of geometryReviewLinks) button.disabled = !ready || appliedSpecial;
  handContactLink.disabled = !ready;
  const frameLock = $("#lock-frame");
  frameLock.disabled = !ready || appliedSpecial;
  frameLock.setAttribute("aria-pressed", String(constraints.frame_locked));
  const lockMessage = constraints.frame_locked ? "inspector.unlock" : "inspector.lock";
  frameLock.title = text(lockMessage);
  bindMessage($("#frame-lock-label"), lockMessage);
  for (const [key, button] of lockButtons) {
    const pressed = constraints.locked_fields.includes(key);
    button.disabled = !ready || frameFieldLocked(key) || customizedTubeRole(key);
    button.setAttribute("aria-pressed", String(pressed));
    button.title = text(pressed ? "geometry.unlock" : "geometry.lock", {field: fieldLabel(key)});
    button.setAttribute("aria-label", text("geometry.lock", {field: fieldLabel(key)}));
  }
  const invalid = previewState === "invalid";
  $("#geometry-recovery").hidden = !invalid;
  $("#focus-invalid-geometry").hidden = !invalidGeometryControl;
  $("#focus-invalid-geometry").disabled = locked;
  $("#restore-geometry").hidden = !invalid;
  openStudioTasks.disabled = locked || Boolean(drag);
  for (const button of taskButtons) {
    const needsValidPreview = ["steering", "export", "fabrication"].includes(button.dataset.studioTask);
    button.disabled = needsValidPreview ? !ready : locked || Boolean(drag);
  }
  $("#restore-geometry").disabled = locked;
  $("#new").disabled = !canReplace;
  $("#open-bike-wizard").disabled = !canReplace;
  useVariant.setReady(ready);
  $("#open").disabled = !canReplace;
  $("#open-csv").disabled = !canReplace;
  $("#open-bikegeocalc").disabled = !canReplace;
  $("#save").disabled = !ready;
  drawingTubes.sync();
  syncBuild(ready);
  for (const id of ["build-fcstd", "build-step"]) $("#" + id).disabled = !ready || freecadBusy || appliedSpecial || Boolean((documentState?.frame??documentState)?.geometry?.front_cargo);
  const outputFormat = freecadFormat;
  const file = freecadResults.get(outputFormat);
  // Keep the warning with its download even while another export is pending.
  const omitted = file?.result.omitted ?? [];
  const notice = $("#freecad-omitted");
  notice.hidden = !omitted.length;
  bindMessage(notice, omitted.length ? "cad.omitted" : "", () => ({
    sections:omitted.map(id => text(id.startsWith("seat_sleeve") ? "library.field." + id : "cad." + id)).join(", "),
  }));
  showFreecadDownload($("#freecad-download"), file?.result, outputFormat);
  bindMessage($("#freecad-status"), (documentState?.frame??documentState)?.geometry?.front_cargo ? "cargo.cad" : freecadBusy ? exportStatus(outputFormat, "pending")
    : !file ? "" : exportStatus(outputFormat, file.key === documentKey ? "ready" : "stale"),
    file ? exportStatusValues(outputFormat, file.result) : undefined);
  miterEntry.disabled = !ready || appliedSpecial || (Boolean(lastResult?.effective_geometry.topology?.omit_top_tube) &&
    Boolean(lastResult?.effective_geometry.topology?.omit_down_tube) && !lastResult?.rear_triangle && !lastResult?.effective_geometry.topology?.extra_tubes?.some(t=>t.material));
  for (const tab of document.querySelectorAll("[data-view]")) {
    tab.disabled = locked || Boolean(drag) || ((tab.dataset.view === "cockpit" && !documentState?.front_end) || (appliedSpecial && tab.dataset.view !== "side"));
    tab.setAttribute("aria-pressed", String(tab.dataset.view === renderedView));
  }
  const handles = [...drawing.querySelectorAll("[data-drag]")];
  for (const handle of handles) {
    const blocked = ["top", "seat_plan"].includes(renderedView) && /^bend:(seat|chain)stay_/.test(handle.dataset.drag) &&
      constraints.locked_fields.includes("rear_triangle");
    handle.setAttribute("aria-disabled", String(!ready || constraints.frame_locked || blocked));
  }
  const sideCaption = !constraints.frame_locked && handles.length
    ? "drawing.sideDrag"
    : "drawing.sideLocked";
  const topCaption = !lastResult?.rear_triangle ? "drawing.topDefault"
    : drawing.dataset.rearClearPlan === "true"
      ? "drawing.topClear"
      : "drawing.topReferences";
  syncRecovery();
  const caption = {
    pending: "drawing.pending",
    invalid: "drawing.invalid",
  }[previewState] ?? {
    side: sideCaption,
    top: topCaption,
    seat_plan: "common.seatPlan",
    cockpit: "drawing.cockpitCaption",
  }[renderedView];
  syncDiagrams(handlebarType.value);
  bindMessage($("#caption"), coreState === "ready" ? caption : lastResult ? "drawing.lastValid" : "drawing.waiting");
  if (caption === "drawing.sideDrag" && coreState === "ready") {
    bindMessage($("#caption"));
    $("#caption").textContent = directText("help");
  }
}

const lazyFailureCodes = new Set(["module_unavailable", "engine_unavailable"]);
const lazyRoutes = /^\/api\/(import-(csv|bcad)|(tandem|bakfiets|power-unit|beam)-document)$/;

async function api(path, payload) {
  const options = {headers: {}};
  if (token) options.headers["X-BikeCraft-Token"] = token;
  if (accountName) options.headers["X-BikeCraft-Account"] = accountName;
  if (payload !== undefined) {
    options.method = "POST";
    if (multiUser) options.headers["X-BikeCraft-Intent"] = "studio";
    options.headers["Content-Type"] = "application/json";
    options.body = JSON.stringify(payload);
  }
  if (path.startsWith("/api/archive/") || path.startsWith("/api/shared-archive/")
      || path.startsWith("/api/public-archive/")
      || path.startsWith("/api/drivetrain-lab/")
      || ["/api/tandem-document", "/api/bakfiets-document", "/api/power-unit-document", "/api/beam-document", "/api/project-wizard"].includes(path)) options.signal = AbortSignal.timeout(25_000);
  // FreeCAD STEP can spend 300 seconds in each of two verification workers.
  else if (path === "/api/freecad-build") options.signal = AbortSignal.timeout(615_000);
  else if (path === "/api/beam-build" || path === "/api/step-build") options.signal = AbortSignal.timeout(315_000);
  else if (payload === undefined || path.startsWith("/api/build/")) options.signal = AbortSignal.timeout(15_000);
  const response = await fetch(path, options);
  const result = await response.json();
  if (!response.ok) {
    // A lazily loaded module or engine of the host failed (#142): explain it
    // in Studio's words and offer to keep the design across a reload.
    const lazy = lazyFailureCodes.has(result.code);
    if (lazy && !lazyFailure) {
      lazyFailure = true;
      syncControls();
    }
    const copy = lazy ? {id:"lazy.unavailable"} : serverErrorCopy(result.code);
    const accountError = workspaceModule?.errorKey(result.code);
    const error = new Error(accountError ? workspace.local(accountError)
      : copy ? text(copy.id, copy.values?.()) : result.error || "La richiesta non è riuscita.");
    if (multiUser && response.status === 401) {
      // Keep the open design visible for a JSON download if there are edits.
      // The account header prevents these edits from reaching another user's session.
      $("#studio-account")?.focus();
    }
    error.status = response.status;
    error.code = result.code;
    error.reason = result.reason;
    error.path = result.errors?.[0]?.path;
    error.copy = copy;
    throw error;
  }
  // The imports and studies load the same lazy host code: one success clears the warning.
  if (lazyFailure && lazyRoutes.test(path)) {
    lazyFailure = false;
    syncControls();
  }
  return result;
}

function coreFailed(error, resume) {
  const dialog = [newDialog, csvDialog, bikeGeoDialog, tubeEditor, massEditor, massSupport.dialog, buildOptions, buildDialog, componentLibrary.dialog, rearTriangle.dialog, frameAppearance.dialog, projectTemplates.dialog, projectArchive.dialog, uci.dialog, miterCnc.dialog, fit.dialog]
    .find((candidate) => candidate.open);
  if (dialog) dialog.close();
  if (!resume) {
    const previousStatus = lastStatus ?? $("#status").textContent;
    const wasError = $("#status").classList.contains("error");
    resume = () => {
      status(previousStatus, wasError);
      if (dialog) dialog.showModal();
    };
  }
  retryCoreAction = resume;
  coreState = "unavailable";
  if (drag) drawingHandles.cancel();
  const messageId = error.messageId;
  status({id: "core.recovery", values: () => ({reason: messageId ? text(messageId) : error.message})}, true);
  syncControls();
  if (dialog) retryCore.focus();
}

function activeControls() {
  const rear = axleSeatModes.get(constraints.rear_mode);
  return new Set([...modeOptions[constraints.mode], ...(rear ? [rear, axleSeatKey] : [constraints.rear_mode]), constraints.bb_mode]);
}

function geometryBasis(key, result = lastResult) {
  if (Number.isFinite(result.ground_controls?.[key])) {
    return referenceFields.has(key) && geometryReference.value === "frame" ? "frame" : "ground";
  }
  return scheduleFields.has(key) ? "part" : undefined;
}

function geometryReading(result, key, basis) {
  const nominalForkLength = key === "fork_length" && result.document.front_end?.suspension
    ? result.document.frame.geometry.fork_length : undefined;
  return (basis === "ground" ? result.ground_controls?.[key] : undefined)
    ?? result.controls[key] ?? nominalForkLength ?? geometryFieldValue(result.effective_geometry, key);
}

const geometryPrecision = key => angleFields.has(key) ? 2 : 1;
const geometryUnit = key => angleFields.has(key) ? "°" : " mm";

function geometryMeasurement(key, value) {
  return Number.isFinite(value) ? number(value, geometryPrecision(key)) + geometryUnit(key) : "—";
}

function syncGeometryReference(result) {
  geometryReferenceEntry.hidden = geometryReferenceReview.hidden = Boolean(result.reference_frame_controls);
  $("#standard-geometry-reference").hidden = Boolean(result.reference_frame_controls);
  const spec = result.effective_geometry;
  const sag = result.front_end?.suspension?.compression_mm;
  bindMessage($("#geometry-reference-model"), "geometry.modeHelp", () => ({help:[
    text("geometry.reference.model", {front:number(spec.front_tire_height, 1), rear:number(spec.rear_tire_height, 1)}),
    Number.isFinite(sag) && text("geometry.reference.sag", {value:number(sag, 1)}),
    result.document.front_end?.fork_axle_diameter_mm == null && text("geometry.reference.axleUnset"),
  ].filter(Boolean).join(" ")}));
  const rows = [...referenceFields].map(key => {
    const row = document.createElement("tr");
    const heading = document.createElement("th");
    heading.scope = "row";
    bindMessage(heading, "geometry.field." + key);
    row.append(heading);
    for (const basis of ["frame", "ground"]) {
      const cell = document.createElement("td");
      cell.dataset.reference = basis;
      bindMessage(cell, "geometry.modeHelp", () => ({help:geometryMeasurement(key, geometryReading(result, key, basis))}));
      row.append(cell);
    }
    row.dataset.geometryComparison = key;
    return row;
  });
  geometryReferenceReview.querySelector("tbody").replaceChildren(...rows);
  syncGeometryTargets(result);
}

function syncGeometryTargets(result) {
  const list = $("#geometry-target-deltas");
  const rows = result.reference_frame_controls ? [] : [...geometryTargets].flatMap(([id, {key, basis, target}]) => {
    const actual = geometryReading(result, key, basis);
    const delta = actual - target;
    if (!Number.isFinite(actual) || Math.abs(delta) < .5 * 10 ** -geometryPrecision(key)) return [];
    const row = document.createElement("li");
    row.dataset.geometryTarget = id;
    const reading = document.createElement("span");
    reading.id = "geometry-target-readout-" + basis + "-" + key;
    bindMessage(reading, "geometry.reference.delta", () => ({
      field:fieldLabel(key), basis:text("geometry.reference." + basis), target:geometryMeasurement(key,target),
      actual:geometryMeasurement(key,actual), delta:signedDecimal(delta,geometryPrecision(key)) + geometryUnit(key),
    }));
    const edit = document.createElement("button");
    const accept = document.createElement("button");
    edit.type = accept.type = "button";
    edit.setAttribute("aria-describedby", reading.id);
    accept.setAttribute("aria-describedby", reading.id);
    bindMessage(edit, "geometry.reference.edit", () => ({field:fieldLabel(key)}));
    bindMessage(accept, "geometry.reference.accept");
    edit.addEventListener("click", () => {
      if (referenceFields.has(key)) {
        geometryReference.value = basis;
        syncGeometry(result.effective_geometry, result.document.wheels);
      }
      revealControl(inputs.get(key), true);
    });
    accept.addEventListener("click", () => {
      geometryTargets.set(id, {key, basis, target:actual});
      syncGeometryTargets(result);
      (list.querySelector("button") ?? geometryReviewSummary).focus();
    });
    row.append(reading,edit,accept);
    return [row];
  });
  list.replaceChildren(...rows);
  list.hidden = rows.length === 0;
  for (const button of geometryReviewLinks) {
    button.hidden = list.hidden;
    bindMessage(button, "geometry.reference.review", {count:rows.length});
  }
}

function syncGeometry(spec, wheels) {
  const active = activeControls();
  const gapAvailable = Number.isFinite(geometryControls[rearGapKey]);
  const gapDrives = constraints.rear_mode === rearGapKey;
  const axleSeatDrives = axleSeatModes.has(constraints.rear_mode);
  const axleSeatAvailable = Number.isFinite(geometryControls[axleSeatKey]);
  for (const [key, {select, help, helpText}] of modeSelectors) {
    select.value = constraints[key];
    bindMessage(help, "geometry.modeHelp", () => ({help: helpText(constraints[key])}));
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
  const gapReason = rearGapReasons.get(gapDetail?.reason) ?? "geometry.clearance.unavailable";
  bindMessage(rearGapHint, "geometry.clearance.hint", () => ({content:[
    text("geometry.clearance.study"),
    gapAvailable && gapBody ? text("geometry.clearance.nearest", {body:text(gapBody)}) : null,
    gapDetail?.outline_error_bound_mm > 0 ? text("geometry.clearance.approx", {value:decimal(0.01, 2)}) : null,
    gapAvailable && geometryControls[rearGapKey] < 0 ? text("geometry.clearance.overlap") : null,
    !gapAvailable ? text(gapReason) : null,
    gapDrives && gapAvailable && constraints.bb_mode !== "bb_drop" ? text("geometry.clearance.coupled") : null,
    gapDrives && !gapAvailable ? text("geometry.clearance.edit") : null,
  ].filter(Boolean).join(" ")}));
  for (const [key, input] of inputs) {
    const mountedWheel = Boolean(wheels) && wheelDriven.has(key);
    const drivenField = handlebarFields.get(key) ?? (key === pedalHeightKey ? "bb_drop" : key === axleSeatKey ? "seat_bend_offset" : key);
    const locked = frameFieldLocked(drivenField) || constraints.locked_fields.includes(key);
    const customized = customizedTubeRole(key) || (key === "chainstay_layout" && Boolean(spec.rear_triangle));
    const field = input.closest(".geometry-field");
    const missingComponent = (key === pedalHeightKey && !pedalAvailable) || (handlebarFields.has(key) && !barAvailable)
      || (barDistanceFields.has(key) && !distancesAvailable) || (handFields.has(key) && !handsAvailable)
      || (key === "seat_stay_drop" && (spec.topology?.omit_seat_tube || documentState?.special_frame));
    field.hidden = customized || missingComponent;
    if (input.type !== "number") {
      const disabled = locked || customized;
      if (tubeFields.has(key)) tubePickers.get(key).sync(spec[key].code, disabled);
      else {
        input.value = spec[key];
        input.disabled = disabled;
      }
      continue;
    }
    const unavailable = missingComponent || (key === rearGapKey && !gapAvailable)
      || (key === axleSeatKey && !axleSeatAvailable);
    input.disabled = customized || unavailable;
    input.hidden = unavailable;
    const derived = pairedFields.has(key) && !active.has(key);
    if (pairedFields.has(key)) {
      const target = geometrySections.get(rearControlFields.has(key) ? "rear" : "position");
      const parent = derived ? target.derivedGrid : target.grid;
      if (field.parentElement !== parent) {
        const following = target.entries.slice(target.entries.indexOf(key) + 1)
          .map(id => inputs.get(id).closest(".geometry-field")).find(row => row.parentElement === parent);
        parent.insertBefore(field, following ?? null);
      }
    }
    const fixedStack = derived && key === "stack" && constraints.mode === "front_center_head_length";
    const seatDriven = (key === "seat_angle" && seatingControlsSeatAngle())
      || (key === "seat_bend_offset" && axleSeatDrives);
    const unit = angleFields.has(key) ? "°" : "mm";
    const basis = geometryBasis(key);
    const reviewed = scheduleFields.has(key) || key === "bb_height" || key === pedalHeightKey;
    const indicator = unavailable ? "unavailable" : locked ? "locked" : mountedWheel ? "wheel"
      : fixedStack ? "fixed" : derived || seatDriven ? "derived" : reviewed || key === rearGapKey ? "driven" : "";
    const nominalForkLength = key === "fork_length" && documentState.front_end?.suspension
      ? documentState.frame.geometry.fork_length : undefined;
    const names = () => ({
      label: nominalForkLength ? text("geometry.extendedFork") : fieldLabel(key),
      unit, indicator: [
        reviewed && basis && "geometry.reference." + basis,
        basis === "frame" && constraints.locked_fields.includes(key) ? "geometry.reference.groundLocked"
          : indicator && "geometry." + indicator,
      ].filter(Boolean).map(id => " · " + text(id)).join(""),
    });
    const annotated = field.querySelector(".measure-unit");
    bindMessage($("#label-" + key), annotated ? "diagram.dimension" : "geometry.dimension", names);
    if (annotated) bindAriaLabel(input, "geometry.dimension", names);
    input.readOnly = locked || derived || mountedWheel || seatDriven;
    const value = geometryReading(lastResult, key, basis);
    const displayed = (basis === "ground" || basis === "frame") && Number.isFinite(value)
      ? Number(value.toFixed(geometryPrecision(key)))
      : value != null && (input.readOnly || derivedFields.has(key)) ? Number(value.toFixed(3)) : value;
    displayedGeometryValues.set(key, displayed);
    input.title = displayed !== value && value != null
      ? text("geometry.reference.fullValue", {value:number(value, 16)}) : "";
    if (input.valueAsNumber !== displayed || input.validity.badInput) input.value = displayed ?? "";
  }
  syncDiagrams(handlebarType.value);
  for (const section of legacyTubeSections) section.hidden = !section.querySelector(".geometry-field:not([hidden])");
}

function syncDerivedDeltas(previous, reset) {
  if (reset) lastDerivedDeltas.clear();
  else if (previous) {
    const changed = [...pairedFields].flatMap((key) => {
      const before = previous.get(key);
      const basis = geometryBasis(key);
      const after = geometryReading(lastResult, key, basis);
      return Number.isFinite(before) && Number.isFinite(after) && Math.abs(after - before) >= .0005
        ? [[key, {basis, delta:after - before}]] : [];
    });
    if (changed.length) lastDerivedDeltas = new Map(changed);
  }
  const active = activeControls();
  for (const [group, {deltas}] of geometrySections) {
    const rows = [...lastDerivedDeltas].flatMap(([key, {basis, delta}]) => {
      const belongs = rearControlFields.has(key) ? group === "rear" : group === "position";
      if (!belongs || active.has(key) || !Number.isFinite(geometryControls[key])) return [];
      const row = document.createElement("li");
      row.dataset.derivedChange = key;
      row.textContent = [fieldLabel(key), basis && text("geometry.reference." + basis),
        signedDecimal(delta) + geometryUnit(key)].filter(Boolean).join(" · ");
      return [row];
    });
    deltas.replaceChildren(...rows);
    deltas.hidden = !rows.length;
  }
}

function syncBoardMetrics(result) {
  const spec = result.effective_geometry;
  $("#wheelbase").textContent = decimal(result.metrics.wheelbase) + " mm";
  $("#drop").textContent = decimal(result.ground_controls?.bb_drop ?? spec.bb_drop) + " mm";
  $("#stay").textContent = decimal(spec.chainstay) + " mm";
  for (const [id, key] of [["front-center", "front_center"], ["rear-horizontal", "rear_horizontal"], ["bb-height", "bb_height"]]) {
    const value = key === "bb_height" ? result.metrics.bb_height_mm ?? geometryControls[key]
      : result.ground_controls?.[key] ?? geometryControls[key];
    $("#" + id).textContent = decimal(value) + " mm";
  }
  for (const [id, key, unit] of [
    ["trail", "trail_mm", " mm"], ["standover", "standover_mm", " mm"],
    ["head-angle", "effective_head_angle_deg", "°"], ["front-center", "front_center_ground_mm", " mm"],
    ["rear-center", "rear_center_ground_mm", " mm"],
  ]) {
    const value = result.metrics[key];
    $("#ground-" + id).textContent = Number.isFinite(value) ? decimal(value) + unit : "—";
  }
}

const cargoCheckTargets = new Map([
  ["frame_bag", {part:"cargo.bag.title", target:"#frame-bag-open"}],
  ["rack_load", {part:"cargo.load.title", target:"#rack-load-open"}],
  ["pannier_left", {part:"cargo.pannier.left", target:"#pannier-left-open"}],
  ["pannier_right", {part:"cargo.pannier.right", target:"#pannier-right-open"}],
]);

function syncProjectChecks(result, reset) {
  const checks = (result.project_review?.findings ?? []).flatMap(({kind, subject, cause, crown_clearance_mm}) => {
    switch (kind) {
      case "fork_axle_diameter_missing":
        return [{label:"projectChecks.axle", target:"#front-end-fork_axle_diameter_mm"}];
      case "fender_tire_overlap":
        // The entry gives the signed clearance and opens that side's editor on the control to change.
        return [{label:cause === "profile" ? "projectChecks.fenderSides" : "projectChecks.fender",
          part:"fender." + subject, mm:crown_clearance_mm, fender:subject}];
      case "rack_overlap":
        return [{label:"projectChecks.rack", target:"#rack-open"}];
      case "cargo_overlap": {
        const item = cargoCheckTargets.get(subject);
        return item ? [{label:"projectChecks.cargo", ...item}] : [];
      }
      case "cage_boss_count":
      case "cage_boss_misalignment":
        return [{
          label:kind === "cage_boss_count" ? "projectChecks.cageNeedsBosses" : "projectChecks.cageMisaligned",
          mountId:subject,
          target:`#accessory-list button[data-mount="${CSS.escape(subject)}"]`,
        }];
      case "rear_member_tire_overlap":
      case "stay_drivetrain_overlap":
        return [{
          label:kind === "rear_member_tire_overlap" ? "projectChecks.rearTyre" : "projectChecks.rearDrivetrain",
          part:"rear.part." + subject, stay:subject,
        }];
      case "rear_wheel_side_overlap":
        return [{label:"projectChecks.rearGap", part:rearGapBodies.get(subject), target:"#field-rear_wheel_gap"}];
      default:
        return [];
    }
  });
  projectChecks.hidden = reviewProjectChecks.hidden = checks.length === 0;
  if (reset || projectChecks.hidden) projectChecks.open = false;
  if (projectChecks.hidden && document.activeElement === reviewProjectChecks) $("#status").focus({preventScroll:true});
  const count = () => ({count:number(checks.length)});
  bindMessage(projectChecksTitle, "projectChecks.title", count);
  bindMessage($("#review-project-checks-label"), "projectChecks.title", count);
  $("#project-checks-list").replaceChildren(...checks.map(({label, part, target, stay, mountId, mm, fender}) => {
    const row = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    button.dataset.reviewCheck = label + ":" + (part ?? mountId ?? "");
    if (mountId) bindMessage(button, label, {id:mountId});
    else bindMessage(button, label, () => part ? {part:text(part), mm:Number.isFinite(mm) ? signedDecimal(mm, 1) : ""} : {});
    button.addEventListener("click", () => {
      if (fender) fenders.open(fender, {toOverlap:true});
      else if (stay) {
        selectRearPart(stay);
        const clearance = $(stay.startsWith("seat_") ? "#seat-stay-clearance" : "#rear-clearance-details");
        revealControl(clearance.querySelector("summary"), true);
      } else revealControl($(target), true);
    });
    row.append(button);
    return row;
  }));
}

function render(result, resetInputs, originalDrawing) {
  const focusedDimension = !resetInputs && document.activeElement?.dataset.standardDimension;
  const previousControls = lastResult && new Map([...pairedFields].map(key =>
    [key, geometryReading(lastResult, key, geometryBasis(key))]));
  clearInvalidControls();
  documentState = result.document;
  lastResult = result;
  constraints = result.constraints ?? (documentState.frame ?? documentState).constraints ?? defaultConstraints;
  geometryControls = result.controls;
  if (resetInputs) {
    geometryReference.value = "ground";
    geometryReferenceReview.open = false;
    geometryTargets.clear();
  }
  renderedView = view;
  drawing.dataset.projection = renderedView;
  const spec = result.effective_geometry;
  const wheels = documentState.wheels;
  frameWheels.hidden = Boolean(wheels);
  applyWheelView();
  if (resetInputs) nameInput.value = spec.name;
  for (const [position, controls] of Object.entries(wheelInputs)) {
    for (const [key, input] of Object.entries(controls)) {
      input.disabled = !wheels;
      const value = wheels?.[position][key];
      if (input.valueAsNumber !== value || input.validity.badInput) input.value = value ?? "";
    }
  }
  syncMountedWheelTitles(wheels);
  const suspension = result.front_end?.suspension;
  bindMessage(groundInfo, result.ground && "wheel.groundHeight", () => ({
    height:decimal(result.ground.bb_height_mm),
    pose:suspension ? " · " + text("wheel.forkCompression", {value:suspension.compression_mm}) : "",
  }));
  if (resetInputs) tubeCard.close();
  if (originalDrawing) {
    // The camera and handle layout still belong to this last committed SVG.
    // A drag preview only replaced the visible element.
    drawing.replaceChildren(originalDrawing);
  } else {
    drawing.innerHTML = result.svg; // Produced by the local SVG renderer, which escapes document text.
    applyCenterlines();
    applyTubeShades(drawing.querySelector("svg"), result.document);
    drawingHandles.mount(result);
    translateDrawing(drawing.querySelector("svg"));
    drawingView.render(renderedView, resetInputs);
  }
  if (resetInputs) rearContext = Boolean(result.rear_triangle);
  syncTubeInspector(resetInputs);
  frameTopology.sync(spec.topology);
  topologyPresetUI.sync();
  stepThroughUI.sync(documentState);
  specialFrames.sync();
  frameConnectivity.sync();
  rearTriangle.sync(result, resetInputs, renderedView);
  for (const controller of panelControllers.values()) controller.update?.(result, resetInputs);
  drawingParts.render(renderedView, resetInputs);
  $("#drawing-standard-options").hidden = renderedView !== "side";
  standardDimensions.render(result, focusedDimension);
  syncFrontEnd(result.front_end, result.front_hub_fit);
  syncSeating(result.seating, resetInputs);
  syncDrivetrain(result.drivetrain, resetInputs);
  driveGrid.render(documentState, result.drivetrain?.metrics?.selected);
  syncPlanChainline(result.drivetrain?.metrics, resetInputs);
  driveSizing.sync(documentState.drivetrain, result.drivetrain?.metrics.sizing);
  rearDerailleur.sync(documentState.drivetrain, result.drivetrain?.rear_derailleur);
  frontDerailleur.sync(documentState.drivetrain, result.drivetrain?.front_derailleur);
  pedalFit.sync(documentState.drivetrain?.pedal_fit, result.drivetrain?.pedal_fit);
  riderProfile.sync(resetInputs);
  $("#rider-shoes-setup").hidden = Boolean(documentState.drivetrain);
  $("#drivetrain-shoe-controls").hidden = !documentState.drivetrain;
  brakes.sync(documentState.brakes, result.brakes, resetInputs);
  accessories.sync(documentState, result.accessories);
  bossAccess.sync(documentState);
  fenders.sync(documentState, result.fenders);
  pump.sync(documentState, result.pump);
  rack.sync(documentState, result.rack);
  syncProjectChecks(result, resetInputs);
  cables.sync(documentState, result.cables);
  cableSteering.sync(documentState);
  cargo.sync(documentState, result.cargo);
  syncMassReport(result.mass_properties, resetInputs);
  $("#project-name").textContent = spec.name;
  syncBoardMetrics(result);
  const clampHelp = $("#seat-joint-inset-help");
  bindMessage(clampHelp, result.tube_details?.seat_tube?.clamp_clearance_mm < 15
    ? "frame.clampWarning" : spec.seat_joint_inset === 0 ? "frame.zeroInset" : "geometry.review.seatInsetHelp");
  syncGeometry(spec, wheels);
  syncGeometryReference(result);
  syncDerivedDeltas(previousControls, resetInputs);
  document.dispatchEvent(new CustomEvent("bikecraft:preview", {detail: result}));
}

function geometryFieldValue(spec, key) {
  if (key === "head_upper_od") return spec[key] ?? null;
  if (key === "seat_stay_drop") return spec[key] ?? 0;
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

// A typed frame value outside the model's range is refused before any solve,
// with the admissible range; a value already in the project is left alone.
function rangeMessage(key, [minimum, maximum, minimumIncluded, maximumIncluded]) {
  const unit = angleFields.has(key) ? "°" : " mm";
  const values = {field:fieldLabel(key), min:number(minimum, 1) + unit, max:number(maximum, 1) + unit};
  return text(minimumIncluded && maximumIncluded ? "geometry.range.closed" : minimumIncluded ? "geometry.range.from" : "geometry.range.open", values);
}
function checkGeometryLimits() {
  const geometry = (documentState.frame ?? documentState).geometry;
  for (const [key, input] of inputs) {
    const limit = limitFor(key, geometry);
    if (!limit || input.type !== "number") continue;
    const value = input.valueAsNumber;
    const outside = !input.disabled && !input.readOnly && Number.isFinite(value) &&
      value !== displayedGeometryValues.get(key) && !withinLimit(value, limit);
    input.setCustomValidity(outside ? rangeMessage(key, limit) : "");
  }
}

function previewPayload() {
  checkGeometryLimits();
  const invalid = [...$("#geometry").elements].find((input) => input.willValidate && !input.validity.valid && !input.closest("#rider-dialog"));
  if (invalid) {
    revealControl(invalid);
    invalid.setAttribute("aria-invalid", "true");
    const message = invalid.validity.customError ? invalid.validationMessage
      : text("geometry.invalid");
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
    if (!name) throw new Error(text("project.nameRequired"));
    changes.name = name;
  }
  const active = activeControls();
  for (const [key, input] of inputs) {
    if (input.disabled || input.readOnly || active.has(key)) continue;
    if (tubeFields.has(key)) {
      if (input.value !== frame[key].code) changes[key] = {code: input.value, trim_start: 0, reverse: false};
    } else {
      const value = editValue(input);
      if (lastResult.ground_controls?.[key] != null && input.valueAsNumber === displayedGeometryValues.get(key)) continue;
      if (value !== geometryFieldValue(frame, key) || geometryBasis(key) === "ground") changes[key] = value;
    }
  }
  const controls = Object.fromEntries([...active].map((key) => {
    const input = inputs.get(key);
    const unchanged = input.valueAsNumber === displayedGeometryValues.get(key);
    return [key, input.readOnly || unchanged ? geometryControls[key] : input.valueAsNumber];
  }));
  const groundTargets = {};
  for (const key of Object.keys(lastResult.ground_controls ?? {})) {
    const input = inputs.get(key);
    if (!input || geometryBasis(key) !== "ground" || input.disabled || input.readOnly
        || input.valueAsNumber === displayedGeometryValues.get(key)) continue;
    groundTargets[key] = input.valueAsNumber;
    if (active.has(key)) controls[key] = geometryControls[key];
    else changes[key] = geometryFieldValue(frame, key);
  }
  const wheelChanges = {};
  if (documentState.wheels) {
    for (const [position, inputs] of Object.entries(wheelInputs)) {
      const edits = inputChanges(Object.entries(inputs), documentState.wheels[position]);
      if (Object.keys(edits).length) wheelChanges[position] = edits;
    }
  }
  const frontChanges = documentState.front_end ? frontEndChanges(documentState.front_end) : {};
  if (!constraints.frame_locked && [handlebarMode, handMode].includes(constraints.mode) &&
      (Object.keys(frontChanges).length || Object.keys(groundTargets).length || Object.keys(wheelChanges).length ||
       Object.entries(controls).some(([key, value]) => value !== geometryControls[key]))) {
    for (const key of active) {
      if (!constraints.locked_fields.some(k => k === "reach" || k === "stack") &&
          ["handlebar_x", "handlebar_z", "bb_to_hands_angle"].includes(key))
        groundTargets[key] ??= lastResult.ground_controls[key];
    }
  }
  if (documentState.special_frame) return {document:documentState, changes, view};
  const solveControls = !constraints.frame_locked && (
    Object.keys(groundTargets).length || Object.keys(changes).some((key) => key !== "name") || Object.keys(wheelChanges).length ||
    Object.entries(controls).some(([key, value]) => value !== geometryControls[key])
  );
  const seating = documentState.seating;
  const seatingChanges = seating ? inputChanges(seatingInputs, {...seatingReferenceDefaults, ...seating}) : {};
  if (seating?.position_control) {
    delete seatingChanges.exposed_length_mm;
    const control = seating.position_control;
    const readings = seatingTargetReadings(control);
    const target = {...readings};
    for (const [key, input] of Object.entries(seatingPositionTargets)) {
      if (!input.disabled && input.valueAsNumber !== seatingTargetValue(readings[key])) target[key] = input.valueAsNumber;
    }
    if (Object.keys(target).some((key) => target[key] !== readings[key])) {
      if (control.mode === "height") seatingChanges.position_control = target;
      else {
        const prefix = control.mode === "clamp_xy" ? "clamp" : "saddle";
        seatingChanges.position_control = {...control};
        groundTargets[prefix + "_x"] = target.x_mm;
        groundTargets[prefix + "_z"] = target.z_mm;
      }
    }
  }
  if (seatingChanges.post_kind === "rigid") {
    Object.assign(seatingChanges, {dropper_travel_mm: 0, dropper_compression_mm: 0});
  }
  const gearChanges = drivetrainChanges();
  const brakeChanges = brakes.changes();
  return {
    document: documentState,
    changes,
    ...((Object.keys(groundTargets).length || constraints.locked_fields.length) && {ground_targets: groundTargets}),
    ...(solveControls && {mode: constraints.mode, values: controls}),
    wheel_changes: wheelChanges,
    ...(documentState.front_end && {
      front_end_changes: frontChanges,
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
  activeArchive = undefined;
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
  // Working on the open project answers an offered copy: it stays stored, unoffered.
  recoveryOffered = false;
  if (nextKey !== documentKey) {
    undoHistory.push({document: documentState, key: documentKey, geometryTargets:new Map(geometryTargets)});
    if (undoHistory.length > historyLimit) undoHistory.shift();
    redoHistory.length = 0;
    setDocumentKey(nextKey);
  }
  syncDocumentDirty();
}

async function restoreHistory(from, to, message, trigger) {
  const target = from.at(-1);
  const active = document.activeElement;
  if (!trigger) driveGrid.rememberFocus(active);
  const reviewHadFocus = !trigger && (active === reviewProjectChecks || projectChecks.contains(active));
  replacing++;
  syncControls();
  try {
    const targetView = viewForProject(renderedView, target.document);
    const result = await core.request(++revision, {payload: {document: target.document}, view: targetView});
    from.pop();
    to.push({document: documentState, key: documentKey, geometryTargets:new Map(geometryTargets)});
    geometryTargets = target.geometryTargets;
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
    replacing--;
    syncControls();
    if (trigger && coreState === "ready") {
      const opposite = trigger === undoEdit ? redoEdit : undoEdit;
      (trigger.disabled ? opposite : trigger).focus();
    } else if (reviewHadFocus && coreState === "ready" &&
               (document.activeElement === document.body || document.activeElement === active)) {
      if (projectChecks.hidden) {
        $("#status").focus();
      } else if (projectChecks.open && active !== reviewProjectChecks) {
        const key = active.dataset.reviewCheck;
        const match = Array.from($("#project-checks-list").querySelectorAll("button"))
          .find(button => button.dataset.reviewCheck === key);
        (match ?? projectChecksTitle).focus({preventScroll:true});
      } else {
        reviewProjectChecks.focus({preventScroll:true});
      }
    }
  }
}

undoEdit.addEventListener("click", () => restoreHistory(undoHistory, redoHistory, {id: "geometry.undone"}, undoEdit));
redoEdit.addEventListener("click", () => restoreHistory(redoHistory, undoHistory, {id: "geometry.redone"}, redoEdit));
document.addEventListener("keydown", (event) => {
  if (newDialog.open || csvDialog.open || tubeEditor.open || massEditor.open || massSupport.dialog.open || buildOptions.open || buildDialog.open || rearTriangle.dialog.open ||
      event.defaultPrevented || event.isComposing || event.altKey ||
      (!event.ctrlKey && !event.metaKey) ||
      event.key.toLowerCase() !== "z" || event.target.closest?.("input, textarea, select, [contenteditable], dialog")) return;
  const action = event.shiftKey ? redoEdit : undoEdit;
  if (action.disabled) return;
  event.preventDefault();
  if (event.shiftKey) restoreHistory(redoHistory, undoHistory, {id: "geometry.redone"});
  else restoreHistory(undoHistory, redoHistory, {id: "geometry.undone"});
});

function editPanelOf(control) {
  const panel = control?.closest("#front-end-panel, #seating-panel, #drivetrain-panel, #brake-panel, #drive-grid");
  if (control?.closest("[data-front-end-details]")) return frontEndPanel;
  if (control?.closest("[data-seating-details]")) return seatingPanel;
  return panel?.id === "drive-grid" ? drivetrainPanel : panel;
}

function invalidPreview(error, editPanel, control) {
  control = error.control ?? control;
  revealControl(control);
  invalidGeometryControl = control?.matches("input, select") ? control : undefined;
  invalidGeometryControl?.setAttribute("aria-invalid", "true");
  previewState = "invalid";
  view = renderedView;
  syncControls();
  const panel = editPanelOf(control) ?? editPanel;
  const message = panel === seatingPanel ? seatingErrorMessage(error) : geometryErrorMessage(error);
  showFieldError(invalidGeometryControl, message);
  $("#geometry-recovery-message").textContent = message;
  status(message, true);
  if (panel === frontEndPanel) {
    control?.closest(".section-content")?.append(frontEndError);
    setFrontEndError(message);
  }
  if (panel === seatingPanel) {
    control?.closest(".section-content")?.append($("#seating-error"));
    setSeatingError(message);
  }
  if (panel === drivetrainPanel) setDrivetrainError(message);
  if (panel === brakes.panel) brakes.setError(message);
}

async function update(ticket, payload, editPanel, control, enteredTargets) {
  try {
    const {view: projectView, ...edits} = payload;
    const operation = "changes" in edits ? "project.geometry" : undefined;
    const result = await core.request(ticket, {operation, view: projectView, payload: edits});
    if (ticket !== revision) return;
    recordEdit(result.document);
    for (const [id, target] of enteredTargets) geometryTargets.set(id, target);
    render(result, false);
    previewState = "ready";
    syncControls();
    status({id: "geometry.edited"});
  } catch (error) {
    if (ticket !== revision) return;
    if (error instanceof CoreUnavailableError) {
      coreFailed(error, () => {
        status({id: "geometry.editing"});
        return update(++revision, payload, editPanel, control, enteredTargets);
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
  clearInvalidControls();
  const editPanel = editPanelOf(control);
  try {
    const payload = !changed && previewState === "ready" ? {document: documentState, view} : previewPayload();
    const enteredTargets = documentState.special_frame || !changed ? [] : [...scheduleFields].flatMap(key => {
      const input = inputs.get(key);
      const target = input.valueAsNumber;
      if (input.disabled || input.readOnly || !Number.isFinite(target)
          || (input !== control && target === displayedGeometryValues.get(key))) return [];
      const basis = geometryBasis(key);
      return [[basis + ":" + key, {key, basis, target}]];
    });
    const hasFrontEndChanges = Object.keys(payload.front_end_changes ?? {}).length > 0;
    const draftPanel = payload.brake_changes ? brakes.panel : payload.drivetrain_changes ? drivetrainPanel
      : payload.seating_changes ? seatingPanel : hasFrontEndChanges ? frontEndPanel : null;
    previewState = "pending";
    syncControls();
    status({id: "geometry.editing"});
    timer = setTimeout(() => update(ticket, payload, editPanel ?? draftPanel, control, enteredTargets), 100);
  } catch (error) {
    invalidPreview(error, editPanel, control);
  }
}

// A guarded caller owns its cancellation/lock predicate and must resubmit after
// Worker recovery. Unguarded callers retain the historical automatic retry.
export async function commitProjectEdit(operation, changes, message, onSuccess, onError, expectedDocument, guard) {
  const originalDocument = expectedDocument ?? documentState;
  const guardCurrent = () => {
    if (!guard) return true;
    try {
      return !guard.signal?.aborted && documentState === originalDocument && guard.isCurrent() === true;
    } catch { return false; }
  };
  if (!guardCurrent()) return false;
  if (expectedDocument && documentState !== expectedDocument) {
    const message = text("frameEvidence.projectChanged");
    status(message, true);
    onError?.(new Error(message));
    return false;
  }
  const previousStatus = lastStatus;
  const previousError = $("#status").classList.contains("error");
  const pendingStatus = {id: "project.updating"};
  const restoreGuardedStatus = () => {
    if (guard && lastStatus === pendingStatus && previousStatus !== undefined) status(previousStatus, previousError);
  };
  replacing++;
  syncControls();
  status(pendingStatus);
  let succeeded = false;
  try {
    const groundedEdit = operation === "project.geometry" && !changes.constraints && constraints.locked_fields.length;
    const result = await core.request(++revision, {operation, view, payload: {
      document: documentState, ...(groundedEdit && {ground_targets:{}}), ...changes,
    }});
    // The Worker can reply after cancellation, a project replacement or lock change.
    if (!guardCurrent()) { restoreGuardedStatus(); return false; }
    recordEdit(result.document);
    if (["project.template.apply","project.special_frame.apply"].includes(operation)) {
      view = operation === "project.special_frame.apply" ? "side" : viewForProject(view, result.document);
      nameInput.value = result.effective_geometry.name;
    }
    render(result, false);
    status(message);
    succeeded = true;
  } catch (error) {
    if (error instanceof CoreUnavailableError) {
      const resume = guard
        ? () => {
          status({id: "core.study"});
          if (guardCurrent()) guard.onRecovered?.();
        }
        : () => commitProjectEdit(operation, changes, message, onSuccess, onError, expectedDocument);
      coreFailed(error, resume);
    } else {
      if (!guardCurrent()) { restoreGuardedStatus(); return false; }
      const seatingEdit = operation === "assembly.seating" || changes.seating_changes;
      const message = seatingEdit ? seatingErrorMessage(error)
        : operation === "project.annotations" ? {id:annotationErrorId(error)}
        : operation === "project.geometry" ? geometryErrorMessage(error)
        : operation === "component.catalog_apply" ? catalogErrorMessage(error) : error.message;
      status(message, true);
      if (operation === "assembly.front_end") setFrontEndError(error.message);
      if (seatingEdit) setSeatingError(message);
      if (operation === "assembly.drivetrain" || changes.drivetrain_changes) setDrivetrainError(error.message);
      if (operation === "assembly.mass_properties" || changes.mass_properties_changes) setMassError(error.message);
      onError?.(error);
    }
  } finally {
    replacing--;
    syncControls();
  }
  if (succeeded) onSuccess?.();
  return succeeded;
}

function editConstraints(changes) {
  return commitProjectEdit("project.geometry", {constraints: changes}, "Vincoli geometrici aggiornati.");
}

function mountParts(button, destination) {
  const isFront = button === attachFrontEnd;
  if (isFront) setFrontEndError();
  else setSeatingError();
  commitProjectEdit(isFront ? "assembly.front_end" : "assembly.seating", {},
    {id: isFront ? "equipment.addedFront" : "equipment.addedSaddle"}, () => {
      openInspector(destination.panel.id);
      const first = [...destination.content.querySelectorAll("input, select")].find(control =>
        !control.disabled && control.checkVisibility());
      (first ?? destination.summary).focus();
    });
}
attachFrontEnd.addEventListener("click", () => mountParts(attachFrontEnd, inspectorPanels.get("panel-cockpit")));
attachSeating.addEventListener("click", () => mountParts(attachSeating, inspectorPanels.get("panel-seating")));
attachMass.addEventListener("click", () => {
  commitMassChanges({}, {id:"mass.enabled"}, () => {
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
riderMassItem.addEventListener("change", () => {
  selectRiderMass();
  syncControls();
});
$("#rider-mass-enable").addEventListener("click", () =>
  commitMassChanges({}, {id:"mass.enabled"}, () => riderMassItem.focus()));
$("#rider-mass-add").addEventListener("click", () => openMassEditor(null, true));
$("#rider-mass-edit").addEventListener("click", () => openMassEditor(massRows.get(riderMassItem.value), true));
$("#rider-mass-remove").addEventListener("click", () => {
  const row = massRows.get(riderMassItem.value);
  const loads = documentState.mass_properties.loads.filter(({id}) => id !== row.id);
  commitMassChanges({loads}, {id:"mass.removed"}, () => riderMassItem.focus());
});
$("#reconfirm-mass").addEventListener("click", () => {
  const row = massRows.get(massItem.value);
  commitMassChanges({reconfirm_components: [row.id]}, {id:"mass.reconfirmed"}, () => massItem.focus());
});
$("#remove-mass-item").addEventListener("click", () => {
  const row = massRows.get(massItem.value);
  const loads = documentState.mass_properties.loads.filter(({id}) => id !== row.id);
  commitMassChanges({loads}, {id:"mass.removed"}, () => massItem.focus());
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
        category: massEdit.rider ? "rider" : massValue("category", true), record,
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
  commitMassChanges(changes, {id:row ? "mass.applied" : "mass.added"}, () => {
    if (massEditor.open) massEditor.close();
    if (massEdit.rider) selectRiderMass(selection);
    else selectMassItem(selection);
    syncControls();
    (massEdit.rider ? riderMassItem : massItem).focus();
  }, (error) => {
    if (!massEditor.open) massEditor.showModal();
    setMassError(error.message, true);
  });
});
$("#mass-report-json").addEventListener("click", () => {
  const evidence = massCatalogEvidence();
  const report = {schema_version: 1, document: documentState, core: coreResources.core, mass_properties: massReport,
    ...(evidence.length ? {catalog_evidence: evidence} : {})};
  download(JSON.stringify(report, null, 2) + "\n", "application/json", "bikecraft-masse.json");
});
$("#mass-report-csv").addEventListener("click", () => {
  download(massCsv(massReport, massCatalogEvidence()), "text/csv;charset=utf-8", "bikecraft-distinta.csv");
});
$("#lock-frame").addEventListener("click", () => editConstraints({frame_locked: !constraints.frame_locked}));
$("#restore-geometry").addEventListener("click", () => {
  nameInput.value = lastResult.effective_geometry.name;
  render(lastResult, false);
  previewState = "ready";
  dirty = lastValidDirty;
  syncControls();
  status("Ultime quote valide ripristinate.");
  revealControl(invalidGeometryControl, true);
  if (document.activeElement !== invalidGeometryControl) $("#geometry-title").focus();
});
$("#geometry").addEventListener("submit", (event) => event.preventDefault());
function onFieldInput(event) {
  if (event.target.closest(".tube-catalog-filters")) return;
  if (event.target === seatingPositionMode || event.target.closest(".drive-place, #plan-chainline, #rider-dialog, #rider-profile, #rider-mass, #mass-panel, #tube-profiles, #rear-triangle-selection, #boss-access, #seating-independent-details")) return;
  if (event.target === handlebarType) syncHandlebarKind(true);
  if (event.target === forkType) syncForkType();
  if (event.target === handlebarType || event.target === forkType) syncDiagrams(handlebarType.value);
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
}
fields.addEventListener("input", onFieldInput);

drawing.addEventListener("click", event => {
  const load = event.target.closest("[data-cargo]");
  if (load) {
    revealControl(accessoryPanel.querySelector("summary"));
    cargo.open(load.dataset.cargo);
    return;
  }
  const cable = event.target.closest("[data-cable-guide], [data-cable-route]");
  if (cable) {
    revealControl(accessoryPanel.querySelector("summary"));
    const {cableGuide, cableRoute} = cable.dataset;
    cables.open(cableGuide ? "guides" : "routes", cableGuide || cableRoute);
    return;
  }
  if (event.target.closest("[data-rack]")) {
    revealControl(accessoryPanel.querySelector("summary"));
    rack.open();
    return;
  }
  if (event.target.closest("[data-pump]")) {
    revealControl(accessoryPanel.querySelector("summary"));
    pump.open();
    return;
  }
  const fender = event.target.closest("[data-fender]");
  if (fender) {
    revealControl(accessoryPanel.querySelector("summary"));
    fenders.open(fender.dataset.fender);
    return;
  }
  const mount = event.target.closest("[data-accessory]");
  if (mount) {
    revealControl(accessoryPanel.querySelector("summary"));
    accessories.open(mount.dataset.accessory);
    return;
  }
  const rear = event.target.closest("[data-rear-part]");
  if (rear) {
    selectRearPart(rear.dataset.rearPart);
    return;
  }
  const stockStay = event.target.closest('[data-view-part="seat_stays"], [data-view-part="chain_stays"]');
  if (stockStay) {
    selectRearPart(stockStay.dataset.viewPart === "seat_stays" ? "seat_drive" : "chain_drive");
    return;
  }
  if (event.target.closest("[data-special-member]")) {
    openInspector("panel-topology");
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
    openInspector("panel-brakes");
    brakes.select(brake.dataset.brake);
    return;
  }
  const drivetrain = event.target.closest("[data-drivetrain]");
  if (drivetrain) {
    if (drivetrain.dataset.drivetrainPart?.startsWith("shoe_")) {
      // Shoes belong to the rider; pedals and the rest of the drivetrain stay with the bike.
      openInspector("panel-rider");
      pedalFit.select(drivetrain.dataset.drivetrainPart.endsWith("_left") ? "left" : "right");
      return;
    }
    selectDrivetrain(drivetrain.dataset.drivetrain, true, drivetrain.dataset.driveIndex);
    return;
  }
  const seating = event.target.closest("[data-seating]");
  if (seating) {
    selectSeatingComponent(seating.dataset.seating);
    openInspector(seating.dataset.seating === "post" ? "panel-seatpost" : "panel-seating");
    return;
  }
  const component = event.target.closest("[data-component]");
  if (component) {
    selectComponent(component.dataset.component);
    openInspector(frontEndPanels.get(component.dataset.component).panel.id);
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
  if(document?.special_frame)return "side";
  return requestedView === "cockpit" && !document?.front_end ? "side" : requestedView;
}

async function replaceProject(load, options) {
  const {unsaved, message, dialog, reportError, projectView = renderedView, opened, modified, restoring} = options;
  replacing++;
  syncControls();
  if (!dialog?.open) status({id: "project.loading"});
  try {
    const result = await load(projectView, ++revision);
    view = viewForProject(projectView, result.document);
    lastEditorControl = undefined;
    invalidGeometryControl = undefined;
    selectedWheel = "rear";
    selectedComponent = "handlebar";
    selectedSeating = "post";
    selectedDrivetrain = "crankset";
    resetHistory(result.document, unsaved);
    projectReplaced(result.document, {opened, modified, restoring});
    render(result, true);
    previewState = "ready";
    if (dialog?.open) dialog.close();
    status(message?.id === "project.opened" && Math.abs(result.metrics?.pitch) >= 0.05
      ? text("project.opened") + " " + directText("grounded") + " " + number(result.metrics.pitch, 1) + "°."
      : message);
    return true;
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
    replacing--;
    syncControls();
  }
}

const shareDialog = $("#encrypted-share-dialog");
const shareControls = $("#share-controls");
const shareError = $("#share-error");
const shareStatus = $("#share-status");
const shareExportKey = $("#share-export-key");
const shareImportKey = $("#share-import-key");
const shareFile = $("#share-file");
const shareHeader = new TextEncoder().encode("BikeCraft share v1\n");
const shareMaxBytes = 512_000;
let shareBusy = false;
let shareArchiveDocument = null;
let shareRestore = null;

function shareMessage(message = "") {
  shareError.textContent = message;
  shareError.hidden = !message;
}
function shareSetBusy(value) {
  shareBusy = value;
  shareControls.disabled = value;
  $("#share-close").disabled = value;
  shareDialog.setAttribute("aria-busy", String(value));
}
function shareKeyText(bytes) {
  return btoa(String.fromCharCode(...bytes)).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}
function shareKeyBytes(text) {
  const value = text.trim();
  if (!/^[A-Za-z0-9_-]{43}$/.test(value)) throw new Error("invalid key");
  const decoded = Uint8Array.from(atob(value.replaceAll("-", "+").replaceAll("_", "/") + "="), c => c.charCodeAt(0));
  if (decoded.length !== 32 || shareKeyText(decoded) !== value) throw new Error("invalid key");
  return decoded;
}
function openArchiveShare(document, entry, restore) {
  shareArchiveDocument = document;
  shareRestore = restore;
  const source = $("#share-archive-source");
  source.hidden = false;
  bindMessage(source, "share.archiveSource", () => ({name:entry.name, revision:entry.revision}));
  $("#share-import-section").hidden = true;
  shareMessage(); shareStatus.textContent = "";
  try { shareDialog.showModal(); }
  catch (failure) {
    shareArchiveDocument = null; shareRestore = null;
    bindMessage(source, null); source.hidden = true;
    $("#share-import-section").hidden = false;
    throw failure;
  }
  $("#share-export").focus();
}
$("#open-encrypted-share").addEventListener("click", () => {
  shareArchiveDocument = null; shareRestore = null;
  $("#share-archive-source").hidden = true;
  $("#share-import-section").hidden = false;
  shareMessage(); shareStatus.textContent = "";
  shareDialog.showModal();
  $("#share-export").focus();
});
$("#share-close").addEventListener("click", () => shareDialog.close());
shareDialog.addEventListener("cancel", event => { if (shareBusy || replacing) event.preventDefault(); });
shareDialog.addEventListener("close", () => {
  shareExportKey.value = ""; shareImportKey.value = ""; shareFile.value = "";
  $("#shared-archive-token").value = ""; $("#shared-archive-key").value = ""; $("#shared-archive-query").value = "";
  $("#shared-archive-results").replaceChildren(); $("#shared-archive-results").disabled = true;
  $("#shared-archive-open").disabled = true; $("#shared-archive-status").textContent = "";
  $("#shared-archive").open = false;
  shareMessage(); shareStatus.textContent = "";
  shareArchiveDocument = null;
  bindMessage($("#share-archive-source"), null);
  $("#share-archive-source").hidden = true;
  $("#share-import-section").hidden = false;
  const restore = shareRestore; shareRestore = null;
  if (restore) restore();
});
$("#share-export").addEventListener("click", async () => {
  const source = shareArchiveDocument ?? documentState;
  if (shareBusy || !source) return;
  shareSetBusy(true); shareMessage(); shareStatus.textContent = ""; shareExportKey.value = "";
  try {
    const plaintext = new TextEncoder().encode(JSON.stringify(source));
    if (plaintext.length > shareMaxBytes) throw new Error("too large");
    const keyBytes = crypto.getRandomValues(new Uint8Array(32));
    const nonce = crypto.getRandomValues(new Uint8Array(12));
    const key = await crypto.subtle.importKey("raw", keyBytes, "AES-GCM", false, ["encrypt"]);
    const ciphertext = new Uint8Array(await crypto.subtle.encrypt(
      {name:"AES-GCM", iv:nonce, additionalData:shareHeader, tagLength:128}, key, plaintext));
    const result = new Uint8Array(shareHeader.length + nonce.length + ciphertext.length);
    result.set(shareHeader); result.set(nonce, shareHeader.length); result.set(ciphertext, shareHeader.length + nonce.length);
    shareExportKey.value = shareKeyText(keyBytes);
    keyBytes.fill(0);
    download(result, "application/octet-stream", "bikecraft.bikecraft-share");
    shareStatus.textContent = text("share.exported");
  } catch {
    shareMessage(text("share.exportError")); shareError.focus();
  } finally {
    shareSetBusy(false);
    if (shareExportKey.value) { shareExportKey.focus(); shareExportKey.select(); }
  }
});
async function shareOpenBytes(bytes, keyText = shareImportKey.value) {
    if (bytes.length < shareHeader.length + 12 + 16 || bytes.length > shareHeader.length + 12 + 16 + shareMaxBytes)
      throw new Error("invalid file size");
    if (!shareHeader.every((value, index) => bytes[index] === value)) throw new Error("invalid header");
    const keyBytes = shareKeyBytes(keyText);
    const key = await crypto.subtle.importKey("raw", keyBytes, "AES-GCM", false, ["decrypt"]);
    keyBytes.fill(0);
    const plaintext = await crypto.subtle.decrypt({name:"AES-GCM", iv:bytes.slice(shareHeader.length, shareHeader.length + 12),
      additionalData:shareHeader, tagLength:128}, key, bytes.slice(shareHeader.length + 12));
    const documentJson = new TextDecoder("utf-8", {fatal:true}).decode(plaintext);
    const imported = JSON.parse(documentJson);
    if (!imported || typeof imported !== "object" || Array.isArray(imported)) throw new Error("invalid project");
    if (!window.confirm(text("share.confirm"))) return;
    await replaceProject((view, ticket) => core.request(ticket, {documentJson, view:viewForProject(view, imported)}),
      {unsaved:false, opened:true, message:{id:"project.opened"}, dialog:shareDialog, reportError:message => {
        shareMessage(message);
        shareError.focus();
      }});
 }

$("#share-import").addEventListener("click", async () => {
  if (shareBusy || replacing) return;
  shareSetBusy(true); shareMessage(); shareStatus.textContent = "";
  try {
    const file = shareFile.files[0];
    if (!file || file.size < shareHeader.length + 12 + 16 || file.size > shareHeader.length + 12 + 16 + shareMaxBytes)
      throw new Error("invalid file size");
    const bytes = new Uint8Array(await file.arrayBuffer());
    await shareOpenBytes(bytes);
  } catch {
    shareMessage(text("share.importError")); shareError.focus();
  } finally { shareSetBusy(false); }
});

const sharedToken = $("#shared-archive-token");
const sharedQuery = $("#shared-archive-query");
const sharedResults = $("#shared-archive-results");
const sharedStatus = $("#shared-archive-status");
const sharedOpen = $("#shared-archive-open");
function clearSharedResults() {
  sharedResults.replaceChildren(); sharedResults.disabled = true; sharedOpen.disabled = true;
  sharedStatus.textContent = "";
}
sharedToken.addEventListener("input", clearSharedResults);
sharedQuery.addEventListener("input", clearSharedResults);
sharedResults.addEventListener("change", () => { sharedOpen.disabled = !sharedResults.value; });
$("#shared-archive-search").addEventListener("click", async () => {
  if (shareBusy) return;
  clearSharedResults(); shareMessage(); shareSetBusy(true);
  try {
    const result = await api("/api/shared-archive/search", {token:sharedToken.value, query:sharedQuery.value});
    if (result.shares.length) sharedResults.add(new Option(text("sharedArchive.choose"), ""));
    for (const item of result.shares) sharedResults.add(new Option(item.title + " · " + new Date(item.expires_at * 1000).toLocaleString(), item.id));
    sharedStatus.textContent = text(result.shares.length ? "sharedArchive.found" : "sharedArchive.empty", {count:result.shares.length});
    sharedResults.disabled = !result.shares.length; sharedOpen.disabled = true;
    if (result.shares.length) sharedResults.focus();
  } catch { shareMessage(text("sharedArchive.error")); shareError.focus(); }
  finally { shareSetBusy(false); }
});
sharedOpen.addEventListener("click", async () => {
  if (shareBusy || replacing || !sharedResults.value) return;
  shareSetBusy(true); shareMessage();
  try {
    const result = await api("/api/shared-archive/fetch", {token:sharedToken.value, id:sharedResults.value});
    const raw = atob(result.envelope);
    await shareOpenBytes(Uint8Array.from(raw, c => c.charCodeAt(0)), $("#shared-archive-key").value);
  } catch { shareMessage(text("sharedArchive.openError")); shareError.focus(); }
  finally { shareSetBusy(false); }
});

function showPresetDescription() {
  const option = newPreset.selectedOptions[0];
  $("#preset-description").textContent = localizedPresets.has(option?.value)
    ? text("preset." + option.value + "Help")
    : option?.value === metalChoice ? text("starter.help") : option?.dataset.description ?? "";
}

function metalOptions(select, key, values) {
  const previous = select.value;
  select.replaceChildren(...[...new Set(values)].map(value => localizedOption(`starter.${key}.${value}`, value)));
  if (values.includes(previous)) select.value = previous;
}

function refreshMetalChoices() {
  const archetypes = metalStarters.filter(row => row.purpose === metalPurpose.value);
  metalOptions(metalArchetype, "archetype", archetypes.map(row => row.archetype));
  const sizes = archetypes.filter(row => row.archetype === metalArchetype.value);
  metalOptions(metalSize, "size", sizes.map(row => row.size));
  refreshMetalName();
}

function refreshMetalName() {
  newName.placeholder = metalControls.hidden ? ""
    : `${text("starter.archetype." + metalArchetype.value)} ${metalSize.value}`;
}

function chooseNewPreset() {
  const metal = newPreset.value === metalChoice;
  if (metal && newName.value === text("project.newDefault")) newName.value = "";
  if (!metal && !newName.value) newName.value = text("project.newDefault");
  metalControls.hidden = !metal;
  newName.required = !metal;
  $("#start-project-wizard").hidden = metal;
  refreshMetalName();
  showPresetDescription();
}

function newProjectError(message = "") {
  const error = $("#new-project-error");
  error.textContent = message;
  error.hidden = !message;
}

bindProjectWizard({
  entry: $("#start-project-wizard"), initialDialog: newDialog, dialog: $("#project-wizard"),
  request: payload => api('/api/project-wizard', {...payload, language: preferences.current().ui_language}),
  presets: () => [...newPreset.options].filter(option => option.value !== metalChoice),
  current: () => documentState, isDirty: () => dirty,
  returnFocus: () => $("#new").focus(), download,
  replace: (document, dialog, reportError) => replaceProject(
    (view, ticket) => core.request(ticket, {payload: {document}, view: viewForProject(view, document)}),
    {unsaved:true, message:{id:"project.created"}, dialog, reportError}),
});

bindBikeWizard({
  cargoPreview,
  entries: [$("#open-bike-wizard")], dialog: $("#bike-wizard"),
  request: payload => api('/api/project-wizard', {...payload, language: preferences.current().ui_language}),
  current: () => documentState, isDirty: () => dirty,
  replace: (document, dialog, reportError) => replaceProject(
    (view, ticket) => core.request(ticket, {payload: {document}, view: viewForProject(view, document)}),
    {unsaved:true, message:{id:"project.created"}, dialog, reportError}),
  // Tandem and long-john are separate study documents built from the confirmed base frame.
  openStudy: (study) => {
    const entry = study === "tandem" ? tandemEntry : bakfietsEntry;
    openInspector("panel-cockpit");
    entry.open = true;
    const button = entry.querySelector("button");
    if (button.disabled) {
      entry.querySelector("summary").focus();
    } else {
      button.click();
    }
  },
});

const useVariant = bindUseVariant({
  dialog: $("#use-variant"),
  entries: [
    {button: $("#wizard-use-variant-entry"), returnTo: $("#open-bike-wizard"), beforeOpen: () => $("#bike-wizard").close()},
    {button: $("#project-use-variant-entry")},
  ],
  current: () => documentState,
  request: async (document, options) => {
    try {
      return await core.request(++revision, {operation:"project.use_variant", payload:{document, options}, resultOnly:true});
    } catch (error) {
      onExportCoreError(error);
      throw error;
    }
  },
  archive: document => api("/api/archive/save", {document}),
  apply: (document, original, isCurrent) => commitProjectEdit(
    undefined, {document}, {id:"useVariant.applied"}, undefined, undefined, original, {isCurrent}),
});

$("#new").addEventListener("click", () => {
  newForm.reset();
  newName.value = text("project.newDefault");
  if (metalStarters.length) refreshMetalChoices();
  chooseNewPreset();
  newProjectError();
  $("#discard-notice").hidden = !dirty;
  bindMessage($("#create-project"), dirty ? "project.discardCreate" : "project.create");
  newDialog.showModal();
  newName.select();
});
newPreset.addEventListener("change", chooseNewPreset);
metalPurpose.addEventListener("change", refreshMetalChoices);
metalArchetype.addEventListener("change", refreshMetalChoices);
metalSize.addEventListener("change", refreshMetalName);
$("#cancel-new").addEventListener("click", () => newDialog.close());
newDialog.addEventListener("cancel", (event) => {
  if (replacing) event.preventDefault();
});
newForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (replacing) return;
  const metal = newPreset.value === metalChoice;
  const name = newName.value.trim() || (metal ? newName.placeholder : "");
  if (!name) {
    newProjectError(text("project.nameRequired"));
    newName.focus();
    return;
  }
  const preset = metal ? metalStarters.find(row =>
    row.archetype === metalArchetype.value && row.size === metalSize.value).id : newPreset.value;
  const controls = [newName, newPreset, metalPurpose, metalArchetype, metalSize, $("#cancel-new"), $("#create-project")];
  for (const control of controls) control.disabled = true;
  newForm.setAttribute("aria-busy", "true");
  newProjectError();
  try {
    await replaceProject(
      (view, ticket) => core.request(ticket, {operation: "project.new", payload: {preset, name, language: preferences.current().ui_language}, view: viewForProject(view)}),
      {unsaved: true, message: {id: "project.created"}, dialog: newDialog, reportError: newProjectError},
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
  if (dirty && !window.confirm(text("project.discardConfirm"))) return;
  await replaceProject(async (view, ticket) => {
    if (file.size > 512_000) throw new Error(text("project.tooLarge"));
    const documentJson = await file.text();
    let imported;
    try {
      imported = JSON.parse(documentJson);
    } catch {
      throw new Error(text("project.badJson"));
    }
    if (!imported || typeof imported !== "object" || Array.isArray(imported)) {
      throw new Error(text("project.objectRequired"));
    }
    // Keep the source text so invalid numbers and nesting reach the core validator intact.
    return core.request(ticket, {documentJson, view: viewForProject(view, imported)});
  }, {unsaved: false, message: {id: "project.opened"}, opened: true, modified: file.lastModified});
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

const importErrors = {"Il file .bcad supera 500 kB.": "import.error.bcadSize", "Il file .bcad deve essere codificato in UTF-8.": "import.error.encoding", "I file di importazione superano 512 kB.": "import.error.totalSize", "Il preset di mappatura deve essere un file JSON valido.": "import.error.json", "File .bcad XML non valido.": "import.error.xml", "Seleziona un file .bcad di testo.": "import.error.select", "Il file .bcad deve avere una dimensione fra 1 byte e 500 kB.": "import.error.bounds", "Dichiarazione XML .bcad non supportata.": "import.error.declaration", "Il file .bcad deve contenere proprietà Java XML.": "import.error.properties", "Proprietà XML .bcad non valida.": "import.error.property", "Il file .bcad contiene proprietà vuote o duplicate.": "import.error.duplicates", "Il file .bcad non contiene quote telaio riconosciute.": "import.error.noGeometry"};
const importWarnings = {"Tabular import only; this is not a .bcad parser.": "import.warning.table", "Vertical CSV import only; this is not a .bcad parser.": "import.warning.vertical", "Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent.": "import.warning.seat", "Assumed fields remain demonstration defaults and require review.": "import.warning.assumed", "La modalità del carro nel file non è convertita. Si usa la lunghezza del preset.": "import.warning.rear", "Il modello BikeCraft usa la sommità del piantone anche come giunzione dell’orizzontale.": "import.warning.joint", "La quota del piantone nel file non è centro–sommità. Si usa la lunghezza del preset.": "import.warning.seatLength", "L’angolo del piantone resta quello del preset. Il file può riferirlo al reggisella anziché alla corda.": "import.warning.seatAngle", "Il diametro esterno delle ruote viene dal file. Il diametro del cerchio viene dal preset.": "import.warning.wheels", "La coppia di quote anteriori è incompleta o non supportata. Si usano reach e stack del preset.": "import.warning.front", "La modalità del movimento centrale nel file non è convertita. Si usa il BB drop del preset.": "import.warning.bb", "Tubi sagomati, componenti e dettagli grafici del file restano fuori da questa importazione.": "import.warning.outside", "Alcune quote vengono ricalcolate dalle modalità importate usando il preset.": "import.warning.derived", "Forcella, serie sterzo o tubo sterzo del file non sono stati letti del tutto. Si usano i valori del preset: controllali.": "import.warning.fork", "Forcella ammortizzata: lunghezza presa dal file, senza togliere il sag.": "import.warning.sag", "L’avancentro del file è misurato in linea retta e qui non si può convertire in orizzontale: controlla Reach e avancentro.": "import.warning.frontCenter", "Lo stack non si può ricavare da questo file: si usa quello del preset, controllalo.": "import.warning.stack"};
const importFieldKeys = new Set(["name", "front_outer_diameter", "rear_outer_diameter", "effective_top_tube", "top_tube_angle", "front_center", "front_center_straight", "bb_height"]);
function importFieldLabel(field) {
  return fieldLabel(field) ?? (importFieldKeys.has(field) ? text(`import.field.${field}`) : field);
}
function setCsvError(message = "", focus = false, copy, lazyReason) {
  if (!message) bindMessage(csvError, null);
  else if (copy) bindMessage(csvError, copy.id, copy.values);
  else {
    const numeric = message.match(/^Valore numerico \.bcad non valido per «(.+)»\.$/);
    bindMessage(csvError, importErrors[message] ?? (numeric ? "import.error.number" : "import.unknownError"),
      numeric ? {key: numeric[1]} : {detail: message});
  }
  csvError.hidden = !message;
  const recovery = $("#csv-recovery");
  recovery.hidden = !message || lazyReason === undefined;
  if (lazyReason) bindMessage($("#csv-recovery-reason"), "lazy.reason", {reason: lazyReason});
  else bindMessage($("#csv-recovery-reason"), null);
  if (message && focus) csvError.focus();
}

function syncImportFormat() {
  const bcad = importFormat.value === "bcad";
  $("#csv-options").hidden = bcad;
  $("#bcad-options").hidden = !bcad;
  csvPreset.disabled = csvRow.disabled = bcad;
  bcadPreset.disabled = !bcad;
  csvFile.accept = bcad ? ".bcad,application/xml,text/xml" : ".csv,text/csv";
  bindMessage($("#import-file-label"), bcad ? "import.bcad" : "import.csv");
}

function showImportReview(result, format, preset) {
  const report = result.import_report;
  const bcad = format === "bcad";
  bindMessage($("#csv-project-name"), bcad ? "import.projectBCAD" : "import.projectCSV", () => bcad
    ? {version: report.source_version ?? text("import.unknownVersion"), name: result.effective_geometry.name}
    : {source: text(preset?.layout === "vertical" ? "import.modelLabel" : "import.rowLabel"), row: number(report.row + 1, 0), name: result.effective_geometry.name});
  const graphic = $("#bcad-preview");
  graphic.hidden = !bcad;
  graphic.innerHTML = bcad ? result.svg : "";
  if (bcad) {
    const svg = graphic.querySelector("svg");
    if (svg) {
      bindAriaLabel(svg, "import.framePreview");
      const title = svg.querySelector("title");
      if (title) bindMessage(title, "import.frameSvgTitle", {name: result.effective_geometry.name});
    }
  }
  const mapped = $("#csv-mapped-fields");
  mapped.replaceChildren();
  const rows = bcad ? report.mapped_fields : Object.entries(preset.columns).map(([key, binding]) => ({
    key, field: binding.field, value: result.effective_geometry[binding.field], unit: angleFields.has(binding.field) ? "deg" : "mm",
  }));
  for (const {key, field, value, unit} of rows) {
    const title = document.createElement("dt");
    bindMessage(title, "import.pair", () => ({label: importFieldLabel(field), value: key}));
    const dimension = document.createElement("dd");
    bindMessage(dimension, "import.quantity", () => ({value: typeof value === "number" ? number(value, 8) : value, unit: unit === "deg" ? "°" : unit}));
    mapped.append(title, dimension);
  }
  const notes = $("#csv-notes");
  notes.replaceChildren();
  const note = (id, values) => { const item = document.createElement("li"); bindMessage(item, id, values); notes.append(item); };
  if (bcad) note("import.presetNotes", () => ({preset: bcadPreset.selectedOptions[0].textContent, count: number(report.ignored_count, 0)}));
  for (const warning of report.warnings) {
    const id = importWarnings[warning];
    if (id) note(id);
    else { const item = document.createElement("li"); item.textContent = warning; notes.append(item); }
  }
  if (!bcad && report.ignored_columns.length) note("import.ignored", {columns: report.ignored_columns.join(", ")});
  const assumptions = $("#bcad-assumptions");
  assumptions.open = false;
  assumptions.hidden = !bcad || !report.assumed_fields.length;
  if (report.assumed_fields.length) {
    if (bcad) {
      bindMessage(assumptions.querySelector("summary"), "import.assumptions", () => ({count: number(report.assumed_fields.length, 0)}));
      assumptions.querySelector("ul").replaceChildren(...report.assumed_fields.map((field) => {
        const item = document.createElement("li");
        const value = result.effective_geometry[field];
        bindMessage(item, "import.pair", () => ({label: importFieldLabel(field), value: typeof value === "number"
          ? `${number(value, 8)} ${angleFields.has(field) ? "°" : "mm"}` : typeof value === "string" ? value : value?.code ?? "—"}));
        return item;
      }));
    } else note("import.examples", () => ({fields: report.assumed_fields.map(importFieldLabel).join(", ")}));
  }
  $("#csv-discard-notice").hidden = !dirty;
  bindMessage(csvAccept, dirty ? "import.discardApply" : "import.apply");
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
// The selected files stay in the form, so a retry sends them again.
$("#csv-retry").addEventListener("click", () => csvForm.requestSubmit());
$("#csv-keep-reload").addEventListener("click", keepAndReload);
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
      if (file.size > MAX_BCAD_BYTES) throw new Error("Il file .bcad supera 500 kB.");
      let bcad_text;
      try {
        bcad_text = new TextDecoder("utf-8", {fatal: true, ignoreBOM: true}).decode(await file.arrayBuffer());
      } catch {
        throw new Error("Il file .bcad deve essere codificato in UTF-8.");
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
    setCsvError(error.message, true, error.copy, lazyFailureCodes.has(error.code) ? error.reason ?? "" : undefined);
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
      {unsaved: true, message: format === "bcad" ? {id: "project.bcadImported"} : {id: "project.csvImported"}, projectView, dialog: csvDialog, reportError: message => setCsvError(message, true)},
    );
  } finally {
    for (const control of controls) control.disabled = false;
    csvForm.removeAttribute("aria-busy");
    if (csvDialog.open && csvError.hidden) csvAccept.focus();
  }
});

const bikeGeoDialog = $("#bikegeocalc-dialog");
const bikeGeoForm = $("#bikegeocalc-form");
const bikeGeoByLink = $("#bikegeocalc-by-link");
const bikeGeoFile = $("#bikegeocalc-file");
const bikeGeoLink = $("#bikegeocalc-link");
const bikeGeoReview = $("#bikegeocalc-review");
const bikeGeoError = $("#bikegeocalc-error");
const bikeGeoAccept = $("#accept-bikegeocalc");
const bikeGeoLimit = 64_000;
const bikeGeoEquipment = {
  handlebar_clamp_diameter_mm: "front", stem_clamp_height_mm: "front",
  upper_headset_stack_mm: "front", stem_angle_deg: "front", stem_length_mm: "front",
  spacer_stack_mm: "front", saddle_length_mm: "seat", saddle_tilt_deg: "seat",
  rail_to_top_mm: "seat", post_setback_mm: "seat", exposed_length_mm: "seat",
  saddle_fore_aft_mm: "seat", crank_length_mm: "drive",
};
let bikeGeoCandidate;
let bikeGeoBusy = false;

function bikeGeoShowError(id) {
  bindMessage(bikeGeoError, id);
  bikeGeoError.hidden = !id;
  if (id) bikeGeoError.focus();
}

function resetBikeGeoReview() {
  bikeGeoCandidate = undefined;
  bikeGeoReview.hidden = bikeGeoAccept.hidden = true;
  bikeGeoShowError();
}

function syncBikeGeoSource() {
  const fromFile = !bikeGeoByLink.checked;
  $("#bikegeocalc-file-source").hidden = bikeGeoFile.disabled = !fromFile;
  $("#bikegeocalc-link-source").hidden = bikeGeoLink.disabled = fromFile;
}

function setBikeGeoBusy(busy) {
  bikeGeoBusy = busy;
  bikeGeoForm.setAttribute("aria-busy", String(busy));
  for (const id of ["bikegeocalc-controls", "preview-bikegeocalc", "cancel-bikegeocalc", "accept-bikegeocalc"]) {
    $("#" + id).disabled = busy;
  }
}

function bikeGeoRows(section, dimensions) {
  const container = $("#" + section);
  container.hidden = dimensions.length === 0;
  container.open = false;
  const list = container.querySelector("dl");
  list.replaceChildren();
  for (const {field, value, unit} of dimensions) {
    const title = document.createElement("dt");
    const family = bikeGeoEquipment[field];
    const label = () => family ? text(`${family}.${field}`).replace(/ \(mm\)| \(°\)/g, "")
      : fieldLabel(field) ?? text(`bikegeocalc.${field}`);
    bindMessage(title, "diagram.label", () => ({label: label()}));
    const dimension = document.createElement("dd");
    bindMessage(dimension, "import.quantity", () => ({value: number(value, 2), unit: unit === "deg" ? "°" : unit ?? ""}));
    list.append(title, dimension);
  }
}

$("#open-bikegeocalc").addEventListener("click", () => {
  bikeGeoForm.reset();
  syncBikeGeoSource();
  resetBikeGeoReview();
  bikeGeoDialog.showModal();
});
bikeGeoDialog.addEventListener("cancel", event => {
  if (bikeGeoBusy) event.preventDefault();
});
bikeGeoDialog.addEventListener("close", () => {
  if (coreState === "unavailable") return;
  bikeGeoForm.reset();
  resetBikeGeoReview();
});
$("#cancel-bikegeocalc").addEventListener("click", () => bikeGeoDialog.close());
bikeGeoForm.addEventListener("input", resetBikeGeoReview);
bikeGeoForm.addEventListener("change", event => {
  if (event.target.name === "bikegeocalc-kind") syncBikeGeoSource();
});
bikeGeoForm.addEventListener("submit", async event => {
  event.preventDefault();
  if (bikeGeoBusy) return;
  resetBikeGeoReview();
  setBikeGeoBusy(true);
  try {
    const kind = bikeGeoByLink.checked ? "link" : "file";
    const file = bikeGeoFile.files[0];
    let source = bikeGeoLink.value;
    if (kind === "file") {
      if (file.size > bikeGeoLimit) return bikeGeoShowError("bikegeocalc.error.size");
      try { source = new TextDecoder("utf-8", {fatal: true}).decode(await file.arrayBuffer()); }
      catch { return bikeGeoShowError("bikegeocalc.error.file"); }
    }
    const result = await core.request(++revision, {operation: "import.bikegeocalc", payload: {kind, source}, resultOnly: true});
    const {document, read, derived, assumed_fields, assumed_bsd_mm, shadow} = result;
    const frame = document.frame ?? document;
    $("#bikegeocalc-name").textContent = frame.geometry.name;
    $("#bikegeocalc-shadow").hidden = !shadow;
    bikeGeoRows("bikegeocalc-read", read);
    bikeGeoRows("bikegeocalc-derived", derived);
    bikeGeoRows("bikegeocalc-defaults", assumed_fields.filter(field => fieldLabel(field) &&
      typeof frame.geometry[field] === "number").map(field => ({
      field, value: frame.geometry[field], unit: angleFields.has(field) ? "deg" : "mm",
    })));
    bindMessage($("#bikegeocalc-default-rim"), "bikegeocalc.defaultRim", () => ({diameter: number(assumed_bsd_mm, 0)}));
    $("#bikegeocalc-default-front").hidden = !document.front_end;
    $("#bikegeocalc-default-seat").hidden = !document.seating;
    $("#bikegeocalc-default-drive").hidden = !document.drivetrain;
    $("#bikegeocalc-discard").hidden = !dirty;
    bindMessage(bikeGeoAccept, dirty ? "import.discardApply" : "import.apply");
    bikeGeoCandidate = document;
    bikeGeoReview.hidden = bikeGeoAccept.hidden = false;
    $("#bikegeocalc-review-title").focus();
  } catch (error) {
    if (error instanceof CoreUnavailableError) {
      coreFailed(error, () => {
        if (!bikeGeoDialog.open) bikeGeoDialog.showModal();
        bikeGeoForm.requestSubmit();
      });
    } else {
      const copy = {
        bikegeocalc_file: "bikegeocalc.error.file", bikegeocalc_link: "bikegeocalc.error.link",
        bikegeocalc_no_state: "bikegeocalc.error.noState", bikegeocalc_size: "bikegeocalc.error.size",
      };
      bikeGeoShowError(copy[error.details?.[0]?.code] ?? "bikegeocalc.error.geometry");
    }
  } finally {
    setBikeGeoBusy(false);
  }
});
bikeGeoAccept.addEventListener("click", async () => {
  if (!bikeGeoCandidate || bikeGeoBusy || replacing) return;
  const document = bikeGeoCandidate;
  setBikeGeoBusy(true);
  try {
    await replaceProject((view, ticket) => core.request(ticket, {payload: {document}, view}), {
      unsaved: true, message: {id: "bikegeocalc.imported"},
      projectView: viewForProject(renderedView, document), dialog: bikeGeoDialog,
      reportError: () => bikeGeoShowError("bikegeocalc.error.geometry"),
    });
  } finally {
    setBikeGeoBusy(false);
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

function recoveryTime(record) {
  try {
    return new Date(record.saved_at).toLocaleString(document.documentElement.lang || undefined, {dateStyle:"short", timeStyle:"short"});
  } catch {
    return record.saved_at;
  }
}

function syncRecovery() {
  const failed = failedDownloadKey !== undefined && failedDownloadKey === documentKey;
  const uncopied = !failed && uncopiedKey !== undefined && uncopiedKey === documentKey;
  const copy = !failed && !uncopied && recoveryOffered && recoveryCopy && recoveryCopy.key !== documentKey ? recoveryCopy : undefined;
  const textNode = $("#project-recovery-text");
  $("#project-recovery").hidden = !(failed || uncopied || copy);
  $("#save-retry").hidden = $("#save-copy").hidden = !(failed || uncopied);
  $("#recovery-restore").hidden = $("#recovery-discard").hidden = !copy;
  $("#recovery-restore").disabled = Boolean(replacing) || coreState !== "ready" || Boolean(drag);
  if (failed) bindMessage(textNode, "recovery.failed");
  else if (uncopied) bindMessage(textNode, "recovery.noCopy");
  else if (copy) bindMessage(textNode, "recovery.available", () => ({name:copy.name || "BikeCraft", time:recoveryTime(copy)}));
  $("#project-state").hidden = !dirty;
  $("#keep-reload").hidden = !(lazyFailure || coreState === "unavailable");
}

function forgetCopy() {
  clearCopy();
  recoveryCopy = undefined;
  recoveryOffered = false;
}

// The copy is the last saved revision. Reopening it, or a file written after
// it, shows the user has their work: Studio stops offering it (#138).
function copyReopened() {
  recoveryOffered = false;
  if (recoveryCopy && !recoveryCopy.reopened) recoveryCopy = markCopy({reopened:true}) ?? {...recoveryCopy, reopened:true};
}

// Opening another existing project offers the copy only when the copy is the
// newer work; a new, imported or restored project does not.
function projectReplaced(document, {opened = false, modified, restoring = false} = {}) {
  failedDownloadKey = uncopiedKey = undefined;
  if (!recoveryCopy) return;
  // A restored copy is open but not yet on disk: it stays offerable after a crash.
  if (restoring) {
    recoveryOffered = false;
    return;
  }
  const copyTime = Date.parse(recoveryCopy.saved_at);
  if (recoveryCopy.key === JSON.stringify(document) || (Number.isFinite(modified) && modified >= copyTime)) copyReopened();
  else recoveryOffered = opened && !recoveryCopy.reopened;
}

function saveProjectJson() {
  const snapshot = documentState, key = documentKey, name = lastResult?.effective_geometry?.name;
  try {
    download(JSON.stringify(snapshot, null, 2) + "\n", "application/json", "bikecraft.json");
  } catch {
    // The browser refused before a download existed: the changes stay unsaved.
    failedDownloadKey = key;
    uncopiedKey = undefined;
    syncControls();
    status({id: "project.saveFailed"}, true);
    return;
  }
  failedDownloadKey = undefined;
  if (multiUser) {
    status({id: "project.savedWithoutCopy"});
    return;
  }
  // The safety copy replaces the previous one. Without it a download that
  // never reaches the disk would lose the design, so the changes stay unsaved.
  const kept = keepCopy(snapshot, {reason:"download", dirty, name});
  if (kept) {
    recoveryCopy = kept;
    recoveryOffered = false;
    uncopiedKey = undefined;
    savedDocumentKey = key;
  } else {
    uncopiedKey = key;
  }
  syncDocumentDirty();
  syncControls();
  if (kept) status({id: "project.saved"});
  else status({id: "project.savedWithoutCopy"}, true);
}

async function copyProjectJson() {
  try {
    await navigator.clipboard.writeText(JSON.stringify(documentState, null, 2) + "\n");
    status({id: "recovery.copied"});
  } catch {
    status({id: "recovery.copyFailed"}, true);
  }
}

async function restoreCopy({automatic = false} = {}) {
  const copy = recoveryCopy;
  if (!copy || replacing || coreState !== "ready") return;
  if (!automatic && dirty && !window.confirm(text("recovery.restoreConfirm"))) return;
  const generation = projectGeneration;
  // A restored download may never have reached the disk: it opens as unsaved.
  await replaceProject((view, ticket) => core.request(ticket, {payload:{document:copy.document}, view:viewForProject(view, copy.document)}),
    {unsaved:copy.dirty || copy.reason === "download", restoring:true, message:{id:automatic ? "recovery.reloaded" : "recovery.restored"}});
  if (projectGeneration !== generation) recoveryOffered = false;
  syncControls();
  if (!automatic) $("#save").focus();
}

// Keep the open design in this browser, then reload: the next start reopens it (#142).
function keepAndReload() {
  if (multiUser) {
    if (!dirty || window.confirm(text("archive.discard"))) location.reload();
    return;
  }
  if (documentState) {
    const kept = keepCopy(documentState, {reason:"reload", dirty, name:lastResult?.effective_geometry?.name});
    if (!kept) {
      status({id: "recovery.keepFailed"}, true);
      return;
    }
    recoveryCopy = kept;
  }
  markReload();
  location.reload();
}

$("#save").addEventListener("click", saveProjectJson);
$("#save-retry").addEventListener("click", saveProjectJson);
$("#save-copy").addEventListener("click", copyProjectJson);
$("#recovery-restore").addEventListener("click", () => restoreCopy());
$("#recovery-discard").addEventListener("click", () => {
  forgetCopy();
  syncControls();
  status({id: "recovery.discarded"});
  $("#save").focus();
});
$("#keep-reload").addEventListener("click", keepAndReload);
// Exports are static drawings (#139): editor handles, focus, selection and
// button semantics stay in Studio. Named groups keep their names as groups.
const editorAttributes = ["tabindex", "aria-disabled", "aria-pressed", "aria-expanded", "aria-controls", "aria-describedby", "aria-valuemin", "aria-valuemax", "aria-valuenow", "aria-orientation"];
const svgNS = "http://www.w3.org/2000/svg";
function staticDrawing(svg) {
  for (const handle of svg.querySelectorAll("[data-drag], [data-handle-leader], [data-headset-target],[data-dimension-grip]")) handle.remove();
  for (const node of [svg, ...svg.querySelectorAll("*")]) {
    for (const name of editorAttributes) node.removeAttribute(name);
    if (node.getAttribute("role") === "button") node.removeAttribute("role");
    if (node.getAttribute("role") === "slider") node.setAttribute("role", "img");
    const state = [...node.classList].filter(name => /^(selected|hover|focus|active)(-|$)/.test(name));
    if (state.length) node.classList.remove(...state);
    if (node.hasAttribute("class") && !node.classList.length) node.removeAttribute("class");
    if (node.hasAttribute("data-emphasized")) node.removeAttribute("data-emphasized");
  }
  // Studio styles the readings with its stylesheet; the file carries them inline.
  for (const line of svg.querySelectorAll("[data-standard-dimension-line]")) {
    Object.entries({fill:"none", stroke:"#637d8e", "stroke-width":"1"}).forEach(([key, value]) => line.setAttribute(key, value));
  }
  for (const reading of svg.querySelectorAll("[data-standard-dimension]")) {
    reading.querySelector("rect")?.setAttribute("fill", "#fafcff");
    reading.querySelector("rect")?.setAttribute("stroke", "#a6b9c7");
    reading.querySelector("rect")?.setAttribute("stroke-width", ".65");
    const label = reading.querySelector("text");
    Object.entries({fill:"#1b394d", "font-family":"system-ui, sans-serif", "font-weight":"600", "text-anchor":"middle",
      "font-size":document.documentElement.dataset.largeText === "true" ? "15" : "12"}).forEach(([key, value]) => label?.setAttribute(key, value));
  }
  svg.querySelector(":scope > desc[data-export-description]")?.remove();
  const description = document.createElementNS(svgNS, "desc");
  description.setAttribute("data-export-description", "");
  description.textContent = text("export.svgDescription");
  const title = svg.querySelector(":scope > title");
  if (title) title.after(description);
  else svg.prepend(description);
  return svg;
}

function drawingExportVariant(original, standards) {
  const svg = original.cloneNode(true);
  translateDrawing(svg, {forExport:true});
  const replaced = svg.querySelector("[data-standard-replaced]");
  if (standards) {
    // The screen hides the original BB reading when the standard set owns it.
    replaced?.remove();
  } else {
    for (const layer of svg.querySelectorAll("[data-standard-dimension-layer]")) layer.remove();
    replaced?.removeAttribute("data-standard-replaced");
  }
  for (const member of svg.querySelectorAll("[data-shaded-member]")) member.removeAttribute("data-shaded-member");
  for (const shape of svg.querySelectorAll("[data-studio-shade]")) {
    shape.style.removeProperty("--tube-shade");
    if (!shape.style.length) shape.removeAttribute("style");
    delete shape.dataset.studioShade;
  }
  if (!centerlines.checked) {
    for (const axis of svg.querySelectorAll("[data-tube-centerline]")) axis.remove();
  }
  for (const layer of svg.querySelectorAll('[data-plan-chainline][display="none"]')) layer.remove();
  const grid = svg.querySelector('rect[fill="url(#bike-grid)"]');
  if (drawing.dataset.grid === "hide" && grid?.getAttribute("display") === "none") {
    grid.remove();
    svg.querySelector("#bike-grid")?.remove();
  }
  if (drawing.dataset.rearClearPlan === "true") {
    for (const overlay of svg.querySelectorAll("[data-seating], [data-drivetrain]")) overlay.remove();
  }
  staticDrawing(svg);
  const viewportSvg = svg.outerHTML;
  svg.setAttribute("viewBox", drawingView.baseAttribute());
  return {svg:svg.outerHTML, viewportSvg};
}

// The dimension choice travels with exports (#139). The drawing carries the
// readings drawn for it, the DXF the same set as annotations; the sheet has
// room for every chosen reading.
function exportStandards(rows) {
  const chosen = standardDimensions.chosen();
  const {document, codes, excluded} = withStandardAnnotations(documentState, rows ?? chosen.rows, chosen.ground);
  const drawn = new Set(rows?.map(row => row.id));
  const left = rows ? chosen.rows.filter(row => !drawn.has(row.id)).map(row => standardCode(row.id)) : [];
  return {active:chosen.active, side:chosen.side, codes, excluded:[...chosen.hidden, ...left, ...excluded], document};
}

function currentDrawingExport() {
  const original = drawing.querySelector("svg");
  const {width, height} = original.getBoundingClientRect();
  const box = drawingView.baseBox();
  let standards;
  const standard = standardDimensions.withChosenReadings(rows => {
    standards = exportStandards(rows);
    return drawingExportVariant(original, true);
  });
  return {plain:drawingExportVariant(original, false), standard,
    standards, standardDocument:standards.document,
    document:documentState, mass:massReport, svg:lastResult.svg, view:renderedView, ratio:box[3] / box[2],
    viewport:{width:Math.round(width), height:Math.round(height)}};
}
const buildStates = new Set(["queued", "running", "cancelling", "complete", "failed", "cancelled", "interrupted"]);
const buildErrorCodes = new Set(["worker_interrupted", "artifact_corrupt", "worker_start_failed", "timeout",
  "validation_failed", "backend_unavailable", "build_failed", "source_unavailable", "job_conflict"]);
const buildHttpErrors = {403:"build.error.session", 404:"build.error.missing", 503:"build.error.service"};
const buildNetworkErrors = {TypeError:"build.error.network", TimeoutError:"build.error.responseTimeout"};

function buildErrorDetail(error) {
  if (!error || error.code === "cancelled") return "";
  const key = buildErrorCodes.has(error.code) ? "build.error." + error.code
    : buildHttpErrors[error.status] ?? buildNetworkErrors[error.name];
  return key ? text(key) : error.message;
}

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
  if (multiUser) return;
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

function studyBuildLabel(study) {
  if (!study) return null;
  const name = text("special." + study.kind + ".entry");
  return study.kind === "bakfiets" ? name + " · " +
    text("special.numberDegrees", {value:number(study.handlebar_deg, 1)}) : name;
}

function syncBuild(ready) {
  const record = buildJob?.record;
  const active = buildIsActive(record);
  const cargoFrame = (documentState?.frame??documentState)?.geometry?.front_cargo;
  const canStart = ready && !cargoFrame && !buildRequestInFlight && !active && (!buildJob || record);
  $("#build").disabled = !ready || Boolean(cargoFrame || documentState?.special_frame);
  $("#front-cargo-cad-limit").hidden = !cargoFrame;
  $("#build-solidcraft").disabled = !canStart;
  bindMessage($("#build-solidcraft"), updateSource() ? "build.dialog.solidcraftUpdate" : "build.dialog.solidcraftAction");
  tandem.setBuildReady(canStart);
  bakfiets.setBuildReady(canStart);
  syncMiterBuild();
  $("#build-feedback").hidden = !buildJob;
  if (!buildJob) return;
  const feedback = $("#build-status");
  const origin = buildOrigin(buildJob);
  const unavailable = Boolean(origin && unavailableUpdateSource === origin.job_id);
  const headline = buildError ? "build.unavailable"
    : buildStates.has(record?.status) ? (origin ? "build.updateState." : "build.state.") + record.status
    : buildJob.id ? "build.restore" : origin ? "build.startingUpdate" : "build.starting";
  const heading = text(headline);
  const detail = buildErrorDetail(buildError ?? record?.error);
  const miterCount = record?.miter_joints?.length || buildJob.payload?.miter_joints?.length;
  const currentMessage = [
    heading, studyBuildLabel(record?.study ?? buildJob.payload?.study), detail !== heading && detail,
    origin?.input_sha256 ? text("build.sourceRevision", {revision:origin.input_sha256.slice(0, 12)}) : null,
    miterCount ? text("build.selectedMiters", {count:number(miterCount, 0)}) : null,
    buildIsStale(buildJob) ? text("build.staleJob") : null,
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
      completedBuild.name, studyBuildLabel(result.study), result.input_sha256?.slice(0, 12),
      Number.isInteger(result.body_count) ? text(result.body_count === 1 ? "build.verifiedBody" : "build.verifiedBodies",
        {count:number(result.body_count, 0)}) : null,
      result.miter_joints?.length ? text(result.miter_joints.length === 1 ? "build.miter" : "build.miters",
        {count:number(result.miter_joints.length, 0)}) : null,
    ].filter(Boolean).join(" · ");
    bindMessage($("#build-artifact-state"), stale ? "build.staleResults" : "build.currentResults");
    $("#build-artifact-state").dataset.stale = String(stale);
  }
}

function updateArtifactLink(id, href) {
  const link = $("#" + id);
  link.hidden = !href;
  if (href) link.href = href;
  else link.removeAttribute("href");
}

const buildBodies = $("#build-body-exports");
const buildBody = $("#build-body");
const saveBody = $("#build-body-download");
const bodyStatus = $("#build-body-status");
let bodyRequest;

saveBody.addEventListener("click", async () => {
  const built = completedBuild;
  const body = built?.record.body_downloads?.[Number(buildBody.value)];
  if (!body || bodyRequest) return;
  const request = new AbortController();
  bodyRequest = request;
  saveBody.disabled = true;
  bindMessage(bodyStatus, "componentExport.preparing");
  try {
    const response = await fetch(body.url, {signal:request.signal});
    if (!response.ok) throw new Error("Body unavailable");
    const bytes = await response.blob();
    if (completedBuild !== built || request.signal.aborted) return;
    const filename = response.headers.get("content-disposition")?.match(/filename="([^"]+)"/)?.[1];
    download(bytes, "application/step", filename ?? "bikecraft-body.step");
    bindMessage(bodyStatus);
  } catch {
    if (!request.signal.aborted) bindMessage(bodyStatus, "componentExport.bodyFailed");
  } finally {
    if (bodyRequest === request) {
      bodyRequest = undefined;
      saveBody.disabled = false;
      if (document.activeElement === document.body && buildBodies.open) saveBody.focus();
    }
  }
});

function showBuildArtifacts(job, record) {
  cadPreviewEntry.hidden = !record.download.mesh;
  const origin = $("#build-source-artifacts");
  if (record.job_id !== completedBuild?.id) {
    origin.open = buildBodies.open = false;
    bodyRequest?.abort();
    bodyRequest = undefined;
    saveBody.disabled = false;
    bindMessage(bodyStatus);
  }
  const bodies = record.body_downloads ?? [];
  buildBodies.hidden = !bodies.length;
  const previousBody = buildBody.selectedOptions[0]?.textContent;
  buildBody.replaceChildren(...bodies.map(({name}, index) => new Option(name, index)));
  const selected = bodies.findIndex(({name}) => name === previousBody);
  if (selected !== -1) buildBody.value = selected;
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
  bindMessage(source, source.hidden ? null : "build.source.revision", {revision:record.source?.input_sha256?.slice(0, 12)});
  const summary = $("#build-update-summary");
  const changes = record.update_summary;
  summary.hidden = !changes;
  bindMessage(summary, changes ? "build.updateSummary" : null, () => ({
    preserved:number(changes.preserved.length, 0), added:number(changes.added.length, 0),
    removed:number(changes.removed.length, 0), replaced:number(changes.replaced.length, 0),
  }));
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
  buildError = error;
  if (error.status === 404 && buildJob.id) {
    buildJob.id = undefined;
    buildJob.record = {status: "interrupted"};
    buildJob.payload = undefined;
    persistBuilds();
  }
}

async function restoreBuilds() {
  if (multiUser) return;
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

function startBuild(source = null, joints = source?.record.miter_joints ?? [], study = null, snapshot = documentState) {
  const external = snapshot !== documentState;
  const key = external ? JSON.stringify(snapshot) : documentKey;
  buildJob = {
    key, projectKey: external ? key : projectKey, projectGeneration: external ? -1 : projectGeneration,
    name: external ? snapshot.geometry.name : lastResult.effective_geometry.name,
    source: source ? {job_id: source.id, input_sha256: source.record.input_sha256} : null,
    payload: {
      document: snapshot, core: coreResources.core, idempotency_key: crypto.randomUUID(),
      export_language: preferences.current().ui_language,
      ...(source && {source_job_id: source.id}),
      ...(joints.length && {miter_joints: joints}),
      ...(study && {study}),
    },
  };
  runBuildCommand("/api/build/start", buildJob.payload);
}

function freecadErrorMessage(error) {
  return error.code === "core_mismatch" ? "freecad.mismatch"
      : error.code === "freecad_busy" ? "freecad.busy"
      : error.code === "freecad_unavailable" ? "freecad.unavailable"
      : error.message?.startsWith("FreeCAD requires tubular chainstays") ? "freecad.frameUnsupported"
      : error.message?.startsWith("FreeCAD currently supports frame, wheel and front-end geometry") ? "freecad.assemblyUnsupported"
      : "freecad.failed";
}

function directStepStatusValues(result) {
  return {
    version:result.ocp_version, revision:result.document_sha256.slice(0,12),
    solids:result.solid_count, scope:profileLabel(result.profile),
  };
}

// The yoke refusal names the Studio control, never the document keys.
const chainstayLayoutNames = () => ({panel:text("frame.chainStays"), field:text("geometry.field.chainstay_layout"),
  yoke:text("geometry.yoke"), tubular:text("geometry.tubular")});
function directStepErrorMessage(error) {
  return error.code === "core_mismatch" ? ["freecad.mismatch"]
      : error.code === "step_unsupported" && error.reason === "chainstay_yoke" ? ["step.chainstayYoke", chainstayLayoutNames]
      : error.code === "step_busy" ? ["step.busy"]
      : error.code === "step_unavailable" ? ["step.unavailable"]
      : error.code === "step_unsupported" ? ["step.unsupported", {reason:error.message}]
      : ["step.failed"];
}

async function runFreecad(outputFormat) {
  if (freecadBusy || !documentState || coreState !== "ready" || previewState !== "ready") return;
  const key = documentKey, snapshot = structuredClone(documentState);
  freecadFormat = outputFormat;
  freecadBusy = true;
  $("#freecad-error").hidden = true;
  bindMessage($("#freecad-error"), "");
  showChainstayLayout.hidden = true;
  syncControls();
  try {
    const result = await exportRequest(snapshot, outputFormat);
    freecadResults.set(outputFormat, {key, result});
  } catch (error) {
    bindMessage($("#freecad-error"), ...exportErrorMessage(outputFormat, error));
    $("#freecad-error").hidden = false;
    showChainstayLayout.hidden = !(outputFormat === "step" && error.reason === "chainstay_yoke");
  } finally {
    freecadBusy = false;
    syncControls();
  }
}
// Takes the builder to the Chainstay layout control; the design itself is left as it is.
const showChainstayLayout = $("#step-show-chainstays");
bindMessage(showChainstayLayout, "step.showChainstays", chainstayLayoutNames);
showChainstayLayout.addEventListener("click", () => {
  buildDialog.close();
  openInspector("panel-chain-stays");
  revealControl(inputs.get("chainstay_layout"), true);
});
$("#build-fcstd").addEventListener("click", () => runFreecad("fcstd"));
$("#build-step").addEventListener("click", () => runFreecad("step"));
$("#close-build-dialog").addEventListener("click", () => buildDialog.close());

$("#build").addEventListener("click", () => buildDialog.showModal());
$("#build-solidcraft").addEventListener("click", () => {
  buildDialog.close();
  const source = updateSource();
  if (!source) {
    startBuild();
    return;
  }
  const miterCount = source.record.miter_joints?.length;
  $("#build-source-description").textContent = [
    text("build.source.model"), source.name, source.record.input_sha256?.slice(0, 12),
    miterCount ? text(miterCount === 1 ? "build.source.miter" : "build.source.miters", {count:number(miterCount, 0)}) : null,
  ].filter(Boolean).join(" · ");
  bindMessage($("#start-fresh-build"), miterCount ? "build.freshWithoutMiters" : "build.fresh");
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

const componentValues = () => Object.fromEntries([...activeControls()].map(k => [k,geometryControls[k]]));
const componentCard = componentInspector({
  current: () => lastResult,
  change: (part,field,value,snapshot,error) => commitProjectEdit("studio.component_edit",
    {part,field,value,values:componentValues()}, {id:"geometry.edited"}, undefined, error, snapshot),
});

function openDrawingComponent(id,part) {
  const [kind,instance]=id.split(":");
  if (kind==="rider") return rider.openFromDrawing();
  const field=part.primary[0];
  const target=field && componentControl(id,field,documentState);
  openInspector("panel-"+part.destination.panel);
  if (field?.control?.startsWith("bakfiets-")) $("#open-bakfiets").click();
  if (kind==="brake") brakes.select(instance);
  if (kind==="fender") fenders.open(instance);
  if (kind==="accessory") accessories.open(instance);
  if (kind==="guide" || kind==="route") cables.open(kind+"s",instance);
  if (kind==="rack") rack.open();
  if (kind==="pump") pump.open();
  if (cargoCheckTargets.has(kind)) cargo.open(kind);
  if (kind.startsWith("shoe_")) pedalFit.select(kind.slice(5));
  if (kind==="cassette" || kind==="chainring") {
    openDriveGrid(kind==="cassette" ? "cassette" : "chainrings",instance);
    return;
  }
  if (target) revealControl(target,true);
}

function editSideDimension(member,dimension,value,node,doc) {
  if ($("#save").disabled) return Promise.resolve(false);
  return commitProjectEdit("studio.side_dimension",{member,dimension,value,node},{id:"geometry.edited"},
    undefined,err=>{
      let reason=geometryErrorMessage(err);
      if(reason===err.message) reason=directText(err.message.startsWith("Locked geometry fields") ? "lockedDimensions"
        : ["diameter","wall"].includes(dimension) ? "sectionLimit" : "groundLimit");
      status(reason,true);
    },
    doc,{isCurrent:()=>documentState===doc});
}
const overlays=bindDrawingOverlays(drawing);
const sideDimensions=bindSideDimensions({drawing,current:()=>lastResult,apply:editSideDimension,resources:()=>coreResources,
  overlays,dismissCard:()=>tubeCard.dismiss()});
const tubeCard = bindTubeInspector({
  components:componentCard,overlays,
  selectHandles(id) {
    if (id === drawing.dataset.componentSelection) return;
    if (id) drawing.dataset.componentSelection=id;
    else delete drawing.dataset.componentSelection;
    if (lastResult) {
      drawingHandles.mount(lastResult);
      drawingParts.render(view,false);
      standardDimensions.refresh();
    }
  },
  applyDimension:editSideDimension,previewDimension:sideDimensions.previewValue,finishSelection:sideDimensions.close,
  drawing, current: () => lastResult, resources: () => coreResources,
  edit(id) {
    const part = lastResult?.editable_parts?.[id];
    if (part?.component) return openDrawingComponent(id,part);
    const route = part?.destination;
    if (!route) return;
    if (route.field === "open-topology") return frameTopology.open(id.slice("extra_tube_".length));
    if (route.field === "edit-tube") {
      tubeMember.value = id;
      rearContext = false;
      syncTubeInspector();
    }
    if (route.panel === "seat-stays" || route.panel === "chain-stays") {
      selectRearPart(id.replace("stay_", "_"));
    }
    const target = document.getElementById(route.field);
    if (target?.disabled) inspectorPanels.get("panel-" + route.panel).summary.focus();
    else if (target) revealControl(target, true);
  },
});

const drawingTubes=bindDrawingTubes({drawing,inspector:tubeCard,current:()=>lastResult,ready:()=>!$("#save").disabled,
  reportError:message=>status(message,true),
  edit:(changes,doc,onError)=>commitProjectEdit("studio.tube_editor",{...changes,values:Object.fromEntries([...activeControls()].map(k=>[k,geometryControls[k]]))},{id:"geometry.edited"},null,onError,doc),
});

function editTubeBends(member, changes, failure, snapshot) {
  // The core keeps the two stays of a family mirrored unless the document
  // declares different stays per side (#136/#137).
  return commitProjectEdit("studio.tube_bend", {member, ...changes,
    values:Object.fromEntries([...activeControls()].map(k => [k,geometryControls[k]]))},
    {id:"geometry.edited"}, undefined, failure, snapshot);
}

bindTubeBend({card:tubeCard.card, current: () => lastResult, ready: () => !$("#save").disabled,
  edit: (member,remove) => editTubeBends(member, remove === undefined ? {} : {remove}),
});

const drawingHandles = bindDrawingHandles({
  drawing, overlays, selectedPart:tubeCard.selection, current: () => lastResult, ready: () => !$("#save").disabled,
  busy: value => { drag = value; syncControls(); },
  request: (base,node,target,snap,increment) => core.request(++revision, {operation:"studio.move_node",view,
    payload:{document:base.document,node,target,snap,increment,values:Object.fromEntries([...activeControls()].map(k => [k,base.controls[k]]))}}),
  fields(result, node) {
    const member = /^bend:(chain|seat)stay_(left|drive):/.exec(node);
    const gaps = !node.startsWith("component/") && ["top", "seat_plan"].includes(view)
      ? rearTriangle.planeReadings(result, member && member[1] + "_" + member[2]) : "";
    syncBoardMetrics(result);
    for (const id of ["panel-topology", "panel-seat-stays", "panel-chain-stays"])
      panelControllers.get(id)?.update(result, false);
    for (const [k, input] of inputs) {
      const basis = geometryBasis(k, result);
      const value = geometryReading(result, k, basis);
      if (input.type === "number" && Number.isFinite(value)) input.value = Number(value.toFixed(
        basis === "ground" || basis === "frame" ? geometryPrecision(k) : 3));
    }
    return gaps;
  },
  paint(result, mount) {
    drawing.innerHTML = result.svg;
    applyCenterlines();
    applyTubeShades(drawing.querySelector("svg"), result.document);
    mount(result);
    componentCard.decorate(drawing);
    translateDrawing(drawing.querySelector("svg"));
    drawingParts.render(view,false);
    standardDimensions.render(result);
  },
  commit(result,anchor,scale) {
    recordEdit(result.document);
    render(result,false);
    syncControls(); status({id:"geometry.edited"});
    if (anchor) {
      // Remove any dock space left by the gesture before anchoring the new view.
      overlays.layout();
      drawingView.placeOriginAt(anchor,scale);
    }
  },
  restore(result, originalDrawing) { render(result,false,originalDrawing); syncControls(); },
  error(err) { if (err instanceof CoreUnavailableError) coreFailed(err); return geometryErrorMessage(err); },
  status, label:fieldLabel,
});

function loadProjectOptions(bootstrap) {
  for (const preset of bootstrap.presets) {
    if (preset.archetype) {
      metalStarters.push(preset);
      continue;
    }
    const option = new Option(preset.label, preset.id);
    const importOption = new Option(preset.label, preset.id, preset.id === "road", preset.id === "road");
    option.dataset.description = preset.description;
    if (localizedPresets.has(preset.id)) {
      bindMessage(option, "preset." + preset.id);
      bindMessage(importOption, "preset." + preset.id);
    }
    newPreset.add(option);
    bcadPreset.add(importOption);
  }
  if (metalStarters.length) {
    newPreset.add(localizedOption("starter.metal", metalChoice));
    metalOptions(metalPurpose, "purpose", metalStarters.map(row => row.purpose));
  }
  const sources = new Map((bootstrap.catalog_references?.sources ?? []).map(source => [source.id, source]));
  bentStayCatalog = bootstrap.bent_stays?.records ?? [];
  catalogSourceMap = sources;
  for (const picker of tubePickers.values()) {
    picker.load(bootstrap.tubes, bootstrap.tube_sources ?? bootstrap.catalog_references?.sources ?? []);
  }
}

async function startCore(resume) {
  coreState = "loading";
  status({id: "core.loading"});
  syncControls();
  try {
    let bootstrap = coreResources;
    if (!bootstrap) {
      try { bootstrap = await api("/api/project"); }
      catch (error) {
        if (multiUser && error.status === 401 && !accountName) {
          location.replace("/account");
          return;
        }
        if (error instanceof TypeError) throw new CoreUnavailableError(error.message, "core.connection");
        throw error;
      }
    }
    const {core: config, core_resources_json, core_resources_sha256} = bootstrap;
    if (multiUser) {
      accountName = bootstrap.account;
      if (!workspace) {
        workspaceModule = await import("/multiuser-studio.js");
        workspace = workspaceModule.connectWorkspace({
          api, language: () => preferences.current().ui_language,
          currentProfile: () => documentState?.rider,
          applyProfile: configuration => commitProjectEdit("assembly.rider", {configuration}, {id:"riderProfile.projectUpdated"}),
          leave: () => !dirty || window.confirm(text("archive.discard")),
        });
        componentLibrary.setWritable(bootstrap.admin);
      }
    }
    componentLibrary.setReferences(bootstrap.catalog_references);
    applyHostCapabilities(bootstrap.capabilities);
    if (hostCapabilities.cad) void import("./solidcraft-web.js");
    $("#shared-archive").hidden = !bootstrap.shared_archive_enabled;
    projectArchive.setPublicAvailable(bootstrap.shared_archive_enabled);
    await core.start(++revision, {core: config, core_resources_json, core_resources_sha256});
    const builtInLibrary = await core.request(++revision, {operation:"component.library", payload:{}, resultOnly:true});
    componentCatalog.load(bootstrap.catalog_references, builtInLibrary);
    driveWizard.load(bootstrap.catalog_references);
    if (!documentState) {
      // A fresh launch recreates the host's starting project titled in the
      // interface language; a project the host opened from a file is kept as is.
      const preset = bootstrap.starter_preset, language = preferences.current().ui_language;
      const result = preset
        ? await core.request(++revision, {operation: "project.new", payload: {preset, language}, view})
        : await core.request(++revision, {payload: {document: bootstrap.document}, view});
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
      if (hostCapabilities.cad) restoreBuilds();
    }
  } catch (error) {
    coreFailed(error, resume ?? (() => status({id: "core.study"})));
    return;
  }
  if (resume) await resume();
  else status({id: "core.study"});
  // A reload the user asked for reopens the design it kept (#142).
  if (!multiUser && takeReload() && recoveryCopy) await restoreCopy({automatic:true});
}

retryCore.addEventListener("click", () => {
  $("#status").focus();
  startCore(retryCoreAction);
});
// Reopen the palettes the session had open, in their stacking order and positions.
palettes.restore();
startCore();

// Explicit opt-in for the source pilot or optional pilot wheel. Ordinary
// Studio and ordinary installed wheels keep their existing editor.
if (new URLSearchParams(location.search).get("leptos_sleeve") === "1") {
  let observedDocument, observedGeneration, hostRevision = 0, ownEdit = false;
  const snapshot = key => {
    if (observedDocument !== documentState || observedGeneration !== projectGeneration) {
      observedDocument = documentState; observedGeneration = projectGeneration; hostRevision++;
    }
    return {revision:String(hostRevision),
      ready:Boolean(documentState && coreState === "ready" && previewState === "ready" &&
        !frameFieldLocked(key) && (!replacing || ownEdit && replacing === 1)),
      value:lastResult?.effective_geometry?.[key] ?? null};
  };
  const sleeveErrors = new Map([
    ["Seat sleeve dimensions are out of bounds", "sleeve.dimensions"],
    ["Seat sleeve requires a circular seat tube section", "sleeve.roundOnly"],
    ["Seat sleeve must stay on the upper straight segment", "sleeve.upperFit"],
    ["Seat sleeve must stay on the lower straight segment", "sleeve.lowerFit"],
    ["Seat sleeves overlap on the straight seat tube", "sleeve.overlap"],
  ]);
  const commit = async (key, value, expected, signal) => {
    if (!['seat_sleeve', 'seat_sleeve_lower'].includes(key)) return {ok:false};
    const initial = documentState, generation = projectGeneration;
    if (!snapshot(key).ready || snapshot(key).revision !== expected || signal.aborted) return {ok:false};
    let failure;
    const guard = {signal, isCurrent:() => documentState === initial && projectGeneration === generation &&
      coreState === "ready" && !frameFieldLocked(key) && replacing <= 1};
    ownEdit = true;
    try {
      const ok = await commitProjectEdit("project.geometry", {changes:{[key]:value}},
        {id:"sleeve.updated"}, undefined, error => {failure=error;}, initial, guard);
      experimentalSleeve?.notify();
      if (ok) return {ok:true, revision:snapshot(key).revision};
      const id = sleeveErrors.get(failure?.message);
      return {ok:false, unavailable:coreState !== "ready", message:id ? text(id) : failure?.message || text("sleeve.notApplied")};
    } finally { ownEdit = false; }
  };
  import("/studio-sleeve-experiment.js").then(({installStudioSleeve}) => installStudioSleeve({
    entries:[{entry:$("#seat-sleeve-edit"),key:"seat_sleeve"},
      {entry:$("#seat-sleeve-edit-lower"),key:"seat_sleeve_lower"}], snapshot, commit,
    onUnavailable:() => { if (!retryCore.hidden) retryCore.focus(); },
  })).then(adapter => { experimentalSleeve = adapter; document.documentElement.dataset.leptosSleeve = "ready"; }).catch(() => {
    document.documentElement.dataset.leptosSleeve = "unavailable";
    const notice = document.createElement("p");
    notice.className = "dialog-error";
    bindMessage(notice, "sleeve.pilotUnavailable");
    $("#seat-sleeve-entry").append(notice);
  });
}
