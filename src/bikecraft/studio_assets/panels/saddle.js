import {horizontal as h, vertical as v} from "./mounted-geometry.js";

export const saddle = {
  id: "panel-seating", copy: "mounted.saddle", icon: "saddle", format: "wide",
  layout: [{mount: "#seating-details", rows: {advanced: [
    "#seating-details > p[data-l10n='equipment.seatingIntro']", "#seating-fit-reference",
    ".seating-metrics", "#seating-saddle > p",
  ]}}],
  diagrams: [{
    mount: "#seating-saddle", description: "mounted.saddle",
    parts: [
      "M30 51 Q39 39 58 46 Q90 60 131 53 L162 49 Q178 47 176 54 Q174 63 156 64 L107 68 Q73 74 44 63 Q33 60 30 51 Z",
      "M48 63 L57 65 Q65 85 82 85 H109 Q123 85 149 64 L157 63 Q127 92 112 92 H80 Q61 91 48 63 Z",
      "M82 84 H109 V94 H100 L109 125 L99 128 L88 95 H81 Z",
      "M203 83 Q193 59 214 45 Q229 38 248 54 Q261 65 282 65 Q294 66 292 74 Q291 81 274 80 Q254 79 239 91 Q214 111 203 83 Z",
    ],
    guides: "M30 48 V26 M176 49 V26 M91 89 V116 M105 65 V116 M203 42 H253",
    fields: [
      h("seating-saddle_fore_aft_mm", 91, 105, 116, 82, 118),
      ["seating-saddle_tilt_deg", "M121 54 H176 M123 54 L165 48 M150 50 Q152 53 151 55", 146, 39],
      h("seating-saddle_length_mm", 30, 176, 22),
      v("seating-saddle_width_mm", 44, 97, 248, 109),
      v("seating-saddle_thickness_mm", 50, 63, 182, 45),
      v("seating-rail_to_top_mm", 55, 88, 20),
    ],
  }, {
    mount: "#seating-position-target", description: "equipment.fullExtension",
    parts: ["M103 115 L135 51 L145 53 L113 119 Z", "M117 49 Q126 41 143 44 L168 47 Q180 44 183 50 Q167 60 138 56 Z"],
    guides: "M108 119 H216 M148 49 H216 M148 49 V131",
    fields: [
      ["seating-position-height", "M96 114 L136 45 M92 112 l8 4 M132 43 l8 4", 110, 79],
      h("seating-position-x", 108, 148, 131), v("seating-position-z", 49, 119, 216),
    ],
  }, {
    mount: "#seating-reference-details", description: "equipment.saddleReference",
    parts: ["M55 78 Q67 59 97 67 Q129 77 152 71 Q184 65 223 68 Q239 72 222 79 L157 87 Q93 99 55 78 Z"],
    guides: "M151 72 V32 H193 M151 72 H193 V32",
    fields: [h("seating-saddle_reference_offset_x_mm", 151, 193, 25), v("seating-saddle_reference_offset_z_mm", 32, 72, 207)],
  }, {
    mount: "#seating-independent-details", description: "seat.independentTitle",
    parts: ["M65 118 L102 49 L112 53 L76 122 Z", "M90 44 Q95 37 107 42 L133 45 Q145 44 149 48 Q143 56 103 53 Z",
      "M69 119 a6 6 0 1 0 12 0 a6 6 0 1 0 -12 0 Z"],
    guides: "M75 119 H217 M75 119 L103 99 H215 M190 119 L215 99 V49 H107",
    fields: [h("seating-fit-x", 75, 190, 134),
      ["seating-fit-y", "M190 119 l25 -20 M187 116 l6 6 M212 96 l6 6", 210, 122],
      v("seating-fit-z", 49, 99, 231)],
  }],
};
