import {bindAriaLabel, bindMessage, text} from "../i18n.js";

const mount = "#panel-tubes > .section-content";
export const tubes = {
  id: "panel-tubes", copy: "panel.tubes", icon: "tubes", format: "wide", diagramSelector: true,
  prepare({content, mountDraftDiagram}) {
    document.getElementById("tube-roll").dataset.measureUnit = "°";
    const primary = document.createElement("div");
    primary.className = "input-grid";
    const advanced = document.createElement("details");
    advanced.id = "frame-tubes-advanced";
    advanced.className = "advanced-controls";
    const summary = document.createElement("summary");
    bindMessage(summary, "diagram.advanced");
    advanced.append(summary);
    for (const id of ["seat_od", "seat_wall", "seat_joint_inset", "top_tube", "down_tube"]) {
      primary.append(document.getElementById("field-" + id).closest(".geometry-field"));
    }
    const profiles = document.getElementById("tube-profiles");
    // Keep the live editor and its section inspector together, including event delegation.
    const notes = document.createElement("details");
    notes.className = "advanced-controls";
    const title = document.createElement("summary");
    bindMessage(title, "diagram.advanced");
    notes.append(title);
    for (const id of ["tube-profile-state", "tube-envelope-status"]) {
      notes.append(document.getElementById(id));
    }
    profiles.append(notes);
    for (const section of [...content.children]) {
      if (section.matches(".group") && !["tube-profiles", "rear-triangle-panel", "miter-entry", "workshop-entry"].includes(section.id)) advanced.append(section);
    }
    content.prepend(primary, profiles, advanced, document.getElementById("miter-entry"), document.getElementById("workshop-entry"));
    return {syncProfile: profileSections(mountDraftDiagram)};
  },
  diagrams: [{
    mount, description: "tube.role.seat_tube",
    parts: [
      "M58 78 a32 32 0 1 0 64 0 a32 32 0 1 0 -64 0 Z M68 78 a22 22 0 1 0 44 0 a22 22 0 1 0 -44 0 Z",
      "M187 48 L248 35 L250 43 L190 56 Z",
      "M192 120 L195 83 Q196 74 193 64 L181 28 L190 25 L202 61 Q206 75 205 83 L202 121 Z",
      "M208 121 a11 11 0 1 1 -22 0 a11 11 0 1 1 22 0 Z M201 121 a4 4 0 1 1 -8 0 a4 4 0 1 1 8 0 Z",
    ], guides: "M58 75 V27 M122 75 V27 M197 121 V61 M201 75 H262 M198 121 H262",
    fields: [
      ["field-seat_od", "M58 31 H122 M58 27 v8 M122 27 v8", 89, 31],
      ["field-seat_wall", "M70 99 l-7 7 l-16 13 H30", 29, 119],
      ["field-seat_joint_inset", "M166 32 l6 18 M162 33 l8 -2 M168 51 l8 -2", 155, 39],
      ["field-seat_bend_height", "M252 75 V121 M248 75 h8 M248 121 h8", 252, 96],
      ["field-seat_bend_offset", "M188 74 H201 M188 70 v8 M201 70 v8 L220 51", 225, 43],
    ],
  }, {
    mount, description: "geometry.group.head",
    parts: [
      "M51 37 L224 48 L226 58 L54 48 Z", "M83 123 L233 75 L237 87 L89 133 Z",
      "M43 21 L54 18 L94 134 L82 138 Z",
      "M215 26 L228 23 L255 110 L232 117 Z M219 27 L225 25 L245 111 L238 114 Z",
    ], guides: "M219 25 L199 30 M225 50 L203 56 M245 112 L272 105 M236 81 L263 73",
    fields: [
      ["field-head_od", "M232 130 l27 -8 M231 126 l2 8 M258 118 l2 8", 246, 126],
      ["field-head_id", "M238 111 l7 -2 l21 9", 277, 124],
      ["field-head_upper_od", "M211 16 l17 -5 M210 12 l2 8 M227 7 l2 8", 196, 17],
      ["field-top_joint_inset", "M200 31 l7 23 M196 32 l8 -2 M203 55 l8 -2", 196, 44],
      ["field-down_joint_inset", "M262 74 l9 32 M258 75 l8 -2 M267 107 l8 -2", 275, 87],
    ],
  }, {
    mount, description: "geometry.review.bbShell",
    parts: [
      "M56 38 H142 V113 H56 Z M56 50 H142 V101 H56 Z",
      "M191 76 a36 36 0 1 0 72 0 a36 36 0 1 0 -72 0 Z M202 76 a25 25 0 1 0 50 0 a25 25 0 1 0 -50 0 Z",
    ], guides: "M56 113 V133 M142 113 V133 M191 76 V25 M263 76 V25",
    fields: [
      ["field-bb_width", "M56 128 H142 M56 124 v8 M142 124 v8", 99, 128],
      ["field-bb_bore", "M202 76 H252 M202 72 v8 M252 72 v8", 227, 76],
      ["field-bb_od", "M191 30 H263 M191 26 v8 M263 26 v8", 227, 30],
    ],
  }],
};

// The stock remains one draft even when it is reversed or several stations are added.
tubes.editorDiagrams = [{
  id:"tube-stock-details", diagrams:[{
    description:"tube.stock",
    parts:["M27 62 H193 V94 H27 Z M27 72 H62 L79 68 H143 L156 72 H193 V84 H156 L143 88 H79 L62 84 H27 Z",
      "M219 85 Q204 67 226 53 Q246 40 261 55 Q272 70 250 85 Q231 98 219 85 Z M224 80 Q215 68 230 59 Q245 49 255 59 Q262 70 246 79 Q232 88 224 80 Z"],
    guides:"M27 61 V29 M193 61 V29 M27 94 V115 M58 62 V115 M207 74 H286 M238 73 L280 45",
    fields:[
      ["#tube-stock-length","M27 31 H193 M27 27 v8 M193 27 v8",108,31],
      ["#tube-trim-start","M27 111 H58 M27 107 v8 M58 107 v8",43,111],
      ["#tube-roll","M270 74 A32 32 0 0 0 265 55",279,60],
    ],
  }],
}];

tubes.editorDiagrams.push({
  id:"seat-sleeve-fields", diagrams:[{
    description:"sleeve.group",
    parts:["M86 21 H119 V131 H86 Z M94 21 H111 V131 H94 Z",
      "M72 49 H81 V105 H72 Z M124 49 H133 V105 H124 Z",
      "M190 76 a28 28 0 1 0 56 0 a28 28 0 1 0 -56 0 Z M198 76 a20 20 0 1 0 40 0 a20 20 0 1 0 -40 0 Z",
      "M202 76 a16 16 0 1 0 32 0 a16 16 0 1 0 -32 0 Z M208 76 a10 10 0 1 0 20 0 a10 10 0 1 0 -20 0 Z"],
    guides:"M72 49 H42 M72 105 H42 M119 21 H153 M133 49 H153",
    fields:[
      ['[name="length_mm"]',"M45 49 V105 M41 49 h8 M41 105 h8",45,77],
      ['[name="wall_mm"]',"M240 92 l6 5 l12 12",269,111],
      ['[name="setback_mm"]',"M150 21 V49 M146 21 h8 M146 49 h8",150,35],
      ['[name="radial_gap_mm"]',"M231 67 l4 -2 l20 -22",260,37],
    ],
  }],
});

const outlines = {
  round:"M113 76 a34 34 0 1 0 68 0 a34 34 0 1 0 -68 0 Z M120 76 a27 27 0 1 0 54 0 a27 27 0 1 0 -54 0 Z",
  oval:"M102 76 a45 34 0 1 0 90 0 a45 34 0 1 0 -90 0 Z M109 76 a38 27 0 1 0 76 0 a38 27 0 1 0 -76 0 Z",
  rectangular:"M113 42 H181 Q192 42 192 53 V99 Q192 110 181 110 H113 Q102 110 102 99 V53 Q102 42 113 42 Z M114 49 H180 Q185 49 185 54 V98 Q185 103 180 103 H114 Q109 103 109 98 V54 Q109 49 114 49 Z",
  aero:"M147 42 Q183 60 183 84 Q183 110 147 110 Q111 110 111 84 Q111 60 147 42 Z M147 50 Q176 67 176 84 Q176 103 147 103 Q118 103 118 84 Q118 67 147 50 Z",
  square:"M120 38 H174 Q185 38 185 49 V103 Q185 114 174 114 H120 Q109 114 109 103 V49 Q109 38 120 38 Z M121 45 H173 Q178 45 178 50 V102 Q178 107 173 107 H121 Q116 107 116 102 V50 Q116 45 121 45 Z",
};

// Each station owns its inputs for the lifetime of the draft, including added and removed rows.
function profileSections(mount) {
  const charts = new WeakMap();
  let next = 0;
  return function syncProfile(grid, kind) {
    const width = grid.querySelector('[data-tube-value="width_mm"]');
    let chart = charts.get(width);
    if (!chart) {
      if (!grid.id) grid.id = "tube-station-grid-" + ++next;
      const field = (key, ...mark) => {
        const input = grid.querySelector('[data-tube-value="' + key + '"]');
        input.id = grid.id + "-" + key;
        return [input.id, ...mark];
      };
      const fields = [
        field("width_mm", "M102 26 H192 M102 22 v8 M192 22 v8", 147, 26),
        field("height_mm", "M221 42 V110 M217 42 h8 M217 110 h8", 221, 76),
        field("wall_mm", "M147 103 V110 l-15 17", 124, 130),
        field("corner_radius_mm", "M185 46 l16 -16", 206, 23),
      ];
      // A station's position: on the stock (mm) or along the tube from its start node (%, #181).
      const position = grid.querySelector('[data-tube-value="s_mm"], [data-tube-value="at_pct"]');
      if (position) {
        fields.unshift(field(position.dataset.tubeValue, "M24 102 H54 M24 98 v8 M54 98 v8", 39, 102));
      }
      const sync = mount(grid.id, {mount:"#" + grid.id, description:"tube.section", fields,
        parts:[outlines[kind], ...(fields.length === 5 ? ["M24 67 H76 V82 H24 Z M52 63 H56 V86 H52 Z"] : [])]});
      chart = {sync, svg:grid.querySelector(".component-diagram")};
      charts.set(width, chart);
    }
    for (const [key, message] of [["width_mm", {round:"tube.diameter", aero:"tube.rearDiameter", square:"tube.authored.side"}[kind] ?? "tube.width"],
      ["height_mm", kind === "aero" ? "tube.chord" : "tube.height"]]) {
      const input = grid.querySelector('[data-tube-value="' + key + '"]');
      input.dataset.measureLabel = message;
      bindAriaLabel(input, message);
      bindMessage(input.parentElement, "diagram.label", () => ({label:text(message).replace(/\s*\(mm\)$/, "")}));
    }
    const left = {round:113, aero:111, square:109}[kind] ?? 102;
    const right = 294 - left;
    chart.svg.querySelector(".diagram-part").setAttribute("d", outlines[kind]);
    chart.svg.querySelector('[data-for="' + width.id + '"] path').setAttribute("d",
      `M${left} 26 H${right} M${left} 22 v8 M${right} 22 v8`);
    chart.sync();
  };
}
