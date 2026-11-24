import {horizontal as h, vertical as v} from "./mounted-geometry.js";

export const seatpost = {
  id: "panel-seatpost", copy: "mounted.seatpost", icon: "seatpost",
  diagrams: [{
    mount: "#seating-post", description: "mounted.seatpost",
    parts: [
      "M116 85 H151 V139 H116 Z M125 85 H142 V137 H125 Z",
      "M128 42 L115 36 L108 34 V28 H135 L141 39 V120 H127 Z",
      "M103 24 H133 Q137 26 133 31 H103 Q99 28 103 24 Z",
      "M207 63 H227 V132 H207 Z M212 67 H222 V125 H212 Z",
      "M212 32 L202 28 V22 H222 V89 H212 Z",
      "M204 61 H230 V68 H204 Z",
    ],
    guides: "M104 30 H92 M115 85 H64 M126 120 H64 M104 28 V12 M134 41 V12 M212 22 H253 M212 62 H253",
    fields: [
      v("seating-exposed_length_mm", 31, 85, 94),
      h("seating-post_setback_mm", 107, 134, 13),
      v("seating-dropper_compression_mm", 24, 44, 240, 32),
      h("seating-post_diameter_mm", 127, 142, 70, 160),
      v("seating-dropper_travel_mm", 23, 61, 265),
      v("seating-insertion_mm", 85, 120, 94),
      v("seating-minimum_insertion_mm", 85, 104, 164),
      v("seating-free_insertion_depth_mm", 85, 138, 63),
    ],
  }],
};
