// The card, relative dimensions and gesture readout share one clearance pass.
export const drawingPartSelector = '[data-drawing-component],[data-tube]:not([data-seat-sleeve]),[data-extra-tube],[data-proxy-stay],[data-rear-part]:not([data-rear-part^="dropout"]),[data-view-part="head_tube"],[data-view-part="bb_shell"]';

export function drawingPartId({dataset:d}) {
  if (d.drag === "seat_stay_joint") return "seatstay_drive";
  if (d.drawingComponent) return d.drawingComponent;
  if (d.extraTube) return "extra_tube_" + d.extraTube;
  if (d.rearPart) return d.rearPart.endsWith("_bridge") ? d.rearPart : d.rearPart.replace("_","stay_");
  return d.proxyStay || d.tube || d.viewPart;
}

export function overlayPartIds(member,node,result) {
  if (node !== "seat_stay_joint") return [member];
  return Object.entries(result?.editable_parts ?? {})
    .filter(([,part])=>part.nodes?.includes(node))
    .map(([id])=>id);
}

function overlap(a,b) {
  return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
}

function rect(left,top,width,height) {
  return {left,top,right:left+width,bottom:top+height};
}

function inflate(box,gap) {
  return {left:box.left-gap,top:box.top-gap,right:box.right+gap,bottom:box.bottom+gap};
}

function intersection(a,b) {
  return {left:Math.max(a.left,b.left),top:Math.max(a.top,b.top),
    right:Math.min(a.right,b.right),bottom:Math.min(a.bottom,b.bottom)};
}

function visible(box) {
  return box.right > box.left && box.bottom > box.top;
}

function paintedParts(svg,parts) {
  const clip=svg.getBoundingClientRect();
  const geometry=new Set(parts.flatMap(el=>el instanceof SVGGeometryElement ? [el]
    : [...el.querySelectorAll("path,polygon,polyline,line,circle,ellipse,rect")]));
  return [...geometry].flatMap(shape=>{
    if (!shape.getClientRects().length) return [];
    const style=getComputedStyle(shape), matrix=shape.getScreenCTM();
    if (!matrix || style.visibility==="hidden") return [];
    const scale=style.vectorEffect==="non-scaling-stroke" ? 1 : Math.max(Math.hypot(matrix.a,matrix.b),Math.hypot(matrix.c,matrix.d));
    const halfStroke=style.stroke==="none" ? 0 : (parseFloat(style.strokeWidth)||0)*scale/2;
    const bounds=intersection(inflate(shape.getBoundingClientRect(),halfStroke+2),clip);
    return visible(bounds) ? [bounds] : [];
  });
}

function places(area,width,height,point,obstacles) {
  const maxX=area.right-width, maxY=area.bottom-height;
  if (maxX < area.left || maxY < area.top) return [];
  const clamp=(v,lo,hi)=>Math.max(lo,Math.min(hi,v));
  const x=point.x-width/2, y=point.y-height/2;
  const xs=new Set([area.left,maxX,clamp(x,area.left,maxX)]);
  const ys=new Set([area.top,maxY,clamp(y,area.top,maxY)]);
  for (const box of obstacles) {
    if (!overlap(area,box)) continue;
    xs.add(clamp(box.left-width,area.left,maxX));
    xs.add(clamp(box.right,area.left,maxX));
    ys.add(clamp(box.top-height,area.top,maxY));
    ys.add(clamp(box.bottom,area.top,maxY));
  }
  return [...xs].flatMap(left=>[...ys].map(top=>rect(left,top,width,height)))
    .sort((a,b)=>(a.left-x)**2+(a.top-y)**2-(b.left-x)**2-(b.top-y)**2);
}

export function bindDrawingOverlays(drawing) {
  const stage=drawing.parentElement;
  const narrow=matchMedia("(max-width: 760px)");
  const dock=document.createElement("div");
  dock.className="drawing-overlay-dock";
  drawing.after(dock);
  const entries=[];
  let pointer, queued=false;
  function attach(box,parent) {
    if (box.parentElement===parent) return;
    const focused=box.contains(document.activeElement) && document.activeElement;
    parent.append(box);
    focused?.focus?.({preventScroll:true});
  }
  function layout() {
    queued=false;
    const svg=drawing.querySelector("svg");
    if (!svg?.getScreenCTM()) return;
    for (const {box} of entries) if (box.hidden) attach(box,document.body);
    dock.style.paddingBlockStart="";
    const active=entries.filter(({box})=>!box.hidden);
    if (!active.length) return;
    const viewport={left:5,top:5,right:innerWidth-5,bottom:innerHeight-5};
    const canvas=intersection(inflate(svg.getBoundingClientRect(),-5),viewport);
    const byId=new Map();
    for (const el of svg.querySelectorAll(drawingPartSelector)) {
      const id=drawingPartId(el);
      if (!byId.has(id)) byId.set(id,[]);
      byId.get(id).push(el);
    }
    const parts=active.flatMap(({part})=>part()).flatMap(id=>byId.get(id)??[]);
    const bounds=paintedParts(svg,parts);
    const outline=bounds.length ? bounds.reduce((a,b)=>({
      left:Math.min(a.left,b.left),top:Math.min(a.top,b.top),
      right:Math.max(a.right,b.right),bottom:Math.max(a.bottom,b.bottom),
    })) : null;
    const occupied=[...svg.querySelectorAll("[data-drag]")].flatMap(el=>{
      const r=el.getBoundingClientRect();
      return visible(r) ? [inflate(r,3)] : [];
    });
    const finger=pointer && rect(pointer.x-16,pointer.y-16,32,32);
    if (finger) occupied.push(finger);
    const chrome=[...document.querySelectorAll(".inspector, .board-header, #drawing-gestures, .topbar, main > .project")]
      .map(el=>el.getBoundingClientRect()).filter(r=>visible(r) && overlap(r,viewport));
    const docked=[], placed=[];
    for (const {box,kind,anchor,position:manual} of active) {
      if (manual) {
        attach(box,document.body);
        const {width}=box.getBoundingClientRect();
        const header=box.firstElementChild.offsetHeight+8;
        const x=Math.min(innerWidth-56,Math.max(56-width,manual.x));
        const y=Math.min(innerHeight-header-5,Math.max(5,manual.y));
        box.style.left=x+"px";
        box.style.top=y+"px";
        occupied.push(inflate(box.getBoundingClientRect(),5));
        placed.push(box);
        continue;
      }
      const onStage=kind==="card" && narrow.matches;
      // A dimension scrub owns pointer capture on a button in this box.
      if (box.querySelector("[data-dimension-gesture]")) {
        occupied.push(inflate(box.getBoundingClientRect(),5));
        if (box.parentElement!==dock) placed.push(box);
        continue;
      }
      const {width,height}=box.getBoundingClientRect();
      const target=anchor() ?? (outline && {x:(outline.left+outline.right)/2,y:(outline.top+outline.bottom)/2})
        ?? {x:canvas.right,y:canvas.bottom};
      const blockers=[...occupied,...chrome,...docked.map(el=>inflate(el.getBoundingClientRect(),5))];
      const free=(candidate,blocked)=>blocked.every(r=>!overlap(candidate,r));
      const clearsShapes=candidate=>free(candidate,blockers) && free(candidate,bounds);
      const outside=candidate=>!outline || !overlap(candidate,outline);
      let position;
      if (kind==="context") {
        const onCanvas=places(canvas,width,height,target,outline ? [...blockers,outline] : blockers);
        position=onCanvas.find(p=>outside(p) && free(p,blockers));
        if (!position && canvas.right-canvas.left>=width && canvas.bottom-canvas.top>=height) {
          const corners=[rect(canvas.right-width,canvas.bottom-height,width,height),
            rect(canvas.right-width,canvas.top,width,height),rect(canvas.left,canvas.bottom-height,width,height),
            rect(canvas.left,canvas.top,width,height)];
          position=corners.find(clearsShapes);
        }
      } else {
        const near=places(onStage ? canvas : viewport,width,height,target,outline ? [...blockers,outline] : blockers);
        position=near.find(p=>outside(p) && free(p,blockers)) ?? near.find(clearsShapes);
        if (!position && !onStage) position=near.find(p=>free(p,occupied) && free(p,bounds) &&
          docked.every(peer=>!overlap(p,peer.getBoundingClientRect())));
      }
      // The dock sits immediately under the canvas at its right corner.
      // It reserves layout space when zoom or a narrow viewport fills the canvas.
      if (!position) {
        attach(box,dock);
        docked.push(box);
        continue;
      }
      // Keep the phone card attached to the drawing even between scroll and layout.
      const origin=onStage ? stage.getBoundingClientRect() : {left:0,top:0};
      box.style.left=(position.left-origin.left)+"px";
      box.style.top=(position.top-origin.top)+"px";
      attach(box,onStage ? stage : document.body);
      occupied.push(inflate(position,5));
      placed.push(box);
    }
    // Keep a fallback row below any floating card or active pointer it would cover.
    const fixed=placed.map(box=>box.getBoundingClientRect());
    if(finger) fixed.push(finger);
    const collisions=fixed.filter(r=>docked.some(box=>overlap(r,box.getBoundingClientRect())));
    if(collisions.length) {
      const top=dock.getBoundingClientRect().top;
      dock.style.paddingBlockStart=Math.ceil(Math.max(...fixed.map(r=>r.bottom))-top+5)+"px";
    }
  }
  function update() {
    if (queued) return;
    queued=true;
    requestAnimationFrame(layout);
  }
  const resize=new ResizeObserver(update);
  resize.observe(drawing);
  new MutationObserver(update).observe(drawing,{childList:true,subtree:true,attributes:true,attributeFilter:["viewBox"]});
  window.addEventListener("resize",update);
  document.addEventListener("scroll",update,true);
  return {
    watch(box,kind,part,anchor=()=>null) {
      const entry={box,kind,part,anchor};
      if (kind==="card") entries.unshift(entry);
      else entries.push(entry);
      resize.observe(box);
      return position => {
        entry.position=position;
        box.toggleAttribute("data-manual-position",Boolean(position));
        layout();
      };
    },
    update,
    layout,
    point(event) {
      pointer=event && {x:event.clientX,y:event.clientY};
      if (pointer) document.documentElement.setAttribute("data-drawing-gesture","");
      else requestAnimationFrame(()=>requestAnimationFrame(()=>{
        if (!pointer) document.documentElement.removeAttribute("data-drawing-gesture");
      }));
      update();
    },
  };
}
