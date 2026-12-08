import {bindComponentScope} from "./component-export.js";
import {text} from "./i18n.js";

export const imageTypes = {png:"image/png", jpg:"image/jpeg", bmp:"image/bmp"};

export function bindDrawingExport({entry, dialog, current, makeRaster, makeDxf, download, onCoreError, componentSelection, componentRequest, massCsv}) {
  const $ = selector => dialog.querySelector(selector);
  const advanced = $("#drawing-export-raster");
  const form = $("#drawing-export-form");
  const scope = $("#drawing-export-scope");
  const format = $("#drawing-export-format");
  const width = $("#drawing-export-width");
  const dimensions = $("#drawing-export-size");
  const status = $("#drawing-export-status");
  const save = $("#drawing-export-save");
  const dxf = $("#drawing-export-dxf");
  const saveDxf = $("#export-dxf");
  const dxfStatus = $("#drawing-export-dxf-status");
  const standards = $("#export-standard");
  const standardSummary = $("#export-standard-summary");
  let source;
  let opening = 0;
  let pending = false;
  let subset, inventory;
  let scopeRequest = 0;
  const saveSvg = $("#export-svg");
  const saveBom = $("[data-component-bom]");
  const componentScope = bindComponentScope(dialog, componentSelection, refreshScope);

  async function refreshScope() {
    const ticket = ++scopeRequest;
    const components = componentScope.components();
    subset = inventory = undefined;
    saveBom.disabled = true;
    syncStandards();
    syncSize();
    if (!components?.length) return;
    const {plain, mass} = source;
    try {
      const result = await componentRequest("studio.component_export", {components, report:mass, svg:plain.svg});
      if (ticket !== scopeRequest) return;
      inventory = result.report;
      if (result.svg) {
        const currentBox = new DOMParser().parseFromString(plain.viewportSvg, "image/svg+xml")
          .documentElement.getAttribute("viewBox");
        const svg = new DOMParser().parseFromString(result.svg, "image/svg+xml").documentElement;
        svg.setAttribute("viewBox", currentBox);
        subset = {svg:result.svg, viewportSvg:svg.outerHTML};
      }
      componentScope.status(subset ? null : "componentExport.noGeometry");
    } catch (error) {
      if (ticket !== scopeRequest) return;
      onCoreError(error);
      componentScope.status("componentExport.noGeometry");
    }
    syncSize();
  }
  saveBom.addEventListener("click", () => {
    if (inventory?.inventory.length) {
      download(massCsv(inventory, []), "text/csv;charset=utf-8", "bikecraft-components.csv");
    }
  });

  function outputSize() {
    const {viewport, ratio} = source;
    const w = width.valueAsNumber;
    const h = Math.round(w * (scope.value === "whole" ? ratio : viewport.height / viewport.width));
    return {width_px:w, height_px:h};
  }

  function syncSize() {
    const {width_px:w, height_px:h} = outputSize();
    const fits = width.validity.valid && h >= 1 && h <= 6000 && w * h <= 20_000_000;
    dimensions.textContent = fits ? w + " × " + h + " px" : text("export.sizeLimit");
    const selected = componentScope.components();
    const available = selected === undefined || Boolean(subset);
    save.disabled = pending || !fits || !available;
    saveSvg.disabled = pending || !available;
    saveDxf.disabled = pending || !available;
    saveBom.disabled = pending || !inventory?.inventory.length;
    componentScope.setPending(pending);
  }

  // The chosen standard dimensions are an explicit part of every export (#139).
  const drawingFile = () => componentScope.components() !== undefined
    ? subset : standards.checked ? source.standard : source.plain;
  function syncStandards() {
    const {codes, excluded} = source.standards;
    const selected = componentScope.components() !== undefined;
    standards.disabled = pending || selected || !codes.length;
    standards.closest("label").hidden = standardSummary.hidden = selected;
    const parts = [standards.checked && codes.length ? text("export.standardIncluded", {codes:codes.join(", ")})
      : text(codes.length ? "export.standardOff" : "export.standardNone")];
    if (standards.checked && excluded.length) parts.push(text("export.standardExcluded", {codes:excluded.join(", ")}));
    parts.push(text("export.editorOnly"));
    standardSummary.textContent = parts.join(" ");
  }
  standards.addEventListener("change", () => {
    status.textContent = dxfStatus.textContent = "";
    syncStandards();
  });

  entry.addEventListener("click", () => {
    source = current();
    standards.checked = source.standards.active && source.standards.codes.length > 0;
    componentScope.open(source);
    advanced.open = false;
    dxf.open = false;
    dxfStatus.textContent = "";
    scope.value = "whole";
    width.value = "1600";
    status.textContent = "";
    refreshScope();
    dialog.showModal();
  });
  $("#drawing-export-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    opening++;
    scopeRequest++;
    if (!entry.disabled && (document.activeElement === document.body || dialog.contains(document.activeElement))) {
      entry.focus();
    }
  });
  saveSvg.addEventListener("click", () => {
    download(drawingFile().svg, "image/svg+xml", "bikecraft-" + source.view + ".svg");
  });
  saveDxf.addEventListener("click", async () => {
    if (saveDxf.disabled) return;
    const ticket = opening;
    pending = true;
    syncSize();
    dxfStatus.textContent = text("export.dxfPending");
    try {
      const components = componentScope.components();
      const bytes = await makeDxf(!components && standards.checked ? source.standardDocument : source.document,
        source.view, components);
      if (dialog.open && ticket === opening) {
        download(bytes, "application/dxf", "bikecraft-" + source.view + ".dxf");
        dxfStatus.textContent = text("export.dxfReady");
      }
    } catch (error) {
      if (dialog.open && ticket === opening) dxfStatus.textContent = error.message;
      onCoreError(error);
    } finally {
      pending = false;
      syncSize();
      if (dialog.open && ticket === opening && document.activeElement === document.body) saveDxf.focus();
    }
  });
  form.addEventListener("input", () => {
    status.textContent = "";
    syncSize();
  });
  scope.addEventListener("change", () => {
    width.value = scope.value === "whole" ? 1600 : source.viewport.width;
    syncSize();
  });
  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (save.disabled) return;
    const ticket = opening;
    const {width_px, height_px} = outputSize();
    const size = scope.value === "whole" ? {kind:"width", width_px}
      : {kind:"viewport", width_px, height_px};
    const type = format.value;
    const file = drawingFile();
    pending = true;
    form.setAttribute("aria-busy", "true");
    for (const control of [scope, format, width, save, saveDxf, standards]) control.disabled = true;
    status.textContent = text("export.imagePending");
    try {
      const bytes = await makeRaster(size.kind === "viewport" ? file.viewportSvg : file.svg, {format:type, size});
      if (dialog.open && ticket === opening) {
        download(bytes, imageTypes[type], "bikecraft-" + source.view + "." + type);
        status.textContent = text("export.imageReady");
      }
    } catch (error) {
      if (dialog.open && ticket === opening) status.textContent = error.message;
      onCoreError(error);
    } finally {
      pending = false;
      form.removeAttribute("aria-busy");
      for (const control of [scope, format, width]) control.disabled = false;
      syncStandards();
      syncSize();
      if (dialog.open && ticket === opening && document.activeElement === document.body) save.focus();
    }
  });

  return {setReady(ready) { entry.disabled = !ready; }};
}
