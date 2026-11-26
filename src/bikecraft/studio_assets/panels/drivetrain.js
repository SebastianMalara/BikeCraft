import {circle, horizontal as h, vertical as v} from "./mounted-geometry.js";

export const drivetrain = {
  id: "panel-drivetrain", copy: "mounted.drivetrain", icon: "drivetrain", format: "wide",

  diagrams: [{
    mount: "#drivetrain-details", description: "mounted.drivetrain",
    parts: [
      circle(75, 71, 40) + circle(75, 71, 34),
      "M64 74 Q60 59 75 58 Q83 57 91 65 L145 108 Q152 114 145 122 Q140 128 132 122 Z M81 71 a6 6 0 1 1 -12 0 a6 6 0 1 1 12 0 Z M144 116 a4 4 0 1 1 -8 0 a4 4 0 1 1 8 0 Z",
      "M189 55 H261 V66 H189 Z", "M180 37 H191 V67 H180 Z", "M260 54 H272 V104 H260 Z",
      "M186 107 H214 Q222 107 222 113 Q222 119 214 119 H186 Q179 119 179 113 Q179 107 186 107 Z",
    ],
    guides: "M75 71 V18 M75 71 H151 M180 68 V82 M272 80 V82",
    fields: [
      ["drivetrain-crank_length_mm", "M68 87 L129 132 M65 91 l6 -8 M126 136 l6 -8", 100, 111],
      h("drivetrain-q_factor_mm", 180, 272, 83),
      ["drivetrain-crank_phase_deg", "M110 71 A35 35 0 0 1 103 92", 116, 81],
      ["drivetrain-crank_arm_width_mm", "M108 78 l-9 12 M105 76 l6 4 M96 88 l6 4", 119, 65],
      h("drivetrain-crank_arm_thickness_mm", 260, 272, 115, 276),
      v("drivetrain-spindle_diameter_mm", 55, 66, 225, 43),
      h("drivetrain-chain_pitch_mm", 186, 214, 132),
    ],
  }, {
    mount: "#mounted-chainline-view", description: "drive.advanced",
    parts: ["M65 31 H175 V40 H65 Z", "M151 19 H155 V53 H151 Z",
      "M65 107 H198 V116 H65 Z", "M166 91 H171 V132 H166 Z",
      "M174 94 H178 V129 H174 Z", "M181 98 H185 V125 H181 Z",
      "M151 49 L155 49 L171 92 H166 Z"],
    guides: "M115 12 V138 M154 23 H220 M170 113 H220",
    fields: [h("drivetrain-line-chainrings", 115, 153, 64),
      h("drivetrain-line-cassette", 115, 168, 87)],
  }, {
    mount: "#drivetrain-pedals", description: "drive.pedals",
    parts: [
      "M57 44 Q63 36 74 38 L147 43 L152 97 Q151 106 140 106 L63 100 Z M74 52 L80 89 L134 93 L132 57 Z",
      "M183 71 L258 67 L267 72 L264 83 L184 87 Z",
    ],
    fields: [v("drivetrain-pedal_length_mm", 38, 103, 38), h("drivetrain-pedal_width_mm", 58, 151, 121),
      v("drivetrain-pedal_thickness_mm", 70, 83, 278)],
  }, {
    mount: "#belt-pitch-diagram", description: "sizing.pitch",
    parts: ["M42 58 H263 V70 H243 L238 84 H223 L218 70 H194 L189 84 H174 L169 70 H145 L140 84 H125 L120 70 H96 L91 84 H76 L71 70 H42 Z"],
    fields: [h("drive-sizing-pitch", 83, 132, 109)],
  }, {
    mount: "#rear-derailleur-editor", description: "drive.rearDerailleurTitle",
    parts: [circle(113, 43, 29) + circle(113, 43, 25),
      "M104 86 Q107 74 117 81 L155 111 Q166 124 153 133 Q146 136 139 128 Z",
      circle(114, 87, 10) + circle(114, 87, 3), circle(149, 121, 12) + circle(149, 121, 4)],
    guides: "M113 43 V137 M114 87 H177",
    fields: [v("rear-derailleur-pitch_gap_mm", 72, 78, 87, 66),
      ["rear-derailleur-cage_length_mm", "M125 79 L161 112 M122 82 l6 -6 M158 115 l6 -6", 149, 91],
      ["rear-derailleur-cage_angle_deg", "M114 116 Q126 116 134 106", 127, 130],
      ["rear-derailleur-guide_angle_deg", "M113 43 L116 87 M105 65 Q110 68 115 65", 92, 43]],
  }, {
    mount: "#front-derailleur-editor", description: "drive.frontDerailleurTitle",
    parts: ["M78 27 L89 23 L128 126 L115 130 Z",
      "M80 48 L99 40 L105 55 L86 62 Z", "M91 61 L107 52 L122 68 L113 76 Z",
      "M105 64 Q131 52 164 68 L154 77 Q134 66 107 78 Z",
      "M192 66 L251 56 L253 61 L194 72 Z", "M195 79 L254 69 L255 74 L197 85 Z"],
    guides: "M120 128 H58 M91 51 H58 M194 85 H267",
    fields: [v("front-derailleur-mount_height_mm", 51, 128, 60),
      v("front-derailleur-direct_spacing_mm", 42, 58, 112, 33),
      v("front-derailleur-pitch_gap_mm", 74, 83, 152, 92),
      h("front-derailleur-cage_length_mm", 105, 164, 110),
      v("front-derailleur-cage_width_mm", 61, 69, 265, 53),
      ["front-derailleur-cage_angle_deg", "M131 66 H165 M131 66 L158 78 M151 66 Q152 70 150 74", 166, 52],
      ["front-derailleur-cage_yaw_deg", "M194 85 L253 74 M223 85 Q222 82 222 80", 231, 99]],
  }],
};
