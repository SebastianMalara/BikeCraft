const widthMark = '#drawing[data-projection="cockpit"] [data-view-part="dimensions"] text:first-of-type';
export const handlebar = {
  id: "panel-cockpit", copy: "panel.cockpit", icon: "cockpit",
  layout: [
    {mount: "#front-end-handlebar", before: "#hand-contact", rows: {advanced: [
      "label:has(> #front-end-handlebar_clamp_diameter_mm)", "#front-end-handlebar > .component-notes",
    ]}},
    {mount: "#front-end-stem", rows: {advanced: [
      "label:has(> #front-end-stem_steerer_clamp_diameter_mm)",
      "label:has(> #front-end-stem_bar_clamp_diameter_mm)", "#front-end-stem > .component-notes",
    ]}},
    {mount: "#front-end-headset", rows: {advanced: ["#front-end-headset > .component-notes"]}},
    {mount: "#front-end-fork", rows: {advanced: ["#front-end-fork > .component-notes"]}},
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
      parts: [
        "M28 66 L76 52 Q84 49 99 49 L150 49 Q165 49 174 52 L222 66 L218 78 L170 65 Q163 63 151 63 H99 Q89 63 82 65 L32 78 Z",
        "M26 66 L66 54 L70 68 L30 80 Z",
        "M184 55 L224 67 L220 80 L180 68 Z",
        "M114 49 Q115 46 119 46 H132 Q136 46 137 49 V63 Q135 66 132 66 H118 Q114 66 114 63 Z",
        "M226 110 H240 L253 98 H282 V106 H257 L244 118 H226 Z",
      ],
      guides: "M32 38 V82 M218 38 V82 M169 58 H218 M226 114 H289",
      fields: [
        ["front-end-handlebar_width_mm", "M32 37 H218 M32 33 v8 M218 33 v8", 125, 37, widthMark],
        ["front-end-handlebar_sweep_deg", "M195 58 A24 24 0 0 1 194 66", 203, 54],
        ["front-end-handlebar_rise_mm", "M288 102 v12 M284 102 h8 M284 114 h8", 287, 87],
        ["front-end-handlebar_clamp_diameter_mm", "M125 51 v14 M120 51 h10 M120 65 h10", 125, 81],
      ],
    }, {
      mount: "#front-end-handlebar", variant: "drop", description: "diagram.drop",
      parts: [
        "M14 94 L22 64 Q27 43 43 43 H140 Q157 43 162 63 L171 95 L160 98 L151 68 Q148 56 139 56 H47 Q37 56 34 68 L25 98 Z",
        "M81 43 Q81 40 85 40 H99 Q103 40 103 44 V56 Q103 59 98 59 H86 Q81 59 81 56 Z",
        "M201 43 H235 C278 43 280 104 250 109 L216 109 V98 H244 C264 98 265 55 236 55 H201 Z",
      ],
      guides: "M45 30 V51 M139 30 V51 M202 35 V52 M261 37 V73 M213 103 H282",
      fields: [
        ["front-end-drop_width_mm", "M45 28 H139 M45 24 v8 M139 24 v8", 92, 28, widthMark],
        ["front-end-drop_reach_mm", "M202 33 H261 M202 29 v8 M261 29 v8", 234, 33],
        ["front-end-drop_depth_mm", "M282 49 V103 M278 49 h8 M278 103 h8", 282, 76],
        ["front-end-handlebar_clamp_diameter_mm", "M92 43 v12 M88 43 h8 M88 55 h8", 92, 68],
        ["front-end-drop_flare_deg", "M156 65 V98 M156 85 Q160 86 162 84", 149, 104],
        ["front-end-drop_tail_mm", "M217 118 H247 M217 114 v8 M247 114 v8", 233, 118],
      ],
    }, {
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
    }, {
      mount: "#front-end-headset", description: "diagram.headset",
      parts: [
        "M135 20 H155 V105 H135 Z",
        "M124 46 H167 V61 H124 Z",
        "M118 63 H173 L177 73 H115 Z",
        "M113 77 H176 L184 121 H118 Z",
      ],
      fields: [
        ["front-end-upper_headset_stack_mm", "M189 64 v10 M185 64 h8 M185 74 h8", 202, 69],
        ["front-end-spacer_stack_mm", "M99 48 v14 M95 48 h8 M95 62 h8", 87, 55],
      ],
    }, {
      mount: "#front-end-fork", description: "diagram.fork",
      parts: [
        "M140 20 H152 V58 H140 Z",
        "M117 116 L120 70 Q121 61 130 56 L141 50 H152 L166 56 Q173 60 174 70 L179 117 L172 122 L162 75 Q147 61 132 75 L122 122 Z",
        "M122 117 a4 4 0 1 1 -8 0 a4 4 0 1 1 8 0 Z",
        "M180 117 a4 4 0 1 1 -8 0 a4 4 0 1 1 8 0 Z",
      ],
      fields: [
        ["front-end-steerer_diameter_mm", "M140 18 h12 M140 14 v8 M152 14 v8", 170, 19],
        ["front-end-fork_blade_diameter_mm", "M111 95 l15 3 M112 91 l-2 8 M127 94 l-2 8", 95, 94],
        ["front-end-fork_hub_old_mm", "M116 130 h60 M116 126 v8 M176 126 v8", 146, 130],
      ],
    }, {
      mount: "#fork-dimensions", description: "diagram.forkSide",
      parts: [
        "M115 23 L124 19 L139 49 L128 54 Z",
        "M127 48 Q133 43 140 45 L148 61 Q154 91 179 113 Q184 119 177 123 L171 123 Q146 106 136 77 Z M179 117 a3 3 0 1 1 -6 0 a3 3 0 1 1 6 0 Z",
      ],
      guides: "M120 22 L161 125 M133 48 H110 M176 117 H118",
      fields: [
        ["field-fork_length", "M119 56 L158 124 M115 58 l8 -4 M154 126 l8 -4", 133, 91],
        ["field-fork_offset", "M158 124 L176 117 M157 120 l3 8 M175 113 l3 8", 181, 130],
        ["field-lower_headset_stack", "M143 43 l6 12 M139 45 l8 -4 M145 57 l8 -4", 162, 48],
      ],
    },
    {
      mount: "#hand-contact", description: "diagram.contact",
      parts: [
        "M53 88 L121 56 Q144 45 178 51 L221 58 L218 71 L177 65 Q146 61 127 71 L59 101 Z",
        "M169 49 L202 54 L200 69 L167 64 Z",
      ],
      guides: "M167 58 V101 H240 M167 58 H240 V101",
      fields: [
        ["front-end-hand_offset_x_mm", "M167 116 H240 M167 112 v8 M240 112 v8", 205, 116],
        ["front-end-hand_offset_z_mm", "M254 58 V101 M250 58 h8 M250 101 h8", 254, 78],
      ],
    }, {
      mount: "#fork-axle-fit", description: "diagram.fork",
      parts: [
        "M107 20 L137 13 L167 72 Q177 93 162 103 Q145 114 133 91 Z M157 83 a8 8 0 1 1 -16 0 a8 8 0 1 1 16 0 Z",
      ],
      fields: [
        ["front-end-fork_axle_diameter_mm", "M141 83 h16 l22 17", 190, 104],
      ],
    }, {
      mount: "#fork-suspension-measures", description: "diagram.forkSide",
      parts: [
        "M104 22 L120 18 L137 67 L121 73 Z",
        "M112 64 L139 56 L160 126 Q160 133 152 135 L137 139 Q131 140 129 133 Z M150 125 a4 4 0 1 1 -8 0 a4 4 0 1 1 8 0 Z",
        "M111 63 L139 55 L142 64 L114 73 Z",
      ],
      fields: [
        ["front-end-fork-travel_mm", "M154 18 l25 89 M150 19 l8 -2 M175 108 l8 -2", 175, 64],
        ["front-end-fork-compression_mm", "M93 28 l11 40 M89 29 l8 -2 M100 69 l8 -2", 92, 50],
      ],
    },
  ],
};
