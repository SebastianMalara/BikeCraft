import {populateBendFields} from "../rear-triangle.js";
import {bindMessage} from "../i18n.js";
import {bridgeDiagram, prepareStayCard, sectionDiagram} from "./seat-stays.js";

const mount = "#panel-chain-stays > .section-content";
function bendControls(context, side) {
  const {content, rearTriangle, applyBends} = context;
  const details = document.createElement("details");
  details.className = "advanced-controls";
  details.id = "chain-stay-bends";
  const title = document.createElement("summary");
  bindMessage(title, "rear.stay.bends");
  const apply = document.createElement("button");
  apply.type = "button";
  bindMessage(apply, "rear.apply");
  const error = document.createElement("p");
  error.setAttribute("role", "alert");
  const rows = document.createElement("div");
  details.append(title, rows, apply, error);
  content.append(details);
  // Keep unfinished numeric edits when switching between the two sides.
  const drafts = new Map();
  let current, ready, activeDraft;
  function sync() {
    if (!current) return;
    const role = side.value;
    const bends = current.effective_geometry.rear_triangle?.stays[role].bends ?? [];
    details.hidden = !bends.length;
    const basis = JSON.stringify(bends);
    let draft = drafts.get(role);
    if (!draft || draft.basis !== basis) {
      const groups = bends.map((bend, index) => {
        const group = document.createElement("fieldset");
        const legend = document.createElement("legend");
        bindMessage(legend, "rear.stay.bend", {index:index+1});
        const grid = document.createElement("div");
        grid.className = "input-grid";
        group.append(legend, grid);
        return {group, fields:populateBendFields(grid, bend)};
      });
      draft = {basis, groups};
      drafts.set(role, draft);
    }
    if (activeDraft !== draft) {
      rows.replaceChildren(...draft.groups.map(row => row.group));
      activeDraft = draft;
      error.textContent = "";
    }
    const locked = !ready || current.constraints.frame_locked || current.constraints.locked_fields.includes("rear_triangle");
    apply.disabled = locked;
    for (const {group} of draft.groups) group.disabled = locked;
  }
  for (const event of ["input", "change"]) rows.addEventListener(event, e => e.stopPropagation());
  apply.addEventListener("click", async () => {
    const role = side.value;
    const bends = structuredClone(current.effective_geometry.rear_triangle.stays[role].bends);
    for (const [i,{fields}] of activeDraft.groups.entries()) {
      for (const [key, field] of fields) {
        if (!field.reportValidity()) return;
        const v = field.valueAsNumber;
        if (key !== "fraction") bends[i][key] = v;
        else if (v !== bends[i].fraction * 100) bends[i].fraction = v / 100;
      }
    }
    error.textContent = "";
    await applyBends(role.replace("_", "stay_"), {set_bends:bends}, failure => {
      error.textContent = rearTriangle.errorMessage(failure);
    }, current.document);
  });
  side.addEventListener("change", sync);
  return {
    update(value, reset) { current = value; if (reset) drafts.clear(); sync(); },
    setReady(value) { ready = value; sync(); },
    sync,
  };
}

export const chainStays = {
  id:"panel-chain-stays", copy:"frame.chainStays", icon:"chain-stays", diagramSelector:true,
  prepare(context) {
    const grid = document.createElement("div");
    grid.className = "input-grid";
    for (const id of ["field-rear_old", "field-chainstay_layout"]) grid.append(document.getElementById(id).closest(".geometry-field"));
    const details = document.createElement("details");
    details.id = "frame-chain-advanced";
    details.className = "advanced-controls";
    const title = document.createElement("summary");
    bindMessage(title, "diagram.advanced");
    details.append(title);
    const controller = prepareStayCard({...context, advanced:details}, "chain");
    context.content.prepend(grid);
    details.append(document.getElementById("rear-triangle-panel"));
    context.content.append(details);
    const bends = bendControls(context, document.getElementById("chain-stay-side"));
    return {...controller,
      update(result, reset) { controller.update(result, reset); bends.update(result, reset); },
      setReady(value) { controller.setReady(value); bends.setReady(value); },
      select(role) { controller.select(role); bends.sync(); },
    };
  },
  diagrams:[{mount, description:"frame.side",
    parts:["M61 83 L207 99 L208 111 L60 92 Z", "M58 80 L69 83 L74 97 L54 97 Q42 89 49 82 Z M60 89 a4 4 0 1 1 -8 0 a4 4 0 1 1 8 0 Z",
      "M222 105 a14 14 0 1 1 -28 0 a14 14 0 1 1 28 0 Z M214 105 a6 6 0 1 1 -12 0 a6 6 0 1 1 12 0 Z"],
    guides:"M62 86 V46 M200 103 V46 M62 86 H236 M199 103 H236 M56 89 V135 M208 105 H274 M56 89 H274",
    fields:[
      ["chain-stay-run","M62 48 H200 M62 44 v8 M200 44 v8",132,48],
      ["chain-stay-rise","M232 86 V103 M228 86 h8 M228 103 h8",231,72],
      ["chain-stay-drop","M270 89 V105 M266 89 h8 M266 105 h8",272,117],
    ]}, {mount, description:"frame.plan",
    parts:["M61 30 L158 41 Q179 44 198 55 L224 64 L222 73 L194 64 Q177 53 157 51 L59 39 Z",
      "M59 111 L156 100 Q179 98 195 87 L222 78 L225 88 L200 96 Q179 108 157 110 L61 121 Z",
      "M218 55 H240 V97 H218 Z M221 57 H237 V95 H221 Z",
      "M80 68 Q128 55 172 66 Q185 69 187 75 Q186 83 171 85 Q125 96 80 82 Q68 76 80 68 Z",
      "M52 26 h13 v16 H52 Z M52 107 h13 v17 H52 Z", "M169 117 H267 V122 H169 Z"],
    guides:"M54 34 H29 M54 116 H29 M62 35 H265 M223 68 H265 M26 76 H269",
    fields:[
      ["field-rear_old","M33 35 V116 M29 35 h8 M29 116 h8",33,77],
      ["chain-stay-spread","M259 35 V68 M255 35 h8 M255 68 h8",259,51],
      ["chain-stay-tire","M139 49 V63 M135 49 h8 M135 63 h8 l-14 10",123,73],
      ["chain-stay-ring","M180 104 V117 M176 104 h8 M176 117 h8 l-12 13",162,136],
    ]}, sectionDiagram(mount, "chain")],
};

chainStays.editorDiagrams = [bridgeDiagram("chain_bridge"), {
  id:"rear-dropout-details", diagrams:[{
    description:"rear.dropout.details",
    parts:["M50 43 H133 Q147 43 151 56 L160 86 Q162 98 150 100 H70 L51 85 Z M99 72 a10 10 0 1 0 20 0 a10 10 0 1 0 -20 0 Z",
      "M202 47 H215 V104 H202 Z M253 47 H266 V104 H253 Z"],
    guides:"M50 43 V23 M160 86 V23 M49 43 H24 M68 100 H24 M234 34 V126 M215 102 V126 M253 102 V126",
    fields:[
      ['[data-rear-value="left_reference_y_mm"]',"M215 119 H234 M215 115 v8 M234 115 v8",211,133],
      ['[data-rear-value="drive_reference_y_mm"]',"M234 119 H253 M234 115 v8 M253 115 v8",255,133],
      ['[data-rear-value="plate_length_mm"]',"M50 25 H160 M50 21 v8 M160 21 v8",104,25],
      ['[data-rear-value="plate_height_mm"]',"M27 43 V100 M23 43 h8 M23 100 h8",27,71],
      ['[data-rear-value="plate_thickness_mm"]',"M253 40 H266 M253 36 v8 M266 36 v8",272,30],
      ['[data-rear-value="axle_diameter_mm"]',"M99 72 h20 l16 -15",143,55],
      ['[data-rear-value="hub_seat_diameter_mm"]',"M95 74 a15 15 0 1 1 30 0 M95 74 H125 l21 29",152,109],
    ],
  }],
}];
