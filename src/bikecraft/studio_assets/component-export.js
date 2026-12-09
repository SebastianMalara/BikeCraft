import {bindMessage, text} from "./i18n.js";

const groups = {
  frame: ["frame"],
  wheels: ["front_wheel", "rear_wheel"],
  front: ["fork", "headset", "spacers", "stem", "handlebar", "seatpost", "saddle"],
  drive: ["crankset", "cassette", "front_derailleur", "rear_derailleur", "pedals", "chain", "front_brake", "rear_brake"],
  accessories: ["accessory_mounts", "fender_set", "frame_pump", "rear_rack", "cables", "cargo"],
};

export function bindComponentScope(dialog, shared, onChange) {
  const panel = dialog.querySelector("[data-component-export]");
  const only = panel.querySelector("[data-export-only]");
  const fieldset = panel.querySelector("[data-export-parts]");
  const list = panel.querySelector(".drawing-part-groups");
  const status = fieldset.querySelector("[role=status]");
  const components = () => !panel.hidden && only.checked
    ? [...list.querySelectorAll("input:checked")].map(input => input.value) : undefined;

  function sync() {
    fieldset.hidden = !only.checked;
    bindMessage(status, only.checked && !components()?.length ? "componentExport.empty" : null);
  }

  panel.addEventListener("input", event => {
    shared.only = only.checked;
    if (event.target !== only) shared.chosen = new Set(components());
    sync();
    onChange();
  });

  function choice(key, id) {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.value = id;
    input.checked = shared.chosen.has(id);
    const label = document.createElement("label");
    label.append(input, document.createTextNode(text(key)));
    bindMessage(label, key);
    return label;
  }

  return {
    components,
    setPending(pending) { only.disabled = fieldset.disabled = pending; },
    status: key => bindMessage(status, key),
    open(source) {
      panel.hidden = !source.document.assembly_version;
      only.checked = shared.only;
      list.replaceChildren();
      if (panel.hidden) return;
      const available = new Set(source.mass?.inventory.map(row => row.id));
      if (available.has("pedal_left") || available.has("pedal_right")) available.add("pedals");
      if ([...available].some(id => id.startsWith("cable_")) || source.svg?.includes("data-cable-guide")) available.add("cables");
      if (source.svg?.includes('data-drivetrain-part="chain_route"')) available.add("chain");
      if (source.svg?.includes("data-cargo=")) available.add("cargo");
      for (const [group, ids] of Object.entries(groups)) {
        const shown = ids.filter(id => available.has(id));
        if (!shown.length) continue;
        const set = document.createElement("fieldset");
        const legend = document.createElement("legend");
        bindMessage(legend, "drawingLayers.group." + group);
        set.append(legend);
        if (shown.length > 1) set.append(choice("componentExport.all", "group:" + group));
        for (const id of shown) {
          const key = ["pedals", "chain", "cables", "cargo"].includes(id)
            ? "drawingLayers.part." + id : "mass.part." + id;
          set.append(choice(key, id));
        }
        list.append(set);
      }
      sync();
    },
  };
}
