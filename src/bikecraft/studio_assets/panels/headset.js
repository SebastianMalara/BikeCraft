export const headset = {
  id: "panel-headset", copy: "mounted.headset", icon: "headset",
  layout: [
    {mount: "#front-end-headset", rows: {advanced: ["#front-end-headset > .component-notes"]}},
  ],
  components: [
    ["headset", ["upper_headset_stack_mm", "spacer_stack_mm"]],
  ],
  diagrams: [
    {
      mount: "#panel-headset > .section-content", description: "diagram.headset",
      parts: [
        "M135 20 H155 V105 H135 Z",
        "M124 46 H167 V61 H124 Z",
        "M118 63 H173 L177 73 H115 Z",
        "M113 77 H176 L184 121 H118 Z",
        "M118 122 H184 L180 130 H122 Z",
      ],
      fields: [
        ["front-end-upper_headset_stack_mm", "M189 64 v10 M185 64 h8 M185 74 h8", 202, 69],
        ["front-end-spacer_stack_mm", "M99 48 v14 M95 48 h8 M95 62 h8", 87, 55],
        ["field-lower_headset_stack", "M197 121 v9 M193 121 h8 M193 130 h8", 210, 125],
      ],
    },
  ],
};
