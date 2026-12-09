import {bindComponentScope} from "./component-export.js";
import {bindDrawingView} from "./drawing-view.js";
import {bindMessage, fileName, number, plural, text} from "./i18n.js";
import {imageTypes} from "./drawing-export.js";

const maxPages = 20;
const viewNames = {side:"common.side", top:"common.rearPlan", seat_plan:"common.seatPlan", cockpit:"common.cockpitPlan"};
// The file keeps the view apart in the interface language, e.g. sheet-side.pdf.
const sheetFile = (sheet, extension) => {
  const view = sheet.result.sheet.view;
  return fileName("file.sheetName", {view:viewNames[view] ? text(viewNames[view]) : view}, extension);
};

function withoutLegacyDrop(svg) {
  const parsed = new DOMParser().parseFromString(svg, "image/svg+xml");
  const legacy = parsed.querySelector('[data-view-part="dimensions"]');
  if (!legacy || parsed.querySelector("parsererror")) return svg;
  legacy.remove();
  return new XMLSerializer().serializeToString(parsed.documentElement);
}

export function bindDrawingSheet({entry, dialog, current, render, makePdf, makeBatch, makeRaster, download, defaults, onCoreError, componentSelection}) {
  const $ = selector => dialog.querySelector(selector);
  const form = $("#sheet-form");
  const status = $("#sheet-status");
  const output = $("#sheet-result");
  const preview = $("#sheet-preview");
  const previewView = bindDrawingView(preview);
  const calculate = $("#sheet-calculate");
  const save = $("#sheet-download");
  const savePdf = $("#sheet-download-pdf");
  const advanced = $("#sheet-advanced");
  const image = $("#sheet-image");
  const imageFormat = $("#sheet-image-format");
  const imageDpi = $("#sheet-image-dpi");
  const imageSize = $("#sheet-image-size");
  const imageStatus = $("#sheet-image-status");
  const saveImage = $("#sheet-image-save");
  const batch = $("#sheet-pdf-batch");
  const files = $("#sheet-pdf-files");
  const folder = $("#sheet-batch-folder");
  const batchOptions = $("#sheet-batch-options");
  const batchFormat = $("#sheet-batch-format");
  const saveZip = $("#sheet-batch-download");
  const addCurrent = $("#sheet-pdf-add-current");
  const saveBatch = $("#sheet-pdf-download-batch");
  const pdfStatus = $("#sheet-pdf-status");
  const pageList = $("#sheet-pdf-pages");
  const standards = $("#sheet-standard");
  const standardSummary = $("#sheet-standard-summary");
  const pages = [];
  let ticket = 0;
  let opening = 0;
  let pending = false;
  let sheet;
  let appliedDefaults;
  const componentScope = bindComponentScope(dialog, componentSelection, () => {
    syncStandards();
    invalidate();
  });

  function settings() {
    const scale = $("#sheet-scale").valueAsNumber;
    return {
      paper: $("#sheet-paper").value,
      orientation: $("#sheet-orientation").value,
      scale: Number.isFinite(scale) ? scale : null,
      units: $("#sheet-units").value,
      title: $("#sheet-title").value,
      subtitle: $("#sheet-subtitle").value,
      grid: $("#sheet-grid").checked,
      font: $("#sheet-font").value,
      language: $("#sheet-language").value,
    };
  }

  function syncImage() {
    const valid = imageDpi.validity.valid;
    if (sheet && valid) {
      const [w, h] = sheet.result.sheet.page_mm.map(mm => Math.round(mm * imageDpi.valueAsNumber / 25.4));
      imageSize.textContent = w + " × " + h + " px";
    } else {
      imageSize.textContent = valid ? "" : text("sheet.dpiLimit");
    }
    saveImage.disabled = pending || !sheet || !valid;
    imageFormat.disabled = pending;
    imageDpi.disabled = pending;
  }

  function sync() {
    syncImage();
    calculate.disabled = pending || componentScope.components()?.length === 0;
    componentScope.setPending(pending);
    save.disabled = !sheet;
    savePdf.disabled = pending || !sheet;
    addCurrent.disabled = pending || !sheet || pages.length >= maxPages;
    files.disabled = pending || pages.length >= maxPages;
    folder.disabled = files.disabled;
    saveBatch.disabled = pending || !pages.length;
    saveZip.disabled = saveBatch.disabled;
    batchFormat.disabled = pending;
    for (const button of pageList.querySelectorAll("button")) {
      button.disabled = pending || button.dataset.unavailable === "true";
    }
    const batchSummary = $("#sheet-pdf-summary");
    batchSummary.removeAttribute("data-l10n");
    batchSummary.textContent = pages.length
      ? plural("sheet.collection", pages.length) : text("sheet.batch");
  }

  function invalidate() {
    ticket++;
    sheet = undefined;
    output.hidden = true;
    preview.replaceChildren();
    imageStatus.textContent = "";
    status.textContent = pending ? text("sheet.changed") : "";
    sync();
  }

  function refreshPages(focusIndex, action) {
    pageList.replaceChildren();
    pages.forEach(({label, result}, index) => {
      const row = document.createElement("li");
      const heading = document.createElement("span");
      heading.textContent = `${label} · ${text(viewNames[result.sheet.view])} · ${result.sheet.paper} · 1:${result.sheet.scale}`;
      const buttons = document.createElement("div");
      buttons.className = "actions";
      for (const [name, copy, unavailable] of [
        ["up", "sheet.moveUp", index === 0], ["down", "sheet.moveDown", index === pages.length-1], ["remove", "sheet.remove", false],
      ]) {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = text(copy);
        button.setAttribute("aria-label", text("sheet.pageAction", {action:text(copy), index:index+1}));
        button.dataset.action = name;
        button.dataset.unavailable = String(unavailable);
        button.addEventListener("click", () => {
          const [item] = pages.splice(index, 1);
          const next = name === "remove" ? Math.min(index, pages.length-1)
            : index + (name === "up" ? -1 : 1);
          if (name !== "remove") pages.splice(next, 0, item);
          pdfStatus.textContent = name === "remove" ? text("sheet.removed") : text("sheet.reordered");
          refreshPages(next, name);
        });
        buttons.append(button);
      }
      row.append(heading, buttons);
      pageList.append(row);
    });
    sync();
    if (focusIndex !== undefined) {
      const row = pageList.children[focusIndex];
      (row?.querySelector(`button[data-action="${action}"]:not(:disabled)`)
        ?? row?.querySelector("button:not(:disabled)") ?? files).focus();
    }
  }

  function startWork() {
    pending = true;
    sync();
    return opening;
  }

  function finishWork() {
    pending = false;
    sync();
  }

  function active(session) {
    return dialog.open && session === opening;
  }

  function applyDefaults() {
    const preferred = defaults();
    const sheetFields = ["paper", "orientation", "units", "font", "language"];
    if (!appliedDefaults || [...sheetFields, "sheet_grid", "dpi"].some(key => preferred[key] !== appliedDefaults[key])) {
      for (const key of sheetFields) {
        $("#sheet-" + key).value = preferred[key];
      }
      $("#sheet-grid").checked = preferred.sheet_grid;
      imageDpi.value = preferred.dpi;
    }
    appliedDefaults = preferred;
  }

  // The chosen standard dimensions travel as annotations of a document copy (#139).
  function syncStandards() {
    const {codes, excluded} = current().standards;
    const selected = componentScope.components() !== undefined;
    standards.disabled = selected || !codes.length;
    standards.closest("label").hidden = standardSummary.hidden = selected;
    const parts = [standards.checked && codes.length ? text("export.standardIncluded", {codes:codes.join(", ")})
      : text(codes.length ? "export.standardOff" : "export.standardNone")];
    if (standards.checked && excluded.length) parts.push(text("export.standardExcluded", {codes:excluded.join(", ")}));
    standardSummary.textContent = parts.join(" ");
  }
  standards.addEventListener("change", syncStandards);

  entry.addEventListener("click", () => {
    applyDefaults();
    const view = current().view;
    bindMessage($("#sheet-view-name"), "sheet.viewName", () => ({view:viewNames[view] ? text(viewNames[view]) : view}));
    const source = current();
    componentScope.open(source);
    const chosen = source.standards;
    standards.checked = chosen.active && chosen.codes.length > 0;
    syncStandards();
    invalidate();
    advanced.open = false;
    image.open = false;
    batch.open = false;
    batchOptions.open = false;
    pdfStatus.textContent = "";
    refreshPages();
    dialog.showModal();
  });
  $("#sheet-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    opening++;
    invalidate();
    if (!entry.disabled && (document.activeElement === document.body || dialog.contains(document.activeElement))) {
      entry.focus();
    }
  });
  form.addEventListener("input", invalidate);

  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (calculate.disabled) return;
    invalidate();
    const request = ticket;
    const options = settings();
    const source = current();
    const components = componentScope.components();
    const includeStandards = !components && standards.checked;
    const session = startWork();
    status.textContent = text("sheet.preparing");
    try {
      const owned = includeStandards && source.standards.codes.includes("BBD");
      const result = await render(includeStandards ? source.standards.document : source.document, source.view, options, components);
      // As on screen, the standard BB drop replaces the drawing's own BB reading.
      if (owned) result.svg = withoutLegacyDrop(result.svg);
      if (!active(session) || request !== ticket) return;
      sheet = {label:options.title.trim() || source.name, result};
      const data = result.sheet;
      const [width, height] = data.page_mm.map(value => number(value));
      const orientation = data.orientation === "verticale" ? "preferences.portrait" : "preferences.landscape";
      $("#sheet-measures").textContent = text("sheet.measures", {
        paper:data.paper, orientation:text(orientation),
        width, height, scale:data.scale, units:data.units === "in" ? text("sheet.inches") : "mm",
      });
      const missing = data.omitted_annotations.length;
      status.textContent = missing
        ? text("sheet.missing", {count:missing})
        : text("sheet.ready");
      preview.innerHTML = result.svg; // The shared renderer escapes project and title text.
      output.hidden = false;
      previewView.render("sheet", true);
      $("#sheet-result-title").focus();
    } catch (error) {
      if (!active(session) || request !== ticket) return;
      status.textContent = error.message;
      onCoreError(error);
    } finally {
      finishWork();
      if (!sheet && active(session) && document.activeElement === document.body) calculate.focus();
    }
  });

  save.addEventListener("click", () => {
    if (sheet) download(sheet.result.svg, "image/svg+xml", sheetFile(sheet, "svg"));
  });

  image.addEventListener("input", () => {
    imageStatus.textContent = "";
    syncImage();
  });
  saveImage.addEventListener("click", async () => {
    if (saveImage.disabled) return;
    const {svg, sheet:{page_mm, view}} = sheet.result;
    const format = imageFormat.value;
    const dpi = imageDpi.valueAsNumber;
    const request = ticket;
    const session = startWork();
    imageStatus.textContent = text("export.imagePending");
    try {
      const bytes = await makeRaster(svg, {format, size:{kind:"paper", dpi, page_mm}});
      if (!active(session) || ticket !== request) return;
      download(bytes, imageTypes[format], sheetFile(sheet, format));
      imageStatus.textContent = text("sheet.imageReady");
    } catch (error) {
      if (!active(session) || ticket !== request) return;
      imageStatus.textContent = error.message;
      onCoreError(error);
    } finally {
      finishWork();
      if (active(session) && ticket === request && document.activeElement === document.body) saveImage.focus();
    }
  });

  async function exportPdf(selection, filename, trigger) {
    if (pending || !selection.length) return;
    const session = startWork();
    pdfStatus.textContent = text("sheet.preparingPdf");
    try {
      const bytes = await makePdf(selection.map(({result}) => ({
        svg:result.svg, page_mm:result.sheet.page_mm,
      })));
      if (!active(session)) return;
      download(bytes, "application/pdf", filename);
      pdfStatus.textContent = plural("sheet.pdfReady", selection.length);
    } catch (error) {
      if (!active(session)) return;
      pdfStatus.textContent = error.message;
      onCoreError(error);
    } finally {
      finishWork();
      if (active(session) && document.activeElement === document.body) trigger.focus();
    }
  }

  savePdf.addEventListener("click", () => {
    if (sheet) exportPdf([sheet], sheetFile(sheet, "pdf"), savePdf);
  });
  saveBatch.addEventListener("click", () => exportPdf([...pages], fileName("file.sheetBatch", {}, "pdf"), saveBatch));
  addCurrent.addEventListener("click", () => {
    if (!sheet || pending || pages.length >= maxPages) return;
    pages.push(sheet);
    refreshPages();
    pdfStatus.textContent = text("sheet.currentAdded");
  });
  saveZip.addEventListener("click", async () => {
    if (saveZip.disabled) return;
    const format = batchFormat.value;
    const entries = pages.map(({label, result:{svg, sheet}}) => ({label:label.replace(/\.json$/i,""), svg, sheet}));
    const session = startWork();
    pdfStatus.textContent = text("sheet.preparingZip");
    try {
      const bytes = await makeBatch(entries, format);
      if (!active(session)) return;
      download(bytes, "application/zip", fileName("file.sheetBatch", {}, "zip"));
      pdfStatus.textContent = plural("sheet.zipReady", entries.length);
    } catch (error) {
      if (!active(session)) return;
      pdfStatus.textContent = error.message;
      onCoreError(error);
    } finally {
      finishWork();
      if (active(session) && document.activeElement === document.body) saveZip.focus();
    }
  });

  async function importFiles(selected, trigger) {
    if (pending || !form.reportValidity()) return;
    if (!selected.length) {
      pdfStatus.textContent = text("sheet.noProjects");
      return;
    }
    if (pages.length + selected.length > maxPages) {
      pdfStatus.textContent = text("sheet.pageLimit", {count:maxPages});
      return;
    }
    const options = settings();
    const view = $("#sheet-pdf-view").value;
    const session = startWork();
    const imported = [];
    let activeFile;
    try {
      for (const file of selected) {
        activeFile = file.name;
        pdfStatus.textContent = text("sheet.preparingFile", {filename:activeFile});
        if (file.size > 512_000) throw new Error(text("project.tooLarge"));
        let document;
        try {
          document = JSON.parse(await file.text());
        } catch {
          throw new Error(text("sheet.unreadable"));
        }
        if (!active(session)) return;
        imported.push({label:file.name, result:await render(document, view, options)});
        if (!active(session)) return;
      }
      pages.push(...imported);
      refreshPages();
      pdfStatus.textContent = plural("sheet.imported", imported.length);
    } catch (error) {
      if (!active(session)) return;
      pdfStatus.textContent = activeFile + " · " + error.message;
      onCoreError(error);
    } finally {
      finishWork();
      if (active(session) && document.activeElement === document.body) trigger.focus();
    }
  }

  files.addEventListener("change", () => {
    const selected = [...files.files];
    files.value = "";
    importFiles(selected, files);
  });
  folder.addEventListener("change", () => {
    const selected = [...folder.files].filter(file => /\.json$/i.test(file.name)
      && file.webkitRelativePath.split("/").length === 2);
    selected.sort((a,b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase(), "en")
      || a.name.localeCompare(b.name, "en"));
    folder.value = "";
    importFiles(selected, folder);
  });

  function validateTemplate(data) {
    const choices = ["paper", "orientation", "units", "font", "language"];
    const textFields = ["title", "subtitle"];
    const keys = [...choices, ...textFields, "scale", "grid"];
    if (!data || typeof data !== "object" || Array.isArray(data) ||
        Object.keys(data).length !== keys.length || !keys.every(key => Object.hasOwn(data, key)) ||
        choices.some(key => ![...$("#sheet-" + key).options].some(option => option.value === data[key])) ||
        textFields.some(key => typeof data[key] !== "string" || [...data[key]].length > 72 || /[\u0000-\u001f\u007f-\u009f]/u.test(data[key])) ||
        (data.scale !== null && (!Number.isInteger(data.scale) || data.scale < 1 || data.scale > 200)) ||
        typeof data.grid !== "boolean") {
      throw new Error(text("sheet.invalidTemplate"));
    }
  }

  function snapshot() {
    applyDefaults();
    if (!$("#sheet-scale").validity.valid) throw new Error(text("sheet.invalidScale"));
    const data = settings();
    validateTemplate(data);
    return data;
  }

  function restore(data) {
    validateTemplate(data);
    applyDefaults();
    for (const [key, value] of Object.entries(data)) {
      const field = $("#sheet-" + key);
      if (key === "grid") field.checked = value;
      else field.value = value ?? "";
    }
    invalidate();
  }

  return {snapshot, restore, setReady(ready) { entry.disabled = !ready; }};
}
