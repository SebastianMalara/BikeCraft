function shoe(side) {
  const id = "shoe-" + side + "-";
  const fields = [
    ["length_mm", "M39 26 H153 M39 22 v8 M153 22 v8", 92, 26],
    ["width_mm", "M119 49 V83 M115 49 h8 M115 83 h8", 121, 66],
    ["fore_aft_mm", "M107 103 H153 M107 99 v8 M153 99 v8", 133, 103],
    ["height_mm", "M279 68 V93 M275 68 h8 M275 93 h8", 286, 78],
    ["lateral_offset_mm", "M31 66 V73 M27 66 h8 M27 73 h8", 20, 74],
    ["pitch_deg", "M208 100 A43 43 0 0 0 207 92", 194, 103],
    ["yaw_deg", "M52 117 A36 36 0 0 1 53 107", 40, 115],
    ["cleat_length_mm", "M218 118 H238 M218 114 v8 M238 114 v8", 229, 118],
    ["cleat_width_mm", "M95 56 V74 M91 56 h8 M91 74 h8", 89, 65],
    ["cleat_stack_mm", "M251 92 V101 M247 92 h8 M247 101 h8", 266, 104],
  ];
  return {mount: "#" + id + "editor", description: side === "left" ? "drive.leftShoe" : "drive.rightShoe",
    parts: [
      "M39 62 Q40 55 54 56 L85 58 Q97 56 108 50 Q128 44 146 52 Q160 60 149 71 Q137 84 117 83 L70 75 Q54 78 43 72 Q38 68 39 62 Z",
      "M99 57 H114 V74 H99 Z",
      "M179 79 Q185 76 197 79 Q208 60 217 63 Q232 74 249 77 Q267 77 268 84 Q267 91 242 93 H183 Q177 90 179 79 Z",
      "M218 93 H238 L235 101 H220 Z",
    ],
    guides: "M39 31 V58 M153 31 V65 M107 74 V101 M31 67 H155 M33 117 H93 L38 107 M173 101 H210 L172 93",
    fields: fields.map(([key, ...mark]) => [id + key, ...mark]),
    update(svg) {
      const heel = document.getElementById(id + "reference").value === "heel";
      const mark = svg.querySelector('[data-for="' + id + 'fore_aft_mm"]');
      mark.querySelector("path").setAttribute("d", heel ? "M39 103 H107 M39 99 v8 M107 99 v8" : fields[2][1]);
      for (const tag of ["circle", "text"]) mark.querySelector(tag).setAttribute(tag === "circle" ? "cx" : "x", heel ? 74 : 133);
      const clipless = document.getElementById(id + "mounting").value === "clipless";
      const parts = svg.querySelectorAll(".diagram-part");
      for (const index of [1, 3]) parts[index].style.display = clipless ? "" : "none";
    },
  };
}

export const rider = {
  id: "panel-rider", copy: "panel.rider", icon: "rider", format: "wide",
  layout: [{mount: "#rider-profile", rows: {advanced: [
    "#rider-panel > [data-l10n='rider.panelHelp']", "#rider-profile > [data-l10n='riderProfile.help']",
    "#rider-profile .protocol-note", ...["height", "inseam", "torso", "arm", "foot"].map(
      name => "#rider-profile-" + name + "_mm-method"),
    "#rider-profile-posture-help", "#rider-profile-avatar",
  ]}}],
  diagrams: [{
    mount: "#rider-profile-fields", description: "equipmentDiagram.rider",
    parts: [
      // Standing front view with the measuring arm extended to the side.
      "M110 20 Q109 10 119 10 Q130 9 130 20 Q130 28 125 31 L126 35 Q135 36 140 39 L176 39 L191 37 Q199 37 199 42 Q198 47 190 46 L177 47 L140 48 L134 49 L132 68 Q135 77 131 87 L129 111 L128 134 L132 138 Q132 141 124 141 L119 138 L119 110 L117 87 L113 109 L110 137 L108 141 H98 Q95 139 102 134 L104 108 L105 85 Q101 76 107 66 L106 49 L100 60 L96 75 Q93 82 90 78 Q88 75 91 69 L94 54 Q99 38 109 36 L114 34 V31 Q109 28 110 20 Z",
      // Loaded bare foot, side elevation.
      "M205 100 L217 101 Q215 112 224 117 Q235 122 249 123 Q261 124 259 130 Q257 134 244 133 L226 131 Q220 129 213 132 Q204 136 200 130 Q197 126 201 119 Z",
    ],
    guides: "M63 11 H118 M63 141 H138 M80 85 H117 M132 37 H158 M132 85 H158 M138 25 V41 M195 25 V39 M200 133 V144 M259 131 V144",
    fields: [
      ["rider-profile-height_mm", "M63 11 V141 M59 11 h8 M59 141 h8", 63, 59],
      ["rider-profile-inseam_mm", "M80 85 V141 M76 85 h8 M76 141 h8", 80, 111],
      ["rider-profile-torso_mm", "M154 37 V85 M150 37 h8 M150 85 h8", 154, 65],
      ["rider-profile-arm_mm", "M138 24 H195 M138 20 v8 M195 20 v8", 168, 24],
      ["rider-profile-foot_mm", "M200 142 H259 M200 138 v8 M259 138 v8", 230, 141],
    ],
  }, shoe("left"), shoe("right")],
};
