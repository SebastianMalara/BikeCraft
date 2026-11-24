import {bindAriaLabel, bindMessage, localizedOption, text} from "../i18n.js";

const svgNode = (tag, attributes = {}) => {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  return node;
};

export function measureField(grid, id, key, readOnly = true) {
  const label = document.createElement("label");
  bindMessage(label, key);
  const input = document.createElement("input");
  Object.assign(input, {id, type:"number", step:"any", readOnly});
  label.append(input);
  grid.append(label);
  return input;
}

// Move whole labelled rows so model bindings, validation and any lock buttons travel together.
function arrangeFields(panel) {
  for (const group of panel.layout ?? []) {
    const host = document.querySelector(group.mount ?? `#${panel.id} > .section-content`);
    for (const [tier, selectors] of Object.entries(group.rows)) {
      const grid = document.createElement("div");
      grid.className = "input-grid";
      for (const selector of selectors) grid.append(document.querySelector(selector));
      if (tier === "advanced") {
        const details = document.createElement("details");
        details.className = "advanced-controls";
        const summary = document.createElement("summary");
        bindMessage(summary, "diagram.advanced");
        details.append(summary, grid);
        host.insertBefore(details, group.before ? host.querySelector(group.before) : null);
      } else host.append(grid);
    }
  }
}

// Bind the original controls in place. Updates, locks, recovery and undo keep their native events.
export function mountDiagrams(panels, revealControl, drawing) {
  let focused, hovered;
  const entries = new Map();
  const diagrams = [];
  const scopes = new Set();
  const selectors = new Map();
  function selectDiagram(select, svg) {
    for (const item of selectors.get(select)) item.toggleAttribute("hidden", item !== svg);
    select.value = svg.id;
  }
  function highlight() {
    const active = hovered ?? focused;
    drawing.querySelectorAll(".panel-measure-active").forEach(node => node.classList.remove("panel-measure-active"));
    for (const [control, entry] of entries) {
      const selected = active === control;
      for (const mark of entry.marks) mark.classList.toggle("measure-active", selected);
      entry.row.classList.toggle("measure-active", selected);
      if (selected && entry.main) {
        document.querySelectorAll(entry.main).forEach(node => node.classList.add("panel-measure-active"));
      }
    }
  }
  function track(node, control) {
    for (const [event, channel, enter] of [
      ["focusin", "focus", true], ["focusout", "focus", false],
      ["pointerenter", "pointer", true], ["pointerleave", "pointer", false],
    ]) node.addEventListener(event, e => {
      if (!enter && node.contains(e.relatedTarget)) return;
      if (enter) {
        const mark = entries.get(control).marks[0];
        const svg = mark.ownerSVGElement;
        const select = svg.parentElement.querySelector(":scope > .diagram-selector select");
        if (select) selectDiagram(select, svg);
      }
      if (channel === "focus") {
        focused = enter ? control : undefined;
        if (enter) hovered = undefined;
      }
      else hovered = enter ? control : undefined;
      highlight();
    });
  }
  function decorate(control, main) {
    const label = control.labels[0];
    const caption = label.querySelector(":scope > span[data-l10n]");
    const row = control.closest(".geometry-field, .body-field") ?? label;
    const badge = document.createElement("span");
    badge.className = "measure-letter";
    badge.setAttribute("aria-hidden", "true");
    label.prepend(badge);
    const unit = document.createElement("span");
    unit.className = "measure-unit";
    unit.textContent = control.dataset.measureUnit ?? (control.id.endsWith("_fraction") ? "%" : /(_angle|_deg)$/.test(control.id) ? "°" : "mm");
    if (control.tagName !== "OUTPUT") control.after(unit);
    if (caption) {
      caption.classList.add("measure-caption");
      control.removeAttribute("aria-labelledby");
      bindAriaLabel(control, caption.dataset.l10n);
      bindMessage(caption, caption.dataset.l10n);
    }
    if (!caption && control.tagName !== "OUTPUT" && (row === label || row.classList.contains("body-field"))) {
      const key = label.dataset.l10n;
      bindAriaLabel(control, key);
      bindMessage(label, "diagram.label", () => ({label: text(key).replace(/\s*\((mm|°|%)\)\s*$/, "")}));
    }
    track(row, control);
    if (!row.contains(control)) track(control, control);
    const entry = {row, badge, caption, marks: [], main, name: () => control.dataset.measureLabel ?? caption?.dataset.l10n ?? control.getAttribute("data-l10n-aria-label") ?? label.dataset.l10n};
    entries.set(control, entry);
    return entry;
  }

  for (const panel of panels) {
    if (panel.diagrams?.length) document.getElementById(panel.id).classList.add("dimension-card");
    arrangeFields(panel);
    if (panel.diagrams) {
      for (const group of panel.letterGroups ?? ["#" + panel.id]) scopes.add(document.querySelector(group));
    }
    const select = panel.diagramSelector ? document.createElement("select") : null;
    if (select) selectors.set(select, []);
    for (const [index, spec] of (panel.diagrams ?? []).entries()) {
      const id = panel.id + "-diagram-" + index;
      const scope = spec.scope && document.querySelector(spec.scope);
      if (scope) scopes.add(scope);
      const svg = svgNode("svg", {id, viewBox: "0 0 306 152", role: "group",
        class: "component-diagram", "aria-labelledby": id + "-title", "aria-describedby": id + "-desc"});
      const title = svgNode("title", {id: id + "-title"});
      bindMessage(title, spec.description);
      const desc = svgNode("desc", {id: id + "-desc"});
      bindMessage(desc, "diagram.help");
      svg.append(title, desc);
      if (spec.guides) svg.append(svgNode("path", {class: "diagram-guides", d: spec.guides}));
      for (const part of spec.parts) svg.append(svgNode("path", {class: "diagram-part", d: part}));
      for (const [fieldId, path, x, y, main] of spec.fields) {
        const control = document.getElementById(fieldId);
        const entry = entries.get(control) ?? decorate(control, main);
        const mark = svgNode("g", {class: "diagram-measure", role: "button", tabindex: "0", "data-for": fieldId});
        const label = svgNode("text", {x, y, "text-anchor": "middle", dy: ".34em"});
        mark.append(svgNode("path", {d: path}), svgNode("circle", {cx: x, cy: y, r: 9}), label);
        track(mark, control);
        function activate() {
          if (spec.opener) document.querySelector(spec.opener).click();
          if (!scope || scope.open) revealControl(control, true);
        }
        mark.addEventListener("click", activate);
        mark.addEventListener("keydown", event => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            activate();
          }
        });
        svg.append(mark);
        entry.marks.push(mark);
      }
      const parent = document.querySelector(spec.mount);
      if (parent.matches("details")) parent.querySelector(":scope > summary").after(svg);
      else parent.prepend(svg);
      if (select) {
        selectors.get(select).push(svg);
        select.append(localizedOption(spec.description, svg.id));
      }
      diagrams.push({svg, spec});
    }
    if (select) {
      const figures = selectors.get(select);
      const label = document.createElement("label");
      label.className = "diagram-selector";
      bindMessage(label, "diagram.selector");
      label.append(select);
      figures[0].parentElement.prepend(label);
      select.addEventListener("input", event => event.stopPropagation());
      select.addEventListener("change", () => selectDiagram(select, document.getElementById(select.value)));
      selectDiagram(select, figures[0]);
    }
  }
  // Dialog variants can change without a project edit (e.g. a single mounting boss).
  for (const scope of scopes) {
    if (scope.tagName !== "DIALOG") continue;
    const observer = new MutationObserver(() => syncScope(scope));
    observer.observe(scope, {subtree: true, attributes: true, attributeFilter: ["disabled", "hidden", "open"]});
  }
  function syncDiagrams(kind) {
    for (const {svg, spec} of diagrams) {
      spec.update?.(svg);
      if (spec.variant) svg.toggleAttribute("hidden", spec.variant !== kind);
      for (const mark of svg.querySelectorAll("[data-for]")) {
        const control = document.getElementById(mark.dataset.for);
        mark.toggleAttribute("hidden", Boolean(control.disabled || control.closest("[hidden]")));
      }
    }
    // Number the available fields in reading order, including collapsed disclosures.
    // Hidden variants do not spend letters. Opening a disclosure never changes a reference.
    for (const scope of scopes) syncScope(scope);
    highlight();
  }
  function syncScope(scope) {
    let index = 0;
    for (const control of scope.querySelectorAll("input, output")) {
      const entry = entries.get(control);
      if (!entry) continue;
      const disabled = control.disabled || scope.open && control.matches(":disabled");
      const unavailable = Boolean(control.closest("[hidden]") || disabled);
      if (entry.badge.hidden !== Boolean(disabled)) entry.badge.hidden = Boolean(disabled);
      for (const mark of entry.marks) {
        if (mark.hasAttribute("hidden") !== unavailable) mark.toggleAttribute("hidden", unavailable);
      }
      if (unavailable) {
        if (entry.badge.textContent) entry.badge.textContent = "";
        continue;
      }
      let letter = "";
      for (let n = ++index; n; n = Math.floor((n - 1) / 26)) {
        letter = String.fromCharCode(65 + (n - 1) % 26) + letter;
      }
      const name = entry.name();
      if (entry.badge.textContent === letter && entry.lastName === name) continue;
      entry.badge.textContent = letter;
      entry.lastName = name;
      if (entry.caption && control.dataset.l10nAriaLabel !== name) {
        bindAriaLabel(control, name);
      }
      for (const mark of entry.marks) {
        mark.querySelector("text").textContent = letter;
        bindAriaLabel(mark, "diagram.measure", () => ({letter, label: text(name)}));
      }
    }
  }
  return syncDiagrams;
}


// Draft editors keep their own controls and transaction. Reuse the card renderer inside each
// disclosure and resync optional fields after the draft enables a section or changes its reference.
export function mountEditorDiagrams(groups, revealControl, drawing) {
  for (const group of groups) {
    const root = document.getElementById(group.id);
    const diagrams = group.diagrams.map(spec => ({...spec, mount:spec.mount ?? "#" + group.id,
      fields: spec.fields.map(([selector, ...geometry], index) => {
        const input = root.querySelector(selector);
        if (!input.id) input.id = group.id + "-measure-" + index;
        return [input.id, ...geometry];
      }),
    }));
    const update = mountDiagrams([{id:group.id, diagrams}], revealControl, drawing);
    const sync = () => {
      update();
      for (const svg of root.querySelectorAll(".component-diagram")) {
        svg.toggleAttribute("hidden", !svg.querySelector(".diagram-measure:not([hidden])"));
      }
    };
    const observer = new MutationObserver(changes => {
      if (changes.some(({target}) => target.matches("input, label, fieldset"))) sync();
    });
    observer.observe(root, {subtree:true, attributes:true, attributeFilter:["disabled", "hidden"]});
    root.closest("dialog").addEventListener("toggle", sync);
    root.addEventListener("change", sync);
    sync();
  }
}
