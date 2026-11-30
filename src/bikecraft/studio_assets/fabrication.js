// One workshop destination for the outputs a builder takes to fabrication.
// Each choice opens the dialog that already owns that output, with the active
// drawing view unchanged, and focus comes back to the launcher when it closes.
import {bindMessage} from "./i18n.js";

export function bindFabrication({dialog, entries, exportSheetLink}) {
  const $ = id => document.getElementById(id);
  const choices = [...dialog.querySelectorAll("[data-fabrication-target]")];
  const target = button => $(button.dataset.fabricationTarget);
  const status = dialog.querySelector("#fabrication-unavailable");
  let launcher;

  function sync() {
    for (const button of choices) button.disabled = target(button).disabled;
    const ready = choices.some(button => !button.disabled);
    for (const entry of entries) entry.disabled = !ready;
    const missing = choices.filter(button => button.disabled).length;
    if (missing && ready) bindMessage(status, "fabrication.unavailable");
    else bindMessage(status);
  }
  const observer = new MutationObserver(sync);
  for (const button of choices) observer.observe(target(button), {attributes: true, attributeFilter: ["disabled"]});
  sync();

  // A target dialog returns focus to its own launcher when that is visible;
  // otherwise (a closed palette, a dismissed popover) the hub launcher gets it.
  function returnFocus(opened, origin) {
    if (!opened || opened.localName !== "dialog") return;
    opened.addEventListener("close", () => setTimeout(() => {
      const active = document.activeElement;
      if ((!active || active === document.body) && origin?.isConnected && !origin.disabled) origin.focus();
    }), {once: true});
  }

  function openTarget(button) {
    const entry = target(button);
    if (entry.disabled) return;
    const origin = launcher;
    dialog.close();
    entry.click();
    const opened = document.getElementById(entry.getAttribute("aria-controls")) ??
      [...document.querySelectorAll("dialog[open]")].at(-1);
    switch (button.id) {
      case "fabrication-construction": {
        const section = $("construction-export");
        section.open = true;
        section.querySelector("summary").focus();
        break;
      }
      case "fabrication-miter": {
        const format = $("miter-format");
        if (format.value !== "pdf") {
          format.value = "pdf";
          format.dispatchEvent(new Event("change", {bubbles: true}));
        }
        break;
      }
    }
    returnFocus(opened, origin);
  }

  for (const button of choices) button.addEventListener("click", () => openTarget(button));
  for (const entry of entries) {
    entry.addEventListener("click", () => {
      if (entry.disabled) return;
      launcher = entry.closest("[popover]") ? document.getElementById("view-more") : entry;
      sync();
      dialog.showModal();
    });
  }
  $("fabrication-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    const active = document.activeElement;
    if (dialog.open || !launcher) return;
    if (!active || active === document.body || dialog.contains(active)) launcher.focus();
  });

  // The export dialog names the scaled sheet as a real command: it closes the
  // export dialog and opens the sheet for the same rendered view.
  exportSheetLink.addEventListener("click", () => {
    const sheet = $("open-sheet");
    if (sheet.disabled) return;
    const exportDialog = exportSheetLink.closest("dialog");
    exportDialog.close();
    sheet.click();
    returnFocus($("sheet-dialog"), $("open-drawing-export"));
  });
  const syncLink = () => { exportSheetLink.disabled = $("open-sheet").disabled; };
  new MutationObserver(syncLink).observe($("open-sheet"), {attributes: true, attributeFilter: ["disabled"]});
  syncLink();

  return {
    open(origin) {
      launcher = origin;
      sync();
      dialog.showModal();
    },
  };
}
