import {circle, horizontal as h, vertical as v} from "./mounted-geometry.js";

// Side elevation, tyre/rim section and hub section use the same datums on either axle.
const parts = [
  circle(70, 76, 53) + circle(70, 76, 47),
  circle(70, 76, 47) + circle(70, 76, 43),
  circle(70, 76, 6) + circle(70, 76, 2),
  "M151 85 C123 39 144 23 166 23 C190 23 204 48 181 85 L175 83 C194 42 182 30 166 30 C148 30 138 43 157 83 Z",
  "M145 81 H155 L157 89 H176 L178 81 H188 L183 104 L167 121 L150 104 Z M154 95 L158 103 L167 112 L177 103 L179 95 Z",
  "M215 74 H225 V67 H231 V60 H238 V68 H266 V60 H273 V67 H280 V74 H288 V81 H280 V88 H273 V95 H266 V87 H238 V95 H231 V88 H225 V81 H215 Z",
];
function wheel(side, mounted) {
  const id = key => mounted ? `wheel-${side}-${key}_mm` : `field-${side}_${key}`;
  const fields = [
    v(id(mounted ? "rim_bsd" : "bsd"), 29, 123, 66),
    v(id("tire_height"), 23, 81, 136, 55),
  ];
  if (mounted || side === "rear") fields.push(h(id("tire_width"), 140, 192, 12));
  if (mounted) fields.push(
    v(id("tire_bsd"), 29, 123, 17),
    h(id("rim_internal_width"), 155, 178, 73, 166, 69),
    h(id("rim_width"), 145, 188, 132),
    v(id("rim_depth"), 81, 121, 201),
    h(id("hub_old"), 225, 280, 114),
    v(id("hub_diameter"), 68, 87, 254),
    v(id("axle_diameter"), 74, 81, 292, 58),
  );
  return {mount: mounted ? `[data-wheel-details="${side}"]` : `#frame-wheel-${side}`,
    description: "wheel." + side, parts,
    guides: "M70 29 H16 M70 123 H16 M140 41 V10 M192 41 V10 M225 82 V118 M280 82 V118", fields};
}
const sides = ["front", "rear"];
export const wheels = {
  id: "panel-wheels", copy: "mounted.wheels", icon: "wheel",
  layout: sides.map(side => {
    const row = key => `label:has(> #wheel-${side}-${key}_mm)`;
    return {mount: `[data-wheel-details="${side}"]`, rows: {
      primary: ["rim_bsd", "tire_height", "tire_width"].map(row),
      advanced: [...["tire_bsd", "rim_internal_width", "rim_width", "rim_depth", "hub_old", "hub_diameter", "axle_diameter"].map(row),
        `[data-wheel-details="${side}"] > label`],
    }};
  }),
  diagrams: sides.flatMap(side => [wheel(side, true), wheel(side, false)]),
};
