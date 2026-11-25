import {directText as t} from "./direct-edit-messages.js";
import {text} from "./i18n.js";

function hostName(id) {
  if (id === "bb_shell") return text("topology.bbShellAxis");
  if (id.startsWith("rear_")) return text("rear.part." + id.slice(5));
  if (["top_tube","down_tube","seat_tube","head_tube"].includes(id)) return text("tube.role."+id);
  return id;
}

export function bindDrawingTubes({drawing, inspector, current, ready, edit, reportError}) {
  const get = id => document.getElementById(id);
  const add = get("drawing-add-tube"), controls=get("drawing-tube-controls");
  const target=get("drawing-tube-target"), station=get("drawing-tube-station"), choose=get("drawing-tube-choose");
  const hint=get("drawing-tube-hint"), reason=get("drawing-tube-reason");
  const remove=document.createElement("button");
  remove.type="button";
  remove.id="drawing-remove-tube";
  const addFromCard = document.createElement("button");
  addFromCard.type = "button";
  addFromCard.id = "drawing-add-tube-from-card";
  addFromCard.addEventListener("click", () => add.click());
  inspector.card.querySelector(".tube-actions").append(addFromCard, remove);
  let base, first, ghost, pending=false;
  const locked = () => current()?.constraints?.frame_locked || current()?.constraints?.locked_fields?.includes("topology");
  function hide() {
    ghost?.remove(); ghost=null; base=first=null;
    delete drawing.dataset.tubePicking;
    controls.hidden=true; add.setAttribute("aria-pressed","false");
  }
  function sync() {
    const r=current();
    if (base && r!==base) hide();
    let message="";
    if(locked()) message=t("locked");
    else if(!r?.tube_editor?.hosts) message=t(r?.effective_geometry?.front_cargo ? "cargoCad" : "tubeView");
    else if(r.effective_geometry.topology?.extra_tubes?.length>=32) message=t("tubeCountLimit");
    add.disabled=!ready() || Boolean(message) || pending;
    add.textContent=t("addTube"); reason.textContent=message; reason.hidden=!message;
    remove.textContent=t("removeTube");
    const pinnedTube = !inspector.card.dataset.component && inspector.card.classList.contains("pinned");
    const removal = r?.tube_editor?.removal?.[inspector.selection()];
    addFromCard.textContent = add.textContent;
    addFromCard.hidden = !pinnedTube || !r?.tube_editor?.hosts;
    addFromCard.disabled = add.disabled;
    remove.hidden = !pinnedTube || !removal;
    remove.disabled = !ready() || locked() || pending || !removal;
  }
  function choices() {
    const r=base;
    const options=[];
    for (const id of Object.keys(r.tube_editor.hosts)) options.push(new Option(hostName(id),"host/"+id));
    for (const [id,anchor] of Object.entries(r.tube_editor.nodes)) if(r.drawing_nodes[id]) {
      const handle=drawing.querySelector('[data-drag="'+CSS.escape(id)+'"]');
      options.push(new Option(handle?.getAttribute("aria-label") ?? hostName(anchor.tube),"node/"+id));
    }
    target.replaceChildren(...options);
  }
  function point() {
    const [kind,id]=target.value.split("/");
    station.disabled=kind==="node";
    if(kind==="node") return {anchor:base.tube_editor.nodes[id],xy:base.drawing_nodes[id].xy};
    if(!station.checkValidity() || !Number.isFinite(station.valueAsNumber)) return null;
    const fraction=station.valueAsNumber/100;
    const [a,b]=base.tube_editor.hosts[id];
    return {anchor:{tube:id,fraction},xy:a.map((v,i)=>v+(b[i]-v)*fraction)};
  }
  function preview(p) {
    ghost?.remove();
    if (!p) return;
    const svg=drawing.querySelector("svg"), ns=svg.namespaceURI;
    ghost=document.createElementNS(ns,"g"); ghost.classList.add("tube-preview");
    function shape(tag,attrs) {
      const el=document.createElementNS(ns,tag);
      for(const [key,value] of Object.entries(attrs)) el.setAttribute(key,value);
      ghost.append(el);
    }
    if(first) shape("line",{x1:first.xy[0],y1:first.xy[1],x2:p.xy[0],y2:p.xy[1]});
    const radius=6/(Math.abs(svg.getScreenCTM()?.a)||1);
    for(const end of first ? [first,p] : [p]) shape("circle",{cx:end.xy[0],cy:end.xy[1],r:radius});
    svg.append(ghost);
  }
  function update() {
    hint.textContent=t(first ? "tubeEnd" : "tubeStart");
    choose.textContent=t(first ? "addTube" : "choosePoint");
    choose.disabled=pending;
    preview(point());
  }
  async function accept(p) {
    if (!p || pending || !base || base!==current() || !ready()) return;
    if(!first) { first=p;update();return; }
    pending=true; choose.disabled=true;
    const previous=base;
    try {
      const ok=await edit({action:"add",start:first.anchor,end:p.anchor},base.document,()=>{
        hint.textContent=t("tubeFitError");
        reportError(hint.textContent);
      });
      if(ok) {
        hide();
        const before=new Set(previous.effective_geometry.topology?.extra_tubes?.map(t=>t.id));
        const added=current().effective_geometry.topology.extra_tubes.find(t=>!before.has(t.id));
        if(added) inspector.pinExtra(added.id);
      }
    } finally {pending=false; choose.disabled=false; sync();}
  }
  function snap(event) {
    const svg=drawing.querySelector("svg"), matrix=svg.getScreenCTM();
    const mouse=new DOMPoint(event.clientX,event.clientY).matrixTransform(matrix.inverse());
    const handle=event.target.closest("[data-drag]")?.dataset.drag;
    if(handle) {
      if(!base.tube_editor.nodes[handle]) return null;
      target.value="node/"+handle;
      return point();
    }
    let best, distance=Infinity;
    for(const [id,[a,b]] of Object.entries(base.tube_editor.hosts)) {
      const dx=b[0]-a[0],dy=b[1]-a[1],length=dx*dx+dy*dy;
      const fraction=length ? Math.max(0,Math.min(1,((mouse.x-a[0])*dx+(mouse.y-a[1])*dy)/length)) : .5;
      const d=Math.hypot(mouse.x-a[0]-fraction*dx,mouse.y-a[1]-fraction*dy);
      if(d<distance) {best={id,fraction};distance=d;}
    }
    if(!best || distance*Math.abs(matrix.a)>18) return null;
    target.value="host/"+best.id; station.value=Number((best.fraction*100).toFixed(4));
    return point();
  }
  add.addEventListener("click",()=>{
    if(base){hide();return;}
    base=current(); first=null; inspector.close();
    controls.hidden=false; drawing.dataset.tubePicking=""; add.setAttribute("aria-pressed","true");
    target.setAttribute("aria-label",t("tubeTarget"));station.setAttribute("aria-label",t("station")+" (%)");
    choices(); station.value=50; update(); target.focus({preventScroll:true});
  });
  target.addEventListener("change",()=>preview(point()));
  station.addEventListener("input",()=>preview(point()));
  choose.addEventListener("click",()=>accept(point()));
  // Capture on the board before the existing handle and tube selection handlers.
  const board=drawing.closest(".board");
  for(const type of ["pointerdown","pointerup","pointerover","pointerout","pointermove","click"]) {
    board.addEventListener(type,event=>{
      if (!base || !drawing.contains(event.target) || event.altKey) return;
      event.stopPropagation();
      if(type==="click" || type==="pointermove") {
        const p=snap(event); preview(p);
        if(type==="click") {
          if(p) accept(p); else hint.textContent=t("tubeNoHost");
        }
      }
    },true);
  }
  async function erase() {
    const r=current(),member=inspector.selection(),info=r?.tube_editor?.removal?.[member];
    if(!info || !ready() || locked() || pending || !inspector.card.classList.contains("pinned")) return;
    const deps=info.dependencies.join(", ");
    if(info.structural && !window.confirm([t("confirmTube")+" "+hostName(member.replace(/^extra_tube_/,"")),deps && t("tubeDependencies")+" "+deps,info.required && t("requiredTube")].filter(Boolean).join("\n"))) return;
    pending=true; sync();
    try {
      await edit({action:"remove",member,confirmed:info.structural},r.document,()=>{
        reportError(deps ? t("tubeDependencies")+" "+deps : t("tubeRemoveError"));
      });
    }
    finally {pending=false;sync();}
  }
  remove.addEventListener("click",erase);
  document.addEventListener("keydown",event=>{
    if(event.key==="Escape" && base && !pending) {
      event.preventDefault();
      hide();
      get("view-more").focus({preventScroll:true});
      return;
    }
    if(event.key==="Delete" && !event.repeat && !event.target.closest("input,select,textarea,[contenteditable=true],dialog") && !inspector.card.hidden) {
      event.preventDefault(); erase();
    }
  });
  inspector.card.addEventListener("tube-selected",sync);
  document.addEventListener("bikecraft:preview",sync);
  new MutationObserver(()=>{hide();sync();}).observe(document.documentElement,{attributes:true,attributeFilter:["lang"]});
  return {sync};
}
