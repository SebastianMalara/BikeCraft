// Coordinates in the side elevation. A dimension ends at a witness tick on each datum.
export const primary = {
  id: "panel-geometry", copy: "panel.geometry", icon: "geometry",
  sections: [
    ["position", ["reach", "stack", "handlebar_x", "handlebar_z", "bb_to_handlebar", "saddle_to_handlebar", "bb_to_hands", "bb_to_hands_angle", "effective_top_tube", "top_tube_angle", "front_center", "head_angle", "head_length", "seat_angle", "seat_length"]],
    ["rear", ["chainstay", "rear_horizontal", "rear_wheel_gap", "rear_axle_to_seat_tube", "bb_drop", "bb_height", "pedal_axle_height", "rear_old", "rear_tire_width", "bb_width", "bb_bore", "bb_od", "chainstay_layout"]],
  ],
  diagramSelector: true,
  diagrams: [{
    mount: "#panel-geometry > .section-content", description: "diagram.frame",
    outline: "M46 110 L117 57 L135 127 Z M117 57 L228 43 L235 66 L135 127 M235 66 L260 110",
    guides: "M38 110 H272 M135 127 V15 M228 43 V15 M135 127 H260",
    fields: [
      ["field-reach", "A", "M135 20 H228 M135 16 v8 M228 16 v8", 181, 20],
      ["field-stack", "B", "M267 43 V127 M262 43 h10 M262 127 h10", 267, 87],
      ["field-seat_length", "C", "M101 59 L119 130 M97 60 l8 -2 M115 131 l8 -2", 109, 86],
      ["field-head_length", "D", "M242 39 l7 23 M238 40 l8 -2 M245 63 l8 -2", 252, 49],
      ["field-seat_angle", "E", "M105 127 A30 30 0 0 1 128 98", 117, 111],
      ["field-head_angle", "F", "M234 110 A26 26 0 0 1 249 87", 241, 98],
      ["field-chainstay", "G", "M44 124 L133 141 M44 120 v8 M133 137 v8", 78, 131],
      ["field-bb_drop", "H", "M29 110 V127 M24 110 h10 M24 127 h10", 21, 117, '#drawing[data-projection="side"] [data-view-part="dimensions"]'],
    ],
  }, {
    mount: "#panel-geometry > .section-content", description: "geometry.group.position",
    outline: "M40 115 L106 60 L130 127 Z M106 60 L211 44 L219 65 L130 127 M219 65 L245 115",
    guides: "M100 44 H211 M130 127 V143 M245 115 V143 M106 60 H181",
    fields: [
      ["field-effective_top_tube", "I", "M100 37 H211 M100 33 v8 M211 33 v8", 155, 37],
      ["field-top_tube_angle", "J", "M153 60 A47 47 0 0 0 152 53", 171, 62],
      ["field-front_center", "K", "M130 139 H245 M130 135 v8 M245 135 v8", 188, 139],
    ],
  }, {
    mount: "#panel-geometry > .section-content", description: "diagram.contacts",
    outline: "M74 54 h38 M93 54 L130 126 L216 59 L209 36 L94 62 M209 36 L234 31 Q258 30 249 49 H239",
    guides: "M130 126 H270 M234 31 V132 M249 49 V126",
    fields: [
      ["field-handlebar_x", "L", "M130 138 H234 M130 134 v8 M234 134 v8", 180, 138],
      ["field-handlebar_z", "M", "M274 31 V126 M270 31 h8 M270 126 h8", 274, 73],
      ["field-bb_to_handlebar", "N", "M130 126 L234 31", 169, 88],
      ["field-saddle_to_handlebar", "O", "M93 54 L234 31", 154, 43],
      ["field-bb_to_hands", "P", "M130 126 L249 49", 207, 76],
      ["field-bb_to_hands_angle", "Q", "M170 126 A40 40 0 0 0 164 104", 176, 114],
    ],
  }, {
    mount: "#panel-geometry > .section-content", description: "diagram.rear",
    outline: "M60 85 L160 116 L133 34 M160 116 L168 137 M117 85 A57 57 0 1 1 62 28",
    guides: "M46 143 H240 M60 85 V18 M160 116 V18 M139 58 L60 85",
    fields: [
      ["field-rear_horizontal", "R", "M60 19 H160 M60 15 v8 M160 15 v8", 109, 19],
      ["field-rear_wheel_gap", "S", "M116 77 L143 73 M115 73 l2 8 M142 69 l2 8", 128, 70],
      ["field-rear_axle_to_seat_tube", "T", "M60 85 L139 58", 96, 76],
      ["field-bb_height", "U", "M200 116 V143 M196 116 h8 M196 143 h8", 207, 125],
      ["field-pedal_axle_height", "V", "M173 137 V143 M169 137 h8 M169 143 h8", 184, 140],
    ],
  }],
};
