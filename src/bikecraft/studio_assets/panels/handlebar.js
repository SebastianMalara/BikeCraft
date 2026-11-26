const widthMark = '#drawing[data-projection="cockpit"] [data-view-part="dimensions"] text:first-of-type';
export const handlebar = {
  id: "panel-cockpit", copy: "mounted.handlebar", icon: "cockpit", format: "wide",
  layout: [
    {mount: "#front-end-handlebar", before: "#hand-contact", rows: {advanced: [
      "label:has(> #front-end-handlebar_clamp_diameter_mm)", "#front-end-handlebar > .component-notes",
    ]}},
  ],
  components: [
    ["handlebar", ["handlebar_width_mm", "handlebar_sweep_deg", "handlebar_rise_mm", "drop_width_mm", "drop_reach_mm", "drop_depth_mm", "drop_flare_deg", "drop_tail_mm", "handlebar_clamp_diameter_mm"]],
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
    },
    {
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
    },
  ],
};
