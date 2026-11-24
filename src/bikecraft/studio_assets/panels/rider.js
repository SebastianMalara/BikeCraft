export const rider = {
  id: "panel-rider", copy: "panel.rider", icon: "rider",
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
  }],
};
