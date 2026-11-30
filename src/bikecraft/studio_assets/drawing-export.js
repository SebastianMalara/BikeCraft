import {text} from "./i18n.js";

export const imageTypes = {png:"image/png", jpg:"image/jpeg", bmp:"image/bmp"};

export function bindDrawingExport({entry, dialog, current, makeRaster, makeDxf, download, onCoreError}) {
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
    save.disabled = pending || !fits;
    saveDxf.disabled = pending;
  }

  // The chosen standard dimensions are an explicit part of every export (#139).
  const drawingFile = () => standards.checked ? source.standard : source.plain;
  function syncStandards() {
    const {codes, excluded} = source.standards;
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
    standards.disabled = !source.standards.codes.length;
    standards.checked = source.standards.active && source.standards.codes.length > 0;
    syncStandards();
    advanced.open = false;
    dxf.open = false;
    dxfStatus.textContent = "";
    scope.value = "whole";
    width.value = "1600";
    status.textContent = "";
    syncSize();
    dialog.showModal();
  });
  $("#drawing-export-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    opening++;
    if (!entry.disabled && (document.activeElement === document.body || dialog.contains(document.activeElement))) {
      entry.focus();
    }
  });
  $("#export-svg").addEventListener("click", () => {
    download(drawingFile().svg, "image/svg+xml", "bikecraft-" + source.view + ".svg");
  });
  saveDxf.addEventListener("click", async () => {
    if (pending) return;
    const ticket = opening;
    pending = true;
    syncSize();
    dxfStatus.textContent = text("export.dxfPending");
    try {
      const bytes = await makeDxf(standards.checked ? source.standardDocument : source.document, source.view);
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
    pending = true;
    form.setAttribute("aria-busy", "true");
    for (const control of [scope, format, width, save, saveDxf, standards]) control.disabled = true;
    status.textContent = text("export.imagePending");
    try {
      const file = drawingFile();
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
      standards.disabled = !source.standards.codes.length;
      syncSize();
      if (dialog.open && ticket === opening && document.activeElement === document.body) save.focus();
    }
  });

  return {setReady(ready) { entry.disabled = !ready; }};
}
