import {CoreClient, CoreUnavailableError} from "./core-client.js";
import {number, text} from "./i18n.js";
import {directText} from "./direct-edit-messages.js";

import {createPartCard,dimensionField} from "./compact-part-card.js";

const selector = '[data-drawing-component],[data-tube]:not([data-seat-sleeve]),[data-extra-tube],[data-proxy-stay],[data-rear-part]:not([data-rear-part^="dropout"]),[data-view-part="head_tube"],[data-view-part="bb_shell"]';
function member(element) {
  if (element.dataset.drag === "seat_stay_joint") return "seatstay_drive";
  if (element.dataset.drawingComponent) return element.dataset.drawingComponent;
  const {tube, extraTube, rearPart, viewPart, proxyStay} = element.dataset;
  if (extraTube) return "extra_tube_" + extraTube;
  if (rearPart) return rearPart.endsWith("_bridge") ? rearPart : rearPart.replace("_","stay_");
  return proxyStay || tube || viewPart;
}

function rows(id, result, row, plan) {
  const d = result.tube_details?.[id] ?? {};
  const spec = result.effective_geometry;
  const custom = spec.tube_overrides?.[id];
  const sections = result.tubing?.[id]?.stations;
  const rearKey = id.replace("stay_", "_");
  const rear = result.rear_triangle?.stays?.[rearKey] ?? result.rear_triangle?.bridges?.[id];
  const measure = x => number(x,plan ? 1 : 2);
  const mm = x => Number.isFinite(x) ? measure(x) + " mm" : "";
  const list = values => values?.filter(Number.isFinite).map(measure).join(" / ");
  const profile = sections ? sections.map(s => s.section) : [];
  const dims = [...new Set(profile.map(s => measure(s.width_mm) + " × " + measure(s.height_mm)))];
  const diameters = list(d.diameters);
  const shape = profile[0]?.kind ?? (diameters ? (rear?.normal_diameter_mm ? "oval" : "round") : null);
  const radii = custom ? custom.bends.map(b => b.radius_mm) : rear ? rear.segments.filter(s => s.kind === "arc").map(s => s.radius_mm) : [d.radius].filter(Number.isFinite);
  const walls = sections?.map(s => [s.s_mm,s.section.wall_mm]) ?? d.profile;
  return [
    ...(id === "seat_tube" ? [[directText("seatExtension"),mm(d.joint_inset_mm),text("geometry.field.seat_joint_inset")],
      [directText("clampClearance"),Number.isFinite(d.clamp_clearance_mm) && "≈ " + mm(d.clamp_clearance_mm),text("frame.clampClearance")]] : []),
    [text("shop.cc"),mm(row?.center_to_center_mm)], [text("shop.developed"),mm(row?.developed_length_mm)],
    [text("shop.label11"),mm(row?.finished?.axial_envelope_mm)],
    [directText("inclinations"),d.angles?.some(Number.isFinite) && d.angles.map(v => Number.isFinite(v) ? number(Math.abs(v),1) + "°" : "—").join(" / "),directText("angles")],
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

export function bindTubeInspector({drawing, resources, edit, current, applyDimension, previewDimension, finishSelection, components, selectHandles}) {
  const {card,title,actions}=createPartCard("drawing-tube-card");
  title.id="drawing-tube-name";card.setAttribute("aria-labelledby",title.id);
  const list = document.createElement("dl");
  const button = document.createElement("button");
  button.type = "button";
  button.dataset.openPart = "";
  const progress = document.createElement("small");
  progress.setAttribute("role","status");
  actions.append(button);
  card.append(progress,list);
  document.body.append(card);
  let timer, active, pinned, anchor, reportDocument, report, worker, started, ticket = 0;

  function position() {
    if (card.hidden || !anchor?.el.isConnected) return;
    const {el,fx,fy} = anchor;
    const rect = el.getBoundingClientRect();
    const {width,height} = card.getBoundingClientRect();
    const x = rect.left + rect.width * fx, y = rect.top + rect.height * fy;
    const visibleBoxes = selector => [...document.querySelectorAll(selector)]
      .map(node => node.getBoundingClientRect())
      .filter(box => box.width && box.height && box.bottom > 0 && box.top < innerHeight);
    const reserved = visibleBoxes(".inspector, .board-header, #drawing-gestures, #drawing-side-dimensions");
    const projectControls = visibleBoxes(".topbar, main > .project");
    const preferredClearance = [...reserved,...projectControls];
    const clear = (boxes,left,top) => boxes.every(box => !overlapArea(left,top,width,height,box));
    // On a phone prefer the space beside the drawing toolbar or just below
    // the board. Keep both endpoints and the editable chord inside the board.
    if (pinned && !el.dataset.drawingComponent && innerWidth <= 760 && drawing.dataset.projection==="side") {
      const board=drawing.getBoundingClientRect();
      const left = Math.max(4,Math.min(innerWidth-width-4,x-width/2));
      for (const top of [board.bottom+4, board.top-height-4]) {
        if (top < 4 || top + height > innerHeight-4 || !clear(preferredClearance,left,top)) continue;
        card.style.top = top+"px";
        card.style.left = left+"px";
        return;
      }
    }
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
    if (el.dataset.drawingComponent) {candidate(x+10,y+10); candidate(x+10,y-height-10);}
    candidate(x-width/2,y-height/2);
    candidate(0,0);
    candidate(innerWidth,innerHeight);
    candidate(x+8,y+8);
    candidate(x-width-8,y-height-8);
    for (const box of [...obstacles,...preferredClearance]) {
      candidate(box.right+4,box.bottom+4);
      candidate(box.left-width-4,box.top-height-4);
    }
    const places = [];
    for (const left of xs) for (const top of ys) {
      places.push({left,top,distance:Math.hypot(left+width/2-x,top+height/2-y)});
    }
    places.sort((a,b)=>a.distance-b.distance);
    const clearPlaces = places.filter(({left,top}) => clear(reserved,left,top));
    const preferred = clearPlaces.find(({left,top}) => clear([...projectControls,...obstacles],left,top));
    if (preferred) {
      card.style.left = preferred.left+"px";
      card.style.top = preferred.top+"px";
      return;
    }
    const candidates = clearPlaces.length ? clearPlaces : places;
    let bestArea = Infinity, best;
    for (const place of candidates) {
      const area = obstacles.reduce((sum,box)=>sum+overlapArea(place.left,place.top,width,height,box),0);
      if (area < bestArea) {best=place; bestArea=area;}
      if (area === 0) break;
    }
    if (bestArea > 0) {
      best = candidates.find(({left,top}) => handles.every(box=>!overlapArea(left,top,width,height,box))
        && clearsPaintedTube(el,left,top,width,height)) ?? best;
    }
    card.style.left=best.left+"px"; card.style.top=best.top+"px";
  }
  function markNodes(id) {
    for (const shape of drawing.querySelectorAll("[data-drawing-component]"))
      shape.toggleAttribute("data-selected-component",shape.dataset.drawingComponent===id);
    const nodes = new Set(current()?.editable_parts?.[id]?.nodes);
    for (const handle of drawing.querySelectorAll("[data-drag]"))
      handle.toggleAttribute("data-member-node", nodes.has(handle.dataset.drag));
  }
  function close() {
    clearTimeout(timer);
    if (active) markNodes(null);
    if (drawing.dataset.componentSelection) selectHandles(null);
    if (card.dataset.component) list.replaceChildren();
    delete card.dataset.component;
    active = pinned = null;
    card.hidden = true;
    card.classList.remove("pinned");
    card.dispatchEvent(new Event("tube-selected"));
  }
  function show(id, row, state = "") {
    const name = id.startsWith("extra_tube_") ? id.slice(11) : text("shop.memberLabels."+id);
    title.textContent = name;
    progress.hidden = !state;
    progress.textContent = state && text(state);
    button.textContent = directText("openPanel");
    button.title = directText("openPanel");
    button.setAttribute("aria-label",button.title);
    button.hidden = !pinned;
    card.classList.toggle("pinned",Boolean(pinned));
    const snapshot=current();
    const selectedNode = anchor?.el.dataset.drag;
    const part = snapshot.editable_parts?.[id];
    const drop = part?.primary?.find(entry => entry.key === "seat_stay_drop");
    const dropLabel = text("geometry.field.seat_stay_drop");
    const side=pinned && drawing.dataset.projection==="side" && snapshot.editable_parts?.[id]?.side;
    const plan=["top","seat_plan"].includes(drawing.dataset.projection);
    function field(key,value,label,unit) {
      return dimensionField({key,label,value,unit,step:unit==="°"?.1:.5,
        precision:plan ? 1 : undefined,
        disabled:snapshot.constraints.frame_locked || snapshot.constraints.locked_fields.includes(key),
        preview:v=>previewDimension(id,key,v,selectedNode,snapshot.document),
        apply:async v=>{
          const ok=await applyDimension(id,key,v,selectedNode,snapshot.document);
          if(ok){
            const el = selectedNode
              ? drawing.querySelector('[data-drag="'+CSS.escape(selectedNode)+'"]')
              : [...drawing.querySelectorAll(selector)].find(n=>member(n)===id);
            if(el){select(el,null,true,true);card.querySelector('[data-dimension="'+key+'"] button')?.focus();}
          }
          return ok;
        }});
    }
    if (list.contains(document.activeElement) && list.querySelector("input")) return;
    const measurements = rows(id,snapshot,row,plan);
    if (drop) measurements.unshift([dropLabel, number(drop.value,plan ? 1 : 2)+" mm"]);
    list.replaceChildren(...measurements.flatMap(([key,value,description]) => {
      let control,sectionDetail;
      if (drop && pinned && key===dropLabel) control=field(drop.key,drop.value,dropLabel,"mm");
      if (side && key===text("shop.cc")) control=field("length",side.length,directText("chord"),"mm");
      if (side && key===directText("inclinations") && side.angle!=null) {
        key=directText("sideAngle");control=field("angle",side.angle,key,"°");description=null;
      }
      if (side && key===directText("section") && side.section?.diameter) {
        control=field("diameter",side.section.diameter.value,directText("outerDiameter"),"mm");
        const info=snapshot.tube_details[id];
        const remaining=[...new Set(info.diameters?.filter(d=>Number.isFinite(d) && d!==side.section.diameter.value))];
        sectionDetail=[...remaining.map(d=>"Ø "+number(d,2)+" mm"),info.bore && "ø "+number(info.bore,2)+" mm"].filter(Boolean).join(" · ");
        description=value;
      }
      if (side && [text("geometry.field.seat_wall"),directText("wall")].includes(key) && side.section?.wall) {
        control=field("wall",side.section.wall.value,key,"mm");
      }
      if (!control && !value) return [];
      const pair = document.createElement("div");
      const dt = document.createElement("dt"), dd = document.createElement("dd");
      dt.textContent = key;
      if (description) {dt.title = description; dt.setAttribute("aria-label",description);}
      if(control) {
        dd.append(control);
        if(sectionDetail)dd.append(" · "+sectionDetail);
      }else dd.textContent=value;
      pair.append(dt,dd);
      return [pair];
    }));
    card.hidden = false;
    card.dispatchEvent(new CustomEvent("tube-selected",{detail:id}));
    position();
  }
  async function select(el, point, pin, settled=false) {
    clearTimeout(timer);
    const id = member(el);
    if (el.dataset.drawingComponent || drawing.dataset.componentSelection) selectHandles(el.dataset.drawingComponent);
    markNodes(id);
    active = id;
    if (pin) pinned = id;
    const rect = el.getBoundingClientRect();
    anchor = {el,fx:point && rect.width ? (point[0]-rect.left)/rect.width : .5,
      fy:point && rect.height ? (point[1]-rect.top)/rect.height : .5};
    const snapshot = current()?.document;
    if (!snapshot) return;
    if (el.dataset.drawingComponent) {
      finishSelection();
      components.show(id,{card,title,button,list,progress});
      card.dispatchEvent(new CustomEvent("tube-selected",{detail:id}));
      position();
      return;
    }
    delete card.dataset.component;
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
    if (pin && !el.dataset.drag && drawing.dataset.projection==="side") drawing.dispatchEvent(new CustomEvent("bikecraft:dimension-member",{detail:{id,el,settled}}));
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
    const stayJoint = event.target.closest('[data-drag="seat_stay_joint"]');
    if (stayJoint) return stayJoint;
    if (event.target.closest("[data-drag],[data-seat-sleeve]")) return null;
    return event.target.closest(selector);
  }
  let touchHit;
  function paintedPartAt(x,y) {
    // The browser may retarget a tap on a thin stroke to the background
    // several pixels away. Keep the original finger coordinates.
    for (const [dx,dy] of [[0,0],[2,0],[-2,0],[0,2],[0,-2],[4,0],[-4,0],[0,4],[0,-4]]) {
      const part=document.elementFromPoint(x+dx,y+dy)?.closest(selector);
      if (part && drawing.contains(part)) return part;
    }
    return null;
  }
  drawing.addEventListener("pointerover",event => {
    const el = target(event);
    if (!el || el.dataset.drawingComponent || pinned || event.buttons || event.pointerType === "touch") return;
    clearTimeout(timer);
    timer = setTimeout(() => select(el,[event.clientX,event.clientY],false),280);
  });
  drawing.addEventListener("pointerout",event => {
    if (!pinned && !target(event)?.contains(event.relatedTarget)) close();
  });
  drawing.addEventListener("pointerdown",event => {
    touchHit=event.pointerType==="touch" && !event.target.closest("[data-drag]") ? target(event) || paintedPartAt(event.clientX,event.clientY) : null;
    if (event.target.closest('[data-drag^="component/"]')) card.hidden = true;
    else if (event.target.closest("[data-drag]")) close(); });
  drawing.addEventListener("click",event => {
    const el = target(event) || (event.detail && touchHit?.isConnected ? touchHit : null);
    touchHit=null;
    if (!el && event.target.closest('[data-drag^="component/"]')) return;
    if (!el) return close();
    select(el,event.detail ? [event.clientX,event.clientY] : null,true);
    event.stopImmediatePropagation();
  },true);
  drawing.addEventListener("bikecraft:select-seat-stay-joint", () => {
    const node = drawing.querySelector('[data-drag="seat_stay_joint"]');
    if (node && (card.hidden || anchor?.el !== node)) select(node,null,true);
  });
  drawing.addEventListener("keydown",event => {
    const el = target(event);
    if (el && event.key==="Escape") { close(); return; }
    if (el && ["Enter"," "].includes(event.key)) {
      event.stopPropagation();
      event.preventDefault();
      select(el,null,true);
      button.focus({preventScroll:true});
    }
  });
  card.addEventListener("keydown",event => {
    if (event.key === "Escape") {
      const el = anchor?.el;
      close();
      finishSelection();
      el?.focus();
    }
  });
  button.addEventListener("click",() => { const id = active; close(); finishSelection(); edit(id); });
  function refresh() {
    const selected = drawing.dataset.componentSelection;
    components.decorate(drawing);
    const el = selected && drawing.querySelector('[data-drawing-component="'+CSS.escape(selected)+'"]');
    if (el) select(el,null,true);
    else close();
    for (const el of drawing.querySelectorAll(selector)) {
      if (el.dataset.drawingComponent) continue;
      const id = member(el);
      el.setAttribute("tabindex","0");
      el.setAttribute("role","button");
      el.setAttribute("aria-label",id.startsWith("extra_tube_") ? id.slice(11) : text("shop.memberLabels."+id));
    }
  }
  document.addEventListener("bikecraft:preview",refresh);
  new MutationObserver(refresh).observe(document.documentElement,{attributes:true,attributeFilter:["lang"]});
  document.addEventListener("pointerdown",event => {
    if (!card.contains(event.target) && !drawing.contains(event.target) && !event.target.closest("#drawing-side-dimensions")) close();
  },true);
  new MutationObserver(position).observe(drawing,{subtree:true,attributes:true,attributeFilter:["viewBox"]});
  new ResizeObserver(position).observe(card);
  window.addEventListener("resize",position);
  document.addEventListener("scroll",event => {
    if (!card.hidden && event.target !== card) position();
  },true);
  return {card, selection:() => active,
    close() {
      close();
      finishSelection();
    },
    pinExtra(id) {
    const el=drawing.querySelector('[data-extra-tube="'+CSS.escape(id)+'"]');
    if(el){select(el,null,true);button.focus({preventScroll:true});}
  }};

}
