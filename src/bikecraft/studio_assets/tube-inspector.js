import {CoreClient, CoreUnavailableError} from "./core-client.js";
import {number, text} from "./i18n.js";
import {directText} from "./direct-edit-messages.js";

const selector = '[data-tube]:not([data-seat-sleeve]),[data-extra-tube],[data-proxy-stay],[data-rear-part]:not([data-rear-part^="dropout"],[data-projected-stay]),[data-view-part="head_tube"],[data-view-part="bb_shell"],[data-view-part="chain_stays"],[data-view-part="seat_stays"]';
function member(element) {
  const {tube, extraTube, rearPart, viewPart, proxyStay, drag} = element.dataset;
  if (drag === "seat_stay_joint") return "seatstay_drive";
  if (extraTube) return "extra_tube_" + extraTube;
  if (rearPart) return rearPart.endsWith("_bridge") ? rearPart : rearPart.replace("_","stay_");
  return proxyStay || tube || ({chain_stays:"chainstay_drive",seat_stays:"seatstay_drive"}[viewPart] ?? viewPart);
}

function rows(id, result, row) {
  const d = result.tube_details?.[id] ?? {};
  const spec = result.effective_geometry;
  const custom = spec.tube_overrides?.[id];
  const sections = result.tubing?.[id]?.stations;
  const rearKey = id.replace("stay_", "_");
  const rear = result.rear_triangle?.stays?.[rearKey] ?? result.rear_triangle?.bridges?.[id];
  const mm = x => Number.isFinite(x) ? number(x,2) + " mm" : "";
  const list = values => values?.filter(Number.isFinite).map(v => number(v,2)).join(" / ");
  const profile = sections ? sections.map(s => s.section) : [];
  const dims = [...new Set(profile.map(s => number(s.width_mm) + " × " + number(s.height_mm)))];
  const diameters = list(d.diameters);
  const shape = profile[0]?.kind ?? (diameters ? (rear?.normal_diameter_mm ? "oval" : "round") : null);
  const radii = custom ? custom.bends.map(b => b.radius_mm) : rear ? rear.segments.filter(s => s.kind === "arc").map(s => s.radius_mm) : [d.radius].filter(Number.isFinite);
  const walls = sections?.map(s => [s.s_mm,s.section.wall_mm]) ?? d.profile;
  return [
    ...(id === "seat_tube" ? [[directText("seatExtension"),mm(d.joint_inset_mm),text("geometry.field.seat_joint_inset")],
      [directText("clampClearance"),Number.isFinite(d.clamp_clearance_mm) && "≈ " + mm(d.clamp_clearance_mm),text("frame.clampClearance")]] : []),
    [text("shop.cc"),mm(row?.center_to_center_mm)], [text("shop.developed"),mm(row?.developed_length_mm)],
    [text("shop.label11"),mm(row?.finished?.axial_envelope_mm)],
    [directText("inclinations"),d.angles?.some(Number.isFinite) && d.angles.map(v => Number.isFinite(v) ? number(v,1) + "°" : "—").join(" / "),directText("angles")],
    [walls?.length ? directText("wall") : text("geometry.field.seat_wall"),walls?.map(([s,t]) => number(s,1) + " → " + mm(t)).join(" · ") || mm(d.wall)],
    [directText("section"),[shape && text("tube.kind."+shape),dims.length ? dims.join(" → ") + " mm" : diameters && "Ø " + diameters + " mm", d.bore && "ø " + mm(d.bore)].filter(Boolean).join(" · ")],
    [text("shop.stock"),[d.material ? directText(d.material) : row?.stock?.code,row?.stock?.source].filter(Boolean).join(" · ")],
    [text("mass.material"),d.material && directText(d.material)], [directText("mass"),d.fabrication && "≈ "+number(d.fabrication.estimated_mass_g,1)+" g"],
    [directText("path"),radii.length ? radii.map(r => "R " + mm(r)).join(" · ") : directText("straight")],
    ...(d.material ? [...(d.member_clearances??[]), ...(d.clearances??[])].filter(r=>Number.isFinite(r.lower_mm))
      .sort((a,b)=>a.lower_mm-b.lower_mm).slice(0,1).map(r=>[directText("minClearance"),r.target_id+" · ≥ "+mm(r.lower_mm)]) : []),
    [directText("cuts"),row?.cuts?.map(c => (c.joint.startsWith("extra:") ? text("cables.guide."+c.joint.split(":")[2]) : text("shop.jointLabels."+c.joint)) + " · " + text("shop.statusLabels."+c.status)).join(" / ")],
  ];
}

function overlapArea(left,top,width,height,box) {
  return Math.max(0,Math.min(left+width,box.right)-Math.max(left,box.left))
    * Math.max(0,Math.min(top+height,box.bottom)-Math.max(top,box.top));
}

// On a zoomed drawing a diagonal tube's bounding box can fill the viewport.
// In that case test the painted SVG geometry before giving up the free corners.
function clearsPaintedTube(el,left,top,width,height) {
  const svg = el.ownerSVGElement;
  if (!svg?.checkIntersection) return false;
  const inverse = svg.getScreenCTM().inverse();
  const start = new DOMPoint(left-4,top-4).matrixTransform(inverse);
  const end = new DOMPoint(left+width+4,top+height+4).matrixTransform(inverse);
  const region = svg.createSVGRect();
  Object.assign(region,{x:start.x,y:start.y,width:end.x-start.x,height:end.y-start.y});
  const shapes = el instanceof SVGGeometryElement ? [el] : el.querySelectorAll("polyline,polygon,path,line,rect,circle,ellipse");
  return shapes.length > 0 && [...shapes].every(shape => !svg.checkIntersection(shape,region));
}

export function bindTubeInspector({drawing, resources, edit, current, setSeatStayDrop}) {
  const card = document.createElement("aside");
  card.id = "drawing-tube-card";
  card.hidden = true;
  const title = document.createElement("strong");
  title.id = "drawing-tube-name";
  card.setAttribute("aria-labelledby",title.id);
  const header = document.createElement("div");
  header.className = "tube-heading";
  const list = document.createElement("dl");
  const missing = document.createElement("p");
  missing.className = "tube-missing";
  const actions = document.createElement("div");
  actions.className = "tube-actions";
  const button = document.createElement("button");
  button.type = "button";
  const progress = document.createElement("small");
  progress.setAttribute("role","status");
  actions.append(button);
  header.append(title,actions);
  card.append(header,progress,list,missing);
  document.body.append(card);
  let timer, active, pinned, anchor, reportDocument, report, worker, started, ticket = 0;

  function position() {
    if (card.hidden || !anchor?.el.isConnected) return;
    const {el,fx,fy} = anchor;
    const rect = el.getBoundingClientRect();
    const {width,height} = card.getBoundingClientRect();
    const x = rect.left + rect.width * fx, y = rect.top + rect.height * fy;
    const handles = [...drawing.querySelectorAll("[data-drag]")].map(h => h.getBoundingClientRect())
      .filter(box => box.width && box.height && box.right > 0 && box.bottom > 0
        && box.left < innerWidth && box.top < innerHeight);
    // SVG group bounds omit the painted stroke. Include it in the clearance.
    const stroke = [...el.querySelectorAll("[stroke-width]")].reduce((max,shape) =>
      Math.max(max,parseFloat(getComputedStyle(shape).strokeWidth) * Math.abs(shape.getScreenCTM()?.a ?? 1)), 0);
    const gap = 5 + stroke / 2;
    const tube = {left:rect.left-gap,right:rect.right+gap,top:rect.top-gap,bottom:rect.bottom+gap};
    const obstacles = [tube,...handles];
    const clamp = (v,max) => Math.max(5,Math.min(v,max-5));
    const xs = new Set(), ys = new Set();
    function candidate(left,top) {
      xs.add(clamp(left,innerWidth-width));
      ys.add(clamp(top,innerHeight-height));
    }
    candidate(x-width/2,y-height/2);
    candidate(0,0);
    candidate(innerWidth,innerHeight);
    candidate(x+8,y+8);
    candidate(x-width-8,y-height-8);
    for (const box of obstacles) {
      candidate(box.right+4,box.bottom+4);
      candidate(box.left-width-4,box.top-height-4);
    }
    const places = [];
    for (const left of xs) for (const top of ys) {
      places.push({left,top,distance:Math.hypot(left+width/2-x,top+height/2-y)});
    }
    places.sort((a,b)=>a.distance-b.distance);
    let bestArea = Infinity, best;
    for (const place of places) {
      const area = obstacles.reduce((sum,box)=>sum+overlapArea(place.left,place.top,width,height,box),0);
      if (area < bestArea) {best=place; bestArea=area;}
      if (area === 0) break;
    }
    if (bestArea > 0) {
      best = places.find(({left,top}) => handles.every(box=>!overlapArea(left,top,width,height,box))
        && clearsPaintedTube(el,left,top,width,height)) ?? best;
    }
    card.style.left=best.left+"px"; card.style.top=best.top+"px";
  }
  function markNodes(id) {
    const nodes = new Set(current()?.editable_parts?.[id]?.nodes);
    for (const handle of drawing.querySelectorAll("[data-drag]"))
      handle.toggleAttribute("data-member-node", nodes.has(handle.dataset.drag));
  }
  function close() {
    clearTimeout(timer);
    if (active) markNodes(null);
    active = pinned = null;
    list.querySelector("#compact-seat-stay-drop")?.remove();
    card.hidden = true;
  }
  function show(id, row, state = "") {
    const dropDraft = list.querySelector("#compact-seat-stay-drop");
    const dropFocused = dropDraft === document.activeElement;
    const name = id.startsWith("extra_tube_") ? id.slice(11) : text("shop.memberLabels."+id);
    title.textContent = name;
    progress.hidden = !state;
    progress.textContent = state && text(state);
    button.textContent = directText("editShort");
    button.title = directText("edit");
    button.setAttribute("aria-label",button.title);
    button.hidden = !pinned;
    card.classList.toggle("pinned",Boolean(pinned));
    const undefinedFields = [];
    list.replaceChildren(...rows(id,current(),row).flatMap(([key,value,description]) => {
      if (!value) {
        undefinedFields.push(key);
        return [];
      }
      const pair = document.createElement("div");
      const dt = document.createElement("dt"), dd = document.createElement("dd");
      dt.textContent = key;
      if (description) {dt.title = description; dt.setAttribute("aria-label",description);}
      dd.textContent = value;
      pair.append(dt,dd);
      return [pair];
    }));
    const drop = current()?.editable_parts?.[id]?.primary.find(p => p.key === "seat_stay_drop");
    if (drop) {
      const pair = document.createElement("div");
      const dt = document.createElement("dt"), dd = document.createElement("dd");
      const label = document.createElement("label"), field = dropDraft ?? document.createElement("input");
      field.id = "compact-seat-stay-drop";
      field.type = "number";
      field.min = "0";
      field.step = "any";
      field.required = true;
      if (!dropDraft) field.value = drop.value;
      field.style.width = "5em";
      const constraints = current().constraints;
      field.readOnly = !pinned || constraints.frame_locked || constraints.locked_fields.includes("seat_stay_drop");
      if (!dropDraft) {
        field.addEventListener("change", () => {
          if (field.reportValidity()) setSeatStayDrop(field.value);
        });
        field.addEventListener("keydown", event => {
          if (event.key === "Enter" && field.reportValidity()) field.blur();
        });
      }
      label.htmlFor = field.id;
      label.textContent = text("geometry.field.seat_stay_drop");
      dt.append(label);
      dd.append(field, " mm");
      pair.append(dt, dd);
      list.prepend(pair);
    }
    missing.hidden = !undefinedFields.length || state === "shop.calculating";
    const language = document.documentElement.lang;
    const fields = undefinedFields.map(key => language === "de" ? key : key.toLocaleLowerCase(language));
    missing.textContent = directText("missingFields").replace("{fields}",fields.join(", "));
    card.hidden = false;
    if (state === "shop.calculating") card.dispatchEvent(new CustomEvent("tube-selected",{detail:id}));
    position();
    if (dropFocused) list.querySelector("#compact-seat-stay-drop")?.focus({preventScroll:true});
  }
  async function select(el, point, pin) {
    const id = member(el);
    if (id !== active) list.querySelector("#compact-seat-stay-drop")?.remove();
    markNodes(id);
    active = id;
    if (pin) pinned = id;
    const rect = el.getBoundingClientRect();
    anchor = {el,fx:point && rect.width ? (point[0]-rect.left)/rect.width : .5,
      fy:point && rect.height ? (point[1]-rect.top)/rect.height : .5};
    const snapshot = current()?.document;
    if (!snapshot) return;
    const special = current().special_frame;
    if (special && id === "seat_tube") {
      const points = special.geometry.members?.find(m => m.id === el.dataset.specialMember)?.points
        ?? special.base_geometry.seat_curve.samples;
      const distance = (a,b) => Math.hypot(...a.map((v,i) => v-b[i]));
      show(id, {center_to_center_mm:distance(points[0],points.at(-1)),
        developed_length_mm:points.slice(1).reduce((sum,p,i) => sum+distance(p,points[i]),0)});
      return;
    }
    show(id,null,"shop.calculating");
    // A read-only worker cannot supersede a geometry transaction on the Studio worker.
    if (reportDocument !== snapshot || !report) {
      if (!started) {
        worker = new CoreClient(() => { started = report = null; });
        const {core,core_resources_sha256,core_resources_json} = resources();
        started = worker.start(++ticket, {core,core_resources_sha256,core_resources_json}).catch(err => { started = null; throw err; });
      }
      reportDocument = snapshot;
      report = started.then(() => worker.request(++ticket,{operation:"frame.workshop",
        resultOnly:true,payload:{document:snapshot}})).then(data => data.cutlist.members);
    }
    const pending = report;
    try {
      const members = await pending;
      if (active === id && snapshot === current().document) show(id,members.find(m => m.id === id));
    } catch (error) {
      if (report === pending) {
        report = null;
        if (error instanceof CoreUnavailableError) started = null;
        if (active === id && snapshot === current().document) show(id,null,"shop.failure");
      }
    }
  }
  function target(event) {
    if (event.target.closest('[data-drag="seat_stay_joint"]')) return event.target.closest("[data-drag]");
    if (event.target.closest("[data-drag],[data-seat-sleeve]")) return null;
    return event.target.closest(selector);
  }
  drawing.addEventListener("pointerover",event => {
    const el = target(event);
    if (!el || pinned || event.buttons || event.pointerType === "touch") return;
    clearTimeout(timer);
    timer = setTimeout(() => select(el,[event.clientX,event.clientY],false),280);
  });
  drawing.addEventListener("pointerout",event => {
    if (!pinned && !target(event)?.contains(event.relatedTarget)) close();
  });
  drawing.addEventListener("pointerdown",event => { if (event.target.closest("[data-drag]")) close(); });
  drawing.addEventListener("click",event => {
    const el = target(event);
    if (!el) return close();
    select(el,event.detail ? [event.clientX,event.clientY] : null,true);
    event.stopImmediatePropagation();
  },true);
  drawing.addEventListener("bikecraft:select-seat-stay-joint", () => {
    const node = drawing.querySelector('[data-drag="seat_stay_joint"]');
    if (node && (card.hidden || anchor?.el !== node)) select(node, null, true);
  });
  drawing.addEventListener("keydown",event => {
    const el = target(event);
    if (el && event.key==="Escape") { close(); return; }
    if (el && ["Enter"," "].includes(event.key)) {
      event.preventDefault();
      select(el,null,true);
      button.focus({preventScroll:true});
    }
  });
  card.addEventListener("keydown",event => {
    if (event.key === "Escape") {
      const el = [...drawing.querySelectorAll(selector)].find(e => member(e) === active);
      close();
      el?.focus();
    }
  });
  button.addEventListener("click",() => { const id = active; close(); edit(id); });
  function refresh() {
    close();
    for (const el of drawing.querySelectorAll(selector)) {
      if (el.querySelector("[data-proxy-stay]")) continue;
      const id = member(el);
      el.setAttribute("tabindex","0");
      el.setAttribute("role","button");
      el.setAttribute("aria-label",id.startsWith("extra_tube_") ? id.slice(11) : text("shop.memberLabels."+id));
    }
  }
  document.addEventListener("bikecraft:preview",refresh);
  new MutationObserver(refresh).observe(document.documentElement,{attributes:true,attributeFilter:["lang"]});
  document.addEventListener("pointerdown",event => {
    if (!card.contains(event.target) && !drawing.contains(event.target)) close();
  },true);
  new MutationObserver(position).observe(drawing,{subtree:true,attributes:true,attributeFilter:["viewBox"]});
  window.addEventListener("resize",position);
  document.addEventListener("scroll",event => {
    if (!card.hidden && event.target !== card) position();
  },true);
  return {card, selection:() => active, close, pinExtra(id) {
    const el=drawing.querySelector('[data-extra-tube="'+CSS.escape(id)+'"]');
    if(el){select(el,null,true);button.focus({preventScroll:true});}
  }};

}
