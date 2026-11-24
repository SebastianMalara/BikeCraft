import {CoreClient, CoreUnavailableError} from "./core-client.js";
import {number, text} from "./i18n.js";
import {directText} from "./direct-edit-messages.js";

const selector = '[data-tube]:not([data-seat-sleeve]),[data-extra-tube],[data-proxy-stay],[data-rear-part]:not([data-rear-part^="dropout"]),[data-view-part="head_tube"],[data-view-part="bb_shell"],[data-view-part="chain_stays"],[data-view-part="seat_stays"]';
function member(element) {
  const {tube, extraTube, rearPart, viewPart, proxyStay} = element.dataset;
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
    [text("shop.cc"),mm(row?.center_to_center_mm)], [text("shop.developed"),mm(row?.developed_length_mm)],
    [text("shop.label11"),mm(row?.finished?.axial_envelope_mm)],
    [directText("angles"),d.angles?.map(v => Number.isFinite(v) ? number(v,1) + "°" : "—").join(" / ")],
    [text("tube.shape"),[shape && text("tube.kind."+shape),dims.length ? dims.join(" → ") + " mm" : diameters && "Ø " + diameters + " mm", d.bore && "ø " + mm(d.bore)].filter(Boolean).join(" · ")],
    [directText("wall"),walls?.map(([s,t]) => number(s,1) + " → " + mm(t)).join(" · ") || mm(d.wall)],
    [text("shop.label1"),[row?.stock?.code,row?.stock?.source].filter(Boolean).join(" · ")],
    [text("mass.material"),null], [text("mass.mass"),null],
    [text("tube.bends"),radii.length ? radii.map(r => "R " + mm(r)).join(" · ") : directText("straight")],
    [directText("cuts"),row?.cuts?.map(c => text("shop.jointLabels."+c.joint) + " · " + text("shop.statusLabels."+c.status)).join(" / ")],
  ];
}

export function bindTubeInspector({drawing, resources, edit, current}) {
  const card = document.createElement("aside");
  card.id = "drawing-tube-card";
  card.hidden = true;
  const title = document.createElement("strong");
  title.id = "drawing-tube-name";
  card.setAttribute("aria-labelledby",title.id);
  const list = document.createElement("dl");
  const button = document.createElement("button");
  button.type = "button";
  const progress = document.createElement("small");
  progress.setAttribute("role","status");
  card.append(title,progress,list,button);
  document.body.append(card);
  let timer, active, pinned, anchor, reportDocument, report, worker, started, ticket = 0;

  function position() {
    if (!anchor || card.hidden) return;
    const {width,height} = card.getBoundingClientRect();
    const [x,y] = anchor;
    card.style.left = Math.max(6,Math.min(innerWidth-width-6,x+14))+"px";
    const top = y + height + 16 <= innerHeight ? y+14 : y-height-14;
    card.style.top = Math.max(6,Math.min(innerHeight-height-6,top))+"px";
  }
  function close() {
    clearTimeout(timer);
    active = pinned = null;
    card.hidden = true;
  }
  function show(id, row, state = "") {
    const name = id.startsWith("extra_tube_") ? id.slice(11) : text("shop.memberLabels."+id);
    title.textContent = name;
    progress.hidden = !state;
    progress.textContent = state && text(state);
    button.textContent = directText("edit");
    button.hidden = !pinned;
    card.classList.toggle("pinned",Boolean(pinned));
    list.replaceChildren(...rows(id,current(),row).flatMap(([key,value]) => {
      const dt = document.createElement("dt"), dd = document.createElement("dd");
      dt.textContent = key;
      dd.textContent = value || directText("missing");
      return [dt,dd];
    }));
    card.hidden = false;
    if (state === "shop.calculating") card.dispatchEvent(new CustomEvent("tube-selected",{detail:id}));
    position();
  }
  async function select(el, point, pin) {
    const id = member(el);
    active = id;
    if (pin) pinned = id;
    const rect = el.getBoundingClientRect();
    anchor = point ?? [rect.x+rect.width/2,rect.y+rect.height/2];
    const snapshot = current()?.document;
    if (!snapshot) return;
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
  window.addEventListener("resize",position);
  return {card, selection:() => active, close};
}
