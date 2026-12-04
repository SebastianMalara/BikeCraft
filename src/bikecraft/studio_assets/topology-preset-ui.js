import {bindAriaLabel, bindMessage, text} from "./i18n.js";
import {topologyChoices} from "./topology-presets.js";

// Compare the schema's defaulted topology without equating omitted material with a different topology.
export function sameTopology(current, target) {
  const canonical = value => {
    if (Array.isArray(value)) return value.map(canonical);
    if (!value || typeof value !== "object") return value;
    return Object.fromEntries(Object.keys(value).sort().filter(key => {
      const item = value[key];
      return item !== null && item !== undefined && item !== false
        && !(Array.isArray(item) && item.length === 0);
    }).map(key => [key, canonical(value[key])]));
  };
  const expanded = value => value?.step_through
    ? {...value, step_through:{spacing_diameters:1.5, head_offset_mm:0, seat_offset_mm:0, ...value.step_through}}
    : value ?? {};
  return JSON.stringify(canonical(expanded(current))) === JSON.stringify(canonical(expanded(target)));
}

export function bindTopologyPresets({root, current, commit}) {
  const heading = document.createElement("h3");
  heading.id = "topology-presets-heading";
  bindMessage(heading, "topology.preset.group");
  const grid = document.createElement("div");
  grid.className = "topology-presets";
  const status = document.createElement("p");
  status.id = "topology-preset-status";
  status.setAttribute("role", "status");
  root.append(heading, grid, status);
  let ready = false;
  let busy = false;
  const cards = new Map();

  function sync() {
    const document = current();
    const actual = (document?.frame ?? document)?.geometry?.topology;
    for (const preset of topologyChoices()) {
      const card = cards.get(preset.id);
      card.preset = preset;
      const frame = document?.frame ?? document;
      const ordinary = !frame?.special_frame && !frame?.geometry?.longtail && !frame?.geometry?.front_cargo;
      const same = ordinary && sameTopology(actual, preset.topology);
      card.apply.disabled = !ready || busy || same;
      card.apply.setAttribute("aria-pressed", String(same));
      card.reason.hidden = !same;
      bindMessage(card.reason, same ? "topology.preset.current" : undefined);
    }
  }

  for (const preset of topologyChoices()) {
    const section = document.createElement("section");
    section.className = "topology-preset";
    const actions = document.createElement("div");
    actions.className = "topology-preset-actions";
    const apply = document.createElement("button");
    apply.type = "button";
    apply.dataset.topologyPreset = preset.id;
    bindMessage(apply, preset.labelKey);
    bindAriaLabel(apply, preset.applyKey);
    const info = document.createElement("button");
    info.type = "button";
    info.className = "topology-preset-info";
    info.dataset.topologyInfo = preset.id;
    info.textContent = "i";
    bindAriaLabel(info, "topology.preset.info", () => ({name:text(preset.labelKey)}));
    const description = document.createElement("p");
    description.id = "topology-preset-description-" + preset.id;
    description.hidden = true;
    description.className = "topology-preset-description";
    bindMessage(description, preset.descriptionKey);
    const reason = document.createElement("p");
    reason.id = "topology-preset-reason-" + preset.id;
    reason.className = "topology-preset-reason";
    apply.setAttribute("aria-describedby", description.id + " " + reason.id);
    info.setAttribute("aria-controls", description.id);
    info.setAttribute("aria-expanded", "false");
    let pinned = false;
    info.setAttribute("aria-pressed", "false");
    const reveal = value => {
      description.hidden = !value;
      info.setAttribute("aria-expanded", String(value));
    };
    section.addEventListener("pointerenter", event => { if (event.pointerType !== "touch") reveal(true); });
    section.addEventListener("pointerleave", () => { if (!pinned && !section.contains(document.activeElement)) reveal(false); });
    section.addEventListener("focusin", () => reveal(true));
    section.addEventListener("focusout", event => { if (!pinned && !section.contains(event.relatedTarget)) reveal(false); });
    info.addEventListener("click", () => { pinned = !pinned; info.setAttribute("aria-pressed", String(pinned)); reveal(pinned); });
    section.addEventListener("keydown", event => {
      if (event.key === "Escape" && !description.hidden) {
        pinned = false;
        info.setAttribute("aria-pressed", "false");
        reveal(false);
        event.preventDefault(); // First Escape dismisses the explanation, leaving the palette open.
      }
    });
    apply.addEventListener("click", async () => {
      if (!ready || busy) return;
      const hadFocus = document.activeElement === apply;
      const snapshot = current();
      try {
        const payload = {family:"ordinary", variant:preset.id};
        busy = true;
        sync();
        const applied = await commit(payload, snapshot, error => {
          if (error.messageKey) bindMessage(status, error.messageKey, error.values);
          else bindMessage(status, "topology.preset.reason", {reason:error.message});
        });
        if (applied) bindMessage(status, "topology.preset.applied");
      } catch (error) {
        if (error.messageKey) bindMessage(status, error.messageKey, error.values);
        else bindMessage(status, "topology.preset.reason", {reason:error.message});
      } finally {
        busy = false;
        sync();
        if (hadFocus && (document.activeElement === document.body || document.activeElement === apply)) {
          (apply.disabled ? info : apply).focus();
        }
      }
    });
    actions.append(apply, info);
    section.append(actions, description, reason);
    grid.append(section);
    cards.set(preset.id, {apply, info, reason, preset});
  }
  return {sync, setReady(value) { ready = value; sync(); }};
}

const typeFields = {
  topology:"frame.graphChanges", rear_triangle:"frame.stayChanges", tube_overrides:"frame.bendChanges",
  constraints:"frame.lockChanges", drawing_annotations:"drawing.annotations", appearance:"appearance.title",
  tandem_variant:"bikeWizard.use.tandem",
  front_cargo:"cargo.preset", special_frame:"special.catalog.title", longtail:"bikeWizard.use.longtail",
  seat_sleeve:"sleeve.group", seat_sleeve_lower:"sleeve.group", wheels:"frame.wheelParts",
  front_end:"frame.frontParts", seating:"panel.seating", drivetrain:"panel.drivetrain", brakes:"frame.brakeParts",
  rider:"panel.rider", accessories:"attachment.heading", fenders:"fender.title", pump:"pump.title",
  rack:"rack.title", cables:"cables.routing.title", cargo:"cargo.heading", mass_properties:"panel.mass",
  component_presets:"inspector.library",
};

export function confirmFrameType(plan, {family, variant}) {
  const dialog = document.createElement("dialog");
  dialog.id = "frame-type-confirm";
  dialog.setAttribute("aria-labelledby","frame-type-title");
  const heading = document.createElement("h2");
  heading.id = "frame-type-title";
  const preset = topologyChoices().find(entry => entry.id === variant);
  const familyKey = {long_john:"cargo.family.long_john",wheel_deck:"cargo.family.wheel_deck",longtail:"bikeWizard.use.longtail",tandem:"bikeWizard.use.tandem"}[family];
  const name = [familyKey && text(familyKey),text(preset.labelKey)].filter(Boolean).join(" · ");
  heading.textContent = text("frame.typeChange",{name});
  dialog.append(heading);
  function group(label, keys) {
    if (!keys.length) return;
    const title = document.createElement("strong");
    title.textContent = text(label);
    const p = document.createElement("p");
    p.textContent = [...new Set(keys.map(key => text(typeFields[key] ?? "geometry.field."+key)))].join(" · ");
    dialog.append(title,p);
  }
  group("frame.typeReset",plan.reset);
  const keep = document.createElement("p");
  keep.textContent = text("frame.typeKeep");
  dialog.append(keep);
  group("frame.keptParts",plan.kept_components);
  const actions = document.createElement("form");
  actions.method = "dialog";
  actions.className = "actions";
  for (const [value,label] of [["cancel",text("common.cancel")],["apply",heading.textContent]]) {
    const button = document.createElement("button");
    button.value = value;
    button.autofocus = value === "cancel";
    button.textContent = label;
    actions.append(button);
  }
  dialog.append(actions);
  document.body.append(dialog);
  return new Promise(resolve => {
    dialog.addEventListener("close",() => {
      const accepted = dialog.returnValue === "apply";
      dialog.remove();
      resolve(accepted);
    },{once:true});
    dialog.showModal();
  });
}
