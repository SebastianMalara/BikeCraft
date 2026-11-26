import {CoreClient, CoreUnavailableError} from "./core-client.js";
import {number, text} from "./i18n.js";
import {directText} from "./direct-edit-messages.js";

import {createPartCard,dimensionField} from "./compact-part-card.js";
import {standardDimensionEdit} from "./standard-dimensions.js";

import {drawingPartSelector as selector, drawingPartId as member, overlayPartIds} from "./drawing-overlays.js";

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

export function bindTubeInspector({drawing, resources, edit, current, applyDimension, previewDimension, finishSelection, components, selectHandles, overlays}) {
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

  const moveCard=overlays.watch(card,"card",()=>overlayPartIds(active,anchor?.el.dataset.drag,current()),()=>{
    if (!anchor?.el.isConnected) return null;
    const {el,fx,fy}=anchor;
    const rect=el.getBoundingClientRect();
    return {x:rect.left+rect.width*fx,y:rect.top+rect.height*fy};
  });
  let drag;
  function clearCardPosition() {
    if (card.hasAttribute("data-manual-position")) moveCard(null);
  }
  title.dataset.l10nTitle="panel.movePart";
  title.title=text("panel.movePart");
  title.setAttribute("aria-keyshortcuts","Alt+ArrowLeft Alt+ArrowRight Alt+ArrowUp Alt+ArrowDown Alt+Home");
  title.addEventListener("keydown",event=>{
    if (!event.altKey) return;
    const step=event.shiftKey ? 64 : 16;
    const delta={ArrowLeft:[-step,0],ArrowRight:[step,0],ArrowUp:[0,-step],ArrowDown:[0,step]}[event.key];
    if (event.key==="Home") {
      event.preventDefault();
      clearCardPosition();
    } else if (delta) {
      event.preventDefault();
      const {x,y}=card.getBoundingClientRect();
      moveCard({x:x+delta[0],y:y+delta[1]});
    }
  });
  title.addEventListener("pointerdown",event=>{
    if (!pinned || event.button!==0 || drag) return;
    const origin=card.getBoundingClientRect();
    drag={id:event.pointerId,origin,x:event.clientX,y:event.clientY,manual:card.hasAttribute("data-manual-position")};
    moveCard(origin);
    title.focus({preventScroll:true});
    title.setPointerCapture(event.pointerId);
  });
  title.addEventListener("pointermove",event=>{
    if (drag?.id!==event.pointerId) return;
    moveCard({x:drag.origin.x+event.clientX-drag.x,y:drag.origin.y+event.clientY-drag.y});
  });
  title.addEventListener("pointerup",event=>{
    if (drag?.id===event.pointerId) drag=undefined;
  });
  title.addEventListener("lostpointercapture",event=>{
    if (drag?.id!==event.pointerId) return;
    moveCard(drag.manual ? drag.origin : null);
    drag=undefined;
  });
  function markNodes(id) {
    for (const shape of drawing.querySelectorAll("[data-drawing-component]"))
      shape.toggleAttribute("data-selected-component",shape.dataset.drawingComponent===id);
    const nodes = new Set(current()?.editable_parts?.[id]?.nodes);
    for (const handle of drawing.querySelectorAll("[data-drag]"))
      handle.toggleAttribute("data-member-node", nodes.has(handle.dataset.drag));
  }
  function close() {
    clearTimeout(timer);
    anchor?.el.removeAttribute("data-selected-part");
    if (active) markNodes(null);
    if (drawing.dataset.componentSelection) selectHandles(null);
    if (card.dataset.component) list.replaceChildren();
    delete card.dataset.component;
    delete card.dataset.member;
    active = pinned = null;
    card.hidden = true;
    card.classList.remove("pinned");
    title.tabIndex=-1;
    drag=undefined;
    clearCardPosition();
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
      const standard = standardDimensionEdit(id,key,label);
      const control = dimensionField({key,label:standard.label,value,unit,step:unit==="°"?.1:.5,
        precision:plan ? 1 : undefined,
        disabled:snapshot.constraints.frame_locked || snapshot.constraints.locked_fields.includes(key),
        preview:v=>previewDimension(id,key,v,selectedNode,snapshot.document),
        apply:async v=>{
          const ok=await applyDimension(id,key,v,selectedNode,snapshot.document);
          if(ok){
            const el = selectedNode
              ? drawing.querySelector('[data-drag="'+CSS.escape(selectedNode)+'"]')
              : [...drawing.querySelectorAll(selector)].find(n=>member(n)===id);
            if(el){select(el,null,true);card.querySelector('[data-dimension="'+key+'"] button')?.focus();}
          }
          return ok;
        }});
      if (standard.id) {
        control.dataset.standardDimensionEdit = standard.id;
        control.title = standard.label;
      }
      return control;
    }
    // A workshop response can arrive between keydown and keyup on a
    // dimension button. Keep focused fields in place until editing finishes.
    if (!card.hidden && card.dataset.member===id &&
        (list.querySelector("[data-dimension-gesture]") || list.contains(document.activeElement))) return;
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
    card.dataset.member = id;
    card.hidden = false;
    card.dispatchEvent(new CustomEvent("tube-selected",{detail:id}));
    overlays.layout();
  }
  async function select(el, point, pin) {
    clearTimeout(timer);
    const id = member(el);
    if (id!==active) clearCardPosition();
    if (el.dataset.drawingComponent || drawing.dataset.componentSelection) selectHandles(el.dataset.drawingComponent);
    markNodes(id);
    active = id;
    if (pin) {
      anchor?.el.removeAttribute("data-selected-part");
      el.setAttribute("data-selected-part", "");
      pinned = id;
      title.tabIndex=0;
    }
    const rect = el.getBoundingClientRect();
    anchor = {el,fx:point && rect.width ? (point[0]-rect.left)/rect.width : .5,
      fy:point && rect.height ? (point[1]-rect.top)/rect.height : .5};
    const snapshot = current()?.document;
    if (!snapshot) return;
    if (el.dataset.drawingComponent) {
      finishSelection();
      components.show(id,{card,title,button,list,progress});
      card.dispatchEvent(new CustomEvent("tube-selected",{detail:id}));
      overlays.layout();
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
    if (el.dataset.drag) finishSelection();
    if (pin && !el.dataset.drag && drawing.dataset.projection==="side") drawing.dispatchEvent(new CustomEvent("bikecraft:dimension-member",{detail:{id,el}}));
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
    if (!pinned && event.target.closest("[data-drag]")) close();
  });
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
  // Dismissing a docked card moves the controls below the drawing. Wait
  // until the click has a target so the first tap still reaches its control.
  document.addEventListener("click",event => {
    if (!card.contains(event.target) && !drawing.contains(event.target) &&
        !event.target.closest("#drawing-side-dimensions,#drawing-view-tools")) close();
  },true);
  return {card, selection:() => active, dismiss:close,
    close() {
      close();
      finishSelection();
    },
    pinExtra(id) {
    const el=drawing.querySelector('[data-extra-tube="'+CSS.escape(id)+'"]');
    if(el){select(el,null,true);button.focus({preventScroll:true});}
  }};

}
