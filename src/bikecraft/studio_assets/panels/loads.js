import {bindMessage} from "../i18n.js";

const groups = ["bike", "rider", "cargo", "combined"];
const resultKeys = [...groups.map(group => "mass.group." + group), "mass.frontReaction", "mass.rearReaction"];

// Stable output nodes keep focus and diagram associations when the mass report is recalculated.
export const loads = {
  id: "panel-mass", copy: "panel.mass", icon: "mass",
  prepare() {
    const list = document.getElementById("mass-load-results");
    for (const key of resultKeys) {
      const term = document.createElement("dt");
      const label = document.createElement("label");
      const value = document.createElement("output");
      value.id = "load-" + key.split(".").at(-1);
      value.tabIndex = -1;
      label.htmlFor = value.id;
      bindMessage(label, key);
      term.append(label);
      const description = document.createElement("dd");
      description.append(value);
      list.append(term, description);
    }
  },
  layout: [{mount: "#mass-details", rows: {advanced: ["#mass-details > [data-l10n='mass.intro']", "#mass-rider-note"]}}],
  diagrams: [{
    mount: "#mass-panel", description: "equipmentDiagram.loads",
    parts: [
      "M76 105 a27 27 0 1 1 -54 0 a27 27 0 1 1 54 0 Z M70 105 a21 21 0 1 0 -42 0 a21 21 0 1 0 42 0 Z",
      "M281 105 a27 27 0 1 1 -54 0 a27 27 0 1 1 54 0 Z M275 105 a21 21 0 1 0 -42 0 a21 21 0 1 0 42 0 Z",
      "M46 103 L104 54 L109 60 L56 103 L135 111 L137 118 L47 109 Z",
      "M99 42 L107 39 L141 112 L134 118 Z",
      "M106 51 L216 40 L219 48 L109 59 Z",
      "M133 110 L220 53 L224 61 L138 119 Z",
      "M211 32 L220 29 L230 58 L222 62 Z",
      "M220 62 L227 59 Q237 88 257 103 L253 109 Q232 93 220 62 Z",
      "M151 68 a6 6 0 1 1 -12 0 a6 6 0 1 1 12 0 Z",
    ],
    guides: "M13 133 H292 M145 61 V130",
    fields: [
      ["load-combined", "M145 34 V60 M142 55 l3 6 l3 -6", 145, 28],
      ["load-frontReaction", "M254 134 V112 M250 118 l4 -7 l4 7", 276, 137],
      ["load-rearReaction", "M49 134 V112 M45 118 l4 -7 l4 7", 29, 137],
    ],
  }],
};
