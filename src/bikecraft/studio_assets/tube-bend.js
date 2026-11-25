import {directText} from "./direct-edit-messages.js";

export function bindTubeBend({card,current,edit,ready}) {
  const actions=document.createElement("div");
  actions.className="drawing-bend-actions";
  card.querySelector(".tube-actions").append(actions);
  let pending=false;
  function render(id) {
    actions.replaceChildren();
    if (!card.classList.contains("pinned") || card.dataset.component) return;
    const r=current(), g=r.effective_geometry;
    const tube=g.tube_overrides?.[id], role=id.replace("stay_","_");
    const stay=g.rear_triangle?.stays?.[role], bridge=g.rear_triangle?.bridges?.[id];
    const standard=id==="seat_tube" && !tube;
    const catalog=["top_tube","down_tube"].includes(id) && !tube;
    const count=standard ? Number(Boolean(g.seat_bend_offset)) : bridge ? Number(Boolean(bridge.rise_mm))
      : (stay ?? tube)?.bends?.length ?? 0;
    const supported=Boolean(standard || catalog || stay || bridge || tube);
    const field=standard ? "seat_bend_offset" : stay || bridge ? "rear_triangle" : "tube_overrides";
    const locked=!ready() || r.constraints.frame_locked || r.constraints.locked_fields.includes(field);
    const limit=standard || bridge ? 1 : 3;
    const reason=locked ? "locked" : !supported ? "noBend" : count>=limit ? "limit" : null;
    const invoke=async remove => {
      if (pending || !ready() || current().document!==r.document) return;
      pending=true;
      for (const button of actions.querySelectorAll("button")) button.disabled=true;
      try {await edit(id,remove);} finally {pending=false;if (!card.hidden) render(id);}
    };
    const add=document.createElement("button");
    add.type="button";add.dataset.bendAdd=id;
    add.disabled=Boolean(reason) || pending;
    add.textContent=directText(catalog ? "addCatalog" : "addBend");
    if (reason==="noBend") {
      add.textContent=directText("noBendShort");
      add.title=directText(reason);
    }
    add.addEventListener("click",()=>invoke());
    actions.append(add);
    for (let i=0;i<count;i++) {
      const remove=document.createElement("button");
      remove.type="button"; remove.dataset.bendRemove=String(i);
      remove.textContent=directText("removeBend")+" "+(i+1);
      remove.disabled=locked || pending;
      remove.addEventListener("click",()=>invoke(i));
      actions.append(remove);
    }
    if (reason && reason!=="noBend") {
      const note=document.createElement("small");note.textContent=directText(reason);
      actions.append(note);
    }
  }
  card.addEventListener("tube-selected",event=>render(event.detail));
}
