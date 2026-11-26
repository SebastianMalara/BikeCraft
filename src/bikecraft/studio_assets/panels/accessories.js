// Each editor retains its own draft, validation and submit/cancel transaction.
// A schematic uses the editor's named controls, including those under a disclosure.
function editorDiagram(editor, description, parts, guides, fields) {
  const scope = "#" + editor + "-dialog";
  return {scope, mount: scope + " form", description, parts, guides,
    fields: fields.map(([name, ...mark]) => [editor + "-" + name, ...mark])};
}

const bottle = editorDiagram("accessory", "equipmentDiagram.mount", [
  "M50 126 H233 V139 H50 Z",
  "M91 118 H101 V126 H91 Z M149 118 H159 V126 H149 Z",
  "M75 69 Q76 64 84 64 H160 Q171 65 178 73 L185 78 H205 V98 H184 L177 104 Q171 113 160 113 H84 Q75 113 75 105 Z",
  "M197 75 H210 V101 H197 Z",
  "M73 90 H78 V111 H146 Q160 111 165 103 L174 90 L180 94 L171 110 Q163 119 148 119 H78 Q72 118 72 112 Z",
], "M50 120 V144 M96 118 V145 M154 118 V145 M75 65 V48 M210 75 V48 M210 65 H238 M210 113 H238", [
  ["distance_mm", "M50 142 H96 M50 138 v8 M96 138 v8", 70, 141],
  ["spacing_mm", "M96 141 H154 M96 137 v8 M154 137 v8", 126, 141],
  ["bottle_diameter_mm", "M236 65 V113 M232 65 h8 M232 113 h8", 236, 88],
  ["bottle_height_mm", "M75 47 H210 M75 43 v8 M210 43 v8", 142, 47],
  ["bottle_offset_mm", "M75 61 V27 H96 V61 M75 23 v8 M96 23 v8", 86, 26],
]);

const rack = editorDiagram("rack", "rack.title", [
  "M50 43 H183 V52 H50 Z", "M55 52 H63 L107 113 L102 117 Z",
  "M164 52 H172 L108 118 L102 114 Z", "M110 115 a6 6 0 1 1 -12 0 a6 6 0 1 1 12 0 Z",
  "M217 53 H275 V91 H217 Z M222 58 V86 H270 V58 Z",
], "M38 115 H108 M38 48 H53 M104 114 V135 M117 51 V135 M50 39 V26 M183 39 V26", [
  ["deck_height_mm", "M38 48 V115 M34 48 h8 M34 115 h8", 38, 80],
  ["deck_offset_mm", "M104 134 H117 M104 130 v8 M117 130 v8", 133, 134],
  ["deck_length_mm", "M50 27 H183 M50 23 v8 M183 23 v8", 116, 27],
  ["deck_width_mm", "M288 53 V91 M284 53 h8 M284 91 h8", 287, 72],
]);
const pump = editorDiagram("pump", "pump.title", [
  "M30 109 H270 V122 H30 Z", "M99 91 H111 V108 H99 Z",
  "M95 72 H191 V91 H95 Z", "M190 76 H231 V86 H190 Z", "M230 68 H249 V89 H230 Z",
], "M30 108 V139 M104 110 V139 M95 71 V54 M249 69 V54 M207 79 V40", [
  ["distance_mm", "M30 138 H104 M30 134 v8 M104 134 v8", 68, 138],
  ["offset_mm", "M77 84 V109 M73 84 h8 M73 109 h8", 76, 96],
  ["extended_length_mm", "M95 52 H249 M95 48 v8 M249 48 v8", 157, 52],
  ["compression_mm", "M207 37 H249 M207 33 v8 M249 33 v8", 229, 37],
  ["barrel_diameter_mm", "M146 72 V91 M142 72 h8 M142 91 h8", 162, 81],
]);
const fender = editorDiagram("fender", "fender.title", [
  "M30 111 A65 65 0 0 1 160 111 H150 A55 55 0 0 0 40 111 Z",
  "M15 103 A81 81 0 0 1 171 83 L165 86 A74 74 0 0 0 22 104 Z",
  "M200 96 V64 Q200 53 211 53 H244 Q255 53 255 64 V96 H249 V64 Q249 59 244 59 H211 Q206 59 206 64 V96 Z",
], "M95 112 H176 M95 112 L168 85 M95 112 L18 103", [
  ["gap_mm", "M95 37 V46 M91 37 h8 M91 46 h8", 110, 41],
  ["inner_width_mm", "M206 76 H249 M206 72 v8 M249 72 v8", 228, 76],
  ["start_deg", "M136 112 A41 41 0 0 0 133 98", 147, 109],
  ["sweep_deg", "M123 101 A30 30 0 0 0 66 109", 93, 83],
  ["lip_depth_mm", "M269 59 V96 M265 59 h8 M265 96 h8", 271, 80],
]);
const guide = editorDiagram("cable-guide", "cables.guide.title", [
  "M37 99 H253 V115 H37 Z", "M113 99 V84 Q115 74 126 74 H163 Q174 74 176 84 V99 H167 V86 Q167 82 162 82 H127 Q122 82 122 86 V99 Z",
  "M215 57 Q215 50 223 50 H246 Q254 50 254 57 V66 H215 Z M222 58 V63 H247 V58 Z",
], "M37 115 V136 M145 85 V136 M114 74 V54 M176 74 V54", [
  ["distance_mm", "M37 135 H145 M37 131 v8 M145 131 v8", 90, 135],
  ["length_mm", "M114 52 H176 M114 48 v8 M176 48 v8", 145, 52],
  ["width_mm", "M222 39 H247 M222 35 v8 M247 35 v8", 235, 39],
  ["stand_off_mm", "M191 82 V99 M187 82 h8 M187 99 h8", 193, 91],
]);
const bag = editorDiagram("frame-bag", "cargo.bag.title", [
  "M41 64 L167 40 L172 48 L92 120 L84 121 Z M55 69 L90 108 L151 53 Z",
  "M67 75 L137 61 L90 99 Z", "M205 55 Q212 50 233 55 L240 112 H201 Z",
], "M202 113 V130 M239 113 V130", [
  ["width_mm", "M201 128 H240 M201 124 v8 M240 124 v8", 221, 128],
  ["gap_mm", "M94 61 L97 71 M90 62 l8 -2 M93 72 l8 -2", 112, 66],
]);
const luggage = editorDiagram("rack-load", "cargo.load.title", [
  "M53 70 H167 V108 H53 Z", "M43 109 H181 V118 H43 Z", "M205 66 H253 V108 H205 Z",
], "M53 70 V53 M167 70 V53 M253 65 H278 M253 108 H278", [
  ["length_mm", "M53 51 H167 M53 47 v8 M167 47 v8", 109, 51],
  ["width_mm", "M205 53 H253 M205 49 v8 M253 49 v8", 229, 53],
  ["height_mm", "M276 66 V108 M272 66 h8 M272 108 h8", 276, 87],
]);

const route = editorDiagram("cable-route", "cables.route.dimensions", [
  "M44 108 H106 A64 64 0 0 0 170 44 V26 H182 V44 A76 76 0 0 1 106 120 H44 Z",
], "M106 44 V114 M106 44 H176 M44 108 H27 M44 120 H27", [
  ["diameter_mm", "M29 108 V120 M25 108 h8 M25 120 h8", 29, 96],
  ["bend_radius_mm", "M106 44 L156 94 M102 48 l8 -8 M152 98 l8 -8", 133, 71],
]);

const boss = editorDiagram("accessory", "attachment.details", [
  "M115 90 A36 36 0 1 1 43 90 A36 36 0 1 1 115 90 Z M104 90 A25 25 0 1 0 54 90 A25 25 0 1 0 104 90 Z",
  "M72 55 V43 H86 V55 Z", "M177 95 H247 V106 H177 Z", "M200 95 V77 H219 V95 Z",
], "M79 90 H142 M79 90 V43 M200 77 V59 M219 77 V59", [
  ["clock_deg", "M110 90 A31 31 0 0 0 79 59", 114, 63],
  ["boss_diameter_mm", "M200 59 H219 M200 55 v8 M219 55 v8", 209, 46],
  ["boss_height_mm", "M235 77 V95 M231 77 h8 M231 95 h8", 251, 83],
]);
boss.mount += " > details";

const panniers = ["left", "right"].map(side => editorDiagram("pannier-" + side, "cargo.pannier." + side, [
  "M48 53 H159 L152 108 Q151 116 142 116 H71 Q64 116 62 108 Z",
  "M52 48 H155 V53 H52 Z", "M186 49 H221 V55 H186 Z", "M229 58 H258 L255 113 H231 Z",
], "M48 54 V32 M159 54 V32 M186 49 H274 M258 58 H274 M221 55 V139 M229 58 V139", [
  ["length_mm", "M48 32 H159 M48 28 v8 M159 28 v8", 103, 32],
  ["width_mm", "M229 123 H258 M229 119 v8 M258 119 v8", 245, 123],
  ["height_mm", "M33 53 V116 M29 53 h8 M29 116 h8", 33, 84],
  ["offset_mm", "M87 130 H105 M87 126 v8 M105 126 v8", 95, 135],
  ["drop_mm", "M278 49 V58 M274 49 h8 M274 58 h8", 286, 65],
  ["rail_gap_mm", "M221 137 H229 M221 133 v8 M229 133 v8", 215, 140],
]));

function detail(editor, description, parts, guides, fields) {
  return {...editorDiagram(editor, description, parts, guides, fields), mount: "#" + editor + "-dialog form > details"};
}

const rackMounts = detail("rack", "rack.details", [
  "M46 42 L158 29 L159 36 L47 49 Z", "M72 47 L79 46 L112 115 L105 118 Z",
  "M108 113 a5 5 0 1 1 -10 0 a5 5 0 1 1 10 0 Z", "M106 123 a6 6 0 1 1 -12 0 a6 6 0 1 1 12 0 Z",
  "M145 46 L152 49 L110 118 L103 114 Z", "M208 43 H253 V50 H208 Z",
  "M209 51 H214 L221 117 H216 Z M248 51 H253 L246 117 H241 Z", "M217 117 H246 V124 H217 Z",
], "M99 122 H144 M47 43 H161 M226 49 V136 M237 49 V136", [
  ["lower_radius_mm", "M99 123 L105 113 l-25 -7", 72, 104],
  ["lower_angle_deg", "M119 123 A20 20 0 0 0 110 106", 125, 116],
  ["lower_outboard_mm", "M216 134 H226 M216 130 v8 M226 130 v8", 210, 139],
  ["upper_fraction", "M116 102 L148 51 M112 100 l8 4 M144 49 l8 4", 145, 80],
  ["upper_outboard_mm", "M237 34 H250 M237 30 v8 M250 30 v8", 260, 29],
  ["rod_diameter_mm", "M84 66 l8 -4 M82 62 l4 8 M90 58 l4 8", 71, 64],
  ["deck_thickness_mm", "M272 43 V50 M268 43 h8 M268 50 h8", 283, 53],
  ["deck_pitch_deg", "M120 42 A73 73 0 0 0 119 34", 126, 23],
]);
const pumpPose = detail("pump", "pump.details", [
  "M32 113 H158 V125 H32 Z", "M56 91 L126 63 L130 72 L60 100 Z", "M128 65 L154 55 L156 61 L130 71 Z",
  "M151 49 L159 46 L167 67 L160 70 Z",
  "M217 81 a28 28 0 1 1 -56 0 a28 28 0 1 1 56 0 Z", "M194 56 l9 -16 l8 4 l-9 16 Z",
  "M270 92 a13 13 0 1 1 -26 0 a13 13 0 1 1 26 0 Z", "M252 85 l14 -17 l6 6 l-14 17 Z",
], "M55 96 H163 M189 81 H229 M257 92 V59", [
  ["travel_mm", "M129 52 L151 43 M127 48 l4 8 M149 39 l4 8", 139, 35],
  ["clock_deg", "M226 81 A37 37 0 0 0 208 50", 224, 59],
  ["tilt_deg", "M98 96 A43 43 0 0 0 95 80", 105, 94],
  ["head_roll_deg", "M257 60 A32 32 0 0 1 278 68", 282, 76],
]);
const stay = detail("fender", "fender.details", [
  "M24 95 A76 76 0 0 1 171 76 L166 80 A70 70 0 0 0 30 96 Z",
  "M51 49 L58 46 L100 107 L94 111 Z", "M103 108 a6 6 0 1 1 -12 0 a6 6 0 1 1 12 0 Z",
  "M208 58 H216 V106 H208 Z M241 58 H249 V106 H241 Z", "M213 103 H245 V110 H213 Z",
], "M91 114 H158 M91 114 V136 M97 107 V136 M252 110 H275 M252 104 H275", [
  ["fixed_inner_radius_mm", "M91 114 L124 47 M87 112 l8 4 M120 45 l8 4", 119, 71],
  ["thickness_mm", "M88 36 V42 M84 36 h8 M84 42 h8", 87, 22],
  ["angle_deg", "M116 114 A25 25 0 0 0 75 94", 136, 107],
  ["diameter_mm", "M64 69 l7 -5 M62 66 l4 6 M69 61 l4 6", 47, 74],
  ["eyelet_x_mm", "M91 133 H97 M91 129 v8 M97 129 v8", 78, 137],
  ["eyelet_z_mm", "M146 107 V114 M142 107 h8 M142 114 h8", 159, 117],
  ["eyelet_outboard_mm", "M249 92 H268 M249 88 v8 M268 88 v8", 260, 79],
]);
const clock = detail("cable-guide", "cables.guide.clock", [
  "M182 86 a29 29 0 1 1 -58 0 a29 29 0 1 1 58 0 Z M174 86 a21 21 0 1 0 -42 0 a21 21 0 1 0 42 0 Z",
  "M157 56 L161 42 Q163 37 168 39 L177 42 Q181 44 179 49 L173 65 Z",
], "M153 86 H220 M153 86 L175 37", [
  ["clock_deg", "M207 86 A54 54 0 0 0 175 37", 198, 51],
]);
const bagPosition = detail("frame-bag", "cargo.bag.position", [
  "M58 62 L171 41 L95 117 Z M72 68 L147 55 L96 100 Z", "M90 62 L170 46 L116 97 Z",
], "M95 117 V135 M116 97 V135 M116 97 H204 M95 117 H204", [
  ["offset_x_mm", "M95 133 H116 M95 129 v8 M116 129 v8", 106, 135],
  ["offset_z_mm", "M201 97 V117 M197 97 h8 M197 117 h8", 201, 106],
]);
const loadPosition = detail("rack-load", "cargo.load.position", [
  "M59 65 H198 V111 H59 Z M65 71 V105 H192 V71 Z", "M103 48 H221 V94 H103 Z",
], "M128 87 V131 M162 71 V131 M221 71 H251 M198 87 H251", [
  ["offset_mm", "M128 129 H162 M128 125 v8 M162 125 v8", 145, 130],
  ["lateral_mm", "M248 71 V87 M244 71 h8 M244 87 h8", 250, 79],
]);

const editors = [bottle, boss, rack, rackMounts, pump, pumpPose, fender, stay, guide, clock, route, bag, bagPosition, luggage, loadPosition, ...panniers];
export const accessories = {
  id: "panel-accessories", copy: "equipmentPanel.accessories", icon: "bottle", format: "wide",
  prepare() {
    const section = document.querySelector("#panel-accessories > .section-content");
    const controls = document.getElementById("accessories-panel");
    section.append(controls);
    controls.open = true;
    for (const spec of editors) {
      const form = document.querySelector(spec.scope + " form");
      const prefix = form.closest("dialog").id.replace(/-dialog$/, "") + "-";
      for (const [id] of spec.fields) form.elements.namedItem(id.slice(prefix.length)).id = id;
    }
  },
  layout: [{mount: "#accessories-panel", rows: {advanced: ["#accessories-panel > [data-l10n='attachment.panelHelp']"]}}],
  diagrams: [
    {...bottle, mount: "#panel-accessories > .section-content", opener: "#accessory-new"},
    ...editors,
  ],
};
