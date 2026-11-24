const widthMark = '#drawing[data-projection="cockpit"] [data-view-part="dimensions"] text:first-of-type';
export const handlebar = {
  id: "panel-cockpit", copy: "panel.cockpit", icon: "cockpit",
  layout: [
    {mount: "#front-end-handlebar", rows: {advanced: [
      "label:has(> #front-end-handlebar_clamp_diameter_mm)",
    ]}},
    {mount: "#front-end-stem", rows: {advanced: [
      "label:has(> #front-end-stem_steerer_clamp_diameter_mm)",
      "label:has(> #front-end-stem_bar_clamp_diameter_mm)",
    ]}},
  ],
  components: [
    ["handlebar", ["handlebar_width_mm", "handlebar_sweep_deg", "handlebar_rise_mm", "drop_width_mm", "drop_reach_mm", "drop_depth_mm", "drop_flare_deg", "drop_tail_mm", "handlebar_clamp_diameter_mm"]],
    ["stem", ["stem_length_mm", "stem_angle_deg", "stem_clamp_height_mm", "stem_steerer_clamp_diameter_mm", "stem_bar_clamp_diameter_mm"]],
    ["headset", ["upper_headset_stack_mm", "spacer_stack_mm"]],
    ["fork", ["steerer_diameter_mm", "fork_blade_diameter_mm", "fork_hub_old_mm"]],
  ],
  diagrams: [
    {
      mount: "#front-end-handlebar", variant: "flat", description: "diagram.flat",
      outline: "M32 72 L79 60 Q87 58 99 58 H151 Q163 58 171 60 L218 72 M226 114 L242 114 L255 102 L283 102",
      guides: "M32 38 V82 M218 38 V82 M169 58 H218 M226 114 H289",
      fields: [
        ["front-end-handlebar_width_mm", "A", "M32 37 H218 M32 33 v8 M218 33 v8", 125, 37, widthMark],
        ["front-end-handlebar_sweep_deg", "B", "M195 58 A24 24 0 0 1 194 66", 203, 54],
        ["front-end-handlebar_rise_mm", "C", "M288 102 v12 M284 102 h8 M284 114 h8", 287, 87],
        ["front-end-handlebar_clamp_diameter_mm", "D", "M125 51 v14 M120 51 h10 M120 65 h10", 125, 81],
      ],
    }, {
      mount: "#front-end-handlebar", variant: "drop", description: "diagram.drop",
      outline: "M28 66 Q32 49 45 49 H139 Q152 49 156 66 L165 95 M28 66 L19 95 M202 49 H236 C272 49 273 100 247 103 H217",
      guides: "M45 30 V51 M139 30 V51 M202 35 V52 M261 37 V73 M213 103 H282",
      fields: [
        ["front-end-drop_width_mm", "A", "M45 28 H139 M45 24 v8 M139 24 v8", 92, 28, widthMark],
        ["front-end-drop_reach_mm", "B", "M202 33 H261 M202 29 v8 M261 29 v8", 234, 33],
        ["front-end-drop_depth_mm", "C", "M282 49 V103 M278 49 h8 M278 103 h8", 282, 76],
        ["front-end-handlebar_clamp_diameter_mm", "D", "M92 43 v12 M88 43 h8 M88 55 h8", 92, 68],
        ["front-end-drop_flare_deg", "E", "M156 65 V98 M156 85 Q160 86 162 84", 149, 104],
        ["front-end-drop_tail_mm", "F", "M217 118 H247 M217 114 v8 M247 114 v8", 233, 118],
      ],
    }, {
      mount: "#front-end-stem", description: "diagram.stem",
      outline: "M94 91 L85 67 L184 41 Q198 40 200 51 Q201 62 191 64 Z M83 63 L95 99 M180 55 a7 7 0 1 0 14 0 a7 7 0 1 0 -14 0",
      guides: "M91 81 H180 M89 77 L75 34 M187 54 L180 17",
      fields: [
        ["front-end-stem_length_mm", "G", "M78 37 L177 10 M77 33 l2 8 M176 6 l2 8", 128, 24],
        ["front-end-stem_angle_deg", "H", "M141 81 A50 50 0 0 0 139 68", 150, 81],
        ["front-end-stem_clamp_height_mm", "I", "M70 69 l10 29 M66 71 l8 -3 M76 100 l8 -3", 67, 84],
        ["front-end-stem_steerer_clamp_diameter_mm", "J", "M89 108 l16 -6 M88 104 l2 8 M104 98 l2 8", 103, 118],
        ["front-end-stem_bar_clamp_diameter_mm", "K", "M181 55 h13 l20 18", 223, 77],
      ],
    }, {
      mount: "#front-end-headset", description: "diagram.headset",
      outline: "M130 29 h31 v79 h-31 Z M118 64 h55 v10 h-55 Z M122 48 h47 v14 h-47 Z M113 78 h63 l5 40 h-62 Z",
      fields: [
        ["front-end-upper_headset_stack_mm", "L", "M189 64 v10 M185 64 h8 M185 74 h8", 202, 69],
        ["front-end-spacer_stack_mm", "M", "M99 48 v14 M95 48 h8 M95 62 h8", 87, 55],
      ],
    }, {
      mount: "#front-end-fork", description: "diagram.fork",
      outline: "M140 24 v33 M152 24 v33 M116 119 L126 63 Q146 45 166 63 L176 119",
      fields: [
        ["front-end-steerer_diameter_mm", "N", "M140 18 h12 M140 14 v8 M152 14 v8", 170, 19],
        ["front-end-fork_blade_diameter_mm", "O", "M111 95 l15 3 M112 91 l-2 8 M127 94 l-2 8", 95, 94],
        ["front-end-fork_hub_old_mm", "P", "M116 130 h60 M116 126 v8 M176 126 v8", 146, 130],
      ],
    }, {
      mount: "#fork-dimensions", description: "diagram.forkSide",
      outline: "M120 22 L133 48 L143 64 Q153 97 176 117",
      guides: "M120 22 L161 125 M133 48 H110 M176 117 H118",
      fields: [
        ["field-fork_length", "Q", "M119 56 L158 124 M115 58 l8 -4 M154 126 l8 -4", 133, 91],
        ["field-fork_offset", "R", "M158 124 L176 117 M157 120 l3 8 M175 113 l3 8", 181, 130],
        ["field-lower_headset_stack", "S", "M143 43 l6 12 M139 45 l8 -4 M145 57 l8 -4", 162, 48],
      ],
    },
    {
      mount: "#hand-contact", description: "diagram.contact",
      outline: "M57 94 L124 64 Q144 55 178 58 L219 64",
      guides: "M167 58 V101 H240 M167 58 H240 V101",
      fields: [
        ["front-end-hand_offset_x_mm", "T", "M167 116 H240 M167 112 v8 M240 112 v8", 205, 116],
        ["front-end-hand_offset_z_mm", "U", "M254 58 V101 M250 58 h8 M250 101 h8", 254, 78],
      ],
    }, {
      mount: "#fork-axle-fit", description: "diagram.fork",
      outline: "M110 18 L139 88 Q147 105 161 94 Q170 86 163 73 L138 16 M141 83 a8 8 0 1 0 16 0 a8 8 0 1 0 -16 0",
      fields: [
        ["front-end-fork_axle_diameter_mm", "V", "M141 83 h16 l22 17", 190, 104],
      ],
    }, {
      mount: "#fork-suspension-measures", description: "diagram.forkSide",
      outline: "M106 25 l15 -4 l12 44 l-15 4 Z M113 66 l24 -7 l20 68 l-24 7 Z",
      fields: [
        ["front-end-fork-travel_mm", "W", "M154 18 l25 89 M150 19 l8 -2 M175 108 l8 -2", 175, 64],
        ["front-end-fork-compression_mm", "X", "M93 28 l11 40 M89 29 l8 -2 M100 69 l8 -2", 92, 50],
      ],
    },
  ],
};
