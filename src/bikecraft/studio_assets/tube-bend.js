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
    const implicitStay=/^(chain|seat)stay_(drive|left)$/.test(id) && !g.rear_triangle;
    const yoke=implicitStay && g.chainstay_layout!=="tubular";
    const standard=id==="seat_tube" && !tube;
    const catalog=["top_tube","down_tube"].includes(id) && !tube;
    const count=standard ? Number(Boolean(g.seat_bend_offset)) : bridge ? Number(Boolean(bridge.rise_mm))
      : implicitStay ? Number(Number.isFinite(r.tube_details?.[id]?.radius))
      : (stay ?? tube)?.bends?.length ?? 0;
    const supported=!r.reference_frame_controls && Boolean(standard || catalog || stay || bridge || tube || (implicitStay && !yoke));
    const field=standard ? "seat_bend_offset" : stay || bridge || implicitStay ? "rear_triangle" : "tube_overrides";
    const locked=!ready() || r.constraints.frame_locked || r.constraints.locked_fields.includes(field);
    const limit=standard || bridge ? 1 : 3;
    const reason=!supported ? (yoke ? "yokeBend" : "noBend") : locked ? "locked" : count>=limit ? "limit" : null;
    const invoke=async remove => {
      if (pending || !ready() || current().document!==r.document) return;
      pending=true;
      for (const button of actions.querySelectorAll("button")) button.disabled=true;
      try {await edit(id,remove);} finally {
        pending=false;
        const selected=actions.querySelector("[data-bend-add]")?.dataset.bendAdd;
        if (!card.hidden && selected) render(selected);
      }
    };
    const add=document.createElement("button");
    add.type="button";add.dataset.bendAdd=id;
    add.disabled=Boolean(reason) || pending;
    add.textContent=directText(!supported ? "noBendShort" : catalog ? "addCatalog" : "addBend");
    add.addEventListener("click",()=>invoke());
    actions.append(add);
    for (let i=0;i<count;i++) {
      const remove=document.createElement("button");
      remove.type="button"; remove.dataset.bendRemove=String(i);
      remove.textContent=directText("removeBend")+" "+(i+1);
      remove.disabled=!supported || locked || pending;
      remove.addEventListener("click",()=>invoke(i));
      actions.append(remove);
    }
    if (reason) {
      const note=document.createElement("small");note.textContent=directText(reason);
      note.id="drawing-bend-reason";
      add.setAttribute("aria-describedby",note.id);
      actions.append(note);
    }
  }
  card.addEventListener("tube-selected",event=>render(event.detail));
}
