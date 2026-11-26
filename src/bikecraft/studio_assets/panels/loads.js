import {bindMessage} from "../i18n.js";

const groups = ["bike", "rider", "cargo", "combined"];
const resultKeys = [...groups.map(group => "mass.group." + group), "mass.frontReaction", "mass.rearReaction"];

// Stable output nodes keep focus and diagram associations when the mass report is recalculated.
export const loads = {
  id: "panel-mass", copy: "panel.mass", icon: "mass", format: "wide",
  prepare() {
    const list = document.getElementById("mass-load-results");
    for (const key of resultKeys) {
      const term = document.createElement("dt");
      const label = document.createElement("label");
      const value = document.createElement("output");
      value.id = "load-" + key.split(".").at(-1);
      value.tabIndex = -1;
      value.setAttribute("aria-live", "off");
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
  }, {
    mount: "#mass-center-fields", scope: "#mass-editor", description: "mass.center",
    // Side elevation and rear view. Both use the bottom bracket as their origin.
    parts: [
      "M68 45 L76 42 L102 107 L94 111 Z", "M94 103 L163 51 L168 58 L102 113 Z",
      "M106 110 a8 8 0 1 1 -16 0 a8 8 0 1 1 16 0 Z M101 110 a3 3 0 1 0 -6 0 a3 3 0 1 0 6 0 Z",
      "M126 67 a5 5 0 1 1 -10 0 a5 5 0 1 1 10 0 Z",
      "M223 51 H231 V105 H223 Z", "M214 104 H241 V113 H214 Z",
      "M252 67 a5 5 0 1 1 -10 0 a5 5 0 1 1 10 0 Z",
    ],
    guides: "M98 111 V135 M121 67 V135 M56 67 H122 M56 110 H98 M227 107 V129 M247 67 V129 M121 54 V80 M108 67 H134 M235 67 H261",
    fields: [
      ["mass-center-x", "M98 131 H121 M98 127 v8 M121 127 v8", 110, 131],
      ["mass-center-y", "M227 129 H247 M227 125 v8 M247 125 v8", 237, 130],
      ["mass-center-z", "M55 67 V110 M51 67 h8 M51 110 h8", 55, 88],
      ["mass-center-uncertainty-x", "M121 49 H134 M121 45 v8 M134 45 v8", 143, 43],
      ["mass-center-uncertainty-y", "M247 48 H261 M247 44 v8 M261 44 v8", 269, 40],
      ["mass-center-uncertainty-z", "M144 54 V67 M140 54 h8 M140 67 h8", 157, 65],
    ],
  }],
};
