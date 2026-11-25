import {bindAriaLabel, bindMessage, text} from "./i18n.js";
import {topologyPresets, topologyPresetPayload} from "./topology-presets.js";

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
  return JSON.stringify(canonical(current ?? {})) === JSON.stringify(canonical(target ?? {}));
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
    for (const preset of topologyPresets(document)) {
      const card = cards.get(preset.id);
      card.preset = preset;
      const same = sameTopology(actual, preset.topology);
      card.apply.disabled = !ready || busy || !preset.available || same;
      card.apply.setAttribute("aria-pressed", String(same));
      card.reason.hidden = preset.available && !same;
      if (preset.available && !same) bindMessage(card.reason, undefined);
      else if (same && preset.available) bindMessage(card.reason, "topology.preset.current");
      else bindMessage(card.reason, "topology.preset.reason", () => ({reason:preset.blockers.map(reason => text(reason.messageKey, {
        ...reason.values, tube:reason.values.tubeKey ? text(reason.values.tubeKey) : reason.values.tube,
      })).join(" ")}));
    }
  }

  for (const preset of topologyPresets(current())) {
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
        const payload = topologyPresetPayload(snapshot, preset.id);
        if (sameTopology((snapshot.frame ?? snapshot).geometry.topology, payload.changes.topology)) {
          bindMessage(status, "topology.preset.current");
          return;
        }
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
