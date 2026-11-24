export const stem = {
  id: "panel-stem", copy: "mounted.stem", icon: "stem",
  layout: [
    {mount: "#front-end-stem", rows: {advanced: [
      "label:has(> #front-end-stem_steerer_clamp_diameter_mm)",
      "label:has(> #front-end-stem_bar_clamp_diameter_mm)", "#front-end-stem > .component-notes",
    ]}},
  ],
  components: [
    ["stem", ["stem_length_mm", "stem_angle_deg", "stem_clamp_height_mm", "stem_steerer_clamp_diameter_mm", "stem_bar_clamp_diameter_mm"]],
  ],
  diagrams: [
    {
      mount: "#front-end-stem", description: "diagram.stem",
      parts: [
        "M80 65 L91 59 L100 65 L181 39 Q197 32 205 46 Q214 66 194 72 L106 92 L100 101 L90 103 Z M196 53 a8 8 0 1 1 -16 0 a8 8 0 1 1 16 0 Z",
        "M81 64 l8 -3 l14 39 l-8 3 Z",
      ],
      guides: "M91 81 H180 M89 77 L75 34 M187 54 L180 17",
      fields: [
        ["front-end-stem_length_mm", "M78 37 L177 10 M77 33 l2 8 M176 6 l2 8", 128, 24],
        ["front-end-stem_angle_deg", "M141 81 A50 50 0 0 0 139 68", 150, 81],
        ["front-end-stem_clamp_height_mm", "M70 69 l10 29 M66 71 l8 -3 M76 100 l8 -3", 67, 84],
        ["front-end-stem_steerer_clamp_diameter_mm", "M89 108 l16 -6 M88 104 l2 8 M104 98 l2 8", 103, 118],
        ["front-end-stem_bar_clamp_diameter_mm", "M181 55 h13 l20 18", 223, 77],
      ],
    },
  ],
};
