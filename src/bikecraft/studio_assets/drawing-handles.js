import {directText} from "./direct-edit-messages.js";
import {componentName,fieldName} from "./component-inspector.js";
import {number, text} from "./i18n.js";
import {overlayPartIds} from "./drawing-overlays.js";

const names = {head:"head_upper",head_bottom:"head_lower",seat_top:"seat_top",bb:"bb_center",rear:"rear_axle",
  "axle:left":"rear_left","axle:drive":"rear_drive","bb:left":"bb_left","bb:drive":"bb_drive",
  seat_stay_joint:"seat_stay_joint",top_seat_joint:"top_seat_joint",top_head_joint:"top_head_joint"};
const arrows = {ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]};
const ns = "http://www.w3.org/2000/svg";

export function bindDrawingHandles({drawing,overlays,selectedPart,current,ready,busy,request,commit,restore,fields,error,status,label,paint}) {
  const tip = document.createElement("output");
  tip.id = "drawing-handle-values";
  tip.hidden = true;
  document.body.append(tip);
  let gesture, tipTimer, tipParts, tipAnchor;
  overlays.watch(tip,"gesture",()=>tipParts,()=>tipAnchor);

  function dimensionName(path) {
    if (path.startsWith("component/")) {
      const {component,key}=current().drawing_nodes[path];
      const part=current().editable_parts[component];
      return fieldName(component,part.primary.find(f=>f.key===key),current().document);
    }
    const key=path.replace(/^v\//,"");
    if (!key.includes("/")) return label(key) || text("geometry.field."+key);
    const last=key.split("/").at(-1);
    if (key.startsWith("longtail/")) return text("longtail.field."+last).replace(/\s*\(mm.*?\)$/, "");
    const dropoutFields={left_reference_y_mm:"rear.field.leftY",drive_reference_y_mm:"rear.field.driveY",slider_position_mm:"rear.slider.position"};
    if (dropoutFields[last]) return text(dropoutFields[last]);
    if (last==="fraction") return directText("station");
    if (last==="from_dropout_mm" || last.startsWith("axle_to_")) return directText("station");
    if (last==="rise_mm") return directText("rise");
    if (["0","1","2"].includes(last)) return ["X","Y","Z"][Number(last)];
    return text("tube.offset");
  }
  function constraintMessage(err, node) {
    const message = error(err);
    const prefix = "Locked geometry fields cannot change: ";
    if (typeof message !== "string") return message;
    if (message.startsWith(prefix)) {
      const locked = message.slice(prefix.length).replace(/[\[\]"]/g, "").split(", ").map(key => label(key) || key);
      return directText("lockedDimensions")+" · "+locked.join(", ");
    }
    const reason = {
      "Node is fixed in this projection by its attachment":"fixedProjection",
      "Motion is perpendicular to the active driving dimension":"perpendicular",
      "Rear axle must remain behind the bottom bracket":"rearBehind",
    }[message];
    return reason ? nodeName(node)+" · "+directText(reason) : message;
  }

  function nodeName(id) {
    if (id.startsWith("component/")) return componentName(current().drawing_nodes[id].component);
    if (names[id]) return text("shop.pointLabels."+names[id]);
    if (id==="front_axle" || id==="fork_crown") return text("annotation.datum."+id);
    if (id.startsWith("dropout:")) return text("shop.pointLabels.dropout_"+id.split(":")[1]+"_reference");
    if (id==="down_head_joint") return label("down_joint_inset");
    const [type,part,end]=id.split(":");
    if (type==="bend") return directText("bend")+" "+(Number(end)+1)+" · "+text("shop.memberLabels."+part);
    if (type==="joint") return part;
    const memberName=["proxy","stay","bridge"].includes(type) ? text("rear.part."+part) : part;
    return memberName+" · "+text("cables.guide."+end);
  }

  function mount(result) {
    const svg = drawing.querySelector("svg");
    if (!svg || !Object.keys(result.drawing_nodes ?? {}).length) return;
    svg.setAttribute("role","group");
    for (const line of svg.querySelectorAll("[data-handle-leader]")) line.remove();
    const placed = [];
    const scale = svg.getScreenCTM()?.a || 1;
    const spacing = Math.max(10, 11 / scale);
    const existing = new Map([...svg.querySelectorAll("[data-drag]")].map(e => [e.dataset.drag,e]));
    const projected = new Set([...svg.querySelectorAll("[data-projected-stay]")].map(el => el.dataset.rearPart));
    for (const [id,{xy,drivers,component}] of Object.entries(result.drawing_nodes ?? {})) {
      const [kind,member] = id.split(":");
      const hiddenComponent = component && component !== drawing.dataset.componentSelection;
      const outsideSeatPlane = !component && drawing.dataset.projection === "seat_plan" &&
        !["stay","bend","bridge","dropout","axle"].includes(kind);
      if (hiddenComponent || outsideSeatPlane || (member && projected.has(member.replace("stay_", "_")))) {
        existing.get(id)?.remove();
        continue;
      }
      const el = existing.get(id) ?? document.createElementNS(ns,"circle");
      // Give superimposed left/right joints independent pointer targets.
      let [cx,cy]=xy;
      // Keep the dropout plate available for component selection in plan view.
      if (result.rear_triangle && id.startsWith("axle:")) cy += id==="axle:left" ? 16 : -16;
      for (let n=0; placed.some(p=>Math.hypot(cx-p[0],cy-p[1])<spacing); n++) {
        const angle=n*Math.PI/3, distance=Math.max(20,spacing)*(1+Math.floor(n/6));
        cx=xy[0]+distance*Math.cos(angle); cy=xy[1]+distance*Math.sin(angle);
      }
      placed.push([cx,cy]);
      if (cx!==xy[0] || cy!==xy[1]) {
        const leader=document.createElementNS(ns,"line");
        leader.dataset.handleLeader=id;
        for (const [attr,v] of Object.entries({x1:xy[0],y1:xy[1],x2:cx,y2:cy})) leader.setAttribute(attr,v);
        svg.append(leader);
      }
      el.setAttribute("cx",cx); el.setAttribute("cy",cy);
      const nominal = Number(el.dataset.nominalRadius ?? el.getAttribute("r")) || (id.includes("joint") || id.includes(":") ? 6 : 10);
      el.dataset.nominalRadius = nominal;
      el.setAttribute("r", Math.max(nominal, 3.5 / scale));
      el.dataset.drag=id;
      el.setAttribute("tabindex","0"); el.setAttribute("role","button");
      el.setAttribute("aria-label",nodeName(id) + " · " + drivers.map(dimensionName).join(" / "));
      svg.append(el);
    }
  }
  function originOffset(g, result) {
    const dx = g.motionNode === "bb" ? result.handle_position[0] : 0;
    const dy = g.side && !result.reference_frame_controls ? g.base.ground_controls.bb_height - result.ground_controls.bb_height : 0;
    return [dx, dy];
  }
  function dimensionNode(g,result,stage) {
    if (g.side && !g.node.startsWith("component/")) drawing.dispatchEvent(new CustomEvent("bikecraft:dimension-node",{detail:{id:g.node,result,stage}}));
  }
  function finish(g, result, message, cancelled=false) {
    if (gesture !== g) return;
    gesture=null;
    if (g.pointer != null && drawing.hasPointerCapture(g.pointer)) drawing.releasePointerCapture(g.pointer);
    tip.hidden=true;
    overlays.point(null);
    busy(false);
    if (result) {
      const original = g.transform.inverse();
      const anchor = g.side ? new DOMPoint(...originOffset(g,result)).matrixTransform(original) : null;
      commit(result,anchor,original.a);
    } else restore(g.base, g.originalDrawing);
    dimensionNode(g,result ?? g.base,cancelled || g.key || g.keyboard || message ? "finish" : "select");
    if (message) status(message,true);
    if (g.keyboard && result && g.node.startsWith("component/")) {
      showValues(g,result);
      clearTimeout(tipTimer);
      tipTimer=setTimeout(()=>{tip.hidden=true;},1800);
    }
    if (g.keyboard) drawing.querySelector('[data-drag="'+CSS.escape(g.node)+'"]')?.focus({preventScroll:true});
  }
  function preview(g,result) {
    // The solver keeps the BB as origin. Track the solved ground height with
    // the camera so moving the frame leaves the contact line steady on screen.
    const [dx,dy] = originOffset(g,result);
    paint(result, mount);
    drawing.querySelector("svg").setAttribute("viewBox",[g.box[0]-dx,g.box[1]-dy,...g.box.slice(2)].join(" "));
    dimensionNode(g,result,"move");
    showValues(g,result,fields(result, g.node));
  }
  function showValues(g,result,extra = "") {
    const node = drawing.querySelector('[data-drag="'+CSS.escape(g.node)+'"]');
    if (!node) return;
    const rect = node.getBoundingClientRect();
    const tipPart=result.drawing_nodes[g.node]?.component ?? selectedPart();
    tipParts=overlayPartIds(tipPart,g.node,result);
    const pinned=document.querySelector("#drawing-tube-card.pinned:not([hidden])");
    tip.textContent = Object.entries(result.handle_values).filter(([k,value])=>{
      if (!k.startsWith("component/") || pinned?.dataset.component!==tipPart) return true;
      const field=k.split("/").at(-1);
      const input=pinned.querySelector('[data-component-field="'+CSS.escape(field)+'"]');
      if (!input) return true;
      input.value=Number(value.toFixed(4));
      return false;
    }).map(([k,v]) => {
      const key=k.replace(/^v\//,"");
      const fraction=key.endsWith("fraction");
      if (key.startsWith("component/")) {
        const unit=key.endsWith("_deg") ? "°" : key.endsWith("/teeth") ? "" : " mm";
        return dimensionName(key).replace(/\s*\((?:mm|°)\)$/, "")+" "+number(v,2)+unit;
      }
      if (fraction && !g.side && /^bend:(chain|seat)stay_/.test(g.node)) {
        return directText("station")+" "+number(v*100,2)+"%";
      }
      if (!g.side && key.endsWith("/offset_y_mm")) return text("rear.field.bendY")+" "+number(v,1);
      const angle = key.split("/").at(-1).includes("angle");
      return dimensionName(key)+" "+number(fraction ? v*result.handle_scales[k] : v,angle ? 2 : 1)
        +(angle ? "°" : " mm");
    }).join(" · ");
    const point = result.drawing_nodes[g.node]?.point;
    if (g.node.startsWith("component/") && point) {
      const height = result.reference_frame_controls ? point[2] : point[2] + result.ground_controls.bb_height;
      const context = [
        directText("fromBB") + " " + number(point[0],1) + " mm",
        text("geometry.groundHeight") + " " + number(height,1) + " mm",
      ].join(" · ");
      if (tip.textContent) tip.append(document.createElement("br"));
      tip.append(context);
    }
    if (extra) {
      tip.append(document.createElement("br"), document.createTextNode(extra));
    }
    tip.hidden=!tip.textContent;
    tipAnchor={x:rect.right,y:extra && innerWidth<=600 ? (rect.top>innerHeight/2 ? 0 : innerHeight) : rect.top};
    overlays.update();
  }
  async function pump(g) {
    if (g.running) return;
    g.running=true;
    while (g.next && gesture===g) {
      const move=g.next; g.next=null;
      try {
        const result=await request(g.base,g.node,move.target,move.snap,move.increment);
        if (gesture!==g) return;
        if (g.failure) status({id:"geometry.editing"});
        g.last=result; g.failure=null;
        if (!g.next && !g.ended) preview(g,result);
      } catch (err) {
        if (gesture!==g) return;
        g.failure=constraintMessage(err,g.node);
        if (gesture!==g) return;
        status(g.failure,true);
      }
    }
    g.running=false;
    if (gesture===g && g.ended) finish(g,g.last,g.failure);
  }
  function begin(node,event) {
    if (gesture || !ready() || drawing.hasAttribute("data-pan-mode")) return;
    clearTimeout(tipTimer);
    tip.hidden=true;
    const base=current();
    if (base.constraints?.frame_locked) { status(text("drawing.sideLocked"),true); return; }
    if (node.getAttribute("aria-disabled") === "true") { status(directText("locked"),true); return; }
    const info=base.drawing_nodes?.[node.dataset.drag];
    if (!info) return;
    const svg=node.ownerSVGElement;
    const transform=svg.getScreenCTM().inverse(), box=svg.viewBox.baseVal;
    const g={base,originalDrawing:svg,side:drawing.dataset.projection==="side",node:node.dataset.drag,transform,box:[box.x,box.y,box.width,box.height],xy:info.xy,motionNode:info.motion_node ?? node.dataset.drag};
    gesture=g; busy(true);
    if (event.pointerId != null) {
      g.start=new DOMPoint(event.clientX,event.clientY).matrixTransform(transform);
      g.pointer=event.pointerId;
      drawing.setPointerCapture(g.pointer);
      overlays.point(event);
    } else g.keyboard=true;
    return g;
  }
  function move(g,event) {
    overlays.point(event);
    const pt=new DOMPoint(event.clientX,event.clientY).matrixTransform(g.transform);
    const target=[g.xy[0]+pt.x-g.start.x,g.xy[1]+pt.y-g.start.y];
    const key=JSON.stringify([target,event.shiftKey]);
    if (g.key===key || (!g.key && Math.hypot(pt.x-g.start.x,pt.y-g.start.y)<0.02)) return;
    g.key=key;g.next={target,snap:event.shiftKey};
    pump(g);
  }
  function touchedHandle(event) {
    const exact = event.pointerType === "touch" && document.elementFromPoint(event.clientX, event.clientY);
    const direct = (exact || event.target).closest("[data-drag]") ?? event.target.closest("[data-drag]");
    if (direct || event.pointerType !== "touch") return direct;
    // Extend a finger target into empty canvas. Keep tube, wheel and component
    // taps available immediately beside a node.
    if (!event.target.matches("svg, svg > rect")) return;
    let nearest, distance = 12;
    for (const handle of drawing.querySelectorAll("[data-drag]")) {
      const box = handle.getBoundingClientRect();
      if (!box.width || !box.height) continue;
      const d = Math.hypot(event.clientX - box.x - box.width / 2, event.clientY - box.y - box.height / 2);
      if (d < distance) {nearest=handle; distance=d;}
    }
    return nearest;
  }
  drawing.addEventListener("pointerdown",event => {
    const node=touchedHandle(event);
    if (!node || event.button!==0) return;
    event.preventDefault();begin(node,event);
  });
  // SVG circles do not reliably negotiate touch-action with the page scroller.
  // Claim the touch before the browser can turn a captured pointer into a scroll.
  // The drawing camera owns two-finger gestures and cancels the datum preview.
  drawing.addEventListener("touchstart",event => {
    if (event.touches.length === 1 && gesture?.pointer != null) event.preventDefault();
  }, {passive:false});
  drawing.addEventListener("pointermove",event => {
    if (gesture?.pointer===event.pointerId) move(gesture,event);
  });
  drawing.addEventListener("pointerup",event => {
    const g=gesture;
    if (g?.pointer!==event.pointerId) return;
    move(g,event); g.ended=true;
    if (!g.key && g.node === "seat_stay_joint") requestAnimationFrame(() =>
      drawing.dispatchEvent(new Event("bikecraft:select-seat-stay-joint")));
    if (!g.running) finish(g,g.last,g.failure);
  });
  const cancel=() => {if (gesture) finish(gesture,null,null,true);};
  drawing.addEventListener("pointercancel",event => {if (gesture?.pointer===event.pointerId) cancel();});
  drawing.addEventListener("lostpointercapture",event => {if (gesture?.pointer===event.pointerId && !gesture.ended) cancel();});
  window.addEventListener("blur",cancel);
  window.addEventListener("keydown",event => {
    if (gesture && event.key==="Escape") {event.preventDefault();event.stopImmediatePropagation();cancel();}
  },true);
  drawing.addEventListener("keydown",event => {
    const node=event.target.closest("[data-drag]"), direction=arrows[event.key];
    if (!node || !direction) return;
    event.preventDefault();
    const g=begin(node,event);
    if (g) {
      g.ended=true;g.next={target:g.xy.map((v,i)=>v+direction[i]),snap:event.shiftKey,
        increment:node.dataset.drag.startsWith("component/") ? direction[0] || -direction[1] : undefined};
      pump(g);
    }
  });
  new MutationObserver(() => {
    if (current() && !gesture) mount(current());
  }).observe(document.documentElement,{attributes:true,attributeFilter:["lang"]});
  return {mount,cancel};
}
