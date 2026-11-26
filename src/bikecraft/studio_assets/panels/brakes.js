import {circle, horizontal as h, vertical as v} from "./mounted-geometry.js";

function diagrams(side) {
  const id = key => `brake-${side}-${key}`;
  const rim = key => id("rim-" + key);
  return [{
    mount: "#" + id("disc-editor"), description: "brake.disc",
    parts: [
      circle(83, 82, 51) + circle(83, 82, 39),
      "M79 76 L51 51 L56 45 L86 71 L114 51 L119 58 L93 81 L95 122 L86 124 L81 90 L48 102 L45 94 Z",
      circle(83, 82, 10) + circle(83, 82, 4),
      "M100 28 L117 18 Q126 14 134 22 L146 39 L136 48 L123 34 L113 41 Z",
      "M125 41 L138 36 L154 53 L146 61 Z",
      "M200 43 H209 V113 H200 Z", "M207 69 H236 V86 H207 Z",
      "M240 39 H250 V95 H240 Z", "M195 38 H215 L225 48 V62 H214 V49 H201 V62 H191 V46 Z",
    ],
    guides: "M83 31 H21 M83 133 H21 M83 82 V17 M195 82 H253 M200 113 V124 M236 86 V140",
    fields: [
      v(id("rotor_diameter_mm"), 31, 133, 20),
      [id("caliper_angle_deg"), "M83 82 V29 M83 82 L121 28 M83 55 A27 27 0 0 1 99 60", 98, 46],
      h(id("rotor_thickness_mm"), 200, 209, 116, 185, 119),
      [id("track_width_mm"), "M106 128 L101 117 M102 130 l8 -4 M97 119 l8 -4", 118, 130],
      h(id("rotor_inset_mm"), 204, 236, 130),
      h(id("mount_inset_mm"), 236, 246, 106, 258, 108),
      [id("mount_radius_mm"), "M83 82 L143 50 M81 78 l4 8 M141 46 l4 8", 126, 65],
    ],
  }, {
    mount: "#" + id("caliper"), description: "brake.caliperEnvelope",
    parts: [
      "M54 98 L58 63 Q63 45 88 44 H124 Q139 44 145 61 L150 88 L134 95 L126 76 L78 78 L74 99 Z",
      "M185 97 L190 52 Q191 44 200 44 H236 Q246 44 247 54 L250 97 H233 L229 66 H208 L203 97 Z",
    ],
    fields: [
      v(id("radial_length_mm"), 44, 98, 38),
      h(id("cheek_thickness_mm"), 232, 250, 110, 251),
      h(id("tangential_width_mm"), 54, 150, 118),
    ],
  }, {
    mount: "#" + id("rim-editor"), description: "brake.rim",
    parts: [
      "M94 39 Q116 28 127 47 L122 111 H100 Z",
      "M78 117 L69 88 L84 58 L110 33 L119 40 L94 69 L84 90 L92 113 Z",
      "M140 117 L149 88 L137 64 L116 44 L122 36 L147 57 L162 88 L152 118 Z",
      "M85 80 H97 V97 H85 Z", "M125 80 H137 V97 H125 Z",
      "M207 42 Q231 42 249 59 L241 69 Q226 57 207 56 Z",
      "M208 69 Q223 69 237 78 L234 85 Q217 77 207 77 Z",
    ],
    guides: "M110 39 H35 M110 128 H35 M150 113 V133 M84 113 V133 M241 44 V93",
    fields: [
      v(rim("mount_radius_mm"), 39, 128, 36),
      v(rim("pad_drop_mm"), 64, 88, 59),
      h(rim("boss_spacing_mm"), 84, 150, 132),
      [rim("angle_deg"), "M207 109 V57 M207 109 L237 68 M207 82 Q215 82 221 87", 228, 102],
      h(rim("mount_setback_mm"), 207, 237, 124),
      h(rim("pad_gap_mm"), 97, 101, 103, 105, 110),
      v(rim("pad_height_mm"), 80, 97, 170),
      h(rim("pad_length_mm"), 207, 237, 28),
    ],
  }];
}
export const brakes = {
  id: "panel-brakes", copy: "mounted.brakes", icon: "brakes", format: "wide",
  letterGroups: ["#brake-front", "#brake-rear"],
  diagrams: [...diagrams("front"), ...diagrams("rear"), {
    mount: "#brake-hardware", description: "brake.hardware",
    parts: [
      "M31 61 H45 V67 H139 V80 H45 V87 H31 Z",
      "M164 58 H181 V65 H250 V83 H181 V93 H164 Z M164 69 H233 V78 H164 Z",
    ],
    guides: "M45 81 V117 M139 81 V117 M181 84 V126 M250 83 V126",
    fields: [
      v("brake-stud_diameter_mm", 67, 80, 69, 55),
      h("brake-stud_length_mm", 45, 139, 105),
      h("brake-stud_threaded_length_mm", 100, 139, 41),
      v("brake-nut_head_diameter_mm", 58, 93, 152, 88),
      v("brake-nut_barrel_diameter_mm", 65, 83, 263),
      h("brake-nut_barrel_length_mm", 181, 250, 115),
      h("brake-nut_thread_depth_mm", 164, 210, 28),
      h("brake-min_engagement_mm", 116, 139, 131),
      h("brake-nut_bore_depth_mm", 164, 233, 45, 220),
    ],
  }, {
    mount: "#brake-nut-shape", description: "brake.nutShape",
    parts: ["M88 42 H114 V54 H214 V95 H114 V108 H88 Z M88 69 H195 V80 H88 Z"],
    fields: [h("brake-head_height_mm", 88, 114, 126), v("brake-bore_diameter_mm", 69, 80, 164, 60)],
  }],
};
