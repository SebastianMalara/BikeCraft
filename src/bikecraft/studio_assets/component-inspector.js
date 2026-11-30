import {text} from "./i18n.js";
import {directText} from "./direct-edit-messages.js";
import {sourceLink} from "./component-library.js";
import {standardDimensionEdit} from "./standard-dimensions.js";

const selectors = ["wheel","component","seating","drivetrain","brake","fender","rack","pump","accessory","cargo","cable-guide","cable-route","rider"]
  .map(key => "[data-" + key + "]").concat('[data-view-part="fork"]','[data-special-wheel]','[data-special-member="fork"]','[data-special-part="load-envelope"]').join(",");
const copy = {
  frame_bag:"cargo.bag.title", rack_load:"cargo.load.title", pannier_left:"cargo.pannier.left",
  pannier_right:"cargo.pannier.right", rider:"rider.title", shoe_left:"drive.leftShoe", shoe_right:"drive.rightShoe",
};
const dialogs = {accessory:"accessory", guide:"cable-guide", route:"cable-route", rack:"rack", pump:"pump",
  fender:"fender", frame_bag:"frame-bag", rack_load:"rack-load", pannier_left:"pannier-left", pannier_right:"pannier-right"};

function identity({dataset:d}) {
  if (d.specialWheel !== undefined) return d.specialWheel === "0" ? "wheel.front" : "wheel.rear";
  if (d.specialMember === "fork") return "fork";
  if (d.specialPart === "load-envelope") return "bucket";
  const gear = /^(chainring|cog)_(?:bolt_)?(\d+)/.exec(d.drivetrainPart ?? "");
  if (gear) return (gear[1] === "cog" ? "cassette" : "chainring") + ":" + gear[2];
  if (d.drivetrainPart === "chain_route") return "chain";
  if (d.drivetrainPart?.startsWith("shoe_")) return d.drivetrainPart;
  for (const [key,prefix] of [["accessory","accessory"],["cableGuide","guide"],["cableRoute","route"],["brake","brake"],["fender","fender"]])
    if (d[key]) return prefix + ":" + d[key];
  return d.wheel || d.component || d.seating || d.drivetrain || d.cargo || d.rider ||
    (d.rack && "rack") || (d.pump && "pump") || d.viewPart;
}

export function componentName(id) {
  const [kind,instance] = id.split(":");
  if (["guide","route","accessory"].includes(kind))
    return text(({guide:"cables.guide.title",route:"cables.route.title",accessory:"attachment.title"})[kind]) + " · " + instance;
  if (kind==="cassette" || kind==="chainring") return text(kind==="cassette" ? "drive.cog" : "drive.ring")+" "+(Number(instance)+1);
  if (id==="bucket") return directText("cargoBox");
  if (copy[id]) return text(copy[id]);
  const layer = id.startsWith("wheel.") ? id.slice(6) + "-wheel" : id === "post" ? "seatpost"
    : instance ? instance + "-" + kind : id;
  return text("drawingLayers.part." + layer);
}

export function componentControl(id, field, doc) {
  const kind=id.split(":")[0];
  if (dialogs[kind]) return document.querySelector("#"+dialogs[kind]+'-dialog [name="'+CSS.escape(field.key)+'"]');
  if (kind==="rider" && field.key==="torso_deg") return document.getElementById("rider-torso");
  return document.getElementById(field.control);
}

// Keep the headset label a usable size as the view is fitted, zoomed or panned.
export function positionHeadsetTarget(svg) {
  const target = svg.querySelector("[data-headset-target]");
  const source = svg.querySelector('[data-component="headset"]:not([display="none"])');
  if (!target || !source) return;
  const matrix = svg.getScreenCTM();
  if (!matrix?.a) return;
  const part = source.getBoundingClientRect();
  const view = svg.getBoundingClientRect();
  const tip = new DOMPoint(part.x+part.width/2,part.y+part.height/2);
  const outside = tip.x < view.left || tip.x > view.right || tip.y < view.top || tip.y > view.bottom;
  target.setAttribute("visibility",outside ? "hidden" : "visible");
  if (outside) return;
  const origin = tip.matrixTransform(matrix.inverse());
  const label = target.querySelector("text");
  const width = Math.ceil(label.getComputedTextLength())+16;
  const height = 28;
  const gap = 22;
  const left = tip.x+gap+width > view.right-4 ? -gap-width : gap;
  const top = Math.max(view.top+4-tip.y,Math.min(-height/2,view.bottom-4-height-tip.y));
  const edge = left > 0 ? left : left+width;
  target.setAttribute("transform",`translate(${origin.x} ${origin.y}) scale(${1/matrix.a})`);
  target.querySelector("line").setAttribute("x2",edge);
  target.querySelector("line").setAttribute("y2",top+height/2);
  const box = target.querySelector("rect");
  box.setAttribute("x",left);
  box.setAttribute("y",top);
  box.setAttribute("width",width);
  box.setAttribute("height",height);
  label.setAttribute("x",left+8);
  label.setAttribute("y",top+height/2);
}

function decorateHeadsetTarget(drawing) {
  const svg = drawing.querySelector("svg");
  if (drawing.dataset.projection !== "side" || !svg?.querySelector('[data-component="headset"]')) return false;
  let target = svg.querySelector("[data-headset-target]");
  if (!target) {
    target = document.createElementNS(svg.namespaceURI,"g");
    target.dataset.headsetTarget = "";
    target.dataset.drawingComponent = "headset";
    target.setAttribute("role","button");
    target.setAttribute("tabindex","0");
    for (const tag of ["line","rect","text"]) target.append(document.createElementNS(svg.namespaceURI,tag));
    svg.append(target);
  }
  const name = componentName("headset");
  target.setAttribute("aria-label",name);
  target.querySelector("text").textContent = name;
  positionHeadsetTarget(svg);
  return true;
}

export function fieldName(id, field, doc) {
  if (/^(cassette|chainring):/.test(id)) return text("drive."+field.key);
  const control = componentControl(id,field,doc);
  const caption = document.getElementById(control?.getAttribute("aria-labelledby") ?? "");
  return (caption?.textContent || control?.getAttribute("aria-label") || control?.labels?.[0]?.textContent ||
    control?.closest("label")?.textContent || field.key).trim();
}

function catalogSlots(id) {
  const [kind,instance]=id.split(":");
  if (kind==="cassette") return ["cassette"];
  if (kind==="chainring") return ["chainring_set","crankset"];
  if (kind==="brake") return ["brake","caliper","rim_pad","rotor"].map(f=>f+"_"+instance);
  if (kind==="fender") return ["fender_"+instance];
  if (kind==="guide") return ["guide","port","clip","stop"].map(f=>"cable_"+f+":"+instance);
  if (kind==="accessory") return ["mount","boss","cage"].map(f=>"accessory_"+f+":"+instance);
  if (id.startsWith("wheel.")) return ["wheel","tire","rim","hub"].map(f=>f+"_"+id.slice(6));
  return ({post:["seatpost"],fork:["fork","suspension_fork"],crankset:["crankset","crank_arms","chainring_set"],
    pump:["frame_pump"],rack:["rear_rack"]})[id] ?? [id.replace("-","_")];
}

export function componentInspector({current,change}) {
  function decorate(drawing) {
    const seen=new Set();
    if (current()?.editable_parts?.headset?.component && decorateHeadsetTarget(drawing)) seen.add("headset");
    for (const el of drawing.querySelectorAll(selectors)) {
      const id=identity(el);
      if (!current()?.editable_parts?.[id]?.component) continue;
      el.dataset.drawingComponent=id;
      el.setAttribute("tabindex",seen.has(id) ? "-1" : "0");
      seen.add(id);
      el.setAttribute("role","button");
      el.setAttribute("aria-label",componentName(id));
    }
  }

  function show(id,{card,title,button,list,progress}) {
    const r=current(), part=r.editable_parts[id];
    title.textContent=componentName(id);
    card.dataset.component=id;
    card.classList.add("pinned");
    card.hidden=button.hidden=progress.hidden=false;
    progress.textContent="";
    button.textContent=directText("openPanel");
    button.setAttribute("aria-label",button.textContent+" · "+title.textContent);
    button.title=button.textContent;
    list.replaceChildren();
    for (const field of part.primary.slice(0,3)) {
      const row=document.createElement("div"), dt=document.createElement("dt"), dd=document.createElement("dd");
      const label=document.createElement("label"), input=document.createElement("input");
      const original=componentControl(id,field,r.document);
      const standard = standardDimensionEdit(id,field.key,fieldName(id,field,r.document));
      label.textContent=standard.label;
      if (standard.id) {
        input.dataset.standardDimensionEdit=standard.id;
        input.title=standard.label;
      }
      input.type="number"; input.required=true; input.step=field.key==="teeth" ? "1" : "any";
      input.value=Number(field.value.toFixed(4));
      input.dataset.componentField=field.key;
      input.id="drawing-field-"+field.key;
      label.htmlFor=input.id;
      for (const attr of ["min","max"]) if (original?.hasAttribute(attr)) input[attr]=original[attr];
      input.disabled=Boolean(r.constraints.frame_locked || r.constraints.locked_fields?.includes(field.key));
      let restoreId;
      input.addEventListener("blur",e=>{restoreId=e.relatedTarget?.id || input.id;});
      input.addEventListener("keydown",e=>{
        if (e.key==="Enter") { e.preventDefault(); if(input.reportValidity()) input.blur(); }
      });
      input.addEventListener("change",async ()=>{
        if (input.readOnly || !input.reportValidity() || r.document!==current().document) return;
        const controls=[...list.querySelectorAll("input")];
        for (const control of controls) control.readOnly=true;
        const ok=await change(id,field.key,input.valueAsNumber,r.document,err=>{
          progress.textContent=err.message;
          input.setAttribute("aria-invalid","true");
        });
        for (const control of controls) control.readOnly=false;
        if (ok && card.dataset.component===id && document.activeElement===document.body)
          card.querySelector("#"+CSS.escape(restoreId || input.id))?.focus({preventScroll:true});
      });
      dt.append(label); dd.append(input); row.append(dt,dd); list.append(row);
    }
    for (const slot of catalogSlots(id)) {
      const preset=r.document.component_presets?.[slot];
      if (!preset) continue;
      const row=document.createElement("div"), dt=document.createElement("dt"), dd=document.createElement("dd");
      dt.textContent=preset.name;
      const references=new Set(Object.values(preset.evidence ?? {}).map(v=>v.reference).filter(Boolean));
      for (const ref of references) {
        if (dd.childNodes.length) dd.append(" · ");
        dd.append(sourceLink(ref));
      }
      row.append(dt,dd); list.append(row);
    }
  }
  return {decorate,show};
}
