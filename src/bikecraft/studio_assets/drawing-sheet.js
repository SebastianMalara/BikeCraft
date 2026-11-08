import {imageTypes} from "./drawing-export.js";

const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});
const maxPages = 20;
const viewNames = {side:"Laterale", top:"Pianta carro", cockpit:"Pianta cockpit"};

export function bindDrawingSheet({entry, dialog, current, render, makePdf, makeBatch, makeRaster, download, defaults, onCoreError}) {
  const $ = selector => dialog.querySelector(selector);
  const form = $("#sheet-form");
  const status = $("#sheet-status");
  const output = $("#sheet-result");
  const preview = $("#sheet-preview");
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
  const pages = [];
  let ticket = 0;
  let opening = 0;
  let pending = false;
  let sheet;
  let appliedDefaults;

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
      imageSize.textContent = valid ? "" : "Imposta una risoluzione da 72 a 300 dpi.";
    }
    saveImage.disabled = pending || !sheet || !valid;
    imageFormat.disabled = pending;
    imageDpi.disabled = pending;
  }

  function sync() {
    syncImage();
    calculate.disabled = pending;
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
    $("#sheet-pdf-summary").textContent = pages.length
      ? `Raccolta di tavole · ${pages.length} ${pages.length === 1 ? "pagina" : "pagine"}` : "Raccolta di tavole";
  }

  function invalidate() {
    ticket++;
    sheet = undefined;
    output.hidden = true;
    preview.replaceChildren();
    imageStatus.textContent = "";
    status.textContent = pending ? "Impostazioni cambiate. Ricalcola la tavola." : "";
    sync();
  }

  function refreshPages(focusIndex, action) {
    pageList.replaceChildren();
    pages.forEach(({label, result}, index) => {
      const row = document.createElement("li");
      const heading = document.createElement("span");
      heading.textContent = `${label} · ${viewNames[result.sheet.view]} · ${result.sheet.paper} · 1:${result.sheet.scale}`;
      const buttons = document.createElement("div");
      buttons.className = "actions";
      for (const [name, text, unavailable] of [
        ["up", "Sposta su", index === 0], ["down", "Sposta giù", index === pages.length-1], ["remove", "Rimuovi", false],
      ]) {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = text;
        button.setAttribute("aria-label", `${text} pagina ${index+1}`);
        button.dataset.action = name;
        button.dataset.unavailable = String(unavailable);
        button.addEventListener("click", () => {
          const [item] = pages.splice(index, 1);
          const next = name === "remove" ? Math.min(index, pages.length-1)
            : index + (name === "up" ? -1 : 1);
          if (name !== "remove") pages.splice(next, 0, item);
          pdfStatus.textContent = name === "remove" ? "Pagina rimossa." : "Ordine delle pagine aggiornato.";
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
    if (preferred !== appliedDefaults) {
      for (const key of ["paper", "orientation", "units", "font", "language"]) {
        $("#sheet-" + key).value = preferred[key];
      }
      $("#sheet-grid").checked = preferred.sheet_grid;
      imageDpi.value = preferred.dpi;
      appliedDefaults = preferred;
    }
  }

  entry.addEventListener("click", () => {
    applyDefaults();
    invalidate();
    advanced.open = false;
    image.open = false;
    batch.open = false;
    batchOptions.open = false;
    pdfStatus.textContent = "";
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
    if (pending) return;
    invalidate();
    const request = ticket;
    const options = settings();
    const source = current();
    const session = startWork();
    status.textContent = "Preparazione della tavola…";
    try {
      const result = await render(source.document, source.view, options);
      if (!active(session) || request !== ticket) return;
      sheet = {label:options.title.trim() || source.name, result};
      const data = result.sheet;
      const [w, h] = data.page_mm.map(number.format);
      $("#sheet-measures").textContent = `${data.paper} ${data.orientation} · ${w} × ${h} mm · Scala 1:${data.scale} · Quote in ${data.units === "in" ? "pollici" : "mm"}`;
      const missing = data.omitted_annotations.length;
      status.textContent = missing
        ? `Tavola pronta. Annotazioni senza misura: ${missing}.`
        : "Tavola pronta. Stampa a dimensioni effettive e misura il riferimento da 50 mm.";
      preview.innerHTML = result.svg; // The shared renderer escapes project and title text.
      output.hidden = false;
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
    if (sheet) download(sheet.result.svg, "image/svg+xml", `tavola-${sheet.result.sheet.view}.svg`);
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
    imageStatus.textContent = "Preparazione dell’immagine…";
    try {
      const bytes = await makeRaster(svg, {format, size:{kind:"paper", dpi, page_mm}});
      if (!active(session) || ticket !== request) return;
      download(bytes, imageTypes[format], "tavola-" + view + "." + format);
      imageStatus.textContent = "Immagine della tavola pronta.";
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
    pdfStatus.textContent = "Preparazione del PDF…";
    try {
      const bytes = await makePdf(selection.map(({result}) => ({
        svg:result.svg, page_mm:result.sheet.page_mm,
      })));
      if (!active(session)) return;
      download(bytes, "application/pdf", filename);
      pdfStatus.textContent = `PDF pronto · ${selection.length} ${selection.length === 1 ? "pagina" : "pagine"}.`;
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
    if (sheet) exportPdf([sheet], `tavola-${sheet.result.sheet.view}.pdf`, savePdf);
  });
  saveBatch.addEventListener("click", () => exportPdf([...pages], "tavole-bikecraft.pdf", saveBatch));
  addCurrent.addEventListener("click", () => {
    if (!sheet || pending || pages.length >= maxPages) return;
    pages.push(sheet);
    refreshPages();
    pdfStatus.textContent = "Tavola corrente aggiunta alla raccolta.";
  });
  saveZip.addEventListener("click", async () => {
    if (saveZip.disabled) return;
    const format = batchFormat.value;
    const entries = pages.map(({label, result:{svg, sheet}}) => ({label:label.replace(/\.json$/i,""), svg, sheet}));
    const session = startWork();
    pdfStatus.textContent = "Preparazione dell’archivio…";
    try {
      const bytes = await makeBatch(entries, format);
      if (!active(session)) return;
      download(bytes, "application/zip", "tavole-bikecraft.zip");
      pdfStatus.textContent = `Archivio pronto · ${entries.length} ${entries.length === 1 ? "tavola" : "tavole"}.`;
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
      pdfStatus.textContent = "La selezione non contiene progetti JSON.";
      return;
    }
    if (pages.length + selected.length > maxPages) {
      pdfStatus.textContent = `La raccolta può contenere fino a ${maxPages} tavole.`;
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
        pdfStatus.textContent = "Preparazione di " + activeFile + "…";
        if (file.size > 512_000) throw new Error("Il file supera 512 kB.");
        let document;
        try {
          document = JSON.parse(await file.text());
        } catch {
          throw new Error("Il file JSON non è leggibile.");
        }
        if (!active(session)) return;
        imported.push({label:file.name, result:await render(document, view, options)});
        if (!active(session)) return;
      }
      pages.push(...imported);
      refreshPages();
      pdfStatus.textContent = `${imported.length} ${imported.length === 1 ? "pagina aggiunta" : "pagine aggiunte"}.`;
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
    const text = ["title", "subtitle"];
    const keys = [...choices, ...text, "scale", "grid"];
    if (!data || typeof data !== "object" || Array.isArray(data) ||
        Object.keys(data).length !== keys.length || !keys.every(key => Object.hasOwn(data, key)) ||
        choices.some(key => ![...$("#sheet-" + key).options].some(option => option.value === data[key])) ||
        text.some(key => typeof data[key] !== "string" || [...data[key]].length > 72 || /[\u0000-\u001f\u007f-\u009f]/u.test(data[key])) ||
        (data.scale !== null && (!Number.isInteger(data.scale) || data.scale < 1 || data.scale > 200)) ||
        typeof data.grid !== "boolean") {
      throw new Error("Impostazioni del template di tavola non valide.");
    }
  }

  function snapshot() {
    applyDefaults();
    if (!$("#sheet-scale").validity.valid) throw new Error("Scegli una scala intera tra 1:1 e 1:200.");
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
