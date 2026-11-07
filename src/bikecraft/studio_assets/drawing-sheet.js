const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

export function bindDrawingSheet({entry, dialog, render, download, onCoreError}) {
  const $ = selector => dialog.querySelector(selector);
  const form = $("#sheet-form");
  const status = $("#sheet-status");
  const output = $("#sheet-result");
  const preview = $("#sheet-preview");
  const calculate = $("#sheet-calculate");
  const save = $("#sheet-download");
  const advanced = $("#sheet-advanced");
  let ticket = 0;
  let pending = false;
  let sheet;

  function invalidate() {
    ticket++;
    sheet = undefined;
    output.hidden = true;
    preview.replaceChildren();
    status.textContent = pending ? "Impostazioni cambiate. Ricalcola la tavola." : "";
    save.disabled = true;
  }

  entry.addEventListener("click", () => {
    invalidate();
    advanced.open = false;
    dialog.showModal();
  });
  $("#sheet-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    invalidate();
    entry.focus();
  });
  form.addEventListener("input", invalidate);

  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (pending) return;
    invalidate();
    const request = ticket;
    const scale = $("#sheet-scale").valueAsNumber;
    const settings = {
      paper: $("#sheet-paper").value,
      orientation: $("#sheet-orientation").value,
      scale: Number.isFinite(scale) ? scale : null,
      units: $("#sheet-units").value,
      title: $("#sheet-title").value,
      subtitle: $("#sheet-subtitle").value,
      grid: $("#sheet-grid").checked,
    };
    pending = true;
    calculate.disabled = true;
    status.textContent = "Preparazione della tavola…";
    try {
      const result = await render(settings);
      if (!dialog.open || request !== ticket) return;
      sheet = result;
      const data = result.sheet;
      const [w, h] = data.page_mm.map(number.format);
      $("#sheet-measures").textContent = `${data.paper} ${data.orientation} · ${w} × ${h} mm · Scala 1:${data.scale} · Quote in ${data.units === "in" ? "pollici" : "mm"}`;
      const missing = data.omitted_annotations.length;
      status.textContent = missing
        ? `Tavola pronta. Annotazioni senza misura: ${missing}.`
        : "Tavola pronta. Stampa a dimensioni effettive e misura il riferimento da 50 mm.";
      preview.innerHTML = result.svg; // The shared renderer escapes project and title text.
      output.hidden = false;
      save.disabled = false;
      $("#sheet-result-title").focus();
    } catch (error) {
      if (!dialog.open || request !== ticket) return;
      status.textContent = error.message;
      onCoreError(error);
    } finally {
      pending = false;
      calculate.disabled = false;
      if (!sheet && dialog.open && document.activeElement === document.body) calculate.focus();
    }
  });

  save.addEventListener("click", () => {
    if (sheet) download(sheet.svg, "image/svg+xml", `tavola-${sheet.sheet.view}.svg`);
  });
  return {setReady(ready) { entry.disabled = !ready; }};
}
